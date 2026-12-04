//! How great each Italian town stood in 1490, as the evidence gives it (P-62; the user, 4 December: "If there is a
//! real info for the size of the town, use it. If no size info and there is a valid population estimation, then use
//! it to estimate the size. If no real info after a genuine research, estimate it what we have in our hand"): every
//! county seat and small town of `data/map/sizes-1490.json`, each with what its walls enclosed (`measured`: hectares
//! from its circuit), else its people of about 1490 (`population`) or the file's estimate (`estimate`), with their
//! sources. No game number sizes a town: not its county's people, nor `places.bin`'s share of them.

use std::f32::consts::PI;

/// People a hectare inside a medieval Italian town's walls where they were full, to find the ground a town held from
/// its people where its walls were never measured: 200. The towns of this same file whose circuits are measured and
/// whose people are counted (Bairoch, Batou and Chèvre 1988, the Lexikon des Mittelalters, Russell 1972, through
/// Buringh 2021) and whose walls were full in 1490 (150 a hectare and more) hold from 160 to 390 a hectare, some 230
/// in the middle (Rimini 161, Cortona 166, San Gimignano 190, Norcia 221, Palermo 230, Crema 231, Macerata 263, Genoa
/// 334, Sassari 394); 200 keeps a little under that middle for the orti, convents' grounds and squares every walled
/// town held, within the 150 to 350 of the urban histories, and above the 117 to 185 of Cesaretti, Lobo, Bettencourt,
/// Ortman and Smith's fit of the settled areas of 173 European towns of about 1300 ("Population-Area Relationship for
/// Medieval European Cities", PLoS ONE 11(10), 2016), since walls hemmed Italy's towns in more than the north's.
pub const DENSITY: f32 = 200.0;
/// Below this many people a hectare a measured town's walls stood round more than it filled (Pistoia's 41, Pisa's 54,
/// Verona's 88): its streets are built and the ground between them is orti, vineyards and orchards.
pub const FULL: f32 = 150.0;
/// How many times its true size a town's walls are drawn: as the towns laid from their surveys are
/// (`towns-1490.json`'s `laid.scale`: Florence, Genoa, Naples, Palermo), so that every town stands at its true size
/// against them and against each other.
pub const DRAWN: f32 = 2.5;
/// The least a town's walls are drawn across (their radius, in the towns' layout's units) before they are drawn a
/// little larger than their measure: its houses are drawn some five times their true size and its great buildings
/// four (`city::FINE`, `inland::NAMED_GRAND`), so a town of two or three hectares drawn at `DRAWN` would hold no more
/// than its rocca and a few houses. Below it a town is drawn as great as the mean of the two (its true radius times
/// this, square-rooted): Legnano's 2.5 hectares as some 4, Certaldo's 2.6 as some 4.5, every town still smaller than
/// the next greater; from some 8 hectares up every town at its true measure.
const LEAST: f32 = 0.3;
/// What a town the file does not list is taken to hold (hectares): a seat as the file's smallest estimated sees, a
/// small town as the file's own estimate for a walled small town with nothing found (some 3 to 5 hectares).
const UNLISTED_SEAT: f32 = 20.0;
const UNLISTED_SMALL: f32 = 4.0;

/// A town as it stood in 1490.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TownSize {
    /// The ground its walls enclosed (or, open, its houses covered), in hectares.
    pub hectares: f32,
    /// Its people about 1490: as the file gives them, else as many as its ground held at `DENSITY`.
    pub people: f32,
    /// How much of its walled ground was built (1 a full town; a measured town that held fewer than `FULL` a hectare
    /// its share of that).
    pub built: f32,
    /// Whether it was walled in 1490, where the file says (`walled1490`).
    pub walls: Option<bool>,
    /// Its walls' radius as drawn, in the towns' layout's units (`DRAWN` times its true size).
    pub radius: f32,
}

impl Default for TownSize {
    fn default() -> Self {
        Self { hectares: UNLISTED_SMALL, people: UNLISTED_SMALL * DENSITY, built: 1.0, walls: None, radius: 0.2 }
    }
}

impl TownSize {
    /// A town of `hectares` (with its people, where known) at a place where a unit of the towns' layout spans
    /// `metres_a_unit` metres.
    pub fn new(hectares: f32, people: Option<f32>, walls: Option<bool>, metres_a_unit: f32) -> Self {
        let hectares = hectares.max(0.5);
        let built = people.map_or(1.0, |p| (p / hectares / FULL).clamp(0.2, 1.0));
        let radius = (hectares * 1.0e4 / PI).sqrt() * DRAWN / metres_a_unit.max(1.0);
        Self {
            hectares,
            people: people.unwrap_or(hectares * DENSITY),
            built,
            walls,
            radius: if radius < LEAST { (radius * LEAST).sqrt() } else { radius },
        }
    }

    /// A made-up town for the tests' made-up ground: as big as `people` made a town before the evidence sized them
    /// (the layouts the tests pin), all built.
    #[cfg(test)]
    pub(crate) fn like(people: f32, is_seat: bool) -> Self {
        let size = (people / 1000.0).sqrt();
        let radius = if is_seat { (0.21 * size).clamp(0.55, 3.8) } else { (0.20 * size + 0.12).clamp(0.32, 3.8) };
        Self { hectares: people / DENSITY, people, built: 1.0, walls: None, radius }
    }

