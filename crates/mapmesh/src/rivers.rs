//! Rivers: reading the rivers file (its format is described in scripts/map/export.ts) and building each river into a
//! strip two vertices wide, as the borders are, whose width the river shader sets from its stroke weight. Each river
//! is first smoothed into a curve through its points, so it turns as water does, not at corners.

use std::collections::BTreeMap;

use crate::build::{Mesh, strip};

/// "RIV1" read as a little-endian i32.
const MAGIC: i32 = 0x3156_4952;

#[derive(Debug, Clone, PartialEq)]
pub struct River {
    /// Natural Earth's stroke weight, about 0.15 to 2, growing downstream.
    pub weight: f32,
    /// Points in map pixels.
    pub points: Vec<[f32; 2]>,
}

pub fn parse_rivers(bytes: &[u8]) -> Result<Vec<River>, String> {
    let mut words = bytes.as_chunks::<4>().0.iter().map(|w| i32::from_le_bytes(*w));
    let mut next = || words.next().ok_or_else(|| "the rivers file ends early".to_string());
    if next()? != MAGIC {
        return Err("not a rivers file".into());
    }
    let per_pixel = next()? as f32;
    let count = usize::try_from(next()?).map_err(|_| "a negative count in the rivers file")?;
    let mut rivers = Vec::with_capacity(count);
    for _ in 0..count {
        let weight = next()? as f32 / 1000.0;
        let n = usize::try_from(next()?).map_err(|_| "a negative count in the rivers file")?;
        let (mut x, mut y) = (0i32, 0i32);
        let mut points = Vec::with_capacity(n);
        for _ in 0..n {
            x += next()?;
            y += next()?;
            points.push([x as f32 / per_pixel, y as f32 / per_pixel]);
        }
        rivers.push(River { weight, points });
    }
    Ok(rivers)
}

/// Each tile's rivers as strips (custom per vertex: the push direction, the stroke weight, 0), keyed by the tile of
/// each river's first point, as `build` keys lines.
pub fn build_rivers(rivers: &[River], map_width: f32, tile_size: f32) -> Vec<(usize, Mesh)> {
    let columns = (map_width / tile_size).ceil() as usize;
    let mut tiles: BTreeMap<usize, Mesh> = BTreeMap::new();
    for river in rivers {
        let Some(first) = river.points.first() else { continue };
        let column = ((first[0] / tile_size).floor().max(0.0) as usize).min(columns - 1);
        let row = (first[1] / tile_size).floor().max(0.0) as usize;
        strip(tiles.entry(row * columns + column).or_default(), &smooth(&river.points, STEP), false, river.weight, 0.0);
    }
    tiles.into_iter().collect()
}

/// The longest stretch of a smoothed river, in map pixels (a pixel is some 5 km; the closest zoom shows about 15
/// across the screen).
const STEP: f32 = 0.3;
/// The turn (radians) at which a stretch is cut into pieces `STEP` long; gentler turns are cut more coarsely.
const FULL_TURN: f32 = 1.0;
/// The most pieces one stretch between points is cut into.
const MOST_PIECES: usize = 16;

