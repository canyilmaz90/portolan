//! A great port city as it stands on its shore, after the bird's-eye views of the age (the view of Genoa in 1481
//! that hangs in its sea museum, Braun and Hogenberg's city books): not houses set out on the ground but a town's
//! own fabric and the country it lives on, drawn as one mesh.
//!
//! - **The lie of the town.** The shore by the seat is traced and smoothed into a base line; the town is laid out
//!   along it and inland from it, so its streets run with the shore and up from it, and it bends where its bay
//!   bends. Its outline is its own: deeper here, shallower there, blunt at one end and thin at the other, with a
//!   quarter that bulges out.
//! - **The fabric.** Rows of blocks between streets that follow the shore, each block of houses wall to wall around
//!   a courtyard (or back to back where it is shallow), cut by lanes, and by a few wider streets that run from the
//!   waterfront up to the gates. Every house is its own: its frontage, its height (the tall ones by the harbor and
//!   in the middle), its plaster and its roof. The row on the harbor stands over an arcade. Nobles' towers and
//!   palaces stand among them.
//! - **What a city has**, each in its own precinct that the blocks make way for: the cathedral (a cross under a
//!   dome, striped marble, its bell tower and baptistery on its square), the palace around its court with its tall
//!   tower, the citadel on the highest ground at the town's back (greater in a greater city), the market square with
//!   its loggia, stalls and fountain, friaries around their cloisters, a domed church, parish churches, monuments
//!   on the squares, the arsenal's sheds on the waterfront.
//! - **The harbor.** A stone quay along the true shore, piers out from it, a mole curving around the roadstead with
//!   a light at its end, a great lighthouse on the far point, and the ships: carracks at anchor, galleys at the
//!   piers, boats along the quay.
//! - **Walls.** From the water, around the town's back, to the water again: straight stretches of a thick curtain
//!   from tower to tower, turning at each, with a walk behind its battlements; great towers whose crowns stand out
//!   over their shafts; a gatehouse between two towers where each street leaves. Open yards and gardens lie between
//!   the houses and the walls.
//! - **Roads.** One around the walls, outside them, by every gate. From it the great roads, which join the great
//!   cities (each to those no other great city stands between) through the towns on their way; a lesser town hangs
//!   on them by a road of its own. Each finds its way over the land as roads did (along the coast, up a valley and
//!   over its lowest pass, slanting up the slopes, round rough ground, onto a road already trodden where one goes
//!   its way, parting from it at a fork); roads and lanes to the villages.
//! - **Suburbs**, grown along the roads: houses facing the walls along the road around them; a market before the
//!   busiest gate; streets of houses wall to wall along each main road, thinning out, their gardens in strips behind,
//!   lanes back between them to a second row; inns, suburb churches, a friary, a ropewalk, nobles' villas in walled
//!   gardens (out along the roads too, the greatest with their towers, a track to each gate), a
//!   green common and kitchen gardens.
//! - **The country** (`country`). Beyond the suburbs the land is cleared and farmed, laid last between every way the
//!   town has: fields close to rectangles fronting the ways, behind the rivers' water meadows, along the contour on
//!   the slopes, its farmsteads by the lanes with their tracks, crops, pasture and olive-grove meadows,
//!   thinning raggedly into the wild; the villages a way off, each with its church among its own fields; windmills
//!   on the rises.
//!
//! Nothing is built on water or on ground too steep. The walled town keeps to its county; its suburbs, villages and
//! fields go on into a neighbor's along its main roads where that neighbor's seat is the first town a road leads to
//! (so it grows toward this town too), as far as their meeting (each its share of the way by its size). All of it comes from the site and
//! its seed, so a city is the same every time.

use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

use crate::heights::HeightField;

/// What a face is made of, in a vertex's color's alpha (tenths): the shader gives each its surface (a photograph
/// of plaster, masonry, tiles, planks or brick, tinted by the face's color) and draws windows by bay and storey on
/// plaster (over an arcade at the street on ARCADE), tall windows on striped marble and brick, and cuts merlons
/// out of a battlement's top (where v runs past 1).
pub const PLASTER: f32 = 0.0;
pub const STONE: f32 = 0.1;
pub const ROOF: f32 = 0.2;
pub const BATTLEMENT: f32 = 0.3;
pub const PLAIN: f32 = 0.4;
pub const STRIPED: f32 = 0.5;
pub const ARCADE: f32 = 0.6;
pub const WOOD: f32 = 0.7;
pub const BRICK: f32 = 0.8;
pub const LEAD: f32 = 0.9;
/// What the ground is, likewise: streets' cobbles, a square's paving, a field (its furrows along u), grass, a
/// road, the town's own earth (trodden where its mark is 0, green where it is 1).
pub const COBBLE: f32 = 0.0;
pub const PAVED: f32 = 0.1;
pub const PLOT: f32 = 0.2;
pub const GRASS: f32 = 0.3;
pub const ROAD: f32 = 0.4;
pub const EARTH: f32 = 0.5;
pub const CANAL: f32 = 0.6;
/// A field's kind, in its mark: sown in furrows, meadow (an olive-grove meadow too), or rows of vines.
pub const SOWN: f32 = 0.0;
pub const MEADOW: f32 = 1.0;
pub const VINES: f32 = 2.0;

/// A vertex's mark (its foot's fourth number) on a run of houses drawn as one (`City::far`).
const ROW: f32 = 0.25;
/// A town's own water as the rivers' (river.gdshader's clear_river), as it looks: its brooks, mill flumes and
/// fountains, running; and its moats and canals, still, a little darker and siltier (toward its silty_river).
const RUNNING_WATER: (f32, f32, f32) = (0.27, 0.43, 0.45);
const STILL_WATER: (f32, f32, f32) = (0.27, 0.39, 0.38);
/// Map pixels a window bay and a storey: what the plaster's u and v count.
const BAY: f32 = 0.034;
const STOREY: f32 = 0.036;
/// How far from the water (map pixels) the nearest house stands: the quay and the waterfront street lie between.
const WATERFRONT: f32 = 0.13;
/// How far beyond the walls (map pixels) the suburbs reach before the fields begin.
const SUBURBS: f32 = 1.4;
/// How far outside the walls (map pixels) the road around them runs: past their towers and their ditch.
const RING: f32 = 0.27;
/// How far from a road joining it to a neighbor a town may grow into the neighbor's county.
const ALONG: f32 = 2.2;
/// Metres per map pixel of slope nothing is built on.
const GRADE_MOST: f32 = 1500.0;
/// Map pixels a furrow of a field, and a merlon of a great wall (as high as it is wide, with as wide a gap).
const FURROW: f32 = 0.028;
/// How far in from a field's edge the distance to it is known exactly (`Geometry::plot`).
const BAND: f32 = 0.03;
const MERLON: f32 = 0.042;

/// Lead as it covered the domes and spires that had it in 1490 (Venice's San Marco, Padua's Santo, Siena's and
/// Pisa's cathedrals): a dull, warm mid-grey (a cooler grey read blue under the sky's light), never the green of
/// copper (the user, 2 December: "There are blue domed churches all over the Italy in our game, but it seems not in
/// the Catena").
const LEAD_GREY: Rgb = [0.33, 0.29, 0.24];

/// How much finer than the town's own measure an inland town's houses, lots, lanes and streets are drawn (P-58; the
/// user, 1 December: "the buildings must be smaller and denser inside the town"): a house's front some 25 to 50
/// metres as drawn (5 to 8 in life), its lanes some 25 metres across (3 to 6), so that the town within its walls,
/// drawn about one and a half times its true size, holds ten times the houses it did, wall to wall, as Braun and
/// Hogenberg and the Catena view of Florence show them.
pub(crate) const FINE: f32 = 0.3;
/// The same for its great buildings and their squares, which shrink less, so that the cathedral, the palace and the
/// friaries rise over a sea of small roofs as in the period views (the Duomo some 1.5 times its 153 metres).
pub(crate) const GRAND: f32 = 0.55;
/// The same for its walls, towers and gates, across and up: still the strong line round the town they were, their
/// curtain some 40 metres thick and 60 high as drawn (6 and 12 in life), as high as the houses inside, their towers
/// above them twice that.
pub(crate) const WALLED: f32 = 0.45;
pub(crate) const WALLED_HIGH: f32 = 0.26;
/// How big a tree stands by the finer houses (in a court, a garden, a churchyard), as its common size: a tree is
/// not drawn as much larger than life as the houses were, but no smaller than the woods' own trees allow.
const TREE_FINE: f32 = 0.5;

/// A town to build: its seat (map pixels), its county's number, its people, its seed and its walls as the sim has
/// them (0 none, 1 a town's, 2 and up stone); the network's roads that leave it (`crate::roads`), and the stretches
/// of the network drawn near it (beyond the towns' circles: its links' too, as they run on).
#[derive(Clone, Debug)]
pub struct Site {
    pub at: [f32; 2],
    pub county: u16,
    pub pop: u32,
    pub seed: u32,
    pub walls: u8,
    pub links: Vec<Link>,
    pub roads: Vec<Stretch>,
    /// The other seats around it, whose towns it shares the land between with.
    pub near: Vec<Neighbor>,
    /// Its region's style: `LIGURIAN` (plaster by the sea, as Genoa), `LOMBARD` (the Po plain's brick), `TUSCAN`
    /// (golden stone, striped marble), `ROMAN` (brick and tufa), `SOUTHERN` (pale tuff and limestone).
    pub style: u8,
    /// Landmarks of its own: `FLORENCE`'s dome, `PISA`'s leaning tower, `ROME`'s ancient walls about its fields and
    /// ruins, `NAPLES`' castle on its harbor; `VENICE` is a city on its lagoon (`venice`); 0 for none.
    pub special: u8,
    /// A port's haven as history knew it (`HAVENS`: 1 an inlet closed by its chain, 2 a bay behind one mole, 3 two
    /// moles round a basin, 4 a river's mouth between piers, 5 an open beach); 0 to read it from its coast.
    pub haven: u8,
    /// True for a small town of `places.bin`; false for a county seat.
    pub is_town: bool,
    /// Road handoff circle radius in layout units (`roads::Network::circles`); if `<= 0.0`, defaults to `roads::reach`.
    pub circle: f32,
    /// Historical evidence bits from `places.bin` (`EVIDENCE_*`), 0 for seats.
    pub evidence: u8,
}

pub const LIGURIAN: u8 = 1;
pub const LOMBARD: u8 = 2;
pub const TUSCAN: u8 = 3;
pub const ROMAN: u8 = 4;
pub const SOUTHERN: u8 = 5;
pub const FLORENCE: u8 = 1;
pub const PISA: u8 = 2;
pub const ROME: u8 = 3;
pub const NAPLES: u8 = 4;
pub const VENICE: u8 = 5;
/// Venice's own style: its plaster over brick, Istrian stone, brick campanili; its ground laid on the water.
pub const VENETIAN: u8 = 6;

mod country;
mod harbour;
mod inland;
mod named;
mod venice;
pub use venice::mainland as venice_mainland;

/// A road of the network that leaves a town: its points (map pixels) from the town's middle outward, the town at its
/// far end, and its rank (`MAESTRA` or `STRADA`).
#[derive(Clone, Debug)]
pub struct Link {
    pub points: Vec<[f32; 2]>,
    pub other: Option<Neighbor>,
    pub rank: u8,
}

/// A town a road leads to: where its seat is (map pixels), its people, its county's number, and whether it is a
/// county seat (`true`) or a small town of `places.bin` (`false`).
#[derive(Clone, Debug)]
pub struct Neighbor {
    pub at: [f32; 2],
    pub pop: f32,
    pub county: u16,
    pub is_seat: bool,
}

/// How far a town of `pop` reaches along its shore each way from its middle (or across, inland), in the layout's
/// units.
pub(crate) fn town_half(pop: f32) -> f32 {
    (0.36 * (pop / 1000.0).sqrt()).clamp(1.3, 3.4)
}

/// Walled radius of a small town of `places.bin` (layout units): varies smoothly from 0.32 (1,000 people) to 0.92
/// (16,000 people), meeting the smallest seats seamlessly so town sizes read along a believable spread.
pub fn small_walled(pop: f32) -> f32 {
    (0.20 * (pop / 1000.0).sqrt() + 0.12).clamp(0.32, 3.8)
}

/// Effective walled radius of a seat or small town (layout units), used to partition territory without cutting any
/// town's walls.
pub(crate) fn walled_radius(pop: f32, is_seat: bool) -> f32 {
    if is_seat { (0.21 * (pop / 1000.0).sqrt()).clamp(0.55, 3.8) } else { small_walled(pop) }
}

/// A way laid on the land: its middle line (layout units), half its width, and its rank.
#[derive(Clone, Debug)]
pub(crate) struct Way {
    pub line: Vec<P2>,
    pub half: f32,
    pub rank: u8,
}

/// The ranks of the ways, by the names of the time (the statutes of the Italian communes, Sereni's history of the
/// agrarian landscape): the strada maestra (the great road between great cities, the Roman consular roads still in
/// use), the strada (a town's road to the next), the via vicinale (the villages' lanes, kept by their neighbours), the
/// carraia (a cart track to a farm or across the fields) and the sentiero (a footpath to a house). Their half widths
/// in the layout's units (one some 340 metres of the towns' measure; drawn two to three times their true width so
/// they read on the map: about 23, 16, 9.5, 5.4 and 3 metres across against the true 6 to 8, 4 to 5, 3, 2.4 and 1,
/// the ratios of the Roman and communal road classes).
pub(crate) const MAESTRA: u8 = 0;
pub(crate) const STRADA: u8 = 1;
pub(crate) const VICINALE: u8 = 2;
pub(crate) const CARRAIA: u8 = 3;
pub(crate) const SENTIERO: u8 = 4;
pub(crate) const HALF_WIDE: [f32; 5] = [0.034, 0.024, 0.014, 0.008, 0.0045];

/// A stretch of the network's roads as it is drawn (map pixels), with its rank: what a town sees of the roads about
/// it that don't leave it.
#[derive(Clone, Debug)]
pub struct Stretch {
    pub points: Vec<[f32; 2]>,
    pub rank: u8,
}

/// The map a city stands on: the county image (two bytes a pixel, little-endian; 0 is water), the coast field (a
/// byte a pixel: `zero` + `steps` x the signed distance to the shore, positive on land), the heights (how steep the
/// land is, where the roads go) and the relief (the ground as it is raised, terrain.gdshaderinc's `ground_height`:
/// what stands is stood on it).
pub struct Ground<'a> {
    pub width: usize,
    pub height: usize,
    pub ids: &'a [u8],
    pub coast: &'a [u8],
    pub zero: f32,
    pub steps: f32,
    pub heights: &'a HeightField,
    pub relief: &'a HeightField,
    /// The city is drawn `scale` times the size it is laid out at, about `anchor` (its seat): the layout's lengths
    /// (a house's front, a street's width) are in its own measure, and the map is read through it.
    pub anchor: [f32; 2],
    pub scale: f32,
    /// Where the rivers run, if they are known.
    pub wet: Option<&'a Wet>,
}

/// A point of a river, the way it runs there, and how far its water reaches from it.
type RiverAt = ([f32; 2], [f32; 2], f32);

/// Where the rivers run as they are drawn (`crate::rivers::river_bands`), on a fine grid over part of the map, for
/// what stands to keep off them and roads to cross them where they must, on bridges.
pub struct Wet {
    low: [f32; 2],
    columns: usize,
    rows: usize,
    bits: Vec<u64>,
    /// The water itself as it is drawn (its meandering course, its half width either side, and its bank), within
    /// the reach `bits` marks.
    water: Vec<u64>,
    bands: Vec<crate::rivers::RiverBand>,
}

impl Wet {
    const CELL: f32 = 0.02;

    /// The rivers' `bands` from `low` to `high` (map pixels).
    pub fn new(bands: Vec<crate::rivers::RiverBand>, low: [f32; 2], high: [f32; 2]) -> Self {
        let columns = ((high[0] - low[0]) / Self::CELL).ceil().max(1.0) as usize;
        let rows = ((high[1] - low[1]) / Self::CELL).ceil().max(1.0) as usize;
        let empty = vec![0; (columns * rows).div_ceil(64)];
        let mut wet = Self { low, columns, rows, bits: empty.clone(), water: empty, bands: Vec::new() };
        for band in &bands {
            for k in 0..band.points.len().saturating_sub(1) {
                let (a, b) = (band.points[k], band.points[k + 1]);
                let long = length(sub(b, a));
                let steps = (long / 0.02).ceil().max(1.0) as usize;
                for j in 0..=steps {
                    let f = j as f32 / steps as f32;
                    let reach = band.reach[k] + (band.reach[k + 1] - band.reach[k]) * f;
                    wet.stamp(lerp(a, b, f), reach, false);
                }
                // The course meanders a little more finely than the reach's stamps.
                let steps = (long / 0.01).ceil().max(1.0) as usize;
                for j in 0..=steps {
                    let (at, half) = band.course(k, j as f32 / steps as f32);
                    wet.stamp(at, half + Self::BANK, true);
                }
            }
        }
        wet.bands = bands;
        wet
    }

    /// How far past its water a river's bank keeps houses and walls off (map pixels).
    const BANK: f32 = 0.012;

    fn stamp(&mut self, p: [f32; 2], reach: f32, water: bool) {
        let r = (reach / Self::CELL).ceil() as i64;
        let (ci, cj) = (((p[0] - self.low[0]) / Self::CELL) as i64, ((p[1] - self.low[1]) / Self::CELL) as i64);
        for i in ci - r..=ci + r {
            for j in cj - r..=cj + r {
                let c = [self.low[0] + (i as f32 + 0.5) * Self::CELL, self.low[1] + (j as f32 + 0.5) * Self::CELL];
                if i >= 0
                    && j >= 0
                    && (i as usize) < self.columns
                    && (j as usize) < self.rows
                    && length(sub(c, p)) <= reach
                {
                    let k = j as usize * self.columns + i as usize;
                    if water {
                        self.water[k / 64] |= 1 << (k % 64);
                    } else {
                        self.bits[k / 64] |= 1 << (k % 64);
                    }
                }
            }
        }
    }

    /// Whether a river's reach (its water wherever its meanders swing it) takes in `p` (map pixels).
    pub fn wet(&self, p: [f32; 2]) -> bool {
        self.bit(&self.bits, p)
    }

    /// Whether `p` (map pixels) is in a river's water as it is drawn, or on its bank.
    pub fn water(&self, p: [f32; 2]) -> bool {
        self.bit(&self.water, p)
    }

    fn bit(&self, bits: &[u64], p: [f32; 2]) -> bool {
        let (i, j) = ((p[0] - self.low[0]) / Self::CELL, (p[1] - self.low[1]) / Self::CELL);
        if i < 0.0 || j < 0.0 || i as usize >= self.columns || j as usize >= self.rows {
            return false;
        }
        let k = j as usize * self.columns + i as usize;
        bits[k / 64] & (1 << (k % 64)) != 0
    }

    /// Where `line` (map pixels) crosses a river's course as it is drawn (its meanders: `RiverBand::course`): each
    /// crossing, the way the river runs there and its water's half width.
    fn crossings(&self, line: &[[f32; 2]]) -> Vec<RiverAt> {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in line {
            low = [low[0].min(p[0] - 1.0), low[1].min(p[1] - 1.0)];
            high = [high[0].max(p[0] + 1.0), high[1].max(p[1] + 1.0)];
        }
        let near = |p: [f32; 2]| p[0] > low[0] && p[0] < high[0] && p[1] > low[1] && p[1] < high[1];
        let mut out = Vec::new();
        for band in &self.bands {
            for k in 0..band.points.len().saturating_sub(1) {
                if !near(band.points[k]) && !near(band.points[k + 1]) {
                    continue;
                }
                let steps = (length(sub(band.points[k + 1], band.points[k])) / 0.02).ceil().max(1.0) as usize;
                let mut last = band.course(k, 0.0);
                for j in 1..=steps {
                    let next = band.course(k, j as f32 / steps as f32);
                    for pair in line.windows(2) {
                        if let Some(f) = meet(pair[0], pair[1], last.0, next.0) {
                            out.push((lerp(pair[0], pair[1], f), unit(sub(next.0, last.0)), last.1.max(next.1)));
                        }
                    }
                    last = next;
                }
            }
        }
        out
    }

    /// How far `p` (map pixels) is from the nearest river's course as it is drawn (`RiverBand::course`), of those that
    /// run within `within` map pixels of it (`f32::MAX` if none does).
    fn off_course(&self, p: [f32; 2], within: f32) -> f32 {
        let mut best = f32::MAX;
        for band in &self.bands {
            for k in 0..band.points.len().saturating_sub(1) {
                let (a, b) = (band.points[k], band.points[k + 1]);
                if away(&[a, b], p) > within {
                    continue;
                }
                let steps = (length(sub(b, a)) / 0.02).ceil().max(1.0) as usize;
                let mut last = band.course(k, 0.0).0;
                for j in 1..=steps {
                    let next = band.course(k, j as f32 / steps as f32).0;
                    best = best.min(away(&[last, next], p));
                    last = next;
                }
            }
        }
        best
    }

    /// Whether `p` (map pixels) lies within `by` times a river's half width of its course as it is drawn (some 0.7: its
    /// open water; beyond, to its half width, its shallows and muddy edge are drawn dark).
    fn in_water(&self, p: [f32; 2], by: f32) -> bool {
        for band in &self.bands {
            for k in 0..band.points.len().saturating_sub(1) {
                let (a, b) = (band.points[k], band.points[k + 1]);
                if away(&[a, b], p) > 0.5 {
                    continue;
                }
                let steps = (length(sub(b, a)) / 0.02).ceil().max(1.0) as usize;
                let mut last = band.course(k, 0.0);
                for j in 1..=steps {
                    let next = band.course(k, j as f32 / steps as f32);
                    if away(&[last.0, next.0], p) < by * last.1.min(next.1) {
                        return true;
                    }
                    last = next;
                }
            }
        }
        false
    }

    /// The river nearest `p`, if one runs within `within` (map pixels): its nearest point, the way it runs there and
    /// how far its water reaches from it.
    fn nearest(&self, p: [f32; 2], within: f32) -> Option<RiverAt> {
        let mut best: Option<(f32, RiverAt)> = None;
        for band in &self.bands {
            for (k, w) in band.points.windows(2).enumerate() {
                let along = sub(w[1], w[0]);
                let f = (dot(sub(p, w[0]), along) / dot(along, along).max(1e-9)).clamp(0.0, 1.0);
                let q = lerp(w[0], w[1], f);
                let d = length(sub(p, q));
                if d < within && best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, (q, unit(along), band.reach[k].max(band.reach[k + 1]))));
                }
            }
        }
        best.map(|(_, found)| found)
    }
}

impl Ground<'_> {
    /// A point of the map in the layout.
    pub(crate) fn local(&self, p: [f32; 2]) -> [f32; 2] {
        [self.anchor[0] + (p[0] - self.anchor[0]) / self.scale, self.anchor[1] + (p[1] - self.anchor[1]) / self.scale]
    }

    /// A point of the layout on the map.
    pub(crate) fn real(&self, p: [f32; 2]) -> [f32; 2] {
        [self.anchor[0] + (p[0] - self.anchor[0]) * self.scale, self.anchor[1] + (p[1] - self.anchor[1]) * self.scale]
    }

    fn county(&self, p: [f32; 2]) -> u16 {
        let p = self.real(p);
        let column = (p[0].floor() as i64).rem_euclid(self.width as i64) as usize;
        let row = (p[1].floor().max(0.0) as usize).min(self.height - 1);
        let i = (row * self.width + column) * 2;
        u16::from_le_bytes([self.ids[i], self.ids[i + 1]])
    }

    /// The signed distance to the shore (layout units, positive on land), smooth C2 B-spline + coastal wandering
    /// matching `coast.gdshaderinc`; x wraps.
    pub(crate) fn shore(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        crate::coast::smooth_coast(self.coast, self.width, self.height, self.zero, self.steps, p[0], p[1]) / self.scale
    }

    /// The way the shore field rises (toward the land), by the map pixel.
    fn inland(&self, p: [f32; 2]) -> [f32; 2] {
        let e = 0.3;
        [
            (self.shore([p[0] + e, p[1]]) - self.shore([p[0] - e, p[1]])) / (2.0 * e),
            (self.shore([p[0], p[1] + e]) - self.shore([p[0], p[1] - e])) / (2.0 * e),
        ]
    }

    /// Latitude and longitude in degrees at `p` (Miller's projection).
    pub(crate) fn lat_lon(&self, p: [f32; 2]) -> (f32, f32) {
        let r = self.real(p);
        let top = 1.25 * (PI / 4.0 + 0.4 * 84f32.to_radians()).tan().ln();
        let y = top - r[1] / (self.width as f32 / TAU);
        let lat = (2.5 * (0.8 * y).exp().atan() - 0.625 * PI).to_degrees();
        let lon = r[0] / self.width as f32 * 360.0 - 180.0;
        (lat, lon)
    }

    /// The point of the layout at longitude `lon` and latitude `lat` in degrees (`lat_lon`'s inverse).
    pub(crate) fn at_lon_lat(&self, lon: f32, lat: f32) -> [f32; 2] {
        let top = 1.25 * (PI / 4.0 + 0.4 * 84f32.to_radians()).tan().ln();
        let y = 1.25 * (PI / 4.0 + 0.4 * lat.to_radians()).tan().ln();
        let real = [(lon + 180.0) / 360.0 * self.width as f32, (top - y) * (self.width as f32 / TAU)];
        self.local(real)
    }

    /// Metres on the ground one unit of the layout spans at `p` (east to west at its latitude: the map is Miller's,
    /// its x the longitude). Read where the way goes, not at the anchor: the network's layout is anchored at the
    /// map's corner, at 84 degrees north, where a unit spans a seventh of what it does over Italy.
    pub(crate) fn metres_a_unit(&self, p: [f32; 2]) -> f32 {
        let (lat, _) = self.lat_lon(p);
        40_075_000.0 / self.width as f32 * lat.to_radians().cos() * self.scale
    }

    fn metres(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        self.heights.surface_at(p[0], p[1])
    }

    /// The ground's height as it is drawn (the relief), in metres.
    pub(crate) fn raised(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        self.relief.surface_at(p[0], p[1])
    }

    /// The ground's slope in metres a map pixel.
    pub(crate) fn grade(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        let h = |dx: f32, dy: f32| self.heights.surface_at(p[0] + dx, p[1] + dy);
        let (gx, gy) = (h(0.5, 0.0) - h(-0.5, 0.0), h(0.0, 0.5) - h(0.0, -0.5));
        (gx * gx + gy * gy).sqrt()
    }

    /// Whether a river's own water (not its bank) is here, as it is drawn.
    pub(crate) fn in_water(&self, p: [f32; 2]) -> bool {
        self.in_water_by(p, 0.7)
    }

    /// Whether `p` is within `k` times a river's half width of its course, as it is drawn.
    pub(crate) fn in_water_by(&self, p: [f32; 2], k: f32) -> bool {
        self.wet.is_some_and(|w| w.wet(self.real(p)) && w.in_water(self.real(p), k))
    }

    /// Whether a river's water runs here as it is drawn (or its bank is here).
    pub(crate) fn river(&self, p: [f32; 2]) -> bool {
        self.wet.is_some_and(|w| w.wet(self.real(p)) && w.water(self.real(p)))
    }

    /// Whether something may be built here: on land the town holds (a water pixel of the coarse county image that
    /// the coast field calls land counts as its own), `from_shore` off the water and off the rivers, not too steep.
    fn buildable(&self, land: &Land, p: [f32; 2], from_shore: f32) -> bool {
        land.holds(self.county(p), p) && self.shore(p) > from_shore && self.grade(p) < GRADE_MOST && !self.river(p)
    }

    /// The same where a town walled its river's banks (Florence's Arno between its embankments): up to the water's
    /// edge as it is drawn, not a bank's breadth off it.
    /// (Read on a grid some five metres fine and kept for the town being built, as `embanked_water`: a town laid out
    /// as it stood asks it of every point of its many streets' strips.)
    fn buildable_embanked(&self, land: &Land, p: [f32; 2], from_shore: f32) -> bool {
        let key = ((p[0] / 0.004).round() as i32, (p[1] / 0.004).round() as i32, (from_shore * 100.0) as i32);
        if let Some(known) = BUILDABLE.with(|cache| cache.borrow().get(&key).copied()) {
            return known;
        }
        let q = [key.0 as f32 * 0.004, key.1 as f32 * 0.004];
        let ok = land.holds(self.county(q), q)
            && self.shore(q) > from_shore
            && self.grade(q) < GRADE_MOST
            && !self.embanked_water(q);
        BUILDABLE.with(|cache| cache.borrow_mut().insert(key, ok));
        ok
    }

    /// Whether `p` is within a walled river's water (`inland::EMBANKED` and a little), read on a fine grid and kept
    /// for the town being built (`EMBANKED_WATER`, cleared as each starts): its houses, blocks and quarters ask often.
    pub(crate) fn embanked_water(&self, p: [f32; 2]) -> bool {
        let real = self.real(p);
        if !self.wet.is_some_and(|w| w.wet(real)) {
            return false;
        }
        let key = ((p[0] / 0.003).round() as i32, (p[1] / 0.003).round() as i32);
        EMBANKED_WATER.with(|cache| {
            *cache.borrow_mut().entry(key).or_insert_with(|| {
                self.in_water_by([key.0 as f32 * 0.003, key.1 as f32 * 0.003], inland::EMBANKED + 0.03)
            })
        })
    }
}

thread_local! {
    /// `Ground::embanked_water` as read for the town being built on this thread.
    pub(crate) static EMBANKED_WATER: std::cell::RefCell<HashMap<(i32, i32), bool>> =
        std::cell::RefCell::new(HashMap::new());
    /// `Ground::buildable_embanked` as read for the town being built on this thread.
    pub(crate) static BUILDABLE: std::cell::RefCell<HashMap<(i32, i32, i32), bool>> =
        std::cell::RefCell::new(HashMap::new());
}

/// The land a town may build on: its own county; and, once its roads are laid, a neighbor's whose seat one of its
/// main roads leads to (that county grows toward this one along it too), near its main roads and up to where the
/// two would meet, each its share of the way by its size. The neighbor holds the rest of the way, even in this
/// town's county, so two towns never build on the same ground.
struct Land<'a> {
    site: &'a Site,
    home: P2,
    pull: f32,
    walled: f32,
    /// How far around its seat it reaches (its walls and the road around them), and the other towns' about it:
    /// where it is, how hard it pulls, how far it reaches, its walled radius, and whether it is a small town.
    circle: f32,
    others: Vec<(P2, f32, f32, f32, bool)>,
    shares: Vec<Share>,
    /// The cells (of `Share::CELL`) near the town's main roads.
    near: HashSet<(i32, i32)>,
}

/// A neighbor's county a town may grow into, along its main roads.
struct Share {
    county: u16,
    seat: P2,
    pull: f32,
}

impl Share {
    const CELL: f32 = 0.2;

    fn cell(p: P2) -> (i32, i32) {
        ((p[0] / Self::CELL).floor() as i32, (p[1] / Self::CELL).floor() as i32)
    }
}

impl Land<'_> {
    /// Its own county only.
    fn own<'a>(site: &'a Site, ground: &Ground) -> Land<'a> {
        let walled = walled_radius(site.pop as f32, !site.is_town);
        let circle = if site.is_town { walled + 0.9 } else { town_half(site.pop as f32) + 1.2 };
        Land {
            site,
            home: site.at,
            pull: pull(site.pop as f32),
            walled,
            circle,
            others: site
                .near
                .iter()
                .map(|n| {
                    let ow = walled_radius(n.pop, n.is_seat);
                    let oc = if n.is_seat { town_half(n.pop) + 1.2 } else { ow + 0.9 };
                    (ground.local(n.at), pull(n.pop), oc, ow, !n.is_seat)
                })
                .collect(),
            shares: Vec::new(),
            near: HashSet::new(),
        }
    }

    /// Whether the town holds `p` (in county `county`; 0 for a water pixel of the coarse county image). Near its
    /// main roads it holds what is nearer it than any neighbor it shares that land with (in either's county), each
    /// nearer by its size; elsewhere its own county. When either side is a small town (or shares the county),
    /// territory splits by distance outside each town's walled radius (`dist - walled`) so two towns never overlap
    /// and a large seat never cuts into a nearby small town's walls.
    fn holds(&self, county: u16, p: P2) -> bool {
        let mine = length(sub(p, self.home));
        // Any small town (or same-county town) partitions space with every nearby town by clearance from its walls,
        // so towns in the same county never overlap fields, suburbs, or walls.
        for &(at, _, _, other_walled, other_is_town) in &self.others {
            if self.site.is_town || other_is_town {
                let d_other = length(sub(p, at));
                if d_other - other_walled < mine - self.walled {
                    return false;
                }
            }
        }
        self.holds_among_seats(county, p)
    }

    /// As `holds`, as if no small town stood about it: how a seat grew its walls before the small towns were drawn
    /// (its walled town is laid out as approved; what it builds outside keeps off them by `holds`).
    fn holds_among_seats(&self, county: u16, p: P2) -> bool {
        let mine = length(sub(p, self.home));
        // About the towns, each holds what is nearer it than the others about it (each nearer by its size), whatever
        // the county: a town straddles the border its coarse county lies along.
        let about = self.others.iter().filter(|(at, _, circle, _, other_is_town)| {
            !other_is_town && !self.site.is_town && length(sub(p, *at)) < *circle
        });
        if mine < self.circle || about.clone().next().is_some() {
            let nearer = about.clone().any(|(at, pull, _, _, _)| length(sub(p, *at)) * self.pull < mine * pull);
            if mine < self.circle || !nearer {
                return !nearer && (mine < self.circle || county == self.site.county || county == 0);
            }
            return false;
        }
        let own = county == self.site.county || county == 0;
        if !self.near.contains(&Share::cell(p)) {
            return own;
        }
        let mut shared = false;
        for s in &self.shares {
            if own || s.county == county {
                if length(sub(p, s.seat)) * self.pull < mine * s.pull {
                    return false;
                }
                shared |= s.county == county;
            }
        }
        own || shared
    }
}

/// How hard a town of `pop` pulls its growth toward it.
fn pull(pop: f32) -> f32 {
    pop.max(1000.0).sqrt()
}

/// Triangles to draw: for each vertex its place (x, its height above the ground its piece stands on, z), its
/// normal, its color with what it is made of in the alpha, its place in that material's pattern, and four more
/// numbers (`feet`). For what stands: where its piece stands (x, z: the ground's height is read there, so a piece
/// stands level), how many of its pattern's rows (storeys) a unit of height on a wall (0 elsewhere), and 1 where it
/// follows the lie of the land instead (each vertex on the ground under it: a garden wall). For the ground: how far the point is from its field's edge (1 where there is
/// none), a spare, how much of it shows (1 all, 0 none: the edges of the farmed land fade out), and its mark (a
/// field's kind, how green the town's earth is, whether paving is brick).
#[derive(Clone, Debug, Default)]
pub struct Geometry {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub feet: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    /// The trees standing on it (drawn apart, as pictures: godot/map/forest.gd).
    pub trees: Vec<Tree>,
}

/// A tree (P-18): where it stands (in the layout, on the map once the town is finished), how big (a common tree's 1;
/// on the map, its picture's size in map pixels), its species (the pictures' order, scripts/forest/build_impostors.mjs:
/// the TREE_ constants) and its own tone (0 to 1).
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub at: P2,
    pub size: f32,
    pub kind: u32,
    pub tone: f32,
}

/// The species, as the pictures hold them: oak and chestnut, beech, holm oak, spruce and fir, Italian cypress, black
/// poplar, olive, a pollard (willow, maple or elm), pine, birch, a walnut or an oak standing alone, a shrub.
pub const TREE_OAK: u32 = 0;
pub const TREE_BEECH: u32 = 1;
pub const TREE_HOLM_OAK: u32 = 2;
pub const TREE_SPRUCE: u32 = 3;
pub const TREE_CYPRESS: u32 = 4;
pub const TREE_POPLAR: u32 = 5;
pub const TREE_OLIVE: u32 = 6;
pub const TREE_POLLARD: u32 = 7;
pub const TREE_PINE: u32 = 8;
// (9, the birch, is the north's and the woods': forest_place.gdshaderinc's.)
pub const TREE_WALNUT: u32 = 10;
pub const TREE_SHRUB: u32 = 11;
/// A common tree's picture across, in the layout's units (some 70 metres of the town's own measure as drawn: trees
/// are drawn larger than life, as the houses are).
const TREE_SIZE: f32 = 0.2;

/// A city: what stands (buildings, walls, ships) and the ground it has made (streets, squares, plots).
#[derive(Clone, Debug, Default)]
pub struct City {
    pub standing: Geometry,
    /// What stands drawn only up close (an inland town's houses within its walls, each its own: FINE), and in their
    /// stead from further off (each run of them wall to wall along a street as one long house: far fewer, larger
    /// faces to draw).
    pub near: Geometry,
    pub far: Geometry,
    pub ground: Geometry,
    /// Its trees, on the map: in and between its fields, along its borders, ways and waters, round its villas and
    /// farms, in its gardens.
    pub trees: Vec<Tree>,
    /// Its ways of earth outside its paved streets (roads, lanes, tracks and paths: `Ways`), drawn over every
    /// town's ground so that no field lies over one.
    pub roads: Geometry,
}

pub(crate) type P2 = [f32; 2];
type P3 = [f32; 3];
type Rgb = [f32; 3];

pub(crate) fn add(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}
pub(crate) fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
pub(crate) fn mul(a: P2, k: f32) -> P2 {
    [a[0] * k, a[1] * k]
}
pub(crate) fn dot(a: P2, b: P2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
pub(crate) fn length(a: P2) -> f32 {
    dot(a, a).sqrt()
}
pub(crate) fn unit(a: P2) -> P2 {
    let l = length(a).max(1e-9);
    [a[0] / l, a[1] / l]
}
pub(crate) fn lerp(a: P2, b: P2, t: f32) -> P2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
pub(crate) fn turn(a: P2) -> P2 {
    [-a[1], a[0]]
}
fn middle(points: &[P2]) -> P2 {
    let sum = points.iter().fold([0.0, 0.0], |s, p| add(s, *p));
    mul(sum, 1.0 / points.len() as f32)
}
fn up(p: P2, y: f32) -> P3 {
    [p[0], y, p[1]]
}

/// A color given as it looks (sRGB), as the shader takes it (linear light).
fn rgb(r: f32, g: f32, b: f32) -> Rgb {
    [r.powf(2.2), g.powf(2.2), b.powf(2.2)]
}
fn shade(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}
/// `a` taken `k` of the way toward `b`.
fn mix_rgb(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

pub(crate) fn hash(i: i32, j: i32, seed: u32) -> f32 {
    let n = mix((i as u32).wrapping_mul(0x9e37_79b1) ^ mix((j as u32).wrapping_mul(0x85eb_ca6b) ^ seed));
    (n >> 8) as f32 / 16_777_216.0
}

/// 0 to 1, changing smoothly along x.
fn smooth(x: f32, seed: u32) -> f32 {
    let x0 = x.floor();
    let t = x - x0;
    let t = t * t * (3.0 - 2.0 * t);
    hash(x0 as i32, 0, seed) * (1.0 - t) + hash(x0 as i32 + 1, 0, seed) * t
}

struct Rng(u32);

impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        (mix(self.0) >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[((self.unit() * of.len() as f32) as usize).min(of.len() - 1)]
    }
    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
    /// A stream of its own for the trees, from this one's state without moving it: the trees come and go without
    /// changing anything else a town lays out.
    fn trees(&self, salt: u32) -> Rng {
        Rng(mix(self.0 ^ salt))
    }
}

impl Geometry {
    /// A flat face through `corners` (in order around it), facing the way `facing` points, each corner in its color
    /// (the last color for the corners past the list) and at its place in the material's pattern.
    fn face(&mut self, corners: &[P3], uvs: &[P2], foot: P2, facing: P3, colors: &[Rgb], material: f32) {
        let (a, b, c) = (corners[0], corners[1], corners[2]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        n = [n[0] / l, n[1] / l, n[2] / l];
        if n[0] * facing[0] + n[1] * facing[1] + n[2] * facing[2] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let first = self.positions.len() as u32;
        for (k, corner) in corners.iter().enumerate() {
            self.positions.push(*corner);
            self.normals.push(n);
            let color = colors[k.min(colors.len() - 1)];
            self.colors.push([color[0], color[1], color[2], material]);
            self.uvs.push(uvs[k.min(uvs.len() - 1)]);
            self.feet.push([foot[0], foot[1], 0.0, 0.0]);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + k, first + k + 1]);
        }
    }

    /// A piece of ground through `corners`, each with how much of it shows (1 all, 0 none) and its mark (the last
    /// pair for the corners past the list).
    pub(crate) fn lay(&mut self, corners: &[P2], marks: &[[f32; 2]], color: Rgb, material: f32) {
        let first = self.positions.len() as u32;
        for (k, p) in corners.iter().enumerate() {
            let mark = marks[k.min(marks.len() - 1)];
            self.positions.push(up(*p, 0.0));
            self.normals.push([0.0, 1.0, 0.0]);
            self.colors.push([color[0], color[1], color[2], material]);
            self.uvs.push(mul(*p, 1.0 / BAY));
            self.feet.push([1.0, 0.0, mark[0], mark[1]]);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + k, first + k + 1]);
        }
    }

    /// A field on `corners` around `center`: each point knows how far it is from the field's edge
    /// and how much of it shows; its furrows run at `angle`.
    fn field(&mut self, center: P2, corners: &[P2], shows: impl Fn(P2) -> f32, angle: f32, color: Rgb, kind: f32) {
        let (sin, cos) = angle.sin_cos();
        let uv = |p: P2| [(p[0] * cos + p[1] * sin) / FURROW, (p[1] * cos - p[0] * sin) / FURROW];
        let shown = shows(center);
        for k in 0..corners.len() {
            let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
            if length(sub(b, a)) < 1e-5 {
                continue;
            }
            let inside = dot(sub(center, a), turn(unit(sub(b, a)))).abs();
            let first = self.positions.len() as u32;
            for (p, edge, show) in [(center, inside, shown), (a, 0.0, shows(a)), (b, 0.0, shows(b))] {
                self.positions.push(up(p, 0.0));
                self.normals.push([0.0, 1.0, 0.0]);
                self.colors.push([color[0], color[1], color[2], PLOT]);
                self.uvs.push(uv(p));
                self.feet.push([edge, 0.0, show, kind]);
            }
            self.indices.extend([first, first + 1, first + 2]);
        }
    }

    /// A field on `rings` (its outline, then its holes: a farmstead's yard it lies round), of any shape, cut into
    /// triangles: each point knows how far it is from the field's edge and how much of it shows; its furrows run at
    /// `angle`, `spacing` times FURROW apart; `look` is its mark's spare (city_ground.gdshader: its crop's kind of
    /// surface and a number of its own). A field of one ring is laid as a band BAND wide inside its outline and its
    /// core within, so the distance from its edge is exact across the band (where the shader draws its feathered
    /// edge, its headland and its crop's lit or shaded side); one with holes, or too thin for the band, knows none
    /// (1 throughout).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plot(
        &mut self,
        rings: &[&[P2]],
        shows: impl Fn(P2) -> f32,
        (angle, spacing): (f32, f32),
        look: f32,
        color: Rgb,
        kind: f32,
    ) {
        let (sin, cos) = angle.sin_cos();
        let step = FURROW * spacing;
        let uv = |p: P2| [(p[0] * cos + p[1] * sin) / step, (p[1] * cos - p[0] * sin) / step];
        let first = self.positions.len() as u32;
        let vertex = |g: &mut Self, p: P2, from_edge: f32| {
            g.positions.push(up(p, 0.0));
            g.normals.push([0.0, 1.0, 0.0]);
            g.colors.push([color[0], color[1], color[2], PLOT]);
            g.uvs.push(uv(p));
            g.feet.push([from_edge, look, shows(p), kind]);
        };
        let outline = rings[0];
        if rings.len() == 1
            && let Some(inner) = inset(outline, BAND)
        {
            let n = outline.len();
            for p in outline {
                vertex(self, *p, 0.0);
            }
            for p in &inner {
                vertex(self, *p, BAND);
            }
            let n32 = n as u32;
            for i in 0..n32 {
                let j = (i + 1) % n32;
                self.indices.extend([
                    first + i,
                    first + j,
                    first + n32 + j,
                    first + i,
                    first + n32 + j,
                    first + n32 + i,
                ]);
            }
            let mut triangles: Vec<u32> = Vec::new();
            earcut::Earcut::new().earcut(inner.iter().copied(), &[], &mut triangles);
            let mut next = first + 2 * n32;
            for t in triangles.as_chunks::<3>().0 {
                let [a, b, c] = *t;
                let mid = mul(add(add(inner[a as usize], inner[b as usize]), inner[c as usize]), 1.0 / 3.0);
                let from_edge = ring_distance(outline, mid);
                let base = first + n32;
                if from_edge > BAND + 0.02 {
                    vertex(self, mid, from_edge);
                    for (p, q) in [(a, b), (b, c), (c, a)] {
                        self.indices.extend([base + p, base + q, next]);
                    }
                    next += 1;
                } else {
                    self.indices.extend([base + a, base + b, base + c]);
                }
            }
            return;
        }
        let mut points: Vec<P2> = Vec::new();
        let mut holes: Vec<u32> = Vec::new();
        for (k, ring) in rings.iter().enumerate() {
            if k > 0 {
                holes.push(points.len() as u32);
            }
            points.extend_from_slice(ring);
        }
        if points.len() < 3 {
            return;
        }
        let mut triangles: Vec<u32> = Vec::new();
        earcut::Earcut::new().earcut(points.iter().copied(), &holes, &mut triangles);
        for p in &points {
            vertex(self, *p, 1.0);
        }
        for t in triangles.as_chunks::<3>().0 {
            self.indices.extend(t.iter().map(|v| first + v));
        }
    }

    /// A piece of ground through `corners`, each with its own mark (`feet`, as CUSTOM0: the last for the corners past
    /// the list), its UV its place on the map in bays.
    pub(crate) fn marked(&mut self, corners: &[P2], feet: &[[f32; 4]], color: Rgb, material: f32) {
        let first = self.positions.len() as u32;
        for (k, p) in corners.iter().enumerate() {
            self.positions.push(up(*p, 0.0));
            self.normals.push([0.0, 1.0, 0.0]);
            self.colors.push([color[0], color[1], color[2], material]);
            self.uvs.push(mul(*p, 1.0 / BAY));
            self.feet.push(feet[k.min(feet.len() - 1)]);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + k, first + k + 1]);
        }
    }

    /// Its vertices from `from` on stand on the ground under each (a wall that follows the lie of the land), not
    /// level on their piece's foot.
    fn following(&mut self, from: usize) {
        for foot in &mut self.feet[from..] {
            foot[3] = 1.0;
        }
    }

    /// Its vertices from `from` on are a garden enclosure wall (following the ground in terrain mode, hidden in flat
    /// maps so an enclosure without its garden never shows as a lone empty box).
    fn garden_wall(&mut self, from: usize) {
        for foot in &mut self.feet[from..] {
            foot[3] = 2.0;
        }
    }

    /// Its vertices from `from` on are a run of houses drawn as one (city.gdshader tints each house's stretch of it
    /// on its own: ROW).
    fn one_by_one(&mut self, from: usize) {
        for foot in &mut self.feet[from..] {
            foot[3] = ROW;
        }
    }

    /// Its vertices from `from` on belong only to a garden setting (hidden on flat maps where gardens are omitted).
    fn hide_flat(&mut self, from: usize) {
        for foot in &mut self.feet[from..] {
            foot[3] = -1.0;
        }
    }

    /// A tree at `at` (`Tree`).
    fn tree(&mut self, at: P2, size: f32, kind: u32, tone: f32) {
        self.trees.push(Tree { at, size, kind, tone });
    }

    /// How much it holds so far, to shrink what comes after (`shrink`).
    fn mark(&self) -> (usize, usize) {
        (self.positions.len(), self.trees.len())
    }

    /// What was added since `from` (`mark`), drawn `k` times its size about `at`: what stands by its feet and its
    /// pattern's rows a unit of height, a piece of ground by how far its points are from a field's edge; its trees
    /// stand closer and smaller (TREE_FINE).
    fn shrink(&mut self, from: (usize, usize), at: P2, k: f32, standing: bool) {
        self.shrink_by(from, at, (k, k), standing);
    }

    /// The same, `k` times as wide and `ky` times as high.
    fn shrink_by(&mut self, from: (usize, usize), at: P2, (k, ky): (f32, f32), standing: bool) {
        if k == 1.0 && ky == 1.0 {
            return;
        }
        let near = |v: f32, a: f32| a + (v - a) * k;
        for p in &mut self.positions[from.0..] {
            *p = [near(p[0], at[0]), p[1] * ky, near(p[2], at[1])];
        }
        if k != ky {
            for n in &mut self.normals[from.0..] {
                let m = [n[0] / k, n[1] / ky, n[2] / k];
                let l = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt().max(1e-12);
                *n = [m[0] / l, m[1] / l, m[2] / l];
            }
        }
        for (foot, color) in self.feet[from.0..].iter_mut().zip(&self.colors[from.0..]) {
            if standing {
                (foot[0], foot[1]) = (near(foot[0], at[0]), near(foot[1], at[1]));
                foot[2] /= ky;
            } else if color[3] == PLOT && foot[0] != 1.0 {
                foot[0] *= k;
            }
        }
        for tree in &mut self.trees[from.1..] {
            tree.at = [near(tree.at[0], at[0]), near(tree.at[1], at[1])];
            tree.size *= TREE_FINE;
        }
    }

    /// A hall (`hall`) on `outline`, drawn `k` times the town's measure: its storeys, windows and roof as a hall's
    /// of `height` and `storey` are, on a lot `k` times as small.
    #[allow(clippy::too_many_arguments)]
    fn hall_by(
        &mut self,
        k: f32,
        outline: &[P2; 4],
        height: f32,
        color: Rgb,
        material: f32,
        storey: f32,
        tiles: Rgb,
        hipped: bool,
    ) {
        if k == 1.0 {
            self.hall(outline, height, color, material, storey, tiles, hipped);
            return;
        }
        let c = middle(outline);
        let from = self.mark();
        self.hall(&outline.map(|p| add(c, mul(sub(p, c), 1.0 / k))), height, color, material, storey, tiles, hipped);
        self.shrink(from, c, k, true);
    }

    /// `other`'s triangles after this one's: drawn over them.
    fn append(&mut self, other: Geometry) {
        self.trees.extend(other.trees);
        let first = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.colors.extend(other.colors);
        self.uvs.extend(other.uvs);
        self.feet.extend(other.feet);
        self.indices.extend(other.indices.iter().map(|i| i + first));
    }

    /// The walls of a prism on `outline` (a convex shape on the map) from `low` to `high` above its foot, their
    /// pattern counted in `bay` along and `storey` up (from `v0` at the foot), darker toward the ground by `dusk`.
    #[allow(clippy::too_many_arguments)]
    fn walls(
        &mut self,
        foot: P2,
        outline: &[P2],
        low: f32,
        high: f32,
        color: Rgb,
        material: f32,
        pattern: (f32, f32, f32),
        dusk: f32,
    ) {
        self.walls_but(foot, outline, (low, high), color, material, pattern, dusk, &[]);
    }

    /// The same, but for the sides `hidden` says (by their first corner): each hidden behind a neighbour as tall
    /// that stands wall to wall with it.
    #[allow(clippy::too_many_arguments)]
    fn walls_but(
        &mut self,
        foot: P2,
        outline: &[P2],
        (low, high): (f32, f32),
        color: Rgb,
        material: f32,
        (bay, storey, v0): (f32, f32, f32),
        dusk: f32,
        hidden: &[bool],
    ) {
        let center = middle(outline);
        let mut along = 0.0;
        let first = self.feet.len();
        for k in 0..outline.len() {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let out = sub(lerp(a, b, 0.5), center);
            let run = length(sub(b, a)) / bay;
            let (v_low, v_high) = (v0, v0 + (high - low) / storey);
            if hidden.get(k).copied().unwrap_or(false) {
                along += run.ceil();
                continue;
            }
            self.face(
                &[up(a, low), up(b, low), up(b, high), up(a, high)],
                &[[along, v_low], [along + run, v_low], [along + run, v_high], [along, v_high]],
                foot,
                [out[0], 0.0, out[1]],
                &[shade(color, dusk), shade(color, dusk), color, color],
                material,
            );
            along += run.ceil();
        }
        // Its storeys a unit of height, so that carried down a slope (city.gdshader) its pattern keeps its measure.
        for foot in &mut self.feet[first..] {
            foot[2] = 1.0 / storey;
        }
    }

    /// A flat top on `outline` at `y`.
    fn top(&mut self, foot: P2, outline: &[P2], y: f32, color: Rgb, material: f32) {
        let corners: Vec<P3> = outline.iter().map(|p| up(*p, y)).collect();
        let uvs: Vec<P2> = outline.iter().map(|p| mul(*p, 1.0 / BAY)).collect();
        self.face(&corners, &uvs, foot, [0.0, 1.0, 0.0], &[color], material);
    }

    /// A block of one stuff on `outline` from `low` to `high`, with its top.
    fn prism(&mut self, foot: P2, outline: &[P2], low: f32, high: f32, color: Rgb, material: f32) {
        self.walls(foot, outline, low, high, color, material, (BAY, STOREY, 0.0), 0.72);
        self.top(foot, outline, high, shade(color, 0.9), material);
    }

    /// A roof to a point over `outline`'s middle, `rise` above `y`.
    fn spire(&mut self, foot: P2, outline: &[P2], y: f32, rise: f32, color: Rgb, material: f32) {
        let center = middle(outline);
        for k in 0..outline.len() {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let out = sub(lerp(a, b, 0.5), center);
            let run = length(sub(b, a)) / BAY;
            self.face(
                &[up(a, y), up(b, y), up(center, y + rise)],
                &[[0.0, 0.0], [run, 0.0], [run / 2.0, 3.0]],
                foot,
                [out[0], 1.0, out[1]],
                &[shade(color, 0.85), shade(color, 0.85), color],
                material,
            );
        }
    }

    /// A dome over a shape of `sides` sides around `at`, `radius` wide at `y` and `rise` high.
    #[allow(clippy::too_many_arguments)]
    fn dome(
        &mut self,
        foot: P2,
        at: P2,
        radius: f32,
        sides: usize,
        angle: f32,
        y: f32,
        rise: f32,
        color: Rgb,
        material: f32,
    ) {
        let rings = [0.0f32, 0.45, 0.85, 1.2];
        for pair in rings.windows(2) {
            let (low, high) =
                (ngon(at, radius * pair[0].cos(), sides, angle), ngon(at, radius * pair[1].cos(), sides, angle));
            let (y_low, y_high) = (y + rise * pair[0].sin(), y + rise * pair[1].sin());
            for k in 0..sides {
                let next = (k + 1) % sides;
                let out = sub(lerp(low[k], low[next], 0.5), at);
                let run = length(sub(low[next], low[k])) / BAY;
                self.face(
                    &[up(low[k], y_low), up(low[next], y_low), up(high[next], y_high), up(high[k], y_high)],
                    &[[0.0, pair[0] * 3.0], [run, pair[0] * 3.0], [run, pair[1] * 3.0], [0.0, pair[1] * 3.0]],
                    foot,
                    [out[0], radius * (0.3 + pair[0]), out[1]],
                    &[shade(color, 0.86 + 0.1 * pair[0])],
                    material,
                );
            }
        }
        let last = rings[rings.len() - 1];
        self.spire(
            foot,
            &ngon(at, radius * last.cos(), sides, angle),
            y + rise * last.sin(),
            rise * (1.0 - last.sin()),
            color,
            material,
        );
    }

    /// A pitched roof on a four-cornered `outline` at `y`, its ridge `rise` higher and running the way of the
    /// outline's first side; `hipped` slopes its ends too, otherwise they are gables in `gable`'s color.
    #[allow(clippy::too_many_arguments)]
    fn roof(&mut self, foot: P2, outline: &[P2; 4], y: f32, rise: f32, color: Rgb, gable: Rgb, hipped: bool) {
        let [p0, p1, p2, p3] = *outline;
        let (mut m0, mut m1) = (lerp(p0, p3, 0.5), lerp(p1, p2, 0.5));
        if hipped {
            let inset = (0.5 * length(sub(p3, p0)) / length(sub(m1, m0)).max(1e-6)).min(0.45);
            (m0, m1) = (lerp(m0, m1, inset), lerp(m1, m0, inset));
        }
        let (ridge, depth) = (length(sub(m1, m0)) / BAY, length(sub(p3, p0)) / BAY);
        let eaves = shade(color, 0.82);
        for (a, b, near, far) in [(p0, p1, m0, m1), (p2, p3, m1, m0)] {
            let out = sub(lerp(a, b, 0.5), lerp(m0, m1, 0.5));
            self.face(
                &[up(a, y), up(b, y), up(far, y + rise), up(near, y + rise)],
                &[[0.0, 0.0], [ridge, 0.0], [ridge, depth / 2.0], [0.0, depth / 2.0]],
                foot,
                [out[0], 1.0, out[1]],
                &[eaves, eaves, color, color],
                ROOF,
            );
        }
        for (a, b, peak) in [(p1, p2, m1), (p3, p0, m0)] {
            let out = sub(lerp(a, b, 0.5), lerp(m0, m1, 0.5));
            let (end_color, material, facing) =
                if hipped { (color, ROOF, [out[0], 1.0, out[1]]) } else { (gable, STONE, [out[0], 0.0, out[1]]) };
            self.face(
                &[up(a, y), up(b, y), up(peak, y + rise)],
                &[[0.0, 0.0], [depth, 0.0], [depth / 2.0, depth / 2.0]],
                foot,
                facing,
                &[shade(end_color, 0.9), shade(end_color, 0.9), end_color],
                material,
            );
        }
    }

    /// A building on a four-cornered `outline` whose first side fronts its street: walls of `material` `height`
    /// high, a storey every `storey`, under a pitched roof.
    #[allow(clippy::too_many_arguments)]
    fn hall(
        &mut self,
        outline: &[P2; 4],
        height: f32,
        color: Rgb,
        material: f32,
        storey: f32,
        tiles: Rgb,
        hipped: bool,
    ) {
        self.hall_but(outline, height, color, material, storey, tiles, hipped, [false; 4]);
    }

    /// The same, its sides `hidden` says (by their first corner) left out: behind a neighbour as tall.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn hall_but(
        &mut self,
        outline: &[P2; 4],
        height: f32,
        color: Rgb,
        material: f32,
        storey: f32,
        tiles: Rgb,
        hipped: bool,
        hidden: [bool; 4],
    ) {
        let foot = middle(outline);
        self.walls_but(foot, outline, (0.0, height), color, material, (BAY, storey, 0.0), 0.62, &hidden);
        let rise = (0.3 * length(sub(outline[3], outline[0]))).min(0.085);
        self.roof(foot, outline, height, rise, tiles, shade(color, 0.95), hipped);
    }

    /// A small tower on `outline`: stone to `height`, then a battlement around a flat top, or a spire.
    fn tower(&mut self, outline: &[P2], height: f32, stone: Rgb, spire: Option<(f32, Rgb)>) {
        let foot = middle(outline);
        match spire {
            Some((rise, tiles)) => {
                self.walls(foot, outline, 0.0, height, stone, STONE, (BAY, STOREY, 0.0), 0.6);
                self.spire(foot, outline, height, rise, tiles, ROOF);
            }
            None => {
                // Battlements: the walls run a merlon's height past the top, and the shader cuts the gaps.
                let merlon = 0.028;
                self.walls(foot, outline, 0.0, height + merlon, stone, BATTLEMENT, (merlon, height, 0.0), 0.6);
                self.top(foot, outline, height, shade(stone, 0.8), STONE);
            }
        }
    }

    /// A great tower around `at`: a shaft of `sides` sides, and over it a crown that stands out past it under its
    /// battlements, `tall` to its walk; under a roof if it has one.
    #[allow(clippy::too_many_arguments)]
    fn great_tower(&mut self, at: P2, radius: f32, sides: usize, angle: f32, tall: f32, stone: Rgb, roof: Option<Rgb>) {
        let neck = tall * 0.8;
        self.walls(
            at,
            &ngon(at, radius * 1.12, sides, angle),
            0.0,
            tall * 0.14,
            shade(stone, 0.92),
            STONE,
            (BAY, STOREY, 0.0),
            0.7,
        );
        self.walls(at, &ngon(at, radius, sides, angle), 0.0, neck, stone, STONE, (BAY, STOREY, 0.0), 0.62);
        let crown = ngon(at, radius * 1.2, sides, angle);
        self.walls(at, &crown, neck, tall + MERLON, stone, BATTLEMENT, (MERLON, tall - neck, 0.0), 0.78);
        self.top(at, &crown, tall, shade(stone, 0.78), STONE);
        if let Some(tiles) = roof {
            self.spire(at, &ngon(at, radius * 1.02, sides, angle), tall, radius * 1.5, tiles, ROOF);
        }
    }

    /// A stretch of a town's wall from `p` to `q`: a thick curtain on a plinth, its walk `tall` up behind
    /// battlements, in pieces that each stand level.
    fn curtain(&mut self, p: P2, q: P2, tall: f32, thick: f32, stone: Rgb) {
        let pieces = (length(sub(q, p)) / 0.22).ceil().max(1.0) as usize;
        let out = mul(unit(turn(sub(q, p))), thick / 2.0);
        for k in 0..pieces {
            let (a, b) = (lerp(p, q, k as f32 / pieces as f32), lerp(p, q, (k + 1) as f32 / pieces as f32));
            let foot = lerp(a, b, 0.5);
            let wide = mul(out, 1.4);
            let plinth = [sub(a, wide), sub(b, wide), add(b, wide), add(a, wide)];
            self.prism(foot, &plinth, 0.0, tall * 0.2, shade(stone, 0.9), STONE);
            let body = [sub(a, out), sub(b, out), add(b, out), add(a, out)];
            self.walls(foot, &body, 0.0, tall + MERLON, stone, BATTLEMENT, (MERLON, tall, 0.0), 0.62);
            self.top(foot, &body, tall, shade(stone, 0.72), STONE);
        }
    }
}

/// What `build` stands on `out` and lays on `soil`, drawn `k` times its size about `at` (`Geometry::shrink`): a
/// building of the town's own measure among the finer houses (FINE, GRAND, WALLED).
pub(crate) fn scaled<R>(
    out: &mut Geometry,
    soil: &mut Geometry,
    at: P2,
    k: f32,
    build: impl FnOnce(&mut Geometry, &mut Geometry) -> R,
) -> R {
    let (from_out, from_soil) = (out.mark(), soil.mark());
    let r = build(out, soil);
    out.shrink(from_out, at, k, true);
    soil.shrink(from_soil, at, k, false);
    r
}

/// What `build` stands between `p` and `q` (a stretch of wall), built at the town's own measure and drawn `k` times as
/// thick and `ky` times as high, its ends still at `p` and `q`: `build` is handed its ends drawn apart by 1 / `k`.
pub(crate) fn stretched(
    out: &mut Geometry,
    p: P2,
    q: P2,
    (k, ky): (f32, f32),
    build: impl FnOnce(&mut Geometry, P2, P2),
) {
    let mid = lerp(p, q, 0.5);
    let from = out.mark();
    build(out, add(mid, mul(sub(p, mid), 1.0 / k)), add(mid, mul(sub(q, mid), 1.0 / k)));
    out.shrink_by(from, mid, (k, ky), true);
}

/// How far `p` is from the nearest side of `ring`.
fn ring_distance(ring: &[P2], p: P2) -> f32 {
    let mut best = f32::MAX;
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let ab = sub(b, a);
        let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
        best = best.min(length(sub(p, add(a, mul(ab, t)))));
    }
    best
}

/// `ring` moved in `d` all round (each corner along its bisector, a sharp one at most 2.5 d), if that leaves it a
/// ring of its own: no side turned back, none crossing another.
fn inset(ring: &[P2], d: f32) -> Option<Vec<P2>> {
    let n = ring.len();
    if n < 3 {
        return None;
    }
    let mut a = 0.0;
    for k in 0..n {
        let (p, q) = (ring[k], ring[(k + 1) % n]);
        a += p[0] * q[1] - p[1] * q[0];
    }
    let inward = if a > 0.0 { 1.0 } else { -1.0 };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p, q, r) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let (e0, e1) = (sub(q, p), sub(r, q));
        if length(e0) < 1e-7 || length(e1) < 1e-7 {
            return None;
        }
        let (n0, n1) = (mul(turn(unit(e0)), inward), mul(turn(unit(e1)), inward));
        let m = add(n0, n1);
        if length(m) < 1e-4 {
            return None;
        }
        let m = unit(m);
        let reach = d / dot(m, n0).max(0.4);
        out.push(add(q, mul(m, reach)));
    }
    // No side turned back against its own.
    for i in 0..n {
        let j = (i + 1) % n;
        if dot(sub(out[j], out[i]), sub(ring[j], ring[i])) <= 0.0 {
            return None;
        }
    }
    // None crossing another (swept along x).
    let mut sides: Vec<(f32, f32, usize)> =
        (0..n).map(|i| (out[i][0].min(out[(i + 1) % n][0]), out[i][0].max(out[(i + 1) % n][0]), i)).collect();
    sides.sort_by(|x, y| x.0.total_cmp(&y.0));
    let crosses = |i: usize, j: usize| {
        let (a, b, c, e) = (out[i], out[(i + 1) % n], out[j], out[(j + 1) % n]);
        let side = |p: P2, q: P2, r: P2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        let (d1, d2) = (side(a, b, c), side(a, b, e));
        let (d3, d4) = (side(c, e, a), side(c, e, b));
        d1 * d2 < 0.0 && d3 * d4 < 0.0
    };
    for x in 0..n {
        let (_, hi, i) = sides[x];
        for &(lo, _, j) in &sides[x + 1..] {
            if lo > hi {
                break;
            }
            let near = (i + 1) % n == j || (j + 1) % n == i;
            if !near && crosses(i, j) {
                return None;
            }
        }
    }
    Some(out)
}

/// A clump of trees around `at`, `spread` wide: up to `count` of them, of `kinds`, each where it `fits`; crowded,
/// the tallest in the middle and the younger ones around, so that the clump rises as one crown.
fn grove(
    out: &mut Geometry,
    at: P2,
    spread: f32,
    count: usize,
    kinds: &[u32],
    rng: &mut Rng,
    fits: impl Fn(P2) -> bool,
) {
    for _ in 0..count {
        let (angle, far) = (rng.range(0.0, TAU), spread * rng.unit().sqrt());
        let p = add(at, [far * angle.cos(), far * angle.sin()]);
        if fits(p) {
            let size = 1.05 - 0.4 * far / spread.max(1e-6) + rng.range(-0.1, 0.1);
            out.tree(p, size, rng.pick(kinds), rng.unit());
        }
    }
}

/// An avenue of cypresses on both hands of a lane, from `from` to `to`: planted in pairs, never quite in line, now
/// and then one gone, each its own height.
fn avenue(out: &mut Geometry, from: P2, to: P2, rng: &mut Rng) {
    let long = length(sub(to, from));
    let (u, n) = (unit(sub(to, from)), turn(unit(sub(to, from))));
    let mut a = 0.04;
    while a < long - 0.03 {
        for hand in [-1.0, 1.0] {
            if rng.chance(0.08) {
                continue;
            }
            let off = hand * rng.range(0.021, 0.027);
            let p = add(add(from, mul(u, a + rng.range(-0.006, 0.006))), mul(n, off));
            out.tree(p, rng.range(0.62, 0.86), TREE_CYPRESS, rng.unit());
        }
        a += 0.05 * rng.range(0.88, 1.12);
    }
}

/// 0 to 1, changing smoothly across the plane.
pub(crate) fn smooth2(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let h = |i: f32, j: f32| hash(i as i32, j as i32, seed);
    (h(x0, y0) * (1.0 - tx) + h(x0 + 1.0, y0) * tx) * (1.0 - ty)
        + (h(x0, y0 + 1.0) * (1.0 - tx) + h(x0 + 1.0, y0 + 1.0) * tx) * ty
}

pub(crate) fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The part of a convex `shape` that is not past the line through `on` the way `away` points.
fn clip(shape: &[P2], on: P2, away: P2) -> Vec<P2> {
    let side = |p: P2| dot(sub(p, on), away);
    let mut out = Vec::with_capacity(shape.len() + 1);
    for k in 0..shape.len() {
        let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
        let (da, db) = (side(a), side(b));
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0) != (db < 0.0) && (da - db).abs() > 1e-9 && da != 0.0 {
            out.push(lerp(a, b, da / (da - db)));
        }
    }
    out
}

/// Whether `p` is inside the closed `shape`.
fn within(shape: &[P2], p: P2) -> bool {
    let mut inside = false;
    for k in 0..shape.len() {
        let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            inside = !inside;
        }
    }
    inside
}

/// How far `p` is from the line through `points`.
pub(crate) fn away(points: &[P2], p: P2) -> f32 {
    points
        .windows(2)
        .map(|pair| {
            let along = sub(pair[1], pair[0]);
            let t = (dot(sub(p, pair[0]), along) / dot(along, along).max(1e-9)).clamp(0.0, 1.0);
            length(sub(p, add(pair[0], mul(along, t))))
        })
        .fold(f32::MAX, f32::min)
}

/// A shape with `sides` sides around `at`, `radius` to its corners, its first corner at `angle`.
fn ngon(at: P2, radius: f32, sides: usize, angle: f32) -> Vec<P2> {
    (0..sides)
        .map(|k| {
            add(
                at,
                mul(
                    [(angle + k as f32 * TAU / sides as f32).cos(), (angle + k as f32 * TAU / sides as f32).sin()],
                    radius,
                ),
            )
        })
        .collect()
}

/// A line, walked along by its length.
struct Line {
    points: Vec<P2>,
    lengths: Vec<f32>,
}

impl Line {
    fn new(points: Vec<P2>) -> Self {
        let mut lengths = vec![0.0];
        for pair in points.windows(2) {
            lengths.push(lengths[lengths.len() - 1] + length(sub(pair[1], pair[0])));
        }
        Self { points, lengths }
    }

    fn length(&self) -> f32 {
        self.lengths[self.lengths.len() - 1]
    }

    /// The point `a` along it, and the way it runs there.
    fn at(&self, a: f32) -> (P2, P2) {
        let a = a.clamp(0.0, self.length());
        let k = self.lengths.partition_point(|l| *l <= a).clamp(1, self.points.len() - 1);
        let (p, q) = (self.points[k - 1], self.points[k]);
        let span = (self.lengths[k] - self.lengths[k - 1]).max(1e-6);
        (lerp(p, q, (a - self.lengths[k - 1]) / span), unit(sub(q, p)))
    }

    /// How far along it the point nearest `p` is.
    fn along(&self, p: P2) -> f32 {
        let mut best = (f32::MAX, 0.0);
        for k in 1..self.points.len() {
            let (a, ab) = (self.points[k - 1], sub(self.points[k], self.points[k - 1]));
            let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
            let d = length(sub(p, add(a, mul(ab, t))));
            if d < best.0 {
                best = (d, self.lengths[k - 1] + t * length(ab));
            }
        }
        best.1
    }
}

/// The grade a road climbs at no great cost near a town, as the ground rises on the map: the relief is drawn about
/// twelve times taller than it is (terrain.gd's relief_scale), so a road five in a hundred up looks to climb a third
/// as steep as a roof, and one steeper as a ladder up the hill (the user, 20 November: roads that "directly goes
/// upward to reach the city ... we should create some 'natural' looking paths for them").
pub(crate) const EASY_GRADE: f32 = 0.05;

/// What going from `p` to `q` costs a road for each unit of its length (at least 1), or `None` where no road can
/// go (the water): the climb on the ground as it is drawn (`height`, in metres: the relief, or a town's level ground
/// as it will lie), cheap up to EASY_GRADE and dearer and dearer past it, so a road slants up a slope, winds up a
/// steep one and takes the lowest pass; the steepness of the ground it crosses, so it keeps off steep sides; rough
/// ground the heights don't show (low noise, so roads bend as real roads do); and along a road already trodden
/// (`worn`) little but the climb, so roads going the same way share it and part at a fork.
pub(crate) fn going(
    ground: &Ground,
    p: P2,
    q: P2,
    worn: bool,
    seed: u32,
    (height, easy): (&dyn Fn(P2) -> f32, f32),
) -> Option<f32> {
    let m = lerp(p, q, 0.5);
    if ground.shore(q) < 0.06 || ground.shore(m) < 0.06 {
        return None;
    }
    let climb = climb(ground, p, q, height, easy);
    // A river is crossed where it must be, on a bridge, the shortest way over.
    let ford = if ground.river(m) { 6.0 } else { 0.0 };
    if worn {
        return Some(1.0 + 0.5 * climb + ford);
    }
    let rough = 0.7 * smooth2(m[0] * 0.8, m[1] * 0.8, seed ^ 0x5d);
    Some(1.6 + rough + climb + (ground.grade(m) / 500.0).powi(2) + ford)
}

/// What climbing from `p` to `q` on `height` adds to a road's cost for each unit of its length: little up to the
/// `easy` grade, then fast (to the fourth power), so a road twice as steep as easy costs ten times as much and
/// turns along the slope instead, in bends up it.
pub(crate) fn climb(ground: &Ground, p: P2, q: P2, height: &dyn Fn(P2) -> f32, easy: f32) -> f32 {
    let run = length(sub(q, p)).max(1e-6) * ground.metres_a_unit(lerp(p, q, 0.5));
    let r = (height(q) - height(p)).abs() / run / easy;
    r * r + 0.4 * r.powi(4)
}

/// A line with its corners rounded off (cut three times, after Chaikin), its ends kept.
pub(crate) fn rounded(points: &[P2]) -> Vec<P2> {
    let mut line = points.to_vec();
    for _ in 0..3 {
        if line.len() < 3 {
            break;
        }
        let mut next = vec![line[0]];
        for pair in line.windows(2) {
            next.push(lerp(pair[0], pair[1], 0.25));
            next.push(lerp(pair[0], pair[1], 0.75));
        }
        next.push(line[line.len() - 1]);
        line = next;
    }
    line
}

/// The way a road takes over the land from `from` toward `to`, as roads were made: the cheapest on a grid of
/// `step` (laid the same for every road, so that roads going the same way can share it) by `cost` (what going from
/// one point to the next costs for each unit of its length, at least 1; `None` where no road can go), as near `to`
/// as it can get. Its points between its ends are on the grid; `rounded` takes its corners off.
pub(crate) fn route(from: P2, to: P2, step: f32, cost: impl Fn(P2, P2) -> Option<f32>) -> Vec<P2> {
    route_by(from, to, step, (1.0, 2.5), cost)
}

/// `route`, where no way costs less than `least` a unit of its length (a road already trodden may cost less than
/// one), so the search still finds the cheapest, looking no further than `margin` aside from the straight way.
pub(crate) fn route_by(
    from: P2,
    to: P2,
    step: f32,
    (least, margin): (f32, f32),
    cost: impl Fn(P2, P2) -> Option<f32>,
) -> Vec<P2> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    const MOVES: [(i32, i32); 16] = [
        (1, 0),
        (0, 1),
        (-1, 0),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
        (2, 1),
        (1, 2),
        (-1, 2),
        (-2, 1),
        (-2, -1),
        (-1, -2),
        (1, -2),
        (2, -1),
    ];
    let low =
        [((from[0].min(to[0]) - margin) / step).floor() * step, ((from[1].min(to[1]) - margin) / step).floor() * step];
    let wide = ((from[0].max(to[0]) + margin - low[0]) / step) as i32 + 1;
    let high = ((from[1].max(to[1]) + margin - low[1]) / step) as i32 + 1;
    let point = |k: usize| {
        let (i, j) = (k as i32 % wide, k as i32 / wide);
        [low[0] + i as f32 * step, low[1] + j as f32 * step]
    };
    let cell = |p: P2| {
        let (i, j) = (((p[0] - low[0]) / step).round() as i32, ((p[1] - low[1]) / step).round() as i32);
        (j.clamp(0, high - 1) * wide + i.clamp(0, wide - 1)) as usize
    };
    let mut best = vec![f32::MAX; (wide * high) as usize];
    let mut came = vec![usize::MAX; best.len()];
    let (start, goal) = (cell(from), cell(to));
    let mut open = BinaryHeap::new();
    best[start] = 0.0;
    open.push(Reverse((0u32, start)));
    let mut nearest = (f32::MAX, start);
    while let Some(Reverse((f, k))) = open.pop() {
        let p = point(k);
        let left = length(sub(to, p));
        if f32::from_bits(f) > best[k] + least * left + 1e-4 {
            continue;
        }
        if left < nearest.0 {
            nearest = (left, k);
        }
        if k == goal {
            break;
        }
        let (i, j) = (k as i32 % wide, k as i32 / wide);
        for (di, dj) in MOVES {
            let (ni, nj) = (i + di, j + dj);
            if ni < 0 || nj < 0 || ni >= wide || nj >= high {
                continue;
            }
            let n = (nj * wide + ni) as usize;
            let q = point(n);
            let Some(c) = cost(p, q) else { continue };
            let g = best[k] + length(sub(q, p)) * c;
            if g < best[n] {
                best[n] = g;
                came[n] = k;
                open.push(Reverse(((g + least * length(sub(to, q))).to_bits(), n)));
            }
        }
    }
    let mut path = Vec::new();
    let mut k = nearest.1;
    while k != usize::MAX {
        path.push(point(k));
        k = came[k];
    }
    path.reverse();
    if let Some(first) = path.first_mut() {
        *first = from;
    }
    if let Some(last) = path.last_mut().filter(|last| length(sub(**last, to)) < 1.5 * step) {
        *last = to;
    }
    path
}

/// What is taken outside the walls (roads, houses, gardens, squares), on a fine grid, so that each new thing finds
/// room of its own.
struct Taken {
    low: P2,
    size: usize,
    cells: Vec<bool>,
    /// Its grid's step.
    cell: f32,
}

impl Taken {
    const CELL: f32 = 0.02;

    fn new(center: P2, reach: f32) -> Self {
        Self::fine(center, reach, Self::CELL)
    }

    /// On a grid of `cell`: fine enough for an inland town's finer houses (FINE).
    fn fine(center: P2, reach: f32, cell: f32) -> Self {
        let size = (2.0 * reach / cell) as usize;
        Self { low: sub(center, [reach, reach]), size, cells: vec![false; size * size], cell }
    }

    fn index(&self, p: P2) -> Option<usize> {
        let (i, j) = ((p[0] - self.low[0]) / self.cell, (p[1] - self.low[1]) / self.cell);
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.size && (j as usize) < self.size)
            .then(|| j as usize * self.size + i as usize)
    }

    /// The cells whose middles are in `shape`, and whether all of them are on the grid.
    fn covered(&self, shape: &[P2]) -> (Vec<usize>, bool) {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in shape {
            low = [low[0].min(p[0]), low[1].min(p[1])];
            high = [high[0].max(p[0]), high[1].max(p[1])];
        }
        let cell = self.cell;
        let first = |v: f32, o: f32| ((v - o) / cell).floor() as i64;
        let (mut cells, mut on) = (Vec::new(), true);
        let mut crossings: Vec<f32> = Vec::new();
        for j in first(low[1], self.low[1])..=first(high[1], self.low[1]) {
            // Row by row, where its sides cross the row's middle (as `within` reckons them): a cell is in it where an
            // odd number of crossings lie past its middle.
            let y = self.low[1] + (j as f32 + 0.5) * cell;
            crossings.clear();
            for k in 0..shape.len() {
                let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
                if (a[1] > y) != (b[1] > y) {
                    crossings.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                }
            }
            if crossings.is_empty() {
                continue;
            }
            crossings.sort_by(f32::total_cmp);
            for i in first(low[0], self.low[0])..=first(high[0], self.low[0]) {
                let c = [self.low[0] + (i as f32 + 0.5) * cell, y];
                if (crossings.len() - crossings.partition_point(|x| *x <= c[0])) % 2 == 1 {
                    match self.index(c) {
                        Some(k) => cells.push(k),
                        None => on = false,
                    }
                }
            }
        }
        (cells, on)
    }

    /// Takes what `other` (laid on the same grid) took too.
    fn absorb(&mut self, other: &Taken) {
        if other.size == self.size && other.low == self.low {
            for (a, b) in self.cells.iter_mut().zip(&other.cells) {
                *a |= *b;
            }
        }
    }

    fn free(&self, shape: &[P2]) -> bool {
        let (cells, on) = self.covered(shape);
        on && cells.iter().all(|k| !self.cells[*k])
    }

    fn claim(&mut self, shape: &[P2]) {
        for k in self.covered(shape).0 {
            self.cells[k] = true;
        }
    }

    /// A road's or a lane's way, `wide` each side of its middle.
    /// In short pieces, so that a long slanting stretch does not look over every cell of its box on a fine grid.
    fn claim_line(&mut self, line: &[P2], wide: f32) {
        let step = (4.0 * wide).max(8.0 * self.cell);
        for pair in line.windows(2) {
            let way = unit(sub(pair[1], pair[0]));
            let (side, ahead) = (mul(turn(way), wide), mul(way, wide));
            let pieces = (length(sub(pair[1], pair[0])) / step).ceil().max(1.0) as usize;
            for k in 0..pieces {
                let (p, q) = (
                    lerp(pair[0], pair[1], k as f32 / pieces as f32),
                    lerp(pair[0], pair[1], (k + 1) as f32 / pieces as f32),
                );
                let (a, b) = (sub(p, ahead), add(q, ahead));
                self.claim(&[sub(a, side), sub(b, side), add(b, side), add(a, side)]);
            }
        }
    }

    fn taken(&self, p: P2) -> bool {
        self.index(p).is_none_or(|k| self.cells[k])
    }
}

/// A road laid on the ground along `line`, `wide` each way from its middle, showing as much as `shows` says.
pub(crate) fn lay_road(soil: &mut Geometry, line: &[P2], wide: f32, color: Rgb, shows: impl Fn(P2) -> f32) {
    if line.len() < 2 {
        return;
    }
    // Only the points where it turns, or that are a way on.
    let mut kept = vec![line[0]];
    for k in 1..line.len() - 1 {
        let last = kept[kept.len() - 1];
        let (from, to) = (unit(sub(line[k], last)), unit(sub(line[k + 1], line[k])));
        if dot(from, to) < 0.9995 || length(sub(line[k], last)) > 0.6 {
            kept.push(line[k]);
        }
    }
    kept.push(line[line.len() - 1]);
    // Its verges thin out over its outer half: laid half again as wide as the road walked.
    let wide = 1.5 * wide;
    let side = |k: usize| -> P2 {
        let before = if k > 0 { unit(sub(kept[k], kept[k - 1])) } else { unit(sub(kept[1], kept[0])) };
        let after = if k + 1 < kept.len() { unit(sub(kept[k + 1], kept[k])) } else { before };
        let bisector = unit(add(turn(before), turn(after)));
        mul(bisector, wide / dot(bisector, turn(before)).max(0.5))
    };
    let sides: Vec<P2> = (0..kept.len()).map(side).collect();
    for k in 0..kept.len() - 1 {
        let first = soil.positions.len() as u32;
        for (p, across) in [
            (sub(kept[k], sides[k]), -1.0),
            (sub(kept[k + 1], sides[k + 1]), -1.0),
            (add(kept[k + 1], sides[k + 1]), 1.0),
            (add(kept[k], sides[k]), 1.0),
        ] {
            soil.positions.push(up(p, 0.0));
            soil.normals.push([0.0, 1.0, 0.0]);
            soil.colors.push([color[0], color[1], color[2], ROAD]);
            soil.uvs.push(mul(p, 1.0 / BAY));
            soil.feet.push([1.0, across, shows(p), 0.0]);
        }
        soil.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
}

/// The earth of each rank of way, as it looks: the great roads beaten pale and dusty by their traffic, the lesser
/// darker, a footpath little more than the ground trodden bare.
fn way_color(rank: u8) -> Rgb {
    match rank {
        MAESTRA => rgb(0.76, 0.66, 0.49),
        STRADA => rgb(0.73, 0.63, 0.47),
        VICINALE => rgb(0.69, 0.6, 0.44),
        CARRAIA => rgb(0.65, 0.57, 0.42),
        _ => rgb(0.62, 0.55, 0.4),
    }
}

/// A way of `rank` laid on the ground along `line`, `half` each way from its middle: a strip of trodden earth whose
/// verges thin into what grows beside it (city_ground.gdshader's road, which reads its rank in the mark). Each vertex
/// knows the way out to it from the way's middle (its normal) and how far (its u), so the shader can draw a way finer
/// than a pixel a pixel wide, and faint.
pub(crate) fn lay_way(out: &mut Geometry, line: &[P2], half: f32, rank: u8) {
    if line.len() < 2 {
        return;
    }
    let color = way_color(rank);
    // Only the points where it turns, or that are a way on.
    let mut kept = vec![line[0]];
    for k in 1..line.len() - 1 {
        let last = kept[kept.len() - 1];
        let (from, to) = (unit(sub(line[k], last)), unit(sub(line[k + 1], line[k])));
        if dot(from, to) < 0.9997 || length(sub(line[k], last)) > 0.6 {
            kept.push(line[k]);
        }
    }
    kept.push(line[line.len() - 1]);
    kept.dedup_by(|a, b| length(sub(*a, *b)) < 1e-5);
    if kept.len() < 2 {
        return;
    }
    // Its verges thin out over its outer half: laid half again as wide as the way walked.
    let wide = 1.5 * half;
    let side = |k: usize| -> P2 {
        let before = if k > 0 { unit(sub(kept[k], kept[k - 1])) } else { unit(sub(kept[1], kept[0])) };
        let after = if k + 1 < kept.len() { unit(sub(kept[k + 1], kept[k])) } else { before };
        let bisector = unit(add(turn(before), turn(after)));
        mul(bisector, wide / dot(bisector, turn(before)).max(0.5))
    };
    let sides: Vec<P2> = (0..kept.len()).map(side).collect();
    for k in 0..kept.len() - 1 {
        let first = out.positions.len() as u32;
        for (at, across) in [(k, -1.0), (k + 1, -1.0), (k + 1, 1.0), (k, 1.0)] {
            let out_to = mul(sides[at], across);
            let way_out = unit(out_to);
            out.positions.push(up(add(kept[at], out_to), 0.0));
            out.normals.push([way_out[0], 0.0, way_out[1]]);
            out.colors.push([color[0], color[1], color[2], ROAD]);
            out.uvs.push([length(out_to), 0.0]);
            out.feet.push([1.0, across, 1.0, rank as f32]);
        }
        out.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
}

/// The ways a town knows on its land, each recorded once as it is laid (`Way`): the network's about it (drawn by the
/// network) and its own (drawn over every town's ground, `City::roads`), so that what comes after keeps off them
/// (its fields, what it builds) and new ways join the nearest.
pub(crate) struct Ways {
    pub list: Vec<Way>,
    /// Its own, as they are drawn.
    pub drawn: Geometry,
    /// Each way's pieces by the cells (`CELL`) they cross, to find the nearest way to a point.
    cells: HashMap<(i32, i32), Vec<(u32, u32)>>,
}

impl Ways {
    const CELL: f32 = 0.4;

    pub(crate) fn new() -> Self {
        Self { list: Vec::new(), drawn: Geometry::default(), cells: HashMap::new() }
    }

    /// A way known but not drawn with the town's roads: the network's (it draws its own), or a lane among the
    /// town's own streets.
    pub(crate) fn known(&mut self, line: Vec<P2>, rank: u8) -> usize {
        self.record(line, rank)
    }

    /// A way the town lays: square to the rivers it crosses (to their bridges), recorded and drawn.
    pub(crate) fn lay(&mut self, ground: &Ground, line: &[P2], rank: u8) -> usize {
        self.lay_as_is(squared(ground, line), rank)
    }

    /// A way the town lays as it is (a main road, which its bridges were laid for), recorded and drawn.
    pub(crate) fn lay_as_is(&mut self, line: Vec<P2>, rank: u8) -> usize {
        let k = self.record(line, rank);
        let way = &self.list[k];
        lay_way(&mut self.drawn, &way.line, way.half, way.rank);
        k
    }

    fn record(&mut self, mut line: Vec<P2>, rank: u8) -> usize {
        line.dedup_by(|a, b| length(sub(*a, *b)) < 1e-5);
        let k = self.list.len();
        let cell = |v: f32| (v / Self::CELL).floor() as i32;
        for (s, pair) in line.windows(2).enumerate() {
            let (low, high) = (
                [pair[0][0].min(pair[1][0]), pair[0][1].min(pair[1][1])],
                [pair[0][0].max(pair[1][0]), pair[0][1].max(pair[1][1])],
            );
            for i in cell(low[0])..=cell(high[0]) {
                for j in cell(low[1])..=cell(high[1]) {
                    self.cells.entry((i, j)).or_default().push((k as u32, s as u32));
                }
            }
        }
        self.list.push(Way { line, half: HALF_WIDE[rank.min(SENTIERO) as usize], rank });
        k
    }

    /// The nearest point to `p` on a way `which` takes, within `within`: the point, the way's number, how far.
    pub(crate) fn nearest(&self, p: P2, within: f32, which: impl Fn(usize, &Way) -> bool) -> Option<(P2, usize, f32)> {
        let cell = |v: f32| (v / Self::CELL).floor() as i32;
        let mut best: Option<(P2, usize, f32)> = None;
        for i in cell(p[0] - within)..=cell(p[0] + within) {
            for j in cell(p[1] - within)..=cell(p[1] + within) {
                for &(k, s) in self.cells.get(&(i, j)).map_or(&[][..], |v| &v[..]) {
                    let (k, s) = (k as usize, s as usize);
                    if !which(k, &self.list[k]) {
                        continue;
                    }
                    let (a, b) = (self.list[k].line[s], self.list[k].line[s + 1]);
                    let ab = sub(b, a);
                    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
                    let q = add(a, mul(ab, t));
                    let d = length(sub(p, q));
                    if d <= within && best.is_none_or(|(_, bk, bd)| d < bd || (d == bd && k < bk)) {
                        best = Some((q, k, d));
                    }
                }
            }
        }
        best
    }

    /// The way `which` takes that `p` lies on, within `margin` past its verge, if any.
    pub(crate) fn on(&self, p: P2, margin: f32, which: impl Fn(&Way) -> bool) -> Option<usize> {
        let cell = |v: f32| (v / Self::CELL).floor() as i32;
        let reach = HALF_WIDE[0] + margin;
        let mut found: Option<usize> = None;
        for i in cell(p[0] - reach)..=cell(p[0] + reach) {
            for j in cell(p[1] - reach)..=cell(p[1] + reach) {
                for &(k, s) in self.cells.get(&(i, j)).map_or(&[][..], |v| &v[..]) {
                    let way = &self.list[k as usize];
                    let (a, b) = (way.line[s as usize], way.line[s as usize + 1]);
                    if which(way) && away(&[a, b], p) < way.half + margin {
                        found = Some(found.map_or(k as usize, |f| f.min(k as usize)));
                    }
                }
            }
        }
        found
    }

    /// Claims every way's corridor (its half width and `margin` each side), so nothing is built on one.
    fn claim(&self, taken: &mut Taken, margin: f32) {
        for way in &self.list {
            taken.claim_line(&way.line, way.half + margin);
        }
    }
}

/// The way a path is worn from `from` to the nearest place `goal` takes, within `within`: over the cells (of `cell`)
/// `open` lets it cross, the shortest, wandering a little as a path does; none if it reaches none.
pub(crate) fn worn_path(
    from: P2,
    cell: f32,
    within: f32,
    open: impl Fn(P2) -> bool,
    goal: impl Fn(P2) -> bool,
) -> Option<Vec<P2>> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let half = (within / cell).ceil() as i32;
    let side = 2 * half + 1;
    let at = |k: usize| {
        let (i, j) = ((k as i32 % side) - half, (k as i32 / side) - half);
        [from[0] + i as f32 * cell, from[1] + j as f32 * cell]
    };
    let start = (half * side + half) as usize;
    let mut best = vec![f32::MAX; (side * side) as usize];
    let mut came = vec![usize::MAX; best.len()];
    // What each cell is, found once: 0 not yet known, 1 open, 2 a goal, 3 shut.
    let mut what = vec![0u8; best.len()];
    let mut heap = BinaryHeap::from([Reverse((0u32, start))]);
    best[start] = 0.0;
    while let Some(Reverse((d, k))) = heap.pop() {
        if f32::from_bits(d) > best[k] {
            continue;
        }
        let p = at(k);
        if k != start && what[k] == 2 {
            let mut path = vec![p];
            let mut back = came[k];
            while back != usize::MAX {
                path.push(at(back));
                back = came[back];
            }
            path.reverse();
            path[0] = from;
            return Some(path);
        }
        let (i, j) = (k as i32 % side, k as i32 / side);
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (ni, nj) = (i + di, j + dj);
            if ni < 0 || nj < 0 || ni >= side || nj >= side {
                continue;
            }
            let n = (nj * side + ni) as usize;
            let q = at(n);
            if what[n] == 0 {
                what[n] = if length(sub(q, from)) > within {
                    3
                } else if goal(q) {
                    2
                } else if open(q) {
                    1
                } else {
                    3
                };
            }
            if what[n] == 3 {
                continue;
            }
            let wander = 1.0 + 0.6 * smooth2(q[0] * 7.0, q[1] * 7.0, 0x2e1d);
            let further = best[k] + cell * if di != 0 && dj != 0 { 1.414 } else { 1.0 } * wander;
            if further < best[n] {
                best[n] = further;
                came[n] = k;
                heap.push(Reverse((further.to_bits(), n)));
            }
        }
    }
    None
}

/// `points` with the corners that turn by less than `tolerance` off the line taken out (Ramer, Douglas and
/// Peucker): a lattice's zigzags along a slant become one straight run; its ends kept.
pub(crate) fn simplified(points: &[P2], tolerance: f32) -> Vec<P2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let last = points.len() - 1;
    let mut keep = vec![false; points.len()];
    (keep[0], keep[last]) = (true, true);
    let mut stack = vec![(0, last)];
    while let Some((a, b)) = stack.pop() {
        let (mut far, mut at) = (0.0, 0);
        for (k, p) in points.iter().enumerate().take(b).skip(a + 1) {
            let d = away(&[points[a], points[b]], *p);
            if d > far {
                (far, at) = (d, k);
            }
        }
        if far > tolerance {
            keep[at] = true;
            stack.push((a, at));
            stack.push((at, b));
        }
    }
    points.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect()
}

/// A way found on a lattice as it lies on the land: the lattice's zigzags taken out (`tolerance`, some half a
/// step), then its corners eased into bends (Chaikin, four times: a quadratic spline), its ends kept, so it bends at
/// the scale of the way and never at the lattice's.
pub(crate) fn natural(points: &[P2], tolerance: f32) -> Vec<P2> {
    let mut line = simplified(points, tolerance);
    for _ in 0..4 {
        if line.len() < 3 {
            break;
        }
        let mut next = Vec::with_capacity(2 * line.len());
        next.push(line[0]);
        for pair in line.windows(2) {
            next.push(lerp(pair[0], pair[1], 0.25));
            next.push(lerp(pair[0], pair[1], 0.75));
        }
        next.push(line[line.len() - 1]);
        line = next;
    }
    line
}

/// `line` wandering a little off its course as a way does, round a field's bound, a rise or a wet patch: each point
/// moved square to it by up to `swing` (as `swing` has it there: 0 to keep it), in long bends some `wave` long and
/// lesser ones a third of that (smooth noise over the land, so ways that meet wander alike); less over the last
/// `settle` toward its ends, which stay put.
pub(crate) fn wandering(line: &[P2], (wave, settle): (f32, f32), seed: u32, swing: impl Fn(P2) -> f32) -> Vec<P2> {
    if line.len() < 2 {
        return line.to_vec();
    }
    // Its points as they are (dense in its bends), with the long straight runs cut into pieces of a lesser bend's.
    let piece = wave / 15.0;
    let mut dense = vec![line[0]];
    for pair in line.windows(2) {
        let cuts = (length(sub(pair[1], pair[0])) / piece).ceil().max(1.0) as usize;
        dense.extend((1..=cuts).map(|c| lerp(pair[0], pair[1], c as f32 / cuts as f32)));
    }
    let mut along = vec![0.0; dense.len()];
    for k in 1..dense.len() {
        along[k] = along[k - 1] + length(sub(dense[k], dense[k - 1]));
    }
    let long = along[along.len() - 1];
    if long < 2.0 * settle {
        return line.to_vec();
    }
    let last = dense.len() - 1;
    (0..dense.len())
        .map(|k| {
            let p = dense[k];
            if k == 0 || k == last {
                return p;
            }
            let ends = smoothstep(0.0, settle, along[k]) * smoothstep(0.0, settle, long - along[k]);
            let bends = 0.75 * (2.0 * smooth2(p[0] / wave, p[1] / wave, seed) - 1.0)
                + 0.25 * (2.0 * smooth2(3.0 * p[0] / wave, 3.0 * p[1] / wave, seed ^ 0x9e37) - 1.0);
            let off = bends * ends;
            if off.abs() < 1e-4 {
                return p;
            }
            let way = unit(sub(dense[k + 1], dense[k - 1]));
            add(p, mul(turn(way), off * swing(p)))
        })
        .collect()
}

/// A house of the suburbs on `outline` (its first side fronting the street): lower than the town's, of plaster or
/// now and then of brick, with its shop open under arches where the street is busy.
/// Drawn `k` times the town's measure (1, or an inland town's FINE). Returns `(height, wall_color, tiles_color)`.
fn cottage_by(
    out: &mut Geometry,
    k: f32,
    outline: &[P2; 4],
    storeys: f32,
    shop: bool,
    rng: &mut Rng,
) -> (f32, Rgb, Rgb) {
    let (wall, material) = if !shop && rng.chance(0.12) {
        (shade(rgb(0.74, 0.52, 0.4), rng.range(0.9, 1.05)), BRICK)
    } else {
        (shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.03)), if shop { ARCADE } else { PLASTER })
    };
    let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.8, 1.06));
    let tall = STOREY * storeys + rng.range(0.0, 0.01);
    out.hall_by(k, outline, tall, wall, material, STOREY, tiles, rng.chance(0.08));
    (tall, wall, tiles)
}

/// How much of a street is built (0 to 1), by how far along it.
type Density<'a> = Box<dyn Fn(f32) -> f32 + 'a>;

/// How a street's houses are laid along a road: which hand of it, from and to how far along, how far their fronts
/// stand from its middle, how deep their gardens run at most, whether lanes are cut back between them, and how fine
/// its houses are drawn (1, or an inland town's FINE).
#[derive(Clone, Copy)]
struct Street {
    hand: f32,
    from: f32,
    to: f32,
    setback: f32,
    plot: f32,
    lanes: bool,
    fine: f32,
}

/// A street's houses along `road`: a terrace fronting it, each house with its garden behind (strips side by side,
/// sown, in vines or in grass), as much of it built as `dense` says (0 to 1, by
/// how far along), in runs and gaps; and every few houses a lane cut back between them to the lane behind the
/// gardens. What it builds it takes; it gives back its lanes.
#[allow(clippy::too_many_arguments)]
fn frontage(
    out: &mut Geometry,
    soil: &mut Geometry,
    taken: &mut Taken,
    rng: &mut Rng,
    road: &Line,
    street: Street,
    dense: &dyn Fn(f32) -> f32,
    fits: &dyn Fn(P2) -> bool,
) -> Vec<[P2; 2]> {
    frontage_lod(out, None, soil, taken, rng, road, street, dense, fits)
}

/// As `frontage`, optionally emitting merged wall-to-wall runs into `far` (for `City::far` beyond `HOUSES_SEEN_TO`).
#[allow(clippy::too_many_arguments)]
fn frontage_lod(
    out: &mut Geometry,
    far: Option<&std::cell::RefCell<Geometry>>,
    soil: &mut Geometry,
    taken: &mut Taken,
    rng: &mut Rng,
    road: &Line,
    street: Street,
    dense: &dyn Fn(f32) -> f32,
    fits: &dyn Fn(P2) -> bool,
) -> Vec<[P2; 2]> {
    let Street { hand, from, to, setback, plot, lanes, fine } = street;
    let seed = rng.0;
    let side = |a: f32| {
        let (p, u) = road.at(a);
        (p, mul(turn(u), hand))
    };
    // Run of consecutive houses along the street for the far mesh:
    // (front_start, back_start, front_end, back_end, start_n, tall_sum, count, wall, tiles).
    type FarRun = (P2, P2, P2, P2, P2, f32, f32, Rgb, Rgb);
    let mut far_run: Option<FarRun> = None;
    let flush_far = |far_run: &mut Option<FarRun>| {
        if let (Some(far_cell), Some((f0, b0, f1, b1, _, sum, count, wall, tiles))) = (far, far_run.take()) {
            let whole = [f0, f1, b1, b0];
            if length(sub(f1, f0)) > 0.02 * fine && length(sub(b0, f0)) > 0.02 * fine {
                let mut f = far_cell.borrow_mut();
                let mark = f.mark();
                f.hall_by(fine, &whole, sum / count, wall, PLASTER, STOREY, tiles, false);
                f.one_by_one(mark.0);
            }
        }
    };
    let mut cut = Vec::new();
    let (mut a, mut run, mut every) = (from, 0, rng.pick(&[4, 5, 6, 7]));
    while a < to - 0.04 * fine {
        let d = dense(a);
        if lanes && run >= every && d > 0.35 {
            flush_far(&mut far_run);
            let (p, n) = side(a + 0.017 * fine);
            let lane = [add(p, mul(n, setback - 0.012 * fine)), add(p, mul(n, setback + 0.13 * fine + plot))];
            if fits(lane[1]) {
                taken.claim_line(&lane, 0.013 * fine);
                cut.push(lane);
            }
            (run, every) = (0, rng.pick(&[4, 5, 6, 7]));
            a += 0.034 * fine;
            continue;
        }
        let wide = rng.range(0.06, 0.11) * fine;
        let ((p0, n0), (p1, n1)) = (side(a), side(a + wide));
        // Not where the road turns hard under it (a hairpin at its end): its lot would cross itself.
        if dot(n0, n1) < 0.9 || length(sub(p1, p0)) < 0.7 * wide {
            flush_far(&mut far_run);
            a += wide;
            run = 0;
            continue;
        }
        let deep = rng.range(0.08, 0.11) * fine;
        // Where the street is thinly built, each house stands its own way: further back or nearer, turned a little,
        // as each was built in its own time (the user, 20 November: suburbs "too perfectly aligned with the roads").
        let loose = (1.0 - d / 0.9).clamp(0.0, 1.0);
        let back = setback + loose * rng.range(0.0, 0.07) * fine;
        let outline = [
            add(p0, mul(n0, back)),
            add(p1, mul(n1, back)),
            add(p1, mul(n1, back + deep)),
            add(p0, mul(n0, back + deep)),
        ];
        let outline = turned(&outline, loose * rng.range(-0.3, 0.3));
        let busy = smooth(a * 2.4 + 17.0, seed);
        a += wide;
        if !(rng.chance((d * (0.8 + 0.3 * busy)).min(0.99)) && outline.iter().all(|p| fits(*p)) && taken.free(&outline))
        {
            flush_far(&mut far_run);
            if d < 0.35 {
                run = 0;
            }
            continue;
        }
        taken.claim(&outline);
        let storeys = (0.8 + 2.4 * d * rng.range(0.45, 1.0)).round().max(1.0);
        let (tall, wall, tiles) = cottage_by(out, fine, &outline, storeys, d > 0.88 && rng.chance(0.45), rng);
        if far.is_some() {
            let break_run = far_run
                .as_ref()
                .is_some_and(|r| r.6 >= 8.0 || dot(r.4, n1) < 0.94 || length(sub(outline[0], r.2)) > 0.04 * fine);
            if break_run {
                flush_far(&mut far_run);
            }
            match &mut far_run {
                Some(r) => {
                    r.2 = outline[1];
                    r.3 = outline[2];
                    r.5 += tall;
                    r.6 += 1.0;
                    if r.6 == 2.0 {
                        r.8 = tiles;
                    }
                }
                None => {
                    far_run = Some((outline[0], outline[3], outline[1], outline[2], n0, tall, 1.0, wall, tiles));
                }
            }
        }
        run += 1;
        // Its garden behind, as deep as there is room for.
        for k in [1.0, 0.6, 0.3] {
            let long = plot * k * rng.range(0.75, 1.0);
            // The garden's own work (its edge, its beds) draws on its own stream, so what the street builds is
            // exactly as it was however a garden is dug.
            let mut garden_rng = Rng(mix(seed ^ a.to_bits()));
            // Its far edge wanders as a garden wall or plot bound would, a little in or out at each side.
            let garden = [
                outline[3],
                outline[2],
                add(outline[2], mul(n1, long + garden_rng.range(-0.012, 0.012) * fine)),
                add(outline[3], mul(n0, long + garden_rng.range(-0.012, 0.012) * fine)),
            ];
            if long < 0.04 * fine || !garden.iter().all(|p| fits(*p)) || !taken.free(&garden) {
                continue;
            }
            taken.claim(&garden);
            let (kind, crop) = rng.pick(&[
                (SOWN, (0.31, 0.39, 0.2)),
                (VINES, (0.55, 0.46, 0.35)),
                (MEADOW, (0.33, 0.4, 0.25)),
                (SOWN, (0.5, 0.41, 0.32)),
                (MEADOW, (0.3, 0.37, 0.23)),
            ]);
            let across = sub(garden[1], garden[0]);
            let tone = shade(rgb_of(crop), rng.range(0.9, 1.08));
            if garden_rng.chance(0.7) {
                // Dug in beds of its own, uneven, not one square of green; no hedge, with a house on one side and
                // its neighbours' gardens on the others.
                beds_own(soil, &garden, across[1].atan2(across[0]), &[(kind, tone)], &mut garden_rng);
            } else {
                soil.field(middle(&garden), &garden, |_| 1.0, across[1].atan2(across[0]), tone, kind);
            }
            // A few trees at the garden's end now and then: fruit trees, a walnut, a bush.
            let mut trees = garden_rng.trees(0x6a1d);
            if trees.chance(0.4) {
                let end = lerp(lerp(garden[2], garden[3], 0.5), middle(&garden), 0.3);
                let from = out.mark();
                grove(out, end, 0.028, 3, &[TREE_WALNUT, TREE_OAK, TREE_SHRUB], &mut trees, |_| true);
                out.shrink(from, end, fine, true);
            }
            break;
        }
    }
    flush_far(&mut far_run);
    cut
}

/// The lane behind a street's gardens: `away` from the road's middle on its `hand`, wherever the street is built
/// up enough (`dense`) and there is ground for it; in pieces, each a lane of its own.
fn back_lanes(
    road: &Line,
    street: Street,
    away: f32,
    dense: &dyn Fn(f32) -> f32,
    fits: &dyn Fn(P2) -> bool,
) -> Vec<Vec<P2>> {
    let mut lanes = Vec::new();
    let mut piece: Vec<P2> = Vec::new();
    let mut a = street.from;
    while a <= street.to {
        let (p, u) = road.at(a);
        let q = add(p, mul(turn(u), street.hand * away));
        if dense(a) > 0.45 && fits(q) {
            piece.push(q);
        } else if !piece.is_empty() {
            lanes.push(std::mem::take(&mut piece));
        }
        a += 0.05;
    }
    lanes.push(piece);
    lanes.retain(|lane| lane.len() >= 5);
    lanes
}

/// `outline` turned by `angle` about its middle.
fn turned(outline: &[P2; 4], angle: f32) -> [P2; 4] {
    let c = middle(outline);
    let (s, k) = angle.sin_cos();
    outline.map(|p| {
        let d = sub(p, c);
        add(c, [d[0] * k - d[1] * s, d[0] * s + d[1] * k])
    })
}

/// A kitchen garden on `quad` (its corners in order round it), dug by hand: its corners a little off true, its beds
/// of unequal width and length, each starting and ending where it was dug rather than on a line, each a little
/// lighter or darker than the next, its furrows at `angle`.
///
/// It draws on `rng` only what a garden has always drawn, in the same order, and does the rest of its work on a
/// stream of its own (`beds_own`): a town's layout stays as it was however its gardens are dug.
fn beds(soil: &mut Geometry, quad: &[P2; 4], angle: f32, tone: Rgb, kind: f32, rng: &mut Rng) {
    let size = length(sub(quad[1], quad[0])).min(length(sub(quad[3], quad[0])));
    let q = quad.map(|p| add(p, mul([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)], 0.08 * size)));
    let count = rng.pick(&[2, 3, 3, 4]);
    let widths: Vec<f32> = (0..count).map(|_| rng.range(0.6, 1.4)).collect();
    let styles: Vec<(f32, Rgb)> = widths.iter().map(|_| (kind, shade(tone, rng.range(0.92, 1.08)))).collect();
    let mut own = Rng(mix(rng.0 ^ 0x9e37_79b9));
    beds_own(soil, &q, angle, &styles, &mut own);
}

/// The beds of a kitchen garden on `q`, each its own width and length, its own crop from `styles` (in turn), its
/// furrows at `angle`.
fn beds_own(soil: &mut Geometry, q: &[P2; 4], angle: f32, styles: &[(f32, Rgb)], rng: &mut Rng) {
    let size = length(sub(q[1], q[0])).min(length(sub(q[3], q[0])));
    let count = rng.pick(&[2, 3, 3, 4, 5]);
    let widths: Vec<f32> = (0..count).map(|_| rng.range(0.45, 1.55)).collect();
    let total: f32 = widths.iter().sum();
    let mut from = rng.range(0.0, 0.05);
    for (b, w) in widths.into_iter().enumerate() {
        let to = (from + (1.0 - from) * w / total).min(0.98);
        // Its own length: one end short of the garden's edge, the other running on past where the next begins, as
        // the spade left them; and its corners a little off square.
        let (v0, v1) = (rng.range(-0.08, 0.07), rng.range(0.84, 0.98));
        let at = |u: f32, v: f32| add(lerp(q[0], q[1], u), mul(sub(q[3], q[0]), v));
        let bed = [at(from, v0), at(to, v0), at(to, v1), at(from, v1)]
            .map(|p| add(p, mul([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)], 0.015 * size)));
        let (kind, tone) = styles[b % styles.len()];
        soil.field(middle(&bed), &bed, |_| 1.0, angle, shade(tone, rng.range(0.9, 1.1)), kind);
        from = to;
    }
}

/// An orchard's trees about `p`: loose rows of a different count, their trees staggered along each row by half a
/// step now and then, each off its place by up to half a step, some gone, of unequal size, as it was planted and as the
/// years left it (on a stream of its own).
fn orchard_trees(standing: &mut Geometry, p: P2, way: P2, across: P2, rng: &Rng) {
    let mut own = rng.trees(0x2f6b_81d5);
    let rows = own.pick(&[3, 4, 4, 5]);
    let bend = own.range(-0.18, 0.18);
    for i in 0..rows {
        let stagger = if own.chance(0.5) { 0.5 } else { 0.0 };
        let per = own.pick(&[2, 3, 3, 4]);
        for j in 0..per {
            if own.chance(0.16) {
                continue;
            }
            let size = own.range(0.45, 0.75);
            let tone = own.unit();
            let u = -0.07 + 0.04 * (i as f32 + own.range(-0.45, 0.45));
            let v = -0.05 + 0.04 * (j as f32 + stagger + own.range(-0.45, 0.45)) + bend * u;
            standing.tree(add(p, add(mul(way, u), mul(across, v))), size, TREE_WALNUT, tone);
        }
    }
}

/// Corners about `at` in a frame of its own: `u` along `way`, `v` along `back`.
fn framed(at: P2, way: P2, back: P2, (u0, u1): (f32, f32), (v0, v1): (f32, f32)) -> [P2; 4] {
    let p = |u: f32, v: f32| add(at, add(mul(way, u), mul(back, v)));
    [p(u0, v0), p(u1, v0), p(u1, v1), p(u0, v1)]
}

/// An inn on the road out of a gate, where carters and travellers put up: its wings around a yard, the one on the
/// road over an arched way in, its stable at the back with its hay. `at` is the middle of its front.
fn inn(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2, back: P2, rng: &mut Rng) {
    let q = |u: (f32, f32), v: (f32, f32)| framed(at, way, back, u, v);
    let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.9, 1.02));
    let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.85, 1.0));
    soil.lay(&q((-0.1, 0.1), (0.0, 0.21)), &[[1.0, 0.1]], rgb(0.63, 0.54, 0.4), EARTH);
    let p = |u: f32, v: f32| add(at, add(mul(way, u), mul(back, v)));
    out.hall(&q((-0.1, 0.1), (0.0, 0.065)), STOREY * 3.0, plaster, ARCADE, STOREY, tiles, false);
    for wing in [
        [p(-0.055, 0.065), p(-0.055, 0.165), p(-0.1, 0.165), p(-0.1, 0.065)],
        [p(0.055, 0.165), p(0.055, 0.065), p(0.1, 0.065), p(0.1, 0.165)],
    ] {
        out.hall(&wing, STOREY * 2.0, plaster, PLASTER, STOREY, tiles, false);
    }
    out.hall(&q((-0.1, 0.1), (0.165, 0.21)), 0.03, rgb(0.5, 0.38, 0.26), WOOD, STOREY, shade(tiles, 0.9), false);
    well(out, add(at, add(mul(back, 0.11), mul(way, -0.02))));
    haystack(out, add(at, add(mul(back, 0.14), mul(way, 0.035))), 0.9);
}

/// A church of the suburb on its little square by the road, its front to the road, its bell tower at its side,
/// and its churchyard beside it. `at` is the middle of its square's edge on the road.
fn chapel(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2, back: P2, rng: &mut Rng) {
    let q = |u: (f32, f32), v: (f32, f32)| framed(at, way, back, u, v);
    soil.lay(&q((-0.12, 0.12), (0.0, 0.08)), &[[1.0, 0.15]], rgb(0.7, 0.6, 0.45), EARTH);
    let wall = rgb_of(rng.pick(&PLASTERS));
    let tiles = rgb_of(rng.pick(&TILES));
    out.hall(&q((-0.05, 0.05), (0.08, 0.27)), 0.12, wall, STONE, STOREY, tiles, false);
    let foot = add(at, add(mul(way, 0.085), mul(back, 0.12)));
    let angle = PI / 4.0 + way[1].atan2(way[0]);
    out.tower(&ngon(foot, 0.032, 4, angle), 0.26, shade(wall, 0.95), Some((0.08, tiles)));
    soil.lay(&q((-0.12, -0.06), (0.08, 0.27)), &[[1.0, 0.0]], rgb(0.38, 0.45, 0.24), GRASS);
    // The churchyard's cypresses, in a loose row.
    let mut trees = rng.trees(0xc4a9);
    for k in 0..4 {
        if trees.chance(0.15) {
            continue;
        }
        let v = 0.1 + 0.055 * k as f32 + trees.range(-0.01, 0.01);
        out.tree(
            add(at, add(mul(way, -0.11 + trees.range(-0.008, 0.008)), mul(back, v))),
            trees.range(0.65, 0.85),
            TREE_CYPRESS,
            trees.unit(),
        );
    }
}

/// A friary of the preaching friars, outside the walls as they mostly were: its long church on the road, its
/// cloister behind (arcades around a garth), its bell tower. `at` is the middle of its front.
fn friars(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2, back: P2, rng: &mut Rng) {
    let q = |u: (f32, f32), v: (f32, f32)| framed(at, way, back, u, v);
    let p = |u: f32, v: f32| add(at, add(mul(way, u), mul(back, v)));
    let brick = rgb(0.74, 0.5, 0.38);
    let tiles = rgb_of(rng.pick(&TILES));
    soil.lay(&q((-0.17, 0.17), (0.0, 0.34)), &[[1.0, 0.15]], rgb(0.68, 0.58, 0.44), EARTH);
    out.hall(&q((-0.17, 0.17), (0.02, 0.12)), 0.17, brick, BRICK, STOREY, tiles, false);
    soil.lay(&q((-0.08, 0.08), (0.17, 0.29)), &[[1.0, 0.0]], rgb(0.4, 0.47, 0.25), GRASS);
    let (range, stone) = (STOREY * 2.0, rgb(0.86, 0.79, 0.64));
    for wing in [
        q((-0.12, 0.12), (0.17, 0.13)),
        q((0.12, -0.12), (0.29, 0.34)),
        [p(-0.08, 0.17), p(-0.08, 0.29), p(-0.12, 0.29), p(-0.12, 0.17)],
        [p(0.08, 0.29), p(0.08, 0.17), p(0.12, 0.17), p(0.12, 0.29)],
    ] {
        out.hall(&wing, range, stone, ARCADE, STOREY, tiles, false);
    }
    well(out, add(at, mul(back, 0.23)));
    let foot = add(at, add(mul(way, 0.145), mul(back, 0.15)));
    out.tower(&ngon(foot, 0.03, 4, PI / 4.0 + way[1].atan2(way[0])), 0.3, brick, Some((0.07, tiles)));
}

/// A villa of the city's nobles in its walled garden, as the Genoese had them outside their walls: the house over
/// its loggia at the head of the garden, a parterre of beds around a fountain on gravel walks; `big` times the
/// common size, and the greatest (`big` over 1) keep the tower of the older fortified house beside the new. `at` is
/// the middle of its gate.
fn villa(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2, back: P2, big: f32, rng: &mut Rng) {
    let q = |u: (f32, f32), v: (f32, f32)| framed(at, way, back, (u.0 * big, u.1 * big), (v.0 * big, v.1 * big));
    let p = |u: f32, v: f32| add(at, add(mul(way, u * big), mul(back, v * big)));
    let plaster = shade(rgb_of(rng.pick(&[(0.86, 0.66, 0.46), (0.88, 0.74, 0.55), (0.84, 0.6, 0.5)])), 1.0);
    soil.lay(&q((-0.2, 0.2), (0.0, 0.34)), &[[1.0, 0.1]], rgb(0.74, 0.66, 0.52), EARTH);
    // Its walls, with the gate between.
    // Stuccoed garden walls, following the lie of the land (hidden on flat maps so no empty box stands without its garden).
    let wall = |out: &mut Geometry, a: P2, b: P2| {
        let side = mul(unit(turn(sub(b, a))), 0.006);
        let slab = [sub(a, side), sub(b, side), add(b, side), add(a, side)];
        let from = out.positions.len();
        out.prism(middle(&slab), &slab, 0.0, 0.024, shade(plaster, 0.92), STONE);
        out.garden_wall(from);
    };
    let gate = 0.03 / big;
    wall(out, p(-0.2, 0.0), p(-gate, 0.0));
    wall(out, p(gate, 0.0), p(0.2, 0.0));
    wall(out, p(0.2, 0.0), p(0.2, 0.34));
    wall(out, p(0.2, 0.34), p(-0.2, 0.34));
    wall(out, p(-0.2, 0.34), p(-0.2, 0.0));
    // The parterre: four beds around the fountain.
    for (u, v) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (u0, v0) = (if u < 0.0 { -0.13 } else { 0.02 }, 0.04 + v * 0.085);
        soil.lay(&q((u0, u0 + 0.11), (v0, v0 + 0.07)), &[[1.0, 0.0]], rgb(0.33, 0.44, 0.22), GRASS);
    }
    let well_from = out.positions.len();
    well(out, p(0.0, 0.115));
    out.hide_flat(well_from);
    // Cypresses along the side walls, as far apart in a great garden as in a small one, now and then one gone; a
    // clump of holm oaks and laurel at the garden's head.
    let mut trees = rng.trees(0x711a);
    let rows = ((0.27 * big - 0.03) / 0.04) as usize + 1;
    for k in 0..rows {
        let v = (0.03 + 0.04 * k as f32) / big;
        for u in [-0.175, 0.175] {
            if trees.chance(0.1) {
                continue;
            }
            let q = add(p(u, v), [trees.range(-0.004, 0.004), trees.range(-0.004, 0.004)]);
            out.tree(q, trees.range(0.7, 0.88), TREE_CYPRESS, trees.unit());
        }
    }
    for u in [-0.165, 0.165] {
        grove(out, p(u, 0.28), 0.03, 3, &[TREE_HOLM_OAK, TREE_SHRUB, TREE_WALNUT], &mut trees, |_| true);
    }
    // The house, its front with its loggia to the garden; the old tower at its corner.
    let house = q((-0.11, 0.11), (0.23, 0.32));
    let storeys = if big > 1.0 { 4.0 } else { 3.5 };
    out.hall(&house, STOREY * storeys, plaster, ARCADE, STOREY * 1.15, shade(rgb_of(TILES[0]), 0.95), true);
    if big > 1.0 {
        let angle = PI / 4.0 + way[1].atan2(way[0]);
        out.tower(
            &ngon(p(0.14, 0.3), 0.034, 4, angle),
            STOREY * 7.0,
            shade(plaster, 0.9),
            Some((0.06, rgb_of(TILES[0]))),
        );
    }
}

/// Where the segment from `a` to `b` crosses the one from `c` to `d`: how far along the first (0 to 1).
fn meet(a: P2, b: P2, c: P2, d: P2) -> Option<f32> {
    let (r, q) = (sub(b, a), sub(d, c));
    let cross = r[0] * q[1] - r[1] * q[0];
    if cross.abs() < 1e-12 {
        return None;
    }
    let w = sub(c, a);
    let (t, u) = ((w[0] * q[1] - w[1] * q[0]) / cross, (w[0] * r[1] - w[1] * r[0]) / cross);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// A bridge from `a` to `b` on piers, its deck between parapets; `covered`, under a roof on arcades (Pavia's).
fn bridge(out: &mut Geometry, a: P2, b: P2, covered: bool, stone: Rgb, tiles: Rgb) {
    let from = out.positions.len();
    let way = unit(sub(b, a));
    let side = turn(way);
    let (a, b) = (sub(a, mul(way, 0.03)), add(b, mul(way, 0.03)));
    let wide = 0.034;
    let deck = [sub(a, mul(side, wide)), sub(b, mul(side, wide)), add(b, mul(side, wide)), add(a, mul(side, wide))];
    // One piece, each of its ends on its own bank (the piece follows the lie of the land), its piers carried down
    // into the riverbed.
    let foot = lerp(a, b, 0.5);
    for end in [a, b] {
        out.prism(foot, &framed(end, way, side, (-0.03, 0.03), (-wide, wide)), 0.0, 0.022, shade(stone, 0.9), STONE);
    }
    out.prism(foot, &deck, 0.022, 0.04, stone, STONE);
    for hand in [-1.0, 1.0] {
        let (o, i) = (mul(side, hand * wide), mul(side, hand * (wide - 0.007)));
        out.prism(foot, &[add(a, i), add(b, i), add(b, o), add(a, o)], 0.04, 0.053, shade(stone, 0.95), STONE);
    }
    let long = length(sub(b, a));
    let piers = (long / 0.09) as usize;
    for k in 1..=piers {
        let at = lerp(a, b, k as f32 / (piers + 1) as f32);
        let pier = framed(at, way, side, (-0.014, 0.014), (-wide * 1.15, wide * 1.15));
        out.prism(foot, &pier, -0.04, 0.03, shade(stone, 0.88), STONE);
    }
    if covered {
        out.walls(foot, &deck, 0.04, 0.1, stone, ARCADE, (BAY, STOREY, 0.0), 0.7);
        out.roof(foot, &deck, 0.1, 0.035, tiles, stone, false);
    }
    // Each end on its own bank (the user, 20 November: bridges seen turned "look like ending in the middle of the
    // river"): stood level on the higher bank, a bridge hung over the lower one, its far end seen from the side out
    // over the water.
    out.following(from);
}

/// What a river bridge carries (`data/map/towns-1490.json`'s `kind`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Span {
    /// Stone (or brick) arches between parapets: Florence's Carraia and Santa Trinita, Verona's Ponte Pietra.
    Plain,
    /// Two rows of shops on it, their backrooms out over the water on brackets (the Ponte Vecchio's, the butchers'
    /// from 1442).
    Shops,
    /// A small chapel or a hermit's cell on each pier (the Rubaconte's: Saints Catherine, Barbara and Lawrence).
    Chapels,
    /// Under a roof on arcades (Pavia's Ponte Coperto).
    Roofed,
    /// Battlemented, a tower over its piers (Verona's Ponte Scaligero).
    Fortified,
}

impl Span {
    pub(crate) fn of(kind: &str) -> Self {
        match kind {
            "shops" => Span::Shops,
            "chapels" => Span::Chapels,
            "roofed" => Span::Roofed,
            "fortified" => Span::Fortified,
            _ => Span::Plain,
        }
    }
}

/// A river bridge from `a` to `b` (each end on its bank), of `stone`, as the bridges of 1490 stood (the user, 2
/// December, of the pale decks: real bridges are "stone arches in the colour of the town's stone or brick, with
/// parapets"): its arches on piers with cutwaters up and down stream, the spandrels of its own stone over each arch's
/// dark vault, its road between parapets; and what its `span` carries.
pub(crate) fn arched(out: &mut Geometry, a: P2, b: P2, span: Span, stone: Rgb, tiles: Rgb) {
    let from = out.positions.len();
    let way = unit(sub(b, a));
    let side = turn(way);
    let (a, b) = (sub(a, mul(way, 0.03)), add(b, mul(way, 0.03)));
    let long = length(sub(b, a));
    let foot = lerp(a, b, 0.5);
    let seed = ((a[0] * 997.0) as i32) ^ ((b[1] * 991.0) as i32);
    let wide = match span {
        Span::Shops => 0.07,
        Span::Roofed => 0.04,
        _ => 0.034,
    };
    let (deck, crown, spring) = (0.042, 0.03, 0.004);
    let along = |t: f32| add(a, mul(way, t));
    let edge = |t: f32, hand: f32, by: f32| add(along(t), mul(side, hand * by));
    let (body, dark, parapet) = (stone, shade(stone, 0.42), shade(stone, 1.06));
    // Its abutments on the banks.
    for (t0, t1) in [(0.0, 0.035), (long - 0.035, long)] {
        let q = [edge(t0, -1.0, wide), edge(t1, -1.0, wide), edge(t1, 1.0, wide), edge(t0, 1.0, wide)];
        out.prism(foot, &q, -0.04, deck, shade(body, 0.95), STONE);
    }
    // Its arches: as many as its length takes (the Ponte Vecchio's three, the Rubaconte's nine), a pier between each.
    let n = match span {
        Span::Shops => 3,
        Span::Chapels => ((long - 0.07) / 0.065).round().max(3.0) as usize,
        _ => ((long - 0.07) / 0.1).round().max(2.0) as usize,
    };
    let pier_half = 0.011;
    let (s0, s1) = (0.035, long - 0.035);
    let pier_at = |k: usize| s0 + (s1 - s0) * k as f32 / n as f32;
    for k in 1..n {
        let t = pier_at(k);
        let q = [
            edge(t - pier_half, -1.0, wide),
            edge(t + pier_half, -1.0, wide),
            edge(t + pier_half, 1.0, wide),
            edge(t - pier_half, 1.0, wide),
        ];
        out.prism(foot, &q, -0.04, deck, shade(body, 0.9), STONE);
        for hand in [-1.0, 1.0] {
            let cut = [edge(t - pier_half, hand, wide), edge(t + pier_half, hand, wide), edge(t, hand, wide + 0.022)];
            out.prism(foot, &cut, -0.04, crown - 0.004, shade(body, 0.86), STONE);
        }
    }
    // Each arch's spandrels over its curve on both faces, its vault dark beneath.
    let steps = 4;
    for k in 0..n {
        let (t0, t1) = (
            pier_at(k) + if k == 0 { 0.0 } else { pier_half },
            pier_at(k + 1) - if k + 1 == n { 0.0 } else { pier_half },
        );
        let curve = |i: usize| {
            let f = i as f32 / steps as f32;
            (t0 + (t1 - t0) * f, spring + (crown - spring) * (PI * f).sin().max(0.0).powf(0.6))
        };
        for i in 0..steps {
            let ((ta, ya), (tb, yb)) = (curve(i), curve(i + 1));
            for hand in [-1.0, 1.0] {
                let (p, q) = (edge(ta, hand, wide), edge(tb, hand, wide));
                out.face(
                    &[up(p, ya), up(q, yb), up(q, deck), up(p, deck)],
                    &[
                        [ta / BAY, ya / STOREY],
                        [tb / BAY, yb / STOREY],
                        [tb / BAY, deck / STOREY],
                        [ta / BAY, deck / STOREY],
                    ],
                    foot,
                    [side[0] * hand, 0.0, side[1] * hand],
                    &[shade(body, 0.86), shade(body, 0.86), body, body],
                    STONE,
                );
            }
            let (p0, p1, q1, q0) =
                (edge(ta, -1.0, wide), edge(ta, 1.0, wide), edge(tb, 1.0, wide), edge(tb, -1.0, wide));
            out.face(
                &[up(p0, ya), up(p1, ya), up(q1, yb), up(q0, yb)],
                &[[0.0, 0.0]],
                foot,
                [0.0, -1.0, 0.0],
                &[dark],
                STONE,
            );
        }
    }
    // Its road, and its parapets (battlemented on a fortified bridge).
    let road = [edge(0.0, -1.0, wide), edge(long, -1.0, wide), edge(long, 1.0, wide), edge(0.0, 1.0, wide)];
    out.top(foot, &road, deck, shade(body, 0.8), STONE);
    for hand in [-1.0, 1.0] {
        let rail = [
            edge(0.0, hand, wide),
            edge(long, hand, wide),
            edge(long, hand, wide - 0.006),
            edge(0.0, hand, wide - 0.006),
        ];
        if span == Span::Fortified {
            out.walls(
                foot,
                &rail,
                deck,
                deck + 0.03 + MERLON * 0.5,
                parapet,
                BATTLEMENT,
                (MERLON * 0.5, deck + 0.03, 0.0),
                0.8,
            );
            out.top(foot, &rail, deck + 0.03, parapet, STONE);
        } else {
            out.prism(foot, &rail, deck, deck + 0.012, parapet, STONE);
        }
    }
    match span {
        Span::Plain => {}
        Span::Shops => {
            // Shops wall to wall along both sides but at its middle, where the road opens on the river; each its own
            // width, height and plaster, its back room hung out over the water.
            let plasters =
                [(0.86, 0.66, 0.44), (0.8, 0.6, 0.42), (0.9, 0.76, 0.56), (0.76, 0.55, 0.38), (0.84, 0.7, 0.5)];
            let mut i = 0;
            for hand in [-1.0f32, 1.0] {
                for (u0, u1) in [(0.06, 0.44), (0.56, 0.94)] {
                    let mut t = u0 * long;
                    while t < u1 * long - 0.012 {
                        let h = hash(seed, i, 0x5b0b);
                        i += 1;
                        let w = 0.018 + 0.014 * h;
                        let t1 = (t + w).min(u1 * long);
                        let (inner, outer) = (wide - 0.026, wide + 0.006 + 0.01 * hash(seed, i, 0x77));
                        let q =
                            [edge(t, hand, inner), edge(t1, hand, inner), edge(t1, hand, outer), edge(t, hand, outer)];
                        let c = plasters[(h * 5.0) as usize % 5];
                        let tall = deck + STOREY * (1.6 + 1.1 * hash(seed, i, 0x3a));
                        out.walls(foot, &q, crown - 0.006, tall, rgb(c.0, c.1, c.2), PLASTER, (BAY, STOREY, 0.0), 0.8);
                        out.roof(foot, &q, tall, 0.012, shade(tiles, 0.9 + 0.2 * h), rgb(c.0, c.1, c.2), false);
                        t = t1;
                    }
                }
            }
        }
        Span::Chapels => {
            // On each pier, now on one face and now the other, a little chapel or a hermit's cell.
            for k in 1..n {
                let t = pier_at(k);
                let hand = if k % 2 == 0 { 1.0 } else { -1.0 };
                let q = [
                    edge(t - 0.016, hand, wide - 0.012),
                    edge(t + 0.016, hand, wide - 0.012),
                    edge(t + 0.016, hand, wide + 0.016),
                    edge(t - 0.016, hand, wide + 0.016),
                ];
                let wall = shade(rgb(0.86, 0.76, 0.6), 0.92 + 0.12 * hash(seed, k as i32, 0xc4));
                out.hall(&q, deck + STOREY * 1.1, wall, PLASTER, STOREY, tiles, false);
            }
        }
        Span::Roofed => {
            out.walls(foot, &road, deck, deck + 0.06, stone, ARCADE, (BAY, STOREY, 0.0), 0.7);
            out.roof(foot, &road, deck + 0.06, 0.03, tiles, stone, false);
            // Its chapel at the middle.
            let mid = 0.5 * long;
            let q = [
                edge(mid - 0.025, 1.0, wide),
                edge(mid + 0.025, 1.0, wide),
                edge(mid + 0.025, 1.0, wide + 0.03),
                edge(mid - 0.025, 1.0, wide + 0.03),
            ];
            out.hall(&q, deck + 0.08, shade(stone, 1.05), BRICK, STOREY, tiles, false);
        }
        Span::Fortified => {
            for k in [0, n] {
                let t = if k == 0 { 0.02 } else { long - 0.02 };
                let q = [
                    edge(t - 0.02, -1.0, wide + 0.005),
                    edge(t + 0.02, -1.0, wide + 0.005),
                    edge(t + 0.02, 1.0, wide + 0.005),
                    edge(t - 0.02, 1.0, wide + 0.005),
                ];
                out.walls(
                    foot,
                    &q,
                    deck,
                    deck + 0.09 + MERLON * 0.5,
                    stone,
                    BATTLEMENT,
                    (MERLON * 0.5, deck + 0.09, 0.0),
                    0.75,
                );
                out.top(foot, &q, deck + 0.09, shade(stone, 0.8), STONE);
            }
        }
    }
    // Each end on its own bank (`bridge`).
    out.following(from);
}

/// A round bell tower in galleries of arcades, leaning `lean` (sideways per unit of height) as Pisa's does.
fn leaning_tower(out: &mut Geometry, at: P2, radius: f32, tall: f32, lean: P2, color: Rgb) {
    let sides = 12;
    let ring = ngon(at, radius, sides, 0.0);
    let tiers = 7;
    for tier in 0..tiers {
        let (y0, y1) = (tall * tier as f32 / tiers as f32, tall * (tier + 1) as f32 / tiers as f32);
        let (s0, s1) = (mul(lean, y0), mul(lean, y1));
        for k in 0..sides {
            let (a, b) = (ring[k], ring[(k + 1) % sides]);
            let out_way = sub(lerp(a, b, 0.5), at);
            let wide = length(sub(b, a)) / BAY;
            let high = (y1 - y0) / STOREY;
            out.face(
                &[up(add(a, s0), y0), up(add(b, s0), y0), up(add(b, s1), y1), up(add(a, s1), y1)],
                &[[0.0, 0.0], [wide, 0.0], [wide, high], [0.0, high]],
                at,
                [out_way[0], 0.0, out_way[1]],
                &[color],
                if tier == 0 { STONE } else { ARCADE },
            );
        }
    }
    let crown: Vec<P2> = ring.iter().map(|p| add(*p, mul(lean, tall))).collect();
    out.top(at, &crown, tall, shade(color, 0.9), STONE);
    let belfry: Vec<P2> = ngon(add(at, mul(lean, tall)), radius * 0.7, sides, 0.0);
    out.walls(at, &belfry, tall, tall + 0.06, color, ARCADE, (BAY, STOREY, 0.0), 0.8);
    out.top(at, &belfry, tall + 0.06, shade(color, 0.9), STONE);
}

/// The Colosseum as it stood in 1490, a ruin quarried for its stone: its oval of arcades four storeys high, broken
/// down over a stretch of its round, the arena inside. `way` its long axis.
fn colosseum(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2) {
    let side = turn(way);
    let n = 28;
    let ring = |a: f32, b: f32| -> Vec<P2> {
        (0..n)
            .map(|k| {
                let t = TAU * k as f32 / n as f32;
                add(at, add(mul(way, a * t.cos()), mul(side, b * t.sin())))
            })
            .collect()
    };
    let (outer, inner) = (ring(0.2, 0.165), ring(0.13, 0.095));
    let travertine = rgb(0.85, 0.79, 0.65);
    soil.lay(&ring(0.13, 0.095), &[[1.0, 0.0]], rgb(0.66, 0.57, 0.43), EARTH);
    for k in 0..n {
        let next = (k + 1) % n;
        let broken = (k as f32 / n as f32 - 0.62).abs() < 0.13;
        let tall = if broken { 0.07 + 0.03 * ((k % 3) as f32) } else { 0.17 };
        let piece = [outer[k], outer[next], inner[next], inner[k]];
        out.walls(middle(&piece), &piece, 0.0, tall, travertine, ARCADE, (BAY, STOREY, 0.0), 0.7);
        out.top(middle(&piece), &piece, tall, shade(travertine, 0.85), STONE);
    }
}

/// Castel Sant'Angelo, Hadrian's tomb made the popes' fortress: its round drum on a square base, a tower at each of
/// the base's corners, the palace on its top.
fn castle_of_the_angel(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2, stone: Rgb, tiles: Rgb) {
    let side = turn(way);
    let base = framed(at, way, side, (-0.16, 0.16), (-0.16, 0.16));
    soil.lay(&framed(at, way, side, (-0.2, 0.2), (-0.2, 0.2)), &[[1.0, 0.0]], rgb(0.64, 0.55, 0.42), EARTH);
    out.walls(at, &base, 0.0, 0.07 + MERLON, stone, BATTLEMENT, (MERLON, 0.07, 0.0), 0.7);
    out.top(at, &base, 0.07, shade(stone, 0.85), STONE);
    for corner in base {
        out.great_tower(corner, 0.035, 10, 0.0, 0.1, stone, None);
    }
    let drum = ngon(at, 0.11, 16, 0.0);
    out.walls(at, &drum, 0.0, 0.22, shade(stone, 1.04), STONE, (BAY, STOREY, 0.0), 0.75);
    out.top(at, &drum, 0.22, shade(stone, 0.85), STONE);
    out.hall(
        &framed(at, way, side, (-0.05, 0.05), (-0.04, 0.04)),
        0.3,
        rgb(0.86, 0.74, 0.56),
        PLASTER,
        STOREY,
        tiles,
        false,
    );
}

/// Old St Peter's, Constantine's basilica over the apostle's tomb: its long nave between lower aisles, the transept
/// across its head, the atrium before it, its bell tower.
fn old_st_peters(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2, tiles: Rgb) {
    let side = turn(way);
    let q = |u: (f32, f32), v: (f32, f32)| framed(at, way, side, u, v);
    let brick = rgb(0.76, 0.6, 0.46);
    soil.lay(&q((-0.34, 0.3), (-0.17, 0.17)), &[[1.0, 0.0]], rgb(0.78, 0.7, 0.56), PAVED);
    out.hall(&q((-0.12, 0.22), (-0.06, 0.06)), 0.17, brick, BRICK, STOREY, tiles, false);
    for v in [(-0.12, -0.06), (0.06, 0.12)] {
        out.hall(&q((-0.12, 0.2), v), 0.1, brick, BRICK, STOREY, tiles, false);
    }
    out.hall(&q((0.2, 0.28), (-0.15, 0.15)), 0.16, brick, BRICK, STOREY, tiles, false);
    // The atrium: porticoes around a court before the front.
    for (u, v) in [((-0.32, -0.14), (-0.11, -0.08)), ((-0.32, -0.14), (0.08, 0.11)), ((-0.32, -0.29), (-0.08, 0.08))] {
        out.hall(&q(u, v), 0.06, rgb(0.84, 0.76, 0.6), ARCADE, STOREY, tiles, false);
    }
    let bell = add(at, add(mul(way, -0.16), mul(side, 0.13)));
    out.tower(&ngon(bell, 0.03, 4, PI / 4.0 + way[1].atan2(way[0])), 0.3, brick, Some((0.07, tiles)));
}

/// A market stall: its goods on a trestle under an awning of colored cloth.
fn stall(out: &mut Geometry, at: P2, way: P2, rng: &mut Rng) {
    let side = turn(way);
    let cover = framed(at, way, side, (-0.0275, 0.0275), (-0.02, 0.02));
    let goods = framed(at, way, side, (-0.02, 0.02), (-0.012, 0.012));
    let cloth = rgb_of(rng.pick(&[
        (0.72, 0.22, 0.17),
        (0.88, 0.82, 0.66),
        (0.22, 0.36, 0.55),
        (0.8, 0.6, 0.22),
        (0.32, 0.46, 0.3),
    ]));
    out.prism(at, &goods, 0.0, 0.014, rgb(0.46, 0.34, 0.22), WOOD);
    out.face(
        &[up(cover[0], 0.03), up(cover[1], 0.03), up(cover[2], 0.047), up(cover[3], 0.047)],
        &[[0.0, 0.0]],
        at,
        [0.0, 1.0, 0.0],
        &[shade(cloth, 0.82), shade(cloth, 0.82), cloth, cloth],
        PLAIN,
    );
}

/// A ropewalk by the shore, where the city's cordage is spun: a long low shed, open at its ends. From `a` to `b`
/// along its length, `back` away from the road.
fn ropewalk(out: &mut Geometry, a: P2, b: P2, back: P2) {
    let shed = [a, b, add(b, mul(back, 0.032)), add(a, mul(back, 0.032))];
    out.hall(&shed, 0.022, rgb(0.52, 0.4, 0.28), WOOD, STOREY, rgb_of(TILES[3]), false);
}

/// The town's own coordinates: along the smoothed shore (s, 0 at the seat's waterfront) and inland from it (t).
struct Frame {
    base: Vec<P2>,
    inland: Vec<P2>,
    /// The true shore, traced at the same steps: where the quay runs.
    shore: Vec<P2>,
    step: f32,
    zero: usize,
}

impl Frame {
    /// How far along the shore each way from the seat the county's land runs (a little and a way inland).
    fn room(&self, ground: &Ground, county: u16, half: f32) -> (f32, f32) {
        let own = |p: P2| {
            let c = ground.county(p);
            c == county || c == 0
        };
        let along = |hand: f32| -> f32 {
            let mut s = 0.0;
            while s < 2.0 * half + 1.0 && own(self.at(hand * (s + 0.1), 0.3)) && own(self.at(hand * (s + 0.1), 0.9)) {
                s += 0.1;
            }
            hand * s
        };
        (along(-1.0), along(1.0))
    }

    /// An inland town's: a straight line along `way` through `at`, set back `across` so that the town lies on both
    /// sides of its axis (`t` from 0 at its lower edge, the seat at `across`), `reach` each way.
    fn straight(at: P2, way: P2, across: f32, reach: f32) -> Self {
        let step = 0.05;
        let count = (reach / step) as usize;
        let inland = turn(way);
        let foot = sub(at, mul(inland, across));
        let base: Vec<P2> = (0..=2 * count).map(|k| add(foot, mul(way, (k as f32 - count as f32) * step))).collect();
        Self { inland: vec![inland; base.len()], shore: base.clone(), base, step, zero: count }
    }

    /// Along the shore by `site`, `reach` map pixels each way; `None` if the seat is not by the water.
    fn new(ground: &Ground, at: P2, reach: f32) -> Option<Self> {
        // Down to the water from the seat.
        let mut p = at;
        for _ in 0..60 {
            let d = ground.shore(p);
            if d.abs() < 0.01 {
                break;
            }
            let g = ground.inland(p);
            let steep = dot(g, g).max(0.05);
            p = sub(p, mul(g, (d / steep).clamp(-0.5, 0.5)));
        }
        // A seat more than some 5 map pixels from the water is inland.
        if ground.shore(p).abs() > 0.05 || length(sub(p, at)) * ground.scale > 5.2 {
            return None;
        }
        // Along it both ways, kept on the shore line.
        let step = 0.05;
        let count = (reach / step) as usize;
        let walk = |way: f32| -> Vec<P2> {
            let mut out = Vec::with_capacity(count);
            let mut q = p;
            for _ in 0..count {
                let g = unit(ground.inland(q));
                q = add(q, mul(turn(g), way * step));
                for _ in 0..3 {
                    let g = ground.inland(q);
                    q = sub(q, mul(g, ground.shore(q) / dot(g, g).max(0.05)));
                }
                out.push(q);
            }
            out
        };
        let mut shore: Vec<P2> = walk(-1.0);
        shore.reverse();
        let zero = shore.len();
        shore.push(p);
        shore.extend(walk(1.0));
        // The base line: the shore without its small turns.
        let mut base = shore.clone();
        let window = (1.0 / step) as usize;
        for _ in 0..3 {
            let before = base.clone();
            for i in 0..base.len() {
                let (from, to) = (i.saturating_sub(window), (i + window).min(base.len() - 1));
                base[i] = middle(&before[from..=to]);
            }
        }
        let inland: Vec<P2> = (0..base.len())
            .map(|i| {
                let along = sub(base[(i + 1).min(base.len() - 1)], base[i.saturating_sub(1)]);
                let n = unit(turn(along));
                if dot(n, ground.inland(shore[i])) < 0.0 { mul(n, -1.0) } else { n }
            })
            .collect();
        Some(Self { base, inland, shore, step, zero })
    }

    fn index(&self, s: f32) -> (usize, f32) {
        let f = (s / self.step + self.zero as f32).clamp(0.0, (self.base.len() - 1) as f32 - 1e-3);
        (f as usize, f.fract())
    }

    /// The map point `s` along the shore and `t` inland.
    fn at(&self, s: f32, t: f32) -> P2 {
        let (i, f) = self.index(s);
        add(lerp(self.base[i], self.base[i + 1], f), mul(lerp(self.inland[i], self.inland[i + 1], f), t))
    }

    /// The way inland at `s`.
    fn inland(&self, s: f32) -> P2 {
        let (i, f) = self.index(s);
        unit(lerp(self.inland[i], self.inland[i + 1], f))
    }

    /// The true shore at `s`.
    fn shore(&self, s: f32) -> P2 {
        let (i, f) = self.index(s);
        lerp(self.shore[i], self.shore[i + 1], f)
    }
}

/// A block of the town between its streets: from s0 to s1 along the shore and t0 to t1 inland.
#[derive(Clone, Copy, Debug)]
struct Block {
    s0: f32,
    s1: f32,
    t0: f32,
    t1: f32,
}

impl Block {
    fn center(&self) -> P2 {
        [(self.s0 + self.s1) / 2.0, (self.t0 + self.t1) / 2.0]
    }
}

const PLASTERS: [(f32, f32, f32); 9] = [
    (0.87, 0.81, 0.67),
    (0.83, 0.68, 0.42),
    (0.85, 0.62, 0.5),
    (0.89, 0.79, 0.54),
    (0.8, 0.56, 0.5),
    (0.9, 0.87, 0.82),
    (0.76, 0.66, 0.52),
    (0.86, 0.74, 0.62),
    (0.7, 0.67, 0.62),
];
const TILES: [(f32, f32, f32); 8] = [
    (0.63, 0.36, 0.26),
    (0.68, 0.42, 0.3),
    (0.56, 0.33, 0.25),
    (0.71, 0.48, 0.35),
    (0.6, 0.38, 0.29),
    (0.5, 0.31, 0.25),
    (0.67, 0.5, 0.39),
    (0.58, 0.41, 0.33),
];

/// What a town of a `style` is built of: whether of brick, the stone of its walls and of its bridges, its marble,
/// its churches' color and stuff.
#[derive(Clone, Copy)]
struct Stuff {
    style: u8,
    brick: bool,
    stone: Rgb,
    pale_stone: Rgb,
    marble: Rgb,
    church: (Rgb, f32),
}

impl Stuff {
    /// The Po plain's brick (Pavia's walls, castles, towers and churches, Cremona's, Piacenza's); Tuscany's golden
    /// stone and striped marble; Rome's brick and tufa; the south's pale tuff and limestone; Liguria's stone.
    fn of(style: u8) -> Self {
        Stuff {
            style,
            brick: style == LOMBARD,
            stone: match style {
                LOMBARD => rgb(0.68, 0.43, 0.32),
                TUSCAN => rgb(0.74, 0.62, 0.44),
                ROMAN => rgb(0.74, 0.5, 0.38),
                SOUTHERN => rgb(0.86, 0.75, 0.53),
                _ => rgb(0.77, 0.67, 0.5),
            },
            pale_stone: rgb(0.84, 0.77, 0.62),
            marble: rgb(0.91, 0.88, 0.8),
            // Its churches: striped marble in Liguria and Tuscany, brick in the Po plain, travertine and pale stone
            // south.
            church: match style {
                LOMBARD => (rgb(0.76, 0.5, 0.38), BRICK),
                ROMAN => (rgb(0.86, 0.8, 0.68), STONE),
                SOUTHERN => (rgb(0.89, 0.85, 0.74), STONE),
                _ => (rgb(0.91, 0.88, 0.8), STRIPED),
            },
        }
    }

    /// Its houses' plaster from `c`: Tuscany's ochres, the south's whitewash.
    fn plaster(&self, c: Rgb) -> Rgb {
        let toward =
            |to: Rgb, k: f32| [c[0] + (to[0] - c[0]) * k, c[1] + (to[1] - c[1]) * k, c[2] + (to[2] - c[2]) * k];
        match self.style {
            TUSCAN => toward(rgb(0.84, 0.68, 0.48), 0.35),
            SOUTHERN => toward(rgb(0.93, 0.9, 0.82), 0.55),
            _ => c,
        }
    }

    /// The stone of its bridges.
    /// (Its own stone or brick, as its walls: the user, 2 December, of pale decks reading as white sticks.)
    fn bridges(&self) -> Rgb {
        self.stone
    }
}

/// What a precinct holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Citadel,
    Palace,
    Cathedral,
    Market,
    Basilica,
    Friary,
    // Last, so the others keep the numbers their layouts are seeded by.
    Rocca,
}

/// A turn of the town's wall: a tower stands here, and a gate between it and the next if `gate`.
struct Node {
    at: P2,
    gate: bool,
    corner: bool,
}

/// What the town's great buildings are built with: its own coordinates, its stone, marble and tiles.
struct Town<'a> {
    frame: &'a Frame,
    stone: Rgb,
    marble: Rgb,
    tiles: Rgb,
    /// What its churches are built of: their color and stuff.
    church: (Rgb, f32),
    /// Its own landmarks (`Site::special`).
    special: u8,
    /// Whether its cathedral had a dome over its crossing in 1490 (`towns-1490.json`'s `dome`: Siena's).
    dome: bool,
}

impl Town<'_> {
    fn at(&self, s: f32, t: f32) -> P2 {
        self.frame.at(s, t)
    }

    /// Four corners in the town's coordinates, the first side along the shore.
    fn quad(&self, s0: f32, s1: f32, t0: f32, t1: f32) -> [P2; 4] {
        [self.at(s0, t0), self.at(s1, t0), self.at(s1, t1), self.at(s0, t1)]
    }

    /// The same, the first side running inland.
    fn deep(&self, s0: f32, s1: f32, t0: f32, t1: f32) -> [P2; 4] {
        [self.at(s0, t0), self.at(s0, t1), self.at(s1, t1), self.at(s1, t0)]
    }

    /// The angle that squares a four-sided tower with the streets at `s`.
    fn square(&self, s: f32) -> f32 {
        let inland = self.frame.inland(s);
        PI / 4.0 + inland[1].atan2(inland[0])
    }

    /// The cathedral: a cross of striped marble under a dome, its screen front to its square, an apse behind, its
    /// bell tower beside it and its baptistery before it.
    fn cathedral(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, rng: &mut Rng) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.04, t1 + 0.04), &[[1.0, 0.0]], rgb(0.8, 0.7, 0.54), PAVED);
        let ((marble, banded), tiles) = (self.church, self.tiles);
        let grand = (BAY, STOREY, 0.0);
        let (x0, x1) = (s0 + 0.3, s1 - 0.09);
        let mid = (t0 + t1) / 2.0 - 0.02;
        let nave = self.quad(x0, x1, mid - 0.065, mid + 0.065);
        let foot = middle(&nave);
        for side in [-1.0f32, 1.0] {
            let aisle = self.quad(x0, x1 - 0.1, mid + side * 0.065, mid + side * 0.125);
            out.walls(foot, &aisle, 0.0, 0.14, marble, banded, grand, 0.7);
            out.face(
                &[up(aisle[3], 0.14), up(aisle[2], 0.14), up(aisle[1], 0.19), up(aisle[0], 0.19)],
                &[[0.0, 0.0], [12.0, 0.0], [12.0, 2.0], [0.0, 2.0]],
                foot,
                [0.0, 1.0, 0.0],
                &[shade(tiles, 0.82), shade(tiles, 0.82), tiles, tiles],
                ROOF,
            );
        }
        out.walls(foot, &nave, 0.0, 0.27, marble, banded, grand, 0.7);
        out.roof(foot, &nave, 0.27, 0.06, tiles, marble, false);
        let xc = x1 - 0.17;
        let transept = self.deep(xc - 0.06, xc + 0.06, mid - 0.19, mid + 0.19);
        out.walls(foot, &transept, 0.0, 0.27, marble, banded, grand, 0.7);
        out.roof(foot, &transept, 0.27, 0.06, tiles, marble, false);
        // The dome over the crossing, on its drum, with its lantern, only where the cathedral had one in 1490 (the user,
        // 2 December: "There are blue domed churches all over the Italy in our game, but it seems not in the
        // Catena"): Florence's is Brunelleschi's, far greater than any other, its eight red sails between white ribs;
        // Pisa's and Siena's lead-covered. Elsewhere its crossing under its roofs.
        let crossing = self.at(xc, mid);
        let domed = self.special == FLORENCE || self.special == PISA || self.dome;
        let (radius, drum, rise) = if self.special == FLORENCE { (0.17, 0.45, 0.22) } else { (0.09, 0.37, 0.1) };
        let covering = if self.special == FLORENCE { tiles } else { LEAD_GREY };
        if domed {
            out.walls(foot, &ngon(crossing, radius, 8, 0.4), 0.27, drum, marble, STONE, grand, 1.0);
            out.dome(
                foot,
                crossing,
                radius * 1.045,
                8,
                0.4,
                drum,
                rise,
                covering,
                if covering == tiles { ROOF } else { LEAD },
            );
        }
        if self.special == FLORENCE {
            for corner in ngon(crossing, radius * 1.05, 8, 0.4) {
                let rib = [crossing, corner];
                for k in 0..6 {
                    let (f0, f1) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                    let lift = |f: f32| drum + rise * (1.0 - (1.0 - f) * (1.0 - f)).sqrt() * 0.98 + 0.006;
                    let (a, b) = (lerp(rib[1], rib[0], f0), lerp(rib[1], rib[0], f1));
                    let side = mul(unit(turn(sub(b, a))), 0.006);
                    out.face(
                        &[
                            up(sub(a, side), lift(f0)),
                            up(add(a, side), lift(f0)),
                            up(add(b, side), lift(f1)),
                            up(sub(b, side), lift(f1)),
                        ],
                        &[[0.0, 0.0]],
                        foot,
                        [0.0, 1.0, 0.0],
                        &[marble],
                        PLAIN,
                    );
                }
            }
        }
        if domed {
            let lantern = ngon(crossing, 0.02 + 0.1 * (radius - 0.09), 8, 0.4);
            out.walls(foot, &lantern, drum + rise * 0.9, drum + rise * 0.9 + 0.04, marble, STONE, grand, 1.0);
            out.spire(foot, &lantern, drum + rise * 0.9 + 0.04, 0.045, marble, STONE);
        }
        let apse = ngon(self.at(x1, mid), 0.07, 8, rng.unit());
        out.walls(foot, &apse, 0.0, 0.2, marble, banded, grand, 0.7);
        out.spire(foot, &apse, 0.2, 0.05, tiles, ROOF);
        // The front: a screen broader than the nave, its middle higher.
        let front = self.deep(x0 - 0.016, x0, mid - 0.13, mid + 0.13);
        out.walls(foot, &front, 0.0, 0.2, marble, banded, grand, 0.7);
        out.top(foot, &front, 0.2, marble, STONE);
        out.prism(foot, &self.deep(x0 - 0.016, x0, mid - 0.07, mid + 0.07), 0.2, 0.32, marble, banded);
        // The bell tower: Giotto's in Florence, tall and square without a spire; Pisa's, round and leaning, behind the
        // apse.
        let (bs, bt) = (x0 + 0.07, mid + 0.215);
        let bell = self.at(bs, bt);
        let angle = self.square(bs);
        if self.special == PISA {
            leaning_tower(out, self.at(x1 + 0.02, mid + 0.17), 0.045, 0.5, mul(self.frame.inland(x1), 0.1), marble);
        } else if self.special == FLORENCE {
            out.walls(bell, &ngon(bell, 0.055, 4, angle), 0.0, 0.84, marble, banded, grand, 0.7);
            out.prism(bell, &ngon(bell, 0.062, 4, angle), 0.84, 0.87, marble, STONE);
        } else {
            out.walls(bell, &ngon(bell, 0.06, 4, angle), 0.0, 0.56, marble, banded, grand, 0.7);
            out.prism(bell, &ngon(bell, 0.068, 4, angle), 0.56, 0.62, marble, STONE);
            out.spire(bell, &ngon(bell, 0.056, 4, angle), 0.62, 0.17, tiles, ROOF);
        }
        // The baptistery, eight-sided under its own dome.
        let font = self.at(s0 + 0.13, mid);
        out.walls(font, &ngon(font, 0.085, 8, 0.2), 0.0, 0.15, marble, banded, grand, 0.7);
        out.dome(font, font, 0.089, 8, 0.2, 0.15, 0.075, tiles, ROOF);
        out.spire(font, &ngon(font, 0.014, 6, 0.0), 0.222, 0.04, marble, STONE);
        monument(out, self.at(s0 + 0.1, t1 - 0.07), 2);
    }

    /// The palace: four wings around a court, an arcade on its square, and its tall tower with a turret on its
    /// crown; a column on the square before it.
    fn palace(&self, out: &mut Geometry, soil: &mut Geometry, b: Block) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.1, t1 + 0.04), &[[1.0, 1.0]], rgb(0.74, 0.52, 0.4), PAVED);
        let plaster = rgb(0.85, 0.71, 0.5);
        let tiles = shade(self.tiles, 0.95);
        let (sa, sb, ta, tb) = (s0 + 0.02, s1 - 0.02, t0 + 0.12, t1 - 0.02);
        let wing = 0.09;
        let storey = STOREY * 1.35;
        let tall = storey * 4.0;
        out.hall(&self.quad(sa, sb, ta, ta + wing), tall, plaster, ARCADE, storey, tiles, true);
        out.hall(&self.quad(sa, sb, tb - wing, tb), tall, plaster, PLASTER, storey, tiles, true);
        out.hall(&self.deep(sa, sa + wing, ta + wing, tb - wing), tall * 0.9, plaster, PLASTER, storey, tiles, false);
        out.hall(&self.deep(sb - wing, sb, ta + wing, tb - wing), tall * 0.9, plaster, PLASTER, storey, tiles, false);
        // Its tower; the Palazzo Vecchio's in Florence, the tallest in the town.
        let at = self.at(sa + 0.09, ta + 0.045);
        let angle = self.square(sa);
        let tall = if self.special == FLORENCE { 0.8 } else { 0.56 };
        out.great_tower(at, 0.06, 4, angle, tall, shade(self.stone, 1.04), None);
        let turret = ngon(at, 0.032, 4, angle);
        out.walls(at, &turret, tall, tall + 0.11 + 0.028, self.stone, BATTLEMENT, (0.028, 0.11, 0.0), 0.9);
        out.top(at, &turret, tall + 0.11, shade(self.stone, 0.8), STONE);
        monument(out, self.at((s0 + s1) / 2.0 + 0.12, t0 + 0.02), 0);
    }

    /// The citadel: its own curtain from round tower to round tower around a ward, a gate toward the town, its
    /// great keep and its hall; greater, with more towers and a second hall, in a great city.
    fn citadel(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, great: bool) {
        let Block { s0, s1, t0, t1 } = b;
        let stone = shade(self.stone, 0.92);
        soil.lay(&self.quad(s0 - 0.06, s1 + 0.06, t0 - 0.06, t1 + 0.08), &[[1.0, 0.1]], rgb(0.62, 0.52, 0.38), EARTH);
        let (sm, tm) = ((s0 + s1) / 2.0, (t0 + t1) / 2.0);
        let mut ring = vec![self.at(s0, t0), self.at(sm - 0.09, t0), self.at(sm + 0.09, t0), self.at(s1, t0)];
        if great {
            ring.push(self.at(s1, tm));
        }
        ring.extend([self.at(s1, t1), self.at(sm, t1 + 0.07), self.at(s0, t1)]);
        if great {
            ring.push(self.at(s0, tm));
        }
        for k in 0..ring.len() {
            let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
            let at_gate = k == 1 || k == 2;
            if k == 1 {
                gatehouse(out, p, q, 0.34, stone, None);
            } else {
                out.curtain(p, q, 0.26, 0.075, stone);
            }
            out.great_tower(
                p,
                if at_gate { 0.062 } else { 0.088 },
                10,
                0.0,
                if at_gate { 0.4 } else { 0.43 },
                stone,
                None,
            );
        }
        let keep = self.at(sm + 0.15, tm + 0.05);
        let angle = self.square(sm);
        out.great_tower(keep, 0.115, 4, angle, 0.6, shade(stone, 1.06), None);
        let turret = ngon(keep, 0.05, 4, angle);
        out.walls(keep, &turret, 0.6, 0.7 + 0.028, stone, BATTLEMENT, (0.028, 0.1, 0.0), 0.9);
        out.top(keep, &turret, 0.7, shade(stone, 0.8), STONE);
        let plain = shade(self.stone, 1.05);
        out.hall(&self.quad(s0 + 0.1, sm - 0.03, t1 - 0.2, t1 - 0.09), 0.11, plain, STONE, STOREY, self.tiles, false);
        if great {
            out.hall(
                &self.deep(s0 + 0.1, s0 + 0.2, t0 + 0.12, tm - 0.02),
                0.1,
                plain,
                STONE,
                STOREY,
                self.tiles,
                false,
            );
        }
    }

    /// A compact Italian rocca (hilltop or terra murata fortress of 1490, after Montalcino, San Gimignano,
    /// Montepulciano, Vigevano): a battlemented curtain around a small bailey, corner towers, a square mastio keep,
    /// and a palazzetto range, in the town's own stone or brick.
    fn rocca(&self, out: &mut Geometry, soil: &mut Geometry, b: Block) {
        let Block { s0, s1, t0, t1 } = b;
        let stone = shade(self.stone, 0.94);
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.04, t1 + 0.04), &[[1.0, 0.15]], rgb(0.62, 0.52, 0.38), EARTH);
        let (sm, tm) = ((s0 + s1) / 2.0, (t0 + t1) / 2.0);
        let ring = [self.at(s0, t0), self.at(s1, t0), self.at(s1, t1), self.at(s0, t1)];
        let angle = self.square(sm);
        for k in 0..ring.len() {
            let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
            out.curtain(p, q, 0.21, 0.06, stone);
            out.great_tower(p, 0.065, 4, angle, 0.33, shade(stone, 1.03), None);
        }
        // The mastio (tall square keep tower) crowning the rocca.
        let keep = self.at(sm + 0.06 * (s1 - s0), tm + 0.05 * (t1 - t0));
        out.great_tower(keep, 0.09, 4, angle, 0.48, shade(stone, 1.06), None);
        // Modest stone/brick palazzetto/barracks range inside the bailey.
        let plain = shade(self.stone, 1.04);
        out.hall(
            &self.quad(s0 + 0.07, sm - 0.01, t1 - 0.16, t1 - 0.06),
            0.085,
            plain,
            STONE,
            STOREY,
            self.tiles,
            false,
        );
    }

    /// The market: a brick-paved square with its loggia, its stalls under their awnings and its fountain.
    fn market(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, rng: &mut Rng) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.04, t1 + 0.04), &[[1.0, 1.0]], rgb(0.72, 0.5, 0.38), PAVED);
        let storey = STOREY * 1.7;
        let loggia = self.quad(s0 + 0.05, s0 + 0.34, t1 - 0.17, t1 - 0.04);
        out.hall(&loggia, storey * 2.0, rgb(0.86, 0.75, 0.56), ARCADE, storey, self.tiles, true);
        for row in 0..2 {
            for k in 0..4 {
                let (s, t) = (s0 + 0.07 + k as f32 * 0.085 + rng.range(-0.01, 0.01), t0 + 0.05 + row as f32 * 0.075);
                let cloth = rgb_of(rng.pick(&[
                    (0.72, 0.22, 0.17),
                    (0.88, 0.82, 0.66),
                    (0.22, 0.36, 0.55),
                    (0.8, 0.6, 0.22),
                    (0.32, 0.46, 0.3),
                ]));
                let stall = self.quad(s, s + 0.055, t, t + 0.04);
                let foot = middle(&stall);
                let goods = self.quad(s + 0.008, s + 0.047, t + 0.008, t + 0.032);
                out.prism(foot, &goods, 0.0, 0.014, rgb(0.46, 0.34, 0.22), WOOD);
                out.face(
                    &[up(stall[0], 0.03), up(stall[1], 0.03), up(stall[2], 0.047), up(stall[3], 0.047)],
                    &[[0.0, 0.0]],
                    foot,
                    [0.0, 1.0, 0.0],
                    &[shade(cloth, 0.82), shade(cloth, 0.82), cloth, cloth],
                    PLAIN,
                );
            }
        }
        monument(out, self.at(s1 - 0.1, t0 + 0.13), 1);
    }

    /// A domed church of brick: a cross of four arms around an eight-sided middle under a green dome, and a
    /// slender bell tower.
    fn basilica(&self, out: &mut Geometry, soil: &mut Geometry, b: Block) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.04, t1 + 0.04), &[[1.0, 0.0]], rgb(0.78, 0.68, 0.52), PAVED);
        let brick = rgb(0.74, 0.5, 0.38);
        let (sm, tm) = (s0 + 0.2, (t0 + t1) / 2.0 + 0.02);
        let at = self.at(sm, tm);
        out.hall(&self.quad(sm - 0.17, sm + 0.17, tm - 0.05, tm + 0.05), 0.15, brick, BRICK, STOREY, self.tiles, false);
        out.hall(&self.deep(sm - 0.05, sm + 0.05, tm - 0.17, tm + 0.17), 0.15, brick, BRICK, STOREY, self.tiles, false);
        // Its crossing under a low tiled roof of four slopes (no dome: the user, 2 December, of the blue domes over
        // Italy's churches, none of which the Catena shows), a little higher than its arms.
        let crossing = self.quad(sm - 0.06, sm + 0.06, tm - 0.06, tm + 0.06);
        out.walls(at, &crossing, 0.0, 0.19, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        out.spire(at, &crossing, 0.19, 0.05, self.tiles, ROOF);
        let bell = self.at(s1 - 0.05, t0 + 0.07);
        let square = self.square(s1);
        out.walls(bell, &ngon(bell, 0.042, 4, square), 0.0, 0.48, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        out.prism(bell, &ngon(bell, 0.049, 4, square), 0.48, 0.53, self.marble, STONE);
        out.spire(bell, &ngon(bell, 0.04, 4, square), 0.53, 0.18, self.tiles, ROOF);
        monument(out, self.at(s1 - 0.08, t1 - 0.08), 2);
    }

    /// A convent of the friars as they stood toward a town's walls in 1490 (Santa Maria Novella, Santa Croce, Santo
    /// Spirito, the Carmine as the Pianta della Catena and Bonsignori's plan draw them): its long church, its front on
    /// its little square, running back from the street; its great cloister beside it and a lesser one behind, their
    /// arcades round grassed garths; the friars' ranges round them; and behind and beside, the orto within its wall,
    /// fruit trees in loose rows and beds dug in it.
    fn convent(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, rng: &mut Rng) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0, s1, t0, t1), &[[1.0, 0.4]], rgb(0.52, 0.49, 0.33), EARTH);
        let lombard = self.church.1 == BRICK;
        let (wall, stuff) = if lombard { (rgb(0.75, 0.53, 0.4), BRICK) } else { (rgb(0.86, 0.78, 0.62), STONE) };
        let plaster = rgb_of(rng.pick(&PLASTERS));
        let tiles = shade(self.tiles, rng.range(0.9, 1.08));
        let (c0, c1) = (s0 + 0.03, s0 + 0.15);
        // Its square before it.
        soil.lay(&self.quad(s0, s0 + 0.2, t0, t0 + 0.03), &[[1.0, 0.0]], rgb(0.77, 0.68, 0.52), PAVED);
        // The church, its nave running back from its front, its chapels and apse at the far end, its bell tower.
        let nave = self.deep(c0, c1, t0 + 0.03, t0 + 0.41);
        out.hall(&nave, 0.2, wall, stuff, STOREY, tiles, false);
        let chapels = self.deep(c0 - 0.02, c1 + 0.02, t0 + 0.33, t0 + 0.39);
        out.hall(&chapels, 0.15, wall, stuff, STOREY, shade(tiles, 0.95), false);
        let apse = ngon(self.at((c0 + c1) / 2.0, t0 + 0.43), 0.04, 6, 0.0);
        out.walls(middle(&apse), &apse, 0.0, 0.14, wall, stuff, (BAY, STOREY, 0.0), 0.7);
        out.spire(middle(&apse), &apse, 0.14, 0.035, tiles, ROOF);
        let bell = self.at(c1 + 0.03, t0 + 0.36);
        out.tower(&ngon(bell, 0.032, 4, self.square(c1)), 0.36, shade(wall, 0.95), Some((0.09, tiles)));
        // Its cloisters: arcades round a garth, the great one beside the church, a lesser behind it.
        let (walk, low) = (0.04, 0.075);
        let cloister =
            |out: &mut Geometry, soil: &mut Geometry, (a0, a1): (f32, f32), (b0, b1): (f32, f32), rng: &mut Rng| {
                out.hall(&self.quad(a0, a1, b0, b0 + walk), low, plaster, ARCADE, low, tiles, false);
                out.hall(&self.quad(a0, a1, b1 - walk, b1), low, plaster, ARCADE, low, tiles, false);
                out.hall(&self.deep(a0, a0 + walk, b0 + walk, b1 - walk), low, plaster, ARCADE, low, tiles, false);
                out.hall(&self.deep(a1 - walk, a1, b0 + walk, b1 - walk), low, plaster, ARCADE, low, tiles, false);
                soil.lay(
                    &self.quad(a0 + walk, a1 - walk, b0 + walk, b1 - walk),
                    &[[1.0, 0.0]],
                    rgb(0.4, 0.47, 0.25),
                    GRASS,
                );
                let mut trees = rng.trees(0xc105);
                out.tree(self.at((a0 + a1) / 2.0, (b0 + b1) / 2.0), 0.7, TREE_CYPRESS, trees.unit());
            };
        let (k0, k1) = (c1 + 0.06, s0 + 0.44);
        cloister(out, soil, (k0, k1), (t0 + 0.07, t0 + 0.3), rng);
        cloister(out, soil, (k0, k1 - 0.04), (t0 + 0.32, t0 + 0.48), rng);
        // The friars' ranges: along the street, and the dormitory over the chapter house and refectory behind.
        out.hall(
            &self.quad(c1 + 0.02, s0 + 0.5, t0 + 0.005, t0 + 0.065),
            STOREY * 2.0,
            plaster,
            PLASTER,
            STOREY,
            tiles,
            false,
        );
        out.hall(&self.deep(k1, s0 + 0.5, t0 + 0.065, t0 + 0.5), STOREY * 3.0, plaster, PLASTER, STOREY, tiles, false);
        // The orto, walled: beside the ranges and behind everything.
        let mut trees = rng.trees(0x0a70);
        let beds = [rgb(0.45, 0.39, 0.27), rgb(0.38, 0.43, 0.25), rgb(0.43, 0.46, 0.28), rgb(0.5, 0.43, 0.3)];
        let pieces = [(s0 + 0.52, s1 - 0.01, t0 + 0.02, t0 + 0.5), (s0 + 0.01, s1 - 0.01, t0 + 0.52, t1 - 0.01)];
        for (a0, a1, b0, b1) in pieces {
            if a1 - a0 < 0.04 || b1 - b0 < 0.04 {
                continue;
            }
            soil.lay(
                &self.quad(a0, a1, b0, b1),
                &[[1.0, 0.0]],
                shade(rgb(0.41, 0.47, 0.26), trees.range(0.9, 1.06)),
                GRASS,
            );
            // Beds dug in a part of it, the trees in the rest.
            let split = a0 + (a1 - a0) * trees.range(0.3, 0.55);
            let mut a = a0 + 0.01;
            while a < split - 0.03 {
                let w = trees.range(0.025, 0.045).min(split - a);
                let (v0, v1) = (b0 + trees.range(0.01, 0.03), b1 - trees.range(0.01, 0.04));
                soil.lay(
                    &self.quad(a, a + w - 0.008, v0, v1),
                    &[[1.0, 0.0]],
                    shade(trees.pick(&beds), trees.range(0.92, 1.08)),
                    EARTH,
                );
                a += w;
            }
            let step = 0.05;
            let (cols, rows) =
                (((a1 - split) / step).floor().max(1.0) as usize, ((b1 - b0) / step).floor().max(1.0) as usize);
            for i in 0..cols {
                for j in 0..rows {
                    if trees.chance(0.14) {
                        continue;
                    }
                    let u = split + step * (i as f32 + 0.5 + trees.range(-0.2, 0.2));
                    let v = b0 + step * (j as f32 + 0.5 + trees.range(-0.2, 0.2));
                    let kind = trees.pick(&[TREE_WALNUT, TREE_WALNUT, TREE_OLIVE, TREE_SHRUB]);
                    out.tree(self.at(u, v), trees.range(0.6, 0.85), kind, trees.unit());
                }
            }
        }
        // Its wall round the orto's outer sides.
        let corners = [self.at(s0 + 0.5, t0), self.at(s1, t0), self.at(s1, t1), self.at(s0, t1), self.at(s0, t0 + 0.5)];
        for k in 0..corners.len() - 1 {
            garden_wall(out, corners[k], corners[k + 1], (0.004, 0.022), plaster);
        }
        well(out, self.at((k0 + k1) / 2.0, t0 + 0.4));
    }

    /// A friary: its brick church along the street, its cloister's arcades around a garth, the friars' range, and
    /// its garden.
    fn friary(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, rng: &mut Rng) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.03, s1 + 0.03, t0 - 0.03, t1 + 0.03), &[[1.0, 0.7]], rgb(0.5, 0.47, 0.3), EARTH);
        let brick = rgb(0.75, 0.53, 0.4);
        let plaster = rgb_of(rng.pick(&PLASTERS));
        let tiles = shade(self.tiles, rng.range(0.9, 1.08));
        let church = self.quad(s0 + 0.02, s1 - 0.07, t0 + 0.02, t0 + 0.13);
        let foot = middle(&church);
        out.hall(&church, 0.19, brick, BRICK, STOREY, tiles, false);
        let apse = ngon(self.at(s1 - 0.07, t0 + 0.075), 0.05, 6, 0.0);
        out.walls(foot, &apse, 0.0, 0.15, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        out.spire(foot, &apse, 0.15, 0.04, tiles, ROOF);
        let bell = self.at(s0 + 0.05, t0 + 0.17);
        out.tower(&ngon(bell, 0.04, 4, self.square(s0)), 0.34, brick, Some((0.1, tiles)));
        let (ca, cb, cc, cd) = (s0 + 0.1, s0 + 0.34, t0 + 0.15, t1 - 0.03);
        let (walk, low) = (0.045, 0.075);
        out.hall(&self.quad(ca, cb, cc, cc + walk), low, plaster, ARCADE, low, tiles, false);
        out.hall(&self.quad(ca, cb, cd - walk, cd), low, plaster, ARCADE, low, tiles, false);
        out.hall(&self.deep(ca, ca + walk, cc + walk, cd - walk), low, plaster, ARCADE, low, tiles, false);
        out.hall(&self.deep(cb - walk, cb, cc + walk, cd - walk), low, plaster, ARCADE, low, tiles, false);
        soil.lay(&self.quad(ca + walk, cb - walk, cc + walk, cd - walk), &[[1.0, 0.0]], rgb(0.4, 0.47, 0.25), GRASS);
        // A cypress in the cloister's garth; trees in the friars' garden by the church.
        let mut trees = rng.trees(0xc105);
        out.tree(self.at((ca + cb) / 2.0, (cc + cd) / 2.0), 0.7, TREE_CYPRESS, trees.unit());
        for t in [cc + 0.07, cd - 0.04] {
            out.tree(self.at(s0 + 0.045, t + 0.06), trees.range(0.7, 0.95), TREE_WALNUT, trees.unit());
        }
        out.hall(&self.deep(cb + 0.02, cb + 0.11, cc, cd), STOREY * 3.0, plaster, PLASTER, STOREY, tiles, false);
    }
}

/// A low garden wall from `a` to `b`, `high` (some two metres as a town's houses are drawn), following the ground and
/// hidden on flat maps.
fn garden_wall(out: &mut Geometry, a: P2, b: P2, (thick, high): (f32, f32), plaster: Rgb) {
    let side = mul(turn(unit(sub(b, a))), thick);
    let slab = [sub(a, side), sub(b, side), add(b, side), add(a, side)];
    let from = out.positions.len();
    // Its two long faces and its top: its ends, a hand's breadth across, no one sees.
    let (foot, color) = (middle(&slab), shade(plaster, 0.9));
    out.walls_but(foot, &slab, (0.0, high), color, STONE, (BAY, STOREY, 0.0), 0.72, &[false, true, false, true]);
    out.top(foot, &slab, high, shade(color, 0.9), STONE);
    out.garden_wall(from);
}

/// A monument on a square: a column with its statue (0), a fountain (1), a bronze on a plinth (2).
fn monument(out: &mut Geometry, at: P2, kind: u32) {
    let stone = rgb(0.86, 0.8, 0.67);
    let bronze = rgb(0.3, 0.42, 0.35);
    match kind {
        0 => {
            out.prism(at, &ngon(at, 0.032, 4, PI / 4.0), 0.0, 0.03, stone, STONE);
            out.walls(at, &ngon(at, 0.011, 8, 0.0), 0.03, 0.2, stone, STONE, (BAY, STOREY, 0.0), 0.9);
            out.prism(at, &ngon(at, 0.019, 4, PI / 4.0), 0.2, 0.212, stone, STONE);
            out.spire(at, &ngon(at, 0.012, 5, 0.0), 0.212, 0.05, bronze, PLAIN);
        }
        1 => {
            let basin = ngon(at, 0.05, 8, 0.0);
            out.walls(at, &basin, 0.0, 0.02, stone, STONE, (BAY, STOREY, 0.0), 0.8);
            out.top(at, &basin, 0.015, rgb_of(RUNNING_WATER), PLAIN);
            out.walls(at, &ngon(at, 0.009, 6, 0.0), 0.015, 0.07, stone, STONE, (BAY, STOREY, 0.0), 0.9);
            out.prism(at, &ngon(at, 0.022, 8, 0.0), 0.07, 0.078, stone, STONE);
            out.spire(at, &ngon(at, 0.008, 5, 0.0), 0.078, 0.03, bronze, PLAIN);
        }
        _ => {
            out.prism(at, &ngon(at, 0.034, 4, 0.3), 0.0, 0.05, stone, STONE);
            out.walls(at, &ngon(at, 0.018, 5, 0.0), 0.05, 0.085, bronze, PLAIN, (BAY, STOREY, 0.0), 0.8);
            out.spire(at, &ngon(at, 0.018, 5, 0.0), 0.085, 0.035, bronze, PLAIN);
        }
    }
}

/// A gate between the towers at `p` and `q`: its house over a dark, pointed archway, under battlements (and a
/// roof, if it has one).
fn gatehouse(out: &mut Geometry, p: P2, q: P2, tall: f32, stone: Rgb, tiles: Option<Rgb>) {
    let along = unit(sub(q, p));
    let side = turn(along);
    let mid = lerp(p, q, 0.5);
    let (a, b) = (lerp(p, q, 0.1), lerp(p, q, 0.9));
    let thick = mul(side, 0.075);
    let house = [sub(a, thick), sub(b, thick), add(b, thick), add(a, thick)];
    out.walls(mid, &house, 0.0, tall + MERLON, stone, BATTLEMENT, (MERLON, tall, 0.0), 0.65);
    out.top(mid, &house, tall, shade(stone, 0.75), STONE);
    if let Some(tiles) = tiles {
        let inner = mul(side, 0.05);
        let (c, d) = (lerp(p, q, 0.2), lerp(p, q, 0.8));
        out.roof(mid, &[sub(c, inner), sub(d, inner), add(d, inner), add(c, inner)], tall, 0.07, tiles, stone, true);
    }
    let wide = mul(along, length(sub(q, p)) * 0.19);
    let dark = shade(stone, 0.32);
    for hand in [-1.0f32, 1.0] {
        let face = add(mid, mul(side, hand * 0.078));
        out.face(
            &[
                up(sub(face, wide), 0.0),
                up(add(face, wide), 0.0),
                up(add(face, wide), tall * 0.4),
                up(face, tall * 0.56),
                up(sub(face, wide), tall * 0.4),
            ],
            &[[0.0, 0.0]],
            mid,
            [side[0] * hand, 0.0, side[1] * hand],
            &[dark],
            PLAIN,
        );
    }
}

/// Whether windmills are attested for a region's countryside (the Low Countries, England, the Aegean, Portugal;
/// not Italy, where milling was by water).
pub(crate) fn has_windmills(style: u8) -> bool {
    !matches!(style, LIGURIAN | LOMBARD | TUSCAN | ROMAN | SOUTHERN | VENETIAN | 0)
}

/// Whether a river at `p` in `style` carried floating mills (*mulini natanti*): the Po and its major plain
/// tributaries, the Adige (including Verona's), and the Tiber at Rome, away from sea mouths and small Romagna/Marche
/// coastal rivers.
fn uses_floating_mills(ground: &Ground, p: P2, style: u8) -> bool {
    let (lat, lon) = ground.lat_lon(p);
    let plain = style == LOMBARD && (ground.width < 1024 || lat >= 44.45 || lon < 12.0);
    ground.shore(p) > 0.35 && (plain || style == ROMAN || style == VENETIAN)
}

/// A windmill: a white tower under a cap, its four sails toward `way`.
fn windmill(out: &mut Geometry, at: P2, way: P2) {
    let white = rgb(0.87, 0.81, 0.68);
    out.walls(at, &ngon(at, 0.046, 8, 0.0), 0.0, 0.07, white, STONE, (BAY, STOREY, 0.0), 0.7);
    out.walls(at, &ngon(at, 0.039, 8, 0.0), 0.07, 0.135, white, STONE, (BAY, STOREY, 0.0), 0.9);
    out.spire(at, &ngon(at, 0.046, 8, 0.0), 0.135, 0.05, rgb(0.45, 0.31, 0.22), ROOF);
    let side = turn(way);
    let hub = add(at, mul(way, 0.052));
    let sail = rgb(0.88, 0.84, 0.72);
    for k in 0..4 {
        let (sin, cos) = (k as f32 * PI / 2.0 + 0.4).sin_cos();
        let blade = |r: f32, w: f32| -> P3 {
            let (x, y) = (r * cos - w * sin, r * sin + w * cos);
            [hub[0] + side[0] * x, 0.13 + y, hub[1] + side[1] * x]
        };
        out.face(
            &[blade(0.012, -0.003), blade(0.112, -0.003), blade(0.112, 0.024), blade(0.012, 0.024)],
            &[[0.0, 0.0]],
            at,
            [way[0], 0.0, way[1]],
            &[sail],
            PLAIN,
        );
    }
}

/// A vertical timber waterwheel centered at `center` (`hy` above `foot`): its axle along `axis`, its rim and
/// paddles turning in the plane of `flow` so they read cleanly from above and tilted. No vertex lies at `y <= 0`,
/// keeping the shader from pulling paddles down into the riverbed.
#[allow(clippy::too_many_arguments)]
fn waterwheel(out: &mut Geometry, foot: P2, center: P2, axis: P2, flow: P2, radius: f32, width: f32, hy: f32) {
    let (axis, flow) = (unit(axis), unit(flow));
    let wood = rgb(0.28, 0.2, 0.13);
    let dark = rgb(0.2, 0.14, 0.09);
    let mut beam = |a: P2, b: P2, y0: f32, y1: f32, half_t: f32, color: Rgb| {
        let (y0, y1) = (y0.max(0.003), y1.max(0.004));
        let across = mul(unit(turn(sub(b, a))), half_t);
        let quad = [sub(a, across), sub(b, across), add(b, across), add(a, across)];
        out.walls(foot, &quad, y0, y1, color, WOOD, (BAY, STOREY, 0.0), 0.85);
        out.top(foot, &quad, y1, color, WOOD);
    };
    // Timber axle across the wheel.
    beam(
        sub(center, mul(axis, width * 0.85)),
        add(center, mul(axis, width * 0.75)),
        hy - 0.0045,
        hy + 0.0045,
        0.004,
        dark,
    );
    // Two parallel octagonal rims and four diametric spokes.
    let sides = 8;
    for hand in [-1.0f32, 1.0] {
        let c = add(center, mul(axis, hand * width * 0.42));
        for k in 0..sides {
            let (a0, a1) = (TAU * k as f32 / sides as f32, TAU * (k + 1) as f32 / sides as f32);
            let p0 = add(c, mul(flow, radius * 0.85 * a0.cos()));
            let p1 = add(c, mul(flow, radius * 0.85 * a1.cos()));
            let y0 = (hy + radius * 0.85 * a0.sin()).max(0.003);
            let y1 = (hy + radius * 0.85 * a1.sin()).max(0.003);
            let (lo, hi) = if y0 <= y1 { (y0, y1 + 0.004) } else { (y1, y0 + 0.004) };
            beam(p0, p1, lo, hi, 0.003, wood);
        }
        for k in 0..4 {
            let a = PI * k as f32 / 4.0;
            let (ca, sa) = (a.cos(), a.sin());
            let p0 = sub(c, mul(flow, radius * 0.82 * ca));
            let p1 = add(c, mul(flow, radius * 0.82 * ca));
            let y0 = (hy - radius * 0.82 * sa).max(0.003);
            let y1 = (hy + radius * 0.82 * sa).max(0.003);
            beam(p0, p1, y0.min(y1), y0.max(y1) + 0.003, 0.0024, dark);
        }
    }
    // Eight radial paddles spanning the wheel.
    for k in 0..8 {
        let a = TAU * k as f32 / 8.0 + 0.2;
        let (ca, sa) = (a.cos(), a.sin());
        let (r0, r1) = (radius * 0.72, radius * 1.08);
        let p0 = add(center, mul(flow, r0 * ca));
        let p1 = add(center, mul(flow, r1 * ca));
        let y0 = (hy + r0 * sa).max(0.003);
        let y1 = (hy + r1 * sa).max(0.003);
        let (lo, hi) = (y0.min(y1), (y0.max(y1) + 0.0045).max(0.007));
        let half_w = mul(axis, width * 0.48);
        let pad = [sub(p0, half_w), sub(p1, half_w), add(p1, half_w), add(p0, half_w)];
        if length(sub(p1, p0)) > 0.003 {
            out.walls(foot, &pad, lo, hi, dark, WOOD, (BAY, STOREY, 0.0), 0.85);
            out.top(foot, &pad, hi, shade(wood, 0.9), WOOD);
        } else {
            let tang = mul(flow, 0.0035);
            let vert = [
                sub(add(p0, tang), half_w),
                sub(sub(p0, tang), half_w),
                add(sub(p0, tang), half_w),
                add(add(p0, tang), half_w),
            ];
            out.walls(foot, &vert, lo, hi + radius * 0.25, dark, WOOD, (BAY, STOREY, 0.0), 0.85);
            out.top(foot, &vert, hi + radius * 0.25, shade(wood, 0.9), WOOD);
        }
    }
}

/// A fixed bankside watermill (*mulino ad acqua*) standing at `at` on the bank with its waterwheel toward
/// `toward_water`: stone or brick mill-house in its region's style under a terracotta gable roof, grain shed,
/// outer stone wheel-pit cheek, and wooden flume.
fn watermill(out: &mut Geometry, soil: &mut Geometry, at: P2, toward_water: P2, style: u8, rng: &mut Rng) {
    let toward = unit(toward_water);
    let along = turn(toward);
    let (wall, mat, stone) = match style {
        LOMBARD | VENETIAN => (rgb(0.74, 0.5, 0.38), BRICK, rgb(0.68, 0.43, 0.32)),
        TUSCAN => (rgb(0.76, 0.65, 0.48), STONE, rgb(0.74, 0.62, 0.44)),
        ROMAN => (rgb(0.74, 0.52, 0.39), BRICK, rgb(0.74, 0.5, 0.38)),
        SOUTHERN => (rgb(0.86, 0.77, 0.58), STONE, rgb(0.84, 0.74, 0.54)),
        _ => (rgb(0.78, 0.7, 0.56), STONE, rgb(0.77, 0.67, 0.5)),
    };
    let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.85, 1.05));
    let yard = framed(at, along, toward, (-0.1, 0.1), (-0.115, 0.01));
    soil.lay(&yard, &[[1.0, 0.12]], shade(rgb(0.6, 0.52, 0.38), rng.range(0.92, 1.06)), EARTH);
    let house = framed(at, along, toward, (-0.068, 0.068), (-0.082, -0.008));
    let tall = rng.range(0.056, 0.068);
    out.hall(&house, tall, shade(wall, rng.range(0.92, 1.06)), mat, STOREY, tiles, false);
    let shed = framed(at, along, toward, (-0.058, 0.014), (-0.106, -0.082));
    out.hall(&shed, 0.036, shade(wall, 0.9), mat, STOREY, shade(tiles, 0.92), false);
    // Outer stone wheel-pit cheek supporting the axle on the water side.
    let cheek = framed(at, along, toward, (-0.038, 0.038), (0.022, 0.034));
    out.prism(at, &cheek, 0.0, 0.04, shade(stone, 0.85), STONE);
    // Upstream wooden launder / millrace spout feeding the wheel.
    let flume = framed(at, along, toward, (-0.088, -0.01), (0.0, 0.015));
    out.walls(at, &flume, 0.042, 0.05, rgb(0.36, 0.27, 0.18), WOOD, (BAY, STOREY, 0.0), 0.85);
    out.top(at, &flume, 0.05, rgb_of(RUNNING_WATER), PLAIN);
    waterwheel(out, at, add(at, mul(toward, 0.008)), toward, along, 0.035, 0.024, 0.037);
}

/// A floating mill (*mulino natante*) moored in a river at `at`, aligned with the current `flow`: twin wooden
/// hulls (the main boat and its outrigger pontoon) joined by cross-beams, a timber cabin (*casèlo*) under a
/// pitched roof, an undershot paddlewheel turning between the hulls, and an upstream mooring stake.
fn floating_mill(out: &mut Geometry, at: P2, flow: P2, rng: &mut Rng) {
    let flow = unit(flow);
    let side = turn(flow);
    let main_at = sub(at, mul(side, 0.026));
    let outer_at = add(at, mul(side, 0.032));
    let tone = rng.range(0.85, 1.1);
    hull(out, main_at, flow, 0.165, 0.044, 0.015, (0.35, 0.35), 0.72, tone);
    hull(out, outer_at, flow, 0.135, 0.026, 0.013, (0.35, 0.35), 0.68, tone * 0.95);
    let beam_wood = rgb(0.34, 0.24, 0.16);
    for u in [-0.042, 0.042] {
        let beam = framed(at, flow, side, (u - 0.006, u + 0.006), (-0.028, 0.034));
        out.walls(at, &beam, 0.015, 0.022, beam_wood, WOOD, (BAY, STOREY, 0.0), 0.85);
        out.top(at, &beam, 0.022, beam_wood, WOOD);
    }
    let cabin = framed(main_at, flow, side, (-0.048, 0.048), (-0.02, 0.022));
    let wood = shade(rgb(0.5, 0.37, 0.25), rng.range(0.9, 1.08));
    let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.85, 1.05));
    out.walls(at, &cabin, 0.012, 0.054, wood, WOOD, (BAY, STOREY, 0.0), 0.7);
    out.roof(at, &cabin, 0.054, 0.024, tiles, shade(wood, 0.9), false);
    // Bearing post on the outer pontoon supporting the wheel axle.
    let post = framed(outer_at, flow, side, (-0.007, 0.007), (-0.005, 0.007));
    out.walls(at, &post, 0.012, 0.04, beam_wood, WOOD, (BAY, STOREY, 0.0), 0.85);
    out.top(at, &post, 0.04, beam_wood, WOOD);
    waterwheel(out, at, add(at, mul(side, 0.007)), side, flow, 0.029, 0.018, 0.032);
    // Upstream mooring stake and spar.
    let stake_at = add(at, mul(flow, 0.11));
    out.walls(at, &ngon(stake_at, 0.007, 6, 0.0), -0.02, 0.026, beam_wood, WOOD, (BAY, STOREY, 0.0), 0.85);
    out.top(at, &ngon(stake_at, 0.007, 6, 0.0), 0.026, beam_wood, WOOD);
    let mooring = [
        sub(add(main_at, mul(flow, 0.075)), mul(side, 0.003)),
        sub(stake_at, mul(side, 0.003)),
        add(stake_at, mul(side, 0.003)),
        add(add(main_at, mul(flow, 0.075)), mul(side, 0.003)),
    ];
    out.walls(at, &mooring, 0.015, 0.02, rgb(0.24, 0.18, 0.13), WOOD, (BAY, STOREY, 0.0), 0.85);
    out.top(at, &mooring, 0.02, rgb(0.24, 0.18, 0.13), WOOD);
}

/// Whether any `Wet` river runs within `within` layout units of `center`.
fn has_wet_river(ground: &Ground, center: P2, within: f32) -> bool {
    let Some(wet) = ground.wet else { return false };
    wet.bands.iter().any(|b| b.points.iter().any(|p| length(sub(ground.local(*p), center)) < within))
}

/// A brook or canal laid on `soil` with `CANAL` water as the rivers' (RUNNING_WATER, a canal STILL_WATER).
/// Natural brooks (`is_brook`) fade in softly from their spring and fade out cleanly if land-ended (`fade_end`).
fn lay_stream(soil: &mut Geometry, line: &[(P2, f32)], is_brook: bool, fade_end: bool) {
    if line.len() < 2 {
        return;
    }
    let water = rgb_of(if is_brook { RUNNING_WATER } else { STILL_WATER });
    let kind = if is_brook { 1.0 } else { 0.0 };
    let n = line.len();
    let dir = |i: usize| {
        let a = line[i.saturating_sub(1)].0;
        let b = line[(i + 1).min(n - 1)].0;
        if length(sub(b, a)) > 1e-6 { unit(sub(b, a)) } else { [1.0, 0.0] }
    };
    let alpha_at = |i: usize| -> f32 {
        let head = if is_brook { (i as f32 / 3.5).clamp(0.15, 1.0) } else { 1.0 };
        let tail = if fade_end { ((n - 1 - i) as f32 / 3.5).clamp(0.12, 1.0) } else { 1.0 };
        head.min(tail)
    };
    let sides: Vec<P2> = (0..n).map(|i| mul(turn(dir(i)), line[i].1)).collect();
    for k in 0..n - 1 {
        let (p, q) = (line[k].0, line[k + 1].0);
        let (a0, a1) = (alpha_at(k), alpha_at(k + 1));
        let quad = [sub(p, sides[k]), sub(q, sides[k + 1]), add(q, sides[k + 1]), add(p, sides[k])];
        let marks = [(-1.0, a0), (-1.0, a1), (1.0, a1), (1.0, a0)];
        let first = soil.positions.len() as u32;
        for (pt, (bank, a)) in quad.iter().zip(&marks) {
            soil.positions.push(up(*pt, 0.0));
            soil.normals.push([0.0, 1.0, 0.0]);
            soil.colors.push([water[0], water[1], water[2], CANAL]);
            soil.uvs.push(mul(*pt, 1.0 / BAY));
            soil.feet.push([1.0, *bank, *a, kind]);
        }
        soil.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
}

/// Traces a narrow, winding downhill valley brook from `start` along valleys clear of `can_flow` (walls, built
/// yards, town footprint), `avoid_points`, and `existing_streams` until it reaches the sea, a `Wet` river,
/// another brook, or `max_reach` from `center`. Returns `(stream, fade_end)` or `None` if there is no natural
/// valley drop (e.g. a flat karstic plain) or the path would hook back on itself.
#[allow(clippy::too_many_arguments)]
fn trace_stream(
    ground: &Ground,
    land: &Land,
    start: P2,
    avoid_roads: &[Vec<P2>],
    avoid_points: &[P2],
    existing_streams: &[Vec<(P2, f32)>],
    can_flow: &dyn Fn(P2) -> bool,
    center: P2,
    max_reach: f32,
    seed: u32,
) -> Option<(Vec<(P2, f32)>, bool)> {
    let stream_dist = |p: P2| {
        existing_streams
            .iter()
            .filter_map(|st| st.windows(2).map(|w| away(&[w[0].0, w[1].0], p)).min_by(f32::total_cmp))
            .fold(f32::MAX, f32::min)
    };
    if !can_flow(start)
        || !ground.buildable(land, start, 0.2)
        || avoid_roads.iter().any(|r| away(r, start) < 0.2)
        || avoid_points.iter().any(|p| length(sub(*p, start)) < 0.5)
        || stream_dist(start) < 0.8
    {
        return None;
    }
    let grad = |p: P2| {
        let e = 0.25;
        [
            ground.metres(add(p, [e, 0.0])) - ground.metres(sub(p, [e, 0.0])),
            ground.metres(add(p, [0.0, e])) - ground.metres(sub(p, [0.0, e])),
        ]
    };
    let g0 = grad(start);
    if length(g0) < 0.35 {
        return None;
    }
    let dir0 = unit(mul(g0, -1.0));
    let mut dir = dir0;
    let start_h = ground.metres(start);
    let mut pts: Vec<P2> = vec![start];
    let mut min_h = start_h;
    let mut reached_water = false;
    let step = 0.12;
    let mut cur = start;
    for s in 0..44 {
        let cur_h = ground.metres(cur);
        let mut best: Option<(f32, P2, P2, Option<P2>)> = None;
        let base_a = dir[1].atan2(dir[0]);
        for k in -3..=3 {
            let a = base_a + k as f32 * 0.22;
            let cand_dir = [a.cos(), a.sin()];
            if dot(cand_dir, dir0) < -0.15 {
                continue;
            }
            let q = add(cur, mul(cand_dir, step));
            if avoid_points.iter().any(|p| length(sub(*p, q)) < 0.52) {
                continue;
            }
            // Never cross an existing brook; if flowing into one further downstream, join cleanly as a tributary.
            let crosses_stream =
                existing_streams.iter().any(|st| st.windows(2).any(|w| meet(cur, q, w[0].0, w[1].0).is_some()));
            if crosses_stream {
                continue;
            }
            let join_pt = if s >= 6 {
                existing_streams
                    .iter()
                    .flat_map(|st| st.iter().map(|(sp, _)| *sp))
                    .min_by(|a, b| length(sub(*a, q)).total_cmp(&length(sub(*b, q))))
                    .filter(|sp| length(sub(*sp, q)) < 0.14)
            } else {
                None
            };
            if join_pt.is_none() && s < 6 && stream_dist(q) < 0.35 {
                continue;
            }
            let in_natural_water = ground.shore(q) < -0.04 || ground.river(q);
            if !in_natural_water && join_pt.is_none() && (!can_flow(q) || !ground.buildable(land, q, 0.08)) {
                continue;
            }
            let cur_road = avoid_roads.iter().map(|r| away(r, cur)).fold(f32::MAX, f32::min);
            let q_road = avoid_roads.iter().map(|r| away(r, q)).fold(f32::MAX, f32::min);
            if cur_road < 0.075 && q_road < 0.075 {
                continue;
            }
            let h = ground.metres(q);
            if h > cur_h + 0.35 && !in_natural_water && join_pt.is_none() {
                continue;
            }
            let turn_cost = 0.55 * (k as f32 * 0.22).powi(2);
            let sway = 0.08 * (smooth2(q[0] * 1.4, q[1] * 1.4, seed ^ 0x57ea) - 0.5);
            let sea_pull = if ground.shore(q) < 1.0 { 1.5 * ground.shore(q) } else { 0.0 };
            let road_nudge = if q_road < 0.09 { 0.45 } else { 0.0 };
            let score = h + turn_cost * 3.0 + sway * 1.5 + sea_pull + road_nudge;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, q, cand_dir, join_pt));
            }
        }
        let Some((_, next, next_dir, join_pt)) = best else { break };
        if pts.len() >= 3 && pts[..pts.len() - 2].iter().any(|p| length(sub(*p, next)) < 0.18) {
            break;
        }
        if let Some(target) = join_pt {
            pts.push(target);
            reached_water = true;
            break;
        }
        pts.push(next);
        dir = next_dir;
        cur = next;
        min_h = min_h.min(ground.metres(cur));
        if ground.shore(cur) < -0.04 || ground.river(cur) {
            pts.push(add(cur, mul(dir, step)));
            reached_water = true;
            break;
        }
        if s > 8 && length(sub(cur, center)) > max_reach {
            break;
        }
    }
    let total_len = pts.windows(2).map(|w| length(sub(w[1], w[0]))).sum::<f32>();
    if pts.len() < 11 || total_len < 1.35 {
        return None;
    }
    // Reject fishhook U-turns: end-to-end span must be a real share of path length.
    if length(sub(pts[pts.len() - 1], pts[0])) < 0.65 * total_len {
        return None;
    }
    let drop = start_h - min_h;
    if !(drop >= 14.0 || (reached_water && start_h >= 12.0 && drop >= 10.0)) {
        return None;
    }
    // Smooth interior points gently so the brook winds smoothly along the valley.
    for _ in 0..2 {
        let prev = pts.clone();
        for i in 1..pts.len() - 1 {
            let smoothed = [
                0.25 * prev[i - 1][0] + 0.5 * prev[i][0] + 0.25 * prev[i + 1][0],
                0.25 * prev[i - 1][1] + 0.5 * prev[i][1] + 0.25 * prev[i + 1][1],
            ];
            if can_flow(smoothed) {
                pts[i] = smoothed;
            }
        }
    }
    let n = pts.len();
    let stream = pts
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let f = i as f32 / (n - 1) as f32;
            let spring = ((i as f32 + 0.5) / 4.0).min(1.0).sqrt();
            (p, (0.006 + 0.007 * f) * spring)
        })
        .collect();
    Some((stream, !reached_water))
}

/// Bridges where any way in `ways` crosses a stream/canal in `streams`.
fn stream_bridges(
    standing: &mut Geometry,
    ground: &Ground,
    ways: &[Way],
    streams: &[Vec<(P2, f32)>],
    (stone, tiles): (Rgb, Rgb),
) {
    let mut built: Vec<P2> = Vec::new();
    for stream in streams {
        for pair in stream.windows(2) {
            let ((sa, ha), (sb, hb)) = (pair[0], pair[1]);
            let half_w = ha.max(hb);
            for way in ways {
                if way.rank > CARRAIA {
                    continue;
                }
                for w in way.line.windows(2) {
                    if let Some(t) = meet(sa, sb, w[0], w[1]) {
                        let mid = lerp(sa, sb, t);
                        if ground.shore(mid) > 0.08 && built.iter().all(|b| length(sub(*b, mid)) > 0.25) {
                            let across = turn(unit(sub(sb, sa)));
                            let span = half_w + 0.025;
                            built.push(mid);
                            bridge(
                                standing,
                                sub(mid, mul(across, span)),
                                add(mid, mul(across, span)),
                                false,
                                stone,
                                tiles,
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Places floating mills (on Po, Adige, Tiber) or bankside watermills along `Wet` rivers within `reach` of `center`.
#[allow(clippy::too_many_arguments)]
fn river_mills(
    standing: &mut Geometry,
    soil: &mut Geometry,
    taken: &mut Taken,
    ground: &Ground,
    land: &Land,
    (center, reach, style): (P2, f32, u8),
    avoid_points: &[P2],
    avoid_lines: &[Vec<P2>],
    want: usize,
    rng: &mut Rng,
) -> usize {
    let Some(wet) = ground.wet else { return 0 };
    if want == 0 {
        return 0;
    }
    let mut placed: Vec<P2> = Vec::new();
    let clear_of_avoid = |p: P2, pt_gap: f32, line_gap: f32| {
        avoid_points.iter().all(|a| length(sub(*a, p)) > pt_gap) && avoid_lines.iter().all(|l| away(l, p) > line_gap)
    };
    let mut candidates: Vec<(P2, P2, f32)> = Vec::new();
    for band in &wet.bands {
        for k in 0..band.points.len().saturating_sub(1) {
            let (ra, _) = band.course(k, 0.0);
            let (rb, _) = band.course(k, 1.0);
            let la = ground.local(ra);
            let lb = ground.local(rb);
            if length(sub(la, center)) > reach + 1.0 && length(sub(lb, center)) > reach + 1.0 {
                continue;
            }
            let steps = ((length(sub(lb, la)) / 0.22).ceil().max(1.0)) as usize;
            for j in 0..steps {
                let f = (j as f32 + 0.5) / steps as f32;
                let (at_r, half_r) = band.course(k, f);
                let (a_r, _) = band.course(k, (f - 0.05).max(0.0));
                let (b_r, _) = band.course(k, (f + 0.05).min(1.0));
                let p = ground.local(at_r);
                let flow = sub(ground.local(b_r), ground.local(a_r));
                if length(sub(p, center)) <= reach && length(flow) > 1e-5 {
                    candidates.push((p, unit(flow), half_r / ground.scale));
                }
            }
        }
    }
    if candidates.is_empty() {
        return 0;
    }
    // Sort deterministically from close to the town outward, with gentle variety.
    candidates.sort_by(|a, b| length(sub(a.0, center)).total_cmp(&length(sub(b.0, center))));
    for (p, flow, half_w) in candidates {
        if placed.len() >= want {
            break;
        }
        let side = turn(flow);
        if uses_floating_mills(ground, p, style) {
            let hand = rng.pick(&[-1.0, 1.0]);
            let off = hand * (half_w * 0.32).min((half_w - 0.065).max(0.0));
            let at = add(p, mul(side, off));
            let probes = [
                at,
                add(at, mul(flow, 0.09)),
                sub(at, mul(flow, 0.09)),
                add(at, mul(side, 0.055)),
                sub(at, mul(side, 0.055)),
            ];
            let afloat = probes.iter().all(|q| ground.river(*q) && ground.shore(*q) > 0.3);
            if afloat && clear_of_avoid(at, 0.38, 0.28) && placed.iter().all(|m| length(sub(*m, at)) > 0.42) {
                floating_mill(standing, at, flow, rng);
                placed.push(at);
            }
        } else {
            let hand = rng.pick(&[-1.0, 1.0]);
            let out = mul(side, hand);
            let mut t = half_w * 0.8;
            while t < half_w + 0.45 && ground.river(add(p, mul(out, t))) {
                t += 0.02;
            }
            if t >= half_w + 0.45 {
                continue;
            }
            let mill_at = add(p, mul(out, t + 0.015));
            let toward_water = mul(out, -1.0);
            let along = turn(toward_water);
            let foot = framed(mill_at, along, toward_water, (-0.08, 0.08), (-0.1, -0.004));
            let yard = framed(mill_at, along, toward_water, (-0.105, 0.105), (-0.12, 0.02));
            let dry_ok = foot.iter().all(|q| ground.buildable(land, *q, 0.16) && ground.grade(*q) < 750.0);
            let wheel_wet = ground.river(add(mill_at, mul(toward_water, 0.03)));
            if dry_ok
                && wheel_wet
                && taken.free(&yard)
                && clear_of_avoid(mill_at, 0.42, 0.22)
                && placed.iter().all(|m| length(sub(*m, mill_at)) > 0.85)
            {
                taken.claim(&yard);
                watermill(standing, soil, mill_at, toward_water, style, rng);
                placed.push(mill_at);
            }
        }
    }
    placed.len()
}

/// Places bankside watermills along drawn streams/canals in `streams`.
#[allow(clippy::too_many_arguments)]
fn stream_mills(
    standing: &mut Geometry,
    soil: &mut Geometry,
    taken: &mut Taken,
    ground: &Ground,
    land: &Land,
    (style, want): (u8, usize),
    streams: &[Vec<(P2, f32)>],
    avoid_lines: &[Vec<P2>],
    avoid_points: &[P2],
    rng: &mut Rng,
) -> usize {
    if want == 0 || streams.is_empty() {
        return 0;
    }
    let mut placed: Vec<P2> = Vec::new();
    for stream in streams {
        if placed.len() >= want || stream.len() < 4 {
            continue;
        }
        let mut on_this = 0usize;
        let from = (stream.len() / 4).max(1);
        let to = (stream.len() * 4 / 5).max(from + 1).min(stream.len() - 1);
        for k in (from..to).step_by(2) {
            if placed.len() >= want || on_this >= 1 {
                break;
            }
            let (p, half_w) = stream[k];
            let dir = unit(sub(stream[k + 1].0, stream[k - 1].0));
            let side = turn(dir);
            for hand in [1.0f32, -1.0] {
                let out = mul(side, hand);
                let mill_at = add(p, mul(out, half_w + 0.008));
                let toward_water = mul(out, -1.0);
                let along = turn(toward_water);
                let foot = framed(mill_at, along, toward_water, (-0.08, 0.08), (-0.1, -0.004));
                let yard = framed(mill_at, along, toward_water, (-0.105, 0.105), (-0.12, 0.02));
                let dry_ok = foot.iter().all(|q| ground.buildable(land, *q, 0.16) && ground.grade(*q) < 750.0);
                let clear = avoid_lines.iter().all(|l| away(l, mill_at) > 0.18)
                    && avoid_points.iter().all(|a| length(sub(*a, mill_at)) > 0.45)
                    && placed.iter().all(|m| length(sub(*m, mill_at)) > 0.9);
                if dry_ok && clear && taken.free(&yard) {
                    taken.claim(&yard);
                    watermill(standing, soil, mill_at, toward_water, style, rng);
                    placed.push(mill_at);
                    on_this += 1;
                    break;
                }
            }
        }
    }
    placed.len()
}

/// A harbor crane: a round wooden house on the quay (men tread the wheels inside it) under a cap, its jib out over
/// the water toward `way`, a rope down from its tip.
fn crane(out: &mut Geometry, at: P2, way: P2) {
    let wood = rgb(0.56, 0.42, 0.29);
    out.walls(at, &ngon(at, 0.034, 8, 0.0), 0.0, 0.085, wood, WOOD, (BAY, STOREY, 0.0), 0.7);
    out.spire(at, &ngon(at, 0.04, 8, 0.0), 0.085, 0.05, rgb_of(TILES[1]), ROOF);
    let side = mul(turn(way), 0.006);
    let (root, tip) = (add(at, mul(way, 0.01)), add(at, mul(way, 0.13)));
    // The jib: a ribbon seen from above and a blade seen from the side.
    out.face(
        &[up(sub(root, side), 0.1), up(add(root, side), 0.1), up(add(tip, side), 0.17), up(sub(tip, side), 0.17)],
        &[[0.0, 0.0]],
        at,
        [0.0, 1.0, 0.0],
        &[wood],
        PLAIN,
    );
    out.face(
        &[up(root, 0.092), up(root, 0.108), up(tip, 0.178), up(tip, 0.162)],
        &[[0.0, 0.0]],
        at,
        [side[0], 0.0, side[1]],
        &[shade(wood, 0.8)],
        PLAIN,
    );
    let thin = mul(side, 0.4);
    out.face(
        &[up(sub(tip, thin), 0.165), up(add(tip, thin), 0.165), up(add(tip, thin), 0.035), up(sub(tip, thin), 0.035)],
        &[[0.0, 0.0]],
        at,
        [way[0], 0.0, way[1]],
        &[rgb(0.2, 0.16, 0.12)],
        PLAIN,
    );
}

/// Goods set down around `at`, on a deck `deck` high: barrels, crates and bales.
fn cargo(out: &mut Geometry, at: P2, deck: f32, rng: &mut Rng) {
    for _ in 0..rng.pick(&[3, 4, 5]) {
        let p = add(at, [rng.range(-0.035, 0.035), rng.range(-0.035, 0.035)]);
        match rng.pick(&[0, 0, 1, 2]) {
            0 => out.prism(at, &ngon(p, 0.009, 6, 0.0), deck, deck + 0.02, rgb(0.42, 0.3, 0.2), WOOD),
            1 => out.prism(at, &ngon(p, 0.012, 4, rng.unit()), deck, deck + 0.016, rgb(0.56, 0.43, 0.28), WOOD),
            _ => out.prism(at, &ngon(p, 0.013, 4, rng.unit()), deck, deck + 0.012, rgb(0.84, 0.78, 0.62), PLAIN),
        }
    }
}

/// A well: a stone ring under a little roof.
fn well(out: &mut Geometry, at: P2) {
    let stone = rgb(0.8, 0.73, 0.6);
    out.walls(at, &ngon(at, 0.014, 8, 0.0), 0.0, 0.014, stone, STONE, (BAY, STOREY, 0.0), 0.8);
    out.top(at, &ngon(at, 0.014, 8, 0.0), 0.008, rgb(0.12, 0.16, 0.18), PLAIN);
    out.spire(at, &ngon(at, 0.019, 4, 0.4), 0.034, 0.016, rgb(0.45, 0.32, 0.24), ROOF);
}

/// A haystack.
fn haystack(out: &mut Geometry, at: P2, size: f32) {
    let straw = rgb(0.78, 0.66, 0.36);
    let ring = ngon(at, 0.02 * size, 7, 0.0);
    out.walls(at, &ring, 0.0, 0.014 * size, shade(straw, 0.9), PLAIN, (BAY, STOREY, 0.0), 0.75);
    out.spire(at, &ring, 0.014 * size, 0.026 * size, straw, PLAIN);
}

/// Lays a soft-edged patch of trodden earth or grass over `outline` around `center`, fading smoothly to the land
/// around it at its rim (`mark.z` 0 at the edge, `mark.w` 1.0 matching the surrounding ground).
fn soft_patch(soil: &mut Geometry, center: P2, outline: &[P2], center_mark: [f32; 2], edge_mark: [f32; 2], color: Rgb) {
    for k in 0..outline.len() {
        let tri = [center, outline[k], outline[(k + 1) % outline.len()]];
        soil.lay(&tri, &[center_mark, edge_mark, edge_mark], color, EARTH);
    }
}

/// An irregular quadrilateral paddock or yard about `center` along `(u, v)` with half-sizes `(hu, hv)`,
/// each corner nudged deterministically so no plot is a rigid rectangle or circle.
fn irregular_quad(center: P2, u: P2, v: P2, hu: f32, hv: f32, seed: u32) -> [P2; 4] {
    let mut rng = Rng(mix(seed));
    let mut corner = |su: f32, sv: f32| {
        let du = hu * su * rng.range(0.84, 1.16);
        let dv = hv * sv * rng.range(0.84, 1.16);
        add(center, add(mul(u, du), mul(v, dv)))
    };
    [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)]
}

/// A village around `at`, its lane along `way`: farmsteads in clusters around their yards (houses, a barn, hay),
/// a green with its well, the church in its yard at the lane's end, a granary, a stable, a smithy, a mill where
/// attested or beside water, and garden plots along an irregular common that follows the land. Returns the ground
/// plots claimed for fields to keep off.
#[allow(clippy::too_many_arguments)]
fn village(
    out: &mut Geometry,
    soil: &mut Geometry,
    ways: &mut Ways,
    ground: &Ground,
    land: &Land,
    at: P2,
    way: P2,
    (style, fine): (u8, f32),
    rng: &mut Rng,
) -> Vec<Vec<P2>> {
    let side = turn(way);
    // Each building drawn `fine` times the town's measure about its own middle (its place in the village kept).
    let by = |out: &mut Geometry, at: P2, build: &mut dyn FnMut(&mut Geometry)| {
        let from = out.mark();
        build(out);
        out.shrink(from, at, fine, true);
    };
    let place = |along: f32, across: f32| add(at, add(mul(way, along), mul(side, across)));
    let mut v_rng = Rng(mix(at[0].to_bits() ^ at[1].to_bits().rotate_left(11) ^ 0x71a6));
    let mut claims: Vec<Vec<P2>> = Vec::new();
    // An elongated, irregular village green & common following the street and widening around the well.
    let stations = [-0.45, -0.26, -0.06, 0.14, 0.34, 0.43];
    let mut common: Vec<P2> = Vec::with_capacity(stations.len() * 2);
    for (i, &u) in stations.iter().enumerate() {
        let swell = if i == 2 || i == 3 { 0.145 } else { 0.105 };
        common.push(place(u + v_rng.range(-0.02, 0.02), swell * v_rng.range(0.8, 1.25)));
    }
    for (i, &u) in stations.iter().enumerate().rev() {
        let swell = if i == 2 || i == 3 { 0.145 } else { 0.105 };
        common.push(place(u + v_rng.range(-0.02, 0.02), -swell * v_rng.range(0.8, 1.25)));
    }
    soft_patch(soil, place(0.0, 0.01), &common, [0.85, 0.2], [0.0, 0.92], rgb(0.6, 0.52, 0.37));
    claims.push(common);
    // Its street, bending a little through it; each yard's track onto it.
    let bow = rng.range(-0.04, 0.04);
    ways.lay(ground, &natural(&[place(-0.42, 0.0), place(-0.03, bow), place(0.36, 0.0)], 0.0), VICINALE);
    let fits = |outline: &[P2]| outline.iter().all(|q| ground.buildable(land, *q, 0.12));
    // A building `long` by `across` (half sizes) around `c`, its long side the way `lie` points.
    let rect = |c: P2, lie: P2, long: f32, across: f32| -> [P2; 4] {
        let (u, v) = (mul(lie, long), mul(turn(lie), across));
        [sub(sub(c, u), v), sub(add(c, u), v), add(add(c, u), v), add(sub(c, u), v)]
    };
    let thatch = rgb(0.62, 0.54, 0.36);
    // The green: its well and its great tree (a walnut, an oak, an elm), on a stream of the trees' own.
    by(out, place(0.0, 0.035), &mut |out| well(out, place(0.0, 0.035)));
    let mut trees = rng.trees(0x7111);
    let round: &[u32] = if matches!(style, LOMBARD | VENETIAN) {
        &[TREE_WALNUT, TREE_POLLARD, TREE_OAK, TREE_POPLAR]
    } else if matches!(style, ROMAN | SOUTHERN) {
        &[TREE_OAK, TREE_HOLM_OAK, TREE_WALNUT, TREE_OLIVE]
    } else {
        &[TREE_OAK, TREE_WALNUT, TREE_OAK, TREE_HOLM_OAK]
    };
    out.tree(place(-0.05 + trees.range(-0.02, 0.02), -0.04), trees.range(1.0, 1.25), trees.pick(round), trees.unit());
    // The farmsteads, in clusters around their yards.
    let clusters = rng.pick(&[2, 3, 3]);
    for k in 0..clusters {
        let hand = if k % 2 == 0 { 1.0 } else { -1.0 };
        let yard =
            place(-0.26 + 0.52 * (k as f32 + rng.range(0.2, 0.8)) / clusters as f32, hand * rng.range(0.15, 0.24));
        ways.lay(ground, &[yard, place(dot(sub(yard, at), way), 0.0)], CARRAIA);
        farmstead(out, soil, yard, fine, rng, &fits);
        claims.push(
            irregular_quad(yard, way, side, 0.145, 0.145, yard[0].to_bits() ^ yard[1].to_bits().rotate_left(7))
                .to_vec(),
        );
        // A tree or two by the yard.
        grove(out, add(yard, mul(side, hand * 0.11)), 0.05, 2, round, &mut trees, |p| {
            ground.buildable(land, p, 0.1) && away(&[yard, yard], p) > 0.09
        });
        // A garden plot behind.
        let plot = rect(add(yard, mul(side, hand * 0.19)), way, rng.range(0.07, 0.11), 0.045);
        if fits(&plot) {
            claims.push(plot.to_vec());
            let kind = rng.pick(&[SOWN, VINES, SOWN]);
            let crop = rng.pick(&[(0.33, 0.41, 0.24), (0.5, 0.41, 0.32), (0.31, 0.39, 0.2)]);
            let tone = rgb_of(crop);
            let mut own = Rng(mix(rng.0 ^ 0x7a3c_9e15));
            if own.chance(0.4) {
                beds_own(soil, &plot, way[1].atan2(way[0]) + PI / 2.0, &[(kind, tone)], &mut own);
            } else {
                soil.field(middle(&plot), &plot, |_| 1.0, way[1].atan2(way[0]) + PI / 2.0, tone, kind);
            }
        }
    }
    // The church in its yard, at the lane's end.
    let c = place(0.47, 0.03);
    let nave = rect(c, way, 0.075, 0.04);
    if fits(&nave) {
        let wall = rgb(0.85, 0.78, 0.63);
        let tiles = rgb_of(TILES[0]);
        let churchyard = irregular_quad(sub(c, mul(way, 0.02)), way, side, 0.14, 0.095, c[0].to_bits() ^ 0x4368);
        soft_patch(soil, c, &churchyard, [0.85, 0.25], [0.0, 0.92], rgb(0.56, 0.5, 0.36));
        claims.push(churchyard.to_vec());
        by(out, c, &mut |out| {
            out.hall(&nave, 0.11, wall, STONE, STOREY, tiles, false);
            let bell = add(c, add(mul(way, -0.1), mul(side, 0.052)));
            out.tower(&ngon(bell, 0.032, 4, PI / 4.0 + way[1].atan2(way[0])), 0.23, wall, Some((0.08, tiles)));
        });
        // Its churchyard's cypresses.
        for hand in [-1.0, 1.0] {
            if trees.chance(0.85) {
                let q = add(c, add(mul(way, 0.11 + trees.range(-0.01, 0.01)), mul(side, hand * 0.06)));
                out.tree(q, trees.range(0.68, 0.85), TREE_CYPRESS, trees.unit());
            }
        }
    }
    // The granary: square and tall under a pointed roof. The stable: a long low shed. The smithy, with its
    // chimney.
    let granary = place(-0.38, -0.085);
    if fits(&ngon(granary, 0.05, 4, 0.0)) {
        claims.push(irregular_quad(granary, way, side, 0.055, 0.055, granary[0].to_bits() ^ 0x6712).to_vec());
        let angle = PI / 4.0 + way[1].atan2(way[0]);
        by(out, granary, &mut |out| {
            out.walls(
                granary,
                &ngon(granary, 0.036, 4, angle),
                0.0,
                0.075,
                rgb(0.8, 0.72, 0.58),
                STONE,
                (BAY, STOREY, 0.0),
                0.7,
            );
            out.spire(granary, &ngon(granary, 0.042, 4, angle), 0.075, 0.04, rgb_of(TILES[2]), ROOF);
        });
    }
    let stable = rect(place(-0.36, 0.1), way, 0.07, 0.022);
    if fits(&stable) {
        claims.push(irregular_quad(middle(&stable), way, side, 0.082, 0.036, stable[0][0].to_bits() ^ 0x57ab).to_vec());
        by(out, middle(&stable), &mut |out| {
            out.hall(&stable, 0.026, rgb(0.48, 0.36, 0.25), WOOD, STOREY, shade(thatch, 0.9), false)
        });
    }
    let smithy = rect(place(0.2, -0.085), way, 0.04, 0.03);
    if fits(&smithy) {
        claims.push(irregular_quad(middle(&smithy), way, side, 0.054, 0.044, smithy[0][0].to_bits() ^ 0x5317).to_vec());
        by(out, middle(&smithy), &mut |out| {
            out.hall(&smithy, STOREY, rgb(0.74, 0.66, 0.54), STONE, STOREY, rgb_of(TILES[5]), false);
            let chimney = add(middle(&smithy), mul(way, 0.03));
            let flue = ngon(chimney, 0.007, 4, 0.0);
            out.prism(middle(&smithy), &flue, STOREY, STOREY + 0.045, rgb(0.5, 0.42, 0.36), STONE);
        });
    }
    // The mill, at the village's edge: windmills only where attested.
    let mill = place(-0.1, -0.4);
    if has_windmills(style) && fits(&ngon(mill, 0.08, 4, 0.0)) {
        claims.push(irregular_quad(mill, way, side, 0.075, 0.075, mill[0].to_bits() ^ 0x3111).to_vec());
        windmill(out, mill, unit([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]));
    }
    // Clumps of trees a little way out, where the village's beasts graze: claimed, so the fields keep off them.
    for _ in 0..3 {
        let p = add(at, [trees.range(-0.55, 0.55), trees.range(-0.55, 0.55)]);
        if length(sub(p, at)) > 0.36 && ground.buildable(land, p, 0.1) {
            let count = trees.pick(&[3, 4, 5, 6]);
            let before = out.trees.len();
            grove(out, p, 0.07, count, round, &mut trees, |q| ground.buildable(land, q, 0.1));
            if out.trees.len() > before {
                let turned = [trees.range(-1.0, 1.0), trees.range(-1.0, 1.0)];
                let u = if length(turned) > 0.1 { unit(turned) } else { way };
                claims.push(irregular_quad(p, u, turn(u), 0.1, 0.085, p[0].to_bits() ^ 0x6c0e).to_vec());
            }
        }
    }
    claims
}

/// The outskirts between the roads out of a town, as they filled (the user, 20 November: the suburbs were "too
/// perfectly aligned with the roads ... Of course they can be denser around the roads, but the rest can't be
/// empty"): at each of `tries` places `pick`ed, as `chance` has it (by the place and how far its nearest road is,
/// `road_at`), a few houses in a row along the lane, neighbours built by one another, each with its front to the
/// lane, its yard and its kitchen garden behind, and now and then a shed: no house without its plot (a house
/// is built whole or not at all, so the field under it is cleared); or, off the road, a farmstead round its yard.
/// Then each finds its way to the nearest way (the user, 21 November: "very tiny paths are enough to connect a house
/// to others or to a larger road"), the nearest first, so the farther join the paths of the nearer and they fork: a
/// farmstead by its cart track, a row of houses standing off the street by a footpath from the first house's door,
/// the others' doors onto it, each round what is built (`trodden`). Only where it `fits` and is not taken.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn outskirts(
    (standing, soil, taken, rng): (&mut Geometry, &mut Geometry, &mut Taken, &mut Rng),
    (ways, ground): (&mut Ways, &Ground),
    (tries, fine): (usize, f32),
    pick: &dyn Fn(&mut Rng) -> P2,
    chance: &dyn Fn(P2, f32) -> f32,
    road_at: &dyn Fn(P2) -> Option<(P2, f32)>,
    fits: &dyn Fn(P2) -> bool,
) {
    let all_fit = |outline: &[P2]| outline.iter().all(|c| fits(*c));
    let grown = |q: &[P2; 4], by: f32| {
        let c = middle(q);
        q.map(|p| add(p, mul(unit(sub(p, c)), by * std::f32::consts::SQRT_2)))
    };
    // What finds its way afterwards: each farmstead's yard, and each group's doors (the first's the group's path's).
    let mut farms: Vec<P2> = Vec::new();
    let mut groups: Vec<Vec<P2>> = Vec::new();
    for _ in 0..tries {
        let p = pick(rng);
        if !fits(p) || taken.taken(p) {
            continue;
        }
        let Some((on_road, by_road)) = road_at(p) else { continue };
        if by_road < 0.1 || !rng.chance(chance(p, by_road)) {
            continue;
        }
        let facing = unit(sub(p, on_road));
        let along = turn(facing);
        if by_road > 0.3 && rng.chance(0.22) {
            let room = irregular_quad(
                p,
                along,
                facing,
                0.175 * fine,
                0.175 * fine,
                p[0].to_bits() ^ p[1].to_bits().rotate_left(13),
            );
            if all_fit(&room) && taken.free(&room) {
                taken.claim(&room);
                farmstead(standing, soil, p, fine, rng, &all_fit);
                farms.push(p);
            }
            continue;
        }
        // A short row along the lane, each house on its own plot: its front to the lane, its yard and its kitchen
        // garden behind, and a shed in the yard now and then. A house is built whole or not at
        // all, so none stands without its plot; neighbours come one after another along the lane, each a little set
        // back or turned from the last, as each was put up in its own time.
        let together = rng.pick(&[1, 2, 2, 3, 3, 4]);
        let mut doors: Vec<P2> = Vec::new();
        let mut run = -rng.range(0.0, 0.12) * fine;
        for _ in 0..together {
            let (wide, deep) = (rng.range(0.06, 0.1) * fine, rng.range(0.055, 0.085) * fine);
            let (yard_deep, garden_deep) = (rng.range(0.05, 0.09) * fine, rng.range(0.05, 0.09) * fine);
            let gap = rng.range(0.06, 0.1) * fine;
            let at_u = run + wide / 2.0;
            run += wide + gap;
            // Its front a little nearer or farther from the lane than its neighbour's, and turned a little.
            let set = by_road + rng.range(-0.012, 0.018) * fine;
            let tilt = rng.range(-0.05, 0.05);
            let (s, c) = tilt.sin_cos();
            let turned_by = |v: P2| [v[0] * c - v[1] * s, v[0] * s + v[1] * c];
            let (way, back) = (turned_by(along), turned_by(facing));
            let at = add(on_road, add(mul(along, at_u), mul(facing, set)));
            let house = framed(at, way, back, (-wide / 2.0, wide / 2.0), (0.0, deep));
            let yard =
                framed(at, way, back, (-wide / 2.0 - 0.01 * fine, wide / 2.0 + 0.02 * fine), (deep, deep + yard_deep));
            let garden = framed(
                at,
                way,
                back,
                (-wide / 2.0 - 0.005 * fine, wide / 2.0 + rng.range(0.005, 0.02) * fine),
                (deep + yard_deep, deep + yard_deep + garden_deep),
            );
            let lot = framed(
                at,
                way,
                back,
                (-wide / 2.0 - 0.015 * fine, wide / 2.0 + 0.03 * fine),
                (0.0, deep + yard_deep + garden_deep + 0.01 * fine),
            );
            let centre = middle(&lot);
            let inside = [centre, lerp(centre, middle(&house), 0.5), lerp(centre, middle(&garden), 0.5)];
            if !all_fit(&lot) || !inside.iter().all(|q| fits(*q)) || !taken.free(&grown(&lot, 0.008 * fine)) {
                continue;
            }
            taken.claim(&grown(&lot, 0.008 * fine));
            let storeys = if by_road < 0.25 { rng.pick(&[1.0, 2.0, 2.0]) } else { rng.pick(&[1.0, 1.0, 2.0]) };
            cottage_by(standing, fine, &house, storeys, false, rng);
            doors.push(sub(at, mul(back, 0.018 * fine)));
            let (color, stuff) = if rng.chance(0.5) {
                (shade(rgb(0.44, 0.49, 0.27), rng.range(0.88, 1.08)), GRASS)
            } else {
                (shade(rgb(0.6, 0.52, 0.38), rng.range(0.9, 1.05)), EARTH)
            };
            soil.lay(&yard, &[[1.0, 0.1]], color, stuff);
            let (kind, crop) = rng.pick(&[
                (SOWN, (0.31, 0.39, 0.2)),
                (VINES, (0.55, 0.46, 0.35)),
                (SOWN, (0.5, 0.41, 0.32)),
                (MEADOW, (0.33, 0.4, 0.25)),
            ]);
            let tone = shade(rgb_of(crop), rng.range(0.9, 1.08));
            beds(soil, &garden, way[1].atan2(way[0]), tone, kind, rng);
            // A tree in the garden, at its far end: a fruit tree, a walnut, a bush.
            let mut trees = rng.trees(0x0e75);
            if trees.chance(0.7) {
                let tree_at =
                    lerp(lerp(garden[3], garden[2], trees.range(0.15, 0.85)), middle(&garden), trees.range(0.1, 0.3));
                standing.tree(
                    tree_at,
                    trees.range(0.6, 0.9) * if fine < 1.0 { TREE_FINE } else { 1.0 },
                    trees.pick(&[TREE_WALNUT, TREE_OAK, TREE_SHRUB]),
                    trees.unit(),
                );
            }
            if rng.chance(0.35) {
                let shed = framed(
                    add(middle(&yard), mul(way, wide * 0.25)),
                    way,
                    back,
                    (-0.02 * fine, 0.02 * fine),
                    (-0.018 * fine, 0.018 * fine),
                );
                let tiles = rgb_of(rng.pick(&TILES));
                standing.hall_by(fine, &shed, 0.025, rgb(0.5, 0.39, 0.27), WOOD, STOREY, tiles, false);
            }
        }
        if doors.is_empty() {
            continue;
        }
        groups.push(doors);
    }
    // A way worn from `from` (a door, a yard's edge: `leaving` it) round what is built to the nearest way `which`
    // takes, within `within`; on to that way's middle.
    let find = |ways: &Ways, taken: &Taken, from: P2, within: f32, leaving: f32, which: &dyn Fn(&Way) -> bool| {
        let joins = |q: P2| ways.on(q, 0.02, which);
        let open = |q: P2| length(sub(q, from)) < leaving || (!taken.taken(q) && fits(q));
        let path = worn_path(from, 0.03, within, open, |q| joins(q).is_some())?;
        let end = path[path.len() - 1];
        let joined = joins(end)?;
        let (onto, _, _) = ways.nearest(end, 0.1, |k, _| k == joined)?;
        let mut path = path;
        path.push(onto);
        (length(sub(onto, from)) > 0.03).then(|| natural(&path, 0.012))
    };
    // The nearest first.
    let mut pending: Vec<(f32, usize)> = farms
        .iter()
        .chain(groups.iter().map(|doors| &doors[0]))
        .enumerate()
        .map(|(k, p)| (ways.nearest(*p, 2.5, |_, _| true).map_or(f32::MAX, |(_, _, d)| d), k))
        .collect();
    pending.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (_, k) in pending {
        if k < farms.len() {
            if let Some(track) = find(ways, taken, farms[k], 2.4, 0.2, &|w| w.rank <= CARRAIA) {
                taken.claim_line(&track, HALF_WIDE[CARRAIA as usize] + 0.004);
                ways.lay(ground, &track, CARRAIA);
            }
            continue;
        }
        let doors = &groups[k - farms.len()];
        let Some(path) = find(ways, taken, doors[0], 2.4, 0.045, &|_| true) else { continue };
        taken.claim_line(&path, HALF_WIDE[SENTIERO as usize] + 0.004);
        ways.lay(ground, &path, SENTIERO);
        for door in &doors[1..] {
            if let Some(spur) = find(ways, taken, *door, 0.3, 0.045, &|w| w.rank == SENTIERO) {
                taken.claim_line(&spur, HALF_WIDE[SENTIERO as usize] + 0.004);
                ways.lay(ground, &spur, SENTIERO);
            }
        }
    }
}

/// Lanes between a town's villages and to the roads about them, where the ways already there go round (the user, 21
/// November: "We should have as much as possible alternatives for roads, but not directly city to city, roads also
/// can be forked"): from each village (its middle and the way its street runs, and where its own lane meets its
/// road) to the nearest other village within 3.2 unless their lanes and the road between join them within half
/// again as far; or else to the nearest road or lane it is not on, within 2.2. Each found over the land by `lane`
/// and laid as a via vicinale.
fn cross_lanes(
    ways: &mut Ways,
    ground: &Ground,
    villages: &[(P2, P2, P2)],
    lane: &mut dyn FnMut(P2, P2) -> Option<Vec<P2>>,
) {
    let ends = |k: usize| {
        let (v, w, _) = villages[k];
        [sub(v, mul(w, 0.42)), add(v, mul(w, 0.36))]
    };
    let nearest_end = |k: usize, to: P2| {
        let [a, b] = ends(k);
        if length(sub(a, to)) <= length(sub(b, to)) { a } else { b }
    };
    let mut joined: Vec<(usize, usize)> = Vec::new();
    for i in 0..villages.len() {
        let (v, _, meets) = villages[i];
        let other = (0..villages.len())
            .filter(|j| *j != i)
            .min_by(|a, b| length(sub(villages[*a].0, v)).total_cmp(&length(sub(villages[*b].0, v))).then(a.cmp(b)));
        if let Some(j) = other {
            let (w, _, meets_j) = villages[j];
            let direct = length(sub(w, v));
            let round = length(sub(meets, v)) + length(sub(meets_j, meets)) + length(sub(w, meets_j));
            if joined.contains(&(i.min(j), i.max(j))) {
                continue;
            }
            if direct < 3.2 && round > 1.5 * direct {
                let from = nearest_end(i, w);
                if let Some(line) = lane(from, nearest_end(j, from)) {
                    ways.lay(ground, &line, VICINALE);
                    joined.push((i.min(j), i.max(j)));
                    continue;
                }
            }
        }
        // Or a lane to the nearest road or lane it is not on.
        let other_way = ways.nearest(v, 2.2, |_, w| w.rank <= VICINALE && away(&w.line, meets) > 1.0);
        if let Some((to, _, _)) = other_way.filter(|(_, _, gap)| *gap > 0.8)
            && let Some(line) = lane(nearest_end(i, to), to)
        {
            ways.lay(ground, &line, VICINALE);
        }
    }
}

/// A farmstead round its yard at `yard`: its barn, long and low under a great roof of thatch with its hay beside
/// it, and its house, stable and sheds about the yard, each its own way; what does not `fit` is left out.
/// Drawn `fine` times the town's measure.
fn farmstead(
    out: &mut Geometry,
    soil: &mut Geometry,
    yard: P2,
    fine: f32,
    rng: &mut Rng,
    fits: &dyn Fn(&[P2]) -> bool,
) {
    let s = fine;
    let rect = |c: P2, lie: P2, long: f32, across: f32| -> [P2; 4] {
        let (u, v) = (mul(lie, long), mul(turn(lie), across));
        [sub(sub(c, u), v), sub(add(c, u), v), add(add(c, u), v), add(sub(c, u), v)]
    };
    let thatch = rgb(0.62, 0.54, 0.36);
    let yard_turn = rng.unit() * TAU;
    let mut yard_rng = Rng(mix(yard[0].to_bits() ^ yard[1].to_bits().rotate_left(13) ^ 0x4f1a));
    let around: Vec<P2> = (0..8)
        .map(|k| {
            let a = yard_turn + TAU * k as f32 / 8.0 + yard_rng.range(-0.18, 0.18);
            let r = yard_rng.range(0.055, 0.105) * s;
            add(yard, [r * a.cos(), r * a.sin()])
        })
        .collect();
    soft_patch(soil, yard, &around, [0.85, 0.12], [0.0, 0.85], rgb(0.62, 0.53, 0.38));
    let count = rng.pick(&[3, 4, 4, 5]);
    let turned = rng.range(0.0, TAU);
    for h in 0..count {
        let angle = turned + TAU * h as f32 / count as f32 + rng.range(-0.25, 0.25);
        let out_way = [angle.cos(), angle.sin()];
        let c = add(yard, mul(out_way, rng.range(0.085, 0.105) * s));
        if h == 0 {
            let barn = rect(c, turn(out_way), 0.062 * s, 0.034 * s);
            if fits(&barn) {
                let roof = shade(thatch, rng.range(0.85, 1.0));
                out.hall_by(s, &barn, 0.03, rgb(0.5, 0.38, 0.26), WOOD, STOREY, roof, true);
                haystack(out, add(c, mul(out_way, 0.07 * s)), rng.range(0.9, 1.3) * s);
                haystack(
                    out,
                    add(c, add(mul(out_way, 0.06 * s), mul(turn(out_way), 0.05 * s))),
                    rng.range(0.7, 1.0) * s,
                );
            }
            continue;
        }
        let outline = rect(c, turn(out_way), rng.range(0.036, 0.05) * s, rng.range(0.026, 0.033) * s);
        if !fits(&outline) {
            continue;
        }
        let straw = rng.chance(0.45);
        let roof = if straw { thatch } else { rgb_of(rng.pick(&TILES)) };
        let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.8, 1.0));
        let storeys = rng.pick(&[1.0, 1.0, 2.0]);
        let roof = shade(roof, rng.range(0.85, 1.05));
        out.hall_by(s, &outline, STOREY * storeys, plaster, PLASTER, STOREY, roof, straw);
    }
    // Its kitchen garden between two of the buildings.
    let gap = turned + TAU * (rng.range(0.0, 1.0) + 0.5) / count as f32;
    let toward = [gap.cos(), gap.sin()];
    let garden =
        rect(add(yard, mul(toward, 0.115 * s)), turn(toward), rng.range(0.022, 0.032) * s, rng.range(0.014, 0.02) * s);
    if fits(&garden) {
        let (kind, crop) =
            rng.pick(&[(SOWN, (0.31, 0.39, 0.2)), (VINES, (0.55, 0.46, 0.35)), (SOWN, (0.5, 0.41, 0.32))]);
        beds(soil, &garden, toward[1].atan2(toward[0]), shade(rgb_of(crop), rng.range(0.9, 1.08)), kind, rng);
    }
    // A tree by the yard, across it from the garden: no farm without one.
    let mut trees = rng.trees(0xfa12);
    let tree_at = add(yard, mul([-toward[0], -toward[1]], trees.range(0.06, 0.08) * s));
    if fits(&[tree_at]) {
        let size = trees.range(0.7, 0.95) * if s < 1.0 { TREE_FINE } else { 1.0 };
        out.tree(tree_at, size, trees.pick(&[TREE_WALNUT, TREE_OAK, TREE_CYPRESS]), trees.unit());
    }
}

/// Whether a town of `pop` at `at` (map pixels), in `county`, stands by the water with room enough along its own
/// shore, so that `city` builds it.
pub fn by_water(ground: &Ground, at: [f32; 2], pop: f32, county: u16) -> bool {
    let half = town_half(pop);
    Frame::new(ground, at, 2.0 * half + 2.6).is_some_and(|frame| {
        let (west, east) = frame.room(ground, county, half);
        (east - west - 1.0) / 2.0 >= 0.9
    })
}

/// Where and how an inland town of `half` lies: the way of its axis, whether on a hillside, its middle (in its
/// layout), and how much smaller it must be to fit its county. On a river it lies along it, on the seat's bank, the
/// river along its lower side (as Pavia on the Ticino, Turin on the Po); on a hillside along the slope, its upper side
/// uphill (where its castle goes); else along its main road (to the greatest town it leads to: the Via Emilia, say).
/// It is moved a little, if it must, onto its own county's land.
fn inland_site(ground: &Ground, site: &Site, land: &Land, half: f32) -> (P2, bool, P2, f32) {
    let at = site.at;
    let across = (0.7 * half).max(1.0);
    let own = |p: P2| land.holds(ground.county(p), p) && ground.shore(p) > 0.1;
    // How much of a town about `middle` lies on its own county's land.
    let share = |middle: P2, way: P2| -> f32 {
        let (mut got, mut all) = (0.0f32, 0.0f32);
        for i in -6..=6 {
            for j in -4..=4 {
                let (u, v) = (i as f32 / 6.0, j as f32 / 4.0);
                if u * u + v * v <= 1.0 {
                    all += 1.0;
                    got += f32::from(u8::from(own(add(middle, add(mul(way, u * half), mul(turn(way), v * across))))));
                }
            }
        }
        got / all.max(1.0)
    };
    if let Some((q, way, reach)) = ground.wet.and_then(|w| w.nearest(ground.real(at), 1.6 * ground.scale)) {
        let q = ground.local(q);
        let way = if dot(sub(at, q), turn(way)) < 0.0 { mul(way, -1.0) } else { way };
        // Off the river only as far as it must be for the river to run along its lower side, and not far from its
        // seat (a great neighbor may be near).
        let off = dot(sub(at, q), turn(way));
        let wanted = reach / ground.scale + 0.15 + across;
        let middle = add(at, mul(turn(way), (wanted - off).clamp(0.0, 0.5 * across)));
        return (way, false, middle, share(middle, way).max(0.5).sqrt().min(1.0));
    }
    let e = 0.6;
    let slope = [
        ground.metres(add(at, [e, 0.0])) - ground.metres(sub(at, [e, 0.0])),
        ground.metres(add(at, [0.0, e])) - ground.metres(sub(at, [0.0, e])),
    ];
    let (way, hilly) = if length(slope) > 2.0 * e * 120.0 {
        (mul(unit(turn(slope)), -1.0), true)
    } else {
        let main = site
            .links
            .iter()
            .filter(|l| l.points.len() > 2)
            .max_by(|a, b| {
                let pop = |l: &Link| l.other.as_ref().map_or(0.0, |o| o.pop);
                pop(a).total_cmp(&pop(b))
            })
            .map(|l| unit(sub(ground.local(l.points[(l.points.len() - 1).min(12)]), at)));
        (main.unwrap_or([1.0, 0.0]), false)
    };
    // Onto its own land: the best of a few places near the seat, the nearer the better.
    let mut best = (share(at, way), at);
    for k in 0..8 {
        let angle = TAU * k as f32 / 8.0;
        for r in [0.2, 0.4] {
            let middle = add(at, mul([angle.cos(), angle.sin()], r * half));
            let got = share(middle, way) - 0.1 * r;
            if got > best.0 + 0.02 {
                best = (got, middle);
            }
        }
    }
    (way, hilly, best.1, best.0.max(0.5).sqrt().min(1.0))
}

/// Whether the water off `p` is the open sea (it lies far from any shore within some way), not a lake.
fn open_sea(ground: &Ground, p: P2) -> bool {
    (0..16).any(|k| {
        let angle = TAU * k as f32 / 16.0;
        // Some 4, 8 and 12 map pixels out, more than 3 from any shore.
        [3.9, 7.8, 11.7].iter().any(|r| {
            let r = r / ground.scale;
            ground.shore(add(p, [r * angle.cos(), r * angle.sin()])) * ground.scale < -3.1
        })
    })
}

/// A port's haven, as its coast makes it (`city`'s harbor): a deep inlet closed by its chain, a bay sheltered by one
/// mole from its open hand, an open rocky shore with two moles round a basin, a low shore's river mouth between
/// two piers (how far along the shore), or an open beach.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Haven {
    Inlet,
    Bay,
    Moles,
    Canal(f32),
    Beach,
}

/// The ground's slope behind a port's waterfront (metres a map pixel) from which its shore is rock.
const ROCKY: f32 = 30.0;

/// A port's haven, and the hand of its shore (along its frame) the open sea comes from. As history knew it where the
/// seat says (`Site::haven`); else as its coast makes it, looking out from its waterfront over some 5 map pixels of
/// sea: how much of it land closes in, and from which hand the open sea comes; whether the shore is rock (its slope
/// behind the waterfront) or a low beach; whether a river comes out by it. On a lake, or for a small port, a beach.
fn haven_of(ground: &Ground, frame: &Frame, site: &Site, half: f32) -> (Haven, f32) {
    let size = (site.pop as f32 / 1000.0).sqrt();
    let span = half + 0.36;
    let from = frame.at(0.0, -0.3);
    let seaward = mul(frame.inland(0.0), -1.0);
    let along = unit(sub(frame.at(1.0, 0.0), frame.at(-1.0, 0.0)));
    let step = 5.0 / ground.scale / 50.0;
    let (mut closed, mut looked, mut open) = (0usize, 0usize, [0.0f32, 0.0]);
    for k in 0..48 {
        let a = TAU * k as f32 / 48.0;
        let d = [a.cos(), a.sin()];
        if dot(d, seaward) < 0.15 {
            continue;
        }
        looked += 1;
        if (1..=50).any(|s| ground.shore(add(from, mul(d, step * s as f32))) > 0.0) {
            closed += 1;
        } else {
            open = add(open, d);
        }
    }
    let shelter = closed as f32 / looked.max(1) as f32;
    let toward = dot(open, along);
    let hand = if toward.abs() > 0.25 * length(open).max(1e-3) {
        toward.signum()
    } else if site.seed.is_multiple_of(2) {
        1.0
    } else {
        -1.0
    };
    let rock = (-4..=4).map(|i| ground.grade(frame.at(i as f32 * 0.2 * half, 0.5))).sum::<f32>() / 9.0;
    let mouth = (0..=40)
        .map(|i| -span - 0.5 + (2.0 * span + 1.0) * i as f32 / 40.0)
        .filter(|s| ground.river(frame.at(*s, 0.2)) || ground.river(frame.at(*s, 0.45)))
        .min_by(|a, b| a.abs().total_cmp(&b.abs()));
    let haven = if !open_sea(ground, from) || size <= 6.0 {
        Haven::Beach
    } else {
        match site.haven {
            1 => Haven::Inlet,
            2 => Haven::Bay,
            3 => Haven::Moles,
            4 => Haven::Canal(mouth.unwrap_or(0.0)),
            5 => Haven::Beach,
            _ if shelter > 0.5 => Haven::Inlet,
            _ if shelter > 0.15 => Haven::Bay,
            _ if rock > ROCKY => Haven::Moles,
            _ => mouth.map_or(Haven::Beach, Haven::Canal),
        }
    };
    (haven, hand)
}

/// How many houses the last inland town built on this thread stood within its walls.
pub fn houses_built() -> u32 {
    inland::HOUSES.with(|h| h.get())
}

/// Whether the great ports are still built the old way (P-60 builds them as the inland towns are).
const OLD_PORTS: bool = false;

/// Builds the port city at `site`; `None` if its seat is not by the water.
pub fn city(ground: &Ground, site: &Site) -> Option<City> {
    if site.special == VENICE {
        return Some(venice::venice(ground, site));
    }
    let mut rng = Rng(mix(site.seed ^ 0x9e37_79b9));
    let size = (site.pop as f32 / 1000.0).sqrt();
    let half = town_half(site.pop as f32);
    let deep = (0.25 * size).clamp(1.0, 2.3);
    let great = site.pop >= 200_000;
    // How far a town has outgrown its walls: a small town has a few houses outside its gates, a city its suburbs
    // (Genoa's, which the user approved, at 1).
    let growth = smoothstep(3.5, 7.5, size);
    // Its own county, until its roads lead into its neighbors'.
    let first = Land::own(site, ground);
    let land = &first;
    // How far the farmed country reaches beyond the walls.
    let belt = 2.0;
    // By the water, a port laid along its shore; inland, a town laid along its axis with its walls all around, as
    // the towns of the Po plain and its hills were (their Roman grid at the heart of the plain's).
    let shore_frame = Frame::new(ground, site.at, 2.0 * half + 2.6).filter(|frame| {
        let (west, east) = frame.room(ground, site.county, half);
        (east - west - 1.0) / 2.0 >= 0.9
    });
    let coastal = shore_frame.is_some();
    // Its region's style; a Ligurian town inland is built as the Po plain's are.
    let style = if site.style == LIGURIAN && !coastal || site.style == 0 { LOMBARD } else { site.style };
    // Pisa in 1490 was a river city some way up the Arno from its silting port: it is built as one. A small port
    // (no moles: its boats drawn up on its beach) grows from its heart along its streets as an inland town does
    // (the user, 20 November, of small towns laid as rectangles of blocks along the shore).
    let haven = shore_frame.as_ref().map(|frame| haven_of(ground, frame, site, half).0);
    // (P-60: every port is built so, its houses as fine as an inland town's, and its harbour works beside it:
    // `harbour`.)
    if !coastal || site.special == PISA || size <= 6.0 || haven == Some(Haven::Beach) || !OLD_PORTS {
        return inland::town(ground, site, if site.style == 0 { LOMBARD } else { site.style });
    }
    let (axis, hilly, lies, smaller) =
        if coastal { ([1.0, 0.0], false, site.at, 1.0) } else { inland_site(ground, site, land, half) };
    // Rome's ancient walls hold far more than its people fill.
    let half = half * smaller * if site.special == ROME { 1.35 } else { 1.0 };
    // How much of the town within its walls is built up: in Rome, only its heart (the abitato).
    let built_up = if site.special == ROME { 0.45 } else { 0.0 };
    // Inland: half its depth across its axis, its middle on it.
    let across = (0.7 * half).max(1.0);
    let mut frame = match shore_frame {
        Some(frame) => frame,
        None => Frame::straight(lies, axis, across, 2.0 * half + 3.0),
    };
    // Inland, a town of the plain keeps the Roman grid at its heart.
    let grid = !coastal && !hilly && size > 5.0;
    // The town keeps to its own county: it lies along as much of the shore as is its county's, moved along it
    // from the seat if it must, and is no longer than that.
    let own = |p: P2| {
        let county = ground.county(p);
        county == site.county || county == 0
    };
    let (west, east) =
        if coastal { frame.room(ground, site.county, half) } else { (-2.0 * half - 1.0, 2.0 * half + 1.0) };
    let longest = (east - west - 1.0) / 2.0;
    // Where along that shore: where its county leaves it the most room inland, not far from the seat. A town that
    // its county keeps from going as deep as it would is longer instead.
    let reaches: Vec<f32> = (0..=((east - west) / 0.1) as usize)
        .map(|k| {
            let s = west + 0.1 * k as f32;
            let mut t = 0.3;
            while t < 6.0 && own(frame.at(s, t + 0.1)) {
                t += 0.1;
            }
            t
        })
        .collect();
    let reach_at = |s: f32| reaches[(((s - west) / 0.1).round().max(0.0) as usize).min(reaches.len() - 1)];
    // For a town `half` long each way: where it lies best, and how much of the depth it wants it gets there.
    let fit = |half: f32| -> (f32, f32) {
        let share = |c: f32| -> f32 {
            let (mut got, mut wanted) = (0.0, 0.0);
            let mut s = -half;
            while s <= half {
                let want = deep * 0.95 * (1.0 - (s / half).powi(2)).max(0.0).sqrt();
                got += want.min(reach_at(c + s) - 0.45).max(0.0);
                wanted += want;
                s += 0.1;
            }
            got / wanted.max(1e-6)
        };
        let (low, high) = (west + half + 0.5, east - half - 0.5);
        let (low, high) = (low.max(-0.75 * half).min(high), high.min(0.75 * half).max(low));
        let best = (0..=((high - low).max(0.0) / 0.1) as usize)
            .map(|k| low + 0.1 * k as f32)
            .max_by(|a, b| (share(*a) - 0.08 * a.abs()).total_cmp(&(share(*b) - 0.08 * b.abs())))
            .unwrap_or(low);
        (best, share(best))
    };
    let mut half = half.min(longest);
    if coastal {
        let (mut moved, share) = fit(half);
        if share < 0.9 {
            half = (half / share.max(0.6)).min(longest);
            (moved, _) = fit(half);
        }
        frame.zero = (frame.zero as f32 + moved / frame.step) as usize;
    }
    let frame = frame;
    // How far inland the county reaches behind each stretch of the shore (every tenth of a map pixel along it); an
    // inland town's, from its axis.
    let rooms: Vec<f32> = (0..=(2.0 * half / 0.1) as usize)
        .map(|k| {
            let s = -half + 0.1 * k as f32;
            let mut t = if coastal { 0.3 } else { across };
            let own = |p: P2| if coastal { own(p) } else { land.holds(ground.county(p), p) };
            while t < 6.0 && own(frame.at(s, t + 0.1)) {
                t += 0.1;
            }
            t
        })
        .collect();
    let room = |s: f32| -> f32 {
        let k = (((s + half) / 0.1).round().max(0.0) as usize).min(rooms.len() - 1);
        rooms[k.saturating_sub(3)..=(k + 3).min(rooms.len() - 1)].iter().copied().fold(f32::MAX, f32::min)
    };
    let stuff = Stuff::of(style);
    let Stuff { brick: _, stone, pale_stone, marble, church, .. } = stuff;
    let plaster_of = move |c: Rgb| stuff.plaster(c);
    let town = Town {
        frame: &frame,
        stone,
        marble,
        tiles: rgb(0.62, 0.36, 0.26),
        church,
        special: site.special,
        dome: inland::had_dome(ground, site),
    };
    let mut standing = Geometry::default();
    let mut soil = Geometry::default();
    let mut fields = Geometry::default();

    // Where the land begins behind each stretch of the shore (the coast field is coarse, and the shore's line is
    // smoothed): the waterfront, from which the town's depth is measured.
    let fronts: Vec<f32> = (0..=(2.0 * half / 0.1) as usize)
        .map(|k| {
            let s = -half + 0.1 * k as f32;
            // Inland, the lower edge curves up to the ends, as the upper edge down, unevenly.
            let mut t = if coastal {
                -0.5
            } else {
                let outline = (1.0 - (s / half).abs().min(1.0).powf(1.8)).sqrt();
                across * (1.0 - outline * (0.78 + 0.3 * smooth(s * 0.9 + 90.0, site.seed ^ 0x77)))
            };
            let from = t;
            while t < from + 1.5 && ground.shore(frame.at(s, t)) <= WATERFRONT + 0.02 {
                t += 0.05;
            }
            t
        })
        .collect();
    let front_at = |s: f32| fronts[(((s + half) / 0.1).round().max(0.0) as usize).min(fronts.len() - 1)];
    // The town's depth behind each stretch of its shore, from its waterfront: uneven, blunt at one end and thin at
    // the other, with a quarter that bulges out; nothing at its ends.
    let lobe = (rng.range(-0.5, 0.5) * half, rng.range(0.1, 0.28) * deep);
    let blunt = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let depth = |s: f32| -> f32 {
        let along = s / half;
        if along.abs() >= 1.0 {
            return 0.0;
        }
        let power = if along * blunt > 0.0 { 3.4 } else { 1.8 };
        let outline = (1.0 - along.abs().powf(power)).sqrt();
        let uneven = 0.7 + 0.34 * smooth(s * 0.9 + 40.0, site.seed) + 0.2 * smooth(s * 2.6 + 7.0, site.seed ^ 0x51);
        let (shore, deep) = if coastal { (front_at(s).max(0.0), deep) } else { (across, across) };
        (shore + (deep * uneven + lobe.1 * (-((s - lobe.0) / 0.5).powi(2)).exp()) * outline)
            .min(room(s) - 0.45)
            .max(0.0)
    };
    // How much in the middle of things a place is: 1 at the harbor's middle, 0 at the town's edge.
    let heart = |s: f32, t: f32| {
        let t = if coastal { t.max(0.0) / deep } else { (t - across).abs() / across };
        (1.0 - (s / half).abs().max(t)).clamp(0.0, 1.0)
    };
    let buildable = |p: P2| ground.buildable(land, p, WATERFRONT);

    // The streets that run from the waterfront to the gates (inland, across the town from gate to gate; the middle
    // one, in a Roman grid, its cardo).
    let mut radials = [
        (-0.56 + 0.1 * (rng.unit() - 0.5)) * half,
        (0.02 + 0.1 * (rng.unit() - 0.5)) * half,
        (0.54 + 0.1 * (rng.unit() - 0.5)) * half,
    ];
    if grid {
        radials[1] = 0.0;
    }
    let radials = radials;
    let street = 0.08;

    // The precincts of the town's great buildings, each where it belongs if it fits there: the citadel on the
    // higher of the two stretches of the town's back between the gates' streets, the palace on the harbor, the
    // cathedral in the middle, the market, the churches and friaries toward the edges.
    let mut precincts: Vec<(Kind, Block)> = Vec::new();
    {
        let mut wants: Vec<(Kind, f32, f32, f32, f32)> = Vec::new();
        let (wide, far) = if great { (1.08, 0.76) } else { (0.8, 0.56) };
        let rise = |s: f32| ground.metres(frame.at(s, depth(s) - far / 2.0));
        let high = if rise(-0.27 * half) > rise(0.28 * half) { -0.27 * half } else { 0.28 * half };
        // As the town is great: a citadel in a city with stone walls; a palace from 20,000 people, a cathedral from
        // 30,000 (a bishop's city), a domed church from 36,000; every town its market and a friary.
        if site.special == NAPLES {
            // Naples' castle, the Aragonese Castel Nuovo, stands on its harbor.
            let s = -0.55 * half;
            wants.push((Kind::Citadel, s, front_at(s).max(0.0) + 0.05, wide, far));
        } else if inland::had_citadel(ground, site) {
            // (Only where one stood in 1490: `towns-1490.json`'s `citadel`, Genoa's Castelletto among them.)
            wants.push((Kind::Citadel, high, depth(high) - far + 0.02, wide, far));
        }
        // Inland, as the Po plain's towns had them: the market on the old forum by the crossing of the main streets,
        // the commune's hall (the broletto, over its loggia) across the main street from it, the cathedral beside
        // them, the lord's castle on the walls, churches and friaries toward the edges.
        let c = across;
        if !coastal {
            wants.push((Kind::Market, 0.36, c + 0.05, 0.56, 0.42));
            if size > 4.5 {
                wants.push((Kind::Palace, 0.36, c - 0.49, 0.56, 0.44));
            }
            if size > 5.5 {
                wants.push((Kind::Cathedral, -0.5, c + 0.05, 0.86, 0.56));
            }
            if size > 6.0 {
                wants.push((Kind::Basilica, -0.5 * half, c - 0.5, 0.44, 0.4));
            }
            wants.push((Kind::Friary, -0.72 * half, 1.35 * c, 0.52, 0.42));
            if size > 5.0 {
                wants.push((Kind::Friary, 0.72 * half, 0.4 * c, 0.52, 0.42));
            }
            if size > 9.0 {
                wants.push((Kind::Basilica, 0.45 * half, 1.6 * c, 0.44, 0.4));
                wants.push((Kind::Friary, -0.25 * half, 0.25 * c, 0.52, 0.42));
            }
        }
        if coastal && size > 4.5 {
            wants.push((Kind::Palace, -0.14 * half, 0.2, 0.62, 0.44));
        }
        if coastal && size > 5.5 {
            wants.push((Kind::Cathedral, 0.18 * half, 0.36 * deep, 0.86, 0.56));
        }
        if coastal {
            wants.push((Kind::Market, 0.44 * half, 0.2 * deep + 0.2, 0.5, 0.4));
        }
        if coastal && size > 6.0 {
            wants.push((Kind::Basilica, -0.42 * half, 0.36 * deep, 0.44, 0.4));
        }
        if coastal {
            wants.push((Kind::Friary, -0.7 * half, 0.22 * deep, 0.52, 0.42));
        }
        if coastal && size > 5.0 {
            wants.push((Kind::Friary, 0.72 * half, 0.36 * deep, 0.52, 0.42));
        }
        if coastal && size > 9.0 {
            wants.push((Kind::Basilica, 0.3 * half, 0.7 * deep, 0.44, 0.4));
            wants.push((Kind::Friary, -0.2 * half, 0.66 * deep, 0.52, 0.42));
        }
        for (kind, middle_s, front, width, across) in wants {
            let front = if kind == Kind::Citadel || !coastal { front } else { front + front_at(middle_s).max(0.0) };
            'fit: for dt in [0.0, 0.15, -0.15, 0.3] {
                for ds in [0.0, 0.15, -0.15, 0.3, -0.3, 0.6, -0.6] {
                    let (s0, t0) = (middle_s + ds - width / 2.0, front + dt);
                    let b = Block { s0, s1: s0 + width, t0, t1: t0 + across };
                    let inside = kind == Kind::Citadel
                        || (b.t1 < depth(b.s0) + 0.02
                            && b.t1 < depth(b.s1) + 0.02
                            && b.t0 > front_at(b.s0).max(front_at(b.s1)) - 0.05);
                    let clear = precincts
                        .iter()
                        .all(|(_, o)| b.s1 + 0.1 < o.s0 || b.s0 - 0.1 > o.s1 || b.t1 + 0.1 < o.t0 || b.t0 - 0.1 > o.t1)
                        && radials.iter().all(|r| *r < b.s0 - 0.08 || *r > b.s1 + 0.08);
                    let on_land = town.quad(b.s0, b.s1, b.t0, b.t1).iter().all(|p| buildable(*p))
                        && buildable(frame.at(b.center()[0], b.center()[1]));
                    if inside && clear && on_land && b.t0 > 0.1 {
                        precincts.push((kind, b));
                        break 'fit;
                    }
                }
            }
        }
    }
    let citadel = precincts.iter().find(|(kind, _)| *kind == Kind::Citadel).map(|(_, b)| *b);

    // The blocks, row by row from the water; each row makes way for the streets to the gates and for the precincts
    // it meets, and the last rows are as shallow as the town's outline leaves them. A block begins no nearer the
    // water than the waterfront, so the first row on the land is whole, however the shore runs.
    let mut blocks: Vec<Block> = Vec::new();
    // The Roman grid: square blocks between straight streets about the crossing of the two main ones (Verona's
    // some 67 metres a side), as many as the old town held.
    let core = (0.45 * half, 0.62 * across);
    if grid {
        let cell = 0.3;
        let mut cells = Vec::new();
        let mut a = 0.035;
        while a + cell < core.0 {
            let mut b = 0.035;
            while b + cell < core.1 {
                for (hs, ht) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                    let (s0, s1) = if hs > 0.0 { (a, a + cell) } else { (-a - cell, -a) };
                    let (t0, t1) =
                        if ht > 0.0 { (across + b, across + b + cell) } else { (across - b - cell, across - b) };
                    cells.push(Block { s0, s1, t0, t1 });
                }
                b += cell + 0.07;
            }
            a += cell + 0.07;
        }
        for cell in cells {
            let clear = precincts.iter().all(|(_, o)| {
                cell.s1 + 0.05 < o.s0 || cell.s0 - 0.05 > o.s1 || cell.t1 + 0.05 < o.t0 || cell.t0 - 0.05 > o.t1
            }) && radials.iter().all(|r| *r < cell.s0 - street / 2.0 || *r > cell.s1 + street / 2.0);
            if clear && heart(cell.center()[0], cell.center()[1]) > built_up {
                blocks.push(cell);
            }
        }
    }
    let rows_end = if coastal { deep * 1.6 } else { 2.0 * across + 0.6 };
    let high_rows = rows_end;
    let mut t = -0.5;
    let mut row = 0;
    while t < rows_end {
        let mut row_depth = rng.range(0.3, 0.44);
        // Inland, the main street runs along the town's axis: no row crosses it.
        if !coastal && t < across + 0.04 && t + row_depth > across - 0.04 {
            if across - 0.04 - t >= 0.18 {
                row_depth = across - 0.04 - t;
            } else {
                t = across + 0.04;
                continue;
            }
        }
        let mut gaps: Vec<(f32, f32)> = radials.iter().map(|r| (r - street / 2.0, r + street / 2.0)).collect();
        if grid && t < across + core.1 && t + row_depth > across - core.1 {
            gaps.push((-core.0 - 0.035, core.0 + 0.035));
        }
        for (_, p) in &precincts {
            if p.t0 - 0.05 < t + row_depth && p.t1 + 0.05 > t {
                gaps.push((p.s0 - 0.06, p.s1 + 0.06));
            }
        }
        let mut s = -half + rng.range(0.0, 0.3);
        while s < half {
            let width = rng.range(0.42, 0.85);
            let mut pieces = vec![(s, s + width)];
            for (from, to) in &gaps {
                pieces = pieces
                    .into_iter()
                    .flat_map(|(a, b)| if b <= *from || a >= *to { vec![(a, b)] } else { vec![(a, *from), (*to, b)] })
                    .collect();
            }
            for (a, b) in pieces {
                if b - a < 0.14 {
                    continue;
                }
                let room = depth(a).min(depth(b)).min(depth((a + b) / 2.0)) + 0.1;
                let top = (t + row_depth).min(room);
                let front = t.max(front_at(a)).max(front_at(b)).max(front_at((a + b) / 2.0));
                if top - front > 0.15 && heart((a + b) / 2.0, (front + top) / 2.0) > built_up {
                    blocks.push(Block { s0: a, s1: b, t0: front, t1: top });
                }
            }
            s += width + rng.range(0.03, 0.05);
        }
        t += row_depth + if row % 2 == 1 { 0.07 } else { 0.045 };
        row += 1;
    }
    // What the rows left open in the heart of the town is built up too, on the same grid of streets, its
    // gardens kept to its edges by the walls.
    {
        let step = 0.37;
        let clear = |b: &Block, blocks: &[Block]| {
            let apart =
                |o: &Block| b.s1 + 0.06 < o.s0 || b.s0 - 0.06 > o.s1 || b.t1 + 0.06 < o.t0 || b.t0 - 0.06 > o.t1;
            blocks.iter().all(apart)
                && precincts.iter().all(|(_, o)| apart(o))
                && radials.iter().all(|r| *r < b.s0 - street / 2.0 - 0.02 || *r > b.s1 + street / 2.0 + 0.02)
                && (coastal || b.t1 < across - 0.04 || b.t0 > across + 0.04)
        };
        let mut s0 = 0.035 - (half / step).ceil() * step;
        while s0 < half {
            let mut t0 = if coastal { 0.0 } else { across + 0.035 - (across / step).ceil() * step };
            while t0 < high_rows {
                let b = Block { s0, s1: s0 + 0.3, t0, t1: t0 + 0.3 };
                let inside = [b.s0, b.s1].iter().all(|s| b.t0 > front_at(*s) && b.t1 < depth(*s) + 0.05);
                if inside
                    && heart(b.center()[0], b.center()[1]) > 0.15f32.max(built_up)
                    && buildable(frame.at(b.center()[0], b.center()[1]))
                    && clear(&b, &blocks)
                {
                    blocks.push(b);
                }
                t0 += step;
            }
            s0 += step;
        }
    }
    if blocks.is_empty() {
        return None;
    }
    // On the open sea or a lake: a lake's town has its boats, but no great ships, moles or arsenal.
    let sea = coastal && open_sea(ground, frame.at(0.0, -0.3));
    // The arsenal's stretch of waterfront, toward one end: only a great port has one (none lies anywhere near).
    let has_arsenal = sea && size > 7.0;
    let arsenal = if has_arsenal { (0.6 * half, 0.6 * half + 0.75) } else { (half + 9.0, half + 9.75) };
    blocks.retain(|b| !(b.t0 < 0.25 && b.s1 > arsenal.0 - 0.05 && b.s0 < arsenal.1 + 0.05));

    // The walls' line: behind the town's back, and out around the citadel.
    let reach = half + 0.2;
    let wall_line = |s: f32| -> f32 {
        let own = depth(s.clamp(-half + 0.05, half - 0.05)).max(0.4) + 0.26;
        match citadel {
            Some(c) if s > c.s0 - 0.2 && s < c.s1 + 0.2 => own.max(c.t1 + 0.22),
            _ => own,
        }
    };
    // Inland, the line of its walls below the town.
    let bottom_line = |s: f32| -> f32 { front_at(s.clamp(-half + 0.05, half - 0.05)).min(across - 0.4) - 0.26 };
    // Its turns: from the water up one end, along the back from tower to tower (a pair of them at each gate), and
    // down the other end to the water.
    let mut nodes: Vec<Node> = Vec::new();
    {
        let mut stops: Vec<(f32, bool)> = vec![(-reach, false)];
        let mut s = -reach;
        while s < reach - 0.5 {
            let next = s + rng.range(0.45, 0.75);
            if let Some(r) = radials.iter().copied().find(|r| *r > s + 0.4 && *r < next + 0.4) {
                stops.push((r - 0.17, true));
                stops.push((r + 0.17, false));
                s = r + 0.17;
            } else {
                stops.push((next, false));
                s = next;
            }
        }
        stops.push((reach, false));
        if let Some(c) = citadel {
            for at in [c.s0 - 0.19, c.s1 + 0.19] {
                if stops.iter().all(|(s, _)| (s - at).abs() > 0.3) {
                    stops.push((at, false));
                }
            }
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        // An end: from where its line meets the water (a little out in it) up to the corner.
        let end = |hand: f32| -> Vec<P2> {
            let top = wall_line(hand * reach);
            let line = |t: f32| frame.at(hand * (reach + 0.16 * (1.0 - t / top).clamp(0.0, 1.6)), t);
            let mut foot = top.min(0.6);
            while foot > -2.0 && ground.shore(line(foot)) > -0.08 {
                foot -= 0.03;
            }
            let count = ((top - foot) / 0.55).ceil().max(1.0) as usize;
            (0..count).map(|k| line(foot + (top - foot) * k as f32 / count as f32)).collect()
        };
        let last = stops.len() - 1;
        let along = |line: &dyn Fn(f32) -> f32, out: f32, rng: &mut Rng| -> Vec<Node> {
            stops
                .iter()
                .enumerate()
                .map(|(k, (s, gate))| {
                    let paired = *gate || (k > 0 && stops[k - 1].1);
                    let kink = if paired || k == 0 || k == last { 0.0 } else { out * rng.range(0.0, 0.1) };
                    let t = if paired { line(if *gate { s + 0.17 } else { s - 0.17 }) } else { line(*s) };
                    Node { at: frame.at(*s, t + kink), gate: *gate, corner: k == 0 || k == last }
                })
                .collect()
        };
        if coastal {
            nodes.extend(end(-1.0).into_iter().map(|at| Node { at, gate: false, corner: false }));
            nodes.extend(along(&wall_line, 1.0, &mut rng));
            nodes.extend(end(1.0).into_iter().rev().map(|at| Node { at, gate: false, corner: false }));
        } else {
            // Inland, all around: up the one end, along the upper side, down the other end and back along the lower
            // side, a gate wherever a street leaves (at each end the main street's).
            let side = |hand: f32| -> Vec<Node> {
                let (low, top) = (bottom_line(hand * reach), wall_line(hand * reach));
                let at = |t: f32| {
                    let k = ((t - (low + top) / 2.0) / ((top - low) / 2.0).max(0.1)).clamp(-1.0, 1.0);
                    frame.at(hand * (reach + 0.18 * (1.0 - k * k)), t)
                };
                let (below, above) = (across - 0.17, across + 0.17);
                let mut out = Vec::new();
                let steps = ((below - low) / 0.5).ceil().max(1.0) as usize;
                for k in 1..steps {
                    out.push(Node {
                        at: at(low + (below - low) * k as f32 / steps as f32),
                        gate: false,
                        corner: false,
                    });
                }
                out.push(Node { at: at(below), gate: true, corner: false });
                out.push(Node { at: at(above), gate: false, corner: false });
                let steps = ((top - above) / 0.5).ceil().max(1.0) as usize;
                for k in 1..steps {
                    out.push(Node {
                        at: at(above + (top - above) * k as f32 / steps as f32),
                        gate: false,
                        corner: false,
                    });
                }
                out
            };
            // Going the other way round, each gate's flag goes on the node before it.
            let backward = |nodes: Vec<Node>| -> Vec<Node> {
                let n = nodes.len();
                (0..n)
                    .map(|j| Node {
                        at: nodes[n - 1 - j].at,
                        gate: j + 1 < n && nodes[n - 2 - j].gate,
                        corner: nodes[n - 1 - j].corner,
                    })
                    .collect()
            };
            nodes.extend(side(-1.0));
            nodes.extend(along(&wall_line, 1.0, &mut rng));
            nodes.extend(backward(side(1.0)));
            nodes.extend(backward(along(&bottom_line, -1.0, &mut rng)));
            let first = &nodes[0];
            nodes.push(Node { at: first.at, gate: false, corner: false });
        }
    }
    // The sea towers, at the walls' two ends.
    let last = nodes.len() - 1;
    if coastal {
        (nodes[0].corner, nodes[last].corner) = (true, true);
    }
    let outline: Vec<P2> = nodes.iter().map(|n| n.at).collect();
    // How far outside the walls a point is (inside them, below zero).
    let outside = |p: P2| -> f32 {
        let d = away(&outline, p);
        if within(&outline, p) { -d } else { d }
    };

    // The gates, and the way out of each.
    let center = frame.at(0.0, if coastal { 0.3 } else { across });
    // Across the town and `margin` beyond (by the water, from `near` the shore inland), for laying things out
    // around it.
    let around = |near: f32, margin: f32| -> (f32, f32) {
        if coastal { (near, deep + margin) } else { (-margin, 2.0 * across + margin) }
    };
    let high_t = if coastal { deep } else { 2.0 * across };
    let gates: Vec<(P2, P2)> = (0..nodes.len() - 1)
        .filter(|i| nodes[*i].gate)
        .map(|i| {
            let (p, q) = (nodes[i].at, nodes[i + 1].at);
            let mid = lerp(p, q, 0.5);
            let out = turn(unit(sub(q, p)));
            (mid, if dot(out, sub(mid, center)) > 0.0 { out } else { mul(out, -1.0) })
        })
        .collect();

    // The road around the walls, outside them past their towers and their ditch: from the shore at one end to the
    // shore at the other, by every gate.
    let ring = {
        let walls = Line::new(outline.clone());
        let (mid, way) = walls.at(walls.length() / 2.0);
        let hand = if dot(turn(way), sub(mid, center)) > 0.0 { 1.0 } else { -1.0 };
        let push = |mut q: P2| {
            for _ in 0..40 {
                let d = outside(q);
                if d >= RING - 0.01 {
                    break;
                }
                let e = 0.01;
                let g = unit([
                    outside(add(q, [e, 0.0])) - outside(sub(q, [e, 0.0])),
                    outside(add(q, [0.0, e])) - outside(sub(q, [0.0, e])),
                ]);
                q = add(q, mul(g, (RING - d).max(0.01)));
            }
            q
        };
        let mut points = Vec::new();
        let mut a = 0.0;
        while a <= walls.length() {
            let way = unit(sub(walls.at(a + 0.3).0, walls.at(a - 0.3).0));
            points.push(push(add(walls.at(a).0, mul(turn(way), hand * RING))));
            a += 0.05;
        }
        let smoothed: Vec<P2> = (0..points.len())
            .map(|k| push(middle(&points[k.saturating_sub(3)..=(k + 3).min(points.len() - 1)])))
            .collect();
        let mut on_land: Vec<P2> = smoothed.into_iter().skip_while(|p| ground.shore(*p) < 0.12).collect();
        on_land.reverse();
        let mut on_land: Vec<P2> = on_land.into_iter().skip_while(|p| ground.shore(*p) < 0.12).collect();
        on_land.reverse();
        Line::new(on_land)
    };
    if ring.points.len() < 4 {
        return None;
    }
    // Where each gate's street comes out onto it, along it.
    let junctions: Vec<f32> = gates.iter().map(|(at, out)| ring.along(add(*at, mul(*out, RING)))).collect();

    // The roads. The network's (`crate::roads`) come to the town from the towns around, each to its circle; from where
    // each leaves the circle the town's own way runs in to the gate or the end of the ring that faces it, finding its
    // way as a road does (`going`) and taking to another where they go the same way. Its streets follow it and the
    // network's road on out (`mains`); beyond the circle the network draws the road.
    let walls_reach = outline.iter().map(|p| length(sub(*p, center))).fold(0.0, f32::max) + RING + 0.4;
    let tread = |p: P2| ((p[0] / 0.1).round() as i32, (p[1] / 0.1).round() as i32);
    let mut trodden: HashSet<(i32, i32)> = HashSet::new();
    let cost = |p: P2, q: P2, trodden: &HashSet<(i32, i32)>| -> Option<f32> {
        let m = lerp(p, q, 0.5);
        let by_walls = length(sub(m, center)) < walls_reach;
        if by_walls && outside(q) < RING - 0.08 {
            return None;
        }
        let by_ring = if by_walls && outside(m) < RING + 0.12 { 2.5 } else { 0.0 };
        let worn = trodden.contains(&tread(p)) && trodden.contains(&tread(q));
        // On the ground as it is shaded, its valleys and ridges (the relief is smoothed over some seven kilometres).
        going(ground, p, q, worn, site.seed, (&|p| ground.metres(p), EASY_GRADE)).map(|c| c + by_ring)
    };
    let tread_all = |path: &[P2], trodden: &mut HashSet<(i32, i32)>| {
        for p in &path[1..path.len().saturating_sub(1)] {
            trodden.insert(tread(*p));
        }
    };
    let home = site.at;
    let gap = |a: P2, b: P2| dot(sub(a, b), sub(a, b));
    let circle = crate::roads::reach(site.pop as f32);
    let mut starts: Vec<(f32, P2)> = junctions.iter().map(|j| (*j, ring.at(*j).0)).collect();
    starts.push((0.0, ring.points[0]));
    starts.push((ring.length(), ring.points[ring.points.len() - 1]));
    // Each: its way, where it leaves the ring (along it), and how far along it the town draws it itself; and the town
    // each leads to.
    let mut mains: Vec<(Line, f32, f32)> = Vec::new();
    let mut firsts: Vec<Option<Neighbor>> = Vec::new();
    // Each main road's rank and where it leaves the circle: roads that leave together and part beyond it are one
    // road out of the town.
    let mut main_ranks: Vec<u8> = Vec::new();
    let mut leaving: Vec<P2> = Vec::new();
    for link in &site.links {
        let line: Vec<P2> = link.points.iter().map(|p| ground.local(*p)).collect();
        let Some(k) = line.iter().position(|p| length(sub(*p, home)) > circle) else {
            continue;
        };
        let leaves = line[k];
        if let Some(i) = leaving.iter().position(|l| length(sub(*l, leaves)) < 0.45) {
            main_ranks[i] = main_ranks[i].min(link.rank);
            continue;
        }
        let facing = |q: P2| dot(unit(sub(q, center)), unit(sub(leaves, center)));
        let Some((from_a, from)) = starts.iter().copied().max_by(|a, b| facing(a.1).total_cmp(&facing(b.1))) else {
            continue;
        };
        let path = route(from, leaves, 0.1, |p, q| cost(p, q, &trodden));
        if path.len() < 2 || length(sub(path[path.len() - 1], leaves)) > 0.3 {
            continue;
        }
        tread_all(&path, &mut trodden);
        // Out from its walls it wanders a little as a road does, but by a river (its bridge) and where it meets the
        // network's road.
        let swing = |p: P2| {
            let by_river = (0..8).any(|k| {
                let a = TAU * k as f32 / 8.0;
                ground.river(add(p, mul([a.cos(), a.sin()], 0.15)))
            });
            if by_river { 0.0 } else { 0.06 * smoothstep(RING + 0.2, RING + 0.9, outside(p)) }
        };
        let mut way = wandering(&natural(&path, 0.045), (1.6, 0.5), site.seed, swing);
        let own = Line::new(way.clone()).length();
        // On out along the network's road, as far as the town's streets and villas reach.
        let mut gone = 0.0;
        for pair in line[k..].windows(2) {
            gone += length(sub(pair[1], pair[0]));
            if gone > 7.0 {
                break;
            }
            way.push(pair[1]);
        }
        firsts.push(link.other.clone());
        mains.push((Line::new(way), from_a, own));
        main_ranks.push(link.rank);
        leaving.push(leaves);
    }
    // The network's roads drawn near the town, which its lanes may join and its fields keep off.
    let passing: Vec<(Vec<P2>, u8)> =
        site.roads.iter().map(|r| (r.points.iter().map(|p| ground.local(*p)).collect(), r.rank)).collect();
    // The neighbors' counties the town may grow into: those of the towns its main roads lead to (which grow toward
    // this one along them too), near the main roads.
    let mut grown = Land::own(site, ground);
    let r = (ALONG / Share::CELL).ceil() as i32;
    for (road, _, _) in &mains {
        let mut a = 0.0;
        while a <= road.length() {
            let (i, j) = Share::cell(road.at(a).0);
            for di in -r..=r {
                for dj in -r..=r {
                    if ((di * di + dj * dj) as f32).sqrt() * Share::CELL <= ALONG {
                        grown.near.insert((i + di, j + dj));
                    }
                }
            }
            a += Share::CELL;
        }
    }
    for other in firsts.iter().flatten() {
        if other.county != site.county && grown.shares.iter().all(|s| s.county != other.county) {
            grown.shares.push(Share { county: other.county, seat: ground.local(other.at), pull: pull(other.pop) });
        }
    }
    let land = &grown;

    // The villages, well away from the walls (the suburbs lie between) and off the main roads' streets, each on
    // level ground of its own.
    let mut villages: Vec<P2> = Vec::new();
    for _ in 0..300 {
        if villages.len() >= 3 + (size / 5.0) as usize {
            break;
        }
        let p = frame.at(rng.range(-(half + 3.0), half + 3.0), {
            let (a, b) = around(0.4, 3.6);
            rng.range(a, b)
        });
        let level = [[0.0, 0.0], [0.4, 0.0], [-0.4, 0.0], [0.0, 0.4], [0.0, -0.4]]
            .iter()
            .all(|o| ground.buildable(land, add(p, *o), 0.25) && ground.grade(add(p, *o)) < 700.0);
        // Close by, just past where the suburbs thin out (the user, 20 November: "the villages are too far from the
        // city, make them closer").
        let off = outside(p) - 0.5 - 0.6 * growth;
        let aside = mains.iter().all(|(m, _, _)| away(&m.points, p) > 0.7);
        if (0.35..1.4).contains(&off) && level && aside && villages.iter().all(|v| length(sub(*v, p)) > 1.3) {
            villages.push(p);
        }
    }
    // The roads: a short way from each gate out onto the ring's line; the main roads; from each gate no main road
    // leaves, a road to the nearest village; and a lane from each village no road has reached to the nearest road.
    // Each with its rank, and whether the town draws it.
    let mut roads: Vec<(Vec<P2>, u8, bool)> = Vec::new();
    for ((at, out), j) in gates.iter().zip(&junctions) {
        let rank = mains
            .iter()
            .zip(&main_ranks)
            .filter(|((_, a, _), _)| (a - j).abs() < 0.3)
            .map(|(_, r)| *r)
            .min()
            .unwrap_or(VICINALE);
        roads.push((vec![sub(*at, mul(*out, 0.06)), ring.at(*j).0], rank, true));
    }
    // The main roads as far as the town draws them; on beyond, and the network's roads near, only for room (drawn
    // by the network).
    for ((road, _, own), rank) in mains.iter().zip(&main_ranks) {
        let (mut drawn, mut beyond) = (Vec::new(), Vec::new());
        let mut gone = 0.0;
        for (k, p) in road.points.iter().enumerate() {
            if k > 0 {
                gone += length(sub(*p, road.points[k - 1]));
            }
            if gone <= *own + 1e-4 {
                drawn.push(*p);
            }
            if gone >= *own - 1e-4 {
                beyond.push(*p);
            }
        }
        roads.push((drawn, *rank, true));
        roads.push((beyond, *rank, false));
    }
    for (road, rank) in &passing {
        roads.push((road.clone(), *rank, false));
    }
    let mut heading: Vec<P2> = villages.iter().map(|v| unit(sub(*v, center))).collect();
    // Where each village's lane meets its road.
    let mut meets: Vec<P2> = villages.clone();
    let mut lesser: Vec<Line> = Vec::new();
    {
        let mut reached: Vec<usize> = Vec::new();
        for j in &junctions {
            if mains.iter().any(|(_, a, _)| (a - j).abs() < 0.3) {
                continue;
            }
            let from = ring.at(*j).0;
            let lane = |k: usize| sub(villages[k], mul(heading[k], 0.42));
            let goal = (0..villages.len())
                .filter(|k| !reached.contains(k))
                .min_by(|a, b| length(sub(lane(*a), from)).total_cmp(&length(sub(lane(*b), from))));
            let Some(k) = goal else { continue };
            let path = route(from, lane(k), 0.1, |p, q| cost(p, q, &trodden));
            if path.len() >= 4 && length(sub(path[path.len() - 1], lane(k))) < 0.2 {
                tread_all(&path, &mut trodden);
                let path = natural(&path, 0.045);
                reached.push(k);
                meets[k] = from;
                roads.push((path.clone(), VICINALE, true));
                lesser.push(Line::new(path));
            }
        }
        for k in 0..villages.len() {
            if reached.contains(&k) {
                continue;
            }
            let nearest = roads
                .iter()
                .flat_map(|(road, _, _)| road.iter().copied())
                .min_by(|a, b| length(sub(*a, villages[k])).total_cmp(&length(sub(*b, villages[k]))));
            let Some(nearest) = nearest else { continue };
            heading[k] = unit(sub(villages[k], nearest));
            let from = sub(villages[k], mul(heading[k], 0.42));
            let path = route(from, nearest, 0.1, |p, q| cost(p, q, &trodden));
            if path.len() >= 2 {
                tread_all(&path, &mut trodden);
                meets[k] = nearest;
                roads.push((natural(&path, 0.045), VICINALE, true));
            }
        }
    }
    // The ways it knows (`Ways`): the network's drawn about it, then its own roads, square over the rivers to their
    // bridges; its villages on their streets; lanes between the villages and to the roads about them (where the ways
    // already there go round). What comes after joins the nearest, and its fields keep off them all.
    let mut ways = Ways::new();
    for (road, rank, drawn) in &mut roads {
        *road = squared(ground, road);
        if *drawn {
            ways.lay_as_is(road.clone(), *rank);
        } else {
            ways.known(road.clone(), *rank);
        }
    }
    let mut streams: Vec<Vec<(P2, f32)>> = Vec::new();
    let mut village_claims: Vec<Vec<P2>> = Vec::new();
    for (v, way) in villages.iter().zip(&heading) {
        village_claims.extend(village(
            &mut standing,
            &mut soil,
            &mut ways,
            ground,
            land,
            *v,
            *way,
            (style, 1.0),
            &mut rng,
        ));
    }
    {
        let at_villages: Vec<(P2, P2, P2)> =
            villages.iter().zip(&heading).zip(&meets).map(|((v, w), m)| (*v, *w, *m)).collect();
        let mut lane = |from: P2, to: P2| -> Option<Vec<P2>> {
            let path = route_by(from, to, 0.1, (1.0, 1.2), |p, q| cost(p, q, &trodden));
            if path.len() < 2 || length(sub(path[path.len() - 1], to)) > 0.15 {
                return None;
            }
            tread_all(&path, &mut trodden);
            Some(wandering(&natural(&path, 0.045), (1.2, 0.3), site.seed ^ 0x1a2e, |_| 0.035))
        };
        cross_lanes(&mut ways, ground, &at_villages, &mut lane);
    }
    // The villas out in the country, as the Genoese built theirs along the coast both ways and up the valleys by
    // the roads out: each in its walled garden off a main road, its gate toward the road with a drive
    // down to it; the first the greatest. Chosen before the fields, which keep off them.
    struct Estate {
        at: P2,
        way: P2,
        back: P2,
        big: f32,
        avenue: [P2; 2],
        foot: [P2; 4],
    }
    let mut estates: Vec<Estate> = Vec::new();
    for _ in 0..600 {
        if estates.len() > (2.0 * growth + size / 3.0) as usize || mains.is_empty() {
            break;
        }
        let (road, _, _) = &mains[((rng.unit() * mains.len() as f32) as usize).min(mains.len() - 1)];
        let (on, u) = road.at(rng.range(1.2, 5.0));
        let p = add(on, mul(turn(u), rng.pick(&[-1.0, 1.0]) * rng.range(0.35, 1.0)));
        if !(SUBURBS - 0.3..SUBURBS + 1.8).contains(&outside(p)) {
            continue;
        }
        let Some(nearest) =
            roads.iter().flat_map(|(r, _, _)| r.iter().copied()).min_by(|a, b| gap(*a, p).total_cmp(&gap(*b, p)))
        else {
            continue;
        };
        let back = unit(sub(p, nearest));
        let big = if estates.len() < 2 { 1.45 } else { 1.0 };
        let (way, at) = (turn(back), sub(p, mul(back, 0.17 * big)));
        let foot = framed(at, way, back, (-0.21 * big, 0.21 * big), (-0.01, 0.35 * big));
        let avenue = [at, add(nearest, mul(back, 0.045))];
        let open = foot
            .iter()
            .chain([&p])
            .all(|q| ground.buildable(land, *q, 0.1) && roads.iter().all(|(r, _, _)| away(r, *q) > 0.08))
            && villages.iter().all(|v| length(sub(*v, p)) > 0.95)
            && estates.iter().all(|e| length(sub(e.at, at)) > 0.75)
            && length(sub(avenue[0], avenue[1])) < 1.0
            && (0..=10).all(|k| ground.buildable(land, lerp(avenue[0], avenue[1], k as f32 / 10.0), 0.08));
        if open {
            estates.push(Estate { at, way, back, big, avenue, foot });
        }
    }

    // How much the land is farmed: all of it beyond the suburbs and around the villages, less and less away from
    // them, unevenly.
    let farmed = |p: P2| -> f32 {
        let mut most = 1.0 - (outside(p) - 0.4 - 1.2 * growth).max(0.0) / belt;
        for v in &villages {
            most = most.max(0.78 - length(sub(p, *v)) / 1.1);
        }
        most + 0.5 * (smooth2(p[0] * 0.9, p[1] * 0.9, site.seed ^ 0x3a) - 0.5)
    };

    // The town's own ground, under everything from the water to a little beyond its walls: trodden earth among the
    // houses, green toward the walls and outside them, thinning into the country.
    {
        let earth = rgb(0.6, 0.51, 0.37);
        let cell = 0.2;
        let edge = reach + SUBURBS + 0.5;
        let mut s = -edge;
        while s < edge {
            let (a, b) = (s, (s + cell).min(edge));
            let levels = |s: f32| -> Vec<(f32, f32, f32)> {
                let w = wall_line(s.clamp(-reach, reach));
                let d = depth(s);
                let ends = 1.0 - smoothstep(reach + SUBURBS - 0.3, edge, s.abs());
                let green = |t: f32| if t < d { 0.2 } else { 0.75 };
                if coastal {
                    vec![
                        (-0.7, ends, 0.1),
                        (0.3 * w, ends, green(0.3 * w)),
                        (0.6 * w, ends, green(0.6 * w)),
                        (0.85 * w, ends, green(0.85 * w)),
                        (w + 0.08, ends, 0.72),
                        (w + 0.45, ends * 0.7, 0.8),
                        (w + 0.9, 0.0, 0.85),
                    ]
                } else {
                    let low = bottom_line(s.clamp(-reach, reach));
                    let within = |f: f32| low + (w - low) * f;
                    vec![
                        (low - SUBURBS - 0.4, 0.0, 0.85),
                        (low - SUBURBS + 0.2, ends * 0.9, 0.8),
                        (low - 0.08, ends, 0.72),
                        (within(0.15), ends, 0.55),
                        (within(0.5), ends, 0.2),
                        (within(0.85), ends, 0.55),
                        (w + 0.08, ends, 0.72),
                        (w + SUBURBS - 0.2, ends * 0.9, 0.8),
                        (w + SUBURBS + 0.4, 0.0, 0.85),
                    ]
                }
            };
            let (la, lb) = (levels(a), levels(b));
            for k in 0..la.len() - 1 {
                let corners =
                    [frame.at(a, la[k].0), frame.at(b, lb[k].0), frame.at(b, lb[k + 1].0), frame.at(a, la[k + 1].0)];
                let marks =
                    [[la[k].1, la[k].2], [lb[k].1, lb[k].2], [lb[k + 1].1, lb[k + 1].2], [la[k + 1].1, la[k + 1].2]];
                soil.lay(&corners, &marks, earth, EARTH);
            }
            s += cell;
        }
    }
    // A great inland city's moat, filled from its canals, all around its walls (Milan's circle of the Naviglio).
    if great && !coastal {
        let walls = Line::new(outline.clone());
        let middle_of = frame.at(0.0, across);
        let mut a = 0.0;
        while a < walls.length() {
            let (p, way) = walls.at(a);
            let (q, _) = walls.at((a + 0.1).min(walls.length()));
            let n = if dot(turn(way), sub(p, middle_of)) > 0.0 { turn(way) } else { mul(turn(way), -1.0) };
            let band = [add(p, mul(n, 0.11)), add(q, mul(n, 0.11)), add(q, mul(n, 0.19)), add(p, mul(n, 0.19))];
            if band.iter().all(|c| ground.shore(*c) > 0.05) {
                soil.lay(&band, &[[1.0, 0.0]], rgb_of(STILL_WATER), CANAL);
            }
            a += 0.1;
        }
    }
    // Its streets: cobbles around every block, along the waterfront, and up each street to its gate.
    {
        let cobble = rgb(0.67, 0.58, 0.44);
        // Along the waterfront; inland, the main street from end to end.
        let (from, to) = if coastal { (-0.86 * half, 0.86 * half) } else { (-reach - 0.1, reach + 0.1) };
        let (near, far) = if coastal { (-0.7, 0.2) } else { (across - 0.05, across + 0.05) };
        let mut s = from;
        while s < to {
            soil.lay(&town.quad(s, s + 0.2, near, far), &[[1.0, 0.0]], cobble, COBBLE);
            s += 0.2;
        }
        for block in &blocks {
            let Block { s0, s1, t0, t1 } = *block;
            if buildable(frame.at(block.center()[0], block.center()[1])) {
                let tone = shade(cobble, 0.94 + 0.12 * hash((s0 * 50.0) as i32, (t0 * 50.0) as i32, site.seed));
                soil.lay(&town.quad(s0 - 0.05, s1 + 0.05, t0 - 0.05, t1 + 0.05), &[[1.0, 0.0]], tone, COBBLE);
            }
        }
        for r in radials {
            let top = wall_line(r);
            let mut t = if coastal { 0.0 } else { bottom_line(r) };
            while t < top {
                soil.lay(&town.quad(r - 0.05, r + 0.05, t, (t + 0.2).min(top)), &[[1.0, 0.0]], cobble, COBBLE);
                t += 0.2;
            }
        }
    }

    // A house in the town's own coordinates: its front from (s0, front) to (s1, front), its back at `back`. The
    // row that fronts the harbor stands over an arcade.
    let house = |standing: &mut Geometry, rng: &mut Rng, (s0, s1): (f32, f32), (front, back): (f32, f32)| {
        let outline = [frame.at(s0, front), frame.at(s1, front), frame.at(s1, back), frame.at(s0, back)];
        if !outline.iter().all(|p| buildable(*p)) {
            return;
        }
        let c = heart((s0 + s1) / 2.0, (front + back) / 2.0);
        let storeys = (1.6 + 4.2 * c * rng.range(0.35, 1.0) + rng.range(0.0, 1.2)).round();
        let plaster = plaster_of(shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.05)));
        let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.78, 1.1));
        // A noble's tower among the houses of the old town.
        let towers = match style {
            LOMBARD => 0.09,
            TUSCAN => 0.08,
            _ => 0.045,
        };
        if c > 0.45 && rng.chance(towers) {
            let side = length(sub(outline[1], outline[0])).min(length(sub(outline[3], outline[0]))).min(0.13);
            let along = unit(sub(outline[1], outline[0]));
            let across = unit(sub(outline[3], outline[0]));
            let square = [
                outline[0],
                add(outline[0], mul(along, side)),
                add(add(outline[0], mul(along, side)), mul(across, side)),
                add(outline[0], mul(across, side)),
            ];
            standing.tower(&square, rng.range(0.36, 0.52), shade(stone, rng.range(0.85, 1.05)), None);
            return;
        }
        // The row on the harbor over its arcade; inland, the houses on the main street over their porticoes.
        let on_main = if coastal { front < back && front < 0.5 } else { (front - across).abs() < 0.1 };
        let material = if on_main { ARCADE } else { PLASTER };
        let height = STOREY * storeys + rng.range(0.0, 0.015);
        standing.hall(&outline, height, plaster, material, STOREY, tiles, rng.chance(0.12));
    };
    // A row of houses wall to wall, fronting the street at `front`.
    let terrace = |standing: &mut Geometry, rng: &mut Rng, (s0, s1): (f32, f32), (front, back): (f32, f32)| {
        let mut s = s0;
        while s < s1 - 0.05 {
            let mut width = rng.range(0.07, 0.15);
            if s1 - (s + width) < 0.06 {
                width = s1 - s;
            }
            let wobble = rng.range(-0.012, 0.012);
            house(standing, rng, (s, s + width), (front, back + wobble));
            s += width;
        }
    };

    let mut churches = 2 + (size / 3.0) as usize;
    for block in &blocks {
        let Block { s0, s1, t0, t1 } = *block;
        let (width, across) = (s1 - s0, t1 - t0);
        let land = |s: f32, t: f32| buildable(frame.at(s, t));
        // A parish church at a block's end, on its own little square.
        let mut start = s0;
        if churches > 0 && width > 0.95 && across > 0.28 && rng.chance(0.45) && land(s0, t0) && land(s0 + 0.44, t1) {
            churches -= 1;
            soil.lay(&town.quad(s0, s0 + 0.44, t0, t1), &[[1.0, 0.0]], rgb(0.79, 0.69, 0.53), PAVED);
            let plaster = rgb_of(rng.pick(&PLASTERS));
            let nave = town.deep(s0 + 0.12, s0 + 0.28, t0 + 0.05, t1 - 0.03);
            let brick = rng.chance(0.4);
            let (wall, material) = if brick { (rgb(0.74, 0.52, 0.4), BRICK) } else { (plaster, STONE) };
            standing.hall(&nave, 0.17, wall, material, STOREY, rgb_of(rng.pick(&TILES)), false);
            let bell = ngon(frame.at(s0 + 0.35, t1 - 0.09), 0.045, 4, town.square(s0));
            standing.tower(&bell, 0.34, shade(wall, 0.95), Some((0.1, town.tiles)));
            start = s0 + 0.48;
        }
        if across >= 0.36 && s1 - start >= 0.4 {
            let deep_of = 0.125;
            let inner = [
                frame.at(start + deep_of, t0 + deep_of),
                frame.at(s1 - deep_of, t0 + deep_of),
                frame.at(s1 - deep_of, t1 - deep_of),
                frame.at(start + deep_of, t1 - deep_of),
            ];
            let whole = land(start, t0) && land(s1, t0) && land(s1, t1) && land(start, t1);
            if whole && heart(block.center()[0], block.center()[1]) > 0.3 && rng.chance(0.16) {
                // A noble house: one palace around its court, with a tower at its corner.
                let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.9, 1.05));
                let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.9, 1.05));
                let storey = STOREY * 1.25;
                let tall = storey * rng.pick(&[3.0, 4.0]);
                standing.hall(&town.quad(start, s1, t0, t0 + deep_of), tall, plaster, PLASTER, storey, tiles, true);
                standing.hall(&town.quad(start, s1, t1 - deep_of, t1), tall, plaster, PLASTER, storey, tiles, true);
                for (a, b) in [(start, start + deep_of), (s1 - deep_of, s1)] {
                    standing.hall(
                        &town.deep(a, b, t0 + deep_of, t1 - deep_of),
                        tall * 0.92,
                        plaster,
                        PLASTER,
                        storey,
                        tiles,
                        false,
                    );
                }
                soil.lay(&inner, &[[1.0, 0.0]], rgb(0.79, 0.69, 0.53), PAVED);
                let at = frame.at(start + 0.06, t0 + 0.06);
                standing.great_tower(at, 0.055, 4, town.square(start), tall + 0.2, shade(stone, 1.02), None);
                continue;
            }
            // Houses around a courtyard.
            terrace(&mut standing, &mut rng, (start, s1), (t0, t0 + deep_of));
            terrace(&mut standing, &mut rng, (start, s1), (t1, t1 - deep_of));
            for (edge, within_block) in [(start, start + deep_of), (s1, s1 - deep_of)] {
                let outline = [
                    frame.at(edge, t0 + deep_of),
                    frame.at(edge, t1 - deep_of),
                    frame.at(within_block, t1 - deep_of),
                    frame.at(within_block, t0 + deep_of),
                ];
                if outline.iter().all(|p| buildable(*p)) {
                    let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.05));
                    let height = STOREY * (2.0 + (2.5 * heart(edge, t0)).round());
                    standing.hall(&outline, height, plaster, PLASTER, STOREY, rgb_of(rng.pick(&TILES)), false);
                }
            }
            if inner.iter().all(|p| buildable(*p)) {
                soil.lay(&inner, &[[1.0, 0.0]], shade(rgb(0.4, 0.46, 0.25), rng.range(0.85, 1.1)), GRASS);
                // A tree or a few in the courtyard's garden now and then.
                let mut trees = rng.trees(0x9a7d);
                if trees.chance(0.6) {
                    let at = lerp(inner[0], inner[2], trees.range(0.3, 0.7));
                    grove(&mut standing, at, 0.03, 3, &[TREE_CYPRESS, TREE_WALNUT, TREE_OAK], &mut trees, |_| true);
                }
            }
        } else {
            // Two rows back to back.
            let mid = (t0 + t1) / 2.0;
            terrace(&mut standing, &mut rng, (start, s1), (t0, mid));
            terrace(&mut standing, &mut rng, (start, s1), (t1, mid));
        }
    }
    for (kind, b) in &precincts {
        match kind {
            Kind::Citadel => town.citadel(&mut standing, &mut soil, *b, great),
            Kind::Rocca => town.rocca(&mut standing, &mut soil, *b),
            Kind::Palace => town.palace(&mut standing, &mut soil, *b),
            Kind::Cathedral => {
                town.cathedral(&mut standing, &mut soil, *b, &mut rng);
                // A great inland city's cathedral still building, its crane at its crossing (Milan's, in 1490).
                if great && !coastal {
                    crane(&mut standing, town.at(b.s1 - 0.05, b.t1 - 0.06), frame.inland(b.s1));
                }
            }
            Kind::Market => town.market(&mut standing, &mut soil, *b, &mut rng),
            Kind::Basilica => town.basilica(&mut standing, &mut soil, *b),
            Kind::Friary => town.friary(&mut standing, &mut soil, *b, &mut rng),
        }
    }
    // Open ground where the town has left room inside the walls.
    let open_ground = |s: f32, t: f32| {
        let taken = blocks
            .iter()
            .chain(precincts.iter().map(|(_, b)| b))
            .any(|b| s > b.s0 - 0.06 && s < b.s1 + 0.06 && t > b.t0 - 0.06 && t < b.t1 + 0.06)
            || radials.iter().any(|r| (s - r).abs() < 0.09)
            || (s > arsenal.0 - 0.1 && s < arsenal.1 + 0.1 && t < 0.6);
        let p = frame.at(s, t);
        !taken && t < wall_line(s) - 0.1 && outside(p) < -0.1 && buildable(p)
    };
    // Rome's disabitato: within its walls, round its heart, vineyards and gardens among ruins; the Colosseum among
    // them, Castel Sant'Angelo by the river (along the town's lower side), Old St Peter's beside it.
    let mut monuments: Vec<(P2, f32)> = Vec::new();
    if site.special == ROME {
        let free = |s: f32, t: f32, r: f32, monuments: &[(P2, f32)]| {
            let p = frame.at(s, t);
            (0..8).all(|k| {
                let a = TAU * k as f32 / 8.0;
                open_ground(s + r * a.cos(), t + r * a.sin())
            }) && open_ground(s, t)
                && monuments.iter().all(|(c, m)| length(sub(p, *c)) > r + m + 0.05)
        };
        let find = |r: f32, wanted: (f32, f32), monuments: &[(P2, f32)]| -> Option<(f32, f32)> {
            let mut best: Option<((f32, f32), f32)> = None;
            let mut s = -reach;
            while s < reach {
                let mut t = 0.0;
                while t < 2.0 * across + 0.5 {
                    let d = (s - wanted.0).hypot(t - wanted.1);
                    if best.is_none_or(|(_, b)| d < b) && free(s, t, r, monuments) {
                        best = Some(((s, t), d));
                    }
                    t += 0.08;
                }
                s += 0.08;
            }
            best.map(|(at, _)| at)
        };
        let way = frame.inland(0.0);
        let along = turn(way);
        if let Some((s, t)) = find(0.24, (0.55 * half, across + 0.5 * across), &monuments) {
            colosseum(&mut standing, &mut soil, frame.at(s, t), along);
            monuments.push((frame.at(s, t), 0.24));
        }
        if let Some((s, t)) = find(0.22, (-0.45 * half, 0.25), &monuments) {
            castle_of_the_angel(&mut standing, &mut soil, frame.at(s, t), along, stone, town.tiles);
            monuments.push((frame.at(s, t), 0.22));
            if let Some((u, v)) = find(0.35, (s - 0.7, t + 0.2), &monuments) {
                old_st_peters(&mut standing, &mut soil, frame.at(u, v), along, town.tiles);
                monuments.push((frame.at(u, v), 0.35));
            }
        }
        // The vineyards and gardens, a ruin among them here and there.
        let cell = 0.3;
        let mut s = -reach;
        while s < reach {
            let mut t = 0.0;
            while t < 2.0 * across + 0.5 {
                let corners = town.quad(s, s + cell - 0.04, t, t + cell - 0.04);
                let middle_of = frame.at(s + cell / 2.0, t + cell / 2.0);
                let open_here = [(0.0, 0.0), (cell, 0.0), (0.0, cell), (cell, cell), (cell / 2.0, cell / 2.0)]
                    .iter()
                    .all(|(ds, dt)| open_ground(s + ds, t + dt))
                    && monuments.iter().all(|(c, r)| length(sub(middle_of, *c)) > r + 0.2);
                if open_here {
                    let (kind, crop) = rng.pick(&[
                        (VINES, (0.55, 0.46, 0.35)),
                        (VINES, (0.52, 0.44, 0.33)),
                        (MEADOW, (0.33, 0.4, 0.25)),
                        (SOWN, (0.5, 0.46, 0.34)),
                    ]);
                    let lie = frame.inland(s);
                    soil.field(
                        middle_of,
                        &corners,
                        |_| 1.0,
                        lie[1].atan2(lie[0]),
                        shade(rgb_of(crop), rng.range(0.9, 1.08)),
                        kind,
                    );
                    if rng.chance(0.12) {
                        let ruin = framed(middle_of, along, way, (-0.08, 0.08), (-0.015, 0.015));
                        standing.prism(middle_of, &ruin, 0.0, rng.range(0.03, 0.08), rgb(0.8, 0.72, 0.58), STONE);
                    }
                }
                t += cell;
            }
            s += cell;
        }
    }

    // Trees in clumps where the town has left room: gardens and orchards inside the walls (a stream of their own).
    {
        let mut trees = rng.trees(0x1c1a);
        let open = |s: f32, t: f32| {
            open_ground(s, t) && monuments.iter().all(|(c, r)| length(sub(frame.at(s, t), *c)) > r + 0.05)
        };
        for _ in 0..(40.0 * half) as usize {
            let (s, t) = if coastal {
                (trees.range(-reach, reach), trees.range(0.3, deep * 1.6))
            } else {
                (trees.range(-reach, reach), trees.range(0.0, 2.0 * across + 0.3))
            };
            if open(s, t) && open(s - 0.06, t) && open(s + 0.06, t) && open(s, t - 0.06) && open(s, t + 0.06) {
                let count = trees.pick(&[4, 6, 8]);
                let inland = frame.inland(s);
                let along = unit(sub(frame.at(s + 0.05, t), frame.at(s - 0.05, t)));
                let kinds = [TREE_CYPRESS, TREE_WALNUT, TREE_OAK, TREE_HOLM_OAK, TREE_SHRUB];
                grove(&mut standing, frame.at(s, t), 0.08, count, &kinds, &mut trees, |p| {
                    let d = sub(p, frame.at(s, t));
                    open(s + dot(d, along), t + dot(d, inland))
                });
            }
        }
    }

    // The suburbs, as suburbs grew: the town outgrew its walls along its roads. Just outside the walls the road
    // around them is lined with houses facing the walls, and before the busiest gate the road out widens into a
    // market; out along each main road the houses stand thick on both hands with their gardens behind them in long
    // strips, an inn for the carters and a church of the suburb among them, and thin out into the country. Lanes cut
    // back between the houses every few to the lane behind the gardens, along which a second row stands, thinner.
    // A friary stands just outside the walls, a ropewalk by the shore; the nobles' villas in their walled gardens,
    // a green, kitchen gardens and grass patches fill what is left. Nothing is built between the walls and
    // their road.
    let mut taken = Taken::new(center, half + 5.0 + if coastal { 0.0 } else { across });
    {
        for (road, rank, _) in &roads {
            taken.claim_line(road, HALF_WIDE[*rank as usize] + 0.006);
        }
        for poly in &village_claims {
            taken.claim(poly);
        }
        ways.claim(&mut taken, 0.006);
        // Suburbs climb steeper ground than the town keeps to, as Genoa's did up its hills.
        let fits = |p: P2| {
            land.holds(ground.county(p), p)
                && !ground.river(p)
                && ground.shore(p) > 0.1
                && ground.grade(p) < GRADE_MOST * 1.5
                && outside(p) > 0.12
        };
        for e in &estates {
            taken.claim(&e.foot);
            taken.claim_line(&e.avenue, 0.03);
            villa(&mut standing, &mut soil, e.at, e.way, e.back, e.big, &mut rng);
            avenue(&mut standing, e.avenue[0], e.avenue[1], &mut rng.trees(0xa7e1));
            ways.lay(ground, &e.avenue, CARRAIA);
        }
        let ring_hand = {
            let (p, u) = ring.at(ring.length() / 2.0);
            if outside(add(p, mul(turn(u), 0.1))) > outside(p) { 1.0 } else { -1.0 }
        };
        let mut leaves: Vec<f32> = junctions.clone();
        leaves.extend(mains.iter().map(|(_, a, _)| *a));
        let from_leave = |a: f32| leaves.iter().map(|j| (a - j).abs()).fold(f32::MAX, f32::min);
        let main_ways: Vec<Vec<P2>> = mains.iter().map(|(m, _, _)| m.points.clone()).collect();
        let off_mains = |p: P2, by: f32| main_ways.iter().all(|m| away(m, p) > by);

        // The market before the gate most roads leave from: the road out widens there between rows of shops.
        let mut busiest = junctions.clone();
        busiest.sort_by_key(|j| std::cmp::Reverse(mains.iter().filter(|(_, a, _)| (a - j).abs() < 0.3).count()));
        for j in busiest.into_iter().filter(|_| growth > 0.5) {
            let (p, u) = ring.at(j);
            let n = mul(turn(u), ring_hand);
            let out_way =
                mains.iter().find(|(_, a, _)| (a - j).abs() < 0.3).map_or(n, |(m, _, _)| unit(sub(m.at(0.45).0, p)));
            let edge = add(p, mul(n, 0.04));
            // Its corners on the ring's own line, as it bends by the gate.
            let along = |a: f32| {
                let (q, v) = ring.at(j + a);
                add(q, mul(turn(v), ring_hand * 0.045))
            };
            let place = [along(-0.24), along(0.24), add(p, mul(out_way, 0.5))];
            let place = if dot(turn(unit(sub(place[1], place[0]))), sub(place[2], place[0])) > 0.0 {
                place
            } else {
                [place[1], place[0], place[2]]
            };
            // Its own road runs through it: only the rest must be free; and it wants room around it for its shops.
            let room = [along(-0.4), along(0.4), add(p, mul(out_way, 0.85)), add(along(-0.3), mul(n, 0.35))];
            if place.iter().chain(&room).all(|q| fits(*q)) && fits(add(along(0.3), mul(n, 0.35))) {
                taken.claim(&place);
                soil.lay(&place, &[[1.0, 0.12]], rgb(0.66, 0.56, 0.42), EARTH);
                for _ in 0..14 {
                    let at = lerp(lerp(place[0], place[1], rng.range(0.15, 0.85)), place[2], rng.range(0.08, 0.5));
                    if off_mains(at, 0.065) && away(&ring.points, at) > 0.065 {
                        stall(&mut standing, at, u, &mut rng);
                    }
                }
                let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
                well(&mut standing, add(lerp(edge, place[2], 0.3), mul(u, side * 0.1)));
                for (a, b) in [(place[0], place[2]), (place[1], place[2])] {
                    let line = Line::new(vec![a, b]);
                    let hand = if dot(turn(unit(sub(b, a))), sub(middle(&place), a)) > 0.0 { -1.0 } else { 1.0 };
                    let street = Street {
                        hand,
                        from: 0.0,
                        to: line.length(),
                        setback: 0.012,
                        plot: 0.12,
                        lanes: false,
                        fine: 1.0,
                    };
                    frontage(&mut standing, &mut soil, &mut taken, &mut rng, &line, street, &|_| 0.98, &fits);
                }
                break;
            }
        }
        // On each main road an inn near the gate and a church of the suburb farther out.
        for (k, (road, _, _)) in mains.iter().enumerate().filter(|_| growth > 0.25) {
            for (what, a, hand) in [(0, 0.5 + 0.12 * k as f32, 1.0), (1, 1.0 + 0.1 * k as f32, -1.0)] {
                let (p, u) = road.at(a);
                let n = mul(turn(u), hand);
                let at = add(p, mul(n, 0.045));
                let foot = framed(at, u, n, (-0.13, 0.13), (0.0, 0.3));
                if foot.iter().all(|q| fits(*q)) && taken.free(&foot) {
                    taken.claim(&foot);
                    if what == 0 {
                        inn(&mut standing, &mut soil, at, u, n, &mut rng);
                    } else {
                        chapel(&mut standing, &mut soil, at, u, n, &mut rng);
                    }
                }
            }
        }
        // A friary just outside the walls, on the ring away from the gates.
        if size > 5.0 {
            let mut a = 0.4;
            let mut best: Option<(f32, f32)> = None;
            while a < ring.length() - 0.4 {
                let (p, u) = ring.at(a);
                let n = mul(turn(u), ring_hand);
                let foot = framed(add(p, mul(n, 0.045)), u, n, (-0.19, 0.19), (0.0, 0.36));
                if foot.iter().all(|q| fits(*q)) && taken.free(&foot) && best.is_none_or(|(_, d)| from_leave(a) > d) {
                    best = Some((a, from_leave(a)));
                }
                a += 0.1;
            }
            if let Some((a, _)) = best {
                let (p, u) = ring.at(a);
                let n = mul(turn(u), ring_hand);
                let at = add(p, mul(n, 0.045));
                taken.claim(&framed(at, u, n, (-0.19, 0.19), (0.0, 0.36)));
                friars(&mut standing, &mut soil, at, u, n, &mut rng);
            }
        }
        // A ropewalk by the shore, along a road that leaves along the coast.
        'rope: for (road, from_a, _) in &mains {
            if *from_a > 0.01 && *from_a < ring.length() - 0.01 {
                continue;
            }
            let mut a = 0.35;
            while a < 1.6 {
                let (p, _) = road.at(a);
                let (q, _) = road.at(a + 0.6);
                let chord = [p, q];
                let straight = (1..6).all(|k| away(&chord, road.at(a + 0.1 * k as f32).0) < 0.03);
                let u = unit(sub(q, p));
                for hand in [1.0, -1.0] {
                    let n = mul(turn(u), hand);
                    let shed =
                        [add(p, mul(n, 0.06)), add(q, mul(n, 0.06)), add(q, mul(n, 0.095)), add(p, mul(n, 0.095))];
                    let seaward = ground.shore(add(lerp(p, q, 0.5), mul(n, 0.2))) < ground.shore(lerp(p, q, 0.5));
                    if straight && seaward && shed.iter().all(|c| fits(*c)) && taken.free(&shed) {
                        taken.claim(&shed);
                        ropewalk(&mut standing, shed[0], shed[1], n);
                        break 'rope;
                    }
                }
                a += 0.1;
            }
        }

        // The streets along the main roads: thick on both hands out to a mile or more, then thinning.
        // A small town's: a short street of houses outside each gate, wall to wall; a city's run out a mile or more.
        let main_dense =
            |a: f32| (0.8 + 0.18 * growth) * (1.0 - smoothstep(0.25 + 1.45 * growth, 0.7 + 2.9 * growth, a));
        let main_streets: Vec<(usize, Street)> = (0..mains.len())
            .flat_map(|k| {
                let to = mains[k].0.length().min(0.9 + 2.8 * growth);
                [-1.0, 1.0]
                    .map(|hand| (k, Street { hand, from: 0.07, to, setback: 0.048, plot: 0.3, lanes: true, fine: 1.0 }))
            })
            .collect();
        for (k, street) in &main_streets {
            for cut in
                frontage(&mut standing, &mut soil, &mut taken, &mut rng, &mains[*k].0, *street, &main_dense, &fits)
            {
                ways.lay(ground, &cut, SENTIERO);
            }
        }
        // The lanes behind the gardens, and a thinner row along each.
        let mut behind: Vec<(Line, f32, Density)> = Vec::new();
        for (k, street) in &main_streets {
            let away = street.setback + 0.13 + street.plot;
            for lane in back_lanes(&mains[*k].0, *street, away, &main_dense, &fits) {
                let start = mains[*k].0.along(lane[0]);
                behind.push((Line::new(lane), street.hand, Box::new(move |a| 0.78 * main_dense(start + a))));
            }
        }
        for (lane, _, _) in &behind {
            taken.claim_line(&lane.points, 0.015);
            ways.lay(ground, &natural(&lane.points, 0.01), CARRAIA);
        }
        for (lane, hand, dense) in &behind {
            let street =
                Street { hand: *hand, from: 0.0, to: lane.length(), setback: 0.03, plot: 0.22, lanes: true, fine: 1.0 };
            for cut in frontage(&mut standing, &mut soil, &mut taken, &mut rng, lane, street, dense.as_ref(), &fits) {
                ways.lay(ground, &cut, SENTIERO);
            }
        }
        // Houses along the roads to the villages, near the gates.
        for road in &lesser {
            for hand in [-1.0, 1.0] {
                let street = Street {
                    hand,
                    from: 0.07,
                    to: road.length().min(1.3),
                    setback: 0.04,
                    plot: 0.22,
                    lanes: false,
                    fine: 1.0,
                };
                let dense =
                    |a: f32| (0.75 + 0.1 * growth) * (1.0 - smoothstep(0.15 + 0.15 * growth, 0.5 + 0.6 * growth, a));
                frontage(&mut standing, &mut soil, &mut taken, &mut rng, road, street, &dense, &fits);
            }
        }

        // More villas between the streets, their gates to the nearest road, an avenue down to it if it is a way off.
        let mut villas = 0;
        for _ in 0..600 {
            if villas > (2.0 * growth + size / 4.0) as usize {
                break;
            }
            let p = frame.at(rng.range(-(reach + 1.2), reach + 1.2), {
                let (a, b) = around(0.2, 1.6);
                rng.range(a, b)
            });
            if !(RING + 0.55..SUBURBS - 0.1).contains(&outside(p)) || !off_mains(p, 0.55) {
                continue;
            }
            let nearest = roads
                .iter()
                .flat_map(|(road, _, _)| road.iter().copied())
                .min_by(|a, b| length(sub(*a, p)).total_cmp(&length(sub(*b, p))))
                .unwrap_or(center);
            let back = unit(sub(p, nearest));
            let (way, at) = (turn(back), sub(p, mul(back, 0.17)));
            let foot = framed(at, way, back, (-0.21, 0.21), (-0.01, 0.35));
            let lane = [at, add(nearest, mul(back, 0.045))];
            let long = length(sub(lane[0], lane[1]));
            let clear = long < 0.08
                || (long < 0.9
                    && (1..(long / 0.03) as usize).all(|k| {
                        let q = lerp(lane[0], lane[1], k as f32 * 0.03 / long);
                        fits(q) && !taken.taken(q)
                    }));
            if foot.iter().all(|q| fits(*q)) && taken.free(&foot) && clear {
                taken.claim(&foot);
                villa(&mut standing, &mut soil, at, way, back, 1.0, &mut rng);
                if long >= 0.08 {
                    taken.claim_line(&lane, 0.03);
                    avenue(&mut standing, lane[0], lane[1], &mut rng.trees(0xa7e2));
                    ways.lay(ground, &lane, CARRAIA);
                }
                villas += 1;
            }
        }
        // An irregular common outside the walls, where the town takes the air and holds its fairs.
        for _ in 0..200 {
            let a = rng.range(0.5, ring.length() - 0.5);
            if from_leave(a) < 0.8 {
                continue;
            }
            let (p, u) = ring.at(a);
            let n = mul(turn(u), ring_hand);
            let at = add(p, mul(n, rng.range(0.5, 0.8)));
            let mut g_rng = Rng(mix(at[0].to_bits() ^ at[1].to_bits().rotate_left(9) ^ 0x67ee));
            let common: Vec<P2> = (0..10)
                .map(|k| {
                    let angle = TAU * k as f32 / 10.0 + g_rng.range(-0.16, 0.16);
                    let ru = 0.25 * g_rng.range(0.75, 1.2);
                    let rn = 0.16 * g_rng.range(0.75, 1.2);
                    add(at, add(mul(u, ru * angle.cos()), mul(n, rn * angle.sin())))
                })
                .collect();
            if common.iter().all(|q| fits(*q)) && taken.free(&common) {
                taken.claim(&common);
                soft_patch(&mut soil, at, &common, [0.85, 0.92], [0.0, 1.0], rgb(0.55, 0.5, 0.36));
                // Its trees round its edge, and an old one in the middle where the fairs gather.
                let mut trees = g_rng.trees(0x9e3e);
                for k in (0..10).step_by(2) {
                    if trees.chance(0.7) {
                        let kinds = [TREE_OAK, TREE_WALNUT, TREE_POLLARD, TREE_HOLM_OAK];
                        grove(&mut standing, lerp(common[k], at, 0.12), 0.04, 3, &kinds, &mut trees, |_| true);
                    }
                }
                standing.tree(at, 1.2, TREE_OAK, trees.unit());
                break;
            }
        }
        // The outskirts between the streets out from the walls (`outskirts`), thickest by the walls and the roads.
        {
            let pick = |rng: &mut Rng| {
                frame.at(rng.range(-(reach + 1.4), reach + 1.4), {
                    let (a, b) = around(0.1, 1.5);
                    rng.range(a, b)
                })
            };
            let chance = |p: P2, by_road: f32| {
                let out = outside(p);
                if !(0.15..SUBURBS + 0.3).contains(&out) {
                    return 0.0;
                }
                let by_walls = 1.0 - smoothstep(0.2, SUBURBS + 0.3, out);
                (0.25 + 0.75 * growth) * (0.35 + 0.65 * by_walls.max(1.0 - smoothstep(0.1, 0.6, by_road)))
            };
            let road_at = |p: P2| {
                roads
                    .iter()
                    .filter(|(road, _, _)| road.len() >= 2)
                    .map(|(road, _, _)| {
                        let line = Line::new(road.clone());
                        (line.at(line.along(p)).0, away(road, p))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            };
            let tries = (90.0 * half * (0.35 + growth)) as usize;
            outskirts(
                (&mut standing, &mut soil, &mut taken, &mut rng),
                (&mut ways, ground),
                (tries, 1.0),
                &pick,
                &chance,
                &road_at,
                &fits,
            );
        }
        // What room is left among the streets: kitchen gardens in strips running out from the walls and grass patches.
        for _ in 0..(50.0 * half) as usize {
            let p = frame.at(rng.range(-(reach + 1.6), reach + 1.6), {
                let (a, b) = around(0.1, 1.8);
                rng.range(a, b)
            });
            if !(0.15..SUBURBS).contains(&outside(p)) || !fits(p) {
                continue;
            }
            let (_, way) = ring.at(ring.along(p));
            let across = turn(way);
            let roll = rng.unit();
            if roll < 0.62 {
                let (long, wide) = (rng.range(0.16, 0.32), rng.range(0.12, 0.22));
                let block = framed(p, way, across, (-long / 2.0, long / 2.0), (-wide / 2.0, wide / 2.0));
                if !block.iter().all(|q| fits(*q)) || !taken.free(&block) {
                    continue;
                }
                taken.claim(&block);
                // Its beds of unequal width and length, not equal strips; their crops drawn as the strips' were,
                // in the same order, so the rest of the town is laid as it was.
                let strips = rng.pick(&[3, 4, 5]);
                let mut styles = Vec::with_capacity(strips);
                for _ in 0..strips {
                    let (kind, crop) = rng.pick(&[
                        (SOWN, (0.31, 0.39, 0.2)),
                        (SOWN, (0.5, 0.41, 0.32)),
                        (VINES, (0.55, 0.46, 0.35)),
                        (MEADOW, (0.33, 0.4, 0.25)),
                    ]);
                    styles.push((kind, shade(rgb_of(crop), rng.range(0.9, 1.08))));
                }
                let mut own = Rng(mix(rng.0 ^ 0x51ed_270b));
                beds_own(&mut soil, &block, way[1].atan2(way[0]), &styles, &mut own);
            } else if roll < 0.86 {
                let plot = framed(p, way, across, (-0.1, 0.1), (-0.07, 0.07));
                if !plot.iter().all(|q| fits(*q)) || !taken.free(&plot) {
                    continue;
                }
                taken.claim(&plot);
                // Its grass patch has no true corners: each gives a little and feathers softly into the land around.
                let mut wob = Rng(mix(rng.0 ^ 0x51e3_9a07));
                let loose = plot.map(|q| add(q, [wob.range(-0.025, 0.025), wob.range(-0.025, 0.025)]));
                let tone = shade(rgb(0.54, 0.5, 0.36), rng.range(0.9, 1.08));
                soft_patch(&mut soil, middle(&loose), &loose, [0.82, 1.0], [0.0, 1.0], tone);
                orchard_trees(&mut standing, p, way, across, &rng);
            }
        }
    }

    // The arsenal: long sheds side by side, open to the water, behind their own quay.
    if has_arsenal {
        let mut s = arsenal.0;
        while s + 0.12 < arsenal.1 {
            let shed = town.deep(s, s + 0.11, 0.08, 0.5);
            if shed.iter().all(|p| ground.buildable(land, *p, 0.05)) {
                standing.hall(&shed, 0.07, rgb(0.76, 0.6, 0.45), BRICK, 0.2, rgb(0.6, 0.31, 0.21), false);
            }
            s += 0.125;
        }
    }

    // The walls: a great tower at every turn, the curtain between them, a gatehouse where a street leaves. They
    // come down to the sea at both ends, where a great round tower stands in the shallows. As the sim has them: none
    // for an open town; a town's walls lower and thinner, with smaller towers; stone walls as great as Genoa's.
    if site.walls > 0 {
        let k = if site.walls >= 2 { 1.0 } else { 0.7 };
        let stands = |p: P2| ground.shore(p) > -0.2 && !ground.river(p);
        for i in 0..nodes.len() {
            let p = nodes[i].at;
            // Inland the last turn is the first again, its tower already built.
            if !stands(p) || (!coastal && i == nodes.len() - 1) {
                continue;
            }
            let next = nodes.get(i + 1).filter(|n| stands(n.at));
            let along = match (next, i) {
                (Some(n), _) => unit(sub(n.at, p)),
                (None, 0) => [1.0, 0.0],
                (None, _) => unit(sub(p, nodes[i - 1].at)),
            };
            let angle = PI / 4.0 + along[1].atan2(along[0]);
            let tone = shade(stone, rng.range(0.94, 1.05));
            if nodes[i].gate || (i > 0 && nodes[i - 1].gate) {
                standing.great_tower(p, 0.1 * k, 10, 0.0, 0.54 * k, stone, None);
            } else if nodes[i].corner {
                standing.great_tower(p, 0.115 * k, 10, 0.0, 0.5 * k, tone, Some(town.tiles));
            } else if rng.chance(0.6) {
                let roof = if rng.chance(0.25) { Some(town.tiles) } else { None };
                standing.great_tower(p, 0.095 * k, 4, angle, 0.44 * k, tone, roof);
            } else {
                standing.great_tower(p, 0.082 * k, 10, 0.0, 0.44 * k, tone, None);
            }
            let Some(next) = next else { continue };
            if nodes[i].gate {
                gatehouse(&mut standing, p, next.at, 0.4 * k, stone, Some(town.tiles));
            } else {
                standing.curtain(p, next.at, 0.3 * k, 0.09 * k, stone);
            }
        }
    }

    if coastal {
        // The harbor (after Genoa's own: its old mole on the rocks with a tower at its head to mark the entrance, the
        // great light across the bay, the landing piers by the palace that the 15th century rebuilt in stone, the
        // arsenal's basin behind its own breakwater). Two moles run out from the walls' ends, where the sea towers
        // stand, and around the bay toward each other: the longer one past the middle, the shorter inside it, so the
        // mouth between their heads is out of the swell. Stone below, a parapet toward the sea, the great light at
        // the longer one's head and a tower at the other's.
        let in_water = |p: P2| ground.shore(p) < -0.06;
        let basin = (0.62 * half).clamp(1.2, 2.2);
        let span = reach + 0.16;
        let colors = rgb(0.74, 0.14, 0.12);
        let arm = |hand: f32, far: f32, sweep: f32| -> Vec<P2> {
            let root = if hand < 0.0 { nodes[0].at } else { nodes[nodes.len() - 1].at };
            let at = |angle: f32| frame.at(hand * span * angle.cos(), -far * angle.sin());
            let shift = sub(root, at(0.0));
            let count = (sweep * 14.0) as usize;
            let mut path = vec![root];
            for k in 1..=count {
                let f = k as f32 / count as f32;
                let p = add(at(sweep * f), mul(shift, (1.0 - f).powi(2)));
                if k > 2 && !in_water(p) {
                    break;
                }
                path.push(p);
            }
            path
        };
        // Its haven as its coast makes it (the user, 20 November: "you build all the breakwaters same. In real
        // world they differ based on the coast they are built near"). Looking out from its waterfront: how much of
        // the sea before it the land closes in, and from which hand the open sea comes; whether its shore is rock or
        // a low beach; whether a river comes out by it. A deep inlet needs no long mole: two short ones at its mouth
        // with a tower on each and the chain between them (Palermo's Cala, Marseille's Lacydon); a bay open to one
        // hand, one mole out from that hand across it (Genoa's Molo Vecchio, Naples' Molo Grande, Ancona's on
        // Trajan's); an open rocky shore, two moles toward each other round a basin (Civitavecchia's); a low shore
        // of sand, its river's mouth between two timber piers (the porti canali of Rimini and the Adriatic shore),
        // or with no river its piers alone, the ships riding off the beach (Barcelona's before its mole of 1477).
        let (haven, hand) = haven_of(ground, &frame, site, half);
        let harbor = matches!(haven, Haven::Inlet | Haven::Bay | Haven::Moles);
        let (outer, inner) = match haven {
            Haven::Inlet => (arm(hand, basin * 0.5, 0.95), arm(-hand, basin * 0.5, 0.95)),
            Haven::Bay => (arm(hand, basin * 1.05, 2.0), vec![]),
            Haven::Moles => (arm(hand, basin, 1.72), arm(-hand, basin * 0.7, 1.15)),
            Haven::Canal(_) | Haven::Beach => (vec![], vec![]),
        };
        // The water its moles close in (a bay's, up to the shore on the far hand).
        let far_shore = frame.at(-hand * span, 0.0);
        let sheltered: Vec<P2> = if haven == Haven::Bay {
            outer.iter().copied().chain([far_shore]).collect()
        } else {
            outer.iter().chain(inner.iter().rev()).copied().collect()
        };
        {
            let middle_of = frame.at(0.0, -0.45 * basin);
            let rubble = rgb(0.56, 0.5, 0.41);
            for path in [&outer, &inner] {
                for pair in path.windows(2) {
                    let along = mul(unit(sub(pair[1], pair[0])), 0.012);
                    let (p, q) = (sub(pair[0], along), add(pair[1], along));
                    let across = unit(turn(sub(q, p)));
                    let foot = lerp(p, q, 0.5);
                    let sea = if dot(across, sub(foot, middle_of)) > 0.0 { across } else { mul(across, -1.0) };
                    let band = |near: f32, far: f32| {
                        [add(p, mul(sea, near)), add(q, mul(sea, near)), add(q, mul(sea, far)), add(p, mul(sea, far))]
                    };
                    standing.prism(foot, &band(-0.1, 0.11), -0.03, 0.012, rubble, STONE);
                    standing.prism(foot, &band(-0.06, 0.06), -0.03, 0.045, pale_stone, STONE);
                    standing.prism(foot, &band(0.035, 0.06), 0.045, 0.08, shade(pale_stone, 0.95), STONE);
                }
            }
            if outer.len() > 5 {
                let head = outer[outer.len() - 1];
                standing.prism(head, &ngon(head, 0.13, 10, 0.0), -0.03, 0.05, pale_stone, STONE);
                standing.great_tower(head, 0.075, 4, 0.3, 0.46, pale_stone, None);
                let upper = ngon(head, 0.048, 4, 0.3);
                standing.walls(head, &upper, 0.46, 0.78 + 0.028, pale_stone, BATTLEMENT, (0.028, 0.32, 0.0), 0.9);
                standing.top(head, &upper, 0.78, shade(pale_stone, 0.8), STONE);
                standing.dome(head, head, 0.03, 6, 0.0, 0.78, 0.05, LEAD_GREY, LEAD);
            }
            if inner.len() > 4 {
                let head = inner[inner.len() - 1];
                standing.prism(head, &ngon(head, 0.1, 10, 0.0), -0.03, 0.05, pale_stone, STONE);
                standing.tower(&ngon(head, 0.05, 8, 0.0), 0.3, pale_stone, Some((0.07, town.tiles)));
            }
            // An inlet's chain across its mouth from tower to tower, on its floats.
            if haven == Haven::Inlet && outer.len() > 2 && inner.len() > 2 {
                let (a, b) = (outer[outer.len() - 1], inner[inner.len() - 1]);
                let links = (length(sub(b, a)) / 0.035) as usize;
                for k in 2..links.saturating_sub(1) {
                    let at = lerp(a, b, k as f32 / links as f32);
                    standing.prism(at, &ngon(at, 0.009, 6, 0.0), -0.01, 0.008, rgb(0.2, 0.16, 0.12), WOOD);
                }
            }
            // A porto canale: the river's mouth between two timber piers out into the sea, a light on one.
            if let Haven::Canal(s) = haven {
                for (k, side) in [-0.12, 0.12].into_iter().enumerate() {
                    let (from, to) = (frame.at(s + side, 0.1), frame.at(s + side, -0.95));
                    inland::jetty(&mut standing, from, to);
                    if k == 0 {
                        standing.tower(&ngon(to, 0.03, 8, 0.0), 0.18, pale_stone, Some((0.05, town.tiles)));
                    }
                }
            }
        }
        // The quay along the true shore from wall to wall, in short stretches, each level on the water.
        {
            let step = 0.1;
            let mut s = -reach + 0.1;
            while s < reach - 0.1 {
                let (p, q) = (frame.shore(s), frame.shore(s + step));
                let (np, nq) = (unit(ground.inland(p)), unit(ground.inland(q)));
                let stretch =
                    [sub(p, mul(np, 0.04)), sub(q, mul(nq, 0.04)), add(q, mul(nq, 0.09)), add(p, mul(np, 0.09))];
                let foot = lerp(p, q, 0.5);
                standing.walls(foot, &stretch, -0.03, 0.014, pale_stone, STONE, (BAY, STOREY, 0.0), 0.7);
                standing.top(foot, &stretch, 0.014, pale_stone, STONE);
                s += step;
            }
            for _ in 0..(3.0 * half) as usize {
                let at = frame.shore(rng.range(-0.8 * half, 0.8 * half));
                cargo(&mut standing, add(at, mul(unit(ground.inland(at)), 0.045)), 0.014, &mut rng);
            }
        }
        // A bank along `path`, `width` wide, standing `high` over the water.
        let bank = |standing: &mut Geometry, path: &[P2], width: f32, high: f32, color: Rgb, material: f32| {
            for pair in path.windows(2) {
                let (p, q) = (pair[0], pair[1]);
                let side = mul(unit(turn(sub(q, p))), width / 2.0);
                let stretch = [sub(p, side), sub(q, side), add(q, side), add(p, side)];
                let foot = lerp(p, q, 0.5);
                standing.walls(foot, &stretch, -0.03, high, color, material, (BAY, STOREY, 0.0), 0.7);
                standing.top(foot, &stretch, high, color, material);
            }
        };
        // The landing piers: stone ones in the middle of the waterfront, with goods set down on them, a crane at the
        // root of every other one and galleys alongside; a timber jetty on piles toward each end, for the boats.
        let mut berths: Vec<[P2; 2]> = Vec::new();
        {
            let count = if harbor { 3 + half as usize } else { 3 };
            let (first, last) = (-0.72 * half, if has_arsenal { arsenal.0 - 0.3 } else { 0.72 * half });
            for k in 0..count {
                let s = first + (last - first) * (k as f32 + 0.5) / count as f32 + rng.range(-0.08, 0.08);
                let from = frame.shore(s);
                let out = mul(unit(ground.inland(from)), -1.0);
                let side = turn(out);
                let end = add(from, mul(out, rng.range(0.5, 0.72).min(basin * 0.62)));
                if !in_water(end) || !in_water(lerp(from, end, 0.5)) {
                    continue;
                }
                berths.push([from, end]);
                if k > 0 && k + 1 < count {
                    bank(&mut standing, &[from, end], 0.085, 0.032, pale_stone, STONE);
                    let steps = ngon(add(end, mul(out, 0.03)), 0.06, 4, PI / 4.0 + out[1].atan2(out[0]));
                    standing.prism(end, &steps, -0.03, 0.016, shade(pale_stone, 0.9), STONE);
                    for f in [0.3, 0.62] {
                        if rng.chance(0.7) {
                            cargo(&mut standing, lerp(from, end, f), 0.032, &mut rng);
                        }
                    }
                    if k % 2 == 1 {
                        crane(&mut standing, add(from, add(mul(side, 0.1), mul(out, -0.035))), out);
                    }
                    for hand in [-1.0, 1.0] {
                        let at = add(lerp(from, end, 0.58), mul(side, hand * 0.1));
                        if sea && rng.chance(0.7) && in_water(at) {
                            galley(
                                &mut standing,
                                at,
                                mul(out, rng.pick(&[-1.0, 1.0])),
                                0.36,
                                false,
                                false,
                                colors,
                                &mut rng,
                            );
                        }
                    }
                } else {
                    let wood = rgb(0.5, 0.39, 0.27);
                    let half_wide = mul(side, 0.026);
                    let deck = [sub(from, half_wide), sub(end, half_wide), add(end, half_wide), add(from, half_wide)];
                    let foot = lerp(from, end, 0.5);
                    standing.walls(foot, &deck, 0.018, 0.03, wood, WOOD, (BAY, STOREY, 0.0), 0.8);
                    standing.top(foot, &deck, 0.03, wood, WOOD);
                    let piles = (length(sub(end, from)) / 0.08) as usize;
                    for pile in 0..=piles {
                        let at = lerp(from, end, pile as f32 / piles.max(1) as f32);
                        for hand in [-1.0, 1.0] {
                            let post = ngon(add(at, mul(side, hand * 0.026)), 0.007, 4, 0.0);
                            standing.prism(foot, &post, -0.03, 0.038, rgb(0.3, 0.23, 0.17), WOOD);
                        }
                    }
                    for hand in [-1.0, 1.0] {
                        let at = add(lerp(from, end, rng.range(0.4, 0.8)), mul(side, hand * 0.06));
                        if in_water(at) {
                            boat(&mut standing, at, out, rng.range(0.1, 0.14), Some(false), &mut rng);
                        }
                    }
                }
            }
        }
        // The arsenal's basin: stone banks out from the shore before its sheds and across, a narrow way in between
        // two small towers, the galleys laid up inside.
        if has_arsenal {
            let (a, b) = (arsenal.0 - 0.05, arsenal.1 + 0.05);
            let (pa, pb) = (frame.shore(a), frame.shore(b));
            let out = mul(unit(ground.inland(frame.shore((a + b) / 2.0))), -1.0);
            let (qa, qb) = (add(pa, mul(out, 0.5)), add(pb, mul(out, 0.5)));
            if in_water(qa) && in_water(qb) && in_water(lerp(qa, qb, 0.5)) {
                let (ma, mb) = (lerp(qa, qb, 0.36), lerp(qa, qb, 0.64));
                for path in [[pa, qa], [pb, qb], [qa, ma], [mb, qb]] {
                    bank(&mut standing, &path, 0.06, 0.03, pale_stone, STONE);
                    berths.push(path);
                }
                for at in [ma, mb] {
                    standing.tower(&ngon(at, 0.036, 8, 0.0), 0.13, pale_stone, None);
                }
                for k in 0..3 {
                    let at = add(frame.shore(a + (b - a) * (k as f32 + 0.5) / 3.0), mul(out, 0.25));
                    if in_water(at) {
                        galley(&mut standing, at, out, 0.3, false, false, colors, &mut rng);
                    }
                }
            }
        }
        // The ships. In the basin, carracks at anchor, their sails furled, all lying to the same wind; boats along
        // the quay; outside the mouth a carrack coming in under sail, a galley going out under oars, and fishing
        // boats.
        {
            let clear = |p: P2, margin: f32| {
                in_water(p)
                    && (!harbor || within(&sheltered, p))
                    && away(&outer, p) > margin
                    && away(&inner, p) > margin
                    && berths.iter().all(|pier| away(pier, p) > margin)
            };
            let wind = rng.range(0.0, TAU);
            let anchored = if harbor { 3 + half as usize } else { usize::from(sea) };
            let mut riding: Vec<P2> = Vec::new();
            for _ in 0..anchored * 12 {
                if riding.len() >= anchored {
                    break;
                }
                let at = frame.at(rng.range(-0.7 * span, 0.7 * span), -rng.range(0.6, basin - 0.2));
                if clear(at, 0.32) && ground.shore(at) < -0.5 && riding.iter().all(|r| length(sub(*r, at)) > 0.6) {
                    riding.push(at);
                    let lying = wind + rng.range(-0.2, 0.2);
                    carrack(
                        &mut standing,
                        at,
                        [lying.cos(), lying.sin()],
                        rng.range(0.34, 0.44),
                        false,
                        colors,
                        &mut rng,
                    );
                }
            }
            for _ in 0..(8.0 + 5.0 * half) as usize {
                let s = rng.range(-0.85 * half, 0.85 * half);
                let shore = frame.shore(s);
                let at = add(shore, mul(unit(ground.inland(shore)), -rng.range(0.08, 0.3)));
                if clear(at, 0.09) && riding.iter().all(|r| length(sub(*r, at)) > 0.3) {
                    let lying = turn(frame.inland(s));
                    let way = unit(add(lying, [rng.range(-0.3, 0.3), rng.range(-0.3, 0.3)]));
                    boat(&mut standing, at, way, rng.range(0.09, 0.13), rng.pick(&[None, None, Some(false)]), &mut rng);
                }
            }
            let other = inner.last().copied().or((haven == Haven::Bay).then_some(far_shore));
            if let Some(other) = other.filter(|_| outer.len() > 5) {
                let mouth = lerp(outer[outer.len() - 1], other, 0.5);
                let seaward = unit(sub(mouth, frame.at(0.0, -0.3 * basin)));
                let coming = add(mouth, add(mul(seaward, 0.95), mul(turn(seaward), 0.25)));
                if ground.shore(coming) < -0.5 {
                    carrack(&mut standing, coming, unit(sub(mouth, coming)), 0.42, true, colors, &mut rng);
                }
                let going = add(mouth, add(mul(seaward, 0.35), mul(turn(seaward), -0.12)));
                if ground.shore(going) < -0.3 {
                    galley(&mut standing, going, seaward, 0.36, true, false, colors, &mut rng);
                }
                for _ in 0..4 {
                    let at = add(mouth, [rng.range(-1.6, 1.6), rng.range(-1.6, 1.6)]);
                    if ground.shore(at) < -0.4
                        && !within(&sheltered, at)
                        && away(&outer, at) > 0.3
                        && away(&inner, at) > 0.3
                    {
                        let heading = rng.range(0.0, TAU);
                        boat(
                            &mut standing,
                            at,
                            [heading.cos(), heading.sin()],
                            rng.range(0.12, 0.16),
                            Some(true),
                            &mut rng,
                        );
                    }
                }
            }
        }
    }

    // Bridges where the town's streets and roads cross a river (and the network's near it, `site.roads` and the
    // links), on piers, of the town's stone or brick; inland, a great town's main street crosses on a bridge roofed
    // over, as Pavia's did the Ticino.
    let mut bridge_spans: Vec<[P2; 2]> = Vec::new();
    {
        // Each line, whether its bridge is roofed, and whether it is a street of the town's own.
        let mut crossings: Vec<(Vec<P2>, bool, bool)> =
            roads.iter().map(|(r, _, _)| (r.clone(), false, false)).collect();
        if !coastal {
            let main: Vec<P2> =
                (0..=40).map(|k| frame.at(-reach - 0.3 + (2.0 * reach + 0.6) * k as f32 / 40.0, across)).collect();
            crossings.push((main, size > 9.0, false));
            for r in radials {
                let street: Vec<P2> = (0..=20)
                    .map(|k| frame.at(r, bottom_line(r) + (wall_line(r) - bottom_line(r)) * k as f32 / 20.0))
                    .collect();
                crossings.push((street, false, true));
            }
        }
        // Over the moat at every gate.
        if great && !coastal {
            for (at, out) in &gates {
                bridge(&mut standing, add(*at, mul(*out, 0.09)), add(*at, mul(*out, 0.21)), false, stone, town.tiles);
            }
        }
        // Its bridges of its own stone or brick, as its walls are.
        let bridge_stone = stone;
        bridges(
            &mut standing,
            ground,
            &crossings,
            (center, half + 6.0),
            (bridge_stone, town.tiles),
            &mut bridge_spans,
            ((1.0, 1.0), 0.3),
            None,
        );
    }
    // Downhill valley brooks outside the walls, suburbs and built yards where no river runs nearby.
    if !has_windmills(style) && !has_wet_river(ground, center, half + 2.5) {
        let mut avoid_roads: Vec<Vec<P2>> = roads.iter().map(|(r, _, _)| r.clone()).collect();
        avoid_roads.extend(ways.list.iter().map(|w| w.line.clone()));
        let want_streams = if size > 7.0 { 2 } else { 1 };
        for k in 0..32 {
            if streams.len() >= want_streams {
                break;
            }
            let s = -(half + 2.2) + 2.0 * (half + 2.2) * (k as f32 + 0.5) / 32.0;
            let t = if coastal { rng.range(0.5, deep + 2.2) } else { rng.range(0.5, 2.0 * across + 0.5) };
            let p = frame.at(s, t);
            if outside(p) < 0.55 || taken.taken(p) {
                continue;
            }
            let traced = {
                let can_flow = |q: P2| outside(q) > 0.35 && !taken.taken(q);
                trace_stream(
                    ground,
                    land,
                    p,
                    &avoid_roads,
                    &villages,
                    &streams,
                    &can_flow,
                    center,
                    half + 4.5,
                    site.seed ^ (k as u32),
                )
            };
            if let Some((stream, fade_end)) = traced {
                lay_stream(&mut soil, &stream, true, fade_end);
                taken.claim_line(&stream.iter().map(|(q, _)| *q).collect::<Vec<_>>(), 0.045);
                streams.push(stream);
            }
        }
    }
    // Mills: windmills only where attested; in Italy, watermills on rivers and streams, and floating mills on the Po,
    // Adige and Tiber.
    if has_windmills(style) {
        let mut mills: Vec<P2> = Vec::new();
        for _ in 0..120 {
            if mills.len() > (size / 8.0) as usize {
                break;
            }
            let p = frame.at(rng.range(-(half + 2.0), half + 2.0), {
                let (a, b) = around(0.4, 2.6);
                rng.range(a, b)
            });
            let around = [[0.3, 0.0], [-0.3, 0.0], [0.0, 0.3], [0.0, -0.3]]
                .iter()
                .map(|o| ground.metres(add(p, *o)))
                .sum::<f32>()
                / 4.0;
            if (SUBURBS..SUBURBS + 1.0).contains(&outside(p))
                && !taken.taken(p)
                && ground.buildable(land, p, 0.2)
                && ground.metres(p) >= around
                && mills.iter().all(|m| length(sub(*m, p)) > 0.6)
                && villages.iter().all(|v| length(sub(*v, p)) > 0.7)
                && roads.iter().all(|(road, _, _)| away(road, p) > 0.1)
            {
                mills.push(p);
                taken.claim(&ngon(p, 0.07, 8, 0.0));
                windmill(&mut standing, p, unit([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]));
            }
        }
    } else {
        let want = (1 + (size / 6.0) as usize).clamp(1, 3);
        let mut avoid_pts: Vec<P2> = bridge_spans.iter().map(|b| lerp(b[0], b[1], 0.5)).collect();
        avoid_pts.extend(villages.iter().copied());
        let mut avoid_lines: Vec<Vec<P2>> = roads.iter().map(|(r, _, _)| r.clone()).collect();
        avoid_lines.extend(ways.list.iter().map(|w| w.line.clone()));
        avoid_lines.push(outline.clone());
        let placed = river_mills(
            &mut standing,
            &mut soil,
            &mut taken,
            ground,
            land,
            (center, half + 3.0, style),
            &avoid_pts,
            &avoid_lines,
            want,
            &mut rng,
        );
        if placed == 0 {
            stream_mills(
                &mut standing,
                &mut soil,
                &mut taken,
                ground,
                land,
                (style, want.min(2)),
                &streams,
                &avoid_lines,
                &villages,
                &mut rng,
            );
        }
    }

    // The country (`country`): its fields fill the land between the ways, the water, the slopes and what the town
    // built outside its walls, thinning into the wild a way beyond the town and round its villages, with their
    // farmsteads; last, when every way is laid, so that they keep off them all. Their tracks and field paths are
    // laid with the town's own ways.
    {
        let open = |p: P2| land.holds(ground.county(p), p) && outside(p) > 0.25;
        let reach = (half + belt + SUBURBS + 1.3).max(high_t + belt + SUBURBS + 1.9);
        let country = country::Country {
            ground,
            seed: site.seed,
            style,
            heart: center,
            reach,
            axis: turn(frame.inland(0.0)),
            farmed: &farmed,
            open: &open,
            taken: Some(&taken),
            villages: &villages,
            streams: &streams,
            fine: 1.0,
        };
        for track in country::lay(&country, &ways.list, &mut fields, &mut standing) {
            ways.lay_as_is(track.line, track.rank);
        }
    }
    if !streams.is_empty() {
        // Its bridges of its own stone or brick, as its walls are.
        let bridge_stone = stone;
        stream_bridges(&mut standing, ground, &ways.list, &streams, (bridge_stone, town.tiles));
    }

    // The ground in the order it is drawn: the fields, then the town's own over them.
    fields.append(soil);
    Some(finish(ground, standing, fields, ways.drawn))
}

/// Bridges where `crossings` (each line, whether its bridge is roofed, and whether it is a street of the town's own) cross
/// a river within `within` of `center`, of `stone` with `tiles` on a roofed one; `built` holds those already built.
/// With `decks`, each bridge's ends are handed back there (to be drawn as the town's history has it) instead.
#[allow(clippy::too_many_arguments)]
fn bridges(
    standing: &mut Geometry,
    ground: &Ground,
    crossings: &[(Vec<P2>, bool, bool)],
    (center, within): (P2, f32),
    (stone, tiles): (Rgb, Rgb),
    built: &mut Vec<[P2; 2]>,
    (fine, apart): ((f32, f32), f32),
    mut decks: Option<&mut Vec<([P2; 2], bool)>>,
) {
    // Each where a road crosses the river's water as it is drawn, across it from bank to bank: along the road
    // where it crosses near square, otherwise square across the stream. A street of the town's own that meets
    // the water at a slant runs along its bank instead, and has none.
    for (line, covered, street) in crossings {
        let Some(wet) = ground.wet else { break };
        let real: Vec<P2> = line.iter().map(|p| ground.real(*p)).collect();
        for (at, runs, water) in wet.crossings(&real) {
            let mid = ground.local(at);
            let Some(k) = (0..line.len() - 1)
                .min_by(|a, b| away(&line[*a..=*a + 1], mid).total_cmp(&away(&line[*b..=*b + 1], mid)))
            else {
                continue;
            };
            // Out from the crossing each way, as far as the water and its banks reach as drawn (the banks wander
            // up to half the water's half width off the course), onto the land.
            let deck = |way: P2| {
                let span = |hand: f32| {
                    let mut t = 0.0;
                    while t < 1.5 && wet.off_course(ground.real(add(mid, mul(way, hand * t))), 1.0) < 1.05 * water {
                        t += 0.01;
                    }
                    (t < 1.5).then_some(t + 0.04)
                };
                Some((sub(mid, mul(way, span(-1.0)?)), add(mid, mul(way, span(1.0)?))))
            };
            // Square across the stream, at its narrowest (the user, 20 November: bridges "should meet the closest
            // point across the river, diagonal bridges do not make sense"): the roads come to it square
            // (`squared`); a street of the town's own that meets the water at a slant has none.
            let road_way = unit(sub(line[k + 1], line[k]));
            if *street && dot(road_way, runs).abs() > 0.4 {
                continue;
            }
            let Some((a, b)) = deck(across_river(ground, mid, turn(runs), water)) else {
                continue;
            };
            // (From the water's edge as it is drawn: no longer on over a wide grass bank where the town stands back
            // from the river; its street comes down to the water instead.)
            // Ashore at both ends, no longer than the water and its banks are wide (a crossing whose stream runs
            // another way than the water there would lay one along the river); one bridge where roads cross the river
            // close together.
            if ground.shore(a) > 0.0
                && length(sub(b, a)) < 4.0 * water / ground.scale + 0.4
                && ground.shore(b) > 0.0
                && length(sub(mid, center)) < within
                && built.iter().all(|deck| away(deck, mid) > apart)
            {
                built.push([a, b]);
                // (PORTOLAN_BRIDGE_STATS: how far off square to the river as it is drawn each bridge stands.)
                if std::env::var_os("PORTOLAN_BRIDGE_STATS").is_some() {
                    let d = unit(sub(b, a));
                    // The drawn course's way at the crossing, over the water's width either side.
                    let w = water / ground.scale;
                    let probe = |t: f32| {
                        let p = add(mid, mul(turn(d), t));
                        let q = [ground.real(sub(p, mul(d, 3.0 * w))), ground.real(add(p, mul(d, 3.0 * w)))];
                        wet.crossings(&q).first().map(|c| ground.local(c.0))
                    };
                    let local = (|| Some(unit(sub(probe(0.5 * w)?, probe(-0.5 * w)?))))();
                    let wide = (|| Some(unit(sub(probe(2.0 * w)?, probe(-2.0 * w)?))))();
                    let off = |r: Option<P2>| r.map_or(-1.0, |r| dot(d, r).abs().min(1.0).asin().to_degrees());
                    eprintln!(
                        "BRIDGE {:?} off local normal {:.1} deg, off normal over 4 widths {:.1} deg, deck {:.3} water {:.3}",
                        ground.lat_lon(mid),
                        off(local),
                        off(wide),
                        length(sub(b, a)),
                        2.0 * w
                    );
                }
                // Bank to bank, as wide and high as the town's measure (`fine`) has it (or handed back, to draw as the
                // town's history has each).
                if let Some(decks) = decks.as_deref_mut() {
                    decks.push(([a, b], *covered));
                } else {
                    let span = if *covered { Span::Roofed } else { Span::Plain };
                    stretched(standing, a, b, fine, |out, a, b| arched(out, a, b, span, stone, tiles));
                }
            }
        }
    }
}

/// The way straight across a river's water at `mid` (on its course, `near` near square to it, `water` its half width
/// in map pixels) to the closest point of its far bank (the user, 20 November: bridges "should meet the closest point
/// across the river, diagonal bridges do not make sense"): square to the course as it is drawn (its meanders' swing
/// too, as river.gdshader swings them) over the water's width either side, read where lines across it a little up
/// and down stream cross it. (Square to the course's points alone, a bridge over a meander stood askew to the water
/// by up to 50 degrees.)
pub(crate) fn across_river(ground: &Ground, mid: P2, near: P2, water: f32) -> P2 {
    let Some(wet) = ground.wet else { return near };
    let w = water / ground.scale;
    let mut n = unit(near);
    for _ in 0..3 {
        let at = |t: f32| {
            let p = add(mid, mul(turn(n), t));
            let line = [ground.real(sub(p, mul(n, 3.0 * w))), ground.real(add(p, mul(n, 3.0 * w)))];
            wet.crossings(&line)
                .into_iter()
                .map(|c| ground.local(c.0))
                .min_by(|a, b| length(sub(*a, p)).total_cmp(&length(sub(*b, p))))
        };
        let (Some(up), Some(down)) = (at(w), at(-w)) else { break };
        let runs = sub(up, down);
        if length(runs) < 1e-6 {
            break;
        }
        let m = turn(unit(runs));
        n = if dot(m, n) >= 0.0 { m } else { mul(m, -1.0) };
    }
    if dot(n, near) >= 0.0 { n } else { mul(n, -1.0) }
}

/// `line` (in the layout) coming to each river it crosses square, as a road comes to its bridge (`bridges` lays it
/// square across the stream there): the stretch about each crossing is taken out and the road runs instead to the
/// near end of a span square across the water and on from its far end.
pub(crate) fn squared(ground: &Ground, line: &[P2]) -> Vec<P2> {
    let Some(wet) = ground.wet else { return line.to_vec() };
    if line.len() < 2 {
        return line.to_vec();
    }
    let real: Vec<P2> = line.iter().map(|p| ground.real(*p)).collect();
    let path = Line::new(line.to_vec());
    let mut spans: Vec<(f32, f32, P2, P2)> = wet
        .crossings(&real)
        .into_iter()
        .map(|(at, runs, water)| {
            let mid = ground.local(at);
            let a = path.along(mid);
            let n = across_river(ground, mid, turn(runs), water);
            let n = if dot(n, path.at(a).1) >= 0.0 { n } else { mul(n, -1.0) };
            let h = 1.5 * water / ground.scale + 0.06;
            (a - h - 0.2, a + h + 0.2, sub(mid, mul(n, h)), add(mid, mul(n, h)))
        })
        .filter(|(a0, a1, _, _)| *a0 > 0.0 && *a1 < path.length())
        .collect();
    spans.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = Vec::new();
    let (mut k, mut until) = (0, f32::MIN);
    for (a0, a1, p, q) in spans {
        if a0 < until {
            continue;
        }
        while k < line.len() && path.lengths[k] < a0 {
            out.push(line[k]);
            k += 1;
        }
        out.extend([p, q]);
        while k < line.len() && path.lengths[k] <= a1 {
            k += 1;
        }
        until = a1;
    }
    out.extend(&line[k..]);
    out
}

/// A podere's farmhouse (the casa colonica), as the sharecroppers' farms of Tuscany and the hills stood each among
/// its own fields: a house of two storeys under a hipped roof, its dovecote tower rising from its middle; the stable
/// and the hay barn lower against one end; before it the threshing floor (the aia) of beaten earth with the straw
/// stacks; the kitchen garden behind. Its ground runs `way` (0.24) by `back` (0.2) from `at`.
fn podere(
    out: &mut Geometry,
    soil: &mut Geometry,
    at: P2,
    way: P2,
    back: P2,
    rng: &mut Rng,
    clear: &dyn Fn(P2) -> bool,
) {
    let p = |u: f32, v: f32| add(at, add(mul(way, u), mul(back, v)));
    let fr = |u: (f32, f32), v: (f32, f32)| framed(at, way, back, u, v);
    let wall = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.82, 0.96));
    let roof = rgb_of(rng.pick(&TILES));
    soil.lay(&fr((0.0, 0.2), (0.0, 0.1)), &[[1.0, 0.0]], shade(rgb(0.66, 0.57, 0.42), rng.range(0.92, 1.05)), EARTH);
    out.hall(&fr((0.02, 0.14), (0.1, 0.172)), 2.0 * STOREY, wall, PLASTER, STOREY, roof, true);
    out.hall(&fr((0.068, 0.098), (0.12, 0.152)), 2.9 * STOREY, wall, PLASTER, STOREY, shade(roof, 0.95), true);
    out.hall(
        &fr((0.14, 0.205), (0.104, 0.166)),
        1.15 * STOREY,
        shade(wall, 0.9),
        PLASTER,
        STOREY,
        shade(roof, 0.92),
        false,
    );
    haystack(out, p(0.17, 0.045), rng.range(0.9, 1.2));
    if rng.chance(0.6) {
        haystack(out, p(0.2, 0.07), rng.range(0.7, 1.0));
    }
    let garden = fr((0.02, 0.13), (0.178, 0.2));
    let (kind, crop) = rng.pick(&[(VINES, (0.55, 0.46, 0.35)), (SOWN, (0.31, 0.39, 0.2))]);
    soil.field(
        middle(&garden),
        &garden,
        |_| 1.0,
        way[1].atan2(way[0]),
        shade(rgb_of(crop), rng.range(0.9, 1.08)),
        kind,
    );
    // A cypress or an oak by the house, as the Tuscan farms had (and still have).
    let mut trees = rng.trees(0x90de);
    let tree_at = p(-0.015, trees.range(0.05, 0.17));
    if clear(tree_at) {
        out.tree(tree_at, trees.range(0.8, 1.0), trees.pick(&[TREE_CYPRESS, TREE_CYPRESS, TREE_OAK]), trees.unit());
    }
}

/// A Lombard cascina a corte, as the plain's great farms were built round their yards from the end of the fourteenth
/// century: the house of the farmer and his hands along one side; the long barn across the yard, the cattle below and
/// the hay above under its great roof; the stables and sheds closing one end, a dovecote tower at a corner; the yard
/// of beaten earth between them, open on the fourth side, the haystacks outside it. Its ground runs `way` (0.34) by
/// `back` (0.26) from `at`.
fn cascina(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2, back: P2, rng: &mut Rng) {
    let p = |u: f32, v: f32| add(at, add(mul(way, u), mul(back, v)));
    let fr = |u: (f32, f32), v: (f32, f32)| framed(at, way, back, u, v);
    let brick = shade(rgb(0.72, 0.5, 0.38), rng.range(0.9, 1.05));
    let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 0.98));
    let roof = rgb_of(rng.pick(&TILES));
    soil.lay(&fr((0.0, 0.32), (0.0, 0.26)), &[[1.0, 0.0]], shade(rgb(0.64, 0.55, 0.41), rng.range(0.92, 1.05)), EARTH);
    out.hall(&fr((0.02, 0.3), (0.19, 0.25)), 2.0 * STOREY, plaster, PLASTER, STOREY, roof, false);
    out.hall(&fr((0.02, 0.3), (0.01, 0.08)), 2.2 * STOREY, brick, BRICK, STOREY, shade(roof, 0.95), false);
    // The end wing, its ridge running across: its first side along `back`.
    let wing = [p(0.3, 0.08), p(0.3, 0.19), p(0.245, 0.19), p(0.245, 0.08)];
    out.hall(&wing, 1.2 * STOREY, brick, BRICK, STOREY, shade(roof, 0.9), false);
    if rng.chance(0.5) {
        out.hall(&fr((0.02, 0.055), (0.2, 0.235)), 3.2 * STOREY, brick, BRICK, STOREY, roof, true);
    }
    haystack(out, p(-0.03, 0.05), rng.range(1.0, 1.3));
    haystack(out, p(-0.035, 0.11), rng.range(0.9, 1.2));
    well(out, p(0.15, 0.135));
    // Its kitchen garden behind the yard.
    let garden = fr((0.04, 0.19), (0.275, 0.316));
    let (kind, crop) = rng.pick(&[(SOWN, (0.31, 0.39, 0.2)), (VINES, (0.55, 0.46, 0.35)), (SOWN, (0.5, 0.41, 0.32))]);
    soil.field(
        middle(&garden),
        &garden,
        |_| 1.0,
        way[1].atan2(way[0]) + PI / 2.0,
        shade(rgb_of(crop), rng.range(0.9, 1.08)),
        kind,
    );
    // A tree or two by the garden: walnuts, a poplar.
    let mut trees = rng.trees(0xca51);
    for u in [0.05, 0.21] {
        if trees.chance(0.8) {
            out.tree(
                p(u, 0.3),
                trees.range(0.8, 1.05),
                trees.pick(&[TREE_WALNUT, TREE_WALNUT, TREE_POPLAR]),
                trees.unit(),
            );
        }
    }
}

/// A town built: onto the map, at the size it is drawn. Each thing that stands stands on the highest ground under it
/// (its foot moved there; city.gdshader carries its walls down to the ground under its lower corners, so nothing is
/// buried in a hillside).
fn finish(ground: &Ground, standing: Geometry, soil: Geometry, roads: Geometry) -> City {
    finish_all(ground, (standing, Geometry::default(), Geometry::default()), soil, roads)
}

/// The same, with what stands near and far (`City::near`, `City::far`).
fn finish_all(
    ground: &Ground,
    (mut standing, mut near, mut far): (Geometry, Geometry, Geometry),
    mut soil: Geometry,
    mut roads: Geometry,
) -> City {
    for stands in [&mut standing, &mut near, &mut far] {
        let mut highest: HashMap<(u32, u32), (f32, P2)> = HashMap::new();
        for (p, foot) in stands.positions.iter().zip(&stands.feet) {
            if p[1] == 0.0 {
                let metres = ground.raised([p[0], p[2]]);
                let top =
                    highest.entry((foot[0].to_bits(), foot[1].to_bits())).or_insert((f32::MIN, [foot[0], foot[1]]));
                if metres > top.0 {
                    *top = (metres, [p[0], p[2]]);
                }
            }
        }
        for foot in &mut stands.feet {
            if let Some((_, at)) = highest.get(&(foot[0].to_bits(), foot[1].to_bits())) {
                (foot[0], foot[1]) = (at[0], at[1]);
            }
        }
        for foot in &mut stands.feet {
            let at = ground.real([foot[0], foot[1]]);
            (foot[0], foot[1], foot[2]) = (at[0], at[1], foot[2] / ground.scale);
        }
    }
    for p in standing
        .positions
        .iter_mut()
        .chain(near.positions.iter_mut())
        .chain(far.positions.iter_mut())
        .chain(soil.positions.iter_mut())
        .chain(roads.positions.iter_mut())
    {
        let at = ground.real([p[0], p[2]]);
        *p = [at[0], p[1] * ground.scale, at[1]];
    }
    // How far each way's edge lies from its middle, on the map.
    for uv in &mut roads.uvs {
        uv[0] *= ground.scale;
    }
    // Its trees on the map, none in the water.
    let mut trees: Vec<Tree> = std::mem::take(&mut standing.trees);
    trees.append(&mut near.trees);
    far.trees.clear();
    trees.append(&mut soil.trees);
    trees.append(&mut roads.trees);
    let trees = trees
        .into_iter()
        .filter(|t| ground.shore(t.at) > 0.02 && !ground.river(t.at))
        .map(|t| Tree { at: ground.real(t.at), size: t.size * TREE_SIZE * ground.scale, ..t })
        .collect();
    City { standing, near, far, ground: soil, trees, roads }
}

fn rgb_of(c: (f32, f32, f32)) -> Rgb {
    rgb(c.0, c.1, c.2)
}

/// A hull as built: where it floats, the way it heads, and at each of its stations from stern to bow how far
/// along it is, its half beam there and its gunwale's height.
struct Hull {
    at: P2,
    way: P2,
    side: P2,
    stations: Vec<(f32, f32, f32)>,
}

impl Hull {
    /// A point of the hull: `along` it from its middle, `across` to one hand, `y` up.
    fn point(&self, along: f32, across: f32, y: f32) -> P3 {
        up(add(self.at, add(mul(self.way, along), mul(self.side, across))), y)
    }

    /// The gunwale at station `k` on one hand, `wide` times as far out, at `y`.
    fn rail(&self, k: usize, hand: f32, wide: f32, y: f32) -> P3 {
        let (along, beam, _) = self.stations[k];
        self.point(along, hand * beam * wide, y)
    }

    /// A deckhouse (a castle) over the stations `from..=to`, from `low` to `high`, `wide` times the hull's beam.
    #[allow(clippy::too_many_arguments)]
    fn castle(&self, out: &mut Geometry, from: usize, to: usize, low: f32, high: f32, wide: f32, wood: Rgb) {
        let flat = |p: P3| [p[0], p[2]];
        let mut outline: Vec<P2> = (from..=to).map(|k| flat(self.rail(k, -1.0, wide, 0.0))).collect();
        outline.extend((from..=to).rev().map(|k| flat(self.rail(k, 1.0, wide, 0.0))));
        out.walls(self.at, &outline, low, high, wood, WOOD, (BAY, STOREY, 0.0), 0.85);
        out.top(self.at, &outline, high * 0.94 + low * 0.06, rgb(0.62, 0.52, 0.38), PLAIN);
    }

    /// A mast `along` the hull, from `low` to `tall`.
    fn mast(&self, out: &mut Geometry, along: f32, low: f32, tall: f32, thick: f32) {
        let p = self.point(along, 0.0, 0.0);
        let pole = ngon([p[0], p[2]], thick, 4, 0.0);
        out.walls(self.at, &pole, low, tall, rgb(0.3, 0.22, 0.15), PLAIN, (BAY, STOREY, 0.0), 1.0);
    }

    /// A spar from `a` to `b`, `thick`: a ribbon seen from above and a blade seen from the side.
    fn spar(&self, out: &mut Geometry, a: P3, b: P3, thick: f32, color: Rgb) {
        let run = unit([b[0] - a[0], b[2] - a[2]]);
        let across = mul(turn(run), thick);
        let shift = |p: P3, by: P2, y: f32| [p[0] + by[0], p[1] + y, p[2] + by[1]];
        out.face(
            &[
                shift(a, across, 0.0),
                shift(b, across, 0.0),
                shift(b, mul(across, -1.0), 0.0),
                shift(a, mul(across, -1.0), 0.0),
            ],
            &[[0.0, 0.0]],
            self.at,
            [0.0, 1.0, 0.0],
            &[color],
            PLAIN,
        );
        out.face(
            &[
                shift(a, [0.0, 0.0], -thick),
                shift(b, [0.0, 0.0], -thick),
                shift(b, [0.0, 0.0], thick),
                shift(a, [0.0, 0.0], thick),
            ],
            &[[0.0, 0.0]],
            self.at,
            [across[0], 0.0, across[1]],
            &[shade(color, 0.85)],
            PLAIN,
        );
    }

    /// A square sail on the mast `along` the hull, its yard `half` wide each way at `high`: set (bellied before
    /// the wind, down to `low`) or furled on its yard.
    fn square_sail(&self, out: &mut Geometry, along: f32, half: f32, low: f32, high: f32, set: bool) {
        let cloth = rgb(0.9, 0.86, 0.74);
        let yard = rgb(0.3, 0.22, 0.15);
        let ahead = 0.04 * half + 0.004;
        self.spar(
            out,
            self.point(along + ahead, -half, high),
            self.point(along + ahead, half, high),
            0.006 + 0.01 * half,
            yard,
        );
        if !set {
            let roll = 0.012 + 0.03 * half;
            self.spar(
                out,
                self.point(along + ahead, -half * 0.92, high - roll),
                self.point(along + ahead, half * 0.92, high - roll),
                roll * 0.7,
                cloth,
            );
            return;
        }
        let belly = half * 0.5;
        let column = |b: f32, y: f32, full: f32| {
            let out_by = belly * full * (1.0 - b * b);
            self.point(along + ahead + out_by, b * half * (0.9 + 0.1 * full), y)
        };
        let across = [-1.0f32, -0.4, 0.4, 1.0];
        let mid = (low + high) / 2.0;
        for (y0, y1, f0, f1) in [(low, mid, 0.85, 1.0), (mid, high, 1.0, 0.25)] {
            for (k, pair) in across.windows(2).enumerate() {
                let tone = [0.86, 1.0, 0.9][k];
                out.face(
                    &[
                        column(pair[0], y0, f0),
                        column(pair[1], y0, f0),
                        column(pair[1], y1, f1),
                        column(pair[0], y1, f1),
                    ],
                    &[[0.0, 0.0]],
                    self.at,
                    [self.way[0], 0.25, self.way[1]],
                    &[shade(cloth, tone * 0.93), shade(cloth, tone * 0.93), shade(cloth, tone), shade(cloth, tone)],
                    PLAIN,
                );
            }
        }
    }

    /// A lateen sail on the mast `along` the hull: its long yard slanting from low ahead to `high` astern, `long`
    /// in all; set, or furled on its yard.
    fn lateen(&self, out: &mut Geometry, along: f32, long: f32, low: f32, high: f32, set: bool) {
        let cloth = rgb(0.88, 0.83, 0.7);
        let (fore, aft) =
            (self.point(along + long * 0.45, 0.02 * long, low), self.point(along - long * 0.5, 0.05 * long, high));
        self.spar(out, fore, aft, 0.004 + 0.012 * long, rgb(0.3, 0.22, 0.15));
        if set {
            let clew = self.point(along - long * 0.42, 0.22 * long, low * 0.9);
            out.face(
                &[fore, aft, clew],
                &[[0.0, 0.0]],
                self.at,
                [self.side[0], 0.3, self.side[1]],
                &[shade(cloth, 0.92), cloth, shade(cloth, 0.84)],
                PLAIN,
            );
        } else {
            let drop = 0.03 * long + 0.006;
            let under = |p: P3| [p[0], p[1] - drop, p[2]];
            self.spar(out, under(fore), under(aft), drop * 0.6, cloth);
        }
    }

    /// A pennant streaming from `along` the hull at `y`.
    fn pennant(&self, out: &mut Geometry, along: f32, y: f32, long: f32, color: Rgb) {
        out.face(
            &[
                self.point(along, 0.0, y),
                self.point(along, 0.0, y - 0.22 * long),
                self.point(along - long, 0.3 * long, y - 0.08 * long),
            ],
            &[[0.0, 0.0]],
            self.at,
            [self.side[0], 0.2, self.side[1]],
            &[color, color, shade(color, 0.8)],
            PLAIN,
        );
    }
}

/// A hull floating at `at`, heading `way`: `long`, `beam` across, its sides `free` above the water amidships and
/// rising toward the bow and the stern by `lift` (bow, stern) times that; `full` is how broad its stern stays.
/// Tarred below, bare wood above, its deck inside its rails.
#[allow(clippy::too_many_arguments)]
fn hull(
    out: &mut Geometry,
    at: P2,
    way: P2,
    long: f32,
    beam: f32,
    free: f32,
    lift: (f32, f32),
    full: f32,
    tone: f32,
) -> Hull {
    let count = 8;
    let stations: Vec<(f32, f32, f32)> = (0..=count)
        .map(|k| {
            let x = k as f32 / count as f32 - 0.5;
            let wide = if x < 0.0 { 1.0 - (1.0 - full) * (-x * 2.0).powi(3) } else { 1.0 - (x * 2.0).powf(2.4) };
            let rise = if x < 0.0 { lift.1 * (-x * 2.0).powi(2) } else { lift.0 * (x * 2.0).powi(2) };
            (x * long, 0.5 * beam * wide.max(0.05), free * (1.0 + rise))
        })
        .collect();
    let hull = Hull { at, way, side: turn(way), stations };
    let (tar, wood) = (rgb(0.15, 0.11, 0.08), shade(rgb(0.42, 0.3, 0.2), tone));
    let planks = rgb(0.62, 0.52, 0.38);
    for k in 0..count {
        let (g0, g1) = (hull.stations[k].2, hull.stations[k + 1].2);
        let u = |k: usize| hull.stations[k].0 / BAY;
        for hand in [-1.0f32, 1.0] {
            out.face(
                &[
                    hull.rail(k, hand, 0.7, -0.012),
                    hull.rail(k + 1, hand, 0.7, -0.012),
                    hull.rail(k + 1, hand, 1.0, g1),
                    hull.rail(k, hand, 1.0, g0),
                ],
                &[[u(k), 0.0], [u(k + 1), 0.0], [u(k + 1), 1.0], [u(k), 1.0]],
                at,
                [hull.side[0] * hand, 0.3, hull.side[1] * hand],
                &[tar, tar, wood, wood],
                WOOD,
            );
        }
        out.face(
            &[
                hull.rail(k, -1.0, 0.9, g0 * 0.78),
                hull.rail(k + 1, -1.0, 0.9, g1 * 0.78),
                hull.rail(k + 1, 1.0, 0.9, g1 * 0.78),
                hull.rail(k, 1.0, 0.9, g0 * 0.78),
            ],
            &[[0.0, 0.0]],
            at,
            [0.0, 1.0, 0.0],
            &[planks],
            PLAIN,
        );
    }
    let stern = hull.stations[0].2;
    out.face(
        &[
            hull.rail(0, -1.0, 0.7, -0.012),
            hull.rail(0, 1.0, 0.7, -0.012),
            hull.rail(0, 1.0, 1.0, stern),
            hull.rail(0, -1.0, 1.0, stern),
        ],
        &[[0.0, 0.0], [3.0, 0.0], [3.0, 1.0], [0.0, 1.0]],
        at,
        [-way[0], 0.2, -way[1]],
        &[tar, tar, wood, wood],
        WOOD,
    );
    hull
}

/// A carrack: a round ship with castles fore and aft, three masts (square sails on the fore and the main, with a
/// top on the main; a lateen on the mizzen), a bowsprit and her colors; under sail, or at anchor with her sails
/// furled on their yards.
fn carrack(out: &mut Geometry, at: P2, way: P2, long: f32, set: bool, colors: Rgb, rng: &mut Rng) {
    let free = long * 0.12;
    let ship = hull(out, at, way, long, long * 0.3, free, (0.55, 0.75), 0.62, rng.range(0.85, 1.15));
    let wood = shade(rgb(0.4, 0.29, 0.2), rng.range(0.9, 1.1));
    let aft = ship.stations[0].2;
    ship.castle(out, 0, 3, free * 0.78, aft + long * 0.05, 1.0, wood);
    ship.castle(out, 0, 2, aft + long * 0.05, aft + long * 0.1, 0.92, wood);
    let bow = ship.stations[7].2;
    ship.castle(out, 6, 8, bow * 0.8, bow + long * 0.06, 1.25, wood);
    ship.mast(out, long * 0.03, free * 0.78, long * 0.95, long * 0.013);
    ship.mast(out, long * 0.3, bow, long * 0.62, long * 0.01);
    ship.mast(out, -long * 0.34, aft, long * 0.56, long * 0.009);
    ship.square_sail(out, long * 0.03, long * 0.27, long * 0.3, long * 0.78, set);
    ship.square_sail(out, long * 0.3, long * 0.17, long * 0.27, long * 0.53, set);
    ship.lateen(out, -long * 0.34, long * 0.42, long * 0.26, long * 0.52, set);
    // The top on the main mast, the bowsprit, and her colors.
    let top = ship.point(long * 0.03, 0.0, 0.0);
    out.prism(at, &ngon([top[0], top[2]], long * 0.032, 6, 0.0), long * 0.82, long * 0.86, wood, WOOD);
    ship.spar(
        out,
        ship.point(long * 0.46, 0.0, bow),
        ship.point(long * 0.7, 0.0, bow + long * 0.13),
        long * 0.008,
        rgb(0.3, 0.22, 0.15),
    );
    ship.pennant(out, long * 0.03, long * 0.97, long * 0.16, colors);
    ship.pennant(out, -long * 0.34, long * 0.58, long * 0.1, rgb(0.9, 0.87, 0.78));
}

/// A galley: long, low and narrow, a spur at her bow, an awning over her stern, one mast with a lateen sail (set,
/// or furled on its long yard), her oars out if she is under way.
#[allow(clippy::too_many_arguments)]
fn galley(out: &mut Geometry, at: P2, way: P2, long: f32, oars: bool, set: bool, colors: Rgb, rng: &mut Rng) {
    let free = long * 0.055;
    let ship = hull(out, at, way, long, long * 0.15, free, (0.5, 1.3), 0.5, rng.range(0.85, 1.15));
    let rail = ship.stations[8].2;
    ship.spar(
        out,
        ship.point(long * 0.48, 0.0, rail),
        ship.point(long * 0.62, 0.0, rail * 0.7),
        long * 0.006,
        rgb(0.3, 0.22, 0.15),
    );
    // The awning over the stern: cloth over a ridge.
    let (a, b) = (1usize, 2usize);
    let high = ship.stations[0].2 + long * 0.035;
    let ridge = |k: usize| ship.point(ship.stations[k].0, 0.0, high + long * 0.03);
    for hand in [-1.0f32, 1.0] {
        out.face(
            &[ship.rail(a - 1, hand, 1.0, high), ship.rail(b, hand, 1.0, high), ridge(b), ridge(a - 1)],
            &[[0.0, 0.0]],
            at,
            [ship.side[0] * hand, 1.0, ship.side[1] * hand],
            &[shade(colors, 0.8), shade(colors, 0.8), colors, colors],
            PLAIN,
        );
    }
    ship.mast(out, long * 0.1, free * 0.78, long * 0.46, long * 0.008);
    ship.lateen(out, long * 0.1, long * 0.7, long * 0.14, long * 0.5, set);
    ship.pennant(out, long * 0.1, long * 0.48, long * 0.1, colors);
    if oars {
        let blade = rgb(0.6, 0.5, 0.36);
        for k in 0..11 {
            let along = long * (-0.28 + 0.056 * k as f32);
            for hand in [-1.0f32, 1.0] {
                let (inboard, outboard) = (
                    ship.point(along, hand * long * 0.07, free),
                    ship.point(along - long * 0.03, hand * long * 0.2, -0.004),
                );
                ship.spar(out, inboard, outboard, long * 0.004, blade);
            }
        }
    }
}

/// A boat: open, with one short mast if she has a `sail` (set if true, furled if false).
fn boat(out: &mut Geometry, at: P2, way: P2, long: f32, sail: Option<bool>, rng: &mut Rng) {
    let free = long * 0.1;
    let ship = hull(out, at, way, long, long * 0.34, free, (0.5, 0.25), 0.72, rng.range(0.8, 1.2));
    if let Some(set) = sail {
        ship.mast(out, long * 0.08, free * 0.78, long * 0.62, long * 0.012);
        ship.lateen(out, long * 0.08, long * 0.85, long * 0.22, long * 0.66, set);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 64;
    const H: usize = 64;

    /// A flat map of county 1 with the sea south of row `shore`.
    fn coast(shore: f32) -> (Vec<u8>, Vec<u8>, HeightField) {
        let mut ids = Vec::new();
        let mut field = Vec::new();
        for y in 0..H {
            for _ in 0..W {
                let d = shore - (y as f32 + 0.5);
                let county: u16 = if d > 0.0 { 1 } else { 0 };
                ids.extend(county.to_le_bytes());
                field.push((128.0 + 8.0 * d).clamp(0.0, 255.0) as u8);
            }
        }
        (ids, field, HeightField { width: W, height: H, cell: 1.0, metres: vec![40; W * H] })
    }

    fn ground<'a>(parts: &'a (Vec<u8>, Vec<u8>, HeightField)) -> Ground<'a> {
        Ground {
            width: W,
            height: H,
            ids: &parts.0,
            coast: &parts.1,
            zero: 128.0,
            steps: 8.0,
            heights: &parts.2,
            relief: &parts.2,
            anchor: [32.0, 39.6],
            scale: 1.0,
            wet: None,
        }
    }

    #[test]
    fn a_port_is_built_along_its_shore_with_its_houses_on_the_land_and_its_ships_on_the_water() {
        let parts = coast(40.0);
        let site = Site {
            at: [32.0, 39.6],
            county: 1,
            pop: 60_000,
            seed: 11,
            walls: 2,
            links: vec![],
            roads: vec![],
            near: vec![],
            style: LIGURIAN,
            special: 0,
            haven: 0,
            is_town: false,
            circle: 0.0,
            evidence: 0,
        };
        let built = city(&ground(&parts), &site).expect("a city by the sea");
        let g = &built.standing;
        assert!(g.indices.len() > 10_000, "{} indices", g.indices.len());
        assert_eq!(g.positions.len(), g.feet.len());
        // Plaster stands on the land, behind the waterfront; sails are on the water.
        // (A smaller port's houses within its walls are drawn as an inland town's: `near`.)
        let mut houses = 0;
        for h in [g, &built.near] {
            let plaster = (0..h.feet.len()).filter(|&k| h.colors[k][3] == PLASTER);
            houses += plaster.clone().count();
            for k in plaster {
                assert!(h.feet[k][1] < 40.0 - WATERFRONT + 0.05, "a house at {:?} is in the water", h.feet[k]);
            }
        }
        assert!(houses > 2000, "{houses} plaster vertices");
        assert!((0..g.feet.len()).any(|k| g.feet[k][1] > 40.5), "no ship rides in the roadstead");
        assert!(!built.ground.indices.is_empty());
        // The same city again.
        let again = city(&ground(&parts), &site).unwrap();
        assert_eq!(again.standing.positions, built.standing.positions);
    }

    #[test]
    fn two_towns_never_hold_the_same_ground() {
        let site = |at: [f32; 2], county: u16, pop: u32| Site {
            at,
            county,
            pop,
            seed: 1,
            walls: 2,
            links: vec![],
            roads: vec![],
            near: vec![],
            style: LIGURIAN,
            special: 0,
            haven: 0,
            is_town: false,
            circle: 0.0,
            evidence: 0,
        };
        let (a, b) = (site([10.0, 10.0], 1, 60_000), site([30.0, 10.0], 2, 15_000));
        let mut near = HashSet::new();
        for i in -10..200 {
            for j in 0..100 {
                near.insert((i, j));
            }
        }
        fn land<'a>(me: &'a Site, other: &Site, near: &HashSet<(i32, i32)>) -> Land<'a> {
            Land {
                site: me,
                home: me.at,
                pull: pull(me.pop as f32),
                walled: walled_radius(me.pop as f32, !me.is_town),
                circle: 0.0,
                others: Vec::new(),
                shares: vec![Share { county: other.county, seat: other.at, pull: pull(other.pop as f32) }],
                near: near.clone(),
            }
        }
        let (of_a, of_b) = (land(&a, &b, &near), land(&b, &a, &near));
        // The border halfway; the greater town holds past it along the road, up to where the two would meet.
        let county = |p: P2| if p[0] < 20.0 { 1 } else { 2 };
        let mut held_by_a_in_b = false;
        for k in 0..400 {
            let p = [5.0 + k as f32 * 0.075, 10.0 + (k % 7) as f32 * 0.3];
            let (ha, hb) = (of_a.holds(county(p), p), of_b.holds(county(p), p));
            assert!(ha != hb, "at {p:?} A holds {ha}, B holds {hb}");
            held_by_a_in_b |= ha && county(p) == 2;
        }
        assert!(held_by_a_in_b, "the greater town's suburbs never cross the border");
    }

    #[test]
    fn a_house_on_a_slope_stands_on_its_highest_corner() {
        let (ids, coast, _) = coast(40.0);
        let metres: Vec<i16> = (0..W * H).map(|i| (10 * (i % W)) as i16).collect();
        let parts = (ids, coast, HeightField { width: W, height: H, cell: 1.0, metres });
        let mut standing = Geometry::default();
        standing.hall(
            &[[30.0, 20.0], [31.0, 20.0], [31.0, 21.0], [30.0, 21.0]],
            0.1,
            rgb(0.8, 0.6, 0.5),
            PLASTER,
            STOREY,
            rgb(0.6, 0.3, 0.2),
            false,
        );
        let built = finish(&ground(&parts), standing, Geometry::default(), Geometry::default());
        // The ground rises eastward: every part of it stands on its east side.
        assert!(
            built.standing.feet.iter().all(|foot| (foot[0] - 31.0).abs() < 1e-4),
            "{:?}",
            &built.standing.feet[..4]
        );
    }

    #[test]
    fn venice_stands_on_its_lagoon() {
        let parts = coast(40.0);
        let site = Site {
            at: [32.0, 50.0],
            county: 1,
            pop: 230_000,
            seed: 7,
            walls: 0,
            links: vec![],
            roads: vec![],
            near: vec![],
            style: VENETIAN,
            special: VENICE,
            haven: 0,
            is_town: false,
            circle: 0.0,
            evidence: 0,
        };
        let built = city(&ground(&parts), &site).expect("Venice");
        // (Its houses are drawn each up close: `near`, P-60.)
        let g = &built.near;
        let plaster: Vec<usize> = (0..g.feet.len()).filter(|&k| g.colors[k][3] == PLASTER).collect();
        assert!(plaster.len() > 2000, "{} plaster vertices", plaster.len());
        // Its houses stand on its islands off the mainland's shore, and in Mestre on the mainland.
        let afloat = plaster.iter().filter(|&&k| g.feet[k][1] > 40.3).count();
        let ashore = plaster.iter().filter(|&&k| g.feet[k][1] < 39.7).count();
        assert!(afloat > 1000 && ashore > 100, "{afloat} on the islands, {ashore} on the mainland");
        assert!(!built.ground.indices.is_empty());
    }

    #[test]
    fn every_town_of_their_rank_has_its_palace_and_its_cathedral() {
        // A town of 20,000 people has its commune's palace, of 30,000 a cathedral (`inland::town`): always, even
        // where a river runs close past its heart and hems its old town in (Asti's had none, 29 November).
        let parts = coast(60.0);
        for (offset, pop, seed) in [
            (None, 32_000, 3),
            (None, 61_100, 258),
            (None, 120_000, 5),
            (None, 315_800, 2638),
            (Some(0.45), 31_000, 7),
            (Some(0.45), 61_100, 258),
            (Some(0.6), 61_100, 11),
            (Some(0.6), 93_600, 572),
            (Some(0.8), 100_500, 4354),
            (Some(1.0), 160_200, 1281),
            (Some(0.35), 45_000, 21),
        ] {
            let wet;
            let ground = match offset {
                Some(dx) => {
                    let (x, half) = (32.0 + dx, 0.06);
                    // A river bending past the seat, so the town's heart is hemmed in on one side.
                    let points: Vec<[f32; 2]> =
                        (0..=128).map(|k| [x + 0.3 * (k as f32 * 0.05).sin(), k as f32 * 0.5]).collect();
                    let n = points.len();
                    let band = crate::rivers::RiverBand {
                        points,
                        reach: vec![1.3 * half; n],
                        push: vec![[1.0, 0.0]; n],
                        phase: vec![0.0; n],
                        swing: vec![0.0; n],
                        half: vec![half; n],
                    };
                    wet = Wet::new(vec![band], [0.0, 0.0], [64.0, 64.0]);
                    Ground { wet: Some(&wet), ..ground(&parts) }
                }
                None => ground(&parts),
            };
            let site = Site {
                at: [32.0, 30.0],
                county: 1,
                pop,
                seed,
                walls: 2,
                links: vec![],
                roads: vec![],
                near: vec![],
                style: LOMBARD,
                special: 0,
                haven: 0,
                is_town: false,
                circle: 0.0,
                evidence: 0,
            };
            city(&ground, &site).expect("a town");
            let built = inland::BUILT.with(|b| b.borrow().clone());
            assert!(built.contains(&Kind::Palace), "{pop} people (river {offset:?}) and no palace: {built:?}");
            assert!(built.contains(&Kind::Cathedral), "{pop} people (river {offset:?}) and no cathedral: {built:?}");
        }
    }

    #[test]
    fn a_river_through_a_town_is_crossed_on_bridges_from_bank_to_bank() {
        let parts = coast(60.0);
        // A river running south past the seat, straight (no meanders), its water 0.06 map pixels from its course.
        let (x, half) = (33.0, 0.06);
        let points: Vec<[f32; 2]> = (0..=128).map(|k| [x, k as f32 * 0.5]).collect();
        let n = points.len();
        let band = crate::rivers::RiverBand {
            points,
            reach: vec![1.3 * half; n],
            push: vec![[1.0, 0.0]; n],
            phase: vec![0.0; n],
            swing: vec![0.0; n],
            half: vec![half; n],
        };
        let wet = Wet::new(vec![band], [0.0, 0.0], [64.0, 64.0]);
        let ground = Ground { wet: Some(&wet), ..ground(&parts) };
        let site = Site {
            at: [32.0, 30.0],
            county: 1,
            pop: 60_000,
            seed: 21,
            walls: 2,
            links: vec![],
            roads: vec![],
            near: vec![],
            style: LOMBARD,
            special: 0,
            haven: 0,
            is_town: false,
            circle: 0.0,
            evidence: 0,
        };
        let built = city(&ground, &site).expect("a town on its river");
        let g = &built.standing;
        // Its bridges: piers in the stream (stone, their cutwaters from below the water to 0.026), decks (stone, their
        // top at 0.042)
        // out past both its banks and no further than a short way onto the land.
        // (An inland town's bridges drawn BRIDGES high.)
        let high = inland::BRIDGES.1;
        let stone = |k: usize, y: f32| g.colors[k][3] == STONE && (g.positions[k][1] - y).abs() < 1e-4;
        let piers = (0..g.positions.len()).filter(|&k| stone(k, 0.026 * high) && (g.positions[k][0] - x).abs() < half);
        assert!(piers.count() > 0, "no bridge stands in the river");
        let ashore = |side: f32| {
            (0..g.positions.len()).any(|k| {
                let off = (g.positions[k][0] - x) * side;
                stone(k, 0.042 * high) && off > 1.5 * half && off < 0.4
            })
        };
        assert!(ashore(1.0) && ashore(-1.0), "a bridge stops short of a bank");
        // Each square across the stream (the user, 20 November: "diagonal bridges do not make sense"): its piers in
        // the water all in one line across it, none further along the river than a pier is wide.
        let mut piers: Vec<f32> = (0..g.positions.len())
            .filter(|&k| stone(k, 0.026 * high) && (g.positions[k][0] - x).abs() < half)
            .map(|k| g.positions[k][2])
            .collect();
        piers.sort_by(f32::total_cmp);
        for one in piers.chunk_by(|a, b| b - a < 0.2) {
            let span = one[one.len() - 1] - one[0];
            assert!(span < 0.1, "a bridge crosses the river at a slant ({span} along it)");
        }
        // No house stands in the river; the town grows across it at its bridge, the bridgehead built up too.
        let plaster: Vec<usize> = (0..g.feet.len()).filter(|&k| g.colors[k][3] == PLASTER).collect();
        for &k in &plaster {
            assert!((g.feet[k][0] - x).abs() > half, "a house at {:?} is in the river", g.feet[k]);
        }
        // Its houses within its walls (drawn up close, and as their runs from afar) too.
        for h in [&built.near, &built.far] {
            assert!(!h.positions.is_empty(), "no houses within the walls");
            for k in (0..h.feet.len()).filter(|&k| h.colors[k][3] == PLASTER) {
                assert!((h.feet[k][0] - x).abs() > half, "a house at {:?} is in the river", h.feet[k]);
            }
        }
        let across = plaster.iter().filter(|&&k| g.feet[k][0] > x + half && g.feet[k][0] < x + 1.5).count();
        assert!(across > 200, "{across} plaster vertices across the river");
        // Both banks built up alike, one town (the user, 20 November: "Since both sides are the same city, they
        // should be equally developed").
        let near = plaster.iter().filter(|&&k| g.feet[k][0] < x - half && g.feet[k][0] > x - 1.5).count();
        assert!(across * 2 > near, "{across} plaster vertices across the river, {near} on the near bank");
        // One circuit of walls round both banks: it goes over the river on its arches (their piers' tops a little
        // over their spring), at both ends, with its water gate's portcullis over the channel (drawn WALLED_HIGH as high).
        let spring = inland::SPRING * WALLED_HIGH;
        let arches: Vec<usize> = (0..g.positions.len())
            .filter(|&k| stone(k, spring + 0.015 * WALLED_HIGH) && (g.positions[k][0] - x).abs() < half)
            .collect();
        assert!(!arches.is_empty(), "the walls stop at the river instead of going over it");
        let ends = arches.iter().map(|&k| g.positions[k][2]);
        let (first, last) = ends.clone().fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(z), b.max(z)));
        assert!(last - first > 1.0, "the walls go over the river at one end only ({first} to {last})");
        let portcullis = (0..g.positions.len()).any(|k| {
            let y = g.positions[k][1];
            g.colors[k][3] == PLAIN
                && (g.positions[k][0] - x).abs() < half
                && y > spring
                && y < spring + 0.09 * WALLED_HIGH
        });
        assert!(portcullis, "no water gate where the walls go over the river");
    }

    #[test]
    fn a_great_town_spreads_wider_than_a_small_one() {
        let parts = coast(60.0);
        let reach = |pop: u32| {
            let site = Site {
                at: [32.0, 30.0],
                county: 1,
                pop,
                seed: 5,
                walls: 2,
                links: vec![],
                roads: vec![],
                near: vec![],
                style: LOMBARD,
                special: 0,
                haven: 0,
                is_town: false,
                circle: 0.0,
                evidence: 0,
            };
            let built = city(&ground(&parts), &site).expect("a town");
            let g = &built.standing;
            let far: Vec<f32> = (0..g.feet.len())
                .filter(|&k| g.colors[k][3] == PLASTER)
                .map(|k| length(sub([g.feet[k][0], g.feet[k][1]], site.at)))
                .collect();
            // How far out its houses stand on the whole (a small town's are its old town and its villages, few
            // between, so the middle one of them falls on either side by chance).
            far.iter().sum::<f32>() / far.len() as f32
        };
        let (small, great) = (reach(12_000), reach(250_000));
        assert!(great > 2.0 * small, "the great town reaches {great}, the small one {small}");
    }

    #[test]
    fn a_town_on_a_slope_levels_the_ground_it_built_on() {
        let (ids, coast_field, _) = coast(60.0);
        // The ground rises eastward, 10 m a map pixel.
        let metres: Vec<i16> = (0..W * H).map(|i| (10 * (i % W)) as i16).collect();
        let parts = (ids, coast_field, HeightField { width: W, height: H, cell: 1.0, metres });
        let site = Site {
            at: [32.0, 30.0],
            county: 1,
            pop: 60_000,
            seed: 11,
            walls: 2,
            links: vec![],
            roads: vec![],
            near: vec![],
            style: LOMBARD,
            special: 0,
            haven: 0,
            is_town: false,
            circle: 0.0,
            evidence: 0,
        };
        let ground = ground(&parts);
        let built = city(&ground, &site).expect("a town");
        let flat = crate::flats::flat(&ground, &built, false, false).expect("its level ground");
        let mut flats = crate::flats::Flats::new([0.0, 0.0], [64.0, 64.0]);
        flats.merge(&flat);
        // Its middle, level: the same height a little east and west of its seat.
        let (west, east) = (
            flats.apply(31.0, 30.0, ground.relief.surface_at(31.0, 30.0)),
            flats.apply(33.0, 30.0, ground.relief.surface_at(33.0, 30.0)),
        );
        assert!((west - east).abs() < 1.0, "{west} m in the west of it, {east} in the east");
        // At about the mean of the ground under it, and the land far off as it was.
        assert!((west - 320.0).abs() < 40.0, "{west}");
        assert!((flats.apply(5.0, 30.0, 50.0) - 50.0).abs() < 1e-3);
    }

    #[test]
    fn a_seat_far_from_the_water_is_built_inland_with_its_walls_all_around() {
        let parts = coast(60.0);
        let site = Site {
            at: [32.0, 30.0],
            county: 1,
            pop: 60_000,
            seed: 11,
            walls: 2,
            links: vec![],
            roads: vec![],
            near: vec![],
            style: LIGURIAN,
            special: 0,
            haven: 0,
            is_town: false,
            circle: 0.0,
            evidence: 0,
        };
        let built = city(&ground(&parts), &site).expect("a town inland");
        let g = &built.standing;
        let plaster = (0..g.feet.len()).filter(|&k| g.colors[k][3] == PLASTER);
        assert!(plaster.clone().count() > 2000);
        // Its houses stand around its seat, on both sides of it, and none in the sea.
        let (mut above, mut below) = (false, false);
        for k in plaster {
            assert!(g.feet[k][1] < 60.0, "a house at {:?} is in the sea", g.feet[k]);
            above |= g.feet[k][1] < 29.0;
            below |= g.feet[k][1] > 31.0;
        }
        assert!(above && below, "the town lies on one side of its seat only");
        // Its walls: battlements on every side of it.
        let battlements: Vec<[f32; 4]> =
            (0..g.feet.len()).filter(|&k| g.colors[k][3] == BATTLEMENT).map(|k| g.feet[k]).collect();
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            assert!(
                battlements.iter().any(|f| (f[0] - 32.0) * dx + (f[1] - 30.0) * dy > 1.2),
                "no walls toward {dx},{dy}"
            );
        }
    }

    #[test]
    fn italian_towns_build_watermills_and_floating_mills_never_windmills() {
        for style in [LIGURIAN, LOMBARD, TUSCAN, ROMAN, SOUTHERN, VENETIAN] {
            assert!(!has_windmills(style), "style {style} in Italy must not have windmills");
        }
        let parts = coast(60.0);
        // A river running south past the seat: LOMBARD places floating mills in the river, TUSCAN places
        // bankside watermills on its bank.
        let (x, half) = (33.0, 0.08);
        let points: Vec<[f32; 2]> = (0..=128).map(|k| [x, k as f32 * 0.5]).collect();
        let n = points.len();
        let band = crate::rivers::RiverBand {
            points,
            reach: vec![1.3 * half; n],
            push: vec![[1.0, 0.0]; n],
            phase: vec![0.0; n],
            swing: vec![0.0; n],
            half: vec![half; n],
        };
        let wet = Wet::new(vec![band], [0.0, 0.0], [64.0, 64.0]);
        let g = Ground { wet: Some(&wet), ..ground(&parts) };
        let make_site = |style: u8, pop: u32| Site {
            at: [32.0, 30.0],
            county: 1,
            pop,
            seed: 11,
            walls: 2,
            links: vec![],
            roads: vec![],
            near: vec![],
            style,
            special: 0,
            haven: 0,
            is_town: false,
            circle: 0.0,
            evidence: 0,
        };
        // LOMBARD (lat ~ 52 on this test grid -> Po/Adige/plain rule): floating mills have WOOD wheels/hulls in the river.
        let lombard = city(&g, &make_site(LOMBARD, 80_000)).expect("Lombard town");
        let wood_in_river = (0..lombard.standing.feet.len())
            .filter(|&k| lombard.standing.colors[k][3] == WOOD && (lombard.standing.feet[k][0] - x).abs() < half)
            .count();
        assert!(wood_in_river > 50, "expected floating mill wood in the river, got {wood_in_river}");

        // TUSCAN: bankside watermills with WOOD waterwheels on the bank, none floating mid-river.
        let tuscan = city(&g, &make_site(TUSCAN, 80_000)).expect("Tuscan town");
        let wood_on_bank = (0..tuscan.standing.feet.len())
            .filter(|&k| {
                tuscan.standing.colors[k][3] == WOOD
                    && (tuscan.standing.feet[k][0] - x).abs() >= half
                    && (tuscan.standing.feet[k][0] - x).abs() < half + 0.35
            })
            .count();
        assert!(wood_on_bank > 50, "expected bankside watermill wheel on the bank, got {wood_on_bank}");

        // A hilly riverless town traces downhill brooks (CANAL) and builds watermills on them.
        let (ids, coast_field, _) = coast(60.0);
        let metres: Vec<i16> = (0..W * H)
            .map(|i| {
                let (px, py) = ((i % W) as f32, (i / W) as f32);
                (300.0 - 15.0 * ((px - 32.0).hypot(py - 30.0))).max(10.0) as i16
            })
            .collect();
        let hilly = (ids, coast_field, HeightField { width: W, height: H, cell: 1.0, metres });
        let hill_town = city(&ground(&hilly), &make_site(TUSCAN, 70_000)).expect("hill town");
        let canal_verts = hill_town.ground.colors.iter().filter(|c| (c[3] - CANAL).abs() < 0.01).count();
        assert!(canal_verts > 0, "expected downhill brook (CANAL) for riverless hill town");
        let wood_verts = hill_town.standing.colors.iter().filter(|c| (c[3] - WOOD).abs() < 0.01).count();
        assert!(wood_verts > 50, "expected watermill wheels on the brook");
    }
}
#[cfg(test)]
mod ways_tests {
    use super::*;

    /// A town on a level plain lays its ways of earth by rank: lanes to its villages, cart tracks to its farms and
    /// behind its gardens, footpaths to its houses, the more the greater the town; each recorded and drawn.
    #[test]
    fn a_town_lays_lanes_tracks_and_footpaths() {
        const W: usize = 64;
        const H: usize = 64;
        let mut ids = Vec::new();
        let mut field = Vec::new();
        for y in 0..H {
            for _ in 0..W {
                let d = 60.0 - (y as f32 + 0.5);
                ids.extend(u16::from(d > 0.0).to_le_bytes());
                field.push((128.0 + 8.0 * d).clamp(0.0, 255.0) as u8);
            }
        }
        let hf = HeightField { width: W, height: H, cell: 1.0, metres: vec![40; W * H] };
        let ground = Ground {
            width: W,
            height: H,
            ids: &ids,
            coast: &field,
            zero: 128.0,
            steps: 8.0,
            heights: &hf,
            relief: &hf,
            anchor: [32.0, 30.0],
            scale: 1.0,
            wet: None,
        };
        let mut counts = Vec::new();
        for pop in [12_000u32, 60_000] {
            let site = Site {
                at: [32.0, 30.0],
                county: 1,
                pop,
                seed: 7,
                walls: 2,
                links: vec![],
                roads: vec![],
                near: vec![],
                style: LOMBARD,
                special: 0,
                haven: 0,
                is_town: false,
                circle: 0.0,
                evidence: 0,
            };
            let built = city(&ground, &site).expect("a town");
            let mut by_rank = [0usize; 5];
            for (k, feet) in built.roads.feet.iter().enumerate().filter(|(k, _)| k % 4 == 0) {
                assert!(built.roads.colors[k][3] == ROAD, "a way laid as something else");
                by_rank[feet[3] as usize] += 1;
            }
            for rank in [VICINALE, CARRAIA, SENTIERO] {
                assert!(by_rank[rank as usize] > 0, "a town of {pop} lays no way of rank {rank}: {by_rank:?}");
            }
            counts.push(by_rank.iter().sum::<usize>());
        }
        assert!(counts[1] > 2 * counts[0], "{counts:?}");
    }
}
