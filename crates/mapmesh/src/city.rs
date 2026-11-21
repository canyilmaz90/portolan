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
//!   over their shafts; a gatehouse between two towers where each street leaves. Gardens and orchards lie between
//!   the houses and the walls, their trees in clumps.
//! - **Roads.** One around the walls, outside them, by every gate. From it the great roads, which join the great
//!   cities (each to those no other great city stands between) through the towns on their way; a lesser town hangs
//!   on them by a road of its own. Each finds its way over the land as roads did (along the coast, up a valley and
//!   over its lowest pass, slanting up the slopes, round rough ground, onto a road already trodden where one goes
//!   its way, parting from it at a fork); roads and lanes to the villages.
//! - **Suburbs**, grown along the roads: houses facing the walls along the road around them; a market before the
//!   busiest gate; streets of houses wall to wall along each main road, thinning out, their gardens in strips behind,
//!   lanes back between them to a second row; inns, suburb churches, a friary, a ropewalk, nobles' villas in walled
//!   gardens (out along the roads too, the greatest with their towers, an avenue of cypresses to each gate), a
//!   green, kitchen gardens, orchards and clumps of trees.
//! - **The country.** Beyond the suburbs the land is cleared and farmed: holdings of every shape, each against its
//!   neighbors with nothing between, ploughland in strips, pasture, olive groves and coppices, clumps of trees,
//!   thinning into the wild; the villages a way off, each with its church among its own fields; windmills on the
//!   rises.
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
pub const LEAF: f32 = 1.0;
/// What the ground is, likewise: streets' cobbles, a square's paving, a field (its furrows along u), grass, a
/// road, the town's own earth (trodden where its mark is 0, green where it is 1).
pub const COBBLE: f32 = 0.0;
pub const PAVED: f32 = 0.1;
pub const PLOT: f32 = 0.2;
pub const GRASS: f32 = 0.3;
pub const ROAD: f32 = 0.4;
pub const EARTH: f32 = 0.5;
pub const CANAL: f32 = 0.6;
/// A field's kind, in its mark: sown in furrows, meadow, rows of vines, or an olive grove.
pub const SOWN: f32 = 0.0;
pub const MEADOW: f32 = 1.0;
pub const VINES: f32 = 2.0;
pub const GROVE: f32 = 3.0;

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
const MERLON: f32 = 0.042;

/// A town to build: its seat (map pixels), its county's number, its people, its seed and its walls as the sim has
/// them (0 none, 1 a town's, 2 and up stone); the network's roads that leave it (`crate::roads`), and its other
/// roads near it.
#[derive(Clone, Debug)]
pub struct Site {
    pub at: [f32; 2],
    pub county: u16,
    pub pop: u32,
    pub seed: u32,
    pub walls: u8,
    pub links: Vec<Link>,
    pub roads: Vec<Vec<[f32; 2]>>,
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

mod inland;
mod venice;
pub use venice::mainland as venice_mainland;

/// A road of the network that leaves a town: its points (map pixels) from the town's middle outward, and the town at
/// its far end (none for a lesser town's road where it meets another).
#[derive(Clone, Debug)]
pub struct Link {
    pub points: Vec<[f32; 2]>,
    pub other: Option<Neighbor>,
}

/// A town a road leads to: where its seat is (map pixels), its people and its county's number.
#[derive(Clone, Debug)]
pub struct Neighbor {
    pub at: [f32; 2],
    pub pop: f32,
    pub county: u16,
}

/// How far a town of `pop` reaches along its shore each way from its middle (or across, inland), in the layout's
/// units.
pub(crate) fn town_half(pop: f32) -> f32 {
    (0.36 * (pop / 1000.0).sqrt()).clamp(1.3, 3.4)
}

/// The color of a road's trodden earth.
pub(crate) const ROAD_COLOR: Rgb = [0.46, 0.38, 0.28];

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

    /// The signed distance to the shore (map pixels, positive on land), bilinear; x wraps.
    pub(crate) fn shore(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        let (fx, fy) = (p[0] - 0.5, (p[1] - 0.5).clamp(0.0, (self.height - 1) as f32));
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let at = |x: f32, y: f32| {
            let column = (x as i64).rem_euclid(self.width as i64) as usize;
            let row = (y as usize).min(self.height - 1);
            (self.coast[row * self.width + column] as f32 - self.zero) / self.steps
        };
        let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1.0, y0) * tx;
        let bottom = at(x0, y0 + 1.0) * (1.0 - tx) + at(x0 + 1.0, y0 + 1.0) * tx;
        (top * (1.0 - ty) + bottom * ty) / self.scale
    }

    /// The way the shore field rises (toward the land), by the map pixel.
    fn inland(&self, p: [f32; 2]) -> [f32; 2] {
        let e = 0.3;
        [
            (self.shore([p[0] + e, p[1]]) - self.shore([p[0] - e, p[1]])) / (2.0 * e),
            (self.shore([p[0], p[1] + e]) - self.shore([p[0], p[1] - e])) / (2.0 * e),
        ]
    }

    /// Metres on the ground one unit of the layout spans (east to west at its anchor's latitude: the map is Miller's,
    /// its x the longitude).
    pub(crate) fn metres_a_unit(&self) -> f32 {
        let top = 1.25 * (PI / 4.0 + 0.4 * 84f32.to_radians()).tan().ln();
        let y = top - self.anchor[1] / (self.width as f32 / TAU);
        let latitude = 2.5 * (0.8 * y).exp().atan() - 0.625 * PI;
        40_075_000.0 / self.width as f32 * latitude.cos() * self.scale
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
    fn grade(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        let h = |dx: f32, dy: f32| self.heights.surface_at(p[0] + dx, p[1] + dy);
        let (gx, gy) = (h(0.5, 0.0) - h(-0.5, 0.0), h(0.0, 0.5) - h(0.0, -0.5));
        (gx * gx + gy * gy).sqrt()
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
}

/// The land a town may build on: its own county; and, once its roads are laid, a neighbor's whose seat one of its
/// main roads leads to (that county grows toward this one along it too), near its main roads and up to where the
/// two would meet, each its share of the way by its size. The neighbor holds the rest of the way, even in this
/// town's county, so two towns never build on the same ground.
struct Land<'a> {
    site: &'a Site,
    home: P2,
    pull: f32,
    /// How far around its seat it reaches (its walls and the road around them), and the other towns' about it:
    /// where it is, how hard it pulls and how far it reaches.
    circle: f32,
    others: Vec<(P2, f32, f32)>,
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
        Land {
            site,
            home: site.at,
            pull: pull(site.pop as f32),
            circle: town_half(site.pop as f32) + 1.2,
            others: site.near.iter().map(|n| (ground.local(n.at), pull(n.pop), town_half(n.pop) + 1.2)).collect(),
            shares: Vec::new(),
            near: HashSet::new(),
        }
    }

    /// Whether the town holds `p` (in county `county`; 0 for a water pixel of the coarse county image). Near its
    /// main roads it holds what is nearer it than any neighbor it shares that land with (in either's county), each
    /// nearer by its size; elsewhere its own county.
    fn holds(&self, county: u16, p: P2) -> bool {
        // About the towns, each holds what is nearer it than the others about it (each nearer by its size), whatever
        // the county: a town straddles the border its coarse county lies along.
        let mine = length(sub(p, self.home));
        let about = self.others.iter().filter(|(at, _, circle)| length(sub(p, *at)) < *circle);
        if mine < self.circle || about.clone().next().is_some() {
            let nearer = about.clone().any(|(at, pull, _)| length(sub(p, *at)) * self.pull < mine * pull);
            if mine < self.circle || !nearer {
                return !nearer && (mine < self.circle || county == self.site.county || county == 0);
            }
            return false;
        }
        let own = county == self.site.county || county == 0;
        if !self.near.contains(&Share::cell(p)) {
            return own;
        }
        let mine = length(sub(p, self.home));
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
    /// The vertices of its trees (from, to), so they can be drawn apart (`trees`).
    tree_spans: Vec<(u32, u32)>,
}

