//! Rivers: reading the rivers file (its format is described in scripts/map/export.ts) and building each river into a
//! strip two vertices wide, as the borders are, whose width the river shader sets from its stroke weight. Each river
//! is first smoothed into a curve through its points, so it turns as water does, not at corners. Where rivers meet
//! is found from the points they share: an end no other river passes through is a spring or a mouth.

use std::collections::{BTreeMap, HashMap};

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

/// Each tile's rivers as strips, keyed by the tile of each river's first point, as `build` keys lines. Rivers that run
/// on one into the next (Natural Earth cuts a river where its weight changes) are drawn as one, so its course has no
/// seams. Per vertex, `custom`: the push direction, the stroke weight (eased from one stretch's to the next, and
/// toward a river it joins or that joins it), 0; `custom1`: how far along it is from the river's first point and from
/// its last, in map pixels, with `JOINED` added at an end that joins another river. A free end (a spring, or a mouth
/// on the sea or a lake: the shader tells them apart by the coast) runs on `RUN_ON` past its point, where the
/// distance is negative.
pub fn build_rivers(rivers: &[River], map_width: f32, tile_size: f32) -> Vec<(usize, Mesh)> {
    let columns = (map_width / tile_size).ceil() as usize;
    let key = |p: [f32; 2]| ((p[0] * 64.0).round() as i64, (p[1] * 64.0).round() as i64);
    // How many rivers pass through each point, and which start and end at each.
    let mut through: HashMap<(i64, i64), u32> = HashMap::new();
    let mut starting: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut ending: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, river) in rivers.iter().enumerate() {
        let (Some(&first), Some(&last)) = (river.points.first(), river.points.last()) else { continue };
        let mut own: Vec<_> = river.points.iter().map(|&p| key(p)).collect();
        own.sort_unstable();
        own.dedup();
        for k in own {
            *through.entry(k).or_default() += 1;
        }
        starting.entry(key(first)).or_default().push(index);
        ending.entry(key(last)).or_default().push(index);
    }
    // The river that runs on from this one alone: it starts where this ends, and nothing else meets there.
    let next = |index: usize| {
        let k = key(*rivers[index].points.last()?);
        let (from, into) = (starting.get(&k)?, ending.get(&k)?);
        (from.len() == 1 && into.len() == 1 && through.get(&k) == Some(&2) && from[0] != index).then(|| from[0])
    };
    let has_previous: Vec<bool> = {
        let mut has = vec![false; rivers.len()];
        for index in 0..rivers.len() {
            if let Some(n) = next(index) {
                has[n] = true;
            }
        }
        has
    };
    let mut chains: Vec<Vec<usize>> = Vec::new();
    let mut taken = vec![false; rivers.len()];
    // Chains from their heads first, then any loops left.
    for head in (0..rivers.len()).filter(|&i| !has_previous[i]).chain(0..rivers.len()) {
        if taken[head] || rivers[head].points.len() < 2 {
            continue;
        }
        let mut chain = vec![head];
        taken[head] = true;
        while let Some(n) = next(*chain.last().unwrap()).filter(|&n| !taken[n]) {
            taken[n] = true;
            chain.push(n);
        }
        chains.push(chain);
    }

    let gap = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    // Each chain's points, relaxed (its ends kept), and where along it one river runs into the next: as a share of its
    // length, with the weights before and after.
    struct Course {
        chain: Vec<usize>,
        points: Vec<[f32; 2]>,
        joins: Vec<(f32, f32, f32)>,
    }
    let mut courses: Vec<Course> = Vec::new();
    // Where the relaxing moved the points other rivers meet, so they meet it there still.
    let mut moved: HashMap<(i64, i64), [f32; 2]> = HashMap::new();
    for chain in chains {
        let mut points: Vec<[f32; 2]> = Vec::new();
        let mut joins: Vec<(f32, f32, f32)> = Vec::new();
        for (k, &index) in chain.iter().enumerate() {
            let river = &rivers[index];
            if k > 0 {
                let walked: f32 = points.windows(2).map(|w| gap(w[0], w[1])).sum();
                joins.push((walked, rivers[chain[k - 1]].weight, river.weight));
                points.extend_from_slice(&river.points[1..]);
            } else {
                points.extend_from_slice(&river.points);
            }
        }
        let length: f32 = points.windows(2).map(|w| gap(w[0], w[1])).sum();
        for join in &mut joins {
            join.0 /= length.max(1e-6);
        }
        let relaxed = relax(&points);
        for i in 1..points.len().saturating_sub(1) {
            if through.get(&key(points[i])).is_some_and(|&n| n > 1) {
                moved.insert(key(points[i]), relaxed[i]);
            }
        }
        courses.push(Course { chain, points: relaxed, joins });
    }
    let segments = Segments::new(courses.iter().map(|c| c.points.as_slice()));

    let heaviest = |at: Option<&Vec<usize>>| at.and_then(|v| v.iter().map(|&i| rivers[i].weight).reduce(f32::max));
    let mut tiles: BTreeMap<usize, Mesh> = BTreeMap::new();
    for (index, course) in courses.iter().enumerate() {
        let chain = &course.chain;
        let (head, tail) = (chain[0], *chain.last().unwrap());
        let (first, last) = (rivers[head].points[0], *rivers[tail].points.last().unwrap());
        if first == last {
            continue;
        }
        let mut points = course.points.clone();
        // An end at another river's point stays on it where the relaxing moved it; an end shared with no other river's
        // point may still lie on another river between its points: there it joins, drawn on to the river it meets.
        if let Some(&p) = moved.get(&key(first)) {
            points[0] = p;
        }
        if let Some(&p) = moved.get(&key(last)) {
            *points.last_mut().unwrap() = p;
        }
        let meets =
            |end: [f32; 2]| (through.get(&key(end)) == Some(&1)).then(|| segments.nearest(end, index)).flatten();
        let (start_meets, end_meets) = (meets(first), meets(last));
        let free_start = through.get(&key(first)) == Some(&1) && start_meets.is_none();
        let free_end = through.get(&key(last)) == Some(&1) && end_meets.is_none();
        if let Some(q) = start_meets {
            points.insert(0, q);
        }
        if let Some(q) = end_meets {
            points.push(q);
        }
        // The weight eases toward a river this one joins or that joins it.
        let (weight_in, weight_out) = (rivers[head].weight, rivers[tail].weight);
        let upstream = if free_start { None } else { heaviest(ending.get(&key(first))).map(|w| 0.5 * (w + weight_in)) };
        let downstream =
            if free_end { None } else { heaviest(starting.get(&key(last))).map(|w| 0.5 * (w + weight_out)) };

        let mut path = smooth(&points, STEP);
        path.dedup();
        if path.len() < 2 {
            continue;
        }
        let mut along = Vec::with_capacity(path.len() + 2);
        let mut s = 0.0;
        along.push(0.0);
        for w in path.windows(2) {
            s += gap(w[0], w[1]);
            along.push(s);
        }
        let length = s;
        let join_at: Vec<(f32, f32, f32)> =
            course.joins.iter().map(|&(share, before, after)| (share * length, before, after)).collect();
        let run_on = |from: [f32; 2], toward: [f32; 2]| {
            let d = gap(from, toward).max(1e-6);
            [from[0] + (from[0] - toward[0]) / d * RUN_ON, from[1] + (from[1] - toward[1]) / d * RUN_ON]
        };
        if free_start {
            path.insert(0, run_on(path[0], path[1]));
            along.insert(0, -RUN_ON);
        }
        if free_end {
            let n = path.len();
            path.push(run_on(path[n - 1], path[n - 2]));
            along.push(length + RUN_ON);
        }

        let mesh = tiles.entry(tile_of(first, tile_size, columns)).or_default();
        let base = mesh.positions.len();
        strip(mesh, &path, false, weight_in, 0.0);
        debug_assert_eq!(mesh.positions.len() - base, 2 * path.len());
        // A wide river at a sharp turn would spike out past its corner: its outside is pulled in instead.
        for push in mesh.custom[base * 4..].chunks_mut(4) {
            let stretch = (push[0] * push[0] + push[1] * push[1]).sqrt();
            if stretch > MOST_STRETCH {
                push[0] *= MOST_STRETCH / stretch;
                push[1] *= MOST_STRETCH / stretch;
            }
        }
        let ease = EASE.min(0.5 * length);
        for (k, &s) in along.iter().enumerate() {
            let e = length - s;
            let mut weight = weight_in;
            for &(at, before, after) in &join_at {
                weight += (after - before) * ((s - at + EASE) / (2.0 * EASE)).clamp(0.0, 1.0);
            }
            let toward = |near: f32, to: Option<f32>, own: f32| {
                to.map_or(0.0, |w| (w - own) * (1.0 - near / ease).clamp(0.0, 1.0))
            };
            weight += toward(s, upstream, weight_in) + toward(e, downstream, weight_out);
            let from_start = if free_start { s } else { s + JOINED };
            let from_end = if free_end { e } else { e + JOINED };
            for side in 0..2 {
                mesh.custom[(base + 2 * k + side) * 4 + 2] = weight;
                mesh.custom1.extend([from_start, from_end]);
            }
        }
    }
    tiles.into_iter().collect()
}

