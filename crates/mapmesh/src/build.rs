//! Shapes to meshes: fills by ear clipping, and lines as strips two vertices wide whose width the line shader sets
//! in screen pixels.

use std::collections::BTreeMap;

use crate::shapes::Shapes;

/// Triangles in the map's pixels on the plane y = 0.
#[derive(Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    /// Per vertex: the county (fills), the lake (lakes, from 1), or the direction to push the vertex out and the
    /// counties on either side (lines: dx, dy, plus, minus: the county the push direction points into, then the one
    /// behind it; 0 for water on that side, both 0 for a lake shore).
    pub custom: Vec<f32>,
    /// Rivers only, four per vertex: how far along the river it is from either end, and its meanders' phase and
    /// swing (`build_rivers`).
    pub custom1: Vec<f32>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

/// One square of the map: what starts in it, whole (a shape or line is never cut, so tiles overlap a little).
#[derive(Debug, Default)]
pub struct Tile {
    /// Row-major from the top left, `columns` per row.
    pub index: usize,
    pub fills: Mesh,
    pub lakes: Mesh,
    pub lines: Mesh,
}

/// Builds the meshes of every tile that has any, in tile order. `map_width` is the image's width in pixels, where
/// the map wraps; `tile_size` is a tile's side in pixels.
pub fn build(shapes: &Shapes, map_width: f32, tile_size: f32) -> Vec<Tile> {
    let columns = (map_width / tile_size).ceil() as usize;
    let tile_of = |p: [f32; 2]| {
        let column = ((p[0] / tile_size).floor().max(0.0) as usize).min(columns - 1);
        let row = (p[1] / tile_size).floor().max(0.0) as usize;
        row * columns + column
    };
    let mut tiles: BTreeMap<usize, Tile> = BTreeMap::new();

    let mut earcut = earcut::Earcut::new();
    let mut points = Vec::new();
    let mut holes = Vec::new();
    let mut ring = Vec::new();
    let mut triangles: Vec<u32> = Vec::new();

    // Fills.
    for (kind, list) in [(Kind::County, &shapes.counties), (Kind::Lake, &shapes.lakes)] {
        for (i, shape) in list.iter().enumerate() {
            for polygon in shape {
                points.clear();
                holes.clear();
                for (k, refs) in polygon.iter().enumerate() {
                    shapes.ring(refs, &mut ring);
                    ring.pop(); // ear clipping wants rings open
                    if k > 0 {
                        holes.push(points.len() as u32);
                    }
                    points.extend_from_slice(&ring);
                }
                if points.len() < 3 {
                    continue;
                }
                earcut.earcut(points.iter().copied(), &holes, &mut triangles);
                let t = tile(&mut tiles, tile_of(points[0]));
                let mesh = if kind == Kind::County { &mut t.fills } else { &mut t.lakes };
                let base = mesh.positions.len() as u32;
                mesh.positions.extend(points.iter().map(|p| [p[0], 0.0, p[1]]));
                mesh.custom.extend(std::iter::repeat_n((i + 1) as f32, points.len()));
                mesh.indices.extend(triangles.iter().map(|&v| base + v));
            }
        }
    }

    // Borders and coasts: each arc a county uses, once, with the county on each side of it.
    let sides = sides(shapes);
    for (arc, &[plus, minus]) in shapes.arcs.iter().zip(&sides) {
        // Not a county's, the same county on both sides, or the antimeridian, where the map wraps.
        let unused = plus == 0 && minus == 0;
        if unused || plus == minus || arc.iter().all(|p| p[0] <= 0.0) || arc.iter().all(|p| p[0] >= map_width) {
            continue;
        }
        strip(&mut tile(&mut tiles, tile_of(arc[0])).lines, arc, false, plus as f32, minus as f32);
    }
    // Lake shores.
    for refs in shapes.lakes.iter().flatten().flatten() {
        shapes.ring(refs, &mut ring);
        if let Some(&first) = ring.first() {
            strip(&mut tile(&mut tiles, tile_of(first)).lines, &ring, true, 0.0, 0.0);
        }
    }

    tiles.into_values().collect()
}

