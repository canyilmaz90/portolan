//! Venice in 1490: one city, on its islands in the lagoon and on the mainland facing them.
//!
//! The islands are traced over satellite views of the lagoon (the user's, 16 November) as they stood then, after
//! Jacopo de' Barbari's view of 1500: Tronchetto, the Marittima, Sacca Fisola and the Giardini were made later and
//! are left out, and Sant'Elena and San Pietro di Castello are islands of their own. They are drawn some two and a
//! half times their true size, as the towns about them are, and brought in to the mainland's shore, a channel off it
//! (the user: "Keep the islands close to the mainland and you can arrange their sizes to make it acceptable"). They
//! are land, cut by the Grand Canal's inverted S and by the rii, every block standing between its canals: houses of
//! brick under red and ochre plaster wall to wall round their courtyards, palaces along the Grand Canal, funnel
//! chimneys on the roofs, the quays edged with white Istrian stone (Venice had no stone of its own); each campo its
//! church, brick campanile and stone wellhead; gardens at the edges. St Mark's (its piazza paved in brick
//! laid herringbone since 1264, the basilica under its five domes, the campanile, the Doge's Palace on the water and
//! its two columns), the Rialto's wooden bridge of 1458 by its market, the friars' great brick churches (the Frari,
//! Santi Giovanni e Paolo), the Arsenale's walls round its basin and sheds, the cathedral of San Pietro on its island
//! with Codussi's campanile of white stone, the monasteries of San Giorgio, Sant'Elena and San Michele (Codussi's white
//! church), the Giudecca's houses and gardens, Murano round its canal; galleys and carracks in the basin of St Mark,
//! boats in the canals.
//!
//! On the mainland, facing the islands across a channel, Mestre as Venice's waterfront quarter (the user, 16 November:
//! "it must be like a coastal city"; the true Mestre stood some 2.5 km inland, its port square reached by the Canal
//! Salso, dug in 1361): blocks of the same fabric behind their quays, its church of San Lorenzo, the Salso running
//! down through it to the water, Mestre's brick walls and towers on its landward side (its Castelnuovo had a kilometre
//! of them) with the clock tower at its main gate, the mainland's roads coming in at its gates, boats across.

use super::*;

/// Layout units for each pixel of the satellite views the islands were traced from (about 300 to the kilometre), and
/// how long the map draws a north-south length beside an east-west one here (Miller's projection at 45°N; the views
/// draw them alike).
const TRACED: f32 = 0.0066;
const NORTH_SOUTH: f32 = 0.87;
/// How far inland from the lagoon's shore Mestre's seat stands, and how wide the water between the shore and the
/// islands (the user: "they shouldn't touch the mainland. There should be a little distance").
const INLAND: f32 = 0.6;
const CHANNEL: f32 = 1.2;
/// Mestre's quarter: how far it runs along the shore each way from the landing, how deep it is, and how far its
/// quays stand out from the coast field's shore (over the beach the map draws there, to the water).
const QUARTER: f32 = 1.8;
const QUARTER_DEEP: f32 = 1.15;
const QUAYSIDE: f32 = 0.35;
// How large its ships and boats are drawn, against the old measure, and how fine its houses against its own: at the
// one scale of every town (`city::K`, P-62), as the ports' (`harbour::SHIPS`) and the inland towns' (`city::FINE`).
// (Its islands and canals keep the size they were traced at, some 2.6 times their own: drawn at K they would reach
// past the Lido into the open sea, the lagoon being drawn at its true size.)
use super::harbour::SHIPS;
/// The Grand Canal's width, the rii's, the Canal Salso's.
const GRAND: f32 = 0.11;
const RIO: f32 = 0.024;
const SALSO: f32 = 0.07;
/// A block of houses between its streets, east-west and north-south.
const BLOCK: (f32, f32) = (0.28, 0.24);
/// Where the traced views put the point of Santa Croce that faces the mainland: the islands are placed by it.
const FACING: (f32, f32) = (318.0, 700.0);

type Traced = &'static [(f32, f32)];

/// The city's own island, from Cannaregio round by Castello, the basin of St Mark and Dorsoduro.
const MAIN: Traced = &[
    (318.0, 640.0),
    (360.0, 580.0),
    (410.0, 538.0),
    (480.0, 512.0),
    (560.0, 500.0),
    (625.0, 515.0),
    (690.0, 552.0),
    (760.0, 598.0),
    (840.0, 650.0),
    (905.0, 700.0),
    (960.0, 742.0),
    (1020.0, 775.0),
    (1090.0, 795.0),
    (1160.0, 805.0),
    (1205.0, 835.0),
    (1215.0, 890.0),
    (1195.0, 950.0),
    (1215.0, 1000.0),
    (1150.0, 1012.0),
    (1060.0, 998.0),
    (980.0, 980.0),
    (900.0, 966.0),
    (850.0, 968.0),
    (815.0, 975.0),
    (800.0, 1040.0),
    (740.0, 1058.0),
    (640.0, 1066.0),
    (540.0, 1070.0),
    (440.0, 1066.0),
    (350.0, 1052.0),
    (270.0, 1030.0),
    (235.0, 1000.0),
    (248.0, 945.0),
    (280.0, 890.0),
    (305.0, 830.0),
    (318.0, 760.0),
    (312.0, 700.0),
];
const GIUDECCA: Traced = &[
    (290.0, 1112.0),
    (400.0, 1106.0),
    (520.0, 1112.0),
    (640.0, 1124.0),
    (760.0, 1136.0),
    (860.0, 1146.0),
    (872.0, 1178.0),
    (800.0, 1198.0),
    (690.0, 1212.0),
    (580.0, 1222.0),
    (470.0, 1228.0),
    (360.0, 1222.0),
    (300.0, 1195.0),
    (282.0, 1150.0),
];
const SAN_GIORGIO: Traced =
    &[(905.0, 1080.0), (960.0, 1068.0), (995.0, 1092.0), (985.0, 1132.0), (935.0, 1142.0), (902.0, 1118.0)];
const SAN_PIETRO: Traced = &[(1228.0, 858.0), (1282.0, 848.0), (1305.0, 885.0), (1280.0, 928.0), (1232.0, 925.0)];
const SANT_ELENA: Traced = &[
    (1290.0, 1050.0),
    (1360.0, 1062.0),
    (1430.0, 1120.0),
    (1445.0, 1180.0),
    (1395.0, 1205.0),
    (1330.0, 1175.0),
    (1295.0, 1110.0),
];
const SAN_MICHELE: Traced =
    &[(918.0, 548.0), (1005.0, 522.0), (1058.0, 558.0), (1045.0, 622.0), (965.0, 635.0), (915.0, 602.0)];
const MURANO: Traced = &[
    (962.0, 245.0),
    (1035.0, 205.0),
    (1120.0, 192.0),
    (1192.0, 222.0),
    (1242.0, 282.0),
    (1232.0, 345.0),
    (1182.0, 372.0),
    (1120.0, 410.0),
    (1048.0, 432.0),
    (988.0, 420.0),
    (940.0, 382.0),
    (930.0, 318.0),
];

