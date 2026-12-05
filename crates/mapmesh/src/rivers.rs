//! Rivers: reading the rivers file (its format is described in scripts/map/export.ts) and building each river into a
//! strip two vertices wide, as the borders are, whose width the river shader sets from its stroke weight. Each river
//! is first smoothed into a curve through its points, so it turns as water does, not at corners. Where rivers meet
//! is found from the points they share: an end no other river passes through is a spring or a mouth.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::FRAC_PI_2;

use crate::build::{Mesh, Shore};
use crate::heights::HeightField;
use crate::water::{self, Mouths, Water};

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
    for river in &mut rivers {
        for point in &mut river.points {
            *point = corrected(*point);
        }
        pinned(&mut river.points);
        florence(&mut river.points);
    }
    Ok(rivers)
}

/// How far from the Ponte Vecchio (metres in life) Florence's Arno is drawn at the town's one scale (`city::K`, its
/// walls, bridges and embankments: `towns-1490.json`'s `laid`), and how far out it is back on its true course.
const FLORENCE_WALLED: f32 = 1500.0;
const FLORENCE_EASED: f32 = 11_000.0;

/// Florence's Arno, through the town as the town is drawn (`towns-1490.json`'s `laid`: its walls, bridges and
/// buildings at `city::K` times their true distance from the Ponte Vecchio, the same each way), so that its four
/// bridges and its embankments stand where they did on its banks: its centreline as OpenStreetMap surveys it (ODbL,
/// the file's `river`, from the Cascine to below San Niccolò) in for the line's points about the town, drawn K times
/// as far from the Ponte Vecchio (11.2531 E, 43.768 N) within `FLORENCE_WALLED` of it, and eased from there out onto
/// its true course by `FLORENCE_EASED` (each point along the way it lies from the bridge: P-58 pass 4, P-62).
fn florence(points: &mut Vec<[f32; 2]>) {
    use std::sync::OnceLock;
    /// The town's centre (lon, lat) and the Arno's surveyed centreline.
    type Laid = ([f32; 2], Vec<[f32; 2]>);
    static LAID: OnceLock<Option<Laid>> = OnceLock::new();
    let Some((centre, line)) = LAID.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(include_str!("../../../data/map/towns-1490.json")).ok()?;
        v["towns"].as_array()?.iter().find_map(|t| {
            let laid = &t["laid"];
            let c = laid["centre"].as_array()?;
            let c = [c[0].as_f64()? as f32, c[1].as_f64()? as f32];
            if (c[0] - 11.2531).abs() > 0.01 || (c[1] - 43.768).abs() > 0.01 {
                return None;
            }
            let line = laid["river"]
                .as_array()?
                .iter()
                .filter_map(|p| Some([p[0].as_f64()? as f32, p[1].as_f64()? as f32]))
                .collect::<Vec<_>>();
            Some((c, line))
        })
    }) else {
        return;
    };
    const WIDTH: f32 = 8192.0;
    let r = 40_075_000.0 / std::f32::consts::TAU;
    let top = 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * 84f32.to_radians()).tan().ln();
    let project = |[lon, lat]: [f32; 2]| {
        let y = 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * lat.to_radians()).tan().ln();
        [(lon + 180.0) / 360.0 * WIDTH, (top - y) * WIDTH / std::f32::consts::TAU]
    };
    let cos = centre[1].to_radians().cos();
    let metres_lon_lat =
        |[lon, lat]: [f32; 2]| [(lon - centre[0]).to_radians() * r * cos, (lat - centre[1]).to_radians() * r];
    let metres = |p: [f32; 2]| {
        let (lat, lon) = crate::city::miller_lat_lon(WIDTH as usize, p);
        metres_lon_lat([lon, lat])
    };
    let c = project(*centre);
    // Only the river that runs through the town.
    if !points.iter().any(|p| (p[0] - c[0]).hypot(p[1] - c[1]) < 1.5) {
        return;
    }
    let (west, east) =
        line.iter().map(|p| metres_lon_lat(*p)[0]).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    let about = |p: &[f32; 2]| {
        let m = metres(*p);
        m[0] >= west - 200.0 && m[0] <= east + 200.0 && m[1].abs() < 4000.0
    };
    let eastward = points[points.len() - 1][0] > points[0][0];
    let mut survey: Vec<[f32; 2]> = line.iter().map(|p| project(*p)).collect();
    if survey.first().map(|p| p[0]) > survey.last().map(|p| p[0]) {
        survey.reverse();
    }
    if !eastward {
        survey.reverse();
    }
    // The line's points about the town give way to the survey's, where the line crosses the town.
    let at = match points.iter().position(about) {
        Some(first) => {
            let last = points.iter().rposition(about).unwrap_or(first);
            points.drain(first..=last);
            first
        }
        None => match points.windows(2).position(|w| (w[0][0] - c[0]) * (w[1][0] - c[0]) <= 0.0) {
            Some(k) => k + 1,
            None => return,
        },
    };
    points.splice(at..at, survey);
    // Every 200 metres or so near the town, so that it eases smoothly.
    let per_px = 40_075_000.0 / WIDTH * cos;
    let step = 200.0 / per_px;
    let mut fine = Vec::with_capacity(points.len());
    for w in points.windows(2) {
        let near = (w[0][0] - c[0]).hypot(w[0][1] - c[1]) * per_px < 1.3 * FLORENCE_EASED;
        let n = if near { ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) / step).ceil().max(1.0) as usize } else { 1 };
        for k in 0..n {
            let t = k as f32 / n as f32;
            fine.push([w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t]);
        }
    }
    fine.extend(points.last());
    let k = crate::city::K;
    let slope = (FLORENCE_EASED - k * FLORENCE_WALLED) / (FLORENCE_EASED - FLORENCE_WALLED);
    for p in &mut fine {
        let m = metres(*p);
        let d = m[0].hypot(m[1]);
        if d >= FLORENCE_EASED || d < 1e-3 {
            continue;
        }
        let drawn = if d <= FLORENCE_WALLED { k * d } else { k * FLORENCE_WALLED + (d - FLORENCE_WALLED) * slope };
        let laid = [c[0] + m[0] * drawn / d / per_px, c[1] - m[1] * drawn / d / per_px];
        // (Laid as the town's survey is, the same each way; on the map's own projection again toward its end.)
        let t = ((d - (FLORENCE_EASED - 3000.0)) / 3000.0).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        *p = [laid[0] + (p[0] - laid[0]) * t, laid[1] + (p[1] - laid[1]) * t];
    }
    *points = fine;
}

/// Where Natural Earth's line of a river runs on the wrong side of a great town's heart, and how far it must move
/// (map pixels, a pixel being some 3.5 km): the centre of the stretch, its shift, how far the shift holds whole, and
/// how far out it has died away. Each is the true course at the town against the line as the file has it:
/// - Florence: the Arno runs 0.33 px (some 1.1 km) south of where the line has it, measured at the Ponte Vecchio
///   (11.2531 E, 43.7679 N), so that the Baptistery, the Duomo and the Signoria stand on its north bank (the Oltrarno,
///   Santo Spirito and the Pitti across it), as the Carta della Catena (c. 1470-1490) shows it; the line ran through
///   the seat, putting the town's heart on the south bank.
/// - Turin: the Po runs some 2.3 km east of where the line has it (at 7.703 E, 45.07 N), so that the Roman square and
///   the cathedral stand on its west bank, the Borgo Po across; the line ran west of the seat.
///
/// - Pisa: the Arno runs 0.1 px (some 350 m) south of where the line has it, measured at the Ponte di Mezzo (10.4015
///   E, 43.7165 N), so that the Duomo's square and Borgo Stretto stand north of it and Kinzica south; the line ran
///   through the seat.
///
/// About each, the river's own bends (`bent`) and its meanders are calmed (`meander_free`): they swung the Arno back
/// over Florence's and Pisa's seats.
///
/// (Pavia's, Verona's, Piacenza's and Rome's rivers were measured against their towns and stand right.)
///
/// Every point of every river moves by the same function of where it is, so rivers that meet still meet.
const COURSES: [([f32; 2], [f32; 2], f32, f32); 3] = [
    ([4352.0, 1544.95], [0.0, 0.33], 2.2, 3.8),
    ([4271.0, 1508.8], [0.65, 0.0], 1.2, 3.0),
    ([4332.69, 1546.68], [0.0, 0.1], 1.0, 2.4),
];

/// Stretches of river whose true course through a town is drawn point by point (map pixels, west to east), where
/// Natural Earth's few points put a corner in the wrong place: the line's points from `from` to `to` (in x, within
/// 0.6 px of the course) give way to these.
/// - Pisa: Natural Earth's Arno turned 23 degrees at a point between the Cittadella and the Ponte di Mezzo and ran
///   east-west past it, where the Arno runs through the town in one gentle line from the Cittadella to the Fortezza
///   (east-south-east, some 16 degrees: the Ponte a Mare by the Cittadella at 10.389 E, 43.719 N, the Ponte di Mezzo
///   at 10.402 E, 43.716 N, the Ponte della Spina by the Fortezza at 10.409 E, 43.715 N, `towns-1490.json`), turning
///   toward the sea at the Cittadella; the town's bridges, square to its course, stood askew to one another and to
///   the river as it was seen (P-58).
///
/// (Florence's Arno is laid as the town is: `florence`.)
const PINS: [(f32, f32, &[[f32; 2]]); 1] = [(
    4331.0,
    4333.40,
    &[
        [4331.66, 1546.72],
        [4331.92, 1546.55],
        [4332.13, 1546.54],
        [4332.32, 1546.60],
        [4332.61, 1546.68],
        [4332.76, 1546.73],
        [4333.05, 1546.81],
    ],
)];

/// `points` with each of `PINS` laid in, in the river's own order.
fn pinned(points: &mut Vec<[f32; 2]>) {
    for (from, to, pin) in PINS {
        let near = |p: &[f32; 2]| {
            p[0] > from
                && p[0] < to
                && pin.windows(2).any(|w| {
                    let t = ((p[0] - w[0][0]) / (w[1][0] - w[0][0])).clamp(0.0, 1.0);
                    (p[1] - (w[0][1] + t * (w[1][1] - w[0][1]))).abs() < 0.6
                })
        };
        let Some(first) = points.iter().position(near) else { continue };
        let last = points.iter().rposition(near).unwrap_or(first);
        if points[first + 1..last].iter().any(|p| !near(p)) {
            continue;
        }
        let eastward = points.len() < 2 || points[points.len() - 1][0] > points[0][0];
        let mut laid: Vec<[f32; 2]> = pin.to_vec();
        if !eastward {
            laid.reverse();
        }
        points.splice(first..=last, laid);
    }
}

/// How free a river is to stray from its points at `point`: not at all where its true course was measured at a great
/// town (`COURSES`, within the stretch the shift holds whole). Its own bends (`bent`), its meanders, its relaxing
/// toward its sparse neighbouring points (`relax`) and a county's border near it (`Borders::follow`) carried the Arno
/// back over Florence's seat, putting the Duomo on the Oltrarno's bank. Through Florence the Arno runs in one long
/// gentle bend (the Carta della Catena, Bonsignori's plan of 1584), as embanked rivers run through towns.
fn meander_free(point: [f32; 2]) -> f32 {
    let mut free: f32 = 1.0;
    for (center, _, whole, out) in COURSES {
        let d = ((point[0] - center[0]).powi(2) + (point[1] - center[1]).powi(2)).sqrt();
        free = free.min(smoothstep(whole, out, d));
    }
    free
}

fn corrected(point: [f32; 2]) -> [f32; 2] {
    let mut at = point;
    for (center, shift, whole, out) in COURSES {
        let d = ((point[0] - center[0]).powi(2) + (point[1] - center[1]).powi(2)).sqrt();
        let t = ((out - d) / (out - whole)).clamp(0.0, 1.0);
        let weight = t * t * (3.0 - 2.0 * t);
        at = [at[0] + shift[0] * weight, at[1] + shift[1] * weight];
    }
    at
}

