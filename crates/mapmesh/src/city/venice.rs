//! Venice as it stood in 1490, on its islands in the lagoon (after Jacopo de' Barbari's view of 1500, whose outline
//! of the city its makers saw as a dolphin): no walls, the lagoon its defence. The city is a fish of islands cut by
//! the Grand Canal's inverted S and by the small canals (rii); its houses of brick under red and ochre plaster stand
//! wall to wall round their courtyards, their funnel chimneys on the roofs; the quays along the canals edged with
//! white Istrian stone; each square (campo) its church, its brick campanile and its stone wellhead. At the Grand
//! Canal's mouth on the basin of St Mark, the piazza with the basilica under its five domes, the campanile and the
//! Doge's Palace on the water; at the Grand Canal's middle the Rialto's wooden bridge, its shops along it; at the
//! fish's tail the Arsenale's walls round its basin and slipways; across the Giudecca canal the long island of the
//! Giudecca and San Giorgio's; galleys and carracks in the basin, boats in the canals.

use super::*;

/// Venice on its lagoon at `site` (its seat on the water).
pub(super) fn venice(ground: &Ground, site: &Site) -> City {
    let mut rng = Rng(mix(site.seed ^ 0x51ce_7a11));
    let half = town_half(site.pop as f32);
    let across = 0.45 * half;
    // Its long way from west to east, a little south; across it from north (t 0) to the basin of St Mark (south).
    let way = unit([1.0, 0.15]);
    // Out in its lagoon, off the mainland's shore to the west.
    let middle_of = add(site.at, mul(way, 0.5 * half));
    let frame = Frame::straight(middle_of, way, across, 2.0 * half + 3.0);
    let mut standing = Geometry::default();
    let mut soil = Geometry::default();
    let istrian = rgb(0.9, 0.87, 0.79);
    let brick = rgb(0.72, 0.42, 0.32);
    let tiles = rgb(0.64, 0.36, 0.25);
    let wood = rgb(0.5, 0.38, 0.26);
    let colors = rgb(0.74, 0.14, 0.12);

    // The fish: its northern and southern shores, its head blunt to the west, its tail thin to the east.
    let edge = |s: f32, hand: f32| -> f32 {
        let along = (s / half).clamp(-1.0, 1.0);
        let power = if along > 0.0 { 2.6 } else { 1.7 };
        let outline = (1.0 - along.abs().powf(power)).max(0.0).sqrt();
        let uneven = 0.85 + 0.25 * smooth(s * 1.3 + if hand > 0.0 { 11.0 } else { 47.0 }, site.seed);
        across + hand * across * outline * uneven
    };
    let inside = |s: f32, t: f32| s.abs() < half && t > edge(s, -1.0) + 0.04 && t < edge(s, 1.0) - 0.04;

    // The Grand Canal: in at the north-west, south round a first bend, north round the Rialto's, and out south-east
    // into the basin of St Mark.
    let grand: Vec<P2> = rounded(&[
        frame.at(-1.05 * half, 0.7 * across),
        frame.at(-0.55 * half, 1.25 * across),
        frame.at(-0.25 * half, 1.35 * across),
        frame.at(0.0, 0.55 * across),
        frame.at(0.2 * half, 0.6 * across),
        frame.at(0.38 * half, 1.5 * across),
        frame.at(0.46 * half, 2.3 * across),
    ]);
    // The rii: crooked ways across the islands from shore to shore, and a few along them.
    let mut rii: Vec<Vec<P2>> = Vec::new();
    for k in 0..7 {
        let s = -0.85 * half + 1.7 * half * (k as f32 + 0.5) / 7.0 + rng.range(-0.1, 0.1);
        let points: Vec<P2> = (0..=6)
            .map(|j| {
                let t = edge(s, -1.0) - 0.2 + (edge(s, 1.0) - edge(s, -1.0) + 0.4) * j as f32 / 6.0;
                frame.at(s + 0.18 * (smooth(t * 2.0 + k as f32 * 7.0, site.seed ^ 0x33) - 0.5), t)
            })
            .collect();
        rii.push(rounded(&points));
    }
    for t in [0.75 * across, 1.3 * across] {
        let points: Vec<P2> = (0..=10)
            .map(|j| {
                let s = -0.9 * half + 1.6 * half * j as f32 / 10.0;
                frame.at(s, t + 0.15 * (smooth(s * 2.3 + t, site.seed ^ 0x55) - 0.5))
            })
            .collect();
        rii.push(rounded(&points));
    }

    // Places kept: St Mark's square at the Grand Canal's mouth, east of it; the Arsenale at the tail.
    let piazza = (0.5 * half, 0.7 * half, 2.0 * across - 0.5, 2.0 * across - 0.2);
    let piazzetta = (0.66 * half - 0.12, 0.66 * half, 2.0 * across - 0.22, 2.0 * across + 0.05);
    let palace = (0.66 * half + 0.02, 0.66 * half + 0.24, 2.0 * across - 0.24, 2.0 * across + 0.02);
    let arsenale = (0.76 * half, 0.94 * half, 0.75 * across, 1.35 * across);
    let kept = |s: f32, t: f32, margin: f32| {
        [piazza, piazzetta, palace, arsenale]
            .iter()
            .any(|(s0, s1, t0, t1)| s > s0 - margin && s < s1 + margin && t > t0 - margin && t < t1 + margin)
    };

    // The islands: the fish cut into blocks on a crooked lattice, each cut again along the canals that cross it, so
    // that blocks stand on both banks of every canal, their quays at the water; a campo here and there with its
    // church.
    let (cell_s, cell_t) = (0.3, 0.26);
    let mut campi = 0;
    let mut s = -half;
    while s < half {
        let mut t = 0.0;
        while t < 2.0 * across {
            let (s0, t0) = (s, t);
            let corners = [(s0, t0), (s0 + cell_s, t0), (s0 + cell_s, t0 + cell_t), (s0, t0 + cell_t)];
            let mid = (s0 + cell_s / 2.0, t0 + cell_t / 2.0);
            let ins = corners.iter().filter(|(a, b)| inside(*a, *b)).count();
            if ins < 3 || !inside(mid.0, mid.1) || corners.iter().any(|(a, b)| kept(*a, *b, 0.02)) {
                t += cell_t;
                continue;
            }
            let mut pieces: Vec<Vec<P2>> = vec![corners.iter().map(|(a, b)| frame.at(*a, *b)).collect()];
            let center = middle(&pieces[0]);
            for (canal, wide) in std::iter::once((&grand, 0.1)).chain(rii.iter().map(|r| (r, 0.035))) {
                if away(canal, center) > 0.3 {
                    continue;
                }
                // The canal's way past the block, and the band of water it cuts.
                let k = (0..canal.len() - 1)
                    .min_by(|x, y| away(&canal[*x..=*x + 1], center).total_cmp(&away(&canal[*y..=*y + 1], center)))
                    .unwrap_or(0);
                let (q, n) = (canal[k], turn(unit(sub(canal[k + 1], canal[k]))));
                pieces = pieces
                    .into_iter()
                    .flat_map(|piece| {
                        [
                            clip(&piece, add(q, mul(n, -wide / 2.0)), n),
                            clip(&piece, add(q, mul(n, wide / 2.0)), mul(n, -1.0)),
                        ]
                    })
                    .filter(|piece| piece.len() >= 3)
                    .collect();
            }
            for piece in pieces {
                let area = piece.windows(2).map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1]).sum::<f32>()
                    + piece[piece.len() - 1][0] * piece[0][1]
                    - piece[0][0] * piece[piece.len() - 1][1];
                if area.abs() / 2.0 < 0.012 || ground.shore(middle(&piece)) > 0.1 {
                    continue;
                }
                // The quay round it, edged with Istrian stone, and the block's own ground within.
                soil.lay(&piece, &[[1.0, 0.0]], shade(istrian, 0.95), PAVED);
                let inner: Vec<P2> = piece.iter().map(|p| lerp(*p, middle(&piece), 0.06)).collect();
                if campi < 14 && piece.len() == 4 && rng.chance(0.09) {
                    campi += 1;
                    let block = [inner[0], inner[1], inner[2], inner[3]];
                    campo(&mut standing, &mut soil, &block, way, brick, tiles, &mut rng);
                } else {
                    soil.lay(&inner, &[[1.0, 1.0]], rgb(0.66, 0.46, 0.36), PAVED);
                    insula(&mut standing, &mut soil, &inner, tiles, &mut rng);
                }
            }
            t += cell_t;
        }
        s += cell_s;
    }

    // St Mark's: the square paved in brick, the basilica at its head, the campanile at its corner, the Doge's Palace
    // on the water beside the piazzetta, its two columns at the water.
    {
        let q = |(s0, s1, t0, t1): (f32, f32, f32, f32)| {
            [frame.at(s0, t0), frame.at(s1, t0), frame.at(s1, t1), frame.at(s0, t1)]
        };
        soil.lay(&q(piazza), &[[1.0, 1.0]], rgb(0.72, 0.5, 0.38), PAVED);
        soil.lay(&q(piazzetta), &[[1.0, 0.0]], istrian, PAVED);
        // The procuracies along its north side, arcaded.
        let (s0, s1, t0, _) = piazza;
        standing.hall(
            &q((s0, s1 - 0.12, t0 - 0.07, t0)),
            STOREY * 3.0,
            rgb(0.86, 0.8, 0.68),
            ARCADE,
            STOREY,
            tiles,
            false,
        );
        basilica(&mut standing, frame.at(s1 - 0.06, (piazza.2 + piazza.3) / 2.0), way, istrian);
        let corner = frame.at(piazzetta.1 - 0.03, piazza.3 - 0.02);
        let angle = PI / 4.0 + way[1].atan2(way[0]);
        standing.walls(corner, &ngon(corner, 0.04, 4, angle), 0.0, 0.62, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        standing.walls(corner, &ngon(corner, 0.043, 4, angle), 0.62, 0.7, istrian, ARCADE, (BAY, STOREY, 0.0), 0.8);
        standing.spire(corner, &ngon(corner, 0.04, 4, angle), 0.7, 0.16, rgb(0.42, 0.55, 0.47), LEAD);
        // The Doge's Palace: arcades of Istrian stone below, its walls of pink and white above.
        let p = q(palace);
        standing.hall(&p, STOREY * 1.6, istrian, ARCADE, STOREY * 0.8, tiles, true);
        let upper = framed(middle(&p), way, turn(way), (-0.11, 0.11), (-0.13, 0.13));
        standing.prism(middle(&p), &upper, STOREY * 1.6, STOREY * 3.4, rgb(0.9, 0.74, 0.7), STRIPED);
        standing.roof(middle(&p), &upper, STOREY * 3.4, 0.03, tiles, rgb(0.9, 0.74, 0.7), true);
        for ds in [-0.1, -0.02] {
            monument(&mut standing, frame.at(piazzetta.0 + 0.06 + ds, piazzetta.3 - 0.03), 0);
        }
    }

    // The Rialto: the wooden bridge over the Grand Canal at its bend, its shops along it.
    {
        let (mut best, mut at) = (f32::MAX, grand[0]);
        for p in &grand {
            let d = length(sub(*p, frame.at(0.05 * half, 0.55 * across)));
            if d < best {
                (best, at) = (d, *p);
            }
        }
        let k = grand.iter().position(|p| *p == at).unwrap_or(1).clamp(1, grand.len() - 2);
        let along = unit(sub(grand[k + 1], grand[k - 1]));
        let over = turn(along);
        bridge(&mut standing, sub(at, mul(over, 0.1)), add(at, mul(over, 0.1)), true, wood, tiles);
    }
    // Bridges of Istrian stone over the rii, here and there.
    for rio in &rii {
        let mut a = 0.2;
        let line = Line::new(rio.clone());
        while a < line.length() {
            let (p, along) = line.at(a);
            let over = turn(along);
            let (from, to) = (sub(p, mul(over, 0.05)), add(p, mul(over, 0.05)));
            let (u, v) = (frame_of(&frame, from), frame_of(&frame, to));
            if inside(u.0, u.1) && inside(v.0, v.1) && !kept(u.0, u.1, 0.0) && rng.chance(0.5) {
                bridge(&mut standing, from, to, false, istrian, tiles);
            }
            a += rng.range(0.35, 0.6);
        }
    }

    // The Arsenale: its walls with their towers round the basin, the slipways' long sheds on two sides, its gate.
    {
        let (s0, s1, t0, t1) = arsenale;
        let corners = [frame.at(s0, t0), frame.at(s1, t0), frame.at(s1, t1), frame.at(s0, t1)];
        for k in 0..4 {
            standing.curtain(corners[k], corners[(k + 1) % 4], 0.16, 0.05, brick);
            standing.great_tower(corners[k], 0.04, 4, PI / 4.0 + way[1].atan2(way[0]), 0.22, brick, None);
        }
        let shed = |u0: f32, u1: f32, v0: f32, v1: f32| {
            [frame.at(u0, v0), frame.at(u1, v0), frame.at(u1, v1), frame.at(u0, v1)]
        };
        let mut u = s0 + 0.04;
        while u < s1 - 0.08 {
            standing.hall(&shed(u, u + 0.06, t0 + 0.04, t0 + 0.22), 0.07, brick, BRICK, STOREY, tiles, false);
            standing.hall(&shed(u, u + 0.06, t1 - 0.22, t1 - 0.04), 0.07, brick, BRICK, STOREY, tiles, false);
            u += 0.07;
        }
        for k in 0..3 {
            let at = frame.at(s0 + 0.08 + 0.12 * k as f32, (t0 + t1) / 2.0);
            galley(&mut standing, at, way, 0.3, false, false, colors, &mut rng);
        }
        // Its land gate, on the campo before it.
        gatehouse(
            &mut standing,
            frame.at(s0, (t0 + t1) / 2.0 - 0.08),
            frame.at(s0, (t0 + t1) / 2.0 + 0.08),
            0.26,
            istrian,
            Some(tiles),
        );
    }

    // The Giudecca, across its canal: a long island of houses, gardens and a church or two; San Giorgio's island off
    // St Mark's, its church and campanile.
    {
        let t0 = 2.0 * across + 0.32;
        let mut s = -0.85 * half;
        while s < 0.15 * half {
            let block = [frame.at(s, t0), frame.at(s + 0.25, t0), frame.at(s + 0.25, t0 + 0.2), frame.at(s, t0 + 0.2)];
            if block.iter().all(|p| ground.shore(*p) < 0.5) {
                soil.lay(
                    &framed(middle(&block), way, turn(way), (-0.15, 0.15), (-0.12, 0.12)),
                    &[[1.0, 0.0]],
                    istrian,
                    PAVED,
                );
                if rng.chance(0.35) {
                    soil.lay(&block, &[[1.0, 0.0]], rgb(0.4, 0.47, 0.25), GRASS);
                    grove(&mut standing, middle(&block), 0.08, 6, &[1, 3, 3], &mut rng, |_| true);
                } else if rng.chance(0.15) {
                    campo(&mut standing, &mut soil, &block, way, brick, tiles, &mut rng);
                } else {
                    soil.lay(&block, &[[1.0, 1.0]], rgb(0.66, 0.46, 0.36), PAVED);
                    insula(&mut standing, &mut soil, &block[..], tiles, &mut rng);
                }
            }
            s += 0.3;
        }
        let isle = frame.at(0.62 * half, 2.0 * across + 0.42);
        soil.lay(&ngon(isle, 0.17, 10, 0.0), &[[1.0, 0.0]], istrian, PAVED);
        let church = framed(isle, way, turn(way), (-0.1, 0.06), (-0.04, 0.04));
        standing.hall(&church, 0.12, rgb(0.86, 0.8, 0.7), STONE, STOREY, tiles, false);
        let bell = add(isle, add(mul(way, 0.09), mul(turn(way), 0.05)));
        standing.tower(&ngon(bell, 0.025, 4, PI / 4.0 + way[1].atan2(way[0])), 0.36, brick, Some((0.07, tiles)));
    }

    // Ships in the basin of St Mark and the Giudecca canal: galleys at the quays, carracks at anchor, boats.
    {
        let wind = rng.range(0.0, TAU);
        for k in 0..5 {
            let at = frame.at(0.2 * half + 0.25 * k as f32, 2.0 * across + 0.18);
            if ground.shore(at) < 0.5 {
                galley(&mut standing, at, way, 0.3, rng.chance(0.3), false, colors, &mut rng);
            }
        }
        for k in 0..4 {
            let at = frame.at(0.35 * half + 0.35 * k as f32, 2.0 * across + 0.75);
            let lying = wind + rng.range(-0.2, 0.2);
            carrack(&mut standing, at, [lying.cos(), lying.sin()], rng.range(0.32, 0.4), false, colors, &mut rng);
        }
        for _ in 0..(18.0 * half) as usize {
            let line =
                if rng.chance(0.4) { &grand } else { &rii[(rng.unit() * rii.len() as f32) as usize % rii.len()] };
            let l = Line::new(line.clone());
            let (p, along) = l.at(rng.range(0.0, l.length()));
            let at = add(p, mul(turn(along), rng.range(-0.02, 0.02)));
            let (u, v) = frame_of(&frame, at);
            if inside(u, v) {
                boat(&mut standing, at, along, rng.range(0.06, 0.09), None, &mut rng);
            }
        }
    }

    finish(ground, standing, soil)
}

