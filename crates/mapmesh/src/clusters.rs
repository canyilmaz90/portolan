//! Compact, regional town clusters for seats outside Italy (and far-zoom proxies for Italian built towns above the
//! height where `city.rs` stops drawing them): each seat is a continuous, edge-to-edge mass of small roofs around
//! narrow lanes and a central market square, densest at the core and thinning outward along the real road directions
//! leaving the seat, with regional roof forms and ground-contrasting palettes, kept off water and other counties.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::{PI, TAU};

use crate::city::{Geometry, Ground, P2, add, dot, length, mul, sub, turn, unit};
use crate::heights::HeightField;
use crate::rivers::River;

/// Regional architectural style for far/mid-zoom town clusters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RegionStyle {
    Mediterranean = 0,
    NorthEurope = 1,
    NearEast = 2,
    Japan = 3,
    EastAsia = 4,
    SouthAsia = 5,
    Africa = 6,
    Americas = 7,
}

impl RegionStyle {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::NorthEurope,
            2 => Self::NearEast,
            3 => Self::Japan,
            4 => Self::EastAsia,
            5 => Self::SouthAsia,
            6 => Self::Africa,
            7 => Self::Americas,
            _ => Self::Mediterranean,
        }
    }
}

/// Input description of one county seat for cluster generation.
#[derive(Clone, Debug)]
pub struct ClusterSeat {
    pub index: usize,
    pub at: P2,
    pub lon_lat: [f32; 2],
    pub county: u16,
    pub pop: f32,
    pub walls: u8,
    pub built: bool,
    pub region: RegionStyle,
}

/// Combined cluster meshes for one `block_size` x `block_size` map tile.
/// Non-built seats go into `buildings`/`aprons`; Italian built seats go into `built_buildings`/`built_aprons` so
/// `settlements.gd` can hide them completely below the height where `main` stops drawing built towns.
#[derive(Clone, Debug, Default)]
pub struct ClusterBlock {
    pub key: [i32; 2],
    pub buildings: Geometry,
    pub aprons: Geometry,
    pub built_buildings: Geometry,
    pub built_aprons: Geometry,
}

/// A river segment `(start, end, channel_half_width)`.
type RiverSeg = (P2, P2, f32);

/// Spatial hash of river segments for fast river-avoidance and bank-alignment queries across the whole map.
struct RiverGrid {
    cell: f32,
    cells: HashMap<(i32, i32), Vec<RiverSeg>>,
}

impl RiverGrid {
    fn new(rivers: &[River]) -> Self {
        let cell = 8.0;
        let mut cells: HashMap<(i32, i32), Vec<RiverSeg>> = HashMap::new();
        for river in rivers {
            // Match `river.gdshader` half-width plus meander allowance so houses never sit in river water.
            let half = 0.085 + 0.085 * river.weight;
            for w in river.points.windows(2) {
                let (a, b) = (w[0], w[1]);
                let x0 = (a[0].min(b[0]) / cell).floor() as i32;
                let x1 = (a[0].max(b[0]) / cell).floor() as i32;
                let y0 = (a[1].min(b[1]) / cell).floor() as i32;
                let y1 = (a[1].max(b[1]) / cell).floor() as i32;
                for iy in y0..=y1 {
                    for ix in x0..=x1 {
                        cells.entry((ix, iy)).or_default().push((a, b, half));
                    }
                }
            }
        }
        Self { cell, cells }
    }

    /// Nearest river segment point within `within`, returning `(distance, channel_half_width, unit_tangent)`.
    fn nearest(&self, p: P2, within: f32) -> Option<(f32, f32, P2)> {
        let cx = (p[0] / self.cell).floor() as i32;
        let cy = (p[1] / self.cell).floor() as i32;
        let reach = (within / self.cell).ceil() as i32;
        let mut best: Option<(f32, f32, P2)> = None;
        for iy in cy - reach..=cy + reach {
            for ix in cx - reach..=cx + reach {
                let Some(list) = self.cells.get(&(ix, iy)) else { continue };
                for &(a, b, half) in list {
                    let ab = sub(b, a);
                    let len2 = dot(ab, ab);
                    let f = if len2 > 1e-8 { (dot(sub(p, a), ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    let q = add(a, mul(ab, f));
                    let d = length(sub(p, q));
                    if d < within && best.is_none_or(|(bd, _, _)| d < bd) {
                        best = Some((d, half, unit(ab)));
                    }
                }
            }
        }
        best
    }

    fn clear_of_water(&self, p: P2, margin: f32) -> bool {
        self.nearest(p, 0.55).is_none_or(|(d, half, _)| d >= half + margin)
    }

    fn clearance(&self, p: P2) -> f32 {
        self.nearest(p, 1.5).map_or(1.5, |(d, half, _)| d - half)
    }
}

/// Deterministic fast PRNG (splitmix-style).
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(mix(seed ^ 0x9e37_79b9))
    }

    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        (mix(self.0) >> 8) as f32 / 16_777_216.0
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[((self.unit() * items.len() as f32) as usize).min(items.len() - 1)]
    }

    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

type Rgb = [f32; 3];

/// sRGB 0..1 to linear light (matching `city.rs`).
fn rgb(r: f32, g: f32, b: f32) -> Rgb {
    [r.powf(2.2), g.powf(2.2), b.powf(2.2)]
}

fn shade(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn srgb_pick(rng: &mut Rng, palette: &[(f32, f32, f32)]) -> Rgb {
    let (r, g, b) = rng.pick(palette);
    let jitter = rng.range(0.93, 1.07);
    rgb((r * jitter).min(0.98), (g * jitter).min(0.98), (b * jitter).min(0.98))
}

/// Reusable local occupancy grid (`CELL` map-pixel resolution) for O(1) non-overlapping block & street packing.
/// States: `0` free, `1` street/lane/square, `2` building footprint.
struct CellMap {
    cell: f32,
    dim: usize,
    origin: P2,
    data: Vec<u8>,
}

impl CellMap {
    const CELL: f32 = 0.024;
    const DIM: usize = 360; // Covers +-4.32 mp around the town center.

    fn new() -> Self {
        Self { cell: Self::CELL, dim: Self::DIM, origin: [0.0, 0.0], data: vec![0; Self::DIM * Self::DIM] }
    }

    fn reset(&mut self, center: P2, radius: f32) {
        let half = (self.dim as f32 * 0.5) * self.cell;
        self.origin = [center[0] - half, center[1] - half];
        let r_cells = ((radius / self.cell).ceil() as usize + 4).min(self.dim / 2);
        let mid = self.dim / 2;
        let y0 = mid.saturating_sub(r_cells);
        let y1 = (mid + r_cells).min(self.dim);
        let x0 = mid.saturating_sub(r_cells);
        let x1 = (mid + r_cells).min(self.dim);
        for y in y0..y1 {
            let row = y * self.dim;
            self.data[row + x0..row + x1].fill(0);
        }
    }

    fn bounds_for(&self, c: P2, axis: P2, half_l: f32, half_w: f32) -> (i32, i32, i32, i32) {
        let across = turn(axis);
        let rx = half_l * axis[0].abs() + half_w * across[0].abs();
        let ry = half_l * axis[1].abs() + half_w * across[1].abs();
        let x0 = ((c[0] - rx - self.origin[0]) / self.cell).floor() as i32;
        let x1 = ((c[0] + rx - self.origin[0]) / self.cell).ceil() as i32;
        let y0 = ((c[1] - ry - self.origin[1]) / self.cell).floor() as i32;
        let y1 = ((c[1] + ry - self.origin[1]) / self.cell).ceil() as i32;
        (x0, x1, y0, y1)
    }

    /// Returns true if the box clears streets (`1`) at `lane_scale` and existing buildings (`2`) at `bldg_scale`.
    fn is_free(&self, c: P2, axis: P2, half_l: f32, half_w: f32, lane_scale: f32, bldg_scale: f32) -> bool {
        let across = turn(axis);
        let max_s = lane_scale.max(bldg_scale);
        let (x0, x1, y0, y1) = self.bounds_for(c, axis, half_l * max_s, half_w * max_s);
        if x0 < 0 || y0 < 0 || x1 >= self.dim as i32 || y1 >= self.dim as i32 {
            return false;
        }
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let val = self.data[iy as usize * self.dim + ix as usize];
                if val == 0 {
                    continue;
                }
                let p =
                    [self.origin[0] + (ix as f32 + 0.5) * self.cell, self.origin[1] + (iy as f32 + 0.5) * self.cell];
                let d = sub(p, c);
                let s = if val == 1 { lane_scale } else { bldg_scale };
                if dot(d, axis).abs() <= half_l * s && dot(d, across).abs() <= half_w * s {
                    return false;
                }
            }
        }
        true
    }

