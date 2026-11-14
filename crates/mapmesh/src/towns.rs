//! Towns as they stand on the land: for a county's seat, where its buildings, walls and trees go, and the ground the
//! town has cleared around itself.
//!
//! A town grows from its seat over a lattice of building lots (turned its own way and bent, each lot nudged off
//! its place), cheapest ground first: flat before steep, never onto water or another county's land, and unevenly,
//! so its outline is its own: long in a valley, bent around a bay, lobed on a plain. The lots stand in rows, end to
//! end, two rows back to back between streets, with cross streets and a market square where two streets cross at
//! the seat; roads wander out from the square across them, and the houses beside a road stand along it. A church
//! stands by the square, a hall in a large town, more churches further out; the tall houses are in the middle and
//! farmsteads at the edge, with gardens' trees among them and scattered trees on the cleared land around.
//!
//! Walls follow the town's own outline (the core's, where the town has outgrown them: the suburbs stand outside),
//! with a gate where each road leaves, towers along stone walls and a keep in a citadel; they stop at the water. A
//! harbor town has piers out from its waterfront.
//!
//! All of it comes from the site and its seed alone, so a town is the same every time.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::{PI, TAU};

use crate::heights::HeightField;

/// Map pixels between neighboring lots: a house is some 15 screen pixels long at the closest zoom, a great city
/// five map pixels across.
pub const LOT: f32 = 0.3;
/// The lot the models are drawn for (godot/map/town_models.gd): a piece's size is against it.
const MODEL_LOT: f32 = 0.15;
/// A piece's size on this lattice.
const UNIT: f32 = LOT / MODEL_LOT;
/// Directions around a town in which its outlines are measured.
const BINS: usize = 40;
/// How far from the shore (map pixels) the nearest lot stands, and where a wall stops.
const SHORE_LOT: f32 = 0.12;
const SHORE_WALL: f32 = 0.06;
/// Metres per map pixel of slope that doubles a lot's cost, and the slope nothing is built on.
const GRADE_COST: f32 = 300.0;
const GRADE_MOST: f32 = 1500.0;
/// The most a town's lattice reaches from its seat (map pixels).
const REACH_MOST: f32 = 5.5;

/// What stands on a lot (or along a wall).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    House,
    LongHouse,
    TownHouse,
    Hall,
    Church,
    Keep,
    Tower,
    Gate,
    Wall,
    Tree,
    Pier,
}

/// One model to draw: where (map pixels), which way its length runs (radians from east toward south), its size
/// against the model's own along its length, height and width, and a number from 0 to 1 to tell it from its
/// neighbors (a shade).
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: Kind,
    pub at: [f32; 2],
    pub angle: f32,
    pub size: [f32; 3],
    pub shade: f32,
}

/// A town to build: its seat (map pixels), its county's number, its people, its walls (0 to 3), whether its county
/// has a harbor, and its seed.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub at: [f32; 2],
    pub county: u16,
    pub pop: u32,
    pub walls: u32,
    pub port: bool,
    pub seed: u32,
}

/// The map a town stands on: the county image (two bytes a pixel, little-endian; 0 is water), the coast field (a byte
/// a pixel: `zero` + `steps` x the signed distance to the shore, positive on land) and the heights.
pub struct Ground<'a> {
    pub width: usize,
    pub height: usize,
    pub ids: &'a [u8],
    pub coast: &'a [u8],
    pub zero: f32,
    pub steps: f32,
    pub heights: &'a HeightField,
}

