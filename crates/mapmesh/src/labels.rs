//! Where names go on the map: along a gentle curve through the middle of a group of counties' largest stretch of land
//! (a realm's, a province's, a county's), from the county image. The curve follows the land's main axis, bends with
//! it, and spans the part of it thick enough to hold letters; how large the letters are is left to whoever knows the
//! name and the font.

/// Samples along a group's longer side, at most (the image's pixels are sampled more sparsely for large groups).
const GRID: usize = 160;
/// Slices across the main axis whose middles the curve is fitted through.
const SLICES: usize = 14;
/// The steepest a name may run, from the horizontal (radians, about 50°).
const STEEPEST: f32 = 0.87;

/// A curve to write a name along, in the image's pixels (x east, y south; x may run past the image's width where a
/// group spans the antimeridian). Its point at distance t along the axis from `origin` is
/// origin + axis * t + across * (bend * t² + slope * t), with across = (-axis.y, axis.x), for t from -length / 2 to
/// length / 2.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub group: u32,
    pub origin: [f32; 2],
    pub axis: [f32; 2],
    pub bend: f32,
    pub slope: f32,
    pub length: f32,
    /// How thick the land is along the curve (pixels; the median of its slices).
    pub thickness: f32,
}

/// The county image and each county's bounding box in it.
pub struct LabelMap {
    width: usize,
    height: usize,
    ids: Vec<u16>,
    /// Per county number (0 unused): x0, y0, x1, y1 (exclusive; x1 may pass the width across the antimeridian), or
    /// x0 > x1 if it has no pixel.
    boxes: Vec<[usize; 4]>,
}

impl LabelMap {
    /// From the county image (county_ids.rg8.zst after zstd: a little-endian u16 county number per pixel).
    pub fn new(bytes: &[u8], width: usize, height: usize, counties: usize) -> Result<Self, String> {
        if bytes.len() != width * height * 2 {
            return Err(format!("{} bytes of county image, expected {}", bytes.len(), width * height * 2));
        }
        let ids: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
        // Per county: the west half's columns, the east half's, and the rows it spans.
        let mut spans = vec![[usize::MAX, 0, usize::MAX, 0, usize::MAX, 0]; counties + 1];
        for (i, &id) in ids.iter().enumerate() {
            let Some(s) = spans.get_mut(id as usize) else {
                return Err(format!("county {id} in the image, but only {counties} counties"));
            };
            let (x, y) = (i % width, i / width);
            let half = if x < width / 2 { 0 } else { 2 };
            (s[half], s[half + 1]) = (s[half].min(x), s[half + 1].max(x + 1));
            (s[4], s[5]) = (s[4].min(y), s[5].max(y + 1));
        }
        // A county on both edges of the image with the middle empty runs across the antimeridian: its box starts in
        // the east and ends a width further on.
        let boxes = spans
            .iter()
            .map(|s| {
                let (west, east) = (s[0] < s[1], s[2] < s[3]);
                if west && east && s[0] == 0 && s[3] == width && s[2] - s[1] > width / 2 {
                    [s[2], s[4], s[1] + width, s[5]]
                } else {
                    [if west { s[0] } else { s[2] }, s[4], if east { s[3] } else { s[1] }, s[5]]
                }
            })
            .collect();
        Ok(Self { width, height, ids, boxes })
    }

    /// A label for each group in `wanted`, where `group_of[county]` gives each county's group (0 for none; counties
    /// from 1). A group with no land in the image gets none.
    pub fn place(&self, group_of: &[u32], wanted: &[u32]) -> Vec<Label> {
        let mut members: std::collections::BTreeMap<u32, Vec<usize>> =
            wanted.iter().map(|&g| (g, Vec::new())).collect();
        for (county, &g) in group_of.iter().enumerate() {
            if let Some(list) = members.get_mut(&g) {
                list.push(county);
            }
        }
        members.iter().filter_map(|(&g, counties)| self.place_one(group_of, g, counties)).collect()
    }

