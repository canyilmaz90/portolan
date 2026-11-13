//! The bands along the borders between counties: the ground within some distance of a border, on each side of it,
//! which the band shader colors by who holds that side (a realm's band along its outer border, a subject's along its
//! own). The shader decides how wide each side's band is, so the geometry must hold at any width, on any border:
//! - along each stretch of a border, a trapezoid on each side, from the border's points (the middle) out to vertices
//!   the shader pushes away (gentle turns share a mitered vertex; a sharp turn ends one stretch's trapezoids and
//!   starts the next's, with a fan around the outside of the corner);
//! - around each point where borders meet, a fan for each county there, across its whole corner.
//!
//! These overlap freely (inside a sharp turn, around a junction, where a border runs close to another). Every vertex
//! knows how far it is from the border, so every pixel does, and the shader keeps for each pixel the piece nearest
//! its border (through the depth buffer): together they draw exactly the ground within the band's width of the
//! border, however it winds, with no folds, spikes or gaps.
//!
//! Per vertex: its place across the band in `positions`' y (`PLUS`, `MINUS` or `MIDDLE`: on the border itself), and
//! in `custom` the direction it's pushed in (unit length; a miter a little longer) and the counties on the plus and
//! minus sides (for a junction's fan: the county whose corner it is, as plus, and another county there, as minus).

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, TAU};

use crate::build::Mesh;

/// A vertex's place across its band: pushed to the plus side (the right, y south, as the border runs), to the minus
/// side, or on the border.
pub const PLUS: f32 = 1.0;
pub const MINUS: f32 = -1.0;
pub const MIDDLE: f32 = 0.0;

/// How far a fan's pushes turn from one to the next, at most (radians).
const ROUND_STEP: f32 = 0.35;
/// The sharpest turn (radians) whose two stretches share a mitered vertex: the miter is under 1.2% longer than the
/// band is wide.
const GENTLE: f32 = 0.3;

fn rotate(v: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn unit(v: [f32; 2]) -> [f32; 2] {
    let length = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-12);
    [v[0] / length, v[1] / length]
}

fn vertex(mesh: &mut Mesh, p: [f32; 2], place: f32, push: [f32; 2], plus: f32, minus: f32) -> u32 {
    mesh.positions.push([p[0], place, p[1]]);
    mesh.custom.extend([push[0], push[1], plus, minus]);
    (mesh.positions.len() - 1) as u32
}

/// A fan around `apex` (a vertex on the border at `p`) on one side (`place`), from the vertex `from` to the vertex
/// `to`, through pushes turning from angle `start` by `turn` (radians; `from` is pushed at `start`, `to` at the end).
#[allow(clippy::too_many_arguments)]
fn fan(
    mesh: &mut Mesh,
    p: [f32; 2],
    apex: u32,
    from: u32,
    to: u32,
    place: f32,
    start: f32,
    turn: f32,
    sides: [f32; 2],
) {
    let steps = (turn.abs() / ROUND_STEP).ceil().max(1.0) as usize;
    let mut last = from;
    for i in 1..=steps {
        let next = if i == steps {
            to
        } else {
            let angle = start + turn * i as f32 / steps as f32;
            vertex(mesh, p, place, [angle.cos(), angle.sin()], sides[0], sides[1])
        };
        mesh.indices.extend([apex, last, next]);
        last = next;
    }
}

/// The band along a border through `points`, with the counties on its plus and minus sides.
pub(crate) fn band(mesh: &mut Mesh, points: &[[f32; 2]], plus: f32, minus: f32) {
    let mut p: Vec<[f32; 2]> = Vec::with_capacity(points.len());
    for &q in points {
        if p.last() != Some(&q) {
            p.push(q);
        }
    }
    let n = p.len();
    if n < 2 {
        return;
    }
    let dir = |i: usize, j: usize| unit([p[j][0] - p[i][0], p[j][1] - p[i][1]]);
    let sides = [plus, minus];
    // The vertices a stretch ends on and the next starts from: on the border, pushed to the plus side, to the minus.
    let station = |mesh: &mut Mesh, k: usize, middle: Option<u32>, push: [f32; 2]| {
        let middle = middle.unwrap_or_else(|| vertex(mesh, p[k], MIDDLE, [0.0, 0.0], plus, minus));
        let right = vertex(mesh, p[k], PLUS, push, plus, minus);
        let left = vertex(mesh, p[k], MINUS, [-push[0], -push[1]], plus, minus);
        [middle, right, left]
    };
    let mut last: Option<[u32; 3]> = None;
    for (k, &at) in p.iter().enumerate() {
        // Where the stretch before ends, and where the next starts.
        let (arrive, leave) = if k == 0 || k == n - 1 {
            let u = if k == 0 { dir(0, 1) } else { dir(n - 2, n - 1) };
            let s = station(mesh, k, None, rotate(u, FRAC_PI_2));
            (s, s)
        } else {
            let (u, v) = (dir(k - 1, k), dir(k, k + 1));
            // The turn, positive toward the plus side.
            let theta = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
            if theta.abs() < GENTLE {
                let half = 0.5 * theta;
                let miter = rotate(u, FRAC_PI_2 + half);
                let s = station(mesh, k, None, [miter[0] / half.cos(), miter[1] / half.cos()]);
                (s, s)
            } else {
                let a = station(mesh, k, None, rotate(u, FRAC_PI_2));
                let b = station(mesh, k, Some(a[0]), rotate(v, FRAC_PI_2));
                // Around the outside of the corner.
                let out = u[1].atan2(u[0]);
                if theta > 0.0 {
                    fan(mesh, at, a[0], a[2], b[2], MINUS, out - FRAC_PI_2, theta, sides);
                } else {
                    fan(mesh, at, a[0], a[1], b[1], PLUS, out + FRAC_PI_2, theta, sides);
                }
                (a, b)
            }
        };
        if let Some([m0, r0, l0]) = last {
            let [m1, r1, l1] = arrive;
            mesh.indices.extend([m0, m1, r1, m0, r1, r0, m0, l1, m1, m0, l0, l1]);
        }
        last = Some(leave);
    }
}