/// Each tile's rivers as strips, keyed by the tile of each river's first point, as `build` keys lines. Rivers that run
/// on one into the next (Natural Earth cuts a river where its weight changes) are drawn as one, so its course has no
/// seams. Per vertex, `custom`: the push direction, the stroke weight (eased from one stretch's to the next, and
/// toward a river it joins or that joins it), 0; `custom1`: how far along it is from the river's first point and from
/// its last, in map pixels, with `JOINED` added at an end that joins another river; how many meanders along it is; and
/// how far its meanders swing, in map pixels (none where rivers meet, so they meet still). Rivers are first cut to the
/// land as the map draws it (`shores`, `water::cut`: no river runs on into the sea, across a lake or past one), and a
/// free end that stops short of the water is drawn on to its shore. An end at the water is a mouth: `MOUTH` is added
/// to its distance, and the river runs on `RUN_IN` past it into the water, turning toward it, where the distance is
/// negative (the shader opens the river into the water there, as one piece with it). Any other free end is a spring.
///
/// `custom2`, per vertex: how its width varies along it (about 0.7 to 1.4), how many times wider than its water its
/// gravel bed is (1 where it runs in one channel), how much it wanders among islands (0 to 1), and how sharply its
/// course bends (1 / its radius in map pixels, positive toward the first side): what the ground (`heights`, read for
/// how steeply each river falls: `beds`) makes of it, but within a town (`towns`: the towns drawn as towns, map pixels) a
/// river runs between banks, in one channel. Without heights every river runs in one channel. `custom3`: how
/// many of its bed's widths along it is (so the bars and threads drawn along it keep their size as it widens), how
/// braided it would be but for the towns (its water as clear), and two zeros.
pub fn build_rivers(
    rivers: &[River],
    borders: &[Vec<[f32; 2]>],
    shores: &[Shore],
    heights: Option<&HeightField>,
    towns: &[[f32; 2]],
    map_width: f32,
    tile_size: f32,
) -> Vec<(usize, Mesh)> {
    // Where Natural Earth's line is too coarse, a long straight stretch is given bends first (`bent`).
    let rivers: Vec<River> = rivers.iter().map(|r| River { weight: r.weight, points: bent(&r.points) }).collect();
    strips(&rivers, borders, shores, (heights, towns), map_width, tile_size, &mut Vec::new())
}

/// Where the rivers run as they are drawn (`build_rivers`), for what stands on the land to keep off them: each one's
/// course and, at each point of it, how far its water may reach from it (half its width, its banks' wandering and
/// its meanders' swing), in map pixels.
pub struct RiverBand {
    pub points: Vec<[f32; 2]>,
    pub reach: Vec<f32>,
    /// At each point: the strip's push toward its first side (river.gdshader's positive `across`), the meanders' phase
    /// and swing (map pixels, straightening at a mouth), and the water's half width (map pixels): where the river's
    /// course runs as it is drawn (`course`).
    pub push: Vec<[f32; 2]>,
    pub phase: Vec<f32>,
    pub swing: Vec<f32>,
    pub half: Vec<f32>,
}

impl RiverBand {
    /// The river's course as it is drawn, between its points `k` and `k + 1` at `f` (0 to 1) along: there, and its
    /// water's half width. The meanders as river.gdshader swings them, close up; not its finer wandering.
    pub fn course(&self, k: usize, f: f32) -> ([f32; 2], f32) {
        let mix = |a: f32, b: f32| a + (b - a) * f;
        let (a, b) = (self.points[k], self.points[k + 1]);
        let (pa, pb) = (self.push[k], self.push[k + 1]);
        let off = mix(self.swing[k], self.swing[k + 1]) * meander(mix(self.phase[k], self.phase[k + 1]));
        let push = [mix(pa[0], pb[0]), mix(pa[1], pb[1])];
        ([mix(a[0], b[0]) + push[0] * off, mix(a[1], b[1]) + push[1] * off], mix(self.half[k], self.half[k + 1]))
    }
}

/// river.gdshader's `hash`: a number from 0 to 1 for each integer.
fn hash1(i: i32) -> f32 {
    let mut h = (i as u32).wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    ((h >> 22) ^ h) as f32 / 4_294_967_295.0
}

/// river.gdshader's `noise1`: smooth noise from -1 to 1, a value at each integer.
fn noise1(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let (a, b) = (hash1(i as i32), hash1(i as i32 + 1));
    2.0 * (a + (b - a) * (f * f * f * (f * (f * 6.0 - 15.0) + 10.0))) - 1.0
}

/// river.gdshader's `meander`: where the meanders put the course at phase `p`, in swings.
fn meander(p: f32) -> f32 {
    let size = smoothstep(-0.55, 0.45, noise1(p * 0.21 + 11.0)) * (0.75 + 0.35 * noise1(p * 0.9 + 5.0));
    let turn = std::f32::consts::TAU * (p - p.floor() + 0.3 * noise1(p * 0.5));
    size * (turn.sin() + 0.22 * (2.0 * turn + 1.2).sin())
}

/// The rivers' bands, as `build_rivers` draws them.
pub fn river_bands(
    rivers: &[River],
    borders: &[Vec<[f32; 2]>],
    shores: &[Shore],
    heights: Option<&HeightField>,
    towns: &[[f32; 2]],
    map_width: f32,
) -> Vec<RiverBand> {
    let rivers: Vec<River> = rivers.iter().map(|r| River { weight: r.weight, points: bent(&r.points) }).collect();
    let mut bands = Vec::new();
    strips(&rivers, borders, shores, (heights, towns), map_width, 512.0, &mut bands);
    bands
}

/// A river's width in map pixels: at least LEAST_WIDTH, and WIDTH_PER_WEIGHT more per unit of its weight (as
/// river.gdshader's `least_width` and `width_per_weight` draw it); its banks wander up to BANKS of its half width.
const LEAST_WIDTH: f32 = 0.1;
const WIDTH_PER_WEIGHT: f32 = 0.12;
const BANKS: f32 = 1.3;

/// Each river of the built region (`built`, Italy) as wide as it ran about 1490, in metres, at points on its course
/// (lon, lat, on Natural Earth's line): drawn `city::K` times as wide there (P-62's one scale), eased between them.
/// - The Po: some 120 metres at Turin, growing to 300 to 400 in its middle and lower course, where its low-water
///   channel ran between wide sandbanks (Autorità di bacino del fiume Po, the channel's widths along the middle Po;
///   Piacenza's and Cremona's bridges of boats, some 300 to 400 metres long in the 15th and 16th centuries).
/// - The Arno: some 90 metres at Florence (the Ponte Vecchio of 1345 spans it in three arches, 95 metres from bank to
///   bank; the Carraia and Santa Trinita alike), a little more at Pisa (the Ponte di Mezzo), half that above Arezzo.
/// - The Tiber: some 90 metres at Rome (Ponte Sisto of 1475, four arches, some 100 metres from bank to bank), less
///   upstream.
/// - The Adige: some 90 metres at Verona (Ponte Pietra, 95 metres from bank to bank), 70 at Trento.
/// - The Ticino: some 150 metres at Pavia (the Ponte Coperto of 1351-1354 crossed it on seven arches).
/// - The lesser rivers by their order: the Tanaro and the Piave some 80 (the Piave's water within its kilometre of
///   gravel), the Volturno 60, the Oglio and the Reno 50, the Mincio 40; a river not listed by its weight on Natural
///   Earth's line, from some 25 metres (a brook) to 80.
const TRUE_WIDTHS: [([f32; 2], f32); 26] = [
    ([7.673, 45.081], 120.0),
    ([8.453, 45.151], 180.0),
    ([9.691, 45.074], 300.0),
    ([10.012, 45.115], 350.0),
    ([10.413, 44.985], 380.0),
    ([10.750, 45.052], 380.0),
    ([11.455, 44.938], 400.0),
    ([12.088, 44.991], 400.0),
    ([11.255, 43.779], 90.0),
    ([10.943, 43.737], 100.0),
    ([10.400, 43.720], 110.0),
    ([11.816, 43.498], 50.0),
    ([12.467, 41.898], 90.0),
    ([12.386, 42.467], 70.0),
    ([12.434, 43.071], 40.0),
    ([11.003, 45.439], 90.0),
    ([11.118, 46.070], 70.0),
    ([11.317, 45.201], 100.0),
    ([9.157, 45.183], 150.0),
    ([8.683, 45.648], 100.0),
    ([10.223, 45.232], 50.0),
    ([10.749, 45.169], 40.0),
    ([11.278, 44.439], 50.0),
    ([12.375, 45.763], 80.0),
    ([14.100, 41.107], 60.0),
    ([8.590, 44.921], 80.0),
];
/// How near a river's course (map pixels) a point of `TRUE_WIDTHS` must lie to be its own.
const TRUE_NEAR: f32 = 1.0;

/// A river of `weight` not listed in `TRUE_WIDTHS`: its width in life by its order (metres).
fn unlisted_metres(weight: f32) -> f32 {
    (25.0 + 220.0 * (weight - 0.15)).clamp(20.0, 80.0)
}

/// At each point of `path`: how wide it ran in life if `TRUE_WIDTHS` gives it (metres), how much the built region's
/// one scale holds there (`built::share`), and the metres a map pixel spans there.
fn true_widths(path: &[[f32; 2]], map_width: f32) -> Vec<(Option<f32>, f32, f32)> {
    let near = |c: [f32; 2]| {
        path.windows(2)
            .map(|w| {
                let (d, l) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
                let t = if l > 1e-9 {
                    (((c[0] - w[0][0]) * d[0] + (c[1] - w[0][1]) * d[1]) / (l * l)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (c[0] - w[0][0] - t * d[0]).hypot(c[1] - w[0][1] - t * d[1])
            })
            .fold(f32::MAX, f32::min)
    };
    let project = |[lon, lat]: [f32; 2]| {
        let top = 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * 84f32.to_radians()).tan().ln();
        let y = 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * lat.to_radians()).tan().ln();
        [(lon + 180.0) / 360.0 * map_width, (top - y) * map_width / std::f32::consts::TAU]
    };
    let own: Vec<([f32; 2], f32)> =
        TRUE_WIDTHS.iter().map(|(at, m)| (project(*at), *m)).filter(|(at, _)| near(*at) < TRUE_NEAR).collect();
    path.iter()
        .map(|p| {
            let (lat, lon) = crate::city::miller_lat_lon(map_width as usize, *p);
            let share = crate::built::share(lon, lat);
            let per_px = 40_075_000.0 / map_width * lat.to_radians().cos();
            if share <= 0.0 {
                return (None, 0.0, per_px);
            }
            let metres = if own.is_empty() {
                None
            } else {
                // The two nearest points of its own, weighed by how near.
                let mut by: Vec<(f32, f32)> =
                    own.iter().map(|(at, m)| ((at[0] - p[0]).hypot(at[1] - p[1]).max(1e-3), *m)).collect();
                by.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (sum, w) = by.iter().take(2).fold((0.0, 0.0), |(s, w), (d, m)| (s + m / d, w + 1.0 / d));
                Some(sum / w)
            };
            (metres, share, per_px)
        })
        .collect()
}

