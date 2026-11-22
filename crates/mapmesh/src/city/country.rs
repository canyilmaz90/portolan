//! The country about a town as it was farmed in 1490 (the user, 21 November: fields that "follow the rivers, lakes,
//! roads, or other land-forms", "a little trapezoid like, but mostly close to the rectangle", their aspect ratios
//! sane, "3.0 > r > 1.0 ... p50 = 2.0", their colors "matching the plain grounds surrounding the city, so they can
//! fade into each other smoothly"; never over a road, which must never look cut off).
//!
//! - **Roads first, fields between them.** The town's ways are laid before its fields, which fill the land between
//!   them, the rivers, lakes and sea, the slopes too steep to plough, the town and what it has built outside its
//!   walls; each field keeps off every way by its half width and a verge.
//! - **Fields are swept from a line.** A way's verge, a river's or a lake's water meadows, a ditch across the open
//!   plain or along a hillside: a farm's lot of fields lies side by side along it, each a strip from the line back
//!   to its far end (its furlong), stopped short by whatever lies there first (a way, the water, the town, a slope,
//!   another farm's fields), its far end straight across. Behind it, beyond a headland, a second tier and a third.
//!   The fields of one lot share their sides; between lots a narrow, uneven margin is left (a ditch, a headland, now
//!   and then a field path) where the plain's own ground shows.
//! - **Sane proportions.** A field's proportion (its long side over its short) is drawn from N(2, 0.45) within 1
//!   and 3: the Emilian piantata's strips ran some 30-35 by 60-80 metres (IGM, Atlante dei tipi geografici). Its
//!   area is lognormal, smaller in the hills and on the slopes. What is left too small or too thin for a field is
//!   left to grass, scrub and trees.
//! - **Never perfect.** A field is a quadrilateral close to a rectangle: its corners wander a little and its sides
//!   bow, the whole lot's ground warped by one smooth noise so that neighbors keep their common sides.
//! - **Following the land.** Along a way the fields front onto it, their fronts and backs following its bends. By a
//!   river or a lake a belt of water meadow with its willows and poplars, then fields following the bank. On a
//!   slope the fields lie along the contour, as terraces, smaller. In the open Po plain the lots keep the town's old
//!   grid (its centuriation), each turned a degree or so, and a way across the grid cuts its fields slantwise, as
//!   the roads cross the fields of the Lombard plain in its photographs of 1954 (Volo GAI); in the hills they keep
//!   to the slowly turning lie of the land.
//! - **Farms first.** The farmsteads stand square to the lanes and a little back from them (a cascina every 1.2-2
//!   units in the plain, a podere every 0.8-1.2 in the hills), some deeper in their fields, each with its track to
//!   the nearest way. The farmed land reaches out along the ways and around the farms and villages and thins out
//!   between them, ending raggedly, its last fields broken by meadow, scrub and copses.
//! - **Crops by farm and place:** wheat ripe and green, barley, stubble, fallow, ploughland, meadows and vines; the
//!   plain's water meadows by its rivers; olives on the slopes of Tuscany and the south, none in the Po plain; more
//!   pasture and coppice toward the margins and on the steep ground. Each field's color is its crop's own, as it
//!   looks over the Po plain (measured from a satellite photograph of farmland: city_ground.gdshader pulls it a
//!   little toward the plain under it, against PLAIN_LOOK, and eases it into the plain where the farmland thins).
//! - **Trees:** rows of pollards with their vines along some fields' long sides in the plain (the piantata, a tree
//!   every 30 metres or so, never in a perfect line), rows along some ways and ditches, willows and poplars by the
//!   water, clumps at field corners and on what is left; never on a way.
//!
//! All of it comes from the town's seed: the same country every time.

use super::*;

/// What a town gives its country to be laid on (in its layout's units, some 338 metres of the town's own measure).
pub(super) struct Country<'a> {
    pub ground: &'a Ground<'a>,
    pub seed: u32,
    /// Its region's style: `LOMBARD` and `VENETIAN` are the Po plain's.
    pub style: u8,
    /// The town's heart, and how far from it each way its country is laid.
    pub heart: P2,
    pub reach: f32,
    /// The way the plain's old grid runs about the town (its centuriation, as its own streets): a unit vector.
    pub axis: P2,
    /// How farmed the land is for the town itself: 1 out from its walls, falling off past its belt of fields, below 0
    /// beyond. Its ways, farms and villages carry the fields further.
    pub farmed: &'a dyn Fn(P2) -> f32,
    /// Whether the land may be farmed at all: the town holds it, and it is not the town's own ground.
    pub open: &'a dyn Fn(P2) -> bool,
    /// What the town has built outside its walls (its borghi, houses with their yards and gardens, villages, villas):
    /// fields keep a little off it.
    pub taken: Option<&'a Taken>,
    /// Its villages, whose fields lie about them.
    pub villages: &'a [P2],
}

/// The country about a town laid out (`plan`) and drawn: its fields onto `fields` (the ground), its farmsteads and
/// trees onto `standing`. Returns the tracks to its farmsteads and its field paths, for the town to lay as roads.
pub(super) fn lay(country: &Country, ways: &[Way], fields: &mut Geometry, standing: &mut Geometry) -> Vec<Way> {
    let plan = plan(country, ways);
    draw(country, &plan, fields, standing);
    plan.added
}

/// The plan's grid, and how far apart the points along a line fields are swept from.
const CELL: f32 = 0.025;
const STEP: f32 = 0.02;
/// How far a field keeps off a way beyond its half width: its verge and its ditch.
const VERGE: f32 = 0.008;
/// The buckets ways and shapes are found in (a way within BUCKET of a point is always found), and the coarse grids
/// (how farmed, how steep).
const BUCKET: f32 = 0.15;
const SHAPE_BUCKET: f32 = 0.1;
const COARSE: f32 = 5.0 * CELL;
/// The grid that tells a point well clear of the ways (`Plan::clear`): its cell, half its diagonal, how far out it
/// is reckoned, and from how far clear a point is taken as that far without looking closer (every test of
/// `clearance` is for less).
const CLEAR_CELL: f32 = 0.04;
const CLEAR_HALF: f32 = 0.7072 * CLEAR_CELL;
const FAR_CLEAR: f32 = 0.14;
const CLEAR_ENOUGH: f32 = 0.08;
/// How far from a river the plain's water meadows reach.
const WATER_MEADOWS: f32 = 0.5;
/// The widest way's corridor.
const WIDEST: f32 = 0.034 + VERGE;
/// What a cell of the land is.
const OPEN: u8 = 0;
const CLOSED: u8 = 1;
const WATER: u8 = 2;
const STEEP: u8 = 3;
/// Slopes (metres a map pixel, `Ground::grade`): the fields run along the contour from TERRACED; none are ploughed
/// past STEEPEST, where the woods and the pasture are.
const TERRACED: f32 = 300.0;
const STEEPEST: f32 = 1000.0;
/// Proportions and areas (square units) of the fields: a lot's proportion spreads by LOT_SPREAD about ASPECT and
/// each field's by STRIP_SPREAD (in its logarithm) about its lot's, together the 0.45 of N(2, 0.45).
const ASPECT: f32 = 2.0;
const LOT_SPREAD: f32 = 0.36;
const STRIP_SPREAD: f32 = 0.12;
const LAID_SQUATTER: f32 = 1.06;
const MOST_ASPECT: f32 = 2.95;
const PLAIN_AREA: f32 = 0.06;
const HILL_AREA: f32 = 0.035;
const AREA_SPREAD: f32 = 0.5;
const LEAST_AREA: f32 = 0.012;

/// The plain the crops' colors are set against (city_ground.gdshader's PLAIN_LOOK): the Po plain's open ground as
/// the terrain draws it, lit flat. A field is its crop's color over that plain, a little more or less where the
/// plain is lighter or darker, warmer or greener. (Only the tests read it.)
#[cfg(test)]
const REFERENCE: (f32, f32, f32) = (0.37, 0.39, 0.235);

/// What grows on a field, and its color (as it looks over REFERENCE's plain, lit flat).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Crop {
    Wheat,
    Green,
    Barley,
    Stubble,
    Fallow,
    Ploughed,
    Meadow,
    WaterMeadow,
    Pasture,
    Vines,
    Olives,
}

impl Crop {
    const ALL: [Crop; 11] = [
        Crop::Wheat,
        Crop::Green,
        Crop::Barley,
        Crop::Stubble,
        Crop::Fallow,
        Crop::Ploughed,
        Crop::Meadow,
        Crop::WaterMeadow,
        Crop::Pasture,
        Crop::Vines,
        Crop::Olives,
    ];

    /// Its color and its kind (city_ground.gdshader's mark: furrows, grass, rows of vines, olive crowns).
    ///
    /// The colors are a satellite photograph of Mediterranean farmland in early summer (the user's, 22 November),
    /// measured: k-means over 170 fields' interiors (roads, buildings, crowns and hedges masked) gives about half the
    /// land green and half straw and earth, in nine clusters (sRGB): pale straw c8aa90 (21% of the fields), light tan
    /// bc9f88 (9%), grey tan a3937e (8%), mid earth 987e6e (7%), dark earth 897265 (4%); pale green 64806b (6%), mid
    /// 50695e (7%), rich 3e574f (23%), darkest 2e4845 (16%). Each field is even inside (its light's spread 0.025),
    /// neighbours differ by 0.165 in light (median) and one in two in kind. Taken here with the photograph's blue
    /// cast out (its tans pink, its greens teal: blue x0.78, red x1.04 in linear), its light set to the plain's
    /// (x0.85), the greens' hue turned from teal to the grass's, the ripe corn's to straw-gold.
    fn look(self) -> ((f32, f32, f32), f32) {
        match self {
            // Ripe wheat, straw-gold; the young corn (wheat, barley, millet) rich green; barley paler; the stubble
            // after the harvest, pale tan; fallow, grey tan with its weeds; ploughland, mid earth.
            Crop::Wheat => ((0.706, 0.591, 0.376), SOWN),
            Crop::Green => ((0.184, 0.285, 0.164), SOWN),
            Crop::Barley => ((0.709, 0.626, 0.434), SOWN),
            Crop::Stubble => ((0.708, 0.585, 0.434), SOWN),
            Crop::Fallow => ((0.558, 0.496, 0.372), MEADOW),
            Crop::Ploughed => ((0.511, 0.405, 0.3), SOWN),
            // Hay meadows, pale green; the plain's water meadows (the marcite), deep; rough pasture, olive.
            Crop::Meadow => ((0.297, 0.405, 0.243), MEADOW),
            Crop::WaterMeadow => ((0.213, 0.337, 0.194), MEADOW),
            Crop::Pasture => ((0.372, 0.421, 0.275), MEADOW),
            // Vines in rows over their earth; an olive grove's dry grass (its trees stand on it).
            Crop::Vines => ((0.593, 0.486, 0.364), VINES),
            Crop::Olives => ((0.544, 0.499, 0.378), MEADOW),
        }
    }

    /// How far a field's light strays from its crop's, each way (as the photograph's clusters spread): ploughland
    /// from dark earth to light tan, the young corn from the darkest green to mid, the rest less.
    fn spread(self) -> (f32, f32) {
        match self {
            Crop::Wheat | Crop::Barley => (0.94, 1.06),
            Crop::Stubble => (0.88, 1.07),
            Crop::Ploughed => (0.86, 1.18),
            Crop::Green => (0.8, 1.14),
            Crop::WaterMeadow => (0.86, 1.1),
            _ => (0.9, 1.1),
        }
    }
}

/// A field laid out: its outline (its front from its first corner to its second, then its sides and back, the
/// corners at `corners`), what grows on it, the way its furrows run, how much of it shows and the way it fronts (if
/// any).
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))] // Its corners, front and how it was laid are for the tests.
struct Plot {
    outline: Vec<P2>,
    corners: [usize; 4],
    crop: Crop,
    color: (f32, f32, f32),
    furrows: f32,
    shown: f32,
    front: Option<usize>,
    /// How it was laid: 0 back from its line, 1 along it (a terrace, a water meadow), 2 slantwise across the grid.
    laid: u8,
}

#[derive(Clone, Copy, Debug)]
struct Tree {
    at: P2,
    size: f32,
    kind: u32,
    tone: f32,
}

/// A farmstead: its corner, the way its front runs and its back, whether a great cascina round its yard, and the
/// shares of its crops.
#[derive(Clone, Debug)]
struct Farm {
    at: P2,
    way: P2,
    back: P2,
    great: bool,
    yard: P2,
    crops: [f32; 11],
    seed: u32,
}

/// A shape on the land fields keep off: a field, a farmstead's ground, a copse; `pad` more off it than its outline
/// (how far its outline may wander).
struct Shape {
    outline: Vec<P2>,
    low: P2,
    high: P2,
    pad: f32,
    lot: u32,
}

/// A grid over the country.
struct Grid<T> {
    low: P2,
    cell: f32,
    n: usize,
    m: usize,
    data: Vec<T>,
}

impl<T: Copy> Grid<T> {
    fn new(low: P2, high: P2, cell: f32, fill: T) -> Self {
        let n = ((high[0] - low[0]) / cell).ceil().max(1.0) as usize;
        let m = ((high[1] - low[1]) / cell).ceil().max(1.0) as usize;
        Self { low, cell, n, m, data: vec![fill; n * m] }
    }

    fn point(&self, k: usize) -> P2 {
        [self.low[0] + ((k % self.n) as f32 + 0.5) * self.cell, self.low[1] + ((k / self.n) as f32 + 0.5) * self.cell]
    }

    fn index(&self, p: P2) -> Option<usize> {
        let (x, y) = ((p[0] - self.low[0]) / self.cell, (p[1] - self.low[1]) / self.cell);
        (x >= 0.0 && y >= 0.0 && (x as usize) < self.n && (y as usize) < self.m)
            .then(|| y as usize * self.n + x as usize)
    }

    fn get(&self, p: P2) -> Option<T> {
        self.index(p).map(|k| self.data[k])
    }
}

impl Grid<f32> {
    /// Bilinear between the cells' middles, held at the edges.
    fn sample(&self, p: P2) -> f32 {
        let x = ((p[0] - self.low[0]) / self.cell - 0.5).clamp(0.0, (self.n - 1) as f32);
        let y = ((p[1] - self.low[1]) / self.cell - 0.5).clamp(0.0, (self.m - 1) as f32);
        let (i, j) = (x.floor() as usize, y.floor() as usize);
        let (i1, j1) = ((i + 1).min(self.n - 1), (j + 1).min(self.m - 1));
        let (tx, ty) = (x - i as f32, y - j as f32);
        let v = |i: usize, j: usize| self.data[j * self.n + i];
        (v(i, j) * (1.0 - tx) + v(i1, j) * tx) * (1.0 - ty) + (v(i, j1) * (1.0 - tx) + v(i1, j1) * tx) * ty
    }
}

/// Lists of things by the bucket (`size` a side) they reach into.
struct Buckets {
    low: P2,
    size: f32,
    n: usize,
    m: usize,
    lists: Vec<Vec<u32>>,
}

impl Buckets {
    fn new(low: P2, high: P2, size: f32) -> Self {
        let n = ((high[0] - low[0]) / size).ceil().max(1.0) as usize;
        let m = ((high[1] - low[1]) / size).ceil().max(1.0) as usize;
        Self { low, size, n, m, lists: vec![Vec::new(); n * m] }
    }

    fn cell(&self, p: P2) -> (i64, i64) {
        (((p[0] - self.low[0]) / self.size).floor() as i64, ((p[1] - self.low[1]) / self.size).floor() as i64)
    }

    fn insert(&mut self, low: P2, high: P2, id: u32) {
        let ((i0, j0), (i1, j1)) = (self.cell(low), self.cell(high));
        for j in j0.max(0)..=j1.min(self.m as i64 - 1) {
            for i in i0.max(0)..=i1.min(self.n as i64 - 1) {
                self.lists[j as usize * self.n + i as usize].push(id);
            }
        }
    }

    /// What is in the buckets about `p` (its own and the eight around it): all that comes within a bucket of it.
    fn near(&self, p: P2) -> impl Iterator<Item = u32> + '_ {
        let (ci, cj) = self.cell(p);
        (-1..=1i64).flat_map(move |dj| {
            (-1..=1i64).flat_map(move |di| {
                let (i, j) = (ci + di, cj + dj);
                let inside = i >= 0 && j >= 0 && i < self.n as i64 && j < self.m as i64;
                let list: &[u32] = if inside { &self.lists[j as usize * self.n + i as usize] } else { &[] };
                list.iter().copied()
            })
        })
    }

    /// What is in the buckets a box reaches into (a thing in several of them, as often).
    fn within(&self, low: P2, high: P2) -> impl Iterator<Item = u32> + '_ {
        let ((i0, j0), (i1, j1)) = (self.cell(low), self.cell(high));
        let (i0, i1) = (i0.max(0), i1.min(self.n as i64 - 1));
        (j0.max(0)..=j1.min(self.m as i64 - 1)).flat_map(move |j| {
            (i0..=i1).flat_map(move |i| self.lists[j as usize * self.n + i as usize].iter().copied())
        })
    }
}

/// A line fields are swept from: its points (STEP apart), the way it faces (away from what it fronts), the way the
/// fields run from each point, whether a field may begin there, the way it fronts (if one), whether the fields keep
/// to its bends (else, in the open plain, to the grid), and whether it is a bank's (its first tier water meadows).
#[derive(Clone)]
struct Base {
    pts: Vec<P2>,
    normals: Vec<P2>,
    ok: Vec<bool>,
    front: Option<usize>,
    follow: bool,
    bank: bool,
}

/// One farm's lot of fields along a base: how far back its fields run (their furlong), whether they lie long along
/// the base (terraces, water meadows), their proportion, how many fields side by side and how many tiers deep; in
/// the open plain the one way its fields run (else each runs square to the base); its own number, its farm; whether
/// its fields are water meadows, or grazed among the trees of a coppice; how much of it is grazed; whether rows of
/// trees with their vines stand along its fields, whether rows of olives run through them.
#[derive(Clone, Copy, Debug)]
struct Lot {
    long: f32,
    along: bool,
    aspect: f32,
    count: u32,
    tiers: u32,
    fixed: Option<P2>,
    id: u32,
    farm: Option<usize>,
    meadows: bool,
    copse: bool,
    grazed: f32,
    piantata: bool,
    olives: bool,
}

