//! What stood in 1490, town by town, as the evidence keeps it (P-62; the user, 3 December: "There is no game rule for
//! now, anything related to the game from before is overruled and invalid now. We are only trying to build that
//! time's world for now", and "Let every city/town has their own historical shape"): each county seat's great
//! buildings and waterworks, each small town's castle, cathedral and noble towers (`data/map/landmarks-1490.json`),
//! and each port's harbour as it was built (`data/map/harbours-1490.json`), each with its sources. A town the files
//! do not list, or list as "none found yet", has none of them drawn.

use super::named::Building;
use super::{LOMBARD, VENETIAN};

/// A great building of a seat: what it was, where it stood (lon, lat), its footprint in metres where known (along
/// its axis, then across), and whether it was still building in 1490 (and a crane stood on it); what its sources say
/// of it (`name`, `note`), read for what it was built of and whether it had its bell tower; and what a hand added
/// from its sources: its front's facing (`face`: `white` marble, `striped` marble, `brick`, `tuff`, `travertine`,
/// `sandstone`), its campanile's height (0 where it had one of unknown height), its walls' height, the piazza or
/// sagrato before it (deep and wide, metres; a `shell` as Siena's Campo), and whether in 1490 it was only a building
/// site (`site`: Pavia's new Duomo, begun 1488).
#[derive(serde::Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct Mark {
    pub kind: String,
    pub at: [f32; 2],
    pub footprint: Option<[f32; 2]>,
    #[serde(default)]
    pub unfinished: bool,
    #[serde(default)]
    pub crane: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: Option<String>,
    pub face: Option<String>,
    pub campanile: Option<f32>,
    pub high: Option<f32>,
    pub piazza: Option<[f32; 2]>,
    #[serde(default)]
    pub shell: bool,
    #[serde(default)]
    pub site: bool,
}

/// The first height in metres the text gives (`88 m`, `73 m campanile`), if any.
fn metres_in(text: &str) -> Option<f32> {
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ',').collect();
    words.windows(2).find_map(|w| {
        let n: f32 = w[0].trim_end_matches('m').parse().ok()?;
        (w[0].ends_with('m') || w[1] == "m" || w[1].starts_with("m ") || w[1] == "metres")
            .then_some(n)
            .filter(|n| (8.0..=120.0).contains(n))
    })
}

impl Mark {
    /// What its sources say of it, in lower case.
    fn told(&self) -> String {
        format!("{} {}", self.name, self.note.as_deref().unwrap_or("")).to_lowercase()
    }

    /// What its front was faced with: as a hand gives it, else as its sources say (striped marble, a marble front,
    /// brick, tuff, travertine, sandstone), else its town's stuff (the Po plain's and Venice's brick, elsewhere stone).
    fn front(&self, style: u8) -> String {
        if let Some(f) = &self.face {
            return f.clone();
        }
        let t = self.told();
        let has = |w: &[&str]| w.iter().any(|w| t.contains(w));
        if has(&["striped", "stripes", "bichrom", "banded", "black-and-white", "black and white", "polychrome"]) {
            "striped"
        } else if has(&["marble facade", "marble façade", "marble loggia", "marble front", "marble jewel"]) {
            "white"
        } else if has(&["brick", "terracotta", "mattoni", "cotto"]) {
            "brick"
        } else if has(&["marble"]) {
            "white"
        } else if has(&["tuff", "tufa", "tufo"]) {
            "tuff"
        } else if has(&["travertin"]) {
            "travertine"
        } else if has(&["sandstone", "arenaria"]) {
            "sandstone"
        } else if matches!(style, LOMBARD | VENETIAN) {
            "brick"
        } else {
            ""
        }
        .to_string()
    }

