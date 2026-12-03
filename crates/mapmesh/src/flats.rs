//! Level ground for the towns (19 November; the user, once the mountains stood steep: "making all city areas flat ...
//! making it the average of current surface altitudes can be a starting point. By city area, I mean the area we built
//! the 3D city"). Each town, once built, levels the ground under what it built: every patch of it (the walled town
//! with its suburbs, each village, each villa) at the mean height of the relief under that patch, its edge ramped
//! back down or up to the land around over RAMP cells. Fields and roads lie on the land as it is; the water is never
//! raised, and near a shore the ground is let back to the relief (which lies at the water's level there). The towns'
//! flats are merged into one raster over the region (`Flats`), which the shaders' `ground_height` and the camera's
//! ground both read, so everything stands on the same ground.

use crate::city::{CANAL, City, Geometry, Ground, PLOT, ROAD};
use crate::heights::f16_bits;

/// Cells of the flats a map pixel.
pub const FLAT_PER_PX: f32 = 4.0;
/// Cells over which a patch's edge goes back to the land around it (a map pixel).
const RAMP: f32 = 4.0;
/// Map pixels off a shore within which the ground is let back to the relief, over the next map pixel.
const SHORE_FREE: f32 = 0.4;
const SHORE_EASE: f32 = 1.0;

/// A town's level ground on the grid of FLAT_PER_PX cells a map pixel (cell (i, j) spans [i, i + 1) / FLAT_PER_PX
/// across): from cell (i0, j0), `width` x `height` cells, each its level in metres and how far the ground is brought
/// to it (0 to 1).
#[derive(Clone, Debug, Default)]
pub struct Flat {
    pub i0: i64,
    pub j0: i64,
    pub width: usize,
    pub height: usize,
    pub level: Vec<f32>,
    pub weight: Vec<f32>,
}

