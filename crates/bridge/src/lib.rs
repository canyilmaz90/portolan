//! The bridge Godot loads (a GDExtension): `SimHost` starts the sim on its own thread and hands its changes to
//! GDScript. No game rule lives here.

mod runner;

use godot::prelude::*;
use portolan_sim::{calendar, stub::World};
use runner::{Command, Runner};

struct Portolan;

#[gdextension]
unsafe impl ExtensionLibrary for Portolan {}

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct SimHost {
    runner: Option<Runner>,
    day: u32,
}

#[godot_api]
impl SimHost {
    /// Starts the sim with each county's holder (county 1 first; 0 is no one) and the number of holders.
    #[func]
    fn start(&mut self, holders: PackedInt32Array, holder_count: i32, seed: i64, days_per_second: i32) {
        let holders = holders.as_slice().iter().map(|&h| h as u16).collect();
        let world = World::new(holders, holder_count as u16, seed as u64);
        self.day = 0;
        self.runner = Some(Runner::start(world, days_per_second.max(0) as u32));
    }

    #[func]
    fn set_days_per_second(&mut self, days: i32) {
        self.send(Command::DaysPerSecond(days.max(0) as u32));
    }

    #[func]
    fn set_paused(&mut self, paused: bool) {
        self.send(Command::Paused(paused));
    }

    /// Hands `count` random counties to random holders at once.
    #[func]
    fn conquer(&mut self, count: i32) {
        self.send(Command::Conquer(count.max(0) as usize));
    }

    /// The counties that changed hands since the last poll, as flat pairs: county, holder, county, holder...
    #[func]
    fn poll(&mut self) -> PackedInt32Array {
        let mut flat = Vec::new();
        if let Some(runner) = &self.runner {
            for update in runner.drain() {
                self.day = update.day;
                flat.extend(update.changes.iter().flat_map(|c| [c.county as i32, c.holder as i32]));
            }
        }
        PackedInt32Array::from(flat.as_slice())
    }

    /// The sim's date as of the last poll, for example "1 Feb 1483".
    #[func]
    fn date(&self) -> GString {
        GString::from(&calendar::format(self.day))
    }

    #[func]
    fn stop(&mut self) {
        self.runner = None;
    }
}

impl SimHost {
    fn send(&self, command: Command) {
        if let Some(runner) = &self.runner {
            runner.send(command);
        }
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
