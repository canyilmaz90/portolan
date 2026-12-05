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
        assert_eq!(shapes.counties.len(), 4650, "{level}");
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

/// The county image (county_ids.rg8.zst): a county number per pixel, 0 for water.
fn county_image() -> Vec<u16> {
    let path = format!("{}/../../godot/data/map/county_ids.rg8.zst", env!("CARGO_MANIFEST_DIR"));
    let mut bytes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect()
}

#[test]
fn each_border_knows_which_county_lies_on_which_side() {
    // Points just off a line to either side, where the image tells the two sides apart: the side its plus vertex is
    // pushed toward is the plus county's, the other the minus county's (0 is water), not the other way round. A point
    // can land in a pixel the border cuts whose center is across it, so many points tell nothing either way.
    let ids = county_image();
    let width = MAP_WIDTH as usize;
    let at = |x: f32, y: f32| {
        ids[(y.floor().clamp(0.0, 4095.0) as usize) * width + (x.floor().rem_euclid(MAP_WIDTH) as usize)]
    };
    let (mut right, mut swapped) = (0, 0);
    for tile in build(&load("max"), MAP_WIDTH, 1024.0) {
        let (p, c) = (&tile.lines.positions, &tile.lines.custom);
        for v in (0..p.len()).step_by(2 * 7) {
            let (plus, minus) = (c[4 * v + 2] as u16, c[4 * v + 3] as u16);
            if plus == 0 && minus == 0 {
                continue;
            }
            let push = [c[4 * v], c[4 * v + 1]];
            let length = (push[0] * push[0] + push[1] * push[1]).sqrt();
            let (dx, dy) = (0.7 * push[0] / length, 0.7 * push[1] / length);
            let (x, y) = (p[v][0], p[v][2]);
            let (ahead, behind) = (at(x + dx, y + dy), at(x - dx, y - dy));
            right += usize::from(ahead == plus && behind == minus);
            swapped += usize::from(ahead == minus && behind == plus);
        }
    }
    assert!(swapped * 50 < right, "{right} points agree with the county image, {swapped} have its sides swapped");
}

#[test]
fn every_county_gets_a_name_on_its_own_land() {
    let ids = county_image();
    let bytes: Vec<u8> = ids.iter().flat_map(|v| v.to_le_bytes()).collect();
    let counties = *ids.iter().max().unwrap() as usize;
    let map = portolan_mapmesh::LabelMap::new(&bytes, MAP_WIDTH as usize, 4096, counties).unwrap();
    let start = std::time::Instant::now();
    let groups: Vec<u32> = (0..=counties as u32).collect();
    let labels = map.place(&groups, &groups[1..]);
    let took = start.elapsed();
    assert_eq!(labels.len(), counties);
    let on_land = labels
        .iter()
        .filter(|l| {
            let (x, y) = (l.origin[0].rem_euclid(MAP_WIDTH) as usize, l.origin[1] as usize);
            u32::from(ids[y * MAP_WIDTH as usize + x]) == l.group
        })
        .count();
    assert!(on_land * 100 > labels.len() * 95, "{on_land} of {} names start on their county", labels.len());
    assert!(took.as_secs_f32() < 2.0, "placing took {took:?}");
}

#[test]
fn rivers_run_over_the_land() {
    // The rivers file is projected as the county image is: nearly every river point lies on land (the rest at mouths
    // and in lakes).
    let path = format!("{}/../../godot/data/map/rivers.bin.zst", env!("CARGO_MANIFEST_DIR"));
    let mut bytes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let rivers = portolan_mapmesh::parse_rivers(&bytes).unwrap();
    let ids = county_image();
    let (mut land, mut all) = (0, 0);
    for p in rivers.iter().flat_map(|r| &r.points) {
        all += 1;
        let (x, y) = (p[0].floor().rem_euclid(MAP_WIDTH) as usize, p[1].floor().clamp(0.0, 4095.0) as usize);
        land += usize::from(ids[y * MAP_WIDTH as usize + x] != 0);
    }
    assert!(rivers.len() > 2000, "{} rivers", rivers.len());
    assert!(land * 100 > all * 95, "{land} of {all} river points on land");
    // Smoothed, a river has more points, a pair of vertices each; not so many more as to weigh on a phone. Drawn on the
    // borders they run along (the finest level's), quickly enough for the map's loading.
    let path = format!("{}/../../godot/data/map/shapes_max.bin.zst", env!("CARGO_MANIFEST_DIR"));
    let mut shapes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
        .unwrap()
        .read_to_end(&mut shapes)
        .unwrap();
    let shapes = portolan_mapmesh::parse(&shapes).unwrap();
    let (borders, shores) = (portolan_mapmesh::borders(&shapes), portolan_mapmesh::shores(&shapes));
    let start = std::time::Instant::now();
    let tiles = portolan_mapmesh::build_rivers(&rivers, &borders, &shores, None, &[], MAP_WIDTH, 1024.0);
    eprintln!("rivers built in {:?} with {} borders and {} shores", start.elapsed(), borders.len(), shores.len());
    let vertices = tiles.iter().map(|(_, m)| m.positions.len()).sum::<usize>();
    assert!(vertices > 2 * all && vertices < 4 * all, "{vertices} vertices for {all} points");
}