/// The city's canals: the Grand Canal first, then the rii that cut its sestieri (and the Arsenale's way in).
const MAIN_CANALS: [(Traced, f32); 12] = [
    (
        &[
            (300.0, 795.0),
            (380.0, 778.0),
            (440.0, 758.0),
            (500.0, 728.0),
            (560.0, 722.0),
            (620.0, 740.0),
            (680.0, 775.0),
            (735.0, 805.0),
            (752.0, 842.0),
            (738.0, 880.0),
            (700.0, 905.0),
            (640.0, 930.0),
            (592.0, 955.0),
            (576.0, 985.0),
            (598.0, 1012.0),
            (660.0, 1022.0),
            (730.0, 1020.0),
            (790.0, 1010.0),
            (840.0, 1003.0),
            (880.0, 1005.0),
        ],
        GRAND,
    ),
    // Cannaregio's canal, and its rii toward the north lagoon.
    (&[(505.0, 725.0), (470.0, 670.0), (430.0, 610.0), (400.0, 560.0), (380.0, 530.0)], RIO),
    (
        &[
            (470.0, 660.0),
            (540.0, 625.0),
            (620.0, 618.0),
            (700.0, 640.0),
            (770.0, 670.0),
            (840.0, 698.0),
            (875.0, 690.0),
            (905.0, 682.0),
        ],
        RIO,
    ),
    (&[(425.0, 600.0), (520.0, 568.0), (600.0, 562.0), (680.0, 590.0), (740.0, 610.0), (775.0, 598.0)], RIO),
    (&[(805.0, 612.0), (785.0, 680.0), (765.0, 745.0), (742.0, 802.0)], RIO),
    // The Rio di Palazzo behind the Doge's Palace, on north to the lagoon; Castello's.
    (&[(895.0, 985.0), (893.0, 930.0), (880.0, 870.0), (870.0, 800.0), (878.0, 740.0), (890.0, 675.0)], RIO),
    (&[(940.0, 990.0), (932.0, 920.0), (918.0, 850.0), (925.0, 780.0), (935.0, 715.0)], RIO),
    (&[(1170.0, 1020.0), (1168.0, 950.0), (1180.0, 900.0), (1230.0, 870.0)], RIO),
    // Dorsoduro's and San Polo's.
    (&[(500.0, 1085.0), (505.0, 1030.0), (530.0, 990.0), (583.0, 960.0)], RIO),
    (&[(270.0, 878.0), (380.0, 890.0), (460.0, 905.0), (530.0, 930.0), (583.0, 960.0)], RIO),
    (&[(415.0, 770.0), (470.0, 810.0), (540.0, 830.0), (610.0, 845.0), (670.0, 870.0), (705.0, 900.0)], RIO),
    // Into the Arsenale's basin from St Mark's.
    (&[(1003.0, 1005.0), (1003.0, 935.0)], 0.07),
];
const GIUDECCA_CANALS: [(Traced, f32); 3] = [
    (&[(450.0, 1095.0), (455.0, 1245.0)], RIO),
    (&[(600.0, 1105.0), (605.0, 1245.0)], RIO),
    (&[(740.0, 1120.0), (745.0, 1245.0)], RIO),
];
const MURANO_CANALS: [(Traced, f32); 1] =
    [(&[(1255.0, 300.0), (1180.0, 292.0), (1110.0, 302.0), (1060.0, 340.0), (1022.0, 395.0), (1000.0, 445.0)], 0.07)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Isle {
    City,
    Giudecca,
    SanGiorgio,
    SanPietro,
    SantElena,
    SanMichele,
    Murano,
    /// Mestre's quarter on the mainland.
    Mestre,
}

const ISLES: [(Isle, Traced); 7] = [
    (Isle::City, MAIN),
    (Isle::Giudecca, GIUDECCA),
    (Isle::SanGiorgio, SAN_GIORGIO),
    (Isle::SanPietro, SAN_PIETRO),
    (Isle::SantElena, SANT_ELENA),
    (Isle::SanMichele, SAN_MICHELE),
    (Isle::Murano, MURANO),
];

fn canals_of(isle: Isle) -> &'static [(Traced, f32)] {
    match isle {
        Isle::City => &MAIN_CANALS,
        Isle::Giudecca => &GIUDECCA_CANALS,
        Isle::Murano => &MURANO_CANALS,
        _ => &[],
    }
}

/// An island where it is drawn: `origin` is where the traced views' `FACING` point falls.
struct Placed {
    isle: Isle,
    origin: P2,
    /// Drawn `shrink` times its traced size about the traced point `about` (Murano, where the lagoon is narrow).
    shrink: f32,
    about: (f32, f32),
    outline: Vec<P2>,
    canals: Vec<(Vec<P2>, f32)>,
}

fn place(origin: P2, (x, y): (f32, f32)) -> P2 {
    add(origin, [(x - FACING.0) * TRACED, (y - FACING.1) * TRACED * NORTH_SOUTH])
}

impl Placed {
    fn at(&self, (x, y): (f32, f32)) -> P2 {
        let (cx, cy) = self.about;
        place(self.origin, (cx + (x - cx) * self.shrink, cy + (y - cy) * self.shrink))
    }

    /// Where `p` lies in the traced views.
    fn traced(&self, p: P2) -> (f32, f32) {
        let d = sub(p, self.origin);
        let (x, y) = (FACING.0 + d[0] / TRACED, FACING.1 + d[1] / (TRACED * NORTH_SOUTH));
        let (cx, cy) = self.about;
        (cx + (x - cx) / self.shrink, cy + (y - cy) / self.shrink)
    }

    /// Whether `p` is water: off the island (the lagoon, for the mainland's quarter), or in one of its canals.
    fn wet(&self, ground: &Ground, p: P2) -> bool {
        let off = if self.isle == Isle::Mestre { ground.shore(p) < -0.2 } else { !within(&self.outline, p) };
        off || self.canals.iter().any(|(canal, wide)| away(canal, p) < wide / 2.0)
    }

    fn ring(&self) -> Vec<P2> {
        self.outline.iter().chain(self.outline.first()).copied().collect()
    }
}

/// Where the lagoon's shore is nearest `p`, and the way inland from it.
fn shore_near(ground: &Ground, p: P2) -> (P2, P2) {
    let mut q = p;
    for _ in 0..32 {
        let rise = ground.inland(q);
        let d = ground.shore(q);
        if length(rise) < 1e-4 || d.abs() < 0.01 {
            break;
        }
        q = sub(q, mul(unit(rise), d.clamp(-1.0, 1.0)));
    }
    let rise = ground.inland(q);
    (q, if length(rise) > 1e-4 { unit(rise) } else { [-1.0, 0.0] })
}

/// Mestre (in the layout), the landing on the lagoon's shore below it, and the way inland there: from the seat on
/// the water, or from Mestre itself when the roads' network has moved the seat there (`mainland`).
fn mestre_at(ground: &Ground, at: P2) -> (P2, P2, P2) {
    let (landing, inland) = shore_near(ground, at);
    if ground.shore(at) > 0.5 * INLAND {
        (at, landing, inland)
    } else {
        (add(landing, mul(inland, INLAND)), landing, inland)
    }
}

/// Where Mestre stands (map pixels): where the mainland's roads come to Venice.
pub fn mainland(ground: &Ground, seat: [f32; 2]) -> [f32; 2] {
    ground.real(mestre_at(ground, seat).0)
}

/// The islands placed off the shore at `landing`: the city's and the Giudecca slid out until they are all a channel
/// off it; the others where the views put them about it, or moved a little where the map's coast or another island
/// is in the way (or left out, if none will do).
fn placed(ground: &Ground, landing: P2, inland: P2) -> Vec<Placed> {
    let seaward = mul(inland, -1.0);
    let start = add(landing, mul(seaward, CHANNEL));
    let mut origin = start;
    for k in 0..200 {
        origin = add(start, mul(seaward, -1.5 + 0.05 * k as f32));
        let rim = |traced: Traced| {
            (0..traced.len()).flat_map(move |k| {
                let (p, q) = (traced[k], traced[(k + 1) % traced.len()]);
                [p, ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0)]
            })
        };
        // Measured from the mainland only: the islands' side toward it.
        let toward = |p: (f32, f32)| dot(place([0.0, 0.0], p), seaward);
        let middle_of =
            rim(MAIN).chain(rim(GIUDECCA)).map(toward).sum::<f32>() / (2 * (MAIN.len() + GIUDECCA.len())) as f32;
        let nearest = rim(MAIN)
            .chain(rim(GIUDECCA))
            .filter(|p| toward(*p) <= middle_of)
            .map(|p| ground.shore(place(origin, p)))
            .fold(f32::MIN, f32::max);
        if nearest <= -CHANNEL {
            break;
        }
    }
    let mut out: Vec<Placed> = Vec::new();
    for (isle, traced) in ISLES {
        let ours = matches!(isle, Isle::City | Isle::Giudecca);
        // The others: where the views put them, or the nearest place to it (on a grid) clear of the coast and the
        // other islands.
        let mut shifts: Vec<P2> = vec![[0.0, 0.0]];
        if !ours {
            for i in -8..=20 {
                for j in -8..=16 {
                    shifts.push([i as f32 * 0.25, j as f32 * 0.25]);
                }
            }
            shifts.sort_by(|a, b| length(*a).total_cmp(&length(*b)));
        }
        let (shrink, about) = if isle == Isle::Murano { (0.7, (1090.0, 310.0)) } else { (1.0, FACING) };
        for shift in &shifts {
            let mut fits =
                Placed { isle, origin: add(origin, *shift), shrink, about, outline: Vec::new(), canals: Vec::new() };
            let outline: Vec<P2> = traced.iter().map(|p| fits.at(*p)).collect();
            let afloat = outline.iter().all(|p| ground.shore(*p) < -0.6);
            let apart = out.iter().all(|other| {
                let ring = other.ring();
                outline.iter().all(|p| !within(&other.outline, *p) && away(&ring, *p) > 0.2)
                    && other.outline.iter().all(|p| !within(&outline, *p))
            });
            if ours || (afloat && apart) {
                fits.canals = canals_of(isle)
                    .iter()
                    .map(|(canal, wide)| (canal.iter().map(|p| fits.at(*p)).collect(), *wide * shrink.max(0.8)))
                    .collect();
                fits.outline = outline;
                out.push(fits);
                break;
            }
        }
    }
    out
}