/// How far the corners of the fields wander from where they are laid, at most (on the level), and how far their
/// sides bow; how far a field keeps off another's outline.
const JITTER: f32 = 0.0075;
const BOW: f32 = 0.004;
const WANDER: f32 = JITTER + BOW;
const SHAPE_PAD: f32 = 0.002;

/// A strip of a lot: from base point `from` to `to`, its back `ends` from each point along its sides.
struct Strip {
    from: usize,
    to: usize,
    ends: Vec<f32>,
}

struct Plan<'p, 'a> {
    c: &'p Country<'a>,
    low: P2,
    high: P2,
    plain: bool,
    olives: bool,
    land: Grid<u8>,
    grade: Grid<f32>,
    uphill: Grid<P2>,
    farmed: Grid<f32>,
    /// Where a river runs within WATER_MEADOWS.
    by_water: Grid<bool>,
    ways: Vec<Way>,
    segs: Vec<(P2, P2, f32)>,
    seg_buckets: Buckets,
    /// How far each cell's middle is from every way's corridor, up to FAR_CLEAR: to tell at once that a point is
    /// well clear of them all.
    clear: Grid<f32>,
    shapes: Vec<Shape>,
    shape_buckets: Buckets,
    owner: Grid<u32>,
    fields: Vec<Plot>,
    trees: Vec<Tree>,
    farms: Vec<Farm>,
    added: Vec<Way>,
    lots: u32,
    later: Vec<(Base, u32)>,
    /// Sane strips that did not fit, and of them how many were laid shorter instead.
    dropped: (u32, u32),
    /// The fields laid in the holes the sweeps left.
    filled: u32,
    /// Which query last met each shape (so that a query meets each once), and the last query's number.
    met: std::cell::RefCell<(u32, Vec<u32>)>,
}

/// A number from N(0, 1).
fn normal(rng: &mut Rng) -> f32 {
    let (a, b) = (rng.unit().max(1e-7), rng.unit());
    (-2.0 * a.ln()).sqrt() * (TAU * b).cos()
}

fn cross(a: P2, b: P2) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

fn rotate(v: P2, angle: f32) -> P2 {
    let (s, c) = angle.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn seg_dist(p: P2, a: P2, b: P2) -> f32 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
    length(sub(p, add(a, mul(ab, t))))
}

/// Whether `p` is in a shape's box.
fn in_box(s: &Shape, p: P2) -> bool {
    p[0] >= s.low[0] && p[0] <= s.high[0] && p[1] >= s.low[1] && p[1] <= s.high[1]
}

