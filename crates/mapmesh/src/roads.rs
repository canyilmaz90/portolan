//! The roads between the towns, as roads were made, for a whole region at once (the rules the user approved at Genoa,
//! 15 November). The great roads join the great cities, each to those no other great city stands between (Gabriel's
//! rule: none inside the circle on the two), and pass through every town on their way; a lesser town on none hangs on
//! the nearest road by one of its own. Each finds its way over the land as a road does (`city::going`: along the
//! coast, up a valley and over its lowest pass, slanting up the slopes, round rough ground), all on one lattice, the
//! later taking to the earlier where they go the same way, so they share their way and part at forks.
//!
//! A road runs from one town's middle to the next's. Within a town's circle (`reach`), a town that is built draws its
//! own streets from its gates out to where the road leaves the circle; the network draws the rest (`lay`).

use std::collections::HashSet;

use crate::city::{
    Geometry, Ground, P2, ROAD, ROAD_COLOR, add, dot, going, length, mul, rounded, route, sub, town_half, turn, unit,
};

/// The people of a great city, which the great roads join.
pub const GREAT: f32 = 50_000.0;
/// How much longer than straight a great road may go to pass through a town on its way.
const DETOUR: f32 = 1.12;
/// The longest great road, and the longest road a lesser town takes to the nearest (map pixels).
const LONGEST: f32 = 50.0;
/// The lattice the roads are found on, in the layout's units (a town's: the map at its drawn size).
const STEP: f32 = 0.2;
/// How wide a road is each side of its middle, in the layout's units: a great road, and a lesser town's.
const GREAT_WIDE: f32 = 0.034;
const LESSER_WIDE: f32 = 0.026;

/// A county's seat: where it is (map pixels), its people and its county's number.
#[derive(Clone, Debug)]
pub struct Seat {
    pub at: [f32; 2],
    pub pop: f32,
    pub county: u16,
}

/// A road: its points (map pixels) from the middle of one town to the middle of the next (or, for a lesser town's,
/// to where it meets another road), the seats at its ends, and whether it is a great road.
#[derive(Clone, Debug)]
pub struct Road {
    pub points: Vec<[f32; 2]>,
    pub ends: [Option<usize>; 2],
    pub great: bool,
}

/// How far around its seat a town of `pop` keeps its own streets, in the layout's units: past its walls and the road
/// around them, with room for its streets to reach the roads.
pub fn reach(pop: f32) -> f32 {
    town_half(pop) + 0.9
}

/// The roads between `seats` (on `ground`, laid out at the size towns are drawn, about the map's corner), each with at
/// least one end at a seat `wanted`.
pub fn network(ground: &Ground, seats: &[Seat], wanted: &[bool]) -> Vec<Road> {
    let at: Vec<P2> = seats.iter().map(|s| ground.local(s.at)).collect();
    let circle: Vec<f32> = seats.iter().map(|s| reach(s.pop)).collect();
    let gap = |a: P2, b: P2| dot(sub(a, b), sub(a, b));
    let longest = LONGEST / ground.scale;
    let great: Vec<usize> = (0..seats.len()).filter(|k| seats[*k].pop >= GREAT).collect();
    // Each great road's legs, from town to town along it; a leg two great roads share is found once.
    let mut legs: Vec<(usize, usize)> = Vec::new();
    for (i, &a) in great.iter().enumerate() {
        for &b in &great[i + 1..] {
            let span = length(sub(at[b], at[a]));
            if !(wanted[a] || wanted[b]) || span > longest {
                continue;
            }
            if great.iter().any(|&x| x != a && x != b && gap(at[a], at[x]) + gap(at[x], at[b]) < gap(at[a], at[b])) {
                continue;
            }
            let mut stops: Vec<usize> = (0..seats.len())
                .filter(|&k| k != a && k != b && length(sub(at[k], at[a])) + length(sub(at[b], at[k])) < DETOUR * span)
                .collect();
            stops.sort_by(|x, y| gap(at[*x], at[a]).total_cmp(&gap(at[*y], at[a])));
            stops.insert(0, a);
            stops.push(b);
            for pair in stops.windows(2) {
                let key = (pair[0].min(pair[1]), pair[0].max(pair[1]));
                if !legs.contains(&key) {
                    legs.push(key);
                }
            }
        }
    }
    // The shortest first, so the longer take to them where they go the same way.
    legs.sort_by(|x, y| gap(at[x.0], at[x.1]).total_cmp(&gap(at[y.0], at[y.1])));
    let tread = |p: P2| ((p[0] / STEP).round() as i32, (p[1] / STEP).round() as i32);
    let mut trodden: HashSet<(i32, i32)> = HashSet::new();
    // The towns near a way from `a` to `b`, which it keeps out of (all but those at its ends).
    let near = |a: P2, b: P2, ends: &[usize]| -> Vec<usize> {
        let (low, high) = ([a[0].min(b[0]) - 4.0, a[1].min(b[1]) - 4.0], [a[0].max(b[0]) + 4.0, a[1].max(b[1]) + 4.0]);
        (0..seats.len())
            .filter(|k| {
                !ends.contains(k) && (low[0]..high[0]).contains(&at[*k][0]) && (low[1]..high[1]).contains(&at[*k][1])
            })
            .collect()
    };
    let mut roads: Vec<Road> = Vec::new();
    for (a, b) in legs {
        let others = near(at[a], at[b], &[a, b]);
        let path = route(at[a], at[b], STEP, |p, q| {
            if others.iter().any(|&k| length(sub(q, at[k])) < circle[k]) {
                return None;
            }
            going(ground, p, q, trodden.contains(&tread(p)) && trodden.contains(&tread(q)), 0)
        });
        // Towns no road joins over the land (across the sea, say) get none.
        if path.len() < 3 || length(sub(path[path.len() - 1], at[b])) > 1.0 {
            continue;
        }
        for p in &path[1..path.len() - 1] {
            trodden.insert(tread(*p));
        }
        let points = rounded(&path).iter().map(|p| ground.real(*p)).collect();
        roads.push(Road { points, ends: [Some(a), Some(b)], great: true });
    }
    // A lesser town no great road passes through: its own road to the nearest, met outside any town.
    for k in 0..seats.len() {
        if !wanted[k] || roads.iter().any(|r| r.ends.contains(&Some(k))) {
            continue;
        }
        let meets = roads
            .iter()
            .flat_map(|r| r.points.iter().map(|p| ground.local(*p)))
            .filter(|p| (0..seats.len()).all(|j| length(sub(*p, at[j])) > circle[j]))
            .min_by(|x, y| gap(*x, at[k]).total_cmp(&gap(*y, at[k])));
        let Some(meets) = meets.filter(|m| length(sub(*m, at[k])) < longest) else { continue };
        let others = near(at[k], meets, &[k]);
        let path = route(at[k], meets, STEP, |p, q| {
            if others.iter().any(|&j| length(sub(q, at[j])) < circle[j]) {
                return None;
            }
            going(ground, p, q, trodden.contains(&tread(p)) && trodden.contains(&tread(q)), 0)
        });
        if path.len() < 3 || length(sub(path[path.len() - 1], meets)) > 1.0 {
            continue;
        }
        for p in &path[1..path.len() - 1] {
            trodden.insert(tread(*p));
        }
        let points = rounded(&path).iter().map(|p| ground.real(*p)).collect();
        roads.push(Road { points, ends: [Some(k), None], great: false });
    }
    roads
}

