//! The water rivers run into: the shores of the sea and the lakes as the map draws them (`build::shores`). Natural
//! Earth's rivers were cut to its own coasts and lakes at their full detail, so on the map's simplified shores a river
//! may stop short of the water, run on into it (along a coast, across a lake), or pass a lake by that it truly runs
//! through. Rivers are cut to the water drawn (`cut`): where they enter it; and, by a lake, where they come near it,
//! from where they're drawn on to its shore, so a river always runs into its lake and out of it again, never across
//! or alongside it. An end at the water is a mouth: it's told which way the water lies, and the river is drawn into
//! it as one piece with it (`build_rivers`, river.gdshader).

use std::collections::HashMap;

use crate::build::Shore;
use crate::rivers::River;

/// The cells, in map pixels, the shores' stretches are kept in.
const CELL: f32 = 1.0;
/// A dip into the sea shorter than this (map pixels) is the shore drawn a little off the river's course, not the
/// river entering the water: it's kept.
const LEAST_DIP: f32 = 0.3;
/// Pieces left shorter than this are dropped; so are those between the water and a free end (a river's tail beyond
/// a lake it crossed, or a stray bit of its mouth) shorter than `MOST_TAIL`, and those from one shore of a water to
/// another of the same shorter than `MOST_ISTHMUS` (Natural Earth's line through a lake, across a spit of land that
/// lake has on the map; a river along a coast, in and out of the sea). A piece between two waters stays, however
/// short: the Rhine between the Untersee and the Obersee.
const LEAST_PIECE: f32 = 0.3;
const MOST_TAIL: f32 = 3.0;
const MOST_ISTHMUS: f32 = 5.0;
/// How near a lake's shore (map pixels) a river runs into it, though its line stays on land; how far apart it's
/// looked at along its course; and the least stretch along a lake that counts (less is a river passing its corner).
const NEAR: f32 = 0.5;
const LOOK: f32 = 0.2;
const LEAST_ALONG: f32 = 0.5;
/// How near a shore (map pixels) a mouth's point must lie to learn from it which way the water is.
const AT_SHORE: f32 = 0.3;

pub(crate) struct Water<'a> {
    shores: &'a [Shore],
    cells: HashMap<(i64, i64), Vec<(u32, u32)>>,
    /// Which water each shore is of: shores meeting end to end are the same water's.
    water_of: Vec<u32>,
    /// Whether each shore's water is a lake: water its shores go all around (the land around the sea).
    lake: Vec<bool>,
}

/// The nearest point of a shore: where, how far, which water, whether a lake's, and which way the water lies from it
/// (a unit vector).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Nearest {
    pub(crate) point: [f32; 2],
    pub(crate) distance: f32,
    pub(crate) water: u32,
    pub(crate) inward: [f32; 2],
}

