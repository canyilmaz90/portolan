//! A port's harbour works (P-60; the user, 3 December: "Didn't you update the coastal cities in P-58?? I think they
//! still have big buildings"). A great port is built as the inland towns are (`inland::town`, its houses `FINE`), and
//! its harbour beside it at the same measure: where `towns-1490.json` surveys it (Genoa's, Naples'), its moles, its
//! lights, its islets, its arsenal and its quay as they stood in 1490, laid as the town is (`Survey`); elsewhere as its
//! coast makes it (`by_rule`, after `haven_of`: the moles out from its walls' ends round a basin, or one mole across a
//! bay, or two short ones closing an inlet).
//!
//! Its ships, cranes and goods are built at the old measure and drawn `SHIPS` times as large (`scaled`), so that a
//! galley is some forty metres long as the houses are some seven metres wide, each as much larger than life.

use super::inland::Survey;
use super::*;

/// How much smaller than the old ports drew them its ships, cranes and goods are drawn: a galley some 0.12 of the
/// layout long (some 40 metres in life, drawn as the houses are), a carrack a little less.
const SHIPS: f32 = 0.33;

/// What a surveyed harbour holds (`towns-1490.json`'s `laid.harbour`).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Works {
    /// Its moles (rubble below, a stone top, a parapet toward the sea), each from its root out to its head.
    #[serde(default)]
    moles: Vec<Mole>,
    /// Its lights and sea towers, each on its rock.
    #[serde(default)]
    lights: Vec<Light>,
    /// Islets the map's coast is too coarse to hold (Naples' Megaride, under Castel dell'Ovo), with a causeway to the
    /// shore if they had one.
    #[serde(default)]
    islets: Vec<Islet>,
    /// The arsenal's shore (its sheds along it, open to the water), from one end to the other.
    #[serde(default)]
    arsenal: Vec<[f32; 2]>,
    /// The quay along the waterfront, from one end to the other.
    #[serde(default)]
    quay: Vec<[f32; 2]>,
    /// Landing piers out from the quay (each from its root out).
    #[serde(default)]
    piers: Vec<Vec<[f32; 2]>>,
    /// Where great ships ride at anchor in the harbour.
    #[serde(default)]
    anchorage: Vec<[f32; 2]>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mole {
    line: Vec<[f32; 2]>,
    /// Across its top, metres.
    wide: f32,
    /// What stands at its head: `light` (a lantern tower), `tower` (a small round tower), or nothing.
    #[serde(default)]
    head: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Light {
    at: [f32; 2],
    /// Its tower's side and height, metres; its rock's radius.
    side: f32,
    high: f32,
    #[serde(default)]
    rock: f32,
    /// A lantern on its top (a light, not a sea tower).
    #[serde(default)]
    lantern: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Islet {
    outline: Vec<[f32; 2]>,
    /// Where the castle it bears stands (its front), about which both are drawn at the great buildings' measure.
    #[serde(default)]
    anchor: Option<[f32; 2]>,
    /// Its rock's height over the water, metres.
    high: f32,
    /// The causeway to it, from the shore.
    #[serde(default)]
    causeway: Vec<[f32; 2]>,
}

/// What a harbour's stone and its town's roofs are.
pub(super) struct Stones {
    pub pale: Rgb,
    pub tiles: Rgb,
}

/// The sails' and hulls' colours.
const COLORS: Rgb = [0.74, 0.14, 0.12];
const RUBBLE: Rgb = [0.56, 0.5, 0.41];

fn in_water(ground: &Ground, p: P2) -> bool {
    ground.shore(p) < -0.02
}

/// A mole along `path`, `wide` across its top, `high` over the water, its parapet on the side away from `inside`
/// (the harbour's water).
fn mole(out: &mut Geometry, path: &[P2], wide: f32, high: f32, inside: P2, pale: Rgb) {
    for pair in path.windows(2) {
        if length(sub(pair[1], pair[0])) < 1e-4 {
            continue;
        }
        let along = mul(unit(sub(pair[1], pair[0])), 0.2 * wide);
        let (p, q) = (sub(pair[0], along), add(pair[1], along));
        let across = unit(turn(sub(q, p)));
        let foot = lerp(p, q, 0.5);
        let sea = if dot(across, sub(foot, inside)) > 0.0 { across } else { mul(across, -1.0) };
        let band = |near: f32, far: f32| {
            [add(p, mul(sea, near)), add(q, mul(sea, near)), add(q, mul(sea, far)), add(p, mul(sea, far))]
        };
        let h = 0.5 * wide;
        // Weathered stone over its rubble, wet and dark at the water.
        let top = mix_rgb(pale, RUBBLE, 0.55);
        out.prism(foot, &band(-1.25 * h, 1.4 * h), -0.02, 0.3 * high, shade(RUBBLE, 0.8), STONE);
        out.prism(foot, &band(-h, h), -0.02, high, top, STONE);
        out.prism(foot, &band(0.72 * h, h), high, 1.7 * high, shade(top, 0.92), STONE);
    }
}

/// A lantern tower at `at`: a square battlemented shaft on its rock, its light in a little lantern on top under lead
/// (the Lanterna of Genoa before 1543: Cristoforo de Grassi's view of 1481 draws it a tall square tower on the
/// Capo di Faro, its fire in a lantern on its top).
fn light(out: &mut Geometry, at: P2, way: P2, (side, high, rock): (f32, f32, f32), lantern: bool, s: &Stones) {
    let angle = PI / 4.0 + way[1].atan2(way[0]);
    if rock > 0.0 {
        let base = ngon(at, rock, 9, 0.3);
        out.prism(at, &base, -0.02, 0.4 * side, shade(RUBBLE, 0.9), STONE);
    }
    let low = if rock > 0.0 { 0.4 * side } else { 0.0 };
    let shaft = ngon(at, side * std::f32::consts::FRAC_1_SQRT_2, 4, angle);
    out.walls(at, &shaft, low, high, s.pale, STONE, (BAY * 0.4, STOREY * 0.4, 0.0), 0.62);
    let crown = ngon(at, 1.15 * side * std::f32::consts::FRAC_1_SQRT_2, 4, angle);
    let merlon = 0.12 * side;
    out.walls(at, &crown, 0.9 * high, high + merlon, s.pale, BATTLEMENT, (merlon, 0.1 * high, 0.0), 0.78);
    out.top(at, &crown, high, shade(s.pale, 0.8), STONE);
    if lantern {
        let upper = ngon(at, 0.45 * side, 8, 0.0);
        out.walls(at, &upper, high, high + 0.4 * side, s.pale, ARCADE, (0.2 * side, 0.4 * side, 0.0), 0.9);
        out.dome(at, at, 0.48 * side, 8, 0.0, high + 0.4 * side, 0.35 * side, LEAD_GREY, LEAD);
    }
}

/// A great ship, a galley or a boat at `at` heading `way`, built at the old ports' measure and drawn `SHIPS` times
/// as large.
fn ship(out: &mut Geometry, at: P2, way: P2, kind: u8, set: bool, rng: &mut Rng) {
    let mut soil = Geometry::default();
    scaled(out, &mut soil, at, SHIPS, |out, _| match kind {
        0 => carrack(out, at, way, rng.range(0.34, 0.42), set, COLORS, rng),
        1 => galley(out, at, way, 0.38, set, false, COLORS, rng),
        _ => boat(out, at, way, rng.range(0.1, 0.13), if set { Some(true) } else { None }, rng),
    });
}

/// Goods and a crane on a quay or pier at the old measure, drawn as the ships are.
fn goods(out: &mut Geometry, at: P2, deck: f32, rng: &mut Rng) {
    let mut soil = Geometry::default();
    scaled(out, &mut soil, at, SHIPS, |out, _| cargo(out, at, deck / SHIPS, rng));
}

fn crane_at(out: &mut Geometry, at: P2, way: P2) {
    let mut soil = Geometry::default();
    scaled(out, &mut soil, at, SHIPS, |out, _| crane(out, at, way));
}

/// A stone quay along `line` (on the water's edge as drawn), `wide` across and `high` over the water, with goods on it.
fn quay(out: &mut Geometry, ground: &Ground, line: &[P2], wide: f32, high: f32, s: &Stones, rng: &mut Rng) {
    for pair in line.windows(2) {
        let (p, q) = (pair[0], pair[1]);
        if length(sub(q, p)) < 1e-4 {
            continue;
        }
        let n = mul(unit(turn(sub(q, p))), 0.5 * wide);
        let toward_land = if ground.shore(add(lerp(p, q, 0.5), n)) > ground.shore(sub(lerp(p, q, 0.5), n)) {
            n
        } else {
            mul(n, -1.0)
        };
        let stretch = [sub(p, toward_land), sub(q, toward_land), add(q, toward_land), add(p, toward_land)];
        let foot = lerp(p, q, 0.5);
        let stone = mix_rgb(s.pale, RUBBLE, 0.45);
        out.walls(foot, &stretch, -0.02, high, shade(stone, 0.85), STONE, (BAY * 0.4, STOREY * 0.4, 0.0), 0.7);
        out.top(foot, &stretch, high, stone, STONE);
        if rng.chance(0.35) {
            goods(out, foot, high, rng);
        }
    }
}

/// The point on the water's edge as drawn nearest `p`.
fn on_shore(ground: &Ground, p: P2) -> P2 {
    let mut q = p;
    for _ in 0..30 {
        let d = ground.shore(q);
        if d.abs() < 0.004 {
            break;
        }
        let g = ground.inland(q);
        q = sub(q, mul(g, (d / dot(g, g).max(0.05)).clamp(-0.1, 0.1)));
    }
    q
}

/// The way out to sea from the water's edge at `p`, as the drawn shore turns there.
fn seaward(ground: &Ground, p: P2) -> P2 {
    unit(mul(ground.inland(p), -1.0))
}

/// The drawn shore from `a` to `b` (the points on the water's edge nearest them, and between them along it).
fn along_shore(ground: &Ground, a: P2, b: P2) -> Vec<P2> {
    let n = (length(sub(b, a)) / 0.05).ceil().max(1.0) as usize;
    (0..=n).map(|k| on_shore(ground, lerp(a, b, k as f32 / n as f32))).collect()
}

/// A surveyed harbour (`Works`), laid as its town is (`survey`); `grand` the town's great buildings' measure (a
/// layout unit a metre across, and up).
pub(super) fn laid(out: &mut Geometry, ground: &Ground, survey: &Survey, works: &Works, s: &Stones, rng: &mut Rng) {
    let per_m = survey.per_m;
    // Heights as its great buildings are drawn (`named`'s `Mason::v` at the town's `grand`).
    let up = 1.25 * 1.6 * per_m;
    let harbour_middle = {
        let all: Vec<P2> = works.anchorage.iter().map(|p| survey.place(*p)).collect();
        if all.is_empty() {
            works.moles.iter().find_map(|m| m.line.last()).map_or([0.0, 0.0], |p| survey.place(*p))
        } else {
            middle(&all)
        }
    };
    for m in &works.moles {
        let path: Vec<P2> = m.line.iter().map(|p| survey.place(*p)).collect();
        if path.len() < 2 {
            continue;
        }
        mole(out, &path, m.wide * per_m, 3.0 * up, harbour_middle, s.pale);
        let head = path[path.len() - 1];
        let way = unit(sub(head, path[path.len() - 2]));
        match m.head.as_str() {
            "light" => light(out, head, way, (9.0 * per_m * 1.6, 30.0 * up, 0.0), true, s),
            "tower" => {
                out.prism(head, &ngon(head, 0.8 * m.wide * per_m, 10, 0.0), -0.02, 3.0 * up, s.pale, STONE);
                out.tower(&ngon(head, 6.0 * 1.6 * per_m, 8, 0.0), 14.0 * up, s.pale, Some((5.0 * up, s.tiles)));
            }
            _ => {}
        }
    }
    for l in &works.lights {
        let at = survey.place(l.at);
        light(out, at, [1.0, 0.0], (l.side * 1.6 * per_m, l.high * up, l.rock * per_m), l.lantern, s);
    }
    for islet in &works.islets {
        let outline: Vec<P2> = islet.outline.iter().map(|p| survey.place(*p)).collect();
        if outline.len() < 3 {
            continue;
        }
        // The rock at the measure of the castle it bears (its great buildings' `grand`, 1.6, about the castle's own
        // place), so the castle stands on it as it did, not over the sea.
        let about = islet.anchor.map_or_else(|| middle(&outline), |a| survey.place(a));
        let outline: Vec<P2> = outline.iter().map(|p| add(about, mul(sub(*p, about), 1.6))).collect();
        let c = middle(&outline);
        out.prism(c, &outline, -0.02, islet.high * up, rgb(0.37, 0.34, 0.29), STONE);
        // Its causeway from the rock to the shore it leads to (Santa Lucia, under Pizzofalcone), however far the
        // shore is drawn.
        if let Some(land) = islet.causeway.first().map(|p| survey.place(*p)) {
            let way = unit(sub(land, c));
            let mut from = c;
            while within(&outline, from) && length(sub(from, c)) < 2.0 {
                from = add(from, mul(way, 0.01));
            }
            let mut to = from;
            while ground.shore(to) < 0.03 && length(sub(to, from)) < 1.5 {
                to = add(to, mul(way, 0.01));
            }
            let to = add(to, mul(way, 0.02));
            mole(out, &[sub(from, mul(way, 0.03)), lerp(from, to, 0.5), to], 9.0 * per_m, 2.5 * up, c, s.pale);
        }
    }
    if works.quay.len() >= 2 {
        let line: Vec<P2> = works.quay.iter().map(|p| survey.place(*p)).collect();
        let mut drawn = Vec::new();
        for pair in line.windows(2) {
            drawn.extend(along_shore(ground, pair[0], pair[1]));
        }
        quay(out, ground, &drawn, 10.0 * per_m, 2.0 * up, s, rng);
    }
    for pier in &works.piers {
        let path: Vec<P2> = pier.iter().map(|p| survey.place(*p)).collect();
        if path.len() < 2 {
            continue;
        }
        mole(out, &path, 12.0 * per_m, 2.0 * up, harbour_middle, s.pale);
        let (root, end) = (path[0], path[path.len() - 1]);
        let way = unit(sub(end, root));
        crane_at(out, add(lerp(root, end, 0.15), mul(turn(way), 0.03)), way);
        goods(out, lerp(root, end, 0.6), 2.0 * up, rng);
        // (Alongside, clear of the pier: its half width, a galley's half beam and a little water between.)
        let off = 6.0 * per_m + 0.045;
        for hand in [-1.0, 1.0] {
            let at = add(lerp(root, end, 0.6), mul(turn(way), hand * off));
            if rng.chance(0.75) && in_water(ground, at) {
                ship(out, at, mul(way, rng.pick(&[-1.0, 1.0])), 1, false, rng);
            }
        }
    }
    if works.arsenal.len() >= 2 {
        let line: Vec<P2> = works.arsenal.iter().map(|p| survey.place(*p)).collect();
        arsenal(out, ground, &line, (per_m, up), s, rng);
    }
    // The ships ride at anchor clear of the moles and piers (a great ship some 0.16 long at the ships' measure: its
    // half length and a little water from the stone), moved off one that its anchorage lies on.
    let works_lines: Vec<(Vec<P2>, f32)> = works
        .moles
        .iter()
        .map(|m| (m.line.iter().map(|p| survey.place(*p)).collect::<Vec<P2>>(), 0.5 * m.wide * per_m))
        .chain(works.piers.iter().map(|l| (l.iter().map(|p| survey.place(*p)).collect::<Vec<P2>>(), 6.0 * per_m)))
        .filter(|(l, _)| l.len() >= 2)
        .collect();
    let gap = |p: P2| works_lines.iter().map(|(l, half)| away(l, p) - half).fold(f32::MAX, f32::min);
    let wind = rng.range(0.0, TAU);
    for p in &works.anchorage {
        let mut at = survey.place(*p);
        for _ in 0..40 {
            if gap(at) >= 0.11 {
                break;
            }
            let e = 0.01;
            let push =
                [gap(add(at, [e, 0.0])) - gap(sub(at, [e, 0.0])), gap(add(at, [0.0, e])) - gap(sub(at, [0.0, e]))];
            at = add(at, mul(unit(add(push, [1e-6, 0.0])), 0.015));
        }
        if in_water(ground, at) && gap(at) >= 0.11 {
            let lying = wind + rng.range(-0.2, 0.2);
            ship(out, at, [lying.cos(), lying.sin()], 0, false, rng);
        }
    }
    boats(out, ground, harbour_middle, 1.8, &gap, rng);
}

/// The arsenal: its long sheds side by side behind their own slipways, open to the water, along `line`.
fn arsenal(out: &mut Geometry, ground: &Ground, line: &[P2], (per_m, up): (f32, f32), s: &Stones, rng: &mut Rng) {
    let path = Line::new(line.to_vec());
    let bay = 14.0 * per_m * 1.6;
    let mut a = 0.5 * bay;
    let brick = rgb(0.72, 0.56, 0.42);
    while a + 0.5 * bay < path.length() {
        let (p, u) = path.at(a);
        let n = turn(u);
        let inland =
            if ground.shore(add(p, mul(n, 0.05))) > ground.shore(sub(p, mul(n, 0.05))) { n } else { mul(n, -1.0) };
        let (front, back) = (add(p, mul(inland, 0.01)), add(p, mul(inland, 0.01 + 60.0 * per_m * 1.6)));
        let half = mul(u, 0.45 * bay);
        let shed = [sub(front, half), add(front, half), add(back, half), sub(back, half)];
        if shed.iter().all(|q| ground.shore(*q) > -0.01) {
            out.hall(&shed, 9.0 * up, brick, BRICK, 4.5 * up, shade(s.tiles, rng.range(0.92, 1.05)), false);
        }
        a += bay;
    }
}

/// Fishing boats and lighters off the shore about `at`, within `reach`.
fn boats(out: &mut Geometry, ground: &Ground, at: P2, reach: f32, clear: &dyn Fn(P2) -> f32, rng: &mut Rng) {
    let mut drawn: Vec<P2> = Vec::new();
    for _ in 0..60 {
        if drawn.len() >= 10 {
            break;
        }
        let p = add(at, [rng.range(-reach, reach), rng.range(-reach, reach)]);
        if ground.shore(p) < -0.06 && clear(p) > 0.06 && drawn.iter().all(|d| length(sub(*d, p)) > 0.12) {
            let heading = rng.range(0.0, TAU);
            ship(out, p, [heading.cos(), heading.sin()], 2, rng.chance(0.4), rng);
            drawn.push(p);
        }
    }
}

/// The harbour the seat or the small town at `site` had built by 1490, as its evidence gives it
/// (`harbours-1490.json`, `haven_of`): none where the file lists none, or no port.
pub(super) fn of(ground: &Ground, site: &Site) -> Option<(Haven, f32, Frame, &'static super::evidence::Port)> {
    let port = super::evidence::port(ground.lat_lon(site.at), site.is_town)?;
    let half = if site.is_town { small_walled(site.pop as f32) + 0.4 } else { town_half(site.pop as f32) };
    // (By the water: with room along the shore in its own county.)
    let frame = Frame::new(ground, site.at, 2.0 * half + 2.6).filter(|frame| {
        let (west, east) = frame.room(ground, site.county, half);
        (east - west - 1.0) / 2.0 >= 0.9
    })?;
    let (haven, hand) = haven_of(ground, &frame, site, half, port)?;
    Some((haven, hand, frame, port))
}

/// A harbour its survey does not give, built as its evidence says (`haven_of`, the port's `works`) along its coast:
/// the town's waterfront the stretch of the shore within its walls (`ring`); its mole across a bay from its open
/// hand, or two short ones closing an inlet with the chain between them; a quay along it where it had quays; landing
/// piers with cranes and galleys where it had piers; a light on its mole's head where it had a lighthouse, a tower
/// where a fort guarded it; ships at anchor and boats.
#[allow(clippy::too_many_arguments)]
pub(super) fn by_rule(
    out: &mut Geometry,
    ground: &Ground,
    (haven, hand, frame, port): (Haven, f32, Frame, &super::evidence::Port),
    ring: &[P2],
    walled: f32,
    lee: Option<(P2, Option<P2>)>,
    s: &Stones,
    rng: &mut Rng,
) {
    // The waterfront: the stretch of the shore along the town (within some way of its walls: a town whose walls stand
    // back from the water has its harbour before them); where its harbour of 1490 is known to have lain in the lee of
    // its headland (Ancona's, west of the Monte Guasco behind Trajan's mole), only the shore there.
    let near_lee = |p: P2| lee.is_none_or(|(at, _)| length(sub(p, at)) < (0.55 * walled).clamp(0.6, 1.4));
    let mut front: Vec<f32> = Vec::new();
    let mut k = -6.0;
    while k <= 6.0 {
        let p = add(frame.shore(k), mul(frame.inland(k), 0.08));
        if (within(ring, p) || away(ring, p) < 0.25) && near_lee(frame.shore(k)) {
            front.push(k);
        }
        k += 0.05;
    }
    let (Some(&s0), Some(&s1)) = (front.first(), front.last()) else {
        return;
    };
    if s1 - s0 < 0.4 {
        return;
    }
    let (mid, span) = (0.5 * (s0 + s1), 0.5 * (s1 - s0) + 0.05);
    // (Its basin as deep as its waterfront is long.)
    let basin = (0.5 * (s1 - s0)).clamp(0.5, 1.2);
    // (The great mole from the end of the waterfront where it stood, if that is known.)
    let hand = match lee.and_then(|(_, m)| m) {
        Some(m) if length(sub(frame.shore(s0), m)) < length(sub(frame.shore(s1), m)) => -1.0,
        Some(_) => 1.0,
        None => hand,
    };
    // A mole as they were built: a short arm of rubble out from the shore, leaning toward the basin it shelters, then
    // turned across its mouth; each leg a little crooked where the stone was tipped, never an arc drawn with
    // compasses. In the frame's own terms (along the shore, out from it), so it follows the coast's bends.
    let arm = |hand: f32, reach: f32, turned: f32, rng: &mut Rng| -> Vec<P2> {
        let root = on_shore(ground, frame.shore(if hand < 0.0 { s0 } else { s1 }));
        let middle = on_shore(ground, frame.shore(mid));
        let out_to = seaward(ground, root);
        // (Toward the middle of the waterfront, square to the way out.)
        let toward = sub(middle, root);
        let toward = unit(sub(toward, mul(out_to, dot(toward, out_to))));
        let lean = rng.range(0.12, 0.3);
        let bend = turned + rng.range(-0.15, 0.15);
        let legs = [
            (unit(add(mul(out_to, lean.cos()), mul(toward, lean.sin()))), reach * rng.range(0.45, 0.6)),
            (unit(add(mul(out_to, bend.cos()), mul(toward, bend.sin()))), reach * rng.range(0.55, 0.75)),
        ];
        let mut path = vec![root];
        let (mut at, mut wobble) = (root, 0.0f32);
        for (way, long) in legs {
            let steps = (long / 0.03).ceil().max(2.0) as usize;
            for _ in 0..steps {
                wobble = (wobble + rng.range(-0.004, 0.004)).clamp(-0.012, 0.012);
                at = add(at, add(mul(way, long / steps as f32), mul(turn(way), 0.4 * wobble)));
                if path.len() > 3 && !in_water(ground, at) {
                    return path;
                }
                path.push(at);
            }
        }
        path
    };
    let (outer, inner) = match haven {
        Haven::Inlet => (arm(hand, basin * 0.5, 0.75, rng), arm(-hand, basin * 0.5, 0.75, rng)),
        Haven::Bay => (arm(hand, basin * 0.95, 1.25, rng), vec![]),
        Haven::Canal(_) | Haven::Quay => (vec![], vec![]),
    };
    let inside = frame.at(mid, -0.45 * basin);
    // A mole some 25 metres across and 3 high, as the town's great buildings are drawn.
    let m = 1.0 / ground.metres_a_unit(frame.at(mid, 0.0));
    let (per_m, up) = (2.5 * m, 1.25 * 1.6 * 2.5 * m);
    for path in [&outer, &inner] {
        if path.len() > 1 {
            mole(out, path, 18.0 * per_m, 3.0 * up, inside, s.pale);
        }
    }
    if outer.len() > 5 && port.has("lighthouse") {
        let head = outer[outer.len() - 1];
        light(out, head, unit(sub(head, outer[outer.len() - 2])), (9.0 * 1.6 * per_m, 30.0 * up, 0.0), true, s);
    } else if outer.len() > 5 && port.has("sea-fort") {
        let head = outer[outer.len() - 1];
        out.tower(&ngon(head, 6.0 * 1.6 * per_m, 8, 0.0), 14.0 * up, s.pale, Some((5.0 * up, s.tiles)));
    }
    if inner.len() > 4 && port.has("sea-fort") {
        let head = inner[inner.len() - 1];
        out.tower(&ngon(head, 6.0 * 1.6 * per_m, 8, 0.0), 14.0 * up, s.pale, Some((5.0 * up, s.tiles)));
    }
    if haven == Haven::Inlet && outer.len() > 2 && inner.len() > 2 {
        let (a, b) = (outer[outer.len() - 1], inner[inner.len() - 1]);
        let links = (length(sub(b, a)) / 0.012) as usize;
        for k in 2..links.saturating_sub(1) {
            let at = lerp(a, b, k as f32 / links as f32);
            out.prism(at, &ngon(at, 0.003, 6, 0.0), -0.01, 0.003, rgb(0.2, 0.16, 0.12), WOOD);
        }
    }
    if let Haven::Canal(c) = haven {
        for (k, side) in [-0.04, 0.04].into_iter().enumerate() {
            let (from, to) = (frame.at(c + side, 0.03), frame.at(c + side, -0.35));
            let mut soil = Geometry::default();
            scaled(out, &mut soil, lerp(from, to, 0.5), SHIPS, |out, _| {
                let m = lerp(from, to, 0.5);
                inland::jetty(out, add(m, mul(sub(from, m), 1.0 / SHIPS)), add(m, mul(sub(to, m), 1.0 / SHIPS)));
            });
            if k == 0 {
                out.tower(&ngon(to, 0.012, 8, 0.0), 10.0 * up, s.pale, Some((4.0 * up, s.tiles)));
            }
        }
    }
    // The quay along the waterfront, and landing piers out from it.
    let shore: Vec<P2> =
        (0..=((s1 - s0) / 0.05) as usize).map(|k| on_shore(ground, frame.shore(s0 + 0.05 * k as f32))).collect();
    if port.has("quays") {
        quay(out, ground, &shore, 10.0 * per_m, 2.0 * up, s, rng);
    }
    let count = if port.has("piers") { 3 } else { 0 };
    for k in 0..count {
        let at_s = s0 + (s1 - s0) * (k as f32 + 0.5) / count as f32 + rng.range(-0.04, 0.04);
        let from = on_shore(ground, frame.shore(at_s));
        let way = seaward(ground, from);
        let end = add(from, mul(way, rng.range(0.18, 0.26).min(0.5 * basin)));
        if !in_water(ground, end) || !in_water(ground, lerp(from, end, 0.5)) {
            continue;
        }
        mole(out, &[from, end], 12.0 * per_m, 2.0 * up, add(from, mul(turn(way), 1.0)), s.pale);
        if k % 2 == 0 {
            crane_at(out, add(lerp(from, end, 0.12), mul(turn(way), 0.03)), way);
        }
        goods(out, lerp(from, end, 0.6), 2.0 * up, rng);
        for hand in [-1.0, 1.0] {
            let at = add(lerp(from, end, 0.62), mul(turn(way), hand * (6.0 * per_m + 0.045)));
            if rng.chance(0.6) && in_water(ground, at) {
                ship(out, at, mul(way, rng.pick(&[-1.0, 1.0])), 1, false, rng);
            }
        }
    }
    // Ships riding at anchor in the basin, and boats.
    let sheltered: Vec<P2> = if haven == Haven::Bay {
        outer.iter().copied().chain([frame.at(mid - hand * span, 0.0)]).collect()
    } else {
        outer.iter().chain(inner.iter().rev()).copied().collect()
    };
    let wind = rng.range(0.0, TAU);
    let mut riding: Vec<P2> = Vec::new();
    let anchored = 3;
    for _ in 0..anchored * 14 {
        if riding.len() >= anchored {
            break;
        }
        let at = frame.at(mid + rng.range(-0.8, 0.8) * span, -rng.range(0.25, basin - 0.1));
        let harboured = sheltered.len() < 3 || within(&sheltered, at);
        if harboured
            && ground.shore(at) < -0.15
            && away(&outer, at) > 0.14
            && away(&inner, at) > 0.14
            && riding.iter().all(|r| length(sub(*r, at)) > 0.2)
        {
            riding.push(at);
            let lying = wind + rng.range(-0.2, 0.2);
            ship(out, at, [lying.cos(), lying.sin()], 0, false, rng);
        }
    }
    let clear = |p: P2| away(&outer, p).min(away(&inner, p)) - 9.0 * per_m;
    boats(out, ground, frame.at(mid, -0.5 * basin), 0.6 * (span + basin), &clear, rng);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds every small town the evidence gives a cathedral (a see of 1490) from the map's own data and counts those
    /// whose cathedral found no room (`cargo test --release -p portolan-mapmesh small_cathedrals_audit -- --ignored
    /// --nocapture`).
    #[test]
    #[ignore]
    fn small_cathedrals_audit() {
        use std::io::Read;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let zst = |rel: &str| {
            let mut out = Vec::new();
            ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(root.join(rel)).unwrap())
                .unwrap()
                .read_to_end(&mut out)
                .unwrap();
            out
        };
        let ids = zst("godot/data/map/county_ids.rg8.zst");
        let coast = zst("godot/data/map/coast.r8.zst");
        let heights =
            HeightField::from_row_deltas(&zst("godot/data/terrain/height.i16.zst"), 16384, 8192, 0.5).unwrap();
        let relief = HeightField::from_row_deltas(&zst("godot/data/terrain/relief.i16.zst"), 8192, 4096, 1.0).unwrap();
        let places = crate::parse_places(&zst("godot/data/map/places.bin.zst")).unwrap();
        let (mut stood, mut dropped, mut unmatched) = (0, Vec::new(), 0);
        for (k, p) in places.places.iter().filter(|p| p.kind == crate::places::PLACE_TOWN).enumerate() {
            let at = [p.x, p.y];
            let ground = Ground {
                width: 8192,
                height: 4096,
                ids: &ids,
                coast: &coast,
                zero: 128.0,
                steps: 12.0,
                heights: &heights,
                relief: &relief,
                anchor: at,
                scale: 0.37,
                wet: None,
            };
            let Some(marks) = super::super::evidence::small(ground.lat_lon(at)) else { continue };
            if marks.cathedral.is_none() {
                continue;
            }
            let site = Site {
                at,
                county: p.county,
                pop: p.pop,
                seed: k as u32,
                walls: if p.walls == crate::places::WALLS_UNKNOWN { 0 } else { p.walls },
                links: vec![],
                roads: vec![],
                near: vec![],
                style: TUSCAN,
                special: 0,
                is_town: true,
                circle: 0.0,
                evidence: p.evidence,
            };
            if city(&ground, &site).is_none() {
                unmatched += 1;
                continue;
            }
            if super::super::inland::NAMED_BUILT.with(|b| b.borrow().iter().any(|f| f == "church")) {
                stood += 1;
            } else {
                dropped.push(p.name.clone());
            }
        }
        println!(
            "small cathedrals: {stood} stood, {} dropped {:?}, {unmatched} towns not built",
            dropped.len(),
            dropped
        );
    }

    /// Builds the great ports from the map's own data and prints what each holds (`cargo test --release -p
    /// portolan-mapmesh ports_audit -- --ignored --nocapture`; PORTS=genoa,naples to pick some).
    #[test]
    #[ignore]
    fn ports_audit() {
        use std::io::Read;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let zst = |rel: &str| {
            let mut out = Vec::new();
            ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(root.join(rel)).unwrap())
                .unwrap()
                .read_to_end(&mut out)
                .unwrap();
            out
        };
        let ids = zst("godot/data/map/county_ids.rg8.zst");
        let coast = zst("godot/data/map/coast.r8.zst");
        let heights =
            HeightField::from_row_deltas(&zst("godot/data/terrain/height.i16.zst"), 16384, 8192, 0.5).unwrap();
        let relief = HeightField::from_row_deltas(&zst("godot/data/terrain/relief.i16.zst"), 8192, 4096, 1.0).unwrap();
        let ports = [
            ("genoa", 8.93, 44.41, 55_700, LIGURIAN),
            ("naples", 14.25, 40.85, 123_000, SOUTHERN),
            ("ancona", 13.51, 43.62, 66_600, ROMAN),
            ("palermo", 13.36, 38.12, 318_800, SOUTHERN),
            ("savona", 8.475, 44.31, 41_700, LIGURIAN),
            ("venice", 12.295, 45.48, 230_600, VENETIAN),
            ("chiavari", 9.32, 44.32, 13_900, LIGURIAN),
        ];
        let pick = std::env::var("PORTS").unwrap_or_default();
        // (SEATS=name:lon:lat:pop:style,... builds those instead, and prints what great buildings each stood.)
        let seats: Vec<(String, f32, f32, u32, u8)> = std::env::var("SEATS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|s| {
                let f: Vec<&str> = s.split(':').collect();
                Some((
                    f.first()?.to_string(),
                    f.get(1)?.parse().ok()?,
                    f.get(2)?.parse().ok()?,
                    f.get(3)?.parse().ok()?,
                    f.get(4)?.parse().ok()?,
                ))
            })
            .collect();
        let ports: Vec<(String, f32, f32, u32, u8)> = if seats.is_empty() {
            ports.iter().map(|(n, lon, lat, pop, style)| (n.to_string(), *lon, *lat, *pop, *style)).collect()
        } else {
            seats
        };
        for (name, lon, lat, pop, style) in ports {
            let name = name.as_str();
            if !pick.is_empty() && !pick.split(',').any(|p| p == name) {
                continue;
            }
            let w = 8192.0f32;
            let miller = |d: f32| 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * d.to_radians()).tan().ln();
            let at = [(lon + 180.0) / 360.0 * w, (miller(84.0) - miller(lat)) * (w / TAU)];
            let ground = Ground {
                width: 8192,
                height: 4096,
                ids: &ids,
                coast: &coast,
                zero: 128.0,
                steps: 12.0,
                heights: &heights,
                relief: &relief,
                anchor: at,
                scale: 0.37,
                wet: None,
            };
            let site = Site {
                at,
                county: ground.county(at),
                pop,
                seed: 7,
                walls: 2,
                links: vec![],
                roads: vec![],
                near: vec![],
                style,
                special: if name == "venice" { VENICE } else { 0 },
                is_town: false,
                circle: 0.0,
                evidence: 0,
            };
            let t = std::time::Instant::now();
            let built = city(&ground, &site);
            let ms = t.elapsed().as_millis();
            let marks = super::evidence::seat(ground.lat_lon(site.at)).map_or(0, |m| m.buildings.len());
            println!(
                "{name}: {marks} in the evidence; stood {:?} and {:?}",
                super::inland::NAMED_BUILT.with(|b| b.borrow().clone()),
                super::inland::BUILT.with(|b| b.borrow().clone())
            );
            match built {
                None => println!("{name}: none ({ms} ms)"),
                Some(c) => {
                    let all: Vec<&[f32; 3]> =
                        c.standing.positions.iter().chain(&c.near.positions).chain(&c.far.positions).collect();
                    let nan = all.iter().filter(|p| p.iter().any(|v| !v.is_finite())).count();
                    for (label, g) in [("standing", &c.standing), ("near", &c.near), ("far", &c.far)] {
                        if let Some(k) = g.positions.iter().position(|p| p.iter().any(|v| !v.is_finite())) {
                            println!(
                                "  {label} not finite at {k}: {:?} color {:?} foot {:?}",
                                g.positions[k], g.colors[k], g.feet[k]
                            );
                        }
                    }
                    let (lo, hi) = all
                        .iter()
                        .filter(|p| p.iter().all(|v| v.is_finite()))
                        .fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
                            ([lo[0].min(p[0]), lo[1].min(p[2])], [hi[0].max(p[0]), hi[1].max(p[2])])
                        });
                    if let Ok(dir) = std::env::var("PLAN") {
                        plan(&format!("{dir}/plan-{name}.ppm"), &ground, &c, lo, hi);
                    }
                    println!(
                        "{name}: {ms} ms, standing {} near {} far {} ground {}, {} not finite, from {:?} to {:?} \
                         (seat {:?}), {} houses",
                        c.standing.positions.len(),
                        c.near.positions.len(),
                        c.far.positions.len(),
                        c.ground.positions.len(),
                        nan,
                        lo,
                        hi,
                        at,
                        houses_built()
                    );
                }
            }
        }
    }

    /// A plan from above of what `c` stands and lays (the highest wins), the water blue: a PPM at `path`.
    fn plan(path: &str, ground: &Ground, c: &City, lo: [f32; 2], hi: [f32; 2]) {
        let size = 1600usize;
        let span = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        let px = |x: f32, z: f32| ((x - lo[0]) / span * size as f32, (z - lo[1]) / span * size as f32);
        let mut img = vec![[0u8; 3]; size * size];
        let mut top = vec![f32::MIN; size * size];
        for j in 0..size {
            for i in 0..size {
                let real =
                    [lo[0] + (i as f32 + 0.5) / size as f32 * span, lo[1] + (j as f32 + 0.5) / size as f32 * span];
                let local = ground.local(real);
                img[j * size + i] = if ground.shore(local) < 0.0 { [40, 70, 110] } else { [90, 110, 70] };
            }
        }
        let mut wet = vec![false; size * size];
        for j in 0..size {
            for i in 0..size {
                let real =
                    [lo[0] + (i as f32 + 0.5) / size as f32 * span, lo[1] + (j as f32 + 0.5) / size as f32 * span];
                wet[j * size + i] = ground.shore(ground.local(real)) < 0.0;
            }
        }
        for (k, g) in [&c.ground, &c.roads, &c.far, &c.standing, &c.near].into_iter().enumerate() {
            for t in g.indices.chunks(3) {
                let v: Vec<[f32; 3]> = t.iter().map(|k| g.positions[*k as usize]).collect();
                let col = g.colors[t[0] as usize];
                let rgb = [(col[0] * 255.0) as u8, (col[1] * 255.0) as u8, (col[2] * 255.0) as u8];
                let p: Vec<(f32, f32)> = v.iter().map(|q| px(q[0], q[2])).collect();
                let h = v.iter().map(|q| q[1]).fold(f32::MIN, f32::max);
                // (The town's ground on its own coast's land is kept on the water, as city_ground.gdshader keeps it.)
                let kept = g.feet[t[0] as usize][0] > 2.5 || (col[3] - CANAL).abs() < 0.01;
                let (x0, x1) =
                    (p.iter().map(|q| q.0).fold(f32::MAX, f32::min), p.iter().map(|q| q.0).fold(f32::MIN, f32::max));
                let (y0, y1) =
                    (p.iter().map(|q| q.1).fold(f32::MAX, f32::min), p.iter().map(|q| q.1).fold(f32::MIN, f32::max));
                let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
                if area.abs() < 1e-6 {
                    continue;
                }
                for y in (y0.floor().max(0.0) as usize)..=(y1.ceil().min(size as f32 - 1.0) as usize) {
                    for x in (x0.floor().max(0.0) as usize)..=(x1.ceil().min(size as f32 - 1.0) as usize) {
                        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                        let w0 = (p[1].0 - fx) * (p[2].1 - fy) - (p[2].0 - fx) * (p[1].1 - fy);
                        let w1 = (p[2].0 - fx) * (p[0].1 - fy) - (p[0].0 - fx) * (p[2].1 - fy);
                        let w2 = (p[0].0 - fx) * (p[1].1 - fy) - (p[1].0 - fx) * (p[0].1 - fy);
                        let inside = (w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0) || (w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0);
                        if inside && h >= top[y * size + x] && (k >= 2 || kept || !wet[y * size + x]) {
                            top[y * size + x] = h;
                            img[y * size + x] = rgb;
                        }
                    }
                }
            }
        }
        let mut out = format!("P6 {size} {size} 255\n").into_bytes();
        for p in img {
            out.extend(p);
        }
        std::fs::write(path, out).unwrap();
    }
}
