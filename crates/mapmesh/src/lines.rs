//! Lines along borders, coasts and lake shores as strips of vertex pairs, which the line shader pushes apart to the
//! width it wants (a few screen pixels for a line, a few kilometres for the terrain's bands either side of a border).
//! Pushed that far, a strip must not spike out at a corner nor fold over itself in a bend, and the strips of the
//! lines that meet at a junction must close around it:
//! - outside a turn, a round join: a fan of pushes turning from one stretch's side to the next's;
//! - inside it, a miter, held back where pushed further it would cross its neighbours (the fold limit, per vertex);
//! - at a line's end, the side it shares with the next line around the junction is joined to that line's halfway:
//!   a miter where they close in, a round join where they open out, so both strips meet edge to edge.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::build::Mesh;

/// How far a round join's pushes turn from one to the next, at most (radians), and the least turn that gets one.
const ROUND_STEP: f32 = 0.35;
const ROUNDED: f32 = 0.25;
/// How many vertices either way a bend's radius holds a vertex in, and how much of the line either way (map pixels)
/// a bend is measured over.
const FOLD_REACH: usize = 3;
const BEND_SPAN: f32 = 0.6;
/// The fold limit that stands for none, in map pixels.
pub(crate) const UNFOLDED: f32 = 1.0e4;

fn rotate(v: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn unit(v: [f32; 2]) -> [f32; 2] {
    let length = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-12);
    [v[0] / length, v[1] / length]
}

fn length(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

fn scale(v: [f32; 2], k: f32) -> [f32; 2] {
    [v[0] * k, v[1] * k]
}

/// Pushes of unit length at angles from `from` to `to` (radians from `d`), both included, at most `ROUND_STEP` apart.
fn fan(d: [f32; 2], from: f32, to: f32) -> Vec<[f32; 2]> {
    let steps = ((to - from).abs() / ROUND_STEP).ceil().max(1.0) as usize;
    (0..=steps).map(|i| rotate(d, from + (to - from) * i as f32 / steps as f32)).collect()
}

/// The lines' ends at each junction: the angle each leaves it at (y south: growing clockwise on the map), and the
/// counties clockwise and counterclockwise of it, to find each end's neighbours around it and what lies past them.
pub(crate) struct Junctions {
    at: HashMap<(i64, i64), Vec<End>>,
}

/// A line's end at a junction: the angle it leaves at, the county clockwise of it and the one counterclockwise.
type End = (f32, f32, f32);

fn key(p: [f32; 2]) -> (i64, i64) {
    ((p[0] * 256.0).round() as i64, (p[1] * 256.0).round() as i64)
}

/// The direction a line leaves its end `p` in: toward its next point that isn't `p`.
fn leaving(points: &[[f32; 2]]) -> Option<[f32; 2]> {
    let p = points[0];
    points.iter().find(|&&q| q != p).map(|&q| unit([q[0] - p[0], q[1] - p[1]]))
}

/// The next line around a junction on one side of an end: the angle to it (in (0, 2π], a full turn if there's none)
/// and the county past it (-1 if none).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Neighbour {
    sector: f32,
    past: f32,
}

impl Junctions {
    /// From the open lines that will be drawn, each with the counties on its plus and minus sides.
    pub(crate) fn new<'a>(lines: impl Iterator<Item = (&'a [[f32; 2]], f32, f32)>) -> Self {
        let mut at: HashMap<_, Vec<End>> = HashMap::new();
        for (points, plus, minus) in lines {
            let reversed: Vec<[f32; 2]> = points.iter().rev().copied().collect();
            // Leaving from its start, its plus side lies clockwise of it; from its end, counterclockwise.
            for (end, clockwise, counter) in [(points, plus, minus), (reversed.as_slice(), minus, plus)] {
                if let Some(d) = leaving(end) {
                    at.entry(key(end[0])).or_default().push((d[1].atan2(d[0]), clockwise, counter));
                }
            }
        }
        Self { at }
    }

    /// The next lines around from a line leaving `p` along `d`: clockwise on the map, then counterclockwise.
    fn neighbours(&self, p: [f32; 2], d: [f32; 2]) -> (Neighbour, Neighbour) {
        let own = d[1].atan2(d[0]);
        let none = Neighbour { sector: TAU, past: -1.0 };
        let (mut clockwise, mut counter) = (none, none);
        let Some(ends) = self.at.get(&key(p)) else { return (clockwise, counter) };
        // Its own end once (another line may leave the same way).
        let mut skipped = false;
        for &(a, cw, ccw) in ends {
            if !skipped && (a - own).abs() < 1e-6 {
                skipped = true;
                continue;
            }
            let (up, down) = ((a - own).rem_euclid(TAU), (own - a).rem_euclid(TAU));
            // Past the next line clockwise lies its clockwise county; past the next counterclockwise, its other.
            if up > 1e-6 && up < clockwise.sector {
                clockwise = Neighbour { sector: up, past: cw };
            }
            if down > 1e-6 && down < counter.sector {
                counter = Neighbour { sector: down, past: ccw };
            }
        }
        (clockwise, counter)
    }
}