    /// Stamps `val` (`1` for street/square, `2` for building) into cells covered by the rotated box.
    fn stamp(&mut self, c: P2, axis: P2, half_l: f32, half_w: f32, val: u8) {
        let across = turn(axis);
        let pad = if val == 1 { 0.25 * self.cell } else { 0.0 };
        let (x0, x1, y0, y1) = self.bounds_for(c, axis, half_l, half_w);
        let x0 = x0.max(0);
        let y0 = y0.max(0);
        let x1 = x1.min(self.dim as i32 - 1);
        let y1 = y1.min(self.dim as i32 - 1);
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let p =
                    [self.origin[0] + (ix as f32 + 0.5) * self.cell, self.origin[1] + (iy as f32 + 0.5) * self.cell];
                let d = sub(p, c);
                if dot(d, axis).abs() <= half_l + pad && dot(d, across).abs() <= half_w + pad {
                    let idx = iy as usize * self.dim + ix as usize;
                    self.data[idx] = self.data[idx].max(val);
                }
            }
        }
    }

    fn stamp_segment(&mut self, a: P2, b: P2, half_w: f32, val: u8) {
        let d = sub(b, a);
        let len = length(d);
        if len < 1e-4 {
            return;
        }
        let mid = mul(add(a, b), 0.5);
        self.stamp(mid, unit(d), len * 0.5, half_w, val);
    }
}

/// Spatial hash over all seats for fast Gabriel-neighbor road-direction lookup.
struct SeatGrid<'a> {
    cell: f32,
    seats: &'a [ClusterSeat],
    cells: HashMap<(i32, i32), Vec<usize>>,
}

impl<'a> SeatGrid<'a> {
    fn new(seats: &'a [ClusterSeat]) -> Self {
        let cell = 16.0;
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, s) in seats.iter().enumerate() {
            let key = ((s.at[0] / cell).floor() as i32, (s.at[1] / cell).floor() as i32);
            cells.entry(key).or_default().push(i);
        }
        Self { cell, seats, cells }
    }

    /// Finds 2..=5 outgoing road angles from `center` toward land-reachable Gabriel neighbors, bent gently along
    /// local valleys/coasts, plus coast-tangent fallback for isolated islands.
    fn road_angles(
        &self,
        seat: &ClusterSeat,
        ground: &Ground,
        rivers: &RiverGrid,
        center: P2,
        rng: &mut Rng,
    ) -> Vec<f32> {
        let cx = (center[0] / self.cell).floor() as i32;
        let cy = (center[1] / self.cell).floor() as i32;
        let reach = 26.0f32;
        let r_cells = (reach / self.cell).ceil() as i32;
        let mut cands: Vec<(f32, P2)> = Vec::new();
        for iy in cy - r_cells..=cy + r_cells {
            for ix in cx - r_cells..=cx + r_cells {
                let Some(list) = self.cells.get(&(ix, iy)) else { continue };
                for &j in list {
                    if j == seat.index {
                        continue;
                    }
                    let d = sub(self.seats[j].at, center);
                    let dist2 = dot(d, d);
                    if dist2 > 0.25 && dist2 <= reach * reach {
                        cands.push((dist2, self.seats[j].at));
                    }
                }
            }
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0));
        cands.truncate(20);

        let max_roads = if seat.pop >= 120_000.0 {
            5
        } else if seat.pop >= 30_000.0 {
            4
        } else {
            3
        };

        let mut angles: Vec<f32> = Vec::new();
        for (idx, &(d2_ab, target)) in cands.iter().enumerate() {
            // Gabriel condition: no closer candidate inside the circle on center..target.
            let mid = mul(add(center, target), 0.5);
            let r2 = d2_ab * 0.25;
            let blocked = cands[..idx].iter().any(|&(_, other)| {
                let dm = sub(other, mid);
                dot(dm, dm) < r2 * 0.92
            });
            if blocked {
                continue;
            }
            // Skip neighbors across open sea water.
            let mut sea = false;
            for k in 1..=4 {
                let f = k as f32 / 5.0;
                let probe = [center[0] + (target[0] - center[0]) * f, center[1] + (target[1] - center[1]) * f];
                if shore_at(ground, probe) < -0.18 {
                    sea = true;
                    break;
                }
            }
            if sea {
                continue;
            }
            let base_ang = (target[1] - center[1]).atan2(target[0] - center[0]);
            let best_ang = pick_valley_angle(ground, rivers, center, base_ang);
            if angles.iter().all(|&a| angle_diff(a, best_ang).abs() > 0.48) {
                angles.push(best_ang);
                if angles.len() >= max_roads {
                    break;
                }
            }
        }

        // Fallback if coastal/island seat has fewer than 2 land roads: add coast tangent / primary axis.
        if angles.len() < 2 {
            let ax = primary_axis(ground, rivers, center, rng);
            let a0 = ax[1].atan2(ax[0]);
            for off in [0.0, PI, PI * 0.5] {
                let cand = pick_valley_angle(ground, rivers, center, a0 + off);
                if angles.iter().all(|&a| angle_diff(a, cand).abs() > 0.48) {
                    let probe = [center[0] + cand.cos() * 0.6, center[1] + cand.sin() * 0.6];
                    if shore_at(ground, probe) > 0.05 {
                        angles.push(cand);
                        if angles.len() >= 2 {
                            break;
                        }
                    }
                }
            }
        }
        if angles.is_empty() {
            let ax = primary_axis(ground, rivers, center, rng);
            angles.push(ax[1].atan2(ax[0]));
        }
        angles
    }
}

fn angle_diff(a: f32, b: f32) -> f32 {
    (a - b + PI).rem_euclid(TAU) - PI
}

/// Scores 5 small offsets around `base_ang` to bend outgoing roads along dry valley floors instead of sea or ridges.
fn pick_valley_angle(ground: &Ground, rivers: &RiverGrid, center: P2, base_ang: f32) -> f32 {
    let h0 = ground.heights.surface_at(center[0], center[1]);
    let mut best = (f32::MAX, base_ang);
    for off in [-0.36f32, -0.18, 0.0, 0.18, 0.36] {
        let ang = base_ang + off;
        let p1 = [center[0] + ang.cos() * 0.75, center[1] + ang.sin() * 0.75];
        let p2 = [center[0] + ang.cos() * 1.50, center[1] + ang.sin() * 1.50];
        let s1 = shore_at(ground, p1);
        let s2 = shore_at(ground, p2);
        let water_pen = if s1 < 0.08 { 5000.0 } else { 0.0 } + if s2 < 0.05 { 3000.0 } else { 0.0 };
        let riv_pen = if !rivers.clear_of_water(p1, 0.05) { 800.0 } else { 0.0 };
        let climb = (ground.heights.surface_at(p1[0], p1[1]) - h0).abs()
            + 0.7 * (ground.heights.surface_at(p2[0], p2[1]) - h0).abs();
        let cost = water_pen + riv_pen + climb + off.abs() * 140.0;
        if cost < best.0 {
            best = (cost, ang);
        }
    }
    best.1
}

fn append_geometry(dst: &mut Geometry, src: &Geometry) {
    if src.positions.is_empty() {
        return;
    }
    let base = dst.positions.len() as u32;
    dst.positions.extend_from_slice(&src.positions);
    dst.normals.extend_from_slice(&src.normals);
    dst.colors.extend_from_slice(&src.colors);
    dst.uvs.extend_from_slice(&src.uvs);
    dst.feet.extend_from_slice(&src.feet);
    dst.indices.extend(src.indices.iter().map(|&i| base + i));
}