/// The level ground of what `city` built on `ground` (its geometry on the map, as `city` gives it), if anything.
/// (`open`: a small open town, levelled under its houses only: no pad of its own ground standing out of the land.)
pub fn flat(ground: &Ground, city: &City, small: bool, open: bool) -> Option<Flat> {
    let cell = 1.0 / FLAT_PER_PX;
    // What was built: all that stands, and the town's own ground but its fields and roads.
    let mut triangles: Vec<[[f32; 2]; 3]> = Vec::new();
    let mut take = |g: &Geometry, keep: &dyn Fn(usize) -> bool| {
        for t in g.indices.as_chunks::<3>().0 {
            if keep(t[0] as usize) {
                triangles.push(t.map(|v| {
                    let p = g.positions[v as usize];
                    [p[0], p[2]]
                }));
            }
        }
    };
    take(&city.standing, &|_| true);
    // A small town's houses are its runs (`far`); a seat's houses stand on its own ground already, as approved.
    if small {
        take(&city.far, &|_| true);
    }
    let own = |v: usize| {
        let made_of = city.ground.colors[v][3];
        (made_of - PLOT).abs() > 0.01 && (made_of - ROAD).abs() > 0.01 && (made_of - CANAL).abs() > 0.01
    };
    if !open {
        take(&city.ground, &own);
    }
    if triangles.is_empty() {
        return None;
    }
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in triangles.iter().flatten() {
        low = [low[0].min(p[0]), low[1].min(p[1])];
        high = [high[0].max(p[0]), high[1].max(p[1])];
    }
    let margin = RAMP as i64 + 3;
    let (i0, j0) = ((low[0] / cell).floor() as i64 - margin, (low[1] / cell).floor() as i64 - margin);
    let (i1, j1) = ((high[0] / cell).floor() as i64 + margin, (high[1] / cell).floor() as i64 + margin);
    let (width, height) = ((i1 - i0 + 1) as usize, (j1 - j0 + 1) as usize);
    let center =
        |i: usize, j: usize| [(i0 + i as i64) as f32 * cell + cell / 2.0, (j0 + j as i64) as f32 * cell + cell / 2.0];
    let index = |p: [f32; 2]| {
        let (i, j) = ((p[0] / cell).floor() as i64 - i0, (p[1] / cell).floor() as i64 - j0);
        (i as usize, j as usize)
    };

    // The cells it covers: those whose middle a triangle covers, and those a corner of one lies in.
    let mut built = vec![false; width * height];
    for [a, b, c] in &triangles {
        for p in [a, b, c] {
            let (i, j) = index(*p);
            built[j * width + i] = true;
        }
        let side =
            |p: [f32; 2], q: [f32; 2], r: [f32; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        let area = side(*a, *b, *c);
        if area.abs() < 1e-9 {
            continue;
        }
        let (lo, hi) = (
            index([a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1])]),
            index([a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])]),
        );
        for j in lo.1..=hi.1 {
            for i in lo.0..=hi.0 {
                let m = center(i, j);
                let (u, v, w) = (side(*b, *c, m) / area, side(*c, *a, m) / area, side(*a, *b, m) / area);
                if u >= 0.0 && v >= 0.0 && w >= 0.0 {
                    built[j * width + i] = true;
                }
            }
        }
    }
    // A cell more all around, and what it closes in (yards, gardens, a square ringed by houses).
    let mut grown = built.clone();
    for j in 1..height - 1 {
        for i in 1..width - 1 {
            if built[j * width + i] {
                for (di, dj) in [(-1i64, -1i64), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    grown[(j as i64 + dj) as usize * width + (i as i64 + di) as usize] = true;
                }
            }
        }
    }
    let mut outside = vec![false; width * height];
    let mut stack: Vec<usize> = (0..width).flat_map(|i| [i, (height - 1) * width + i]).collect();
    stack.extend((0..height).flat_map(|j| [j * width, j * width + width - 1]));
    while let Some(k) = stack.pop() {
        if outside[k] || grown[k] {
            continue;
        }
        outside[k] = true;
        let (i, j) = (k % width, k / width);
        if i > 0 {
            stack.push(k - 1);
        }
        if i + 1 < width {
            stack.push(k + 1);
        }
        if j > 0 {
            stack.push(k - width);
        }
        if j + 1 < height {
            stack.push(k + width);
        }
    }
    // Off the water; let back to the relief near a shore.
    let shore: Vec<f32> =
        (0..width * height).map(|k| ground.shore(ground.local(center(k % width, k / width))) * ground.scale).collect();
    let level_here = |k: usize| {
        let m = center(k % width, k / width);
        ground.relief.surface_at(m[0], m[1])
    };
    let patch: Vec<bool> = (0..width * height).map(|k| !outside[k] && shore[k] > 0.0).collect();

    // Each patch (cells joined side by side) at the mean of the relief under it.
    let mut of = vec![usize::MAX; width * height];
    let mut levels: Vec<f32> = Vec::new();
    for start in 0..width * height {
        if !patch[start] || of[start] != usize::MAX {
            continue;
        }
        let id = levels.len();
        let (mut sum, mut n) = (0.0f64, 0usize);
        let mut stack = vec![start];
        of[start] = id;
        while let Some(k) = stack.pop() {
            sum += level_here(k) as f64;
            n += 1;
            let (i, j) = (k % width, k / width);
            for (ok, next) in [
                (i > 0, k.wrapping_sub(1)),
                (i + 1 < width, k + 1),
                (j > 0, k.wrapping_sub(width)),
                (j + 1 < height, k + width),
            ] {
                if ok && patch[next] && of[next] == usize::MAX {
                    of[next] = id;
                    stack.push(next);
                }
            }
        }
        levels.push((sum / n as f64) as f32);
    }

    // Out from the patches, each cell takes the level of the nearest patch's cell, and less of it the further it is.
    let mut nearest: Vec<Option<(usize, usize)>> =
        (0..width * height).map(|k| patch[k].then_some((k, of[k]))).collect();
    let distance = |a: usize, b: usize| {
        let (ai, aj, bi, bj) = ((a % width) as f32, (a / width) as f32, (b % width) as f32, (b / width) as f32);
        ((ai - bi).powi(2) + (aj - bj).powi(2)).sqrt()
    };
    let mut frontier: Vec<usize> = (0..width * height).filter(|&k| patch[k]).collect();
    for _ in 0..(RAMP as usize + 2) {
        let mut next = Vec::new();
        for &k in &frontier {
            let Some((source, id)) = nearest[k] else { continue };
            let (i, j) = (k % width, k / width);
            for (di, dj) in [(-1i64, -1i64), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (ni, nj) = (i as i64 + di, j as i64 + dj);
                if ni < 0 || nj < 0 || ni >= width as i64 || nj >= height as i64 {
                    continue;
                }
                let n = nj as usize * width + ni as usize;
                if patch[n] {
                    continue;
                }
                let better = nearest[n].is_none_or(|(s, _)| distance(n, source) < distance(n, s));
                if better {
                    nearest[n] = Some((source, id));
                    next.push(n);
                }
            }
        }
        frontier = next;
    }
    let smoothstep = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mut level = vec![0.0; width * height];
    let mut weight = vec![0.0; width * height];
    for k in 0..width * height {
        let Some((source, id)) = nearest[k] else { continue };
        level[k] = levels[id];
        if shore[k] > 0.0 {
            let ramp = 1.0 - smoothstep(0.0, RAMP + 1.0, distance(k, source));
            weight[k] = ramp * smoothstep(SHORE_FREE, SHORE_FREE + SHORE_EASE, shore[k]);
        }
    }
    Some(Flat { i0, j0, width, height, level, weight })
}