/// A vertex's push, and the one it takes instead (`alt`, at an end only) if the line around the junction on its side
/// carries no band there: straight out from its end, as if no line went on.
#[derive(Clone, Copy)]
struct Push {
    push: [f32; 2],
    alt: [f32; 2],
}

/// One point's pushes on each side (a fan on the outside of a turn), how far each side may be pushed (for the push
/// and for its `alt`), and the county past the next line around the junction on each side (-1 if none, or not an end).
struct Station {
    plus: Vec<Push>,
    minus: Vec<Push>,
    limits: [[f32; 2]; 2],
    past: [f32; 2],
}

fn plain(pushes: Vec<[f32; 2]>) -> Vec<Push> {
    pushes.into_iter().map(|push| Push { push, alt: push }).collect()
}

/// An end's pushes on one side: `side` +1 for the side clockwise of `d` (the way the line leaves the junction), -1 for
/// the other; `sector` the angle to the next line on that side; `first` the length of the line's first stretch; at the
/// line's start, the pushes turn from the junction toward the line, at its end the other way. With the fold limit.
fn end_side(d: [f32; 2], side: f32, sector: f32, first: f32, start: bool) -> (Vec<Push>, f32) {
    let half = 0.5 * sector;
    let straight = rotate(d, side * FRAC_PI_2);
    let pushes = if sector <= PI {
        // Closing in: where both lines' edges cross.
        vec![scale(rotate(d, side * half), 1.0 / half.sin().max(1e-3))]
    } else if start {
        fan(d, side * half, side * FRAC_PI_2)
    } else {
        fan(d, side * FRAC_PI_2, side * half)
    };
    // A miter goes as far along the line as tan(half) allows.
    let limit = if sector <= PI { (first * half.tan()).min(UNFOLDED) } else { UNFOLDED };
    (pushes.into_iter().map(|push| Push { push, alt: straight }).collect(), limit)
}