/// The counties on either side of each arc (from 1; 0 for water or nothing): the one on its right as it runs (where
/// `strip` pushes its plus side), then the one on its left. A ring that turns clockwise on the map (y south) has its
/// inside on its right; a hole's county lies outside the hole.
fn sides(shapes: &Shapes) -> Vec<[u32; 2]> {
    let mut sides = vec![[0u32; 2]; shapes.arcs.len()];
    let mut ring = Vec::new();
    for (i, shape) in shapes.counties.iter().enumerate() {
        for polygon in shape {
            for (k, refs) in polygon.iter().enumerate() {
                shapes.ring(refs, &mut ring);
                let inside_right = (signed_area(&ring) > 0.0) != (k > 0);
                for &r in refs {
                    let forward = r >= 0;
                    let arc = if forward { r as usize } else { !r as usize };
                    sides[arc][usize::from(inside_right != forward)] = (i + 1) as u32;
                }
            }
        }
    }
    sides
}

/// The borders between counties (of any rank: a county's, a province's or a realm's), each an arc's points: what a
/// river running along a border is drawn on (`build_rivers`).
pub fn borders(shapes: &Shapes) -> Vec<Vec<[f32; 2]>> {
    shapes
        .arcs
        .iter()
        .zip(sides(shapes))
        .filter(|(arc, [plus, minus])| *plus != 0 && *minus != 0 && plus != minus && arc.len() > 1)
        .map(|(arc, _)| arc.clone())
        .collect()
}

fn tile(tiles: &mut BTreeMap<usize, Tile>, index: usize) -> &mut Tile {
    tiles.entry(index).or_insert_with(|| Tile { index, ..Default::default() })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    County,
    Lake,
}

/// A line along `points` as a strip of vertex pairs, each pair at a point and pushed apart by the shader along the
/// mitered normal stored with it (unit length on straight stretches, longer at corners).
pub(crate) fn strip(mesh: &mut Mesh, points: &[[f32; 2]], closed: bool, a: f32, b: f32) {
    let mut p: Vec<[f32; 2]> = Vec::with_capacity(points.len());
    for &q in points {
        if p.last() != Some(&q) {
            p.push(q);
        }
    }
    if closed && p.len() > 1 && p.first() == p.last() {
        p.pop();
    }
    let n = p.len();
    if n < 2 {
        return;
    }
    let normal = |i: usize, j: usize| {
        let (dx, dy) = (p[j][0] - p[i][0], p[j][1] - p[i][1]);
        let length = (dx * dx + dy * dy).sqrt();
        [-dy / length, dx / length]
    };
    let base = mesh.positions.len() as u32;
    // A closed line repeats its first pair at the end.
    let pairs = if closed { n + 1 } else { n };
    for k in 0..pairs {
        let i = k % n;
        let before = (closed || i > 0).then(|| normal((i + n - 1) % n, i));
        let after = (closed || i + 1 < n).then(|| normal(i, (i + 1) % n));
        let m = match (before, after) {
            (Some(u), Some(v)) => miter(u, v),
            (Some(u), None) | (None, Some(u)) => u,
            (None, None) => unreachable!("a line has at least two points"),
        };
        for side in [1.0, -1.0] {
            mesh.positions.push([p[i][0], 0.0, p[i][1]]);
            mesh.custom.extend([m[0] * side, m[1] * side, a, b]);
        }
    }
    for k in 0..pairs as u32 - 1 {
        let v = base + 2 * k;
        mesh.indices.extend([v, v + 1, v + 2, v + 1, v + 3, v + 2]);
    }
}

/// Twice a closed ring's area, positive when it turns clockwise on the map (y south).
fn signed_area(ring: &[[f32; 2]]) -> f64 {
    ring.windows(2).map(|w| w[0][0] as f64 * w[1][1] as f64 - w[1][0] as f64 * w[0][1] as f64).sum()
}