impl Ground<'_> {
    fn county(&self, x: f32, y: f32) -> u16 {
        let column = (x.floor() as i64).rem_euclid(self.width as i64) as usize;
        let row = (y.floor().max(0.0) as usize).min(self.height - 1);
        let i = (row * self.width + column) * 2;
        u16::from_le_bytes([self.ids[i], self.ids[i + 1]])
    }

    /// The signed distance to the shore (map pixels, positive on land), bilinear; x wraps.
    fn shore(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (x - 0.5, (y - 0.5).clamp(0.0, (self.height - 1) as f32));
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let at = |x: f32, y: f32| {
            let column = (x as i64).rem_euclid(self.width as i64) as usize;
            let row = (y as usize).min(self.height - 1);
            (self.coast[row * self.width + column] as f32 - self.zero) / self.steps
        };
        let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1.0, y0) * tx;
        let bottom = at(x0, y0 + 1.0) * (1.0 - tx) + at(x0 + 1.0, y0 + 1.0) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// The ground's slope in metres a map pixel.
    fn grade(&self, x: f32, y: f32) -> f32 {
        let h = |dx: f32, dy: f32| self.heights.surface_at(x + dx, y + dy);
        let (gx, gy) = (h(0.5, 0.0) - h(-0.5, 0.0), h(0.0, 0.5) - h(0.0, -0.5));
        (gx * gx + gy * gy).sqrt()
    }

    /// Whether a lot may stand here: on the site's own land, off the shore, not too steep. (The county image is a
    /// pixel coarse where the coast is finer: a water pixel the coast field calls land counts as the county's.)
    fn buildable(&self, site: &Site, p: [f32; 2]) -> bool {
        let county = self.county(p[0], p[1]);
        (county == site.county || county == 0)
            && self.shore(p[0], p[1]) > SHORE_LOT
            && self.grade(p[0], p[1]) < GRADE_MOST
    }
}

