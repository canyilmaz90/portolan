//! The bridge Godot loads (a GDExtension): `SimHost` runs a game on its own thread, takes orders in and hands the
//! day's changes to GDScript. No game rule lives here.
//!
//! GDScript numbers counties, nations and provinces from 1, as the map does: 0 is water, no one or none.

mod runner;

use std::sync::{Arc, mpsc};

use godot::prelude::*;
use portolan_sim::calendar;
use portolan_sim::command::Command;
use portolan_sim::content::{Content, World};
use portolan_sim::event::Event;
use portolan_sim::ids::{CountyId, NationId, ProvinceId};
use portolan_sim::session::Session;
use runner::{Politics, Request, Runner};

struct Portolan;

#[gdextension]
unsafe impl ExtensionLibrary for Portolan {}

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct SimHost {
    runner: Option<Runner>,
    world: Option<Arc<World>>,
    day: u32,
    /// Who holds what as of the last poll.
    politics: Politics,
    /// What happened that GDScript hasn't taken yet, in words.
    messages: Vec<String>,
}

#[godot_api]
impl SimHost {
    /// Starts a new game from the content file's bytes (data/content.bin). Returns what went wrong, or "".
    #[func]
    fn start(&mut self, content: PackedByteArray, seed: i64, days_per_second: i32, paused: bool) -> GString {
        match Content::load(content.as_slice()) {
            Ok(world) => {
                let world = Arc::new(world);
                self.run(Session::new_game(Arc::clone(&world), seed as u64), world, days_per_second, paused);
                GString::new()
            }
            Err(e) => GString::from(&e.to_string()),
        }
    }

    /// Continues a saved game. Returns what went wrong, or "".
    #[func]
    fn load_game(
        &mut self,
        content: PackedByteArray,
        save: PackedByteArray,
        days_per_second: i32,
        paused: bool,
    ) -> GString {
        let world = match Content::load(content.as_slice()) {
            Ok(world) => Arc::new(world),
            Err(e) => return GString::from(&e.to_string()),
        };
        match Session::load(Arc::clone(&world), save.as_slice()) {
            Ok(session) => {
                self.run(session, world, days_per_second, paused);
                GString::new()
            }
            Err(e) => GString::from(&format!("this save is {e}")),
        }
    }

    /// Each county's holder as of the last poll (0 for no one), county 1 first.
    #[func]
    fn holders(&self) -> PackedInt32Array {
        self.politics.counties.iter().map(|c| c.holder.map_or(0, |h| number(h.0))).collect()
    }

    /// Each county's province as of the last poll, county 1 first.
    #[func]
    fn province_numbers(&self) -> PackedInt32Array {
        self.politics.counties.iter().map(|c| number(c.province.0)).collect()
    }

    /// Each province's name as of the last poll ("" for one that's gone), province 1 first.
    #[func]
    fn province_names(&self) -> PackedStringArray {
        self.politics.provinces.iter().map(|p| GString::from(p.as_ref().map_or("", |p| p.name.as_str()))).collect()
    }

    /// Each nation's overlord (0 for none), nation 1 first.
    #[func]
    fn overlords(&self) -> PackedInt32Array {
        self.politics.overlords.iter().map(|o| o.map_or(0, |n| number(n.0))).collect()
    }

    /// A nation as of the last poll: {id, name, color, overlord, subjects, capital (a county), playable, counties,
    /// provinces (how many it holds)}; empty if there's no such nation.
    #[func]
    fn nation(&self, n: i32) -> VarDictionary {
        let (Some(world), Some(id)) = (&self.world, nation_of(n)) else { return VarDictionary::new() };
        let Some(nation) = world.content.nations.get(id.index()) else { return VarDictionary::new() };
        let p = &self.politics;
        let subjects: PackedInt32Array =
            (p.overlords.iter().enumerate()).filter(|(_, o)| **o == Some(id)).map(|(i, _)| number(i as u32)).collect();
        let [r, g, b] = nation.color;
        vdict! {
            "id" => &nation.id.to_variant(),
            "name" => &nation.name.to_variant(),
            "color" => &Color::from_rgba8(r, g, b, 255).to_variant(),
            "overlord" => &p.overlords[id.index()].map_or(0, |o| number(o.0)).to_variant(),
            "subjects" => &subjects.to_variant(),
            "capital" => &number(nation.capital.0).to_variant(),
            "playable" => &nation.playable.to_variant(),
            "counties" => &(p.counties.iter().filter(|c| c.holder == Some(id)).count() as i64).to_variant(),
            "provinces" => &(p.provinces.iter().flatten().filter(|pr| pr.holder == Some(id)).count() as i64).to_variant(),
        }
    }