    /// Its size as a seat's was read from its people (`sqrt(people / 1000)`): how far it grew out of its walls,
    /// how many parishes and villas it had.
    pub fn of_people(&self) -> f32 {
        (self.people / 1000.0).sqrt()
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    at: [f32; 2],
    area_ha: Option<f32>,
    population: Option<f32>,
    walled1490: Option<bool>,
    /// (Read by the tests, to tell the towns.)
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    name: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sizes {
    seats: Vec<Entry>,
    small_towns: Vec<Entry>,
}

fn sizes() -> &'static Sizes {
    static FILE: std::sync::OnceLock<Sizes> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/map/sizes-1490.json"))
            .unwrap_or(Sizes { seats: Vec::new(), small_towns: Vec::new() })
    })
}

/// How near (degrees) a listed town must be to the seat or the small town drawn: the file's seats lie at least 0.1
/// apart, its small towns 0.04.
const SEAT_NEAR: f32 = 0.05;
const SMALL_NEAR: f32 = 0.02;

fn entry((lat, lon): (f32, f32), is_seat: bool) -> Option<&'static Entry> {
    let (list, near) = if is_seat { (&sizes().seats, SEAT_NEAR) } else { (&sizes().small_towns, SMALL_NEAR) };
    list.iter()
        .map(|e| (e, (e.at[0] - lon).hypot(e.at[1] - lat)))
        .filter(|(_, d)| *d < near)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(e, _)| e)
}

/// The town at map pixel `at` (on a map `width` pixels across, Miller's projection), a county seat or a small town,
/// as the file gives it, its radius in the layout's units of towns drawn `scale` times their layout (the bridge's
/// `CITY_SCALE`).
pub fn town_size(width: usize, at: [f32; 2], is_seat: bool, scale: f32) -> TownSize {
    let (lat, lon) = crate::city::miller_lat_lon(width, at);
    let metres_a_unit = 40_075_000.0 / width as f32 * lat.to_radians().cos() * scale;
    match entry((lat, lon), is_seat) {
        Some(e) => {
            let hectares = e.area_ha.or(e.population.map(|p| p / DENSITY));
            let hectares = hectares.unwrap_or(if is_seat { UNLISTED_SEAT } else { UNLISTED_SMALL });
            // (Its people beside its measured area tell how full its walls were.)
            TownSize::new(hectares, e.population, e.walled1490, metres_a_unit)
        }
        None => TownSize::new(if is_seat { UNLISTED_SEAT } else { UNLISTED_SMALL }, None, None, metres_a_unit),
    }
}

/// The name the file gives the town at (`lat`, `lon`), if it lists it (the tests' and audits' way to tell them).
#[cfg(test)]
pub(crate) fn name_at(at: (f32, f32), is_seat: bool) -> Option<&'static str> {
    entry(at, is_seat).map(|e| e.name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 8192;

    fn at(lon: f32, lat: f32) -> [f32; 2] {
        let miller = |d: f32| 1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * d.to_radians()).tan().ln();
        [(lon + 180.0) / 360.0 * W as f32, (miller(84.0) - miller(lat)) * (W as f32 / std::f32::consts::TAU)]
    }

    #[test]
    fn every_town_is_sized_from_its_own_evidence() {
        let s = sizes();
        assert_eq!((s.seats.len(), s.small_towns.len()), (181, 459), "sizes-1490.json didn't read");
        // Measured: as its walls enclosed. Pisa's walls held 185 hectares and 10,000 people: built little more than
        // a third.
        let pisa = town_size(W, at(10.40, 43.72), true, 0.37);
        assert_eq!(pisa.hectares, 185.0);
        assert!((pisa.built - 10_000.0 / 185.0 / FULL).abs() < 1e-4, "{pisa:?}");
        // By its people: Lucca's 30,000 at the density of a full town.
        let lucca = town_size(W, at(10.505, 43.843), true, 0.37);
        assert_eq!((lucca.hectares, lucca.built), (30_000.0 / DENSITY, 1.0));
        // Verona larger than Ferrara, Ferrara than Siena, Siena than Volterra, as they stood.
        let r = |lon, lat| town_size(W, at(lon, lat), true, 0.37).radius;
        let (verona, ferrara, siena, volterra) = (r(11.0, 45.44), r(11.62, 44.836), r(11.331, 43.318), r(10.86, 43.40));
        assert!(verona > ferrara && ferrara > siena && siena > volterra, "{verona} {ferrara} {siena} {volterra}");
        // A small town by its own entry, never a seat's: San Gimignano's 21.1 hectares.
        let sg = town_size(W, at(11.02975, 43.4738), false, 0.37);
        assert_eq!(sg.hectares, 21.1);
        assert_eq!(name_at(crate::city::miller_lat_lon(W, at(11.02975, 43.4738)), false), Some("San Gimignano"));
    }

    #[test]
    fn every_small_town_of_places_bin_finds_its_size() {
        use std::io::Read;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/data/map/places.bin.zst");
        let mut raw = Vec::new();
        ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(path).unwrap())
            .unwrap()
            .read_to_end(&mut raw)
            .unwrap();
        let places = crate::parse_places(&raw).unwrap();
        let lost: Vec<&str> = places
            .places
            .iter()
            .filter(|p| p.kind == crate::PLACE_TOWN)
            .filter(|p| entry(crate::city::miller_lat_lon(W, [p.x, p.y]), false).is_none())
            .map(|p| p.name.as_str())
            .collect();
        assert!(lost.is_empty(), "small towns the sizes file does not find: {lost:?}");
    }
}