/// Generates compact, regional town cluster meshes for all `seats`, grouped by `block_size` x `block_size` map tiles.
#[allow(clippy::too_many_arguments)]
pub fn build_clusters(
    ids: &[u8],
    coast: &[u8],
    width: usize,
    height: usize,
    zero: f32,
    steps: f32,
    heights: &HeightField,
    relief: &HeightField,
    rivers: &[River],
    seats: &[ClusterSeat],
    block_size: f32,
) -> Vec<ClusterBlock> {
    let river_grid = RiverGrid::new(rivers);
    let seat_grid = SeatGrid::new(seats);
    let ground =
        Ground { width, height, ids, coast, zero, steps, heights, relief, anchor: [0.0, 0.0], scale: 1.0, wet: None };
    let n_threads =
        if seats.len() >= 128 { std::thread::available_parallelism().map_or(1, |n| n.get().min(12)) } else { 1 };
    if n_threads <= 1 {
        let mut cell_map = CellMap::new();
        let mut blocks: BTreeMap<[i32; 2], ClusterBlock> = BTreeMap::new();
        for seat in seats {
            let key = [(seat.at[0] / block_size).floor() as i32, (seat.at[1] / block_size).floor() as i32];
            let block = blocks.entry(key).or_insert_with(|| ClusterBlock { key, ..Default::default() });
            build_one(&ground, &river_grid, &seat_grid, &mut cell_map, seat, block);
        }
        return blocks.into_values().collect();
    }

    let chunk_len = seats.len().div_ceil(n_threads);
    let (ground_ref, river_ref, seat_ref) = (&ground, &river_grid, &seat_grid);
    let partial: Vec<BTreeMap<[i32; 2], ClusterBlock>> = std::thread::scope(|scope| {
        let handles: Vec<_> = seats
            .chunks(chunk_len)
            .map(|chunk| {
                scope.spawn(move || {
                    let mut cell_map = CellMap::new();
                    let mut local: BTreeMap<[i32; 2], ClusterBlock> = BTreeMap::new();
                    for seat in chunk {
                        let key = [(seat.at[0] / block_size).floor() as i32, (seat.at[1] / block_size).floor() as i32];
                        let block = local.entry(key).or_insert_with(|| ClusterBlock { key, ..Default::default() });
                        build_one(ground_ref, river_ref, seat_ref, &mut cell_map, seat, block);
                    }
                    local
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("cluster worker panicked")).collect()
    });

    let mut merged: BTreeMap<[i32; 2], ClusterBlock> = BTreeMap::new();
    for map in partial {
        for (key, part) in map {
            let dst = merged.entry(key).or_insert_with(|| ClusterBlock { key, ..Default::default() });
            append_geometry(&mut dst.buildings, &part.buildings);
            append_geometry(&mut dst.aprons, &part.aprons);
            append_geometry(&mut dst.built_buildings, &part.built_buildings);
            append_geometry(&mut dst.built_aprons, &part.built_aprons);
        }
    }
    merged.into_values().collect()
}

fn county_at(ground: &Ground, p: P2) -> u16 {
    let col = (p[0].floor() as i64).rem_euclid(ground.width as i64) as usize;
    let row = (p[1].floor().max(0.0) as usize).min(ground.height - 1);
    let i = (row * ground.width + col) * 2;
    u16::from_le_bytes([ground.ids[i], ground.ids[i + 1]])
}

fn shore_at(ground: &Ground, p: P2) -> f32 {
    crate::coast::smooth_coast(ground.coast, ground.width, ground.height, ground.zero, ground.steps, p[0], p[1])
}

/// Finds a dry, river-free land anchor inside `seat.county` so coastal/delta seats never sit in water.
fn dry_anchor(ground: &Ground, rivers: &RiverGrid, seat: &ClusterSeat) -> P2 {
    let clearance = |p: P2| -> f32 { shore_at(ground, p).min(rivers.clearance(p)) };
    let ok = |p: P2| -> bool {
        let c = county_at(ground, p);
        (c == seat.county || c == 0) && clearance(p) >= 0.36
    };
    if ok(seat.at) {
        return seat.at;
    }
    let mut best = (f32::MIN, seat.at);
    for ring in 1..=14 {
        let r = 0.20 * ring as f32;
        let steps = 8 + ring * 4;
        for s in 0..steps {
            let a = TAU * s as f32 / steps as f32;
            let p = [seat.at[0] + a.cos() * r, seat.at[1] + a.sin() * r];
            let c = county_at(ground, p);
            if c != seat.county && c != 0 {
                continue;
            }
            let clr = clearance(p);
            let score = clr.min(0.65) - 0.08 * r;
            if score > best.0 {
                best = (score, p);
            }
            if clr >= 0.48 {
                return p;
            }
        }
    }
    best.1
}

/// Chooses the town's natural orientation from nearby coast tangent, river tangent, terrain contour, or seed.
fn primary_axis(ground: &Ground, rivers: &RiverGrid, at: P2, rng: &mut Rng) -> P2 {
    let sh = shore_at(ground, at);
    if sh < 1.3 {
        let e = 0.35;
        let gx = shore_at(ground, [at[0] + e, at[1]]) - shore_at(ground, [at[0] - e, at[1]]);
        let gy = shore_at(ground, [at[0], at[1] + e]) - shore_at(ground, [at[0], at[1] - e]);
        if gx * gx + gy * gy > 1e-5 {
            return unit([-gy, gx]);
        }
    }
    if let Some((_, _, tangent)) = rivers.nearest(at, 1.1) {
        return tangent;
    }
    let e = 0.6;
    let hx = ground.heights.surface_at(at[0] + e, at[1]) - ground.heights.surface_at(at[0] - e, at[1]);
    let hy = ground.heights.surface_at(at[0], at[1] + e) - ground.heights.surface_at(at[0], at[1] - e);
    if hx * hx + hy * hy > (2.0 * e * 90.0).powi(2) {
        return unit([-hy, hx]);
    }
    let a = rng.range(0.0, TAU);
    [a.cos(), a.sin()]
}

/// One crooked outgoing road polyline from `center` out to `reach`.
fn trace_road_spine(
    ground: &Ground,
    rivers: &RiverGrid,
    seat: &ClusterSeat,
    center: P2,
    start_ang: f32,
    reach: f32,
    rng: &mut Rng,
) -> Vec<P2> {
    let mut pts = vec![center];
    let mut cur = center;
    let mut ang = start_ang;
    let step = 0.30;
    let n_steps = (reach / step).ceil() as usize;
    for _ in 0..n_steps {
        ang += rng.range(-0.14, 0.14);
        let next = [cur[0] + ang.cos() * step, cur[1] + ang.sin() * step];
        let c = county_at(ground, next);
        if (c != seat.county && c != 0) || shore_at(ground, next) < 0.08 || !rivers.clear_of_water(next, 0.04) {
            break;
        }
        pts.push(next);
        cur = next;
    }
    pts
}

fn build_one(
    ground: &Ground,
    rivers: &RiverGrid,
    seat_grid: &SeatGrid<'_>,
    cells: &mut CellMap,
    seat: &ClusterSeat,
    block: &mut ClusterBlock,
) {
    let mut rng = Rng::new((seat.index as u32).wrapping_mul(7919).wrapping_add(17));
    let center = dry_anchor(ground, rivers, seat);
    let pop = seat.pop.max(1000.0);

    // Clear population hierarchy: market towns (~0.42..0.58 mp core radius) vs Paris (~0.92) vs Cairo/Kyoto (~1.42..1.75).
    let pop_s = (pop / 10_000.0).powf(0.42);
    let core_r = (0.20 + 0.20 * pop_s).clamp(0.34, 1.75);
    let arm_reach = (core_r * rng.range(1.90, 2.35)).min(3.95);
    let check_shore = shore_at(ground, center) <= arm_reach + 0.45;
    let check_river = rivers.clearance(center) <= arm_reach + 0.45;

    cells.reset(center, arm_reach + 0.35);

    let mut road_angles = seat_grid.road_angles(seat, ground, rivers, center, &mut rng);
    road_angles.sort_by(|a, b| a.total_cmp(b));
    let main_angle = road_angles[0];
    let main_axis = [main_angle.cos(), main_angle.sin()];

    let (buildings_out, aprons_out) = if seat.built {
        (&mut block.built_buildings, &mut block.built_aprons)
    } else {
        (&mut block.buildings, &mut block.aprons)
    };
    let seat_tag = if seat.built { 1.0 } else { 0.0 };

    // Irregular core outline pulled out along outgoing road angles (no circle, no ring).
    let p2 = rng.range(0.0, TAU);
    let p3 = rng.range(0.0, TAU);
    let p5 = rng.range(0.0, TAU);
    let e = 0.35;
    let inland_grad = [
        shore_at(ground, [center[0] + e, center[1]]) - shore_at(ground, [center[0] - e, center[1]]),
        shore_at(ground, [center[0], center[1] + e]) - shore_at(ground, [center[0], center[1] - e]),
    ];
    let near_shore = shore_at(ground, center) < 1.1 && length(inland_grad) > 1e-4;
    let inland_dir = if near_shore { unit(inland_grad) } else { [0.0, 0.0] };

    let core_reach_at = |ang: f32| -> f32 {
        let wave = 1.0
            + 0.14 * (2.0 * (ang - main_angle) + p2).cos()
            + 0.11 * (3.0 * ang + p3).cos()
            + 0.07 * (5.0 * ang + p5).cos();
        let mut road_pull = 0.0f32;
        for &ra in &road_angles {
            let da = angle_diff(ang, ra).abs();
            road_pull = road_pull.max(0.20 * (-da * da / 0.16).exp());
        }
        let shore_bias = if near_shore {
            let d = dot([ang.cos(), ang.sin()], inland_dir);
            if d < -0.2 { 0.72 } else { 1.0 + 0.12 * d }
        } else {
            1.0
        };
        core_r * (wave + road_pull) * shore_bias
    };

    let valid_spot = |p: P2, ax: P2, half_l: f32, half_w: f32| -> bool {
        let pts = corners(p, ax, half_l * 1.18, half_w * 1.18);
        for q in [p, pts[0], pts[1], pts[2], pts[3]] {
            let c = county_at(ground, q);
            if c != seat.county && c != 0 {
                return false;
            }
            if check_shore && shore_at(ground, q) < 0.08 {
                return false;
            }
            if check_river && !rivers.clear_of_water(q, 0.09) {
                return false;
            }
        }
        true
    };

    // 1. Central market square (open plaza at the heart, aligned with main_axis).
    let sq_off = [rng.range(-0.05, 0.05) * core_r, rng.range(-0.05, 0.05) * core_r];
    let sq_pos = add(center, sq_off);
    let sq_hw = (0.085 * core_r).clamp(0.05, 0.15);
    let sq_hl = sq_hw * rng.range(1.15, 1.45);
    cells.stamp(sq_pos, main_axis, sq_hl, sq_hw, 1);

    // 2. Trace outgoing road spines and stamp street corridors so houses pack up to them without blocking lanes.
    let spines: Vec<(f32, Vec<P2>)> = road_angles
        .iter()
        .map(|&ra| (ra, trace_road_spine(ground, rivers, seat, center, ra, arm_reach, &mut rng)))
        .collect();
    for (_, pts) in &spines {
        for w in pts.windows(2) {
            cells.stamp_segment(w[0], w[1], 0.022, 1);
        }
    }

    // Add staggered interior cross-lanes between adjacent spines (independently placed per sector, never a ring).
    let mut cross_lanes: Vec<[P2; 2]> = Vec::new();
    if spines.len() >= 2 {
        for i in 0..spines.len() {
            let j = (i + 1) % spines.len();
            let a0 = spines[i].0;
            let a1 = spines[j].0;
            let gap = (a1 - a0).rem_euclid(TAU);
            if gap < 0.35 || gap > PI * 1.15 {
                continue;
            }
            let mid_ang = a0 + gap * 0.5;
            let r_mid = core_reach_at(mid_ang);
            let tiers = if core_r >= 1.15 { [0.46, 0.78].as_slice() } else { [0.58].as_slice() };
            for &frac in tiers {
                let r_a = r_mid * (frac + rng.range(-0.08, 0.08));
                let r_b = r_mid * (frac + rng.range(-0.08, 0.08));
                let pa = [center[0] + a0.cos() * r_a, center[1] + a0.sin() * r_a];
                let pb = [center[0] + a1.cos() * r_b, center[1] + a1.sin() * r_b];
                if length(sub(pb, pa)) > 0.18 && valid_spot(mul(add(pa, pb), 0.5), main_axis, 0.04, 0.04) {
                    cells.stamp_segment(pa, pb, 0.017, 1);
                    cross_lanes.push([pa, pb]);
                }
            }
        }
    }

    let mut house_pts: Vec<P2> = Vec::with_capacity(180);

    // 3. Focal civic/religious landmark facing the market square (plus a secondary spire/dome in great cities).
    let lm_side = turn(main_axis);
    let (lm_hw, lm_hl) = match seat.region {
        RegionStyle::NearEast => {
            ((0.068 * (0.75 + 0.32 * core_r)).clamp(0.065, 0.135), (0.082 * (0.75 + 0.32 * core_r)).clamp(0.080, 0.160))
        }
        RegionStyle::Japan | RegionStyle::EastAsia => {
            ((0.060 * (0.75 + 0.30 * core_r)).clamp(0.058, 0.120), (0.075 * (0.75 + 0.30 * core_r)).clamp(0.072, 0.150))
        }
        _ => {
            ((0.054 * (0.75 + 0.30 * core_r)).clamp(0.052, 0.115), (0.085 * (0.75 + 0.30 * core_r)).clamp(0.082, 0.170))
        }
    };
    let lm_pos = add(sq_pos, mul(lm_side, sq_hw + lm_hw + 0.015));
    if valid_spot(lm_pos, main_axis, lm_hl, lm_hw) {
        let lot = Lot { center: lm_pos, axis: main_axis, half_l: lm_hl, half_w: lm_hw, height: 0.076, seat_tag };
        emit_landmark(&mut MeshOut(buildings_out), &mut rng, seat, &lot);
        cells.stamp(lm_pos, main_axis, lm_hl, lm_hw, 2);
        house_pts.push(lm_pos);
    }

    // House size scales gently with city size (0.06..0.10 mp) so great cities hold many edge-to-edge small roofs
    // without sub-pixel triangle overload at mid/far zoom.
    let h_scale = 1.06 + 0.16 * (core_r - 0.40).clamp(0.0, 1.35);

    // Helper to attempt placing one touching house lot into `cells` and `buildings_out`.
    let try_place = |cells: &mut CellMap,
                     out: &mut Geometry,
                     pts_out: &mut Vec<P2>,
                     rng: &mut Rng,
                     pos: P2,
                     street_u: P2,
                     street_n: P2,
                     front_w: f32,
                     deep: f32,
                     stories: f32,
                     courtyard_ok: bool,
                     skip_side_a: bool,
                     skip_side_b: bool|
     -> bool {
        let (ax, hl, hw) = match seat.region {
            RegionStyle::NorthEurope if rng.chance(0.58) => (street_n, deep * 0.50, front_w * 0.50),
            RegionStyle::Japan if rng.chance(0.72) => (street_n, deep * 0.52, front_w * 0.48),
            _ => (street_u, front_w * 0.50, deep * 0.50),
        };
        // Strictly avoid lanes/square (`1` at 0.90) and prevent overlapping duplicates (`2` at 0.82); eaves touch cleanly.
        if !cells.is_free(pos, ax, hl, hw, 0.90, 0.82) {
            return false;
        }
        if !valid_spot(pos, ax, hl, hw) {
            return false;
        }
        cells.stamp(pos, ax, hl * 0.92, hw * 0.92, 2);
        let lot = Lot { center: pos, axis: ax, half_l: hl, half_w: hw, height: 0.052 * stories, seat_tag };
        emit_house(&mut MeshOut(out), rng, seat, &lot, courtyard_ok, skip_side_a, skip_side_b);
        pts_out.push(pos);
        true
    };

    // 4. Street-fronting wall-to-wall terraces inside the core along road spines & cross-lanes.
    let mut emit_street_row =
        |a: P2, b: P2, street_half: f32, side: f32, max_r: f32, fill_prob: f32, core_dense: bool| {
            let ab = sub(b, a);
            let len = length(ab);
            if len < 0.08 {
                return;
            }
            let u = mul(ab, 1.0 / len);
            let n = mul(turn(u), side);
            let mut s = 0.02;
            let mut prev_placed = false;
            while s < len - 0.04 {
                let fw = rng.range(0.052, 0.078) * h_scale;
                let deep = rng.range(0.058, 0.092) * h_scale;
                let c_pos = add(add(a, mul(u, s + fw * 0.5)), mul(n, street_half + deep * 0.5));
                let r = length(sub(c_pos, center));
                if r <= max_r && rng.chance(fill_prob) {
                    let frac = (r / core_r.max(0.3)).clamp(0.0, 1.2);
                    let stories = if frac < 0.4 && pop >= 30_000.0 {
                        rng.range(1.15, 1.55)
                    } else if core_dense {
                        rng.range(0.85, 1.20)
                    } else {
                        rng.range(0.68, 0.95)
                    };
                    let ok = try_place(
                        cells,
                        buildings_out,
                        &mut house_pts,
                        &mut rng,
                        c_pos,
                        u,
                        n,
                        fw,
                        deep,
                        stories,
                        core_dense && fw > 0.068 && deep > 0.070,
                        prev_placed && seat.region != RegionStyle::NorthEurope && seat.region != RegionStyle::Japan,
                        false,
                    );
                    prev_placed = ok;
                } else {
                    prev_placed = false;
                }
                s += fw;
            }
        };

    // Core road frontages.
    for (_, pts) in &spines {
        for w in pts.windows(2) {
            let mid_ang = (w[0][1] - center[1]).atan2(w[0][0] - center[0]);
            let r_limit = core_reach_at(mid_ang);
            if length(sub(w[0], center)) < r_limit {
                emit_street_row(w[0], w[1], 0.022, 1.0, r_limit * 1.06, 0.94, true);
                emit_street_row(w[0], w[1], 0.022, -1.0, r_limit * 1.06, 0.94, true);
            }
        }
    }

    // Cross-lane frontages.
    for &[pa, pb] in &cross_lanes {
        emit_street_row(pa, pb, 0.017, 1.0, core_r * 1.28, 0.92, true);
        emit_street_row(pa, pb, 0.017, -1.0, core_r * 1.28, 0.92, true);
    }

    // 5. Dense interior wedge fill: pack touching urban blocks inside the irregular core boundary so no empty
    // green holes remain between the radial streets; each sector aligns with its nearest road spine.
    let row_step = 0.088 * h_scale;
    let col_step = 0.082 * h_scale;
    let max_core = core_r * 1.38;
    let n_rows = (max_core * 2.0 / row_step).ceil() as i32;
    for ry in -n_rows / 2..=n_rows / 2 {
        let offset_y = ry as f32 * row_step;
        let row_dir = main_axis;
        let row_perp = turn(row_dir);
        let mut s = -max_core;
        while s <= max_core {
            let w = col_step * rng.range(0.92, 1.16);
            let deep = row_step * rng.range(0.92, 1.12);
            let pos = add(
                center,
                add(mul(row_dir, s + rng.range(-0.005, 0.005)), mul(row_perp, offset_y + rng.range(-0.005, 0.005))),
            );
            s += w;
            let d_vec = sub(pos, center);
            let dist = length(d_vec);
            if dist < 0.06 {
                continue;
            }
            let ang = d_vec[1].atan2(d_vec[0]);
            let r_lim = core_reach_at(ang);
            if dist > r_lim {
                continue;
            }
            let frac = dist / r_lim.max(0.2);
            // Solid wall-to-wall core (only tiny rare inner courtyards near the outer rim).
            let density = if frac < 0.78 { 0.98 } else { 0.86 };
            if !rng.chance(density) {
                continue;
            }
            // Align locally to the nearest radial road spine for organic quarter grain (never one rigid city-wide grid).
            let local_ang = spines
                .iter()
                .min_by(|a, b| angle_diff(ang, a.0).abs().total_cmp(&angle_diff(ang, b.0).abs()))
                .map_or(main_angle, |sp| sp.0);
            let local_u = [local_ang.cos(), local_ang.sin()];
            let local_n = turn(local_u);
            let stories = if frac < 0.35 && pop >= 30_000.0 {
                rng.range(1.15, 1.55)
            } else if frac < 0.75 {
                rng.range(0.88, 1.18)
            } else {
                rng.range(0.72, 0.98)
            };
            let courtyard = w > 0.066 && deep > 0.070 && rng.chance(0.50);
            try_place(
                cells,
                buildings_out,
                &mut house_pts,
                &mut rng,
                pos,
                local_u,
                local_n,
                w,
                deep,
                stories,
                courtyard,
                false,
                false,
            );
        }
    }

    // 6. Thinning borghi / suburb ribbons along the outgoing road spines past the core out to `arm_reach`.
    for (_, pts) in &spines {
        for w in pts.windows(2) {
            let ab = sub(w[1], w[0]);
            let seg_len = length(ab);
            if seg_len < 0.05 {
                continue;
            }
            let u = mul(ab, 1.0 / seg_len);
            for &side in &[-1.0f32, 1.0f32] {
                let n = mul(turn(u), side);
                let mut s = 0.02;
                while s < seg_len - 0.03 {
                    let fw = rng.range(0.044, 0.064) * h_scale;
                    let deep = rng.range(0.046, 0.070) * h_scale;
                    let setback = 0.018 + rng.range(0.0, 0.018);
                    let pos = add(add(w[0], mul(u, s + fw * 0.5)), mul(n, setback + deep * 0.5));
                    s += fw * rng.range(0.95, 1.28);
                    let dist = length(sub(pos, center));
                    let ang = (pos[1] - center[1]).atan2(pos[0] - center[0]);
                    let r_core = core_reach_at(ang);
                    if dist < r_core * 0.80 || dist > arm_reach {
                        continue;
                    }
                    let t = ((dist - r_core * 0.80) / (arm_reach - r_core * 0.80).max(0.2)).clamp(0.0, 1.0);
                    let prob = 0.90 * (1.0 - t) + 0.24 * t;
                    if !rng.chance(prob) {
                        continue;
                    }
                    let jit = rng.range(-0.12, 0.12);
                    let j_u = [u[0] * jit.cos() - u[1] * jit.sin(), u[0] * jit.sin() + u[1] * jit.cos()];
                    let j_n = turn(j_u);
                    let stories = rng.range(0.65, 0.92);
                    try_place(
                        cells,
                        buildings_out,
                        &mut house_pts,
                        &mut rng,
                        pos,
                        j_u,
                        j_n,
                        fw,
                        deep,
                        stories,
                        false,
                        false,
                        false,
                    );
                }
            }
        }
    }

    // 7. Trodden ground apron hugging the irregular core + road arms + paved market square.
    if !house_pts.is_empty() {
        emit_apron(aprons_out, &house_pts, &spines, center, core_r, sq_pos, main_axis, sq_hl, sq_hw, seat_tag);
    }
}

fn regional_wall(rng: &mut Rng, region: RegionStyle) -> Rgb {
    match region {
        RegionStyle::Mediterranean => srgb_pick(rng, &[(0.82, 0.76, 0.66), (0.76, 0.69, 0.59), (0.72, 0.62, 0.51)]),
        RegionStyle::NorthEurope => srgb_pick(rng, &[(0.78, 0.73, 0.64), (0.71, 0.65, 0.56), (0.65, 0.58, 0.49)]),
        RegionStyle::NearEast => srgb_pick(rng, &[(0.82, 0.74, 0.60), (0.75, 0.66, 0.52), (0.86, 0.79, 0.66)]),
        RegionStyle::Japan => srgb_pick(rng, &[(0.84, 0.80, 0.73), (0.74, 0.69, 0.62), (0.64, 0.56, 0.48)]),
        RegionStyle::EastAsia => srgb_pick(rng, &[(0.76, 0.73, 0.67), (0.66, 0.62, 0.56)]),
        RegionStyle::SouthAsia => srgb_pick(rng, &[(0.79, 0.71, 0.59), (0.73, 0.64, 0.52)]),
        RegionStyle::Africa => srgb_pick(rng, &[(0.71, 0.59, 0.44), (0.63, 0.51, 0.37)]),
        RegionStyle::Americas => srgb_pick(rng, &[(0.75, 0.67, 0.54), (0.67, 0.58, 0.46)]),
    }
}

fn regional_roof(rng: &mut Rng, seat: &ClusterSeat) -> Rgb {
    match seat.region {
        RegionStyle::Mediterranean => srgb_pick(
            rng,
            &[
                (0.70, 0.43, 0.31),
                (0.75, 0.49, 0.35),
                (0.64, 0.39, 0.29),
                (0.78, 0.54, 0.40),
                (0.68, 0.45, 0.34),
                (0.73, 0.52, 0.40),
            ],
        ),
        RegionStyle::NorthEurope => {
            // Mix of light-medium weathered slate, warm straw thatch, and clay tile (clearly lighter than forest valleys).
            let slate_share = if seat.lon_lat[0] < 16.0 && seat.lon_lat[1] < 56.0 { 0.48 } else { 0.28 };
            if rng.chance(slate_share) {
                srgb_pick(rng, &[(0.55, 0.58, 0.63), (0.61, 0.64, 0.68), (0.50, 0.53, 0.58), (0.66, 0.68, 0.72)])
            } else if rng.chance(0.72) {
                srgb_pick(rng, &[(0.72, 0.61, 0.44), (0.66, 0.56, 0.40), (0.76, 0.66, 0.49), (0.61, 0.51, 0.37)])
            } else {
                srgb_pick(rng, &[(0.68, 0.47, 0.36), (0.63, 0.43, 0.33), (0.72, 0.51, 0.39)])
            }
        }
        RegionStyle::NearEast => srgb_pick(
            rng,
            &[
                (0.80, 0.72, 0.57),
                (0.75, 0.66, 0.51),
                (0.85, 0.78, 0.64),
                (0.70, 0.61, 0.47),
                (0.83, 0.74, 0.60),
                (0.77, 0.65, 0.50),
            ],
        ),
        // Japanese weathered silver-grey kawara/shingle, warm cedar hiwadabuki, and pale thatch (reads cleanly against dark woods).
        RegionStyle::Japan => srgb_pick(
            rng,
            &[
                (0.62, 0.56, 0.49),
                (0.69, 0.63, 0.55),
                (0.58, 0.58, 0.60),
                (0.73, 0.66, 0.53),
                (0.64, 0.59, 0.53),
                (0.55, 0.51, 0.47),
            ],
        ),
        RegionStyle::EastAsia => {
            srgb_pick(rng, &[(0.52, 0.55, 0.60), (0.59, 0.62, 0.67), (0.47, 0.50, 0.55), (0.64, 0.66, 0.70)])
        }
        RegionStyle::SouthAsia => {
            srgb_pick(rng, &[(0.72, 0.56, 0.42), (0.66, 0.57, 0.43), (0.76, 0.67, 0.52), (0.61, 0.51, 0.39)])
        }
        RegionStyle::Africa => {
            srgb_pick(rng, &[(0.69, 0.57, 0.40), (0.74, 0.62, 0.44), (0.62, 0.51, 0.36), (0.78, 0.67, 0.49)])
        }
        RegionStyle::Americas => {
            srgb_pick(rng, &[(0.68, 0.58, 0.44), (0.75, 0.65, 0.50), (0.61, 0.52, 0.39), (0.79, 0.71, 0.57)])
        }
    }
}

fn corners(center: P2, axis: P2, half_l: f32, half_w: f32) -> [P2; 4] {
    let across = turn(axis);
    let dl = mul(axis, half_l);
    let dw = mul(across, half_w);
    [sub(sub(center, dl), dw), sub(add(center, dl), dw), add(add(center, dl), dw), add(sub(center, dl), dw)]
}

/// Building footprint specification for mesh emission.
struct Lot {
    center: P2,
    axis: P2,
    half_l: f32,
    half_w: f32,
    height: f32,
    seat_tag: f32,
}

impl Lot {
    fn foot(&self) -> [f32; 4] {
        [self.center[0], self.center[1], self.seat_tag, 1.0]
    }
}

/// Thin wrapper around `Geometry` for pushing flat-shaded quads and triangles.
struct MeshOut<'a>(&'a mut Geometry);

impl MeshOut<'_> {
    fn quad(&mut self, pts: [[f32; 3]; 4], cols: [[f32; 4]; 4], foot: [f32; 4]) {
        let n = face_normal(pts[0], pts[1], pts[2]);
        let base = self.0.positions.len() as u32;
        self.0.positions.extend_from_slice(&pts);
        self.0.normals.extend_from_slice(&[n, n, n, n]);
        self.0.colors.extend_from_slice(&cols);
        self.0.uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        self.0.feet.extend_from_slice(&[foot, foot, foot, foot]);
        self.0.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    fn tri(&mut self, pts: [[f32; 3]; 3], cols: [[f32; 4]; 3], foot: [f32; 4]) {
        let n = face_normal(pts[0], pts[1], pts[2]);
        let base = self.0.positions.len() as u32;
        self.0.positions.extend_from_slice(&pts);
        self.0.normals.extend_from_slice(&[n, n, n]);
        self.0.colors.extend_from_slice(&cols);
        self.0.uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]]);
        self.0.feet.extend_from_slice(&[foot, foot, foot]);
        self.0.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn walls_masked(&mut self, pts: &[P2; 4], h: f32, wall: Rgb, foot: [f32; 4], mask: [bool; 4]) {
        let lo = rgba(shade(wall, 0.65), 0.0);
        let hi = rgba(wall, 0.0);
        for (i, &emit) in mask.iter().enumerate() {
            if !emit {
                continue;
            }
            let (a, b) = (pts[i], pts[(i + 1) % 4]);
            self.quad([[a[0], 0.0, a[1]], [b[0], 0.0, b[1]], [b[0], h, b[1]], [a[0], h, a[1]]], [lo, lo, hi, hi], foot);
        }
    }

    fn walls(&mut self, pts: &[P2; 4], h: f32, wall: Rgb, foot: [f32; 4]) {
        self.walls_masked(pts, h, wall, foot, [true; 4]);
    }
}