    /// A province as of the last poll: {name, holder, capital (a county), counties}; empty if it's gone.
    #[func]
    fn province(&self, p: i32) -> VarDictionary {
        let Some(Some(province)) = (p > 0).then(|| self.politics.provinces.get(p as usize - 1)).flatten() else {
            return VarDictionary::new();
        };
        let counties: PackedInt32Array = (self.politics.counties.iter().enumerate())
            .filter(|(_, c)| number(c.province.0) == p)
            .map(|(i, _)| number(i as u32))
            .collect();
        vdict! {
            "name" => &province.name.to_variant(),
            "holder" => &province.holder.map_or(0, |h| number(h.0)).to_variant(),
            "capital" => &number(province.capital.0).to_variant(),
            "counties" => &counties.to_variant(),
        }
    }

    /// A county as of the last poll: {id, name, holder, province, terrain, people (who lives there, where no state
    /// holds it), pop, towns ([{name, pop, port}], the leading town first), landmarks}; empty if there's no such
    /// county.
    #[func]
    fn county(&self, c: i32) -> VarDictionary {
        let Some(world) = &self.world else { return VarDictionary::new() };
        let Some((county, state)) = (c > 0)
            .then(|| world.content.counties.get(c as usize - 1).zip(self.politics.counties.get(c as usize - 1)))
            .flatten()
        else {
            return VarDictionary::new();
        };
        let towns: Array<VarDictionary> = county
            .towns
            .iter()
            .map(|t| {
                let town = &world.content.towns[t.index()];
                vdict! {
                    "name" => &town.name.to_variant(),
                    "pop" => &(town.pop as i64).to_variant(),
                    "port" => &town.port.to_variant(),
                }
            })
            .collect();
        let pop: i64 = county.towns.iter().map(|t| world.content.towns[t.index()].pop as i64).sum();
        let landmarks: PackedStringArray =
            county.landmarks.iter().map(|l| GString::from(&world.content.landmarks[l.index()].name)).collect();
        vdict! {
            "id" => &county.id.to_variant(),
            "name" => &county.name.to_variant(),
            "holder" => &state.holder.map_or(0, |h| number(h.0)).to_variant(),
            "province" => &number(state.province.0).to_variant(),
            "terrain" => &format!("{:?}", county.terrain).to_lowercase().to_variant(),
            "people" => &county.people.clone().unwrap_or_default().to_variant(),
            "pop" => &pop.to_variant(),
            "towns" => &towns.to_variant(),
            "landmarks" => &landmarks.to_variant(),
        }
    }

    /// Every town, in the content's order: {names, county (its number), lon_lat (degrees), pop, port (1 for a port)}.
    #[func]
    fn towns(&self) -> VarDictionary {
        let Some(world) = &self.world else { return VarDictionary::new() };
        let towns = &world.content.towns;
        let names: PackedStringArray = towns.iter().map(|t| GString::from(&t.name)).collect();
        let county: PackedInt32Array = towns.iter().map(|t| number(t.county.0)).collect();
        let lon_lat: PackedVector2Array =
            towns.iter().map(|t| Vector2::new(t.lon_lat[0] as f32 / 1e6, t.lon_lat[1] as f32 / 1e6)).collect();
        let pop: PackedInt32Array = towns.iter().map(|t| t.pop as i32).collect();
        let port: PackedInt32Array = towns.iter().map(|t| i32::from(t.port)).collect();
        vdict! {
            "names" => &names.to_variant(),
            "county" => &county.to_variant(),
            "lon_lat" => &lon_lat.to_variant(),
            "pop" => &pop.to_variant(),
            "port" => &port.to_variant(),
        }
    }

    /// A nation's number by its content id ("ottomans"), or 0.
    #[func]
    fn nation_number(&self, id: GString) -> i32 {
        let nation = self.world.as_ref().and_then(|w| w.content.nation(&id.to_string()));
        nation.map_or(0, |n| number(n.0))
    }