/// `build_rivers`, of rivers drawn as their points have them; each one's band into `bands`.
/// `ground`: the terrain's heights, if known, and the towns (`build_rivers`).
fn strips(
    rivers: &[River],
    borders: &[Vec<[f32; 2]>],
    shores: &[Shore],
    (heights, towns): (Option<&HeightField>, &[[f32; 2]]),
    map_width: f32,
    tile_size: f32,
    bands: &mut Vec<RiverBand>,
) -> Vec<(usize, Mesh)> {
    let borders = Borders::new(borders);
    let towns = Towns::new(towns);
    let water = Water::new(shores);
    let (rivers, mouths): (Vec<River>, Vec<Mouths>) =
        water::cut(rivers, &water).into_iter().map(|cut| (cut.river, cut.mouths)).unzip();
    let rivers = rivers.as_slice();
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
        if mouths[index][1].is_some() {
            return None;
        }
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
    // Each chain's points, relaxed (its ends kept), then drawn on to the borders it runs along (`points`; `at` gives
    // where each relaxed point went in it), and where along it one river runs into the next: as a share of its length,
    // with the weights before and after.
    struct Course {
        chain: Vec<usize>,
        relaxed: Vec<[f32; 2]>,
        points: Vec<[f32; 2]>,
        at: Vec<usize>,
        joins: Vec<(f32, f32, f32)>,
    }
    let mut courses: Vec<Course> = Vec::new();
    // Where the relaxing and the borders moved the points other rivers meet, so they meet it there still.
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
        let (followed, at) = borders.follow(&relaxed);
        for i in 1..points.len().saturating_sub(1) {
            if through.get(&key(points[i])).is_some_and(|&n| n > 1) {
                moved.insert(key(points[i]), followed[at[i]]);
            }
        }
        courses.push(Course { chain, relaxed, points: followed, at, joins });
    }
    // Where an end meets another river is found on the rivers as relaxed, then put where that stretch went: the
    // stretch of the course as drawn, how far along it, and the point.
    let segments = Segments::new(courses.iter().map(|c| c.relaxed.as_slice()));
    let drawn = |m: Meeting| {
        let course = &courses[m.course];
        let (a, b) = (course.at[m.stretch], course.at[m.stretch + 1]);
        let along: f32 = course.points[a..=b].windows(2).map(|w| gap(w[0], w[1])).sum();
        let mut left = m.t * along;
        for j in a..b {
            let (p, q) = (course.points[j], course.points[j + 1]);
            let d = gap(p, q);
            if left <= d || j + 1 == b {
                let t = if d > 0.0 { (left / d).clamp(0.0, 1.0) } else { 0.0 };
                return (j, t, [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
            left -= d;
        }
        (a, 0.0, course.points[a])
    };

    // Each course's ends: an end at another river's point stays on it where the relaxing moved it; an end shared with
    // no other river's point may still lie on another river between its points: there it joins, drawn on to the river
    // it meets, which gains a point there (so its meanders calm there). Ends that meet no river are free: mouths
    // (which way their water lies), and springs.
    struct Ends {
        points: Vec<[f32; 2]>,
        free_start: bool,
        free_end: bool,
        mouth_start: Option<[f32; 2]>,
        mouth_end: Option<[f32; 2]>,
        // Points put on before the course's own (1 where its start was drawn on to a river).
        shift: usize,
    }
    let mut ends: Vec<Ends> = Vec::with_capacity(courses.len());
    let mut met: Vec<Vec<(usize, f32, [f32; 2])>> = vec![Vec::new(); courses.len()];
    for (index, course) in courses.iter().enumerate() {
        let (first, last) =
            (rivers[course.chain[0]].points[0], *rivers[*course.chain.last().unwrap()].points.last().unwrap());
        let mut points = course.points.clone();
        if let Some(&p) = moved.get(&key(first)) {
            points[0] = p;
        }
        if let Some(&p) = moved.get(&key(last)) {
            *points.last_mut().unwrap() = p;
        }
        let meets =
            |end: [f32; 2]| (through.get(&key(end)) == Some(&1)).then(|| segments.nearest(end, index)).flatten();
        let (mouth_start, mouth_end) = (mouths[course.chain[0]][0], mouths[*course.chain.last().unwrap()][1]);
        let start_meets = if mouth_start.is_some() { None } else { meets(first) };
        let end_meets = if mouth_end.is_some() { None } else { meets(last) };
        let free_start = mouth_start.is_some() || (through.get(&key(first)) == Some(&1) && start_meets.is_none());
        let free_end = mouth_end.is_some() || (through.get(&key(last)) == Some(&1) && end_meets.is_none());
        if let Some(m) = start_meets {
            let (stretch, t, q) = drawn(m);
            points.insert(0, q);
            met[m.course].push((stretch, t, q));
        }
        if let Some(m) = end_meets {
            let (stretch, t, q) = drawn(m);
            points.push(q);
            met[m.course].push((stretch, t, q));
        }
        let shift = usize::from(start_meets.is_some());
        ends.push(Ends { points, free_start, free_end, mouth_start, mouth_end, shift });
    }
    // The points where a tributary was drawn on, put into the river it meets, last first so the stretches' numbers
    // hold.
    for (index, mut at) in met.into_iter().enumerate() {
        at.sort_by(|a, b| (b.0, b.1).partial_cmp(&(a.0, a.1)).unwrap_or(std::cmp::Ordering::Equal));
        let shift = ends[index].shift;
        for (stretch, _, q) in at {
            let points = &mut ends[index].points;
            let i = stretch + 1 + shift;
            if points[i - 1] != q && points[i] != q {
                points.insert(i, q);
            }
        }
    }
    // A free end that stops short of the water (Natural Earth's shore lay elsewhere) is drawn on to it, unless the
    // water lies back the way the river came: a mouth. A lake ahead is reached from further off (a long narrow lake
    // is shorter on the map than it is, and its river ends where its true shore lay).
    let to_shore = |end: [f32; 2], inner: [f32; 2]| {
        let ahead = |reach: f32, lakes: bool, turn: f32| {
            let near = water.nearest(end, reach, lakes)?;
            let q = near.point;
            let (out, to) = ([end[0] - inner[0], end[1] - inner[1]], [q[0] - end[0], q[1] - end[1]]);
            let lengths = ((out[0] * out[0] + out[1] * out[1]) * (to[0] * to[0] + to[1] * to[1])).sqrt();
            (near.distance > 0.02 && out[0] * to[0] + out[1] * to[1] >= turn * lengths).then_some(near)
        };
        ahead(SHORE_REACH, false, SHORE_TURN).or_else(|| ahead(LAKE_REACH, true, LAKE_TURN))
    };
    for end in &mut ends {
        let n = end.points.len();
        if n < 2 {
            continue;
        }
        if end.free_end
            && end.mouth_end.is_none()
            && let Some(near) = to_shore(end.points[n - 1], end.points[n - 2])
        {
            end.points.push(near.point);
            end.mouth_end = Some(near.inward);
        }
        if end.free_start
            && end.mouth_start.is_none()
            && let Some(near) = to_shore(end.points[0], end.points[1])
        {
            end.points.insert(0, near.point);
            end.mouth_start = Some(near.inward);
        }
    }
    // Where rivers meet: every end that isn't free.
    let mut meetings: HashMap<(i64, i64), Vec<[f32; 2]>> = HashMap::new();
    let cell = |p: [f32; 2]| ((p[0] / MEETING_CELL).floor() as i64, (p[1] / MEETING_CELL).floor() as i64);
    for end in &ends {
        let (Some(&a), Some(&b)) = (end.points.first(), end.points.last()) else { continue };
        if !end.free_start {
            meetings.entry(cell(a)).or_default().push(a);
        }
        if !end.free_end {
            meetings.entry(cell(b)).or_default().push(b);
        }
    }
    let nearest_meeting = |p: [f32; 2]| {
        let (cx, cy) = cell(p);
        let mut best = f32::INFINITY;
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for q in meetings.get(&(x, y)).into_iter().flatten() {
                    best = best.min(gap(p, *q));
                }
            }
        }
        best
    };

    let heaviest = |at: Option<&Vec<usize>>| at.and_then(|v| v.iter().map(|&i| rivers[i].weight).reduce(f32::max));
    let mut tiles: BTreeMap<usize, Mesh> = BTreeMap::new();
    for (index, course) in courses.iter().enumerate() {
        let chain = &course.chain;
        let (head, tail) = (chain[0], *chain.last().unwrap());
        let (first, last) = (rivers[head].points[0], *rivers[tail].points.last().unwrap());
        if first == last {
            continue;
        }
        let Ends { points, free_start, free_end, mouth_start, mouth_end, .. } = &ends[index];
        let (free_start, free_end) = (*free_start, *free_end);
        // The weight eases toward a river this one joins or that joins it.
        let (weight_in, weight_out) = (rivers[head].weight, rivers[tail].weight);
        let upstream = if free_start { None } else { heaviest(ending.get(&key(first))).map(|w| 0.5 * (w + weight_in)) };
        let downstream =
            if free_end { None } else { heaviest(starting.get(&key(last))).map(|w| 0.5 * (w + weight_out)) };

        let pinned = |p: [f32; 2]| nearest_meeting(p) < 0.05;
        let cleaned = clean_short(points, MIN_GAP, pinned);
        let rounded = round_corners(&cleaned, pinned);
        let mut path = smooth(&rounded, STEP);
        path.dedup();
        unkink(&mut path);
        path = clean_short(&path, 0.5 * MIN_GAP, pinned);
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
        // A mouth runs on into its water in short pieces, turning from the way the river came toward the way the
        // water lies (the shader opens it along them).
        let run_in = |from: [f32; 2], before: [f32; 2], inward: [f32; 2], k: usize| {
            let length = gap(before, from).max(1e-6);
            let came = [(from[0] - before[0]) / length, (from[1] - before[1]) / length];
            let t = k as f32 / RUN_IN_PIECES as f32;
            // Halfway between the two, on a curve from the one to the other.
            let turn = 0.5 * t;
            let d = [came[0] + turn * (inward[0] - came[0]), came[1] + turn * (inward[1] - came[1])];
            let norm = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
            let step = RUN_IN / RUN_IN_PIECES as f32;
            [step * d[0] / norm, step * d[1] / norm]
        };
        if let Some(inward) = *mouth_start {
            let (mut from, before) = (path[0], path[1]);
            for k in 1..=RUN_IN_PIECES {
                let step = run_in(path[0], before, inward, k);
                from = [from[0] + step[0], from[1] + step[1]];
                path.insert(0, from);
                along.insert(0, -RUN_IN * k as f32 / RUN_IN_PIECES as f32);
            }
        }
        if let Some(inward) = *mouth_end {
            let n = path.len();
            let (mut from, before, end) = (path[n - 1], path[n - 2], path[n - 1]);
            for k in 1..=RUN_IN_PIECES {
                let step = run_in(end, before, inward, k);
                from = [from[0] + step[0], from[1] + step[1]];
                path.push(from);
                along.push(length + RUN_IN * k as f32 / RUN_IN_PIECES as f32);
            }
        }

        let n = path.len();
        let seg_len: Vec<f32> = path.windows(2).map(|w| gap(w[0], w[1]).max(1e-6)).collect();
        // Within the built region, as wide as it ran in life times K (P-62).
        let in_life = true_widths(&path, map_width);
        let seg_dir: Vec<[f32; 2]> =
            path.windows(2).zip(&seg_len).map(|(w, &l)| [(w[1][0] - w[0][0]) / l, (w[1][1] - w[0][1]) / l]).collect();
        let seg_norm: Vec<[f32; 2]> = seg_dir.iter().map(|&d| [-d[1], d[0]]).collect();
        let ref_push: Vec<[f32; 2]> = (0..n)
            .map(|k| {
                if k == 0 {
                    seg_norm[0]
                } else if k + 1 == n {
                    seg_norm[n - 2]
                } else {
                    miter_capped(seg_norm[k - 1], seg_norm[k])
                }
            })
            .collect();
        let turns: Vec<f32> = (0..n)
            .map(|k| {
                if k == 0 || k + 1 == n {
                    0.0
                } else {
                    let (u, v) = (seg_dir[k - 1], seg_dir[k]);
                    (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1])
                }
            })
            .collect();

        let inner = folds(&path);
        let ease = EASE.min(0.5 * length);
        // What the ground makes of it (`beds`), and how sharply it bends at each point (`bends`), smoothed along the
        // course so point bars and deep channels swell and taper cleanly into each bend.
        let Beds { braid: braids, wander: wanders, stony, free } = beds(&path, &along, heights, &towns);
        let raw_bends = bends(&path, &along);
        let mut signed_bends: Vec<f32> = (0..n)
            .map(|k| {
                let push = ref_push[k];
                raw_bends[k]
                    .map_or(0.0, |(toward, curvature)| curvature * (toward[0] * push[0] + toward[1] * push[1]).signum())
            })
            .collect();
        if signed_bends.len() >= 3 {
            signed_bends[0] = signed_bends[1];
            let last = signed_bends.len() - 1;
            signed_bends[last] = signed_bends[last - 1];
        }
        let smooth_bends = smooth_along(&signed_bends, &along, 0.35);
        let seed = (index as f32 * 0.754_877_7).fract() * 512.0;
        let mut vary_phase = 0.0;
        let mut bed_phase = 0.0;
        let mut last_half: Option<(f32, f32)> = None;
        // Each river's meanders start at a phase of their own.
        let mut phase = (index as f32 * 0.618_034).fract() * 64.0;
        let mut last: Option<(f32, f32)> = None;

        // First compute every station's river attributes and its maximum close-zoom reach so we know exactly which
        // bends must split into non-folding rectangles + outside fans (zero folded or inverted triangles at any zoom).
        struct Station {
            weight: f32,
            from_start: f32,
            from_end: f32,
            phase: f32,
            swing: f32,
            mouth: f32,
            vary: f32,
            bed: f32,
            wander: f32,
            bend: f32,
            bed_phase: f32,
            stony: f32,
            free: f32,
            half: f32,
            reach_max: f32,
        }
        let mut stations = Vec::with_capacity(n);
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
            let from_start = if mouth_start.is_some() {
                s + MOUTH
            } else if free_start {
                s
            } else {
                s + JOINED
            };
            let from_end = if mouth_end.is_some() {
                e + MOUTH
            } else if free_end {
                e
            } else {
                e + JOINED
            };
            // Meanders some widths apart, swinging less where rivers meet and none at the meeting.
            let wavelength = (MEANDER * weight).min(MOST_MEANDER);
            if let Some((s0, w0)) = last {
                phase += (s - s0) / (0.5 * (w0 + wavelength));
            }
            last = Some((s, wavelength));
            // Calm where rivers meet, and along a border (the river lies on it).
            let (before, after) = (path[k.saturating_sub(1)], path[(k + 1).min(n - 1)]);
            let on_border = borders.distance(path[k], [after[0] - before[0], after[1] - before[1]]);
            let calm = smoothstep(0.25 * wavelength, 1.25 * wavelength, nearest_meeting(path[k]))
                * smoothstep(0.1, 0.8, on_border);
            // Never more than half the bends' radius about it: a meander swung into a tight bend runs off its strip.
            let tightest = (k.saturating_sub(FOLD_REACH)..=(k + FOLD_REACH).min(n - 1))
                .filter_map(|j| inner[j].map(|(_, radius)| radius))
                .fold(f32::INFINITY, f32::min);
            let mouth =
                (if mouth_start.is_some() { s } else { JOINED }).min(if mouth_end.is_some() { e } else { JOINED });
            // Its bed: braided where the ground makes it so, settling into one channel toward its mouth; its width
            // swelling and narrowing along it, some widths apart (more in a braided bed, which runs between wide
            // reaches and narrow nodes), but the same as the river it meets where they meet, and at its mouth.
            let open = smoothstep(0.5, 3.0, mouth);
            let braid = braids[k] * open;
            let width = LEAST_WIDTH + WIDTH_PER_WEIGHT * weight;
            if k > 0 {
                vary_phase += (s - along[k - 1]) / (VARY_WAVE * width);
            }
            // Even through a town a river varies gently in width (its `RiverBand` tells the town the same width), while
            // swelling more freely in the open country and on bends where point bars form.
            let urban_vary = 0.55 + 0.45 * free[k];
            let settle = smoothstep(0.1, 1.0, nearest_meeting(path[k])) * open;
            let wave = 0.65 * noise1(vary_phase + seed) + 0.35 * noise1(2.2 * vary_phase + seed + 40.0);
            let bend = smooth_bends[k];
            let bend_swell = 0.18 * smoothstep(0.12, 0.65, bend.abs()) * settle * urban_vary;
            let (listed, share, per_px) = in_life[k];
            let own = 1.0
                + (listed.unwrap_or_else(|| unlisted_metres(weight)) * crate::city::K / per_px / width - 1.0) * share;
            let vary =
                (1.0 + (VARY + VARY_BRAIDED * braid) * wave * settle * urban_vary + bend_swell).clamp(0.72, 1.45) * own;
            let bed = 1.0 + BED * braid;
            // A braided river runs straight down its bed: its threads wander, not its course.
            let swing =
                (SWING * wavelength).min(MOST_SWING).min(0.5 * tightest) * calm * (1.0 - braid) * meander_free(path[k]);
            let half = 0.5 * width * vary * bed;
            if let Some((s0, h0)) = last_half {
                bed_phase += (s - s0) / (h0 + half);
            }
            last_half = Some((s, half));
            // Mouth funnels widen up to 4x; include that in the close-zoom reach bound.
            let mouth_open = if mouth < 6.0 * 2.0 * half {
                let toward_m = 1.0 - (mouth / (12.0 * half).max(1e-4)).clamp(0.0, 1.0);
                1.0 + toward_m * toward_m + 3.0 * (-mouth / RUN_IN).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let h_full = half * mouth_open;
            let reach_max = h_full * (2.6 + 0.85 * braid) + 1.4 * swing;
            stations.push(Station {
                weight,
                from_start,
                from_end,
                phase,
                swing,
                mouth,
                vary,
                bed,
                wander: wanders[k] * open,
                bend,
                bed_phase,
                stony: stony[k],
                free: free[k],
                half,
                reach_max,
            });
        }

        // Split any bend where a shared miter could fold or pinch at close zoom into exact perpendicular rectangles
        // with an outside round fan (bands.rs's geometry, resolved by two-pass depth in river.gdshader).
        let mut split = vec![false; n];
        for k in 1..n.saturating_sub(1) {
            let theta = turns[k].abs();
            if theta >= GENTLE_TURN {
                split[k] = true;
            }
        }
        // Verify every segment between shared miters stays strictly unfolded at close-zoom reach; split only where
        // an inner miter edge would actually cross or pinch.
        for _ in 0..3 {
            let mut changed = false;
            for k in 0..n - 1 {
                let p0 = if split[k] { seg_norm[k] } else { ref_push[k] };
                let p1 = if split[k + 1] { seg_norm[k] } else { ref_push[k + 1] };
                let d = seg_dir[k];
                let r = 1.03 * stations[k].reach_max.max(stations[k + 1].reach_max);
                let dot_plus = (p1[0] - p0[0]) * d[0] + (p1[1] - p0[1]) * d[1];
                let dot_minus = -dot_plus;
                if seg_len[k] + dot_plus.min(dot_minus) * r <= 0.08 * seg_len[k] {
                    let pick_left =
                        k > 0 && !split[k] && (k + 1 == n - 1 || split[k + 1] || turns[k].abs() >= turns[k + 1].abs());
                    if pick_left {
                        split[k] = true;
                        changed = true;
                    } else if k + 1 < n - 1 && !split[k + 1] {
                        split[k + 1] = true;
                        changed = true;
                    } else if k > 0 && !split[k] {
                        split[k] = true;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }

        // Calm meanders smoothly to zero approaching any split bend so adjacent rectangles always meet on the exact
        // centerline with zero lateral offset jump.
        let mut dist_split = vec![f32::INFINITY; n];
        let mut last_s = f32::NEG_INFINITY;
        for k in 0..n {
            if split[k] {
                last_s = along[k];
            }
            if last_s.is_finite() {
                dist_split[k] = dist_split[k].min(along[k] - last_s);
            }
        }
        let mut next_s = f32::INFINITY;
        for k in (0..n).rev() {
            if split[k] {
                next_s = along[k];
            }
            if next_s.is_finite() {
                dist_split[k] = dist_split[k].min(next_s - along[k]);
            }
        }
        for k in 0..n {
            stations[k].swing *= smoothstep(0.0, 1.5, dist_split[k]);
        }

        // Safe far-zoom push cap for each shared miter vertex (strictly >= 1.35 * reach_max, so never clamps up close).
        let mut miter_limit = vec![[UNFOLDED; 2]; n];
        for k in 0..n - 1 {
            let p0 = if split[k] { seg_norm[k] } else { ref_push[k] };
            let p1 = if split[k + 1] { seg_norm[k] } else { ref_push[k + 1] };
            let d = seg_dir[k];
            let dot_plus = (p1[0] - p0[0]) * d[0] + (p1[1] - p0[1]) * d[1];
            for (side, dot) in [(0usize, dot_plus), (1usize, -dot_plus)] {
                if dot < -1e-4 {
                    let cap = 0.92 * seg_len[k] / (-dot);
                    if !split[k] {
                        miter_limit[k][side] = miter_limit[k][side].min(cap);
                    }
                    if !split[k + 1] {
                        miter_limit[k + 1][side] = miter_limit[k + 1][side].min(cap);
                    }
                }
            }
        }

        let mesh = tiles.entry(tile_of(first, tile_size, columns)).or_default();
        let emit_vertex = |mesh: &mut Mesh, p: [f32; 2], place: f32, push: [f32; 2], limit: f32, st: &Station| -> u32 {
            mesh.positions.push([p[0], place, p[1]]);
            mesh.custom.extend([push[0], push[1], st.weight, limit]);
            mesh.custom1.extend([st.from_start, st.from_end, st.phase, st.swing]);
            mesh.custom2.extend([st.vary, st.bed, st.wander, st.bend]);
            mesh.custom3.extend([st.bed_phase, st.stony, st.free, 0.0]);
            (mesh.positions.len() - 1) as u32
        };
        let cap_start = !free_start && mouth_start.is_none();
        let cap_end = !free_end && mouth_end.is_none();
        // Semicircular end cap around a joined endpoint so rivers meeting at an angle never leave an outside pie-slice
        // gap between their square ends (resolved cleanly by two-pass depth).
        let emit_cap = |mesh: &mut Mesh, p: [f32; 2], apex: u32, plus: u32, minus: u32, out_ang: f32, st: &Station| {
            // `out_ang` points outward past the end of the river (opposite seg_dir at start, along seg_dir at end).
            // Plus side lies at `out_ang + sign * PI/2`; find which of +PI/2 or -PI/2 matches `plus`!
            let p_push = [mesh.custom[4 * plus as usize], mesh.custom[4 * plus as usize + 1]];
            let plus_ang = p_push[1].atan2(p_push[0]);
            let d_plus =
                (out_ang - plus_ang + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let mid_p_ang = plus_ang + 0.5 * d_plus;
            let mid_p = emit_vertex(mesh, p, PLUS, [mid_p_ang.cos(), mid_p_ang.sin()], UNFOLDED, st);
            let back_p = emit_vertex(mesh, p, PLUS, [out_ang.cos(), out_ang.sin()], UNFOLDED, st);
            mesh.indices.extend([apex, plus, mid_p, apex, mid_p, back_p]);

            let m_push = [mesh.custom[4 * minus as usize], mesh.custom[4 * minus as usize + 1]];
            let minus_ang = m_push[1].atan2(m_push[0]);
            let d_minus =
                (out_ang - minus_ang + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let mid_m_ang = minus_ang + 0.5 * d_minus;
            let mid_m = emit_vertex(mesh, p, MINUS, [mid_m_ang.cos(), mid_m_ang.sin()], UNFOLDED, st);
            let back_m = emit_vertex(mesh, p, MINUS, [out_ang.cos(), out_ang.sin()], UNFOLDED, st);
            mesh.indices.extend([apex, minus, mid_m, apex, mid_m, back_m]);
        };
        let mut prev_leave: Option<([u32; 2], Option<u32>)> = None;
        for k in 0..n {
            let p = path[k];
            let st = &stations[k];
            let (arrive, leave, apex_opt) = if !split[k] {
                let m = ref_push[k];
                let plus = emit_vertex(mesh, p, PLUS, m, miter_limit[k][0], st);
                let minus = emit_vertex(mesh, p, MINUS, [-m[0], -m[1]], miter_limit[k][1], st);
                let apex_opt = if (k == 0 && cap_start) || (k + 1 == n && cap_end) {
                    let apex = emit_vertex(mesh, p, MIDDLE, [0.0, 0.0], UNFOLDED, st);
                    let out = if k == 0 { [-seg_dir[0][0], -seg_dir[0][1]] } else { seg_dir[n - 2] };
                    emit_cap(mesh, p, apex, plus, minus, out[1].atan2(out[0]), st);
                    Some(apex)
                } else {
                    None
                };
                ([plus, minus], [plus, minus], apex_opt)
            } else {
                let nu = seg_norm[k - 1];
                let nv = seg_norm[k];
                let a_plus = emit_vertex(mesh, p, PLUS, nu, UNFOLDED, st);
                let a_minus = emit_vertex(mesh, p, MINUS, [-nu[0], -nu[1]], UNFOLDED, st);
                let b_plus = emit_vertex(mesh, p, PLUS, nv, UNFOLDED, st);
                let b_minus = emit_vertex(mesh, p, MINUS, [-nv[0], -nv[1]], UNFOLDED, st);
                // Rounded fan around the outside of the bend so the outer edge never gaps or spikes.
                let apex = emit_vertex(mesh, p, MIDDLE, [0.0, 0.0], UNFOLDED, st);
                let theta = turns[k];
                let base_ang = seg_dir[k - 1][1].atan2(seg_dir[k - 1][0]);
                let (place, start_ang, from_v, to_v) = if theta > 0.0 {
                    (MINUS, base_ang - FRAC_PI_2, a_minus, b_minus)
                } else {
                    (PLUS, base_ang + FRAC_PI_2, a_plus, b_plus)
                };
                let steps = (theta.abs() / ROUND_STEP).ceil().max(1.0) as usize;
                let mut prev_rim = from_v;
                for i in 1..=steps {
                    let next_rim = if i == steps {
                        to_v
                    } else {
                        let a = start_ang + theta * i as f32 / steps as f32;
                        emit_vertex(mesh, p, place, [a.cos(), a.sin()], UNFOLDED, st)
                    };
                    mesh.indices.extend([apex, prev_rim, next_rim]);
                    prev_rim = next_rim;
                }
                ([a_plus, a_minus], [b_plus, b_minus], Some(apex))
            };
            // Connect through any split apex vertex so segment quads and outside fans share exact edges (no T-junction
            // hairline cracks).
            if let Some(([r0, l0], m0)) = prev_leave {
                let [r1, l1] = arrive;
                match (m0, apex_opt) {
                    (None, None) => mesh.indices.extend([r0, l0, r1, l0, l1, r1]),
                    (None, Some(m1)) => mesh.indices.extend([r0, l0, m1, r0, m1, r1, l0, l1, m1]),
                    (Some(m0), None) => mesh.indices.extend([r0, m0, r1, m0, l1, r1, m0, l0, l1]),
                    (Some(m0), Some(m1)) => {
                        mesh.indices.extend([r0, m0, r1, m0, m1, r1, m0, l0, m1, l0, l1, m1]);
                    }
                }
            }
            prev_leave = Some((leave, apex_opt));
        }

        let mut band = RiverBand {
            points: path,
            reach: Vec::with_capacity(n),
            push: ref_push,
            phase: Vec::with_capacity(n),
            swing: Vec::with_capacity(n),
            half: Vec::with_capacity(n),
        };
        for st in &stations {
            band.reach.push(BANKS * st.half + st.swing);
            band.phase.push(st.phase);
            band.swing.push(st.swing * smoothstep(0.0, 1.5, st.mouth));
            band.half.push(st.half);
        }
        bands.push(band);
    }
    tiles.into_iter().collect()
}

/// How a river's width swells and narrows along it: how far (in its widths) between swellings, and by how much at
/// most (a share of its width), more in a braided bed.
const VARY_WAVE: f32 = 4.0;
const VARY: f32 = 0.27;
const VARY_BRAIDED: f32 = 0.16;
/// How much wider than its water a braided river's gravel bed is: the Piave's and the Tagliamento's beds were a
/// kilometre and more across, their threads of water a few tens of metres each (Comiti et al. 2011; Tockner et al.
/// 2003), against some 300 metres of water in one channel.
const BED: f32 = 2.2;
/// How steeply a river falls, in metres a map pixel (some 3.5 km in Italy), where its bed braids: from the gravel
/// rivers' fans on the plain (the Piave's 0.4%, Comiti et al.; the Brenta's, the Tagliamento's) to the gorges of the
/// mountains, where a torrent runs in one narrow channel; and where it wanders among islands, between the middle Po's
/// 0.01 to 0.03%, which meanders, and its upper course's 0.06 to 0.15% (Brenna, Bizzi and Surian 2024), as the Ticino
/// and the Adda below their lakes do. The Arno at Florence (some 0.1%) and the Adige at Verona (0.1 to 0.15%) ran
/// between banks in one channel with sandbanks and islands, not braided.
const BRAID_FROM: f32 = 7.0;
const BRAID_FULL: f32 = 13.0;
const TORRENT_FROM: f32 = 45.0;
const TORRENT_FULL: f32 = 90.0;
const WANDER_FROM: f32 = 1.2;
const WANDER_FULL: f32 = 3.5;
/// Over how far along a river (map pixels) the heights are averaged, how far either way its fall is measured, and
/// over how far its bed's braiding eases.
const PROFILE: f32 = 2.0;
const FALL_REACH: f32 = 5.0;
/// How far about each point of its course the ground's lowest is taken as the river's (map pixels): Natural Earth's
/// line strays onto the slopes of its valley.
const VALLEY_FLOOR: f32 = 0.6;
const BED_EASE: f32 = 1.5;
/// How far either way of a point (map pixels) its bend is measured.
const BEND_REACH: f32 = 0.55;

/// Every `SAMPLE` map pixels along a river the ground is read for how it falls (whatever the spacing of its points).
const SAMPLE: f32 = 0.25;

/// The mean of `values` (one every `SAMPLE` along a river) over each one's stretch of `reach` either way.
fn sample_mean(values: &[f32], reach: f32) -> Vec<f32> {
    let mut sums = Vec::with_capacity(values.len() + 1);
    sums.push(0.0f64);
    for &v in values {
        sums.push(sums.last().unwrap() + v as f64);
    }
    let r = (reach / SAMPLE).round() as usize;
    (0..values.len())
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(r), (i + r).min(values.len() - 1));
            ((sums[hi + 1] - sums[lo]) / (hi + 1 - lo) as f64) as f32
        })
        .collect()
}

/// At each point of a river (`path`, `along` it): how braided its bed is and how much it wanders among islands (0 to
/// 1 each; none within a town, `Towns::free`), from how steeply it falls there on the `heights` (`BRAID_FROM` and the rest), read every `SAMPLE` along
/// it (the lowest ground within `VALLEY_FLOOR`), averaged over `PROFILE`, measured over `FALL_REACH` either way and eased over `BED_EASE`. None of either
/// without heights.
fn beds(path: &[[f32; 2]], along: &[f32], heights: Option<&HeightField>, towns: &Towns) -> Beds {
    let none = || Beds {
        braid: vec![0.0; path.len()],
        wander: vec![0.0; path.len()],
        stony: vec![0.0; path.len()],
        free: path.iter().map(|&p| towns.free(p)).collect(),
    };
    let (Some(heights), Some(&first), Some(&last)) = (heights, along.first(), along.last()) else { return none() };
    if last - first < 2.0 * PROFILE {
        return none();
    }
    // Where along the river each sample lies, between which of its points.
    let at = |s: f32, j: &mut usize| {
        while *j + 2 < along.len() && along[*j + 1] < s {
            *j += 1;
        }
        let t = ((s - along[*j]) / (along[*j + 1] - along[*j]).max(1e-6)).clamp(0.0, 1.0);
        let (a, b) = (path[*j], path[*j + 1]);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    let count = ((last - first) / SAMPLE).ceil() as usize + 1;
    let mut j = 0;
    let points: Vec<[f32; 2]> = (0..count).map(|i| at((first + i as f32 * SAMPLE).min(last), &mut j)).collect();
    let metres: Vec<f32> = points
        .iter()
        .map(|&p| {
            (0..9)
                .map(|n| {
                    let (r, a) =
                        if n == 0 { (0.0, 0.0) } else { (VALLEY_FLOOR, n as f32 * std::f32::consts::FRAC_PI_4) };
                    heights.surface_at(p[0] + r * a.cos(), p[1] + r * a.sin())
                })
                .fold(f32::MAX, f32::min)
        })
        .collect();
    let profile = sample_mean(&metres, 0.5 * PROFILE);
    let r = (FALL_REACH / SAMPLE).round() as usize;
    let (mut braid, mut wander) = (Vec::with_capacity(count), Vec::with_capacity(count));
    for i in 0..count {
        let (lo, hi) = (i.saturating_sub(r), (i + r).min(count - 1));
        let span = (hi - lo) as f32 * SAMPLE;
        let fall = if span < PROFILE { 0.0 } else { (profile[hi] - profile[lo]).abs() / span };
        let torrent = smoothstep(TORRENT_FROM, TORRENT_FULL, fall);
        let b = smoothstep(BRAID_FROM, BRAID_FULL, fall) * (1.0 - torrent);
        braid.push(b);
        wander.push(smoothstep(WANDER_FROM, WANDER_FULL, fall) * (1.0 - b) * (1.0 - torrent));
    }
    // Eased along it, then held in by the towns (after the easing, which would carry the open bed into them).
    let stony = sample_mean(&braid, BED_EASE);
    let free: Vec<f32> = points.iter().map(|&p| towns.free(p)).collect();
    let braid: Vec<f32> = stony.iter().zip(&free).map(|(b, f)| b * f).collect();
    let wander: Vec<f32> = sample_mean(&wander, BED_EASE).iter().zip(&free).map(|(w, f)| w * f).collect();
    // Each point of the river takes the samples about it.
    let read = |values: &[f32], s: f32| {
        let f = ((s - first) / SAMPLE).clamp(0.0, (count - 1) as f32);
        let i = (f.floor() as usize).min(count - 1);
        let next = (i + 1).min(count - 1);
        values[i] + (values[next] - values[i]) * (f - i as f32)
    };
    let each = |values: &[f32]| along.iter().map(|&s| read(values, s)).collect();
    Beds { braid: each(&braid), wander: each(&wander), stony: each(&stony), free: each(&free) }
}

/// What the ground makes of a river at each of its points (`beds`): how braided its bed is, how much it wanders among
/// islands, how braided it would be but for the towns (its water is as clear), and how free of a town it runs.
struct Beds {
    braid: Vec<f32>,
    wander: Vec<f32>,
    stony: Vec<f32>,
    free: Vec<f32>,
}

/// How near a town (map pixels) a river runs in one channel between banks, as the walls and embankments of Florence,
/// Verona and Turin held their rivers (the Carta della Catena's Arno, and the Adige under Verona's walls), and how far
/// out its bed is free to braid: clear of the walled town and its watergate bridges, while letting the open valley
/// outside the walls take its natural gravel bed. Only by the towns drawn as towns (P-62: a county seat drawn as a
/// cluster of houses, or not at all, leaves its river as the land makes it).
const CONFINED: f32 = 1.35;
const CONFINED_FAR: f32 = 2.6;

/// The towns, kept in cells of `CONFINED_FAR`, for how far a river runs from the nearest.
struct Towns {
    cells: HashMap<(i64, i64), Vec<[f32; 2]>>,
}

impl Towns {
    fn new(towns: &[[f32; 2]]) -> Self {
        let mut cells: HashMap<_, Vec<_>> = HashMap::new();
        for &t in towns {
            cells.entry(Self::cell(t)).or_default().push(t);
        }
        Self { cells }
    }

    fn cell(p: [f32; 2]) -> (i64, i64) {
        ((p[0] / CONFINED_FAR).floor() as i64, (p[1] / CONFINED_FAR).floor() as i64)
    }

    /// How free a river is to braid at `p`: 0 within `CONFINED` of a town, 1 from `CONFINED_FAR` out.
    fn free(&self, p: [f32; 2]) -> f32 {
        let (cx, cy) = Self::cell(p);
        let mut nearest = f32::INFINITY;
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for t in self.cells.get(&(x, y)).into_iter().flatten() {
                    nearest = nearest.min((t[0] - p[0]).hypot(t[1] - p[1]));
                }
            }
        }
        smoothstep(CONFINED, CONFINED_FAR, nearest)
    }
}