/// How far a vertex of a river may be pushed out at a turn, in half widths.
const MOST_STRETCH: f32 = 1.25;
/// How many times a river's points are relaxed toward their neighbours before it's smoothed.
const RELAXING: usize = 4;

/// `points` with each but its ends relaxed toward its neighbours, `RELAXING` times: the zigzags of a line drawn for a
/// smaller scale smoothed out, its bends kept.
fn relax(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = points.to_vec();
    for _ in 0..RELAXING {
        let last = out.clone();
        for i in 1..out.len().saturating_sub(1) {
            out[i] = [
                0.25 * last[i - 1][0] + 0.5 * last[i][0] + 0.25 * last[i + 1][0],
                0.25 * last[i - 1][1] + 0.5 * last[i][1] + 0.25 * last[i + 1][1],
            ];
        }
    }
    out
}

/// How near another river an end must lie to join it, in map pixels.
const JOIN_GAP: f32 = 0.5;

/// Every course's stretches between points, in cells `JOIN_GAP` wide or more, to find where an end meets one.
struct Segments {
    cells: HashMap<(i64, i64), Vec<Stretch>>,
}

/// A course's number and a stretch of it, from point to point.
type Stretch = (usize, [f32; 2], [f32; 2]);

impl Segments {
    const CELL: f32 = 2.0;