/// The roads as the network draws them on the ground (map pixels): all but what lies within the circle of a seat
/// that is `built` (its own streets are drawn there).
pub fn lay(ground: &Ground, roads: &[Road], seats: &[Seat], built: &[bool]) -> Geometry {
    let mut out = Geometry::default();
    let circles: Vec<(P2, f32)> =
        (0..seats.len()).filter(|k| built[*k]).map(|k| (ground.local(seats[k].at), reach(seats[k].pop))).collect();
    for road in roads {
        let wide = if road.great { GREAT_WIDE } else { LESSER_WIDE };
        let mut piece: Vec<P2> = Vec::new();
        for p in road.points.iter().map(|p| ground.local(*p)) {
            if circles.iter().any(|(c, r)| length(sub(p, *c)) < *r) {
                ribbon(&mut out, &piece, wide);
                piece.clear();
            } else {
                piece.push(p);
            }
        }
        ribbon(&mut out, &piece, wide);
    }
    for p in &mut out.positions {
        let at = ground.real([p[0], p[2]]);
        (p[0], p[2]) = (at[0], at[1]);
    }
    out
}

/// A road laid as one strip, `wide` each side of `line`: only the points where it turns or that are a way on kept,
/// each side joined to the next at the bend (the strip never overlaps itself, so the ground is drawn once under it).
fn ribbon(out: &mut Geometry, line: &[P2], wide: f32) {
    if line.len() < 2 {
        return;
    }
    let mut kept = vec![line[0]];
    for k in 1..line.len() - 1 {
        let last = kept[kept.len() - 1];
        let (from, to) = (unit(sub(line[k], last)), unit(sub(line[k + 1], line[k])));
        if dot(from, to) < 0.9995 || length(sub(line[k], last)) > 0.6 {
            kept.push(line[k]);
        }
    }
    kept.push(line[line.len() - 1]);
    let side = |k: usize| -> P2 {
        let before = if k > 0 { unit(sub(kept[k], kept[k - 1])) } else { unit(sub(kept[1], kept[0])) };
        let after = if k + 1 < kept.len() { unit(sub(kept[k + 1], kept[k])) } else { before };
        let bisector = unit(add(turn(before), turn(after)));
        mul(bisector, wide / dot(bisector, turn(before)).max(0.5))
    };
    let sides: Vec<P2> = (0..kept.len()).map(side).collect();
    for k in 0..kept.len() - 1 {
        let corners = [
            sub(kept[k], sides[k]),
            sub(kept[k + 1], sides[k + 1]),
            add(kept[k + 1], sides[k + 1]),
            add(kept[k], sides[k]),
        ];
        out.lay(&corners, &[[1.0, 0.0]], ROAD_COLOR, ROAD);
    }
}