/// A town: its pieces, and the ground it has cleared, as a mesh: vertices (x, z, and how much of a town the ground
/// is there: 1 under its houses, 0 at the edge of its fields) and triangles.
#[derive(Clone, Debug, Default)]
pub struct Town {
    pub pieces: Vec<Piece>,
    pub ground: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// How many buildings a county of `pop` people shows at its seat: 6 for a hamlet, some 50 for a middling county, 100
/// for 100,000 people, 200 for the greatest.
pub fn buildings(pop: u32) -> usize {
    (6.3 * (pop as f32 / 1000.0).powf(0.6)).round().clamp(6.0, 300.0) as usize
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Lots along a row stand this close (in lots), end to end, and rows this far apart; the lattice bends by up to BEND
/// lots.
const ALONG: f32 = 0.84;
const ACROSS: f32 = 0.62;
const BEND: f32 = 1.8;

/// 0 to 1 for a lattice cell.
fn hash(i: i32, j: i32, seed: u32) -> f32 {
    let n = mix((i as u32).wrapping_mul(0x9e37_79b1) ^ mix((j as u32).wrapping_mul(0x85eb_ca6b) ^ seed));
    (n >> 8) as f32 / 16_777_216.0
}

/// 0 to 1, changing smoothly from cell to cell.
fn smooth(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let corner = |dx: i32, dy: i32| hash(x0 as i32 + dx, y0 as i32 + dy, seed);
    let top = corner(0, 0) * (1.0 - tx) + corner(1, 0) * tx;
    let bottom = corner(0, 1) * (1.0 - tx) + corner(1, 1) * tx;
    top * (1.0 - ty) + bottom * ty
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
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// A street: its points, close together, and the way it runs at each.
struct Street {
    points: Vec<[f32; 2]>,
    ways: Vec<f32>,
}

impl Street {
    /// How far a point is from the street, and the way the street runs there.
    fn near(&self, p: [f32; 2]) -> (f32, f32) {
        let mut best = (f32::MAX, 0.0);
        for (q, &way) in self.points.iter().zip(&self.ways) {
            let d = distance(p, *q);
            if d < best.0 {
                best = (d, way);
            }
        }
        best
    }
}

/// Around `center`, how far `points` reach in each of BINS directions, smoothed into an outline that holds them all,
/// `margin` further out.
fn outline(center: [f32; 2], points: impl Iterator<Item = [f32; 2]>, margin: f32) -> [f32; BINS] {
    let mut raw = [0.0f32; BINS];
    for p in points {
        let d = distance(p, center);
        let turn = (p[1] - center[1]).atan2(p[0] - center[0]).rem_euclid(TAU) / TAU * BINS as f32;
        let bin = (turn as usize).min(BINS - 1);
        raw[bin] = raw[bin].max(d);
        // A point also holds out its neighbors' directions, a little less.
        raw[(bin + 1) % BINS] = raw[(bin + 1) % BINS].max(d * 0.93);
        raw[(bin + BINS - 1) % BINS] = raw[(bin + BINS - 1) % BINS].max(d * 0.93);
    }
    let around = |r: &[f32; BINS], weights: [f32; 3]| {
        let mut out = [0.0f32; BINS];
        for b in 0..BINS {
            out[b] = weights[0] * r[(b + BINS - 1) % BINS] + weights[1] * r[b] + weights[2] * r[(b + 1) % BINS];
        }
        out
    };
    let mut smooth = around(&around(&raw, [0.25, 0.5, 0.25]), [0.25, 0.5, 0.25]);
    for b in 0..BINS {
        smooth[b] = smooth[b].max(raw[b]);
    }
    let mut out = around(&smooth, [0.125, 0.75, 0.125]);
    for r in &mut out {
        *r += margin;
    }
    out
}

/// The outline's reach in a direction (radians), between its bins.
fn reach_at(radii: &[f32; BINS], angle: f32) -> f32 {
    let turn = angle.rem_euclid(TAU) / TAU * BINS as f32 - 0.5;
    let low = turn.floor();
    let t = turn - low;
    let a = (low as i64).rem_euclid(BINS as i64) as usize;
    radii[a] * (1.0 - t) + radii[(a + 1) % BINS] * t
}

/// The outline's point in bin `b`'s direction.
fn corner(center: [f32; 2], radii: &[f32; BINS], b: usize) -> [f32; 2] {
    let angle = (b as f32 + 0.5) / BINS as f32 * TAU;
    [center[0] + radii[b] * angle.cos(), center[1] + radii[b] * angle.sin()]
}

/// A lot taken by the town, in the order it grew.
struct Lot {
    at: [f32; 2],
    cell: (i32, i32),
}

/// Builds the town at `site`.
pub fn town(ground: &Ground, site: &Site) -> Town {
    let mut rng = Rng(mix(site.seed ^ 0x51ed_270b));
    let wanted = buildings(site.pop);
    let spin = rng.unit() * TAU;
    let (sin, cos) = spin.sin_cos();
    // The town's size if it grew as a disc, with room for streets.
    let disc = (wanted as f32 * ALONG * ACROSS * LOT * LOT / 0.55 / PI).sqrt();
    let reach = (2.4 * disc + 5.0 * LOT).min(REACH_MOST);
    let half = (reach / (ALONG * LOT)).ceil() as i32;
    let side = (2 * half + 1) as usize;
    let index = |i: i32, j: i32| (j + half) as usize * side + (i + half) as usize;
    // The lattice: rows of lots end to end, bent this way and that so no street is straight, each lot a little off
    // its place.
    let place = |i: i32, j: i32| -> [f32; 2] {
        let (fi, fj) = (i as f32 / 6.0, j as f32 / 6.0);
        let bend_u = BEND * (smooth(fi, fj, site.seed ^ 0x3c6e_f372) - 0.5);
        let bend_v = BEND * (smooth(fi, fj, site.seed ^ 0xa54f_f53a) - 0.5);
        let u = (i as f32 * ALONG + bend_u + 0.1 * (hash(i, j, site.seed) - 0.5)) * LOT;
        let v = (j as f32 * ACROSS + bend_v + 0.1 * (hash(j, i, site.seed ^ 0x2545_f491) - 0.5)) * LOT;
        [site.at[0] + u * cos - v * sin, site.at[1] + u * sin + v * cos]
    };
    // The lattice's own streets: every third row is one, with the rows between back to back, and a cross street
    // every eighth lot. The seat stands where two of them cross: the market square.
    let lane = |i: i32, j: i32| j.rem_euclid(3) == 0 || i.rem_euclid(8) == 0;

    // Roads out of the square across the lattice, each wandering a little.
    let mut streets = Vec::new();
    let count = 2 + usize::from(wanted > 60) + usize::from(wanted > 150);
    let first = rng.unit() * TAU;
    for k in 0..count {
        let mut way = first + (k as f32 + rng.range(-0.22, 0.22)) * TAU / count as f32;
        let mut p = site.at;
        let mut street = Street { points: Vec::new(), ways: Vec::new() };
        let step = 0.4 * LOT;
        for _ in 0..(reach / step) as usize {
            street.points.push(p);
            street.ways.push(way);
            way += rng.range(-0.05, 0.05);
            p = [p[0] + way.cos() * step, p[1] + way.sin() * step];
        }
        streets.push(street);
    }
    let square = if wanted >= 20 { 0.85 * LOT } else { 0.0 };
    // How a lot lies to the streets: on one (kept empty), or beside one (and then which way it runs).
    let street_at = |p: [f32; 2]| -> (bool, Option<f32>) {
        let from_seat = distance(p, site.at);
        if from_seat < square {
            return (true, None);
        }
        let mut beside = None;
        for street in &streets {
            let (d, way) = street.near(p);
            if d < 0.46 * LOT {
                return (true, None);
            }
            if d < 1.3 * LOT {
                beside = Some(way);
            }
        }
        (false, beside)
    };

    // Growth: Dijkstra over the lattice from the seat. Ground that can't be built on is crossed at a price, so a
    // seat by the water or at its county's edge still gets its town beside it.
    let patchy = |i: i32, j: i32| smooth(i as f32 / 5.0, j as f32 / 5.0, site.seed ^ 0x68bc_21eb);
    let mut cost = vec![f32::MAX; side * side];
    let mut done = vec![false; side * side];
    let mut heap = BinaryHeap::new();
    cost[index(0, 0)] = 0.0;
    heap.push(Reverse((0u32, 0i32, 0i32)));
    let mut lots: Vec<Lot> = Vec::new();
    // Past the town's own lots, the ground around it: where its scattered trees stand and its fields reach.
    let around = wanted / 3 + 8;
    while let Some(Reverse((_, i, j))) = heap.pop() {
        if done[index(i, j)] {
            continue;
        }
        done[index(i, j)] = true;
        let p = place(i, j);
        if ground.buildable(site, p) && !lane(i, j) && !street_at(p).0 {
            lots.push(Lot { at: p, cell: (i, j) });
            if lots.len() >= wanted + around {
                break;
            }
        }
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (ni, nj) = (i + di, j + dj);
            if ni.abs() > half || nj.abs() > half || done[index(ni, nj)] {
                continue;
            }
            let q = place(ni, nj);
            let weight = if ground.buildable(site, q) {
                1.0 + ground.grade(q[0], q[1]) / GRADE_COST + 0.9 * patchy(ni, nj)
            } else {
                6.0
            };
            let next = cost[index(i, j)] + distance(p, q) * weight;
            if next < cost[index(ni, nj)] {
                cost[index(ni, nj)] = next;
                heap.push(Reverse(((next * 4096.0) as u32, ni, nj)));
            }
        }
    }
    let town_lots = lots.len().min(wanted);
    if town_lots == 0 {
        return Town::default();
    }
    let middle = {
        let sum = lots[..town_lots].iter().fold([0.0, 0.0], |s, l| [s[0] + l.at[0], s[1] + l.at[1]]);
        [sum[0] / town_lots as f32, sum[1] / town_lots as f32]
    };
    let direction = |p: [f32; 2]| (p[1] - middle[1]).atan2(p[0] - middle[0]);

    let mut pieces = Vec::new();
    // What takes more than its lot: nothing else stands within `room` of it.
    let mut large: Vec<([f32; 2], f32)> = Vec::new();
    let mut taken = vec![false; town_lots];
    let mut landmark = |pieces: &mut Vec<Piece>, taken: &mut Vec<bool>, k: usize, kind: Kind, size: f32, room: f32| {
        if k >= town_lots || taken[k] {
            return;
        }
        taken[k] = true;
        let way = street_at(lots[k].at).1.unwrap_or(spin);
        pieces.push(Piece { kind, at: lots[k].at, angle: way, size: [size; 3], shade: 0.5 });
        large.push((lots[k].at, room));
    };
    // The church by the square, the hall across it, more churches as the town grows.
    if wanted >= 10 {
        landmark(
            &mut pieces,
            &mut taken,
            0,
            Kind::Church,
            if wanted >= 60 { 1.3 } else { 0.8 },
            if wanted >= 60 { 1.25 * LOT } else { 0.9 * LOT },
        );
    }
    if wanted >= 60 {
        landmark(&mut pieces, &mut taken, 3, Kind::Hall, 1.0, 0.9 * LOT);
    }
    if wanted >= 120 {
        landmark(&mut pieces, &mut taken, wanted * 3 / 10, Kind::Church, 0.8, 0.9 * LOT);
        landmark(&mut pieces, &mut taken, wanted * 6 / 10, Kind::Church, 0.8, 0.9 * LOT);
    }

    // Walls around the core: the whole town while it is small, the first seven tenths of a large one.
    let within = if wanted < 70 { town_lots } else { town_lots * 72 / 100 };
    let walls =
        (site.walls > 0 && town_lots >= 8).then(|| outline(middle, lots[..within].iter().map(|l| l.at), 0.8 * LOT));
    let mut gates: Vec<[f32; 2]> = Vec::new();
    if let Some(radii) = &walls {
        // A gate where each street leaves.
        for street in &streets {
            let out = street.points.iter().find(|p| distance(**p, middle) > reach_at(radii, direction(**p)));
            if let Some(&p) = out {
                let angle = direction(p);
                let r = reach_at(radii, angle);
                let at = [middle[0] + r * angle.cos(), middle[1] + r * angle.sin()];
                if ground.shore(at[0], at[1]) > SHORE_WALL && gates.iter().all(|g| distance(*g, at) > 2.0 * LOT) {
                    gates.push(at);
                    pieces.push(Piece { kind: Kind::Gate, at, angle: angle + PI / 2.0, size: [1.0; 3], shade: 0.5 });
                }
            }
        }
        let tall = if site.walls >= 2 { 1.0 } else { 0.7 };
        let mut since_tower = 0.0;
        for b in 0..BINS {
            let (from, to) = (corner(middle, radii, b), corner(middle, radii, (b + 1) % BINS));
            let length = distance(from, to);
            let parts = (length / (1.1 * LOT)).ceil().max(1.0) as usize;
            let angle = (to[1] - from[1]).atan2(to[0] - from[0]);
            for k in 0..parts {
                let t = (k as f32 + 0.5) / parts as f32;
                let at = [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t];
                if ground.shore(at[0], at[1]) < SHORE_WALL || gates.iter().any(|g| distance(*g, at) < 0.3 * LOT) {
                    continue;
                }
                pieces.push(Piece {
                    kind: Kind::Wall,
                    at,
                    angle,
                    size: [length / parts as f32, tall, 1.0],
                    shade: hash(b as i32, k as i32, site.seed),
                });
            }
            since_tower += length;
            if site.walls >= 2
                && since_tower > 3.0 * LOT
                && ground.shore(to[0], to[1]) > SHORE_WALL
                && gates.iter().all(|g| distance(*g, to) > 0.8 * LOT)
            {
                since_tower = 0.0;
                pieces.push(Piece { kind: Kind::Tower, at: to, angle, size: [1.0; 3], shade: 0.5 });
            }
        }
        // A citadel's keep, just inside the walls on their highest ground.
        if site.walls >= 3 {
            let inside = |b: usize| {
                let angle = (b as f32 + 0.5) / BINS as f32 * TAU;
                let r = (radii[b] - 1.3 * LOT).max(0.0);
                [middle[0] + r * angle.cos(), middle[1] + r * angle.sin()]
            };
            let best = (0..BINS).map(inside).filter(|p| ground.buildable(site, *p)).max_by(|a, b| {
                let h = |p: &[f32; 2]| ground.heights.surface_at(p[0], p[1]);
                h(a).total_cmp(&h(b))
            });
            if let Some(at) = best {
                pieces.push(Piece { kind: Kind::Keep, at, angle: direction(at), size: [1.0; 3], shade: 0.5 });
                large.push((at, 1.2 * LOT));
            }
        }
    }
    // Clear of the walls on both sides.
    let by_walls = |p: [f32; 2]| {
        walls.as_ref().is_some_and(|radii| (distance(p, middle) - reach_at(radii, direction(p))).abs() < 0.62 * LOT)
    };

    // The houses: tall ones in the middle, farmsteads at the edge, here and there a garden's tree.
    for (k, lot) in lots[..town_lots].iter().enumerate() {
        if taken[k] || by_walls(lot.at) || large.iter().any(|(at, room)| distance(*at, lot.at) < *room) {
            continue;
        }
        let share = k as f32 / wanted as f32;
        let (i, j) = lot.cell;
        let (dice, shade) = (hash(i, j, site.seed ^ 0x1b87_3593), hash(j, i, site.seed ^ 0xcc9e_2d51));
        if share > 0.3 && dice < 0.05 {
            pieces.push(Piece {
                kind: Kind::Tree,
                at: lot.at,
                angle: shade * TAU,
                size: [0.8 + 0.5 * shade; 3],
                shade,
            });
            continue;
        }
        let kind = if wanted >= 40 && share < 0.3 {
            if dice < 0.8 { Kind::TownHouse } else { Kind::House }
        } else if share > 0.75 && dice > 0.7 {
            Kind::LongHouse
        } else if wanted >= 40 && dice > 0.88 {
            Kind::TownHouse
        } else {
            Kind::House
        };
        // Along the road it stands by; elsewhere along its row, as the lattice bends there.
        let (ahead, behind) = (place(i + 1, j), place(i - 1, j));
        let row = (ahead[1] - behind[1]).atan2(ahead[0] - behind[0]);
        // Some blocks' houses stand gable to the street, a little shorter to fit.
        let turned = hash(i.div_euclid(8), j.div_euclid(3), site.seed ^ 0x27d4_eb2f) < 0.3;
        let along = street_at(lot.at).1.unwrap_or(if turned { row + PI / 2.0 } else { row });
        let grow = if turned { 0.7 } else { 0.88 + 0.2 * hash(i + 7, j - 3, site.seed) };
        pieces.push(Piece {
            kind,
            at: lot.at,
            angle: along + 0.1 * (shade - 0.5),
            size: [grow, 0.85 + 0.35 * shade, 0.9 + 0.2 * dice],
            shade,
        });
    }
    // A harbor town's piers, out from its waterfront: where its lots stand nearest the water, apart from each other.
    if site.port {
        let mut waterfront: Vec<(f32, [f32; 2])> = lots[..town_lots]
            .iter()
            .map(|l| (ground.shore(l.at[0], l.at[1]), l.at))
            .filter(|w| w.0 < 2.0 * LOT)
            .collect();
        waterfront.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut piers: Vec<[f32; 2]> = Vec::new();
        for (from_shore, at) in waterfront {
            if piers.len() >= 2 + wanted / 60 {
                break;
            }
            if piers.iter().any(|p| distance(*p, at) < 1.7 * LOT) {
                continue;
            }
            // Toward the water: down the coast field's slope.
            let step = 0.2;
            let slope = [
                ground.shore(at[0] + step, at[1]) - ground.shore(at[0] - step, at[1]),
                ground.shore(at[0], at[1] + step) - ground.shore(at[0], at[1] - step),
            ];
            let steep = (slope[0] * slope[0] + slope[1] * slope[1]).sqrt();
            if steep < 1e-3 {
                continue;
            }
            let out = [-slope[0] / steep, -slope[1] / steep];
            let length = 1.5 * LOT;
            let reach = from_shore + 0.4 * length;
            let middle = [at[0] + out[0] * reach, at[1] + out[1] * reach];
            if ground.shore(middle[0] + out[0] * 0.5 * length, middle[1] + out[1] * 0.5 * length) > 0.0 {
                // Its end would be on land: a creek too narrow for it.
                continue;
            }
            piers.push(at);
            pieces.push(Piece {
                kind: Kind::Pier,
                at: middle,
                angle: out[1].atan2(out[0]),
                size: [length, 1.0, 1.0],
                shade: 0.5,
            });
        }
    }
    // Scattered trees on the cleared ground around.
    for lot in &lots[town_lots..] {
        let (i, j) = lot.cell;
        let dice = hash(i, j, site.seed ^ 0x1b87_3593);
        if dice < 0.3 && !by_walls(lot.at) {
            pieces.push(Piece {
                kind: Kind::Tree,
                at: lot.at,
                angle: dice * 20.0,
                size: [0.8 + 1.5 * dice; 3],
                shade: dice,
            });
        }
    }

    // The cleared ground: the town's own outline, and its fields fading out beyond.
    let radii = outline(middle, lots[..town_lots].iter().map(|l| l.at), 1.2 * LOT);
    let mut town_ground = vec![[middle[0], middle[1], 1.0]];
    for (scale, extra, share) in [(0.5, 0.0, 1.0), (1.0, 0.0, 1.0), (1.0, 1.0, 0.0)] {
        for (b, &radius) in radii.iter().enumerate() {
            let angle = (b as f32 + 0.5) / BINS as f32 * TAU;
            let r = radius * scale + extra * (0.3 + 0.3 * radius);
            town_ground.push([middle[0] + r * angle.cos(), middle[1] + r * angle.sin(), share]);
        }
    }
    let mut indices = Vec::new();
    let ring_vertex = |ring: usize, b: usize| (1 + ring * BINS + b % BINS) as u32;
    for b in 0..BINS {
        indices.extend([0, ring_vertex(0, b), ring_vertex(0, b + 1)]);
        for ring in 0..2 {
            let (a, c) = (ring_vertex(ring, b), ring_vertex(ring, b + 1));
            let (d, e) = (ring_vertex(ring + 1, b), ring_vertex(ring + 1, b + 1));
            indices.extend([a, d, e, a, e, c]);
        }
    }
    // The pieces' sizes are against the models' own lot.
    for piece in &mut pieces {
        let along = if matches!(piece.kind, Kind::Wall | Kind::Pier) { 1.0 } else { UNIT };
        piece.size = [piece.size[0] * along, piece.size[1] * UNIT, piece.size[2] * UNIT];
    }
    Town { pieces, ground: town_ground, indices }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 64;
    const H: usize = 64;

    /// A flat map of county 1, with water east of column `shore` (none if it's past the map).
    fn flat(shore: usize) -> (Vec<u8>, Vec<u8>, HeightField) {
        let mut ids = Vec::new();
        let mut coast = Vec::new();
        for _ in 0..H {
            for x in 0..W {
                let county: u16 = if x < shore { 1 } else { 0 };
                ids.extend(county.to_le_bytes());
                coast.push((128.0 + 8.0 * (shore as f32 - x as f32 - 0.5)).clamp(0.0, 255.0) as u8);
            }
        }
        (ids, coast, HeightField { width: W, height: H, cell: 1.0, metres: vec![100; W * H] })
    }

    fn ground<'a>(parts: &'a (Vec<u8>, Vec<u8>, HeightField)) -> Ground<'a> {
        Ground { width: W, height: H, ids: &parts.0, coast: &parts.1, zero: 128.0, steps: 8.0, heights: &parts.2 }
    }