    /// Queues an order for today: a dictionary with a "type" (debug_conquer, move_county, new_province,
    /// rename_province or set_province_capital) and its fields. Returns why it can't be sent, or ""; an order the sim
    /// refuses shows up in `take_messages`.
    #[func]
    fn submit(&mut self, issuer: i32, command: VarDictionary) -> GString {
        match (self.runner.as_ref(), nation_of(issuer), command_of(&command)) {
            (Some(runner), Some(issuer), Ok(command)) => {
                runner.send(Request::Submit { issuer, command });
                GString::new()
            }
            (None, ..) => GString::from("no game is running"),
            (_, None, _) => GString::from("no such nation"),
            (.., Err(e)) => GString::from(&e),
        }
    }

    /// Why an order can't be carried out now, in words for the player, or "" if it can.
    #[func]
    fn validate(&mut self, issuer: i32, command: VarDictionary) -> GString {
        let (Some(runner), Some(issuer)) = (self.runner.as_ref(), nation_of(issuer)) else {
            return GString::from("no game is running");
        };
        let command = match command_of(&command) {
            Ok(command) => command,
            Err(e) => return GString::from(&e),
        };
        match runner.ask(|reply| Request::Validate { issuer, command, reply }) {
            Some(Ok(())) => GString::new(),
            Some(Err(reason)) => GString::from(&reason),
            None => GString::from("the game has stopped"),
        }
    }

    #[func]
    fn set_days_per_second(&mut self, days: i32) {
        self.send(Request::DaysPerSecond(days.max(0) as u32));
    }

    #[func]
    fn set_paused(&mut self, paused: bool) {
        self.send(Request::Paused(paused));
    }

    /// What changed since the last poll: {holders, provinces}, each as flat pairs (county, holder, county, holder...
    /// and county, province...), oldest first.
    #[func]
    fn poll(&mut self) -> VarDictionary {
        let (mut holders, mut provinces) = (Vec::new(), Vec::new());
        let mut latest = None;
        if let Some(runner) = &self.runner {
            for update in runner.drain() {
                self.day = update.day;
                for event in update.events {
                    match event {
                        Event::CountyTaken { county, to, .. } => holders.extend([number(county.0), number(to.0)]),
                        Event::CommandRejected { reason, .. } => self.messages.push(format!("Order refused: {reason}")),
                        Event::ProvincesChanged { .. } => {}
                    }
                }
                latest = update.politics.or(latest);
            }
        }
        if let Some(now) = latest {
            for (i, (before, after)) in self.politics.counties.iter().zip(&now.counties).enumerate() {
                if before.province != after.province {
                    provinces.extend([number(i as u32), number(after.province.0)]);
                }
            }
            self.politics = now;
        }
        vdict! {
            "holders" => &PackedInt32Array::from(holders.as_slice()).to_variant(),
            "provinces" => &PackedInt32Array::from(provinces.as_slice()).to_variant(),
        }
    }

    /// Messages for the player since the last call, oldest first.
    #[func]
    fn take_messages(&mut self) -> PackedStringArray {
        std::mem::take(&mut self.messages).iter().map(GString::from).collect()
    }

    /// The sim's date as of the last poll, for example "1 Feb 1483".
    #[func]
    fn date(&self) -> GString {
        GString::from(&calendar::format(self.day))
    }

    /// The game as a save file's bytes; empty if no game is running.
    #[func]
    fn save(&self) -> PackedByteArray {
        let bytes = self.runner.as_ref().and_then(|r| r.ask(Request::Save)).unwrap_or_default();
        PackedByteArray::from(bytes.as_slice())
    }

    /// The hash of the game's state, as hex: equal hashes mean identical games.
    #[func]
    fn state_hash(&self) -> GString {
        let hash = self.runner.as_ref().and_then(|r| r.ask(Request::Hash));
        hash.map_or_else(GString::new, |h| GString::from(&portolan_sim::hash::hex(h)))
    }

    #[func]
    fn stop(&mut self) {
        self.runner = None;
    }
}

impl SimHost {
    fn run(&mut self, session: Session, world: Arc<World>, days_per_second: i32, paused: bool) {
        self.runner = None;
        self.day = session.state().day;
        self.politics = Politics::of(session.state());
        self.world = Some(world);
        self.runner = Some(Runner::start(session, days_per_second.max(0) as u32, paused));
    }

