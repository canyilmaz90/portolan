//! Compact town clusters for seats outside Italy (and far/mid-zoom handover proxies for Italian built towns):
//! each seat is an irregular, multi-lobed cluster of tightly packed houses sized by county population, with regional
//! roof forms and colours, aligned to coasts, rivers, and slopes, kept off water and county borders, with no ring,
//! circle, grid, or repeat.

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
#[derive(Clone, Debug, Default)]
pub struct ClusterBlock {
    pub key: [i32; 2],
    pub buildings: Geometry,
    pub aprons: Geometry,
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
            // Match `river.gdshader` half-width (0.05 + 0.06 * weight) plus meander allowance.
            let half = 0.06 + 0.065 * river.weight;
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
    let jitter = rng.range(0.92, 1.08);
    rgb((r * jitter).min(0.98), (g * jitter).min(0.98), (b * jitter).min(0.98))
}

/// Placed footprint for OBB overlap checking inside one cluster.
struct Footprint {
    center: P2,
    axis: P2,
    half_len: f32,
    half_wid: f32,
}

impl Footprint {
    fn overlaps(&self, other: &Footprint, pad: f32) -> bool {
        let delta = sub(other.center, self.center);
        let max_r = self.half_len + self.half_wid + other.half_len + other.half_wid + pad;
        if dot(delta, delta) > max_r * max_r {
            return false;
        }
        let axes = [self.axis, turn(self.axis), other.axis, turn(other.axis)];
        for sep in axes {
            let dist = dot(delta, sep).abs();
            let proj_a = (self.half_len + pad * 0.5) * dot(self.axis, sep).abs()
                + (self.half_wid + pad * 0.5) * dot(turn(self.axis), sep).abs();
            let proj_b = (other.half_len + pad * 0.5) * dot(other.axis, sep).abs()
                + (other.half_wid + pad * 0.5) * dot(turn(other.axis), sep).abs();
            if dist >= proj_a + proj_b {
                return false;
            }
        }
        true
    }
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
    let ground =
        Ground { width, height, ids, coast, zero, steps, heights, relief, anchor: [0.0, 0.0], scale: 1.0, wet: None };
    let mut blocks: BTreeMap<[i32; 2], ClusterBlock> = BTreeMap::new();
    for seat in seats {
        let key = [(seat.at[0] / block_size).floor() as i32, (seat.at[1] / block_size).floor() as i32];
        let block = blocks.entry(key).or_insert_with(|| ClusterBlock { key, ..Default::default() });
        build_one(&ground, &river_grid, seat, block);
    }
    blocks.into_values().collect()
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

/// Finds a dry, river-free land anchor inside `seat.county` with ample room so coastal/delta seats never sit in water.
fn dry_anchor(ground: &Ground, rivers: &RiverGrid, seat: &ClusterSeat) -> P2 {
    let clearance = |p: P2| -> f32 { shore_at(ground, p).min(rivers.clearance(p)) };
    let ok = |p: P2| -> bool {
        let c = county_at(ground, p);
        (c == seat.county || c == 0) && clearance(p) >= 0.38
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
            // Prefer the nearest roomy spot, penalized slightly for moving far from the seat.
            let score = clr.min(0.65) - 0.08 * r;
            if score > best.0 {
                best = (score, p);
            }
            if clr >= 0.50 {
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

fn build_one(ground: &Ground, rivers: &RiverGrid, seat: &ClusterSeat, block: &mut ClusterBlock) {
    let mut rng = Rng::new((seat.index as u32).wrapping_mul(7919).wrapping_add(17));
    let center = dry_anchor(ground, rivers, seat);
    let axis = primary_axis(ground, rivers, center, &mut rng);
    let pop = seat.pop.max(500.0);
    let size_k = (pop / 1000.0).sqrt();

    // Cluster radius scales cleanly with sqrt(pop), matching Italian built town scale (0.36..1.85 mp radius).
    let core_r =
        if seat.built { (0.34 + 0.082 * size_k).clamp(0.42, 1.85) } else { (0.30 + 0.080 * size_k).clamp(0.36, 1.80) };
    let target_count = if seat.built {
        (10.0 + 2.1 * size_k).round().clamp(10.0, 56.0) as usize
    } else {
        (7.0 + 2.1 * size_k).round().clamp(8.0, 56.0) as usize
    };
    let seat_tag = if seat.built { seat.index as f32 } else { -1.0 };

    // When near a coast, bias lobes inland along the shore gradient so coastal towns pack along dry land.
    let e = 0.35;
    let inland_grad = [
        shore_at(ground, [center[0] + e, center[1]]) - shore_at(ground, [center[0] - e, center[1]]),
        shore_at(ground, [center[0], center[1] + e]) - shore_at(ground, [center[0], center[1] - e]),
    ];
    let near_shore = shore_at(ground, center) < 1.2 && length(inland_grad) > 1e-4;
    let inland_dir = if near_shore { unit(inland_grad) } else { [0.0, 0.0] };

    // Build 2 to 4 irregular crooked lobe directions (main street axis + side arms, never a circle).
    let main_angle = axis[1].atan2(axis[0]);
    let lobe_count = if target_count <= 10 {
        2
    } else if target_count <= 24 {
        3
    } else {
        4
    };
    let mut lobes: Vec<(f32, f32)> = Vec::with_capacity(lobe_count);
    for l in 0..lobe_count {
        let base_off = match l {
            0 => 0.0,
            1 => PI,
            2 => FRAC_PI_RANGE(rng.range(0.75, 1.35)),
            _ => -FRAC_PI_RANGE(rng.range(0.75, 1.35)),
        };
        let mut angle = main_angle + base_off + rng.range(-0.28, 0.28);
        if near_shore && dot([angle.cos(), angle.sin()], inland_dir) < -0.25 {
            angle = inland_dir[1].atan2(inland_dir[0]) + rng.range(-0.8, 0.8);
        }
        let reach_scale = if l == 0 { rng.range(1.05, 1.32) } else { rng.range(0.72, 1.15) };
        lobes.push((angle, reach_scale));
    }

    let valid_spot = |p: P2, ax: P2, half_l: f32, half_w: f32| -> bool {
        let pts = corners(p, ax, half_l * 1.15, half_w * 1.15);
        for q in [p, pts[0], pts[1], pts[2], pts[3]] {
            let c = county_at(ground, q);
            if c != seat.county && c != 0 {
                return false;
            }
            if shore_at(ground, q) < 0.05 || !rivers.clear_of_water(q, 0.04) {
                return false;
            }
        }
        true
    };

    let mut placed: Vec<Footprint> = Vec::with_capacity(target_count);
    let mut apron_pts: Vec<P2> = Vec::with_capacity(target_count);

    // 1. Focal civic/religious landmark near the slightly off-center core for towns of substance.
    if pop >= 12_000.0 || seat.walls >= 1 {
        let lm_off = [rng.range(-0.06, 0.06) * core_r, rng.range(-0.06, 0.06) * core_r];
        let lm_pos = add(center, lm_off);
        let lm_ang = main_angle + rng.range(-0.22, 0.22);
        let lm_ax = [lm_ang.cos(), lm_ang.sin()];
        let (hw, hl) = match seat.region {
            RegionStyle::NearEast => (0.14, 0.165),
            RegionStyle::Japan | RegionStyle::EastAsia => (0.12, 0.155),
            _ => (0.11, 0.17),
        };
        if valid_spot(lm_pos, lm_ax, hl, hw) {
            let lot = Lot { center: lm_pos, axis: lm_ax, half_l: hl, half_w: hw, height: 0.072, seat_tag };
            emit_landmark(&mut MeshOut(&mut block.buildings), &mut rng, seat, &lot);
            placed.push(Footprint { center: lm_pos, axis: lm_ax, half_len: hl, half_wid: hw });
            apron_pts.push(lm_pos);
        }
    }

    // 2. Pack core and lobe houses tightly outward from the center along crooked lobe vectors.
    let mut attempts = 0usize;
    let max_attempts = target_count * 24;
    let mut rank_i = 0usize;
    while placed.len() < target_count && attempts < max_attempts {
        attempts += 1;
        let frac = (placed.len() as f32 + 0.3) / target_count as f32;
        let lobe = lobes[(rank_i + attempts) % lobes.len()];
        let along_dir = if frac < 0.42 && !near_shore { rng.range(0.0, TAU) } else { lobe.0 + rng.range(-0.62, 0.62) };
        let radial = if frac < 0.42 {
            core_r * (0.12 + 0.50 * frac.sqrt()) * rng.range(0.75, 1.15)
        } else {
            core_r * lobe.1 * (0.40 + 0.65 * frac) * rng.range(0.80, 1.12)
        };
        let pos = [center[0] + along_dir.cos() * radial, center[1] + along_dir.sin() * radial];
        let house_ang = if frac < 0.45 {
            main_angle + rng.range(-0.35, 0.35) + if rng.chance(0.42) { PI * 0.5 } else { 0.0 }
        } else {
            lobe.0 + rng.range(-0.32, 0.32) + if rng.chance(0.35) { PI * 0.5 } else { 0.0 }
        };
        let house_ax = [house_ang.cos(), house_ang.sin()];

        // House footprint proportions vary by region and radial position (larger blocks in core, smaller cottages outward).
        let shrink = 1.0 - 0.30 * frac;
        let (hw, hl) = match seat.region {
            RegionStyle::Japan => (rng.range(0.058, 0.088) * shrink, rng.range(0.110, 0.175) * shrink),
            RegionStyle::NearEast => (rng.range(0.080, 0.132) * shrink, rng.range(0.090, 0.145) * shrink),
            _ => (rng.range(0.062, 0.098) * shrink, rng.range(0.082, 0.142) * shrink),
        };

        let fp = Footprint { center: pos, axis: house_ax, half_len: hl, half_wid: hw };
        // Tight medieval lane spacing in the core, slightly looser at the irregular edge.
        let gap = if frac < 0.72 { 0.016 } else { 0.036 };
        if placed.iter().any(|o| o.overlaps(&fp, gap)) {
            continue;
        }
        if !valid_spot(pos, house_ax, hl, hw) {
            continue;
        }
        let stories = if frac < 0.38 && pop >= 30_000.0 {
            rng.range(1.2, 1.65)
        } else if frac < 0.72 {
            rng.range(0.90, 1.25)
        } else {
            rng.range(0.70, 0.96)
        };
        let lot = Lot { center: pos, axis: house_ax, half_l: hl, half_w: hw, height: 0.052 * stories, seat_tag };
        emit_house(&mut MeshOut(&mut block.buildings), &mut rng, seat, &lot);
        placed.push(fp);
        apron_pts.push(pos);
        rank_i += 1;
    }

    // 3. Soft irregular urban earth/alley-shadow apron hugging the placed buildings.
    if !apron_pts.is_empty() {
        emit_apron(&mut block.aprons, &apron_pts, center, core_r, seat_tag);
    }
}

#[allow(non_snake_case)]
fn FRAC_PI_RANGE(scale: f32) -> f32 {
    scale * (PI * 0.5)
}

fn regional_wall(rng: &mut Rng, region: RegionStyle) -> Rgb {
    match region {
        RegionStyle::Mediterranean => srgb_pick(rng, &[(0.77, 0.71, 0.61), (0.71, 0.64, 0.54), (0.66, 0.56, 0.46)]),
        RegionStyle::NorthEurope => srgb_pick(rng, &[(0.68, 0.62, 0.53), (0.59, 0.53, 0.45), (0.53, 0.47, 0.39)]),
        RegionStyle::NearEast => srgb_pick(rng, &[(0.75, 0.66, 0.52), (0.68, 0.58, 0.45), (0.80, 0.72, 0.59)]),
        RegionStyle::Japan => srgb_pick(rng, &[(0.66, 0.62, 0.55), (0.48, 0.40, 0.33), (0.74, 0.70, 0.63)]),
        RegionStyle::EastAsia => srgb_pick(rng, &[(0.60, 0.57, 0.52), (0.49, 0.45, 0.40)]),
        RegionStyle::SouthAsia => srgb_pick(rng, &[(0.72, 0.64, 0.52), (0.66, 0.57, 0.46)]),
        RegionStyle::Africa => srgb_pick(rng, &[(0.62, 0.51, 0.38), (0.54, 0.44, 0.32)]),
        RegionStyle::Americas => srgb_pick(rng, &[(0.66, 0.58, 0.46), (0.58, 0.49, 0.38)]),
    }
}

fn regional_roof(rng: &mut Rng, seat: &ClusterSeat) -> Rgb {
    match seat.region {
        RegionStyle::Mediterranean => srgb_pick(
            rng,
            &[
                (0.63, 0.36, 0.26),
                (0.68, 0.42, 0.30),
                (0.56, 0.33, 0.25),
                (0.71, 0.48, 0.35),
                (0.60, 0.38, 0.29),
                (0.50, 0.31, 0.25),
                (0.67, 0.50, 0.39),
            ],
        ),
        RegionStyle::NorthEurope => {
            // More slate in Western/Alpine Europe, more thatch-brown and dark timber in Eastern/far-northern Europe.
            let slate_share = if seat.lon_lat[0] < 16.0 && seat.lon_lat[1] < 56.0 { 0.56 } else { 0.30 };
            if rng.chance(slate_share) {
                srgb_pick(rng, &[(0.40, 0.43, 0.48), (0.47, 0.49, 0.53), (0.35, 0.38, 0.43), (0.52, 0.53, 0.56)])
            } else if rng.chance(0.86) {
                srgb_pick(rng, &[(0.58, 0.48, 0.34), (0.52, 0.43, 0.30), (0.64, 0.54, 0.39), (0.47, 0.39, 0.28)])
            } else {
                srgb_pick(rng, &[(0.55, 0.39, 0.31), (0.50, 0.36, 0.29)])
            }
        }
        RegionStyle::NearEast => srgb_pick(
            rng,
            &[
                (0.72, 0.63, 0.49),
                (0.66, 0.57, 0.43),
                (0.77, 0.69, 0.55),
                (0.60, 0.51, 0.39),
                (0.74, 0.64, 0.52),
                (0.68, 0.55, 0.42),
            ],
        ),
        RegionStyle::Japan => srgb_pick(
            rng,
            &[(0.37, 0.31, 0.27), (0.42, 0.35, 0.30), (0.31, 0.26, 0.23), (0.47, 0.40, 0.34), (0.38, 0.37, 0.39)],
        ),
        RegionStyle::EastAsia => {
            srgb_pick(rng, &[(0.30, 0.33, 0.38), (0.36, 0.39, 0.44), (0.25, 0.28, 0.32), (0.42, 0.44, 0.48)])
        }
        RegionStyle::SouthAsia => {
            srgb_pick(rng, &[(0.62, 0.45, 0.34), (0.55, 0.46, 0.34), (0.68, 0.59, 0.45), (0.49, 0.40, 0.30)])
        }
        RegionStyle::Africa => {
            srgb_pick(rng, &[(0.56, 0.45, 0.31), (0.63, 0.51, 0.36), (0.48, 0.38, 0.26), (0.68, 0.56, 0.40)])
        }
        RegionStyle::Americas => {
            srgb_pick(rng, &[(0.55, 0.45, 0.33), (0.64, 0.54, 0.40), (0.47, 0.39, 0.29), (0.69, 0.61, 0.48)])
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

    fn walls(&mut self, pts: &[P2; 4], h: f32, wall: Rgb, foot: [f32; 4]) {
        let lo = rgba(shade(wall, 0.62), 0.0);
        let hi = rgba(wall, 0.0);
        for i in 0..4 {
            let (a, b) = (pts[i], pts[(i + 1) % 4]);
            self.quad([[a[0], 0.0, a[1]], [b[0], 0.0, b[1]], [b[0], h, b[1]], [a[0], h, a[1]]], [lo, lo, hi, hi], foot);
        }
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

fn emit_house(out: &mut MeshOut<'_>, rng: &mut Rng, seat: &ClusterSeat, lot: &Lot) {
    let wall = regional_wall(rng, seat.region);
    let roof = regional_roof(rng, seat);
    let foot = lot.foot();
    let h = lot.height;

    if seat.region == RegionStyle::NearEast {
        // Flat earth-coloured roof block with a thin parapet rim and recessed shaded courtyard.
        let pts = corners(lot.center, lot.axis, lot.half_l, lot.half_w);
        out.walls(&pts, h, wall, foot);
        let top = rgba(roof, 1.0);
        let rim = rgba(shade(roof, 1.07), 1.0);
        let court = rgba(shade(roof, 0.36), 1.0);
        let inner = corners(lot.center, lot.axis, lot.half_l * 0.44, lot.half_w * 0.44);
        let para = corners(lot.center, lot.axis, lot.half_l * 0.92, lot.half_w * 0.92);
        let (roof_y, para_y, court_y) = (h, h + 0.011, h - 0.012);
        for i in 0..4 {
            let j = (i + 1) % 4;
            out.quad(
                [
                    [pts[i][0], roof_y, pts[i][1]],
                    [pts[j][0], roof_y, pts[j][1]],
                    [para[j][0], para_y, para[j][1]],
                    [para[i][0], para_y, para[i][1]],
                ],
                [rim, rim, top, top],
                foot,
            );
            out.quad(
                [
                    [para[i][0], roof_y, para[i][1]],
                    [para[j][0], roof_y, para[j][1]],
                    [inner[j][0], roof_y, inner[j][1]],
                    [inner[i][0], roof_y, inner[i][1]],
                ],
                [top, top, top, top],
                foot,
            );
            out.quad(
                [
                    [inner[i][0], roof_y, inner[i][1]],
                    [inner[j][0], roof_y, inner[j][1]],
                    [inner[j][0], court_y, inner[j][1]],
                    [inner[i][0], court_y, inner[i][1]],
                ],
                [top, top, court, court],
                foot,
            );
        }
        out.quad(
            [
                [inner[0][0], court_y, inner[0][1]],
                [inner[1][0], court_y, inner[1][1]],
                [inner[2][0], court_y, inner[2][1]],
                [inner[3][0], court_y, inner[3][1]],
            ],
            [court, court, court, court],
            foot,
        );
        return;
    }

    let pts = corners(lot.center, lot.axis, lot.half_l, lot.half_w);
    out.walls(&pts, h, wall, foot);

    let eave_scale = match seat.region {
        RegionStyle::Japan => 1.18,
        RegionStyle::EastAsia => 1.14,
        _ => 1.06,
    };
    let eave = corners(lot.center, lot.axis, lot.half_l * eave_scale, lot.half_w * eave_scale);
    let pitch = match seat.region {
        RegionStyle::NorthEurope => rng.range(0.044, 0.068),
        RegionStyle::Japan | RegionStyle::EastAsia => rng.range(0.036, 0.054),
        _ => rng.range(0.030, 0.048),
    };
    let hipped = match seat.region {
        RegionStyle::Japan | RegionStyle::EastAsia => true,
        RegionStyle::Mediterranean => rng.chance(0.45),
        _ => rng.chance(0.25),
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
    let c_eave = rgba(shade(roof, 0.80), 1.0);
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
            let h = 0.072;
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
            let dome_col = rgba(rgb(0.84, 0.80, 0.72), 1.0);
            let dome_rim = rgba(rgb(0.68, 0.63, 0.55), 1.0);
            let apex = [dome_c[0], h + 0.055, dome_c[1]];
            for s in 0..8 {
                let a0 = TAU * s as f32 / 8.0;
                let a1 = TAU * (s + 1) as f32 / 8.0;
                let p0 = [dome_c[0] + a0.cos() * dome_r, h, dome_c[1] + a0.sin() * dome_r];
                let p1 = [dome_c[0] + a1.cos() * dome_r, h, dome_c[1] + a1.sin() * dome_r];
                out.tri([p0, p1, apex], [dome_rim, dome_rim, dome_col], foot);
            }
            let min_c = sub(lot.center, mul(lot.axis, lot.half_l * 0.55));
            let min_pts = corners(min_c, lot.axis, 0.022, 0.022);
            out.walls(&min_pts, 0.15, rgb(0.82, 0.77, 0.67), foot);
            let cap_apex = [min_c[0], 0.185, min_c[1]];
            let cap_c = rgba(rgb(0.46, 0.49, 0.52), 1.0);
            for i in 0..4 {
                let j = (i + 1) % 4;
                out.tri(
                    [[min_pts[i][0], 0.15, min_pts[i][1]], [min_pts[j][0], 0.15, min_pts[j][1]], cap_apex],
                    [cap_c, cap_c, cap_c],
                    foot,
                );
            }
        }
        RegionStyle::Japan | RegionStyle::EastAsia => {
            let pts = corners(lot.center, lot.axis, lot.half_l, lot.half_w);
            out.walls(&pts, 0.068, wall, foot);
            let lower = Lot { height: 0.068, ..*lot };
            let eave1 = corners(lot.center, lot.axis, lot.half_l * 1.18, lot.half_w * 1.18);
            emit_pitched_roof(out, &eave1, &lower, 0.036, roof, wall, true, 1.18);
            let upper_lot = Lot { half_l: lot.half_l * 0.58, half_w: lot.half_w * 0.58, height: 0.118, ..*lot };
            let upper = corners(lot.center, lot.axis, upper_lot.half_l, upper_lot.half_w);
            out.walls(&upper, 0.118, rgb(0.76, 0.73, 0.68), foot);
            let eave2 = corners(lot.center, lot.axis, upper_lot.half_l * 1.28, upper_lot.half_w * 1.28);
            emit_pitched_roof(out, &eave2, &upper_lot, 0.042, shade(roof, 0.92), wall, true, 1.28);
        }
        _ => {
            let pts = corners(lot.center, lot.axis, lot.half_l, lot.half_w);
            out.walls(&pts, 0.072, wall, foot);
            let eave = corners(lot.center, lot.axis, lot.half_l * 1.06, lot.half_w * 1.06);
            emit_pitched_roof(out, &eave, lot, 0.045, roof, wall, false, 1.06);
            let tow_c = sub(lot.center, mul(lot.axis, lot.half_l * 0.55));
            let tow_pts = corners(tow_c, lot.axis, 0.034, 0.034);
            out.walls(&tow_pts, 0.135, shade(wall, 0.92), foot);
            let spire_col = if seat.region == RegionStyle::NorthEurope { rgb(0.32, 0.35, 0.40) } else { roof };
            let apex = [tow_c[0], 0.195, tow_c[1]];
            let c_base = rgba(shade(spire_col, 0.85), 1.0);
            let c_top = rgba(shade(spire_col, 1.05), 1.0);
            for i in 0..4 {
                let j = (i + 1) % 4;
                out.tri(
                    [[tow_pts[i][0], 0.135, tow_pts[i][1]], [tow_pts[j][0], 0.135, tow_pts[j][1]], apex],
                    [c_base, c_base, c_top],
                    foot,
                );
            }
        }
    }
}

/// Emits a soft irregular star-polygon beaten-earth / alley-shade apron around `pts`.
fn emit_apron(out: &mut Geometry, pts: &[P2], center: P2, core_r: f32, seat_tag: f32) {
    const SECTORS: usize = 12;
    let mut reach = [core_r * 0.55; SECTORS];
    for p in pts {
        let d = sub(*p, center);
        let r = length(d);
        let a = d[1].atan2(d[0]).rem_euclid(TAU);
        let s = ((a / TAU * SECTORS as f32).floor() as usize) % SECTORS;
        reach[s] = reach[s].max(r + 0.15);
    }
    // Smooth sector radii gently with neighbours so the apron hugs the irregular lobes without spikes.
    let mut smooth = [0.0f32; SECTORS];
    for i in 0..SECTORS {
        let prev = reach[(i + SECTORS - 1) % SECTORS];
        let next = reach[(i + 1) % SECTORS];
        smooth[i] = 0.25 * prev + 0.5 * reach[i] + 0.25 * next;
    }
    let base = out.positions.len() as u32;
    let c_mid = [0.16, 0.12, 0.08, 0.62];
    let c_edge = [0.16, 0.12, 0.08, 0.0];
    let foot = [center[0], center[1], seat_tag, 0.0];
    out.positions.push([center[0], 0.0, center[1]]);
    out.normals.push([0.0, 1.0, 0.0]);
    out.colors.push(c_mid);
    out.uvs.push([0.5, 0.5]);
    out.feet.push(foot);
    for (i, &r) in smooth.iter().enumerate() {
        let a = TAU * i as f32 / SECTORS as f32;
        out.positions.push([center[0] + a.cos() * r, 0.0, center[1] + a.sin() * r]);
        out.normals.push([0.0, 1.0, 0.0]);
        out.colors.push(c_edge);
        out.uvs.push([0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]);
        out.feet.push(foot);
    }
    for i in 0..SECTORS {
        let next = (i + 1) % SECTORS;
        out.indices.extend_from_slice(&[base, base + 1 + i as u32, base + 1 + next as u32]);
    }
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
        // Make west half water (coast < 128).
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
            at: [20.1, 32.0], // Right at the shoreline: must nudge inland!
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
        // No building vertex may stand in the water west of x = 20.
        for p in &b.buildings.positions {
            assert!(p[0] >= 20.0, "vertex placed in water: {p:?}");
        }
    }

    #[test]
    fn population_controls_cluster_triangle_count_and_reach() {
        let (ids, coast, heights, relief) = flat_fields(64, 64);
        let make = |pop: f32| ClusterSeat {
            index: 0,
            at: [32.0, 32.0],
            lon_lat: [135.7, 35.0],
            county: 1,
            pop,
            walls: 1,
            built: false,
            region: RegionStyle::Japan,
        };
        let b_small = build_clusters(&ids, &coast, 64, 64, 128.0, 12.0, &heights, &relief, &[], &[make(2_000.0)], 64.0);
        let b_large =
            build_clusters(&ids, &coast, 64, 64, 128.0, 12.0, &heights, &relief, &[], &[make(400_000.0)], 64.0);
        assert!(b_large[0].buildings.indices.len() > b_small[0].buildings.indices.len() * 2);
    }
}