fn face_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    [n[0] / len, n[1] / len, n[2] / len]
}

fn rgba(c: Rgb, kind: f32) -> [f32; 4] {
    [c[0], c[1], c[2], kind]
}

fn emit_house(
    out: &mut MeshOut<'_>,
    rng: &mut Rng,
    seat: &ClusterSeat,
    lot: &Lot,
    courtyard_ok: bool,
    skip_side_a: bool,
    skip_side_b: bool,
) {
    let wall = regional_wall(rng, seat.region);
    let roof = regional_roof(rng, seat);
    let foot = lot.foot();
    let h = lot.height;
    let pts = corners(lot.center, lot.axis, lot.half_l, lot.half_w);

    if seat.region == RegionStyle::NearEast {
        // Near Eastern flat mudbrick/limestone blocks: lean 6-quad courtyard compounds in core, 5-quad flat blocks outward.
        out.walls_masked(&pts, h, wall, foot, [true, !skip_side_b, true, !skip_side_a]);
        let top = rgba(roof, 1.0);
        out.quad(
            [
                [pts[0][0], h, pts[0][1]],
                [pts[1][0], h, pts[1][1]],
                [pts[2][0], h, pts[2][1]],
                [pts[3][0], h, pts[3][1]],
            ],
            [top, top, top, top],
            foot,
        );
        if courtyard_ok {
            let court = rgba(shade(roof, 0.34), 1.0);
            let inner = corners(lot.center, lot.axis, lot.half_l * 0.44, lot.half_w * 0.44);
            out.quad(
                [
                    [inner[0][0], h + 0.002, inner[0][1]],
                    [inner[1][0], h + 0.002, inner[1][1]],
                    [inner[2][0], h + 0.002, inner[2][1]],
                    [inner[3][0], h + 0.002, inner[3][1]],
                ],
                [court, court, court, court],
                foot,
            );
        }
        return;
    }

    out.walls_masked(&pts, h, wall, foot, [true, !skip_side_b, true, !skip_side_a]);

    let eave_scale = match seat.region {
        RegionStyle::Japan => 1.18,
        RegionStyle::EastAsia => 1.14,
        _ => 1.12,
    };
    let eave = corners(lot.center, lot.axis, lot.half_l * eave_scale, lot.half_w * eave_scale);
    let pitch = match seat.region {
        RegionStyle::NorthEurope => rng.range(0.032, 0.052),
        RegionStyle::Japan | RegionStyle::EastAsia => rng.range(0.026, 0.042),
        _ => rng.range(0.022, 0.036),
    };
    let hipped = match seat.region {
        RegionStyle::Japan | RegionStyle::EastAsia => true,
        RegionStyle::Mediterranean => rng.chance(0.45),
        _ => rng.chance(0.22),
    };
    emit_pitched_roof(out, &eave, lot, pitch, roof, wall, hipped, eave_scale);
}