/// Venice at `site`: its seat on the lagoon (or already moved to Mestre, `mainland`).
pub(super) fn venice(ground: &Ground, site: &Site) -> City {
    let mut rng = Rng(mix(site.seed ^ 0x51ce_7a11));
    let (mestre, landing, inland) = mestre_at(ground, site.at);
    let mut isles = placed(ground, landing, inland);
    let (quarter, back) = quarter(ground, landing, inland, site.seed);
    isles.push(quarter);
    let mut standing = Geometry::default();
    // Its houses, each its own up close (`City::near`), each row as one from further off (`City::far`).
    let (mut near, mut far) = (Geometry::default(), Geometry::default());
    let mut soil = Geometry::default();
    let istrian = rgb(0.9, 0.87, 0.79);
    let brick = rgb(0.72, 0.42, 0.32);
    let tiles = rgb(0.64, 0.36, 0.25);
    let colors = rgb(0.74, 0.14, 0.12);
    let east = [1.0, 0.0];
    let city = &isles[0];
    let grand = city.canals[0].0.clone();
    let palace = |p: P2| away(&grand, p) < GRAND / 2.0 + 0.05;
    let afloat = |p: P2, margin: f32| {
        ground.shore(p) < -0.15 && isles.iter().all(|isle| !within(&isle.outline, p) && away(&isle.ring(), p) > margin)
    };

    // St Mark's and the Arsenale, laid apart from the blocks about them.
    let san_marco = (city.at((755.0, 885.0)), city.at((892.0, 966.0)));
    let arsenale = (city.at((985.0, 800.0)), city.at((1150.0, 945.0)));
    // The friars' great churches, and campi where the city's great squares are: the Rialto's market, the Madonna
    // dell'Orto's, San Zaccaria's.
    let friars = [city.at((560.0, 880.0)), city.at((840.0, 760.0))];
    let squares = [city.at((715.0, 815.0)), city.at((610.0, 585.0)), city.at((955.0, 935.0))];

    for isle in &isles {
        let kept: Vec<(P2, P2)> = if isle.isle == Isle::City { vec![san_marco, arsenale] } else { Vec::new() };
        let pieces: Vec<Vec<P2>> = cut(blocks(&isle.outline, BLOCK), &isle.canals)
            .into_iter()
            .filter_map(|piece| kept.iter().try_fold(piece, |piece, (lo, hi)| outside(piece, *lo, *hi)))
            .filter(|piece| piece.len() >= 3 && area(piece) > 0.004)
            .collect();
        // What each block is: chosen ones first, nearest their places.
        let nearest = |at: P2| {
            (0..pieces.len())
                .filter(|&k| pieces[k].len() == 4 && area(&pieces[k]) > 0.035)
                .min_by(|a, b| length(sub(middle(&pieces[*a]), at)).total_cmp(&length(sub(middle(&pieces[*b]), at))))
        };
        let mut roles = vec![Role::Houses; pieces.len()];
        match isle.isle {
            Isle::City => {
                for at in friars {
                    if let Some(k) = nearest(at) {
                        roles[k] = Role::Friars;
                    }
                }
                for at in squares {
                    if let Some(k) = nearest(at).filter(|k| roles[*k] == Role::Houses) {
                        roles[k] = Role::Campo;
                    }
                }
            }
            Isle::Murano => {
                if let Some(k) = nearest(isle.at((1140.0, 360.0))) {
                    roles[k] = Role::Friars;
                }
            }
            Isle::SanPietro => {
                if let Some(k) = nearest(middle(&isle.outline)) {
                    roles[k] = Role::Cathedral;
                }
            }
            Isle::SanGiorgio | Isle::SantElena | Isle::SanMichele => {
                if let Some(k) = nearest(middle(&isle.outline)) {
                    roles[k] = Role::Monastery;
                }
            }
            Isle::Mestre => {
                if let Some(k) = nearest(add(landing, mul(inland, 0.55))) {
                    roles[k] = Role::Friars;
                }
            }
            Isle::Giudecca => {}
        }
        let mut campi: Vec<P2> = (0..pieces.len())
            .filter(|&k| matches!(roles[k], Role::Campo | Role::Friars | Role::Cathedral | Role::Monastery))
            .map(|k| middle(&pieces[k]))
            .collect();
        let isle_middle = middle(&isle.outline);
        for k in 0..pieces.len() {
            if roles[k] != Role::Houses {
                continue;
            }
            let c = middle(&pieces[k]);
            let (x, y) = isle.traced(c);
            let by_water = water_sides(&pieces[k], isle, ground).iter().any(|w| *w);
            let garden = match isle.isle {
                Isle::City => by_water && (y < 590.0 || x > 1120.0 || x < 300.0) && rng.chance(0.5),
                Isle::Giudecca => c[1] > isle_middle[1] && rng.chance(0.8),
                Isle::Murano => (y < 260.0 && rng.chance(0.7)) || (by_water && rng.chance(0.3)),
                Isle::SanPietro => rng.chance(0.4),
                Isle::Mestre => !by_water && ground.shore(c) > 0.75 && rng.chance(0.3),
                _ => true,
            };
            if garden {
                roles[k] = Role::Garden;
            } else if pieces[k].len() == 4
                && area(&pieces[k]) > 0.045
                && campi.iter().all(|other| length(sub(*other, c)) > 0.8)
                && rng.chance(0.4)
            {
                roles[k] = Role::Campo;
                campi.push(c);
            } else if isle.isle == Isle::Murano
                && isle.canals.iter().any(|(canal, _)| away(canal, c) < 0.25)
                && rng.chance(0.35)
            {
                roles[k] = Role::Furnace;
            }
        }

        for (piece, role) in pieces.iter().zip(&roles) {
            let ground_color = match role {
                Role::Garden | Role::Monastery => rgb(0.42, 0.48, 0.27),
                _ => rgb(0.62, 0.45, 0.36),
            };
            let material = if matches!(role, Role::Garden | Role::Monastery) { GRASS } else { PAVED };
            soil.lay(piece, &[[1.0, 1.0]], ground_color, material);
            // The fondamenta, edged with Istrian stone, only where a block faces open water (the Riva, the Zattere,
            // the Grand Canal's few): along the rii the houses rise straight from the water, as de' Barbari draws them.
            let c = middle(piece);
            let mut quayed = false;
            for (k, wet) in water_sides(piece, isle, ground).into_iter().enumerate() {
                let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
                let n = outward(a, b, c);
                if wet && isle.wet(ground, add(lerp(a, b, 0.5), mul(n, 0.13))) {
                    soil.lay(&[a, b, sub(b, mul(n, 0.014)), sub(a, mul(n, 0.014))], &[[1.0, 0.0]], istrian, PAVED);
                    quayed = true;
                }
            }
            let inner = inset(piece, if quayed && *role != Role::Houses { 0.016 } else { 0.004 });
            match role {
                Role::Houses => insula((&mut near, &mut far), &inner, tiles, &palace, &mut rng),
                // (A furnace's hall and stacks and a garden's walls and house at the finer houses' measure.)
                Role::Furnace => {
                    let from = standing.mark();
                    furnace(&mut standing, &inner, brick, tiles, &mut rng);
                    standing.shrink_by(from, c, (1.0, FINE), true);
                }
                Role::Garden => garden(&mut standing, &mut soil, &inner, tiles, &mut rng),
                // (Its churches and campanili as much larger than the finer houses as they were than the houses of
                // 1490, P-60: a campo's church some twice their height, its campanile some four times; a friars'
                // great church as long as its block, its campanile some six times.)
                Role::Campo => {
                    if let [a, b, cc, d] = inner[..] {
                        let from = standing.mark();
                        campo(&mut standing, &mut soil, &[a, b, cc, d], east, brick, tiles, &mut rng);
                        standing.shrink_by(from, c, (0.6, 0.4), true);
                    }
                }
                Role::Friars => {
                    let from = standing.mark();
                    friars_church(&mut standing, &mut soil, &inner, brick, istrian, tiles, None);
                    standing.shrink_by(from, c, (1.0, 0.5), true);
                }
                Role::Cathedral => {
                    // San Pietro di Castello, the patriarch's see, and its one campanile, Codussi's of white stone
                    // (1482–88), at the measure of the friars' churches; the church on its island, drawn smaller
                    // where its island is small.
                    let from = standing.mark();
                    friars_church(
                        &mut standing,
                        &mut soil,
                        &inner,
                        rgb(0.82, 0.72, 0.6),
                        istrian,
                        tiles,
                        Some(istrian),
                    );
                    let reach = [[-0.122, -0.06], [0.125, -0.06], [0.125, 0.065], [-0.122, 0.065], [0.06, -0.105]];
                    let fit = [1.0, 0.85, 0.72, 0.6, 0.5]
                        .into_iter()
                        .find(|k| reach.iter().all(|r| within(&inner, add(c, mul(*r, *k)))))
                        .unwrap_or(0.5);
                    standing.shrink_by(from, c, (fit, 0.5), true);
                }
                Role::Monastery => {
                    let white = isle.isle == Isle::SanMichele;
                    let from = standing.mark();
                    monastery(&mut standing, &mut soil, &inner, brick, istrian, tiles, white, &mut rng);
                    standing.shrink_by(from, c, (1.0, 0.5), true);
                }
            }
        }
    }

    // (St Mark's, the Doge's Palace, the Arsenale and the bridges: as much higher than the finer houses as they stood,
    // P-60's joint pass.)
    let grand_from = standing.mark();
    // St Mark's: the square paved in brick laid herringbone, the old procuracies' arcades along its north side, the
    // basilica at its head, the campanile at its corner, the Doge's Palace on the water beside the piazzetta, its two
    // columns at the water; the Molo's edge of Istrian stone.
    {
        let q = |(x0, y0): (f32, f32), (x1, y1): (f32, f32)| {
            [city.at((x0, y0)), city.at((x1, y0)), city.at((x1, y1)), city.at((x0, y1))]
        };
        soil.lay(&q((755.0, 885.0), (892.0, 966.0)), &[[1.0, 1.0]], rgb(0.7, 0.5, 0.4), PAVED);
        soil.lay(&q((790.0, 961.0), (892.0, 967.0)), &[[1.0, 0.0]], istrian, PAVED);
        standing.hall(
            &q((760.0, 886.0), (826.0, 898.0)),
            STOREY * 2.5,
            rgb(0.88, 0.82, 0.72),
            ARCADE,
            STOREY,
            tiles,
            false,
        );
        standing.hall(
            &q((760.0, 937.0), (806.0, 947.0)),
            STOREY * 3.0,
            rgb(0.84, 0.62, 0.5),
            PLASTER,
            STOREY,
            tiles,
            false,
        );
        standing.hall(
            &q((785.0, 950.0), (810.0, 962.0)),
            STOREY * 2.0,
            rgb(0.8, 0.56, 0.44),
            PLASTER,
            STOREY,
            tiles,
            false,
        );
        standing.hall(
            &q((755.0, 900.0), (762.0, 935.0)),
            STOREY * 3.0,
            rgb(0.86, 0.74, 0.6),
            PLASTER,
            STOREY,
            tiles,
            false,
        );
        basilica(&mut standing, city.at((850.0, 914.0)), east, istrian);
        let bell = city.at((818.0, 942.0));
        let angle = PI / 4.0;
        standing.walls(bell, &ngon(bell, 0.04, 4, angle), 0.0, 0.62, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        standing.walls(bell, &ngon(bell, 0.043, 4, angle), 0.62, 0.7, istrian, ARCADE, (BAY, STOREY, 0.0), 0.8);
        standing.spire(bell, &ngon(bell, 0.04, 4, angle), 0.7, 0.16, LEAD_GREY, LEAD);
        // The Doge's Palace: arcades of Istrian stone below, its walls of pink and white above.
        let p = q((845.0, 934.0), (889.0, 964.0));
        standing.hall(&p, STOREY * 1.6, istrian, ARCADE, STOREY * 0.8, tiles, true);
        let upper = framed(middle(&p), east, [0.0, 1.0], (-0.135, 0.135), (-0.09, 0.09));
        standing.prism(middle(&p), &upper, STOREY * 1.6, STOREY * 3.4, rgb(0.9, 0.74, 0.7), STRIPED);
        standing.roof(middle(&p), &upper, STOREY * 3.4, 0.03, tiles, rgb(0.9, 0.74, 0.7), true);
        for x in [822.0, 838.0] {
            monument(&mut standing, city.at((x, 961.0)), 0);
        }
    }

    let civic = city.at((850.0, 930.0));
    standing.shrink_by(grand_from, civic, (1.0, 0.55), true);
    // The Rialto: the wooden bridge of 1458 over the Grand Canal at its bend, its shops along it.
    {
        let want = city.at((744.0, 818.0));
        let k = (1..grand.len() - 1)
            .min_by(|a, b| length(sub(grand[*a], want)).total_cmp(&length(sub(grand[*b], want))))
            .unwrap_or(1);
        let over = turn(unit(sub(grand[k + 1], grand[k - 1])));
        let at = grand[k];
        // (At the measure of St Mark's and the Doge's Palace about it.)
        let from = standing.mark();
        bridge(&mut standing, sub(at, mul(over, 0.1)), add(at, mul(over, 0.1)), true, rgb(0.5, 0.38, 0.26), tiles);
        standing.shrink_by(from, at, (1.0, 0.55), true);
    }
    // Bridges over the rii, here and there.
    for isle in &isles {
        for (canal, wide) in isle.canals.iter().filter(|(_, wide)| *wide < GRAND) {
            let line = Line::new(canal.clone());
            let mut a = 0.25;
            while a < line.length() {
                let (p, along) = line.at(a);
                let over = turn(along);
                let (from, to) = (sub(p, mul(over, wide * 0.5 + 0.02)), add(p, mul(over, wide * 0.5 + 0.02)));
                if !isle.wet(ground, from) && !isle.wet(ground, to) && rng.chance(0.55) {
                    // (Of timber, most of them in 1490, low over the rio.)
                    let from_mark = standing.mark();
                    bridge(&mut standing, from, to, false, rgb(0.47, 0.37, 0.26), tiles);
                    standing.shrink_by(from_mark, lerp(from, to, 0.5), (1.0, 0.45), true);
                }
                a += rng.range(0.3, 0.55);
            }
        }
    }

    let arsenal_from = standing.mark();
    let mut in_basin: Vec<P2> = Vec::new();
    // The Arsenale: its walls with their towers round the basin, its sheds about the water on every side, its water
    // gate between two towers at the canal from St Mark's, and its land gate (1460) beside it.
    {
        let (lo, hi) = arsenale;
        let rim = 0.24;
        let (b0, b1) = (add(lo, [rim, rim]), sub(hi, [rim, rim]));
        let gate = city.at((1003.0, 945.0))[0];
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let earth = rgb(0.6, 0.47, 0.36);
        for strip in [
            rect(lo[0], lo[1], hi[0], b0[1]),
            rect(lo[0], b1[1], gate - 0.05, hi[1]),
            rect(gate + 0.05, b1[1], hi[0], hi[1]),
            rect(lo[0], b0[1], b0[0], b1[1]),
            rect(b1[0], b0[1], hi[0], b1[1]),
        ] {
            soil.lay(&strip, &[[1.0, 0.0]], earth, PAVED);
        }
        for strip in [
            rect(b0[0], b0[1] - 0.022, b1[0], b0[1]),
            rect(b0[0], b1[1], b1[0], b1[1] + 0.022),
            rect(b0[0] - 0.022, b0[1], b0[0], b1[1]),
            rect(b1[0], b0[1], b1[0] + 0.022, b1[1]),
        ] {
            soil.lay(&strip, &[[1.0, 0.0]], istrian, PAVED);
        }
        // The sheds (tese) where the galleys were built, roofed in tiles, their open ends to the basin.
        let mut x = b0[0];
        while x < b1[0] - 0.05 {
            standing.hall(&rect(x, lo[1] + 0.05, x + 0.055, b0[1] - 0.03), 0.07, brick, BRICK, STOREY, tiles, false);
            if x + 0.055 < gate - 0.06 || x > gate + 0.06 {
                standing.hall(
                    &rect(x, b1[1] + 0.03, x + 0.055, hi[1] - 0.05),
                    0.07,
                    brick,
                    BRICK,
                    STOREY,
                    tiles,
                    false,
                );
            }
            x += 0.065;
        }
        let mut y = b0[1];
        while y < b1[1] - 0.05 {
            standing.hall(&rect(lo[0] + 0.05, y, b0[0] - 0.03, y + 0.055), 0.07, brick, BRICK, STOREY, tiles, false);
            standing.hall(&rect(b1[0] + 0.03, y, hi[0] - 0.05, y + 0.055), 0.07, brick, BRICK, STOREY, tiles, false);
            y += 0.065;
        }
        let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
        for k in 0..4 {
            let (p, q) = (corners[k], corners[(k + 1) % 4]);
            if k == 2 {
                // The south wall, open at the water gate.
                standing.curtain(p, [gate + 0.06, hi[1]], 0.13, 0.035, brick);
                standing.curtain([gate - 0.06, hi[1]], q, 0.13, 0.035, brick);
            } else {
                standing.curtain(p, q, 0.13, 0.035, brick);
            }
            standing.great_tower(p, 0.035, 4, PI / 4.0, 0.18, brick, None);
            standing.great_tower(lerp(p, q, 0.5), 0.03, 4, PI / 4.0, 0.16, brick, None);
        }
        for side in [-1.0, 1.0] {
            standing.great_tower([gate + side * 0.075, hi[1]], 0.035, 4, PI / 4.0, 0.24, brick, Some(tiles));
        }
        gatehouse(&mut standing, [gate - 0.2, hi[1]], [gate - 0.12, hi[1]], 0.2, istrian, None);
        for k in 0..3 {
            let at = [lerp(b0, b1, 0.25 + 0.25 * k as f32)[0], (b0[1] + b1[1]) / 2.0 + 0.05 * (k as f32 - 1.0)];
            in_basin.push(at);
        }
    }

    standing.shrink_by(arsenal_from, lerp(arsenale.0, arsenale.1, 0.5), (1.0, 0.5), true);
    // Its galleys afloat in the basin, at the ships' measure as the others are (not squashed with its walls).
    for at in in_basin {
        let from = standing.mark();
        galley(&mut standing, at, east, 0.26, false, false, colors, &mut rng);
        standing.shrink(from, at, SHIPS, true);
    }
    // Ships: galleys moored along the Molo and the Riva, carracks at anchor in the basin of St Mark and the Giudecca
    // canal; boats on the canals; the ferries across to the mainland.
    {
        let wind = rng.range(0.0, TAU);
        let mut x = 870.0;
        while x < 1140.0 {
            let at = city.at((x, 994.0));
            if afloat(at, 0.08) {
                {
                    let from = standing.mark();
                    galley(&mut standing, at, east, 0.28, rng.chance(0.3), false, colors, &mut rng);
                    standing.shrink(from, at, SHIPS, true);
                }
            }
            x += 48.0;
        }
        for (x, y) in [(900.0, 1040.0), (1010.0, 1048.0), (1100.0, 1050.0), (1190.0, 1070.0), (1060.0, 1110.0)] {
            let at = city.at((x, y));
            if afloat(at, 0.18) {
                let lying = wind + rng.range(-0.2, 0.2);
                {
                    let from = standing.mark();
                    carrack(
                        &mut standing,
                        at,
                        [lying.cos(), lying.sin()],
                        rng.range(0.32, 0.4),
                        false,
                        colors,
                        &mut rng,
                    );
                    standing.shrink(from, at, SHIPS, true);
                }
            }
        }
        for x in [380.0, 560.0, 720.0] {
            let at = city.at((x, 1089.0));
            if afloat(at, 0.1) {
                {
                    let from = standing.mark();
                    carrack(&mut standing, at, east, rng.range(0.3, 0.36), false, colors, &mut rng);
                    standing.shrink(from, at, SHIPS, true);
                }
            }
        }
        for isle in &isles {
            for (canal, _) in &isle.canals {
                let line = Line::new(canal.clone());
                let mut a = rng.range(0.1, 0.3);
                while a < line.length() {
                    let (p, along) = line.at(a);
                    if within(&isle.outline, p) {
                        let at = add(p, mul(turn(along), rng.range(-0.015, 0.015)));
                        {
                            let from = standing.mark();
                            boat(&mut standing, at, along, rng.range(0.05, 0.08), None, &mut rng);
                            standing.shrink(from, at, SHIPS, true);
                        }
                    }
                    a += rng.range(0.25, 0.6);
                }
            }
        }
        let facing = city.at(FACING);
        let quay = sub(landing, mul(inland, QUAYSIDE));
        for k in 0..4 {
            let at = lerp(quay, facing, 0.2 + 0.2 * k as f32);
            if afloat(at, 0.05) {
                {
                    let from = standing.mark();
                    boat(&mut standing, at, unit(sub(facing, quay)), 0.08, Some(k % 2 == 0), &mut rng);
                    standing.shrink(from, at, SHIPS, true);
                }
            }
        }
    }

    // Mestre's canals, the Salso down from the country through the quarter: water laid on the land.
    let mestre_quarter = &isles[isles.len() - 1];
    for (canal, wide) in &mestre_quarter.canals {
        let line = Line::new(canal.clone());
        let mut a = 0.0;
        while a < line.length() {
            let (p, way) = line.at(a);
            let (q, _) = line.at((a + 0.06).min(line.length()));
            if ground.shore(p) > -0.25 {
                let n = mul(turn(way), wide / 2.0);
                soil.lay(&[sub(p, n), sub(q, n), add(q, n), add(p, n)], &[[1.0, 0.0]], rgb(0.18, 0.29, 0.31), CANAL);
            }
            a += 0.06;
        }
    }
    // Its walls on the landward side, down to the water at either end, their towers; three gates, the clock tower
    // over the middle one; the mainland's roads coming in at them.
    let side = turn(inland);
    // (At the measure of the walls of the towns about it, as Venice's great buildings are: half as high as drawn.)
    let walls_from = standing.mark();
    let gates: Vec<usize> = [0.28, 0.5, 0.75].iter().map(|f| ((back.len() - 1) as f32 * f) as usize).collect();
    for k in 0..back.len() - 1 {
        let (p, q) = (back[k], back[k + 1]);
        if gates.contains(&k) {
            gatehouse(&mut standing, p, q, 0.2, brick, Some(tiles));
            if k == gates[1] {
                let at = add(lerp(p, q, 0.5), mul(unit(sub(mestre, lerp(p, q, 0.5))), 0.0));
                standing.tower(
                    &ngon(at, 0.035, 4, PI / 4.0 + side[1].atan2(side[0])),
                    0.42,
                    brick,
                    Some((0.08, tiles)),
                );
            }
        } else {
            standing.curtain(p, q, 0.14, 0.035, brick);
        }
        if k % 2 == 0 && !gates.contains(&k) && !gates.contains(&(k.wrapping_sub(1))) {
            standing.great_tower(p, 0.035, 4, PI / 4.0, 0.2, brick, None);
        }
    }
    for (end, toward) in
        [(back[0], mestre_quarter.outline[0]), (back[back.len() - 1], mestre_quarter.outline[back.len() - 1])]
    {
        standing.curtain(end, lerp(end, toward, 0.85), 0.14, 0.035, brick);
        standing.great_tower(end, 0.04, 4, PI / 4.0, 0.22, brick, None);
    }
    standing.shrink_by(walls_from, mestre, (1.0, 0.5), true);
    let reach = crate::roads::reach(site.size.radius);
    let mut ways = Ways::new();
    for link in &site.links {
        let line: Vec<P2> = link.points.iter().map(|p| ground.local(*p)).collect();
        let Some(k) = line.iter().position(|p| length(sub(*p, mestre)) > reach - 0.4) else {
            continue;
        };
        let leaves = line[k];
        let Some(gate) = gates
            .iter()
            .map(|g| lerp(back[*g], back[*g + 1], 0.5))
            .min_by(|a, b| length(sub(*a, leaves)).total_cmp(&length(sub(*b, leaves))))
        else {
            continue;
        };
        let from = add(gate, mul(unit(sub(gate, mestre)), 0.08));
        let path =
            route(from, leaves, 0.1, |p, q| going(ground, p, q, false, site.seed, (&|p| ground.raised(p), EASY_GRADE)));
        if path.len() < 2 || length(sub(path[path.len() - 1], leaves)) > 0.3 {
            continue;
        }
        let mut way = natural(&path, 0.045);
        way.insert(0, gate);
        for p in &line[k + 1..] {
            if length(sub(*p, mestre)) > reach + 0.6 {
                break;
            }
            way.push(*p);
        }
        ways.lay(ground, &way, link.rank);
    }

    finish_all(ground, (standing, near, far), soil, ways.drawn)
}

/// Mestre's quarter on the mainland's shore about `landing`: its outline (its quays along the water, its back on the
/// land, narrowing to the water at either end), its canals (the Salso down from the country, a rio to a little
/// basin), and its landward edge, where its walls stand.
fn quarter(ground: &Ground, landing: P2, inland: P2, seed: u32) -> (Placed, Vec<P2>) {
    let side = turn(inland);
    let steps = 18;
    let (mut front, mut back) = (Vec::new(), Vec::new());
    let at = |u: f32| shore_near(ground, add(landing, mul(side, u)));
    for k in 0..=steps {
        let u = -QUARTER + 2.0 * QUARTER * k as f32 / steps as f32;
        let (q, n) = at(u);
        let f = u / QUARTER;
        let deep = (QUARTER_DEEP + 0.3 * (smooth(u * 1.7, seed) - 0.5)) * (1.0 - f.powi(4)).max(0.0).sqrt().max(0.25);
        front.push(sub(q, mul(n, QUAYSIDE)));
        back.push(add(q, mul(n, deep)));
    }
    let outline: Vec<P2> = front.iter().chain(back.iter().rev()).copied().collect();
    let (q, n) = at(0.35);
    let salso = rounded(&[
        add(add(q, mul(n, 2.0)), mul(side, 0.2)),
        add(add(q, mul(n, 1.0)), mul(side, -0.1)),
        add(q, mul(n, 0.4)),
        sub(q, mul(n, QUAYSIDE + 0.3)),
    ]);
    let (r, m) = at(-0.9);
    let rio = vec![add(r, mul(m, 0.75)), sub(r, mul(m, QUAYSIDE + 0.3))];
    let placed = Placed {
        isle: Isle::Mestre,
        origin: landing,
        shrink: 1.0,
        about: FACING,
        outline,
        canals: vec![(salso, SALSO), (rio, RIO)],
    };
    (placed, back)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Houses,
    Garden,
    Campo,
    Friars,
    Cathedral,
    Monastery,
    Furnace,
}

/// Where the vertical line at `x` crosses `outline`, north to south.
fn crossings(outline: &[P2], x: f32) -> Vec<f32> {
    let mut ys = Vec::new();
    for k in 0..outline.len() {
        let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
        if (a[0] <= x) != (b[0] <= x) {
            ys.push(a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]));
        }
    }
    ys.sort_by(f32::total_cmp);
    ys
}

