//! The map's meshes, built from the shapes `scripts/map/export.ts` writes (one file per detail level): county fills,
//! lakes, lines along county borders, coasts and lake shores, and the bands along the borders (`bands.rs`), cut into square tiles of the map so the camera
//! draws only what it sees. Coordinates are the map image's pixels, x east and y south, laid on the plane y = 0 as
//! (x, 0, y). Also the rivers (`rivers.rs`), the terrain's heights (`heights.rs`), the tiling noise its patterns use
//! (`noise.rs`), where names go (`labels.rs`), and where the portolan chart writes its ports' names (`ports.rs`) and
//! draws its mountains (`hills.rs`). No Godot in here.

mod bands;
mod build;
mod built;
mod city;
mod coast;
mod flats;
mod heights;
mod hills;
mod labels;
mod noise;
mod places;
mod ports;
mod rivers;
mod roads;
mod shapes;
mod sizes;
mod water;

pub use build::{Mesh, Shore, Tile, borders, build, shores, smooth_borders};
pub use built::share as built_share;
pub use city::miller_lat_lon;
pub use city::{
    City, Geometry as CityGeometry, Ground as CityGround, LOMBARD, Link as CityLink, Neighbor as CityNeighbor,
    Site as CitySite, Stretch as RoadStretch, Tree as CityTree, VENETIAN, VENICE, Wet, city, houses_built,
    venice_mainland,
};
pub use coast::coast_detail;
pub use flats::{FLAT_PER_PX, Flat, Flats, flat as town_flat};
pub use heights::{HeightField, f16_bits};
pub use hills::{Hill, hills};
pub use labels::{Label, LabelMap};
pub use noise::tiling_noise;
pub use places::{
    EVIDENCE_BURINGH, EVIDENCE_COMMUNE, EVIDENCE_HAND, EVIDENCE_MOVED, EVIDENCE_PLACED, EVIDENCE_SEE, PLACE_TOWN,
    PLACE_VILLAGE, Place, PlaceCounty, Places, WALLS_UNKNOWN, parse_places,
};
pub use ports::{CoastField, Port, PortName};
pub use rivers::{River, RiverBand, build_rivers, parse_rivers, river_bands};
pub use roads::{
    GreatRoad, Network as RoadNetwork, Road, Seat as RoadSeat, VILLAGE_CUT_OFF, VILLAGE_IN_TOWN, VILLAGE_JOINED,
    VILLAGE_ON_WATER, VILLAGE_OUTSIDE, lay as lay_roads, network as road_network, parse_great_roads,
    reach as town_reach, seat_reach,
};
pub use shapes::{Shape, Shapes, parse};
pub use sizes::{DENSITY, TownSize, town_size};
