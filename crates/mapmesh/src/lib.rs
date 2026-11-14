//! The map's meshes, built from the shapes `scripts/map/export.ts` writes (one file per detail level): county fills,
//! lakes, lines along county borders, coasts and lake shores, and the bands along the borders (`bands.rs`), cut into square tiles of the map so the camera
//! draws only what it sees. Coordinates are the map image's pixels, x east and y south, laid on the plane y = 0 as
//! (x, 0, y). Also the rivers (`rivers.rs`), the terrain's heights (`heights.rs`), the tiling noise its patterns use
//! (`noise.rs`), where names go (`labels.rs`), and where the portolan chart writes its ports' names (`ports.rs`) and
//! draws its mountains (`hills.rs`). No Godot in here.

mod bands;
mod build;
mod heights;
mod hills;
mod labels;
mod noise;
mod ports;
mod rivers;
mod shapes;
mod towns;
mod water;

pub use build::{Mesh, Shore, Tile, borders, build, shores, smooth_borders};
pub use heights::{HeightField, f16_bits};
pub use hills::{Hill, hills};
pub use labels::{Label, LabelMap};
pub use noise::tiling_noise;
pub use ports::{CoastField, Port, PortName};
pub use rivers::{River, build_rivers, parse_rivers};
pub use shapes::{Shape, Shapes, parse};
pub use towns::{Ground as TownGround, Kind as TownKind, Piece as TownPiece, Site as TownSite, Town, buildings, town};