#[allow(clippy::too_many_arguments)]
fn emit_pitched_roof(
    out: &mut MeshOut<'_>,
    eave: &[P2; 4],
    lot: &Lot,
    rise: f32,
    roof: Rgb,
    wall: Rgb,
    hipped: bool,
    eave_scale: f32,
) {
    let foot = lot.foot();
    let y = lot.height;
    let ridge_half = lot.half_l * eave_scale * if hipped { 0.52 } else { 1.0 };
    let r0 = sub(lot.center, mul(lot.axis, ridge_half));
    let r1 = add(lot.center, mul(lot.axis, ridge_half));
    let p_r0 = [r0[0], y + rise, r0[1]];
    let p_r1 = [r1[0], y + rise, r1[1]];
    let c_eave = rgba(shade(roof, 0.84), 1.0);
    let c_ridge = rgba(shade(roof, 1.06), 1.0);

    let e0 = [eave[0][0], y, eave[0][1]];
    let e1 = [eave[1][0], y, eave[1][1]];
    let e2 = [eave[2][0], y, eave[2][1]];
    let e3 = [eave[3][0], y, eave[3][1]];

    out.quad([e0, e1, p_r1, p_r0], [c_eave, c_eave, c_ridge, c_ridge], foot);
    out.quad([e2, e3, p_r0, p_r1], [c_eave, c_eave, c_ridge, c_ridge], foot);

    if hipped {
        out.tri([e1, e2, p_r1], [c_eave, c_eave, c_ridge], foot);
        out.tri([e3, e0, p_r0], [c_eave, c_eave, c_ridge], foot);
    } else {
        let g = rgba(shade(wall, 0.92), 0.0);
        out.tri([e1, e2, p_r1], [g, g, g], foot);
        out.tri([e3, e0, p_r0], [g, g, g], foot);
    }
}