/// A line along `points` as a strip of vertex pairs, the even vertex of each pushed to the plus side (the right, y
/// south, as it runs), the odd to the minus: `custom` gets per vertex its push (unit length along a straight stretch;
/// at a miter, as long as keeps both stretches' edges that far) and the counties `plus` and `minus`; `custom1` its fold
/// limit in map pixels, the fold limit of its `alt` push, the angle of that push, and the county past the next line
/// around the junction on its side (-1 if none, or not at an end). An open line's ends are joined to the lines around
/// their junctions (`junctions`).
pub(crate) fn line_strip(
    mesh: &mut Mesh,
    points: &[[f32; 2]],
    closed: bool,
    plus: f32,
    minus: f32,
    junctions: &Junctions,
) {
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
    let dir = |i: usize, j: usize| unit([p[j][0] - p[i][0], p[j][1] - p[i][1]]);
    let seg = |i: usize, j: usize| length([p[j][0] - p[i][0], p[j][1] - p[i][1]]);
    // Each point's turn (radians, positive toward the plus side), and the radius of its bend as a band sees it: over
    // `BEND_SPAN` of the line either way, not between its next points (a wiggle much smaller than a band folds only a
    // sliver of it, out of sight; a band held back at every wiggle would be ragged).
    let at = |i: isize| if closed { i.rem_euclid(n as isize) as usize } else { i.clamp(0, n as isize - 1) as usize };
    let reach = |k: usize, step: isize| {
        let (mut i, mut walked) = (k as isize, 0.0);
        while walked < BEND_SPAN
            && (closed || (0..n as isize).contains(&(i + step)))
            && (i + step - k as isize).unsigned_abs() < n
        {
            walked += seg(at(i), at(i + step));
            i += step;
        }
        at(i)
    };
    let mut turns = vec![(0.0f32, f32::INFINITY); n];
    for (k, turn) in turns.iter_mut().enumerate() {
        if !closed && (k == 0 || k == n - 1) {
            continue;
        }
        let (a, b) = ((k + n - 1) % n, (k + 1) % n);
        let (u, v) = (dir(a, k), dir(k, b));
        let theta = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
        let (a, b) = (reach(k, -1), reach(k, 1));
        let (u, v) = (dir(a, k), dir(k, b));
        let wide = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
        let radius = if a == k || b == k {
            f32::INFINITY
        } else {
            seg(a, k).min(seg(k, b)) / (2.0 * (0.5 * wide.abs()).tan()).max(1e-6)
        };
        *turn = (theta, if wide * theta > 0.0 { radius } else { f32::INFINITY });
    }
    // How far each side of each point may be pushed: the tightest bend toward that side near it.
    let limit = |k: usize, side: f32| {
        let mut most = UNFOLDED;
        for j in 0..=2 * FOLD_REACH {
            let i = k as isize + j as isize - FOLD_REACH as isize;
            let i = if closed {
                i.rem_euclid(n as isize) as usize
            } else if (0..n as isize).contains(&i) {
                i as usize
            } else {
                continue;
            };
            let (theta, radius) = turns[i];
            if theta * side > 1e-3 {
                most = most.min(radius);
            }
        }
        most
    };

    let mut stations: Vec<(usize, Station)> = Vec::with_capacity(n + 1);
    for k in 0..n {
        let bends = [limit(k, 1.0), limit(k, -1.0)];
        let station = if !closed && (k == 0 || k == n - 1) {
            let start = k == 0;
            // The way the line leaves the junction here.
            let d = if start { dir(0, 1) } else { dir(n - 1, n - 2) };
            let first = if start { seg(0, 1) } else { seg(n - 2, n - 1) };
            let (clockwise, counter) = junctions.neighbours(p[k], d);
            // At its start, its plus side lies clockwise of the way it leaves; at its end, counterclockwise.
            let (plus_side, on_plus, on_minus) =
                if start { (1.0, clockwise, counter) } else { (-1.0, counter, clockwise) };
            let (pushes_plus, limit_plus) = end_side(d, plus_side, on_plus.sector, first, start);
            let (pushes_minus, limit_minus) = end_side(d, -plus_side, on_minus.sector, first, start);
            Station {
                plus: pushes_plus,
                minus: pushes_minus,
                limits: [[bends[0].min(limit_plus), bends[0]], [bends[1].min(limit_minus), bends[1]]],
                past: [on_plus.past, on_minus.past],
            }
        } else {
            let (a, b) = ((k + n - 1) % n, (k + 1) % n);
            let (u, v) = (dir(a, k), dir(k, b));
            let theta = turns[k].0;
            let half = 0.5 * theta;
            // The miter: halfway between both stretches' sides, long enough to keep them their width.
            let miter = scale(rotate(u, FRAC_PI_2 + half), 1.0 / half.cos().max(0.05));
            let back = scale(miter, -1.0);
            let (plus_pushes, minus_pushes) = if theta.abs() < ROUNDED {
                (vec![miter], vec![back])
            } else if theta > 0.0 {
                (vec![miter], fan(u, -FRAC_PI_2, -FRAC_PI_2 + theta))
            } else {
                (fan(u, FRAC_PI_2, FRAC_PI_2 + theta), vec![back])
            };
            debug_assert!(
                plus_pushes.len() == 1 || {
                    let (last, side) = (plus_pushes[plus_pushes.len() - 1], rotate(v, FRAC_PI_2));
                    (last[0] - side[0]).abs() < 1e-3 && (last[1] - side[1]).abs() < 1e-3
                }
            );
            Station {
                plus: plain(plus_pushes),
                minus: plain(minus_pushes),
                limits: [[bends[0]; 2], [bends[1]; 2]],
                past: [-1.0, -1.0],
            }
        };
        stations.push((k, station));
    }
    if closed {
        let (k, ref s) = stations[0];
        let again = Station { plus: s.plus.clone(), minus: s.minus.clone(), limits: s.limits, past: s.past };
        stations.push((k, again));
    }

    let base = mesh.positions.len() as u32;
    let mut pairs = 0u32;
    for (k, station) in &stations {
        let count = station.plus.len().max(station.minus.len());
        for i in 0..count {
            let pushes = [station.plus[i.min(station.plus.len() - 1)], station.minus[i.min(station.minus.len() - 1)]];
            for ((Push { push, alt }, [most, most_alt]), past) in
                pushes.into_iter().zip(station.limits).zip(station.past)
            {
                mesh.positions.push([p[*k][0], 0.0, p[*k][1]]);
                mesh.custom.extend([push[0], push[1], plus, minus]);
                mesh.custom1.extend([most, most_alt, alt[1].atan2(alt[0]), past]);
            }
            pairs += 1;
        }
    }
    for k in 0..pairs - 1 {
        let v = base + 2 * k;
        mesh.indices.extend([v, v + 1, v + 2, v + 1, v + 3, v + 2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pushes(mesh: &Mesh) -> Vec<[f32; 2]> {
        mesh.custom.chunks(4).map(|c| [c[0], c[1]]).collect()
    }

    #[test]
    fn a_straight_line_alone_is_pushed_out_one_unit_and_capped_round() {
        let line = [[0.0, 0.0], [10.0, 0.0]];
        let junctions = Junctions::new([(&line[..], 1.0, 2.0)].into_iter());
        let mut mesh = Mesh::default();
        line_strip(&mut mesh, &line, false, 1.0, 2.0, &junctions);
        let pushes = pushes(&mesh);
        // Round caps: the first pair starts pointing back along the line, then turns to its sides.
        assert!((pushes[0][0] + 1.0).abs() < 1e-5 && pushes[0][1].abs() < 1e-5);
        let sides = pushes.iter().filter(|p| p[0].abs() < 1e-5 && (p[1].abs() - 1.0).abs() < 1e-5).count();
        assert!(sides >= 4, "{pushes:?}");
        assert_eq!(mesh.custom1.len(), 4 * mesh.positions.len());
        assert_eq!(mesh.indices.len(), 3 * (mesh.positions.len() - 2));
    }

    #[test]
    fn a_corner_is_mitered_inside_and_round_outside() {
        // East then south: a turn to the right (clockwise on the map), toward the plus side.
        let line = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        let mut mesh = Mesh::default();
        line_strip(&mut mesh, &line, false, 1.0, 2.0, &Junctions::new([(&line[..], 1.0, 2.0)].into_iter()));
        let pushes = pushes(&mesh);
        let at_corner: Vec<usize> =
            (0..mesh.positions.len()).filter(|&v| mesh.positions[v] == [10.0, 0.0, 0.0]).collect();
        // The plus side's miter, the same at each pair of the corner, √2 long toward the inside.
        let inside = pushes[at_corner[0]];
        assert!((length(inside) - 2f32.sqrt()).abs() < 1e-4 && inside[0] < 0.0 && inside[1] > 0.0);
        // The minus side fans from north to east at unit length.
        let outside: Vec<[f32; 2]> = at_corner.iter().filter(|&&v| v % 2 == 1).map(|&v| pushes[v]).collect();
        assert!(outside.len() >= 3);
        assert!(outside.iter().all(|q| (length(*q) - 1.0).abs() < 1e-4));
        assert!((outside[0][1] + 1.0).abs() < 1e-4 && (outside.last().unwrap()[0] - 1.0).abs() < 1e-4);
        // Inside, no further than the bend allows: a 10-pixel stretch each way turning 90° folds past 5 pixels.
        let limit = mesh.custom1[4 * at_corner[0]];
        assert!((limit - 5.0).abs() < 1e-3, "{limit}");
    }

    #[test]
    fn lines_meeting_at_a_junction_share_their_edges() {
        // Three lines from the origin: east, south and west. The east and south lines close in on their shared side
        // (a quarter turn apart): both put that side's vertex on the diagonal, √2 out.
        let east = [[0.0, 0.0], [10.0, 0.0]];
        let south = [[0.0, 0.0], [0.0, 10.0]];
        let west = [[0.0, 0.0], [-10.0, 0.0]];
        // Counties: 1 north of east and west, 2 between east and south, 3 between south and west.
        let junctions =
            Junctions::new([(&east[..], 2.0, 1.0), (&south[..], 3.0, 2.0), (&west[..], 1.0, 3.0)].into_iter());
        let mut a = Mesh::default();
        line_strip(&mut a, &east, false, 2.0, 1.0, &junctions);
        let mut b = Mesh::default();
        line_strip(&mut b, &south, false, 3.0, 2.0, &junctions);
        // East's plus side (south of it) and south's minus side (east of it).
        let (pa, pb) = (pushes(&a)[0], pushes(&b)[1]);
        assert!((pa[0] - 1.0).abs() < 1e-4 && (pa[1] - 1.0).abs() < 1e-4, "{pa:?}");
        assert!((pa[0] - pb[0]).abs() < 1e-5 && (pa[1] - pb[1]).abs() < 1e-5, "{pb:?}");
        // Past the south line from east's plus side lies county 3; its straight push instead points south.
        assert_eq!(a.custom1[3], 3.0);
        assert!((a.custom1[2] - FRAC_PI_2).abs() < 1e-5);
        // Across from the west line, a straight join: east's minus side at its normal; past the west line, county 3.
        let pm = pushes(&a)[1];
        assert!(pm[0].abs() < 1e-4 && (pm[1] + 1.0).abs() < 1e-4, "{pm:?}");
        assert_eq!(a.custom1[7], 3.0);
    }
}
