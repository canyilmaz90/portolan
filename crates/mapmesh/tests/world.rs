//! The real map: at every detail level, each county's triangles cover the county and nothing outside it.
//!
//! Areas screen every county; where a county's triangles add up to more or less than its polygons, a grid of samples
//! tells harmless overlap (triangles over triangles of the same county) from gaps and spills.

use std::io::Read;

use portolan_mapmesh::{Shapes, build, parse};

const MAP_WIDTH: f32 = 8192.0;
/// Samples per pixel along each axis when checking a county closely.
const SAMPLES: f32 = 4.0;

fn load(level: &str) -> Shapes {
    let path = format!("{}/../../godot/data/map/shapes_{level}.bin.zst", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{path}: {e} (run scripts/map/export.ts)"));
    let mut bytes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(file).unwrap().read_to_end(&mut bytes).unwrap();
    parse(&bytes).unwrap()
}

/// Shoelace area of a closed ring.
fn ring_area(points: &[[f32; 2]]) -> f64 {
    points.windows(2).map(|w| w[0][0] as f64 * w[1][1] as f64 - w[1][0] as f64 * w[0][1] as f64).sum::<f64>().abs()
        / 2.0
}

/// Even-odd inside test over closed rings.
fn inside(rings: &[Vec<[f32; 2]>], x: f32, y: f32) -> bool {
    let mut odd = false;
    for ring in rings {
        for w in ring.windows(2) {
            let ([x0, y0], [x1, y1]) = (w[0], w[1]);
            if (y0 > y) != (y1 > y) && x < x0 + (y - y0) * (x1 - x0) / (y1 - y0) {
                odd = !odd;
            }
        }
    }
    odd
}

fn in_triangle(t: &[[f32; 2]; 3], x: f32, y: f32) -> bool {
    let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
    let (d0, d1, d2) = (side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0]));
    !((d0 < 0.0 || d1 < 0.0 || d2 < 0.0) && (d0 > 0.0 || d1 > 0.0 || d2 > 0.0))
}

#[test]
fn every_county_is_covered_by_its_triangles() {
    let mut report = Vec::new();
    for level in ["lo", "mid", "hi", "max"] {
        let shapes = load(level);
        assert_eq!(shapes.counties.len(), 4534, "{level}");
        let n = shapes.counties.len() + 1;
        let mut rings: Vec<Vec<Vec<[f32; 2]>>> = vec![Vec::new(); n];
        let mut expected = vec![0f64; n];
        for (i, shape) in shapes.counties.iter().enumerate() {
            for polygon in shape {
                for (k, refs) in polygon.iter().enumerate() {
                    let mut ring = Vec::new();
                    shapes.ring(refs, &mut ring);
                    expected[i + 1] += if k == 0 { ring_area(&ring) } else { -ring_area(&ring) };
                    rings[i + 1].push(ring);
                }
            }
        }
        let mut triangles: Vec<Vec<[[f32; 2]; 3]>> = vec![Vec::new(); n];
        for tile in build(&shapes, MAP_WIDTH, 1024.0) {
            let m = &tile.fills;
            for t in m.indices.chunks(3) {
                let corners = [0, 1, 2].map(|k| [m.positions[t[k] as usize][0], m.positions[t[k] as usize][2]]);
                triangles[m.custom[t[0] as usize] as usize].push(corners);
            }
        }
        let mut problems = Vec::new();
        for county in 1..n {
            let covered: f64 = triangles[county]
                .iter()
                .map(|[a, b, c]| {
                    ((b[0] - a[0]) as f64 * (c[1] - a[1]) as f64 - (c[0] - a[0]) as f64 * (b[1] - a[1]) as f64).abs()
                        / 2.0
                })
                .sum();
            if (covered - expected[county]).abs() <= 0.005 * expected[county] + 0.05 {
                continue;
            }
            // Sample the county's box: points inside it no triangle covers, and triangle points outside it.
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for p in rings[county].iter().flatten() {
                lo = [lo[0].min(p[0]), lo[1].min(p[1])];
                hi = [hi[0].max(p[0]), hi[1].max(p[1])];
            }
            let (mut gaps, mut spills) = (0u32, 0u32);
            let step = 1.0 / SAMPLES;
            let mut y = lo[1] + step / 2.0;
            while y < hi[1] {
                let mut x = lo[0] + step / 2.0;
                while x < hi[0] {
                    let tri = triangles[county].iter().any(|t| in_triangle(t, x, y));
                    let poly = inside(&rings[county], x, y);
                    gaps += u32::from(poly && !tri);
                    spills += u32::from(tri && !poly);
                    x += step;
                }
                y += step;
            }
            let px = |samples: u32| samples as f32 / (SAMPLES * SAMPLES);
            if px(gaps) + px(spills) > 0.5 {
                problems.push(format!("county {county}: {:.1} px² uncovered, {:.1} px² spilled", px(gaps), px(spills)));
            }
        }
        if !problems.is_empty() {
            report.push(format!("{level}: {}", problems.join("; ")));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}
