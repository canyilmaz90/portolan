//! The roads between the towns, as roads were made, for a whole region at once: a net of two ranks, after the user's
//! notes (15 November, at Genoa: "The main major roads must be designed to connect the major cities more importantly,
//! the other cities/towns must be connected via those roads. Roads can go through cities/towns"; 21 November: "The
//! roads must cover the entire world like a net ... I have seen that one city is connected via a road to a city close
//! to it, but it's not to another. We should have as much as possible alternatives for roads, but not directly city to
//! city, roads also can be forked").
//!
//! - **Strade maestre** (`MAESTRA`): the great roads join each great city to those no other great city stands between
//!   (Gabriel's rule: none inside the circle on the two), and pass through every town on their way.
//! - **Strade** (`STRADA`): every town to its neighbours, by the same rule over all the seats, the nearest first,
//!   unless the roads already made join the two within a detour of `ALREADY` (a search over what is built: through
//!   its junctions, not only its towns); and every town the land joins to others leaves by two ways at least, as
//!   towns did (one road is all that a town at the end of a peninsula has).
//! - Each finds the easiest way over the land, not the closest (the user, 28 November: "It's the easiest way, not the
//!   closest. Natural paths do zig-zags to follow the land, following the valleys instead of mountain slopes, even
//!   though it's a much longer path"): the cheapest on one lattice (`least_way_with`, exact, with an admissible
//!   elevation heuristic) over a precomputed regional terrain field (`Terrain`: local topographic position TPI,
//!   dimensionless ground slope, river-terrace distance, and row latitude scale). Valley floors and dry river terraces
//!   are the cheapest ground, ridges and steep cross-slopes are dear, climbing is priced far above distance as a pack
//!   animal feels it (`CLIMB_LINEAR`, after Minetti et al. 2002 and Alpine/Apennine pack-mule rates), and grades past
//!   `MAX_GRADE` (10.5%, after the Via Francigena over the Cisa, Gotthard's Val Tremola and Apennine mulattiere) are
//!   impassable along the road's direction, never over `HIGHEST`. A link the land makes far dearer than the straight
//!   way (`DEAREST`: over a sheer ridge with no pass a road would take) is not made. Along a road already trodden a
//!   way costs less (`WORN`: shortest paths on a cost of the land, merged where they meet, as in Galin and others'
//!   hierarchical road networks, 2011), beside one more (`BESIDE`), so roads going the same way share it and part at
//!   forks, and none runs alongside another; out of a town each goes its own way, by its own gate.
//! - Drawn once (`Network::drawn`): the lattice's paths make a graph whose junctions are where roads meet, cross or
//!   part; its stretches are strung into strokes through the junctions (the straightest of the same rank going on).
//!   On steep climbing stretches (never on the plain), each stroke is refined on a finer lattice (`FINE_STEP`,
//!   heading-aware A* in `refine_climb` with `TURN_COST` after Llobera & Sluckin 2007 and `terrain.gdshader`'s
//!   first-octave eroded spur/gully relief) so natural switchbacks (tornanti) form where a road climbs a mountain face.
//!   The whole spliced stroke is then eased seamlessly (`bent`: wide bends on the plain, tight ~350 m hairpin radius
//!   on steep climbs), wanders gently on flat and rolling ground only (`city::wandering`), and is guarded by `kept`
//!   against exceeding `MAX_GRADE`; a branch's end is set on the road it leaves. Each road's own line (a town's `Link`)
//!   is pieced from the same strokes, so towns and the net agree.
//!
//! A road runs from one town's middle to the next's. Within a town's circle (`reach`), a town that is built draws its
//! own streets from its gates out to where the road leaves the circle; the network draws the rest (`lay`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};

use crate::city::{
    Geometry, Ground, HALF_WIDE, MAESTRA, P2, STRADA, Stretch, VICINALE, away, dot, lay_way, length, lerp, natural,
    smooth2, smoothstep, squared, sub, town_half, unit, wandering,
};

/// How far from a great road's line a town stands on it (map pixels, besides half its walls' radius as drawn): the
/// source's lines run through the towns they name, a hand course some way from a small town's middle.
const ON_LINE: f32 = 0.5;
/// How near a town of 1490 stands to the point `data/map/roads-1490.json` gives a road's course town (map pixels), and
/// how far from it the road's line may run (the source's Roman line passed Bolsena, the road of 1490 Orvieto).
const COURSE_TOWN: f32 = 0.8;
const COURSE_REACH: f32 = 3.0;
/// What a unit of a great road's way costs along its line as the source draws it (less than open plain, more than a
/// road already trodden): so each leg keeps to its line where the land lets it.
const ON_COURSE: f32 = 0.85;
/// What rough ground the heights don't show adds at most to a unit of a way off the roads, by rank.
const ROUGH: [f32; 3] = [0.25, 0.4, 0.7];
/// A town is joined to a neighbour unless the roads already made join them within this much longer than straight.
const ALREADY: f32 = 1.35;
/// The longest leg of a great road from town to town, and the farthest neighbours a road joins (map pixels).
const LONGEST: f32 = 50.0;
const NEIGHBORS: f32 = 30.0;
/// The lattice the roads are found on, in the layout's units (a town's: the map at its drawn size).
const STEP: f32 = 0.2;
/// The finer lattice used on mountain slopes (`refine_climb`), small enough for switchbacks (tornanti) to form where
/// a road climbs a steep face, while staying wide enough that legs never merge (some 220 metres in Italy, over five
/// times a great road's drawn width).
const FINE_STEP: f32 = 0.05;
/// What going along a road already trodden costs a unit of its length (off the roads at least 0.9 in a valley floor
/// or river terrace, 1.6 on open plain), and what going beside one, not on it, adds.
const WORN: f32 = 0.8;
const BESIDE: f32 = 0.7;
/// What a unit of a way over flat open plain costs, off the roads.
const OFF_ROAD: f32 = 1.6;
/// How much dearer than the straight way over level ground a way may cost before the link is left unmade (high enough
/// to allow long valley detours round a massif while still leaving sheer ridges unjoined), and how far aside of its
/// way its search looks (a share of its length, and no less than `NEAR` for a road, half that for a lane).
const DEAREST: [f32; 3] = [9.5, 6.5, 4.2];
const ASIDE_ROAD: f32 = 0.95;
const ASIDE_LANE: f32 = 0.65;
const NEAR: f32 = 4.2;
/// Pack-animal and pass-road grades (metres up a metre along), after period mountain routes:
/// - The Via Francigena over the Cisa Pass (Passo della Cisa): sustained 8–12% along valley approaches and paved track;
/// - The Gotthard's Val Tremola (engineered over the medieval pack-mule pass): 7–7.6% average, 9–10% maximum via
///   switchbacks (tornanti);
/// - Traditional Apennine and Alpine mulattiere (Passo della Bocchetta, Passo del Giogo, Passo della Mulattiera):
///   10–12% sustained limit for loaded pack mules, 6–8% for wheeled carts.
///
/// Above `MAX_GRADE` (10.5%), a step along the road's own direction is impassable, forcing the way to traverse across
/// the slope and switch back. `EASY_PASS` (4.5%) sets Llobera & Sluckin's (2007) critical slope near ~4.8% on the
/// 1.75 km DEM (which smooths steeper real mountain faces): below it a road climbs steadily; past it, zig-zagging
/// across the slope beats climbing straight up.
const MAX_GRADE: f32 = 0.105;
/// A village's lane is a mule track (mulattiera), not a road for carts: up to a village high in its valley it climbs
/// as such tracks climb, some 15 to 20 in 100 on the steepest pitches (the Alps' and Apennines' mulattiere).
const LANE_GRADE: f32 = 0.16;
/// What a step of a lane over a river's water costs (a road's is 6).
const LANE_FORD: f32 = 30.0;
const EASY_PASS: f32 = 0.045;
/// Pack animal's vertical effort per vertical metre relative to horizontal travel (after Minetti et al. 2002 and
/// Alpine Säumer / Apennine mulattieri rates): climbing 100 m up and 100 m down costs roughly 10 km of flat valley
/// floor, so a road follows valleys and river terraces even when much longer, leaving them only for the lowest saddle.
const CLIMB_LINEAR: f32 = 48.0;
/// Superlinear steepness penalty past `EASY_PASS`, driving switchbacks on slopes steeper than ~5%.
const CLIMB_STEEP: f32 = 1.4;
const CLIMB_WALL: f32 = 18.0;
/// Fixed effort of building and negotiating a hairpin switchback turn (tornante) during fine slope refinement,
/// spacing switchback legs naturally instead of jagged cell-by-cell steps (Llobera & Sluckin 2007).
const TURN_COST: f32 = 0.22;
/// Half-width of the local corridor (layout units) refined on `FINE_STEP` along steep climbing stretches.
const CORR_HALF: f32 = 0.48;
/// The highest a way goes (metres, on the ground as it is shaded): the Great St Bernard's height, the highest of the
/// passes the roads of 1490 took over the Alps (2,469 metres; the Septimer 2,310, the Gotthard 2,106, the Mont Cenis
/// 2,083), and a little over it. A link that would go higher is not made.
const HIGHEST: f32 = 2600.0;
/// Dimensionless terrain slope below which a way is eased and wanders freely (2%), and past which easing and
/// wandering fade out so the climb's line and switchbacks stay intact (5%).
const SLOPE_LEVEL: f32 = 0.02;
const SLOPE_STEEP: f32 = 0.05;
/// How long a road's long bends are, in the layout's units (some 1.8 map pixels: six kilometres of the map, as far
/// as a road between two villages), and how far it wanders from its course at most on level ground, by rank.
const WAVE: f32 = 1.4;
const SWING: [f32; 5] = [0.06, 0.09, 0.1, 0.1, 0.1];
/// How tight a way of each rank may turn on level ground: the reach of its easing (a Gaussian over its length, in the
/// network's units: some 1.4, 1.2 and 0.9 kilometres of the map for the great roads, the roads and the lanes); up a
/// mountain slope it fades out so the switchbacks stay intact.
const BEND: [f32; 5] = [0.3, 0.25, 0.19, 0.12, 0.12];
/// How far apart two places a lane joins lie at most (`lanes`, in the network's units: some six map pixels, twenty
/// kilometres), and how far from a town of the region a village is still the region's.
const LANE_LONGEST: f32 = 4.5;
/// How far a village no lane joins yet looks for the nearest way.
const ALONE_REACH: f32 = 2.5 * LANE_LONGEST;
/// And how much dearer than the straight way over level ground its lane may cost: a village high in its valley has its
/// track however hard the climb (the climb is priced far above the distance).
const ALONE_DEAREST: f32 = 40.0;
const VILLAGES_REACH: f32 = 24.0;
/// How far from a stroke's end it comes back to its course (where it meets another, or a town's middle).
const SETTLE: f32 = 0.35;
/// How far back from its end a branch bends to meet the road it leaves.
const MEET: f32 = 0.6;

/// A county's seat or a small town of `places.bin`: where it is (map pixels), its size as it stood in 1490
/// (`crate::sizes`), its county's number, and whether it is a county seat (`true`) or a small town (`false`).
#[derive(Clone, Debug)]
pub struct Seat {
    pub at: [f32; 2],
    pub size: crate::TownSize,
    pub county: u16,
    pub is_seat: bool,
}

/// A road: its points (map pixels) from the middle of one town to the middle of the next, the seats at its ends, and
/// its rank (`MAESTRA`, `STRADA`, or `VICINALE`). Roads that go the same way share their points there.
#[derive(Clone, Debug)]
pub struct Road {
    pub points: Vec<[f32; 2]>,
    pub ends: [Option<usize>; 2],
    pub rank: u8,
    /// Where it leads from each end, past the towns it was chained through: the far seat of the road between two
    /// seats it is a leg of (each end's own other end if it is no such leg).
    pub leads: [Option<usize>; 2],
}

/// The roads between the seats, and the net as it is drawn: each stretch once, outside the towns that are built;
/// what it has within each such town's circle (`inner`, by seat), drawn only while the town's own roads are not
/// (far off, or before it is built), so that the net never stops short of a town; and each town's collision-free
/// road handoff circle in layout units (`circles`).
#[derive(Clone, Debug, Default)]
pub struct Network {
    pub roads: Vec<Road>,
    pub drawn: Vec<Stretch>,
    pub inner: Vec<(usize, Stretch)>,
    pub circles: Vec<f32>,
    /// What became of each village (`VILLAGE_JOINED` and the rest).
    pub villages: Vec<u8>,
}

/// How far around its seat a county seat whose walls are `walled` across (their radius) keeps its own streets, in
/// the layout's units: past its walls and the road around them (an inland town may lie off its seat, on its river's
/// bank or its own county's land), with room for its streets to reach the roads.
pub fn reach(walled: f32) -> f32 {
    1.5 * town_half(walled) + 0.9
}

/// How far around a seat (`is_seat = true`) or a small town (`is_seat = false`) whose walls are `walled` across it
/// keeps its own streets, in layout units, before capping against close neighbours.
pub fn seat_reach(walled: f32, is_seat: bool) -> f32 {
    if is_seat { reach(walled) } else { 1.5 * walled + 0.55 }
}

/// A place on the net: a town's seat, or a cell of the lattice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Node {
    Seat(usize),
    Cell(i32, i32),
}

/// Two nodes as a link between them, the lesser first.
fn link(a: Node, b: Node) -> (Node, Node) {
    if a <= b { (a, b) } else { (b, a) }
}

type Cell = (i32, i32);

fn tread(p: P2) -> Cell {
    ((p[0] / STEP).round() as i32, (p[1] / STEP).round() as i32)
}

fn cell((i, j): Cell) -> Node {
    Node::Cell(i, j)
}

/// A road made: its nodes from one end to the other, its seats (none for a lane: `usize::MAX`) and its rank.
struct Made {
    nodes: Vec<Node>,
    ends: [usize; 2],
    rank: u8,
    /// Where it leads from each end (`Road::leads`): its own other end, or the seat beyond a small town it was cut at.
    leads: [usize; 2],
}

/// Precomputed regional terrain fields over the map area the network covers: local topographic position (TPI:
/// negative in valley floors, positive on ridges), true dimensionless ground slope, distance to the nearest river
/// bank (for river terraces), and metres per layout unit by row. Built once in `network()` so every A* edge reads
/// valley floors, terraces and grades in O(1).
struct Terrain {
    x0: f32,
    y0: f32,
    cell: f32,
    w: usize,
    h: usize,
    tpi: Vec<f32>,
    slope: Vec<f32>,
    river_dist: Vec<f32>,
    metres_row: Vec<f32>,
}

impl Terrain {
    fn new(ground: &Ground, at: &[P2], considered: &[bool], pad_px: f32) -> Self {
        let cell = ground.heights.cell.max(0.5);
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (p, &on) in at.iter().zip(considered) {
            if on {
                let r = ground.real(*p);
                low = [low[0].min(r[0]), low[1].min(r[1])];
                high = [high[0].max(r[0]), high[1].max(r[1])];
            }
        }
        if low[0] > high[0] {
            return Self {
                x0: 0.0,
                y0: 0.0,
                cell,
                w: 1,
                h: 1,
                tpi: vec![0.0],
                slope: vec![0.0],
                river_dist: vec![99.0],
                metres_row: vec![ground.metres_a_unit([0.0, 0.0])],
            };
        }
        let x0 = (low[0] - pad_px).max(0.0).floor();
        let y0 = (low[1] - pad_px).max(0.0).floor();
        let x1 = (high[0] + pad_px).min(ground.width as f32).ceil();
        let y1 = (high[1] + pad_px).min(ground.height as f32).ceil();
        let w = (((x1 - x0) / cell).ceil() as usize + 1).max(2);
        let h = (((y1 - y0) / cell).ceil() as usize + 1).max(2);
        let mut heights = vec![0.0f32; w * h];
        let mut metres_row = Vec::with_capacity(h);
        for j in 0..h {
            let y = y0 + (j as f32 + 0.5) * cell;
            metres_row.push(ground.metres_a_unit(ground.local([x0, y])));
            for i in 0..w {
                let x = x0 + (i as f32 + 0.5) * cell;
                heights[j * w + i] = ground.heights.surface_at(x, y);
            }
        }
        // Two scales of smoothed surrounding height (~7 km and ~17 km in Italy): negative TPI marks valley floors
        // (even narrow ones with no drawn river), positive TPI marks ridges and exposed spurs.
        let r_near = (2.0 / cell).round().max(1.0) as usize;
        let r_wide = (5.0 / cell).round().max(2.0) as usize;
        let near = box_blur_2(&heights, w, h, r_near);
        let wide = box_blur_2(&heights, w, h, r_wide);
        let mut tpi = vec![0.0f32; w * h];
        let mut slope = vec![0.0f32; w * h];
        for j in 0..h {
            let m_cell = (metres_row[j] / ground.scale) * cell;
            let jm = j.saturating_sub(1);
            let jp = (j + 1).min(h - 1);
            let dy = ((jp - jm) as f32 * m_cell).max(1.0);
            for i in 0..w {
                let k = j * w + i;
                tpi[k] = heights[k] - 0.5 * (near[k] + wide[k]);
                let im = i.saturating_sub(1);
                let ip = (i + 1).min(w - 1);
                let dx = ((ip - im) as f32 * m_cell).max(1.0);
                let gx = (heights[j * w + ip] - heights[j * w + im]) / dx;
                let gy = (heights[jp * w + i] - heights[jm * w + i]) / dy;
                slope[k] = (gx * gx + gy * gy).sqrt();
            }
        }
        // Distance to nearest river bank (map pixels) via 2-pass chamfer transform.
        let mut river_dist = vec![99.0f32; w * h];
        if let Some(wet) = ground.wet {
            for j in 0..h {
                let y = y0 + (j as f32 + 0.5) * cell;
                for i in 0..w {
                    let x = x0 + (i as f32 + 0.5) * cell;
                    let off = 0.25 * cell;
                    if wet.wet([x, y])
                        && (wet.water([x, y])
                            || wet.water([x - off, y - off])
                            || wet.water([x + off, y - off])
                            || wet.water([x - off, y + off])
                            || wet.water([x + off, y + off]))
                    {
                        river_dist[j * w + i] = 0.0;
                    }
                }
            }
            let d1 = cell;
            let d2 = cell * std::f32::consts::SQRT_2;
            for j in 0..h {
                for i in 0..w {
                    let k = j * w + i;
                    let mut v = river_dist[k];
                    if i > 0 {
                        v = v.min(river_dist[k - 1] + d1);
                    }
                    if j > 0 {
                        v = v.min(river_dist[k - w] + d1);
                    }
                    if i > 0 && j > 0 {
                        v = v.min(river_dist[k - w - 1] + d2);
                    }
                    if i + 1 < w && j > 0 {
                        v = v.min(river_dist[k - w + 1] + d2);
                    }
                    river_dist[k] = v;
                }
            }
            for j in (0..h).rev() {
                for i in (0..w).rev() {
                    let k = j * w + i;
                    let mut v = river_dist[k];
                    if i + 1 < w {
                        v = v.min(river_dist[k + 1] + d1);
                    }
                    if j + 1 < h {
                        v = v.min(river_dist[k + w] + d1);
                    }
                    if i + 1 < w && j + 1 < h {
                        v = v.min(river_dist[k + w + 1] + d2);
                    }
                    if i > 0 && j + 1 < h {
                        v = v.min(river_dist[k + w - 1] + d2);
                    }
                    river_dist[k] = v;
                }
            }
        }
        Self { x0, y0, cell, w, h, tpi, slope, river_dist, metres_row }
    }