/// A city: what stands (buildings, walls, ships, trees) and the ground it has made (streets, squares, plots).
#[derive(Clone, Debug, Default)]
pub struct City {
    pub standing: Geometry,
    pub ground: Geometry,
    /// Its trees, apart from what is built: a town far off is drawn without them.
    pub trees: Geometry,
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

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn hash(i: i32, j: i32, seed: u32) -> f32 {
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

    /// A field on `corners` around `center`: each point knows how far it is from the field's edge (where its hedge
    /// grows) and how much of it shows; its furrows run at `angle`.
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

    /// Its vertices from `from` on stand on the ground under each (a wall that follows the lie of the land), not
    /// level on their piece's foot.
    fn following(&mut self, from: usize) {
        for foot in &mut self.feet[from..] {
            foot[3] = 1.0;
        }
    }

    /// `other`'s triangles after this one's: drawn over them.
    fn append(&mut self, other: Geometry) {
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
        (bay, storey, v0): (f32, f32, f32),
        dusk: f32,
    ) {
        let center = middle(outline);
        let mut along = 0.0;
        let first = self.feet.len();
        for k in 0..outline.len() {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let out = sub(lerp(a, b, 0.5), center);
            let run = length(sub(b, a)) / bay;
            let (v_low, v_high) = (v0, v0 + (high - low) / storey);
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
        let foot = middle(outline);
        self.walls(foot, outline, 0.0, height, color, material, (BAY, storey, 0.0), 0.62);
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

    /// A tree at `at`: a cypress (0: tall and dark), a round crown (1), a stone pine (2: a flat crown on a bare
    /// trunk) or a bush (3).
    fn tree(&mut self, at: P2, size: f32, kind: u32, tone: f32) {
        let from = self.positions.len() as u32;
        self.leaves(at, size, kind, tone);
        self.tree_spans.push((from, self.positions.len() as u32));
    }

    /// Its trees taken out of it, as a geometry of their own (each tree's vertices are its own).
    fn trees(&mut self) -> Geometry {
        let mut trees = Geometry::default();
        if self.tree_spans.is_empty() {
            return trees;
        }
        let mut tree_of = vec![false; self.positions.len()];
        for (from, to) in &self.tree_spans {
            for v in *from..*to {
                tree_of[v as usize] = true;
            }
        }
        let mut new_index = vec![0u32; self.positions.len()];
        let mut kept = Geometry::default();
        for v in 0..self.positions.len() {
            let into = if tree_of[v] { &mut trees } else { &mut kept };
            new_index[v] = into.positions.len() as u32;
            into.positions.push(self.positions[v]);
            into.normals.push(self.normals[v]);
            into.colors.push(self.colors[v]);
            into.uvs.push(self.uvs[v]);
            into.feet.push(self.feet[v]);
        }
        for triangle in self.indices.as_chunks::<3>().0 {
            let into = if tree_of[triangle[0] as usize] { &mut trees } else { &mut kept };
            into.indices.extend(triangle.iter().map(|v| new_index[*v as usize]));
        }
        *self = kept;
        trees
    }

    fn leaves(&mut self, at: P2, size: f32, kind: u32, tone: f32) {
        let green = match kind {
            0 => rgb(0.17, 0.26, 0.14),
            2 => rgb(0.22, 0.33, 0.16),
            3 => rgb(0.25, 0.34, 0.16),
            _ => rgb(0.29, 0.38, 0.17),
        };
        let green = shade(green, 0.78 + 0.44 * tone);
        if kind == 0 {
            self.spire(at, &ngon(at, 0.021 * size, 5, tone * 3.0), 0.008, 0.17 * size, green, LEAF);
            return;
        }
        let (radius, low, rise) = match kind {
            2 => (0.058 * size, 0.085 * size, 0.03 * size),
            3 => (0.036 * size, 0.01 * size, 0.042 * size),
            _ => (0.05 * size, 0.042 * size, 0.062 * size),
        };
        if kind != 3 {
            let trunk = ngon(at, 0.008 * size, 3, tone);
            self.walls(at, &trunk, 0.0, low, rgb(0.32, 0.24, 0.16), PLAIN, (BAY, STOREY, 0.0), 0.8);
        }
        // Five-sided, and seen from above: no underside (a town holds thousands of trees, and the GPU draws each).
        let ring = ngon(at, radius, 5, tone * 5.0);
        let crown = ngon(at, radius * 0.76, 5, tone * 5.0);
        let mid = low + rise * 0.6;
        for k in 0..5 {
            let next = (k + 1) % 5;
            let out = sub(lerp(ring[k], ring[next], 0.5), at);
            self.face(
                &[up(ring[k], low), up(ring[next], low), up(crown[next], mid), up(crown[k], mid)],
                &[[0.0, 0.0]],
                at,
                [out[0], radius * 0.4, out[1]],
                &[shade(green, 0.82)],
                LEAF,
            );
            self.face(
                &[up(crown[k], mid), up(crown[next], mid), up(at, low + rise)],
                &[[0.0, 0.0]],
                at,
                [out[0], radius * 1.5, out[1]],
                &[green],
                LEAF,
            );
        }
    }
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
/// upward to reach the city ... we should create some 'natural' looking paths for them"). The great roads over the
/// country take steeper grades (ROAD_GRADE), as they did over the passes, rather than wind across every slope.
pub(crate) const EASY_GRADE: f32 = 0.05;
pub(crate) const ROAD_GRADE: f32 = 0.08;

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
    let run = length(sub(q, p)).max(1e-6) * ground.metres_a_unit();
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
    let margin = 2.5;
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
        if f32::from_bits(f) > best[k] + left + 1e-4 {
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
                open.push(Reverse(((g + length(sub(to, q))).to_bits(), n)));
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
}

impl Taken {
    const CELL: f32 = 0.02;

    fn new(center: P2, reach: f32) -> Self {
        let size = (2.0 * reach / Self::CELL) as usize;
        Self { low: sub(center, [reach, reach]), size, cells: vec![false; size * size] }
    }

    fn index(&self, p: P2) -> Option<usize> {
        let (i, j) = ((p[0] - self.low[0]) / Self::CELL, (p[1] - self.low[1]) / Self::CELL);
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
        let cell = Self::CELL;
        let first = |v: f32, o: f32| ((v - o) / cell).floor() as i64;
        let (mut cells, mut on) = (Vec::new(), true);
        for j in first(low[1], self.low[1])..=first(high[1], self.low[1]) {
            for i in first(low[0], self.low[0])..=first(high[0], self.low[0]) {
                let c = [self.low[0] + (i as f32 + 0.5) * cell, self.low[1] + (j as f32 + 0.5) * cell];
                if within(shape, c) {
                    match self.index(c) {
                        Some(k) => cells.push(k),
                        None => on = false,
                    }
                }
            }
        }
        (cells, on)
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
    fn claim_line(&mut self, line: &[P2], wide: f32) {
        for pair in line.windows(2) {
            let way = unit(sub(pair[1], pair[0]));
            let (side, ahead) = (mul(turn(way), wide), mul(way, wide));
            let (a, b) = (sub(pair[0], ahead), add(pair[1], ahead));
            self.claim(&[sub(a, side), sub(b, side), add(b, side), add(a, side)]);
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

/// A house of the suburbs on `outline` (its first side fronting the street): lower than the town's, of plaster or
/// now and then of brick, with its shop open under arches where the street is busy.
fn cottage(out: &mut Geometry, outline: &[P2; 4], storeys: f32, shop: bool, rng: &mut Rng) {
    let (wall, material) = if !shop && rng.chance(0.12) {
        (shade(rgb(0.74, 0.52, 0.4), rng.range(0.9, 1.05)), BRICK)
    } else {
        (shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.03)), if shop { ARCADE } else { PLASTER })
    };
    let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.8, 1.06));
    out.hall(outline, STOREY * storeys + rng.range(0.0, 0.01), wall, material, STOREY, tiles, rng.chance(0.08));
}

/// How much of a street is built (0 to 1), by how far along it.
type Density<'a> = Box<dyn Fn(f32) -> f32 + 'a>;

/// How a street's houses are laid along a road: which hand of it, from and to how far along, how far their fronts
/// stand from its middle, how deep their gardens run at most, and whether lanes are cut back between them.
#[derive(Clone, Copy)]
struct Street {
    hand: f32,
    from: f32,
    to: f32,
    setback: f32,
    plot: f32,
    lanes: bool,
}

/// A street's houses along `road`: a terrace fronting it, each house with its garden behind (strips side by side,
/// sown, in vines or in grass, a few trees at the end of some), as much of it built as `dense` says (0 to 1, by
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
    let Street { hand, from, to, setback, plot, lanes } = street;
    let seed = rng.0;
    let side = |a: f32| {
        let (p, u) = road.at(a);
        (p, mul(turn(u), hand))
    };
    let mut cut = Vec::new();
    let (mut a, mut run, mut every) = (from, 0, rng.pick(&[4, 5, 6, 7]));
    while a < to - 0.04 {
        let d = dense(a);
        if lanes && run >= every && d > 0.35 {
            let (p, n) = side(a + 0.017);
            let lane = [add(p, mul(n, setback - 0.012)), add(p, mul(n, setback + 0.13 + plot))];
            if fits(lane[1]) {
                taken.claim_line(&lane, 0.013);
                cut.push(lane);
            }
            (run, every) = (0, rng.pick(&[4, 5, 6, 7]));
            a += 0.034;
            continue;
        }
        let wide = rng.range(0.06, 0.11);
        let ((p0, n0), (p1, n1)) = (side(a), side(a + wide));
        // Not where the road turns hard under it (a hairpin at its end): its lot would cross itself.
        if dot(n0, n1) < 0.9 || length(sub(p1, p0)) < 0.7 * wide {
            a += wide;
            run = 0;
            continue;
        }
        let deep = rng.range(0.08, 0.11);
        // Where the street is thinly built, each house stands its own way: further back or nearer, turned a little,
        // as each was built in its own time (the user, 20 November: suburbs "too perfectly aligned with the roads").
        let loose = (1.0 - d / 0.9).clamp(0.0, 1.0);
        let back = setback + loose * rng.range(0.0, 0.07);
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
            if d < 0.35 {
                run = 0;
            }
            continue;
        }
        taken.claim(&outline);
        let storeys = (0.8 + 2.4 * d * rng.range(0.45, 1.0)).round().max(1.0);
        cottage(out, &outline, storeys, d > 0.88 && rng.chance(0.45), rng);
        run += 1;
        // Its garden behind, as deep as there is room for.
        for k in [1.0, 0.6, 0.3] {
            let long = plot * k * rng.range(0.75, 1.0);
            let garden = [outline[3], outline[2], add(outline[2], mul(n1, long)), add(outline[3], mul(n0, long))];
            if long < 0.04 || !garden.iter().all(|p| fits(*p)) || !taken.free(&garden) {
                continue;
            }
            taken.claim(&garden);
            let (kind, crop) = rng.pick(&[
                (SOWN, (0.5, 0.55, 0.3)),
                (VINES, (0.53, 0.47, 0.32)),
                (MEADOW, (0.44, 0.5, 0.28)),
                (SOWN, (0.57, 0.49, 0.34)),
                (MEADOW, (0.4, 0.47, 0.26)),
            ]);
            let across = sub(garden[1], garden[0]);
            let tone = shade(rgb_of(crop), rng.range(0.9, 1.08));
            soil.field(middle(&garden), &garden, |_| 1.0, across[1].atan2(across[0]), tone, kind);
            if rng.chance(0.4) {
                let end = lerp(lerp(garden[2], garden[3], 0.5), middle(&garden), 0.3);
                grove(out, end, 0.028, 4, &[1, 1, 3], rng, |_| true);
            }
            break;
        }
    }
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
/// and its churchyard beside it with its cypresses. `at` is the middle of its square's edge on the road.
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
    for k in 0..4 {
        let v = 0.1 + 0.055 * k as f32;
        out.tree(add(at, add(mul(way, -0.11), mul(back, v))), 0.75, 0, rng.unit());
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
/// its loggia at the head of the garden, a parterre of beds around a fountain on gravel walks, cypresses along the
/// walls, fruit trees by the house; `big` times the common size, and the greatest (`big` over 1) keep the tower of
/// the older fortified house beside the new. `at` is the middle of its gate.
fn villa(out: &mut Geometry, soil: &mut Geometry, at: P2, way: P2, back: P2, big: f32, rng: &mut Rng) {
    let q = |u: (f32, f32), v: (f32, f32)| framed(at, way, back, (u.0 * big, u.1 * big), (v.0 * big, v.1 * big));
    let p = |u: f32, v: f32| add(at, add(mul(way, u * big), mul(back, v * big)));
    let plaster = shade(rgb_of(rng.pick(&[(0.86, 0.66, 0.46), (0.88, 0.74, 0.55), (0.84, 0.6, 0.5)])), 1.0);
    soil.lay(&q((-0.2, 0.2), (0.0, 0.34)), &[[1.0, 0.1]], rgb(0.74, 0.66, 0.52), EARTH);
    // Its walls, with the gate between.
    // Stuccoed garden walls, following the lie of the land.
    let wall = |out: &mut Geometry, a: P2, b: P2| {
        let side = mul(unit(turn(sub(b, a))), 0.006);
        let slab = [sub(a, side), sub(b, side), add(b, side), add(a, side)];
        let from = out.positions.len();
        out.prism(middle(&slab), &slab, 0.0, 0.024, shade(plaster, 0.92), STONE);
        out.following(from);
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
    well(out, p(0.0, 0.115));
    // Cypresses along the side walls, as far apart in a great garden as in a small one.
    let rows = ((0.27 * big - 0.03) / 0.04) as usize + 1;
    for k in 0..rows {
        let v = (0.03 + 0.04 * k as f32) / big;
        for u in [-0.175, 0.175] {
            out.tree(p(u, v), 0.8, 0, rng.unit());
        }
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
    for u in [-0.165, 0.165] {
        grove(out, p(u, 0.28), 0.03, 4, &[3, 3, 1], rng, |_| true);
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

/// An avenue of cypresses on both hands of a lane, from `from` to `to`.
fn avenue(out: &mut Geometry, from: P2, to: P2, rng: &mut Rng) {
    let long = length(sub(to, from));
    let (u, n) = (unit(sub(to, from)), turn(unit(sub(to, from))));
    let mut a = 0.04;
    while a < long - 0.03 {
        for hand in [-1.0, 1.0] {
            out.tree(add(add(from, mul(u, a)), mul(n, hand * 0.024)), rng.range(0.7, 0.85), 0, rng.unit());
        }
        a += 0.05;
    }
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
    fn bridges(&self) -> Rgb {
        if self.brick { self.stone } else { self.pale_stone }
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
        // The dome over the crossing, on its drum, with its lantern; Florence's is Brunelleschi's, far greater than
        // any other, its eight red sails between white ribs.
        let crossing = self.at(xc, mid);
        let (radius, drum, rise) = if self.special == FLORENCE { (0.17, 0.45, 0.22) } else { (0.09, 0.37, 0.1) };
        out.walls(foot, &ngon(crossing, radius, 8, 0.4), 0.27, drum, marble, STONE, grand, 1.0);
        out.dome(foot, crossing, radius * 1.045, 8, 0.4, drum, rise, tiles, ROOF);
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
        let lantern = ngon(crossing, 0.02 + 0.1 * (radius - 0.09), 8, 0.4);
        out.walls(foot, &lantern, drum + rise * 0.9, drum + rise * 0.9 + 0.04, marble, STONE, grand, 1.0);
        out.spire(foot, &lantern, drum + rise * 0.9 + 0.04, 0.045, rgb(0.4, 0.52, 0.45), LEAD);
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
        let angle = self.square(sm) + PI / 8.0;
        out.walls(at, &ngon(at, 0.105, 8, angle), 0.0, 0.23, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        let copper = rgb(0.4, 0.55, 0.46);
        out.dome(at, at, 0.109, 8, angle, 0.23, 0.11, copper, LEAD);
        let lantern = ngon(at, 0.02, 8, angle);
        out.walls(at, &lantern, 0.33, 0.37, self.marble, STONE, (BAY, STOREY, 0.0), 1.0);
        out.spire(at, &lantern, 0.37, 0.05, copper, LEAD);
        let bell = self.at(s1 - 0.05, t0 + 0.07);
        let square = self.square(s1);
        out.walls(bell, &ngon(bell, 0.042, 4, square), 0.0, 0.48, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        out.prism(bell, &ngon(bell, 0.049, 4, square), 0.48, 0.53, self.marble, STONE);
        out.spire(bell, &ngon(bell, 0.04, 4, square), 0.53, 0.18, self.tiles, ROOF);
        monument(out, self.at(s1 - 0.08, t1 - 0.08), 2);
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
        out.tree(self.at((ca + cb) / 2.0, (cc + cd) / 2.0), 0.7, 0, rng.unit());
        out.hall(&self.deep(cb + 0.02, cb + 0.11, cc, cd), STOREY * 3.0, plaster, PLASTER, STOREY, tiles, false);
        for t in [cc + 0.07, cd - 0.04] {
            out.tree(self.at(s0 + 0.045, t + 0.06), rng.range(0.7, 0.95), 1, rng.unit());
        }
    }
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
            out.top(at, &basin, 0.015, rgb(0.25, 0.47, 0.52), PLAIN);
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

/// A village around `at`, its lane along `way`: farmsteads in clusters around their yards (houses, a barn, hay),
/// a green with its well and its great tree, the church in its yard at the lane's end, a granary, a stable, a
/// smithy, a mill, garden plots and trees, on its own trodden ground.
fn village(out: &mut Geometry, soil: &mut Geometry, ground: &Ground, land: &Land, at: P2, way: P2, rng: &mut Rng) {
    let side = turn(way);
    let ring = ngon(at, 0.68, 10, 0.0);
    for k in 0..ring.len() {
        let corners = [at, ring[k], ring[(k + 1) % ring.len()]];
        soil.lay(&corners, &[[0.9, 0.45], [0.0, 0.75], [0.0, 0.75]], rgb(0.6, 0.52, 0.37), EARTH);
    }
    let lane =
        |soil: &mut Geometry, from: P2, to: P2, wide: f32| lay_road(soil, &[from, to], wide / 2.0, ROAD_COLOR, |_| 1.0);
    lane(soil, sub(at, mul(way, 0.42)), add(at, mul(way, 0.36)), 0.045);
    let place = |along: f32, across: f32| add(at, add(mul(way, along), mul(side, across)));
    let fits = |outline: &[P2]| outline.iter().all(|q| ground.buildable(land, *q, 0.12));
    // A building `long` by `across` (half sizes) around `c`, its long side the way `lie` points.
    let rect = |c: P2, lie: P2, long: f32, across: f32| -> [P2; 4] {
        let (u, v) = (mul(lie, long), mul(turn(lie), across));
        [sub(sub(c, u), v), sub(add(c, u), v), add(add(c, u), v), add(sub(c, u), v)]
    };
    let thatch = rgb(0.62, 0.54, 0.36);
    // The green: its well and its great tree.
    well(out, place(0.0, 0.035));
    out.tree(place(-0.05, -0.04), 1.15, 1, rng.unit());
    // The farmsteads, in clusters around their yards.
    let clusters = rng.pick(&[2, 3, 3]);
    for k in 0..clusters {
        let hand = if k % 2 == 0 { 1.0 } else { -1.0 };
        let yard =
            place(-0.26 + 0.52 * (k as f32 + rng.range(0.2, 0.8)) / clusters as f32, hand * rng.range(0.15, 0.24));
        lane(soil, yard, place(dot(sub(yard, at), way), 0.0), 0.03);
        farmstead(out, soil, yard, rng, &fits);
        // A garden plot behind, and its trees.
        let plot = rect(add(yard, mul(side, hand * 0.19)), way, rng.range(0.07, 0.11), 0.045);
        if fits(&plot) {
            let kind = rng.pick(&[SOWN, VINES, SOWN]);
            let crop = rng.pick(&[(0.44, 0.52, 0.28), (0.55, 0.47, 0.32), (0.5, 0.55, 0.3)]);
            soil.field(middle(&plot), &plot, |_| 1.0, way[1].atan2(way[0]) + PI / 2.0, rgb_of(crop), kind);
        }
        grove(out, add(yard, mul(side, hand * 0.13)), 0.08, 6, &[1, 1, 3], rng, |p| {
            ground.buildable(land, p, 0.1) && away(&[yard, yard], p) > 0.12
        });
    }
    // The church in its yard, at the lane's end.
    let c = place(0.47, 0.03);
    let nave = rect(c, way, 0.075, 0.04);
    if fits(&nave) {
        let wall = rgb(0.85, 0.78, 0.63);
        let tiles = rgb_of(TILES[0]);
        soil.lay(&ngon(c, 0.15, 8, 0.2), &[[0.9, 0.9]], rgb(0.5, 0.47, 0.3), EARTH);
        out.hall(&nave, 0.11, wall, STONE, STOREY, tiles, false);
        let bell = add(c, add(mul(way, -0.1), mul(side, 0.052)));
        out.tower(&ngon(bell, 0.032, 4, PI / 4.0 + way[1].atan2(way[0])), 0.23, wall, Some((0.08, tiles)));
        for hand in [-1.0, 1.0] {
            out.tree(add(c, add(mul(way, 0.11), mul(side, hand * 0.06))), 0.8, 0, rng.unit());
        }
    }
    // The granary: square and tall under a pointed roof. The stable: a long low shed. The smithy, with its
    // chimney.
    let granary = place(-0.38, -0.085);
    if fits(&ngon(granary, 0.05, 4, 0.0)) {
        let angle = PI / 4.0 + way[1].atan2(way[0]);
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
    }
    let stable = rect(place(-0.36, 0.1), way, 0.07, 0.022);
    if fits(&stable) {
        out.hall(&stable, 0.026, rgb(0.48, 0.36, 0.25), WOOD, STOREY, shade(thatch, 0.9), false);
    }
    let smithy = rect(place(0.2, -0.085), way, 0.04, 0.03);
    if fits(&smithy) {
        out.hall(&smithy, STOREY, rgb(0.74, 0.66, 0.54), STONE, STOREY, rgb_of(TILES[5]), false);
        let chimney = add(middle(&smithy), mul(way, 0.03));
        out.prism(middle(&smithy), &ngon(chimney, 0.007, 4, 0.0), STOREY, STOREY + 0.045, rgb(0.5, 0.42, 0.36), STONE);
    }
    // The mill, at the village's edge.
    let mill = place(-0.1, -0.4);
    if fits(&ngon(mill, 0.08, 4, 0.0)) {
        windmill(out, mill, unit([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]));
    }
    for _ in 0..4 {
        let p = add(at, [rng.range(-0.55, 0.55), rng.range(-0.55, 0.55)]);
        if length(sub(p, at)) > 0.34 {
            grove(out, p, 0.11, 10, &[1, 1, 3, 2], rng, |q| ground.buildable(land, q, 0.1));
        }
    }
}

/// The outskirts between the roads out of a town, as they filled (the user, 20 November: the suburbs were "too
/// perfectly aligned with the roads ... Of course they can be denser around the roads, but the rest can't be
/// empty"): at each of `tries` places `pick`ed, as `chance` has it (by the place and how far its nearest road is,
/// `road_at`), a few houses together, neighbours built by one another, each its own way, its front more or less to
/// the road, with its yard, a shed or a tree; their path to the road and their kitchen garden; or, off the road, a
/// farmstead round its yard with its track to the road. Only where it `fits` and is not taken; its paths go in
/// `lanes`.
#[allow(clippy::type_complexity)]
fn outskirts(
    (standing, soil, taken, rng): (&mut Geometry, &mut Geometry, &mut Taken, &mut Rng),
    lanes: &mut Vec<Vec<P2>>,
    tries: usize,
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
        let base = facing[1].atan2(facing[0]) + rng.range(-0.5, 0.5);
        if by_road > 0.3 && rng.chance(0.22) {
            let room = ngon(p, 0.17, 8, 0.0);
            let track: Vec<P2> = (2..10).map(|i| lerp(p, on_road, i as f32 / 10.0)).collect();
            if all_fit(&room) && taken.free(&room) && track.iter().all(|t| fits(*t) && !taken.taken(*t)) {
                taken.claim(&ngon(p, 0.19, 8, 0.0));
                farmstead(standing, soil, p, rng, &all_fit);
                let from = lerp(p, on_road, 0.09 / by_road);
                taken.claim_line(&[from, on_road], 0.012);
                lanes.push(vec![from, on_road]);
            }
            continue;
        }
        let together = rng.pick(&[1, 2, 2, 3, 3, 4]);
        let mut built = 0;
        for h in 0..together {
            let at = if h == 0 {
                p
            } else {
                let a = rng.range(0.0, TAU);
                add(p, mul([a.cos(), a.sin()], rng.range(0.1, 0.16)))
            };
            let angle = base + rng.range(-0.35, 0.35) + if rng.chance(0.25) { PI / 2.0 } else { 0.0 };
            let back = [angle.cos(), angle.sin()];
            let way = turn(back);
            let (wide, deep) = (rng.range(0.06, 0.1), rng.range(0.055, 0.085));
            let house = framed(at, way, back, (-wide / 2.0, wide / 2.0), (0.0, deep));
            if !all_fit(&house) || !taken.free(&grown(&house, 0.012)) {
                continue;
            }
            taken.claim(&grown(&house, 0.02));
            let storeys = if by_road < 0.25 { rng.pick(&[1.0, 2.0, 2.0]) } else { rng.pick(&[1.0, 1.0, 2.0]) };
            cottage(standing, &house, storeys, false, rng);
            built += 1;
            let yard =
                framed(at, way, back, (-wide / 2.0 - 0.01, wide / 2.0 + 0.02), (deep, deep + rng.range(0.05, 0.09)));
            if !all_fit(&yard) || !taken.free(&yard) {
                continue;
            }
            taken.claim(&yard);
            let (color, stuff) = if rng.chance(0.5) {
                (shade(rgb(0.44, 0.49, 0.27), rng.range(0.88, 1.08)), GRASS)
            } else {
                (shade(rgb(0.6, 0.52, 0.38), rng.range(0.9, 1.05)), EARTH)
            };
            soil.lay(&yard, &[[1.0, 0.1]], color, stuff);
            if rng.chance(0.35) {
                let shed = framed(add(middle(&yard), mul(way, wide * 0.25)), way, back, (-0.02, 0.02), (-0.018, 0.018));
                standing.hall(&shed, 0.025, rgb(0.5, 0.39, 0.27), WOOD, STOREY, rgb_of(rng.pick(&TILES)), false);
            } else if rng.chance(0.6) {
                standing.tree(middle(&yard), rng.range(0.6, 0.85), rng.pick(&[1, 1, 3]), rng.unit());
            }
        }
        if built == 0 {
            continue;
        }
        // A footpath to the road now and then, from a house that stands back from it (the user, 20 November: "There
        // too many roads, make them simpler"); the rest are reached over their own ground.
        let path: Vec<P2> = (1..12).map(|i| lerp(p, on_road, i as f32 / 12.0)).collect();
        if (0.3..0.65).contains(&by_road)
            && rng.chance(0.35)
            && path[2..].iter().all(|t| fits(*t) || road_at(*t).is_some_and(|(_, d)| d < 0.08))
        {
            let from = lerp(p, on_road, 0.05 / by_road);
            taken.claim_line(&[from, on_road], 0.01);
            lanes.push(vec![from, on_road]);
        }
        let side = turn(facing);
        let hand = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let at = add(p, mul(side, hand * rng.range(0.16, 0.22)));
        let (long, wide) = (rng.range(0.1, 0.18), rng.range(0.07, 0.11));
        let garden = framed(at, facing, side, (-long / 2.0, long / 2.0), (-wide / 2.0, wide / 2.0));
        if all_fit(&garden) && taken.free(&garden) {
            taken.claim(&garden);
            let (kind, crop) = rng.pick(&[
                (SOWN, (0.5, 0.55, 0.3)),
                (VINES, (0.53, 0.47, 0.32)),
                (SOWN, (0.57, 0.49, 0.34)),
                (MEADOW, (0.44, 0.5, 0.28)),
            ]);
            let tone = shade(rgb_of(crop), rng.range(0.9, 1.08));
            soil.field(at, &garden, |_| 1.0, facing[1].atan2(facing[0]), tone, kind);
        }
    }
}

/// A farmstead round its yard at `yard`: its barn, long and low under a great roof of thatch with its hay beside
/// it, and its house, stable and sheds about the yard, each its own way; what does not `fit` is left out.
fn farmstead(out: &mut Geometry, soil: &mut Geometry, yard: P2, rng: &mut Rng, fits: &dyn Fn(&[P2]) -> bool) {
    let rect = |c: P2, lie: P2, long: f32, across: f32| -> [P2; 4] {
        let (u, v) = (mul(lie, long), mul(turn(lie), across));
        [sub(sub(c, u), v), sub(add(c, u), v), add(add(c, u), v), add(sub(c, u), v)]
    };
    let thatch = rgb(0.62, 0.54, 0.36);
    let around = ngon(yard, 0.075, 6, rng.unit());
    soil.lay(&around, &[[0.9, 0.1]], rgb(0.62, 0.53, 0.38), EARTH);
    let count = rng.pick(&[3, 4, 4, 5]);
    let turned = rng.range(0.0, TAU);
    for h in 0..count {
        let angle = turned + TAU * h as f32 / count as f32 + rng.range(-0.25, 0.25);
        let out_way = [angle.cos(), angle.sin()];
        let c = add(yard, mul(out_way, rng.range(0.085, 0.105)));
        if h == 0 {
            let barn = rect(c, turn(out_way), 0.062, 0.034);
            if fits(&barn) {
                out.hall(&barn, 0.03, rgb(0.5, 0.38, 0.26), WOOD, STOREY, shade(thatch, rng.range(0.85, 1.0)), true);
                haystack(out, add(c, mul(out_way, 0.07)), rng.range(0.9, 1.3));
                haystack(out, add(c, add(mul(out_way, 0.06), mul(turn(out_way), 0.05))), rng.range(0.7, 1.0));
            }
            continue;
        }
        let outline = rect(c, turn(out_way), rng.range(0.036, 0.05), rng.range(0.026, 0.033));
        if !fits(&outline) {
            continue;
        }
        let straw = rng.chance(0.45);
        let roof = if straw { thatch } else { rgb_of(rng.pick(&TILES)) };
        let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.8, 1.0));
        let storeys = rng.pick(&[1.0, 1.0, 2.0]);
        out.hall(&outline, STOREY * storeys, plaster, PLASTER, STOREY, shade(roof, rng.range(0.85, 1.05)), straw);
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
    if !coastal || site.special == PISA || size <= 6.0 || haven == Some(Haven::Beach) {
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
    let Stuff { brick, stone, pale_stone, marble, church, .. } = stuff;
    let plaster_of = move |c: Rgb| stuff.plaster(c);
    let town = Town { frame: &frame, stone, marble, tiles: rgb(0.62, 0.36, 0.26), church, special: site.special };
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
        } else if great || (site.walls >= 2 && size > 6.0) {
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
        going(ground, p, q, worn, site.seed, (&|p| ground.raised(p), EASY_GRADE)).map(|c| c + by_ring)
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
    for link in &site.links {
        let line: Vec<P2> = link.points.iter().map(|p| ground.local(*p)).collect();
        let Some(k) = line.iter().position(|p| length(sub(*p, home)) > circle) else {
            continue;
        };
        let leaves = line[k];
        let facing = |q: P2| dot(unit(sub(q, center)), unit(sub(leaves, center)));
        let Some((from_a, from)) = starts.iter().copied().max_by(|a, b| facing(a.1).total_cmp(&facing(b.1))) else {
            continue;
        };
        let path = route(from, leaves, 0.1, |p, q| cost(p, q, &trodden));
        if path.len() < 2 || length(sub(path[path.len() - 1], leaves)) > 0.3 {
            continue;
        }
        tread_all(&path, &mut trodden);
        let mut way = rounded(&path);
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
    }
    // The network's other roads near the town, which its lanes may join and its fields keep off.
    let passing: Vec<Vec<P2>> = site.roads.iter().map(|r| r.iter().map(|p| ground.local(*p)).collect()).collect();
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
    // The roads: the ring; a short way from each gate out onto it; the main roads; from each gate no main road
    // leaves, a road to the nearest village; and a lane from each village no road has reached to the nearest road.
    // Each with how wide it is each side, and how far from the town it fades.
    let mut roads: Vec<(Vec<P2>, f32, f32)> = Vec::new();
    for ((at, out), j) in gates.iter().zip(&junctions) {
        roads.push((vec![sub(*at, mul(*out, 0.06)), ring.at(*j).0], 0.03, 1e5));
    }
    // The main roads as far as the town draws them; on beyond, and the network's other roads near, only for room
    // (drawn by the network: a fade of 0).
    for (road, _, own) in &mains {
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
        roads.push((drawn, 0.034, 1e5));
        roads.push((beyond, 0.034, 0.0));
    }
    for road in &passing {
        roads.push((road.clone(), 0.034, 0.0));
    }
    let mut ways: Vec<P2> = villages.iter().map(|v| unit(sub(*v, center))).collect();
    let mut lesser: Vec<Line> = Vec::new();
    {
        let mut reached: Vec<usize> = Vec::new();
        for j in &junctions {
            if mains.iter().any(|(_, a, _)| (a - j).abs() < 0.3) {
                continue;
            }
            let from = ring.at(*j).0;
            let lane = |k: usize| sub(villages[k], mul(ways[k], 0.42));
            let goal = (0..villages.len())
                .filter(|k| !reached.contains(k))
                .min_by(|a, b| length(sub(lane(*a), from)).total_cmp(&length(sub(lane(*b), from))));
            let Some(k) = goal else { continue };
            let path = route(from, lane(k), 0.1, |p, q| cost(p, q, &trodden));
            if path.len() >= 4 && length(sub(path[path.len() - 1], lane(k))) < 0.2 {
                tread_all(&path, &mut trodden);
                let path = rounded(&path);
                reached.push(k);
                roads.push((path.clone(), 0.022, 1e5));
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
            ways[k] = unit(sub(villages[k], nearest));
            let path = route(sub(villages[k], mul(ways[k], 0.42)), nearest, 0.1, |p, q| cost(p, q, &trodden));
            if path.len() >= 2 {
                roads.push((rounded(&path), 0.018, 1e5));
            }
        }
    }
    // The villas out in the country, as the Genoese built theirs along the coast both ways and up the valleys by
    // the roads out: each in its walled garden off a main road, its gate toward the road with an avenue of
    // cypresses down to it; the first the greatest. Chosen before the fields, which keep off them.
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

    // The fields, laid out in squares and holdings and strips, with their farmsteads (`holdings`), thinning out into
    // the wild.
    {
        let shows = |p: P2| -> f32 {
            if !ground.buildable(land, p, 0.0) {
                return 0.0;
            }
            smoothstep(0.1, 0.42, farmed(p))
                * smoothstep(0.25, 0.55, outside(p))
                * (1.0 - smoothstep(600.0, 1100.0, ground.grade(p)))
        };
        let clear = |p: P2| {
            ground.buildable(land, p, 0.08)
                && shows(p) > 0.5
                && roads.iter().all(|(road, _, _)| away(road, p) > 0.07)
                && villages.iter().all(|v| length(sub(*v, p)) > 0.6)
                && estates.iter().all(|e| length(sub(p, middle(&e.foot))) > 0.33 * e.big && away(&e.avenue, p) > 0.06)
                // Off the streets along the main roads.
                && (outside(p) > RING + 3.1 || mains.iter().all(|(m, _, _)| away(&m.points, p) > 0.62))
        };
        let cell = CENTURIA;
        let columns = ((half + belt + SUBURBS + 1.3) / cell).ceil() as i32;
        let rows = ((high_t + belt + SUBURBS + 1.9) / cell).ceil() as i32;
        let first_row = if coastal { -1 } else { -rows };
        let worth =
            |center: P2| farmed(center) >= 0.05 && outside(center) >= 0.35 && ground.buildable(land, center, 0.05);
        let reach = (-columns, columns, first_row, rows);
        holdings(
            &mut fields,
            &mut standing,
            ground,
            (site.seed, style),
            (frame.at(0.0, 0.0), frame.inland(0.0)),
            reach,
            &worth,
            &shows,
            &clear,
        );
    }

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
                soil.lay(&band, &[[1.0, 0.0]], rgb(0.18, 0.29, 0.31), CANAL);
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
    let mut gardens: Vec<P2> = Vec::new();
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
                if rng.chance(0.6) {
                    gardens.push(lerp(inner[0], inner[2], rng.range(0.3, 0.7)));
                }
            }
        } else {
            // Two rows back to back.
            let mid = (t0 + t1) / 2.0;
            terrace(&mut standing, &mut rng, (start, s1), (t0, mid));
            terrace(&mut standing, &mut rng, (start, s1), (t1, mid));
        }
    }
    for at in gardens {
        grove(&mut standing, at, 0.03, 4, &[0, 1, 1], &mut rng, |_| true);
    }
    for (kind, b) in &precincts {
        match kind {
            Kind::Citadel => town.citadel(&mut standing, &mut soil, *b, great),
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
    // Trees in clumps where the town has left room: gardens and orchards inside the walls.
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
                        (VINES, (0.53, 0.47, 0.32)),
                        (VINES, (0.5, 0.46, 0.3)),
                        (MEADOW, (0.44, 0.5, 0.28)),
                        (SOWN, (0.55, 0.52, 0.32)),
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
    let open =
        |s: f32, t: f32| open_ground(s, t) && monuments.iter().all(|(c, r)| length(sub(frame.at(s, t), *c)) > r + 0.05);
    for _ in 0..(70.0 * half) as usize {
        let (s, t) = if coastal {
            (rng.range(-reach, reach), rng.range(0.3, deep * 1.6))
        } else {
            (rng.range(-reach, reach), rng.range(0.0, 2.0 * across + 0.3))
        };
        if open(s, t) && open(s - 0.06, t) && open(s + 0.06, t) && open(s, t - 0.06) && open(s, t + 0.06) {
            let count = rng.pick(&[7, 9, 12]);
            let inland = frame.inland(s);
            let along = unit(sub(frame.at(s + 0.05, t), frame.at(s - 0.05, t)));
            grove(&mut standing, frame.at(s, t), 0.09, count, &[0, 1, 1, 2], &mut rng, |p| {
                let d = sub(p, frame.at(s, t));
                open(s + dot(d, along), t + dot(d, inland))
            });
        }
    }

    // The suburbs, as suburbs grew: the town outgrew its walls along its roads. Just outside the walls the road
    // around them is lined with houses facing the walls, and before the busiest gate the road out widens into a
    // market; out along each main road the houses stand thick on both hands with their gardens behind them in long
    // strips, an inn for the carters and a church of the suburb among them, and thin out into the country. Lanes cut
    // back between the houses every few to the lane behind the gardens, along which a second row stands, thinner.
    // A friary stands just outside the walls, a ropewalk by the shore; the nobles' villas in their walled gardens,
    // a green with its trees, orchards and clumps of trees fill what is left. Nothing is built between the walls and
    // their road.
    let mut taken = Taken::new(center, half + 5.0 + if coastal { 0.0 } else { across });
    {
        for (road, wide, _) in &roads {
            taken.claim_line(road, wide + 0.006);
        }
        for v in &villages {
            taken.claim(&ngon(*v, 0.62, 12, 0.0));
        }
        // Suburbs climb steeper ground than the town keeps to, as Genoa's did up its hills.
        let fits = |p: P2| {
            land.holds(ground.county(p), p)
                && !ground.river(p)
                && ground.shore(p) > 0.1
                && ground.grade(p) < GRADE_MOST * 1.5
                && outside(p) > 0.12
        };
        let mut lanes: Vec<Vec<P2>> = Vec::new();
        for e in &estates {
            taken.claim(&e.foot);
            taken.claim_line(&e.avenue, 0.03);
            villa(&mut standing, &mut soil, e.at, e.way, e.back, e.big, &mut rng);
            avenue(&mut standing, e.avenue[0], e.avenue[1], &mut rng);
            lanes.push(e.avenue.to_vec());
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
                    let street =
                        Street { hand, from: 0.0, to: line.length(), setback: 0.012, plot: 0.12, lanes: false };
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
                [-1.0, 1.0].map(|hand| (k, Street { hand, from: 0.07, to, setback: 0.048, plot: 0.3, lanes: true }))
            })
            .collect();
        for (k, street) in &main_streets {
            lanes.extend(
                frontage(&mut standing, &mut soil, &mut taken, &mut rng, &mains[*k].0, *street, &main_dense, &fits)
                    .iter()
                    .map(|l| l.to_vec()),
            );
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
            lanes.push(lane.points.clone());
        }
        for (lane, hand, dense) in &behind {
            let street = Street { hand: *hand, from: 0.0, to: lane.length(), setback: 0.03, plot: 0.22, lanes: true };
            lanes.extend(
                frontage(&mut standing, &mut soil, &mut taken, &mut rng, lane, street, dense.as_ref(), &fits)
                    .iter()
                    .map(|l| l.to_vec()),
            );
        }
        // Houses along the roads to the villages, near the gates.
        for road in &lesser {
            for hand in [-1.0, 1.0] {
                let street =
                    Street { hand, from: 0.07, to: road.length().min(1.3), setback: 0.04, plot: 0.22, lanes: false };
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
                    avenue(&mut standing, lane[0], lane[1], &mut rng);
                    lanes.push(lane.to_vec());
                }
                villas += 1;
            }
        }
        // A green outside the walls, with trees around it, where the town takes the air and holds its fairs.
        for _ in 0..200 {
            let a = rng.range(0.5, ring.length() - 0.5);
            if from_leave(a) < 0.8 {
                continue;
            }
            let (p, u) = ring.at(a);
            let n = mul(turn(u), ring_hand);
            let at = add(p, mul(n, rng.range(0.5, 0.8)));
            let oval: Vec<P2> = (0..14)
                .map(|k| {
                    let angle = TAU * k as f32 / 14.0;
                    add(at, add(mul(u, 0.27 * angle.cos()), mul(n, 0.17 * angle.sin())))
                })
                .collect();
            if oval.iter().all(|q| fits(*q)) && taken.free(&oval) {
                taken.claim(&oval);
                soil.lay(&oval, &[[1.0, 0.0]], rgb(0.4, 0.48, 0.25), GRASS);
                for k in (0..14).step_by(2) {
                    grove(&mut standing, lerp(oval[k], at, 0.1), 0.05, 6, &[1, 1, 2], &mut rng, |_| true);
                }
                standing.tree(at, 1.2, 1, rng.unit());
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
                &mut lanes,
                tries,
                &pick,
                &chance,
                &road_at,
                &fits,
            );
        }
        // What room is left among the streets: kitchen gardens in strips running out from the walls, an orchard
        // here and there, now and then a clump of trees.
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
                let strips = rng.pick(&[3, 4, 5]);
                for k in 0..strips {
                    let u0 = -long / 2.0 + long * k as f32 / strips as f32;
                    let strip = framed(p, way, across, (u0, u0 + long / strips as f32), (-wide / 2.0, wide / 2.0));
                    let (kind, crop) = rng.pick(&[
                        (SOWN, (0.5, 0.55, 0.3)),
                        (SOWN, (0.57, 0.49, 0.34)),
                        (VINES, (0.53, 0.47, 0.32)),
                        (MEADOW, (0.44, 0.5, 0.28)),
                    ]);
                    let tone = shade(rgb_of(crop), rng.range(0.9, 1.08));
                    soil.field(middle(&strip), &strip, |_| 1.0, way[1].atan2(way[0]), tone, kind);
                }
            } else if roll < 0.86 {
                let plot = framed(p, way, across, (-0.1, 0.1), (-0.07, 0.07));
                if !plot.iter().all(|q| fits(*q)) || !taken.free(&plot) {
                    continue;
                }
                taken.claim(&plot);
                soil.lay(&plot, &[[1.0, 0.0]], shade(rgb(0.46, 0.5, 0.28), rng.range(0.9, 1.08)), GRASS);
                for i in 0..4 {
                    for j in 0..3 {
                        let at =
                            add(p, add(mul(way, -0.066 + 0.044 * i as f32), mul(across, -0.044 + 0.044 * j as f32)));
                        standing.tree(at, rng.range(0.55, 0.75), 3, rng.unit());
                    }
                }
            } else {
                let disc = ngon(p, 0.1, 8, 0.0);
                if !taken.free(&disc) {
                    continue;
                }
                taken.claim(&disc);
                let count = rng.pick(&[8, 10, 12]);
                grove(&mut standing, p, 0.09, count, &[1, 1, 3, 2, 0], &mut rng, |_| true);
            }
        }
        // Cypresses along the main roads where their streets end.
        for (road, _, _) in &mains {
            let mut a = 2.8;
            while a < road.length() {
                let (p, u) = road.at(a);
                if rng.chance(0.3) {
                    let n = mul(turn(u), rng.pick(&[-1.0, 1.0]));
                    for step in [0.0, 0.06] {
                        let q = add(add(p, mul(n, 0.075)), mul(u, step));
                        if ground.shore(q) > 0.1 && ground.grade(q) < GRADE_MOST && !ground.river(q) && !taken.taken(q)
                        {
                            standing.tree(q, rng.range(0.75, 1.0), 0, rng.unit());
                        }
                    }
                }
                a += 0.22;
            }
        }
        for lane in &lanes {
            lay_road(&mut soil, lane, 0.012, shade(ROAD_COLOR, 0.97), |_| 0.7);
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
                standing.dome(head, head, 0.03, 6, 0.0, 0.78, 0.05, rgb(0.4, 0.55, 0.46), LEAD);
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

    // The country: the villages; the roads laid over the ground, the gates' wider than the lanes; a mill or two
    // on the rises.
    for (v, way) in villages.iter().zip(&ways) {
        village(&mut standing, &mut soil, ground, land, *v, *way, &mut rng);
    }
    for (road, _, _) in &mut roads {
        *road = squared(ground, road);
    }
    for (road, wide, fade) in roads.iter().filter(|(_, _, fade)| *fade > 0.0) {
        let shows = |p: P2| 1.0 - smoothstep(fade - 2.5, *fade, length(sub(p, center)));
        lay_road(&mut soil, road, *wide, ROAD_COLOR, shows);
    }
    // Bridges where the town's streets and roads cross a river (and the network's near it, `site.roads` and the
    // links), on piers, of the town's stone or brick; inland, a great town's main street crosses on a bridge roofed
    // over, as Pavia's did the Ticino.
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
        let mut built: Vec<[P2; 2]> = Vec::new();
        // Over the moat at every gate.
        if great && !coastal {
            for (at, out) in &gates {
                bridge(&mut standing, add(*at, mul(*out, 0.09)), add(*at, mul(*out, 0.21)), false, stone, town.tiles);
            }
        }
        bridges(
            &mut standing,
            ground,
            &crossings,
            (center, half + 6.0),
            (if brick { stone } else { pale_stone }, town.tiles),
            &mut built,
        );
    }
    let mut mills: Vec<P2> = Vec::new();
    for _ in 0..120 {
        if mills.len() > (size / 8.0) as usize {
            break;
        }
        let p = frame.at(rng.range(-(half + 2.0), half + 2.0), {
            let (a, b) = around(0.4, 2.6);
            rng.range(a, b)
        });
        let around =
            [[0.3, 0.0], [-0.3, 0.0], [0.0, 0.3], [0.0, -0.3]].iter().map(|o| ground.metres(add(p, *o))).sum::<f32>()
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
            windmill(&mut standing, p, unit([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]));
        }
    }

    // The ground in the order it is drawn: the fields, then the town's own over them.
    fields.append(soil);
    Some(finish(ground, standing, fields))
}

/// Bridges where `crossings` (each line, whether its bridge is roofed, and whether it is a street of the town's own) cross
/// a river within `within` of `center`, of `stone` with `tiles` on a roofed one; `built` holds those already built.
fn bridges(
    standing: &mut Geometry,
    ground: &Ground,
    crossings: &[(Vec<P2>, bool, bool)],
    (center, within): (P2, f32),
    (stone, tiles): (Rgb, Rgb),
    built: &mut Vec<[P2; 2]>,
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
                    while t < 1.5 && wet.off_course(ground.real(add(mid, mul(way, hand * t))), 1.0) < 1.5 * water {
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
            let Some((a, b)) = deck(turn(runs)) else {
                continue;
            };
            // And on past any water the town sees there, onto dry ground.
            let ashore = |end: P2, out: P2| {
                let mut t = 0.0;
                while t < 0.3 && ground.river(add(end, mul(out, t))) {
                    t += 0.01;
                }
                add(end, mul(out, t))
            };
            let (a, b) = (ashore(a, unit(sub(a, b))), ashore(b, unit(sub(b, a))));
            // Ashore at both ends; one bridge where roads cross the river close together.
            if ground.shore(a) > 0.0
                && ground.shore(b) > 0.0
                && length(sub(mid, center)) < within
                && built.iter().all(|deck| away(deck, mid) > 0.3)
            {
                built.push([a, b]);
                bridge(standing, a, b, *covered, stone, tiles);
            }
        }
    }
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
            let n = turn(runs);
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

/// The squares the country is laid out in, as the Romans laid out the plain (their centuriation, some 710 metres on a
/// side, whose lines the plain's roads, ditches and field bounds kept through the Middle Ages and keep still), at the
/// towns' size.
const CENTURIA: f32 = 2.1;

/// The fields around a town, organized as the country of 1490 was (the user, 20 November: "much more organized and
/// uniform. Mostly they should be rectangular, but varying sizes. Some properties must be around or in the fields"):
/// the land falls into squares (CENTURIA) on a grid `origin`-ward along `v_axis`, each square cut across one way into
/// holdings of every width (some cut again the other way), and each holding is a farm's (a Tuscan podere, a Lombard
/// cascina's): ploughland in long strips side by side along its length, of every width, some cut across again, each
/// its own crop or fallow; or the plain's water meadows; or pasture with its clumps of trees; an olive grove where
/// olives grow; a coppice now and then, more of them on the slopes. On a slope the strips follow the land round,
/// as terraces do. In the Po plain rows of pollard trees stand along some strips' bounds, the vines trained from
/// tree to tree between them (the piantata); elsewhere rows of olives and vines among the crops. Many a holding has
/// its farmstead in a corner (`podere`, `cascina`). No hedge parts the fields: a field ends where its neighbor's
/// color begins. Holdings are laid where their middle or a corner is `worth` farming, each point showing as much as
/// `shows` says; trees and farms stand only where `clear`.
#[allow(clippy::too_many_arguments)]
fn holdings(
    fields: &mut Geometry,
    standing: &mut Geometry,
    ground: &Ground,
    (seed, style): (u32, u8),
    (origin, v_axis): (P2, P2),
    (first_column, columns, first_row, rows): (i32, i32, i32, i32),
    worth: &dyn Fn(P2) -> bool,
    shows: &dyn Fn(P2) -> f32,
    clear: &dyn Fn(P2) -> bool,
) {
    let u_axis = turn(v_axis);
    let at = |x: f32, y: f32| add(origin, add(mul(u_axis, x), mul(v_axis, y)));
    // The Po plain's: its fields bounded by rows of trees with their vines, its farms great courtyards, its meadows
    // watered; no olives there.
    let plain = style == LOMBARD || style == VENETIAN;
    let olives = !plain;
    for i in first_column..columns {
        for j in first_row..rows {
            let mut luck = Rng(mix(seed ^ (i as u32).wrapping_mul(7919) ^ (j as u32).wrapping_mul(104_729)));
            let (x0, y0) = (i as f32 * CENTURIA, j as f32 * CENTURIA);
            if !worth(at(x0 + CENTURIA / 2.0, y0 + CENTURIA / 2.0))
                && [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
                    .iter()
                    .all(|(a, b)| !worth(at(x0 + a * CENTURIA, y0 + b * CENTURIA)))
            {
                continue;
            }
            // The square's holdings: cut across one way into one to four, of every width; now and then one of them
            // cut again the other way.
            let across_v = luck.chance(0.5);
            let count = luck.pick(&[1, 2, 2, 3, 3, 3, 4, 4]);
            let weights: Vec<f32> = (0..count).map(|_| 0.45 + luck.unit()).collect();
            let total: f32 = weights.iter().sum();
            let mut parts: Vec<(f32, f32, f32, f32)> = Vec::new();
            let mut t = 0.0;
            for w in &weights {
                let (t0, t1) = (t, t + w / total);
                t = t1;
                let part = if across_v {
                    (x0, x0 + CENTURIA, y0 + t0 * CENTURIA, y0 + t1 * CENTURIA)
                } else {
                    (x0 + t0 * CENTURIA, x0 + t1 * CENTURIA, y0, y0 + CENTURIA)
                };
                let (long, short) = ((part.1 - part.0).max(part.3 - part.2), (part.1 - part.0).min(part.3 - part.2));
                if long > 1.2 && short > 0.5 && luck.chance(0.3) {
                    let cut = luck.range(0.35, 0.65);
                    if part.1 - part.0 >= part.3 - part.2 {
                        let x = part.0 + cut * (part.1 - part.0);
                        parts.extend([(part.0, x, part.2, part.3), (x, part.1, part.2, part.3)]);
                    } else {
                        let y = part.2 + cut * (part.3 - part.2);
                        parts.extend([(part.0, part.1, part.2, y), (part.0, part.1, y, part.3)]);
                    }
                } else {
                    parts.push(part);
                }
            }
            for (a0, a1, b0, b1) in parts {
                let corners = [at(a0, b0), at(a1, b0), at(a1, b1), at(a0, b1)];
                let center = middle(&corners);
                // Laid wherever any of it is farmed, so the fields fade out across the holdings at the edge (each
                // point as much as `shows`) instead of ending where a holding does.
                if !worth(center) && !corners.iter().any(|c| worth(*c)) {
                    continue;
                }
                let long_way = if a1 - a0 >= b1 - b0 { u_axis } else { v_axis };
                holding((fields, standing), ground, &mut luck, (plain, olives), (&corners, long_way), shows, clear);
            }
        }
    }
}

/// One farm's holding on `corners` (a rectangle, its longer sides along `long_way`): see `holdings`.
fn holding(
    (fields, standing): (&mut Geometry, &mut Geometry),
    ground: &Ground,
    luck: &mut Rng,
    (plain, olives): (bool, bool),
    (corners, long_way): (&[P2; 4], P2),
    shows: &dyn Fn(P2) -> f32,
    clear: &dyn Fn(P2) -> bool,
) {
    let center = middle(corners);
    let extent = |shape: &[P2], way: P2| {
        shape
            .iter()
            .map(|p| dot(sub(*p, center), way))
            .fold((f32::MAX, f32::MIN), |(low, high), x| (low.min(x), high.max(x)))
    };
    let between = |shape: &[P2], way: P2, from: f32, to: f32| {
        clip(&clip(shape, add(center, mul(way, from)), mul(way, -1.0)), add(center, mul(way, to)), way)
    };
    // On a slope the strips run whichever way of the holding goes more along the land (as terraces do); on the level
    // they run its length.
    let grade = ground.grade(center);
    let e = 0.15;
    let fall = [
        ground.raised(add(center, [e, 0.0])) - ground.raised(sub(center, [e, 0.0])),
        ground.raised(add(center, [0.0, e])) - ground.raised(sub(center, [0.0, e])),
    ];
    let along = if grade > 380.0 && length(fall) > 1e-3 && dot(long_way, unit(fall)).abs() > 0.7 {
        turn(long_way)
    } else {
        long_way
    };
    let across = turn(along);
    let furrows = along[1].atan2(along[0]) + PI / 2.0;
    // Toward the edge of the farmed land, and up the slopes, more of it is left to grazing and to the trees, so the
    // fields thin out into the wild instead of ending at a line.
    let margin = 1.0 - smoothstep(0.45, 0.95, shows(center));
    let wooded = 0.3 * smoothstep(450.0, 900.0, grade) + 0.2 * margin;
    let grazed = 0.3 * margin;
    let roll = luck.unit();
    if roll < 0.05 + wooded {
        // A coppice left to the trees.
        let (low, high) = extent(corners, across);
        grove(standing, center, 0.3 * (high - low).min(0.9), 24, &[1, 1, 3, 3, 2], luck, clear);
        return;
    }
    // Each field shows as a whole, as much as its middle is farmed: at the edge of the farmed land whole fields fade
    // out, the last of them left out (faded from its middle to its corners, a long strip smeared out into the wild).
    let lay = |fields: &mut Geometry, piece: &[P2], kind: f32, color: Rgb| {
        let middle = middle(piece);
        let shown = shows(middle);
        if shown > 0.12 {
            fields.field(middle, piece, |_| shown, furrows, color, kind);
        }
    };
    if roll < 0.15 + wooded + grazed {
        // Pasture, with its clumps of trees.
        let grass = shade(rgb(0.45, 0.5, 0.29), luck.range(0.9, 1.08));
        lay(fields, corners, MEADOW, grass);
        for _ in 0..2 {
            let at = lerp(center, luck.pick(corners), luck.range(0.2, 0.7));
            grove(standing, at, 0.1, 9, &[1, 1, 3], luck, clear);
        }
        return;
    }
    if olives && roll < 0.26 + wooded + grazed {
        // An olive grove: its trees dotted over dry grass (the shader's), a few of them standing.
        let dry = shade(rgb(0.58, 0.54, 0.35), luck.range(0.92, 1.06));
        lay(fields, corners, GROVE, dry);
        for _ in 0..7 {
            let at = lerp(center, luck.pick(corners), luck.range(0.1, 0.8));
            if clear(at) {
                standing.tree(at, luck.range(0.55, 0.8), 3, luck.unit());
            }
        }
        return;
    }
    // Ploughland: strips of every width along its length, some cut across again; in the plain some of them meadows
    // kept green by the water led over them.
    let crops: &[(f32, (f32, f32, f32), f32)] = if plain {
        &[
            (SOWN, (0.72, 0.63, 0.39), 0.24),
            (SOWN, (0.52, 0.56, 0.31), 0.2),
            (SOWN, (0.62, 0.56, 0.36), 0.14),
            (SOWN, (0.5, 0.42, 0.31), 0.12),
            (MEADOW, (0.42, 0.52, 0.27), 0.22),
            (VINES, (0.53, 0.47, 0.32), 0.08),
        ]
    } else {
        &[
            (SOWN, (0.73, 0.63, 0.38), 0.28),
            (SOWN, (0.55, 0.55, 0.32), 0.16),
            (SOWN, (0.63, 0.55, 0.37), 0.16),
            (SOWN, (0.53, 0.43, 0.31), 0.14),
            (VINES, (0.53, 0.47, 0.32), 0.16),
            (MEADOW, (0.47, 0.52, 0.3), 0.1),
        ]
    };
    let crop = |luck: &mut Rng| {
        let mut roll = luck.unit();
        for (kind, color, chance) in crops {
            if roll < *chance {
                return (*kind, *color);
            }
            roll -= chance;
        }
        (crops[0].0, crops[0].1)
    };
    let (low, high) = extent(corners, across);
    let mut x = low;
    let mut bounds: Vec<f32> = Vec::new();
    while x < high - 0.01 {
        let mut width = 0.08 + 0.32 * luck.unit().powi(2);
        if high - (x + width) < 0.07 {
            width = high - x;
        }
        let strip = between(corners, across, x, x + width);
        x += width;
        if x < high - 0.01 {
            bounds.push(x);
        }
        if strip.len() < 3 {
            continue;
        }
        let (from, to) = extent(&strip, along);
        let cuts = if to - from > 0.6 && luck.chance(0.45) { luck.pick(&[2, 2, 3]) } else { 1 };
        let mut ends = vec![from - 1.0];
        for k in 1..cuts {
            ends.push(from + (to - from) * (k as f32 + luck.range(-0.2, 0.2)) / cuts as f32);
        }
        ends.push(to + 1.0);
        for pair in ends.windows(2) {
            let piece = between(&strip, along, pair[0], pair[1]);
            if piece.len() < 3 {
                continue;
            }
            let (kind, color) = crop(luck);
            let tone = shade(rgb_of(color), luck.range(0.9, 1.08));
            lay(fields, &piece, kind, tone);
        }
    }
    // Rows of trees along some bounds between strips: in the plain pollards with the vines trained between them; else
    // a row of olives now and then.
    let (from, to) = extent(corners, along);
    for b in bounds {
        let (chance, kind, gap) = if plain {
            (0.3, 1, 0.095)
        } else if olives {
            (0.12, 3, 0.08)
        } else {
            (0.0, 1, 1.0)
        };
        if !luck.chance(chance) {
            continue;
        }
        let count = ((to - from - 0.08) / gap) as usize;
        for k in 0..count {
            let a = from + 0.04 + gap * (k as f32 + 0.5);
            let p = add(center, add(mul(across, b), mul(along, a)));
            if clear(p) {
                standing.tree(p, luck.range(0.5, 0.66), kind, luck.unit());
            }
        }
    }
    // Its farmstead in a corner, square to the holding: in the plain a great cascina round its yard on the larger
    // holdings, elsewhere (and on the plain's smaller ones) a podere's house with its threshing floor.
    let (length_u, length_v) = (length(sub(corners[1], corners[0])), length(sub(corners[3], corners[0])));
    let area = length_u * length_v;
    let great = plain && area > 1.1 && luck.chance(0.6);
    let (wide, deep) = if great { (0.34, 0.26) } else { (0.24, 0.2) };
    if area < 0.3 || !luck.chance(if plain { 0.45 } else { 0.55 }) {
        return;
    }
    let k = (luck.unit() * 4.0) as usize % 4;
    let c = corners[k];
    let (d1, d2) = (unit(sub(corners[(k + 1) % 4], c)), unit(sub(corners[(k + 3) % 4], c)));
    let (room1, room2) = (length(sub(corners[(k + 1) % 4], c)), length(sub(corners[(k + 3) % 4], c)));
    // Its long side along the holding's longer.
    let (way, back, room_way, room_back) =
        if dot(d1, long_way).abs() > 0.5 { (d1, d2, room1, room2) } else { (d2, d1, room2, room1) };
    let inset = 0.06;
    if room_way < wide + 2.0 * inset || room_back < deep + 2.0 * inset {
        return;
    }
    let foot_at = add(c, add(mul(way, inset), mul(back, inset)));
    let foot = framed(foot_at, way, back, (0.0, wide), (0.0, deep));
    if !foot.iter().chain([&middle(&foot)]).all(|p| clear(*p)) {
        return;
    }
    if great {
        cascina(standing, fields, foot_at, way, back, luck);
    } else {
        podere(standing, fields, foot_at, way, back, luck, clear);
    }
}

/// A podere's farmhouse (the casa colonica), as the sharecroppers' farms of Tuscany and the hills stood each among
/// its own fields: a house of two storeys under a hipped roof, its dovecote tower rising from its middle; the stable
/// and the hay barn lower against one end; before it the threshing floor (the aia) of beaten earth with the straw
/// stacks; the kitchen garden behind; a cypress or an oak by it. Its ground runs `way` (0.24) by `back` (0.2) from
/// `at`.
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
    let (kind, crop) = rng.pick(&[(VINES, (0.53, 0.47, 0.32)), (SOWN, (0.5, 0.55, 0.3))]);
    soil.field(
        middle(&garden),
        &garden,
        |_| 1.0,
        way[1].atan2(way[0]),
        shade(rgb_of(crop), rng.range(0.9, 1.08)),
        kind,
    );
    let tree_at = p(-0.015, rng.range(0.05, 0.17));
    if clear(tree_at) {
        out.tree(tree_at, rng.range(0.8, 1.0), rng.pick(&[0, 0, 1]), rng.unit());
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
}

/// A town built: onto the map, at the size it is drawn, its trees apart. Each thing that stands stands on the highest
/// ground under it (its foot moved there; city.gdshader carries its walls down to the ground under its lower corners,
/// so nothing is buried in a hillside).
fn finish(ground: &Ground, mut standing: Geometry, mut soil: Geometry) -> City {
    let mut highest: HashMap<(u32, u32), (f32, P2)> = HashMap::new();
    for (p, foot) in standing.positions.iter().zip(&standing.feet) {
        if p[1] == 0.0 {
            let metres = ground.raised([p[0], p[2]]);
            let top = highest.entry((foot[0].to_bits(), foot[1].to_bits())).or_insert((f32::MIN, [foot[0], foot[1]]));
            if metres > top.0 {
                *top = (metres, [p[0], p[2]]);
            }
        }
    }
    for foot in &mut standing.feet {
        if let Some((_, at)) = highest.get(&(foot[0].to_bits(), foot[1].to_bits())) {
            (foot[0], foot[1]) = (at[0], at[1]);
        }
    }
    for p in standing.positions.iter_mut().chain(soil.positions.iter_mut()) {
        let at = ground.real([p[0], p[2]]);
        *p = [at[0], p[1] * ground.scale, at[1]];
    }
    for foot in &mut standing.feet {
        let at = ground.real([foot[0], foot[1]]);
        (foot[0], foot[1], foot[2]) = (at[0], at[1], foot[2] / ground.scale);
    }
    let trees = standing.trees();
    City { standing, ground: soil, trees }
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
        };
        let built = city(&ground(&parts), &site).expect("a city by the sea");
        let g = &built.standing;
        assert!(g.indices.len() > 10_000, "{} indices", g.indices.len());
        assert_eq!(g.positions.len(), g.feet.len());
        // Plaster stands on the land, behind the waterfront; sails are on the water.
        let plaster = (0..g.feet.len()).filter(|&k| g.colors[k][3] == PLASTER);
        assert!(plaster.clone().count() > 2000);
        for k in plaster {
            assert!(g.feet[k][1] < 40.0 - WATERFRONT + 0.05, "a house at {:?} is in the water", g.feet[k]);
        }
        assert!((0..g.feet.len()).any(|k| g.feet[k][1] > 40.5), "no ship rides in the roadstead");
        assert!(!built.ground.indices.is_empty());
        // The same city again.
        let again = city(&ground(&parts), &site).unwrap();
        assert_eq!(again.standing.positions, built.standing.positions);
    }

    #[test]
    fn roads_join_the_towns_over_the_land_the_same_every_time() {
        let parts = coast(40.0);
        let ground = Ground { anchor: [0.0, 0.0], scale: 1.3, ..ground(&parts) };
        let seat = |at: [f32; 2], pop: f32, county: u16| crate::roads::Seat { at, pop, county };
        // Three great cities and a lesser town between two of them, off the way.
        let seats = [
            seat([10.0, 20.0], 60_000.0, 1),
            seat([50.0, 20.0], 60_000.0, 1),
            seat([30.0, 8.0], 60_000.0, 1),
            seat([30.0, 30.0], 10_000.0, 1),
        ];
        let roads = crate::roads::network(&ground, &seats, &[true; 4], 1.3);
        let joins =
            |a: usize, b: usize| roads.iter().any(|r| r.ends == [Some(a), Some(b)] || r.ends == [Some(b), Some(a)]);
        // The third stands between the first two: the great roads go by it, and the lesser town hangs on one.
        assert!(joins(0, 2) && joins(2, 1) && !joins(0, 1), "{:?}", roads.iter().map(|r| r.ends).collect::<Vec<_>>());
        assert!(roads.iter().any(|r| r.ends == [Some(3), None] && !r.great));
        for road in &roads {
            assert!(road.points.iter().all(|p| ground.shore(ground.local(*p)) > 0.0), "a road goes into the sea");
        }
        let again = crate::roads::network(&ground, &seats, &[true; 4], 1.3);
        assert_eq!(
            roads.iter().map(|r| r.points.clone()).collect::<Vec<_>>(),
            again.iter().map(|r| r.points.clone()).collect::<Vec<_>>()
        );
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
        let built = finish(&ground(&parts), standing, Geometry::default());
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
        };
        let built = city(&ground(&parts), &site).expect("Venice");
        let g = &built.standing;
        let plaster: Vec<usize> = (0..g.feet.len()).filter(|&k| g.colors[k][3] == PLASTER).collect();
        assert!(plaster.len() > 2000, "{} plaster vertices", plaster.len());
        // Its houses stand on its islands off the mainland's shore, and in Mestre on the mainland.
        let afloat = plaster.iter().filter(|&&k| g.feet[k][1] > 40.3).count();
        let ashore = plaster.iter().filter(|&&k| g.feet[k][1] < 39.7).count();
        assert!(afloat > 1000 && ashore > 100, "{afloat} on the islands, {ashore} on the mainland");
        assert!(!built.ground.indices.is_empty());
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
            seed: 11,
            walls: 2,
            links: vec![],
            roads: vec![],
            near: vec![],
            style: LOMBARD,
            special: 0,
            haven: 0,
        };
        let built = city(&ground, &site).expect("a town on its river");
        let g = &built.standing;
        // Its bridges: piers in the stream (stone, from below the water to 0.03), decks (stone, their top at 0.04)
        // out past both its banks and no further than a short way onto the land.
        let stone = |k: usize, y: f32| g.colors[k][3] == STONE && (g.positions[k][1] - y).abs() < 1e-4;
        let piers = (0..g.positions.len()).filter(|&k| stone(k, 0.03) && (g.positions[k][0] - x).abs() < half);
        assert!(piers.count() > 0, "no bridge stands in the river");
        let ashore = |side: f32| {
            (0..g.positions.len()).any(|k| {
                let off = (g.positions[k][0] - x) * side;
                stone(k, 0.04) && off > 1.5 * half && off < 0.4
            })
        };
        assert!(ashore(1.0) && ashore(-1.0), "a bridge stops short of a bank");
        // Each square across the stream (the user, 20 November: "diagonal bridges do not make sense"): its piers in
        // the water all in one line across it, none further along the river than a pier is wide.
        let mut piers: Vec<f32> = (0..g.positions.len())
            .filter(|&k| stone(k, 0.03) && (g.positions[k][0] - x).abs() < half)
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
        let across = plaster.iter().filter(|&&k| g.feet[k][0] > x + half && g.feet[k][0] < x + 1.5).count();
        assert!(across > 200, "{across} plaster vertices across the river");
        // Both banks built up alike, one town (the user, 20 November: "Since both sides are the same city, they
        // should be equally developed").
        let near = plaster.iter().filter(|&&k| g.feet[k][0] < x - half && g.feet[k][0] > x - 1.5).count();
        assert!(across * 2 > near, "{across} plaster vertices across the river, {near} on the near bank");
        // One circuit of walls round both banks: it goes over the river on its arches (their piers' tops a little
        // over their spring), at both ends, with its water gate's portcullis over the channel.
        let spring = inland::SPRING;
        let arches: Vec<usize> = (0..g.positions.len())
            .filter(|&k| stone(k, spring + 0.015) && (g.positions[k][0] - x).abs() < half)
            .collect();
        assert!(!arches.is_empty(), "the walls stop at the river instead of going over it");
        let ends = arches.iter().map(|&k| g.positions[k][2]);
        let (first, last) = ends.clone().fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(z), b.max(z)));
        assert!(last - first > 1.0, "the walls go over the river at one end only ({first} to {last})");
        let portcullis = (0..g.positions.len()).any(|k| {
            let y = g.positions[k][1];
            g.colors[k][3] == PLAIN && (g.positions[k][0] - x).abs() < half && y > spring && y < spring + 0.09
        });
        assert!(portcullis, "no water gate where the walls go over the river");
    }

    #[test]
    fn the_country_is_laid_out_in_rectangles_square_to_one_another() {
        let parts = coast(60.0);
        let site = Site {
            at: [32.0, 30.0],
            county: 1,
            pop: 60_000,
            seed: 3,
            walls: 1,
            links: vec![],
            roads: vec![],
            near: vec![],
            style: LOMBARD,
            special: 0,
            haven: 0,
        };
        let built = city(&ground(&parts), &site).expect("a town");
        let g = &built.ground;
        let at = |v: usize| [g.positions[v][0], g.positions[v][2]];
        // Each field's sides (a fan from its middle: the side is the two points at its edge), out past the gardens.
        let sides: Vec<(f32, f32)> = g
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| g.colors[t[1] as usize][3] == PLOT && g.feet[t[1] as usize][0] == 0.0)
            .map(|t| (at(t[1] as usize), at(t[2] as usize)))
            .filter(|(a, b)| length(sub(*b, *a)) > 0.05)
            .map(|(a, b)| (length(sub(a, site.at)), (b[1] - a[1]).atan2(b[0] - a[0])))
            .collect();
        assert!(sides.len() > 500, "{} sides of fields", sides.len());
        let mut far: Vec<f32> = sides.iter().map(|s| s.0).collect();
        far.sort_by(f32::total_cmp);
        let out = far[far.len() / 3];
        let angles: Vec<f32> = sides.iter().filter(|s| s.0 > out).map(|s| s.1).collect();
        let (c, s) = angles.iter().fold((0.0, 0.0), |(c, s), a| (c + (4.0 * a).cos(), s + (4.0 * a).sin()));
        let axis = s.atan2(c) / 4.0;
        let square = angles
            .iter()
            .filter(|a| {
                let off = (*a - axis).rem_euclid(PI / 2.0);
                off.min(PI / 2.0 - off) < 0.035
            })
            .count();
        assert!(
            square as f32 > 0.85 * angles.len() as f32,
            "{square} of {} sides of the fields run square to the land's lie",
            angles.len()
        );
        // And farmsteads stand among the fields: earth yards beyond the town's own ground.
        let yards =
            (0..g.positions.len()).filter(|&v| g.colors[v][3] == EARTH && length(sub(at(v), site.at)) > out).count();
        assert!(yards > 20, "{yards} corners of farmyards out in the country");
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
            };
            let built = city(&ground(&parts), &site).expect("a town");
            let g = &built.standing;
            let mut far: Vec<f32> = (0..g.feet.len())
                .filter(|&k| g.colors[k][3] == PLASTER)
                .map(|k| length(sub([g.feet[k][0], g.feet[k][1]], site.at)))
                .collect();
            far.sort_by(f32::total_cmp);
            // How far out half its houses stand (the rest in its suburbs and villages, or nearer).
            far[far.len() / 2]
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
        };
        let ground = ground(&parts);
        let built = city(&ground, &site).expect("a town");
        let flat = crate::flats::flat(&ground, &built).expect("its level ground");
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
}