/// At each point of a river but its ends: toward the inside of its bend, and how sharply it bends there (1 / the
/// radius, in map pixels), measured over `BEND_REACH` either way.
fn bends(path: &[[f32; 2]], along: &[f32]) -> Vec<Option<([f32; 2], f32)>> {
    let (mut lo, mut hi) = (0, 0);
    let mut out = Vec::with_capacity(path.len());
    for (k, &s) in along.iter().enumerate() {
        while along[lo] < s - BEND_REACH {
            lo += 1;
        }
        while hi + 1 < along.len() && along[hi + 1] <= s + BEND_REACH {
            hi += 1;
        }
        // At least the points either side, where they lie further apart than the reach.
        let (a, b, c) = (path[lo.min(k.saturating_sub(1))], path[k], path[hi.max((k + 1).min(path.len() - 1))]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        if lu < 1e-4 || lv < 1e-4 {
            out.push(None);
            continue;
        }
        let (u, v) = ([u[0] / lu, u[1] / lu], [v[0] / lv, v[1] / lv]);
        let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
        out.push(Some(([v[0] - u[0], v[1] - u[1]], turn.abs() / (0.5 * (lu + lv)))));
    }
    out
}

/// A river's meanders: how far apart (map pixels per unit of stroke weight, some fifteen of its widths as drawn), at
/// most, and how far they swing to either side, as a share of that.
const MEANDER: f32 = 10.0;
const MOST_MEANDER: f32 = 4.0;
const SWING: f32 = 0.2;
/// The most a meander swings, in map pixels: a great river's course is in its points already, and swung as far as a
/// brook's (for its width) it would cut the land into islands.
const MOST_SWING: f32 = 0.4;
/// How near the water a free end must stop, in map pixels, to be drawn on to its shore; and how far back from the way
/// the river runs the shore may lie (the cosine of the angle between them).
const SHORE_REACH: f32 = 1.5;
const SHORE_TURN: f32 = -0.3;
/// The same for a lake further off: it must lie ahead.
const LAKE_REACH: f32 = 3.5;
const LAKE_TURN: f32 = 0.3;
/// The cells, in map pixels, in which the points where rivers meet are found: at least the furthest a meander calms.
const MEETING_CELL: f32 = 5.0;

/// The longest stretch between two of a river's points, in map pixels, that is drawn as it is: longer, Natural Earth
/// had no more points for it, and it would run across the land as straight as a rod. Such a stretch is given bends:
/// points every `BEND_STEP`, swung to either side by up to `BEND_SWING` map pixels, none at its ends.
const STRAIGHT: f32 = 1.2;
const BEND_STEP: f32 = 0.5;
const BEND_SWING: f32 = 0.8;

/// A number from -1 to 1 for each `x`, smooth along it, its own for each `seed`.
fn drift(x: f32, seed: u32) -> f32 {
    let at = |i: i64| {
        let mut h = (i as u32).wrapping_mul(747_796_405).wrapping_add(seed.wrapping_mul(2_891_336_453));
        h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
        ((h >> 22) ^ h) as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let (i, f) = (x.floor(), x - x.floor());
    let t = f * f * (3.0 - 2.0 * f);
    at(i as i64) * (1.0 - t) + at(i as i64 + 1) * t
}

/// `points` with its long straight stretches (`STRAIGHT`) given bends, the same ones every time.
fn bent(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(points.len());
    for w in points.windows(2) {
        out.push(w[0]);
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let length = dx.hypot(dy);
        if length <= STRAIGHT {
            continue;
        }
        // Its own bends for each stretch, whichever way the river's points run.
        let a = if (w[0][0], w[0][1]) < (w[1][0], w[1][1]) { w[0] } else { w[1] };
        let seed = (a[0] * 64.0).round() as i64 as u32 ^ ((a[1] * 64.0).round() as i64 as u32).rotate_left(16);
        let flip = if a == w[0] { 1.0 } else { -1.0 };
        let steps = (length / BEND_STEP).ceil() as usize;
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            // From `a`, so the bends are the same from either end.
            let s = if a == w[0] { t * length } else { (1.0 - t) * length };
            let ends = smoothstep(0.0, 1.0, s) * smoothstep(0.0, 1.0, length - s);
            let at = [w[0][0] + t * dx, w[0][1] + t * dy];
            let swing = BEND_SWING
                * ends
                * meander_free(at)
                * (0.7 * drift(s / 2.5, seed) + 0.3 * drift(s / 0.9, seed ^ 0x9e37_79b9));
            out.push([w[0][0] + t * dx - flip * swing * dy / length, w[0][1] + t * dy + flip * swing * dx / length]);
        }
    }
    out.extend(points.last());
    out
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The sharpest a smoothed river may turn at a vertex: past this (about 107°) it's a step back in the source's points,
/// not a bend, and the strip would fold into spikes there.
const SHARPEST: f32 = -0.3;

/// `path` without its steps back: each vertex but the ends where it turns back sharper than `SHARPEST`, again until
/// none is left.
fn unkink(path: &mut Vec<[f32; 2]>) {
    loop {
        let before = path.len();
        let mut k = 1;
        while k + 1 < path.len() {
            let (a, b, c) = (path[k - 1], path[k], path[k + 1]);
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let lengths = ((u[0] * u[0] + u[1] * u[1]) * (v[0] * v[0] + v[1] * v[1])).sqrt();
            if lengths < 1e-12 || (u[0] * v[0] + u[1] * v[1]) / lengths < SHARPEST {
                path.remove(k);
            } else {
                k += 1;
            }
        }
        path.dedup();
        if path.len() == before {
            return;
        }
    }
}

/// Averages `values` along a polyline (`along`: arc length at each point) within `reach` map pixels either way.
fn smooth_along(values: &[f32], along: &[f32], reach: f32) -> Vec<f32> {
    let n = values.len();
    let (mut lo, mut hi) = (0, 0);
    let mut out = Vec::with_capacity(n);
    for (k, &s) in along.iter().enumerate() {
        while along[lo] < s - reach {
            lo += 1;
        }
        while hi + 1 < n && along[hi + 1] <= s + reach {
            hi += 1;
        }
        let mut sum = 0.0f32;
        let mut wsum = 0.0f32;
        for j in lo..=hi {
            let w = 1.0 - ((along[j] - s).abs() / reach.max(1e-4)).min(1.0);
            let w = w * w * (3.0 - 2.0 * w) + 0.15;
            sum += values[j] * w;
            wsum += w;
        }
        out.push(if wsum > 0.0 { sum / wsum } else { values[k] });
    }
    out
}

/// Rounds sharp polygonal corners (kinks from Natural Earth or border joins) with a capped corner fillet: a sharp
/// interior corner (turning more than `FILLET_TURN` radians) is replaced by two shoulder points along its legs (at
/// most `FILLET_MAX` map pixels from the corner, so straight stretches stay on their valleys and borders), keeping
/// endpoints and `pinned` meeting points fixed.
const FILLET_MAX: f32 = 0.55;
const FILLET_TURN: f32 = 0.50;

fn round_corners(points: &[[f32; 2]], pinned: impl Fn([f32; 2]) -> bool) -> Vec<[f32; 2]> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut next = Vec::with_capacity(n + n / 8);
    next.push(points[0]);
    for i in 1..n - 1 {
        let (a, b, c) = (points[i - 1], points[i], points[i + 1]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        if pinned(b) || lu < 1e-4 || lv < 1e-4 {
            next.push(b);
            continue;
        }
        let cos = ((u[0] * v[0] + u[1] * v[1]) / (lu * lv)).clamp(-1.0, 1.0);
        let turn = cos.acos();
        if turn <= FILLET_TURN {
            next.push(b);
            continue;
        }
        let share = 0.34 * smoothstep(FILLET_TURN, 1.05, turn);
        let du = (lu * share).min(FILLET_MAX);
        let dv = (lv * share).min(FILLET_MAX);
        let p1 = [b[0] - u[0] * (du / lu), b[1] - u[1] * (du / lu)];
        let p2 = [b[0] + v[0] * (dv / lv), b[1] + v[1] * (dv / lv)];
        next.push(p1);
        next.push(p2);
    }
    next.push(points[n - 1]);
    next
}

/// How many vertices either way a bend's radius holds a vertex in; and the push in map pixels that stands for none.
const FOLD_REACH: usize = 4;
const UNFOLDED: f32 = 1.0e4;

/// At each vertex of `path` that turns: toward the inside of the turn, and the radius of the bend there (how far a
/// vertex may be pushed inward before it crosses its neighbours' pushes).
fn folds(path: &[[f32; 2]]) -> Vec<Option<([f32; 2], f32)>> {
    let mut out = vec![None; path.len()];
    for k in 1..path.len().saturating_sub(1) {
        let (a, b, c) = (path[k - 1], path[k], path[k + 1]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let (lu, lv) = ((u[0] * u[0] + u[1] * u[1]).sqrt(), (v[0] * v[0] + v[1] * v[1]).sqrt());
        if lu < 1e-6 || lv < 1e-6 {
            continue;
        }
        let cos = ((u[0] * v[0] + u[1] * v[1]) / (lu * lv)).clamp(-1.0, 1.0);
        let turn = cos.acos();
        if turn < 1e-3 {
            continue;
        }
        let toward = [v[0] / lv - u[0] / lu, v[1] / lv - u[1] / lu];
        out[k] = Some((toward, lu.min(lv) / (2.0 * (0.5 * turn).tan())));
    }
    out
}

/// A vertex's place across its river strip (stored in `positions[i][1]`): pushed to the plus side, minus side, or
/// on the centerline (fan apex at the outside of a split bend).
const PLUS: f32 = 1.0;
const MINUS: f32 = -1.0;
const MIDDLE: f32 = 0.0;
/// Sharpest turn (radians) that may share a mitered vertex when its bend radius is wide enough; sharper bends split
/// into perpendicular rectangles plus an outside round fan turning at most `ROUND_STEP` radians per wedge.
const GENTLE_TURN: f32 = 0.45;
const ROUND_STEP: f32 = 0.35;
/// Shortest allowed spacing between unpinned consecutive points (map pixels): removes degenerate micro-segments from
/// border joins or tributary insertions that would otherwise create sharp curvature spikes.
const MIN_GAP: f32 = 0.08;

/// Drops unpinned interior points closer than `min_gap` to the previously kept point (and an unpinned penultimate point
/// closer than `min_gap` to the last point), preserving endpoints and pinned river junctions.
fn clean_short(points: &[[f32; 2]], min_gap: f32, pinned: impl Fn([f32; 2]) -> bool) -> Vec<[f32; 2]> {
    let n = points.len();
    if n <= 2 {
        return points.to_vec();
    }
    let min2 = min_gap * min_gap;
    let mut out = Vec::with_capacity(n);
    out.push(points[0]);
    for &p in &points[1..n - 1] {
        let prev = *out.last().unwrap();
        let d2 = (p[0] - prev[0]).powi(2) + (p[1] - prev[1]).powi(2);
        if pinned(p) || d2 >= min2 {
            out.push(p);
        }
    }
    let last = points[n - 1];
    while out.len() > 1 {
        let prev = *out.last().unwrap();
        let d2 = (last[0] - prev[0]).powi(2) + (last[1] - prev[1]).powi(2);
        if !pinned(prev) && d2 < min2 {
            out.pop();
        } else {
            break;
        }
    }
    if out.last() != Some(&last) {
        out.push(last);
    }
    out
}

/// Mitered normal between two unit segment normals `u` and `v`, capped at `MOST_STRETCH`.
fn miter_capped(u: [f32; 2], v: [f32; 2]) -> [f32; 2] {
    let s = [u[0] + v[0], u[1] + v[1]];
    let length = s[0].hypot(s[1]);
    if length < 1e-6 {
        return u;
    }
    let m = [s[0] / length, s[1] / length];
    let stretch = (1.0 / (m[0] * u[0] + m[1] * u[1]).max(0.4)).min(MOST_STRETCH);
    [m[0] * stretch, m[1] * stretch]
}

/// How far a vertex of a river may be pushed out at a turn, in half widths.
const MOST_STRETCH: f32 = 1.25;
/// How many times a river's points are relaxed toward their neighbours before it's smoothed.
const RELAXING: usize = 6;

/// `points` with each but its ends relaxed toward its neighbours, `RELAXING` times: the zigzags of a line drawn for a
/// smaller scale smoothed out, its bends kept.
fn relax(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = points.to_vec();
    for _ in 0..RELAXING {
        let last = out.clone();
        for i in 1..out.len().saturating_sub(1) {
            // Held where its true course was measured at a great town (`COURSES`): relaxed toward its sparse
            // neighbours, the Arno ran back over Florence's seat.
            let free = meander_free(last[i]);
            out[i] = [
                last[i][0] + free * (0.25 * last[i - 1][0] - 0.5 * last[i][0] + 0.25 * last[i + 1][0]),
                last[i][1] + free * (0.25 * last[i - 1][1] - 0.5 * last[i][1] + 0.25 * last[i + 1][1]),
            ];
        }
    }
    out
}

/// How near a border a river must run to be drawn on it, in map pixels, and for how long, at least; how nearly the
/// same way (the cosine of the angle between them); the cells the borders' stretches are kept in (at least `SNAP`).
const SNAP: f32 = 0.8;
const LEAST_RUN: f32 = 1.5;
const ALIGNED: f32 = 0.7;
const BORDER_CELL: f32 = 1.0;
/// The longest stretch of a border between two of its points, in map pixels, that a river is drawn on: longer, it was
/// ruled straight between two seats where no district told where it ran, and a river drawn on it would run as
/// straight as a rod.
const RULED: f32 = 2.0;
/// The most points of a border put in between two of a river's.
const MOST_BETWEEN: usize = 64;

/// Where a river's point lies on a border: the border, its stretch, how far along it, the point, and how far.
#[derive(Clone, Copy)]
struct OnBorder {
    border: u32,
    stretch: u32,
    t: f32,
    point: [f32; 2],
    distance: f32,
}

/// Walking a border: which, how far along it (stretch and share of it), and which way, once known.
struct Walk {
    border: u32,
    at: f32,
    forward: Option<bool>,
}

/// The borders between counties, their stretches kept in cells, to draw a river that runs along one on it: county
/// and realm borders were drawn from other sources than the rivers, so a river and the border that follows it cross
/// and recross each other.
struct Borders<'a> {
    arcs: &'a [Vec<[f32; 2]>],
    cells: HashMap<(i64, i64), Vec<(u32, u32)>>,
}

impl<'a> Borders<'a> {
    fn new(arcs: &'a [Vec<[f32; 2]>]) -> Self {
        let mut cells: HashMap<_, Vec<_>> = HashMap::new();
        let cell = |v: f32| (v / BORDER_CELL).floor() as i64;
        for (b, arc) in arcs.iter().enumerate() {
            for (s, w) in arc.windows(2).enumerate() {
                // A border ruled straight across the land is no river's course.
                if (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) > RULED {
                    continue;
                }
                for x in cell(w[0][0].min(w[1][0]))..=cell(w[0][0].max(w[1][0])) {
                    for y in cell(w[0][1].min(w[1][1]))..=cell(w[0][1].max(w[1][1])) {
                        cells.entry((x, y)).or_default().push((b as u32, s as u32));
                    }
                }
            }
        }
        Self { arcs, cells }
    }

    /// The nearest point within `SNAP` of `p` on a border running about the way `dir` does.
    fn nearest(&self, p: [f32; 2], dir: [f32; 2]) -> Option<OnBorder> {
        self.nearest_on(p, dir, None)
    }

    /// The same, on border `only` if given.
    fn nearest_on(&self, p: [f32; 2], dir: [f32; 2], only: Option<u32>) -> Option<OnBorder> {
        let ld = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if ld < 1e-9 {
            return None;
        }
        let (cx, cy) = ((p[0] / BORDER_CELL).floor() as i64, (p[1] / BORDER_CELL).floor() as i64);
        let mut best: Option<OnBorder> = None;
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for &(b, s) in self.cells.get(&(x, y)).into_iter().flatten() {
                    if only.is_some_and(|o| o != b) {
                        continue;
                    }
                    let (a, c) = (self.arcs[b as usize][s as usize], self.arcs[b as usize][s as usize + 1]);
                    let (vx, vy) = (c[0] - a[0], c[1] - a[1]);
                    let lv = (vx * vx + vy * vy).sqrt();
                    if lv < 1e-9 || ((vx * dir[0] + vy * dir[1]) / (lv * ld)).abs() < ALIGNED {
                        continue;
                    }
                    let t = (((p[0] - a[0]) * vx + (p[1] - a[1]) * vy) / (lv * lv)).clamp(0.0, 1.0);
                    let q = [a[0] + t * vx, a[1] + t * vy];
                    let distance = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
                    if distance < SNAP && best.is_none_or(|o| distance < o.distance) {
                        best = Some(OnBorder { border: b, stretch: s, t, point: q, distance });
                    }
                }
            }
        }
        best
    }

    /// How far `p` is from a border running about the way `dir` does (infinite beyond `SNAP`).
    fn distance(&self, p: [f32; 2], dir: [f32; 2]) -> f32 {
        self.nearest(p, dir).map_or(f32::INFINITY, |o| o.distance)
    }

    /// `points` with each run of them along a border (at least `LEAST_RUN` long, its ends kept) put on it, and the
    /// border's own points between theirs; and where each of `points` went.
    fn follow(&self, points: &[[f32; 2]]) -> (Vec<[f32; 2]>, Vec<usize>) {
        let n = points.len();
        let mut on: Vec<Option<OnBorder>> = vec![None; n];
        for i in 1..n.saturating_sub(1) {
            let dir = [points[i + 1][0] - points[i - 1][0], points[i + 1][1] - points[i - 1][1]];
            // Not where its true course was measured at a great town (`COURSES`): a county's border drawn near it there
            // would carry it back over the town's heart.
            on[i] = if meander_free(points[i]) < 0.5 { None } else { self.nearest(points[i], dir) };
        }
        // Too short a run is a river crossing a border, or passing near one.
        let gap = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let mut i = 1;
        while i + 1 < n {
            if on[i].is_none() {
                i += 1;
                continue;
            }
            let mut j = i;
            while j + 2 < n && on[j + 1].is_some() {
                j += 1;
            }
            let run: f32 = (i.saturating_sub(1)..=j).map(|k| gap(points[k], points[k + 1])).sum();
            if run < LEAST_RUN {
                on[i..=j].fill(None);
            }
            i = j + 1;
        }
        // Walked along the border it lies on, one way only (a point that would turn back along it is left out), on to
        // another border only where the two meet; a river leaves its border where it strays to one that doesn't.
        let mut walk: Option<Walk> = None;
        let mut out: Vec<[f32; 2]> = Vec::with_capacity(n);
        let mut at = Vec::with_capacity(n);
        for i in 0..n {
            let mut point = points[i];
            if let Some(hit) = on[i] {
                let dir = [points[i + 1][0] - points[i - 1][0], points[i + 1][1] - points[i - 1][1]];
                let hit = walk.as_ref().and_then(|w| self.nearest_on(points[i], dir, Some(w.border))).unwrap_or(hit);
                let here = hit.stretch as f32 + hit.t;
                match walk.take() {
                    Some(w) if w.border == hit.border => {
                        let forward = here > w.at;
                        if here == w.at || w.forward.is_some_and(|f| f != forward) {
                            walk = Some(w);
                            at.push(out.len() - 1);
                            continue;
                        }
                        self.put(&mut out, hit.border, w.at, here);
                        point = hit.point;
                        walk = Some(Walk { border: hit.border, at: here, forward: Some(forward) });
                    }
                    Some(w) => {
                        if let Some((leave, enter)) = self.junction(&w, hit.border) {
                            self.put(&mut out, w.border, w.at, leave);
                            self.put(&mut out, hit.border, enter, here);
                            point = hit.point;
                            walk = Some(Walk { border: hit.border, at: here, forward: Some(enter == 0.0) });
                        }
                    }
                    None => {
                        point = hit.point;
                        walk = Some(Walk { border: hit.border, at: here, forward: None });
                    }
                }
            } else {
                walk = None;
            }
            if out.last() != Some(&point) {
                out.push(point);
            }
            at.push(out.len() - 1);
        }
        (out, at)
    }

    /// Where the border being walked meets `other`, at an end of each, reached without turning back: how far along
    /// the walked border it leaves it, and where on the other it enters.
    fn junction(&self, walk: &Walk, other: u32) -> Option<(f32, f32)> {
        let (a, b) = (&self.arcs[walk.border as usize], &self.arcs[other as usize]);
        let ends_a = [(a[0], 0.0), (a[a.len() - 1], (a.len() - 1) as f32)];
        let ends_b = [(b[0], 0.0), (b[b.len() - 1], (b.len() - 1) as f32)];
        ends_a
            .iter()
            .filter(|(_, leave)| walk.forward.is_none_or(|f| f == (*leave >= walk.at)))
            .find_map(|(p, leave)| ends_b.iter().find(|(q, _)| q == p).map(|(_, enter)| (*leave, *enter)))
    }

    /// Puts the points of border `border` strictly between positions `from` and `to` along it (stretch and share of
    /// it) on `out`, unless there are too many (a jump, not a walk).
    fn put(&self, out: &mut Vec<[f32; 2]>, border: u32, from: f32, to: f32) {
        let arc = &self.arcs[border as usize];
        let between: Vec<usize> = if to > from {
            (from.floor() as usize + 1..=(to.ceil() as usize).min(arc.len() - 1)).filter(|&k| (k as f32) < to).collect()
        } else {
            (to.floor() as usize + 1..=(from.ceil() as usize).min(arc.len() - 1))
                .rev()
                .filter(|&k| (k as f32) < from)
                .collect()
        };
        if between.len() > MOST_BETWEEN {
            return;
        }
        for k in between {
            if out.last() != Some(&arc[k]) {
                out.push(arc[k]);
            }
        }
    }
}