/// An island cut into blocks: columns `wide` from west to east, each cut into blocks about `long` from north to
/// south, the outer ones following its shore.
fn blocks(outline: &[P2], (wide, long): (f32, f32)) -> Vec<Vec<P2>> {
    let (west, east) = outline.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let mut out = Vec::new();
    let mut x0 = west;
    while x0 < east - 0.02 {
        let x1 = (x0 + wide).min(east);
        let (left, right) = (crossings(outline, x0 + 1e-3), crossings(outline, x1 - 1e-3));
        let spans: Vec<[f32; 4]> = if left.len() == right.len() && left.len() >= 2 {
            left.as_chunks::<2>()
                .0
                .iter()
                .zip(right.as_chunks::<2>().0)
                .map(|(l, r)| [l[0], l[1], r[0], r[1]])
                .collect()
        } else {
            crossings(outline, (x0 + x1) / 2.0).as_chunks::<2>().0.iter().map(|m| [m[0], m[1], m[0], m[1]]).collect()
        };
        for [a0, b0, a1, b1] in spans {
            let (top, bottom) = (a0.max(a1), b0.min(b1));
            let mut prev = ([x0, a0], [x1, a1]);
            let mut g = (top / long).ceil() * long;
            while g < bottom {
                if g - top > 0.3 * long && bottom - g > 0.3 * long {
                    let next = ([x0, g], [x1, g]);
                    out.push(vec![prev.0, prev.1, next.1, next.0]);
                    prev = next;
                }
                g += long;
            }
            out.push(vec![prev.0, prev.1, [x1, b1], [x0, b0]]);
        }
        x0 = x1;
    }
    out
}