    fn houses(town: &Town) -> Vec<&Piece> {
        let is_house = |p: &&Piece| !matches!(p.kind, Kind::Wall | Kind::Tower | Kind::Gate | Kind::Tree | Kind::Pier);
        town.pieces.iter().filter(is_house).collect()
    }

    #[test]
    fn a_town_has_about_the_buildings_its_people_call_for_each_on_its_own_lot() {
        let parts = flat(W + 40);
        for pop in [800, 9_000, 60_000, 320_000] {
            let site = Site { at: [32.0, 32.0], county: 1, pop, walls: 0, port: false, seed: pop };
            let built = town(&ground(&parts), &site);
            let list = houses(&built);
            let wanted = buildings(pop);
            assert!(list.len() <= wanted && list.len() * 10 >= wanted * 8, "{pop}: {} of {wanted}", list.len());
            for (k, a) in list.iter().enumerate() {
                for b in &list[k + 1..] {
                    assert!(distance(a.at, b.at) > 0.2 * LOT, "{pop}: two on one lot at {:?}", a.at);
                }
            }
            assert!(!built.pieces.iter().any(|p| matches!(p.kind, Kind::Wall | Kind::Gate)), "{pop}: walls unasked");
        }
    }

    #[test]
    fn the_same_site_gives_the_same_town() {
        let parts = flat(W + 40);
        let site = Site { at: [32.3, 31.8], county: 1, pop: 50_000, walls: 2, port: false, seed: 7 };
        let (a, b) = (town(&ground(&parts), &site), town(&ground(&parts), &site));
        assert_eq!(a.pieces.len(), b.pieces.len());
        assert!(a.pieces.iter().zip(&b.pieces).all(|(p, q)| p.at == q.at && p.kind == q.kind && p.angle == q.angle));
    }