/// Where `p` lies in `frame`'s (s, t), near enough for a straight frame.
fn frame_of(frame: &Frame, p: P2) -> (f32, f32) {
    let foot = frame.at(0.0, 0.0);
    let inland = frame.inland(0.0);
    let along = mul(turn(inland), -1.0);
    (dot(sub(p, foot), along), dot(sub(p, foot), inland))
}

/// The plaster of Venice's houses: reds, ochres, pinks and the white of marmorino.
const VENETIAN_PLASTERS: [(f32, f32, f32); 6] = [
    (0.78, 0.42, 0.32),
    (0.84, 0.6, 0.42),
    (0.86, 0.7, 0.62),
    (0.82, 0.52, 0.38),
    (0.9, 0.85, 0.74),
    (0.74, 0.36, 0.3),
];

/// An island block of houses wall to wall round a courtyard, three to five storeys, their funnel chimneys on the
/// roofs.
fn insula(out: &mut Geometry, soil: &mut Geometry, block: &[P2], tiles: Rgb, rng: &mut Rng) {
    let center = middle(block);
    // As deep as the block leaves room for, its houses back to back where it is narrow.
    let room =
        (0..block.len()).map(|k| away(&[block[k], block[(k + 1) % block.len()]], center)).fold(f32::MAX, f32::min);
    let deep = 0.075f32.min(room * 0.95);
    if deep < 0.03 {
        return;
    }
    for k in 0..block.len() {
        let (a, b) = (block[k], block[(k + 1) % block.len()]);
        let inward = unit(sub(center, lerp(a, b, 0.5)));
        let long = length(sub(b, a));
        let along = unit(sub(b, a));
        let mut x = 0.0;
        while x < long - 0.04 {
            let wide = rng.range(0.06, 0.11).min(long - x);
            let (p, q) = (add(a, mul(along, x)), add(a, mul(along, x + wide)));
            let house = [p, q, add(q, mul(inward, deep)), add(p, mul(inward, deep))];
            let storeys = rng.pick(&[3.0, 3.0, 4.0, 4.0, 5.0]);
            let plaster = shade(rgb_of(rng.pick(&VENETIAN_PLASTERS)), rng.range(0.88, 1.05));
            out.hall(
                &house,
                STOREY * storeys,
                plaster,
                PLASTER,
                STOREY,
                shade(tiles, rng.range(0.85, 1.08)),
                rng.chance(0.2),
            );
            if rng.chance(0.55) {
                // A funnel chimney: its stack, and its wide crown.
                let at = lerp(
                    lerp(p, q, rng.range(0.25, 0.75)),
                    lerp(add(p, mul(inward, deep)), add(q, mul(inward, deep)), 0.5),
                    0.5,
                );
                let top = STOREY * storeys + 0.03;
                out.prism(at, &ngon(at, 0.006, 4, 0.3), top - 0.03, top + 0.03, rgb(0.66, 0.4, 0.32), BRICK);
                out.prism(at, &ngon(at, 0.012, 6, 0.0), top + 0.03, top + 0.045, rgb(0.7, 0.45, 0.36), PLAIN);
            }
            x += wide;
        }
    }
    if room > 0.11 {
        let court: Vec<P2> = block.iter().map(|p| lerp(*p, center, 1.0 - (room - deep) / room)).collect();
        soil.lay(&court, &[[1.0, 0.0]], rgb(0.4, 0.46, 0.26), GRASS);
    }
}