/// A line's end at a junction: the angle it leaves at (y south: growing clockwise on the map), the county clockwise
/// of it, and whether it's a border between counties (not a coast).
type End = (f32, f32, bool);

/// The points where borders meet (each other, or a coast), to draw each county's corner there.
#[derive(Default)]
pub(crate) struct Junctions {
    at: BTreeMap<(i64, i64), ([f32; 2], Vec<End>)>,
}

impl Junctions {
    /// Adds a line's two ends, with the counties on its plus and minus sides (0 for water).
    pub(crate) fn add(&mut self, points: &[[f32; 2]], plus: f32, minus: f32) {
        let (Some(&first), Some(&last)) = (points.first(), points.last()) else { return };
        let leaving = |p: [f32; 2], mut rest: Box<dyn Iterator<Item = &[f32; 2]> + '_>| {
            rest.find(|&&q| q != p).map(|&q| (q[1] - p[1]).atan2(q[0] - p[0]))
        };
        let border = plus != 0.0 && minus != 0.0;
        let key = |p: [f32; 2]| ((p[0] * 256.0).round() as i64, (p[1] * 256.0).round() as i64);
        // Leaving from its start, a line's plus side lies clockwise of it; from its end, its minus side.
        if let Some(angle) = leaving(first, Box::new(points.iter())) {
            self.at.entry(key(first)).or_insert((first, Vec::new())).1.push((angle, plus, border));
        }
        if let Some(angle) = leaving(last, Box::new(points.iter().rev())) {
            self.at.entry(key(last)).or_insert((last, Vec::new())).1.push((angle, minus, border));
        }
    }

    /// The junctions that lie on a border between counties.
    pub(crate) fn on_borders(&self) -> impl Iterator<Item = Junction<'_>> {
        self.at.values().filter(|(_, ends)| ends.iter().any(|e| e.2)).map(|(at, ends)| Junction { at: *at, ends })
    }
}

/// A point where borders meet, and the lines' ends there.
pub(crate) struct Junction<'a> {
    pub(crate) at: [f32; 2],
    ends: &'a [End],
}