    /// The corners of the map (map pixels) its fields cover.
    fn low(&self) -> [f32; 2] {
        [self.x0, self.y0]
    }

    fn high(&self) -> [f32; 2] {
        [self.x0 + self.w as f32 * self.cell, self.y0 + self.h as f32 * self.cell]
    }

    fn sample(&self, grid: &[f32], real: [f32; 2]) -> f32 {
        let fx = ((real[0] - self.x0) / self.cell - 0.5).clamp(0.0, (self.w - 1) as f32);
        let fy = ((real[1] - self.y0) / self.cell - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let top = grid[y0 * self.w + x0] * (1.0 - tx) + grid[y0 * self.w + x1] * tx;
        let bot = grid[y1 * self.w + x0] * (1.0 - tx) + grid[y1 * self.w + x1] * tx;
        top * (1.0 - ty) + bot * ty
    }

    fn tpi_at(&self, ground: &Ground, p: P2) -> f32 {
        self.sample(&self.tpi, ground.real(p))
    }

    fn slope_at(&self, ground: &Ground, p: P2) -> f32 {
        self.sample(&self.slope, ground.real(p))
    }

    fn river_dist_at(&self, ground: &Ground, p: P2) -> f32 {
        self.sample(&self.river_dist, ground.real(p))
    }

    fn metres_a_unit(&self, ground: &Ground, p: P2) -> f32 {
        let r = ground.real(p);
        let fy = ((r[1] - self.y0) / self.cell - 0.5).clamp(0.0, (self.h - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(self.h - 1);
        let ty = fy - y0 as f32;
        self.metres_row[y0] * (1.0 - ty) + self.metres_row[y1] * ty
    }

    fn grade_fast(&self, ground: &Ground, a: P2, b: P2) -> f32 {
        let (ra, rb) = (ground.real(a), ground.real(b));
        let dh = (ground.heights.surface_at(rb[0], rb[1]) - ground.heights.surface_at(ra[0], ra[1])).abs();
        dh / (length(sub(b, a)).max(1e-6) * self.metres_a_unit(ground, lerp(a, b, 0.5)))
    }

    /// Base cost per unit length of traversing open ground at `m`: valley floors and dry river terraces are cheapest,
    /// flat plain is `OFF_ROAD`, steep cross-slopes and exposed ridges cost more. Always `>= 0.9 > WORN`.
    fn ground_cost(&self, ground: &Ground, m: P2, in_river: bool) -> f32 {
        let tpi = self.tpi_at(ground, m);
        let slope = self.slope_at(ground, m);
        let rdist = self.river_dist_at(ground, m);
        let valley = 0.62 * smoothstep(12.0, 120.0, -tpi);
        let terrace = if !in_river {
            0.60 * (1.0 - smoothstep(0.15, 1.0, rdist)) * (1.0 - smoothstep(0.0, 45.0, tpi))
        } else {
            0.0
        };
        let base = (OFF_ROAD - valley.max(terrace) - 0.15 * valley.min(terrace)).max(0.9);
        let ridge = 3.2 * smoothstep(20.0, 200.0, tpi);
        let side = 2.0 * smoothstep(0.035, 0.14, slope);
        let rough = 0.30 * smooth2(m[0] * 0.8, m[1] * 0.8, 0x5d);
        base + ridge + side + rough
    }
}

/// First-octave eroded spur-and-gully height perturbation matching `godot/map/terrain.gdshader`'s `gullies()`
/// (`scale = 1.4` map pixels, running downhill), in metres. Zero on flat plains and gentle valley bottoms
/// (`grade < 75 m/px`, ~2.1%), rising smoothly on mountain slopes up to ~25 m so fine slope refinement weaves
/// around the exact spurs and ravines shaded on screen.
fn gully_height(ground: &Ground, rx: f32, rz: f32) -> f32 {
    let e = ground.heights.cell;
    let hx = ground.heights.surface_at(rx + e, rz) - ground.heights.surface_at(rx - e, rz);
    let hz = ground.heights.surface_at(rx, rz + e) - ground.heights.surface_at(rx, rz - e);
    let (sx, sz) = (hx / (2.0 * e), hz / (2.0 * e));
    let grade_px = (sx * sx + sz * sz).sqrt();
    let rough = (grade_px / 250.0).clamp(0.0, 1.0);
    let steep = smoothstep(0.3, 0.85, rough);
    if steep <= 1e-4 {
        return 0.0;
    }
    let inv = 1.0 / (grade_px + 1e-4);
    let (dx, dz) = (sx * inv, sz * inv);
    let (ax, az) = (-dz, dx);
    let (px, pz) = (rx * 1.4, rz * 1.4);
    let (cx, cz) = (px.floor(), pz.floor());
    let (fx, fz) = (px - cx, pz - cz);
    let h = |x: f32, y: f32| -> f32 {
        let qx = (x.floor() as i32 as u32).wrapping_mul(1_597_334_673);
        let qy = (y.floor() as i32 as u32).wrapping_mul(3_812_015_801);
        let n = (qx ^ qy).wrapping_mul(1_597_334_673);
        (n >> 8) as f32 / 16_777_216.0
    };
    let mut sum = 0.0f32;
    let mut weights = 0.0f32;
    for j in -1..=1 {
        for i in -1..=1 {
            let (ox, oz) = (i as f32, j as f32);
            let (kx, kz) = (cx + ox, cz + oz);
            let jx = h(kx, kz);
            let jz = h(kx + 1031.0, kz + 2617.0);
            let (rx0, rz0) = (fx - ox - jx, fz - oz - jz);
            let w = (-2.0 * (rx0 * rx0 + rz0 * rz0)).exp();
            let phase = (rx0 * ax + rz0 * az) * std::f32::consts::TAU;
            sum += w * phase.cos();
            weights += w;
        }
    }
    24.0 * steep * (sum / weights.max(1e-6))
}

/// Two passes of a separable box blur of radius `r` (approximates a Gaussian in O(w * h)).
fn box_blur_2(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut cur = src.to_vec();
    let mut tmp = vec![0.0f32; w * h];
    for _ in 0..2 {
        for j in 0..h {
            let row = j * w;
            let mut sum = 0.0f32;
            let mut count = 0usize;
            for i in 0..=r.min(w - 1) {
                sum += cur[row + i];
                count += 1;
            }
            for i in 0..w {
                tmp[row + i] = sum / count as f32;
                if i + r + 1 < w {
                    sum += cur[row + i + r + 1];
                    count += 1;
                }
                if i >= r {
                    sum -= cur[row + i - r];
                    count -= 1;
                }
            }
        }
        for i in 0..w {
            let mut sum = 0.0f32;
            let mut count = 0usize;
            for j in 0..=r.min(h - 1) {
                sum += tmp[j * w + i];
                count += 1;
            }
            for j in 0..h {
                cur[j * w + i] = sum / count as f32;
                if j + r + 1 < h {
                    sum += tmp[(j + r + 1) * w + i];
                    count += 1;
                }
                if j >= r {
                    sum -= tmp[(j - r) * w + i];
                    count -= 1;
                }
            }
        }
    }
    cur
}

/// Pack animal's climbing effort per unit horizontal distance for dimensionless grade `g` (metres up a metre along):
/// linear vertical work (pricing elevation gain far above distance, so valleys win even when much longer) plus a
/// steep superlinear rise past `EASY_PASS` (so switchbacks win over straight climbs on slopes above ~5%).
fn climb_effort(g: f32) -> f32 {
    let r = g / EASY_PASS;
    let wall = ((g - 0.050) / 0.04).max(0.0);
    CLIMB_LINEAR * g + CLIMB_STEEP * r.powi(4) + CLIMB_WALL * wall * wall
}

/// The net as it is made, on the network's ground (`at` and `circle` in its layout's units).
struct Net<'a> {
    ground: &'a Ground<'a>,
    terrain: Terrain,
    at: Vec<P2>,
    circle: Vec<f32>,
    /// The seats by the cell of a coarse grid (`grid`) they stand in.
    grid: f32,
    seats_in: HashMap<Cell, Vec<usize>>,
    /// Each link between two nodes and the best rank of the roads along it; each node's neighbours, in the order
    /// they were joined.
    links: BTreeMap<(Node, Node), u8>,
    next: BTreeMap<Node, Vec<Node>>,
    /// The lattice's cells and links trodden.
    cells: HashSet<Cell>,
    trodden: HashSet<(Cell, Cell)>,
    made: Vec<Made>,
    /// How many of the places are towns (the first; the villages after them, `lanes`).
    towns: usize,
    /// The lattice's cells along the great roads' lines (`great_legs`).
    corridor: HashSet<Cell>,
}

impl<'a> Net<'a> {
    fn place(&self, node: Node) -> P2 {
        match node {
            Node::Seat(k) => self.at[k],
            Node::Cell(i, j) => [i as f32 * STEP, j as f32 * STEP],
        }
    }

    /// The seats within `r` of `p`, in their order.
    fn around(&self, p: P2, r: f32) -> Vec<usize> {
        let cell = |v: f32| (v / self.grid).floor() as i32;
        let mut out = Vec::new();
        for i in cell(p[0] - r)..=cell(p[0] + r) {
            for j in cell(p[1] - r)..=cell(p[1] + r) {
                for &k in self.seats_in.get(&(i, j)).map_or(&[][..], |v| &v[..]) {
                    if length(sub(self.at[k], p)) <= r {
                        out.push(k);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// The way over the land from seat `a` to seat `b` on the lattice (its first and last points the seats), or none
    /// if none goes over the land; it keeps out of every other town's circle, and out of seat `shut.0`'s circle the
    /// ways its roads already leave it by (`shut.1`), so it leaves by another.
    fn find(&self, a: usize, b: usize, rank: u8, shut: Option<(usize, &[P2])>) -> Option<Vec<P2>> {
        // Town-to-town roads (even lesser `VICINALE` roads between small towns) allow the `STRADA` valley detour cap
        // so hill and mountain towns always find passes to their seat and neighbours.
        let dearest = DEAREST[rank.min(STRADA) as usize];
        self.search(self.at[a], self.at[b], Some([a, b]), dearest, shut, rank).filter(|path| path.len() >= 3)
    }

    /// The way over the land from `from` to `to` on the lattice: a road's between the seats `ends` (out of every other
    /// town's circle; see `find`), or a lane's (`ends` none), which comes into a town's circle only along a road.
    fn search(
        &self,
        from: P2,
        to: P2,
        ends: Option<[usize; 2]>,
        dearest: f32,
        shut: Option<(usize, &[P2])>,
        rank: u8,
    ) -> Option<Vec<P2>> {
        let span = length(sub(to, from));
        let margin = Self::margin(from, to, ends.is_some());
        // The towns whose circles its box may reach.
        let reach = self.circle.iter().copied().fold(0.0, f32::max);
        let others: Vec<usize> = self
            .around(lerp(from, to, 0.5), 0.5 * span + 1.5 * margin + reach)
            .into_iter()
            .filter(|k| ends.is_none_or(|e| !e.contains(k)))
            .collect();
        let great = rank == MAESTRA;
        let steepest = if rank >= VICINALE { LANE_GRADE } else { MAX_GRADE };
        // The ground as it is shaded, its valleys and ridges (the relief raised under it is smoothed over some seven
        // kilometres, and would let a road cross a ridge the shading shows).
        let ground = self.ground;
        let terrain = &self.terrain;
        let land = |p: P2| {
            let r = ground.real(p);
            ground.heights.surface_at(r[0], r[1])
        };
        // No dearer than `DEAREST` times the straight way over level ground: allows long valley detours round a ridge
        // while still leaving impossible mountain walls unjoined.
        let cap = OFF_ROAD * (dearest * span + 1.0);
        let cost = |p: P2, q: P2| {
            if land(q) > HIGHEST {
                return None;
            }
            let m = lerp(p, q, 0.5);
            if ground.shore(q) < 0.06 || ground.shore(m) < 0.06 {
                return None;
            }
            // Hard grade cap along the road's own direction (pack-mule limit: 11%). For longer knight's moves, check
            // both halves so a step cannot hop across a steep scarp.
            let mut g = terrain.grade_fast(ground, p, q);
            if length(sub(q, p)) > 1.25 * STEP {
                g = g.max(terrain.grade_fast(ground, p, m)).max(terrain.grade_fast(ground, m, q));
            }
            if g > steepest {
                return None;
            }
            let (cp, cq) = (tread(p), tread(q));
            let worn = self.trodden.contains(&(cp.min(cq), cp.max(cq)));
            if others.iter().any(|&k| length(sub(q, self.at[k])) < self.circle[k])
                && (ends.is_some() || !(self.cells.contains(&cq) || length(sub(q, to)) < 1.5 * STEP))
            {
                return None;
            }
            if let Some((k, ways)) = shut {
                let off = sub(q, self.at[k]);
                let r = length(off);
                if r > 0.3 * self.circle[k]
                    && r < 1.25 * self.circle[k]
                    && ways.iter().any(|w| dot(unit(off), *w) > 0.77)
                {
                    return None;
                }
            }
            let in_river = ground.river(m);
            // (A river is crossed where a road must, on a bridge; a village's lane keeps to its own bank, as the
            // great rivers of 1490 had few bridges and their villages a ferry at most.)
            let ford = if !in_river {
                0.0
            } else if rank >= VICINALE {
                LANE_FORD
            } else {
                6.0
            };
            let effort = climb_effort(g);
            // Within its own towns' circles each road goes its own way, by its own gate.
            let home = ends.is_some_and(|e| e.iter().any(|&k| length(sub(q, self.at[k])) < 1.1 * self.circle[k]));
            if !home && worn {
                return Some(WORN + 0.55 * effort + ford);
            }
            // A great road keeps to its line as the source draws it, where the land lets it.
            if great && self.corridor.contains(&cq) {
                return Some(ON_COURSE + 0.55 * effort + ford);
            }
            let beside = !home
                && !self.cells.contains(&cq)
                && (-1..=1).any(|i| (-1..=1).any(|j| self.cells.contains(&(cq.0 + i, cq.1 + j))));
            // Rough ground the heights don't show (a copse, a field's bound, a wet hollow): a way bends round it, as
            // ways did, and never runs dead straight over level ground; a lane more than a road.
            let rough = ROUGH[rank.min(VICINALE) as usize] * smooth2(m[0] * 1.6, m[1] * 1.6, 0x2c41);
            Some(terrain.ground_cost(ground, m, in_river) + effort + ford + rough + if beside { BESIDE } else { 0.0 })
        };
        // Admissible elevation heuristic: even along trodden roads, every metre climbed costs at least
        // `0.55 * CLIMB_LINEAR / max_m_unit`.
        let y_south = from[1].max(to[1]) + margin;
        let max_m = terrain.metres_a_unit(ground, [from[0], y_south]).max(terrain.metres_a_unit(ground, from)).max(1.0);
        let h_to = land(to);
        let dh_slack = 1.5 * STEP * steepest * max_m;
        let elev_left = |p: P2| {
            let dh = ((h_to - land(p)).abs() - dh_slack).max(0.0);
            0.55 * CLIMB_LINEAR * (dh / max_m)
        };
        let (path, _) = least_way_with(from, to, (WORN, cap, margin), cost, elev_left)?;
        (path.len() >= 2).then_some(path)
    }

    /// How far aside of the way from `from` to `to` its search looks (see `search`), for its room in a round.
    fn margin(from: P2, to: P2, road: bool) -> f32 {
        let aside = if road { ASIDE_ROAD } else { ASIDE_LANE };
        (aside * length(sub(to, from))).max(if road { NEAR } else { 0.45 * NEAR })
    }

    /// Whether the lattice's link from `p` to `q` is trodden.
    fn worn(&self, p: P2, q: P2) -> bool {
        let (cp, cq) = (tread(p), tread(q));
        cp != cq && self.trodden.contains(&(cp.min(cq), cp.max(cq)))
    }

    /// Makes the road `path` from seat `a` to seat `b`, of `rank`.
    fn make(&mut self, path: &[P2], a: usize, b: usize, rank: u8) {
        let mut nodes = vec![Node::Seat(a)];
        nodes.extend(path[1..path.len() - 1].iter().map(|p| cell(tread(*p))));
        nodes.push(Node::Seat(b));
        self.tread_nodes(nodes, [a, b], rank);
    }

    fn tread_nodes(&mut self, mut nodes: Vec<Node>, ends: [usize; 2], rank: u8) {
        nodes.dedup();
        for pair in nodes.windows(2) {
            let key = link(pair[0], pair[1]);
            let best = self.links.entry(key).or_insert(rank);
            if *best > rank {
                *best = rank;
            }
            for (x, y) in [(pair[0], pair[1]), (pair[1], pair[0])] {
                let next = self.next.entry(x).or_default();
                if !next.contains(&y) {
                    next.push(y);
                }
            }
            if let (Node::Cell(i, j), Node::Cell(u, v)) = (pair[0], pair[1]) {
                self.trodden.insert(((i, j).min((u, v)), (i, j).max((u, v))));
            }
        }
        for node in &nodes {
            if let Node::Cell(i, j) = node {
                self.cells.insert((*i, *j));
            }
        }
        self.made.push(Made { nodes, ends, rank, leads: [ends[1], ends[0]] });
    }

    /// Whether the roads made join seats `a` and `b` within `limit` of travel.
    fn joined(&self, a: usize, b: usize, limit: f32) -> bool {
        self.joins(Node::Seat(a), Node::Seat(b), limit)
    }

    /// Whether the ways made join `start` and `goal` within `limit` of travel.
    fn joins(&self, start: Node, goal: Node, limit: f32) -> bool {
        if !self.next.contains_key(&start) || !self.next.contains_key(&goal) {
            return false;
        }
        let mut best: HashMap<Node, f32> = HashMap::from([(start, 0.0)]);
        let mut open = BinaryHeap::from([Reverse((0u32, start))]);
        while let Some(Reverse((d, node))) = open.pop() {
            let d = f32::from_bits(d);
            if node == goal {
                return true;
            }
            if d > best[&node] {
                continue;
            }
            for &next in &self.next[&node] {
                let further = d + length(sub(self.place(next), self.place(node)));
                if further <= limit && best.get(&next).is_none_or(|b| further < *b) {
                    best.insert(next, further);
                    open.push(Reverse((further.to_bits(), next)));
                }
            }
        }
        false
    }

    /// The ways seat `k`'s roads leave its circle by (each the way to it from the seat), each once.
    fn ways_out(&self, k: usize) -> Vec<P2> {
        let mut out: Vec<P2> = Vec::new();
        for m in &self.made {
            let nodes: Box<dyn Iterator<Item = &Node>> = if m.ends[0] == k {
                Box::new(m.nodes.iter())
            } else if m.ends[1] == k {
                Box::new(m.nodes.iter().rev())
            } else {
                continue;
            };
            let leaves = nodes.map(|n| self.place(*n)).find(|p| length(sub(*p, self.at[k])) > self.circle[k]);
            if let Some(p) = leaves {
                let way = unit(sub(p, self.at[k]));
                if out.iter().all(|w| dot(*w, way) < 0.82) {
                    out.push(way);
                }
            }
        }
        out
    }
}

/// The land each seat stands on (seats on the same land have the same number; none for a seat off the land), read
/// from the coast field over the seats `which` takes, map pixel by map pixel.
fn lands(ground: &Ground, at: &[P2], which: &[bool]) -> Vec<Option<u32>> {
    let real: Vec<P2> = at.iter().map(|p| ground.real(*p)).collect();
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for (p, _) in real.iter().zip(which).filter(|(_, w)| **w) {
        low = [low[0].min(p[0]), low[1].min(p[1])];
        high = [high[0].max(p[0]), high[1].max(p[1])];
    }
    if low[0] > high[0] {
        return vec![None; at.len()];
    }
    let (x0, y0) = (low[0].floor() as i64 - 6, low[1].floor() as i64 - 6);
    let (w, h) = ((high[0].ceil() as i64 + 6 - x0) as usize, (high[1].ceil() as i64 + 6 - y0) as usize);
    let dry = |i: usize, j: usize| {
        ground.shore(ground.local([(x0 + i as i64) as f32 + 0.5, (y0 + j as i64) as f32 + 0.5])) > 0.0
    };
    let mut label = vec![u32::MAX; w * h];
    let mut count = 0;
    for start in 0..w * h {
        if label[start] != u32::MAX || !dry(start % w, start / w) {
            continue;
        }
        label[start] = count;
        let mut stack = vec![start];
        while let Some(c) = stack.pop() {
            let (i, j) = (c % w, c / w);
            for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (ni, nj) = (i as i64 + di, j as i64 + dj);
                if ni < 0 || nj < 0 || ni >= w as i64 || nj >= h as i64 {
                    continue;
                }
                let n = nj as usize * w + ni as usize;
                if label[n] == u32::MAX && dry(ni as usize, nj as usize) {
                    label[n] = count;
                    stack.push(n);
                }
            }
        }
        count += 1;
    }
    real.iter()
        .zip(which)
        .map(|(p, on)| {
            if !*on {
                return None;
            }
            let (i, j) = ((p[0].floor() as i64 - x0) as usize, (p[1].floor() as i64 - y0) as usize);
            // A seat on the shore may fall on a pixel of the sea: the land nearest it.
            (0i64..=3)
                .flat_map(|r| (-r..=r).flat_map(move |di| (-r..=r).map(move |dj| (di, dj))))
                .map(|(di, dj)| ((i as i64 + di) as usize, (j as i64 + dj) as usize))
                .find(|(i, j)| *i < w && *j < h && label[j * w + i] != u32::MAX)
                .map(|(i, j)| label[j * w + i])
        })
        .collect()
}

/// A great road of 1490 (`data/map/roads-1490.json`'s, through `godot/data/map/roads.bin`): its name and its lines as
/// Itiner-e and the hand courses draw them (map pixels).
#[derive(Clone, Debug, Default)]
pub struct GreatRoad {
    pub name: String,
    pub lines: Vec<Vec<[f32; 2]>>,
    /// The towns it passed, in order, as `data/map/roads-1490.json` gives them with their evidence (map pixels).
    pub course: Vec<[f32; 2]>,
}

/// What became of each village of `places.bin` in the net (`Network::villages`).
pub const VILLAGE_JOINED: u8 = 0;
/// Within a town's circle: the town's own streets reach it.
pub const VILLAGE_IN_TOWN: u8 = 1;
/// On the water as the coast field draws it.
pub const VILLAGE_ON_WATER: u8 = 2;
/// No way over the land found to it (a sheer slope, an island with no town).
pub const VILLAGE_CUT_OFF: u8 = 3;
/// No town of the region near it.
pub const VILLAGE_OUTSIDE: u8 = 4;

/// The great roads' legs: from town to town along the lines of the great roads of 1490, through every town of the
/// region the line passes (within its walls' half and `ON_LINE` of it), and the lattice's cells along those lines.
fn great_legs(
    net: &Net,
    seats: &[Seat],
    wanted: &[bool],
    land: &[Option<u32>],
    great: &[GreatRoad],
    town_scale: f32,
) -> (Vec<(usize, usize)>, HashSet<Cell>) {
    let ground = net.ground;
    let scale = ground.scale;
    // The lines, a point every quarter of a map pixel, one graph: points at the same spot are one, and a line's end
    // within half a map pixel of another line is joined to it (the source's stretches meet at their towns).
    let step = 0.25 / scale;
    let mut points: Vec<P2> = Vec::new();
    let mut line_of: Vec<usize> = Vec::new();
    let mut next: Vec<Vec<usize>> = Vec::new();
    let mut at_key: HashMap<(i32, i32), usize> = HashMap::new();
    let key = |p: P2| ((p[0] / (0.02 / scale)).round() as i32, (p[1] / (0.02 / scale)).round() as i32);
    let mut ends: Vec<usize> = Vec::new();
    let (low, high) = (net.terrain.low(), net.terrain.high());
    let mut lines = 0;
    for road in great {
        for line in &road.lines {
            if line.len() < 2
                || !line.iter().any(|p| p[0] > low[0] && p[0] < high[0] && p[1] > low[1] && p[1] < high[1])
            {
                continue;
            }
            let local: Vec<P2> = line.iter().map(|p| ground.local(*p)).collect();
            let mut dense: Vec<P2> = vec![local[0]];
            for w in local.windows(2) {
                let cuts = (length(sub(w[1], w[0])) / step).ceil().max(1.0) as usize;
                for c in 1..=cuts {
                    dense.push(lerp(w[0], w[1], c as f32 / cuts as f32));
                }
            }
            let mut last: Option<usize> = None;
            for (i, p) in dense.iter().enumerate() {
                let v = *at_key.entry(key(*p)).or_insert_with(|| {
                    points.push(*p);
                    line_of.push(lines);
                    next.push(Vec::new());
                    points.len() - 1
                });
                if let Some(u) = last
                    && u != v
                    && !next[u].contains(&v)
                {
                    next[u].push(v);
                    next[v].push(u);
                }
                if i == 0 || i == dense.len() - 1 {
                    ends.push(v);
                }
                last = Some(v);
            }
            lines += 1;
        }
    }
    let cell_of = |p: P2| ((p[0] / 1.0).floor() as i32, (p[1] / 1.0).floor() as i32);
    let mut index: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (v, p) in points.iter().enumerate() {
        index.entry(cell_of(*p)).or_default().push(v);
    }
    let nearest = |p: P2, r: f32, skip: &dyn Fn(usize) -> bool| -> Option<(usize, f32)> {
        let (ci, cj) = cell_of(p);
        let reach = r.ceil() as i32;
        let mut best: Option<(usize, f32)> = None;
        for i in ci - reach..=ci + reach {
            for j in cj - reach..=cj + reach {
                for &v in index.get(&(i, j)).map_or(&[][..], |x| &x[..]) {
                    let d = length(sub(points[v], p));
                    if d <= r && !skip(v) && best.is_none_or(|(b, bd)| d < bd || (d == bd && v < b)) {
                        best = Some((v, d));
                    }
                }
            }
        }
        best
    };
    for &e in &ends {
        if next[e].len() != 1 {
            continue;
        }
        if let Some((v, _)) = nearest(points[e], 0.5 / scale, &|v| line_of[v] == line_of[e]) {
            next[e].push(v);
            next[v].push(e);
        }
    }
    // The cells along the lines.
    let mut corridor: HashSet<Cell> = HashSet::new();
    for p in &points {
        let (i, j) = tread(*p);
        for di in -1..=1 {
            for dj in -1..=1 {
                corridor.insert((i + di, j + dj));
            }
        }
    }
    // The towns on the lines: each at the point of the lines nearest it.
    let mut stop_at: HashMap<usize, usize> = HashMap::new();
    for k in (0..seats.len()).filter(|k| wanted[*k] && land[*k].is_some()) {
        let on = (ON_LINE + 0.5 * seats[k].size.radius * town_scale) / scale;
        if let Some((v, d)) = nearest(net.at[k], on, &|_| false) {
            match stop_at.get(&v) {
                Some(&other) if length(sub(net.at[other], points[v])) <= d => {}
                _ => {
                    stop_at.insert(v, k);
                }
            }
        }
    }
    // And the towns of each road's course (the evidence names them: Orvieto on the Cassia, Spoleto on the Flaminia),
    // each at the point of the lines nearest it not another town's, however far the source's line runs from it.
    for road in great {
        for c in &road.course {
            let c = ground.local(*c);
            let Some(k) = net
                .around(c, COURSE_TOWN / scale)
                .into_iter()
                .filter(|k| land[*k].is_some())
                .min_by(|a, b| length(sub(net.at[*a], c)).total_cmp(&length(sub(net.at[*b], c))).then(a.cmp(b)))
            else {
                continue;
            };
            if stop_at.values().any(|v| *v == k) {
                continue;
            }
            if let Some((v, _)) =
                nearest(net.at[k], COURSE_REACH / scale, &|v| stop_at.get(&v).is_some_and(|other| *other != k))
            {
                stop_at.insert(v, k);
            }
        }
    }
    // From each town along the lines to the next towns either way (none past them), no farther than `LONGEST`.
    let longest = LONGEST / scale;
    let mut legs: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut stops: Vec<(usize, usize)> = stop_at.iter().map(|(v, k)| (*k, *v)).collect();
    stops.sort_unstable();
    for &(k, start) in &stops {
        let mut best: HashMap<usize, f32> = HashMap::from([(start, 0.0)]);
        let mut open = BinaryHeap::from([Reverse((0u32, start))]);
        while let Some(Reverse((d, v))) = open.pop() {
            let d = f32::from_bits(d);
            if d > best[&v] {
                continue;
            }
            if v != start
                && let Some(&other) = stop_at.get(&v)
            {
                if other != k && land[other] == land[k] {
                    legs.insert((k.min(other), k.max(other)));
                }
                continue;
            }
            for &u in &next[v] {
                let further = d + length(sub(points[u], points[v]));
                if further <= longest && best.get(&u).is_none_or(|b| further < *b) {
                    best.insert(u, further);
                    open.push(Reverse((further.to_bits(), u)));
                }
            }
        }
    }
    (legs.into_iter().collect(), corridor)
}

/// The roads between `seats` (on `ground`, laid out about the map's corner at a scale of its own) of the region
/// (`wanted`: no road leaves it), the lanes to its `villages` (map pixels), and the net as it is drawn outside the
/// circles of the seats `built`; towns are drawn `town_scale` times their layout. Every way of it joins places of 1490:
///
/// - **Strade maestre** (`MAESTRA`): the great roads of 1490 (`great`, after `data/map/roads-1490.json`), from town to
///   town along their lines, through every town of the region they pass, each leg keeping to its line where the land
///   lets it.
/// - **Strade** (`STRADA`): every town to its neighbours (Gabriel's rule over all the towns: none inside the circle on
///   the two), the nearest first, unless the roads already made join them within a detour of `ALREADY`; every town the
///   land joins to others leaves by two ways at least.
/// - **Vie vicinali** (`VICINALE`): every village to its neighbours among the villages and the towns by the same rule,
///   a lane toward a town ending where it meets the roads into it; a village still alone, to the nearest way; a group
///   of villages no way joins to a town, from its nearest to the ways that do.
pub fn network(
    ground: &Ground,
    seats: &[Seat],
    wanted: &[bool],
    built: &[bool],
    town_scale: f32,
    villages: &[[f32; 2]],
    great: &[GreatRoad],
) -> Network {
    let n = seats.len();
    let at: Vec<P2> = seats.iter().map(|s| ground.local(s.at)).collect();
    let neighbors = NEIGHBORS / ground.scale;
    let gap = |a: P2, b: P2| dot(sub(a, b), sub(a, b));
    let grid = 8.0;
    let cell_of = |p: P2| ((p[0] / grid).floor() as i32, (p[1] / grid).floor() as i32);
    let mut seats_in: HashMap<Cell, Vec<usize>> = HashMap::new();
    for (k, p) in at.iter().enumerate().filter(|(k, _)| wanted[*k]) {
        seats_in.entry(cell_of(*p)).or_default().push(k);
    }
    let around_in = |p: P2, r: f32| -> Vec<usize> {
        let cell = |v: f32| (v / grid).floor() as i32;
        let mut out = Vec::new();
        for i in cell(p[0] - r)..=cell(p[0] + r) {
            for j in cell(p[1] - r)..=cell(p[1] + r) {
                for &k in seats_in.get(&(i, j)).map_or(&[][..], |v| &v[..]) {
                    if length(sub(at[k], p)) <= r {
                        out.push(k);
                    }
                }
            }
        }
        out
    };

    // Each town keeps a circle round its walls, a small town's smaller where a neighbour stands close (beside a seat
    // the small town gives way).
    let mut circles: Vec<f32> = seats.iter().map(|s| seat_reach(s.size.radius, s.is_seat)).collect();
    let least: Vec<f32> = seats.iter().map(|s| s.size.radius + 0.22).collect();
    let widest = circles.iter().copied().fold(0.0, f32::max) * 2.0 * town_scale / ground.scale + 1.0;
    for a in (0..n).filter(|k| wanted[*k] && !seats[*k].is_seat) {
        for b in around_in(at[a], widest) {
            if b == a || (!seats[b].is_seat && b < a) {
                continue;
            }
            let limit = 0.88 * length(sub(seats[a].at, seats[b].at)) / town_scale;
            if circles[a] + circles[b] <= limit {
                continue;
            }
            if seats[b].is_seat {
                circles[a] = circles[a].min((limit - circles[b]).max(least[a]));
            } else {
                let room = limit - least[a] - least[b];
                if room <= 0.0 {
                    let s = (limit / (least[a] + least[b]).max(1e-4)).clamp(0.1, 1.0);
                    circles[a] = circles[a].min(least[a] * s);
                    circles[b] = circles[b].min(least[b] * s);
                } else {
                    let (ea, eb) = ((circles[a] - least[a]).max(0.0), (circles[b] - least[b]).max(0.0));
                    let all = (ea + eb).max(1e-4);
                    circles[a] = circles[a].min(least[a] + room * ea / all);
                    circles[b] = circles[b].min(least[b] + room * eb / all);
                }
            }
        }
    }
    let circle: Vec<f32> = circles.iter().map(|c| c * town_scale / ground.scale).collect();
    let pad_px = LONGEST * ASIDE_ROAD + NEAR * ground.scale + 12.0;
    let terrain = Terrain::new(ground, &at, wanted, pad_px);
    let mut net = Net {
        ground,
        terrain,
        at: at.clone(),
        circle,
        grid,
        seats_in: seats_in.clone(),
        links: BTreeMap::new(),
        next: BTreeMap::new(),
        cells: HashSet::new(),
        trodden: HashSet::new(),
        made: Vec::new(),
        towns: n,
        corridor: HashSet::new(),
    };
    let land = lands(ground, &at, wanted);
    let room = |a: usize, b: usize| boxed(at[a], at[b], Net::margin(at[a], at[b], true) + 2.0 * STEP);

    // 1. The great roads of 1490, leg by leg along their lines, the shortest first (so the longer take to them where
    // they go the same way).
    let (mut legs, corridor) = great_legs(&net, seats, wanted, &land, great, town_scale);
    net.corridor = corridor;
    legs.sort_by(|x, y| gap(at[x.0], at[x.1]).total_cmp(&gap(at[y.0], at[y.1])).then(x.cmp(y)));
    in_rounds(
        &mut net,
        legs,
        |&(a, b)| room(a, b),
        |_, _| true,
        |net, &(a, b)| net.find(a, b, MAESTRA, None),
        |net, &(a, b), path| net.make(&path, a, b, MAESTRA),
    );

    // 2. Every town to its neighbours on the same land (Gabriel's rule over all the towns), the nearest first, unless
    // the roads made already join them nearly as short.
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for a in (0..n).filter(|k| wanted[*k] && land[*k].is_some()) {
        for b in net.around(at[a], neighbors) {
            if b <= a || !wanted[b] || land[b] != land[a] {
                continue;
            }
            let span2 = gap(at[a], at[b]);
            let mid = lerp(at[a], at[b], 0.5);
            let between = net
                .around(mid, 0.5 * span2.sqrt())
                .into_iter()
                .any(|x| x != a && x != b && gap(at[a], at[x]) + gap(at[x], at[b]) < span2);
            if !between {
                pairs.push((span2.sqrt(), a, b));
            }
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    in_rounds(
        &mut net,
        pairs,
        |&(_, a, b)| room(a, b),
        |net, &(span, a, b)| !net.joined(a, b, ALREADY * span),
        |net, &(_, a, b)| net.find(a, b, STRADA, None),
        |net, &(_, a, b), path| net.make(&path, a, b, STRADA),
    );
    // Every town the land joins to others leaves by two ways at least: from one with fewer, a road to the nearest town
    // it is not joined to, leaving by another way.
    for k in (0..n).filter(|k| wanted[*k] && land[*k].is_some()) {
        let mut ways = net.ways_out(k);
        if ways.len() >= 2 {
            continue;
        }
        let mut others: Vec<usize> = net
            .around(at[k], neighbors)
            .into_iter()
            .filter(|&j| j != k && land[j] == land[k])
            .filter(|&j| !net.made.iter().any(|m| m.ends == [k, j] || m.ends == [j, k]))
            .collect();
        others.sort_by(|x, y| gap(at[*x], at[k]).total_cmp(&gap(at[*y], at[k])).then(x.cmp(y)));
        for j in others.into_iter().take(6) {
            if ways.len() >= 2 {
                break;
            }
            let Some(mut path) = net.find(k, j, STRADA, Some((k, &ways))) else { continue };
            // Found from `k`'s side, made from the lesser town's, as the rest are.
            let (a, b) = if k < j { (k, j) } else { (j, k) };
            if a != k {
                path.reverse();
            }
            net.make(&path, a, b, STRADA);
            ways = net.ways_out(k);
        }
    }

    // A town no road reaches yet (behind a ridge the land makes dear) has its road to the nearest town however hard
    // the climb.
    for k in (0..n).filter(|k| wanted[*k] && land[*k].is_some()) {
        if net.next.contains_key(&Node::Seat(k)) {
            continue;
        }
        let mut others: Vec<usize> =
            net.around(at[k], neighbors).into_iter().filter(|&j| j != k && land[j] == land[k]).collect();
        others.sort_by(|x, y| gap(at[*x], at[k]).total_cmp(&gap(at[*y], at[k])).then(x.cmp(y)));
        for j in others.into_iter().take(4) {
            let Some(mut path) =
                net.search(at[k], at[j], Some([k, j]), ALONE_DEAREST, None, STRADA).filter(|p| p.len() >= 3)
            else {
                continue;
            };
            let (a, b) = if k < j { (k, j) } else { (j, k) };
            if a != k {
                path.reverse();
            }
            net.make(&path, a, b, STRADA);
            break;
        }
    }

    // 3. The villages' lanes.
    let local: Vec<P2> = villages.iter().map(|p| ground.local(*p)).collect();
    let status = lanes(&mut net, &local, wanted, &land);

    let mut out = drawn_net(&net, built, circles);
    out.villages = status;
    out
}

/// The lanes (vie vicinali) to the villages of 1490 (`villages`, in the net's units), so that the ways cover the land
/// as a net (the user, 21 November: "The roads must cover the entire world like a net ... very tiny paths are enough to
/// connect a house to others or to a larger road ... roads also can be forked"): each village joined to its neighbours
/// among the villages and the towns (Gabriel's rule), the nearest first, unless the ways made already join them within
/// a detour of `ALREADY` (the relative neighbourhood graph: no third place nearer both); a lane toward a town ends where
/// it meets the roads into it. A village still alone is joined to
/// the nearest way; a group of villages no way joins to a town, from its village nearest a way that does. A lane finds
/// its way as a road does, taking to the roads where it goes their way (so it forks off a road and joins another), and
/// comes into a town's circle only along a road. What became of each village (`VILLAGE_*`).
fn lanes(net: &mut Net, villages: &[P2], wanted: &[bool], land: &[Option<u32>]) -> Vec<u8> {
    let ground = net.ground;
    let n = net.towns;
    let mut status = vec![VILLAGE_CUT_OFF; villages.len()];
    let towns: Vec<usize> = (0..n).filter(|k| wanted[*k] && land[*k].is_some()).collect();
    if towns.is_empty() {
        return vec![VILLAGE_OUTSIDE; villages.len()];
    }
    let widest = net.circle[..n].iter().copied().fold(0.0, f32::max);
    let mut spots: Vec<usize> = Vec::new();
    for (v, p) in villages.iter().enumerate() {
        if ground.shore(*p) < 0.06 {
            status[v] = VILLAGE_ON_WATER;
        } else if net.around(*p, widest).iter().any(|&k| length(sub(*p, net.at[k])) < net.circle[k]) {
            status[v] = VILLAGE_IN_TOWN;
        } else if net.around(*p, VILLAGES_REACH).is_empty() {
            status[v] = VILLAGE_OUTSIDE;
        } else {
            spots.push(v);
        }
    }
    // The villages are places of the net after the towns (`Node::Seat(n + v)`), with no circle.
    net.at.extend(villages.iter().copied());
    net.circle.extend(std::iter::repeat_n(0.0, villages.len()));
    let count = spots.len();
    let places: Vec<P2> = spots.iter().map(|v| villages[*v]).chain(towns.iter().map(|k| net.at[*k])).collect();
    let place = |x: usize| places[x];
    let node = |x: usize| if x < count { Node::Seat(n + spots[x]) } else { Node::Seat(towns[x - count]) };
    let village_land = lands(ground, &places[..count], &vec![true; count]);
    let land_of = |x: usize| if x < count { village_land[x] } else { land[towns[x - count]] };
    let grid = |v: f32| (v / LANE_LONGEST).floor() as i32;
    let mut index: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (x, p) in places.iter().enumerate() {
        index.entry((grid(p[0]), grid(p[1]))).or_default().push(x);
    }
    let near = |p: P2, r: f32| -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for i in grid(p[0] - r)..=grid(p[0] + r) {
            for j in grid(p[1] - r)..=grid(p[1] + r) {
                out.extend(index.get(&(i, j)).into_iter().flatten().filter(|x| length(sub(places[**x], p)) <= r));
            }
        }
        out.sort_unstable();
        out
    };
    let gap = |a: P2, b: P2| dot(sub(a, b), sub(a, b));
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for a in 0..count {
        for b in near(place(a), LANE_LONGEST) {
            if b == a || land_of(b) != land_of(a) || (b < count && b < a) {
                continue;
            }
            // (The relative neighbourhood: no other place nearer both than they are to each other, so a village has its
            // two or three lanes, not a wheel of them.)
            let span2 = gap(place(a), place(b));
            let between = near(place(a), span2.sqrt())
                .into_iter()
                .any(|x| x != a && x != b && gap(place(a), place(x)) < span2 && gap(place(x), place(b)) < span2);
            if !between {
                pairs.push((span2.sqrt(), a, b));
            }
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    // A lane from place `a` along `path`: to place `b`, or, toward a town, as far as the road it meets.
    let lay_lane = |net: &mut Net, a: usize, b: Option<usize>, path: Vec<P2>| {
        let mut nodes = vec![node(a)];
        match b {
            Some(b) if b < count => {
                nodes.extend(path[1..path.len() - 1].iter().map(|p| cell(tread(*p))));
                nodes.push(node(b));
            }
            _ => {
                let end = path.windows(2).position(|w| net.worn(w[0], w[1])).map_or(path.len(), |k| k + 1);
                nodes.extend(path[1..end].iter().map(|p| cell(tread(*p))));
            }
        }
        nodes.dedup();
        if nodes.len() >= 2 {
            net.tread_nodes(nodes, [usize::MAX; 2], VICINALE);
        }
    };
    // Laid in rounds: each takes the pairs next in order whose ground no earlier pair of the round shares (so a lane
    // sees every lane laid before it near it, as if laid one by one), finds their ways all at once, and makes them in
    // order.
    in_rounds(
        net,
        pairs.into_iter().map(|(span, a, b)| (a, b, ALREADY * span)).collect(),
        |&(a, b, _)| boxed(place(a), place(b), Net::margin(place(a), place(b), false) + 2.0 * STEP),
        |net, &(a, b, limit)| !net.joins(node(a), node(b), limit),
        |net, &(a, b, _)| net.search(place(a), place(b), None, DEAREST[VICINALE as usize], None, VICINALE),
        |net, &(a, b, _), path| lay_lane(net, a, Some(b), path),
    );
    // What the towns reach over the ways made.
    let reached = |net: &Net| -> HashSet<Node> {
        let mut seen: HashSet<Node> = towns.iter().map(|k| Node::Seat(*k)).collect();
        let mut stack: Vec<Node> = seen.iter().copied().collect();
        while let Some(x) = stack.pop() {
            for y in net.next.get(&x).into_iter().flatten() {
                if seen.insert(*y) {
                    stack.push(*y);
                }
            }
        }
        seen
    };
    // A village alone, or in a group no way joins to a town: from the one of them nearest a way the towns reach to
    // that way, if the land lets a lane go there (six times over, nearest first, as the ways made grow; a village whose lane was not found gives way to the next of
    // its group).
    let mut tried: HashSet<usize> = HashSet::new();
    for _ in 0..6 {
        let seen = reached(net);
        // The groups of villages the towns don't reach, each by the ways among them.
        let mut group: HashMap<Node, usize> = HashMap::new();
        for x in 0..count {
            if seen.contains(&node(x)) || group.contains_key(&node(x)) {
                continue;
            }
            let id = x;
            group.insert(node(x), id);
            let mut stack = vec![node(x)];
            while let Some(a) = stack.pop() {
                for b in net.next.get(&a).into_iter().flatten() {
                    if !group.contains_key(b) {
                        group.insert(*b, id);
                        stack.push(*b);
                    }
                }
            }
        }
        let mut nearest: BTreeMap<usize, (f32, usize, P2)> = BTreeMap::new();
        for x in (0..count).filter(|x| !tried.contains(x)) {
            let Some(&id) = group.get(&node(x)) else { continue };
            let p = place(x);
            let (ci, cj) = tread(p);
            let r = (ALONE_REACH / STEP).ceil() as i32;
            let mut best: Option<(f32, Cell)> = None;
            for i in ci - r..=ci + r {
                for j in cj - r..=cj + r {
                    if seen.contains(&cell((i, j))) {
                        let d = length(sub(net.place(cell((i, j))), p));
                        if d <= ALONE_REACH && best.is_none_or(|(b, c)| d < b || (d == b && (i, j) < c)) {
                            best = Some((d, (i, j)));
                        }
                    }
                }
            }
            if let Some((d, c)) = best
                && nearest.get(&id).is_none_or(|(b, _, _)| d < *b)
            {
                nearest.insert(id, (d, x, net.place(cell(c))));
            }
        }
        let mut pending: Vec<(f32, usize, P2)> = nearest.into_values().collect();
        tried.extend(pending.iter().map(|(_, x, _)| *x));
        if pending.is_empty() {
            break;
        }
        pending.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        in_rounds(
            net,
            pending,
            |&(_, x, to)| boxed(place(x), to, Net::margin(place(x), to, false) + 2.0 * STEP),
            |_, _| true,
            |net, &(_, x, to)| net.search(place(x), to, None, ALONE_DEAREST, None, VICINALE),
            |net, &(_, x, _), path| lay_lane(net, x, None, path),
        );
    }
    // A lane that ends in nothing (a cell joined but once, the land about it cut off by water or a slope) is taken up,
    // back to where it leaves another way; a village is never nothing.
    loop {
        let dead: Vec<(Node, Node)> = net
            .next
            .iter()
            .filter(|(node, next)| matches!(node, Node::Cell(..)) && next.len() == 1)
            .map(|(node, next)| (*node, next[0]))
            .filter(|(node, other)| net.links[&link(*node, *other)] == VICINALE)
            .collect();
        if dead.is_empty() {
            break;
        }
        for (node, other) in dead {
            net.links.remove(&link(node, other));
            net.next.remove(&node);
            if let Some(next) = net.next.get_mut(&other) {
                next.retain(|x| *x != node);
            }
        }
    }
    let seen = reached(net);
    for x in 0..count {
        status[spots[x]] = if seen.contains(&node(x)) { VILLAGE_JOINED } else { VILLAGE_CUT_OFF };
    }
    status
}

/// The cheapest way on the lattice (the net's: a cell every `STEP`, as `Net::place` has them) from `from` to `to` by
/// `cost` (what going from one point to the next costs a unit of its length: at least `least`; `None` where no way
/// can go), if one costs no more than `cap`, looking no further than `margin` beyond the two: exact (A*, its estimate
/// `least` a unit of the straight way left, which no way undercuts). Its first and last points are `from` and `to`,
/// those between on the lattice.
#[cfg(test)]
fn least_way(
    from: P2,
    to: P2,
    bounds: (f32, f32, f32),
    cost: impl Fn(P2, P2) -> Option<f32>,
) -> Option<(Vec<P2>, f32)> {
    least_way_with(from, to, bounds, cost, |_| 0.0)
}

/// `least_way` with an extra admissible lower-bound heuristic `extra_left(p)` (e.g. vertical climb remaining).
fn least_way_with(
    from: P2,
    to: P2,
    (least, cap, margin): (f32, f32, f32),
    cost: impl Fn(P2, P2) -> Option<f32>,
    extra_left: impl Fn(P2) -> f32,
) -> Option<(Vec<P2>, f32)> {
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
    let lattice = |v: f32| (v / STEP).floor() as i32;
    let (i0, j0) = (lattice(from[0].min(to[0]) - margin), lattice(from[1].min(to[1]) - margin));
    let wide = lattice(from[0].max(to[0]) + margin) - i0 + 2;
    let high = lattice(from[1].max(to[1]) + margin) - j0 + 2;
    let point = |k: usize| [(i0 + k as i32 % wide) as f32 * STEP, (j0 + k as i32 / wide) as f32 * STEP];
    let index = |(i, j): Cell| ((j - j0).clamp(0, high - 1) * wide + (i - i0).clamp(0, wide - 1)) as usize;
    let start = index(tread(from));
    let goal = index(tread(to));
    // A town on the shore may stand on a water pixel whose cell cannot be entered: allow ending on its ring only if
    // the final hop `p -> to` is legal or `to` itself is unenterable.
    let to_pt = point(goal);
    let to_blocked = cost(to_pt, to).is_none();
    // It ends at the first cell within a step and a half of `to`: the estimate is the straight way to that ring plus
    // any admissible extra lower bound.
    let left = |p: P2| least * (length(sub(to, p)) - 1.5 * STEP).max(0.0) + extra_left(p);
    let mut best = vec![f32::MAX; (wide * high) as usize];
    let mut came = vec![usize::MAX; best.len()];
    let mut open = BinaryHeap::new();
    best[start] = 0.0;
    open.push(Reverse((left(point(start)).to_bits(), start)));
    let mut end = None;
    while let Some(Reverse((f, k))) = open.pop() {
        let p = point(k);
        let g = best[k];
        if f32::from_bits(f) > g + left(p) + 1e-4 {
            continue;
        }
        if length(sub(to, p)) < 1.5 * STEP && (k == goal || to_blocked || cost(p, to).is_some()) {
            end = Some(k);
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
            let run = length(sub(q, p));
            // No cheaper than `least` a unit: if that is no better, what it costs is not looked at.
            if g + run * least >= best[n] {
                continue;
            }
            let Some(c) = cost(p, q) else { continue };
            let further = g + run * c;
            let estimate = further + left(q);
            if further < best[n] && estimate <= cap {
                best[n] = further;
                came[n] = k;
                open.push(Reverse((estimate.to_bits(), n)));
            }
        }
    }
    let end = end?;
    let mut path = Vec::new();
    let mut k = end;
    while k != usize::MAX {
        path.push(point(k));
        k = came[k];
    }
    path.reverse();
    path[0] = from;
    // Onto `to` from its own cell, or from the cell it stopped at beside it.
    let last = path.len() - 1;
    if tread(path[last]) == tread(to) && last > 0 {
        path[last] = to;
    } else {
        path.push(to);
    }
    Some((path, best[end]))
}

/// The box about `p` and `q`, `r` wider each way: [low x, low y, high x, high y].
fn boxed(p: P2, q: P2, r: f32) -> [f32; 4] {
    [p[0].min(q[0]) - r, p[1].min(q[1]) - r, p[0].max(q[0]) + r, p[1].max(q[1]) + r]
}

/// Lays the ways `pending` in their order as if one by one, but in rounds found all at once: each round takes the
/// next whose ground (`room`: the box its search looks in) no earlier one still pending shares, so each sees every
/// way laid before it near it; of those, the ones still `wanted` are found (`search`) on threads of their own, and
/// made (`make`) in order. The same every time.
fn in_rounds<T: Copy + Sync>(
    net: &mut Net,
    mut pending: Vec<T>,
    room: impl Fn(&T) -> [f32; 4],
    wanted: impl Fn(&Net, &T) -> bool,
    search: impl Fn(&Net, &T) -> Option<Vec<P2>> + Sync,
    mut make: impl FnMut(&mut Net, &T, Vec<P2>),
) {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let meet = |x: &[f32; 4], y: &[f32; 4]| x[0] < y[2] && y[0] < x[2] && x[1] < y[3] && y[1] < x[3];
    while !pending.is_empty() {
        let mut seen: Vec<[f32; 4]> = Vec::new();
        let mut round: Vec<usize> = Vec::new();
        for (k, item) in pending.iter().enumerate().take(768) {
            let r = room(item);
            if seen.iter().all(|s| !meet(s, &r)) {
                round.push(k);
            }
            seen.push(r);
            if round.len() >= 8 * threads {
                break;
            }
        }
        let chosen: Vec<T> = round.iter().map(|&k| pending[k]).filter(|item| wanted(net, item)).collect();
        let found: Vec<Option<Vec<P2>>> = {
            let net = &*net;
            let search = &search;
            let chunk = chosen.len().div_ceil(threads).max(1);
            std::thread::scope(|scope| {
                let parts: Vec<_> = chosen
                    .chunks(chunk)
                    .map(|part| scope.spawn(move || part.iter().map(|item| search(net, item)).collect::<Vec<_>>()))
                    .collect();
                parts.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
            })
        };
        for (item, path) in chosen.iter().zip(found) {
            if let Some(path) = path {
                make(net, item, path);
            }
        }
        let taken: HashSet<usize> = round.into_iter().collect();
        pending = pending.into_iter().enumerate().filter(|(k, _)| !taken.contains(k)).map(|(_, x)| x).collect();
    }
}

/// The net as it is drawn (see the module's doc): its strokes, eased and wandering, the branches set on the roads they
/// leave; each road's line pieced from them; the stretches outside the circles of the seats `built`.
fn drawn_net(net: &Net, built: &[bool], circles: Vec<f32>) -> Network {
    let ground = net.ground;
    // At each junction the straightest two links of the same rank go on through it; at a town every road ends.
    let mut through: HashMap<(Node, Node), Node> = HashMap::new();
    let way = |node: Node, x: Node| unit(sub(net.place(x), net.place(node)));
    for (&node, next) in &net.next {
        if matches!(node, Node::Seat(_)) || next.len() < 2 {
            continue;
        }
        // (Two ways that leave a junction the same way are no road going on through it: strung together they would
        // turn back on themselves, a hairpin in the fields.)
        if next.len() == 2 && -dot(way(node, next[0]), way(node, next[1])) >= -0.3 {
            through.insert((node, next[0]), next[1]);
            through.insert((node, next[1]), next[0]);
            continue;
        }
        if next.len() == 2 {
            continue;
        }
        let rank = |x: Node| net.links[&link(node, x)];
        let way = |x: Node| way(node, x);
        let mut pairs: Vec<(u8, f32, usize, usize)> = Vec::new();
        for i in 0..next.len() {
            for j in i + 1..next.len() {
                let straight = -dot(way(next[i]), way(next[j]));
                if rank(next[i]) == rank(next[j]) && straight > 0.3 {
                    pairs.push((rank(next[i]), straight, i, j));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
        let mut used = vec![false; next.len()];
        for (_, _, i, j) in pairs {
            if !used[i] && !used[j] {
                (used[i], used[j]) = (true, true);
                through.insert((node, next[i]), next[j]);
                through.insert((node, next[j]), next[i]);
            }
        }
    }
    // The strokes: each link once, strung on through the junctions.
    let mut strokes: Vec<Vec<Node>> = Vec::new();
    let mut stroke_of: HashMap<(Node, Node), (usize, usize)> = HashMap::new();
    for &(u, v) in net.links.keys() {
        if stroke_of.contains_key(&(u, v)) {
            continue;
        }
        let mut seen: HashSet<(Node, Node)> = HashSet::from([(u, v)]);
        let mut ahead = vec![u, v];
        while let Some(&to) = through.get(&(ahead[ahead.len() - 1], ahead[ahead.len() - 2])) {
            if !seen.insert(link(ahead[ahead.len() - 1], to)) {
                break;
            }
            ahead.push(to);
        }
        let mut behind = Vec::new();
        let (mut from, mut here) = (v, u);
        while let Some(&to) = through.get(&(here, from)) {
            if !seen.insert(link(here, to)) {
                break;
            }
            behind.push(to);
            (from, here) = (here, to);
        }
        behind.reverse();
        let nodes: Vec<Node> = behind.into_iter().chain(ahead).collect();
        for (k, pair) in nodes.windows(2).enumerate() {
            stroke_of.insert(link(pair[0], pair[1]), (strokes.len(), k));
        }
        strokes.push(nodes);
    }
    let ranks: Vec<u8> = strokes.iter().map(|s| net.links[&link(s[0], s[1])]).collect();
    let widest = net.circle.iter().copied().fold(0.0, f32::max);
    let towns_of = |_: &[Node]| -> usize { net.towns };
    // Each stroke: refined on a fine lattice along steep climbs so switchbacks (tornanti) can form; eased and
    // wandering over level ground, never into the water, a town it passes by, or steeper than allowed; square over
    // the rivers to its bridges. Built in parallel across strokes, in deterministic order.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let mut curves: Vec<Vec<P2>> = if strokes.len() < 16 {
        strokes
            .iter()
            .zip(&ranks)
            .map(|(nodes, &rank)| build_curve(net, nodes, rank, widest, towns_of(nodes)))
            .collect()
    } else {
        let chunk = strokes.len().div_ceil(threads).max(1);
        std::thread::scope(|scope| {
            let parts: Vec<_> = strokes
                .chunks(chunk)
                .zip(ranks.chunks(chunk))
                .map(|(st, rk)| {
                    scope.spawn(move || {
                        st.iter()
                            .zip(rk)
                            .map(|(nodes, &rank)| build_curve(net, nodes, rank, widest, towns_of(nodes)))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            parts.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        })
    };
    // Where each node of a stroke lies on its curve: the nearest point, in order along it.
    let marks: Vec<Vec<usize>> = strokes
        .iter()
        .zip(&curves)
        .map(|(nodes, curve)| {
            let mut out = Vec::with_capacity(nodes.len());
            let mut from = 0;
            for (i, node) in nodes.iter().enumerate() {
                if i == 0 || i == nodes.len() - 1 {
                    out.push(if i == 0 { 0 } else { curve.len() - 1 });
                    continue;
                }
                let p = net.place(*node);
                let mut best = (f32::MAX, from);
                for (k, q) in curve.iter().enumerate().skip(from) {
                    let d = length(sub(*q, p));
                    if d < best.0 {
                        best = (d, k);
                    } else if d > best.0 + 6.0 * STEP {
                        break;
                    }
                }
                from = best.1;
                out.push(best.1);
            }
            out
        })
        .collect();
    // A junction lies where the best road through it passes; each branch's end is set there, bending to it over its
    // last stretch.
    let mut order: Vec<usize> = (0..strokes.len()).collect();
    order.sort_by(|a, b| ranks[*a].cmp(&ranks[*b]).then(strokes[*b].len().cmp(&strokes[*a].len())).then(a.cmp(b)));
    let mut fixed: HashMap<Node, P2> = HashMap::new();
    let mut fixed_on: HashMap<Node, (usize, usize)> = HashMap::new();
    for &s in &order {
        for (i, node) in strokes[s].iter().enumerate().take(strokes[s].len() - 1).skip(1) {
            if net.next[node].len() >= 3 && !fixed.contains_key(node) {
                fixed.insert(*node, curves[s][marks[s][i]]);
                fixed_on.insert(*node, (s, marks[s][i]));
            }
        }
    }
    for s in 0..strokes.len() {
        for first in [true, false] {
            let node = if first { strokes[s][0] } else { strokes[s][strokes[s].len() - 1] };
            let Some(&to) = fixed.get(&node) else { continue };
            let curve = &mut curves[s];
            let count = curve.len();
            let end = if first { curve[0] } else { curve[count - 1] };
            let shift = sub(to, end);
            if length(shift) < 1e-6 {
                continue;
            }
            // (Its other end stays where it is: a short branch bends all along, never off the place it leads to.)
            let total: f32 = curve.windows(2).map(|w| length(sub(w[1], w[0]))).sum();
            let mut gone = 0.0;
            for step in 0..count {
                let k = if first { step } else { count - 1 - step };
                if step > 0 {
                    let before = if first { k - 1 } else { k + 1 };
                    gone += length(sub(curve[k], curve[before]));
                }
                let w = (1.0 - smoothstep(0.0, MEET, gone)) * smoothstep(0.0, total.min(MEET), total - gone);
                if w <= 0.0 {
                    break;
                }
                let moved = [curve[k][0] + shift[0] * w, curve[k][1] + shift[1] * w];
                // (Never into the water: a point the bend would set in it stays where it was.)
                if ground.shore(moved) > 0.05 || ground.shore(moved) >= ground.shore(curve[k]) {
                    curve[k] = moved;
                }
            }
        }
    }
    // (A stroke the junction lies on may itself have bent to a junction near its end: each branch's end is set where
    // the junction lies now, so the two meet.)
    for s in 0..strokes.len() {
        for first in [true, false] {
            let node = if first { strokes[s][0] } else { strokes[s][strokes[s].len() - 1] };
            let Some(&(t, k)) = fixed_on.get(&node) else { continue };
            let to = curves[t][k];
            let count = curves[s].len();
            curves[s][if first { 0 } else { count - 1 }] = to;
        }
    }
    // Each road's line, pieced from the strokes it goes along.
    let roads: Vec<Road> = net
        .made
        .iter()
        .filter(|m| m.ends[0] != usize::MAX)
        .map(|m| {
            let mut line: Vec<P2> = Vec::new();
            let mut k = 0;
            while k + 1 < m.nodes.len() {
                let (s, i) = stroke_of[&link(m.nodes[k], m.nodes[k + 1])];
                let forward = strokes[s][i] == m.nodes[k];
                let mut j = k + 1;
                while j + 1 < m.nodes.len() {
                    let (t, e) = stroke_of[&link(m.nodes[j], m.nodes[j + 1])];
                    // On along the same stroke, the next link of it (a stroke that closes on itself is taken up anew
                    // where it meets its start).
                    let next = if forward { Some(i + (j - k)) } else { i.checked_sub(j - k) };
                    if t != s || (strokes[t][e] == m.nodes[j]) != forward || Some(e) != next {
                        break;
                    }
                    j += 1;
                }
                let (from, to) = if forward { (i, i + (j - k)) } else { (i + 1, i + 1 - (j - k)) };
                let (a, b) = (marks[s][from], marks[s][to]);
                let piece: Vec<P2> =
                    if a <= b { curves[s][a..=b].to_vec() } else { curves[s][b..=a].iter().rev().copied().collect() };
                for p in piece {
                    if line.last().is_none_or(|q| length(sub(*q, p)) > 1e-5) {
                        line.push(p);
                    }
                }
                k = j;
            }
            Road {
                points: line.iter().map(|p| ground.real(*p)).collect(),
                ends: [Some(m.ends[0]), Some(m.ends[1])],
                rank: m.rank,
                leads: [Some(m.leads[0]), Some(m.leads[1])],
            }
        })
        .collect();
    // As drawn: each stroke outside the circles of the towns that are built (they draw their own streets there), and
    // apart what lies within each, from the last point before it to the first after.
    let real = |points: &[P2]| -> Vec<[f32; 2]> { points.iter().map(|q| ground.real(*q)).collect() };
    let mut drawn: Vec<Stretch> = Vec::new();
    let mut inner: Vec<(usize, Stretch)> = Vec::new();
    for (curve, &rank) in curves.iter().zip(&ranks) {
        let mut piece: Vec<P2> = Vec::new();
        let mut within: Option<(usize, Vec<P2>)> = None;
        // Where the curve is within a town's circle; a run of it that only grazes the circle's rim (its course eased
        // a little over it, the town not one of its ends) stays the net's to draw, or the road would stop short on
        // both sides of the rim, its ends in the fields.
        let inside: Vec<Option<usize>> = curve
            .iter()
            .map(|p| {
                net.around(*p, widest).into_iter().find(|&k| built[k] && length(sub(*p, net.at[k])) < net.circle[k])
            })
            .collect();
        let mut hosts: Vec<Option<usize>> = inside.clone();
        let mut i = 0;
        while i < curve.len() {
            let Some(k) = inside[i] else {
                i += 1;
                continue;
            };
            let mut j = i;
            while j + 1 < curve.len() && inside[j + 1] == Some(k) {
                j += 1;
            }
            let ends_here = i == 0 || j == curve.len() - 1;
            let deepest = (i..=j).map(|x| length(sub(curve[x], net.at[k]))).fold(f32::MAX, f32::min);
            if !ends_here && deepest > 0.8 * net.circle[k] {
                hosts[i..=j].iter_mut().for_each(|h| *h = None);
            }
            i = j + 1;
        }
        // (And one that steps out over the rim and back into the same town is the town's all along: left to the net,
        // that bit would lie alone in the fields once the town is built.)
        let mut i = 0;
        while i < curve.len() {
            if hosts[i].is_some() {
                i += 1;
                continue;
            }
            let mut j = i;
            while j + 1 < curve.len() && hosts[j + 1].is_none() {
                j += 1;
            }
            if i > 0
                && j + 1 < curve.len()
                && let (Some(a), Some(b)) = (hosts[i - 1], hosts[j + 1])
                && a == b
                && (i..=j).all(|x| length(sub(curve[x], net.at[a])) < 1.6 * net.circle[a])
            {
                hosts[i..=j].iter_mut().for_each(|h| *h = Some(a));
            }
            i = j + 1;
        }
        for (p, &host) in curve.iter().zip(&hosts) {
            match host {
                Some(k) => {
                    if within.as_ref().is_some_and(|(at, _)| *at != k)
                        && let Some((at, points)) = within.take()
                    {
                        inner.push((at, Stretch { points: real(&points), rank }));
                    }
                    let (_, points) = within.get_or_insert_with(|| (k, piece.last().copied().into_iter().collect()));
                    points.push(*p);
                    if piece.len() >= 2 {
                        drawn.push(Stretch { points: real(&piece), rank });
                    }
                    piece.clear();
                }
                None => {
                    if let Some((at, mut points)) = within.take() {
                        points.push(*p);
                        inner.push((at, Stretch { points: real(&points), rank }));
                    }
                    piece.push(*p);
                }
            }
        }
        if let Some((at, points)) = within.take()
            && points.len() >= 2
        {
            inner.push((at, Stretch { points: real(&points), rank }));
        }
        if piece.len() >= 2 {
            drawn.push(Stretch { points: real(&piece), rank });
        }
    }
    inner.retain(|(_, stretch)| stretch.points.len() >= 2);
    Network { roads, drawn, inner, circles, villages: Vec::new() }
}

/// The grade from `a` to `b` on the ground as it is shaded (`Ground::heights`: its valleys and ridges), metres up a
/// metre along.
#[cfg(test)]
fn grade(ground: &Ground, a: P2, b: P2) -> f32 {
    let height = |p: P2| {
        let r = ground.real(p);
        ground.heights.surface_at(r[0], r[1])
    };
    (height(b) - height(a)).abs() / (length(sub(b, a)).max(1e-6) * ground.metres_a_unit(lerp(a, b, 0.5)))
}

/// `line` eased so that it never turns tighter than `reach` (times `gentle` there: 1 on level ground, less up a slope)
/// allows: each point the mean of those about it along the line (a Gaussian of that reach, less toward its ends, which
/// stay put), where `ok` takes the point moved (from where it was), else half way, else where it was. A bend wider
/// than the reach keeps its course, its corner rounded; zigzags narrower than it become one way through their middle
/// (`kept` gives back the hairpins a climb needs).
fn bent(line: &[P2], reach: f32, ok: impl Fn(P2, P2) -> bool, gentle: impl Fn(P2) -> f32) -> Vec<P2> {
    let mut along = vec![0.0; line.len()];
    for k in 1..line.len() {
        along[k] = along[k - 1] + length(sub(line[k], line[k - 1]));
    }
    let long = along.last().copied().unwrap_or(0.0);
    if line.len() < 3 || long < 0.12 {
        return line.to_vec();
    }
    // Evenly along it, fine enough to curve tight mountain hairpins smoothly (~0.025 units).
    let step = (0.25 * reach).min(0.025);
    let count = (long / step).ceil().max(2.0) as usize;
    let h = long / count as f32;
    let mut even = Vec::with_capacity(count + 1);
    let mut k = 0;
    for c in 0..=count {
        let s = c as f32 * h;
        while k + 2 < line.len() && along[k + 1] < s {
            k += 1;
        }
        let t = ((s - along[k]) / (along[k + 1] - along[k]).max(1e-9)).clamp(0.0, 1.0);
        even.push(lerp(line[k], line[k + 1], t));
    }
    even[count] = line[line.len() - 1];
    (0..=count)
        .map(|c| {
            let p = even[c];
            let s = c as f32 * h;
            let sigma = (reach * gentle(p)).min(s / 2.2).min((long - s) / 2.2);
            if sigma < 0.5 * h {
                return p;
            }
            let m = ((3.0 * sigma / h).ceil() as usize).min(c).min(count - c);
            let (mut sum, mut weight) = ([0.0, 0.0], 0.0);
            for (i, q) in even.iter().enumerate().take(c + m + 1).skip(c - m) {
                let d = (i as f32 - c as f32) * h;
                let w = (-0.5 * d * d / (sigma * sigma)).exp();
                sum = [sum[0] + w * q[0], sum[1] + w * q[1]];
                weight += w;
            }
            let q = [sum[0] / weight, sum[1] / weight];
            [q, lerp(p, q, 0.5)].into_iter().find(|q| ok(p, *q)).unwrap_or(p)
        })
        .collect()
}

/// Turns a stroke's coarse lattice nodes into a drawn curve: steep climbing stretches are refined on `FINE_STEP` with
/// heading-aware A* so switchbacks (tornanti) form where a road climbs a mountain face and nowhere on the plain; then
/// the whole spliced stroke is eased smoothly (wide bends on the plain, tight ~300 m hairpin radius on steep climbs,
/// zero sharp seams) and guarded by `kept` against exceeding `MAX_GRADE`.
fn build_curve(net: &Net, nodes: &[Node], rank: u8, widest: f32, towns: usize) -> Vec<P2> {
    let ground = net.ground;
    let terrain = &net.terrain;
    let points: Vec<P2> = nodes.iter().map(|node| net.place(*node)).collect();
    if points.len() < 3 {
        return squared(ground, &points);
    }

    // Pin endpoints, interior junctions, town circles and rivers so refinement never disturbs forks, gates or bridges.
    let protected: Vec<bool> = (0..nodes.len())
        .map(|i| {
            i == 0
                || i == nodes.len() - 1
                || net.next[&nodes[i]].len() >= 3
                || ground.river(points[i])
                || net
                    .around(points[i], widest + 0.25)
                    .into_iter()
                    .any(|k| k < towns && length(sub(points[i], net.at[k])) <= net.circle[k] + 0.25)
        })
        .collect();
    // Mark vertices on steep climbing stretches (terrain steeper than 4.5% or path climbing steeper than 4.2%).
    // On flat plains or gentle valley floors, nothing is marked and refinement is skipped entirely.
    let mut steep = vec![false; nodes.len()];
    for i in 0..nodes.len() {
        if protected[i] {
            continue;
        }
        let s = terrain.slope_at(ground, points[i]);
        let g_prev = if i > 0 { terrain.grade_fast(ground, points[i - 1], points[i]) } else { 0.0 };
        let g_next = if i + 1 < nodes.len() { terrain.grade_fast(ground, points[i], points[i + 1]) } else { 0.0 };
        if s > 0.045 || g_prev > 0.042 || g_next > 0.042 {
            steep[i] = true;
        }
    }
    // Collect maximal steep runs strictly within unpinned spans.
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut span_start = 0;
    while span_start + 1 < nodes.len() {
        let mut span_end = span_start + 1;
        while span_end < nodes.len() && !protected[span_end] {
            span_end += 1;
        }
        let mut i = span_start + 1;
        while i < span_end {
            if !steep[i] {
                i += 1;
                continue;
            }
            let s = i.saturating_sub(1).max(span_start);
            let mut j = i;
            while j < span_end {
                if steep[j] {
                    j += 1;
                } else if j + 1 < span_end && steep[j + 1] {
                    j += 2;
                } else if j + 2 < span_end && steep[j + 2] {
                    j += 3;
                } else {
                    break;
                }
            }
            let e = j.min(span_end);
            if e > s {
                let run_len: f32 = points[s..=e].windows(2).map(|w| length(sub(w[1], w[0]))).sum();
                if run_len >= 0.25 {
                    if let Some(last) = runs.last_mut()
                        && s <= last.1 + 1
                    {
                        last.1 = e;
                    } else {
                        runs.push((s, e));
                    }
                }
            }
            i = j + 1;
        }
        span_start = span_end;
    }

    // Build the raw spliced polyline: coarse `natural` on plain/gentle stretches, fine A* on steep climbs.
    let raw: Vec<P2> = if runs.is_empty() {
        natural(&points, 0.45 * STEP)
    } else {
        let mut spliced: Vec<P2> = Vec::new();
        let push_piece = |out: &mut Vec<P2>, piece: &[P2]| {
            for &p in piece {
                if out.last().is_none_or(|q| length(sub(*q, p)) > 1e-5) {
                    out.push(p);
                }
            }
        };
        let mut cur = 0;
        for (s, e) in runs {
            if s > cur {
                push_piece(&mut spliced, &natural(&points[cur..=s], 0.45 * STEP));
            }
            let mut cs = s;
            while cs < e {
                let mut ce = cs + 1;
                let mut acc = length(sub(points[ce], points[cs]));
                while ce < e && acc < 2.2 {
                    acc += length(sub(points[ce + 1], points[ce]));
                    ce += 1;
                }
                if let Some(fine) = refine_climb(net, &points[cs..=ce], widest, towns) {
                    push_piece(&mut spliced, &fine);
                } else {
                    push_piece(&mut spliced, &natural(&points[cs..=ce], 0.45 * STEP));
                }
                cs = ce;
            }
            cur = e;
        }
        if cur + 1 < points.len() {
            push_piece(&mut spliced, &natural(&points[cur..], 0.45 * STEP));
        }
        spliced
    };

    // (Where rounding a corner of the lattice's way would cut over the water, a point keeps to the way as found.)
    let raw: Vec<P2> = raw
        .into_iter()
        .map(|p| {
            if ground.shore(p) > 0.06 {
                return p;
            }
            let onto = points
                .windows(2)
                .map(|w| {
                    let ab = sub(w[1], w[0]);
                    let t = (dot(sub(p, w[0]), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
                    lerp(w[0], w[1], t)
                })
                .min_by(|a, b| length(sub(*a, p)).total_cmp(&length(sub(*b, p))))
                .unwrap_or(p);
            if ground.shore(onto) > ground.shore(p) { onto } else { p }
        })
        .collect();
    // Unified seamless easing over the whole stroke: full `BEND[rank]` on flat plain, smoothly narrowing to a
    // ~0.085-unit (~350 m) hairpin radius on mountain slopes so every tornante and splice seam is buttery smooth
    // without flattening switchbacks.
    let ok = |from: P2, to: P2| {
        ground.shore(to) > 0.1
            && net.around(to, widest).into_iter().all(|k| {
                k >= towns
                    || length(sub(to, net.at[k])) > net.circle[k]
                    || length(sub(from, net.at[k])) <= net.circle[k]
            })
    };
    let reach = BEND[rank as usize];
    let min_ratio = (0.085 / reach).min(0.65);
    let gentle = |p: P2| 1.0 - (1.0 - min_ratio) * smoothstep(SLOPE_LEVEL, SLOPE_STEEP, terrain.slope_at(ground, p));
    let eased = bent(&raw, reach, ok, gentle);
    let swing = |p: P2| {
        if ground.shore(p) < 0.3 || ground.river(p) {
            return 0.0;
        }
        let by_town = net
            .around(p, widest + 0.6)
            .into_iter()
            .filter(|&k| k < towns)
            .map(|k| smoothstep(net.circle[k], net.circle[k] + 0.6, length(sub(p, net.at[k]))))
            .fold(1.0, f32::min);
        let flat = 1.0 - smoothstep(0.03, SLOPE_STEEP, terrain.slope_at(ground, p));
        SWING[rank as usize] * flat * by_town
    };
    let wandered = wandering(&eased, (WAVE, SETTLE), 0x51ab_3e07, swing);
    let guarded = kept(&raw, &wandered, 0.14, |a, b| terrain.grade_fast(ground, a, b));
    squared(ground, &guarded)
}

/// Heading-aware exact A* on `FINE_STEP` inside a local corridor around a steep coarse stretch `coarse`: enforces
/// `MAX_GRADE`, prices pack-animal climbing and hairpin turns (`TURN_COST`), so natural switchbacks form where a slope
/// exceeds the critical climbing grade (~6%) and steady curves form where it does not.
fn refine_climb(net: &Net, coarse: &[P2], widest: f32, towns: usize) -> Option<Vec<P2>> {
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
    // Compass octant (0..8) for each of the 16 moves.
    const OCTANT: [u8; 16] = [0, 2, 4, 6, 1, 7, 3, 5, 0, 2, 2, 4, 4, 6, 6, 0];
    let from = coarse[0];
    let to = coarse[coarse.len() - 1];
    let ground = net.ground;
    let terrain = &net.terrain;
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in coarse {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    let pad = CORR_HALF + 2.0 * FINE_STEP;
    let lattice = |v: f32| (v / FINE_STEP).floor() as i32;
    let (i0, j0) = (lattice(lo[0] - pad), lattice(lo[1] - pad));
    let wide = lattice(hi[0] + pad) - i0 + 2;
    let high = lattice(hi[1] + pad) - j0 + 2;
    if wide <= 0 || high <= 0 || (wide as usize * high as usize) > 16_384 {
        return None;
    }
    let cells = (wide * high) as usize;
    let point = |c: usize| [(i0 + c as i32 % wide) as f32 * FINE_STEP, (j0 + c as i32 / wide) as f32 * FINE_STEP];
    let cell_of = |p: P2| {
        let i = ((p[0] / FINE_STEP).round() as i32 - i0).clamp(0, wide - 1);
        let j = ((p[1] / FINE_STEP).round() as i32 - j0).clamp(0, high - 1);
        (j * wide + i) as usize
    };
    let start_cell = cell_of(from);
    let goal_cell = cell_of(to);
    if start_cell == goal_cell {
        return Some(vec![from, to]);
    }
    // Nearby towns to keep out of.
    let mid = lerp(lo, hi, 0.5);
    let box_r = 0.5 * length(sub(hi, lo)) + pad + widest;
    let near: Vec<usize> = net.around(mid, box_r).into_iter().filter(|&k| k < towns).collect();

    // Precompute corridor distance, true DEM height (for hard MAX_GRADE) and visual spur/gully height (matching
    // terrain.gdshader's first-octave gullies) per fine cell.
    let mut corr_d = vec![f32::MAX; cells];
    let mut cell_h = vec![0.0f32; cells];
    let mut vis_h = vec![0.0f32; cells];
    let mut max_m_unit = 0.0f32;
    for c in 0..cells {
        let p = point(c);
        let d = away(coarse, p);
        if d > CORR_HALF && c != start_cell && c != goal_cell {
            continue;
        }
        let r = ground.real(p);
        let h = ground.heights.surface_at(r[0], r[1]);
        cell_h[c] = h;
        if c != start_cell
            && c != goal_cell
            && (h > HIGHEST
                || ground.shore(p) < 0.08
                || ground.river(p)
                || near.iter().any(|&k| length(sub(p, net.at[k])) < net.circle[k]))
        {
            continue;
        }
        corr_d[c] = d;
        vis_h[c] = h + gully_height(ground, r[0], r[1]);
        max_m_unit = max_m_unit.max(terrain.metres_a_unit(ground, p));
    }
    if corr_d[start_cell] == f32::MAX {
        corr_d[start_cell] = 0.0;
        let r = ground.real(point(start_cell));
        cell_h[start_cell] = ground.heights.surface_at(r[0], r[1]);
        vis_h[start_cell] = cell_h[start_cell] + gully_height(ground, r[0], r[1]);
    }
    if corr_d[goal_cell] == f32::MAX {
        corr_d[goal_cell] = 0.0;
        let r = ground.real(point(goal_cell));
        cell_h[goal_cell] = ground.heights.surface_at(r[0], r[1]);
        vis_h[goal_cell] = cell_h[goal_cell] + gully_height(ground, r[0], r[1]);
    }
    max_m_unit = max_m_unit.max(terrain.metres_a_unit(ground, from)).max(1.0);
    let goal_vis_h = vis_h[goal_cell];

    // Admissible heuristic: minimum ground cost (0.9) * flat distance left + linear vertical climb remaining.
    let left = |c: usize| {
        let p = point(c);
        let dist = length(sub(point(goal_cell), p));
        let dh = (goal_vis_h - vis_h[c]).abs();
        0.9 * dist + CLIMB_LINEAR * (dh / max_m_unit)
    };
    let coarse_len: f32 = coarse.windows(2).map(|w| length(sub(w[1], w[0]))).sum();
    let cap = (coarse_len * 26.0 + 16.0).max(left(start_cell) * 3.5);

    // 9 heading slots per cell: 0..8 compass octants, 8 = initial (no prior heading).
    let states = cells * 9;
    let mut best = vec![f32::MAX; states];
    let mut came = vec![u32::MAX; states];
    let mut open = BinaryHeap::new();
    let start_state = start_cell * 9 + 8;
    best[start_state] = 0.0;
    open.push(Reverse((left(start_cell).to_bits(), start_state as u32)));
    let mut end_state = None;
    let mut pops = 0usize;

    while let Some(Reverse((f, s))) = open.pop() {
        let s = s as usize;
        let c = s / 9;
        let dir = (s % 9) as u8;
        let g_cost = best[s];
        if f32::from_bits(f) > g_cost + left(c) + 1e-4 {
            continue;
        }
        pops += 1;
        if pops > 80_000 {
            return None;
        }
        if c == goal_cell {
            end_state = Some(s);
            break;
        }
        let p = point(c);
        let (i, j) = (c as i32 % wide, c as i32 / wide);
        for (mi, &(di, dj)) in MOVES.iter().enumerate() {
            let (ni, nj) = (i + di, j + dj);
            if ni < 0 || nj < 0 || ni >= wide || nj >= high {
                continue;
            }
            let nc = (nj * wide + ni) as usize;
            if corr_d[nc] == f32::MAX {
                continue;
            }
            let q = point(nc);
            let run = length(sub(q, p));
            let ndir = OCTANT[mi];
            let turn = if dir == 8 {
                0.0
            } else {
                let d_oct = (ndir as i32 - dir as i32).abs();
                let diff = d_oct.min(8 - d_oct);
                match diff {
                    0 => 0.0,
                    1 => 0.02,
                    2 => 0.10,
                    _ => TURN_COST,
                }
            };
            let ns = nc * 9 + ndir as usize;
            if g_cost + 0.9 * run + turn >= best[ns] {
                continue;
            }
            let m = lerp(p, q, 0.5);
            let m_unit = terrain.metres_a_unit(ground, m);
            let mut gr = (cell_h[nc] - cell_h[c]).abs() / (run * m_unit);
            if run > 1.25 * FINE_STEP {
                let rm = ground.real(m);
                let hm = ground.heights.surface_at(rm[0], rm[1]);
                let half = 0.5 * run * m_unit;
                gr = gr.max((hm - cell_h[c]).abs() / half).max((cell_h[nc] - hm).abs() / half);
            }
            if gr > MAX_GRADE {
                continue;
            }
            let gr_vis = ((vis_h[nc] - vis_h[c]).abs() / (run * m_unit)).max(gr);
            let pull = 0.35 * (corr_d[nc] / CORR_HALF).powi(2);
            let step_c = terrain.ground_cost(ground, m, false) + climb_effort(gr_vis) + pull;
            let further = g_cost + run * step_c + turn;
            let est = further + left(nc);
            if further < best[ns] && est <= cap {
                best[ns] = further;
                came[ns] = s as u32;
                open.push(Reverse((est.to_bits(), ns as u32)));
            }
        }
    }
    let mut s = end_state?;
    let mut path = Vec::new();
    while s != u32::MAX as usize {
        path.push(point(s / 9));
        s = came[s] as usize;
    }
    path.reverse();
    path[0] = from;
    if length(sub(*path.last().unwrap(), to)) < 0.5 * FINE_STEP && path.len() > 1 {
        *path.last_mut().unwrap() = to;
    } else {
        path.push(to);
    }
    Some(path)
}

/// `line` (eased and wandering from `found`, the way as the lattice found it) brought back toward `found` wherever it
/// climbs steeper (by `grade`) than allowed (`MAX_GRADE`, or past `EASY_PASS` steeper than `found` does there), over
/// `reach` about it: up a mountain the hairpins and the slant the climb needs stay, and a way is eased only where that
/// costs it nothing in steepness.
fn kept(found: &[P2], line: &[P2], reach: f32, grade: impl Fn(P2, P2) -> f32) -> Vec<P2> {
    if found.len() < 2 || line.len() < 3 {
        return line.to_vec();
    }
    // Each point's nearest on `found`, in order along it.
    let mut near = Vec::with_capacity(line.len());
    let mut from = 0;
    for p in line {
        let mut best = (f32::MAX, found[from], from);
        for k in from..found.len() - 1 {
            let (a, ab) = (found[k], sub(found[k + 1], found[k]));
            let t = (dot(sub(*p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
            let q = [a[0] + ab[0] * t, a[1] + ab[1] * t];
            let d = length(sub(*p, q));
            if d < best.0 {
                best = (d, q, k);
            } else if d > best.0 + 4.0 * STEP {
                break;
            }
        }
        from = best.2;
        near.push(best.1);
    }
    let last = line.len() - 1;
    near[0] = line[0];
    near[last] = line[last];
    let mut along = vec![0.0; line.len()];
    for k in 1..line.len() {
        along[k] = along[k - 1] + length(sub(line[k], line[k - 1]));
    }
    let mut keep = vec![1.0f32; line.len()];
    let mixed = |keep: &[f32]| -> Vec<P2> { (0..line.len()).map(|k| lerp(near[k], line[k], keep[k])).collect() };
    for _ in 0..8 {
        let out = mixed(&keep);
        let steep: Vec<usize> = (1..line.len())
            .filter(|&k| {
                let g = grade(out[k - 1], out[k]);
                let fg = grade(near[k - 1], near[k]);
                length(sub(out[k], out[k - 1])) > 1e-4
                    && ((g > 0.96 * MAX_GRADE && g > fg + 0.0005) || (g > 0.88 * MAX_GRADE && g > 1.06 * fg + 0.003))
            })
            .collect();
        if steep.is_empty() {
            return out;
        }
        for k in steep {
            let at = 0.5 * (along[k - 1] + along[k]);
            let (low, high) = (along.partition_point(|a| *a < at - reach), along.partition_point(|a| *a <= at + reach));
            for (j, w) in keep.iter_mut().enumerate().take(high).skip(low) {
                *w = w.min(smoothstep(0.45 * reach, reach, (along[j] - at).abs()));
            }
            keep[k - 1] = 0.0;
            keep[k] = 0.0;
        }
    }
    mixed(&keep)
}

/// The net as it is drawn on the ground (map pixels), each stretch as wide as the towns draw a way of its rank; towns
/// are drawn `town_scale` times their layout.
pub fn lay(ground: &Ground, drawn: &[Stretch], town_scale: f32) -> Geometry {
    let to_network = town_scale / ground.scale;
    let mut out = Geometry::default();
    for stretch in drawn {
        let line: Vec<P2> = stretch.points.iter().map(|p| ground.local(*p)).collect();
        lay_way(&mut out, &line, HALF_WIDE[stretch.rank as usize] * to_network, stretch.rank);
    }
    for p in &mut out.positions {
        let at = ground.real([p[0], p[2]]);
        (p[0], p[2]) = (at[0], at[1]);
    }
    for uv in &mut out.uvs {
        uv[0] *= ground.scale;
    }
    out
}

/// The great roads of 1490 in `godot/data/map/roads.bin` (after zstd; written by `npm run roads:build`, its format in
/// `scripts/roads/format.ts`): each named road of `data/map/roads-1490.json`, in its order, with every line of the
/// file that is part of it (Itiner-e's, and the courses drawn by hand where the source lacks one).
pub fn parse_great_roads(bytes: &[u8]) -> Result<Vec<GreatRoad>, String> {
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        let out = bytes.get(at..at + n).ok_or("the roads file is cut short")?;
        at += n;
        Ok(out)
    };
    if take(4)? != b"RD49" {
        return Err("not a roads file".into());
    }
    let version = take(1)?[0];
    if version != 2 {
        return Err(format!("roads format {version}, this reader knows 2"));
    }
    let named = take(1)?[0] as usize;
    let u16_of = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let u32_of = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let strings = u32_of(take(4)?) as usize;
    let mut names: Vec<String> = Vec::with_capacity(strings);
    for _ in 0..strings {
        let n = u16_of(take(2)?) as usize;
        names.push(String::from_utf8_lossy(take(n)?).into_owned());
    }
    let count = u32_of(take(4)?) as usize;
    let mut out: Vec<GreatRoad> = Vec::with_capacity(named);
    for _ in 0..named {
        let i = u16_of(take(2)?) as usize;
        out.push(GreatRoad { name: names.get(i).cloned().unwrap_or_default(), ..GreatRoad::default() });
    }
    for _ in 0..count {
        take(2 + 1 + 1)?;
        let b = take(8)?;
        let mask = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        let parts = u16_of(take(2)?) as usize;
        for _ in 0..parts {
            let n = u16_of(take(2)?) as usize;
            let raw = take(4 * n)?;
            if mask == 0 {
                continue;
            }
            let line: Vec<[f32; 2]> = raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| [u16_of(&c[0..2]) as f32 / 8.0, u16_of(&c[2..4]) as f32 / 8.0])
                .collect();
            for (k, road) in out.iter_mut().enumerate() {
                if mask >> k & 1 == 1 {
                    road.lines.push(line.clone());
                }
            }
        }
    }
    // Each road's course by its towns, from the hand-kept file the roads file was built from.
    let json: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/map/roads-1490.json")).map_err(|e| e.to_string())?;
    let miller = |d: f32| 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * d.to_radians()).tan().ln();
    let project = |lon: f32, lat: f32| {
        [(lon + 180.0) / 360.0 * 8192.0, (miller(84.0) - miller(lat)) * (8192.0 / std::f32::consts::TAU)]
    };
    for entry in json["roads"].as_array().into_iter().flatten() {
        let Some(road) = out.iter_mut().find(|r| entry["name"].as_str() == Some(r.name.as_str())) else { continue };
        for stop in entry["course"].as_array().into_iter().flatten() {
            if let (Some(lon), Some(lat)) = (stop["at"][0].as_f64(), stop["at"][1].as_f64()) {
                road.course.push(project(lon as f32, lat as f32));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{VICINALE, hash};
    use crate::heights::HeightField;

    const W: usize = 64;
    const H: usize = 64;

    /// A level map of county 1 where `dry` says there is land, the sea elsewhere (its coast field the distance to the
    /// shore, found the long way).
    fn map(dry: impl Fn(f32, f32) -> bool) -> (Vec<u8>, Vec<u8>, HeightField) {
        let land: Vec<bool> = (0..W * H).map(|i| dry((i % W) as f32 + 0.5, (i / W) as f32 + 0.5)).collect();
        let mut ids = Vec::new();
        let mut field = Vec::new();
        for i in 0..W * H {
            let (x, y) = ((i % W) as f32, (i / W) as f32);
            let nearest = (0..W * H)
                .filter(|j| land[*j] != land[i])
                .map(|j| (((j % W) as f32 - x).powi(2) + ((j / W) as f32 - y).powi(2)).sqrt())
                .fold(f32::MAX, f32::min);
            let d = if land[i] { nearest - 0.5 } else { 0.5 - nearest };
            ids.extend(u16::from(land[i]).to_le_bytes());
            field.push((128.0 + 8.0 * d.clamp(-15.0, 15.0)).round() as u8);
        }
        (ids, field, HeightField { width: W, height: H, cell: 1.0, metres: vec![40; W * H] })
    }

    fn ground(parts: &(Vec<u8>, Vec<u8>, HeightField)) -> Ground<'_> {
        Ground {
            width: W,
            height: H,
            ids: &parts.0,
            coast: &parts.1,
            zero: 128.0,
            steps: 8.0,
            heights: &parts.2,
            relief: &parts.2,
            anchor: [0.0, 0.0],
            scale: 1.3,
            wet: None,
        }
    }

    /// A made-up seat of `pop` people.
    fn seat(at: [f32; 2], pop: f32) -> Seat {
        Seat { at, size: crate::TownSize::like(pop, true), county: 1, is_seat: true }
    }

    /// How far each seat keeps its own streets on the map, as the bridge has towns drawn (0.37 their layout).
    fn circles(seats: &[Seat]) -> Vec<f32> {
        seats.iter().map(|s| reach(s.size.radius) * 0.37).collect()
    }

    fn joins(net: &Network, a: usize, b: usize) -> Option<u8> {
        net.roads.iter().find(|r| r.ends == [Some(a), Some(b)] || r.ends == [Some(b), Some(a)]).map(|r| r.rank)
    }

    /// The ways each seat's roads leave its circle by, each once.
    fn ways_out(net: &Network, seats: &[Seat], k: usize) -> usize {
        let circle = circles(seats)[k];
        let mut out: Vec<[f32; 2]> = Vec::new();
        for road in net.roads.iter().filter(|r| r.ends.contains(&Some(k))) {
            let points: Vec<[f32; 2]> =
                if road.ends[0] == Some(k) { road.points.clone() } else { road.points.iter().rev().copied().collect() };
            if let Some(p) = points.iter().find(|p| length(sub(**p, seats[k].at)) > circle) {
                let way = unit(sub(*p, seats[k].at));
                if out.iter().all(|w| dot(*w, way) < 0.82) {
                    out.push(way);
                }
            }
        }
        out.len()
    }

    #[test]
    fn great_roads_follow_their_lines_through_their_towns_and_every_town_its_neighbours_the_same_every_time() {
        let parts = map(|_, y| y < 40.0);
        let ground = ground(&parts);
        // A great road of 1490 from the first town by the third to the second, bending north to it; a fourth town south
        // of them all, off the line.
        let seats = [
            seat([10.0, 20.0], 30_000.0),
            seat([50.0, 20.0], 30_000.0),
            seat([30.0, 8.0], 10_000.0),
            seat([30.0, 30.0], 10_000.0),
        ];
        let great = [GreatRoad {
            name: "Via".into(),
            lines: vec![vec![[10.0, 20.0], [20.0, 13.0], [30.0, 8.0]], vec![[30.0, 8.0], [40.0, 13.0], [50.0, 20.0]]],
            course: Vec::new(),
        }];
        let net = network(&ground, &seats, &[true; 4], &[true; 4], 0.37, &[], &great);
        let roads = || net.roads.iter().map(|r| (r.ends, r.rank)).collect::<Vec<_>>();
        // The great road goes by the third town, not straight between the first two; none but along its line.
        assert_eq!(joins(&net, 0, 2), Some(MAESTRA), "{:?}", roads());
        assert_eq!(joins(&net, 2, 1), Some(MAESTRA), "{:?}", roads());
        assert_eq!(net.roads.iter().filter(|r| r.rank == MAESTRA).count(), 2, "{:?}", roads());
        // It keeps to its line where the land lets it.
        for r in net.roads.iter().filter(|r| r.rank == MAESTRA) {
            for p in &r.points {
                let off = great[0].lines.iter().map(|l| crate::city::away(l, *p)).fold(f32::MAX, f32::min);
                assert!(off < 0.8, "the great road strays {off} from its line at {p:?}");
            }
        }
        // The town off the line is joined to its neighbours by roads of its own.
        for k in [0, 1, 2] {
            assert!(joins(&net, 3, k).is_some(), "the town is not joined to town {k}: {:?}", roads());
        }
        // On the land, never through a town a road doesn't end at.
        let circle = circles(&seats);
        for road in &net.roads {
            for p in &road.points {
                assert!(ground.shore(ground.local(*p)) > 0.0, "a road goes into the sea at {p:?}");
                for (k, s) in seats.iter().enumerate().filter(|(k, _)| !road.ends.contains(&Some(*k))) {
                    assert!(length(sub(*p, s.at)) > 0.85 * circle[k], "a road goes through town {k} at {p:?}");
                }
            }
        }
        // Drawn outside the towns' circles only (but where a road passing by grazes a circle's rim: it stays drawn,
        // or it would stop short on both sides of the rim).
        for stretch in &net.drawn {
            for p in &stretch.points {
                assert!(seats.iter().zip(&circle).all(|(s, c)| length(sub(*p, s.at)) >= 0.8 * *c - 1e-3));
            }
        }
        let again = network(&ground, &seats, &[true; 4], &[true; 4], 0.37, &[], &great);
        assert_eq!(
            net.roads.iter().map(|r| r.points.clone()).collect::<Vec<_>>(),
            again.roads.iter().map(|r| r.points.clone()).collect::<Vec<_>>()
        );
        assert_eq!(
            net.drawn.iter().map(|r| r.points.clone()).collect::<Vec<_>>(),
            again.drawn.iter().map(|r| r.points.clone()).collect::<Vec<_>>()
        );
        // No road leaves the region: a town not wanted is joined to none.
        let net = network(&ground, &seats, &[true, true, true, false], &[true; 4], 0.37, &[], &great);
        assert!(net.roads.iter().all(|r| !r.ends.contains(&Some(3))), "{:?}", roads());
    }

    #[test]
    fn every_town_leaves_by_two_ways_but_at_the_end_of_a_peninsula() {
        // A broad land with a long thin peninsula running east from it, a town at its tip.
        let parts = map(|x, y| (x < 34.0 && (4.0..60.0).contains(&y)) || (x < 60.0 && (28.0..32.0).contains(&y)));
        let ground = ground(&parts);
        let seats = [
            seat([8.0, 10.0], 12_000.0),
            seat([22.0, 12.0], 8_000.0),
            seat([10.0, 30.0], 15_000.0),
            seat([24.0, 34.0], 9_000.0),
            seat([12.0, 50.0], 11_000.0),
            seat([26.0, 52.0], 7_000.0),
            seat([50.0, 30.0], 6_000.0),
        ];
        let all = [true; 7];
        let net = network(&ground, &seats, &all, &all, 0.37, &[], &[]);
        for k in 0..6 {
            assert!(ways_out(&net, &seats, k) >= 2, "seat {k} leaves by {} way", ways_out(&net, &seats, k));
        }
        assert!(ways_out(&net, &seats, 6) >= 1, "the town at the tip is cut off");
        // Two near towns with none between are joined.
        assert!(joins(&net, 0, 1).is_some() && joins(&net, 4, 5).is_some());
    }

    #[test]
    fn roads_going_the_same_way_share_it_and_part_at_a_fork() {
        let parts = map(|_, y| y < 60.0);
        let ground = ground(&parts);
        // A town to the west, and two to the east a way apart: their roads to it go one way most of the way.
        let seats = [seat([22.0, 30.0], 20_000.0), seat([48.0, 24.0], 9_000.0), seat([48.0, 36.0], 9_000.0)];
        let net = network(&ground, &seats, &[true; 3], &[true; 3], 0.37, &[], &[]);
        let (Some(_), Some(_)) = (joins(&net, 0, 1), joins(&net, 0, 2)) else {
            panic!("{:?}", net.roads.iter().map(|r| r.ends).collect::<Vec<_>>())
        };
        // Drawn once where they share it: far less drawn than the roads outside the towns' circles.
        let long = |points: &[[f32; 2]]| points.windows(2).map(|w| length(sub(w[1], w[0]))).sum::<f32>();
        let circle = circles(&seats);
        let roads: f32 =
            net.roads.iter().map(|r| long(&r.points) - r.ends.iter().flatten().map(|k| circle[*k]).sum::<f32>()).sum();
        let drawn: f32 = net.drawn.iter().filter(|s| s.rank <= STRADA).map(|s| long(&s.points)).sum();
        assert!(drawn < 0.85 * roads, "{drawn} drawn of {roads} of road");
    }

    #[test]
    fn every_village_is_joined_by_lanes_over_the_land_and_none_over_the_water() {
        // A broad plain with a lake in its middle; three towns about it and villages all over, two on the water.
        let parts = map(|x, y| y < 60.0 && (x - 32.0).powi(2) + (y - 30.0).powi(2) >= 36.0);
        let ground = ground(&parts);
        let seats = [seat([14.0, 12.0], 20_000.0), seat([40.0, 16.0], 12_000.0), seat([24.0, 40.0], 9_000.0)];
        let mut villages: Vec<[f32; 2]> = Vec::new();
        for i in 0..9 {
            for j in 0..9 {
                villages.push([4.0 + 6.5 * i as f32 + 2.0 * hash(i, j, 1), 4.0 + 6.2 * j as f32 + 2.0 * hash(i, j, 2)]);
            }
        }
        villages.push([32.0, 30.0]);
        villages.push([31.0, 29.0]);
        let net = network(&ground, &seats, &[true; 3], &[true; 3], 0.37, &villages, &[]);
        assert_eq!(net.villages.len(), villages.len());
        for (v, (p, status)) in villages.iter().zip(&net.villages).enumerate() {
            let wet = ground.shore(ground.local(*p)) < 0.06;
            let in_town = seats.iter().zip(circles(&seats)).any(|(s, c)| length(sub(*p, s.at)) < c);
            if wet {
                assert_eq!(*status, VILLAGE_ON_WATER, "village {v} at {p:?}");
            } else if !in_town {
                // (Some way off at the plain's far corner, beyond the region's towns.)
                let far = seats.iter().all(|s| length(sub(*p, s.at)) > VILLAGES_REACH * 1.3);
                assert_eq!(*status, if far { VILLAGE_OUTSIDE } else { VILLAGE_JOINED }, "village {v} at {p:?}");
            }
        }
        assert!(net.villages.iter().filter(|s| **s == VILLAGE_JOINED).count() > 60);
        // The lanes are many, the roads few; no lane is a town's road.
        let long = |points: &[[f32; 2]]| points.windows(2).map(|w| length(sub(w[1], w[0]))).sum::<f32>();
        let lanes: Vec<&Stretch> = net.drawn.iter().filter(|s| s.rank == VICINALE).collect();
        let roads: f32 = net.drawn.iter().filter(|s| s.rank <= STRADA).map(|s| long(&s.points)).sum();
        let laned: f32 = lanes.iter().map(|s| long(&s.points)).sum();
        assert!(laned > 1.5 * roads, "{laned} of lanes against {roads} of roads");
        assert!(net.roads.iter().all(|r| r.rank <= STRADA && r.ends.iter().all(|e| e.is_some())));
        // Nothing over the water, and no lane into a town's circle but along its roads.
        let circle = circles(&seats);
        for stretch in &net.drawn {
            for p in &stretch.points {
                // (On the shore's line at most, where a junction's bend meets it.)
                assert!(ground.shore(ground.local(*p)) > -0.01, "a way goes into the water at {p:?}");
            }
        }
        for stretch in &lanes {
            for p in &stretch.points {
                for (k, s) in seats.iter().enumerate() {
                    // (A lane grazing a circle's rim stays the net's to draw, as a road does.)
                    assert!(length(sub(*p, s.at)) > 0.8 * circle[k], "a lane goes into town {k}'s circle at {p:?}");
                }
            }
        }
        // Each lane's ends meet another way, a village, or a town's circle where its roads go on: none ends in nothing.
        for (k, stretch) in net.drawn.iter().enumerate().filter(|(_, s)| s.rank == VICINALE) {
            let n = stretch.points.len();
            for (end, rest) in
                [(stretch.points[0], &stretch.points[n / 2..]), (stretch.points[n - 1], &stretch.points[..n / 2])]
            {
                let meets =
                    net.drawn.iter().enumerate().any(|(j, s)| j != k && crate::city::away(&s.points, end) < 0.05)
                        || crate::city::away(rest, end) < 0.05
                        || villages.iter().any(|v| length(sub(*v, end)) < 0.05)
                        || seats.iter().zip(&circle).any(|(s, c)| (length(sub(end, s.at)) - c).abs() < 0.05);
                assert!(meets, "a lane ends in nothing at {end:?}");
            }
        }
        let again = network(&ground, &seats, &[true; 3], &[true; 3], 0.37, &villages, &[]);
        assert_eq!(
            net.drawn.iter().map(|r| r.points.clone()).collect::<Vec<_>>(),
            again.drawn.iter().map(|r| r.points.clone()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_ranks_narrow_from_the_great_roads_to_the_footpaths() {
        assert!(HALF_WIDE.windows(2).all(|w| w[0] > w[1]), "{HALF_WIDE:?}");
        // Each at least half again as wide as the next, so they read apart up close.
        assert!(HALF_WIDE.windows(2).all(|w| w[0] >= 1.4 * w[1]), "{HALF_WIDE:?}");
    }

    #[test]
    fn the_search_finds_the_cheapest_way() {
        // Rough ground and a wall with two gaps, the nearer one dear: what A* finds costs what a search over all of
        // it (Dijkstra's: no estimate) finds.
        let cost = |p: P2, q: P2| {
            let m = lerp(p, q, 0.5);
            if (m[0] - 3.0).abs() < 0.15 && !(m[1] > 1.0 && m[1] < 1.4) && !(m[1] > 4.2 && m[1] < 4.6) {
                return None;
            }
            let dear = if m[1] < 2.0 && (m[0] - 3.0).abs() < 0.4 { 6.0 } else { 0.0 };
            Some(1.0 + 2.0 * hash((m[0] * 10.0) as i32, (m[1] * 10.0) as i32, 7) + dear)
        };
        for (from, to) in [([1.0, 1.1], [5.0, 1.3]), ([0.4, 0.2], [5.6, 2.9]), ([1.2, 4.0], [4.9, 0.3])] {
            let (path, found) = least_way(from, to, (1.0, f32::MAX, 3.0), cost).expect("a way");
            let (_, all) = least_way(from, to, (0.0, f32::MAX, 3.0), cost).expect("a way");
            assert!((found - all).abs() < 1e-3 * all, "{found} against {all}");
            assert!(path[0] == from && path[path.len() - 1] == to);
            // None dearer than `cap` is taken.
            assert!(least_way(from, to, (1.0, 0.9 * all, 3.0), cost).is_none());
        }
    }

    /// A land at some 82 degrees north (a map pixel there some 650 metres across, as over the Alps a pixel is some
    /// 3.5 km: grades as steep as there with heights a fifth as tall), level but for `height` (metres).
    fn mountains(height: impl Fn(f32, f32) -> f32) -> (Vec<u8>, Vec<u8>, HeightField) {
        const WIDE: usize = 8192;
        const HIGH: usize = 128;
        let ids = [1u8, 0].repeat(WIDE * HIGH);
        let coast = vec![248u8; WIDE * HIGH];
        let metres =
            (0..WIDE * HIGH).map(|i| height((i % WIDE) as f32 + 0.5, (i / WIDE) as f32 + 0.5).round() as i16).collect();
        (ids, coast, HeightField { width: WIDE, height: HIGH, cell: 1.0, metres })
    }

    #[test]
    fn roads_cross_a_ridge_by_its_pass_and_climb_no_steeper_than_they_may() {
        // Two towns either side of a ridge 1,500 metres high, a saddle in it some way aside 1,200 metres lower.
        let parts = mountains(|x, y| {
            let ridge = (-((y - 64.0) / 4.0).powi(2)).exp();
            let saddle = 1.0 - 0.85 * (-((x - 52.0) / 4.0).powi(2)).exp();
            100.0 + 1500.0 * ridge * saddle
        });
        let ground = Ground {
            width: parts.2.width,
            height: parts.2.height,
            ids: &parts.0,
            coast: &parts.1,
            zero: 128.0,
            steps: 8.0,
            heights: &parts.2,
            relief: &parts.2,
            anchor: [0.0, 0.0],
            scale: 1.3,
            wet: None,
        };
        let seats = [seat([40.0, 50.0], 12_000.0), seat([40.0, 78.0], 10_000.0)];
        let net = network(&ground, &seats, &[true; 2], &[true; 2], 0.37, &[], &[]);
        let Some(road) = net.roads.iter().find(|r| r.ends == [Some(0), Some(1)]) else {
            panic!("the towns are not joined: {:?}", net.roads.iter().map(|r| r.ends).collect::<Vec<_>>())
        };
        let height = |p: [f32; 2]| parts.2.surface_at(p[0], p[1]);
        let top = road.points.iter().map(|p| height(*p)).fold(0.0, f32::max);
        assert!(top < 600.0, "the road climbs to {top} m, not by the pass");
        // No stretch of a way, as drawn, steeper than ROAD_GRADE beyond a little (over some 400 metres).
        let window = 0.5;
        for stretch in &net.drawn {
            let line: Vec<P2> = stretch.points.iter().map(|p| ground.local(*p)).collect();
            let mut along = vec![0.0];
            for w in line.windows(2) {
                along.push(along[along.len() - 1] + length(sub(w[1], w[0])));
            }
            let at = |s: f32| {
                let k = along.partition_point(|a| *a < s).clamp(1, line.len() - 1);
                lerp(line[k - 1], line[k], ((s - along[k - 1]) / (along[k] - along[k - 1]).max(1e-9)).clamp(0.0, 1.0))
            };
            let long = along[along.len() - 1];
            for k in 0..(long / window).floor() as usize {
                let (a, b) = (at(k as f32 * window), at((k + 1) as f32 * window));
                let g = grade(&ground, a, b);
                assert!(g <= MAX_GRADE, "a way of rank {} climbs {g} at {:?}", stretch.rank, ground.real(a));
            }
        }
    }

    #[test]
    fn steep_ridge_climbs_by_switchbacks_within_grade_limit() {
        // Two towns separated by a broad uniform steep escarpment (~18% direct grade across the whole map, no low pass
        // to go round): the road must climb diagonally / by switchbacks (longer than straight) and never exceed
        // `MAX_GRADE` on any drawn stretch.
        let parts = mountains(|_, y| {
            // Smooth 500 m ramp over ~4 map pixels (~2.7 km at 82 N -> ~18% max slope).
            100.0 + 500.0 * smoothstep(58.0, 68.0, y)
        });
        let ground = Ground {
            width: parts.2.width,
            height: parts.2.height,
            ids: &parts.0,
            coast: &parts.1,
            zero: 128.0,
            steps: 8.0,
            heights: &parts.2,
            relief: &parts.2,
            anchor: [0.0, 0.0],
            scale: 1.3,
            wet: None,
        };
        let seats = [seat([40.0, 50.0], 14_000.0), seat([40.0, 76.0], 14_000.0)];
        let net = network(&ground, &seats, &[true; 2], &[true; 2], 0.37, &[], &[]);
        let Some(road) = net.roads.iter().find(|r| r.ends == [Some(0), Some(1)]) else {
            panic!("the towns over the escarpment are not joined");
        };
        let straight = length(sub(seats[1].at, seats[0].at));
        let path_len: f32 = road.points.windows(2).map(|w| length(sub(w[1], w[0]))).sum();
        assert!(
            path_len > 1.15 * straight,
            "the road climbed straight up ({path_len:.2} vs straight {straight:.2}) instead of traversing/zig-zagging"
        );
        // No drawn stretch exceeds MAX_GRADE (over 250 m windows, allowing tiny bilinear rounding slack).
        let window = 0.35;
        for stretch in &net.drawn {
            let line: Vec<P2> = stretch.points.iter().map(|p| ground.local(*p)).collect();
            let mut along = vec![0.0];
            for w in line.windows(2) {
                along.push(along[along.len() - 1] + length(sub(w[1], w[0])));
            }
            let at = |s: f32| {
                let k = along.partition_point(|a| *a < s).clamp(1, line.len() - 1);
                lerp(line[k - 1], line[k], ((s - along[k - 1]) / (along[k] - along[k - 1]).max(1e-9)).clamp(0.0, 1.0))
            };
            let long = along[along.len() - 1];
            for k in 0..(long / window).floor() as usize {
                let (a, b) = (at(k as f32 * window), at((k + 1) as f32 * window));
                let g = grade(&ground, a, b);
                assert!(
                    g <= MAX_GRADE + 0.005,
                    "a way of rank {} exceeds MAX_GRADE ({:.1}% > {:.1}%) at {:?}",
                    stretch.rank,
                    g * 100.0,
                    MAX_GRADE * 100.0,
                    ground.real(a)
                );
            }
        }
    }

    #[test]
    #[ignore]
    fn italy_roads_audit() {
        use std::io::Read;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let zst = |rel: &str| {
            let mut out = Vec::new();
            ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(root.join(rel)).unwrap())
                .unwrap()
                .read_to_end(&mut out)
                .unwrap();
            out
        };
        let ids = zst("godot/data/map/county_ids.rg8.zst");
        let coast = zst("godot/data/map/coast.r8.zst");
        let heights =
            HeightField::from_row_deltas(&zst("godot/data/terrain/height.i16.zst"), 16384, 8192, 0.5).unwrap();
        let relief = HeightField::from_row_deltas(&zst("godot/data/terrain/relief.i16.zst"), 8192, 4096, 1.0).unwrap();
        let rivers = crate::parse_rivers(&zst("godot/data/map/rivers.bin.zst")).unwrap();
        let shapes = crate::parse(&zst("godot/data/map/shapes_max.bin.zst")).unwrap();

        let project = |lon: f32, lat: f32| -> [f32; 2] {
            let w = 8192.0f32;
            let miller = |d: f32| 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * d.to_radians()).tan().ln();
            [(lon + 180.0) / 360.0 * w, (miller(84.0) - miller(lat)) * (w / std::f32::consts::TAU)]
        };
        let in_poly = |p: [f32; 2], poly: &[[f32; 2]]| -> bool {
            let mut odd = false;
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) {
                    odd = !odd;
                }
            }
            odd
        };
        let italy_a = [
            [6.6, 43.5],
            [6.6, 46.05],
            [13.7, 46.2],
            [13.7, 45.4],
            [12.6, 44.2],
            [14.5, 42.3],
            [16.2, 42.0],
            [18.6, 40.3],
            [18.6, 39.6],
            [15.8, 37.7],
            [15.8, 36.5],
            [12.2, 36.5],
            [12.2, 38.3],
            [10.6, 42.6],
            [9.9, 43.6],
        ];
        let italy_b = [[8.0, 38.7], [10.0, 38.7], [10.0, 43.2], [8.0, 43.2]];

        // Parse seats from data/content/provinces/**/*.json.
        let mut names = Vec::new();
        let mut seats = Vec::new();
        let mut wanted = Vec::new();
        let mut stack = vec![root.join("data/content/provinces")];
        let mut files = Vec::new();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|e| e == "json") {
                    files.push(p);
                }
            }
        }
        files.sort();
        for file in files {
            let text = std::fs::read_to_string(file).unwrap();
            let Some(pos) = text.find("\"counties\"") else { continue };
            let mut rest = &text[pos..];
            while let Some(spos) = rest.find("\"seat\"") {
                let chunk = &rest[..spos + 120.min(rest.len() - spos)];
                let name = chunk
                    .rfind("\"name\"")
                    .and_then(|i| {
                        let s = &chunk[i + 6..];
                        let q1 = s.find('"')? + 1;
                        let q2 = s[q1..].find('"')?;
                        Some(s[q1..q1 + q2].to_string())
                    })
                    .unwrap_or_default();
                let after = &rest[spos..];
                let b1 = after.find('[').unwrap() + 1;
                let b2 = after[b1..].find(']').unwrap();
                let nums: Vec<f32> = after[b1..b1 + b2].split(',').map(|v| v.trim().parse().unwrap()).collect();
                let pop_pos = after.find("\"pop\"").unwrap();
                let at = project(nums[0], nums[1]);
                let is_it = in_poly([nums[0], nums[1]], &italy_a) || in_poly([nums[0], nums[1]], &italy_b);
                if (4.0..=21.0).contains(&nums[0]) && (35.0..=49.0).contains(&nums[1]) {
                    seats.push(Seat {
                        at,
                        size: crate::town_size(8192, at, true, 0.37),
                        county: (seats.len() + 1) as u16,
                        is_seat: true,
                    });
                    names.push(name);
                    wanted.push(is_it);
                }
                rest = &after[pop_pos + 5..];
            }
        }
        for (k, s) in seats.iter().enumerate() {
            let (lat, lon) = crate::city::miller_lat_lon(8192, s.at);
            wanted[k] = crate::built::share(lon, lat) >= 0.5;
        }
        let places = crate::parse_places(&zst("godot/data/map/places.bin.zst")).unwrap();
        let mut villages: Vec<[f32; 2]> = Vec::new();
        for p in &places.places {
            if p.kind == crate::PLACE_TOWN {
                let at = [p.x, p.y];
                seats.push(Seat {
                    at,
                    size: crate::town_size(8192, at, false, 0.37),
                    county: p.county,
                    is_seat: false,
                });
                names.push(p.name.clone());
                wanted.push(true);
            } else {
                villages.push([p.x, p.y]);
            }
        }
        let great = parse_great_roads(&zst("godot/data/map/roads.bin.zst")).unwrap();
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (s, &w) in seats.iter().zip(&wanted) {
            if w {
                low = [low[0].min(s.at[0] - 40.0), low[1].min(s.at[1] - 40.0)];
                high = [high[0].max(s.at[0] + 40.0), high[1].max(s.at[1] + 40.0)];
            }
        }
        let (borders, shores) = (crate::borders(&shapes), crate::shores(&shapes));
        let towns: Vec<[f32; 2]> = seats.iter().map(|s| s.at).collect();
        let bands = crate::rivers::river_bands(&rivers, &borders, &shores, Some(&heights), &towns, 8192.0)
            .into_iter()
            .filter(|b| b.points.iter().any(|p| p[0] > low[0] && p[0] < high[0] && p[1] > low[1] && p[1] < high[1]))
            .collect();
        let wet = crate::city::Wet::new(bands, low, high);
        let counties_json = std::fs::read_to_string(root.join("godot/data/map/counties.json")).unwrap();
        let coast_steps: f32 = counties_json
            .find("\"stepsPerPixel\":")
            .and_then(|i| {
                let s = &counties_json[i + "\"stepsPerPixel\":".len()..];
                s.trim_start().split(|c: char| !c.is_ascii_digit() && c != '.').next()?.parse().ok()
            })
            .unwrap_or(8.0);
        let ground = Ground {
            width: 8192,
            height: 4096,
            ids: &ids,
            coast: &coast,
            zero: 128.0,
            steps: coast_steps,
            heights: &heights,
            relief: &relief,
            anchor: [0.0, 0.0],
            scale: 1.3,
            wet: Some(&wet),
        };
        let t0 = std::time::Instant::now();
        let net = network(&ground, &seats, &wanted, &wanted, 0.37, &villages, &great);
        let took = t0.elapsed();
        println!(
            "Italy network built in {:.3} s: {} towns ({} seats), {} villages, {} roads, {} drawn stretches",
            took.as_secs_f32(),
            seats.iter().zip(&wanted).filter(|(_, w)| **w).count(),
            seats.iter().zip(&wanted).filter(|(s, w)| **w && s.is_seat).count(),
            villages.len(),
            net.roads.len(),
            net.drawn.len()
        );
        // Kilometres of each rank as drawn (outside the towns' circles) and within them.
        let km = |points: &[[f32; 2]]| -> f64 {
            points
                .windows(2)
                .map(|w| {
                    let (a, b) = (ground.local(w[0]), ground.local(w[1]));
                    (length(sub(b, a)) * ground.metres_a_unit(lerp(a, b, 0.5))) as f64 / 1000.0
                })
                .sum()
        };
        for (name, rank) in [("MAESTRA", MAESTRA), ("STRADA", STRADA), ("VICINALE", VICINALE)] {
            let drawn: f64 = net.drawn.iter().filter(|s| s.rank == rank).map(|s| km(&s.points)).sum();
            let inner: f64 = net.inner.iter().filter(|(_, s)| s.rank == rank).map(|(_, s)| km(&s.points)).sum();
            let roads = net.roads.iter().filter(|r| r.rank == rank).count();
            println!("  {name:8}: {drawn:.0} km drawn, {inner:.0} km within towns, {roads} town-to-town roads");
        }
        let mut by = [0usize; 5];
        for s in &net.villages {
            by[*s as usize] += 1;
        }
        println!(
            "  villages: {} joined, {} within a town, {} on the water, {} cut off, {} outside",
            by[0], by[1], by[2], by[3], by[4]
        );
        // Over the water: points of the drawn net in the sea or a lake, or on a river away from a crossing.
        let mut wet_points = 0;
        let mut river_runs = 0;
        for s in &net.drawn {
            let mut run = 0;
            for p in &s.points {
                let q = ground.local(*p);
                if ground.shore(q) < 0.0 {
                    wet_points += 1;
                }
                if ground.river(q) {
                    run += 1;
                    if run == 6 {
                        river_runs += 1;
                    }
                } else {
                    run = 0;
                }
            }
        }
        let mut cut: Vec<(i32, i32)> = villages
            .iter()
            .zip(&net.villages)
            .filter(|(_, s)| **s == VILLAGE_CUT_OFF)
            .map(|(p, _)| {
                let (lat, lon) = crate::city::miller_lat_lon(8192, *p);
                ((lon * 2.0).floor() as i32, (lat * 2.0).floor() as i32)
            })
            .collect();
        cut.sort_unstable();
        let mut tally: Vec<((f32, f32), usize)> = Vec::new();
        for c in cut {
            let at = (c.0 as f32 / 2.0, c.1 as f32 / 2.0);
            match tally.last_mut() {
                Some((a, n)) if *a == at => *n += 1,
                _ => tally.push((at, 1)),
            }
        }
        println!("  cut off by half-degree square (lon, lat): {tally:?}");
        println!("  {wet_points} drawn points in the sea or a lake; {river_runs} runs of six points along a river");
        // Every town joined.
        let alone: Vec<usize> =
            (0..seats.len()).filter(|&k| wanted[k] && !net.roads.iter().any(|r| r.ends.contains(&Some(k)))).collect();
        println!("  towns with no road ({}): {:?}", alone.len(), alone.iter().map(|k| &names[*k]).collect::<Vec<_>>());
        // The great roads through their towns: each course town of roads-1490.json in the region, and whether a great
        // road ends at it.
        let text = std::fs::read_to_string(root.join("data/map/roads-1490.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut on = 0;
        let mut off: Vec<String> = Vec::new();
        for road in json["roads"].as_array().unwrap() {
            for stop in road["course"].as_array().unwrap() {
                let (lon, lat) = (stop["at"][0].as_f64().unwrap() as f32, stop["at"][1].as_f64().unwrap() as f32);
                if crate::built::share(lon, lat) < 0.5 {
                    continue;
                }
                let p = project(lon, lat);
                let k = (0..seats.len())
                    .filter(|k| wanted[*k])
                    .min_by(|a, b| length(sub(seats[*a].at, p)).total_cmp(&length(sub(seats[*b].at, p))))
                    .unwrap();
                if length(sub(seats[k].at, p)) > 0.8 {
                    off.push(format!("{} ({}: no town of P-48 there)", stop["town"], road["name"]));
                } else if net.roads.iter().any(|r| r.rank == MAESTRA && r.ends.contains(&Some(k))) {
                    on += 1;
                } else {
                    off.push(format!("{} ({})", stop["town"], road["name"]));
                }
            }
        }
        println!("  course towns on a great road: {on}; not: {off:?}");
    }
}