    fn send(&self, request: Request) {
        if let Some(runner) = &self.runner {
            runner.send(request);
        }
    }
}

/// GDScript's number for an id's index: one more.
fn number(index: u32) -> i32 {
    index as i32 + 1
}

fn nation_of(n: i32) -> Option<NationId> {
    (n > 0).then(|| NationId(n as u32 - 1))
}

/// An order from GDScript's dictionary.
fn command_of(d: &VarDictionary) -> Result<Command, String> {
    let field = |key: &str| d.get(&key.to_variant()).ok_or_else(|| format!("the order has no \"{key}\""));
    let int = |key: &str| field(key)?.try_to::<i64>().map_err(|_| format!("\"{key}\" isn't a number"));
    let text = |key: &str| {
        Ok::<_, String>(field(key)?.try_to::<GString>().map_err(|_| format!("\"{key}\" isn't text"))?.to_string())
    };
    // Numbered from 1, as GDScript numbers them.
    let id = |key: &str| {
        let n = int(key)?;
        u32::try_from(n - 1).map_err(|_| format!("\"{key}\" is {n}, which names nothing"))
    };
    let county = |key: &str| id(key).map(CountyId);
    let province = |key: &str| id(key).map(ProvinceId);
    match text("type")?.as_str() {
        "debug_conquer" => Ok(Command::DebugConquer { count: u32::try_from(int("count")?).unwrap_or(0) }),
        "move_county" => Ok(Command::MoveCounty { county: county("county")?, province: province("province")? }),
        "new_province" => Ok(Command::NewProvince { county: county("county")?, name: text("name")? }),
        "rename_province" => Ok(Command::RenameProvince { province: province("province")?, name: text("name")? }),
        "set_province_capital" => {
            Ok(Command::SetProvinceCapital { province: province("province")?, county: county("county")? })
        }
        other => Err(format!("no such order: \"{other}\"")),
    }
}

/// Builds the map's meshes from a shapes file (crates/mapmesh) for map/world_map.gd to turn into ArrayMeshes.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct MapMeshes;

#[godot_api]
impl MapMeshes {
    /// One dictionary per tile with rivers: {tile, positions, custom (per vertex: the push direction, the river's
    /// stroke weight, 0), indices}. Empty if the file can't be read.
    #[func]
    fn rivers(bytes: PackedByteArray, map_width: f32, tile_size: f32) -> Array<VarDictionary> {
        let rivers = match portolan_mapmesh::parse_rivers(bytes.as_slice()) {
            Ok(rivers) => rivers,
            Err(e) => {
                godot_error!("rivers: {e}");
                return Array::new();
            }
        };
        let mut out = Array::new();
        for (tile, mesh) in portolan_mapmesh::build_rivers(&rivers, map_width, tile_size) {
            let positions: PackedVector3Array = mesh.positions.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
            let indices: PackedInt32Array = mesh.indices.iter().map(|&i| i as i32).collect();
            out.push(&vdict! {
                "tile" => &(tile as i64).to_variant(),
                "positions" => &positions.to_variant(),
                "custom" => &PackedFloat32Array::from(mesh.custom.as_slice()).to_variant(),
                "indices" => &indices.to_variant(),
            });
        }
        out
    }

    /// A `size` x `size` RGBA8 tile of four independent noises that repeat across its edges, for the terrain.
    #[func]
    fn noise(size: i32, seed: i32) -> PackedByteArray {
        PackedByteArray::from(portolan_mapmesh::tiling_noise(size.max(1) as usize, seed as u32).as_slice())
    }