/// The blocks cut along the canals that cross them: the water of each canal between the blocks on its banks.
fn cut(mut pieces: Vec<Vec<P2>>, canals: &[(Vec<P2>, f32)]) -> Vec<Vec<P2>> {
    for (canal, wide) in canals {
        pieces = pieces
            .into_iter()
            .flat_map(|piece| {
                let center = middle(&piece);
                let reach = piece.iter().map(|p| length(sub(*p, center))).fold(0.0, f32::max);
                if away(canal, center) > reach + wide {
                    return vec![piece];
                }
                let k = (0..canal.len() - 1)
                    .min_by(|x, y| away(&canal[*x..=*x + 1], center).total_cmp(&away(&canal[*y..=*y + 1], center)))
                    .unwrap_or(0);
                let (q, n) = (canal[k], turn(unit(sub(canal[k + 1], canal[k]))));
                vec![
                    clip(&piece, add(q, mul(n, -wide / 2.0)), n),
                    clip(&piece, add(q, mul(n, wide / 2.0)), mul(n, -1.0)),
                ]
            })
            .filter(|piece| piece.len() >= 3 && area(piece) > 0.002)
            .collect();
    }
    pieces
}

/// `piece` less what of it lies in the box from `lo` to `hi` (a place laid apart), or nothing if it lies in it.
fn outside(piece: Vec<P2>, lo: P2, hi: P2) -> Option<Vec<P2>> {
    let c = middle(&piece);
    let beyond = [lo[0] - c[0], c[0] - hi[0], lo[1] - c[1], c[1] - hi[1]];
    let (k, far) = beyond.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
    if far <= 0.0 {
        return None;
    }
    let (x0, x1) = piece.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let (y0, y1) = piece.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
    if x1 <= lo[0] || x0 >= hi[0] || y1 <= lo[1] || y0 >= hi[1] {
        return Some(piece);
    }
    let (on, toward) = match k {
        0 => (lo, [1.0, 0.0]),
        1 => (hi, [-1.0, 0.0]),
        2 => (lo, [0.0, 1.0]),
        _ => (hi, [0.0, -1.0]),
    };
    Some(clip(&piece, on, toward))
}