    fn place_one(&self, group_of: &[u32], group: u32, counties: &[usize]) -> Option<Label> {
        let w = self.width;
        let boxes: Vec<[usize; 4]> = counties.iter().map(|&c| self.boxes[c]).filter(|b| b[0] < b[2]).collect();
        if boxes.is_empty() || group == 0 {
            return None;
        }
        // The group spans the map but for its widest gap between counties. If that gap isn't the one across the
        // antimeridian, the group lies across it: the counties west of the gap move a width east.
        let mut order: Vec<[usize; 2]> = boxes.iter().map(|b| [b[0], b[2]]).collect();
        order.sort_unstable();
        let (mut end, mut gap, mut cut) = (order[0][1], 0, usize::MAX);
        for span in &order[1..] {
            if span[0] > end && span[0] - end > gap {
                (gap, cut) = (span[0] - end, span[0]);
            }
            end = end.max(span[1]);
        }
        let around = (order[0][0] + w).saturating_sub(end);
        let shift = |b: &[usize; 4]| if gap > around && b[0] < cut { w } else { 0 };
        let x0 = boxes.iter().map(|b| b[0] + shift(b)).min()?;
        let x1 = boxes.iter().map(|b| b[2] + shift(b)).max()?;
        let y0 = boxes.iter().map(|b| b[1]).min()?;
        let y1 = boxes.iter().map(|b| b[3]).max()?;
        let step = (x1 - x0).max(y1 - y0).div_ceil(GRID).max(1);
        let (cols, rows) = ((x1 - x0).div_ceil(step), (y1 - y0).div_ceil(step));

        // The group's pixels on the grid, and its largest 4-connected stretch.
        let inside: Vec<bool> = (0..rows * cols)
            .map(|k| {
                let (x, y) = (x0 + (k % cols) * step + step / 2, y0 + (k / cols) * step + step / 2);
                let id = self.ids[y.min(self.height - 1) * w + x % w] as usize;
                id != 0 && group_of.get(id) == Some(&group)
            })
            .collect();
        let mut part = vec![0u32; inside.len()];
        let (mut best, mut best_size, mut next) = (0, 0, 0);
        let mut stack = Vec::new();
        for start in 0..inside.len() {
            if !inside[start] || part[start] != 0 {
                continue;
            }
            next += 1;
            part[start] = next;
            stack.push(start);
            let mut size = 0;
            while let Some(k) = stack.pop() {
                size += 1;
                let (c, r) = (k % cols, k / cols);
                let around = [
                    (c > 0).then(|| k - 1),
                    (c + 1 < cols).then(|| k + 1),
                    (r > 0).then(|| k - cols),
                    (r + 1 < rows).then(|| k + cols),
                ];
                for n in around.into_iter().flatten() {
                    if inside[n] && part[n] == 0 {
                        part[n] = next;
                        stack.push(n);
                    }
                }
            }
            if size > best_size {
                (best, best_size) = (next, size);
            }
        }
        if best_size == 0 {
            // Too small for the grid: a point at its box's middle.
            let b = boxes[0];
            let s = shift(&b) as f32;
            let size = (b[2] - b[0]).min(b[3] - b[1]) as f32;
            return Some(Label {
                group,
                origin: [(b[0] + b[2]) as f32 / 2.0 + s, (b[1] + b[3]) as f32 / 2.0],
                axis: [1.0, 0.0],
                bend: 0.0,
                slope: 0.0,
                length: size,
                thickness: size,
            });
        }
        let cells: Vec<[f32; 2]> = (0..inside.len())
            .filter(|&k| part[k] == best)
            .map(|k| {
                [
                    (x0 + (k % cols) * step) as f32 + step as f32 / 2.0,
                    (y0 + (k / cols) * step) as f32 + step as f32 / 2.0,
                ]
            })
            .collect();
        let n = cells.len() as f32;
        let mean = [cells.iter().map(|p| p[0]).sum::<f32>() / n, cells.iter().map(|p| p[1]).sum::<f32>() / n];

        // The main axis, kept within reading angles, and the land's spread along it in slices.
        let (mut sxx, mut syy, mut sxy) = (0.0f32, 0.0f32, 0.0f32);
        for p in &cells {
            let (dx, dy) = (p[0] - mean[0], p[1] - mean[1]);
            (sxx, syy, sxy) = (sxx + dx * dx, syy + dy * dy, sxy + dx * dy);
        }
        let angle = (0.5 * (2.0 * sxy).atan2(sxx - syy)).clamp(-STEEPEST, STEEPEST);
        let angle = if (sxx - syy).abs() < 0.15 * (sxx + syy) && sxy.abs() < 0.15 * (sxx + syy) { 0.0 } else { angle };
        let axis = [angle.cos(), angle.sin()];
        let across = [-axis[1], axis[0]];
        let uv: Vec<[f32; 2]> = cells
            .iter()
            .map(|p| {
                let (dx, dy) = (p[0] - mean[0], p[1] - mean[1]);
                [dx * axis[0] + dy * axis[1], dx * across[0] + dy * across[1]]
            })
            .collect();
        let (u_min, u_max) = uv.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
        let width = ((u_max - u_min) / SLICES as f32).max(1e-3);
        let mut slices = [(0.0f32, f32::MAX, f32::MIN); SLICES];
        for p in &uv {
            let s = &mut slices[(((p[0] - u_min) / width) as usize).min(SLICES - 1)];
            *s = (s.0 + 1.0, s.1.min(p[1]), s.2.max(p[1]));
        }
        let area = (step * step) as f32;
        let thick: Vec<f32> = slices.iter().map(|s| s.0 * area / width).collect();
        let mut sorted: Vec<f32> = thick.iter().copied().filter(|&t| t > 0.0).collect();
        sorted.sort_by(f32::total_cmp);
        let median = sorted[sorted.len() / 2];

        // The run of slices thick enough for letters, around the thickest part's middle.
        let enough = |i: usize| thick[i] >= 0.45 * median;
        let middle = (0..SLICES).filter(|&i| enough(i)).min_by_key(|&i| (i as i32 * 2 + 1 - SLICES as i32).abs())?;
        let (mut first, mut last) = (middle, middle);
        while first > 0 && enough(first - 1) {
            first -= 1;
        }
        while last + 1 < SLICES && enough(last + 1) {
            last += 1;
        }

        // A parabola through the slices' middles, weighted by their land.
        let (mut s, mut su, mut su2, mut su3, mut su4, mut sv, mut suv, mut su2v) =
            (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, slice) in slices.iter().enumerate().take(last + 1).skip(first) {
            let (count, lo, hi) = *slice;
            if count == 0.0 {
                continue;
            }
            let (u, v, k) = ((u_min + (i as f32 + 0.5) * width) as f64, ((lo + hi) / 2.0) as f64, count as f64);
            (s, su, su2, su3, su4) = (s + k, su + k * u, su2 + k * u * u, su3 + k * u * u * u, su4 + k * u * u * u * u);
            (sv, suv, su2v) = (sv + k * v, suv + k * u * v, su2v + k * u * u * v);
        }
        let [a, b, c] =
            solve3([[su4, su3, su2], [su3, su2, su], [su2, su, s]], [su2v, suv, sv]).unwrap_or([0.0, 0.0, sv / s]);
        let (u0, u1) = (u_min + first as f32 * width, u_min + (last + 1) as f32 * width);
        let length = u1 - u0;
        let um = (u0 + u1) / 2.0;
        // In terms of t = u - um, capped so the curve sags at most a sixth of its length.
        let (a, b, c) = (a as f32, b as f32, c as f32);
        let sag = (length / 6.0) / (length / 2.0).powi(2);
        let bend = a.clamp(-sag, sag);
        let slope = (2.0 * a * um + b).clamp(-0.4, 0.4);
        let v0 = a * um * um + b * um + c;
        let origin = [mean[0] + axis[0] * um + across[0] * v0, mean[1] + axis[1] * um + across[1] * v0];
        Some(Label { group, origin, axis, bend, slope, length, thickness: median })
    }
}

