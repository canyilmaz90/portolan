//! Scratch: what rivers run near the look-audit towns, and how wide they are drawn. Not for the checks.

use std::io::Read;

const WIDTH: f32 = 8192.0;
const SCALE: f32 = WIDTH / (2.0 * std::f32::consts::PI);

fn miller(lat: f32) -> f32 {
    1.25 * (std::f32::consts::PI / 4.0 + 0.4 * lat.to_radians()).tan().ln()
}

fn project(lon: f32, lat: f32) -> [f32; 2] {
    let top = miller(84.0);
    [(lon + 180.0) * std::f32::consts::PI / 180.0 * SCALE, (top - miller(lat)) * SCALE]
}

#[test]
fn rivers_by_the_audit_towns() {
    let path = format!("{}/../../godot/data/map/rivers.bin.zst", env!("CARGO_MANIFEST_DIR"));
    let mut bytes = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(&path).unwrap())
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let rivers = portolan_mapmesh::parse_rivers(&bytes).unwrap();
    for (name, lon, lat) in [
        ("turin", 7.686, 45.070),
        ("po-at-casale", 8.45, 45.13),
        ("po-at-piacenza", 9.70, 45.05),
        ("po-at-cremona", 10.02, 45.13),
        ("adige-at-legnago", 11.31, 45.19),
        ("verona", 10.991, 45.438),
        ("rome", 12.48, 41.89),
        ("florence", 11.25, 43.77),
        ("milan", 9.19, 45.46),
        ("siena", 11.33, 43.32),
        ("gubbio", 12.58, 43.35),
        ("genoa", 8.93, 44.41),
        ("naples", 14.25, 40.84),
        ("bari", 16.87, 41.13),
        ("arno-at-pisa", 10.4, 43.72),
    ] {
        let at = project(lon, lat);
        let mut found: Vec<(f32, f32, f32)> = Vec::new(); // (distance, weight, length)
        for r in &rivers {
            let mut best = f32::MAX;
            let mut long = 0.0;
            for w in r.points.windows(2) {
                long += ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
                let d = ((w[0][0] - at[0]).powi(2) + (w[0][1] - at[1]).powi(2)).sqrt();
                best = best.min(d);
            }
            if best < 10.0 {
                found.push((best, r.weight, long));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        eprintln!("\n{name} ({lon}, {lat}):");
        for (d, w, long) in found.iter().take(14) {
            let half = 0.5 * (0.1 + 0.12 * w);
            eprintln!("  {d:5.2} px off, weight {w:4}, half {half:.3} px, length {long:7.1} px");
        }
    }
}