/// A piece's area, measured from its first corner (the map's coordinates are large for single floats).
fn area(piece: &[P2]) -> f32 {
    let mut twice = 0.0;
    for k in 1..piece.len().saturating_sub(1) {
        let (a, b) = (sub(piece[k], piece[0]), sub(piece[k + 1], piece[0]));
        twice += a[0] * b[1] - b[0] * a[1];
    }
    twice.abs() / 2.0
}

/// The way out of a piece across its side from `a` to `b`, `c` its middle.
fn outward(a: P2, b: P2, c: P2) -> P2 {
    let n = turn(unit(sub(b, a)));
    if dot(n, sub(lerp(a, b, 0.5), c)) < 0.0 { mul(n, -1.0) } else { n }
}

/// Which of a block's sides meet the water.
fn water_sides(piece: &[P2], isle: &Placed, ground: &Ground) -> Vec<bool> {
    let c = middle(piece);
    (0..piece.len())
        .map(|k| {
            let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
            length(sub(b, a)) > 0.01 && isle.wet(ground, add(lerp(a, b, 0.5), mul(outward(a, b, c), 0.03)))
        })
        .collect()
}

/// `piece` drawn in by `by` toward its middle: the houses behind their street or quay.
fn inset(piece: &[P2], by: f32) -> Vec<P2> {
    let c = middle(piece);
    piece.iter().map(|p| lerp(*p, c, (by / length(sub(*p, c)).max(1e-6)).min(0.5))).collect()
}