    /// One dictionary per tile and kind of mesh: {tile, kind ("fills", "lakes" or "lines"), positions, custom (per
    /// vertex: 1 float for fills, none for lakes, 4 for lines), indices}. Empty if the file can't be read.
    #[func]
    fn build(shapes: PackedByteArray, map_width: f32, tile_size: f32) -> Array<VarDictionary> {
        let shapes = match portolan_mapmesh::parse(shapes.as_slice()) {
            Ok(shapes) => shapes,
            Err(e) => {
                godot_error!("map shapes: {e}");
                return Array::new();
            }
        };
        let mut out = Array::new();
        for tile in portolan_mapmesh::build(&shapes, map_width, tile_size) {
            for (kind, mesh) in [("fills", &tile.fills), ("lakes", &tile.lakes), ("lines", &tile.lines)] {
                if mesh.is_empty() {
                    continue;
                }
                let positions: PackedVector3Array =
                    mesh.positions.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
                let indices: PackedInt32Array = mesh.indices.iter().map(|&i| i as i32).collect();
                out.push(&vdict! {
                    "tile" => &(tile.index as i64).to_variant(),
                    "kind" => &kind.to_variant(),
                    "positions" => &positions.to_variant(),
                    "custom" => &PackedFloat32Array::from(mesh.custom.as_slice()).to_variant(),
                    "indices" => &indices.to_variant(),
                });
            }
        }
        out
    }
}

/// The terrain's heights (crates/mapmesh), for map/terrain.gd: the texture's data, and the ground under a point or a
/// ray, as the terrain shader draws it.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct Heights {
    field: Option<portolan_mapmesh::HeightField>,
}