    #[test]
    fn a_town_by_the_sea_stays_on_the_land_and_its_walls_stop_at_the_water() {
        let parts = flat(33);
        let site = Site { at: [32.6, 32.0], county: 1, pop: 150_000, walls: 2, port: true, seed: 3 };
        let built = town(&ground(&parts), &site);
        assert!(houses(&built).len() > 70);
        for p in built.pieces.iter().filter(|p| p.kind != Kind::Pier) {
            assert!(p.at[0] < 33.0, "{:?} at {:?} is in the sea", p.kind, p.at);
        }
        // Its piers run out from the shore into the water.
        let piers: Vec<&Piece> = built.pieces.iter().filter(|p| p.kind == Kind::Pier).collect();
        assert!(piers.len() >= 2, "{} piers", piers.len());
        assert!(piers.iter().all(|p| p.at[0] > 32.9 && p.at[0] < 33.5 && p.angle.cos() > 0.9), "{piers:?}");
    }

    #[test]
    fn walls_ring_the_town_with_gates_and_stone_walls_have_towers() {
        let parts = flat(W + 40);
        let count = |town: &Town, kind: Kind| town.pieces.iter().filter(|p| p.kind == kind).count();
        let plain =
            town(&ground(&parts), &Site { at: [32.0, 32.0], county: 1, pop: 80_000, walls: 1, port: false, seed: 5 });
        assert!(count(&plain, Kind::Wall) > 20 && count(&plain, Kind::Gate) >= 2 && count(&plain, Kind::Tower) == 0);
        let stone =
            town(&ground(&parts), &Site { at: [32.0, 32.0], county: 1, pop: 80_000, walls: 2, port: false, seed: 5 });
        assert!(count(&stone, Kind::Tower) >= 4 && count(&stone, Kind::Keep) == 0);
        let citadel =
            town(&ground(&parts), &Site { at: [32.0, 32.0], county: 1, pop: 80_000, walls: 3, port: false, seed: 5 });
        assert_eq!(count(&citadel, Kind::Keep), 1);
        // No house stands on the walls.
        for wall in stone.pieces.iter().filter(|p| p.kind == Kind::Wall) {
            for house in houses(&stone) {
                assert!(distance(wall.at, house.at) > 0.3 * LOT, "a house on the wall at {:?}", wall.at);
            }
        }
    }
}