/// A centripetal Catmull-Rom curve through `points`, cut into stretches of at most `step` where it turns sharply (it
/// passes through every point, and never loops or overshoots where the points are unevenly spaced).
pub(crate) fn smooth(points: &[[f32; 2]], step: f32) -> Vec<[f32; 2]> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let at = |i: isize| points[i.clamp(0, n as isize - 1) as usize];
    let gap = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let mut out = Vec::with_capacity(n * 3);
    for i in 0..n - 1 {
        let (p1, p2) = (at(i as isize), at(i as isize + 1));
        // The ends are extended straight on.
        let p0 = if i == 0 { [2.0 * p1[0] - p2[0], 2.0 * p1[1] - p2[1]] } else { at(i as isize - 1) };
        let p3 = if i + 2 >= n { [2.0 * p2[0] - p1[0], 2.0 * p2[1] - p1[1]] } else { at(i as isize + 2) };
        out.push(p1);
        let length = gap(p1, p2);
        // Cut finely only where the river turns: a straight stretch stays one.
        let turn = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let cos = (u[0] * v[0] + u[1] * v[1]) / (gap(a, b) * gap(b, c)).max(1e-9);
            cos.clamp(-1.0, 1.0).acos()
        };
        let bend = (turn(p0, p1, p2).max(turn(p1, p2, p3)) / FULL_TURN).min(1.0);
        let pieces = ((length * bend / step).ceil() as usize).clamp(1, MOST_PIECES);
        if pieces == 1 {
            continue;
        }
        // Knots spaced by the square root of each stretch's length (Barry and Goldman's pyramid).
        let t1 = gap(p0, p1).sqrt().max(1e-4);
        let t2 = t1 + length.sqrt().max(1e-4);
        let t3 = t2 + gap(p2, p3).sqrt().max(1e-4);
        let lerp = |a: [f32; 2], b: [f32; 2], ta: f32, tb: f32, t: f32| {
            let w = (t - ta) / (tb - ta);
            [a[0] + (b[0] - a[0]) * w, a[1] + (b[1] - a[1]) * w]
        };
        for k in 1..pieces {
            let t = t1 + (t2 - t1) * k as f32 / pieces as f32;
            let a1 = lerp(p0, p1, 0.0, t1, t);
            let a2 = lerp(p1, p2, t1, t2, t);
            let a3 = lerp(p2, p3, t2, t3, t);
            let b1 = lerp(a1, a2, 0.0, t2, t);
            let b2 = lerp(a2, a3, t1, t3, t);
            out.push(lerp(b1, b2, t1, t2, t));
        }
    }
    out.push(points[n - 1]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(rivers: &[(i32, &[[i32; 2]])]) -> Vec<u8> {
        let mut words = vec![MAGIC, 4, rivers.len() as i32];
        for (weight, points) in rivers {
            words.extend([*weight, points.len() as i32]);
            let mut last = [0, 0];
            for p in *points {
                words.extend([p[0] - last[0], p[1] - last[1]]);
                last = *p;
            }
        }
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn rivers_become_strips_with_their_weight() {
        let bytes = file(&[(500, &[[40, 40], [80, 40], [80, 120]]), (1500, &[[4000, 8], [4100, 8]])]);
        let rivers = parse_rivers(&bytes).unwrap();
        assert_eq!(rivers[0], River { weight: 0.5, points: vec![[10.0, 10.0], [20.0, 10.0], [20.0, 30.0]] });
        assert_eq!(rivers[1].points, vec![[1000.0, 2.0], [1025.0, 2.0]]);

        let tiles = build_rivers(&rivers, 2048.0, 512.0);
        assert_eq!(tiles.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1]);
        let mesh = &tiles[0].1;
        // A pair of vertices per point of the smoothed river, two triangles per stretch between points.
        let points = smooth(&rivers[0].points, STEP).len();
        assert_eq!(mesh.positions.len(), 2 * points);
        assert_eq!(mesh.indices.len(), 6 * (points - 1));
        // Each pair is pushed apart across the river, and carries its weight.
        for pair in mesh.custom.chunks(8) {
            assert_eq!((pair[0], pair[1]), (-pair[4], -pair[5]));
            assert_eq!((pair[2], pair[6]), (0.5, 0.5));
        }
        // At the start, heading about east, the push is about north-south.
        assert!(mesh.custom[1].abs() > 0.95, "{:?}", &mesh.custom[..2]);
        assert!(parse_rivers(&bytes[..bytes.len() - 4]).is_err());
    }

    #[test]
    fn smoothing_passes_through_the_points_in_short_stretches() {
        let points = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [3.0, 1.2]];
        let curve = smooth(&points, 0.2);
        for p in points {
            assert!(curve.contains(&p));
        }
        let mut longest: f32 = 0.0;
        for w in curve.windows(2) {
            longest = longest.max(((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt());
        }
        assert!(longest < 0.25, "{longest}");
        // No overshoot past the corner: the curve stays within the points' box, nearly.
        assert!(curve.iter().all(|p| p[0] > -0.05 && p[0] < 3.05 && p[1] > -0.1 && p[1] < 1.25));
        // Two points stay a straight line.
        assert_eq!(smooth(&points[..2], 0.2), points[..2].to_vec());
    }
}