    fn new<'a>(courses: impl Iterator<Item = &'a [[f32; 2]]>) -> Self {
        let mut cells: HashMap<_, Vec<_>> = HashMap::new();
        for (index, points) in courses.enumerate() {
            for w in points.windows(2) {
                let cell = |v: f32| (v / Self::CELL).floor() as i64;
                let (x0, x1) = (cell(w[0][0].min(w[1][0])), cell(w[0][0].max(w[1][0])));
                let (y0, y1) = (cell(w[0][1].min(w[1][1])), cell(w[0][1].max(w[1][1])));
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        cells.entry((x, y)).or_default().push((index, w[0], w[1]));
                    }
                }
            }
        }
        Self { cells }
    }

    /// The nearest point of another course than `own` within `JOIN_GAP` of `p`.
    fn nearest(&self, p: [f32; 2], own: usize) -> Option<[f32; 2]> {
        let (cx, cy) = ((p[0] / Self::CELL).floor() as i64, (p[1] / Self::CELL).floor() as i64);
        let mut best: Option<(f32, [f32; 2])> = None;
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for &(index, a, b) in self.cells.get(&(x, y)).into_iter().flatten() {
                    if index == own {
                        continue;
                    }
                    let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
                    let t =
                        (((p[0] - a[0]) * vx + (p[1] - a[1]) * vy) / (vx * vx + vy * vy).max(1e-12)).clamp(0.0, 1.0);
                    let q = [a[0] + t * vx, a[1] + t * vy];
                    let d = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
                    if d < JOIN_GAP && best.is_none_or(|(e, _)| d < e) {
                        best = Some((d, q));
                    }
                }
            }
        }
        best.map(|(_, q)| q)
    }
}