/// The direction to push a corner out so both sides keep their width; capped at sharp turns.
fn miter(u: [f32; 2], v: [f32; 2]) -> [f32; 2] {
    let s = [u[0] + v[0], u[1] + v[1]];
    let length = (s[0] * s[0] + s[1] * s[1]).sqrt();
    if length < 1e-6 {
        return u;
    }
    let m = [s[0] / length, s[1] / length];
    let stretch = 1.0 / (m[0] * u[0] + m[1] * u[1]).max(0.4);
    [m[0] * stretch, m[1] * stretch]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{parse, tests::file};

    fn area(mesh: &Mesh) -> f32 {
        mesh.indices
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| mesh.positions[t[k] as usize]);
                ((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])).abs() / 2.0
            })
            .sum()
    }

    /// Two 10 x 10 counties side by side, the left one with a 2 x 2 hole, and a lake.
    fn two_counties() -> Shapes {
        parse(&file(
            &[
                &[[10, 0], [10, 10]],
                &[[10, 10], [0, 10], [0, 0], [10, 0]],
                &[[10, 0], [20, 0], [20, 10], [10, 10]],
                &[[4, 4], [6, 4], [6, 6], [4, 6], [4, 4]],
                &[[30, 0], [32, 0], [32, 2], [30, 0]],
            ],
            &[vec![vec![vec![0, 1], vec![3]]], vec![vec![vec![2, !0]]]],
            &[vec![vec![vec![4]]]],
        ))
        .unwrap()
    }

    #[test]
    fn fills_cover_each_county_minus_its_holes() {
        let tiles = build(&two_counties(), 64.0, 64.0);
        assert_eq!(tiles.len(), 1);
        let fills = &tiles[0].fills;
        assert!((area(fills) - (96.0 + 100.0)).abs() < 1e-3);
        // Each vertex carries its county: 4 + 4 for the first, 4 for the second.
        assert_eq!(fills.custom.iter().filter(|&&c| c == 1.0).count(), 8);
        assert_eq!(fills.custom.iter().filter(|&&c| c == 2.0).count(), 4);
        assert!((area(&tiles[0].lakes) - 2.0).abs() < 1e-3);
    }

    #[test]
    fn lines_know_the_counties_on_either_side() {
        let tiles = build(&two_counties(), 64.0, 64.0);
        let sides: Vec<[f32; 2]> = tiles[0].lines.custom.chunks(4).map(|c| [c[2], c[3]]).collect();
        // The shared border, the left county's coast, its hole's (the hole is no one's: water on the side the push
        // points into), the right county's coast, and the lake shore.
        assert_eq!(sides.iter().filter(|s| **s == [1.0, 2.0]).count(), 4);
        assert_eq!(sides.iter().filter(|s| **s == [1.0, 0.0]).count(), 2 * 4);
        assert_eq!(sides.iter().filter(|s| **s == [0.0, 1.0]).count(), 2 * 5);
        assert_eq!(sides.iter().filter(|s| **s == [2.0, 0.0]).count(), 2 * 4);
        assert_eq!(sides.iter().filter(|s| **s == [0.0, 0.0]).count(), 2 * 4);
        // Along the shared border (x = 10), the plus side's vertex is pushed west, into the left county.
        let lines = &tiles[0].lines;
        let plus = (0..lines.positions.len())
            .step_by(2)
            .find(|&v| lines.custom[4 * v + 2] == 1.0 && lines.custom[4 * v + 3] == 2.0);
        assert!(lines.custom[4 * plus.unwrap()] < 0.0);
    }

    #[test]
    fn a_straight_line_is_pushed_out_one_unit_and_a_corner_further() {
        let mut mesh = Mesh::default();
        strip(&mut mesh, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], false, 1.0, 2.0);
        assert_eq!(mesh.positions.len(), 6);
        assert_eq!(mesh.indices.len(), 12);
        let push = |v: usize| [mesh.custom[4 * v], mesh.custom[4 * v + 1]];
        assert_eq!(push(0), [0.0, 1.0]);
        assert_eq!(push(1), [0.0, -1.0]);
        let corner = push(2);
        assert!(((corner[0] * corner[0] + corner[1] * corner[1]).sqrt() - 2f32.sqrt()).abs() < 1e-5);
    }

    #[test]
    fn the_antimeridian_gets_no_line() {
        // One county cut by the map's edge at x = 0: its arc along the edge is no coast.
        let shapes =
            parse(&file(&[&[[0, 0], [0, 10]], &[[0, 10], [5, 10], [5, 0], [0, 0]]], &[vec![vec![vec![0, 1]]]], &[]))
                .unwrap();
        let tiles = build(&shapes, 64.0, 64.0);
        assert_eq!(tiles[0].lines.positions.len(), 2 * 4);
    }

    #[test]
    fn shapes_go_to_the_tile_they_start_in() {
        let tiles = build(&two_counties(), 64.0, 16.0);
        // Both counties start in the top-left tile; the lake starts at x = 30, in the second column.
        assert_eq!(tiles.iter().map(|t| t.index).collect::<Vec<_>>(), vec![0, 1]);
        assert!(tiles[1].fills.is_empty() && !tiles[1].lakes.is_empty());
    }
}