fn emit_landmark(out: &mut MeshOut<'_>, rng: &mut Rng, seat: &ClusterSeat, lot: &Lot) {
    let wall = regional_wall(rng, seat.region);
    let roof = regional_roof(rng, seat);
    let foot = lot.foot();

    match seat.region {
        RegionStyle::NearEast => {
            let pts = corners(lot.center, lot.axis, lot.half_l, lot.half_w);
            let h = 0.070;
            out.walls(&pts, h, shade(wall, 1.06), foot);
            let top = rgba(shade(roof, 1.05), 1.0);
            out.quad(
                [
                    [pts[0][0], h, pts[0][1]],
                    [pts[1][0], h, pts[1][1]],
                    [pts[2][0], h, pts[2][1]],
                    [pts[3][0], h, pts[3][1]],
                ],
                [top, top, top, top],
                foot,
            );
            let dome_c = add(lot.center, mul(lot.axis, lot.half_l * 0.15));
            let dome_r = lot.half_w * 0.56;
            let dome_col = rgba(rgb(0.88, 0.84, 0.76), 1.0);
            let dome_rim = rgba(rgb(0.72, 0.67, 0.58), 1.0);
            let apex = [dome_c[0], h + 0.052, dome_c[1]];
            for s in 0..8 {
                let a0 = TAU * s as f32 / 8.0;
                let a1 = TAU * (s + 1) as f32 / 8.0;
                let p0 = [dome_c[0] + a0.cos() * dome_r, h, dome_c[1] + a0.sin() * dome_r];
                let p1 = [dome_c[0] + a1.cos() * dome_r, h, dome_c[1] + a1.sin() * dome_r];
                out.tri([p0, p1, apex], [dome_rim, dome_rim, dome_col], foot);
            }
            let min_c = sub(lot.center, mul(lot.axis, lot.half_l * 0.55));
            let min_pts = corners(min_c, lot.axis, 0.020, 0.020);
            out.walls(&min_pts, 0.14, rgb(0.86, 0.81, 0.71), foot);
            let cap_apex = [min_c[0], 0.175, min_c[1]];
            let cap_c = rgba(rgb(0.52, 0.55, 0.58), 1.0);
            for i in 0..4 {
                let j = (i + 1) % 4;
                out.tri(
                    [[min_pts[i][0], 0.14, min_pts[i][1]], [min_pts[j][0], 0.14, min_pts[j][1]], cap_apex],
                    [cap_c, cap_c, cap_c],
                    foot,
                );
            }
        }
        RegionStyle::Japan | RegionStyle::EastAsia => {
            let pts = corners(lot.center, lot.axis, lot.half_l, lot.half_w);
            out.walls(&pts, 0.064, wall, foot);
            let lower = Lot { height: 0.064, ..*lot };
            let eave1 = corners(lot.center, lot.axis, lot.half_l * 1.18, lot.half_w * 1.18);
            emit_pitched_roof(out, &eave1, &lower, 0.034, roof, wall, true, 1.18);
            let upper_lot = Lot { half_l: lot.half_l * 0.58, half_w: lot.half_w * 0.58, height: 0.112, ..*lot };
            let upper = corners(lot.center, lot.axis, upper_lot.half_l, upper_lot.half_w);
            out.walls(&upper, 0.112, rgb(0.86, 0.83, 0.78), foot);
            let eave2 = corners(lot.center, lot.axis, upper_lot.half_l * 1.26, upper_lot.half_w * 1.26);
            emit_pitched_roof(out, &eave2, &upper_lot, 0.040, shade(roof, 0.94), wall, true, 1.26);
        }
        _ => {
            let pts = corners(lot.center, lot.axis, lot.half_l, lot.half_w);
            out.walls(&pts, 0.070, wall, foot);
            let eave = corners(lot.center, lot.axis, lot.half_l * 1.04, lot.half_w * 1.04);
            emit_pitched_roof(out, &eave, lot, 0.042, roof, wall, false, 1.04);
            let tow_c = sub(lot.center, mul(lot.axis, lot.half_l * 0.52));
            let tow_pts = corners(tow_c, lot.axis, 0.026, 0.026);
            out.walls(&tow_pts, 0.125, shade(wall, 0.94), foot);
            let spire_col = if seat.region == RegionStyle::NorthEurope { rgb(0.46, 0.50, 0.56) } else { roof };
            let apex = [tow_c[0], 0.180, tow_c[1]];
            let c_base = rgba(shade(spire_col, 0.88), 1.0);
            let c_top = rgba(shade(spire_col, 1.06), 1.0);
            for i in 0..4 {
                let j = (i + 1) % 4;
                out.tri(
                    [[tow_pts[i][0], 0.125, tow_pts[i][1]], [tow_pts[j][0], 0.125, tow_pts[j][1]], apex],
                    [c_base, c_base, c_top],
                    foot,
                );
            }
        }
    }
}