/// How near another river an end must lie to join it, in map pixels.
const JOIN_GAP: f32 = 0.5;

/// Every course's stretches between points, in cells `JOIN_GAP` wide or more, to find where an end meets one.
struct Segments {
    cells: HashMap<(i64, i64), Vec<Stretch>>,
}

/// A course's number, and a stretch of it (its number, and from point to point).
type Stretch = (usize, usize, [f32; 2], [f32; 2]);

/// Where an end meets another course: that course, the stretch of it, and how far along the stretch.
#[derive(Clone, Copy)]
struct Meeting {
    course: usize,
    stretch: usize,
    t: f32,
}

impl Segments {
    const CELL: f32 = 2.0;

    fn new<'a>(courses: impl Iterator<Item = &'a [[f32; 2]]>) -> Self {
        let mut cells: HashMap<_, Vec<_>> = HashMap::new();
        for (index, points) in courses.enumerate() {
            for (stretch, w) in points.windows(2).enumerate() {
                let cell = |v: f32| (v / Self::CELL).floor() as i64;
                let (x0, x1) = (cell(w[0][0].min(w[1][0])), cell(w[0][0].max(w[1][0])));
                let (y0, y1) = (cell(w[0][1].min(w[1][1])), cell(w[0][1].max(w[1][1])));
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        cells.entry((x, y)).or_default().push((index, stretch, w[0], w[1]));
                    }
                }
            }
        }
        Self { cells }
    }

    /// The nearest point of another course than `own` within `JOIN_GAP` of `p`.
    fn nearest(&self, p: [f32; 2], own: usize) -> Option<Meeting> {
        let (cx, cy) = ((p[0] / Self::CELL).floor() as i64, (p[1] / Self::CELL).floor() as i64);
        let mut best: Option<(f32, Meeting)> = None;
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for &(index, stretch, a, b) in self.cells.get(&(x, y)).into_iter().flatten() {
                    if index == own {
                        continue;
                    }
                    let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
                    let t =
                        (((p[0] - a[0]) * vx + (p[1] - a[1]) * vy) / (vx * vx + vy * vy).max(1e-12)).clamp(0.0, 1.0);
                    let q = [a[0] + t * vx, a[1] + t * vy];
                    let d = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
                    if d < JOIN_GAP && best.as_ref().is_none_or(|(e, _)| d < *e) {
                        best = Some((d, Meeting { course: index, stretch, t }));
                    }
                }
            }
        }
        best.map(|(_, m)| m)
    }
}