/// The towns' level ground over a region, merged: from cell (i0, j0) of the flats' grid, `width` x `height` cells.
#[derive(Clone, Debug, Default)]
pub struct Flats {
    pub i0: i64,
    pub j0: i64,
    pub width: usize,
    pub height: usize,
    level: Vec<f32>,
    weight: Vec<f32>,
}

impl Flats {
    /// None yet, over the map from `low` to `high` (map pixels).
    pub fn new(low: [f32; 2], high: [f32; 2]) -> Self {
        let (i0, j0) = ((low[0] * FLAT_PER_PX).floor() as i64, (low[1] * FLAT_PER_PX).floor() as i64);
        let (i1, j1) = ((high[0] * FLAT_PER_PX).ceil() as i64, (high[1] * FLAT_PER_PX).ceil() as i64);
        let (width, height) = ((i1 - i0).max(1) as usize, (j1 - j0).max(1) as usize);
        Self { i0, j0, width, height, level: vec![0.0; width * height], weight: vec![0.0; width * height] }
    }

    /// A town's flat laid in: where it levels the ground more than what is there already (each town keeps to its
    /// own land, so they hardly meet).
    pub fn merge(&mut self, flat: &Flat) {
        for j in 0..flat.height {
            let y = flat.j0 + j as i64 - self.j0;
            if y < 0 || y >= self.height as i64 {
                continue;
            }
            for i in 0..flat.width {
                let x = flat.i0 + i as i64 - self.i0;
                if x < 0 || x >= self.width as i64 {
                    continue;
                }
                let (k, from) = (y as usize * self.width + x as usize, j * flat.width + i);
                if flat.weight[from] > self.weight[k] || (self.weight[k] == 0.0 && flat.level[from] != 0.0) {
                    self.weight[k] = flat.weight[from];
                    self.level[k] = flat.level[from];
                }
            }
        }
    }

    /// The ground at a point of the map (map pixels) whose relief is `relief` metres, brought to the towns' level as
    /// a GPU samples the flats (bilinear, cell middles at +0.5).
    pub fn apply(&self, x: f32, y: f32, relief: f32) -> f32 {
        let (fx, fy) = (x * FLAT_PER_PX - self.i0 as f32 - 0.5, y * FLAT_PER_PX - self.j0 as f32 - 0.5);
        if fx < -0.5 || fy < -0.5 || fx > self.width as f32 - 0.5 || fy > self.height as f32 - 0.5 {
            return relief;
        }
        let (x0, y0) = (fx.floor().max(0.0), fy.floor().max(0.0));
        let (tx, ty) = ((fx - x0).clamp(0.0, 1.0), (fy - y0).clamp(0.0, 1.0));
        let (c0, r0) = (x0 as usize, y0 as usize);
        let (c1, r1) = ((c0 + 1).min(self.width - 1), (r0 + 1).min(self.height - 1));
        let sample = |of: &[f32]| {
            let top = of[r0 * self.width + c0] * (1.0 - tx) + of[r0 * self.width + c1] * tx;
            let bottom = of[r1 * self.width + c0] * (1.0 - tx) + of[r1 * self.width + c1] * tx;
            top * (1.0 - ty) + bottom * ty
        };
        let (level, weight) = (sample(&self.level), sample(&self.weight));
        relief + (level - relief) * weight
    }

    /// Each cell's level and weight as half floats (little-endian), for an Image of FORMAT_RGH.
    pub fn half_floats(&self) -> Vec<u8> {
        self.level
            .iter()
            .zip(&self.weight)
            .flat_map(|(l, w)| {
                let (l, w) = (f16_bits(*l).to_le_bytes(), f16_bits(*w).to_le_bytes());
                [l[0], l[1], w[0], w[1]]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flats_merge_and_bring_the_ground_to_their_level() {
        let mut flats = Flats::new([10.0, 10.0], [20.0, 20.0]);
        let mut flat = Flat { i0: 60, j0: 60, width: 8, height: 8, level: vec![300.0; 64], weight: vec![0.0; 64] };
        for j in 2..6 {
            for i in 2..6 {
                flat.weight[j * 8 + i] = 1.0;
            }
        }
        flats.merge(&flat);
        // Cell (64, 64) of the grid is (16, 16) to (16.25, 16.25) on the map: level there, the relief far off.
        assert!((flats.apply(16.125, 16.125, 100.0) - 300.0).abs() < 1e-3);
        assert!((flats.apply(12.0, 12.0, 100.0) - 100.0).abs() < 1e-3);
        assert!((flats.apply(30.0, 30.0, 100.0) - 100.0).abs() < 1e-3);
        assert_eq!(flats.half_floats().len(), flats.width * flats.height * 4);
    }
}