/// Emits a soft two-ring trodden-ground apron wrapping `pts`, road-arm earth strips, and a paved square patch.
/// `COLOR.r` = 0.0 for trodden earth, 1.0 for paved market square; `COLOR.a` = edge fade weight.
#[allow(clippy::too_many_arguments)]
fn emit_apron(
    out: &mut Geometry,
    pts: &[P2],
    spines: &[(f32, Vec<P2>)],
    center: P2,
    core_r: f32,
    sq_pos: P2,
    sq_axis: P2,
    sq_hl: f32,
    sq_hw: f32,
    seat_tag: f32,
) {
    const SECTORS: usize = 32;
    let mut reach = [core_r * 0.35; SECTORS];
    for p in pts {
        let d = sub(*p, center);
        let r = length(d);
        // Wrap the irregular core tightly so road ribbons stay distinct instead of sitting inside a round apron.
        if r > core_r * 1.32 {
            continue;
        }
        let a = d[1].atan2(d[0]).rem_euclid(TAU);
        let s = ((a / TAU * SECTORS as f32).floor() as usize) % SECTORS;
        reach[s] = reach[s].max(r + 0.02);
    }
    let mut smooth = [0.0f32; SECTORS];
    for i in 0..SECTORS {
        let prev = reach[(i + SECTORS - 1) % SECTORS];
        let next = reach[(i + 1) % SECTORS];
        smooth[i] = 0.22 * prev + 0.56 * reach[i] + 0.22 * next;
    }

    let foot = [center[0], center[1], seat_tag, 0.0];
    let base = out.positions.len() as u32;
    let push_v = |out: &mut Geometry, p: P2, sq: f32, alpha: f32| {
        out.positions.push([p[0], 0.0, p[1]]);
        out.normals.push([0.0, 1.0, 0.0]);
        out.colors.push([sq, 0.0, 0.0, alpha]);
        out.uvs.push([0.5, 0.5]);
        out.feet.push(foot);
    };

    // Center + tight core ring + narrow feathered skirt fading softly into the land.
    push_v(out, center, 0.0, 0.92);
    for (i, &r) in smooth.iter().enumerate() {
        let a = TAU * i as f32 / SECTORS as f32;
        push_v(out, [center[0] + a.cos() * r, center[1] + a.sin() * r], 0.0, 0.64);
    }
    let fade_margin = (0.09 * core_r + 0.05).clamp(0.07, 0.17);
    for (i, &r) in smooth.iter().enumerate() {
        let a = TAU * i as f32 / SECTORS as f32;
        let ro = r + fade_margin;
        push_v(out, [center[0] + a.cos() * ro, center[1] + a.sin() * ro], 0.0, 0.0);
    }
    for i in 0..SECTORS {
        let next = (i + 1) % SECTORS;
        let i0 = base + 1 + i as u32;
        let i1 = base + 1 + next as u32;
        let o0 = base + 1 + SECTORS as u32 + i as u32;
        let o1 = base + 1 + SECTORS as u32 + next as u32;
        out.indices.extend_from_slice(&[base, i0, i1, i0, o0, o1, i0, o1, i1]);
    }

    // Trodden road-arm ribbons fading smoothly out along outgoing roads.
    for (_, sp) in spines {
        if sp.len() < 2 {
            continue;
        }
        let max_len: f32 = sp.windows(2).map(|w| length(sub(w[1], w[0]))).sum();
        let mut acc = 0.0f32;
        for w in sp.windows(2) {
            let d = sub(w[1], w[0]);
            let sl = length(d);
            let a0 = 0.55 * (1.0 - (acc / max_len.max(0.1)).clamp(0.0, 1.0));
            acc += sl;
            let a1 = 0.55 * (1.0 - (acc / max_len.max(0.1)).clamp(0.0, 1.0));
            if a0 < 0.05 && a1 < 0.05 {
                continue;
            }
            let n = turn(unit(d));
            let hw0 = 0.08 + 0.05 * (1.0 - (acc - sl) / max_len.max(0.1));
            let hw1 = 0.06 + 0.05 * (1.0 - acc / max_len.max(0.1));
            let b = out.positions.len() as u32;
            push_v(out, w[0], 0.0, a0);
            push_v(out, add(w[0], mul(n, hw0)), 0.0, 0.0);
            push_v(out, sub(w[0], mul(n, hw0)), 0.0, 0.0);
            push_v(out, w[1], 0.0, a1);
            push_v(out, add(w[1], mul(n, hw1)), 0.0, 0.0);
            push_v(out, sub(w[1], mul(n, hw1)), 0.0, 0.0);
            out.indices.extend_from_slice(&[b, b + 1, b + 4, b, b + 4, b + 3, b, b + 3, b + 5, b, b + 5, b + 2]);
        }
    }

    // Paved central market square highlight.
    let sq_c = corners(sq_pos, sq_axis, sq_hl, sq_hw);
    let sb = out.positions.len() as u32;
    for p in sq_c {
        push_v(out, p, 1.0, 0.88);
    }
    out.indices.extend_from_slice(&[sb, sb + 1, sb + 2, sb, sb + 2, sb + 3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_fields(w: usize, h: usize) -> (Vec<u8>, Vec<u8>, HeightField, HeightField) {
        let mut ids = Vec::with_capacity(w * h * 2);
        for _ in 0..w * h {
            ids.extend_from_slice(&1u16.to_le_bytes());
        }
        let coast = vec![128 + 30; w * h];
        let heights = HeightField { width: w, height: h, cell: 1.0, metres: vec![10; w * h] };
        let relief = heights.clone();
        (ids, coast, heights, relief)
    }

    #[test]
    fn clusters_scale_with_population_and_keep_off_water() {
        let (ids, mut coast, heights, relief) = flat_fields(64, 64);
        for y in 0..64 {
            for x in 0..20 {
                coast[y * 64 + x] = 100;
            }
        }
        let small = ClusterSeat {
            index: 0,
            at: [35.0, 32.0],
            lon_lat: [8.5, 47.3],
            county: 1,
            pop: 4_000.0,
            walls: 0,
            built: false,
            region: RegionStyle::NorthEurope,
        };
        let great = ClusterSeat {
            index: 1,
            at: [20.1, 32.0],
            lon_lat: [31.2, 30.0],
            county: 1,
            pop: 450_000.0,
            walls: 2,
            built: false,
            region: RegionStyle::NearEast,
        };
        let blocks = build_clusters(&ids, &coast, 64, 64, 128.0, 12.0, &heights, &relief, &[], &[small, great], 64.0);
        assert_eq!(blocks.len(), 1);
        let b = &blocks[0];
        assert!(!b.buildings.positions.is_empty());
        assert!(!b.aprons.positions.is_empty());
        for p in &b.buildings.positions {
            assert!(p[0] >= 20.0, "vertex placed in water: {p:?}");
        }
    }

    #[test]
    fn population_controls_cluster_triangle_count_and_reach() {
        let (ids, coast, heights, relief) = flat_fields(64, 64);
        let make = |pop: f32, built: bool| ClusterSeat {
            index: 0,
            at: [32.0, 32.0],
            lon_lat: [135.7, 35.0],
            county: 1,
            pop,
            walls: 1,
            built,
            region: RegionStyle::Japan,
        };
        let b_small =
            build_clusters(&ids, &coast, 64, 64, 128.0, 12.0, &heights, &relief, &[], &[make(4_000.0, false)], 64.0);
        let b_large =
            build_clusters(&ids, &coast, 64, 64, 128.0, 12.0, &heights, &relief, &[], &[make(400_000.0, false)], 64.0);
        assert!(b_large[0].buildings.indices.len() > b_small[0].buildings.indices.len() * 2);

        let b_built =
            build_clusters(&ids, &coast, 64, 64, 128.0, 12.0, &heights, &relief, &[], &[make(100_000.0, true)], 64.0);
        assert!(b_built[0].buildings.positions.is_empty());
        assert!(!b_built[0].built_buildings.positions.is_empty());
        assert!(!b_built[0].built_aprons.positions.is_empty());
    }
}
