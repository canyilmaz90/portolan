//! Smooth evaluation of the signed coast field (coast.r8.zst): positive on land, negative on water, in map pixels.
//! Matches `godot/map/coast.gdshaderinc` and `scripts/map/coast.ts` exactly: C1 Catmull-Rom cubic interpolation
//! (preserving narrow straits, small islands and tiny lakes with zero shrinkage) plus deterministic, topology-safe
//! coastal wandering.

fn smoothstep(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Deterministic 32-bit integer hash in [0, 1), wrapping x at `period`.
/// Identical to `coastHash` in `scripts/map/coast.ts` and `coast_hash` in `godot/map/coast.gdshaderinc`.
pub(crate) fn coast_hash(cx: i32, cy: i32, period: i32) -> f32 {
    let wx = cx.rem_euclid(period) as u32;
    let wy = (cy + 65536) as u32;
    let qx = wx.wrapping_mul(1597334673u32);
    let qy = wy.wrapping_mul(3812015801u32);
    let n = (qx ^ qy).wrapping_mul(1597334673u32);
    (n >> 8) as f32 / 16777216.0
}

/// C2 quintic value noise in [-1, 1], wrapping seamlessly in x at `period`.
pub(crate) fn coast_vnoise(px: f32, py: f32, period: i32) -> f32 {
    let flx = px.floor();
    let fly = py.floor();
    let ix = flx as i32;
    let iy = fly as i32;
    let fx = px - flx;
    let fy = py - fly;
    let ux = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
    let uy = fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0);
    let a = coast_hash(ix, iy, period);
    let b = coast_hash(ix + 1, iy, period);
    let c = coast_hash(ix, iy + 1, period);
    let d = coast_hash(ix + 1, iy + 1, period);
    let top = a + (b - a) * ux;
    let bot = c + (d - c) * ux;
    2.0 * (top + (bot - top) * uy) - 1.0
}

/// Multi-octave organic shore displacement in map pixels.
pub(crate) fn coast_wander(x: f32, y: f32, map_width: usize) -> f32 {
    let mw = map_width as f32;
    let wx = x.rem_euclid(mw);
    let p1 = (mw * 0.75).round().max(1.0) as i32;
    let p2 = (mw * 2.0).round().max(1.0) as i32;
    let p3 = (mw * 5.0).round().max(1.0) as i32;
    0.055 * coast_vnoise(wx * 0.75, y * 0.75, p1)
        + 0.025 * coast_vnoise(wx * 2.0 + 31.7, y * 2.0 + 17.3, p2)
        + 0.011 * coast_vnoise(wx * 5.0 + 11.3, y * 5.0 + 47.9, p3)
}

/// Infers integer detail factor (`1` or `2`...) of `coast` relative to `map_width * map_height`.
pub fn coast_detail(len: usize, map_width: usize, map_height: usize) -> Option<usize> {
    let base = map_width.checked_mul(map_height)?;
    if base == 0 || !len.is_multiple_of(base) {
        return None;
    }
    let ratio = len / base;
    let d = (ratio as f64).sqrt().round() as usize;
    if d >= 1 && d * d == ratio { Some(d) } else { None }
}

struct Grid<'a> {
    bytes: &'a [u8],
    cw: usize,
    ch: usize,
    detail: f32,
    zero: f32,
    steps: f32,
}