#[godot_api]
impl Heights {
    /// Reads data/terrain/height.i16.zst after zstd. Returns what went wrong, or "".
    #[func]
    fn load(&mut self, bytes: PackedByteArray, width: i32, height: i32) -> GString {
        match portolan_mapmesh::HeightField::from_row_deltas(bytes.as_slice(), width as usize, height as usize) {
            Ok(field) => {
                self.field = Some(field);
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// The heights as half floats, for an Image of FORMAT_RH.
    #[func]
    fn half_floats(&self) -> PackedByteArray {
        self.field.as_ref().map(|f| PackedByteArray::from(f.half_floats().as_slice())).unwrap_or_default()
    }

    /// The ground's height in metres at a point of the map, never below sea level.
    #[func]
    fn surface_at(&self, x: f32, y: f32) -> f32 {
        self.field.as_ref().map_or(0.0, |f| f.surface_at(x, y))
    }

    /// The portolan chart's hill symbols about `spacing` map pixels apart (crates/mapmesh's hills), north to south:
    /// x, y, size (map pixels) and which drawing (0 to 2), four floats a hill.
    #[func]
    fn hills(&self, spacing: f32, seed: i32) -> PackedFloat32Array {
        let Some(field) = &self.field else { return PackedFloat32Array::new() };
        portolan_mapmesh::hills(field, spacing, seed as u32)
            .iter()
            .flat_map(|h| [h.at[0], h.at[1], h.size, h.variant as f32])
            .collect()
    }

    /// Where a ray first meets the ground drawn `scale` world units a metre high, or null.
    #[func]
    fn raycast(&self, origin: Vector3, dir: Vector3, scale: f32) -> Variant {
        let hit =
            self.field.as_ref().and_then(|f| f.raycast([origin.x, origin.y, origin.z], [dir.x, dir.y, dir.z], scale));
        hit.map_or_else(Variant::nil, |[x, y, z]| Vector3::new(x, y, z).to_variant())
    }
}

/// Where names go on the map (crates/mapmesh's labels), for map/names.gd: placed at once, or on a thread of their own
/// so a batch of conquests doesn't stall a frame.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct MapLabels {
    map: Option<Arc<portolan_mapmesh::LabelMap>>,
    coast: Option<portolan_mapmesh::CoastField>,
    /// Where placements running on their threads report.
    done: Option<(mpsc::Sender<Placed>, mpsc::Receiver<Placed>)>,
    running: usize,
}

#[godot_api]
impl MapLabels {
    /// Reads the coast field (coast.r8.zst after zstd) for placing ports' names. Returns what went wrong, or "".
    #[func]
    fn load_coast(&mut self, bytes: PackedByteArray, width: i32, height: i32, zero: f32, steps: f32) -> GString {
        match portolan_mapmesh::CoastField::new(bytes.to_vec(), width as usize, height as usize, zero, steps) {
            Ok(coast) => {
                self.coast = Some(coast);
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// Names for as many ports as fit with letters `letters` map pixels high, the weightiest first (crates/mapmesh's
    /// ports): [{port (its index), origin, axis, length}], in map pixels. `lengths` are the names' lengths in letter
    /// heights.
    #[func]
    fn ports(
        &self,
        at: PackedVector2Array,
        lengths: PackedFloat32Array,
        weights: PackedFloat32Array,
        letters: f32,
    ) -> Array<VarDictionary> {
        let Some(coast) = &self.coast else { return Array::new() };
        let ports: Vec<portolan_mapmesh::Port> = (at.as_slice().iter().zip(lengths.as_slice()).zip(weights.as_slice()))
            .map(|((p, &length), &weight)| portolan_mapmesh::Port { at: [p.x, p.y], length, weight })
            .collect();
        coast
            .place(&ports, letters)
            .iter()
            .map(|n| {
                vdict! {
                    "port" => &(n.port as i64).to_variant(),
                    "origin" => &Vector2::new(n.origin[0], n.origin[1]).to_variant(),
                    "axis" => &Vector2::new(n.axis[0], n.axis[1]).to_variant(),
                    "length" => &n.length.to_variant(),
                }
            })
            .collect()
    }

    /// Reads the county image (county_ids.rg8.zst after zstd). Returns what went wrong, or "".
    #[func]
    fn load(&mut self, ids: PackedByteArray, width: i32, height: i32, counties: i32) -> GString {
        match portolan_mapmesh::LabelMap::new(ids.as_slice(), width as usize, height as usize, counties as usize) {
            Ok(map) => {
                self.map = Some(Arc::new(map));
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// A curve for each group in `wanted` that has land, where `group_of[n - 1]` is county n's group (0 for none):
    /// [{group, origin, axis, bend, slope, length, thickness}], in map pixels; the curve's point at t (-length / 2 to
    /// length / 2) is origin + axis t + across (bend t² + slope t), with across = (-axis.y, axis.x).
    #[func]
    fn place(&self, group_of: PackedInt32Array, wanted: PackedInt32Array) -> Array<VarDictionary> {
        let Some(map) = &self.map else { return Array::new() };
        labels_to_godot(&map.place(&groups_of(&group_of), &numbers(&wanted)))
    }

    /// As `place`, on a thread of its own; `take` hands the result back with `tag`.
    #[func]
    fn request(&mut self, tag: i64, group_of: PackedInt32Array, wanted: PackedInt32Array) {
        let Some(map) = &self.map else { return };
        let (send, _) = self.done.get_or_insert_with(mpsc::channel);
        let (send, map, groups, wanted) = (send.clone(), Arc::clone(map), groups_of(&group_of), numbers(&wanted));
        self.running += 1;
        std::thread::spawn(move || {
            let _ = send.send((tag, map.place(&groups, &wanted)));
        });
    }

    /// The placements finished since the last call: [{tag, labels}], labels as `place` gives them.
    #[func]
    fn take(&mut self) -> Array<VarDictionary> {
        let Some((_, receive)) = &self.done else { return Array::new() };
        let finished: Vec<_> = receive.try_iter().collect();
        self.running -= finished.len();
        finished
            .iter()
            .map(|(tag, labels)| vdict! { "tag" => &tag.to_variant(), "labels" => &labels_to_godot(labels).to_variant() })
            .collect()
    }

    /// Whether placements are still running.
    #[func]
    fn busy(&self) -> bool {
        self.running > 0
    }
}

/// A finished placement: the tag it was asked with, and its labels.
type Placed = (i64, Vec<portolan_mapmesh::Label>);

fn groups_of(group_of: &PackedInt32Array) -> Vec<u32> {
    std::iter::once(0).chain(group_of.as_slice().iter().map(|&g| g.max(0) as u32)).collect()
}

fn numbers(list: &PackedInt32Array) -> Vec<u32> {
    list.as_slice().iter().map(|&g| g.max(0) as u32).collect()
}

fn labels_to_godot(labels: &[portolan_mapmesh::Label]) -> Array<VarDictionary> {
    labels
        .iter()
        .map(|l| {
            vdict! {
                "group" => &(l.group as i64).to_variant(),
                "origin" => &Vector2::new(l.origin[0], l.origin[1]).to_variant(),
                "axis" => &Vector2::new(l.axis[0], l.axis[1]).to_variant(),
                "bend" => &l.bend.to_variant(),
                "slope" => &l.slope.to_variant(),
                "length" => &l.length.to_variant(),
                "thickness" => &l.thickness.to_variant(),
            }
        })
        .collect()
}