fn cross(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

fn cell(v: f32) -> i64 {
    (v / CELL).floor() as i64
}

impl<'a> Water<'a> {
    pub(crate) fn new(shores: &'a [Shore]) -> Self {
        let mut cells: HashMap<_, Vec<_>> = HashMap::new();
        for (k, shore) in shores.iter().enumerate() {
            for (s, w) in shore.points.windows(2).enumerate() {
                for x in cell(w[0][0].min(w[1][0]))..=cell(w[0][0].max(w[1][0])) {
                    for y in cell(w[0][1].min(w[1][1]))..=cell(w[0][1].max(w[1][1])) {
                        cells.entry((x, y)).or_default().push((k as u32, s as u32));
                    }
                }
            }
        }
        // The waters: shores joined where they meet, end to end.
        let mut parent: Vec<u32> = (0..shores.len() as u32).collect();
        fn root(parent: &mut [u32], mut i: u32) -> u32 {
            while parent[i as usize] != i {
                parent[i as usize] = parent[parent[i as usize] as usize];
                i = parent[i as usize];
            }
            i
        }
        let key = |p: [f32; 2]| ((p[0] * 256.0).round() as i64, (p[1] * 256.0).round() as i64);
        let mut first_at: HashMap<(i64, i64), u32> = HashMap::new();
        for (k, shore) in shores.iter().enumerate() {
            for p in [shore.points[0], *shore.points.last().unwrap()] {
                let other = *first_at.entry(key(p)).or_insert(k as u32);
                let (a, b) = (root(&mut parent, k as u32), root(&mut parent, other));
                parent[a as usize] = b;
            }
        }
        let water_of: Vec<u32> = (0..shores.len() as u32).map(|k| root(&mut parent, k)).collect();
        // A water's shores, each run with the water on its right, turn clockwise on the map (y south) around a lake
        // and the other way around land in the sea: twice the area they enclose, signed.
        let mut turning = vec![0.0f64; shores.len()];
        for (shore, &water) in shores.iter().zip(&water_of) {
            let around: f64 = shore
                .points
                .windows(2)
                .map(|w| w[0][0] as f64 * w[1][1] as f64 - w[1][0] as f64 * w[0][1] as f64)
                .sum();
            turning[water as usize] += if shore.water_right { around } else { -around };
        }
        let lake = water_of.iter().map(|&water| turning[water as usize] > 0.0).collect();
        Self { shores, cells, water_of, lake }
    }

    /// The shores' stretches in the cells from `lo` to `hi`, each once.
    fn stretches(&self, lo: [f32; 2], hi: [f32; 2]) -> Vec<(u32, u32)> {
        let mut found = Vec::new();
        for x in cell(lo[0])..=cell(hi[0]) {
            for y in cell(lo[1])..=cell(hi[1]) {
                found.extend(self.cells.get(&(x, y)).into_iter().flatten());
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    fn stretch(&self, (k, s): (u32, u32)) -> ([f32; 2], [f32; 2], bool) {
        let shore = &self.shores[k as usize];
        (shore.points[s as usize], shore.points[s as usize + 1], shore.water_right)
    }

    /// Where the way from `p` to `q` crosses a shore: how far along (0 to 1), whether it goes into the water there,
    /// and which water; in order.
    pub(crate) fn crossings(&self, p: [f32; 2], q: [f32; 2]) -> Vec<(f32, bool, u32)> {
        let d = [q[0] - p[0], q[1] - p[1]];
        let lo = [p[0].min(q[0]), p[1].min(q[1])];
        let hi = [p[0].max(q[0]), p[1].max(q[1])];
        let mut out = Vec::new();
        for id in self.stretches(lo, hi) {
            let (a, b, water_right) = self.stretch(id);
            let e = [b[0] - a[0], b[1] - a[1]];
            let denom = cross(d, e);
            if denom.abs() < 1e-12 {
                continue;
            }
            let ap = [a[0] - p[0], a[1] - p[1]];
            let (t, u) = (cross(ap, e) / denom, cross(ap, d) / denom);
            if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&u) {
                // Into the shore's right (y south) when the way turns clockwise from it.
                out.push((t, (denom < 0.0) == water_right, self.water_of[id.0 as usize]));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// The nearest point on a shore within `reach` of `p` (of a lake's shore only, with `lakes`).
    pub(crate) fn nearest(&self, p: [f32; 2], reach: f32, lakes: bool) -> Option<Nearest> {
        let mut best: Option<Nearest> = None;
        for id in self.stretches([p[0] - reach, p[1] - reach], [p[0] + reach, p[1] + reach]) {
            if lakes && !self.lake[id.0 as usize] {
                continue;
            }
            let (a, b, water_right) = self.stretch(id);
            let e = [b[0] - a[0], b[1] - a[1]];
            let ll = e[0] * e[0] + e[1] * e[1];
            let t = if ll > 0.0 { (((p[0] - a[0]) * e[0] + (p[1] - a[1]) * e[1]) / ll).clamp(0.0, 1.0) } else { 0.0 };
            let q = [a[0] + t * e[0], a[1] + t * e[1]];
            let d = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
            if d <= reach && best.is_none_or(|o| d < o.distance) {
                // The shore's right (y south) is a quarter turn clockwise from the way it runs.
                let length = ll.sqrt().max(1e-12);
                let right = [-e[1] / length, e[0] / length];
                let inward = if water_right { right } else { [-right[0], -right[1]] };
                best = Some(Nearest { point: q, distance: d, water: self.water_of[id.0 as usize], inward });
            }
        }
        best
    }

    /// Which way the water lies from a point on a shore (a unit vector), if it's on one.
    pub(crate) fn inward(&self, p: [f32; 2]) -> Option<[f32; 2]> {
        self.nearest(p, AT_SHORE, false).map(|n| n.inward)
    }

    fn is_lake(&self, water: u32) -> bool {
        self.lake[water as usize]
    }
}

/// At each end of a river (start, end) that is a mouth, which way its water lies (a unit vector).
pub(crate) type Mouths = [Option<[f32; 2]>; 2];

/// A river as cut to the land, and its mouths.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cut {
    pub(crate) river: River,
    pub(crate) mouths: Mouths,
}

/// A stretch of a river's line that the water takes: from `a` to `b` along it, the water at each end, and for an end
/// on land by a lake, the point of the shore the river is drawn on to.
#[derive(Clone, Copy)]
struct Taken {
    a: f32,
    b: f32,
    waters: [u32; 2],
    to: [Option<[f32; 2]>; 2],
}

/// `rivers` cut to the land: the pieces between the waters they run into (and the lakes they run by, drawn on to
/// their shores), less the stray bits (`LEAST_PIECE`, `MOST_TAIL`, `MOST_ISTHMUS`).
pub(crate) fn cut(rivers: &[River], water: &Water) -> Vec<Cut> {
    let key = |p: [f32; 2]| ((p[0] * 64.0).round() as i64, (p[1] * 64.0).round() as i64);
    // How many rivers have each end among their points: an end no other river has is free.
    let mut ends: HashMap<(i64, i64), u32> = HashMap::new();
    for river in rivers {
        if let (Some(&a), Some(&b)) = (river.points.first(), river.points.last()) {
            ends.entry(key(a)).or_default();
            ends.entry(key(b)).or_default();
        }
    }
    for river in rivers {
        let mut own: Vec<_> = river.points.iter().map(|&p| key(p)).filter(|k| ends.contains_key(k)).collect();
        own.sort_unstable();
        own.dedup();
        for k in own {
            *ends.get_mut(&k).unwrap() += 1;
        }
    }
    let free = |p: [f32; 2]| ends.get(&key(p)) == Some(&1);
    let gap = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();

    let mut out = Vec::with_capacity(rivers.len());
    for river in rivers {
        let points = &river.points;
        if points.len() < 2 {
            continue;
        }
        let mut along = Vec::with_capacity(points.len());
        along.push(0.0);
        let mut events: Vec<(f32, bool, u32)> = Vec::new();
        // By a lake: how far along, and which lake, looked at every `LOOK` of the way.
        let mut by: Vec<(f32, Option<Nearest>)> = Vec::new();
        for w in points.windows(2) {
            let s = *along.last().unwrap();
            let length = gap(w[0], w[1]);
            events.extend(water.crossings(w[0], w[1]).into_iter().map(|(t, into, w)| (s + t * length, into, w)));
            let looks = (length / LOOK).ceil().max(1.0) as usize;
            for i in 0..looks {
                let t = i as f32 / looks as f32;
                let p = [w[0][0] + t * (w[1][0] - w[0][0]), w[0][1] + t * (w[1][1] - w[0][1])];
                by.push((s + t * length, water.nearest(p, NEAR, true)));
            }
            along.push(s + length);
        }
        let total = *along.last().unwrap();
        by.push((total, water.nearest(*points.last().unwrap(), NEAR, true)));

        // Its stretches in the water, and which water it goes in and comes out of: it starts in the water if it first
        // crosses a shore coming out.
        let mut wet: Vec<Taken> = Vec::new();
        if let Some(&(_, first_into, first_water)) = events.first() {
            let mut inside = !first_into;
            let (mut from, mut into_water) = (0.0, first_water);
            for &(at, into, w) in &events {
                if into == inside {
                    // Two shores crossed at once, where their arcs meet.
                    continue;
                }
                if into {
                    (from, into_water) = (at, w);
                } else {
                    wet.push(Taken { a: from, b: at, waters: [into_water, w], to: [None; 2] });
                }
                inside = into;
            }
            if inside {
                wet.push(Taken { a: from, b: total, waters: [into_water; 2], to: [None; 2] });
            }
        }
        // A short dip into the sea is the coast drawn a little off; into a lake, the river running into it.
        let mut taken: Vec<Taken> = wet
            .iter()
            .filter(|t| !water.is_lake(t.waters[0]) && (t.b - t.a >= LEAST_DIP || t.a <= 0.0 || t.b >= total))
            .copied()
            .collect();
        // Along each lake it runs by: from where it first enters it to where it last leaves, or, if it never does,
        // all the way it runs by it, drawn on to the shore at both ends.
        let mut i = 0;
        while i < by.len() {
            let Some(first) = by[i].1 else {
                i += 1;
                continue;
            };
            let mut j = i;
            while j + 1 < by.len() && by[j + 1].1.is_some_and(|n| n.water == first.water) {
                j += 1;
            }
            let (from, to, last) = (by[i].0, by[j].0, by[j].1.unwrap());
            i = j + 1;
            let inside: Vec<&Taken> =
                wet.iter().filter(|t| t.waters[0] == first.water && t.b >= from - LOOK && t.a <= to + LOOK).collect();
            if let (Some(enters), Some(leaves)) = (inside.first(), inside.last()) {
                taken.push(Taken { a: enters.a, b: leaves.b, waters: [first.water; 2], to: [None; 2] });
            } else if to - from >= LEAST_ALONG || from <= 0.0 || to >= total {
                let waters = [first.water; 2];
                taken.push(Taken { a: from, b: to, waters, to: [Some(first.point), Some(last.point)] });
            }
        }
        // A lake's stretches the looks missed.
        taken.extend(wet.iter().filter(|t| water.is_lake(t.waters[0])));
        if taken.is_empty() {
            out.push(Cut { river: river.clone(), mouths: [None; 2] });
            continue;
        }
        taken.sort_by(|x, y| x.a.total_cmp(&y.a));
        let mut merged: Vec<Taken> = Vec::with_capacity(taken.len());
        for t in taken {
            match merged.last_mut() {
                Some(m) if t.a <= m.b => {
                    if t.b > m.b {
                        (m.b, m.waters[1], m.to[1]) = (t.b, t.waters[1], t.to[1]);
                    }
                }
                _ => merged.push(t),
            }
        }

        // The pieces between: where each starts and ends, and the water there with the shore's point it's drawn on
        // to (none on land).
        type End = Option<(u32, Option<[f32; 2]>)>;
        let mut pieces: Vec<(f32, f32, End, End)> = Vec::new();
        let (mut start, mut start_end): (f32, End) = (0.0, None);
        for t in &merged {
            if t.a > start {
                pieces.push((start, t.a, start_end, Some((t.waters[0], t.to[0]))));
            }
            (start, start_end) = (t.b, Some((t.waters[1], t.to[1])));
        }
        if start < total {
            pieces.push((start, total, start_end, None));
        }
        let (first, last) = (points[0], *points.last().unwrap());
        for (a, b, end_a, end_b) in pieces {
            let length = b - a;
            let (wet_a, wet_b) = (end_a.is_some(), end_b.is_some());
            let free_a = !wet_a && free(first);
            let free_b = !wet_b && free(last);
            let tail = length < MOST_TAIL && ((wet_a && free_b) || (wet_b && free_a));
            let isthmus = length < MOST_ISTHMUS && wet_a && wet_b && end_a.map(|e| e.0) == end_b.map(|e| e.0);
            if length < LEAST_PIECE || tail || isthmus {
                continue;
            }
            let mut piece = part(points, &along, a, b);
            // Which way the water lies from a mouth: as its shore has it, or else the way the river runs.
            let mouth = |piece: &[[f32; 2]], at_start: bool| {
                let n = piece.len();
                let (end, inner) = if at_start { (piece[0], piece[1]) } else { (piece[n - 1], piece[n - 2]) };
                let length = gap(inner, end).max(1e-12);
                water.inward(end).unwrap_or([(end[0] - inner[0]) / length, (end[1] - inner[1]) / length])
            };
            if let Some((_, Some(q))) = end_a
                && piece[0] != q
            {
                piece.insert(0, q);
            }
            if let Some((_, Some(q))) = end_b
                && piece[piece.len() - 1] != q
            {
                piece.push(q);
            }
            let mouths = [wet_a.then(|| mouth(&piece, true)), wet_b.then(|| mouth(&piece, false))];
            out.push(Cut { river: River { weight: river.weight, points: piece }, mouths });
        }
    }
    out
}

/// The part of the line `points` (`along` it: how far each is from the first) from `a` to `b`.
fn part(points: &[[f32; 2]], along: &[f32], a: f32, b: f32) -> Vec<[f32; 2]> {
    let at = |s: f32| {
        let i = along.partition_point(|&x| x <= s).clamp(1, along.len() - 1);
        let (s0, s1) = (along[i - 1], along[i]);
        let t = if s1 > s0 { ((s - s0) / (s1 - s0)).clamp(0.0, 1.0) } else { 0.0 };
        let (p, q) = (points[i - 1], points[i]);
        [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
    };
    let mut out = vec![at(a)];
    out.extend(points.iter().zip(along).filter(|&(_, &s)| s > a && s < b).map(|(&p, _)| p));
    out.push(at(b));
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square lake from (10, 0) to (20, 10): its shore runs clockwise on the map, the water on its right.
    fn lake() -> Vec<Shore> {
        vec![Shore {
            points: vec![[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 0.0]],
            water_right: true,
        }]
    }

    /// The same square as an island in the sea: the water on its shore's left.
    fn island() -> Vec<Shore> {
        vec![Shore {
            points: vec![[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 0.0]],
            water_right: false,
        }]
    }

    fn river(points: &[[f32; 2]]) -> River {
        River { weight: 1.0, points: points.to_vec() }
    }

    #[test]
    fn a_river_through_a_lake_is_cut_at_its_shores_into_two_mouths() {
        let shores = lake();
        let water = Water::new(&shores);
        let cut = cut(&[river(&[[0.0, 5.0], [30.0, 5.0]])], &water);
        assert_eq!(cut.len(), 2);
        assert_eq!(cut[0].river.points, vec![[0.0, 5.0], [10.0, 5.0]]);
        assert_eq!(cut[1].river.points, vec![[20.0, 5.0], [30.0, 5.0]]);
        // The first ends in the lake, which lies east of its mouth; the second starts from it, the lake to its west.
        assert_eq!(cut[0].mouths, [None, Some([1.0, 0.0])]);
        assert_eq!(cut[1].mouths, [Some([-1.0, 0.0]), None]);
    }

    #[test]
    fn a_tail_past_a_lake_is_dropped() {
        let shores = lake();
        let water = Water::new(&shores);
        // Across the lake and two pixels beyond: the tail goes.
        let cut = cut(&[river(&[[0.0, 5.0], [22.0, 5.0]])], &water);
        assert_eq!(cut.len(), 1);
        assert_eq!(cut[0].river.points.last(), Some(&[10.0, 5.0]));
    }

    #[test]
    fn a_river_passing_by_a_lake_runs_into_it_and_out_again() {
        let shores = lake();
        let water = Water::new(&shores);
        // Along the lake's north shore, a third of a pixel off it, never touching.
        let cut = cut(&[river(&[[0.0, -5.0], [9.0, -0.3], [21.0, -0.3], [30.0, -5.0]])], &water);
        assert_eq!(cut.len(), 2);
        // The first piece comes within half a pixel of the lake and is drawn on to its shore; the second starts from
        // the shore where the river leaves the lake behind.
        let (into, out) = (&cut[0].river.points, &cut[1].river.points);
        let (mouth, source) = (into[into.len() - 1], out[0]);
        assert!(mouth[1] == 0.0 && (9.5..10.5).contains(&mouth[0]), "{into:?}");
        assert!(source[1] == 0.0 && (19.5..20.5).contains(&source[0]), "{out:?}");
        assert_eq!(cut[0].mouths, [None, Some([0.0, 1.0])]);
        assert_eq!(cut[1].mouths, [Some([0.0, 1.0]), None]);
        // Stopping short of the lake, it's drawn on to the shore.
        let short = super::cut(&[river(&[[0.0, 5.0], [9.7, 5.0]])], &water);
        assert_eq!(short[0].river.points.last(), Some(&[10.0, 5.0]));
        assert!(short[0].mouths[1].is_some());
    }

    #[test]
    fn a_river_along_the_sea_stays_whole() {
        let shores = island();
        let water = Water::new(&shores);
        // On the island, a third of a pixel inside its north coast, then dipping a little into the sea.
        let course = [[11.0, 5.0], [11.0, 0.3], [15.0, 0.3], [15.5, -0.05], [16.0, 0.3], [19.0, 5.0]];
        let cut = cut(&[river(&course)], &water);
        assert_eq!(cut.len(), 1);
        assert_eq!(cut[0].river.points, course.to_vec());
        assert_eq!(cut[0].mouths, [None, None]);
    }

    #[test]
    fn a_piece_between_two_shores_of_one_lake_is_dropped_and_between_two_lakes_kept() {
        // A U-shaped lake around a spit of land from x = 13 to 17, and a second lake east of the first.
        let shores = vec![
            Shore {
                points: vec![
                    [10.0, 0.0],
                    [20.0, 0.0],
                    [20.0, 10.0],
                    [17.0, 10.0],
                    [17.0, 2.0],
                    [13.0, 2.0],
                    [13.0, 10.0],
                    [10.0, 10.0],
                    [10.0, 0.0],
                ],
                water_right: true,
            },
            Shore {
                points: vec![[22.0, 0.0], [30.0, 0.0], [30.0, 10.0], [22.0, 10.0], [22.0, 0.0]],
                water_right: true,
            },
        ];
        let water = Water::new(&shores);
        // Across the spit: from the lake to the same lake.
        assert!(cut(&[river(&[[11.0, 5.0], [19.0, 5.0]])], &water).is_empty());
        // From the first lake to the second, two pixels of land between: a mouth at each end.
        let between = cut(&[river(&[[19.0, 5.0], [23.0, 5.0]])], &water);
        assert_eq!(between.len(), 1);
        assert_eq!(between[0].river.points, vec![[20.0, 5.0], [22.0, 5.0]]);
        assert_eq!(between[0].mouths, [Some([-1.0, 0.0]), Some([1.0, 0.0])]);
    }

    #[test]
    fn the_nearest_shore_is_found_within_reach() {
        let shores = lake();
        let water = Water::new(&shores);
        let near = water.nearest([8.5, 4.0], 2.0, true).unwrap();
        assert_eq!(near.point, [10.0, 4.0]);
        assert!((near.distance - 1.5).abs() < 1e-6);
        // The lake lies east of its west shore.
        assert_eq!(near.inward, [1.0, 0.0]);
        assert!(water.nearest([5.0, 4.0], 2.0, false).is_none());
        // An island's shore is no lake's.
        let shores = island();
        let sea = Water::new(&shores);
        assert!(sea.nearest([8.5, 4.0], 2.0, true).is_none());
        assert_eq!(sea.nearest([8.5, 4.0], 2.0, false).unwrap().inward, [-1.0, 0.0]);
    }
}