#[test]
fn the_arno_runs_south_of_florences_duomo() {
    // Natural Earth's Arno ran north of Florence's Duomo, the town's heart across it (`COURSES`): as read, the river
    // runs south of the Duomo (11.2558 E, 43.7731 N, map pixel 4352.132, 1545.104).
    let path = format!("{}/../../godot/data/map/rivers.bin.zst", env!("CARGO_MANIFEST_DIR"));
    let mut bytes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let rivers = portolan_mapmesh::parse_rivers(&bytes).unwrap();
    let (x, y) = (4352.132f32, 1545.104f32);
    let arno = rivers
        .iter()
        .flat_map(|r| r.points.windows(2))
        .filter(|w| (w[0][0] - x) * (w[1][0] - x) <= 0.0 && w[0][0] != w[1][0])
        .map(|w| w[0][1] + (w[1][1] - w[0][1]) * (x - w[0][0]) / (w[1][0] - w[0][0]))
        .filter(|c| (c - y).abs() < 1.5)
        .fold(f32::NAN, f32::min);
    assert!(arno > y + 0.1, "the Arno runs at row {arno}, the Duomo at {y}");
}

#[test]
fn rivers_never_fold_at_closest_zoom() {
    let path = format!("{}/../../godot/data/map/rivers.bin.zst", env!("CARGO_MANIFEST_DIR"));
    let mut bytes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let rivers = portolan_mapmesh::parse_rivers(&bytes).unwrap();
    let path = format!("{}/../../godot/data/map/shapes_max.bin.zst", env!("CARGO_MANIFEST_DIR"));
    let mut shapes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
        .unwrap()
        .read_to_end(&mut shapes)
        .unwrap();
    let shapes = portolan_mapmesh::parse(&shapes).unwrap();
    let (borders, shores) = (portolan_mapmesh::borders(&shapes), portolan_mapmesh::shores(&shapes));
    // Load real terrain heights so braided Alpine beds (3.2x wider) are tested too!
    let hpath = format!("{}/../../godot/data/terrain/height.i16.zst", env!("CARGO_MANIFEST_DIR"));
    let mut hbytes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&hpath).unwrap())
        .unwrap()
        .read_to_end(&mut hbytes)
        .unwrap();
    let heights = portolan_mapmesh::HeightField::from_row_deltas(&hbytes, 16384, 8192, 0.5).unwrap();
    let tiles = portolan_mapmesh::build_rivers(&rivers, &borders, &shores, Some(&heights), &[], MAP_WIDTH, 1024.0);
    // At closest zoom (height 1.0, map_px ≈ 0.0006), no river triangle may invert/fold and no vertex's strip cap
    // (CUSTOM0.w) may clip inside its own water/bank/wood reach.
    let map_px = 0.0006f32;
    let mut folded = 0usize;
    let mut clipped = 0usize;
    for (_, m) in &tiles {
        let mut expanded = Vec::with_capacity(m.positions.len());
        for i in 0..m.positions.len() {
            let c0 = &m.custom[4 * i..4 * i + 4];
            let c1 = &m.custom1[4 * i..4 * i + 4];
            let c2 = &m.custom2[4 * i..4 * i + 4];
            let braid = ((c2[1] - 1.0) / 2.2).clamp(0.0, 1.0);
            let half_w = 0.5 * (0.1 + 0.12 * c0[2]) * c2[0] * c2[1] / map_px;
            let swing = c1[3] / map_px;
            let wood_pad = (5.5f32).max((1.05 + 0.55 * braid) * half_w);
            let raw_reach = half_w * (1.52 + 0.24 * braid) + 1.4 * swing + wood_pad + 2.0;
            if c0[3] < raw_reach * map_px {
                clipped += 1;
            }
            let reach = raw_reach.min(c0[3] / map_px);
            let p = m.positions[i];
            expanded.push([p[0] + c0[0] * reach * map_px, p[2] + c0[1] * reach * map_px]);
        }
        for t in m.indices.chunks(3) {
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let [a, b, c] = [expanded[i0], expanded[i1], expanded[i2]];
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            let tiny = |idx: usize| {
                let p = m.positions[idx];
                let c0 = &m.custom[4 * idx..4 * idx + 4];
                [p[0] + c0[0] * 1e-4, p[2] + c0[1] * 1e-4]
            };
            let [ta, tb, tc] = [tiny(i0), tiny(i1), tiny(i2)];
            let tarea = (tb[0] - ta[0]) * (tc[1] - ta[1]) - (tc[0] - ta[0]) * (tb[1] - ta[1]);
            if area * tarea < -1e-9 {
                folded += 1;
            }
        }
    }
    assert_eq!(folded, 0, "{folded} river triangles folded at closest zoom");
    assert_eq!(clipped, 0, "{clipped} river vertices clipped inside their close-zoom reach");
}