/// The plaster of Venice's houses: reds, ochres, pinks and the white of marmorino; and its palaces' paler fronts.
const VENETIAN_PLASTERS: [(f32, f32, f32); 6] = [
    (0.78, 0.42, 0.32),
    (0.84, 0.6, 0.42),
    (0.86, 0.7, 0.62),
    (0.82, 0.52, 0.38),
    (0.9, 0.85, 0.74),
    (0.74, 0.36, 0.3),
];
const PALACE_PLASTERS: [(f32, f32, f32); 4] =
    [(0.93, 0.89, 0.8), (0.92, 0.76, 0.7), (0.9, 0.87, 0.79), (0.9, 0.78, 0.62)];

/// A block of houses wall to wall, three to five storeys, their funnel chimneys on the roofs (P-60: at the inland
/// towns' measure, `FINE`; the user, 3 December, of the ports' "big buildings"): rows of them back to back along the
/// block's longest side, a calle between each pair of rows, every house its own width and depth, so that the block is
/// built over to its quays as de' Barbari's view of 1500 shows it, no open ground but the campi; the palaces along
/// the Grand Canal (`palace`) wider, taller and paler. Each row is also drawn whole, as one long house, for `far`.
fn insula(
    (out, far): (&mut Geometry, &mut Geometry),
    block: &[P2],
    tiles: Rgb,
    palace: &dyn Fn(P2) -> bool,
    rng: &mut Rng,
) {
    let n = block.len();
    if n < 3 {
        return;
    }
    let center = middle(block);
    // Its rows run along its longest side, from it inward.
    let k = (0..n)
        .max_by(|i, j| {
            length(sub(block[(*i + 1) % n], block[*i])).total_cmp(&length(sub(block[(*j + 1) % n], block[*j])))
        })
        .unwrap_or(0);
    // (Some blocks' rows run the other way, as the calli of a sestiere do from rio to rio.)
    let k = if rng.chance(0.5) { (k + 1) % n } else { k };
    let a = block[k];
    let u = unit(sub(block[(k + 1) % n], a));
    let v = if dot(turn(u), sub(center, a)) >= 0.0 { turn(u) } else { mul(turn(u), -1.0) };
    let (mut s0, mut s1, mut t1) = (f32::MAX, f32::MIN, f32::MIN);
    for p in block {
        let d = sub(*p, a);
        s0 = s0.min(dot(d, u));
        s1 = s1.max(dot(d, u));
        t1 = t1.max(dot(d, v));
    }
    let room = inset(block, 0.003);
    let fits = |q: &[P2; 4]| q.iter().all(|p| within(&room, *p));
    let calle = 0.011;
    let mut t = 0.0;
    let mut row = 0;
    // The calli across each pair of rows, every few houses, never in line with the next pair's (de' Barbari's view
    // draws no long straight lanes but the Mercerie): where they fall along the rows.
    let crossings = |rng: &mut Rng| -> Vec<(f32, f32)> {
        let mut at = s0 + rng.range(0.03, 0.12);
        let mut out = Vec::new();
        while at < s1 {
            let wide = calle * rng.range(0.55, 0.9);
            out.push((at, at + wide));
            at += wide + rng.range(0.06, 0.15);
        }
        out
    };
    let mut across = crossings(rng);
    while t < t1 - 0.012 {
        let deep = FINE * rng.range(0.07, 0.095);
        // Back to back: this row faces the calle (or the quay) before it, the next the one after it.
        let (front, back) = (t, (t + deep).min(t1));
        let mut s = s0 + rng.range(0.0, 0.01);
        let mut run: Vec<([P2; 4], f32, Rgb)> = Vec::new();
        let flush = |run: &mut Vec<([P2; 4], f32, Rgb)>, far: &mut Geometry| {
            if let (Some(first), Some(last)) = (run.first(), run.last()) {
                let whole = [first.0[0], last.0[1], last.0[2], first.0[3]];
                let tall = run.iter().map(|r| r.1).sum::<f32>() / run.len() as f32;
                far.hall_by(FINE, &whole, tall, first.2, PLASTER, STOREY, tiles, false);
            }
            run.clear();
        };
        while s < s1 - 0.008 {
            // (Whether it fronts the Grand Canal is asked on the side it faces: the calle or water before it, or
            // after it for the back row of a pair.)
            let facing = if row % 2 == 0 { front - 0.03 } else { back + 0.03 };
            let grand = palace(add(a, add(mul(u, s), mul(v, facing))));
            let wide = FINE * if grand { rng.range(0.11, 0.16) } else { rng.range(0.06, 0.1) };
            let at = add(a, add(mul(u, s + 0.5 * wide), mul(v, 0.5 * (front + back))));
            // Each house's back a little in or out of its neighbour's, its sides not quite square.
            let lean = rng.range(-0.002, 0.002);
            let quad = [
                add(a, add(mul(u, s), mul(v, front))),
                add(a, add(mul(u, s + wide), mul(v, front))),
                add(a, add(mul(u, s + wide + lean), mul(v, back + rng.range(-0.002, 0.002)))),
                add(a, add(mul(u, s + lean), mul(v, back))),
            ];
            let from = s;
            s += wide;
            if let Some(gap) = across.iter().find(|(g0, g1)| from < *g1 - 1e-4 && s > *g0) {
                // A calle across: the house gives way to it.
                s = gap.1.max(from + 1e-3);
                flush(&mut run, far);
                continue;
            }
            if !fits(&quad) {
                flush(&mut run, far);
                continue;
            }
            let (storeys, plaster) = if grand {
                (rng.pick(&[4.0, 4.0, 5.0]), shade(rgb_of(rng.pick(&PALACE_PLASTERS)), rng.range(0.94, 1.03)))
            } else {
                (
                    rng.pick(&[3.0, 3.0, 4.0, 4.0, 5.0]),
                    shade(rgb_of(rng.pick(&VENETIAN_PLASTERS)), rng.range(0.88, 1.05)),
                )
            };
            let tall = STOREY * storeys;
            let roof = shade(tiles, rng.range(0.85, 1.08));
            out.hall_by(FINE, &quad, tall, plaster, PLASTER, STOREY, roof, rng.chance(0.2));
            if rng.chance(0.4) {
                // A funnel chimney: its stack, and its wide crown.
                let top = FINE * (tall + 0.03);
                out.prism(at, &ngon(at, 0.003, 4, 0.3), top - 0.012, top + 0.01, rgb(0.66, 0.4, 0.32), BRICK);
                out.prism(at, &ngon(at, 0.005, 6, 0.0), top + 0.01, top + 0.015, rgb(0.7, 0.45, 0.36), PLAIN);
            }
            run.push((quad, tall, plaster));
            // (From afar a few houses together as one, not a whole row: its roofline still steps.)
            if run.len() >= 3 && rng.chance(0.4) {
                flush(&mut run, far);
            }
        }
        flush(&mut run, far);
        t = back;
        row += 1;
        // A calle after every pair of rows, now and then after three (its width as it comes).
        if row >= 2 && (row >= 3 || rng.chance(0.7)) {
            t += calle * rng.range(0.55, 1.2);
            row = 0;
            across = crossings(rng);
        }
    }
}