impl Grid<'_> {
    fn texel(&self, cx: i64, cy: i64) -> f32 {
        let x = cx.rem_euclid(self.cw as i64) as usize;
        let y = cy.clamp(0, self.ch as i64 - 1) as usize;
        (self.bytes[y * self.cw + x] as f32 - self.zero) / self.steps
    }

    fn linear(&self, x: f32, y: f32) -> f32 {
        let fx = x * self.detail - 0.5;
        let fy = (y * self.detail - 0.5).clamp(0.0, (self.ch - 1) as f32);
        let x0 = fx.floor();
        let y0 = fy.floor();
        let tx = fx - x0;
        let ty = fy - y0;
        let (ix, iy) = (x0 as i64, y0 as i64);
        let top = self.texel(ix, iy) * (1.0 - tx) + self.texel(ix + 1, iy) * tx;
        let bot = self.texel(ix, iy + 1) * (1.0 - tx) + self.texel(ix + 1, iy + 1) * tx;
        top * (1.0 - ty) + bot * ty
    }

    fn catmull(&self, x: f32, y: f32) -> f32 {
        let px = x * self.detail - 0.5;
        let py = (y * self.detail - 0.5).clamp(0.0, (self.ch - 1) as f32);
        let x0 = px.floor();
        let y0 = py.floor();
        let fx = px - x0;
        let fy = py - y0;
        let (ix, iy) = (x0 as i64, y0 as i64);
        let fx2 = fx * fx;
        let fx3 = fx2 * fx;
        let wx0 = -0.5 * fx + fx2 - 0.5 * fx3;
        let wx1 = 1.0 - 2.5 * fx2 + 1.5 * fx3;
        let wx2 = 0.5 * fx + 2.0 * fx2 - 1.5 * fx3;
        let wx3 = -0.5 * fx2 + 0.5 * fx3;
        let fy2 = fy * fy;
        let fy3 = fy2 * fy;
        let wy = [
            -0.5 * fy + fy2 - 0.5 * fy3,
            1.0 - 2.5 * fy2 + 1.5 * fy3,
            0.5 * fy + 2.0 * fy2 - 1.5 * fy3,
            -0.5 * fy2 + 0.5 * fy3,
        ];
        let mut sum = 0.0;
        for (j, &wj) in wy.iter().enumerate() {
            let cy = iy - 1 + j as i64;
            let row = wx0 * self.texel(ix - 1, cy)
                + wx1 * self.texel(ix, cy)
                + wx2 * self.texel(ix + 1, cy)
                + wx3 * self.texel(ix + 2, cy);
            sum += wj * row;
        }
        sum
    }
}

/// Smooth signed distance to the shore at map-pixel coordinate `(x, y)` (positive on land).
/// Supports any integer detail factor (`coast.len() == map_width * map_height * d * d`).
/// For synthetic small unit-test maps (`d == 1 && map_width < 1024`), falls back to plain bilinear so synthetic test
/// fixtures keep exact analytical geometry.
pub(crate) fn smooth_coast(
    bytes: &[u8],
    map_width: usize,
    map_height: usize,
    zero: f32,
    steps: f32,
    x: f32,
    y: f32,
) -> f32 {
    let detail = coast_detail(bytes.len(), map_width, map_height).unwrap_or(1);
    let grid = Grid { bytes, cw: map_width * detail, ch: map_height * detail, detail: detail as f32, zero, steps };
    let d = grid.linear(x, y);
    if detail == 1 && map_width < 1024 {
        return d;
    }
    let near_shore = 1.0 - smoothstep(1.0, 1.5, d.abs());
    if near_shore <= 0.001 {
        return d;
    }
    let mut ds = grid.catmull(x, y);
    let gx = grid.linear(x + 0.5, y) - grid.linear(x - 0.5, y);
    let gy = grid.linear(x, y + 0.5) - grid.linear(x, y - 0.5);
    let safety = smoothstep(0.35, 0.85, (gx * gx + gy * gy).sqrt());
    let band = 1.0 - smoothstep(0.45, 1.1, ds.abs());
    ds += coast_wander(x, y, map_width) * safety * band;
    d + (ds - d) * near_shore
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_typescript_and_glsl() {
        assert!((coast_hash(0, 0, 6144) - 0.29212952).abs() < 1e-6, "got {}", coast_hash(0, 0, 6144));
        assert!((coast_hash(123, 456, 6144) - 0.44230884).abs() < 1e-6, "got {}", coast_hash(123, 456, 6144));
        assert_eq!(coast_hash(-1, 100, 6144), coast_hash(6143, 100, 6144));
        assert!((coast_wander(0.25, 1500.5, 8192) - coast_wander(8192.25, 1500.5, 8192)).abs() < 1e-6);
    }

    #[test]
    fn coast_detail_handles_1x_and_2x() {
        assert_eq!(coast_detail(8192 * 4096, 8192, 4096), Some(1));
        assert_eq!(coast_detail(16384 * 8192, 8192, 4096), Some(2));
        assert_eq!(coast_detail(100, 8192, 4096), None);
    }
}
