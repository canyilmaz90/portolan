//! The terrain's heights (scripts/terrain/export.ts writes them): whole metres on the map's pixel grid, 0 at sea and
//! a lake's surface over the lake; and the relief, the smoothed ground Godot raises, on a grid of two map pixels a
//! cell. Sampled here as the terrain shader samples them, so a ray from the camera finds the ground Godot draws.

/// Heights in metres, row-major from the top; x wraps. A cell is `cell` map pixels across.
#[derive(Clone, Debug)]
pub struct HeightField {
    pub width: usize,
    pub height: usize,
    pub cell: f32,
    pub metres: Vec<i16>,
}

impl HeightField {
    /// From the file's bytes after zstd: little-endian i16s, each the difference from the pixel before it in its row;
    /// `width` x `height` cells of `cell` map pixels.
    pub fn from_row_deltas(bytes: &[u8], width: usize, height: usize, cell: f32) -> Result<Self, String> {
        if bytes.len() != width * height * 2 {
            return Err(format!("{} bytes of heights, expected {}", bytes.len(), width * height * 2));
        }
        let mut metres = Vec::with_capacity(width * height);
        for row in bytes.chunks_exact(width * 2) {
            let mut h = 0i16;
            for d in row.as_chunks::<2>().0 {
                h = h.wrapping_add(i16::from_le_bytes(*d));
                metres.push(h);
            }
        }
        Ok(Self { width, height, cell, metres })
    }

    /// The heights as half floats (little-endian), for a texture.
    pub fn half_floats(&self) -> Vec<u8> {
        self.metres.iter().flat_map(|&m| f16_bits(m as f32).to_le_bytes()).collect()
    }

