//! Tiling noise for the terrain's patterns (map/terrain.gd makes a texture of it): four independent channels of
//! gradient noise, each of a few octaves, that repeat across the tile's edges. A texture fetch is far cheaper than
//! noise worked out in a shader, on a phone above all.

/// Lattice cells across the tile at the first octave, and the octaves.
const CELLS: usize = 8;
const OCTAVES: usize = 4;

/// A `size` x `size` RGBA8 tile, row-major: each channel its own fractal gradient noise, stretched to 0-255.
pub fn tiling_noise(size: usize, seed: u32) -> Vec<u8> {
    let mut out = vec![0u8; size * size * 4];
    for channel in 0..4 {
        let seed = seed.wrapping_mul(4).wrapping_add(channel as u32);
        let mut values = vec![0f32; size * size];
        let mut amplitude = 1.0;
        for octave in 0..OCTAVES {
            let cells = CELLS << octave;
            let octave_seed = seed.wrapping_mul(31).wrapping_add(octave as u32);
            for y in 0..size {
                for x in 0..size {
                    let p = [x as f32 / size as f32 * cells as f32, y as f32 / size as f32 * cells as f32];
                    values[y * size + x] += amplitude * gradient(p, cells, octave_seed);
                }
            }
            amplitude *= 0.5;
        }
        let (lo, hi) = values.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        for (i, v) in values.iter().enumerate() {
            out[i * 4 + channel] = ((v - lo) / (hi - lo).max(1e-6) * 255.0).round() as u8;
        }
    }
    out
}

/// Gradient noise at `p` on a lattice that repeats every `cells`, about -0.7 to 0.7.
fn gradient(p: [f32; 2], cells: usize, seed: u32) -> f32 {
    let (x0, y0) = (p[0].floor(), p[1].floor());
    let (fx, fy) = (p[0] - x0, p[1] - y0);
    let corner = |dx: usize, dy: usize| {
        let (cx, cy) = ((x0 as usize + dx) % cells, (y0 as usize + dy) % cells);
        let angle = hash(cx as u32, cy as u32, seed) as f32 / u32::MAX as f32 * std::f32::consts::TAU;
        angle.cos() * (fx - dx as f32) + angle.sin() * (fy - dy as f32)
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(fx), fade(fy));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * u;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * u;
    top + (bottom - top) * v
}

fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_tiles_and_fills_its_range() {
        let size = 64;
        let tile = tiling_noise(size, 7);
        assert_eq!(tile, tiling_noise(size, 7), "the same seed, the same tile");
        for channel in 0..4 {
            let at = |x: usize, y: usize| tile[(y * size + x) * 4 + channel] as i32;
            // Across the seam, neighbours differ no more than neighbours inside.
            let inside = (0..size).map(|y| (at(size / 2, y) - at(size / 2 - 1, y)).abs()).max().unwrap();
            let seam = (0..size).map(|y| (at(0, y) - at(size - 1, y)).abs()).max().unwrap();
            assert!(seam <= inside + 8, "channel {channel}: seam {seam}, inside {inside}");
            let (lo, hi) = (0..size * size).fold((255, 0), |(lo, hi), i| {
                let v = tile[i * 4 + channel] as i32;
                (lo.min(v), hi.max(v))
            });
            assert_eq!((lo, hi), (0, 255));
        }
        // The channels are independent.
        assert_ne!(tile.iter().step_by(4).collect::<Vec<_>>(), tile.iter().skip(1).step_by(4).collect::<Vec<_>>());
    }
}