/// A campo: its paving, its church with its brick campanile, its stone wellhead, houses round the rest.
fn campo(out: &mut Geometry, soil: &mut Geometry, block: &[P2; 4], way: P2, brick: Rgb, tiles: Rgb, rng: &mut Rng) {
    let center = middle(block);
    let side = turn(way);
    soil.lay(block, &[[1.0, 1.0]], rgb(0.7, 0.5, 0.38), PAVED);
    let church = framed(add(center, mul(way, -0.04)), way, side, (-0.08, 0.08), (0.02, 0.09));
    out.hall(&church, 0.13, brick, BRICK, STOREY, tiles, false);
    let front = framed(add(center, mul(way, -0.125)), way, side, (-0.005, 0.005), (0.015, 0.095));
    out.prism(middle(&front), &front, 0.0, 0.16, rgb(0.9, 0.87, 0.79), STONE);
    let bell = add(center, add(mul(way, 0.08), mul(side, 0.075)));
    let angle = PI / 4.0 + way[1].atan2(way[0]);
    out.walls(bell, &ngon(bell, 0.022, 4, angle), 0.0, 0.42, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
    out.walls(bell, &ngon(bell, 0.025, 4, angle), 0.42, 0.47, rgb(0.9, 0.87, 0.79), ARCADE, (BAY, STOREY, 0.0), 0.8);
    out.spire(bell, &ngon(bell, 0.022, 4, angle), 0.47, rng.range(0.06, 0.1), rgb(0.42, 0.55, 0.47), LEAD);
    well(out, add(center, mul(side, -0.06)));
}

/// St Mark's basilica: a Greek cross under five domes on their drums, its front of arches to the square. `at` its
/// middle, `way` from its front to its apse.
fn basilica(out: &mut Geometry, at: P2, way: P2, stone: Rgb) {
    let side = turn(way);
    let walls = rgb(0.84, 0.76, 0.66);
    for (u, v) in [(-0.07, 0.0), (0.07, 0.0), (0.0, 0.0), (0.0, -0.07), (0.0, 0.07)] {
        let c = add(at, add(mul(way, u), mul(side, v)));
        let arm = framed(c, way, side, (-0.04, 0.04), (-0.04, 0.04));
        out.prism(c, &arm, 0.0, 0.13, walls, ARCADE);
        out.walls(c, &ngon(c, 0.028, 8, 0.0), 0.13, 0.16, stone, STONE, (BAY, STOREY, 0.0), 0.8);
        out.dome(c, c, 0.03, 8, 0.0, 0.16, 0.045, rgb(0.42, 0.55, 0.47), LEAD);
        out.spire(c, &ngon(c, 0.006, 6, 0.0), 0.205, 0.025, rgb(0.85, 0.7, 0.3), LEAD);
    }
    let front = framed(add(at, mul(way, -0.115)), way, side, (-0.005, 0.005), (-0.11, 0.11));
    out.walls(middle(&front), &front, 0.0, 0.15, stone, ARCADE, (BAY, STOREY * 1.3, 0.0), 0.75);
    out.top(middle(&front), &front, 0.15, shade(stone, 0.9), STONE);
}