    /// Its campanile's height, where it had one: as a hand gives it, else where its sources name one (its height if
    /// they give it).
    fn bell_tower(&self, default: f32) -> Option<f32> {
        let t = self.told();
        let named = ["campanile", "campanili", "bell tower", "bell-tower", "belfry", "torre campanaria"]
            .iter()
            .find_map(|w| t.find(w).map(|at| (at, *w)));
        let given = self.campanile.or(named.map(|(at, _)| {
            // (A height told just before it: "73 m campanile".)
            metres_in(&t[at.saturating_sub(10)..(at + 12).min(t.len())]).unwrap_or(0.0)
        }))?;
        Some(if given > 0.0 { given } else { default })
    }

    /// The building as it is drawn (`named`), in metres, as Florence's surveyed great buildings are drawn
    /// (`towns-1490.json`'s `laid`): its footprint where the evidence gives it, else as its kind was built by the
    /// measure of Florence's own (a cathedral some 85 metres by 30 with its aisles and transept, a friary's church 75
    /// by 24 with its transept, its cloister beside it and its orto behind, a parish church 45 by 18, a communal
    /// palace 45 across its front and 35 deep, battlemented, a tower 8 square); a small town's cathedral 50 by 20
    /// (`small`). Its front of what it was faced with; its campanile where it had one; its piazza or sagrato before
    /// it (a cathedral's and a communal palace's some 30 metres deep, a church's 14). Its cloister on the hand
    /// `right` says, its bell tower on the other. None for a kind it does not know.
    pub fn building(&self, style: u8, right: bool, small: bool) -> Option<Building> {
        let brick = matches!(style, LOMBARD | VENETIAN);
        let face = self.front(style);
        let stuff = if face == "brick" || (face.is_empty() && brick) { "" } else { "stone" }.to_string();
        let hand = if right { 1.0 } else { -1.0 };
        let cloister = |x0: f32, x1: f32, y0: f32, y1: f32| {
            let (a, b) = (hand * y0, hand * y1);
            [x0, x1, a.min(b), a.max(b)]
        };
        let sized = |long: f32, wide: f32| self.footprint.unwrap_or([long, wide]);
        let piazza = |deep: f32, wide: f32| Some(self.piazza.unwrap_or([deep, wide]));
        // Its bell tower beside it, on the hand away from its cloister: `at` metres back from its front.
        let tower = |at: f32, wide: f32, default: f32| {
            self.bell_tower(default).map(|high| {
                let side = (high / 9.0).clamp(5.0, 10.0);
                [at, -hand * (0.5 * wide + 0.5 * side + 1.0), side, high]
            })
        };
        let high = |h: f32| self.high.unwrap_or(h);
        let b = match self.kind.as_str() {
            "cathedral" if small => {
                let [long, wide] = sized(50.0, 20.0);
                Building {
                    form: "church".into(),
                    long,
                    wide,
                    high: high(18.0),
                    aisles: true,
                    tower: tower(0.15 * long, wide, 40.0),
                    face,
                    piazza: piazza(14.0, wide + 8.0),
                    ..Default::default()
                }
            }
            "cathedral" => {
                let [long, wide] = sized(85.0, 30.0);
                Building {
                    form: "church".into(),
                    long,
                    wide,
                    high: high(26.0),
                    aisles: true,
                    transept: (!self.site).then_some([0.22 * long, 1.8 * wide]),
                    tower: tower(0.15 * long, wide, 60.0),
                    face,
                    piazza: piazza(30.0, wide + 24.0),
                    ..Default::default()
                }
            }
            "church" => {
                let [long, wide] = sized(45.0, 18.0);
                Building {
                    form: "church".into(),
                    long,
                    wide,
                    high: high(18.0),
                    tower: tower(0.8 * long, wide, 40.0),
                    spire: true,
                    face,
                    piazza: piazza(14.0, wide + 6.0),
                    ..Default::default()
                }
            }
            "friary" => {
                let [long, wide] = sized(75.0, 24.0);
                Building {
                    form: "church".into(),
                    long,
                    wide,
                    high: high(24.0),
                    transept: Some([16.0, 2.0 * wide]),
                    tower: tower(0.8 * long, 2.0 * wide, 42.0),
                    spire: true,
                    face,
                    cloisters: vec![cloister(14.0, 54.0, wide, wide + 40.0)],
                    orto: Some(cloister(54.0, 92.0, wide, wide + 46.0)),
                    piazza: piazza(18.0, wide + 10.0),
                    ..Default::default()
                }
            }
            "monastery" => {
                let [long, wide] = sized(55.0, 22.0);
                Building {
                    form: "church".into(),
                    long,
                    wide,
                    high: high(20.0),
                    aisles: true,
                    tower: tower(0.8 * long, wide, 40.0),
                    face,
                    cloisters: vec![cloister(8.0, 48.0, 0.5 * wide, 0.5 * wide + 40.0)],
                    piazza: piazza(14.0, wide + 6.0),
                    ..Default::default()
                }
            }
            // (Battlemented, as the communes' palaces were: the Bargello's form; its tower where its sources name
            // one.)
            "palazzo-comunale" => {
                let [wide, long] = sized(45.0, 35.0);
                let t = self.told();
                let tall = ["tower", "torre"].iter().any(|w| t.contains(w));
                Building {
                    form: "bargello".into(),
                    long,
                    wide,
                    high: high(24.0),
                    tower: tall.then_some([4.0, 0.25 * wide, 8.0, metres_in(&t).unwrap_or(48.0)]),
                    piazza: piazza(30.0, wide + 20.0),
                    ..Default::default()
                }
            }
            "signorial-palace" => {
                let [wide, long] = sized(48.0, 40.0);
                Building {
                    form: "palazzo".into(),
                    long,
                    wide,
                    high: high(24.0),
                    storeys: 3.0,
                    piazza: piazza(8.0, wide),
                    ..Default::default()
                }
            }
            "loggia" => {
                let [wide, long] = sized(30.0, 14.0);
                Building { form: "loggia".into(), long, wide, high: high(18.0), ..Default::default() }
            }
            "hospital" => {
                let [wide, long] = sized(66.0, 60.0);
                Building { form: "innocenti".into(), long, wide, piazza: piazza(14.0, wide), ..Default::default() }
            }
            "baptistery" => {
                let [long, wide] = sized(28.0, 28.0);
                Building { form: "baptistery".into(), long, wide, high: high(24.0), ..Default::default() }
            }
            "bell-tower" => Building {
                form: "campanile".into(),
                long: 11.0,
                wide: 11.0,
                high: self.high.or_else(|| metres_in(&self.told())).unwrap_or(70.0),
                face,
                ..Default::default()
            },
            "tower" => Building {
                form: "tower".into(),
                long: 8.0,
                wide: 8.0,
                high: self.high.or_else(|| metres_in(&self.told())).unwrap_or(45.0),
                stuff,
                ..Default::default()
            },
            "castle" => {
                let [long, wide] = sized(70.0, 60.0);
                Building { form: "castle".into(), long, wide, high: high(16.0), stuff, ..Default::default() }
            }
            _ => return None,
        };
        let piazza = b.piazza.map(|p| if self.shell { p } else { [p[0], p[1].max(b.wide)] });
        Some(Building {
            unfinished: self.unfinished,
            site: self.site,
            crane: self.crane,
            shell: self.shell,
            piazza,
            ..b
        })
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
    #[serde(default)]
    pub noble_towers: Option<Towers>,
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
    /// How many stood in 1490, where the sources tell it apart from the medieval peak (`count`).
    pub count1490: Option<usize>,
}

impl Towers {
    /// How many to draw: those of 1490 where known, else the count the evidence gives.
    pub fn standing(&self) -> Option<usize> {
        self.count1490.or(self.count)
    }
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
            .map(|(kind, lon, lat)| Mark { kind: (*kind).to_string(), at: [*lon, *lat], ..Default::default() })
            .collect(),
        waterworks: None,
        noble_towers: None,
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
