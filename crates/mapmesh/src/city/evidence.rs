//! What stood in 1490, town by town, as the evidence keeps it (P-62; the user, 3 December: "There is no game rule for
//! now, anything related to the game from before is overruled and invalid now. We are only trying to build that
//! time's world for now", and "Let every city/town has their own historical shape"): each county seat's great
//! buildings and waterworks, each small town's castle, cathedral and noble towers (`data/map/landmarks-1490.json`),
//! and each port's harbour as it was built (`data/map/harbours-1490.json`), each with its sources. A town the files
//! do not list, or list as "none found yet", has none of them drawn.

/// A great building of a seat: what it was, where it stood (lon, lat), its footprint in metres where known (along
/// its axis, then across), and whether it was still building in 1490 (and a crane stood on it).
use super::named::Building;
use super::{LOMBARD, VENETIAN};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Mark {
    pub kind: String,
    pub at: [f32; 2],
    pub footprint: Option<[f32; 2]>,
    #[serde(default)]
    pub unfinished: bool,
    #[serde(default)]
    pub crane: bool,
}

impl Mark {
    /// The building as it is drawn (`named`), in metres: its footprint where the evidence gives it, else as its kind
    /// was built (a friary's church some 70 metres by 25 with its cloister beside it, a parish church 35 by 15, a
    /// communal palace 40 across its front and 25 deep, a tower 8 square), of the stuff of its town (`style`: the Po
    /// plain's brick, elsewhere stone). Its cloister on the hand `right` says. None for a kind it does not know.
    pub fn building(&self, style: u8, right: bool) -> Option<Building> {
        let brick = matches!(style, LOMBARD | VENETIAN);
        let face = if brick { "brick" } else { "" }.to_string();
        let stuff = if brick { "" } else { "stone" }.to_string();
        let hand = if right { 1.0 } else { -1.0 };
        let cloister = |x0: f32, x1: f32, y0: f32, y1: f32| {
            let (a, b) = (hand * y0, hand * y1);
            [x0, x1, a.min(b), a.max(b)]
        };
        let sized = |long: f32, wide: f32| self.footprint.unwrap_or([long, wide]);
        let b = match self.kind.as_str() {
            "cathedral" => {
                let [long, wide] = sized(80.0, 30.0);
                Building { form: "church".into(), long, wide, aisles: true, face, ..Default::default() }
            }
            "church" => {
                let [long, wide] = sized(35.0, 15.0);
                Building { form: "church".into(), long, wide, face, ..Default::default() }
            }
            "friary" => {
                let [long, wide] = sized(70.0, 25.0);
                let cloisters = vec![cloister(15.0, 50.0, 0.5 * wide, 0.5 * wide + 35.0)];
                Building { form: "church".into(), long, wide, face, cloisters, ..Default::default() }
            }
            "monastery" => {
                let [long, wide] = sized(50.0, 20.0);
                let cloisters = vec![cloister(10.0, 42.0, 0.5 * wide, 0.5 * wide + 32.0)];
                Building { form: "church".into(), long, wide, face, cloisters, ..Default::default() }
            }
            // (Battlemented, as the communes' palaces were: the Bargello's form without its tower.)
            "palazzo-comunale" => {
                let [wide, long] = sized(40.0, 25.0);
                Building { form: "bargello".into(), long, wide, high: 20.0, ..Default::default() }
            }
            "signorial-palace" => {
                let [wide, long] = sized(40.0, 30.0);
                Building { form: "palazzo".into(), long, wide, high: 20.0, storeys: 3.0, ..Default::default() }
            }
            "loggia" => {
                let [wide, long] = sized(20.0, 10.0);
                Building { form: "loggia".into(), long, wide, high: 12.0, ..Default::default() }
            }
            "hospital" => {
                let [wide, long] = sized(50.0, 45.0);
                Building { form: "innocenti".into(), long, wide, ..Default::default() }
            }
            "baptistery" => {
                let [long, wide] = sized(20.0, 20.0);
                Building { form: "baptistery".into(), long, wide, high: 16.0, ..Default::default() }
            }
            "bell-tower" => {
                Building { form: "campanile".into(), long: 9.0, wide: 9.0, high: 50.0, ..Default::default() }
            }
            "tower" => Building { form: "tower".into(), long: 8.0, wide: 8.0, high: 40.0, stuff, ..Default::default() },
            "castle" => {
                let [long, wide] = sized(60.0, 50.0);
                Building { form: "castle".into(), long, wide, high: 14.0, stuff, ..Default::default() }
            }
            _ => return None,
        };
        Some(Building { unfinished: self.unfinished, ..b })
    }
}