    /// The surface the terrain draws at a point of the map (in map pixels; cell centers at +0.5 cells), bilinear as a GPU
    /// samples a texture; never below sea level.
    pub fn surface_at(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (x / self.cell - 0.5, (y / self.cell - 0.5).clamp(0.0, (self.height - 1) as f32));
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let column = |dx: f32| (x0 + dx).rem_euclid(self.width as f32) as usize;
        let (c0, c1) = (column(0.0), column(1.0));
        let r0 = y0 as usize;
        let r1 = (r0 + 1).min(self.height - 1);
        let h = |c: usize, r: usize| self.metres[r * self.width + c].max(0) as f32;
        let top = h(c0, r0) * (1.0 - tx) + h(c1, r0) * tx;
        let bottom = h(c0, r1) * (1.0 - tx) + h(c1, r1) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// Where a ray (in the map's 3D space: x east, y up, z south, one unit a pixel) first meets the ground drawn with
    /// `scale` world units per metre, as (x, height, z); `None` if it points away from the ground or misses it.
    pub fn raycast(&self, origin: [f32; 3], dir: [f32; 3], scale: f32) -> Option<[f32; 3]> {
        self.raycast_on(origin, dir, scale, |x, y| self.surface_at(x, y))
    }

    /// `raycast` on the ground `surface` gives (metres at a point of the map: this field's, changed as it may be).
    pub fn raycast_on(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        scale: f32,
        surface: impl Fn(f32, f32) -> f32,
    ) -> Option<[f32; 3]> {
        if dir[1] >= -1e-6 {
            return None;
        }
        let at = |t: f32| [origin[0] + dir[0] * t, origin[1] + dir[1] * t, origin[2] + dir[2] * t];
        let above = |p: [f32; 3]| p[1] - surface(p[0], p[2]) * scale;
        // From where the ray comes down to the highest ground to where it reaches sea level, in steps of half a pixel.
        let top = 9000.0 * scale;
        let t_start = ((origin[1] - top) / -dir[1]).max(0.0);
        let t_end = origin[1] / -dir[1];
        if t_end < t_start {
            return None;
        }
        let flat = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt();
        let step = if flat > 1e-6 { (0.5 / flat).min(t_end - t_start).max(1e-3) } else { t_end - t_start };
        let mut t0 = t_start;
        while t0 < t_end {
            let t1 = (t0 + step).min(t_end);
            if above(at(t1)) <= 0.0 {
                // Bisect the step for the crossing.
                let (mut lo, mut hi) = (t0, t1);
                for _ in 0..20 {
                    let mid = 0.5 * (lo + hi);
                    if above(at(mid)) > 0.0 { lo = mid } else { hi = mid }
                }
                return Some(at(hi));
            }
            t0 = t1;
        }
        Some(at(t_end))
    }
}

/// An f32 as half-float bits, rounded to nearest even (overflow becomes infinity, tiny values 0).
pub fn f16_bits(v: f32) -> u16 {
    let x = v.to_bits();
    let sign = ((x >> 16) & 0x8000) as u16;
    let exponent = ((x >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = x & 0x7f_ffff;
    if exponent >= 31 {
        return sign | 0x7c00;
    }
    if exponent <= 0 {
        // Too small for a normal half: heights never are, so flush to zero.
        return sign;
    }
    let mut h = ((exponent as u32) << 10) | (mantissa >> 13);
    let rest = mantissa & 0x1fff;
    if rest > 0x1000 || (rest == 0x1000 && h & 1 == 1) {
        // A carry into the exponent is still right.
        h += 1;
    }
    sign | h as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deltas(rows: &[&[i16]]) -> Vec<u8> {
        rows.iter()
            .flat_map(|row| {
                let mut before = 0i16;
                row.iter().flat_map(move |&h| {
                    let d = h.wrapping_sub(before);
                    before = h;
                    d.to_le_bytes()
                })
            })
            .collect()
    }

    #[test]
    fn rows_of_differences_come_back_as_heights() {
        let field = HeightField::from_row_deltas(&deltas(&[&[0, 10, -5, 8848], &[3, 3, 0, -430]]), 4, 2, 1.0).unwrap();
        assert_eq!(field.metres, vec![0, 10, -5, 8848, 3, 3, 0, -430]);
        assert!(HeightField::from_row_deltas(&[0; 6], 2, 2, 1.0).is_err());
    }

    #[test]
    fn half_floats_round_to_nearest_even() {
        for (v, bits) in [(0.0, 0), (1.0, 0x3c00), (-2.0, 0xc000), (2048.0, 0x6800), (2049.0, 0x6800), (2051.0, 0x6802)]
        {
            assert_eq!(f16_bits(v), bits, "{v}");
        }
        assert_eq!(f16_bits(8848.0), 0x7052);
        assert_eq!(f16_bits(1e6), 0x7c00);
    }

    #[test]
    fn the_surface_is_bilinear_wraps_east_west_and_never_dips_below_the_sea() {
        let field = HeightField { width: 4, height: 2, cell: 1.0, metres: vec![0, 100, 200, 300, 0, 100, 200, -50] };
        assert_eq!(field.surface_at(1.5, 0.5), 100.0);
        assert_eq!(field.surface_at(2.0, 0.5), 150.0);
        // Halfway from the last column back to the first.
        assert_eq!(field.surface_at(4.0, 0.5), 150.0);
        assert_eq!(field.surface_at(3.5, 1.5), 0.0);
        assert_eq!(field.surface_at(1.5, 1.0), 100.0);
        // The same heights on cells of two map pixels: the same surface, twice as large.
        let wide = HeightField { cell: 2.0, ..field };
        assert_eq!(wide.surface_at(4.0, 1.0), 150.0);
        assert_eq!(wide.surface_at(8.0, 1.0), 150.0);
    }

    #[test]
    fn a_ray_meets_a_mountain_before_the_plain_behind_it() {
        // A ridge of 1000 m along column 5 of a flat field 16 pixels wide.
        let mut metres = vec![0i16; 16 * 4];
        for row in 0..4 {
            metres[row * 16 + 5] = 1000;
        }
        let field = HeightField { width: 16, height: 4, cell: 1.0, metres };
        let scale = 0.01;
        // Looking east and down from above column 1: without the ridge the ray would reach the ground at x = 11.
        let hit = field.raycast([1.0, 10.0, 2.0], [1.0, -1.0, 0.0], scale).unwrap();
        assert!(hit[0] > 4.5 && hit[0] < 5.5, "{hit:?}");
        assert!((hit[1] - field.surface_at(hit[0], hit[2]) * scale).abs() < 1e-3);
        // Straight down onto the plain.
        let hit = field.raycast([9.5, 10.0, 2.0], [0.0, -1.0, 0.0], scale).unwrap();
        assert_eq!(hit, [9.5, 0.0, 2.0]);
        assert!(field.raycast([1.0, 10.0, 2.0], [1.0, 0.5, 0.0], scale).is_none());
    }
}