fn tile_of(p: [f32; 2], tile_size: f32, columns: usize) -> usize {
    let column = ((p[0] / tile_size).floor().max(0.0) as usize).min(columns - 1);
    let row = (p[1] / tile_size).floor().max(0.0) as usize;
    row * columns + column
}

/// How far a free end runs on past its point, in map pixels: a mouth then reaches the shore, where the shader cuts it.
const RUN_ON: f32 = 1.0;
/// Added to the distance from an end that joins another river: never near enough to taper or widen.
const JOINED: f32 = 1.0e4;
/// The stretch, in map pixels, over which a river's width eases toward the river it continues or that continues it.
const EASE: f32 = 4.0;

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
        // A pair of vertices per point of the smoothed river and its two run-on ends (both are free), two triangles
        // per stretch between points.
        let points = smooth(&relax(&rivers[0].points), STEP).len() + 2;
        assert_eq!(mesh.positions.len(), 2 * points);
        assert_eq!(mesh.indices.len(), 6 * (points - 1));
        assert_eq!(mesh.custom1.len(), 2 * mesh.positions.len());
        // Each pair is pushed apart across the river, and carries its weight.
        for pair in mesh.custom.chunks(8) {
            assert_eq!((pair[0], pair[1]), (-pair[4], -pair[5]));
            assert_eq!((pair[2], pair[6]), (0.5, 0.5));
        }
        // At the start, the push is across the river's first stretch.
        let (p, q) = (mesh.positions[0], mesh.positions[2]);
        let along = [q[0] - p[0], q[2] - p[2]];
        assert!((mesh.custom[0] * along[0] + mesh.custom[1] * along[1]).abs() < 1e-4, "{:?}", &mesh.custom[..2]);
        // From either end: the run-on before the first point, then along the river (its curve cuts the corner of its
        // 30 pixels).
        let (start, n) = (&mesh.custom1[..2], mesh.custom1.len());
        assert_eq!(start[0], -RUN_ON);
        assert!(start[1] > 20.0 && start[1] < 30.0 + RUN_ON, "{start:?}");
        assert!((mesh.custom1[n - 2] - start[1]).abs() < 1e-3 && mesh.custom1[n - 1] == -RUN_ON);
        assert!(parse_rivers(&bytes[..bytes.len() - 4]).is_err());
    }

    #[test]
    fn rivers_that_join_neither_taper_nor_step() {
        // A brook (weight 0.4) running into a river (1.0) that runs on to the sea as a greater one (2.0); the brook
        // ends a little short of the river, between its points.
        let bytes = file(&[
            (400, &[[0, 400], [199, 300]]),
            (1000, &[[200, 0], [200, 200], [200, 400]]),
            (2000, &[[200, 400], [200, 800]]),
        ]);
        let rivers = parse_rivers(&bytes).unwrap();
        let mesh = &build_rivers(&rivers, 2048.0, 512.0)[0].1;
        let along: Vec<[f32; 2]> = mesh.custom1.chunks(2).map(|c| [c[0], c[1]]).collect();
        let weight: Vec<f32> = mesh.custom.chunks(4).map(|c| c[2]).collect();
        // The brook: a spring, run on before it; its end joins the river's middle, so no run-on there.
        assert_eq!(along[0][0], -RUN_ON);
        let brook = (2..along.len()).find(|&k| along[k][0] == -RUN_ON).unwrap();
        assert!(along[brook - 1][1] >= JOINED);
        assert!(weight[..brook].iter().all(|&w| w == 0.4));
        // Drawn on to the river.
        let end = &mesh.positions[brook - 2];
        assert!((end[0] - 50.0).abs() < 1e-4 && (end[2] - 75.0).abs() < 1e-4, "{end:?}");
        // The river and the greater one are one strip, from a spring to the sea, its weight easing from one to the
        // other where they meet.
        assert_eq!(along[along.len() - 1][1], -RUN_ON);
        assert_eq!((weight[brook], weight[weight.len() - 1]), (1.0, 2.0));
        assert!(weight[brook..].windows(2).all(|w| w[1] >= w[0]));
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