/// A walled garden, its trees (on a stream of their own), a house at its corner.
fn garden(out: &mut Geometry, soil: &mut Geometry, piece: &[P2], tiles: Rgb, rng: &mut Rng) {
    let c = middle(piece);
    let reach = piece.iter().map(|p| length(sub(*p, c))).fold(0.0, f32::max);
    soil.lay(piece, &[[1.0, 0.0]], rgb(0.4, 0.47, 0.25), GRASS);
    let room: Vec<P2> = inset(piece, 0.03);
    let count = 3 + (reach * 12.0) as usize;
    let kinds = [TREE_WALNUT, TREE_SHRUB, TREE_POLLARD, TREE_CYPRESS];
    grove(out, c, reach * 0.8, count, &kinds, &mut rng.trees(0x6a2d), |p| within(&room, p));
    // Its walls a plain brick garden wall about a man's height and a half, no battlements; its house as the finer
    // houses are.
    for k in 0..piece.len() {
        let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
        if length(sub(b, a)) > 0.02 {
            garden_wall(out, a, b, (0.004, 0.011), rgb(0.74, 0.46, 0.36));
        }
    }
    if rng.chance(0.6) && piece.len() >= 3 {
        let corner = lerp(piece[0], c, 0.3);
        let house = framed(corner, [1.0, 0.0], [0.0, 1.0], (-0.025, 0.025), (-0.02, 0.02));
        let plaster = shade(rgb_of(rng.pick(&VENETIAN_PLASTERS)), rng.range(0.9, 1.04));
        out.hall_by(FINE, &house, STOREY * 2.0, plaster, PLASTER, STOREY, tiles, false);
    }
}

/// A glass furnace on Murano: its brick hall and its stacks.
fn furnace(out: &mut Geometry, piece: &[P2], brick: Rgb, tiles: Rgb, rng: &mut Rng) {
    let c = middle(piece);
    let hall = framed(c, [1.0, 0.0], [0.0, 1.0], (-0.08, 0.08), (-0.05, 0.05));
    out.hall(&hall, STOREY * 2.0, brick, BRICK, STOREY, tiles, false);
    for u in [-0.05, 0.05] {
        let at = add(c, [u, rng.range(-0.02, 0.02)]);
        out.prism(at, &ngon(at, 0.012, 4, 0.0), 0.0, STOREY * 3.5, shade(brick, 0.85), BRICK);
    }
}

/// One of the friars' great brick churches (or a cathedral): its long nave, its apse to the east, its tall campanile.
/// Its campanile of brick, or of `white` stone (San Pietro's).
fn friars_church(
    out: &mut Geometry,
    soil: &mut Geometry,
    piece: &[P2],
    walls: Rgb,
    stone: Rgb,
    tiles: Rgb,
    white: Option<Rgb>,
) {
    let c = middle(piece);
    soil.lay(piece, &[[1.0, 1.0]], rgb(0.68, 0.5, 0.4), PAVED);
    let (east, south) = ([1.0, 0.0], [0.0, 1.0]);
    let nave = framed(add(c, [-0.015, 0.01]), east, south, (-0.1, 0.09), (-0.05, 0.05));
    out.hall(&nave, 0.2, walls, BRICK, STOREY * 1.5, tiles, false);
    let apse = add(c, [0.085, 0.01]);
    out.prism(apse, &ngon(apse, 0.04, 7, 0.0), 0.0, 0.16, walls, BRICK);
    out.spire(apse, &ngon(apse, 0.04, 7, 0.0), 0.16, 0.04, tiles, PLAIN);
    let front = framed(add(c, [-0.118, 0.01]), east, south, (-0.004, 0.004), (-0.05, 0.05));
    out.prism(middle(&front), &front, 0.0, 0.24, walls, BRICK);
    let bell = add(c, [0.06, -0.075]);
    let (shaft, made) = white.map_or((walls, BRICK), |w| (w, STONE));
    out.walls(bell, &ngon(bell, 0.026, 4, PI / 4.0), 0.0, 0.56, shaft, made, (BAY, STOREY, 0.0), 0.7);
    out.walls(bell, &ngon(bell, 0.029, 4, PI / 4.0), 0.56, 0.62, stone, ARCADE, (BAY, STOREY, 0.0), 0.8);
    if white.is_some() {
        out.dome(bell, bell, 0.026, 8, 0.0, 0.62, 0.05, LEAD_GREY, LEAD);
    } else {
        out.spire(bell, &ngon(bell, 0.026, 8, 0.0), 0.62, 0.09, walls, BRICK);
    }
    well(out, add(c, [-0.06, 0.085]));
}

/// A monastery on its island: its church and campanile, its cloister round a green garth;
/// San Michele's church of white stone (Codussi, 1469–78), the others of brick.
#[allow(clippy::too_many_arguments)]
fn monastery(
    out: &mut Geometry,
    soil: &mut Geometry,
    piece: &[P2],
    brick: Rgb,
    stone: Rgb,
    tiles: Rgb,
    white: bool,
    rng: &mut Rng,
) {
    let c = middle(piece);
    let (east, south) = ([1.0, 0.0], [0.0, 1.0]);
    let (walls, material) = if white { (stone, STONE) } else { (brick, BRICK) };
    let church = framed(add(c, [0.0, -0.06]), east, south, (-0.1, 0.08), (-0.035, 0.035));
    out.hall(&church, 0.15, walls, material, STOREY * 1.5, tiles, false);
    let front = framed(add(c, [-0.104, -0.06]), east, south, (-0.004, 0.004), (-0.035, 0.035));
    out.prism(middle(&front), &front, 0.0, 0.19, walls, material);
    let bell = add(c, [0.1, -0.07]);
    out.walls(bell, &ngon(bell, 0.022, 4, PI / 4.0), 0.0, 0.4, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
    out.spire(bell, &ngon(bell, 0.022, 4, PI / 4.0), 0.4, 0.08, LEAD_GREY, LEAD);
    // The cloister: four low ranges round the garth.
    let garth = add(c, [0.0, 0.05]);
    soil.lay(&framed(garth, east, south, (-0.07, 0.07), (-0.05, 0.05)), &[[1.0, 0.0]], rgb(0.44, 0.52, 0.28), GRASS);
    for (u, v) in [
        ((-0.09, 0.09), (-0.07, -0.05)),
        ((-0.09, 0.09), (0.05, 0.07)),
        ((-0.09, -0.07), (-0.05, 0.05)),
        ((0.07, 0.09), (-0.05, 0.05)),
    ] {
        out.hall(&framed(garth, east, south, u, v), STOREY * 1.5, rgb(0.82, 0.66, 0.52), ARCADE, STOREY, tiles, false);
    }
    well(out, garth);
    let _ = rng.unit();
}

/// A campo: its paving, its church with its brick campanile, its stone wellhead.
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
    out.spire(bell, &ngon(bell, 0.022, 4, angle), 0.47, rng.range(0.06, 0.1), LEAD_GREY, LEAD);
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
        out.dome(c, c, 0.03, 8, 0.0, 0.16, 0.045, LEAD_GREY, LEAD);
        out.spire(c, &ngon(c, 0.006, 6, 0.0), 0.205, 0.025, rgb(0.85, 0.7, 0.3), LEAD);
    }
    let front = framed(add(at, mul(way, -0.115)), way, side, (-0.005, 0.005), (-0.11, 0.11));
    out.walls(middle(&front), &front, 0.0, 0.15, stone, ARCADE, (BAY, STOREY * 1.3, 0.0), 0.75);
    out.top(middle(&front), &front, 0.15, shade(stone, 0.9), STONE);
}
