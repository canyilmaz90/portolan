//! The water rivers run into: the shores of the sea and the lakes as the map draws them (`build::shores`). Natural
//! Earth's rivers were cut to its own coasts and lakes at their full detail, so on the map's simplified shores a river
//! may stop short of the water or run on into it (along a coast, across a lake). Rivers are cut where they enter the
//! water drawn (`cut`), and an end that stops short is drawn on to the shore (`Water::nearest`, in `build_rivers`).

use std::collections::HashMap;

use crate::build::Shore;
use crate::rivers::River;

/// The cells, in map pixels, the shores' stretches are kept in.
const CELL: f32 = 1.0;
/// A dip into the water shorter than this (map pixels) is the shore drawn a little off the river's course, not the
/// river entering the water: it's kept.
const LEAST_DIP: f32 = 0.3;
/// Pieces left shorter than this are dropped; so are those between the water and a free end (a river's tail beyond
/// a lake it crossed, or a stray bit of its mouth) shorter than `MOST_TAIL`, and those from one shore of a water to
/// another of the same shorter than `MOST_ISTHMUS` (Natural Earth's line through a lake, across a spit of land that
/// lake has on the map; a river along a coast, in and out of the sea). A piece between two waters stays, however
/// short: the Rhine between the Untersee and the Obersee.
const LEAST_PIECE: f32 = 0.3;
const MOST_TAIL: f32 = 2.0;
const MOST_ISTHMUS: f32 = 5.0;

pub(crate) struct Water<'a> {
    shores: &'a [Shore],
    cells: HashMap<(i64, i64), Vec<(u32, u32)>>,
    /// Which water each shore is of: shores meeting end to end are the same water's.
    water_of: Vec<u32>,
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
        let water_of = (0..shores.len() as u32).map(|k| root(&mut parent, k)).collect();
        Self { shores, cells, water_of }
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

    /// The nearest point on a shore within `reach` of `p`, and how far it is.
    pub(crate) fn nearest(&self, p: [f32; 2], reach: f32) -> Option<([f32; 2], f32)> {
        let mut best: Option<([f32; 2], f32)> = None;
        for id in self.stretches([p[0] - reach, p[1] - reach], [p[0] + reach, p[1] + reach]) {
            let (a, b, _) = self.stretch(id);
            let e = [b[0] - a[0], b[1] - a[1]];
            let ll = e[0] * e[0] + e[1] * e[1];
            let t = if ll > 0.0 { (((p[0] - a[0]) * e[0] + (p[1] - a[1]) * e[1]) / ll).clamp(0.0, 1.0) } else { 0.0 };
            let q = [a[0] + t * e[0], a[1] + t * e[1]];
            let d = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
            if d <= reach && best.is_none_or(|(_, o)| d < o) {
                best = Some((q, d));
            }
        }
        best
    }
}

/// `rivers` cut where they run into the water drawn, into the pieces on land, less the stray bits (`LEAST_PIECE`,
/// `MOST_TAIL`).
pub(crate) fn cut(rivers: &[River], water: &Water) -> Vec<River> {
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
        for w in points.windows(2) {
            let s = *along.last().unwrap();
            let length = gap(w[0], w[1]);
            events.extend(water.crossings(w[0], w[1]).into_iter().map(|(t, into, w)| (s + t * length, into, w)));
            along.push(s + length);
        }
        let total = *along.last().unwrap();
        if events.is_empty() {
            out.push(river.clone());
            continue;
        }
        // Its stretches in the water, and which water it goes in and comes out of: it starts in the water if it first
        // crosses a shore coming out.
        let mut wet: Vec<(f32, f32, u32, u32)> = Vec::new();
        let mut inside = !events[0].1;
        let (mut from, mut into_water) = (0.0, events[0].2);
        for &(at, into, w) in &events {
            if into == inside {
                // Two shores crossed at once, where their arcs meet.
                continue;
            }
            if into {
                (from, into_water) = (at, w);
            } else {
                wet.push((from, at, into_water, w));
            }
            inside = into;
        }
        if inside {
            wet.push((from, total, into_water, into_water));
        }
        wet.retain(|&(a, b, _, _)| b - a >= LEAST_DIP || a <= 0.0 || b >= total);

        // The pieces between: where each starts and ends, and the water there (none on land).
        let mut pieces: Vec<(f32, f32, Option<u32>, Option<u32>)> = Vec::new();
        let (mut start, mut start_water) = (0.0, None);
        for &(a, b, into, out) in &wet {
            if a > start {
                pieces.push((start, a, start_water, Some(into)));
            }
            (start, start_water) = (b, Some(out));
        }
        if start < total {
            pieces.push((start, total, start_water, None));
        }
        let (first, last) = (points[0], *points.last().unwrap());
        for (a, b, water_a, water_b) in pieces {
            let length = b - a;
            let (wet_a, wet_b) = (water_a.is_some(), water_b.is_some());
            let free_a = !wet_a && free(first);
            let free_b = !wet_b && free(last);
            let tail = length < MOST_TAIL && ((wet_a && free_b) || (wet_b && free_a));
            let isthmus = length < MOST_ISTHMUS && wet_a && water_a == water_b;
            if length < LEAST_PIECE || tail || isthmus {
                continue;
            }
            out.push(River { weight: river.weight, points: part(points, &along, a, b) });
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

    fn river(points: &[[f32; 2]]) -> River {
        River { weight: 1.0, points: points.to_vec() }
    }

    #[test]
    fn a_river_through_a_lake_is_cut_at_its_shores() {
        let shores = lake();
        let water = Water::new(&shores);
        let cut = cut(&[river(&[[0.0, 5.0], [30.0, 5.0]])], &water);
        assert_eq!(cut.len(), 2);
        assert_eq!(cut[0].points, vec![[0.0, 5.0], [10.0, 5.0]]);
        assert_eq!(cut[1].points, vec![[20.0, 5.0], [30.0, 5.0]]);
    }

    #[test]
    fn a_tail_past_a_lake_is_dropped_and_a_short_dip_kept() {
        let shores = lake();
        let water = Water::new(&shores);
        // Across the lake and a pixel beyond: the tail goes.
        let cut_across = cut(&[river(&[[0.0, 5.0], [21.0, 5.0]])], &water);
        assert_eq!(cut_across.len(), 1);
        assert_eq!(cut_across[0].points.last(), Some(&[10.0, 5.0]));
        // Grazing the lake's corner by a tenth of a pixel: the river goes on whole.
        let grazing = cut(&[river(&[[9.0, -1.0], [10.1, 0.1], [11.0, -1.0]])], &water);
        assert_eq!(grazing.len(), 1);
        assert_eq!(grazing[0].points.len(), 3);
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
        // From the first lake to the second, two pixels of land between.
        let between = cut(&[river(&[[19.0, 5.0], [23.0, 5.0]])], &water);
        assert_eq!(between.len(), 1);
        assert_eq!(between[0].points, vec![[20.0, 5.0], [22.0, 5.0]]);
    }

    #[test]
    fn the_nearest_shore_is_found_within_reach() {
        let shores = lake();
        let water = Water::new(&shores);
        let (q, d) = water.nearest([8.5, 4.0], 2.0).unwrap();
        assert_eq!(q, [10.0, 4.0]);
        assert!((d - 1.5).abs() < 1e-6);
        assert!(water.nearest([5.0, 4.0], 2.0).is_none());
    }
}