/// Solves a 3 x 3 linear system by Cramer's rule; `None` if it's singular.
fn solve3(m: [[f64; 3]; 3], r: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(m);
    if d.abs() < 1e-9 * (m[0][0].abs() * m[1][1].abs() * m[2][2].abs()).max(1e-300) {
        return None;
    }
    let with = |k: usize| {
        let mut n = m;
        for (row, &value) in n.iter_mut().zip(&r) {
            row[k] = value;
        }
        det(n) / d
    };
    Some([with(0), with(1), with(2)])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An image `w` x `h` where `paint(x, y)` gives each pixel's county.
    fn image(w: usize, h: usize, paint: impl Fn(usize, usize) -> u16) -> Vec<u8> {
        (0..w * h).flat_map(|i| paint(i % w, i / w).to_le_bytes()).collect()
    }

    fn point(l: &Label, t: f32) -> [f32; 2] {
        let across = [-l.axis[1], l.axis[0]];
        let v = l.bend * t * t + l.slope * t;
        [l.origin[0] + l.axis[0] * t + across[0] * v, l.origin[1] + l.axis[1] * t + across[1] * v]
    }

    #[test]
    fn a_long_band_gets_a_straight_name_along_it() {
        // County 1: a band 200 x 40 from (50, 80); county 2 elsewhere.
        let bytes = image(300, 200, |x, y| if (50..250).contains(&x) && (80..120).contains(&y) { 1 } else { 2 });
        let map = LabelMap::new(&bytes, 300, 200, 2).unwrap();
        let labels = map.place(&[0, 7, 0], &[7]);
        let l = &labels[0];
        assert_eq!(l.group, 7);
        assert!((l.origin[0] - 150.0).abs() < 4.0 && (l.origin[1] - 100.0).abs() < 2.0, "{l:?}");
        assert!(l.axis[1].abs() < 0.01 && l.bend.abs() < 1e-3, "{l:?}");
        assert!(l.length > 150.0 && (l.thickness - 40.0).abs() < 3.0, "{l:?}");
    }

    #[test]
    fn a_diagonal_land_is_read_along_its_slope_and_an_arch_bends_the_name() {
        // A diagonal band falling to the east (y grows south).
        let bytes = image(200, 200, |x, y| u16::from((x as i32 - y as i32).abs() < 12 && (20..180).contains(&x)));
        let map = LabelMap::new(&bytes, 200, 200, 1).unwrap();
        let l = &map.place(&[0, 1], &[1])[0];
        assert!((l.axis[1] - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.05, "{l:?}");

        // An arch: a band along y = 60 + (x - 150)² / 150, highest in the middle.
        let bytes = image(300, 200, |x, y| {
            let mid = 60.0 + (x as f32 - 150.0).powi(2) / 150.0;
            u16::from((y as f32 - mid).abs() < 10.0 && (40..260).contains(&x))
        });
        let map = LabelMap::new(&bytes, 300, 200, 1).unwrap();
        let l = &map.place(&[0, 1], &[1])[0];
        // Bent the same way: the ends lie south of the middle.
        let (middle, end) = (point(l, 0.0), point(l, l.length / 2.0));
        assert!(l.bend > 0.0 && end[1] > middle[1] + 5.0, "{l:?}");
        assert!((middle[1] - 60.0).abs() < 8.0, "{l:?}");
    }

    #[test]
    fn the_largest_stretch_carries_the_name_and_the_antimeridian_is_crossed() {
        // County 1 is a big block, county 2 a small island, both one group; county 3 straddles the image's edge.
        let bytes = image(400, 100, |x, y| match (x, y) {
            (100..200, 20..80) => 1,
            (300..310, 40..50) => 2,
            (0..20, 30..70) | (380..400, 30..70) => 3,
            _ => 0,
        });
        let map = LabelMap::new(&bytes, 400, 100, 3).unwrap();
        let labels = map.place(&[0, 1, 1, 2], &[1, 2, 9]);
        assert_eq!(labels.len(), 2);
        assert!((labels[0].origin[0] - 150.0).abs() < 5.0, "{:?}", labels[0]);
        // Centered on the seam, a width east of the image's start.
        assert!((labels[1].origin[0] - 400.0).abs() < 3.0, "{:?}", labels[1]);
        assert!(LabelMap::new(&bytes, 400, 100, 2).is_err());
    }
}
