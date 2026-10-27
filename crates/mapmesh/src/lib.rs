//! The map's meshes, built from the shapes `scripts/map/export.ts` writes (one file per detail level): county fills,
//! lakes, and lines along county borders, coasts and lake shores, cut into square tiles of the map so the camera
//! draws only what it sees. Coordinates are the map image's pixels, x east and y south, laid on the plane y = 0 as
//! (x, 0, y). No Godot in here.

mod build;
mod shapes;

pub use build::{Mesh, Tile, build};
pub use shapes::{Shape, Shapes, parse};