#[test]
fn the_arno_runs_by_florence_and_pisa_where_it_did_as_the_towns_see_it() {
    // As the towns see it (`river_bands`, the course as drawn): the Arno at the Ponte Vecchio (43.7679 N, row
    // 1545.25) south of Florence's seat (row 1545.135), and at the Ponte di Mezzo (43.7165 N, row 1546.68) south of
    // Pisa's (row 1546.58).
    let read = |name: &str| {
        let path = format!("{}/../../godot/data/map/{name}", env!("CARGO_MANIFEST_DIR"));
        let mut bytes = Vec::new();
        ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        bytes
    };
    let rivers = portolan_mapmesh::parse_rivers(&read("rivers.bin.zst")).unwrap();
    let mut shapes = portolan_mapmesh::parse(&read("shapes_max.bin.zst")).unwrap();
    portolan_mapmesh::smooth_borders(&mut shapes);
    let (borders, shores) = (portolan_mapmesh::borders(&shapes), portolan_mapmesh::shores(&shapes));
    let seats = [[4352.0, 1545.135], [4332.66, 1546.58]];
    let bands = portolan_mapmesh::river_bands(&rivers, &borders, &shores, None, &seats, MAP_WIDTH);
    for (x, true_row) in [(4352.07f32, 1545.25f32), (4332.69, 1546.68)] {
        let mut rows = Vec::new();
        for band in &bands {
            for k in 0..band.points.len().saturating_sub(1) {
                for j in 0..=20 {
                    let (p, _) = band.course(k, j as f32 / 20.0);
                    if (p[0] - x).abs() < 0.01 && (p[1] - true_row).abs() < 1.0 {
                        rows.push(p[1]);
                    }
                }
            }
        }
        assert!(!rows.is_empty(), "no river at {x}");
        for row in rows {
            assert!((row - true_row).abs() < 0.05, "the Arno at {x} runs at row {row}, not {true_row}");
        }
    }
}

#[test]
fn rivers_in_the_built_region_are_as_wide_as_in_life_at_its_one_scale() {
    // (P-62: within Italy, each river drawn K = 5 times as wide as it ran; outside, as before.) The Po at Cremona
    // some 350 metres, the Arno below Pisa some 110.
    let read = |name: &str| {
        let path = format!("{}/../../godot/data/map/{name}", env!("CARGO_MANIFEST_DIR"));
        let mut bytes = Vec::new();
        ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        bytes
    };
    let rivers = portolan_mapmesh::parse_rivers(&read("rivers.bin.zst")).unwrap();
    let mut shapes = portolan_mapmesh::parse(&read("shapes_max.bin.zst")).unwrap();
    portolan_mapmesh::smooth_borders(&mut shapes);
    let (borders, shores) = (portolan_mapmesh::borders(&shapes), portolan_mapmesh::shores(&shapes));
    let bands = portolan_mapmesh::river_bands(&rivers, &borders, &shores, None, &[], MAP_WIDTH);
    let project = |lon: f32, lat: f32| {
        let m = |d: f32| 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * d.to_radians()).tan().ln();
        [(lon + 180.0) / 360.0 * MAP_WIDTH, (m(84.0) - m(lat)) * MAP_WIDTH / std::f32::consts::TAU]
    };
    let half_at = |p: [f32; 2]| {
        let mut best = (f32::MAX, 0.0);
        for band in &bands {
            for (q, h) in band.points.iter().zip(&band.half) {
                let d = (q[0] - p[0]).hypot(q[1] - p[1]);
                if d < best.0 {
                    best = (d, *h);
                }
            }
        }
        assert!(best.0 < 0.5, "no river near {p:?}");
        best.1
    };
    for (lon, lat, metres) in [(10.012f32, 45.115f32, 350.0f32), (10.43, 43.72, 110.0)] {
        let per_px = 40_075_000.0 / MAP_WIDTH * lat.to_radians().cos();
        let width = 2.0 * half_at(project(lon, lat)) * per_px / 5.0;
        // (Its width swells and narrows along it, some 0.7 to 1.45 times.)
        assert!(
            (0.6 * metres..1.6 * metres).contains(&width),
            "{lon}, {lat}: {width} metres in life, not some {metres}"
        );
    }
}