impl Junction<'_> {
    /// A fan across each county's corner here, once for every other county that meets it here (the shader bands the
    /// corner as the border with whichever of them asks for the widest).
    pub(crate) fn fans(&self, mesh: &mut Mesh) {
        let p = self.at;
        let mut ends = self.ends.to_vec();
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut counties: Vec<f32> = ends.iter().map(|e| e.1).filter(|&c| c != 0.0).collect();
        counties.sort_by(f32::total_cmp);
        counties.dedup();
        for (i, &(angle, county, _)) in ends.iter().enumerate() {
            if county == 0.0 {
                continue;
            }
            // The county's corner: clockwise from this line to the next around.
            let next = ends[(i + 1) % ends.len()].0;
            let sector = if ends.len() == 1 { TAU } else { (next - angle).rem_euclid(TAU) };
            if sector < 1e-4 {
                continue;
            }
            for &other in counties.iter().filter(|&&o| o != county) {
                let apex = vertex(mesh, p, MIDDLE, [0.0, 0.0], county, other);
                let from = vertex(mesh, p, PLUS, [angle.cos(), angle.sin()], county, other);
                let to = vertex(mesh, p, PLUS, [(angle + sector).cos(), (angle + sector).sin()], county, other);
                fan(mesh, p, apex, from, to, PLUS, angle, sector, [county, other]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a vertex stands once pushed `reach` out.
    fn pushed(mesh: &Mesh, v: usize, reach: f32) -> [f32; 2] {
        let (p, c) = (mesh.positions[v], &mesh.custom[4 * v..4 * v + 4]);
        [p[0] + reach * c[0], p[2] + reach * c[1]]
    }

    /// Whether the band's triangles, pushed `reach` out, cover a point; and on which side (a vertex's place, between
    /// vertices in proportion).
    fn covers(mesh: &Mesh, reach: f32, at: [f32; 2]) -> Vec<f32> {
        let mut places = Vec::new();
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| pushed(mesh, t[k] as usize, reach));
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if area.abs() < 1e-9 {
                continue;
            }
            let u = ((at[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (at[1] - a[1])) / area;
            let v = ((b[0] - a[0]) * (at[1] - a[1]) - (at[0] - a[0]) * (b[1] - a[1])) / area;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                let place = |k: usize| mesh.positions[t[k] as usize][1];
                places.push(place(0) * (1.0 - u - v) + place(1) * u + place(2) * v);
            }
        }
        places
    }

    #[test]
    fn a_straight_border_is_banded_on_both_sides() {
        let mut mesh = Mesh::default();
        band(&mut mesh, &[[0.0, 0.0], [10.0, 0.0]], 1.0, 2.0);
        assert_eq!((mesh.positions.len(), mesh.indices.len()), (6, 12));
        // Running east, its plus side is the south (y grows south).
        let south = pushed(&mesh, 1, 2.0);
        assert!(south[0].abs() < 1e-5 && (south[1] - 2.0).abs() < 1e-5, "{south:?}");
        let south = covers(&mesh, 2.0, [4.0, 1.0]);
        assert_eq!(south.len(), 1);
        assert!((south[0] - 0.5).abs() < 1e-5, "half way out on the plus side: {south:?}");
        let north = covers(&mesh, 2.0, [5.0, -1.5]);
        assert!((north[0] + 0.75).abs() < 1e-5, "{north:?}");
        assert!(covers(&mesh, 2.0, [5.0, 2.5]).is_empty());
        assert!(mesh.custom.chunks(4).all(|c| c[2] == 1.0 && c[3] == 2.0));
    }

    #[test]
    fn a_sharp_corner_is_round_outside_and_never_spikes() {
        // East, then back north-west: a turn of 135° to the left (the minus side is north, then east).
        let mut mesh = Mesh::default();
        band(&mut mesh, &[[0.0, 0.0], [10.0, 0.0], [0.0, -10.0]], 1.0, 2.0);
        // Outside the corner (the plus side: south and east of it), the band is round: covered at 1.9 from the
        // corner whichever way, never at 2.1.
        for angle in [-0.7f32, -0.3, 0.0, 0.5, 1.0, 1.5] {
            let at = |r: f32| [10.0 + r * angle.cos(), r * angle.sin()];
            let near = covers(&mesh, 2.0, at(1.9));
            assert!(!near.is_empty() && near.iter().all(|&s| s > 0.0), "{angle}: {near:?}");
            assert!(covers(&mesh, 2.0, at(2.1)).is_empty(), "{angle}");
        }
        // No vertex is pushed further from its point than the band is wide.
        for c in mesh.custom.chunks(4) {
            assert!((c[0] * c[0] + c[1] * c[1]).sqrt() < 1.0001);
        }
    }

    #[test]
    fn a_gentle_turn_shares_a_miter() {
        let mut mesh = Mesh::default();
        band(&mut mesh, &[[0.0, 0.0], [10.0, 0.0], [20.0, 2.0]], 1.0, 2.0);
        assert_eq!(mesh.positions.len(), 9);
        // The miter keeps both stretches' edges one unit out.
        let m = pushed(&mesh, 4, 1.0);
        assert!((m[1] - 1.0).abs() < 1e-5, "{m:?}");
    }

    #[test]
    fn each_county_at_a_junction_gets_its_corner() {
        // Three borders from (10, 10): west (county 1 north of it, 2 south), east (3 south, 1 north), south (2 west,
        // 3 east).
        let lines: [(&[[f32; 2]], f32, f32); 3] = [
            (&[[10.0, 10.0], [0.0, 10.0]], 1.0, 2.0),
            (&[[10.0, 10.0], [20.0, 10.0]], 3.0, 1.0),
            (&[[10.0, 10.0], [10.0, 20.0]], 2.0, 3.0),
        ];
        let mut junctions = Junctions::default();
        for (points, plus, minus) in lines {
            junctions.add(points, plus, minus);
        }
        let mut mesh = Mesh::default();
        for junction in junctions.on_borders() {
            junction.fans(&mut mesh);
        }
        // Only the junction itself gets fans (at a border's far end, alone, no other county is known).
        let near = |at: [f32; 2]| {
            let mut found = Vec::new();
            for t in mesh.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|k| pushed(&mesh, t[k] as usize, 2.0));
                let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                let u = ((at[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (at[1] - a[1])) / area;
                let v = ((b[0] - a[0]) * (at[1] - a[1]) - (at[0] - a[0]) * (b[1] - a[1])) / area;
                if area.abs() > 1e-9 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                    let custom = &mesh.custom[4 * t[0] as usize..];
                    found.push((custom[2], custom[3]));
                }
            }
            found.sort_by(|a, b| a.partial_cmp(b).unwrap());
            found
        };
        // North of the junction, county 1's corner (half a turn), once for each other county there.
        assert_eq!(near([10.0, 9.0]), vec![(1.0, 2.0), (1.0, 3.0)]);
        assert_eq!(near([9.0, 11.0]), vec![(2.0, 1.0), (2.0, 3.0)]);
        assert_eq!(near([11.0, 11.0]), vec![(3.0, 1.0), (3.0, 2.0)]);
    }
}