/// How far `p` is from a shape's box (0 within it).
fn box_gap(s: &Shape, p: P2) -> f32 {
    let dx = (s.low[0] - p[0]).max(p[0] - s.high[0]).max(0.0);
    let dy = (s.low[1] - p[1]).max(p[1] - s.high[1]).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

/// Whether the ray from `p` the way `d` meets the box from `low` to `high` within `most`.
fn ray_box(p: P2, d: P2, most: f32, low: P2, high: P2) -> bool {
    let (mut t0, mut t1) = (0.0f32, most);
    for axis in 0..2 {
        if d[axis].abs() < 1e-9 {
            if p[axis] < low[axis] || p[axis] > high[axis] {
                return false;
            }
            continue;
        }
        let (a, b) = ((low[axis] - p[axis]) / d[axis], (high[axis] - p[axis]) / d[axis]);
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        t0 = t0.max(a);
        t1 = t1.min(b);
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Where a ray from `p` the way `d` crosses the segment from `a` to `b`, how far along it.
fn ray_seg(p: P2, d: P2, a: P2, b: P2) -> Option<f32> {
    let e = sub(b, a);
    let den = cross(d, e);
    if den.abs() < 1e-12 {
        return None;
    }
    let ap = sub(a, p);
    let (t, u) = (cross(ap, e) / den, cross(ap, d) / den);
    (t >= 0.0 && (0.0..=1.0).contains(&u)).then_some(t)
}

/// Where the line through `p` the way `d` runs inside `shape`: from and to, how far along it.
fn chords(shape: &[P2], p: P2, d: P2) -> Vec<(f32, f32)> {
    let mut ts = Vec::new();
    for k in 0..shape.len() {
        let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
        let e = sub(b, a);
        let den = cross(d, e);
        if den.abs() < 1e-12 {
            continue;
        }
        let ap = sub(a, p);
        let u = cross(ap, d) / den;
        if (0.0..1.0).contains(&u) {
            ts.push(cross(ap, e) / den);
        }
    }
    ts.sort_by(f32::total_cmp);
    ts.as_chunks::<2>().0.iter().map(|pair| (pair[0], pair[1])).collect()
}

/// A shape's area (positive counter-clockwise, x east and y down: clockwise as seen on the map).
fn area(shape: &[P2]) -> f32 {
    let mut a = 0.0;
    for k in 0..shape.len() {
        a += cross(shape[k], shape[(k + 1) % shape.len()]);
    }
    a / 2.0
}

/// A shape's middle by area.
fn centroid(shape: &[P2]) -> P2 {
    let (mut sum, mut a) = ([0.0, 0.0], 0.0);
    let o = shape[0];
    for k in 1..shape.len().saturating_sub(1) {
        let (p, q) = (sub(shape[k], o), sub(shape[k + 1], o));
        let w = cross(p, q);
        sum = add(sum, mul(add(p, q), w / 3.0));
        a += w;
    }
    if a.abs() < 1e-12 { middle(shape) } else { add(o, mul(sum, 1.0 / a)) }
}

fn hull(points: &[P2]) -> Vec<P2> {
    let mut p = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let mut out: Vec<P2> = Vec::new();
    for pass in 0..2 {
        let start = out.len();
        let order: Box<dyn Iterator<Item = &P2>> =
            if pass == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) };
        for q in order {
            while out.len() >= start + 2
                && cross(sub(out[out.len() - 1], out[out.len() - 2]), sub(*q, out[out.len() - 2])) <= 0.0
            {
                out.pop();
            }
            out.push(*q);
        }
        out.pop();
    }
    out
}

/// A shape's oriented bounding box (the least of those along its hull's sides): its long side and its short.
fn obb(shape: &[P2]) -> (f32, f32) {
    let h = hull(shape);
    let mut best = (f32::MAX, 0.0, 0.0);
    for k in 0..h.len() {
        let e = unit(sub(h[(k + 1) % h.len()], h[k]));
        let n = turn(e);
        let (mut a0, mut a1, mut b0, mut b1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &h {
            let (a, b) = (dot(*p, e), dot(*p, n));
            (a0, a1, b0, b1) = (a0.min(a), a1.max(a), b0.min(b), b1.max(b));
        }
        let (w, l) = (a1 - a0, b1 - b0);
        if w * l < best.0 {
            best = (w * l, w.max(l), w.min(l));
        }
    }
    (best.1, best.2)
}

/// The way along its oriented bounding box's long side of a cloud of points.
fn box_way(points: &[P2]) -> P2 {
    let h = hull(points);
    let mut best = (f32::MAX, [1.0, 0.0]);
    for k in 0..h.len() {
        let e = unit(sub(h[(k + 1) % h.len()], h[k]));
        let n = turn(e);
        let (mut a0, mut a1, mut b0, mut b1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &h {
            let (a, b) = (dot(*p, e), dot(*p, n));
            (a0, a1, b0, b1) = (a0.min(a), a1.max(a), b0.min(b), b1.max(b));
        }
        if (a1 - a0) * (b1 - b0) < best.0 {
            best = ((a1 - a0) * (b1 - b0), if a1 - a0 >= b1 - b0 { e } else { n });
        }
    }
    best.1
}

/// A convex outline cut to four corners: the corner whose loss costs the least area dropped, again and again
/// (empty if it has fewer than four, or a corner sharper than 35 degrees is left).
fn quad(h: &[P2]) -> Vec<P2> {
    if h.len() < 4 {
        return Vec::new();
    }
    let mut h = h.to_vec();
    while h.len() > 4 {
        let n = h.len();
        let cost = |k: usize| cross(sub(h[k], h[(k + n - 1) % n]), sub(h[(k + 1) % n], h[(k + n - 1) % n])).abs();
        let k = (0..n).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap();
        h.remove(k);
    }
    let sharp = (0..4).any(|k| {
        let (a, p, b) = (h[(k + 3) % 4], h[k], h[(k + 1) % 4]);
        dot(unit(sub(a, p)), unit(sub(b, p))) > 35f32.to_radians().cos()
    });
    if sharp { Vec::new() } else { h }
}

/// A shape's proportion: its oriented bounding box's long side over its short.
fn aspect(shape: &[P2]) -> f32 {
    let (long, short) = obb(shape);
    long / short.max(1e-6)
}

/// A line kept to the points that matter: none nearer than `tol` to the line through the ones kept (its ends kept).
fn simplify(chain: &[P2], tol: f32) -> Vec<P2> {
    if chain.len() < 3 {
        return chain.to_vec();
    }
    let last = chain.len() - 1;
    let mut keep = vec![false; chain.len()];
    (keep[0], keep[last]) = (true, true);
    let mut stack = vec![(0, last)];
    while let Some((a, b)) = stack.pop() {
        let mut best = (0.0, 0);
        for (k, p) in chain.iter().enumerate().take(b).skip(a + 1) {
            let d = seg_dist(*p, chain[a], chain[b]);
            if d > best.0 {
                best = (d, k);
            }
        }
        if best.0 > tol {
            keep[best.1] = true;
            stack.extend([(a, best.1), (best.1, b)]);
        }
    }
    chain.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect()
}

/// A line walked at even steps of about `step`, its ends kept.
fn resample(line: &[P2], step: f32) -> Vec<P2> {
    if line.len() < 2 {
        return line.to_vec();
    }
    let path = Line::new(line.to_vec());
    let n = (path.length() / step).round().max(1.0) as usize;
    (0..=n).map(|k| path.at(path.length() * k as f32 / n as f32).0).collect()
}

/// The cells of a grid (`low`, `cell`, `n` by `m`) whose middles are inside `shape`.
fn cells_in(shape: &[P2], low: P2, cell: f32, (n, m): (usize, usize), mut f: impl FnMut(usize)) {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in shape {
        (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
    }
    let j0 = ((lo[1] - low[1]) / cell - 0.5).ceil().max(0.0) as usize;
    let j1 = ((hi[1] - low[1]) / cell - 0.5).floor();
    if j1 < 0.0 {
        return;
    }
    let mut xs = Vec::new();
    for j in j0..=(j1 as usize).min(m.saturating_sub(1)) {
        let y = low[1] + (j as f32 + 0.5) * cell;
        xs.clear();
        for k in 0..shape.len() {
            let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
            if (a[1] > y) != (b[1] > y) {
                xs.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.as_chunks::<2>().0 {
            let i0 = ((pair[0] - low[0]) / cell - 0.5).ceil().max(0.0) as usize;
            let i1 = ((pair[1] - low[0]) / cell - 0.5).floor();
            if i1 < 0.0 {
                continue;
            }
            for i in i0..=(i1 as usize).min(n.saturating_sub(1)) {
                f(j * n + i);
            }
        }
    }
}

/// The t's along a side of length `len` its points lie at: where it begins and ends, where a neighbor's side ends
/// on it (`also`), and the middle of each stretch between them longer than 0.15 units (its bow). Two fields sharing
/// a side find the same points on what they share.
fn side_points(len: f32, also: Option<f32>) -> Vec<f32> {
    let mut pins = vec![0.0, len];
    if let Some(t) = also.filter(|t| *t > 1e-4 && *t < len - 1e-4) {
        pins.insert(1, t);
    }
    let mut out = vec![0.0];
    for pair in pins.windows(2) {
        if pair[1] - pair[0] > 0.15 {
            out.push(0.5 * (pair[0] + pair[1]));
        }
        out.push(pair[1]);
    }
    out
}

/// The line `line` (STEP apart) offset to `hand` by `off` at each point: its points and the way out from it at each.
fn offset(line: &[P2], off: impl Fn(usize) -> f32, hand: f32) -> (Vec<P2>, Vec<P2>) {
    let n = line.len();
    let mut pts = Vec::with_capacity(n);
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let t = unit(sub(line[(i + 2).min(n - 1)], line[i.saturating_sub(2)]));
        let out = mul(turn(t), hand);
        pts.push(add(line[i], mul(out, off(i))));
        normals.push(out);
    }
    (pts, normals)
}

/// The country laid out: where its fields, farms and trees go.
fn plan<'p, 'a>(c: &'p Country<'a>, ways: &[Way]) -> Plan<'p, 'a> {
    let ground = c.ground;
    let low = sub(c.heart, [c.reach, c.reach]);
    let high = add(c.heart, [c.reach, c.reach]);
    let plain = c.style == LOMBARD || c.style == VENETIAN;
    let olives = !plain;
    // How steep, and the way uphill, on the coarse grid.
    let mut grade = Grid::new(low, high, COARSE, 0.0f32);
    let mut uphill = Grid::new(low, high, COARSE, [0.0f32, 0.0]);
    for k in 0..grade.data.len() {
        let p = grade.point(k);
        grade.data[k] = ground.grade(p);
        let e = 0.12;
        let fall = [
            ground.raised(add(p, [e, 0.0])) - ground.raised(sub(p, [e, 0.0])),
            ground.raised(add(p, [0.0, e])) - ground.raised(sub(p, [0.0, e])),
        ];
        uphill.data[k] = if length(fall) > 1e-3 { unit(fall) } else { [0.0, 0.0] };
    }
    // The land: what may be farmed, the water, the slopes too steep; what the town holds of it, read coarser.
    // (Its grids share their corner: a coarse cell is five of the land's, an `open` one three.)
    // (`open` is asked on a grid twice as coarse first, and again finer only where that changes nearby.)
    let open = {
        let mut rough = Grid::new(low, high, 6.0 * CELL, false);
        for k in 0..rough.data.len() {
            rough.data[k] = (c.open)(rough.point(k));
        }
        let mut g = Grid::new(low, high, 3.0 * CELL, false);
        for j in 0..g.m {
            for i in 0..g.n {
                let k = j * g.n + i;
                let (ri, rj) = ((i / 2).min(rough.n - 1), (j / 2).min(rough.m - 1));
                let first = rough.data[rj * rough.n + ri];
                let alike = (rj.saturating_sub(1)..=(rj + 1).min(rough.m - 1)).all(|y| {
                    (ri.saturating_sub(1)..=(ri + 1).min(rough.n - 1)).all(|x| rough.data[y * rough.n + x] == first)
                });
                g.data[k] = if alike { first } else { (c.open)(g.point(k)) };
            }
        }
        g
    };
    let mut land = Grid::new(low, high, CELL, OPEN);
    // What the town built, read off its own grid row by row.
    let built: Vec<bool> = match c.taken {
        Some(t) => {
            let index = |v: f32, from: f32| {
                let x = ((v - from) / Taken::CELL).floor();
                (x >= 0.0 && (x as usize) < t.size).then_some(x as usize)
            };
            let columns: Vec<Option<usize>> = (0..land.n).map(|i| index(land.point(i)[0], t.low[0])).collect();
            let mut out = vec![true; land.data.len()];
            for j in 0..land.m {
                let Some(row) = index(land.point(j * land.n)[1], t.low[1]) else { continue };
                for (i, column) in columns.iter().enumerate() {
                    if let Some(x) = column {
                        out[j * land.n + i] = t.cells[row * t.size + x];
                    }
                }
            }
            out
        }
        None => vec![false; land.data.len()],
    };
    let shore = {
        let mut g = Grid::new(low, high, COARSE, 0.0f32);
        for k in 0..g.data.len() {
            g.data[k] = ground.shore(g.point(k));
        }
        g
    };
    let (n, m) = (land.n, land.m);
    for j in 0..m {
        for i in 0..n {
            let k = j * n + i;
            // What the town built, and a cell about it: its houses keep their yards and gardens.
            let taken = built[k]
                || (i > 0 && built[k - 1])
                || (i + 1 < n && built[k + 1])
                || (j > 0 && built[k - n])
                || (j + 1 < m && built[k + n]);
            let held = open.data[(j / 3).min(open.m - 1) * open.n + (i / 3).min(open.n - 1)];
            let coarse = (j / 5).min(grade.m - 1) * grade.n + (i / 5).min(grade.n - 1);
            let p = land.point(k);
            land.data[k] = if !held || taken {
                CLOSED
            } else if shore.data[coarse] < 0.3 && ground.shore(p) < 0.03 {
                WATER
            } else if grade.data[coarse] > STEEPEST - 300.0
                && grade.sample(p) > STEEPEST + 200.0 * (smooth2(p[0] * 0.7, p[1] * 0.7, c.seed ^ 0x5e) - 0.5)
            {
                STEEP
            } else {
                OPEN
            };
        }
    }
    // The rivers' water and banks, from their courses as drawn (finer than `Wet`'s grid).
    let courses = courses(ground, low, high);
    // Where a river runs near (its water meadows), on the coarse grid.
    let mut by_water = Grid::new(low, high, COARSE, false);
    for run in &courses {
        for pair in run.windows(2) {
            let (a, b) = (pair[0].0, pair[1].0);
            let g = &mut by_water;
            let reach = WATER_MEADOWS + g.cell;
            let i0 = ((a[0].min(b[0]) - reach - g.low[0]) / g.cell).floor().max(0.0) as usize;
            let i1 = (((a[0].max(b[0]) + reach - g.low[0]) / g.cell).ceil().max(0.0) as usize).min(g.n);
            let j0 = ((a[1].min(b[1]) - reach - g.low[1]) / g.cell).floor().max(0.0) as usize;
            let j1 = (((a[1].max(b[1]) + reach - g.low[1]) / g.cell).ceil().max(0.0) as usize).min(g.m);
            for j in j0..j1 {
                for i in i0..i1 {
                    let k = j * g.n + i;
                    if !g.data[k] && seg_dist(g.point(k), a, b) < WATER_MEADOWS {
                        g.data[k] = true;
                    }
                }
            }
        }
    }
    let bank = 0.012 / ground.scale;
    for run in &courses {
        for pair in run.windows(2) {
            let ((a, ha), (b, hb)) = (pair[0], pair[1]);
            let r = ha.max(hb) + bank;
            let (lo, hi) = ([a[0].min(b[0]) - r, a[1].min(b[1]) - r], [a[0].max(b[0]) + r, a[1].max(b[1]) + r]);
            let (i0, j0) = (
                ((lo[0] - low[0]) / CELL).floor().max(0.0) as usize,
                ((lo[1] - low[1]) / CELL).floor().max(0.0) as usize,
            );
            let (i1, j1) = (
                ((hi[0] - low[0]) / CELL).ceil().max(0.0) as usize,
                ((hi[1] - low[1]) / CELL).ceil().max(0.0) as usize,
            );
            for j in j0..j1.min(land.m) {
                for i in i0..i1.min(land.n) {
                    let k = j * land.n + i;
                    if land.data[k] != CLOSED && seg_dist(land.point(k), a, b) < r {
                        land.data[k] = WATER;
                    }
                }
            }
        }
    }
    let mut plan = Plan {
        c,
        low,
        high,
        plain,
        olives,
        land,
        grade,
        uphill,
        farmed: Grid::new(low, high, COARSE, 0.0),
        by_water,
        ways: Vec::new(),
        segs: Vec::new(),
        seg_buckets: Buckets::new(low, high, BUCKET),
        clear: Grid::new(low, high, CLEAR_CELL, FAR_CLEAR),
        shapes: Vec::new(),
        shape_buckets: Buckets::new(low, high, SHAPE_BUCKET),
        owner: Grid::new(low, high, CELL, 0),
        fields: Vec::new(),
        trees: Vec::new(),
        farms: Vec::new(),
        added: Vec::new(),
        lots: 0,
        later: Vec::new(),
        dropped: (0, 0),
        filled: 0,
        met: std::cell::RefCell::new((0, Vec::new())),
    };
    for way in ways {
        plan.add_way(way.clone(), false);
    }
    // How farmed the land is: the town's, and along its ways.
    let along = plan.along_ways();
    for (k, a) in along.iter().enumerate() {
        let p = plan.farmed.point(k);
        let town = (c.farmed)(p);
        plan.farmed.data[k] = town.max(a * smoothstep(-1.0, -0.2, town));
    }
    // The farmsteads by the lanes, each with its track; then the farmed land about them and the villages.
    plan.farmsteads();
    plan.reckon(&along);
    // The water meadows along the rivers and the lakes; the fields along the ways, the greater first; the fields
    // behind the water meadows; the open land between, laid from ditches; what is left, to grass and trees.
    plan.banks();
    let mut order: Vec<usize> = (0..plan.ways.len()).collect();
    order.sort_by_key(|w| (plan.ways[*w].rank, *w));
    for w in order {
        for hand in [1.0, -1.0] {
            let base = plan.way_base(w, hand);
            let side = if hand > 0.0 { 0x51 } else { 0x52 };
            let mut rng = Rng(mix(c.seed ^ (w as u32 + 1).wrapping_mul(0x2c1b_3c6d) ^ side));
            plan.sweep(&base, 0, None, &mut rng);
        }
    }
    let later = std::mem::take(&mut plan.later);
    for (k, (base, tier)) in later.into_iter().enumerate() {
        let mut rng = Rng(mix(c.seed ^ (k as u32 + 1).wrapping_mul(0x297a_2d39) ^ 0xba4c));
        plan.sweep(&base, tier, None, &mut rng);
    }
    plan.seeds();
    plan.holes();
    plan.leftovers();
    plan
}

impl Plan<'_, '_> {
    /// A way fields keep off (and, if `own`, one of the country's own to hand back).
    fn add_way(&mut self, way: Way, own: bool) {
        let r = way.half + VERGE;
        for pair in way.line.windows(2) {
            let id = self.segs.len() as u32;
            let (a, b) = (pair[0], pair[1]);
            let lo = [a[0].min(b[0]) - r, a[1].min(b[1]) - r];
            let hi = [a[0].max(b[0]) + r, a[1].max(b[1]) + r];
            self.seg_buckets.insert(lo, hi, id);
            self.segs.push((a, b, r));
            let g = &mut self.clear;
            let reach = r + FAR_CLEAR;
            let i0 = ((a[0].min(b[0]) - reach - g.low[0]) / g.cell).floor().max(0.0) as usize;
            let i1 = (((a[0].max(b[0]) + reach - g.low[0]) / g.cell).ceil().max(0.0) as usize).min(g.n);
            let j0 = ((a[1].min(b[1]) - reach - g.low[1]) / g.cell).floor().max(0.0) as usize;
            let j1 = (((a[1].max(b[1]) + reach - g.low[1]) / g.cell).ceil().max(0.0) as usize).min(g.m);
            for j in j0..j1 {
                for i in i0..i1 {
                    let k = j * g.n + i;
                    let d = seg_dist(g.point(k), a, b) - r;
                    if d < g.data[k] {
                        g.data[k] = d;
                    }
                }
            }
        }
        if own {
            self.added.push(way.clone());
        }
        self.ways.push(way);
    }

    /// The shapes reaching into the box from `lo` to `hi`, each once.
    fn shapes_near(&self, lo: P2, hi: P2) -> Vec<u32> {
        let mut met = self.met.borrow_mut();
        let (query, seen) = &mut *met;
        *query += 1;
        seen.resize(self.shapes.len(), 0);
        let mut out = Vec::new();
        for id in self.shape_buckets.within(lo, hi) {
            let s = &self.shapes[id as usize];
            if seen[id as usize] == *query
                || s.high[0] < lo[0]
                || s.low[0] > hi[0]
                || s.high[1] < lo[1]
                || s.low[1] > hi[1]
            {
                continue;
            }
            seen[id as usize] = *query;
            out.push(id);
        }
        out
    }

    /// How far `p` is from every way's corridor (below 0 inside one); at most a little under BUCKET, and once past
    /// CLEAR_ENOUGH no more than a near bound under it.
    fn clearance(&self, p: P2) -> f32 {
        // Well clear of them all, by the coarse grid: as far as its cell's middle less half its diagonal, at least.
        if let Some(d) = self.clear.get(p)
            && d - CLEAR_HALF > CLEAR_ENOUGH
        {
            return d - CLEAR_HALF;
        }
        let mut best = BUCKET - WIDEST;
        for id in self.seg_buckets.near(p) {
            let (a, b, r) = self.segs[id as usize];
            best = best.min(seg_dist(p, a, b) - r);
        }
        best
    }

    /// Where a point of the fields is moved to: their corners wander and their sides bow, by one smooth noise over
    /// the whole country (less on the slopes, where the fields are smaller), so that neighbors keep their common
    /// sides and the margins between them.
    fn wander(&self, p: P2) -> P2 {
        let seed = self.c.seed;
        let small = 1.0 - 0.3 * smoothstep(TERRACED, 900.0, self.grade.sample(p));
        let n = |x: f32, y: f32, s: u32| 2.0 * smooth2(x, y, seed ^ s) - 1.0;
        let (k1, k2) = (1.0 / 0.11, 1.0 / 0.45);
        let corner = [n(p[0] * k1, p[1] * k1, 0x11), n(p[0] * k1 + 7.3, p[1] * k1 - 2.9, 0x12)];
        let bow = [n(p[0] * k2, p[1] * k2, 0x13), n(p[0] * k2 - 4.1, p[1] * k2 + 3.1, 0x14)];
        add(p, add(mul(corner, JITTER * small), mul(bow, BOW)))
    }

    /// How far a ray from `p` the way `d` goes before it comes into a way's corridor (`most` if it doesn't).
    fn way_hit(&self, p: P2, d: P2, most: f32) -> f32 {
        if self.clearance(p) < 0.0 {
            return 0.0;
        }
        let (mut t, mut last) = (0.0, 0.0);
        while t < most {
            let c = self.clearance(add(p, mul(d, t)));
            if c < 0.0 {
                let (mut lo, mut hi) = (last, t);
                for _ in 0..10 {
                    let mid = 0.5 * (lo + hi);
                    if self.clearance(add(p, mul(d, mid))) < 0.0 {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                return lo;
            }
            last = t;
            t += c.max(0.004);
        }
        most
    }

    /// How far a ray from `p` the way `d` goes over open land (`most` if no farther).
    fn land_hit(&self, p: P2, d: P2, most: f32) -> f32 {
        let mut t = 0.0;
        while t < most {
            if self.land.get(add(p, mul(d, t))) != Some(OPEN) {
                return (t - 0.6 * CELL).max(0.0);
            }
            t += 0.5 * CELL;
        }
        most
    }

    /// How far a ray from `p` the way `d` goes before it comes within a shape's pad and `keep` more of it.
    fn shape_hit(&self, p: P2, d: P2, most: f32, keep: f32) -> f32 {
        let end = add(p, mul(d, most));
        let lo = [p[0].min(end[0]) - 0.05, p[1].min(end[1]) - 0.05];
        let hi = [p[0].max(end[0]) + 0.05, p[1].max(end[1]) + 0.05];
        let mut best = most;
        for id in self.shapes_near(lo, hi) {
            let s = &self.shapes[id as usize];
            if in_box(s, p) && within(&s.outline, p) {
                return 0.0;
            }
            // Only a shape whose box the ray meets short of the best so far.
            if !ray_box(p, d, best + s.pad + keep, s.low, s.high) {
                continue;
            }
            for k in 0..s.outline.len() {
                if let Some(t) = ray_seg(p, d, s.outline[k], s.outline[(k + 1) % s.outline.len()]) {
                    best = best.min(t - s.pad - keep);
                }
            }
        }
        best.max(0.0)
    }

    /// How far from `p` the nearest shape is beyond its pad (below 0 within one), looked for out to `far`.
    fn shape_gap(&self, p: P2, far: f32) -> f32 {
        let mut best = far;
        for id in self.shapes_near(sub(p, [far, far]), add(p, [far, far])) {
            let s = &self.shapes[id as usize];
            let inside = in_box(s, p);
            if inside && within(&s.outline, p) {
                return -1.0;
            }
            // Only a shape whose box comes nearer than the best so far.
            if !inside && box_gap(s, p) - s.pad >= best {
                continue;
            }
            for k in 0..s.outline.len() {
                best = best.min(seg_dist(p, s.outline[k], s.outline[(k + 1) % s.outline.len()]) - s.pad);
            }
        }
        best
    }

    /// How far from `p` a field may run the way `d`, up to `most`: short of the ways by as far as it may wander, of
    /// the other fields by a margin.
    fn room(&self, p: P2, d: P2, most: f32) -> f32 {
        let a = self.land_hit(p, d, most);
        let b = self.way_hit(p, d, a + WANDER) - WANDER - 0.002;
        let c = self.shape_hit(p, d, a.min(b).max(0.0) + 0.05, SHAPE_PAD + 0.004);
        a.min(b).min(c).max(0.0)
    }

    /// Whether a field of `lot` may lie on `outline`: off every way's corridor, and clear of every shape but its
    /// lot's own (which it shares its sides with).
    fn fits(&self, outline: &[P2], lot: u32) -> bool {
        let n = outline.len();
        for k in 0..n {
            let (p, q) = (outline[k], outline[(k + 1) % n]);
            if self.clearance(p) < 0.0005 || self.clearance(lerp(p, q, 0.5)) < 0.0005 {
                return false;
            }
            if self.land.get(p).is_none() {
                return false;
            }
        }
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in outline {
            (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
        }
        for id in self.shapes_near(lo, hi) {
            let s = &self.shapes[id as usize];
            if s.lot == lot {
                continue;
            }
            if outline.iter().any(|p| in_box(s, *p) && within(&s.outline, *p))
                || s.outline
                    .iter()
                    .any(|p| p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1] && within(outline, *p))
            {
                return false;
            }
        }
        true
    }

    /// A shape on the land (of `lot`, if a field's), which fields keep off from now on.
    fn claim(&mut self, outline: Vec<P2>, pad: f32, lot: u32) {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &outline {
            (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
        }
        let id = self.shapes.len() as u32;
        self.shape_buckets.insert(sub(lo, [pad, pad]), add(hi, [pad, pad]), id);
        let (owner, low) = (&mut self.owner, self.low);
        let size = (owner.n, owner.m);
        cells_in(&outline, low, CELL, size, |k| {
            if owner.data[k] == 0 {
                owner.data[k] = id + 1;
            }
        });
        self.shapes.push(Shape { outline, low: lo, high: hi, pad, lot });
    }

    /// How much farmed the land is along the ways, on the coarse grid: most along the great roads, out the farthest.
    fn along_ways(&self) -> Vec<f32> {
        const ALONG: [(f32, f32); 5] = [(0.95, 1.5), (0.92, 1.25), (0.88, 1.0), (0.85, 0.7), (0.6, 0.3)];
        let g = &self.farmed;
        let mut out = vec![-1.0f32; g.data.len()];
        for way in &self.ways {
            let (most, far) = ALONG[way.rank.min(4) as usize];
            for pair in way.line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let i0 = ((a[0].min(b[0]) - far - g.low[0]) / g.cell).floor().max(0.0) as usize;
                let i1 = (((a[0].max(b[0]) + far - g.low[0]) / g.cell).ceil().max(0.0) as usize).min(g.n - 1);
                let j0 = ((a[1].min(b[1]) - far - g.low[1]) / g.cell).floor().max(0.0) as usize;
                let j1 = (((a[1].max(b[1]) + far - g.low[1]) / g.cell).ceil().max(0.0) as usize).min(g.m - 1);
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let k = j * g.n + i;
                        let v = most * (1.0 - seg_dist(g.point(k), a, b) / far);
                        out[k] = out[k].max(v);
                    }
                }
            }
        }
        out
    }

    /// How farmed the land is, all told: the town's and along its ways, about its farms and villages, unevenly.
    fn reckon(&mut self, along: &[f32]) {
        let reach = if self.plain { 0.95 } else { 0.7 };
        let seed = self.c.seed;
        for (k, a) in along.iter().enumerate() {
            let p = self.farmed.point(k);
            let town = (self.c.farmed)(p);
            let mut v = town.max(a * smoothstep(-1.0, -0.2, town));
            for f in &self.farms {
                v = v.max(0.95 * (1.0 - length(sub(p, f.yard)) / reach));
            }
            for at in self.c.villages {
                v = v.max(0.9 * (1.0 - length(sub(p, *at)) / 1.2));
            }
            let rough = 0.32 * (smooth2(p[0] * 1.1, p[1] * 1.1, seed ^ 0x3b) - 0.5)
                + 0.16 * (smooth2(p[0] * 3.3, p[1] * 3.3, seed ^ 0x3c) - 0.5);
            self.farmed.data[k] = v + rough;
        }
    }

    /// How much a field about `p` shows: whole fields fade out at the edge of the farmed land.
    fn shows(&self, p: P2) -> f32 {
        smoothstep(0.1, 0.42, self.farmed.sample(p))
    }

    /// The farmsteads, square to the lanes and a little back from them (some deeper in their fields), each with its
    /// track to its lane: a great cascina round its yard in the plain, a podere's house elsewhere.
    fn farmsteads(&mut self) {
        let mut rng = Rng(mix(self.c.seed ^ 0xfa57_ead5));
        let count = self.ways.len();
        for w in 0..count {
            let (rank, half, line) = (self.ways[w].rank, self.ways[w].half, self.ways[w].line.clone());
            if rank != STRADA && rank != VICINALE && rank != MAESTRA {
                continue;
            }
            let path = Line::new(line);
            let (near, far) = if self.plain { (1.2, 2.0) } else { (0.8, 1.2) };
            let spacing = |rng: &mut Rng| rng.range(near, far) * if rank == MAESTRA { 1.4 } else { 1.0 };
            let mut a = rng.range(0.2, near);
            while a < path.length() - 0.2 {
                let (on, along) = path.at(a);
                a += spacing(&mut rng);
                let hand = if rng.chance(0.5) { 1.0 } else { -1.0 };
                let back = mul(turn(along), hand);
                let deep = rng.chance(0.25);
                let set = if deep { rng.range(0.4, 0.85) } else { rng.range(0.07, 0.2) };
                let grade = self.grade.sample(on);
                let great = self.plain && grade < TERRACED && rng.chance(0.7);
                let (wide, depth) = if great { (0.34, 0.26) } else { (0.24, 0.2) };
                // Square to the lane, turned a little.
                let turned = rng.range(-0.06, 0.06);
                let (way, back) = (rotate(along, turned), rotate(back, turned));
                let front = add(on, mul(back, half + VERGE + set));
                let at = sub(front, mul(way, wide / 2.0));
                let corner = sub(at, add(mul(way, 0.05), mul(back, 0.03)));
                let foot = framed(corner, way, back, (0.0, wide + 0.1), (0.0, depth + 0.07));
                let yard = add(at, add(mul(way, wide / 2.0), mul(back, depth / 2.0)));
                let level = self.grade.sample(yard) < 650.0;
                let farmed = self.farmed.sample(yard);
                let fits =
                    foot.iter().chain([&yard]).all(|p| self.land.get(*p) == Some(OPEN) && self.clearance(*p) > 0.02)
                        && level
                        && farmed > -0.6
                        && self.farms.iter().all(|f| length(sub(f.yard, yard)) > near * 0.7)
                        && self.c.villages.iter().all(|v| length(sub(*v, yard)) > 0.8)
                        && self.shape_gap(yard, 0.4) > 0.2;
                if !fits {
                    continue;
                }
                // Its track: straight out to the lane, or found over the land from deeper in the fields.
                let gate = add(front, mul(way, rng.range(-0.06, 0.06)));
                let track = if deep {
                    let land = &self.land;
                    let found = route(gate, on, 0.04, |p, q| match land.get(lerp(p, q, 0.5)) {
                        Some(OPEN) => Some(1.0),
                        Some(STEEP) => Some(4.0),
                        _ => None,
                    });
                    if found.len() < 2 || length(sub(found[found.len() - 1], on)) > 0.05 {
                        continue;
                    }
                    rounded(&found)
                } else {
                    let bend = mul(way, rng.range(-0.008, 0.008));
                    resample(&rounded(&[gate, add(lerp(gate, on, 0.5), bend), on]), 0.03)
                };
                let crops = farm_crops(&mut rng);
                let seed = rng.0;
                self.claim(foot.to_vec(), 0.004, u32::MAX);
                self.farms.push(Farm { at, way, back, great, yard, crops, seed });
                self.add_way(Way { line: track, half: HALF_WIDE[CARRAIA as usize], rank: CARRAIA }, true);
            }
        }
    }

    /// A way's line, both hands, to sweep its fields from: its verge, a little uneven.
    fn way_base(&self, w: usize, hand: f32) -> Base {
        let way = &self.ways[w];
        let line = resample(&way.line, STEP);
        let seed = self.c.seed ^ (w as u32).wrapping_mul(0x68e3_1da4);
        let (mut pts, normals) =
            offset(&line, |i| way.half + VERGE + 0.001 + 0.005 * smooth(i as f32 * STEP * 6.0, seed), hand);
        let mut ok = Vec::with_capacity(pts.len());
        // (Its own line about each point: the stretch of it some way either side of where the point is along it.)
        let path = Line::new(way.line.clone());
        let last = pts.len().saturating_sub(1).max(1);
        let mut first = 0;
        for (i, (p, n)) in pts.iter_mut().zip(&normals).enumerate() {
            // Where its line was cut short round a bend, out to its own corridor's edge.
            let at = path.length() * i as f32 / last as f32;
            while first + 1 < path.lengths.len() && path.lengths[first + 1] < at - 0.6 {
                first += 1;
            }
            let near = (first..way.line.len().saturating_sub(1))
                .take_while(|j| path.lengths[*j] <= at + 0.6)
                .map(|j| seg_dist(*p, way.line[j], way.line[j + 1]))
                .fold(f32::MAX, f32::min);
            let own = near - way.half - VERGE;
            if (-0.012..0.001).contains(&own) {
                *p = add(*p, mul(*n, 0.0012 - own));
            }
            ok.push(self.start(*p, WANDER));
        }
        Base { pts, normals, ok, front: Some(w), follow: !self.plain, bank: false }
    }

    /// Whether a field may begin at `p`: open land that is farmed, `keep` off the ways, off every shape.
    fn start(&self, p: P2, keep: f32) -> bool {
        self.land.get(p) == Some(OPEN)
            && self.farmed.sample(p) >= 0.12
            && self.clearance(p) >= keep - 0.012
            && self.shape_gap(p, 0.1) > SHAPE_PAD + 0.004
    }

    /// The shore of the sea or a lake, `level` from the water, as lines (marching squares on the coarse grid).
    fn shores(&self, level: f32) -> Vec<Vec<P2>> {
        let ground = self.c.ground;
        let cell = COARSE;
        let n = ((self.high[0] - self.low[0]) / cell) as usize + 1;
        let m = ((self.high[1] - self.low[1]) / cell) as usize + 1;
        let at = |i: usize, j: usize| [self.low[0] + i as f32 * cell, self.low[1] + j as f32 * cell];
        let v: Vec<f32> = (0..n * m).map(|k| ground.shore(at(k % n, k / n)) - level).collect();
        if v.iter().all(|x| *x > 0.0) {
            return Vec::new();
        }
        // Each crossing by the cell's edge it is on: (i, j, 0) along x from (i, j), (i, j, 1) along y.
        let edge_point = |(i, j, e): (usize, usize, usize)| {
            let (a, b) = if e == 0 { ((i, j), (i + 1, j)) } else { ((i, j), (i, j + 1)) };
            let (va, vb) = (v[a.1 * n + a.0], v[b.1 * n + b.0]);
            lerp(at(a.0, a.1), at(b.0, b.1), va / (va - vb))
        };
        type Edge = (usize, usize, usize);
        let mut links: Vec<(Edge, Edge)> = Vec::new();
        for j in 0..m - 1 {
            for i in 0..n - 1 {
                let corners = [v[j * n + i], v[j * n + i + 1], v[(j + 1) * n + i + 1], v[(j + 1) * n + i]];
                let edges = [(i, j, 0), (i + 1, j, 1), (i, j + 1, 0), (i, j, 1)];
                let crossed: Vec<Edge> =
                    (0..4).filter(|&e| (corners[e] < 0.0) != (corners[(e + 1) % 4] < 0.0)).map(|e| edges[e]).collect();
                if crossed.len() == 2 {
                    links.push((crossed[0], crossed[1]));
                } else if crossed.len() == 4 {
                    links.push((crossed[0], crossed[1]));
                    links.push((crossed[2], crossed[3]));
                }
            }
        }
        // Chained into lines.
        let mut used = vec![false; links.len()];
        let mut lines = Vec::new();
        for start in 0..links.len() {
            if used[start] {
                continue;
            }
            used[start] = true;
            let mut chain = vec![links[start].0, links[start].1];
            for forward in [true, false] {
                loop {
                    let end = if forward { chain[chain.len() - 1] } else { chain[0] };
                    let Some(k) = (0..links.len()).find(|&k| !used[k] && (links[k].0 == end || links[k].1 == end))
                    else {
                        break;
                    };
                    used[k] = true;
                    let next = if links[k].0 == end { links[k].1 } else { links[k].0 };
                    if forward {
                        chain.push(next);
                    } else {
                        chain.insert(0, next);
                    }
                }
            }
            let line: Vec<P2> = chain.into_iter().map(edge_point).collect();
            if line.len() >= 3 {
                lines.push(resample(&rounded(&line), STEP));
            }
        }
        lines
    }

    /// Along the rivers and the shores of lakes and the sea: a belt of water meadows on each bank with its willows
    /// and poplars, the fields behind it following the bank (laid after the ways', `later`).
    fn banks(&mut self) {
        let mut k = 0u32;
        let scale = self.c.ground.scale;
        let mut lines: Vec<(Vec<P2>, Vec<f32>, bool)> = Vec::new();
        for run in courses(self.c.ground, self.low, self.high) {
            let line: Vec<P2> = run.iter().map(|(p, _)| *p).collect();
            let off: Vec<f32> = run.iter().map(|(_, h)| h + 0.012 / scale + 0.016).collect();
            lines.push((line, off, false));
        }
        for line in self.shores(0.05) {
            let off = vec![0.0; line.len()];
            lines.push((line, off, true));
        }
        for (line, off, shore) in lines {
            for hand in [1.0, -1.0] {
                let (pts, normals) = offset(&line, |i| off[i], hand);
                // A shore's line has the land on one hand only; a river, on both.
                let ground = self.c.ground;
                let landward =
                    pts.iter().zip(&normals).filter(|(p, n)| ground.shore(add(**p, mul(**n, 0.1))) > ground.shore(**p));
                if shore && landward.count() * 2 < pts.len() {
                    continue;
                }
                let ok = pts.iter().map(|p| self.start(*p, 0.01)).collect();
                let base = Base { pts, normals, ok, front: None, follow: true, bank: true };
                k += 1;
                let mut rng = Rng(mix(self.c.seed ^ k.wrapping_mul(0x1b87_3593) ^ 0xb4));
                self.sweep(&base, 0, None, &mut rng);
            }
        }
    }

    /// A new lot along `base` from its point `k`.
    fn lot(&mut self, base: &Base, k: usize, tier: u32, rng: &mut Rng) -> Lot {
        let at = base.pts[k];
        let grade = self.grade.sample(at);
        let hilly = !self.plain || grade > TERRACED;
        let up = self.uphill.get(at).unwrap_or([0.0, 0.0]);
        let tangent = turn(base.normals[k]);
        let farmed = self.farmed.sample(at);
        self.lots += 1;
        let id = self.lots;
        let farm = (0..self.farms.len())
            .filter(|f| length(sub(self.farms[*f].yard, at)) < 1.6)
            .min_by(|a, b| length(sub(self.farms[*a].yard, at)).total_cmp(&length(sub(self.farms[*b].yard, at))));
        let margin = 1.0 - smoothstep(0.2, 0.65, farmed);
        let steep = smoothstep(650.0, STEEPEST, grade);
        if base.bank && tier == 0 {
            // A bank's water meadows: long along the water, a belt of uneven depth.
            return Lot {
                long: rng.range(0.06, 0.13),
                along: true,
                aspect: rng.range(1.8, 2.7),
                count: rng.pick(&[2, 3, 4, 5]),
                tiers: 1,
                fixed: None,
                id,
                farm,
                meadows: true,
                copse: false,
                grazed: 0.0,
                piantata: false,
                olives: false,
            };
        }
        let median = if hilly { HILL_AREA * (1.0 - 0.3 * smoothstep(TERRACED, 900.0, grade)) } else { PLAIN_AREA };
        let area = (median * (AREA_SPREAD * normal(rng)).exp()).clamp(0.02, 0.25);
        // On a slope the fields lie along the contour, as terraces: long along a base that runs along it.
        let along = if hilly && grade > TERRACED * 0.7 && length(up) > 0.5 {
            dot(tangent, up).abs() < 0.55
        } else {
            rng.chance(0.15)
        };
        // Drawn a little longer than the proportion wanted: laid, a field comes out a little squatter (its back cut
        // short, its corners wandering, a curve thickening it), and it is the fields as laid that keep N(2, 0.45).
        let aspect =
            (ASPECT * LAID_SQUATTER + if along { 0.12 } else { 0.0 } + LOT_SPREAD * normal(rng)).clamp(1.3, 2.85);
        let long = if along { (area / aspect).sqrt() } else { (area * aspect).sqrt() };
        let fixed = if !base.follow && !hilly { self.grid_way(at, base.normals[k], rng) } else { None };
        let gentle = grade < 650.0;
        Lot {
            long,
            along,
            aspect,
            count: rng.pick(&[2, 3, 3, 4, 4, 5, 6]),
            tiers: rng.pick(&[3, 4, 5, 6]),
            fixed,
            id,
            farm,
            meadows: false,
            copse: rng.chance(0.02 + 0.3 * steep + 0.2 * margin * margin),
            grazed: (0.12 + 0.55 * margin + 0.4 * steep).min(0.9),
            piantata: if self.plain && !hilly {
                rng.chance(0.2 + 0.25 * (1.0 - margin))
            } else {
                gentle && rng.chance(0.12)
            },
            olives: self.olives && grade > 80.0 && rng.chance(0.35),
        }
    }

    /// In the open plain, the way of the old grid (each block turned a degree or few) nearest to `out`, if it is
    /// near enough to it that fields along the line may run that way.
    fn grid_way(&self, at: P2, out: P2, rng: &mut Rng) -> Option<P2> {
        let turned = 0.1 * (smooth2(at[0] * 0.45, at[1] * 0.45, self.c.seed ^ 0x7e) - 0.5) + rng.range(-0.01, 0.01);
        let u = rotate(self.c.axis, turned);
        let best = [u, turn(u), mul(u, -1.0), mul(turn(u), -1.0)]
            .into_iter()
            .max_by(|a, b| dot(*a, out).total_cmp(&dot(*b, out)))?;
        (dot(best, out) > 0.86).then_some(best)
    }

    /// The fields along `base` (its `tier`, from the line itself: 0): lot after lot, each its own unless `given`.
    fn sweep(&mut self, base: &Base, tier: u32, given: Option<Lot>, rng: &mut Rng) {
        let n = base.pts.len();
        let mut k = 0;
        while k + 3 <= n {
            if !base.ok[k] {
                k += 1;
                continue;
            }
            let mut end = k;
            while end < n && base.ok[end] {
                end += 1;
            }
            if end - k < 4 {
                k = end;
                continue;
            }
            let lot = match given {
                Some(lot) => {
                    self.lots += 1;
                    Lot { id: self.lots, ..lot }
                }
                None => self.lot(base, k, tier, rng),
            };
            let reached = self.parcel(base, k, end, tier, lot, rng);
            // A narrow margin to the next lot: a ditch, a headland.
            k = reached.max(k + 1) + rng.pick(&[1, 1, 1, 2]);
        }
    }

    /// One lot's fields along `base` from point `k` (no further than `end`), and its tiers behind; where it ended.
    fn parcel(&mut self, base: &Base, k: usize, end: usize, tier: u32, lot: Lot, rng: &mut Rng) -> usize {
        let dir = |j: usize| lot.fixed.unwrap_or(base.normals[j]);
        // In a way of its own, it ends where the base turns away from it; slantwise to the base, its fields run
        // from it square to a common back, as the fields a way cuts slantwise across the plain's grid end, and it
        // is narrower the more slantwise it runs.
        let mut stop = end;
        let mut slant = 0.0f32;
        if let Some(d) = lot.fixed {
            stop = (k..end).find(|&j| dot(d, base.normals[j]) < 0.8).unwrap_or(end);
            let cos = dot(d, base.normals[k]).clamp(0.1, 1.0);
            slant = (1.0 - cos * cos).sqrt() / cos;
        }
        let oblique = slant > 0.2;
        let width = |s: usize, e: usize| match lot.fixed {
            Some(d) => cross(sub(base.pts[e], base.pts[s]), d).abs(),
            None => (s..e).map(|j| length(sub(base.pts[j + 1], base.pts[j]))).sum(),
        };
        let most = lot.long * rng.range(0.96, 1.04);
        let widest = if oblique { 0.6 * most / slant } else { f32::MAX };
        let mut strips: Vec<Strip> = Vec::new();
        let (mut s, mut run) = (k, 0.0);
        while s + 2 < stop && (strips.len() as u32) < lot.count {
            let r = (lot.aspect * (STRIP_SPREAD * normal(rng)).exp()).clamp(1.05, MOST_ASPECT);
            let w = if lot.along { lot.long * r } else { lot.long / r };
            if run + 0.7 * w > widest {
                break;
            }
            let reach = |w: f32| {
                let mut e = s + 2;
                while e < stop - 1 && width(s, e) < w {
                    e += 1;
                }
                e
            };
            let mut e = reach(w);
            // How far it may run from each of its points; its back straight across within that. Where something
            // cuts it short, it is laid narrower, keeping its proportion.
            let mut room: Vec<f32> = (s..=e).map(|j| self.room(base.pts[j], dir(j), most * 1.6)).collect();
            let deep = room.iter().sum::<f32>() / room.len() as f32;
            if deep < 0.85 * most && !lot.along && deep > 0.25 * most {
                let narrower = reach(deep / r);
                if narrower < e {
                    e = narrower;
                    room.truncate(e - s + 1);
                }
            }
            let got = width(s, e);
            if got < 0.7 * w.min(deep / r) {
                break;
            }
            // Short of where its sides would meet (on the inside of a bend).
            if lot.fixed.is_none() {
                let (p, q, a, b) = (base.pts[s], base.pts[e], dir(s), dir(e));
                let den = cross(a, b);
                if den.abs() > 1e-6 {
                    let t = cross(sub(q, p), b) / den;
                    if t > 0.0 {
                        for x in &mut room {
                            *x = x.min(0.5 * t);
                        }
                    }
                }
            }
            let ends = if oblique {
                // Square across the grid, to the lot's common back or short of what is in the way.
                let d = dir(k);
                let proj: Vec<f32> = (s..=e).map(|j| dot(sub(base.pts[j], base.pts[k]), d)).collect();
                let c = (most + slant * 0.5 * width(k, k + 1) * 0.0)
                    .min(room.iter().zip(&proj).map(|(r, p)| r + p).fold(f32::MAX, f32::min));
                proj.iter().map(|p| c - p).collect::<Vec<f32>>()
            } else {
                let (mut a, mut b) = (room[0].min(most), room[room.len() - 1].min(most));
                // Slantwise at most so far (a back following a way that meets this one at a slant), no wedges.
                let lean = 0.45 * got;
                (a, b) = (a.min(b + lean), b.min(a + lean));
                let m = (e - s) as f32;
                let over = room.iter().enumerate().map(|(i, x)| a + (b - a) * i as f32 / m - x).fold(0.0f32, f32::max);
                (a, b) = (a - over, b - over);
                (0..=e - s).map(|i| a + (b - a) * i as f32 / m).collect()
            };
            strips.push(Strip { from: s, to: e, ends });
            s = e;
            run += got;
        }
        // The sane ones, drawn with what their neighbors leave on their common sides.
        let least = if lot.meadows { 0.005 } else { LEAST_AREA };
        let sane: Vec<bool> = strips
            .iter()
            .map(|st| {
                let (a, b) = (st.ends[0], st.ends[st.ends.len() - 1]);
                let w = width(st.from, st.to);
                let deep = 0.5 * (a + b);
                a.min(b) > 0.3 * deep
                    && deep > 0.0
                    && w.max(deep) / w.min(deep).max(1e-6) <= MOST_ASPECT + 0.05
                    && w * deep >= least
            })
            .collect();
        let mut laid = vec![false; strips.len()];
        for i in 0..strips.len() {
            if !sane[i] {
                continue;
            }
            let st = &strips[i];
            let left = (i > 0 && sane[i - 1] && strips[i - 1].to == st.from)
                .then(|| strips[i - 1].ends[strips[i - 1].ends.len() - 1]);
            let right =
                (i + 1 < strips.len() && sane[i + 1] && strips[i + 1].from == st.to).then(|| strips[i + 1].ends[0]);
            // If it doesn't fit (its back on something), shorter; never a hole the shape of a field.
            let mut chosen = None;
            for (attempt, k) in [1.0f32, 0.8, 0.6].into_iter().enumerate() {
                let shorter = Strip { from: st.from, to: st.to, ends: st.ends.iter().map(|x| x * k).collect() };
                let (outline, corners) = self.outline(base, &shorter, &dir, (left, right));
                let r = aspect(&outline);
                if (1.0..=MOST_ASPECT + 0.05).contains(&r)
                    && area(&outline).abs() >= least * 0.8
                    && self.fits(&outline, lot.id)
                {
                    chosen = Some((outline, corners, attempt));
                    break;
                }
            }
            let Some((outline, corners, attempt)) = chosen else {
                self.dropped.0 += 1;
                continue;
            };
            if attempt > 0 {
                self.dropped.1 += 1;
            }
            laid[i] = true;
            self.put(outline, corners, base, &lot, rng);
        }
        // Rows of trees with their vines along the fields' long sides (the piantata, the alberata), and along the way;
        // none where the fields fade out.
        let shown: Vec<bool> = strips.iter().map(|st| self.shows(base.pts[(st.from + st.to) / 2]) > 0.4).collect();
        let laid: Vec<bool> = laid.iter().zip(&shown).map(|(l, s)| *l && *s).collect();
        if lot.piantata && !lot.copse {
            self.piantata(base, &strips, &laid, &dir, &lot, rng);
        }
        if let Some(w) = base.front.filter(|_| tier == 0 && !lot.copse && laid.iter().any(|l| *l)) {
            let rank = self.ways[w].rank;
            if rank <= VICINALE && rng.chance(if self.plain { 0.22 } else { 0.1 }) {
                self.roadside(base, k, s, rng);
            }
        }
        // A clump of trees at a corner now and then.
        if let Some(last) = (0..strips.len()).rev().find(|i| laid[*i])
            && rng.chance(0.12)
        {
            let st = &strips[last];
            let corner = self.wander(add(base.pts[st.to], mul(dir(st.to), st.ends[st.ends.len() - 1])));
            let out = add(corner, mul(add(dir(st.to), turn(base.normals[st.to])), 0.02));
            let count = rng.pick(&[2, 3, 4, 5]);
            self.clump(out, 0.035, count, &[1, 1, 3], 1.0, rng);
        }
        // The water meadows' fields follow later, from behind them.
        if lot.meadows {
            for (from, to) in runs(&strips, &laid) {
                let pts: Vec<P2> = (from..=to)
                    .map(|j| {
                        let st = strips.iter().find(|st| st.from <= j && j <= st.to).unwrap();
                        add(base.pts[j], mul(dir(j), st.ends[j - st.from] + rng.range(0.012, 0.02)))
                    })
                    .collect();
                let normals: Vec<P2> = (from..=to).map(dir).collect();
                let ok = pts.iter().map(|p| self.start(*p, 0.012)).collect();
                self.later.push((Base { pts, normals, ok, front: None, follow: true, bank: true }, 1));
            }
            self.willows(base, k, s, rng);
            return s;
        }
        // The tiers behind, beyond a headland: from where its fields ran their full length.
        if tier + 1 < lot.tiers {
            let headland = rng.range(0.008, 0.018);
            if oblique {
                // Behind the common back, square across the grid.
                let d = dir(k);
                let u = turn(d);
                let full: Vec<&Strip> = strips.iter().zip(&laid).filter(|(_, l)| **l).map(|(st, _)| st).collect();
                if let (Some(first), Some(last)) = (full.first(), full.last()) {
                    let c = dot(sub(base.pts[first.from], base.pts[k]), d) + first.ends[0];
                    let back0 = add(base.pts[k], mul(d, c + headland));
                    let (x0, x1) =
                        (dot(sub(base.pts[first.from], base.pts[k]), u), dot(sub(base.pts[last.to], base.pts[k]), u));
                    let count = ((x1 - x0).abs() / STEP).round() as usize;
                    if count >= 4 {
                        let pts: Vec<P2> =
                            (0..=count).map(|i| add(back0, mul(u, x0 + (x1 - x0) * i as f32 / count as f32))).collect();
                        let normals = vec![d; pts.len()];
                        let ok = pts.iter().map(|p| self.start(*p, WANDER)).collect();
                        let next = Base { pts, normals, ok, front: None, follow: false, bank: base.bank };
                        let mut rng = Rng(mix(lot.id ^ 0x7135));
                        self.sweep(&next, tier + 1, Some(Lot { fixed: Some(d), ..lot }), &mut rng);
                    }
                }
            } else {
                let full: Vec<bool> =
                    strips.iter().zip(&laid).map(|(st, l)| *l && st.ends.iter().all(|x| *x > 0.96 * most)).collect();
                for (from, to) in runs(&strips, &full) {
                    let pts: Vec<P2> = (from..=to)
                        .map(|j| {
                            let st = strips.iter().find(|st| st.from <= j && j <= st.to).unwrap();
                            add(base.pts[j], mul(dir(j), st.ends[j - st.from] + headland))
                        })
                        .collect();
                    let normals: Vec<P2> = (from..=to).map(dir).collect();
                    let ok = pts.iter().map(|p| self.start(*p, WANDER)).collect();
                    let next = Base {
                        pts,
                        normals,
                        ok,
                        front: None,
                        follow: base.follow || lot.fixed.is_none(),
                        bank: base.bank,
                    };
                    let mut rng = Rng(mix(lot.id ^ 0x7135 ^ from as u32));
                    self.sweep(&next, tier + 1, Some(lot), &mut rng);
                }
            }
        }
        s
    }

    /// A strip's outline: its front along the base, its sides out the lot's way (with the points its neighbors'
    /// sides end at, `beside`), its back; each point as the fields' ground wanders. Its corners' places in it.
    fn outline(
        &self,
        base: &Base,
        st: &Strip,
        dir: &dyn Fn(usize) -> P2,
        beside: (Option<f32>, Option<f32>),
    ) -> (Vec<P2>, [usize; 4]) {
        let (s, e) = (st.from, st.to);
        let back = |j: usize| add(base.pts[j], mul(dir(j), st.ends[j - s]));
        // The front: along a way, it keeps to the way's verge (only along it does it wander).
        let front: Vec<P2> = (s..=e)
            .map(|j| {
                let p = base.pts[j];
                let moved = sub(self.wander(p), p);
                let n = base.normals[j];
                if base.front.is_some() { add(p, sub(moved, mul(n, dot(moved, n)))) } else { add(p, moved) }
            })
            .collect();
        let front = simplify(&front, 0.0018);
        let right: Vec<P2> = side_points(st.ends[e - s], beside.1)
            .into_iter()
            .skip(1)
            .map(|t| self.wander(add(base.pts[e], mul(dir(e), t))))
            .collect();
        let backs: Vec<P2> = (s..=e).rev().map(|j| self.wander(back(j))).collect();
        let backs = simplify(&backs, 0.0018);
        let left: Vec<P2> = side_points(st.ends[0], beside.0)
            .into_iter()
            .rev()
            .map(|t| self.wander(add(base.pts[s], mul(dir(s), t))))
            .collect();
        let mut outline = front;
        let c1 = outline.len() - 1;
        outline.extend(&right[..right.len() - 1]);
        let c2 = outline.len();
        outline.extend(&backs[..backs.len() - 1]);
        let c3 = outline.len();
        outline.extend(&left[..left.len() - 1]);
        (outline, [0, c1, c2, c3])
    }

    /// A field laid on `outline`, its crop from its farm and its place: in a coppice, grazed among clumps of trees.
    fn put(&mut self, outline: Vec<P2>, corners: [usize; 4], base: &Base, lot: &Lot, rng: &mut Rng) {
        let mid = centroid(&outline);
        let shown = self.shows(mid);
        if shown < 0.06 {
            self.claim(outline, SHAPE_PAD, lot.id);
            return;
        }
        let crop = if lot.meadows {
            Crop::WaterMeadow
        } else if lot.copse {
            Crop::Pasture
        } else {
            self.crop(mid, lot, rng)
        };
        let (look, _) = crop.look();
        let (least, most) = crop.spread();
        let tone = rng.range(least, most);
        let hue = rng.range(-0.03, 0.03);
        let color = (look.0 * tone * (1.0 + hue), look.1 * tone, look.2 * tone * (1.0 - hue));
        // Its furrows run its length.
        let (a, b) = (outline[corners[0]], outline[corners[1]]);
        let (c, d) = (outline[corners[3]], outline[corners[2]]);
        let across = sub(lerp(a, b, 0.5), lerp(c, d, 0.5));
        let along_front = sub(b, a);
        let long_way = if length(along_front) > length(across) { along_front } else { across };
        let furrows = long_way[1].atan2(long_way[0]) + PI / 2.0;
        // The trees on it: a coppice's clumps; olives in loose rows along the contour, over a whole grove or a row or
        // two through the corn (the coltura promiscua: specialised groves are mostly of the 19th century, Sereni).
        // None on the fields fading out at the edge of the farmed land.
        if shown < 0.4 {
        } else if lot.copse {
            // A few great clumps of old standards over the grazing, rather than many small ones: as many crowns
            // over it, a third of the trees.
            let clumps = (area(&outline).abs() / 0.05).ceil() as usize;
            for _ in 0..clumps {
                if let Some(p) = inside(&outline, rng) {
                    let count = rng.pick(&[3, 4, 5, 6]);
                    self.clump(p, rng.range(0.045, 0.075), count, &[1, 1, 2, 3], 1.3, rng);
                }
            }
        } else if crop == Crop::Olives || (lot.olives && crop.look().1 == SOWN) {
            let up = self.uphill.get(mid).unwrap_or([0.0, 0.0]);
            let along = if length(up) > 0.5 { turn(up) } else { unit(long_way) };
            let gap = if crop == Crop::Olives { 0.075 } else { 0.11 };
            let rows = if crop == Crop::Olives { 99 } else { rng.pick(&[1, 1, 2]) };
            self.olive_rows(&outline, mid, along, gap, rows, rng);
        }
        let front = base.front;
        self.claim(outline.clone(), SHAPE_PAD, lot.id);
        let laid = if lot.along {
            1
        } else if lot.fixed.is_some_and(|d| dot(d, base.normals[0]) < 0.978) {
            2
        } else {
            0
        };
        self.fields.push(Plot { outline, corners, crop, color, furrows, shown, front, laid });
    }

    /// Rows of olives across a field along `along`, `gap` apart (at most `rows` of them about its middle): loose,
    /// the trees of every size, a third of a spacing off their places and some missing.
    fn olive_rows(&mut self, outline: &[P2], mid: P2, along: P2, gap: f32, rows: usize, rng: &mut Rng) {
        let across = turn(along);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for p in outline {
            let x = dot(sub(*p, mid), across);
            (lo, hi) = (lo.min(x), hi.max(x));
        }
        let count = (((hi - lo) / gap) as usize).min(rows.max(1) * 2 - 1).max(1);
        let first = -0.5 * (count - 1) as f32 * gap;
        for r in 0..count {
            let x = first + r as f32 * gap * rng.range(0.85, 1.15);
            if x < lo + 0.02 || x > hi - 0.02 {
                continue;
            }
            let o = add(mid, mul(across, x));
            for (t0, t1) in chords(outline, o, along) {
                let mut t = t0 + rng.range(0.02, 0.05);
                while t < t1 - 0.02 {
                    if !rng.chance(0.2) {
                        let p = add(add(o, mul(along, t)), mul(across, rng.range(-0.01, 0.01)));
                        let size = rng.range(0.5, 0.95);
                        self.tree(p, size, 3, rng);
                    }
                    t += 0.068 * rng.range(0.7, 1.3);
                }
            }
        }
    }

    /// What a field at `at` of `lot` grows: its farm's crops, as the place has them.
    fn crop(&self, at: P2, lot: &Lot, rng: &mut Rng) -> Crop {
        let grade = self.grade.sample(at);
        let mut shares = match lot.farm {
            Some(f) => self.farms[f].crops,
            None => [0.22, 0.14, 0.08, 0.08, 0.12, 0.12, 0.14, 0.0, 0.06, 0.04, 0.0],
        };
        let index = |c: Crop| Crop::ALL.iter().position(|x| *x == c).unwrap();
        // The plain's water meadows by its rivers.
        if self.plain && self.by_water.get(at) == Some(true) {
            shares[index(Crop::WaterMeadow)] += 0.5;
        }
        if !self.plain {
            shares[index(Crop::Vines)] += 0.12 * smoothstep(80.0, 400.0, grade) + 0.06;
            if self.olives {
                shares[index(Crop::Olives)] += 0.18 * smoothstep(120.0, 500.0, grade) + 0.02;
            }
        } else {
            shares[index(Crop::Olives)] = 0.0;
        }
        // Toward the margins and on the steep ground, more grazed.
        let total: f32 = shares.iter().sum();
        shares[index(Crop::Pasture)] += lot.grazed * total;
        shares[index(Crop::Fallow)] += 0.3 * lot.grazed * total;
        let total: f32 = shares.iter().sum();
        let mut roll = rng.unit() * total;
        for (crop, share) in Crop::ALL.iter().zip(&shares) {
            if roll < *share {
                return *crop;
            }
            roll -= share;
        }
        Crop::Fallow
    }

    /// A tree at `p`, if it stands clear of the ways and the water.
    fn tree(&mut self, p: P2, size: f32, kind: u32, rng: &mut Rng) {
        let crown = match kind {
            0 => 0.021,
            2 => 0.058,
            3 => 0.036,
            _ => 0.05,
        } * size;
        let dry = |q: P2| matches!(self.land.get(q), Some(OPEN) | Some(STEEP));
        let under = [[0.0, 0.0], [crown, 0.0], [-crown, 0.0], [0.0, crown], [0.0, -crown]];
        if self.clearance(p) > crown + 0.006 && under.iter().all(|o| dry(add(p, *o))) {
            self.trees.push(Tree { at: p, size, kind, tone: rng.unit() });
        }
    }

    /// A clump of up to `count` trees of `kinds` about `at`, `spread` wide, the tallest in the middle; `big` times
    /// a lone tree's size.
    fn clump(&mut self, at: P2, spread: f32, count: usize, kinds: &[u32], big: f32, rng: &mut Rng) {
        for _ in 0..count {
            let (angle, far) = (rng.range(0.0, TAU), spread * rng.unit().sqrt());
            let p = add(at, [far * angle.cos(), far * angle.sin()]);
            let size = big * (1.0 - 0.35 * far / spread.max(1e-6) + rng.range(-0.1, 0.1));
            let kind = rng.pick(kinds);
            self.tree(p, size, kind, rng);
        }
    }

    /// The piantata (the alberata in the hills): rows of pollards along some of the lot's fields' long sides, the
    /// vines trained between them, a tree every 30 metres or so of the town's measure, never quite in line.
    fn piantata(
        &mut self,
        base: &Base,
        strips: &[Strip],
        laid: &[bool],
        dir: &dyn Fn(usize) -> P2,
        lot: &Lot,
        rng: &mut Rng,
    ) {
        for i in 0..strips.len() {
            if !laid[i] || !rng.chance(0.5) {
                continue;
            }
            let st = &strips[i];
            if lot.along {
                // Along a terrace's edge: its back.
                let mut j = st.from as f32 + rng.range(0.5, 2.5);
                while (j as usize) < st.to {
                    let k = j as usize;
                    let p = self.wander(add(base.pts[k], mul(dir(k), st.ends[k - st.from] - rng.range(0.004, 0.016))));
                    let size = rng.range(0.45, 0.68);
                    if !rng.chance(0.1) {
                        self.tree(p, size, 1, rng);
                    }
                    j += 0.095 * rng.range(0.75, 1.25) / STEP;
                }
                continue;
            }
            let j = st.to;
            let len = st.ends[st.ends.len() - 1].min(strips.get(i + 1).map_or(f32::MAX, |n| n.ends[0]));
            let mut t = rng.range(0.025, 0.07);
            while t < len - 0.02 {
                let p = self.wander(add(base.pts[j], mul(dir(j), t)));
                let off = mul(turn(dir(j)), rng.range(-0.007, 0.007));
                let size = rng.range(0.45, 0.68);
                if !rng.chance(0.1) {
                    self.tree(add(p, off), size, 1, rng);
                }
                t += 0.095 * rng.range(0.75, 1.25);
            }
        }
    }

    /// A row of trees along a way, on the fields' edge: poplars or mulberries in the plain, cypresses in the hills.
    fn roadside(&mut self, base: &Base, from: usize, to: usize, rng: &mut Rng) {
        let kind = if self.plain { rng.pick(&[0, 1, 1]) } else { 0 };
        let mut j = from as f32 + rng.range(0.5, 3.0);
        while (j as usize) < to.min(base.pts.len() - 1) {
            let k = j as usize;
            let p = self.wander(add(base.pts[k], mul(base.normals[k], 0.012)));
            let size = if kind == 0 { rng.range(0.7, 0.95) } else { rng.range(0.55, 0.7) };
            self.tree(p, size, kind, rng);
            j += 0.1 * rng.range(0.85, 1.15) / STEP;
        }
    }

    /// Willows and poplars now and then along a bank's water meadows.
    fn willows(&mut self, base: &Base, from: usize, to: usize, rng: &mut Rng) {
        let mut j = from as f32 + rng.range(1.0, 10.0);
        while (j as usize) < to.min(base.pts.len() - 1) {
            let k = j as usize;
            let p = add(base.pts[k], mul(base.normals[k], rng.range(0.01, 0.04)));
            if rng.chance(0.5) {
                let size = rng.range(0.75, 0.95);
                self.tree(p, size, 0, rng);
            } else {
                let count = rng.pick(&[1, 2, 3]);
                self.clump(p, 0.03, count, &[1, 3], 1.0, rng);
            }
            j += rng.range(0.12, 0.45) / STEP;
        }
    }

    /// The open land between, laid from ditches across it: in the plain along the old grid, in the hills along the
    /// contour; now and then the ditch a field path.
    fn seeds(&mut self) {
        let spacing = 0.25;
        let mut rng = Rng(mix(self.c.seed ^ 0x5eed_5eed));
        let mut found: Vec<(f32, P2)> = Vec::new();
        let n = ((self.high[0] - self.low[0]) / spacing) as usize;
        let m = ((self.high[1] - self.low[1]) / spacing) as usize;
        for j in 0..m {
            for i in 0..n {
                let p = [
                    self.low[0] + (i as f32 + 0.5 + rng.range(-0.35, 0.35)) * spacing,
                    self.low[1] + (j as f32 + 0.5 + rng.range(-0.35, 0.35)) * spacing,
                ];
                let farmed = self.farmed.sample(p);
                if self.land.get(p) == Some(OPEN) && farmed >= 0.2 {
                    found.push((farmed + 0.3 * rng.unit(), p));
                }
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (k, (_, p)) in found.into_iter().enumerate() {
            if self.owner.get(p) != Some(0) || self.clearance(p) < 0.05 || self.shape_gap(p, 0.15) < 0.07 {
                continue;
            }
            let mut rng = Rng(mix(self.c.seed ^ (k as u32 + 7).wrapping_mul(0x3c6e_f372)));
            let line = self.ditch(p, &mut rng);
            if line.len() < 12 {
                continue;
            }
            let path = line.len() > 30 && rng.chance(0.15);
            let off = if path { HALF_WIDE[SENTIERO as usize] + VERGE + 0.001 } else { rng.range(0.004, 0.008) };
            if path {
                self.add_way(Way { line: line.clone(), half: HALF_WIDE[SENTIERO as usize], rank: SENTIERO }, true);
            }
            let follow = !self.plain || self.grade.sample(p) > TERRACED;
            for hand in [1.0, -1.0] {
                let (pts, normals) = offset(&line, |_| off, hand);
                let ok = pts.iter().map(|q| self.start(*q, 0.0)).collect();
                let front = path.then_some(self.ways.len() - 1);
                let base = Base { pts, normals, ok, front, follow, bank: false };
                self.sweep(&base, 0, None, &mut rng);
            }
        }
    }

    /// A ditch through `p` across the open land: along the grid in the plain, along the contour on a slope (or a
    /// slowly turning way on the level hills), as far as the land is open, a block's width at most.
    fn ditch(&self, p: P2, rng: &mut Rng) -> Vec<P2> {
        let hilly = !self.plain || self.grade.sample(p) > TERRACED;
        let seed = self.c.seed;
        let way_at = |q: P2, last: P2| -> P2 {
            let d = if hilly {
                let up = self.uphill.get(q).unwrap_or([0.0, 0.0]);
                if length(up) > 0.5 && self.grade.sample(q) > 120.0 {
                    turn(up)
                } else {
                    rotate(self.c.axis, 0.9 * (smooth2(q[0] * 0.35, q[1] * 0.35, seed ^ 0xd1) - 0.5))
                }
            } else {
                last
            };
            if dot(d, last) < 0.0 { mul(d, -1.0) } else { d }
        };
        let first = if hilly {
            way_at(p, [1.0, 0.0])
        } else {
            let turned = 0.1 * (smooth2(p[0] * 0.45, p[1] * 0.45, seed ^ 0x7e) - 0.5) + rng.range(-0.01, 0.01);
            let u = rotate(self.c.axis, turned);
            if rng.chance(0.5) { u } else { turn(u) }
        };
        let most = rng.range(0.6, 1.6) / 2.0;
        let mut halves: [Vec<P2>; 2] = [Vec::new(), Vec::new()];
        for (h, sign) in [1.0f32, -1.0].into_iter().enumerate() {
            let (mut q, mut d) = (p, mul(first, sign));
            let mut gone = 0.0;
            while gone < most {
                d = way_at(q, d);
                let next = add(q, mul(d, STEP));
                if self.land.get(next) != Some(OPEN)
                    || self.clearance(next) < 0.04
                    || self.shape_gap(next, 0.1) < 0.04
                    || self.farmed.sample(next) < 0.15
                {
                    break;
                }
                halves[h].push(next);
                q = next;
                gone += STEP;
            }
        }
        let [ahead, behind] = halves;
        let mut line: Vec<P2> = behind.into_iter().rev().collect();
        line.push(p);
        line.extend(ahead);
        line
    }

    /// The cells of the plan's grid still open in the well-farmed land: off the ways' corridors (a cell wider), and
    /// with no field, farm or copse on them or the cells about them (so the margins between lots are not counted).
    fn free_cells(&self) -> Vec<bool> {
        let (n, m) = (self.owner.n, self.owner.m);
        let mut way = vec![false; n * m];
        for &(a, b, r) in &self.segs {
            let r = r + CELL;
            let i0 = ((a[0].min(b[0]) - r - self.low[0]) / CELL).floor().max(0.0) as usize;
            let i1 = (((a[0].max(b[0]) + r - self.low[0]) / CELL).ceil().max(0.0) as usize).min(n);
            let j0 = ((a[1].min(b[1]) - r - self.low[1]) / CELL).floor().max(0.0) as usize;
            let j1 = (((a[1].max(b[1]) + r - self.low[1]) / CELL).ceil().max(0.0) as usize).min(m);
            for j in j0..j1 {
                for i in i0..i1 {
                    let k = j * n + i;
                    if !way[k] && seg_dist(self.owner.point(k), a, b) < r {
                        way[k] = true;
                    }
                }
            }
        }
        let mut free = vec![false; n * m];
        for j in 1..m.saturating_sub(1) {
            for i in 1..n.saturating_sub(1) {
                let k = j * n + i;
                if way[k] || self.land.data[k] != OPEN || self.owner.data[k] != 0 {
                    continue;
                }
                let about = [k - n - 1, k - n, k - n + 1, k - 1, k + 1, k + n - 1, k + n, k + n + 1];
                free[k] = about.iter().all(|&q| self.owner.data[q] == 0 && self.land.data[q] == OPEN)
                    && self.shows(self.owner.point(k)) > 0.5;
            }
        }
        free
    }

    /// The holes among the free cells as big as a small field or bigger, each its cells (4-connected).
    fn hole_cells(&self, free: &[bool]) -> Vec<Vec<usize>> {
        let (n, m) = (self.owner.n, self.owner.m);
        let mut seen = vec![false; n * m];
        let mut holes = Vec::new();
        let mut stack = Vec::new();
        for start in 0..n * m {
            if !free[start] || seen[start] {
                continue;
            }
            seen[start] = true;
            stack.push(start);
            let mut cells = Vec::new();
            while let Some(k) = stack.pop() {
                cells.push(k);
                let (i, j) = (k % n, k / n);
                let next = [
                    (i > 0).then(|| k - 1),
                    (i + 1 < n).then(|| k + 1),
                    (j > 0).then(|| k - n),
                    (j + 1 < m).then(|| k + n),
                ];
                for q in next.into_iter().flatten() {
                    if free[q] && !seen[q] {
                        seen[q] = true;
                        stack.push(q);
                    }
                }
            }
            if cells.len() as f32 * CELL * CELL >= LEAST_AREA {
                cells.sort_unstable();
                holes.push(cells);
            }
        }
        holes
    }

    /// What the sweeps left open in the farmed land, a field's size or more (Vanegas, Aliaga and Benes 2012, their
    /// parcels): each hole's oriented box halved again and again, a little off the middle, across or along,
    /// whichever leaves pieces nearer the proportion drawn, until each is a field's size; each piece pulled in off
    /// whatever lies about the hole and laid as a field, sharing its sides with its neighbors but now and then a
    /// headland or a ditch between them.
    fn holes(&mut self) {
        let free = self.free_cells();
        for (h, cells) in self.hole_cells(&free).into_iter().enumerate() {
            let mut rng = Rng(mix(self.c.seed ^ (h as u32 + 1).wrapping_mul(0x4f1b_bcdd) ^ 0x401e));
            self.fill(&cells, &mut rng);
        }
    }

    /// One hole's fields (see `holes`).
    fn fill(&mut self, cells: &[usize], rng: &mut Rng) {
        let pts: Vec<P2> = cells.iter().map(|k| self.owner.point(*k)).collect();
        let mid = mul(pts.iter().fold([0.0, 0.0], |s, p| add(s, *p)), 1.0 / pts.len() as f32);
        let grade = self.grade.sample(mid);
        let hilly = !self.plain || grade > TERRACED;
        let size = pts.len() as f32 * CELL * CELL;
        // Its fields' way: a small hole's own (its oriented box); a great one's, the land's: along the contour on a
        // slope, the old grid in the plain.
        let up = self.uphill.get(mid).unwrap_or([0.0, 0.0]);
        let e = if size > 0.3 && hilly && grade > TERRACED * 0.7 && length(up) > 0.5 {
            turn(up)
        } else if size > 0.3 && self.plain {
            rotate(self.c.axis, 0.1 * (smooth2(mid[0] * 0.45, mid[1] * 0.45, self.c.seed ^ 0x7e) - 0.5))
        } else {
            box_way(&pts)
        };
        let u = turn(e);
        let pad = 1.5 * CELL;
        let median = if hilly { HILL_AREA * (1.0 - 0.3 * smoothstep(TERRACED, 900.0, grade)) } else { PLAIN_AREA };
        // Cut down to fields: each piece the box about its own cells, so that a hole wrapped about other fields
        // falls apart into the pieces that lie on it.
        let bounds = |cells: &[P2]| {
            let (mut a0, mut a1, mut b0, mut b1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for q in cells {
                (a0, a1, b0, b1) = (a0.min(q[0]), a1.max(q[0]), b0.min(q[1]), b1.max(q[1]));
            }
            [a0 - pad, a1 + pad, b0 - pad, b1 + pad]
        };
        let mut leaves: Vec<([f32; 4], Vec<P2>)> = Vec::new();
        let mut stack: Vec<Vec<P2>> = vec![pts.iter().map(|p| [dot(*p, e), dot(*p, u)]).collect()];
        while let Some(cells) = stack.pop() {
            let r = bounds(&cells);
            let (w, l) = (r[1] - r[0], r[3] - r[2]);
            let area = (median * (AREA_SPREAD * normal(rng)).exp()).clamp(0.02, 0.25);
            let want = (ASPECT + 0.45 * normal(rng)).clamp(1.15, 2.85);
            let ratio = w.max(l) / w.min(l).max(1e-6);
            let full = cells.len() as f32 * CELL * CELL / ((w - 2.0 * pad + CELL) * (l - 2.0 * pad + CELL));
            if w * l <= 1.4 * area && ratio <= MOST_ASPECT && (full > 0.6 || w * l < 2.0 * LEAST_AREA) {
                leaves.push((r, cells));
                continue;
            }
            if (cells.len() as f32) * CELL * CELL < LEAST_AREA {
                continue;
            }
            let t = rng.range(0.4, 0.6);
            let off = |x: f32, y: f32| (x.max(y) / x.min(y).max(1e-6)).ln() - want.ln();
            let across = off(t * w, l).abs() + off((1.0 - t) * w, l).abs();
            let along = off(w, t * l).abs() + off(w, (1.0 - t) * l).abs();
            let (axis, c) = if across <= along { (0, r[0] + t * w) } else { (1, r[2] + t * l) };
            let (a, b): (Vec<P2>, Vec<P2>) = cells.iter().partition(|q| q[axis] < c);
            if a.is_empty() || b.is_empty() {
                // A sliver the cut misses: as it is.
                leaves.push((r, cells));
            } else {
                stack.extend([a, b]);
            }
        }
        leaves.sort_by(|x, y| x.0[2].total_cmp(&y.0[2]).then(x.0[0].total_cmp(&y.0[0])));
        // Each pulled in off what lies about the hole, side by side, until it lies clear.
        let at = |a: f32, b: f32| add(mul(e, a), mul(u, b));
        let clear = |p: P2| {
            self.land.get(p) == Some(OPEN)
                && self.farmed.sample(p) >= 0.12
                && self.clearance(p) > WANDER + 0.002
                && self.shape_gap(p, 0.05) > SHAPE_PAD + 0.004
        };
        // Each piece two ways: its box pulled in side by side off what lies about the hole until it lies clear; or
        // the hull of its own cells cut to four corners (a trapezoid, a gore filling a wedge between two lots
        // laid different ways). Whichever covers more.
        let mut fitted: Vec<[P2; 4]> = Vec::new();
        for (mut r, cells) in leaves {
            // Now and then a headland or a ditch on a side.
            for (s, x) in r.iter_mut().enumerate() {
                if rng.chance(0.3) {
                    let d = rng.range(0.004, 0.01);
                    *x += if s % 2 == 0 { d } else { -d };
                }
            }
            let mut boxed = None;
            // A side found clear stays so while the others are pulled in along it.
            let mut known = [false; 4];
            for _ in 0..6 {
                let (w, l) = (r[1] - r[0], r[3] - r[2]);
                if w < 0.04 || l < 0.04 {
                    break;
                }
                let corners = [[r[0], r[2]], [r[1], r[2]], [r[1], r[3]], [r[0], r[3]]];
                let bad: Vec<bool> = (0..4)
                    .map(|s| !known[s] && !self.edge_clear(&clear, &at, corners[s], corners[(s + 1) % 4]))
                    .collect();
                for (k, b) in known.iter_mut().zip(&bad) {
                    *k = !*b;
                }
                if !bad.iter().any(|b| *b) {
                    if clear(at(0.5 * (r[0] + r[1]), 0.5 * (r[2] + r[3]))) {
                        boxed = Some(corners);
                    }
                    break;
                }
                // Sides 0..4 run along b = r[2], a = r[1], b = r[3], a = r[0]: each pulled in if it is not clear.
                for (s, b) in bad.iter().enumerate() {
                    if *b {
                        match s {
                            0 => r[2] += 0.18 * l,
                            1 => r[1] -= 0.18 * w,
                            2 => r[3] -= 0.18 * l,
                            _ => r[0] += 0.18 * w,
                        }
                    }
                }
            }
            let mut hulled = None;
            // (The hull of the cells grown is the hull of their middles' hull grown.)
            let middles = hull(&cells);
            for grow in [0.8 * CELL, 0.3 * CELL] {
                let mut around = Vec::with_capacity(middles.len() * 4);
                for q in &middles {
                    for o in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
                        around.push(add(*q, mul(o, 0.5 * CELL + grow)));
                    }
                }
                let corners = quad(&hull(&around));
                if corners.len() == 4
                    && (0..4).all(|s| self.edge_clear(&clear, &at, corners[s], corners[(s + 1) % 4]))
                    && clear(at(
                        0.25 * (corners[0][0] + corners[1][0] + corners[2][0] + corners[3][0]),
                        0.25 * (corners[0][1] + corners[1][1] + corners[2][1] + corners[3][1]),
                    ))
                {
                    hulled = Some([corners[0], corners[1], corners[2], corners[3]]);
                    break;
                }
            }
            let size = |c: &[P2; 4]| area(c).abs();
            let pick = match (boxed, hulled) {
                (Some(b), Some(h)) => Some(if size(&h) > 1.15 * size(&b) { h } else { b }),
                (b, h) => b.or(h),
            };
            if let Some(c) = pick {
                fitted.push(c);
            }
        }
        if fitted.is_empty() {
            return;
        }
        self.lots += 1;
        let id = self.lots;
        let farm = (0..self.farms.len())
            .filter(|f| length(sub(self.farms[*f].yard, mid)) < 1.6)
            .min_by(|a, b| length(sub(self.farms[*a].yard, mid)).total_cmp(&length(sub(self.farms[*b].yard, mid))));
        let margin = 1.0 - smoothstep(0.2, 0.65, self.farmed.sample(mid));
        let steep = smoothstep(650.0, STEEPEST, grade);
        let lot = Lot {
            long: 0.0,
            along: false,
            aspect: ASPECT,
            count: 1,
            tiers: 1,
            fixed: None,
            id,
            farm,
            meadows: false,
            copse: false,
            grazed: (0.12 + 0.55 * margin + 0.4 * steep).min(0.9),
            piantata: false,
            olives: self.olives && grade > 80.0 && rng.chance(0.35),
        };
        let base = Base { pts: vec![mid], normals: vec![u], ok: vec![true], front: None, follow: true, bank: false };
        for c in fitted {
            let corners = c.map(|q| at(q[0], q[1]));
            let mut outline = Vec::new();
            let mut at_corner = [0; 4];
            for c in 0..4 {
                at_corner[c] = outline.len();
                let (p, q) = (corners[c], corners[(c + 1) % 4]);
                for t in side_points(length(sub(q, p)), None).into_iter().rev().skip(1).rev() {
                    outline.push(self.wander(add(p, mul(unit(sub(q, p)), t))));
                }
            }
            let r = aspect(&outline);
            if !(1.0..=MOST_ASPECT + 0.05).contains(&r) || area(&outline).abs() < LEAST_AREA || !self.fits(&outline, id)
            {
                continue;
            }
            self.filled += 1;
            self.put(outline, at_corner, &base, &lot, rng);
        }
    }

    /// Whether a side of a hole's piece (from `p` to `q` in its frame, `at` to the land) lies clear all along.
    fn edge_clear(&self, clear: &dyn Fn(P2) -> bool, at: &dyn Fn(f32, f32) -> P2, p: P2, q: P2) -> bool {
        let steps = ((length(sub(q, p)) / 0.03).ceil() as usize).max(2);
        (0..=steps).all(|i| {
            let t = 0.02 + 0.96 * i as f32 / steps as f32;
            let x = lerp(p, q, t);
            clear(at(x[0], x[1]))
        })
    }

    /// What is left in the farmed land: grass, scrub and clumps of trees, more of them toward the margins.
    fn leftovers(&mut self) {
        let mut rng = Rng(mix(self.c.seed ^ 0x1ef7_0be5));
        let spacing = 0.12;
        let n = ((self.high[0] - self.low[0]) / spacing) as usize;
        let m = ((self.high[1] - self.low[1]) / spacing) as usize;
        for j in 0..m {
            for i in 0..n {
                let p = [
                    self.low[0] + (i as f32 + 0.5 + rng.range(-0.4, 0.4)) * spacing,
                    self.low[1] + (j as f32 + 0.5 + rng.range(-0.4, 0.4)) * spacing,
                ];
                let farmed = self.farmed.sample(p);
                if !(0.0..1.2).contains(&farmed) || self.land.get(p) != Some(OPEN) || self.owner.get(p) != Some(0) {
                    continue;
                }
                let margin = 1.0 - smoothstep(0.2, 0.7, farmed);
                let gap = self.shape_gap(p, 0.3);
                if !rng.chance(0.02 + 0.08 * margin) || !(0.015..0.25).contains(&gap) {
                    continue;
                }
                if rng.chance(0.55) {
                    let count = rng.pick(&[2, 3, 4, 6]);
                    self.clump(p, 0.04, count, &[1, 1, 3, 2], 1.0, &mut rng);
                } else {
                    let count = rng.pick(&[1, 2, 3]);
                    self.clump(p, 0.03, count, &[3], 1.0, &mut rng);
                }
            }
        }
    }
}

/// The rivers' courses about `low`..`high` (in the town's layout), each point with its water's half width.
fn courses(ground: &Ground, low: P2, high: P2) -> Vec<Vec<(P2, f32)>> {
    let Some(wet) = ground.wet else { return Vec::new() };
    let inside = |p: P2| p[0] > low[0] - 0.5 && p[0] < high[0] + 0.5 && p[1] > low[1] - 0.5 && p[1] < high[1] + 0.5;
    let mut runs = Vec::new();
    for band in &wet.bands {
        let mut run: Vec<(P2, f32)> = Vec::new();
        for k in 0..band.points.len().saturating_sub(1) {
            let (a, b) = (ground.local(band.points[k]), ground.local(band.points[k + 1]));
            if !inside(a) && !inside(b) {
                if run.len() > 2 {
                    runs.push(std::mem::take(&mut run));
                }
                run.clear();
                continue;
            }
            let steps = (length(sub(b, a)) / STEP).ceil().max(1.0) as usize;
            for j in 0..steps {
                let (at, half) = band.course(k, j as f32 / steps as f32);
                run.push((ground.local(at), half / ground.scale));
            }
        }
        if run.len() > 2 {
            runs.push(run);
        }
    }
    runs
}

/// The runs of side-by-side strips that are `chosen`: from the first's first point to the last's last.
fn runs(strips: &[Strip], chosen: &[bool]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (st, c) in strips.iter().zip(chosen) {
        if !*c {
            continue;
        }
        match out.last_mut() {
            Some(r) if r.1 == st.from => r.1 = st.to,
            _ => out.push((st.from, st.to)),
        }
    }
    out
}

/// A point inside `shape`, by chance (none if it keeps missing).
fn inside(shape: &[P2], rng: &mut Rng) -> Option<P2> {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in shape {
        (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
    }
    (0..12).map(|_| [rng.range(lo[0], hi[0]), rng.range(lo[1], hi[1])]).find(|p| within(shape, *p))
}

/// A farm's shares of its crops (in Crop::ALL's order): each farm its own rotation.
fn farm_crops(rng: &mut Rng) -> [f32; 11] {
    let typical = [0.22, 0.14, 0.08, 0.08, 0.1, 0.12, 0.14, 0.0, 0.06, 0.04, 0.0];
    let mut out = [0.0; 11];
    for (o, t) in out.iter_mut().zip(typical) {
        *o = t * rng.range(0.5, 1.5);
    }
    out
}

/// The country drawn: its fields on the ground, its farmsteads and trees standing.
fn draw(c: &Country, plan: &Plan, fields: &mut Geometry, standing: &mut Geometry) {
    for plot in &plan.fields {
        let color = rgb_of(plot.color);
        let kind = plot.crop.look().1;
        // How deep in the farmed land each corner lies (city_ground.gdshader fades a field in by it, and its color
        // into the plain's over a wider belt), so the patchwork melts into the plain at its edge.
        let deep = |p: P2| smoothstep(0.1, 0.8, plan.farmed.sample(p));
        fields.field(centroid(&plot.outline), &plot.outline, deep, plot.furrows, color, kind);
    }
    for f in &plan.farms {
        let mut rng = Rng(mix(f.seed ^ c.seed));
        if f.great {
            cascina(standing, fields, f.at, f.way, f.back, &mut rng);
        } else {
            podere(standing, fields, f.at, f.way, f.back, &mut rng, &|p| plan.clearance(p) > 0.03);
        }
    }
    for t in &plan.trees {
        standing.tree(t.at, t.size, t.kind, t.tone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heights::HeightField;
    use crate::rivers::RiverBand;

    /// A piece of a way: its ends and its corridor's half width.
    type Piece = (P2, P2, f32);
    /// A rectangle in a farmstead's frame: from and to along its front, from and to back.
    type Span = ((f32, f32), (f32, f32));

    /// The map the test's country lies on (map pixels), its town at ANCHOR, laid out at the game's CITY_SCALE.
    const W: usize = 96;
    const H: usize = 96;
    const SCALE: f32 = 0.37;
    const ANCHOR: P2 = [48.0, 48.0];
    const REACH: f32 = 9.0;

    fn real(p: P2) -> P2 {
        add(ANCHOR, mul(sub(p, ANCHOR), SCALE))
    }
    fn local(p: P2) -> P2 {
        add(ANCHOR, mul(sub(p, ANCHOR), 1.0 / SCALE))
    }

    struct Lands {
        ids: Vec<u8>,
        coast: Vec<u8>,
        heights: HeightField,
        wet: Wet,
    }

    /// A country about a town at ANCHOR (in its layout): a lake to the south-west, a river from the west passing
    /// south of the town on to the south-east, a hill to the north-east; `hilly`, hills all about.
    fn lands(hilly: bool) -> Lands {
        let (lake, lake_r) = (add(ANCHOR, [-9.5, 8.5]), 5.2);
        let (mut ids, mut coast) = (Vec::new(), Vec::new());
        for y in 0..H {
            for x in 0..W {
                let p = local([x as f32 + 0.5, y as f32 + 0.5]);
                let d = (length(sub(p, lake)) - lake_r) * SCALE;
                let county: u16 = if d > 0.0 { 1 } else { 0 };
                ids.extend(county.to_le_bytes());
                coast.push((128.0 + 8.0 * d).clamp(0.0, 255.0) as u8);
            }
        }
        let cell = 0.125;
        let (hw, hh) = ((W as f32 / cell) as usize, (H as f32 / cell) as usize);
        let mut metres = vec![0i16; hw * hh];
        for j in 0..hh {
            for i in 0..hw {
                let o = sub(local([(i as f32 + 0.5) * cell, (j as f32 + 0.5) * cell]), ANCHOR);
                let hill = |c: P2, r: f32, h: f32| h * (-(length(sub(o, c)) / r).powi(2)).exp();
                let mut m = 60.0 + 3.0 * o[0] + hill([7.5, -7.0], 3.4, 1300.0);
                if hilly {
                    m += hill([-5.5, -6.0], 2.8, 800.0)
                        + hill([3.5, 7.5], 3.0, 700.0)
                        + hill([2.8, -3.0], 1.9, 820.0)
                        + 160.0 * smooth2(o[0] * 0.45, o[1] * 0.45, 9);
                }
                metres[j * hw + i] = m as i16;
            }
        }
        let heights = HeightField { width: hw, height: hh, cell, metres };
        let course: Vec<P2> =
            [[-11.0, -3.0], [-6.5, 1.0], [-3.0, 2.5], [0.0, 2.35], [3.0, 3.0], [6.0, 4.9], [11.0, 6.2]]
                .iter()
                .map(|p| real(add(ANCHOR, *p)))
                .collect();
        let points = resample(&rounded(&course), 0.15);
        let n = points.len();
        let band = RiverBand {
            points: points.clone(),
            reach: vec![0.06; n],
            push: (0..n).map(|k| turn(unit(sub(points[(k + 1).min(n - 1)], points[k.saturating_sub(1)])))).collect(),
            phase: (0..n).map(|k| k as f32 * 0.3).collect(),
            swing: vec![0.012; n],
            half: vec![0.018; n],
        };
        let wet = Wet::new(vec![band], [0.0, 0.0], [W as f32, H as f32]);
        Lands { ids, coast, heights, wet }
    }

    fn ground(l: &Lands) -> Ground<'_> {
        Ground {
            width: W,
            height: H,
            ids: &l.ids,
            coast: &l.coast,
            zero: 128.0,
            steps: 8.0,
            heights: &l.heights,
            relief: &l.heights,
            anchor: ANCHOR,
            scale: SCALE,
            wet: Some(&l.wet),
        }
    }

    /// The town's ways: a great road through it, a road up the hill, lanes south over the river, across the north
    /// slantwise and east beyond the river, a path.
    fn ways() -> Vec<Way> {
        let way = |pts: &[[f32; 2]], rank: u8| {
            let line: Vec<P2> = pts.iter().map(|p| add(ANCHOR, *p)).collect();
            Way { line: resample(&rounded(&line), 0.05), half: HALF_WIDE[rank as usize], rank }
        };
        vec![
            way(&[[-10.5, 0.9], [-6.0, 0.3], [-2.0, 0.1], [0.0, 0.0], [2.0, -0.2], [5.5, -0.9], [10.5, -1.6]], MAESTRA),
            way(&[[0.5, -0.4], [1.6, -2.2], [2.4, -3.6], [3.6, -4.6], [4.4, -6.2], [5.6, -7.4], [6.0, -10.5]], STRADA),
            way(&[[0.0, 0.2], [0.1, 2.3], [0.5, 4.5], [1.2, 6.5], [1.0, 10.5]], VICINALE),
            way(&[[-6.0, 0.35], [-4.0, -1.4], [-1.8, -3.0], [0.2, -4.2], [2.4, -3.6]], VICINALE),
            way(&[[0.5, 4.5], [3.5, 5.7], [7.0, 7.3], [10.5, 7.7]], VICINALE),
            way(&[[-2.5, 0.12], [-2.8, -1.5], [-4.0, -3.4]], VICINALE),
            way(&[[4.0, -0.75], [4.3, 0.5], [4.1, 1.8]], SENTIERO),
        ]
    }

    /// What the town has built outside its walls, as the builders claim it: its borghi along the great road, lone
    /// houses with their yards about the country, a village and a villa.
    struct Scene {
        houses: Vec<[P2; 4]>,
        village: P2,
        villa: [P2; 4],
    }

    fn scene() -> Scene {
        let mut rng = Rng(77);
        let mut houses = Vec::new();
        let road = Line::new(ways()[0].line.clone());
        for (from, to) in [(-2.6, -1.15), (1.15, 2.8)] {
            let mut x = from;
            while x < to {
                let (on, along) = road.at(road.along(add(ANCHOR, [x, 0.0])));
                for hand in [-1.0, 1.0] {
                    if rng.chance(0.75) {
                        let back = mul(turn(along), hand);
                        let at = add(on, mul(back, 0.05));
                        houses.push(framed(at, along, back, (-0.04, 0.04), (0.0, 0.07)));
                    }
                }
                x += rng.range(0.09, 0.14);
            }
        }
        for p in
            [[2.2, 1.4], [-3.2, 1.0], [5.0, -2.4], [-1.6, -1.6], [3.4, -1.6], [-5.5, -1.0], [1.4, 3.6], [-2.2, 3.9]]
        {
            let at = add(ANCHOR, p);
            let angle = rng.range(0.0, TAU);
            let (way, back) = ([angle.cos(), angle.sin()], turn([angle.cos(), angle.sin()]));
            houses.push(framed(at, way, back, (-0.045, 0.045), (0.0, 0.07)));
        }
        let villa_at = add(ANCHOR, [3.0, 1.55]);
        Scene {
            houses,
            village: add(ANCHOR, [-4.3, -3.9]),
            villa: framed(villa_at, [1.0, 0.0], [0.0, 1.0], (-0.21, 0.21), (-0.01, 0.35)),
        }
    }

    /// The test's country in `style`, handed with its ways and what the town built to `f`.
    fn with_country<R>(style: u8, reach: f32, f: impl FnOnce(&Country, &[Way], &Scene) -> R) -> R {
        let l = lands(style != LOMBARD);
        let g = ground(&l);
        let scene = scene();
        let heart = ANCHOR;
        let mut taken = Taken::new(heart, reach);
        taken.claim(&ngon(heart, 1.15, 24, 0.0));
        for h in &scene.houses {
            let c = middle(h);
            let grown: Vec<P2> = h.iter().map(|p| add(*p, mul(unit(sub(*p, c)), 0.028))).collect();
            taken.claim(&grown);
            // Its yard behind it.
            let (a, b, d) = (h[0], h[1], sub(h[3], h[0]));
            taken.claim(&[add(a, d), add(b, d), add(b, mul(d, 2.0)), add(a, mul(d, 2.0))]);
        }
        taken.claim(&ngon(scene.village, 0.62, 12, 0.0));
        taken.claim(&scene.villa);
        let seed = 7;
        let farmed = move |p: P2| {
            1.0 - (length(sub(p, heart)) - 1.4).max(0.0) / 2.6
                + 0.5 * (smooth2(p[0] * 0.9, p[1] * 0.9, seed ^ 0x3a) - 0.5)
        };
        let open = |p: P2| length(sub(p, heart)) > 1.25 && g.shore(p) > 0.0;
        let villages = [scene.village];
        let country = Country {
            ground: &g,
            seed,
            style,
            heart,
            reach,
            axis: rotate([0.0, -1.0], 0.21),
            farmed: &farmed,
            open: &open,
            taken: Some(&taken),
            villages: &villages,
        };
        f(&country, &ways(), &scene)
    }

    #[test]
    fn fields_keep_sane_proportions_most_near_two() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let mut r: Vec<f32> = plan.fields.iter().map(|f| aspect(&f.outline)).collect();
                assert!(r.len() > 300, "{} fields", r.len());
                r.sort_by(f32::total_cmp);
                let median = r[r.len() / 2];
                let sane = r.iter().filter(|x| (1.0..=3.05).contains(*x)).count() as f32 / r.len() as f32;
                assert!((1.8..=2.2).contains(&median), "style {style}: the median proportion is {median}");
                assert!(sane >= 0.95, "style {style}: {sane} of the fields within 1 to 3.05");
            });
        }
    }

    #[test]
    fn no_field_lies_on_a_way() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let all: Vec<&Way> = ways.iter().chain(&plan.added).collect();
                // The ways' pieces by the cell of a coarse grid, to look near each point only.
                let mut near: HashMap<(i32, i32), Vec<Piece>> = HashMap::new();
                for w in &all {
                    for pair in w.line.windows(2) {
                        let (lo, hi) = (
                            [pair[0][0].min(pair[1][0]), pair[0][1].min(pair[1][1])],
                            [pair[0][0].max(pair[1][0]), pair[0][1].max(pair[1][1])],
                        );
                        for i in ((lo[0] - 0.1) / 0.2).floor() as i32..=((hi[0] + 0.1) / 0.2).floor() as i32 {
                            for j in ((lo[1] - 0.1) / 0.2).floor() as i32..=((hi[1] + 0.1) / 0.2).floor() as i32 {
                                near.entry((i, j)).or_default().push((pair[0], pair[1], w.half + VERGE));
                            }
                        }
                    }
                }
                let mut points = 0;
                for f in &plan.fields {
                    let n = f.outline.len();
                    for k in 0..n {
                        for t in [0.0, 0.33, 0.67] {
                            let p = lerp(f.outline[k], f.outline[(k + 1) % n], t);
                            let cell = ((p[0] / 0.2).floor() as i32, (p[1] / 0.2).floor() as i32);
                            for (a, b, corridor) in near.get(&cell).into_iter().flatten() {
                                let d = seg_dist(p, *a, *b);
                                assert!(
                                    d >= corridor - 1e-4,
                                    "style {style}: a field's point {p:?} lies {d} from a way (its corridor {corridor})"
                                );
                            }
                            points += 1;
                        }
                    }
                }
                assert!(points > 10_000, "{points} points of fields");
            });
        }
    }

    #[test]
    fn fields_front_their_ways_along_them() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let mut fronting = 0;
                for f in &plan.fields {
                    let Some(w) = f.front else { continue };
                    let (a, b) = (f.outline[f.corners[0]], f.outline[f.corners[1]]);
                    if length(sub(b, a)) < 0.04 {
                        continue;
                    }
                    // The way's own chord under the front.
                    let way = Line::new(plan.ways[w].line.clone());
                    let under = sub(way.at(way.along(b)).0, way.at(way.along(a)).0);
                    let off = dot(unit(sub(b, a)), unit(under)).abs().min(1.0).acos().to_degrees();
                    assert!(off < 10.0, "style {style}: a field's front runs {off} degrees off its way's");
                    fronting += 1;
                }
                assert!(fronting > 100, "style {style}: {fronting} fields front a way");
            });
        }
    }

    #[test]
    fn fields_are_near_rectangles_but_never_perfect() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let (mut off, mut sides, mut bent) = (Vec::new(), 0, 0);
                for f in &plan.fields {
                    let n = f.outline.len();
                    for (i, &k) in f.corners.iter().enumerate() {
                        let p = f.outline[k];
                        let (before, after) = (f.outline[(k + n - 1) % n], f.outline[(k + 1) % n]);
                        let angle = dot(unit(sub(before, p)), unit(sub(after, p))).clamp(-1.0, 1.0).acos().to_degrees();
                        off.push(angle - 90.0);
                        // Its side to the next corner: bent somewhere along it?
                        let next = f.corners[(i + 1) % 4];
                        let side: Vec<P2> = if next > k {
                            f.outline[k..=next].to_vec()
                        } else {
                            f.outline[k..].iter().chain(&f.outline[..=next]).copied().collect()
                        };
                        let (a, b) = (side[0], side[side.len() - 1]);
                        sides += 1;
                        if side.iter().any(|q| seg_dist(*q, a, b) > 2e-4) {
                            bent += 1;
                        }
                    }
                }
                let spread = (off.iter().map(|d| d * d).sum::<f32>() / off.len() as f32).sqrt();
                let mut sizes: Vec<f32> = off.iter().map(|d| d.abs()).collect();
                sizes.sort_by(f32::total_cmp);
                let typical = sizes[sizes.len() / 2];
                assert!(spread >= 1.5, "style {style}: the corners spread {spread} degrees about square");
                assert!(typical < 10.0, "style {style}: the typical corner is {typical} degrees off square");
                assert!(bent as f32 > 0.5 * sides as f32, "style {style}: {bent} of {sides} sides bend");
            });
        }
    }

    #[test]
    fn farmsteads_stand_by_their_tracks_among_their_fields() {
        with_country(LOMBARD, REACH, |c, ways, _| {
            let plan = plan(c, ways);
            assert!(plan.farms.len() >= 6, "{} farmsteads", plan.farms.len());
            let tracks: Vec<&Way> = plan.added.iter().filter(|w| w.rank == CARRAIA).collect();
            assert_eq!(tracks.len(), plan.farms.len());
            for (f, t) in plan.farms.iter().zip(&tracks) {
                let start = t.line[0];
                assert!(length(sub(start, f.yard)) < 0.4, "a track begins {:?} from its farm", sub(start, f.yard));
                let end = t.line[t.line.len() - 1];
                let on = ways.iter().map(|w| away(&w.line, end)).fold(f32::MAX, f32::min);
                assert!(on < 0.02, "a track ends {on} from the nearest way");
                let near = plan.fields.iter().filter(|p| length(sub(centroid(&p.outline), f.yard)) < 0.7).count();
                assert!(near >= 3, "a farm with {near} fields about it");
            }
        });
    }

    #[test]
    fn no_hole_the_size_of_a_holding_is_left_in_the_farmed_land() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                assert!(plan.filled > 50, "style {style}: {} fields laid in the holes", plan.filled);
                let holes = plan.hole_cells(&plan.free_cells());
                let greatest = holes.iter().map(|h| h.len() as f32 * CELL * CELL).fold(0.0, f32::max);
                assert!(greatest < 0.15, "style {style}: a hole of {greatest} square units is left");
            });
        }
    }

    #[test]
    fn the_country_is_the_same_every_time() {
        let run = || {
            with_country(TUSCAN, REACH, |c, ways, _| {
                let (mut fields, mut standing) = (Geometry::default(), Geometry::default());
                let added = lay(c, ways, &mut fields, &mut standing);
                (
                    fields.positions,
                    fields.colors,
                    standing.positions,
                    added.iter().map(|w| w.line.clone()).collect::<Vec<_>>(),
                )
            })
        };
        assert!(run() == run());
    }

    #[test]
    #[ignore]
    fn proportions_histogram() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let mut r: Vec<f32> = plan.fields.iter().map(|f| aspect(&f.outline)).collect();
                r.sort_by(f32::total_cmp);
                let mut bins = [0usize; 8];
                for x in &r {
                    bins[(((x - 1.0) / 0.25) as usize).min(7)] += 1;
                }
                let fronting = plan.fields.iter().filter(|f| f.front.is_some()).count();
                println!(
                    "style {style}: {} fields ({fronting} on ways), median {}, bins of 0.25 from 1: {bins:?}, dropped {:?}, {} in holes",
                    r.len(),
                    r[r.len() / 2],
                    plan.dropped,
                    plan.filled
                );
                let holes = plan.hole_cells(&plan.free_cells());
                let mut sizes: Vec<f32> = holes.iter().map(|h| h.len() as f32 * CELL * CELL).collect();
                sizes.sort_by(|a, b| b.total_cmp(a));
                println!(
                    "  holes left: {} of {} square units, the greatest {:?}",
                    sizes.len(),
                    sizes.iter().sum::<f32>(),
                    &sizes[..sizes.len().min(8)]
                );
                for laid in 0..3 {
                    let mut r: Vec<f32> =
                        plan.fields.iter().filter(|f| f.laid == laid).map(|f| aspect(&f.outline)).collect();
                    if r.is_empty() {
                        continue;
                    }
                    r.sort_by(f32::total_cmp);
                    let squat = r.iter().filter(|x| **x < 1.25).count();
                    println!("  laid {laid}: {} fields, median {}, below 1.25: {squat}", r.len(), r[r.len() / 2]);
                }
            });
        }
    }

    /// Times the country of a town as great as Milan and of a small one, and counts their triangles.
    #[test]
    #[ignore]
    fn timing() {
        let l = lands(false);
        let g = ground(&l);
        for (name, walled, reach, roads) in [("Milan", 3.8f32, 11.0f32, 9usize), ("small town", 0.55, 4.5, 3)] {
            let heart = ANCHOR;
            let r = 0.5 * walled + 0.4;
            let mut ways = Vec::new();
            for k in 0..roads {
                let a = TAU * k as f32 / roads as f32 + 0.3;
                let bend = 0.25 * (k as f32 * 1.7).sin();
                let pts: Vec<P2> = (0..=12)
                    .map(|i| {
                        let t = r + (reach + 1.0 - r) * i as f32 / 12.0;
                        let b = a + bend * (t / reach);
                        add(heart, [t * b.cos(), t * b.sin()])
                    })
                    .collect();
                let rank = if k % 3 == 0 { MAESTRA } else { STRADA };
                ways.push(Way { line: resample(&rounded(&pts), 0.05), half: HALF_WIDE[rank as usize], rank });
            }
            for ring in [r + 2.0, r + 4.5] {
                if ring > reach {
                    continue;
                }
                let pts: Vec<P2> = (0..=48)
                    .map(|i| {
                        let a = TAU * i as f32 / 48.0;
                        add(heart, mul([a.cos(), a.sin()], ring * (1.0 + 0.08 * (3.0 * a).sin())))
                    })
                    .collect();
                ways.push(Way {
                    line: resample(&rounded(&pts), 0.05),
                    half: HALF_WIDE[VICINALE as usize],
                    rank: VICINALE,
                });
            }
            let mut taken = Taken::new(heart, reach);
            taken.claim(&ngon(heart, r + 0.1, 32, 0.0));
            let belt = 2.0 + 0.3 * walled;
            let farmed = move |p: P2| {
                1.0 - (length(sub(p, heart)) - r - 0.3).max(0.0) / belt
                    + 0.5 * (smooth2(p[0] * 0.9, p[1] * 0.9, 0x3a) - 0.5)
            };
            let open = |p: P2| length(sub(p, heart)) > r + 0.15 && g.shore(p) > 0.0;
            let country = Country {
                ground: &g,
                seed: 5,
                style: LOMBARD,
                heart,
                reach,
                axis: rotate([0.0, -1.0], 0.21),
                farmed: &farmed,
                open: &open,
                taken: Some(&taken),
                villages: &[],
            };
            let started = std::time::Instant::now();
            let (mut fields, mut standing) = (Geometry::default(), Geometry::default());
            let added = lay(&country, &ways, &mut fields, &mut standing);
            let took = started.elapsed();
            let trees = standing.trees();
            println!(
                "{name}: the country in {took:?}: {} triangles of fields and farmyards, {} of farmsteads, {} of trees, {} tracks and paths",
                fields.indices.len() / 3,
                standing.indices.len() / 3,
                trees.indices.len() / 3,
                added.len()
            );
        }
    }

    /// How long a whole town takes to build as it is now, for measure.
    #[test]
    #[ignore]
    fn town_timing() {
        let l = lands(false);
        let g = ground(&l);
        for pop in [200_000u32, 5_000] {
            let site = Site {
                at: ANCHOR,
                county: 1,
                pop,
                seed: 3,
                walls: 2,
                links: vec![],
                roads: vec![],
                near: vec![],
                style: LOMBARD,
                special: 0,
                haven: 0,
            };
            let started = std::time::Instant::now();
            let built = city(&g, &site);
            let took = started.elapsed();
            let tris = built.map(|c| {
                (
                    (c.standing.indices.len() + c.ground.indices.len()) / 3,
                    c.trees.indices.len() / 3,
                    c.far_trees.indices.len() / 3,
                )
            });
            println!(
                "a town of {pop}: built in {took:?}, (all but its trees, its trees, its trees afar) {tris:?} triangles"
            );
        }
    }

    /// Writes plan views of the test's country (fields in their tints over the plain, the ways by rank,
    /// farmsteads, tracks and trees) as PPM to $PLAN_VIEW (or the temp dir).
    #[test]
    #[ignore]
    fn plan_view() {
        let dir = std::env::var("PLAN_VIEW").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
        for (style, name) in [(LOMBARD, "plain"), (TUSCAN, "hills")] {
            with_country(style, REACH, |c, ways, scene| {
                let started = std::time::Instant::now();
                let plan = plan(c, ways);
                println!(
                    "{name}: {} fields, {} farms, {} trees, {} tracks and paths in {:?}",
                    plan.fields.len(),
                    plan.farms.len(),
                    plan.trees.len(),
                    plan.added.len(),
                    started.elapsed()
                );
                let whole = render(c, &plan, scene, (c.heart, REACH, 90.0));
                std::fs::write(dir.join(format!("{name}.ppm")), whole).unwrap();
                let close = render(c, &plan, scene, (add(c.heart, [-2.6, -2.0]), 1.8, 400.0));
                std::fs::write(dir.join(format!("{name}-close.ppm")), close).unwrap();
                let hill = render(c, &plan, scene, (add(c.heart, [2.6, -2.9]), 1.8, 400.0));
                std::fs::write(dir.join(format!("{name}-slope.ppm")), hill).unwrap();
                let bank = render(c, &plan, scene, (add(c.heart, [1.6, 2.9]), 1.6, 450.0));
                std::fs::write(dir.join(format!("{name}-bank.ppm")), bank).unwrap();
            });
        }
    }

    /// A plan view about `center`, `half` each way, `scale` pixels a unit, as PPM.
    fn render(c: &Country, plan: &Plan, scene: &Scene, (center, half, scale): (P2, f32, f32)) -> Vec<u8> {
        let size = (2.0 * half * scale) as usize;
        let low = sub(center, [half, half]);
        let cell = 1.0 / scale;
        let at = |k: usize| [low[0] + ((k % size) as f32 + 0.5) * cell, low[1] + ((k / size) as f32 + 0.5) * cell];
        let g = c.ground;
        // The plain: its own color, unevenly, lit as the land lies; the water.
        let reference = [REFERENCE.0, REFERENCE.1, REFERENCE.2];
        let mut plain = vec![[0.0f32; 3]; size * size];
        let mut px = vec![[0.0f32; 3]; size * size];
        for k in 0..size * size {
            let p = at(k);
            let e = 0.05;
            let (hx, hy) = (
                g.raised(add(p, [e, 0.0])) - g.raised(sub(p, [e, 0.0])),
                g.raised(add(p, [0.0, e])) - g.raised(sub(p, [0.0, e])),
            );
            let light = (1.0 - 0.006 * (hx * 0.6 + hy * 0.8)).clamp(0.55, 1.35);
            // Contour lines every 40 metres.
            let h = g.raised(p);
            let near_line = (h / 40.0 - (h / 40.0).round()).abs() * 40.0
                / (0.5 * (hx.abs() + hy.abs()) / (2.0 * e) * cell).max(1e-3);
            let light = if near_line < 0.6 && h > 70.0 { light * 0.86 } else { light };
            let mottle = 0.88 + 0.2 * smooth2(p[0] * 0.8, p[1] * 0.8, 3) + 0.06 * smooth2(p[0] * 5.0, p[1] * 5.0, 4);
            let wild = 1.0 - 0.12 * smoothstep(0.1, -0.4, plan.farmed.sample(p));
            let base = [0.5 * mottle * light * wild, 0.5 * mottle * light, 0.3 * mottle * light * wild];
            plain[k] = base;
            px[k] = if g.shore(p) < 0.0
                || g.river(p)
                    && plan.land.get(p) == Some(WATER)
                    && g.wet.is_some_and(|w| w.off_course(g.real(p), 0.2) < 0.018 + 0.004)
            {
                [0.24, 0.37, 0.42]
            } else {
                base
            };
        }
        let fill = |px: &mut Vec<[f32; 3]>, shape: &[P2], f: &dyn Fn(P2, [f32; 3]) -> [f32; 3]| {
            cells_in(shape, low, cell, (size, size), |k| px[k] = f(at(k), px[k]));
        };
        // The town's ground and what it built.
        fill(&mut px, &ngon(c.heart, 1.15, 24, 0.0), &|_, _| [0.62, 0.55, 0.45]);
        fill(&mut px, &ngon(scene.village, 0.62, 12, 0.0), &|_, b| [b[0] * 1.15, b[1] * 1.08, b[2] * 1.2]);
        fill(&mut px, &scene.villa, &|_, _| [0.55, 0.6, 0.38]);
        // The fields, each its crop's color over the plain under it (as REFERENCE is to it), its furrows or rows faintly.
        for f in &plan.fields {
            let tint = [f.color.0 / reference[0], f.color.1 / reference[1], f.color.2 / reference[2]];
            let kind = f.crop.look().1;
            let (s, k) = f.furrows.sin_cos();
            let shown = f.shown;
            fill(&mut px, &f.outline, &|p, _| {
                let k0 = ((p[0] - low[0]) * scale) as usize + ((p[1] - low[1]) * scale) as usize * size;
                let under = plain[k0.min(plain.len() - 1)];
                let u = (p[0] * k + p[1] * s) / 0.028;
                let stripe = if kind == SOWN {
                    1.0 + 0.05 * (u * TAU).sin()
                } else if kind == VINES {
                    if (u * 0.5).fract() < 0.4 { 0.8 } else { 1.0 }
                } else {
                    1.0
                };
                let mut out = [0.0; 3];
                for i in 0..3 {
                    let tinted = under[i] * tint[i] * stripe;
                    out[i] = under[i] + (tinted - under[i]) * shown;
                }
                out
            });
            // Its edge a little worn.
            let n = f.outline.len();
            for e in 0..n {
                let (a, b) = (f.outline[e], f.outline[(e + 1) % n]);
                let steps = (length(sub(b, a)) * scale * 2.0) as usize + 1;
                for t in 0..=steps {
                    let p = lerp(a, b, t as f32 / steps as f32);
                    let (i, j) = (((p[0] - low[0]) * scale) as i64, ((p[1] - low[1]) * scale) as i64);
                    if i >= 0 && j >= 0 && (i as usize) < size && (j as usize) < size {
                        let q = &mut px[j as usize * size + i as usize];
                        *q = [q[0] * (1.0 - 0.1 * shown), q[1] * (1.0 - 0.1 * shown), q[2] * (1.0 - 0.1 * shown)];
                    }
                }
            }
        }
        // With $PLAN_HOLES, the holes left, in red.
        if std::env::var("PLAN_HOLES").is_ok() {
            let free = plan.free_cells();
            for cells in plan.hole_cells(&free) {
                for k in cells {
                    let q = plan.owner.point(k);
                    let sq = [sub(q, [0.01, 0.01]), add(q, [0.01, -0.01]), add(q, [0.01, 0.01]), add(q, [-0.01, 0.01])];
                    fill(&mut px, &sq, &|_, b| [b[0] * 0.5 + 0.45, b[1] * 0.5, b[2] * 0.5]);
                }
            }
        }
        // The ways by rank, as wide as they are drawn (their verges thinning).
        let road = [0.62, 0.55, 0.42];
        for w in plan.ways.iter() {
            let r = 1.5 * w.half;
            for pair in w.line.windows(2) {
                let (lo, hi) = (
                    [pair[0][0].min(pair[1][0]) - r, pair[0][1].min(pair[1][1]) - r],
                    [pair[0][0].max(pair[1][0]) + r, pair[0][1].max(pair[1][1]) + r],
                );
                let (i0, i1) = (
                    ((lo[0] - low[0]) * scale).max(0.0) as usize,
                    (((hi[0] - low[0]) * scale).max(0.0) as usize).min(size - 1),
                );
                let (j0, j1) = (
                    ((lo[1] - low[1]) * scale).max(0.0) as usize,
                    (((hi[1] - low[1]) * scale).max(0.0) as usize).min(size - 1),
                );
                if lo[0] > low[0] + 2.0 * half || lo[1] > low[1] + 2.0 * half || hi[0] < low[0] || hi[1] < low[1] {
                    continue;
                }
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let k = j * size + i;
                        let d = seg_dist(at(k), pair[0], pair[1]);
                        if d < r.max(0.6 * cell) {
                            let a = 0.9 * (1.0 - smoothstep(0.55 * r, r.max(0.6 * cell), d));
                            let q = &mut px[k];
                            *q =
                                [q[0] + (road[0] - q[0]) * a, q[1] + (road[1] - q[1]) * a, q[2] + (road[2] - q[2]) * a];
                        }
                    }
                }
            }
        }
        // Houses, farmsteads (their yards and buildings).
        for h in &scene.houses {
            fill(&mut px, h, &|_, _| [0.66, 0.36, 0.27]);
        }
        for f in &plan.farms {
            let (wide, deep) = if f.great { (0.32, 0.26) } else { (0.2, 0.2) };
            fill(&mut px, &framed(f.at, f.way, f.back, (0.0, wide), (0.0, deep)), &|_, _| [0.66, 0.58, 0.45]);
            let rows: &[Span] = if f.great {
                &[((0.02, 0.3), (0.19, 0.25)), ((0.02, 0.3), (0.01, 0.08)), ((0.245, 0.3), (0.08, 0.19))]
            } else {
                &[((0.02, 0.14), (0.1, 0.172)), ((0.14, 0.205), (0.104, 0.166))]
            };
            for (u, v) in rows {
                fill(&mut px, &framed(f.at, f.way, f.back, *u, *v), &|_, _| [0.68, 0.34, 0.24]);
            }
        }
        // The trees, their crowns and a little shadow.
        for t in &plan.trees {
            let r = match t.kind {
                0 => 0.021,
                2 => 0.058,
                3 => 0.036,
                _ => 0.05,
            } * t.size;
            let green = match t.kind {
                0 => [0.17, 0.25, 0.13],
                3 => [0.3, 0.37, 0.2],
                _ => [0.24, 0.33, 0.15],
            };
            let tone = 0.85 + 0.3 * t.tone;
            fill(&mut px, &ngon(add(t.at, [0.4 * r, 0.4 * r]), r, 8, 0.0), &|_, q| {
                [q[0] * 0.7, q[1] * 0.7, q[2] * 0.7]
            });
            fill(&mut px, &ngon(t.at, r, 8, t.tone), &|p, _| {
                let lit = 1.0 + 0.25 * dot(unit(sub(p, t.at)), [-0.6, -0.8]);
                [green[0] * tone * lit, green[1] * tone * lit, green[2] * tone * lit]
            });
        }
        let mut out = format!("P6\n{size} {size}\n255\n").into_bytes();
        for q in px {
            out.extend(q.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
        out
    }
}