/// A seat's waterworks: `moat-canal` (Milan's Fossa Interna round its walls), `canal` (the Navigli), `moat`,
/// `aqueduct`.
#[derive(serde::Deserialize)]
pub(super) struct Water {
    pub kind: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Seat {
    at: [f32; 2],
    #[serde(default)]
    pub buildings: Vec<Mark>,
    #[serde(default)]
    waterworks: Option<Vec<Water>>,
}

impl Seat {
    pub fn waterworks(&self) -> &[Water] {
        self.waterworks.as_deref().unwrap_or(&[])
    }
}

/// Where something of a small town stood (lon, lat).
#[derive(serde::Deserialize)]
pub(super) struct Placed {
    pub at: [f32; 2],
}

/// A small town's noble towers: how many stood, where the evidence counts them.
#[derive(serde::Deserialize)]
pub(super) struct Towers {
    pub count: Option<usize>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Small {
    at: [f32; 2],
    #[serde(default)]
    pub castle: Option<Placed>,
    #[serde(default)]
    pub cathedral: Option<Placed>,
    #[serde(default)]
    pub noble_towers: Option<Towers>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Landmarks {
    seats: Vec<Seat>,
    small_towns: Vec<Small>,
}

/// A port as it was built in 1490: `seat` or `smallTown`; its form (`mole`, `natural-inlet`, `river-mouth`,
/// `open-beach`, `none`) and its works (`moles`, `quays`, `piers`, `lighthouse`, `chain`, `canal`, `sea-fort`, ...).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Port {
    at: [f32; 2],
    kind: String,
    pub form: String,
    #[serde(default)]
    pub works: Vec<String>,
}

impl Port {
    pub fn has(&self, work: &str) -> bool {
        self.works.iter().any(|w| w == work)
    }
}

#[derive(serde::Deserialize)]
struct Harbours {
    ports: Vec<Port>,
}

fn landmarks() -> &'static Landmarks {
    static FILE: std::sync::OnceLock<Landmarks> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../data/map/landmarks-1490.json"))
            .unwrap_or(Landmarks { seats: Vec::new(), small_towns: Vec::new() })
    })
}

fn harbours() -> &'static Harbours {
    static FILE: std::sync::OnceLock<Harbours> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../data/map/harbours-1490.json"))
            .unwrap_or(Harbours { ports: Vec::new() })
    })
}

/// How near (degrees) a listed place must be to the seat or the small town drawn: the seats lie at least 0.1 apart,
/// the small towns 0.04.
const SEAT_NEAR: f32 = 0.05;
const SMALL_NEAR: f32 = 0.02;

fn nearest<T>(list: &[T], at: impl Fn(&T) -> [f32; 2], (lat, lon): (f32, f32), near: f32) -> Option<&T> {
    list.iter()
        .map(|t| (t, (at(t)[0] - lon).hypot(at(t)[1] - lat)))
        .filter(|(_, d)| *d < near)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(t, _)| t)
}

/// The seat at (`lat`, `lon`), if the evidence lists it.
pub(super) fn seat(at: (f32, f32)) -> Option<&'static Seat> {
    #[cfg(test)]
    if let Some(s) = TEST_SEAT.with(|t| t.get()) {
        return Some(s);
    }
    nearest(&landmarks().seats, |s| s.at, at, SEAT_NEAR)
}

/// The small town at (`lat`, `lon`), if the evidence lists it.
pub(super) fn small(at: (f32, f32)) -> Option<&'static Small> {
    nearest(&landmarks().small_towns, |s| s.at, at, SMALL_NEAR)
}

/// The port of the seat (or, `small`, the small town) at (`lat`, `lon`), if the evidence lists it.
pub(super) fn port(at: (f32, f32), small: bool) -> Option<&'static Port> {
    #[cfg(test)]
    if let Some(p) = TEST_PORT.with(|t| t.get()) {
        return Some(p);
    }
    let kind = if small { "smallTown" } else { "seat" };
    let ports: Vec<&Port> = harbours().ports.iter().filter(|p| p.kind == kind).collect();
    nearest(&ports, |p| p.at, at, if small { SMALL_NEAR } else { SEAT_NEAR }).copied()
}

#[cfg(test)]
thread_local! {
    /// A seat's evidence for the tests' made-up ground, which lies at no real place.
    pub(super) static TEST_SEAT: std::cell::Cell<Option<&'static Seat>> = const { std::cell::Cell::new(None) };
    /// A port's evidence for the tests' made-up coast.
    pub(super) static TEST_PORT: std::cell::Cell<Option<&'static Port>> = const { std::cell::Cell::new(None) };
}

/// A seat's evidence for the tests: these great buildings about `(lat, lon)`, `(kind, lon, lat)`.
#[cfg(test)]
pub(super) fn test_seat(at: [f32; 2], buildings: &[(&str, f32, f32)]) -> &'static Seat {
    Box::leak(Box::new(Seat {
        at,
        buildings: buildings
            .iter()
            .map(|(kind, lon, lat)| Mark {
                kind: (*kind).to_string(),
                at: [*lon, *lat],
                footprint: None,
                unfinished: false,
                crane: false,
            })
            .collect(),
        waterworks: None,
    }))
}

/// A port's evidence for the tests: its form and works.
#[cfg(test)]
pub(super) fn test_port(form: &str, works: &[&str]) -> &'static Port {
    Box::leak(Box::new(Port {
        at: [0.0, 0.0],
        kind: "seat".to_string(),
        form: form.to_string(),
        works: works.iter().map(|w| (*w).to_string()).collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_evidence_reads_and_every_place_is_its_own() {
        let l = landmarks();
        assert!(l.seats.len() > 150 && l.small_towns.len() > 400, "landmarks-1490.json didn't read");
        assert!(harbours().ports.len() > 100, "harbours-1490.json didn't read");
        let milan = seat((45.46, 9.19)).expect("Milan");
        assert!(milan.waterworks().iter().any(|w| w.kind == "moat-canal"));
        assert!(milan.buildings.iter().any(|b| b.kind == "cathedral" && b.crane));
        // No two listed places so near that one could be taken for the other.
        for (k, a) in l.seats.iter().enumerate() {
            for b in &l.seats[k + 1..] {
                assert!((a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]) >= 2.0 * SEAT_NEAR, "{:?} {:?}", a.at, b.at);
            }
        }
        for (k, a) in l.small_towns.iter().enumerate() {
            for b in &l.small_towns[k + 1..] {
                assert!((a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]) >= 2.0 * SMALL_NEAR, "{:?} {:?}", a.at, b.at);
            }
        }
        assert_eq!(port((41.12, 16.87), false).map(|p| p.form.as_str()), Some("mole"));
    }
}
