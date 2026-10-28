//! The map's meshes, built from the shapes `scripts/map/export.ts` writes (one file per detail level): county fills,
//! lakes, and lines along county borders, coasts and lake shores, cut into square tiles of the map so the camera
//! draws only what it sees. Coordinates are the map image's pixels, x east and y south, laid on the plane y = 0 as
//! (x, 0, y). Also the terrain's heights (`heights.rs`) and where names go (`labels.rs`). No Godot in here.

mod build;
mod heights;
mod labels;
mod shapes;

pub use build::{Mesh, Tile, build};
pub use heights::{HeightField, f16_bits};
pub use labels::{Label, LabelMap};
pub use shapes::{Shape, Shapes, parse};
