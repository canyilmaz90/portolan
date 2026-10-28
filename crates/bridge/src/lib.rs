//! The bridge Godot loads (a GDExtension): `SimHost` runs a game on its own thread, takes orders in and hands the
//! day's changes to GDScript. No game rule lives here.
//!
//! GDScript numbers counties, nations and provinces from 1, as the map does: 0 is water, no one or none.

mod runner;

use std::sync::Arc;

use godot::prelude::*;
use portolan_sim::calendar;
use portolan_sim::command::Command;
use portolan_sim::content::{Content, World};
use portolan_sim::event::Event;
use portolan_sim::ids::{CountyId, NationId, ProvinceId};
use portolan_sim::session::Session;
use runner::{Request, Runner};

struct Portolan;

#[gdextension]
unsafe impl ExtensionLibrary for Portolan {}

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct SimHost {
    runner: Option<Runner>,
    world: Option<Arc<World>>,
    day: u32,
    /// Each county's holder as GDScript numbers it, as of the last poll.
    holders: Vec<i32>,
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

    /// Each county's holder as of the last poll, county 1 first.
    #[func]
    fn holders(&self) -> PackedInt32Array {
        PackedInt32Array::from(self.holders.as_slice())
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

    /// The counties that changed hands since the last poll, as flat pairs: county, holder, county, holder...
    #[func]
    fn poll(&mut self) -> PackedInt32Array {
        let mut flat = Vec::new();
        let Some(runner) = &self.runner else {
            return PackedInt32Array::new();
        };
        for update in runner.drain() {
            self.day = update.day;
            for event in update.events {
                match event {
                    Event::CountyTaken { county, to, .. } => {
                        self.holders[county.index()] = number(to.0);
                        flat.extend([number(county.0), number(to.0)]);
                    }
                    Event::CommandRejected { reason, .. } => self.messages.push(format!("Order refused: {reason}")),
                    Event::ProvincesChanged { .. } => {}
                }
            }
        }
        PackedInt32Array::from(flat.as_slice())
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
        self.holders = session.state().counties.iter().map(|c| c.holder.map_or(0, |h| number(h.0))).collect();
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
