//! The built region (P-62): Italy with its islands, where the seats and the small towns are built as towns
//! (godot/map/settlements.gd's `ITALY`, the same polygons). Inside it everything drawn on the land stands at one length
//! scale, `city::K` times its true size (towns, fields, trees, roads' and rivers' widths); outside nothing is.

/// The region's polygons, in longitude and latitude (as settlements.gd's `ITALY`).
pub const ITALY: [&[[f32; 2]]; 2] = [
    &[
        [6.6, 43.5],
        [6.6, 46.05],
        [13.7, 46.2],
        [13.7, 45.8],
        [13.88, 45.68],
        [14.22, 45.35],
        [14.22, 44.7],
        [14.1, 43.5],
        [15.1, 42.4],
        [16.2, 42.0],
        [18.6, 40.3],
        [18.6, 39.6],
        [15.8, 37.7],
        [15.8, 36.5],
        [12.2, 36.5],
        [12.2, 38.3],
        [10.6, 42.6],
        [9.9, 43.6],
    ],
    &[[8.0, 38.7], [10.0, 38.7], [10.0, 43.2], [8.0, 43.2]],
];

/// How far in from the region's edge (degrees) its one scale holds whole: outside it, nothing is changed; across
/// this band it eases in.
pub const EASE: f32 = 0.3;

/// How much the one scale holds at (`lon`, `lat`): 0 outside the region, 1 from `EASE` within its edge.
pub fn share(lon: f32, lat: f32) -> f32 {
    let p = [lon, lat];
    let mut best: f32 = 0.0;
    for ring in ITALY {
        if !inside(ring, p) {
            continue;
        }
        let edge = (0..ring.len()).map(|k| segment(p, ring[k], ring[(k + 1) % ring.len()])).fold(f32::MAX, f32::min);
        best = best.max((edge / EASE).clamp(0.0, 1.0));
    }
    let t = best;
    t * t * (3.0 - 2.0 * t)
}

fn inside(ring: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut odd = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            odd = !odd;
        }
        j = i;
    }
    odd
}

fn segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_is_italy_and_its_islands() {
        for (lon, lat) in [(11.25, 43.77), (9.19, 45.46), (14.25, 40.84), (13.36, 38.12), (9.11, 39.22)] {
            assert_eq!(share(lon, lat), 1.0, "{lon}, {lat}");
        }
        for (lon, lat) in [(2.35, 48.86), (16.37, 48.21), (8.54, 47.37), (19.0, 41.0)] {
            assert_eq!(share(lon, lat), 0.0, "{lon}, {lat}");
        }
    }
}
