//! The country about a town as it was farmed in 1490: one continuous patchwork of fields (the user, 22 November:
//! fields "are not lone things; they are continuous and only divided by borders, paths, brooks"; roads, rivers and
//! lakes "are the natural borders for the fields ... that water must be the border"; a field's area "much, much
//! larger (20x-100x) than a house's area"; 21 November: their aspect "3.0 > r > 1.0 ... p50 = 2.0").
//!
//! - **Roads first, then blocks.** The town's ways are laid first, then its farmsteads with their tracks and the
//!   field paths that run in from the roads. The farmed land, cut by every way's corridor (its half width and a
//!   verge), the rivers and their banks, the lakes and the sea, the town and what it built outside its walls, the
//!   farmsteads' yards and the slopes too steep to plough, falls into blocks.
//! - **Each block cut into fields.** On a grid of cells (CELL) a block is cut again and again, each piece across its
//!   long side as the land lies there (along the nearest way or river, else along the contour on a slope or the old
//!   grid in the Po plain), where the pieces come out nearest a field's drawn size and proportion, until each is a
//!   field (Vanegas, Aliaga and Benes 2012, their parcels, cut by the lie of the land). The cuts sway with one broad
//!   noise, so neighbors' sides run on together, and each turns a little off its frame. Every cell of a block
//!   belongs to one field; between fields there is nothing but their common border.
//! - **Outlines traced and shared.** Each field's outline is traced from its cells, border by border: each border
//!   between two fields is traced once, simplified and smoothed, and both fields take it, so they share it exactly.
//!   A border on a way's verge, the water's edge or a farmstead's yard is laid on that edge itself. A border between
//!   two fields is drawn as walked and ploughed, never ruled (`Plan::natural`: its own bow, now and then a kink, a
//!   fine wobble, its nodes moved off the grid); a field's corners are rounded as drawn (`eased_corners`).
//! - **Sizes and proportions.** At the one scale (P-62, `K`): a field is drawn K times as long and wide as it was
//!   in 1490, so as laid its area is its true area times K squared (`FIELD_HECTARES`, by its region); its proportion
//!   about 2 (median 1.95), within 1 and 3 for all but a few (the Emilian piantata's strips ran some 30-35 by 60-80
//!   metres, IGM, Atlante dei tipi geografici; the Ager Centuriatus of the Po plain, its 710-metre squares cut into
//!   strips and plots).
//! - **Borders.** Borders between two fields carry a soft margin of grass and weeds; some carry a field path; many
//!   a loose row of trees (the hills' hedgerow oaks and shrubs, the plain's rows of pollards), a clump where two
//!   meet; the rivers' banks their willows and poplars, a way now and then its row of poplars or cypresses.
//! - **Trees** (P-18; drawn as pictures, godot/map/forest.gd). In the fields: the vines' rows of pollard maples and
//!   elms (the piantata of the plain, the alberata of the hills: Sereni), olives in loose rows along the contour in
//!   Tuscany and the south, an orchard by a farm, an oak or a walnut left standing in a meadow or by the edge of the
//!   plough (never out in its furrows), the grazed copses at the margins; beyond the fields clumps of trees and scrub,
//!   more toward the wild.
//! - **Farms first.** The farmsteads stand square to the lanes and a little back from them (a cascina every 1.2-2
//!   units in the plain, a podere every 0.8-1.2 in the hills), some deeper in their fields, each with its track to
//!   the nearest way, its yard and its kitchen garden. The farmed land reaches out along the ways and around
//!   the farms and villages and thins out between them, its last fields grazed, broken by pasture and fading
//!   into the wild.
//! - **Crops by farm and place:** wheat ripe and green, barley, stubble, fallow, ploughland, meadows and vines; the
//!   plain's water meadows by its rivers; olive-grove meadows on the slopes of Tuscany and the south, none in the Po
//!   plain; more pasture toward the margins and on the steep ground. Each field's color is its crop's own, as it
//!   looks over the Po plain (measured from a satellite photograph of farmland: city_ground.gdshader pulls it a
//!   little toward the plain under it, against PLAIN_LOOK, and eases it into the plain where the farmland thins).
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
    /// Local brooks and canals drawn by the town, which fields keep off and border.
    pub streams: &'a [Vec<(P2, f32)>],
    /// How fine its farmsteads are drawn (1, or an inland town's FINE): as its town's houses.
    pub fine: f32,
}

/// The country about a town laid out (`plan`) and drawn: its fields, their margins and the rivers' banks onto
/// `fields` (the ground), its farmsteads onto `standing`. Returns the tracks to its farmsteads and its
/// field paths, for the town to lay as roads.
pub(super) fn lay(country: &Country, ways: &[Way], fields: &mut Geometry, standing: &mut Geometry) -> Vec<Way> {
    let plan = plan(country, ways);
    draw(country, &plan, fields, standing);
    plan.added
}

/// The plan's grid (the cells the fields are cut from), and how far apart the points of a field path are.
const CELL: f32 = 0.025;
const STEP: f32 = 0.04;
/// How far a field keeps off a way beyond its half width: its verge and its ditch.
const VERGE: f32 = 0.008;
/// The buckets ways and shapes are found in (a way within BUCKET of a point is always found), and the coarse grids
/// (how farmed, how steep, the lie of the land).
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
const RIVER: u8 = 4;
/// Slopes (metres a map pixel, `Ground::grade`): the fields run along the contour from TERRACED; none are ploughed
/// past STEEPEST, where the woods and the pasture are.
const TERRACED: f32 = 300.0;
const STEEPEST: f32 = 1000.0;
/// `hectares` of land in life as drawn at the one scale (`K` times as long, K squared times the area), in square
/// units of the layout.
const fn drawn_hectares(hectares: f32) -> f32 {
    hectares * 1.0e4 * K * K / (UNIT_METRES * UNIT_METRES)
}
/// A field's area in life, its median by where it lies (hectares; P-62, the user's one scale):
/// - the Tuscan hills' (`TUSCAN`, and Rome's and the Po plain's hills): the podere's many small pieces under the
///   mezzadria, each a few staiora (the Florentine staioro some 525 square metres): the Bigallo's and the hospitals'
///   field plans of the Florentine contado give pieces of 1.5 to 4.5 staiora and whole poderi near the town of 51 to
///   70 (their cabrei, a little later than 1490: Imago Tusciae, Università di Siena), and Sereni (Storia del
///   paesaggio agrario italiano, 1961) the coltura promiscua's small fields between rows of vines on trees: some half
///   a hectare;
/// - the Po plain's (`LOMBARD`, `VENETIAN` on the level): larger, the cascina's fields between its irrigation ditches
///   and the piantata's strips (30-35 by 60-80 metres: IGM, Atlante dei tipi geografici), some 1.5 hectares;
/// - the south's (`SOUTHERN`): the open fields of the masserie and the latifondi, unhedged cereal land laid out in
///   great pieces (Sereni), some 4 hectares;
/// - Liguria's (`LIGURIAN`): terraces and vineyards on the slopes, a fifth of a hectare.
const FIELD_HECTARES: [(u8, f32); 6] =
    [(LIGURIAN, 0.2), (LOMBARD, 1.5), (TUSCAN, 0.5), (ROMAN, 1.0), (SOUTHERN, 4.0), (VENETIAN, 1.5)];