fn tile_of(p: [f32; 2], tile_size: f32, columns: usize) -> usize {
    let column = ((p[0] / tile_size).floor().max(0.0) as usize).min(columns - 1);
    let row = (p[1] / tile_size).floor().max(0.0) as usize;
    row * columns + column
}

/// How far a mouth runs on into its water, in map pixels, and in how many pieces.
const RUN_IN: f32 = 1.2;
const RUN_IN_PIECES: usize = 8;
/// Added to the distance from an end that joins another river: never near enough to taper or widen.
const JOINED: f32 = 1.0e4;
/// Added to the distance from an end that is a mouth.
const MOUTH: f32 = 2.0e4;
/// The stretch, in map pixels, over which a river's width eases toward the river it continues or that continues it.
const EASE: f32 = 4.0;

/// The longest stretch of a smoothed river, in map pixels (a pixel is some 5 km; the closest zoom shows about 15
/// across the screen). Fine enough that close-up bends curve smoothly without polygonal kinks.
const STEP: f32 = 0.26;
/// The turn (radians) at which a stretch is cut into pieces `STEP` long; gentler turns are cut more coarsely.
const FULL_TURN: f32 = 0.90;
/// The most pieces one stretch between points is cut into.
const MOST_PIECES: usize = 20;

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
        let max_turn = turn(p0, p1, p2).max(turn(p1, p2, p3));
        let bend = (max_turn / FULL_TURN).min(1.0);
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

        let tiles = strips(&rivers, &[], &[], (None, &[]), 2048.0, 512.0, &mut Vec::new());
        assert_eq!(tiles.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1]);
        let mesh = &tiles[0].1;
        // A pair of vertices per point of the smoothed river, two triangles per stretch between points.
        let points = smooth(&round_corners(&relax(&rivers[0].points), |_| false), STEP).len();
        assert_eq!(mesh.positions.len(), 2 * points);
        assert_eq!(mesh.indices.len(), 6 * (points - 1));
        assert_eq!(mesh.custom1.len(), 4 * mesh.positions.len());
        // Each pair is pushed apart across the river, and carries its weight.
        for pair in mesh.custom.chunks(8) {
            assert_eq!((pair[0], pair[1]), (-pair[4], -pair[5]));
            assert_eq!((pair[2], pair[6]), (0.5, 0.5));
        }
        // At the start, the push is across the river's first stretch.
        let (p, q) = (mesh.positions[0], mesh.positions[2]);
        let along = [q[0] - p[0], q[2] - p[2]];
        assert!((mesh.custom[0] * along[0] + mesh.custom[1] * along[1]).abs() < 1e-4, "{:?}", &mesh.custom[..2]);
        // From either end, along the river (its curve cuts the corner of its 30 pixels): both ends are springs.
        let (start, n) = (&mesh.custom1[..4], mesh.custom1.len());
        assert_eq!(start[0], 0.0);
        assert!(start[1] > 20.0 && start[1] < 30.0, "{start:?}");
        assert!((mesh.custom1[n - 4] - start[1]).abs() < 1e-3 && mesh.custom1[n - 3] == 0.0);
        // Meanders a few map pixels apart (10 a unit of weight, 4 at most), swinging freely: no river meets this one.
        let (phase_end, swing) = (mesh.custom1[n - 2], start[3]);
        assert!(((phase_end - start[2]) - start[1] / MOST_MEANDER).abs() < 1e-3, "{phase_end} {start:?}");
        assert_eq!(swing, MOST_SWING);
        assert!(parse_rivers(&bytes[..bytes.len() - 4]).is_err());
    }

    #[test]
    fn a_long_straight_stretch_is_given_bends() {
        let line = [[0.0, 0.0], [1.0, 0.0], [11.0, 0.0]];
        let course = bent(&line);
        // The short stretch stays; the long one gets points every half pixel, off the line by up to `BEND_SWING`,
        // none at its ends.
        assert_eq!(&course[..2], &line[..2]);
        assert_eq!(course.len(), 3 + 19);
        assert_eq!(course.last(), Some(&[11.0, 0.0]));
        let swings: Vec<f32> = course[2..].iter().map(|p| p[1].abs()).collect();
        assert!(swings.iter().all(|&y| y <= BEND_SWING));
        assert!(swings.iter().any(|&y| y > 0.1), "{swings:?}");
        assert!(course[2][1].abs() < 0.35);
        // The same bends when the river's points run the other way.
        let mut back = bent(&[[11.0, 0.0], [1.0, 0.0], [0.0, 0.0]]);
        back.reverse();
        for (p, q) in course.iter().zip(&back) {
            assert!((p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3, "{p:?} {q:?}");
        }
    }

    #[test]
    fn a_river_runs_on_into_the_lake_it_ends_at() {
        // A river from the west to a square lake's west shore, where its line runs on a pixel into the lake.
        let rivers = [River { weight: 1.0, points: vec![[0.0, 5.0], [11.0, 5.0]] }];
        let shores = [Shore {
            points: vec![[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 0.0]],
            water_right: true,
        }];
        let mesh = &strips(&rivers, &[], &shores, (None, &[]), 2048.0, 512.0, &mut Vec::new())[0].1;
        let n = mesh.positions.len();
        let along: Vec<[f32; 2]> = mesh.custom1.chunks(4).map(|c| [c[0], c[1]]).collect();
        // A spring at its start; at its end a mouth, `RUN_IN` past the shore, in the lake.
        assert_eq!(along[0][0], 0.0);
        assert!((along[0][1] - (MOUTH + 10.0)).abs() < 1e-2, "{:?}", along[0]);
        assert!((along[n - 1][1] - (MOUTH - RUN_IN)).abs() < 1e-2, "{:?}", along[n - 1]);
        let (shore, end) = (mesh.positions[n - 2 * RUN_IN_PIECES - 1], mesh.positions[n - 1]);
        assert!((shore[0] - 10.0).abs() < 1e-3 && (end[0] - (10.0 + RUN_IN)).abs() < 1e-3, "{shore:?} {end:?}");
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
        let mesh = &strips(&rivers, &[], &[], (None, &[]), 2048.0, 512.0, &mut Vec::new())[0].1;
        let along: Vec<[f32; 2]> = mesh.custom1.chunks(4).map(|c| [c[0], c[1]]).collect();
        let swing: Vec<f32> = mesh.custom1.chunks(4).map(|c| c[3]).collect();
        let weight: Vec<f32> = mesh.custom.chunks(4).map(|c| c[2]).collect();
        // The brook: a spring; its end joins the river's middle.
        assert_eq!(along[0][0], 0.0);
        let brook = (2..along.len()).find(|&k| along[k][0] == 0.0).unwrap();
        assert!(along[brook - 1][1] >= JOINED);
        assert!(weight[..brook].iter().all(|&w| w == 0.4));
        // Drawn on to the river.
        let end = &mesh.positions[brook - 2];
        assert!((end[0] - 50.0).abs() < 1e-4 && (end[2] - 75.0).abs() < 1e-4, "{end:?}");
        // The river and the greater one are one strip, from a spring to where it ends, its weight easing from one to
        // the other where they meet.
        assert_eq!(along[along.len() - 1][1], 0.0);
        assert_eq!((weight[brook], weight[weight.len() - 1]), (1.0, 2.0));
        assert!(weight[brook..].windows(2).all(|w| w[1] >= w[0]));
        // Neither meanders where they meet: the brook's end, and the river where the brook meets it.
        assert_eq!(swing[brook - 1], 0.0);
        let at_brook = (brook..mesh.positions.len()).step_by(2).find(|&k| {
            let p = mesh.positions[k];
            (p[0] - 50.0).abs() < 1.0 && (p[2] - 75.0).abs() < 1e-3
        });
        assert_eq!(at_brook.map(|k| swing[k]), Some(0.0));
        assert!(swing[brook..].contains(&MOST_SWING));
    }

    #[test]
    fn a_river_along_a_border_is_drawn_on_it_and_a_crossing_one_is_not() {
        // A border along y = 20, a point a pixel, with a kink; and one across at x = 30.
        let borders = vec![
            (0..=40).map(|i| [i as f32, if i == 13 { 20.3 } else { 20.0 }]).collect(),
            (0..=40).map(|i| [30.0, i as f32]).collect::<Vec<[f32; 2]>>(),
        ];
        // A river wandering half a pixel either side of the first border for 20 pixels, then turning away across the
        // second.
        let points: Vec<[f32; 2]> = (0..=20)
            .map(|i| [i as f32, 20.0 + if i % 2 == 0 { 0.4 } else { -0.4 }])
            .chain([[25.0, 30.0], [35.0, 32.0]])
            .collect();
        let index = Borders::new(&borders);
        let (out, at) = index.follow(&points);
        assert_eq!(at.len(), points.len());
        assert!(at.windows(2).all(|w| w[1] >= w[0]));
        // Its ends stay; between them it lies on the border, kink and all.
        assert_eq!(out[0], points[0]);
        for i in 1..20 {
            let p = out[at[i]];
            assert!(p[1] >= 20.0 - 1e-4 && p[1] <= 20.3 + 1e-4, "{i}: {p:?}");
        }
        assert!(out.contains(&[13.0, 20.3]));
        // The stretch across the second border keeps its own course.
        assert_eq!(&out[out.len() - 2..], &[[25.0, 30.0], [35.0, 32.0]]);
        // Meanders calm on a border, not where a river crosses one.
        assert!(index.distance([13.0, 20.2], [1.0, 0.0]) < 0.2);
        assert!(index.distance([30.1, 10.0], [1.0, 0.0]).is_infinite());
        // A border ruled straight across the land, with no points between its ends, is no river's course.
        let ruled = vec![vec![[0.0, 20.0], [40.0, 20.0]]];
        let (kept, _) = Borders::new(&ruled).follow(&points);
        assert_eq!(kept, points);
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

    /// A field of `width` x 64 cells a map pixel each, its height at each column `fall(x)` metres.
    fn ground(width: usize, fall: impl Fn(f32) -> f32) -> HeightField {
        let metres = (0..64).flat_map(|_| (0..width).map(|x| fall(x as f32 + 0.5) as i16)).collect();
        HeightField { width, height: 64, cell: 1.0, metres }
    }

    #[test]
    fn a_river_braids_where_it_falls_steeply_and_runs_in_one_channel_on_the_plain() {
        let river = River { weight: 0.3, points: vec![[2.0, 32.0], [20.0, 32.3], [40.0, 31.8], [62.0, 32.0]] };
        let built = |field: Option<&HeightField>| {
            let mut bands = Vec::new();
            let tiles = strips(std::slice::from_ref(&river), &[], &[], (field, &[]), 2048.0, 512.0, &mut bands);
            (tiles[0].1.custom2.clone(), bands.remove(0))
        };
        // Some 0.5% (17 metres a map pixel), as the Piave falls across its fan: a gravel bed BED times wider than its
        // water again, braided, away from its ends.
        let (c, band) = built(Some(&ground(64, |x| 1200.0 - 17.0 * x)));
        let n = c.len() / 4;
        let middle = &c[4 * (n / 2)..4 * (n / 2) + 4];
        assert!((middle[1] - (1.0 + BED)).abs() < 0.05, "{middle:?}");
        assert_eq!(middle[2], 0.0, "a braided bed has no islands of its own");
        // The towns keep off the whole bed: its half width is the water's times its swelling and its bed.
        let k = band.points.len() / 2;
        let width = LEAST_WIDTH + WIDTH_PER_WEIGHT * 0.3;
        let at = &c[8 * k..8 * k + 4];
        assert!((band.half[k] - 0.5 * width * at[0] * at[1]).abs() < 1e-5);
        assert_eq!(band.swing[k], 0.0, "a braided river runs straight down its bed");
        // The middle Po's 0.02% (0.7 metres a map pixel): one channel, no islands; the upper Po's 0.1%: islands.
        let (flat, _) = built(Some(&ground(64, |x| 100.0 - 0.7 * x)));
        assert!(flat.chunks(4).all(|v| v[1] == 1.0 && v[2] < 0.01), "{:?}", &flat[..8]);
        let (upper, _) = built(Some(&ground(64, |x| 400.0 - 4.0 * x)));
        let middle = &upper[4 * (n / 2)..4 * (n / 2) + 4];
        assert!(middle[1] < 1.05 && middle[2] > 0.9, "{middle:?}");
        // No heights, no beds; and the width swells and narrows along it, never by more than a third.
        let (none, _) = built(None);
        assert!(none.chunks(4).all(|v| v[1] == 1.0 && v[2] == 0.0));
        let (least, most) = none.chunks(4).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v[0]), b.max(v[0])));
        assert!(least > 0.65 && most < 1.35 && most - least > 0.1, "{least} {most}");
    }

    #[test]
    fn a_bend_is_told_toward_its_inside() {
        // A quarter circle of radius 5 turning from +x toward +y: its inside is toward its centre at (0, 5).
        let points: Vec<[f32; 2]> = (0..=12)
            .map(|i| (i as f32 / 12.0) * std::f32::consts::FRAC_PI_2)
            .map(|a| [5.0 * a.sin(), 5.0 - 5.0 * a.cos()])
            .collect();
        let river = River { weight: 0.3, points };
        let tiles = strips(std::slice::from_ref(&river), &[], &[], (None, &[]), 2048.0, 512.0, &mut Vec::new());
        let mesh = &tiles[0].1;
        let n = mesh.positions.len() / 2;
        let pad = (n / 8).max(3);
        for k in pad..n - pad {
            let (push, bend) = ([mesh.custom[8 * k], mesh.custom[8 * k + 1]], mesh.custom2[8 * k + 3]);
            let p = mesh.positions[2 * k];
            let side = (push[0] * -p[0] + push[1] * (5.0 - p[2])).signum();
            // Relaxing pulls the curve in a little: its radius is about 5 still.
            assert!(bend * side > 0.15 && bend * side < 0.35, "{k}: {bend} {side}");
        }
    }

    #[test]
    fn sharp_corners_are_rounded_without_drifting_straight_legs() {
        let elbow = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]];
        let rounded = round_corners(&elbow, |_| false);
        let curve = smooth(&rounded, STEP);
        // The straight legs away from the elbow stay close to y = 0 and x = 4.
        assert!(curve.iter().filter(|p| p[0] < 2.5).all(|p| p[1].abs() < 0.2));
        assert!(curve.iter().filter(|p| p[1] > 1.5).all(|p| (p[0] - 4.0).abs() < 0.2));
        // Every turn along the smoothed curve is gentle (no polygonal kinks).
        for w in curve.windows(3) {
            let (u, v) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], [w[2][0] - w[1][0], w[2][1] - w[1][1]]);
            let cos = (u[0] * v[0] + u[1] * v[1]) / (u[0].hypot(u[1]) * v[0].hypot(v[1])).max(1e-9);
            assert!(cos.clamp(-1.0, 1.0).acos() < 0.35, "{w:?}");
        }
    }
}