/// The hills' fields of a plain's region (the Lombard and Venetian prealps, the Oltrepò): as Tuscany's.
const HILL_HECTARES: f32 = 0.5;
/// How much of what is wanted a field comes out as laid: cut from the land's cells, against its ways and water, the
/// fields come out squatter and smaller than drawn for (the median about two thirds).
const LAID: f32 = 0.64;
/// Fields' proportions (long side over short, drawn from N(ASPECT, ASPECT_SPREAD) within 1.25 and 2.9) and their
/// areas: lognormal about their region's (`FIELD_HECTARES`, less on the slopes) by AREA_SPREAD in its logarithm, drawn
/// above what is wanted as laid (`LAID`; as laid, the proportion's median about 1.95). What is left smaller than
/// LEAST_FIELD (a tenth of a hectare in life) is joined to a neighbor, or left to grass.
const ASPECT: f32 = 2.4;
const ASPECT_SPREAD: f32 = 0.4;
const AREA_SPREAD: f32 = 0.5;
const LEAST_FIELD: f32 = drawn_hectares(0.1);
/// How farmed the land must be to be cut into fields (`Plan::farmed`): the fields there show hardly at all.
const FARMED_FROM: f32 = 0.1;
/// How far the cuts between fields bend, and over what length: one broad sway over the country, so neighbors' sides
/// run on together.
const BEND: f32 = 0.035;
const BEND_LENGTH: f32 = 0.6;
/// How far each cut turns off its frame (radians, N(0, CUT_TURN)): sides never quite parallel, fields a little
/// trapezoid.
const CUT_TURN: f32 = 0.05;
/// Each border between two fields, as it was walked and ploughed, never ruled (the user, 28 November: "the lines are
/// more straight than the real-world screenshot ... drawn with a ruler"; measured on the user's photograph, a border
/// bows a median 4% of its length, the clean ones some 3%): its own bow (N(0, BOW) of its chord, at most BOW_MOST),
/// now and then a kink of 3-8 degrees where an old bound stood (KINKED of them), and a fine wobble along it (WOBBLE
/// high, over WOBBLE_LENGTH). Each node where only fields meet is moved off the cells' grid by up to NUDGE.
const BOW: f32 = 0.04;
const BOW_MOST: f32 = 0.06;
const KINKED: f32 = 0.4;
const WOBBLE: (f32, f32) = (0.004, 0.006);
const WOBBLE_LENGTH: (f32, f32) = (0.15, 0.25);
const NUDGE: f32 = 0.02;
/// The points kept of a border between fields: none nearer than this to the line through those kept.
const BORDER_TOLERANCE: f32 = 0.002;
/// A cut meeting its piece's side at less than this (radians) leaves a wedge: it costs WEDGE more.
const SHARPEST: f32 = 0.87;
const WEDGE: f32 = 1.0;
/// How far beyond a way's corridor, the water's edge or a yard a field's side on it is laid, so its chords never
/// cut in.
const SNAP_OUT: f32 = 0.0025;
/// What bounds a cell of the grid for the fields (`Plan::bound`): free to farm, a way's corridor, a river and its
/// banks, a lake or the sea, a farmstead's yard, or anything else (the town, the slopes, the wild).
const FREE: u8 = 0;
const BY_WAY: u8 = 1;
const BY_RIVER: u8 = 2;
const BY_SHORE: u8 = 3;
const BY_YARD: u8 = 4;
const BY_ELSE: u8 = 5;
/// A cell's code in a field's border: its bound's, or its field's number past FIELD_CODE.
const FIELD_CODE: u32 = 8;
/// How far the nearest way or river turns the lie of the land.
const LIE_REACH: f32 = 0.9;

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

    /// Its color and its kind (city_ground.gdshader's mark: furrows, grass, rows of vines).
    ///
    /// The colors are a satellite photograph of Mediterranean farmland in early summer (the user's, 22 November),
    /// measured: k-means over 170 fields' interiors (roads, buildings, crowns and borders masked) gives about half the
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
            // Vines in rows over their earth; an olive-grove meadow's dry grass.
            Crop::Vines => ((0.593, 0.486, 0.364), VINES),
            Crop::Olives => ((0.544, 0.499, 0.378), MEADOW),
        }
    }

    /// Its surface as city_ground.gdshader draws it (its mark's spare, whole): 0 rough grass, 1 a mown meadow, 2 bare
    /// or low (ploughland, stubble, the vines' earth), 3 standing corn; and how far apart its furrows or drill rows run
    /// (FURROW times): ploughland's coarse, the corn's fine.
    fn surface(self) -> (f32, f32) {
        match self {
            Crop::Pasture | Crop::Fallow | Crop::Olives => (0.0, 1.0),
            Crop::Meadow | Crop::WaterMeadow => (1.0, 1.0),
            Crop::Ploughed => (2.0, 1.4),
            Crop::Stubble => (2.0, 1.1),
            Crop::Vines => (2.0, 1.0),
            Crop::Wheat | Crop::Barley => (3.0, 0.8),
            Crop::Green => (3.0, 0.9),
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

/// A field laid out: its outline and its holes (a yard it lies round), what grows on it, its color, the way its
/// furrows run, how much of it shows and how deep in the farmed land it lies (from its middle: the whole field
/// fades as one, even inside, and the farmland's edge fades field by field).
#[derive(Clone, Debug)]
struct Plot {
    outline: Vec<P2>,
    holes: Vec<Vec<P2>>,
    /// Its outline's corners: where its borders meet.
    corners: Vec<P2>,
    crop: Crop,
    color: (f32, f32, f32),
    furrows: f32,
    /// How far apart its furrows run (FURROW times), and its look (`Crop::surface`'s kind, and a number of its own
    /// below 1: city_ground.gdshader's mark.y).
    spacing: f32,
    look: f32,
    shown: f32,
    deep: f32,
}

/// A margin along a border between two fields: the unploughed balk of grass and weeds, lying flat.
struct Margin {
    line: Vec<P2>,
    width: Vec<f32>,
    shows: f32,
    color: Rgb,
}

/// A border between a field and what lies beside it, traced once: its line (the field on its right), the field,
/// and what is beside it (a bound's code, or another field's number past FIELD_CODE).
struct Border {
    line: Vec<P2>,
    field: usize,
    other: u32,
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

/// A shape on the land fields keep off (a farmstead's ground); `pad` more off it than its outline.
struct Shape {
    outline: Vec<P2>,
    low: P2,
    high: P2,
    pad: f32,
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

/// A piece of a block being cut into fields: its cells, and whether it is a field already.
struct Piece {
    cells: Vec<u32>,
    done: bool,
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
    /// The rivers' pieces with how far from their line their water and banks reach.
    rivers: Vec<(P2, P2, f32)>,
    river_buckets: Buckets,
    /// The nearest way or river to each coarse cell, out to LIE_REACH: how far, and its way doubled (its angle
    /// twice over, so that a line's two ways are one).
    lines: Grid<(f32, P2)>,
    shapes: Vec<Shape>,
    shape_buckets: Buckets,
    owner: Grid<u32>,
    /// Each cell's bound (FREE ...), its block (0 none, else its number and one) and its field (likewise).
    bound: Vec<u8>,
    block: Vec<u32>,
    field_of: Vec<u32>,
    fields: Vec<Plot>,
    margins: Vec<Margin>,
    trees: Vec<Tree>,
    farms: Vec<Farm>,
    added: Vec<Way>,
    /// The borders between fields as traced (to measure how they bow).
    traced: std::cell::RefCell<Vec<Vec<P2>>>,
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

/// A way doubled (its angle twice over), and back.
fn doubled(d: P2) -> P2 {
    [d[0] * d[0] - d[1] * d[1], 2.0 * d[0] * d[1]]
}

fn halved(v: P2) -> P2 {
    let a = 0.5 * v[1].atan2(v[0]);
    [a.cos(), a.sin()]
}

fn seg_dist(p: P2, a: P2, b: P2) -> f32 {
    length(sub(p, seg_near(p, a, b)))
}

/// The point of the segment from `a` to `b` nearest `p`.
fn seg_near(p: P2, a: P2, b: P2) -> P2 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
    add(a, mul(ab, t))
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

/// A shape's oriented bounding box (the least of those along its hull's sides): its long side, its short, and the
/// way of its long side.
fn obb(shape: &[P2]) -> (f32, f32, P2) {
    let h = hull(shape);
    let mut best = (f32::MAX, 0.0, 0.0, [1.0, 0.0]);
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
            best = (w * l, w.max(l), w.min(l), if w >= l { e } else { n });
        }
    }
    (best.1, best.2, best.3)
}

/// A shape's proportion: its oriented bounding box's long side over its short.
#[cfg(test)]
fn aspect(shape: &[P2]) -> f32 {
    let (long, short, _) = obb(shape);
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

/// A line traced along the cells' sides, its steps smoothed away: each point the mean of those about it (twice
/// over, fewer near its ends, which stay).
fn eased(line: &[P2]) -> Vec<P2> {
    let n = line.len();
    let mut out = line.to_vec();
    for _ in 0..2 {
        let from = out.clone();
        for (i, p) in out.iter_mut().enumerate().take(n.saturating_sub(1)).skip(1) {
            let r = 2.min(i).min(n - 1 - i);
            let sum = from[i - r..=i + r].iter().fold([0.0, 0.0], |s, q| add(s, *q));
            *p = mul(sum, 1.0 / (2 * r + 1) as f32);
        }
    }
    out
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

/// The cells of a grid (`low`, `cell`, `n` by `m`) whose middles are inside the shape bounded by `rings` (its
/// outline and its holes).
fn cells_in(rings: &[&[P2]], low: P2, cell: f32, (n, m): (usize, usize), mut f: impl FnMut(usize)) {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in rings[0] {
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
        for shape in rings {
            for k in 0..shape.len() {
                let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
                if (a[1] > y) != (b[1] > y) {
                    xs.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                }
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

/// The country laid out: where its fields and farms go.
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
    // What the town built, read off its own grid row by row: a cell of the land's is built where any of the town's
    // finer cells under it is (its grid may be finer than the land's: an inland town's, for its finer houses).
    let built: Vec<bool> = match c.taken {
        Some(t) => {
            let span = |v: f32, from: f32| -> Option<(usize, usize)> {
                let a = ((v - 0.5 * CELL - from) / t.cell).round().max(0.0) as usize;
                let b = (((v + 0.5 * CELL - from) / t.cell).round() as usize).min(t.size);
                let mid = ((v - from) / t.cell).floor();
                (mid >= 0.0 && (mid as usize) < t.size).then_some((a.min(mid as usize), b.max(mid as usize + 1)))
            };
            let columns: Vec<Option<(usize, usize)>> = (0..land.n).map(|i| span(land.point(i)[0], t.low[0])).collect();
            let mut out = vec![true; land.data.len()];
            for j in 0..land.m {
                let Some((y0, y1)) = span(land.point(j * land.n)[1], t.low[1]) else { continue };
                for (i, column) in columns.iter().enumerate() {
                    if let Some((x0, x1)) = column {
                        out[j * land.n + i] =
                            (y0..y1).any(|y| t.cells[y * t.size + x0..y * t.size + x1].iter().any(|c| *c));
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
            // What the town built (its houses claimed with a margin about them; their yards and gardens, drawn over
            // the fields, hide a field's edge under them): fields come up close to it, never round it in a blob.
            let taken = built[k];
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
    // Only the land the town stands on is its to farm: what lies across the sea or a lagoon from it (a sand spit
    // across from Torcello) is not, however near.
    {
        let mut reached = vec![false; land.data.len()];
        let mut open_list: Vec<usize> = (0..land.data.len()).filter(|k| built[*k]).collect();
        open_list.extend(land.index(c.heart));
        for &k in &open_list {
            reached[k] = true;
        }
        while let Some(k) = open_list.pop() {
            let (i, j) = (k % n, k / n);
            for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let (x, y) = (i as i32 + di, j as i32 + dj);
                if x < 0 || y < 0 || x as usize >= n || y as usize >= m {
                    continue;
                }
                let q = y as usize * n + x as usize;
                if !reached[q] && land.data[q] != WATER {
                    reached[q] = true;
                    open_list.push(q);
                }
            }
        }
        for (cell, r) in land.data.iter_mut().zip(&reached) {
            if !r && *cell == OPEN {
                *cell = CLOSED;
            }
        }
    }
    // The rivers' water and banks, from their courses as drawn (finer than `Wet`'s grid), plus local streams.
    let courses = courses(ground, low, high);
    // Where a river or stream runs near (its water meadows), on the coarse grid.
    let mut by_water = Grid::new(low, high, COARSE, false);
    for run in courses.iter().chain(c.streams) {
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
    let mut rivers = Vec::new();
    let mut river_buckets = Buckets::new(low, high, BUCKET);
    for (run, pad) in courses.iter().map(|r| (r, bank)).chain(c.streams.iter().map(|s| (s, 0.008))) {
        for pair in run.windows(2) {
            let ((a, ha), (b, hb)) = (pair[0], pair[1]);
            let r = ha.max(hb) + pad;
            let (lo, hi) = ([a[0].min(b[0]) - r, a[1].min(b[1]) - r], [a[0].max(b[0]) + r, a[1].max(b[1]) + r]);
            river_buckets.insert(lo, hi, rivers.len() as u32);
            rivers.push((a, b, r));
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
                        land.data[k] = RIVER;
                    }
                }
            }
        }
    }
    let cells = n * m;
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
        rivers,
        river_buckets,
        lines: Grid::new(low, high, COARSE, (f32::MAX, [1.0, 0.0])),
        shapes: Vec::new(),
        shape_buckets: Buckets::new(low, high, SHAPE_BUCKET),
        owner: Grid::new(low, high, CELL, 0),
        bound: vec![BY_ELSE; cells],
        block: vec![0; cells],
        field_of: vec![0; cells],
        fields: Vec::new(),
        margins: Vec::new(),
        trees: Vec::new(),
        farms: Vec::new(),
        added: Vec::new(),
        traced: std::cell::RefCell::new(Vec::new()),
        met: std::cell::RefCell::new((0, Vec::new())),
    };
    for k in 0..plan.rivers.len() {
        let (a, b, _) = plan.rivers[k];
        plan.note_line(a, b);
    }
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
    // The farmsteads by the lanes, each with its track; then the farmed land about them and the villages; the field
    // paths in from the ways.
    plan.farmsteads();
    plan.reckon(&along);
    plan.paths();
    // The blocks between the ways, the water and all else; each cut into its fields; their outlines traced.
    plan.bounds();
    let blocks = plan.blocks();
    let leaves = plan.cut(blocks);
    let leaves = plan.number(leaves);
    let borders = plan.outlines(&leaves);
    // What grows on them, their trees and their borders' margins and rows of trees; what is left, grass and trees.
    plan.dress();
    plan.borders(borders);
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
            self.note_line(a, b);
        }
        if own {
            self.added.push(way.clone());
        }
        self.ways.push(way);
    }

    /// A piece of a way or a river, as it turns the lie of the land about it.
    fn note_line(&mut self, a: P2, b: P2) {
        if length(sub(b, a)) < 1e-6 {
            return;
        }
        let way = doubled(unit(sub(b, a)));
        let g = &mut self.lines;
        let i0 = ((a[0].min(b[0]) - LIE_REACH - g.low[0]) / g.cell).floor().max(0.0) as usize;
        let i1 = (((a[0].max(b[0]) + LIE_REACH - g.low[0]) / g.cell).ceil().max(0.0) as usize).min(g.n);
        let j0 = ((a[1].min(b[1]) - LIE_REACH - g.low[1]) / g.cell).floor().max(0.0) as usize;
        let j1 = (((a[1].max(b[1]) + LIE_REACH - g.low[1]) / g.cell).ceil().max(0.0) as usize).min(g.m);
        for j in j0..j1 {
            for i in i0..i1 {
                let k = j * g.n + i;
                let d = seg_dist(g.point(k), a, b);
                if d < g.data[k].0 {
                    g.data[k] = (d, way);
                }
            }
        }
    }

    /// The way the fields lie at `p` (their long sides along it or square to it): along the nearest way or river,
    /// else along the contour on a slope, the old grid in the plain, a slowly turning way in the level hills.
    fn lie(&self, p: P2) -> P2 {
        let seed = self.c.seed;
        let grade = self.grade.sample(p);
        let up = self.uphill.get(p).unwrap_or([0.0, 0.0]);
        let own = if grade > TERRACED * 0.7 && length(up) > 0.5 {
            turn(up)
        } else if self.plain {
            rotate(self.c.axis, 0.1 * (smooth2(p[0] * 0.45, p[1] * 0.45, seed ^ 0x7e) - 0.5))
        } else {
            rotate(self.c.axis, 1.4 * (smooth2(p[0] * 0.3, p[1] * 0.3, seed ^ 0xd1) - 0.5))
        };
        let (d, line) = self.lines.get(p).unwrap_or((f32::MAX, [1.0, 0.0]));
        let w = (1.0 - smoothstep(0.25, LIE_REACH, d)) * (1.0 - 0.6 * smoothstep(TERRACED * 0.7, 600.0, grade));
        let v = add(mul(doubled(own), 1.0 - w), mul(line, w));
        if length(v) < 1e-4 { own } else { halved(v) }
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

    /// A shape on the land, which fields keep off from now on.
    fn claim(&mut self, outline: Vec<P2>, pad: f32) {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &outline {
            (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
        }
        let id = self.shapes.len() as u32;
        self.shape_buckets.insert(sub(lo, [pad, pad]), add(hi, [pad, pad]), id);
        let (owner, low) = (&mut self.owner, self.low);
        let size = (owner.n, owner.m);
        cells_in(&[&outline], low, CELL, size, |k| {
            if owner.data[k] == 0 {
                owner.data[k] = id + 1;
            }
        });
        self.shapes.push(Shape { outline, low: lo, high: hi, pad });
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
            // (A village's fields keep off the steep slopes about it, where its woods and pasture are.)
            let gentle = 1.0 - smoothstep(220.0, 560.0, self.c.ground.grade(p));
            for at in self.c.villages {
                v = v.max(0.9 * (1.0 - length(sub(p, *at)) / 1.2) * gentle);
            }
            let rough = 0.32 * (smooth2(p[0] * 1.1, p[1] * 1.1, seed ^ 0x3b) - 0.5)
                + 0.16 * (smooth2(p[0] * 3.3, p[1] * 3.3, seed ^ 0x3c) - 0.5);
            // Thinning out toward the edge of the country laid (its reach), unevenly, never cut off along it.
            let edge = (p[0] - self.low[0]).min(self.high[0] - p[0]).min(p[1] - self.low[1]).min(self.high[1] - p[1]);
            self.farmed.data[k] = (v + rough).min(1.3 * (edge - 0.3) + 2.0 * rough);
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
                let (wide, depth, s) = (wide * self.c.fine, depth * self.c.fine, self.c.fine);
                // Square to the lane, turned a little.
                let turned = rng.range(-0.06, 0.06);
                let (way, back) = (rotate(along, turned), rotate(back, turned));
                let front = add(on, mul(back, half + VERGE + set));
                let at = sub(front, mul(way, wide / 2.0));
                let corner = sub(at, add(mul(way, 0.05 * s), mul(back, 0.03 * s)));
                let foot = framed(corner, way, back, (0.0, wide + 0.1 * s), (0.0, depth + 0.07 * s));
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
                self.claim(foot.to_vec(), 0.004);
                self.farms.push(Farm { at, way, back, great, yard, crops, seed });
                self.add_way(Way { line: track, half: HALF_WIDE[CARRAIA as usize], rank: CARRAIA }, true);
            }
        }
    }

    /// Whether a field path may run on over `p`: open, farmed land clear of the farmsteads.
    fn path_over(&self, p: P2) -> bool {
        self.land.get(p) == Some(OPEN) && self.owner.get(p) == Some(0) && self.farmed.sample(p) >= FARMED_FROM + 0.1
    }

    /// The field paths: from the roads and lanes, now and then, in among the fields as the land lies, until they
    /// meet another way (and join it) or the fields end. They are the fields' borders, as the ways are.
    fn paths(&mut self) {
        let mut rng = Rng(mix(self.c.seed ^ 0x9a7f_0c11));
        let seed = self.c.seed;
        let count = self.ways.len();
        for w in 0..count {
            let (rank, half) = (self.ways[w].rank, self.ways[w].half);
            if rank > VICINALE {
                continue;
            }
            let path = Line::new(self.ways[w].line.clone());
            let (near, far) = if self.plain { (1.3, 2.6) } else { (1.1, 2.2) };
            let mut a = rng.range(0.4, far);
            while a < path.length() - 0.4 {
                let (on, along) = path.at(a);
                a += rng.range(near, far);
                let hand = if rng.chance(0.5) { 1.0 } else { -1.0 };
                let out = mul(turn(along), hand);
                let start = add(on, mul(out, half + VERGE + 0.03));
                if !self.path_over(start) || self.farmed.sample(start) < 0.35 || self.clearance(start) < 0.015 {
                    continue;
                }
                let most = rng.range(0.8, 2.4);
                let (mut pts, mut d, mut q, mut gone) = (vec![on, start], out, start, 0.0);
                let mut joined = false;
                let wobble = rng.0;
                while gone < most {
                    // Along the lie of the land: of its four ways, the one nearest the way it runs.
                    let e = self.lie(q);
                    let best = [e, mul(e, -1.0), turn(e), mul(turn(e), -1.0)]
                        .into_iter()
                        .max_by(|x, y| dot(*x, d).total_cmp(&dot(*y, d)))
                        .unwrap();
                    d = unit(add(mul(d, 0.8), mul(best, 0.2)));
                    d = rotate(d, 0.12 * (smooth(gone * 2.5, wobble ^ seed) - 0.5));
                    let next = add(q, mul(d, STEP));
                    if gone > 0.1 && self.clearance(next) < 0.0 {
                        // It meets a way: on to its middle.
                        let mut best = (f32::MAX, next);
                        for id in self.seg_buckets.near(next) {
                            let (a, b, r) = self.segs[id as usize];
                            let at = seg_near(next, a, b);
                            if length(sub(next, at)) - r < best.0 {
                                best = (length(sub(next, at)) - r, at);
                            }
                        }
                        pts.push(best.1);
                        joined = true;
                        break;
                    }
                    if !self.path_over(next) {
                        break;
                    }
                    pts.push(next);
                    q = next;
                    gone += STEP;
                }
                if gone < 0.5 {
                    continue;
                }
                let line = if joined { rounded(&pts) } else { rounded(&pts[..pts.len().saturating_sub(1)]) };
                let line = resample(&line, 0.03);
                if line.len() < 3 {
                    continue;
                }
                self.add_way(Way { line, half: HALF_WIDE[SENTIERO as usize], rank: SENTIERO }, true);
            }
        }
    }

    /// What bounds each cell for the fields: free where the land is open, farmed enough and clear of every way's
    /// corridor and every farmstead.
    fn bounds(&mut self) {
        let (n, m) = (self.land.n, self.land.m);
        for k in 0..n * m {
            let p = self.land.point(k);
            self.bound[k] = match self.land.data[k] {
                OPEN if self.owner.data[k] != 0 => BY_YARD,
                OPEN if self.farmed.sample(p) < FARMED_FROM => BY_ELSE,
                OPEN => FREE,
                RIVER => BY_RIVER,
                WATER => BY_SHORE,
                _ => BY_ELSE,
            };
        }
        // (Each corridor taken three quarters of a cell wider: so no corner of a free cell lies within it, nor
        // touches free cells on both its sides.)
        for &(a, b, r) in &self.segs {
            let r = r + 0.75 * CELL;
            let i0 = ((a[0].min(b[0]) - r - self.low[0]) / CELL).floor().max(0.0) as usize;
            let i1 = (((a[0].max(b[0]) + r - self.low[0]) / CELL).ceil().max(0.0) as usize).min(n);
            let j0 = ((a[1].min(b[1]) - r - self.low[1]) / CELL).floor().max(0.0) as usize;
            let j1 = (((a[1].max(b[1]) + r - self.low[1]) / CELL).ceil().max(0.0) as usize).min(m);
            for j in j0..j1 {
                for i in i0..i1 {
                    let k = j * n + i;
                    if self.bound[k] != BY_WAY && seg_dist(self.land.point(k), a, b) < r {
                        self.bound[k] = BY_WAY;
                    }
                }
            }
        }
    }

    /// The blocks of free land (4-connected), each its cells; those too small for a field are left to grass.
    fn blocks(&mut self) -> Vec<Vec<u32>> {
        let (n, m) = (self.land.n, self.land.m);
        let mut blocks = Vec::new();
        let mut seen = vec![false; n * m];
        let mut stack = Vec::new();
        for start in 0..n * m {
            if self.bound[start] != FREE || seen[start] {
                continue;
            }
            seen[start] = true;
            stack.push(start);
            let mut cells = Vec::new();
            while let Some(k) = stack.pop() {
                cells.push(k as u32);
                let (i, j) = (k % n, k / n);
                let next = [
                    (i > 0).then(|| k - 1),
                    (i + 1 < n).then(|| k + 1),
                    (j > 0).then(|| k - n),
                    (j + 1 < m).then(|| k + n),
                ];
                for q in next.into_iter().flatten() {
                    if self.bound[q] == FREE && !seen[q] {
                        seen[q] = true;
                        stack.push(q);
                    }
                }
            }
            if cells.len() as f32 * CELL * CELL >= LEAST_FIELD {
                cells.sort_unstable();
                for &k in &cells {
                    self.block[k as usize] = blocks.len() as u32 + 1;
                }
                blocks.push(cells);
            }
        }
        blocks
    }

    /// How far the cuts between fields bend at `p`: one smooth noise over the whole country, so that cuts side by
    /// side bend alike.
    fn bend(&self, p: P2) -> P2 {
        let seed = self.c.seed;
        let k = 1.0 / BEND_LENGTH;
        let n = |x: f32, y: f32, s: u32| 2.0 * smooth2(x, y, seed ^ s) - 1.0;
        let broad = [n(p[0] * k, p[1] * k, 0x61), n(p[0] * k + 5.3, p[1] * k - 1.7, 0x62)];
        let fine = [n(p[0] * 4.0 * k, p[1] * 4.0 * k, 0x63), n(p[0] * 4.0 * k - 2.2, p[1] * 4.0 * k + 3.9, 0x64)];
        add(mul(broad, BEND), mul(fine, 0.2 * BEND))
    }

    /// Each block cut into its fields (see the module's notes): their cells.
    fn cut(&self, blocks: Vec<Vec<u32>>) -> Vec<Vec<u32>> {
        let (n, m) = (self.land.n, self.land.m);
        let seed = self.c.seed;
        // Each free cell's place as the cuts see it: moved by `bend` (read off a grid of two cells).
        let (mut bx, mut by) =
            (Grid::new(self.low, self.high, 2.0 * CELL, 0.0f32), Grid::new(self.low, self.high, 2.0 * CELL, 0.0f32));
        for k in 0..bx.data.len() {
            let d = self.bend(bx.point(k));
            (bx.data[k], by.data[k]) = (d[0], d[1]);
        }
        let mut bent = vec![[0.0f32; 2]; n * m];
        for b in &blocks {
            for &k in b {
                let p = self.land.point(k as usize);
                bent[k as usize] = add(p, [bx.sample(p), by.sample(p)]);
            }
        }
        let mut mark = vec![0u32; n * m];
        let mut stamp = 0u32;
        let mut leaves = Vec::new();
        let unit_area = CELL * CELL;
        let least_cells = (0.5 * LEAST_FIELD / unit_area) as usize;
        for (b, cells) in blocks.into_iter().enumerate() {
            let mut rng = Rng(mix(seed ^ (b as u32 + 1).wrapping_mul(0x2c1b_3c6d) ^ 0xb10c));
            let mut stack = vec![Piece { cells, done: false }];
            while let Some(piece) = stack.pop() {
                let count = piece.cells.len();
                let a = count as f32 * unit_area;
                if piece.done {
                    leaves.push(piece.cells);
                    continue;
                }
                let mid = mul(
                    piece.cells.iter().fold([0.0, 0.0], |s, k| add(s, self.land.point(*k as usize))),
                    1.0 / count as f32,
                );
                let grade = self.grade.sample(mid);
                let hilly = !self.plain || grade > TERRACED;
                let hectares = if self.plain && hilly {
                    HILL_HECTARES
                } else {
                    FIELD_HECTARES.iter().find(|(s, _)| *s == self.c.style).map_or(HILL_HECTARES, |(_, h)| *h)
                };
                let median = drawn_hectares(hectares) / LAID * (1.0 - 0.3 * smoothstep(TERRACED, 900.0, grade));
                let want = (median * (AREA_SPREAD * normal(&mut rng)).exp()).clamp(0.4 * median, 2.5 * median);
                let r = (ASPECT + ASPECT_SPREAD * normal(&mut rng)).clamp(1.25, 2.9);
                let short = (want / r).sqrt();
                // Its own shape: the hull of each row's ends, and its oriented box.
                let mut ends: Vec<P2> = Vec::new();
                for row in piece.cells.chunk_by(|x, y| *x as usize / n == *y as usize / n) {
                    ends.push(bent[row[0] as usize]);
                    ends.push(bent[row[row.len() - 1] as usize]);
                }
                let (own_long, own_short, own) = obb(&ends);
                let proportion = (own_long + CELL) / (own_short + CELL);
                // A field: small enough, not too long, and not square unless small (a square piece is halved into
                // two of about two to one).
                if proportion <= 2.9
                    && (a <= 1.35 * want && (proportion >= 1.4 || a < 0.8 * want) || a < 2.0 * LEAST_FIELD)
                {
                    leaves.push(piece.cells);
                    continue;
                }
                // A piece's cost as a field (if it is small enough to be one) or as land still to be cut (none,
                // unless too thin to cut fields from).
                let cost = |cells: usize, l: f32, w: f32| -> (f32, bool) {
                    let a = cells as f32 * unit_area;
                    if a <= 1.35 * want {
                        let p = l.max(w) / l.min(w).max(1e-6);
                        // (A field fills most of its box: a wedge or a gore, now and then, not often.)
                        let fill = a / (l * w);
                        let mut c = (p / r).ln().powi(2) + 0.25 * (a / want).ln().powi(2) + 3.0 * (0.8 - fill).max(0.0);
                        if p > 3.0 {
                            c += 2.0;
                        }
                        if a < LEAST_FIELD {
                            c += 3.0;
                        }
                        (c, true)
                    } else {
                        let thin = l.min(w);
                        (if thin < 0.7 * short { 1.5 + (0.7 * short / thin).ln() } else { 0.0 }, false)
                    }
                };
                // Every cut across each way, at a cell's step: the pieces either side reckoned from running counts
                // and extents.
                // Cut as the land lies there (its grain, along the nearest way or river) or square to the piece's own
                // long side (as a piece near a field's size is cut).
                let range = |x: &[f32]| x.iter().fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
                // (Each frame turned a little off its way, so sides side by side are never quite parallel.)
                // (A great piece is cut by the grain, and by its own frame only where the grain lies slantwise across
                // it, which would leave wedges.)
                let ways =
                    [rotate(self.lie(mid), CUT_TURN * normal(&mut rng)), rotate(own, CUT_TURN * normal(&mut rng))];
                let slantwise = dot(ways[0], ways[1]).abs().min(cross(ways[0], ways[1]).abs()) > 0.26;
                let frames: Vec<(Vec<f32>, Vec<f32>)> = ways[..if a > 4.0 * want && !slantwise { 1 } else { 2 }]
                    .iter()
                    .map(|e| {
                        let u = turn(*e);
                        let s = piece.cells.iter().map(|k| dot(bent[*k as usize], *e)).collect();
                        let v = piece.cells.iter().map(|k| dot(bent[*k as usize], u)).collect();
                        (s, v)
                    })
                    .collect();
                let mut best: Option<(f32, usize, usize, usize, bool, bool)> = None;
                for (frame, (s, v)) in frames.iter().enumerate() {
                    let ((s0, s1), (v0, v1)) = (range(s), range(v));
                    let (ls, lv) = (s1 - s0 + CELL, v1 - v0 + CELL);
                    let grain = if frame == 1 && a > 3.0 * want { 0.1 } else { 0.0 };
                    for dim in 0..2 {
                        let (t, o, t0, t1) = if dim == 0 { (s, v, s0, s1) } else { (v, s, v0, v1) };
                        let bins = ((t1 - t0) / CELL) as usize + 1;
                        if bins < 2 {
                            continue;
                        }
                        let mut cnt = vec![0usize; bins];
                        let mut lo = vec![f32::MAX; bins];
                        let mut hi = vec![f32::MIN; bins];
                        for (x, y) in t.iter().zip(o) {
                            let bin = (((x - t0) / CELL) as usize).min(bins - 1);
                            cnt[bin] += 1;
                            lo[bin] = lo[bin].min(*y);
                            hi[bin] = hi[bin].max(*y);
                        }
                        // Running from the low end: count, extent across, the last bin with cells.
                        let mut before = vec![(0usize, f32::MAX, f32::MIN, 0usize); bins + 1];
                        for i in 0..bins {
                            let (c, l, h, last) = before[i];
                            before[i + 1] =
                                if cnt[i] > 0 { (c + cnt[i], l.min(lo[i]), h.max(hi[i]), i) } else { (c, l, h, last) };
                        }
                        let mut after = vec![(0usize, f32::MAX, f32::MIN, bins); bins + 1];
                        for i in (0..bins).rev() {
                            let (c, l, h, first) = after[i + 1];
                            after[i] =
                                if cnt[i] > 0 { (c + cnt[i], l.min(lo[i]), h.max(hi[i]), i) } else { (c, l, h, first) };
                        }
                        // Across the piece's long side, or along it (which makes for long strips: less often).
                        let across = (dim == 0) == (ls >= lv);
                        // A cut meeting the piece's side slantwise leaves a wedge either side of it (its side's way
                        // from a little before the cut to a little after, against the cut's).
                        let slant = |b: usize| -> f32 {
                            let (p, q) = (b.saturating_sub(2), (b + 1).min(bins - 1));
                            if q <= p || cnt[p] == 0 || cnt[q] == 0 {
                                return 0.0;
                            }
                            let dt = (q - p) as f32 * CELL;
                            [lo[q] - lo[p], hi[q] - hi[p]]
                                .iter()
                                .map(|d| if dt.atan2(d.abs()) < SHARPEST { WEDGE } else { 0.0 })
                                .sum()
                        };
                        for cut_at in 1..bins {
                            let (c1, l1, h1, last) = before[cut_at];
                            let (c2, l2, h2, first) = after[cut_at];
                            if c1 < least_cells || c2 < least_cells {
                                continue;
                            }
                            let (k1, f1) = cost(c1, (last + 1) as f32 * CELL, h1 - l1 + CELL);
                            let (k2, f2) = cost(c2, (bins - first) as f32 * CELL, h2 - l2 + CELL);
                            let lean = if !across && proportion > 1.5 { 0.15 } else { 0.0 };
                            let total = k1
                                + k2
                                + slant(cut_at)
                                + lean
                                + grain
                                + 0.05 * (c1 as f32 / c2 as f32).ln().abs()
                                + rng.range(0.0, 0.08);
                            if best.is_none_or(|b| total < b.0) {
                                best = Some((total, frame, dim, cut_at, f1, f2));
                            }
                        }
                    }
                }
                // Too thin to cut a field from: left to grass.
                let Some((_, frame, dim, cut_at, f1, f2)) = best else {
                    if proportion <= 3.1 {
                        leaves.push(piece.cells);
                    }
                    continue;
                };
                let t = if dim == 0 { &frames[frame].0 } else { &frames[frame].1 };
                let t0 = range(t).0;
                let (mut one, mut two) = (Vec::new(), Vec::new());
                for (k, x) in piece.cells.iter().zip(t) {
                    if ((x - t0) / CELL) as usize >= cut_at { two.push(*k) } else { one.push(*k) }
                }
                // Each side in its connected parts: a part is a field already only if its side was found one whole.
                for (side, done) in [(one, f1), (two, f2)] {
                    stamp += 2;
                    for k in &side {
                        mark[*k as usize] = stamp;
                    }
                    let mut parts: Vec<Vec<u32>> = Vec::new();
                    let mut queue = Vec::new();
                    for &start in &side {
                        if mark[start as usize] != stamp {
                            continue;
                        }
                        mark[start as usize] = stamp + 1;
                        queue.push(start as usize);
                        let mut part = Vec::new();
                        while let Some(k) = queue.pop() {
                            part.push(k as u32);
                            let (i, j) = (k % n, k / n);
                            let next = [
                                (i > 0).then(|| k - 1),
                                (i + 1 < n).then(|| k + 1),
                                (j > 0).then(|| k - n),
                                (j + 1 < m).then(|| k + n),
                            ];
                            for q in next.into_iter().flatten() {
                                if mark[q] == stamp {
                                    mark[q] = stamp + 1;
                                    queue.push(q);
                                }
                            }
                        }
                        part.sort_unstable();
                        parts.push(part);
                    }
                    let whole = parts.len() == 1;
                    for part in parts {
                        stack.push(Piece { cells: part, done: done && whole });
                    }
                }
            }
        }
        leaves
    }

    /// The fields numbered on the grid; a piece too small for a field joined to the neighbor it shares the most
    /// border with (or, with none, left to grass). The fields, each its cells.
    fn number(&mut self, mut leaves: Vec<Vec<u32>>) -> Vec<Vec<u32>> {
        let (n, m) = (self.land.n, self.land.m);
        for (f, cells) in leaves.iter().enumerate() {
            for &k in cells {
                self.field_of[k as usize] = f as u32 + 1;
            }
        }
        let least = (LEAST_FIELD / (CELL * CELL)) as usize;
        for f in 0..leaves.len() {
            if leaves[f].is_empty() || leaves[f].len() >= least {
                continue;
            }
            let mut shared: Vec<(u32, usize)> = Vec::new();
            for &k in &leaves[f] {
                let k = k as usize;
                let (i, j) = (k % n, k / n);
                let next = [
                    (i > 0).then(|| k - 1),
                    (i + 1 < n).then(|| k + 1),
                    (j > 0).then(|| k - n),
                    (j + 1 < m).then(|| k + n),
                ];
                for q in next.into_iter().flatten() {
                    let g = self.field_of[q];
                    if g != 0 && g != f as u32 + 1 {
                        match shared.iter_mut().find(|(x, _)| *x == g) {
                            Some(s) => s.1 += 1,
                            None => shared.push((g, 1)),
                        }
                    }
                }
            }
            let cells = std::mem::take(&mut leaves[f]);
            let into = shared.iter().max_by_key(|(g, c)| (*c, u32::MAX - g)).map(|(g, _)| *g);
            for &k in &cells {
                self.field_of[k as usize] = into.unwrap_or(0);
            }
            if let Some(g) = into {
                leaves[g as usize - 1].extend(cells);
            }
        }
        // Numbered again, without the gaps.
        let kept: Vec<Vec<u32>> = leaves.into_iter().filter(|c| !c.is_empty()).collect();
        for (f, cells) in kept.iter().enumerate() {
            for &k in cells {
                self.field_of[k as usize] = f as u32 + 1;
            }
        }
        kept
    }

    /// A cell's code (see FIELD_CODE), off the grid as anything else.
    fn code(&self, i: i64, j: i64) -> u32 {
        let (n, m) = (self.land.n as i64, self.land.m as i64);
        if i < 0 || j < 0 || i >= n || j >= m {
            return BY_ELSE as u32;
        }
        let k = (j * n + i) as usize;
        match self.field_of[k] {
            0 => self.bound[k] as u32,
            f => f + FIELD_CODE,
        }
    }

    /// Where a corner of the grid (`v`, numbered row by row over the n + 1 by m + 1 corners) is laid: on the edge
    /// of the way, the water or the yard beside it, if one is.
    fn spot(&self, v: u32) -> P2 {
        let w = self.land.n + 1;
        let (i, j) = ((v as usize % w) as i64, (v as usize / w) as i64);
        let mut p = [self.low[0] + i as f32 * CELL, self.low[1] + j as f32 * CELL];
        let about = [self.code(i - 1, j - 1), self.code(i, j - 1), self.code(i - 1, j), self.code(i, j)];
        let has = |b: u8| about.contains(&(b as u32));
        if has(BY_YARD) {
            p = self.onto_yard(p);
        }
        if has(BY_SHORE) {
            p = self.onto_shore(p);
        }
        if has(BY_RIVER) {
            p = self.onto_lines(p, &self.rivers, &self.river_buckets);
        }
        if has(BY_WAY) {
            p = self.onto_lines(p, &self.segs, &self.seg_buckets);
        }
        p
    }

    /// `p` laid on the edge of the nearest of `lines`' corridors, SNAP_OUT beyond it (and off any other it then
    /// comes into).
    fn onto_lines(&self, mut p: P2, lines: &[(P2, P2, f32)], buckets: &Buckets) -> P2 {
        for _ in 0..4 {
            let mut best = (f32::MAX, p, 0.0);
            for id in buckets.near(p) {
                let (a, b, r) = lines[id as usize];
                let at = seg_near(p, a, b);
                let d = length(sub(p, at)) - r;
                if d < best.0 {
                    best = (d, at, r);
                }
            }
            let (d, at, r) = best;
            let away = sub(p, at);
            if d > 2.0 * CELL || (d - SNAP_OUT).abs() < 1e-4 || length(away) < 1e-6 {
                break;
            }
            p = add(at, mul(unit(away), r + SNAP_OUT));
        }
        p
    }

    /// `p` laid on the shore of a lake or the sea, as the land marks it (WATER where `Ground::shore` is under 0.03).
    fn onto_shore(&self, mut p: P2) -> P2 {
        let g = self.c.ground;
        let e = 0.01;
        for _ in 0..3 {
            let s = g.shore(p) - 0.03 - 0.004;
            let grad = [
                (g.shore(add(p, [e, 0.0])) - g.shore(sub(p, [e, 0.0]))) / (2.0 * e),
                (g.shore(add(p, [0.0, e])) - g.shore(sub(p, [0.0, e]))) / (2.0 * e),
            ];
            let l2 = dot(grad, grad);
            if l2 < 1e-8 {
                break;
            }
            let step = mul(grad, -s / l2);
            if length(step) > 2.0 * CELL {
                break;
            }
            p = add(p, step);
        }
        p
    }

    /// `p` laid on the edge of the nearest farmstead's yard, its pad beyond it.
    fn onto_yard(&self, p: P2) -> P2 {
        let mut best = (f32::MAX, p, 1.0);
        for id in self.shapes_near(sub(p, [0.1, 0.1]), add(p, [0.1, 0.1])) {
            let s = &self.shapes[id as usize];
            for k in 0..s.outline.len() {
                let at = seg_near(p, s.outline[k], s.outline[(k + 1) % s.outline.len()]);
                if length(sub(p, at)) < best.0 {
                    best = (length(sub(p, at)), at, if within(&s.outline, p) { -1.0 } else { 1.0 });
                }
            }
        }
        let (d, at, side) = best;
        if d > 2.0 * CELL || d < 1e-6 {
            return p;
        }
        add(at, mul(unit(sub(p, at)), side * (SNAP_OUT + 0.002)))
    }

    /// A border between two fields (`line`, eased off the cells' grid) as it was walked and ploughed, never ruled: its
    /// own bow, now and then a kink, a fine wobble along it, its ends moved with their nodes (`moved`) and the line
    /// between with them, evenly. A point that would come onto a way or the water stays where it was.
    fn natural(&self, line: &[P2], key: u32, (from, to): (P2, P2)) -> Vec<P2> {
        let pts = resample(line, 0.0125);
        let n = pts.len();
        let mut along = vec![0.0f32; n];
        for i in 1..n {
            along[i] = along[i - 1] + length(sub(pts[i], pts[i - 1]));
        }
        let total = along[n - 1].max(1e-6);
        let chord = length(sub(pts[n - 1], pts[0]));
        let mut rng = Rng(mix(self.c.seed ^ key.wrapping_mul(0x2545_f491) ^ 0xb0e5));
        let bow = (BOW * normal(&mut rng)).clamp(-BOW_MOST, BOW_MOST) * chord;
        let kink = rng.chance(KINKED).then(|| {
            let slope = rng.range(3.0f32, 8.0).to_radians().tan() * if rng.chance(0.5) { 1.0 } else { -1.0 };
            (rng.range(0.25, 0.75) * total, slope)
        });
        let (high, long, wobble) = (rng.range(WOBBLE.0, WOBBLE.1), rng.range(WOBBLE_LENGTH.0, WOBBLE_LENGTH.1), rng.0);
        let clear = |p: P2| {
            self.clearance(p) > 0.0
                && self.land.get(p) != Some(WATER)
                && self.river_buckets.near(p).all(|id| {
                    let (a, b, r) = self.rivers[id as usize];
                    seg_dist(p, a, b) > r
                })
        };
        (0..n)
            .map(|i| {
                let (s, t) = (along[i], along[i] / total);
                let mut off = bow * 4.0 * t * (1.0 - t);
                if let Some((at, slope)) = kink {
                    off += slope * ((s - at).max(0.0) - (total - at) * t);
                }
                off += high * (2.0 * smooth(s / long, wobble) - 1.0) * smoothstep(0.0, 0.06, s.min(total - s));
                let side = turn(unit(sub(pts[(i + 2).min(n - 1)], pts[i.saturating_sub(2)])));
                let carried = add(pts[i], lerp(from, to, t));
                let moved = add(carried, mul(side, off));
                if i == 0 || i == n - 1 || clear(moved) { moved } else { carried }
            })
            .collect()
    }

    /// Each field's outline traced from its cells, border by border; each border traced once and shared by both its
    /// sides. The borders, for their grassy margins.
    fn outlines(&mut self, leaves: &[Vec<u32>]) -> Vec<Border> {
        let n = self.land.n;
        let w = n + 1;
        let corner = |i: usize, j: usize| (j * w + i) as u32;
        let at = |v: u32| ((v as usize % w) as i64, (v as usize / w) as i64);
        // A corner where three things meet (or two, crosswise) is a node: borders run between nodes.
        let node = |v: u32| {
            let (i, j) = at(v);
            let c = [self.code(i - 1, j - 1), self.code(i, j - 1), self.code(i - 1, j), self.code(i, j)];
            let mut distinct = 1;
            for x in 1..4 {
                if !c[..x].contains(&c[x]) {
                    distinct += 1;
                }
            }
            distinct >= 3 || (distinct == 2 && c[0] == c[3] && c[1] == c[2])
        };
        // A node where only fields meet is moved off the grid a little, each the same way for every border that
        // ends at it (the borders between it and the next node move with it, evenly).
        let seed = self.c.seed;
        let nudge = |v: u32| -> P2 {
            let (i, j) = at(v);
            let c = [self.code(i - 1, j - 1), self.code(i, j - 1), self.code(i - 1, j), self.code(i, j)];
            if c.iter().any(|x| *x <= FIELD_CODE) || !node(v) {
                return [0.0, 0.0];
            }
            let h = mix(seed ^ v.wrapping_mul(0x9e37_79b1) ^ 0x70de);
            let angle = (h & 0xffff) as f32 / 65536.0 * TAU;
            let far = NUDGE * (0.35 + 0.65 * (h >> 16) as f32 / 65536.0);
            [far * angle.cos(), far * angle.sin()]
        };
        let mut spots: HashMap<u32, P2> = HashMap::new();
        let mut done: HashMap<u32, (u32, u32, Vec<P2>)> = HashMap::new();
        let mut borders = Vec::new();
        let mut fields = Vec::with_capacity(leaves.len());
        for (f, cells) in leaves.iter().enumerate() {
            let own = f as u32 + 1 + FIELD_CODE;
            // Its edges, its cells to their right: from, to, which edge of the grid, what lies beyond.
            let mut edges: Vec<(u32, u32, u32, u32)> = Vec::new();
            for &k in cells {
                let (i, j) = (k as usize % n, k as usize / n);
                let (ii, jj) = (i as i64, j as i64);
                let o = self.code(ii, jj - 1);
                if o != own {
                    edges.push((corner(i, j), corner(i + 1, j), 2 * corner(i, j), o));
                }
                let o = self.code(ii + 1, jj);
                if o != own {
                    edges.push((corner(i + 1, j), corner(i + 1, j + 1), 2 * corner(i + 1, j) + 1, o));
                }
                let o = self.code(ii, jj + 1);
                if o != own {
                    edges.push((corner(i + 1, j + 1), corner(i, j + 1), 2 * corner(i, j + 1), o));
                }
                let o = self.code(ii - 1, jj);
                if o != own {
                    edges.push((corner(i, j + 1), corner(i, j), 2 * corner(i, j) + 1, o));
                }
            }
            edges.sort_unstable();
            let dir = |e: &(u32, u32, u32, u32)| {
                let ((a0, a1), (b0, b1)) = (at(e.0), at(e.1));
                [(b0 - a0) as f32, (b1 - a1) as f32]
            };
            let mut used = vec![false; edges.len()];
            let mut rings: Vec<(Vec<P2>, Vec<P2>)> = Vec::new();
            for first in 0..edges.len() {
                if used[first] {
                    continue;
                }
                // Round the loop, at a corner where it touches itself turning tightest round its own cells.
                let mut lp = vec![first];
                used[first] = true;
                loop {
                    let last = edges[*lp.last().unwrap()];
                    let from = edges.partition_point(|e| e.0 < last.1);
                    let into = dir(&last);
                    let next = (from..edges.len())
                        .take_while(|x| edges[*x].0 == last.1)
                        .filter(|x| !used[*x])
                        .max_by(|x, y| cross(into, dir(&edges[*x])).total_cmp(&cross(into, dir(&edges[*y]))));
                    let Some(x) = next else { break };
                    used[x] = true;
                    lp.push(x);
                }
                // Its nodes; a loop with none begins at its least corner.
                let count = lp.len();
                let nodes: Vec<bool> = lp.iter().map(|x| node(edges[*x].0)).collect();
                let begin = if nodes.iter().any(|b| *b) {
                    (0..count).find(|x| nodes[*x]).unwrap()
                } else {
                    (0..count).min_by_key(|x| edges[lp[*x]].0).unwrap()
                };
                let mut ring: Vec<P2> = Vec::new();
                let mut ends: Vec<P2> = Vec::new();
                let mut x = 0;
                while x < count {
                    // A border from this node to the next.
                    let mut corners = vec![edges[lp[(begin + x) % count]].0];
                    let mut key = u32::MAX;
                    let other = edges[lp[(begin + x) % count]].3;
                    loop {
                        let e = edges[lp[(begin + x) % count]];
                        corners.push(e.1);
                        key = key.min(e.2);
                        x += 1;
                        if x >= count || nodes[(begin + x) % count] {
                            break;
                        }
                    }
                    let line = match done.get(&key) {
                        Some((a, b, line)) => {
                            if *a == corners[0] && *b == corners[1] {
                                line.clone()
                            } else {
                                line.iter().rev().copied().collect()
                            }
                        }
                        None => {
                            let pts: Vec<P2> =
                                corners.iter().map(|v| *spots.entry(*v).or_insert_with(|| self.spot(*v))).collect();
                            let exact = [BY_WAY, BY_RIVER, BY_SHORE, BY_YARD].map(|b| b as u32).contains(&other);
                            let line = if exact {
                                simplify(&pts, 0.0015)
                            } else if other > FIELD_CODE {
                                let moved = (nudge(corners[0]), nudge(corners[corners.len() - 1]));
                                let line = simplify(&self.natural(&eased(&pts), key, moved), BORDER_TOLERANCE);
                                self.traced.borrow_mut().push(line.clone());
                                line
                            } else {
                                simplify(&eased(&pts), 0.003)
                            };
                            done.insert(key, (corners[0], corners[1], line.clone()));
                            borders.push(Border { line: line.clone(), field: f, other });
                            line
                        }
                    };
                    ends.push(line[0]);
                    ring.extend(&line[..line.len() - 1]);
                }
                ring.dedup_by(|a, b| length(sub(*a, *b)) < 1e-6);
                if ring.len() >= 3 {
                    // (Its corners: where its borders meet, if it has nodes at all.)
                    if !nodes.iter().any(|b| *b) {
                        ends.clear();
                    }
                    rings.push((ring, ends));
                }
            }
            // The outline (the greatest ring) and its holes.
            let outer = (0..rings.len()).max_by(|a, b| area(&rings[*a].0).total_cmp(&area(&rings[*b].0)));
            let Some(outer) = outer else {
                fields.push(None);
                continue;
            };
            let (outline, corners) = rings.swap_remove(outer);
            let holes: Vec<Vec<P2>> = rings.into_iter().map(|r| r.0).filter(|r| area(r) < 0.0).collect();
            fields.push(Some((outline, holes, corners)));
        }
        for (outline, holes, corners) in fields.into_iter().flatten() {
            self.fields.push(Plot {
                outline,
                holes,
                corners,
                crop: Crop::Fallow,
                color: (0.0, 0.0, 0.0),
                furrows: 0.0,
                spacing: 1.0,
                look: 0.0,
                shown: 0.0,
                deep: 0.0,
            });
        }
        borders
    }

    /// What grows on each field: its farm's crops as the place has them; at the margins and on the steep ground
    /// more grazed.
    fn dress(&mut self) {
        for f in 0..self.fields.len() {
            let mut rng = Rng(mix(self.c.seed ^ (f as u32 + 1).wrapping_mul(0x4f1b_bcdd) ^ 0xf1e1d));
            let outline = self.fields[f].outline.clone();
            let mid = centroid(&outline);
            let shown = self.shows(mid);
            let grade = self.grade.sample(mid);
            let margin = 1.0 - smoothstep(0.2, 0.65, self.farmed.sample(mid));
            let steep = smoothstep(650.0, STEEPEST, grade);
            let farm = (0..self.farms.len())
                .filter(|x| length(sub(self.farms[*x].yard, mid)) < 1.6)
                .min_by(|a, b| length(sub(self.farms[*a].yard, mid)).total_cmp(&length(sub(self.farms[*b].yard, mid))));
            let grazed = (0.12 + 0.55 * margin + 0.4 * steep).min(0.9);
            let copse = rng.chance(0.01 + 0.25 * steep + 0.15 * margin * margin);
            let crop = if copse { Crop::Pasture } else { self.crop(mid, farm, grazed, &mut rng) };
            // Vines as most grew in 1490: piantata / alberata strips with the corn sown between them
            // (Sereni, Storia del paesaggio agrario italiano, 1961); a vineyard of its own now and
            // then on the hills.
            let piantata = crop == Crop::Vines && (self.plain || !rng.chance(0.18));
            let crop = if piantata { rng.pick(&[Crop::Wheat, Crop::Green, Crop::Green, Crop::Stubble]) } else { crop };
            let (look, _) = crop.look();
            let (least, most) = crop.spread();
            let tone = rng.range(least, most);
            let hue = rng.range(-0.03, 0.03);
            let color = (look.0 * tone * (1.0 + hue), look.1 * tone, look.2 * tone * (1.0 - hue));
            // Its furrows run its length.
            let (_, _, long) = obb(&outline);
            let furrows = long[1].atan2(long[0]) + PI / 2.0;
            let plot = &mut self.fields[f];
            // (Each field a little more or less, so the farmland's edge is ragged field by field, never a line.)
            let deep = smoothstep(0.1, 0.8, self.farmed.sample(mid) + rng.range(-0.18, 0.18));
            (plot.crop, plot.color, plot.furrows, plot.shown, plot.deep) = (crop, color, furrows, shown, deep);
            // Its furrows a little finer or coarser than another's; its own number (its patches, its headland).
            let (surface, spacing) = crop.surface();
            plot.spacing = spacing * rng.range(0.8, 1.25);
            plot.look = surface + rng.range(0.0, 0.98);
            // Its trees, on a stream of their own (so the fields are as they were); none on the fields fading out
            // at the edge of the farmed land.
            if shown < 0.4 {
                continue;
            }
            let mut trees = Rng(mix(self.c.seed ^ (f as u32 + 1).wrapping_mul(0x2c1b_3c6d) ^ 0x7ee5));
            let size = area(&outline).abs();
            let sown = crop.look().1 == SOWN;
            let south = matches!(self.c.style, ROMAN | SOUTHERN);
            if piantata {
                // Vines hung on rows of pollard maples and elms, the corn sown between.
                // (Rows some 25 to 35 metres apart, their pollards every 5 or 6: Sereni; at the one scale.)
                let gap = trees.range(0.1, 0.14);
                self.rows(&outline, mid, long, (gap, 0.023, (0.6, 0.8), 0.12), 99, &[TREE_POLLARD], &mut trees);
            } else if copse {
                // A few great clumps of old standards over the grazing.
                let kinds: &[u32] = if self.plain {
                    &[TREE_OAK, TREE_OAK, TREE_POLLARD, TREE_SHRUB]
                } else if south {
                    &[TREE_OAK, TREE_HOLM_OAK, TREE_HOLM_OAK, TREE_SHRUB]
                } else {
                    &[TREE_OAK, TREE_OAK, TREE_BEECH, TREE_SHRUB]
                };
                for _ in 0..(size / 0.12).ceil() as usize {
                    if let Some(p) = inside(&outline, &mut trees) {
                        let count = trees.pick(&[6, 8, 10, 12]);
                        self.clump(p, trees.range(0.045, 0.075), count, kinds, 1.2, &mut trees);
                    }
                }
            } else if crop == Crop::Olives || (self.olives && grade > 80.0 && sown && trees.chance(0.45)) {
                // Olives along the contour, over a whole grove or a row or two through the corn (the coltura
                // promiscua: specialised groves are mostly of the 19th century, Sereni).
                let up = self.uphill.get(mid).unwrap_or([0.0, 0.0]);
                let along = if length(up) > 0.5 { turn(up) } else { long };
                // (A grove's olives some 8 to 10 metres apart each way; through the corn, a row or two 20 to 30
                // metres apart: at the one scale.)
                let (gap, rows, missing) = if crop == Crop::Olives {
                    (trees.range(0.032, 0.04), 99, 0.3)
                } else {
                    (trees.range(0.08, 0.11), trees.pick(&[1, 1, 2, 2, 3]), 0.25)
                };
                self.rows(&outline, mid, along, (gap, 0.032, (0.55, 0.85), missing), rows, &[TREE_OLIVE], &mut trees);
            } else if farm.is_some_and(|x| length(sub(self.farms[x].yard, mid)) < 0.7) && trees.chance(0.06) {
                // An orchard by the farm.
                self.rows(&outline, mid, long, (0.04, 0.038, (0.5, 0.8), 0.2), 99, &[TREE_WALNUT], &mut trees);
            } else if trees.chance(if sown { 0.22 } else { 0.4 }) {
                // A lone tree or a few, an oak or a walnut left standing: anywhere in a meadow or the grazing, in the
                // plough only by its edge, never out in its furrows.
                for _ in 0..trees.pick(&[1, 1, 2, 3]) {
                    if let Some(p) = inside(&outline, &mut trees)
                        && (!sown || ring_distance(&outline, p) < 0.045)
                    {
                        let kind = trees.pick(&[TREE_WALNUT, TREE_OAK, TREE_WALNUT]);
                        self.tree(p, trees.range(0.75, 1.05), kind, &mut trees);
                    }
                }
            }
        }
    }

    /// Rows of trees across a field along `along`, `gap` apart (at most `rows` of them about its middle), a tree
    /// about every `step` along them, of `sizes` and of `kinds`: loose, every row a little off its spacing, each
    /// wandering along the land, each tree some 30% off its place and now and then a run of them gone.
    #[allow(clippy::too_many_arguments)]
    fn rows(
        &mut self,
        outline: &[P2],
        mid: P2,
        along: P2,
        (gap, step, sizes, missing): (f32, f32, (f32, f32), f32),
        rows: usize,
        kinds: &[u32],
        rng: &mut Rng,
    ) {
        let across = turn(along);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for p in outline {
            let x = dot(sub(*p, mid), across);
            (lo, hi) = (lo.min(x), hi.max(x));
        }
        let count = (((hi - lo) / gap) as usize).min(rows.max(1)).max(1);
        let first = -0.5 * (count - 1) as f32 * gap;
        let mut gap_left: usize = 0;
        for r in 0..count {
            // Each row its own distance from the last, a third either way, and its own slow wander along the field.
            let x = first + r as f32 * gap * rng.range(0.7, 1.3);
            if x < lo + 0.02 || x > hi - 0.02 {
                continue;
            }
            let o = add(mid, mul(across, x));
            let bend = rng.range(-0.55, 0.55) * gap;
            let (wave, phase) = (rng.range(3.0, 9.0), rng.range(0.0, TAU));
            for (t0, t1) in chords(outline, o, along) {
                let mut t = t0 + rng.range(0.02, 0.05);
                while t < t1 - 0.02 {
                    if gap_left > 0 {
                        gap_left -= 1;
                        t += step * rng.range(0.65, 1.35);
                        continue;
                    }
                    if rng.chance(missing) {
                        // A gap in the row: a tree or two gone, where one died or was never set.
                        gap_left = rng.pick(&[0, 0, 1, 1, 2, 3]);
                        t += step * rng.range(0.65, 1.35);
                        continue;
                    }
                    let drift = bend * (t * wave + phase).sin();
                    let p = add(add(o, mul(along, t)), mul(across, drift + rng.range(-0.3, 0.3) * gap));
                    let size = rng.range(sizes.0, sizes.1);
                    let kind = rng.pick(kinds);
                    self.tree(p, size, kind, rng);
                    t += step * rng.range(0.65, 1.35);
                }
            }
        }
    }

    /// A tree at `p`, if its foot stands clear of the ways (its crown may lean over a lane's verge), the water and
    /// the farmsteads.
    fn tree(&mut self, p: P2, size: f32, kind: u32, rng: &mut Rng) {
        // At the one scale (`TREE_FINE`, then its species' own size: `crown_metres`).
        let size = size * TREE_FINE;
        let crown = 0.06 * size * crown_metres(kind) / 12.0 * if kind == TREE_CYPRESS { 0.45 } else { 1.0 };
        let dry = |q: P2| matches!(self.land.get(q), Some(OPEN) | Some(STEEP)) && self.owner.get(q) == Some(0);
        let under = [[0.0, 0.0], [crown, 0.0], [-crown, 0.0], [0.0, crown], [0.0, -crown]];
        if self.clearance(p) > 0.5 * crown + 0.008 && under.iter().all(|o| dry(add(p, *o))) {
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

    /// A loose row of trees along `line`, `off` to its right, of `kinds`: a tree about every 0.045 (some 10 to 12
    /// metres in life, at the one scale), a fifth of them gone, each a little off the line and its own size.
    fn row(&mut self, line: &[P2], off: f32, kinds: &[u32], rng: &mut Rng) {
        let path = Line::new(line.to_vec());
        let mut t = rng.range(0.01, 0.05);
        while t < path.length() - 0.01 {
            let (p, along) = path.at(t);
            let p = add(p, mul(turn(along), off + rng.range(-0.008, 0.008)));
            if !rng.chance(0.2) {
                let size = rng.range(0.55, 0.85);
                let kind = rng.pick(kinds);
                self.tree(p, size, kind, rng);
            }
            t += 0.045 * rng.range(0.7, 1.3);
        }
    }

    /// What is left beyond and between the fields: grass, scrub and clumps of trees, more of them toward the
    /// margins and near the fields.
    fn leftovers(&mut self) {
        let mut rng = Rng(mix(self.c.seed ^ 0x1ef7_0be5));
        let spacing = 0.12;
        let n = ((self.high[0] - self.low[0]) / spacing) as usize;
        let m = ((self.high[1] - self.low[1]) / spacing) as usize;
        let field_at = |plan: &Self, p: P2| plan.land.index(p).is_some_and(|k| plan.field_of[k] != 0);
        let south = matches!(self.c.style, ROMAN | SOUTHERN);
        let kinds: &[u32] = if self.plain {
            &[TREE_OAK, TREE_POLLARD, TREE_POPLAR, TREE_SHRUB]
        } else if south {
            &[TREE_OAK, TREE_HOLM_OAK, TREE_SHRUB, TREE_OLIVE]
        } else {
            &[TREE_OAK, TREE_OAK, TREE_SHRUB, TREE_HOLM_OAK]
        };
        for j in 0..m {
            for i in 0..n {
                let p = [
                    self.low[0] + (i as f32 + 0.5 + rng.range(-0.4, 0.4)) * spacing,
                    self.low[1] + (j as f32 + 0.5 + rng.range(-0.4, 0.4)) * spacing,
                ];
                let farmed = self.farmed.sample(p);
                if !(-0.3..1.2).contains(&farmed) || self.land.get(p) != Some(OPEN) || field_at(self, p) {
                    continue;
                }
                let margin = 1.0 - smoothstep(0.2, 0.7, farmed);
                let near = (0..8).any(|k| {
                    let a = k as f32 * TAU / 8.0;
                    field_at(self, add(p, [0.15 * a.cos(), 0.15 * a.sin()]))
                });
                if !near || !rng.chance(0.03 + 0.1 * margin) {
                    continue;
                }
                if rng.chance(0.55) {
                    let count = rng.pick(&[4, 6, 8, 12]);
                    // High up, the mountains' beech and fir; on the Ligurian hills over the sea, maritime pines.
                    let metres = self.c.ground.raised(p);
                    let kinds: &[u32] = if metres > 900.0 {
                        &[TREE_BEECH, TREE_SPRUCE, TREE_SHRUB]
                    } else if self.c.style == LIGURIAN && metres < 500.0 {
                        &[TREE_PINE, TREE_HOLM_OAK, TREE_SHRUB]
                    } else {
                        kinds
                    };
                    self.clump(p, 0.04, count, kinds, 1.0, &mut rng);
                } else {
                    let count = rng.pick(&[2, 4, 6]);
                    self.clump(p, 0.03, count, &[TREE_SHRUB], 1.0, &mut rng);
                }
            }
        }
    }

    /// What a field at `at` of `farm` grows: its farm's crops, as the place has them, the more grazed by `grazed`.
    fn crop(&self, at: P2, farm: Option<usize>, grazed: f32, rng: &mut Rng) -> Crop {
        let grade = self.grade.sample(at);
        let mut shares = match farm {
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
                shares[index(Crop::Olives)] += 0.06 * smoothstep(120.0, 500.0, grade) + 0.005;
            }
        } else {
            shares[index(Crop::Olives)] = 0.0;
        }
        // Toward the margins and on the steep ground, more grazed.
        let total: f32 = shares.iter().sum();
        shares[index(Crop::Pasture)] += grazed * total;
        shares[index(Crop::Fallow)] += 0.3 * grazed * total;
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

    /// The borders dressed: between two fields a soft margin of grass and weeds, and many a loose row of trees
    /// (the hills' hedgerow oaks and shrubs, the plain's pollards, every 30 metres or so of the town's measure, never
    /// quite in line), a clump where it meets another; along a river the willows and poplars of its bank; along a way
    /// now and then a row of poplars, or of cypresses in Tuscany. The trees on a stream of their own.
    fn borders(&mut self, borders: Vec<Border>) {
        let seed = self.c.seed;
        let tuscan = self.c.style == TUSCAN;
        for (b, border) in borders.iter().enumerate() {
            let mut trees = Rng(mix(seed ^ (b as u32 + 1).wrapping_mul(0x51d7_348d) ^ 0x7ee5));
            let own = self.fields.get(border.field).map_or(0.0, |f| f.shown);
            let line = resample(&border.line, 0.03);
            if line.len() < 3 {
                continue;
            }
            if border.other == BY_RIVER as u32 && own >= 0.5 && trees.chance(0.45) {
                // The bank lies on the water's side of the line; its trees stand just back from the water.
                let m = line.len() / 2;
                let right = turn(unit(sub(line[m + 1], line[m - 1])));
                let water = self.land.get(add(line[m], mul(right, 0.012))) == Some(RIVER);
                let off = if water { -0.012 } else { 0.012 };
                self.row(&line, off, &[TREE_POLLARD, TREE_POLLARD, TREE_POPLAR], &mut trees);
                continue;
            }
            if border.other == BY_WAY as u32 && own >= 0.5 && trees.chance(0.05) {
                let m = line.len() / 2;
                let right = turn(unit(sub(line[m + 1], line[m - 1])));
                let by_way = self.clearance(add(line[m], mul(right, 0.012))) < 0.0;
                let kinds: &[u32] = if self.plain {
                    &[TREE_POPLAR, TREE_POLLARD]
                } else if tuscan {
                    &[TREE_CYPRESS]
                } else {
                    &[TREE_OAK, TREE_WALNUT]
                };
                self.row(&line, if by_way { -0.03 } else { 0.03 }, kinds, &mut trees);
                continue;
            }
            if border.other <= FIELD_CODE {
                continue;
            }
            let mut rng = Rng(mix(seed ^ (b as u32 + 1).wrapping_mul(0x68e3_1da4) ^ 0x4ed9e));
            let deep = self.fields.get(border.field).map_or(0.0, |f| f.deep);
            let other = (border.other - FIELD_CODE - 1) as usize;
            let shown = own.min(self.fields.get(other).map_or(0.0, |f| f.shown));
            let deep = deep.min(self.fields.get(other).map_or(0.0, |f| f.deep));
            if shown >= 0.5 {
                self.margin(&line, deep, &mut rng);
                if trees.chance(if self.plain { 0.3 } else { 0.24 }) {
                    let kinds: &[u32] = if self.plain {
                        &[TREE_POLLARD, TREE_POLLARD, TREE_POPLAR, TREE_OAK]
                    } else {
                        &[TREE_OAK, TREE_OAK, TREE_SHRUB, TREE_POLLARD]
                    };
                    // In pieces, with gaps, as hedgerows' trees stand.
                    let path = Line::new(line.clone());
                    let mut a = if trees.chance(0.4) { trees.range(0.0, 0.2) } else { 0.0 };
                    while a < path.length() - 0.06 {
                        let end = (a + trees.range(0.25, 1.2)).min(path.length());
                        let steps = ((end - a) / 0.03).ceil().max(1.0) as usize;
                        let piece: Vec<P2> =
                            (0..=steps).map(|i| path.at(a + (end - a) * i as f32 / steps as f32).0).collect();
                        if piece.len() >= 2 {
                            self.row(&piece, 0.0, kinds, &mut trees);
                        }
                        a = end + trees.range(0.05, 0.3);
                    }
                }
                // Where it meets another border, now and then a clump: a hedgerow swells into a copse at its corners.
                for end in [line[0], line[line.len() - 1]] {
                    if trees.chance(0.12) {
                        let count = trees.pick(&[2, 3, 4]);
                        self.clump(end, 0.035, count, &[TREE_OAK, TREE_SHRUB, TREE_SHRUB], 0.85, &mut trees);
                    }
                }
            }
        }
    }

    /// A border's margin along `line`: a strip of grass and weeds unbroken along it, some 0.006-0.012 wide and
    /// uneven, its color a weedy pasture's, a little different border by border.
    fn margin(&mut self, line: &[P2], deep: f32, rng: &mut Rng) {
        let shows = smoothstep(0.0, 0.45, deep) * rng.range(0.5, 0.8);
        let (wide, seed) = (rng.range(0.006, 0.012), rng.0);
        let path = Line::new(line.to_vec());
        let mut along = 0.0;
        let width = (0..line.len())
            .map(|i| {
                if i > 0 {
                    along += length(sub(line[i], line[i - 1]));
                }
                let ends = smoothstep(0.0, 0.04, along.min(path.length() - along));
                wide * (0.6 + 0.8 * smooth(along * 6.0, seed)) * (0.5 + 0.5 * ends)
            })
            .collect();
        let tone = rng.range(0.94, 1.06) * 0.95;
        let color = rgb(0.372 * tone, 0.421 * tone, 0.275 * tone);
        self.margins.push(Margin { line: line.to_vec(), width, shows, color });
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
            let steps = (length(sub(b, a)) / 0.02).ceil().max(1.0) as usize;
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

/// A farm's shares of its crops (in Crop::ALL's order): each farm its own rotation.
fn farm_crops(rng: &mut Rng) -> [f32; 11] {
    let typical = [0.22, 0.14, 0.08, 0.08, 0.1, 0.12, 0.14, 0.0, 0.06, 0.04, 0.0];
    let mut out = [0.0; 11];
    for (o, t) in out.iter_mut().zip(typical) {
        *o = t * rng.range(0.5, 1.5);
    }
    out
}

/// A field's outline with its corners eased where the plough turned (`corners`: where its borders meet), as a field's
/// corners are seen from above, a little round, the grass of the border filling them: each corner
/// sharper than about 150 degrees and bulging out (never one turned in, which would reach into a neighbor), by some
/// 0.02-0.04, less where its sides are short. Only as drawn: the borders the fields share stay as they are.
fn eased_corners(ring: &[P2], corners: &[P2], seed: u32) -> Vec<P2> {
    let n = ring.len();
    if n < 4 || corners.is_empty() {
        return ring.to_vec();
    }
    let mut along = vec![0.0f32; n + 1];
    for i in 0..n {
        along[i + 1] = along[i] + length(sub(ring[(i + 1) % n], ring[i]));
    }
    let total = along[n];
    let turning = area(ring).signum();
    // The point `s` round the ring.
    let at = |s: f32| {
        let s = s.rem_euclid(total);
        let i = along.partition_point(|x| *x <= s).clamp(1, n) - 1;
        let t = (s - along[i]) / (along[i + 1] - along[i]).max(1e-9);
        lerp(ring[i], ring[(i + 1) % n], t)
    };
    let mut marked: Vec<usize> = (0..n).filter(|i| corners.contains(&ring[*i])).collect();
    marked.sort_unstable();
    marked.dedup();
    // Each corner rounded: its place round the ring and how far each way.
    let mut round: Vec<(usize, f32)> = Vec::new();
    for (k, &i) in marked.iter().enumerate() {
        let (before, after) = (marked[(k + marked.len() - 1) % marked.len()], marked[(k + 1) % marked.len()]);
        let gap = |a: usize, b: usize| (along[b] - along[a]).rem_euclid(total);
        let room = gap(before, i).min(gap(i, after));
        let room = if marked.len() == 1 { total / 3.0 } else { room };
        let h = mix(seed ^ (i as u32).wrapping_mul(0x27d4_eb2d) ^ 0xc0e2);
        let r = (0.02 + 0.02 * (h >> 8) as f32 / 16_777_216.0).min(0.3 * room);
        if r < 0.006 {
            continue;
        }
        let (p, a, b) = (ring[i], at(along[i] - r), at(along[i] + r));
        let (u, v) = (unit(sub(p, a)), unit(sub(b, p)));
        // How far it turns, and whether outward (a corner of the field, not a notch in it).
        let bulge = cross(u, v) * turning > 0.0;
        if bulge && dot(u, v) < 0.866 {
            round.push((i, r));
        }
    }
    if round.is_empty() {
        return ring.to_vec();
    }
    let near = |j: usize| {
        round.iter().any(|(i, r)| {
            let d = (along[j] - along[*i]).rem_euclid(total);
            *i != j && d.min(total - d) < *r
        })
    };
    let mut out = Vec::with_capacity(n + 4 * round.len());
    for j in 0..n {
        if let Some((_, r)) = round.iter().find(|(i, _)| *i == j) {
            let (a, p, b) = (at(along[j] - r), ring[j], at(along[j] + r));
            for k in 0..=4 {
                let t = k as f32 / 4.0;
                out.push(add(add(mul(a, (1.0 - t) * (1.0 - t)), mul(p, 2.0 * t * (1.0 - t))), mul(b, t * t)));
            }
        } else if !near(j) {
            out.push(ring[j]);
        }
    }
    out.dedup_by(|a, b| length(sub(*a, *b)) < 1e-6);
    out
}

/// A margin's strip: its quads, left side then right, at each piece of its line.
fn margin_quads(m: &Margin) -> Vec<[P2; 4]> {
    let n = m.line.len();
    let side = |i: usize, s: f32| {
        let t = unit(sub(m.line[(i + 1).min(n - 1)], m.line[i.saturating_sub(1)]));
        add(m.line[i], mul(turn(t), s * 0.5 * m.width[i]))
    };
    (0..n - 1).map(|i| [side(i, -1.0), side(i + 1, -1.0), side(i + 1, 1.0), side(i, 1.0)]).collect()
}

/// The country drawn: its fields on the ground, the margins along their borders, and its farmsteads standing.
fn draw(c: &Country, plan: &Plan, fields: &mut Geometry, standing: &mut Geometry) {
    for plot in &plan.fields {
        if plot.shown < 0.06 {
            continue;
        }
        let color = rgb_of(plot.color);
        let kind = plot.crop.look().1;
        let outline = eased_corners(&plot.outline, &plot.corners, c.seed);
        let mut rings: Vec<&[P2]> = vec![&outline];
        rings.extend(plot.holes.iter().map(|h| h.as_slice()));
        // How deep in the farmed land it lies, as one (city_ground.gdshader fades a field in by it, and its color
        // into the plain's over a wider belt): the patchwork thins into the plain field by field, each even inside.
        fields.plot(&rings, |_| plot.deep, (plot.furrows, plot.spacing), plot.look, color, kind);
    }
    // The borders' margins (city_ground.gdshader: a soft strip of grass and weeds feathered into its fields), each
    // across from -1 to 1.
    for m in &plan.margins {
        for quad in margin_quads(m) {
            let feet = [
                [1.0, 3.0, m.shows, -1.0],
                [1.0, 3.0, m.shows, -1.0],
                [1.0, 3.0, m.shows, 1.0],
                [1.0, 3.0, m.shows, 1.0],
            ];
            fields.marked(&quad, &feet, m.color, GRASS);
        }
    }
    for f in &plan.farms {
        let mut rng = Rng(mix(f.seed ^ c.seed));
        // Built at the town's own measure, drawn as fine as its houses.
        scaled(standing, fields, f.at, c.fine, |standing, fields| {
            if f.great {
                cascina(standing, fields, f.at, f.way, f.back, &mut rng);
            } else {
                podere(standing, fields, f.at, f.way, f.back, &mut rng, &|p| plan.clearance(p) > 0.03);
            }
        });
    }
    for t in &plan.trees {
        standing.tree(t.at, t.size, t.kind, t.tone);
    }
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

/// A point inside `shape`, by chance (none if it keeps missing).
fn inside(shape: &[P2], rng: &mut Rng) -> Option<P2> {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in shape {
        (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]);
    }
    (0..12).map(|_| [rng.range(lo[0], hi[0]), rng.range(lo[1], hi[1])]).find(|p| within(shape, *p))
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
        with_seed(style, reach, 7, f)
    }

    /// The test's country in `style` from `seed`.
    fn with_seed<R>(style: u8, reach: f32, seed: u32, f: impl FnOnce(&Country, &[Way], &Scene) -> R) -> R {
        let l = lands(style != LOMBARD);
        let g = ground(&l);
        let scene = scene();
        let heart = ANCHOR;
        let mut taken = Taken::fine(heart, reach, 0.02);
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
            streams: &[],
            fine: 1.0,
        };
        f(&country, &ways(), &scene)
    }

    /// A field's rings: its outline, then its holes.
    fn rings(f: &Plot) -> Vec<&[P2]> {
        let mut out: Vec<&[P2]> = vec![&f.outline];
        out.extend(f.holes.iter().map(|h| h.as_slice()));
        out
    }

    /// Every side of every field's rings, with its field.
    fn sides(plan: &Plan) -> Vec<(P2, P2, usize)> {
        let mut out = Vec::new();
        for (f, plot) in plan.fields.iter().enumerate() {
            for ring in rings(plot) {
                for k in 0..ring.len() {
                    out.push((ring[k], ring[(k + 1) % ring.len()], f));
                }
            }
        }
        out
    }

    #[test]
    fn fields_keep_sane_proportions_most_near_two() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let mut r: Vec<f32> = plan.fields.iter().map(|f| aspect(&f.outline)).collect();
                assert!(r.len() > 60, "{} fields", r.len());
                r.sort_by(f32::total_cmp);
                let median = r[r.len() / 2];
                let sane = r.iter().filter(|x| (1.0..=3.05).contains(*x)).count() as f32 / r.len() as f32;
                assert!((1.8..=2.2).contains(&median), "style {style}: the median proportion is {median}");
                assert!(sane >= 0.95, "style {style}: {sane} of the fields within 1 to 3.05");
            });
        }
    }

    #[test]
    fn fields_are_their_true_size_at_the_one_scale_of_every_size() {
        for (style, hectares) in [(LOMBARD, 1.5), (TUSCAN, 0.5)] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                // Each field's area in life: drawn K times as long and wide.
                let mut a: Vec<f32> =
                    plan.fields.iter().map(|f| area(&f.outline).abs() / drawn_hectares(1.0)).collect();
                a.sort_by(f32::total_cmp);
                let (low, median, high) = (a[a.len() / 10], a[a.len() / 2], a[a.len() * 9 / 10]);
                assert!(
                    (0.6 * hectares..=1.5 * hectares).contains(&median),
                    "style {style}: the median field is {median} hectares in life, not some {hectares}"
                );
                assert!(high / low > 2.5, "style {style}: fields from {low} to {high} hectares (tenth to ninth tenth)");
            });
        }
    }

    #[test]
    fn fields_cover_their_blocks_and_never_overlap() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                // On a grid twice as fine as the plan's.
                let (n, m) = (plan.land.n * 2, plan.land.m * 2);
                let mut cover = vec![0u8; n * m];
                for f in &plan.fields {
                    cells_in(&rings(f), plan.low, CELL / 2.0, (n, m), |k| cover[k] = cover[k].saturating_add(1));
                }
                let (mut farmed, mut covered, mut twice) = (0, 0, 0);
                for (k, times) in cover.iter().enumerate() {
                    let (i, j) = (k % n, k / n);
                    if *times > 1 {
                        twice += 1;
                    }
                    if plan.block[(j / 2) * plan.land.n + i / 2] != 0 {
                        farmed += 1;
                        if *times > 0 {
                            covered += 1;
                        }
                    }
                }
                let share = covered as f32 / farmed as f32;
                assert!(share >= 0.95, "style {style}: {share} of the blocks' land in fields");
                println!("style {style}: {share} covered, {twice} of {farmed} points in two fields");
                assert!(twice as f32 <= 0.001 * farmed as f32, "style {style}: {twice} points in two fields at once");
            });
        }
    }

    #[test]
    fn neighbors_share_their_borders() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let key = |p: P2| (p[0].to_bits(), p[1].to_bits());
                let all = sides(&plan);
                let set: HashSet<_> = all.iter().map(|(a, b, _)| (key(*a), key(*b))).collect();
                let (mut beside, mut shared) = (0.0, 0.0);
                for (a, b, f) in &all {
                    let long = length(sub(*b, *a));
                    if long < 1e-5 {
                        continue;
                    }
                    let mid = lerp(*a, *b, 0.5);
                    let n = turn(unit(sub(*b, *a)));
                    // The side away from its own field: another field's land?
                    let own = rings(&plan.fields[*f]);
                    let out = [add(mid, mul(n, 0.006)), sub(mid, mul(n, 0.006))]
                        .into_iter()
                        .find(|q| own.iter().filter(|r| within(r, *q)).count() % 2 == 0);
                    let Some(out) = out else { continue };
                    let Some(k) = plan.land.index(out) else { continue };
                    let other = plan.field_of[k];
                    if other == 0 || other as usize == f + 1 {
                        continue;
                    }
                    beside += long;
                    if set.contains(&(key(*b), key(*a))) {
                        shared += long;
                    }
                }
                assert!(beside > 50.0, "style {style}: {beside} units of border between fields");
                println!("style {style}: {shared} of {beside} units of border shared");
                assert!(shared >= 0.99 * beside, "style {style}: {shared} of {beside} units of border shared exactly");
            });
        }
    }

    #[test]
    fn no_field_lies_on_a_way_or_in_the_water() {
        for (style, seed) in [(LOMBARD, 7), (TUSCAN, 7), (LOMBARD, 11), (TUSCAN, 23), (LOMBARD, 101), (TUSCAN, 4242)] {
            with_seed(style, REACH, seed, |c, ways, _| {
                let plan = plan(c, ways);
                let all: Vec<&Way> = ways.iter().chain(&plan.added).collect();
                // The ways' and the rivers' pieces by the cell of a coarse grid, to look near each point only.
                let mut near: HashMap<(i32, i32), Vec<(Piece, bool)>> = HashMap::new();
                let mut file = |a: P2, b: P2, r: f32, water: bool| {
                    let (lo, hi) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
                    for i in ((lo[0] - 0.1) / 0.2).floor() as i32..=((hi[0] + 0.1) / 0.2).floor() as i32 {
                        for j in ((lo[1] - 0.1) / 0.2).floor() as i32..=((hi[1] + 0.1) / 0.2).floor() as i32 {
                            near.entry((i, j)).or_default().push(((a, b, r), water));
                        }
                    }
                };
                for w in &all {
                    for pair in w.line.windows(2) {
                        file(pair[0], pair[1], w.half + VERGE, false);
                    }
                }
                for run in courses(c.ground, plan.low, plan.high) {
                    for pair in run.windows(2) {
                        file(pair[0].0, pair[1].0, pair[0].1.max(pair[1].1), true);
                    }
                }
                let mut points = 0;
                for (a, b, _) in sides(&plan) {
                    for t in [0.0, 0.33, 0.67] {
                        let p = lerp(a, b, t);
                        assert!(c.ground.shore(p) >= 0.0, "style {style}: a field's point {p:?} is in a lake");
                        let cell = ((p[0] / 0.2).floor() as i32, ((p[1] / 0.2).floor()) as i32);
                        for ((a, b, r), water) in near.get(&cell).into_iter().flatten() {
                            let d = seg_dist(p, *a, *b);
                            let what = if *water { "a river's water" } else { "a way's corridor" };
                            assert!(d >= r - 1e-4, "style {style}: a field's point {p:?} lies {d} from {what} ({r})");
                        }
                        points += 1;
                    }
                }
                assert!(points > 10_000, "{points} points of fields");
            });
        }
    }

    #[test]
    fn fields_take_the_ways_and_the_rivers_as_their_sides() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                // How much of the fields' sides runs right on a way's verge, or a river's bank.
                let on = |p: P2, lines: &[(P2, P2, f32)]| {
                    lines.iter().any(|(a, b, r)| (r - 1e-4..r + 0.006).contains(&seg_dist(p, *a, *b)))
                };
                let (mut by_way, mut by_river) = (0.0, 0.0);
                for (a, b, _) in sides(&plan) {
                    let long = length(sub(b, a));
                    let near: Vec<(P2, P2, f32)> = plan.seg_buckets.near(a).map(|id| plan.segs[id as usize]).collect();
                    if on(a, &near) && on(b, &near) && on(lerp(a, b, 0.5), &near) {
                        by_way += long;
                    }
                    let near: Vec<(P2, P2, f32)> =
                        plan.river_buckets.near(a).map(|id| plan.rivers[id as usize]).collect();
                    if on(a, &near) && on(b, &near) {
                        by_river += long;
                    }
                }
                assert!(by_way > 40.0, "style {style}: {by_way} units of field sides on a way's verge");
                assert!(by_river > 4.0, "style {style}: {by_river} units of field sides on a river's bank");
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
                let near = plan.fields.iter().filter(|p| length(sub(centroid(&p.outline), f.yard)) < 1.0).count();
                assert!(near >= 2, "a farm with {near} fields about it");
            }
        });
    }

    #[test]
    fn borders_carry_margins_and_field_paths() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let paths = plan.added.iter().filter(|w| w.rank == SENTIERO).count();
                assert!(paths >= 3, "style {style}: {paths} field paths");
                assert!(plan.margins.len() >= 20, "style {style}: {} margins", plan.margins.len());
                // Every field path begins on a way.
                for w in plan.added.iter().filter(|w| w.rank == SENTIERO) {
                    let on = ways.iter().map(|x| away(&x.line, w.line[0])).fold(f32::MAX, f32::min);
                    assert!(on < 0.02, "style {style}: a field path begins {on} from a way");
                }
            });
        }
    }

    #[test]
    fn trees_stand_in_and_between_the_fields_never_on_a_way() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let n = plan.trees.len();
                assert!(n >= 150, "style {style}: {n} trees");
                // The plain's rows of pollards, the hills' olives, and many kinds besides.
                let of = |k: u32| plan.trees.iter().filter(|t| t.kind == k).count();
                if style == LOMBARD {
                    assert!(of(TREE_POLLARD) >= 40, "style {style}: {} pollards", of(TREE_POLLARD));
                    assert_eq!(of(TREE_OLIVE), 0, "style {style}: olives in the Po plain");
                } else {
                    assert!(of(TREE_OLIVE) >= 20, "style {style}: {} olives", of(TREE_OLIVE));
                }
                let kinds = (0..12).filter(|k| of(*k) > 0).count();
                assert!(kinds >= 4, "style {style}: {kinds} kinds of tree");
                for t in &plan.trees {
                    // Its foot clear of every way's corridor, never in the water.
                    assert!(plan.clearance(t.at) > 0.0, "style {style}: a tree on a way at {:?}", t.at);
                    assert!(
                        matches!(plan.land.get(t.at), Some(OPEN) | Some(STEEP)),
                        "style {style}: a tree in the water"
                    );
                    // At the one scale: its picture K times what it stood in life, a shrub's 3 metres to a tall poplar's 30.
                    let metres = t.size * TREE_SIZE * crown_metres(t.kind) / 12.0 * UNIT_METRES / K;
                    assert!((2.0..32.0).contains(&metres), "style {style}: a tree of {metres} metres in life");
                }
            });
        }
    }

    /// How far each border between two fields bows: its greatest distance from the straight line between its ends,
    /// over that line's length (borders of at least `least` long), sorted.
    fn bows(plan: &Plan, least: f32) -> Vec<f32> {
        let mut out: Vec<f32> = plan
            .traced
            .borrow()
            .iter()
            .filter_map(|line| {
                let (a, b) = (line[0], line[line.len() - 1]);
                let chord = length(sub(b, a));
                (chord >= least).then(|| line.iter().map(|p| seg_dist(*p, a, b)).fold(0.0, f32::max) / chord)
            })
            .collect();
        out.sort_by(f32::total_cmp);
        out
    }

    #[test]
    fn borders_bow_as_walked_never_ruled() {
        for style in [LOMBARD, TUSCAN] {
            with_country(style, REACH, |c, ways, _| {
                let plan = plan(c, ways);
                let b = bows(&plan, 0.2);
                assert!(b.len() > 60, "style {style}: {} borders", b.len());
                let median = b[b.len() / 2];
                let straight = b.iter().filter(|x| **x < 0.012).count() as f32 / b.len() as f32;
                let (p25, p75) = (b[b.len() / 4], b[3 * b.len() / 4]);
                println!(
                    "style {style}: {} borders, bow median {median} (p25 {p25}, p75 {p75}), {straight} under 0.012",
                    b.len()
                );
                assert!((0.03..=0.045).contains(&median), "style {style}: the median border bows {median}");
                assert!(straight < 0.1, "style {style}: {straight} of the borders ruler-straight");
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
                let mut bins = [0usize; 10];
                for x in &r {
                    bins[(((x - 1.0) / 0.25) as usize).min(9)] += 1;
                }
                let mut a: Vec<f32> =
                    plan.fields.iter().map(|f| area(&f.outline).abs() / drawn_hectares(1.0)).collect();
                a.sort_by(f32::total_cmp);
                let q = |x: f32| a[((a.len() - 1) as f32 * x) as usize];
                let holed = plan.fields.iter().filter(|f| !f.holes.is_empty()).count();
                println!(
                    "style {style}: {} fields ({holed} with holes), proportion median {}, bins of 0.25 from 1: {bins:?}",
                    r.len(),
                    r[r.len() / 2]
                );
                println!(
                    "  areas in hectares in life: tenth {} quarter {} median {} three quarters {} ninth tenth {}, least {} most {}",
                    q(0.1),
                    q(0.25),
                    q(0.5),
                    q(0.75),
                    q(0.9),
                    a[0],
                    a[a.len() - 1]
                );
                let blocks = plan.block.iter().filter(|b| **b != 0).count();
                let fielded = plan.block.iter().zip(&plan.field_of).filter(|(b, f)| **b != 0 && **f != 0).count();
                let sane = r.iter().filter(|x| (1.0..=3.05).contains(*x)).count();
                println!(
                    "  {} of the blocks' cells in fields, {} of the fields' proportions within 1 to 3.05",
                    fielded as f32 / blocks as f32,
                    sane as f32 / r.len() as f32
                );
                let paths = plan.added.iter().filter(|w| w.rank == SENTIERO).count();
                println!("  {} margins, {paths} field paths", plan.margins.len());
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
            let mut taken = Taken::fine(heart, reach, 0.02);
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
                streams: &[],
                fine: 1.0,
            };
            let started = std::time::Instant::now();
            let (mut fields, mut standing) = (Geometry::default(), Geometry::default());
            let added = lay(&country, &ways, &mut fields, &mut standing);
            let took = started.elapsed();
            let started = std::time::Instant::now();
            let p = plan(&country, &ways);
            println!("  (its plan alone in {:?}, {} fields)", started.elapsed(), p.fields.len());
            println!(
                "{name}: the country in {took:?}: {} triangles of fields and farmyards, {} of farmsteads, {} tracks and paths",
                fields.indices.len() / 3,
                standing.indices.len() / 3,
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
                size: TownSize::like(pop as f32, true),
                seed: 3,
                walls: 2,
                links: vec![],
                roads: vec![],
                near: vec![],
                style: LOMBARD,
                special: 0,
                is_town: false,
                circle: 0.0,
                evidence: 0,
                villages: Vec::new(),
            };
            let started = std::time::Instant::now();
            let built = city(&g, &site);
            let took = started.elapsed();
            let tris = built.map(|c| (c.standing.indices.len() + c.ground.indices.len()) / 3);
            println!("a town of {pop}: built in {took:?}, {tris:?} triangles");
        }
    }

    /// Writes plan views of the test's country (fields over the plain, their margins, the ways by rank, farmsteads,
    /// tracks) as PPM to $PLAN_VIEW (or the temp dir).
    #[test]
    #[ignore]
    fn plan_view() {
        let dir = std::env::var("PLAN_VIEW").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
        for (style, name) in [(LOMBARD, "plain"), (TUSCAN, "hills")] {
            with_country(style, REACH, |c, ways, scene| {
                let started = std::time::Instant::now();
                let plan = plan(c, ways);
                println!(
                    "{name}: {} fields, {} margins, {} farms, {} tracks and paths in {:?}",
                    plan.fields.len(),
                    plan.margins.len(),
                    plan.farms.len(),
                    plan.added.len(),
                    started.elapsed()
                );
                let whole = render(c, &plan, scene, (c.heart, REACH, 90.0));
                std::fs::write(dir.join(format!("{name}.ppm")), whole).unwrap();
                let close = render(c, &plan, scene, (add(c.heart, [-2.6, -2.0]), 1.8, 400.0));
                std::fs::write(dir.join(format!("{name}-close.ppm")), close).unwrap();
                let deep = render(c, &plan, scene, (add(c.heart, [2.4, 0.9]), 1.1, 650.0));
                std::fs::write(dir.join(format!("{name}-deep.ppm")), deep).unwrap();
                let hill = render(c, &plan, scene, (add(c.heart, [2.6, -2.9]), 1.8, 400.0));
                std::fs::write(dir.join(format!("{name}-slope.ppm")), hill).unwrap();
                let bank = render(c, &plan, scene, (add(c.heart, [1.6, 2.9]), 1.6, 450.0));
                std::fs::write(dir.join(format!("{name}-bank.ppm")), bank).unwrap();
                let mid = render(c, &plan, scene, (add(c.heart, [-0.5, 1.5]), 3.6, 200.0));
                std::fs::write(dir.join(format!("{name}-mid.ppm")), mid).unwrap();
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
        let mut lights = vec![1.0f32; size * size];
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
            lights[k] = light;
            let mottle = 0.88 + 0.2 * smooth2(p[0] * 0.8, p[1] * 0.8, 3) + 0.06 * smooth2(p[0] * 5.0, p[1] * 5.0, 4);
            let wild = 1.0 - 0.12 * smoothstep(0.1, -0.4, plan.farmed.sample(p));
            let base = [
                reference[0] * 1.25 * mottle * light * wild,
                reference[1] * 1.25 * mottle * light,
                reference[2] * 1.25 * mottle * light * wild,
            ];
            plain[k] = base;
            px[k] = if g.shore(p) < 0.0
                || g.river(p)
                    && plan.land.get(p) == Some(RIVER)
                    && g.wet.is_some_and(|w| w.off_course(g.real(p), 0.2) < 0.018 + 0.004)
            {
                [0.24, 0.37, 0.42]
            } else {
                base
            };
        }
        let fill = |px: &mut Vec<[f32; 3]>, rings: &[&[P2]], f: &dyn Fn(P2, [f32; 3]) -> [f32; 3]| {
            cells_in(rings, low, cell, (size, size), |k| px[k] = f(at(k), px[k]));
        };
        // The town's ground and what it built.
        fill(&mut px, &[&ngon(c.heart, 1.15, 24, 0.0)], &|_, _| [0.62, 0.55, 0.45]);
        fill(&mut px, &[&ngon(scene.village, 0.62, 12, 0.0)], &|_, b| [b[0] * 1.15, b[1] * 1.08, b[2] * 1.2]);
        fill(&mut px, &[&scene.villa], &|_, _| [0.55, 0.6, 0.38]);
        // The fields as city_ground.gdshader draws them: each its crop's color, pulled a little toward the plain
        // under it, the whole field easing into the plain where the farmland thins; its furrows or rows faintly.
        for f in &plan.fields {
            let kind = f.crop.look().1;
            let (s, k) = f.furrows.sin_cos();
            let color = [f.color.0, f.color.1, f.color.2];
            let eased = eased_corners(&f.outline, &f.corners, c.seed);
            let mut drawn: Vec<&[P2]> = vec![&eased];
            drawn.extend(f.holes.iter().map(|h| h.as_slice()));
            fill(&mut px, &drawn, &|p, _| {
                let k0 = ((p[0] - low[0]) * scale) as usize + ((p[1] - low[1]) * scale) as usize * size;
                let k0 = k0.min(plain.len() - 1);
                let under = plain[k0];
                let deep = f.deep;
                let u = (p[0] * k + p[1] * s) / 0.028;
                let stripe = if kind == SOWN {
                    1.0 + 0.03 * (u * TAU).sin()
                } else if kind == VINES {
                    if (u * 0.5).fract() < 0.4 { 0.8 } else { 1.0 }
                } else {
                    1.0
                };
                let (tone, show) = (smoothstep(0.1, 1.0, deep), smoothstep(0.0, 0.45, deep));
                let mut out = [0.0; 3];
                for i in 0..3 {
                    let crop = color[i] * (under[i] / (1.25 * reference[i])).powf(0.3) * lights[k0] * stripe;
                    let looks = under[i] + (crop - under[i]) * tone;
                    out[i] = under[i] + (looks - under[i]) * show;
                }
                out
            });
        }
        // The margins.
        for m in &plan.margins {
            let color = m.color.map(|v| v.powf(1.0 / 2.2));
            for quad in margin_quads(m) {
                fill(&mut px, &[&quad], &|p, b| {
                    let k0 = (((p[0] - low[0]) * scale) as usize + ((p[1] - low[1]) * scale) as usize * size)
                        .min(plain.len() - 1);
                    let mt = 0.85 + 0.3 * smooth2(p[0] * 40.0, p[1] * 40.0, 5);
                    [0, 1, 2].map(|i| b[i] + (color[i] * mt * lights[k0] - b[i]) * m.shows)
                });
            }
        }
        // With $PLAN_HOLES, the blocks' cells left out of every field, in red.
        if std::env::var("PLAN_HOLES").is_ok() {
            for k in 0..plan.block.len() {
                if plan.block[k] != 0 && plan.field_of[k] == 0 {
                    let q = plan.land.point(k);
                    let sq = [sub(q, [0.01, 0.01]), add(q, [0.01, -0.01]), add(q, [0.01, 0.01]), add(q, [-0.01, 0.01])];
                    fill(&mut px, &[&sq], &|_, b| [b[0] * 0.5 + 0.45, b[1] * 0.5, b[2] * 0.5]);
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
                if lo[0] > low[0] + 2.0 * half || lo[1] > low[1] + 2.0 * half || hi[0] < low[0] || hi[1] < low[1] {
                    continue;
                }
                let (i0, i1) = (
                    ((lo[0] - low[0]) * scale).max(0.0) as usize,
                    (((hi[0] - low[0]) * scale).max(0.0) as usize).min(size - 1),
                );
                let (j0, j1) = (
                    ((lo[1] - low[1]) * scale).max(0.0) as usize,
                    (((hi[1] - low[1]) * scale).max(0.0) as usize).min(size - 1),
                );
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
            fill(&mut px, &[h], &|_, _| [0.66, 0.36, 0.27]);
        }
        for f in &plan.farms {
            let (wide, deep) = if f.great { (0.32, 0.26) } else { (0.2, 0.2) };
            fill(&mut px, &[&framed(f.at, f.way, f.back, (0.0, wide), (0.0, deep))], &|_, _| [0.66, 0.58, 0.45]);
            let rows: &[Span] = if f.great {
                &[((0.02, 0.3), (0.19, 0.25)), ((0.02, 0.3), (0.01, 0.08)), ((0.245, 0.3), (0.08, 0.19))]
            } else {
                &[((0.02, 0.14), (0.1, 0.172)), ((0.14, 0.205), (0.104, 0.166))]
            };
            for (u, v) in rows {
                fill(&mut px, &[&framed(f.at, f.way, f.back, *u, *v)], &|_, _| [0.68, 0.34, 0.24]);
            }
        }
        let mut out = format!("P6\n{size} {size}\n255\n").into_bytes();
        for q in px {
            out.extend(q.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
        out
    }
}
