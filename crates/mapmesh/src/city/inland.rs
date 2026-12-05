//! A town inland, grown as the towns of Italy grew: from its heart outward.
//!
//! The user, 20 November: "Cities build around the center and grow toward the outside in time ... the settlement
//! should be concentrated toward the center and become less dense moving away from the center", big cities spanning
//! a large area and small towns centred on their square or their river, the suburbs right against the walls, the
//! outlines irregular, and walls that take the river in ("most of the cities are actually build around the rivers").
//!
//! So a town is laid out as the cost of growing over its land from its heart: dearer up a slope, over its
//! neighbour's land and on rough ground, cheaper along its roads, across a river only on a road's bridge. What
//! growing reaches first is its old town, as much of it as its people fill; its walls go round that, wherever it
//! ran (across its river at the bridgehead, as Florence's took in the Oltrarno, Pisa's Kinzica and Verona's both
//! banks of the Adige; along a ridge, round a hill). Inside, it is laid out in order (the user, 20 November: "there
//! should be rows, blocks"), but not on one rigid grid (P-24: "rows of blocks" means ordered streets, not a grid):
//! its Roman core on its grid about its heart, as the Roman grids still order Turin, Pavia, Piacenza, Verona and
//! Florence's heart; beyond it, as Milan's and Bologna's were, its streets out to the gates, ring streets on the
//! lines of the walls it outgrew and blocks long toward the middle between them; across its river a quarter square
//! to it; everything bending a little. Its square at the heart, its palace and cathedral on it, friaries toward the
//! walls; the castle on the walls' highest ground. Beyond the gates the borghi run out along the roads, thick at the gate and thinning (as Bologna's grew,
//! Assisi's and Montefalco's before their new walls took them in), kitchen gardens and grass commons between them up to
//! the walls; then the fields, the villages on the roads, the villas.

use super::*;

/// What a cell of the land about a town is.
const LAND: u8 = 0;
const RIVER: u8 = 1;
const WATER: u8 = 2;

/// Half the width of a lane between blocks, and of a main street (at the town's own measure drawn FINE: some 5 and 7
/// metres across in life).
const LANE: f32 = 0.032 * FINE;
const MAIN: f32 = 0.046 * FINE;
/// How much smaller than the town's own measure its blocks between the lanes are: a little larger than its houses
/// (FINE), so a block holds a yard or a garden behind its houses (as Florence's, some 60 to 100 metres across).
const BLOCKS: f32 = 1.3 * FINE;
/// The same for a parish church on its block (some 27 metres by 12 in life), at the one scale (P-62's trial: it was
/// drawn a quarter larger than the houses).
const CHURCH: f32 = FINE;
/// How deep the gardens behind the borghi's houses run, as a share of the town's own measure: less fine than the
/// houses, so the borghi keep their strips of garden.
const BORGO: f32 = 0.5;
/// The step of the grid of what is taken outside the walls (`Taken`), fine enough for the finer houses.
const TAKEN: f32 = 0.008;
/// The same for the town's squares: their builder's numbers were written at some 160 metres a unit (a seat's square
/// at its heart some 50 to 80 metres long in life, as Lucca's San Michele and Pisa's Piazza dei Cavalieri), drawn at
/// the one scale.
const SQUARE: f32 = 160.0 * K / UNIT_METRES;
/// The same for a small town's piazza, its main street widening (some 40 to 60 metres long and 20 to 25 wide in life,
/// as Certaldo's and San Gimignano's): written at some 240 metres a unit.
const SMALL_PIAZZA: f32 = 240.0 * K / UNIT_METRES;

/// How high its towers and gates are drawn: at the one scale, as the curtain (P-62's trial: they were drawn a fifth
/// higher than it); their height in life is their own.
const TOWERS_HIGH: f32 = WALLED_HIGH;
/// How much narrower and lower than the town's own measure its bridges are drawn, across and up: as the walls
/// (WALLED), their decks a little higher (Florence's bridges some 10 to 30 metres wide with the Ponte Vecchio's shops,
/// drawn some 40).
pub(super) const BRIDGES: (f32, f32) = (WALLED, WALLED_HIGH);
/// How far out from the walls a great town's moat runs, from and to (Milan's Naviglio at the foot of its walls,
/// some 20 metres wide, a few metres out), and where its canals and mills meet it: in life drawn FINE.
const MOAT: (f32, f32) = (life(8.0) * FINE, life(30.0) * FINE);
const MOAT_MIDDLE: f32 = 0.5 * (MOAT.0 + MOAT.1);

/// A convent's ground as drawn, across its front and deep: its church, its cloisters and ranges and its walled orto
/// (some 120 by 130 metres in life, Santa Maria Novella's more with its gardens).
const CONVENT: (f32, f32) = (0.62 * CONVENT_ACROSS, 0.66 * CONVENT_ACROSS);
/// How the convent's builder (`Town::convent`) is drawn, across and up: its plan was written at some 190 metres a
/// unit (its church 0.38 long, some 72 metres in life; its cloisters some 40 across), its heights at the town's own
/// measure (its nave 0.2 high, 16 metres; its bell tower 0.36, 29), so it is drawn at the one scale both ways.
const CONVENT_ACROSS: f32 = 190.0 * K / UNIT_METRES;

/// Where a town's river embankments stand, as a share of its water's half width from its course: at the open
/// water's edge as drawn, so that no dark bank shows between the water and the houses behind them.
pub(super) const EMBANKED: f32 = 0.98;

/// How far behind (in the cost of growing, in walled radii) the quarter across a town's river starts.
const FAR_BANK: f32 = 0.8;

/// A town's own plan and its bridges in 1490, as `data/map/towns-1490.json` keeps them with their sources (the user, 2
/// December, of Florence laid out as Milan: "It didn't feel natural ... I don't know the city layouts of that time.
/// Confirm first, work on it after. Also, I feel like we should add more bridges to the river cities").
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    at: [f32; 2],
    #[serde(default)]
    plan: String,
    /// The Roman walls' length and width in metres, where the core is drawn at its own size.
    castrum: Option<[f32; 2]>,
    /// The share of the last walls' radius at which the circuit the town outgrew ran.
    old_walls: Option<f32>,
    /// How far behind (in the cost of growing, in walled radii) its quarter across the river starts (`FAR_BANK`).
    far_bank: Option<f32>,
    #[serde(default)]
    amphitheatre: bool,
    /// How much of the ground toward the last walls was still gardens and convents' land.
    open: Option<f32>,
    /// The share of the walled town the quarter across the river holds (Florence's Oltrarno some quarter).
    far_share: Option<f32>,
    /// The walls' true extent in metres: the river's length within them, and how far they stood from it on the
    /// seat's bank and across it.
    extent: Option<[f32; 3]>,
    bridges: Option<Bridges>,
    /// Its great convents where they stood.
    #[serde(default)]
    convents: Vec<Placed>,
    /// The town laid out as it stood, from its surveyed lines (`Laid`).
    laid: Option<Laid>,
    /// Its castle or citadel as it stood in 1490, if it had one (a town not listed has none).
    citadel: Option<serde_json::Value>,
    /// Its great buildings where they stood (Pisa's on the Piazza dei Miracoli, Verona's Arena, Bologna's San
    /// Petronio and the Two Towers, Milan's Castello): placed about the town's heart as the real ones lie about
    /// `heartAt`, `K` times as far (each moved the least it must to stand clear inside its walls; the file's own
    /// `placeScale` is set aside for the one scale, P-62's trial).
    #[serde(default)]
    buildings: Vec<super::named::Building>,
    heart_at: Option<[f32; 2]>,
    /// The great buildings of the rule these stand in for (`cathedral`, `palace`, `citadel`).
    #[serde(default)]
    replaces: Vec<String>,
    /// Its cathedral in a form of its own (Milan's Duomo as it stood half built in 1490: `named::milan`), its front
    /// the way `facing` says.
    cathedral: Option<super::named::Building>,
    /// Whether its cathedral had a dome in 1490 (Siena's); Florence's and Pisa's are their own (`Site::special`).
    #[serde(default)]
    dome: bool,
    /// A small town of `places.bin` (else a seat): matched only to a small town, and only close by.
    #[serde(default)]
    small: bool,
    /// A small town's walls as they stand (lon, lat, OpenStreetMap's `barrier=city_wall`, in any order: the circuit
    /// is read out round its heart), drawn at the town's own size.
    #[serde(default)]
    walls: Vec<[f32; 2]>,
    /// Its main street from gate to gate (lon, lat), along which it is laid.
    #[serde(default)]
    spine: Vec<[f32; 2]>,
    /// How many of its noble towers still stood in 1490 (San Gimignano's), along its main street.
    towers: Option<usize>,
    /// Where a great port's harbour lay in 1490 (lon, lat), where its coast puts it in the lee of a headland the rule
    /// would round (Ancona's, west of the Monte Guasco), and where its great mole left the shore (Trajan's); placed
    /// about the town's heart as its great buildings are.
    haven_at: Option<[f32; 2]>,
    mole_from: Option<[f32; 2]>,
}

/// A town laid out as it stood in 1490 from its surveyed lines (Florence: P-58, pass 4; the user, 2 December, of the
/// Pianta della Catena: "Follow the walls on both sides of Arno ... Put the great buildings first, then fill the
/// others"): everything at one scale about one centre, with no stretch (`Survey`): its walls, its gates and the
/// streets from its heart out to them, its river, its other streets, its squares and its great buildings; the
/// houses fill the rest.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Laid {
    /// (Its survey's `scale` and its great buildings' `grand` are set aside: it is laid at the one scale, `K`, its
    /// great buildings too, P-62's trial.)
    centre: [f32; 2],
    walls: Vec<[f32; 2]>,
    gates: Vec<Gate>,
    near_heart: [f32; 2],
    far_heart: [f32; 2],
    /// The castrum's middle and the way its cardo runs (degrees from north).
    castrum_at: [f32; 2],
    grid: f32,
    #[serde(default)]
    streets: Vec<Way>,
    #[serde(default)]
    squares: Vec<Piazza>,
    #[serde(default)]
    buildings: Vec<super::named::Building>,
    /// The Roman amphitheatre's middle, its long axis (degrees from north) and its half axes in metres.
    amphitheatre: Option<[f32; 5]>,
    /// A port's shore as it ran in 1490 (lon, lat, along it), which the town is laid along: the map's coast is
    /// coarser than a harbour and is not drawn at the town's scale, so what the survey gives is laid as far along the
    /// coast as drawn and as far from it as it stood along and from its true shore, at the town's scale (`Survey`).
    #[serde(default)]
    shore: Vec<[f32; 2]>,
    /// Its harbour works as they stood in 1490 (`super::harbour`).
    pub(super) harbour: Option<super::harbour::Works>,
    /// A port's coast of 1490 (lon, lat, along it), which the town draws its own as within `coastReach` metres of its
    /// centre (as the survey measures them, before its scale) where the map's coast is too coarse to hold its harbour
    /// (Genoa's round bay: `super::Coast`). The town is then laid at its one scale with no shore to follow.
    #[serde(default)]
    coast: Vec<[f32; 2]>,
    coast_reach: Option<f32>,
    /// Built up its hills as the land lies, not levelled (Genoa: `City::terraced`).
    #[serde(default)]
    terraced: bool,
    /// Whether it grew out of a Roman (or Greek) grid, which orders its core and what its streets leave (Florence's,
    /// Naples' decumani); a town that never had one (Genoa, about its castle hill) is filled from its streets alone.
    #[serde(default = "grown_from_grid")]
    roman: bool,
}

fn grown_from_grid() -> bool {
    true
}

#[derive(serde::Deserialize)]
struct Gate {
    at: [f32; 2],
    /// Where the great road out of it led (lon, lat of the town it went to), so the network's road to there leaves
    /// by it.
    toward: Option<[f32; 2]>,
    /// A walled forecourt outside it (Porta Romana's antiporto).
    #[serde(default)]
    antiporto: bool,
    /// The street in from it: from the town's heart out to the gate.
    street: Vec<[f32; 2]>,
}

#[derive(serde::Deserialize)]
struct Way {
    #[serde(default)]
    main: bool,
    line: Vec<[f32; 2]>,
}

#[derive(serde::Deserialize)]
struct Piazza {
    #[serde(default)]
    market: bool,
    outline: Vec<[f32; 2]>,
}

/// Where what a town's survey gives (lon, lat) is drawn: `scale` times as far from its centre as on the ground, the
/// same each way (the map's own measure east to west at the centre: the drawn town keeps its true shape). A port's
/// (`Laid::shore`) along the coast as drawn: as far along it and off it as along and off its true shore, at the same
/// scale, so that its waterfront stays on the water and its moles out in it where the coast is drawn smoother than
/// it ran.
pub(super) struct Survey {
    lon: f32,
    lat: f32,
    centre: P2,
    /// Layout units a metre on the ground.
    pub(super) per_m: f32,
    shore: Option<Shore>,
}

/// A port's true shore (metres about the survey's centre, east and south as the layout runs), smoothed and walked at
/// even steps, each step with where it is laid on the coast as drawn and how it is turned there: a point of the
/// survey is laid as the steps near it lay their own ground (each its piece of the shore turned onto the drawn coast
/// at the town's scale, blended by how near they are), so that what stood by the water stays by it and what stood
/// out in the harbour stays out in it, however the bay ran.
struct Shore {
    steps: Vec<Step>,
}

struct Step {
    /// Where it is on the true shore (metres).
    at: P2,
    /// Where it is laid, and the true shore's way there turned onto the drawn coast's (cosine, sine).
    laid: P2,
    turn: P2,
}

impl Shore {
    const STEP: f32 = 20.0;
    /// How far (metres) a step's ground reaches in the blend.
    const REACH: f32 = 220.0;

    fn place(&self, m: P2, per_m: f32) -> P2 {
        let nearest = self.steps.iter().map(|s| dot(sub(m, s.at), sub(m, s.at))).fold(f32::MAX, f32::min);
        let (mut sum, mut weights) = ([0.0, 0.0], 0.0);
        for s in &self.steps {
            let d = sub(m, s.at);
            let w = (-(dot(d, d) - nearest) / (Self::REACH * Self::REACH)).exp();
            if w < 1e-4 {
                continue;
            }
            let [c, n] = s.turn;
            let turned = [c * d[0] - n * d[1], n * d[0] + c * d[1]];
            sum = add(sum, mul(add(s.laid, mul(turned, per_m)), w));
            weights += w;
        }
        mul(sum, 1.0 / weights.max(1e-6))
    }
}

impl Survey {
    fn new(ground: &Ground, laid: &Laid) -> Self {
        let [lon, lat] = laid.centre;
        let centre = ground.at_lon_lat(lon, lat);
        // (At the one scale, K: every laid town's survey gives 2.5.)
        let per_m = K / ground.metres_a_unit(centre);
        let mut survey = Self { lon, lat, centre, per_m, shore: None };
        if laid.shore.len() >= 2 {
            survey.shore = survey.shore_of(ground, &laid.shore, laid.near_heart);
        }
        survey
    }

    /// The true shore smoothed over some 250 metres and walked every `Shore::STEP` metres, carried straight on 3 km
    /// past each end; each step laid as far along the drawn coast (its frame by the centre) from the centre's as it is
    /// along the true shore, the land on the same hand.
    fn shore_of(&self, ground: &Ground, points: &[[f32; 2]], inland: [f32; 2]) -> Option<Shore> {
        let raw: Vec<P2> = points.iter().map(|p| self.metres(*p)).collect();
        let mut line: Vec<P2> = Vec::new();
        for pair in raw.windows(2) {
            let n = (length(sub(pair[1], pair[0])) / 10.0).ceil().max(1.0) as usize;
            for k in 0..n {
                line.push(lerp(pair[0], pair[1], k as f32 / n as f32));
            }
        }
        line.push(raw[raw.len() - 1]);
        // (Its ways from the line smoothed over some 250 metres; its points as surveyed, so that what stood on the
        // water's edge is laid on the drawn one.)
        let mut smooth = line.clone();
        for _ in 0..3 {
            let before = smooth.clone();
            for i in 0..smooth.len() {
                let (from, to) = (i.saturating_sub(12), (i + 12).min(smooth.len() - 1));
                smooth[i] = middle(&before[from..=to]);
            }
        }
        let (first, last) = (line[0], line[line.len() - 1]);
        let (into, out) = (unit(sub(line[0], line[3])), unit(sub(last, line[line.len() - 4])));
        let mut whole: Vec<P2> = (1..=300).rev().map(|k| add(first, mul(into, k as f32 * 10.0))).collect();
        whole.extend(&line);
        whole.extend((1..=300).map(|k| add(last, mul(out, k as f32 * 10.0))));
        let mut ways: Vec<P2> = vec![unit(mul(into, -1.0)); 300];
        ways.extend(
            (0..smooth.len()).map(|i| unit(sub(smooth[(i + 1).min(smooth.len() - 1)], smooth[i.saturating_sub(1)]))),
        );
        ways.extend(vec![out; 300]);
        // At even steps along it, how far along each is.
        let mut along = vec![0.0f32; whole.len()];
        for i in 1..whole.len() {
            along[i] = along[i - 1] + length(sub(whole[i], whole[i - 1]));
        }
        let at = |a: f32| -> (P2, P2) {
            let i = along.partition_point(|x| *x <= a).clamp(1, whole.len() - 1);
            let f = ((a - along[i - 1]) / (along[i] - along[i - 1]).max(1e-6)).clamp(0.0, 1.0);
            (lerp(whole[i - 1], whole[i], f), unit(lerp(ways[i - 1], ways[i], f)))
        };
        // The centre's place along it (the nearest), and which hand the land is on.
        let nearest = |m: P2| -> (f32, f32) {
            let mut best = (f32::MAX, 0.0, 0.0);
            for i in 1..whole.len() {
                let (a, b) = (whole[i - 1], whole[i]);
                let d = sub(b, a);
                let f = (dot(sub(m, a), d) / dot(d, d).max(1e-6)).clamp(0.0, 1.0);
                let foot = add(a, mul(d, f));
                let gap = length(sub(m, foot));
                if gap < best.0 {
                    best = (gap, along[i - 1] + f * length(d), dot(sub(m, foot), turn(unit(d))));
                }
            }
            (best.1, best.2)
        };
        let (zero, _) = nearest([0.0, 0.0]);
        let land = if nearest(self.metres(inland)).1 >= 0.0 { 1.0 } else { -1.0 };
        let total = along[along.len() - 1];
        let frame = Frame::new(ground, self.centre, (zero.max(total - zero) + 200.0) * self.per_m + 1.0)?;
        // The way along the drawn coast with its land on the same hand as the true shore's.
        let ahead = unit(sub(frame.at(0.05, 0.0), frame.at(-0.05, 0.0)));
        let sign = if dot(turn(ahead), frame.inland(0.0)) * land > 0.0 { 1.0 } else { -1.0 };
        let mut steps = Vec::new();
        let mut a = 0.0;
        while a <= total {
            let (p, way) = at(a);
            let s = sign * (a - zero) * self.per_m;
            let drawn = mul(unit(sub(frame.at(s + 0.02, 0.0), frame.at(s - 0.02, 0.0))), sign);
            // The turn taking `way` onto `drawn`.
            let turn = [dot(way, drawn), way[0] * drawn[1] - way[1] * drawn[0]];
            // (The centre is laid where the drawn coast's frame starts, on the drawn shore.)
            steps.push(Step { at: p, laid: frame.shore(s), turn });
            a += Shore::STEP;
        }
        Some(Shore { steps })
    }

    /// Metres east and south of the centre.
    fn metres(&self, [lon, lat]: [f32; 2]) -> P2 {
        let r = 40_075_000.0 / TAU;
        let east = (lon - self.lon).to_radians() * r * self.lat.to_radians().cos();
        let north = (lat - self.lat).to_radians() * r;
        [east, -north]
    }

    fn laid_at(&self, m: P2) -> P2 {
        match &self.shore {
            Some(s) => s.place(m, self.per_m),
            None => add(self.centre, mul(m, self.per_m)),
        }
    }

    pub(super) fn place(&self, p: [f32; 2]) -> P2 {
        self.laid_at(self.metres(p))
    }

    fn line(&self, points: &[[f32; 2]]) -> Vec<P2> {
        points.iter().map(|p| self.place(*p)).collect()
    }

    /// The way `degrees` from north points, as drawn.
    fn way(degrees: f32) -> P2 {
        let b = degrees.to_radians();
        [b.sin(), -b.cos()]
    }

    /// The same at `at` (lon, lat), as the town is laid there (a port's turns with its coast).
    pub(super) fn way_at(&self, at: [f32; 2], degrees: f32) -> P2 {
        if self.shore.is_none() {
            return Self::way(degrees);
        }
        let m = self.metres(at);
        unit(sub(self.laid_at(add(m, mul(Self::way(degrees), 20.0))), self.laid_at(m)))
    }
}

#[derive(serde::Deserialize)]
struct Bridges {
    drawn: usize,
    #[serde(default)]
    list: Vec<Placed>,
}

/// Where a cathedral of its own form (Milan's) stands in its precinct, and at what measure: its front some way back
/// from the precinct's, its nave running back the way the precinct does.
fn own_cathedral(precinct: &Precinct, h: f32) -> super::named::Mason {
    super::named::Mason {
        origin: add(precinct.at, mul(precinct.frame.inland(0.0), 30.0 * h)),
        inward: precinct.frame.inland(0.0),
        h,
        v: h,
    }
}

/// A bridge or a convent of a town's plan: where it stood (lon, lat) and, for a bridge, what it carried.
#[derive(serde::Deserialize)]
struct Placed {
    at: Option<[f32; 2]>,
    #[serde(default)]
    kind: String,
}

#[derive(serde::Deserialize)]
struct Plans {
    towns: Vec<Plan>,
}

/// The town's plan, if the file lists the seat (or, `small`, the small town) at (`lat`, `lon`).
fn plan_of((lat, lon): (f32, f32), small: bool) -> Option<&'static Plan> {
    static PLANS: std::sync::OnceLock<Vec<Plan>> = std::sync::OnceLock::new();
    let plans = PLANS.get_or_init(|| {
        serde_json::from_str::<Plans>(include_str!("../../../../data/map/towns-1490.json"))
            .map(|p| p.towns)
            .unwrap_or_default()
    });
    // (A small town only by its own entry, close by: a seat's plan, its bridges and buildings, are its own.)
    let near = if small { 0.02 } else { 0.08 };
    plans.iter().find(|p| p.small == small && (p.at[0] - lon).abs() < near && (p.at[1] - lat).abs() < near)
}

/// How much larger than life a town's walls and outline are drawn in its layout, for what is laid at its true measure
/// (a castrum's walls, a thing of its history where it stood): the one scale (P-62's trial; it was 1.4, from P-58,
/// while the walls were drawn 2.5 times their size, so what stood toward the walls was crowded toward the heart).
const ENLARGED: f32 = K;

/// The land about a town on a grid: what each cell is, what growing over it costs, and whether a main road runs
/// through it (a river is crossed only there, on its bridge).
struct Lie {
    low: P2,
    cell: f32,
    n: usize,
    kind: Vec<u8>,
    weight: Vec<f32>,
    road: Vec<bool>,
}

impl Lie {
    #[allow(clippy::too_many_arguments)]
    fn new(
        ground: &Ground,
        land: &Land,
        heart: P2,
        extent: f32,
        seed: u32,
        roads: &[Vec<P2>],
        contour_hill: bool,
        waterfront: f32,
    ) -> Self {
        let cell = (extent / 150.0).max(0.045);
        let n = (2.0 * extent / cell).ceil() as usize + 1;
        let low = sub(heart, [extent, extent]);
        let h_heart = ground.metres(heart);
        let mut kind = vec![LAND; n * n];
        let mut weight = vec![1.0f32; n * n];
        for j in 0..n {
            for i in 0..n {
                let k = j * n + i;
                let p = [low[0] + i as f32 * cell, low[1] + j as f32 * cell];
                if ground.shore(p) < waterfront {
                    kind[k] = WATER;
                } else if ground.river(p) {
                    kind[k] = RIVER;
                } else {
                    let grade = ground.grade(p);
                    let steep = 1.0 + (grade / 650.0).powi(2) + if grade > GRADE_MOST { 4.0 } else { 0.0 };
                    // On a hill, a small town follows its hilltop/ridge contours rather than tumbling down the slope.
                    let contour = if contour_hill {
                        let dh = (ground.metres(p) - h_heart).abs();
                        1.0 + (dh / 45.0).powi(2)
                    } else {
                        1.0
                    };
                    // Rough ground the heights don't show, so that no two towns' outlines are alike.
                    let rough = 0.35
                        + 1.3 * smooth2(p[0] * 0.6, p[1] * 0.6, seed ^ 0x2b).powi(2)
                        + 0.35 * smooth2(p[0] * 1.5, p[1] * 1.5, seed ^ 0x2c);
                    let held = if contour_hill {
                        land.holds(ground.county(p), p)
                    } else {
                        land.holds_among_seats(ground.county(p), p)
                    };
                    let own = if held { 1.0 } else { 6.0 };
                    weight[k] = steep * contour * rough * own;
                }
            }
        }
        let mut road = vec![false; n * n];
        let r = (0.07 / cell).ceil() as i32;
        for line in roads {
            for pair in line.windows(2) {
                let steps = (length(sub(pair[1], pair[0])) / (0.5 * cell)).ceil().max(1.0) as usize;
                for s in 0..=steps {
                    let p = lerp(pair[0], pair[1], s as f32 / steps as f32);
                    let (ci, cj) = (((p[0] - low[0]) / cell).round() as i32, ((p[1] - low[1]) / cell).round() as i32);
                    for dj in -r..=r {
                        for di in -r..=r {
                            let (i, j) = (ci + di, cj + dj);
                            if i >= 0 && j >= 0 && (i as usize) < n && (j as usize) < n {
                                let q = [low[0] + i as f32 * cell, low[1] + j as f32 * cell];
                                if length(sub(q, p)) <= 0.07 + 0.5 * cell {
                                    road[j as usize * n + i as usize] = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        Self { low, cell, n, kind, weight, road }
    }

    fn index(&self, p: P2) -> Option<usize> {
        let (i, j) = (((p[0] - self.low[0]) / self.cell).round(), ((p[1] - self.low[1]) / self.cell).round());
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.n && (j as usize) < self.n)
            .then(|| j as usize * self.n + i as usize)
    }

    fn point(&self, k: usize) -> P2 {
        [self.low[0] + (k % self.n) as f32 * self.cell, self.low[1] + (k / self.n) as f32 * self.cell]
    }

    /// What reaching each cell costs from the cells `from` (each with the cost it starts at: a head start lost, as
    /// the quarter across a river grows less far than the old town), growing `along` times as cheaply on a main road.
    fn spread(&self, from: &[(usize, f32)], along: f32) -> Vec<f32> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let n = self.n as i32;
        let mut best = vec![f32::INFINITY; self.kind.len()];
        let mut open = BinaryHeap::new();
        for &(k, c) in from {
            best[k] = c;
            open.push(Reverse((c.to_bits(), k)));
        }
        while let Some(Reverse((bits, k))) = open.pop() {
            let c = f32::from_bits(bits);
            if c > best[k] {
                continue;
            }
            let (i, j) = ((k % self.n) as i32, (k / self.n) as i32);
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (a, b) = (i + di, j + dj);
                if a < 0 || b < 0 || a >= n || b >= n {
                    continue;
                }
                let m = (b * n + a) as usize;
                let w = match self.kind[m] {
                    WATER => continue,
                    RIVER if !self.road[m] => continue,
                    // The rivers are drawn some times wider than they ran: a bridge costs no more than its length
                    // on land would.
                    RIVER => 0.25,
                    _ => self.weight[m] * if self.road[m] { along } else { 1.0 },
                };
                let step = if di != 0 && dj != 0 { std::f32::consts::SQRT_2 } else { 1.0 } * self.cell;
                let g = c + step * w;
                if g < best[m] {
                    best[m] = g;
                    open.push(Reverse((g.to_bits(), m)));
                }
            }
        }
        best
    }

    fn at(&self, field: &[f32], p: P2) -> f32 {
        self.index(p).map_or(f32::INFINITY, |k| field[k])
    }
}

/// The land about a town read out along rays from its heart, for its outlines.
struct Rays {
    step: f32,
    /// Along each ray: what reaching each step out costs, and what the land is there.
    samples: Vec<Vec<(f32, u8)>>,
}

impl Rays {
    const COUNT: usize = 120;

    fn new(lie: &Lie, field: &[f32], heart: P2, reach: f32) -> Self {
        let step = 0.5 * lie.cell;
        let samples = (0..Self::COUNT)
            .map(|k| {
                let d = ray(k);
                (0..(reach / step) as usize)
                    .map(|s| {
                        let p = add(heart, mul(d, s as f32 * step));
                        lie.index(p).map_or((f32::INFINITY, WATER), |i| (field[i], lie.kind[i]))
                    })
                    .collect()
            })
            .collect();
        Self { step, samples }
    }

    /// How far out along ray `k` the land reaches that costs no more than `level` (to the last of it before the
    /// first that costs more), and whether a river, a lake or the sea stopped it first.
    fn reach(&self, k: usize, level: f32) -> (f32, bool) {
        let mut last = 0.0;
        for (s, (cost, kind)) in self.samples[k].iter().enumerate() {
            match *kind {
                WATER | RIVER => return (last, true),
                _ if *cost > level => break,
                _ => last = s as f32 * self.step,
            }
        }
        (last, false)
    }

    /// The walls' line round what costs no more than `level`: a little beyond it, or along the bank short of the
    /// water.
    fn walls(&self, level: f32) -> Vec<f32> {
        let raw: Vec<f32> = (0..Self::COUNT)
            .map(|k| match self.reach(k, level) {
                (r, true) => (r - 0.1).max(0.0),
                (r, false) => r + 0.05,
            })
            .collect();
        smoothed(&raw, 1).iter().map(|r| r.max(0.25)).collect()
    }
}

/// The way ray `k` points.
fn ray(k: usize) -> P2 {
    let a = TAU * k as f32 / Rays::COUNT as f32;
    [a.cos(), a.sin()]
}

fn smoothed(ring: &[f32], passes: usize) -> Vec<f32> {
    let n = ring.len();
    let mut r = ring.to_vec();
    for _ in 0..passes {
        r = (0..n)
            .map(|k| {
                (r[(k + n - 2) % n] + 2.0 * r[(k + n - 1) % n] + 3.0 * r[k] + 2.0 * r[(k + 1) % n] + r[(k + 2) % n])
                    / 9.0
            })
            .collect();
    }
    r
}

/// A town's outline laid along `line` (its ridge's crest or its main street, about the origin), as a radius for each
/// ray: some `wide` either side of it, but never evenly (the user's first rule: nothing a perfect shape): fatter where
/// the ground about the line falls away gently (`fall`, how far it drops `wide` off the line on that side, in
/// metres), pinched where it falls steeply, each side its own way along it; its ends rounded unevenly with a kink or
/// two, never a semicircle.
fn along_ridge(line: &[P2], wide: f32, seed: u32, fall: &dyn Fn(P2, P2) -> f32) -> Vec<f32> {
    let lengths: Vec<f32> = std::iter::once(0.0)
        .chain(line.windows(2).scan(0.0, |acc, w| {
            *acc += length(sub(w[1], w[0]));
            Some(*acc)
        }))
        .collect();
    let long = lengths.last().copied().unwrap_or(0.0).max(1e-3);
    // The width either side at a share `t` of the way along, before the ground has its say.
    let width = |t: f32, side: f32| {
        let s = seed ^ if side > 0.0 { 0x51 } else { 0x52 };
        // Fuller about its middle than toward its ends, each side wandering its own way.
        let middle = 0.72 + 0.28 * (1.0 - (2.0 * t - 1.0).powi(2));
        wide * middle
            * (0.45 + 1.1 * smooth2(t * 3.4 + 1.3, side * 3.0, s))
            * (1.0 + 0.3 * (smooth2(t * 8.0, side, s ^ 7) - 0.5))
    };
    let inside = |q: P2| -> bool {
        // The nearest point of the line, how far along, and to which side.
        let mut best = (f32::MAX, 0.0f32, 1.0f32, 0usize, 0.0f32);
        for (i, w) in line.windows(2).enumerate() {
            let ab = sub(w[1], w[0]);
            let l = length(ab).max(1e-6);
            let u = (dot(sub(q, w[0]), ab) / (l * l)).clamp(0.0, 1.0);
            let foot = add(w[0], mul(ab, u));
            let d = length(sub(q, foot));
            if d < best.0 {
                let side = if ab[0] * (q[1] - w[0][1]) - ab[1] * (q[0] - w[0][0]) >= 0.0 { 1.0 } else { -1.0 };
                best = (d, (lengths[i] + u * l) / long, side, i, u);
            }
        }
        let (d, t, side, i, u) = best;
        let end = (i == 0 && u <= 0.0) || (i + 2 == line.len() && u >= 1.0);
        if end {
            // An end, rounded unevenly: its reach wanders round it and folds in a little here and there.
            let tip = if t < 0.5 { line[0] } else { line[line.len() - 1] };
            let off = sub(q, tip);
            let angle = off[1].atan2(off[0]);
            let cap = width(t, side).min(width(t, -side))
                * (0.55 + 0.6 * smooth2(angle.cos() * 1.7 + 9.0, angle.sin() * 1.7, seed ^ 0x53));
            return d < cap;
        }
        let along = unit(sub(line[i + 1], line[i]));
        let n = mul(turn(along), side);
        let foot = add(line[i], mul(sub(line[i + 1], line[i]), u));
        let drop = fall(foot, n);
        let ground = (1.25 - drop / 70.0).clamp(0.6, 1.3);
        d < width(t, side) * ground
    };
    let reach = long + 3.0 * wide;
    let step = reach / 240.0;
    (0..Rays::COUNT)
        .map(|k| {
            let d = ray(k);
            let mut last = 0.0f32;
            let mut at = 0.0;
            while at < reach {
                if inside(mul(d, at)) {
                    last = at;
                }
                at += step;
            }
            last
        })
        .collect()
}

/// How far out `ring` (a radius for each ray) reaches at `angle`.
fn radius_at(ring: &[f32], angle: f32) -> f32 {
    let n = ring.len();
    let f = angle.rem_euclid(TAU) / TAU * n as f32;
    let i = (f.floor() as usize) % n;
    let t = f - f.floor();
    ring[i] * (1.0 - t) + ring[(i + 1) % n] * t
}

fn on_ring(heart: P2, ring: &[f32], angle: f32) -> P2 {
    add(heart, mul([angle.cos(), angle.sin()], radius_at(ring, angle)))
}

fn angle_of(heart: P2, p: P2) -> f32 {
    let d = sub(p, heart);
    d[1].atan2(d[0])
}

/// How far inside `ring` `p` is (below zero outside it), along its ray.
fn within_ring(heart: P2, ring: &[f32], p: P2) -> f32 {
    radius_at(ring, angle_of(heart, p)) - length(sub(p, heart))
}

/// Where `line`, from inside `ring`, first leaves it: how far along, and the point.
fn leaves(heart: P2, ring: &[f32], line: &Line) -> Option<(f32, P2)> {
    for k in 1..line.points.len() {
        let (a, b) = (line.points[k - 1], line.points[k]);
        let (da, db) = (within_ring(heart, ring, a), within_ring(heart, ring, b));
        if da >= 0.0 && db < 0.0 {
            let t = da / (da - db);
            return Some((line.lengths[k - 1] + t * (line.lengths[k] - line.lengths[k - 1]), lerp(a, b, t)));
        }
    }
    None
}

/// `line` (out from `heart`) on a town's grid: out from the heart along whichever of its `arms` its way out is
/// nearest, to `ring`, round inside `ring` to where it left it, then on as it went (`None` if it does not leave it).
fn gridded(heart: P2, ring: &[f32], arms: &[P2; 4], line: &Line) -> Option<Line> {
    let (a, x) = leaves(heart, ring, line)?;
    let out = unit(sub(x, heart));
    let arm = arms.iter().copied().max_by(|p, q| dot(*p, out).total_cmp(&dot(*q, out)))?;
    let (from, to) = (arm[1].atan2(arm[0]), angle_of(heart, x));
    let by = between(from, to);
    let mut points = vec![heart];
    let steps = (by.abs() * radius_at(ring, to) / 0.08).ceil().max(1.0) as usize;
    for s in 0..=steps {
        points.push(on_ring(heart, ring, from + by * s as f32 / steps as f32));
    }
    let k = line.lengths.partition_point(|l| *l <= a);
    points.extend(line.points[k..].iter().copied());
    Some(Line::new(points))
}

/// The angle from `a` to `b`, the short way round.
fn between(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
}

/// Where the line through `p` along `u` meets the line through `q` along `v`.
fn meet_lines((p, u): (P2, P2), (q, v): (P2, P2)) -> Option<P2> {
    let d = u[0] * v[1] - u[1] * v[0];
    if d.abs() < 1e-6 {
        return None;
    }
    let w = sub(q, p);
    Some(add(p, mul(u, (w[0] * v[1] - w[1] * v[0]) / d)))
}

/// The signed area of `shape` (measured from its first corner: the map's coordinates are too large for f32 to take
/// their products whole).
fn area(shape: &[P2]) -> f32 {
    let o = shape[0];
    let mut a = 0.0;
    for k in 1..shape.len().saturating_sub(1) {
        let (p, q) = (sub(shape[k], o), sub(shape[k + 1], o));
        a += p[0] * q[1] - q[0] * p[1];
    }
    0.5 * a
}

/// The way into a four-sided `quad` from its side `k`.
fn inward(quad: &[P2; 4], k: usize) -> P2 {
    let n = turn(unit(sub(quad[(k + 1) % 4], quad[k])));
    if area(quad) > 0.0 { n } else { mul(n, -1.0) }
}

/// The line of `quad`'s side `k`, moved `by` into it.
fn side_line(quad: &[P2; 4], k: usize, by: f32) -> (P2, P2) {
    (add(quad[k], mul(inward(quad, k), by)), unit(sub(quad[(k + 1) % 4], quad[k])))
}

/// `quad` with each side moved in by its `by` (out, if less than 0); `None` if nothing is left of it.
fn inset(quad: &[P2; 4], by: [f32; 4]) -> Option<[P2; 4]> {
    let lines: Vec<(P2, P2)> = (0..4).map(|k| side_line(quad, k, by[k])).collect();
    let corner = |k: usize| meet_lines(lines[(k + 3) % 4], lines[k]);
    let out = [corner(0)?, corner(1)?, corner(2)?, corner(3)?];
    let kept = area(&out) * area(quad) > 0.0 && area(&out).abs() > 0.004;
    let sane = (0..4).all(|k| length(sub(out[k], quad[k])) < 0.6 + 3.0 * by[k].abs().max(by[(k + 3) % 4].abs()));
    (kept && sane).then_some(out)
}

/// The same rectangle `by` larger each way.
fn grown(outline: &[P2; 4], by: f32) -> [P2; 4] {
    let c = middle(outline);
    outline.map(|p| add(p, mul(unit(sub(p, c)), by * std::f32::consts::SQRT_2)))
}

fn overlap(a: &[P2], b: &[P2]) -> bool {
    a.iter().any(|p| within(b, *p)) || b.iter().any(|p| within(a, *p)) || within(b, middle(a)) || within(a, middle(b))
}

/// A closed outline's corners: what is left of its points once those that bend it less than `tolerance` are dropped
/// (Douglas and Peucker's way, round the loop from its first point and its farthest).
fn corners_of(points: &[P2], tolerance: f32) -> Vec<P2> {
    fn keep(points: &[P2], a: usize, b: usize, tolerance: f32, out: &mut Vec<usize>) {
        let chord = [points[a], points[b % points.len()]];
        let far = (a + 1..b).map(|k| (k, away(&chord, points[k % points.len()]))).max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, _)) = far.filter(|(_, d)| *d > tolerance) {
            keep(points, a, k, tolerance, out);
            out.push(k % points.len());
            keep(points, k, b, tolerance, out);
        }
    }
    let n = points.len();
    let far = (1..n).max_by(|a, b| length(sub(points[*a], points[0])).total_cmp(&length(sub(points[*b], points[0]))));
    let far = far.unwrap_or(n / 2);
    let mut out = vec![0];
    keep(points, 0, far, tolerance, &mut out);
    out.push(far);
    keep(points, far, n, tolerance, &mut out);
    out.into_iter().map(|k| points[k]).collect()
}

/// The one circuit of a town's walls round all its quarters (the user, 20 November: walls along both banks "still
/// looks like there are two separate cities. Just make it one piece, one single continuous wall"): what its
/// quarters hold, and the river and its banks where they run between two of them, the walls going over the water
/// there as Verona's went over the Adige (the chain tower hooked into the wall's buttress). Traced round on a grid,
/// smoothed; its line, going round.
fn circuit(ground: &Ground, quarters: &[Quarter]) -> Option<Vec<P2>> {
    const CELL: f32 = 0.03;
    let outside = |p: P2| quarters.iter().map(|q| q.outside(p)).fold(f32::MAX, f32::min);
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for q in quarters {
        for k in 0..Rays::COUNT {
            let p = q.wall_point(k, 0.0);
            low = [low[0].min(p[0]), low[1].min(p[1])];
            high = [high[0].max(p[0]), high[1].max(p[1])];
        }
    }
    let low = sub(low, [0.6, 0.6]);
    let (w, h) = (((high[0] - low[0] + 0.6) / CELL) as usize + 1, ((high[1] - low[1] + 0.6) / CELL) as usize + 1);
    let at = |i: usize, j: usize| [low[0] + (i as f32 + 0.5) * CELL, low[1] + (j as f32 + 0.5) * CELL];
    let mut inside: Vec<bool> = (0..w * h).map(|k| outside(at(k % w, k / w)) < 0.0).collect();
    if quarters.len() > 1 {
        // The river and its banks with the town on both hands, the river between (within a reach of them).
        let wet: Vec<bool> = (0..w * h).map(|k| ground.river(at(k % w, k / w))).collect();
        let by = (0.25 / CELL) as usize;
        let mut near = wet.clone();
        for j in 0..h {
            for i in 0..w {
                if wet[j * w + i] {
                    for y in j.saturating_sub(by)..(j + by + 1).min(h) {
                        for x in i.saturating_sub(by)..(i + by + 1).min(w) {
                            near[y * w + x] = true;
                        }
                    }
                }
            }
        }
        let held = inside.clone();
        let reach = (1.2 / CELL) as i32;
        let hit = |i: usize, j: usize, (di, dj): (i32, i32)| {
            (1..=reach).find(|s| {
                let (x, y) = (i as i32 + di * s, j as i32 + dj * s);
                x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && held[y as usize * w + x as usize]
            })
        };
        for j in 0..h {
            for i in 0..w {
                let k = j * w + i;
                if held[k] || !near[k] {
                    continue;
                }
                inside[k] = [(1, 0), (0, 1), (1, 1), (1, -1)].iter().any(|&(di, dj)| {
                    let (Some(a), Some(b)) = (hit(i, j, (di, dj)), hit(i, j, (-di, -dj))) else { return false };
                    (-b..=a).any(|s| {
                        let (x, y) = (i as i32 + di * s, j as i32 + dj * s);
                        wet[y as usize * w + x as usize]
                    })
                });
            }
        }
    }
    // No notch where two of its quarters meet on the same bank (its outline closed over what lies within a reach of
    // it on both hands), the river taken in only where it was already.
    {
        let reach = 0.3 / CELL;
        let near = distances(&inside, w, h);
        let grown: Vec<bool> = near.iter().map(|d| *d <= reach).collect();
        let beyond: Vec<bool> = grown.iter().map(|g| !g).collect();
        let off = distances(&beyond, w, h);
        for k in 0..w * h {
            if !inside[k] && off[k] > reach && !ground.river(at(k % w, k / w)) {
                inside[k] = true;
            }
        }
    }
    // The cells joined to the heart's, and all they close in.
    let start = {
        let c = quarters.first()?.heart;
        let (i, j) = (((c[0] - low[0]) / CELL) as usize, ((c[1] - low[1]) / CELL) as usize);
        (i < w && j < h && inside[j * w + i]).then_some(j * w + i)?
    };
    let flood = |from: Vec<usize>, pass: &dyn Fn(usize) -> bool| {
        let mut seen = vec![false; w * h];
        let mut stack = from;
        while let Some(k) = stack.pop() {
            if seen[k] || !pass(k) {
                continue;
            }
            seen[k] = true;
            let (i, j) = (k % w, k / w);
            if i > 0 {
                stack.push(k - 1);
            }
            if i + 1 < w {
                stack.push(k + 1);
            }
            if j > 0 {
                stack.push(k - w);
            }
            if j + 1 < h {
                stack.push(k + w);
            }
        }
        seen
    };
    let joined = flood(vec![start], &|k| inside[k]);
    let border: Vec<usize> =
        (0..w).flat_map(|i| [i, (h - 1) * w + i]).chain((0..h).flat_map(|j| [j * w, j * w + w - 1])).collect();
    let beyond = flood(border, &|k| !joined[k]);
    let town = |x: i32, y: i32| {
        x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && !beyond[y as usize * w + x as usize]
    };
    // Its edge: the cells' sides between the town and the rest, followed round with the town on the left.
    let first = (0..w * h).find(|k| !beyond[*k])?;
    let begin = ((first % w) as i32, (first / w) as i32);
    let (mut v, mut d) = (begin, (1i32, 0i32));
    let mut corners: Vec<(i32, i32)> = Vec::new();
    for _ in 0..4 * w * h {
        v = (v.0 + d.0, v.1 + d.1);
        let left = (-d.1, d.0);
        let ahead = |side: i32| {
            town(v.0 + (d.0 + side * left.0 - 1).div_euclid(2), v.1 + (d.1 + side * left.1 - 1).div_euclid(2))
        };
        let next = if !ahead(1) {
            left
        } else if ahead(-1) {
            (d.1, -d.0)
        } else {
            d
        };
        if next != d {
            corners.push(v);
        }
        d = next;
        if v == begin && d == (1, 0) {
            break;
        }
    }
    if corners.len() < 4 {
        return None;
    }
    // Along it every cell's width, smoothed out of its steps.
    let mut points: Vec<P2> = Vec::new();
    for k in 0..corners.len() {
        let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
        let steps = (a.0 - b.0).abs().max((a.1 - b.1).abs()).max(1);
        for s in 0..steps {
            let f = s as f32 / steps as f32;
            points.push([
                low[0] + CELL * (a.0 as f32 + (b.0 - a.0) as f32 * f),
                low[1] + CELL * (a.1 as f32 + (b.1 - a.1) as f32 * f),
            ]);
        }
    }
    let n = points.len();
    for _ in 0..3 {
        points = (0..n)
            .map(|k| {
                let mut sum = [0.0, 0.0];
                for o in 0..9 {
                    sum = add(sum, points[(k + n + o - 4) % n]);
                }
                mul(sum, 1.0 / 9.0)
            })
            .collect();
    }
    Some(points)
}

/// How far each cell of a `w` by `h` grid is from the nearest cell `of` (in cells, near enough: two passes of the
/// chamfer's steps, 1 across a side and 1.4 across a corner).
fn distances(of: &[bool], w: usize, h: usize) -> Vec<f32> {
    let mut d: Vec<f32> = of.iter().map(|o| if *o { 0.0 } else { f32::MAX / 2.0 }).collect();
    let steps = [(-1i32, 0i32, 1.0f32), (0, -1, 1.0), (-1, -1, 1.4), (1, -1, 1.4)];
    for pass in 0..2 {
        for n in 0..w * h {
            let k = if pass == 0 { n } else { w * h - 1 - n };
            let (i, j) = ((k % w) as i32, (k / w) as i32);
            for (di, dj, cost) in steps {
                let (di, dj) = if pass == 0 { (di, dj) } else { (-di, -dj) };
                let (x, y) = (i + di, j + dj);
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    let via = d[y as usize * w + x as usize] + cost;
                    if via < d[k] {
                        d[k] = via;
                    }
                }
            }
        }
    }
    d
}

/// Every place `a` crosses `b`: how far along each.
fn crossings(a: &Line, b: &Line) -> Vec<(f32, f32)> {
    let mut all = Vec::new();
    for i in 1..a.points.len() {
        let (p, r) = (a.points[i - 1], sub(a.points[i], a.points[i - 1]));
        for j in 1..b.points.len() {
            let (q, s) = (b.points[j - 1], sub(b.points[j], b.points[j - 1]));
            let d = r[0] * s[1] - r[1] * s[0];
            if d.abs() < 1e-9 {
                continue;
            }
            let w = sub(q, p);
            let (t, u) = ((w[0] * s[1] - w[1] * s[0]) / d, (w[0] * r[1] - w[1] * r[0]) / d);
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                all.push((
                    a.lengths[i - 1] + t * (a.lengths[i] - a.lengths[i - 1]),
                    b.lengths[j - 1] + u * (b.lengths[j] - b.lengths[j - 1]),
                ));
            }
        }
    }
    all
}

/// How high over the water a wall's arches over a river rise (its curtain stands on them).
pub(super) const SPRING: f32 = 0.085;

/// A stretch of a town's wall over a river from bank to bank, standing on both its banks (each end on its own: the
/// piece follows the lie of the land): its curtain with its walk and battlements on piers, the water running under
/// its arches; over the river's channel its water gate, a tower over a wider arch with its portcullis half raised,
/// where the town let boats in and out and took its tolls (the user, 20 November: "leave an opening that the river
/// can run under the walls. Also put gates there, so boats can pass under control"; as Verona's chain tower held
/// the Adige at its walls, and Nuremberg's water towers the Pegnitz). Its water gate over `channel` (how far along).
fn water_wall(out: &mut Geometry, channel: f32, p: P2, q: P2, (tall, thick): (f32, f32), (stone, tiles): (Rgb, Rgb)) {
    let from = out.positions.len();
    let way = unit(sub(q, p));
    let side = turn(way);
    let foot = lerp(p, q, 0.5);
    let half = thick / 2.0;
    let long = length(sub(q, p));
    for end in [p, q] {
        out.prism(
            foot,
            &framed(end, way, side, (-0.05, 0.05), (-half * 1.4, half * 1.4)),
            0.0,
            0.06,
            shade(stone, 0.9),
            STONE,
        );
    }
    let gate_half = 0.075f32.min(0.3 * long);
    let (g0, g1) = (channel * long - gate_half, channel * long + gate_half);
    let along = |a: f32| add(p, mul(way, a));
    let pier = |out: &mut Geometry, at: P2, wide: f32| {
        out.prism(
            foot,
            &framed(at, way, side, (-wide, wide), (-half * 1.5, half * 1.5)),
            -0.06,
            SPRING + 0.015,
            shade(stone, 0.86),
            STONE,
        );
        for hand in [-1.0, 1.0] {
            let cutwater =
                [add(at, mul(side, hand * (half * 1.5 + 0.03))), add(at, mul(way, wide)), add(at, mul(way, -wide))];
            out.prism(foot, &cutwater, -0.06, 0.04, shade(stone, 0.86), STONE);
        }
    };
    // The arches either side of the gate, and the gate's own piers, stouter.
    for (a0, a1) in [(0.0, g0), (g1, long)] {
        let arches = ((a1 - a0) / 0.11).round().max(1.0) as usize;
        for k in 1..arches {
            pier(out, along(a0 + (a1 - a0) * k as f32 / arches as f32), 0.018);
        }
    }
    for a in [g0, g1] {
        pier(out, along(a), 0.03);
    }
    let strip = |a0: f32, a1: f32, h: f32| {
        [
            sub(along(a0), mul(side, h)),
            sub(along(a1), mul(side, h)),
            add(along(a1), mul(side, h)),
            add(along(a0), mul(side, h)),
        ]
    };
    for (a0, a1) in [(0.0, g0 - 0.03), (g1 + 0.03, long)] {
        if a1 - a0 < 0.01 {
            continue;
        }
        let body = strip(a0, a1, half);
        out.walls(foot, &body, SPRING, tall + MERLON, stone, BATTLEMENT, (MERLON, tall, 0.0), 0.62);
        out.top(foot, &body, tall, shade(stone, 0.72), STONE);
        let under: Vec<P2> = body.iter().rev().copied().collect();
        out.top(foot, &under, SPRING, shade(stone, 0.6), STONE);
    }
    // The gate tower astride the wall over the channel, its arch high enough for a boat's mast lowered.
    let (arch, top) = (SPRING + 0.08, tall + 0.12);
    let tower = strip(g0 - 0.03, g1 + 0.03, half * 1.9);
    out.walls(foot, &tower, arch, top + MERLON, stone, BATTLEMENT, (MERLON, top, 0.0), 0.62);
    out.top(foot, &tower, top, shade(stone, 0.72), STONE);
    let under: Vec<P2> = tower.iter().rev().copied().collect();
    out.top(foot, &under, arch, shade(stone, 0.5), STONE);
    let roof = strip(g0 - 0.015, g1 + 0.015, half * 1.5);
    out.roof(foot, &roof, top, 0.07, tiles, stone, true);
    // Its portcullis, a grate of oak shod with iron, half raised (let down into the channel, it closed it).
    let iron = rgb(0.22, 0.2, 0.18);
    let bars = ((g1 - g0) / 0.022).round().max(2.0) as usize;
    for b in 0..=bars {
        let at = along(g0 + (g1 - g0) * b as f32 / bars as f32);
        out.prism(foot, &framed(at, way, side, (-0.003, 0.003), (-0.003, 0.003)), SPRING, arch, iron, PLAIN);
    }
    for y in [SPRING + 0.01, SPRING + 0.04] {
        out.prism(foot, &strip(g0, g1, 0.003), y, y + 0.006, iron, PLAIN);
    }
    out.following(from);
}

/// A quarter of the town: its old town about its heart, or the quarter grown at a bridgehead across its river (as
/// Florence's Oltrarno, Pisa's Kinzica, Pavia's Borgo Ticino); its walls' line, a radius for every ray about its
/// own heart.
struct Quarter {
    heart: P2,
    walls: Vec<f32>,
    /// How near the town's heart it is (1 for the old town's own).
    rank: f32,
}

impl Quarter {
    /// The quarter about `heart` out to what costs `level`.
    fn new(rays: &Rays, heart: P2, level: f32, rank: f32) -> Option<Self> {
        Self::at_least(rays, heart, level, rank, 0.4)
    }

    /// As `new`, its walls `least` out on the mean at least (a small town of `places.bin` is as small as 0.32).
    fn at_least(rays: &Rays, heart: P2, level: f32, rank: f32, least: f32) -> Option<Self> {
        let walls = rays.walls(level);
        let mean = walls.iter().sum::<f32>() / Rays::COUNT as f32;
        (mean >= least).then_some(Self { heart, walls, rank })
    }

    /// The ground within its walls.
    fn area(&self) -> f32 {
        self.walls.iter().map(|r| 0.5 * r * r * TAU / Rays::COUNT as f32).sum()
    }

    /// How far outside its walls `p` is (below zero inside).
    fn outside(&self, p: P2) -> f32 {
        -within_ring(self.heart, &self.walls, p)
    }

    /// The point of its walls' line on ray `k`, `by` beyond it.
    fn wall_point(&self, k: usize, by: f32) -> P2 {
        add(self.heart, mul(ray(k), self.walls[k] + by))
    }
}

/// The grid of a town's Roman core and of its quarters across the river (the user, 20 November: "The city
/// settlements must be organized, there should be rows, blocks"; as the Roman grids still order Verona, Pavia,
/// Turin, Piacenza and Florence's heart): about its heart along `axis`, its blocks' stretches along it (`cols`, a
/// block's length) and across it (`rows`, a block's depth, two rows of houses back to back or round a yard)
/// between its streets (bent a little afterwards: `Bend`), its main streets on the lines through each quarter's
/// heart.
struct Grid {
    heart: P2,
    axis: P2,
    cols: Vec<(f32, f32)>,
    rows: Vec<(f32, f32)>,
}

impl Grid {
    fn new(heart: P2, axis: P2, hearts: &[P2], reach: f32, rng: &mut Rng) -> Self {
        let side = turn(axis);
        let mut grid = Self { heart, axis, cols: Vec::new(), rows: Vec::new() };
        let us: Vec<f32> = hearts.iter().map(|h| dot(sub(*h, heart), axis)).collect();
        let vs: Vec<f32> = hearts.iter().map(|h| dot(sub(*h, heart), side)).collect();
        grid.cols = Self::cuts(&us, reach, (0.42 * BLOCKS, 0.7 * BLOCKS), rng);
        grid.rows = Self::cuts(&vs, reach, (0.28 * BLOCKS, 0.38 * BLOCKS), rng);
        grid
    }

    /// The stretches between streets: a street on each of `lines` (a main street's width), the rest a lane's,
    /// each stretch `long` (its least and most) or as near as fills the room between two lines, out to `reach`.
    fn cuts(lines: &[f32], reach: f32, long: (f32, f32), rng: &mut Rng) -> Vec<(f32, f32)> {
        let main = MAIN + 0.015 * FINE;
        let mut at: Vec<f32> = Vec::new();
        for l in lines {
            if at.iter().all(|a| (a - l).abs() > 2.0 * long.0) {
                at.push(*l);
            }
        }
        at.sort_by(f32::total_cmp);
        let mut out = Vec::new();
        // Between two lines, as many as fit, stretched to fill.
        for pair in at.windows(2) {
            let room = pair[1] - pair[0] - 2.0 * main;
            let n = ((room + 2.0 * LANE) / (0.5 * (long.0 + long.1) + 2.0 * LANE)).round().max(1.0) as usize;
            let each = (room - 2.0 * LANE * (n - 1) as f32) / n as f32;
            for k in 0..n {
                let from = pair[0] + main + k as f32 * (each + 2.0 * LANE);
                out.push((from, from + each));
            }
        }
        // Beyond the outermost, out to `reach`.
        let mut u = at[at.len() - 1] + main;
        while u < at[at.len() - 1] + reach {
            let l = rng.range(long.0, long.1);
            out.push((u, u + l));
            u += l + 2.0 * LANE;
        }
        let mut u = at[0] - main;
        while u > at[0] - reach {
            let l = rng.range(long.0, long.1);
            out.push((u - l, u));
            u -= l + 2.0 * LANE;
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    fn at(&self, u: f32, v: f32) -> P2 {
        add(self.heart, add(mul(self.axis, u), mul(turn(self.axis), v)))
    }

    fn rect(&self, (u0, u1): (f32, f32), (v0, v1): (f32, f32)) -> [P2; 4] {
        [self.at(u0, v0), self.at(u1, v0), self.at(u1, v1), self.at(u0, v1)]
    }

    /// Its blocks: in every cell whose middle it `keep`s, the stretches along its row where `ok` holds across it
    /// (`fitted`).
    fn blocks(&self, keep: &dyn Fn(P2) -> bool, ok: &dyn Fn(P2) -> bool, out: &mut Vec<[P2; 4]>) {
        for &(v0, v1) in &self.rows {
            for &(u0, u1) in &self.cols {
                let quad = self.rect((u0, u1), (v0, v1));
                if !keep(middle(&quad)) {
                    continue;
                }
                // Most of the grid lies outside the walls: a cell none of whose points is good ground is passed by.
                let some = (0..3).any(|i| {
                    (0..3).any(|j| {
                        let (a, b) = (0.1 + 0.4 * i as f32, 0.1 + 0.4 * j as f32);
                        ok(lerp(lerp(quad[0], quad[1], a), lerp(quad[3], quad[2], a), b))
                    })
                });
                if some {
                    out.extend(fitted(&quad, ok));
                }
            }
        }
    }

    /// The cells' spans `deep` along `facing` (one of the grid's ways) and `wide` across it, each as few cells as
    /// hold that: its rectangle and the middle of its front (on the street on the side `facing` points from).
    fn spans(&self, facing: P2, (wide, deep): (f32, f32)) -> Vec<([P2; 4], P2)> {
        let along = dot(facing, self.axis).abs() > 0.5;
        let (deeps, wides) = if along { (&self.cols, &self.rows) } else { (&self.rows, &self.cols) };
        let ahead = if along { dot(facing, self.axis) > 0.0 } else { dot(facing, turn(self.axis)) > 0.0 };
        let reach = |list: &[(f32, f32)], i: usize, need: f32| -> Option<(f32, f32)> {
            (i..list.len())
                .find(|&j| list[j].1 - list[i].0 >= need)
                .filter(|&j| j - i < 6)
                .map(|j| (list[i].0, list[j].1))
        };
        let mut out = Vec::new();
        for i in 0..deeps.len() {
            let Some(d) = reach(deeps, i, deep) else { continue };
            for j in 0..wides.len() {
                let Some(w) = reach(wides, j, wide) else { continue };
                let (us, vs) = if along { (d, w) } else { (w, d) };
                let front = if ahead { d.0 } else { d.1 };
                let mid = 0.5 * (w.0 + w.1);
                let at = if along { self.at(front, mid) } else { self.at(mid, front) };
                out.push((self.rect(us, vs), at));
            }
        }
        out
    }
}

thread_local! {
    /// How many houses the last inland town built on this thread stood within its walls (P-58's measure).
    pub(crate) static HOUSES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    /// The great buildings the last town built on this thread stood (for the tests).
    pub(super) static BUILT: std::cell::RefCell<Vec<Kind>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The forms of the named great buildings it stood (for the tests).
    pub(super) static NAMED_BUILT: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The circuits of its walls (layout units), for the tests to measure.
    pub(super) static CIRCUITS: std::cell::RefCell<Vec<Vec<P2>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Lines filed by where they run, to tell quickly how far a point is from the nearest of them (up to `CELL`).
struct Near {
    cells: HashMap<(i32, i32), Vec<(P2, P2)>>,
}

impl Near {
    const CELL: f32 = 0.25;

    fn new(lines: &[Vec<P2>]) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<(P2, P2)>> = HashMap::new();
        let key = |p: P2| ((p[0] / Self::CELL).floor() as i32, (p[1] / Self::CELL).floor() as i32);
        for line in lines {
            for pair in line.windows(2) {
                let (a, b) = (key(pair[0]), key(pair[1]));
                for i in a.0.min(b.0) - 1..=a.0.max(b.0) + 1 {
                    for j in a.1.min(b.1) - 1..=a.1.max(b.1) + 1 {
                        cells.entry((i, j)).or_default().push((pair[0], pair[1]));
                    }
                }
            }
        }
        Self { cells }
    }

    /// The way the nearest line runs at `p`, if one is within `CELL`.
    fn way(&self, p: P2) -> Option<P2> {
        let k = ((p[0] / Self::CELL).floor() as i32, (p[1] / Self::CELL).floor() as i32);
        self.cells
            .get(&k)?
            .iter()
            .map(|(a, b)| (away(&[*a, *b], p), *a, *b))
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, a, b)| unit(sub(b, a)))
    }

    /// How far `p` is from the nearest line, or `CELL` if none is nearer.
    fn away(&self, p: P2) -> f32 {
        let k = ((p[0] / Self::CELL).floor() as i32, (p[1] / Self::CELL).floor() as i32);
        self.cells
            .get(&k)
            .map_or(Self::CELL, |list| list.iter().map(|(a, b)| away(&[*a, *b], p)).fold(Self::CELL, f32::min))
    }
}

/// Quads filed by where they lie, to tell quickly whether a point is in any of them.
struct Quads {
    quads: Vec<[P2; 4]>,
    cells: HashMap<(i32, i32), Vec<usize>>,
}

impl Quads {
    const CELL: f32 = 0.1;

    fn new(quads: &[[P2; 4]]) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        let key = |v: f32| (v / Self::CELL).floor() as i32;
        for (n, q) in quads.iter().enumerate() {
            let (x0, x1) = q.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
            let (y0, y1) = q.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
            for i in key(x0)..=key(x1) {
                for j in key(y0)..=key(y1) {
                    cells.entry((i, j)).or_default().push(n);
                }
            }
        }
        Self { quads: quads.to_vec(), cells }
    }

    fn any_within(&self, p: P2) -> bool {
        let k = ((p[0] / Self::CELL).floor() as i32, (p[1] / Self::CELL).floor() as i32);
        self.cells.get(&k).is_some_and(|list| list.iter().any(|n| within(&self.quads[*n], p)))
    }
}

/// Half the width of the ring streets on the old walls' lines (the Roman core's and the circuits between).
const RING: f32 = 0.06 * FINE;

/// How a town's streets give to the land (the user's first rule, 21 November: "no perfect geometry ... every edge
/// wanders a little"): everything laid out within its walls is moved a little, smoothly over a kilometre or so, so
/// its streets bend a little and its blocks are a little out of true, as streets that were walked before they were
/// drawn are; less toward its walls, and not at all at them (its gates and its bridges stay where its roads meet
/// them).
struct Bend {
    rings: Vec<(P2, Vec<f32>)>,
    seed: u32,
    by: f32,
}

impl Bend {
    fn at(&self, p: P2) -> P2 {
        let inside = self.rings.iter().map(|(h, r)| within_ring(*h, r, p)).fold(f32::MIN, f32::max);
        let fade = smoothstep(0.0, 0.6, inside);
        if fade <= 0.0 {
            return p;
        }
        let (x, y) = (p[0] / 1.4, p[1] / 1.4);
        let d = [smooth2(x, y, self.seed) - 0.5, smooth2(x + 17.3, y - 5.1, self.seed ^ 0x5bd1) - 0.5];
        add(p, mul(d, 2.0 * self.by * fade))
    }

    fn quad(&self, q: &[P2; 4]) -> [P2; 4] {
        q.map(|p| self.at(p))
    }
}

/// The old town about its heart as Milan's and Bologna's were laid out (Lafreri's plan of Milan, 1573: its Roman
/// core a loose grid about the Duomo and the Broletto, its streets running out from it to the gates of the circle
/// of the Navigli, the blocks between them long toward the middle, cut by lanes, and its ring streets on the lines
/// of the walls it outgrew): the Roman core about its heart, a rounded square of the grid (Mediolanum's walls some
/// 700 m a side, Turin's 770 by 710 m, Florence's castrum 530 by 450), and beyond it to its walls, the streets out
/// to the gates (`Spoke`) and the rings between.
struct Wheel {
    heart: P2,
    /// The Roman core's middle: the heart, or by a river a way inland of it, the core's edge along the bank (as
    /// Florence's castrum came down to the Arno, its Piazza della Signoria near its edge).
    centre: P2,
    axis: P2,
    /// The Roman core's half length along the grid's axis and half width across it.
    half: (f32, f32),
    /// The old town's walls' line, as far in as its houses keep from them.
    ring: Vec<f32>,
    /// That line smoothed, which its streets and blocks are laid out to (by a river the walls' line comes in and
    /// out as the rays about the heart meet the water; the blocks laid out past it are cut back to the land).
    shape: Vec<f32>,
}

impl Wheel {
    /// How far out from the heart the Roman core's edge (its old walls' line, now a ring street) is at `angle`.
    fn core_r(&self, angle: f32) -> f32 {
        let d = [angle.cos(), angle.sin()];
        let (mut low, mut high) = (0.0, 3.0 * self.half.0.max(self.half.1));
        for _ in 0..22 {
            let r = 0.5 * (low + high);
            if self.in_core(add(self.heart, mul(d, r)), 0.0) {
                low = r;
            } else {
                high = r;
            }
        }
        low
    }

    /// How far the core reaches from its middle the way `d` points.
    fn reach(half: (f32, f32), axis: P2, d: P2) -> f32 {
        let (c, s) = (dot(d, axis).abs(), dot(d, turn(axis)).abs());
        ((c / half.0).powi(4) + (s / half.1).powi(4)).powf(-0.25)
    }

    /// Whether the old town reaches so little beyond its Roman core at `angle` that the core's grid runs on to the
    /// walls there (a lesser town's, as Turin's within its Roman square).
    fn thin(&self, angle: f32) -> bool {
        radius_at(&self.ring, angle) - self.core_r(angle) < 0.4
    }

    /// Whether `p` lies on the core's grid (or where the grid runs on to the walls); and whether it lies beyond it,
    /// among the streets out to the gates, clear of it by a ring street.
    fn on_grid(&self, p: P2) -> bool {
        self.in_core(p, RING) || self.thin(angle_of(self.heart, p))
    }

    fn on_wheel(&self, p: P2) -> bool {
        let (a, r) = (angle_of(self.heart, p), length(sub(p, self.heart)).max(0.1));
        let d = LANE / r;
        within_ring(self.heart, &self.ring, p) > 0.0
            && !self.in_core(p, -RING)
            && !self.thin(a)
            && !self.thin(a - d)
            && !self.thin(a + d)
    }

    /// Whether `p` is in the Roman core, `by` inside its edge (outside it, if less than 0).
    fn in_core(&self, p: P2, by: f32) -> bool {
        let q = sub(p, self.centre);
        let (u, v) = (dot(q, self.axis), dot(q, turn(self.axis)));
        let (hu, hv) = (self.half.0 - by, self.half.1 - by);
        hu > 0.0 && hv > 0.0 && (u / hu).powi(4) + (v / hv).powi(4) <= 1.0
    }

    /// The point at `angle` about the heart, `rho` of the way out from the core's edge (0) to the walls (1).
    fn at(&self, angle: f32, rho: f32) -> P2 {
        let (r0, r1) = (self.core_r(angle), radius_at(&self.shape, angle).max(self.core_r(angle) + 0.3));
        add(self.heart, mul([angle.cos(), angle.sin()], r0 + rho * (r1 - r0)))
    }

    /// The old town's streets and blocks beyond its core, between its `spokes`: in each stretch between two of them,
    /// rings of blocks between the ring streets (each a little nearer or further than its neighbor's across the
    /// spoke, as they were built one after the other), and in each ring lanes running out between blocks long
    /// toward the middle, as many as its width holds (more in the outer rings: lanes fork as the town widens), each
    /// block cut by its lanes across where it would be too long, none at the same place as its neighbor's; now and
    /// then a little square where a ring street meets a street out to a gate. Its blocks as their streets' middle
    /// lines run (their first side along the block) with how far in each side's street reaches, and its squares so.
    #[allow(clippy::type_complexity)]
    fn cells(&self, spokes: &[Spoke], rng: &mut Rng) -> (Vec<([P2; 4], [f32; 4])>, Vec<([P2; 4], [f32; 4])>) {
        let mut spokes: Vec<Spoke> = spokes.to_vec();
        if spokes.is_empty() {
            spokes.push(Spoke { from: self.axis[1].atan2(self.axis[0]), by: 0.0, half: LANE, to: 1.0 });
        }
        spokes.sort_by(|a, b| a.angle(0.5).rem_euclid(TAU).total_cmp(&b.angle(0.5).rem_euclid(TAU)));
        // Between gates far apart, lesser streets out toward the walls (to a postern, or only to the walls' street).
        let mut lesser: Vec<Spoke> = Vec::new();
        for j in 0..spokes.len() {
            let (a, b) = (spokes[j], spokes[(j + 1) % spokes.len()]);
            let d = (b.angle(1.0) - a.angle(1.0)).rem_euclid(TAU);
            let d = if spokes.len() == 1 || d < 1e-3 { TAU } else { d };
            let arc: f32 =
                (0..8).map(|i| radius_at(&self.shape, a.angle(1.0) + d * (i as f32 + 0.5) / 8.0)).sum::<f32>() * d
                    / 8.0;
            let more = (arc / rng.range(1.5, 2.2)).floor() as usize;
            for i in 1..=more {
                let f = (i as f32 + rng.range(-0.2, 0.2)) / (more + 1) as f32;
                let from = a.angle(0.0) + f * d;
                lesser.push(Spoke { from, by: rng.range(-0.08, 0.08), half: LANE * rng.range(1.1, 1.35), to: 1.0 });
            }
        }
        spokes.extend(lesser);
        spokes.sort_by(|a, b| a.angle(0.5).rem_euclid(TAU).total_cmp(&b.angle(0.5).rem_euclid(TAU)));
        let n = spokes.len();
        let mut blocks = Vec::new();
        let mut squares = Vec::new();
        for j in 0..n {
            let (a, b) = (spokes[j], spokes[(j + 1) % n]);
            // The far spoke's angle, past the near one's (all round, if it is the only one).
            let turns = {
                let d = (b.angle(0.5) - a.angle(0.5)).rem_euclid(TAU);
                if n == 1 || d < 1e-3 { a.angle(0.5) + TAU - b.angle(0.5) } else { a.angle(0.5) + d - b.angle(0.5) }
            };
            let angle_b = |rho: f32| b.angle(rho) + turns;
            let span = |rho: f32| (angle_b(rho) - a.angle(rho)).max(0.0);
            // How deep the stretch is, at its deepest (by a river it may be shallow on one side only).
            let deep = (0..=8)
                .map(|i| {
                    let t = a.angle(0.5) + span(0.5) * i as f32 / 8.0;
                    radius_at(&self.shape, t) - self.core_r(t)
                })
                .fold(0.0, f32::max);
            if deep < 0.25 || span(0.5) < 0.02 {
                continue;
            }
            // Its ring streets, each a little off its neighbors'.
            let bands = (deep / rng.range(0.85, 1.25)).round().clamp(1.0, 4.0) as usize;
            let mut rhos: Vec<f32> = (0..=bands)
                .map(|k| {
                    let f = k as f32 / bands as f32;
                    if k == 0 || k == bands { f } else { f + rng.range(-0.2, 0.2) / bands as f32 }
                })
                .collect();
            rhos.sort_by(f32::total_cmp);
            let rings: Vec<f32> = (0..=bands)
                .map(|k| match k {
                    0 => RING,
                    _ if k == bands => 0.0,
                    _ => RING * rng.range(0.8, 1.15),
                })
                .collect();
            for k in 0..bands {
                let (r0, r1) = (rhos[k], rhos[k + 1]);
                let rm = 0.5 * (r0 + r1);
                // As wide as it is along its middle line (its arc, not the chord).
                let wide = (0..8)
                    .map(|i| {
                        let (t0, t1) = (i as f32 / 8.0, (i + 1) as f32 / 8.0);
                        let at = |t: f32| self.at(a.angle(rm) + t * span(rm), rm);
                        length(sub(at(t1), at(t0)))
                    })
                    .sum::<f32>();
                let strips = (wide / rng.range(0.32 * BLOCKS, 0.5 * BLOCKS)).round().max(1.0) as usize;
                let mut ss: Vec<f32> = (0..=strips)
                    .map(|i| {
                        let f = i as f32 / strips as f32;
                        if i == 0 || i == strips { f } else { f + rng.range(-0.2, 0.2) / strips as f32 }
                    })
                    .collect();
                ss.sort_by(f32::total_cmp);
                let lanes: Vec<f32> = (0..=strips)
                    .map(|i| match i {
                        0 => a.half,
                        _ if i == strips => b.half,
                        _ => LANE * rng.range(0.7, 1.2),
                    })
                    .collect();
                let point = |s: f32, rho: f32| self.at(a.angle(rho) + s * span(rho), rho);
                for i in 0..strips {
                    let (s0, s1) = (ss[i], ss[i + 1]);
                    let sm = 0.5 * (s0 + s1);
                    let long = length(sub(point(sm, r1), point(sm, r0)));
                    if long < 0.15 * BLOCKS {
                        continue;
                    }
                    let cells = (long / rng.range(0.45 * BLOCKS, 0.8 * BLOCKS)).round().max(1.0) as usize;
                    let mut ts: Vec<f32> = (0..=cells)
                        .map(|c| {
                            let f = c as f32 / cells as f32;
                            let f = if c == 0 || c == cells { f } else { f + rng.range(-0.22, 0.22) / cells as f32 };
                            r0 + f * (r1 - r0)
                        })
                        .collect();
                    ts.sort_by(f32::total_cmp);
                    for c in 0..cells {
                        let (t0, t1) = (ts[c], ts[c + 1]);
                        // Along the block first: out from the inner end on its first lane's side.
                        let quad = [point(s0, t0), point(s0, t1), point(s1, t1), point(s1, t0)];
                        let inner = if c == 0 { rings[k] } else { LANE * rng.range(0.6, 1.0) };
                        let outer = if c + 1 == cells { rings[k + 1] } else { LANE * rng.range(0.6, 1.0) };
                        let by = [lanes[i], outer, lanes[i + 1], inner];
                        // A little square where the ring street meets the street out to the gate.
                        if i == 0 && c == 0 && a.half > MAIN && rng.chance(if k == 0 { 0.3 } else { 0.5 }) {
                            squares.push((quad, by));
                            continue;
                        }
                        // As the strip widens outward a lane forks off down its middle, so no block grows wider than
                        // its neighbours nearer the heart (the user, 2 December: "the houses at the circular layout,
                        // they get wider as they get further").
                        let wide = length(sub(lerp(quad[0], quad[1], 0.5), lerp(quad[3], quad[2], 0.5)));
                        let parts = (wide / (0.42 * BLOCKS)).round().max(1.0) as usize;
                        for part in 0..parts {
                            let (f0, f1) = (part as f32 / parts as f32, (part + 1) as f32 / parts as f32);
                            let piece = [
                                lerp(quad[0], quad[3], f0),
                                lerp(quad[1], quad[2], f0),
                                lerp(quad[1], quad[2], f1),
                                lerp(quad[0], quad[3], f1),
                            ];
                            let fork = LANE * rng.range(0.6, 0.9);
                            let first = if part == 0 { by[0] } else { fork };
                            let last = if part + 1 == parts { by[2] } else { fork };
                            blocks.push((piece, [first, by[1], last, by[3]]));
                        }
                    }
                }
            }
        }
        (blocks, squares)
    }
}

/// A street of the old town from its Roman core out to a gate (Milan's corsi from the Duomo to the gates of the
/// Navigli: Porta Romana, Ticinese, Vercellina, Comasina, Nuova, Orientale): from where the core's own street
/// leaves it, at angle `from`, turning `by` on its way out, leaving the core and reaching the gate straight out.
#[derive(Clone, Copy)]
struct Spoke {
    from: f32,
    by: f32,
    half: f32,
    /// How far out (in `Wheel::at`'s measure) its gate is.
    to: f32,
}

impl Spoke {
    fn angle(&self, rho: f32) -> f32 {
        let t = (rho / self.to).clamp(0.0, 1.0);
        self.from + self.by * (0.4 * t + 0.6 * smoothstep(0.0, 1.0, t))
    }
}

/// `line` (out from the town's heart) as a street of its old town: out from the heart along whichever of the grid's
/// `arms` its way out is nearest, to the Roman core's edge, then out to its gate (`Spoke`), then on as it went
/// (`None` if it does not leave the walls). Where the core reaches the walls on that side, round inside them as on
/// the grid (`gridded`).
fn spoked(wheel: &Wheel, arms: &[P2; 4], line: &Line) -> Option<(Line, Option<Spoke>)> {
    let heart = wheel.heart;
    // Where it leaves the walls for the last time (by a river the walls' line may come close in and out again).
    let (a, x) = {
        let mut last = None;
        for k in 1..line.points.len() {
            let (p, q) = (line.points[k - 1], line.points[k]);
            let (dp, dq) = (within_ring(heart, &wheel.ring, p), within_ring(heart, &wheel.ring, q));
            if dp >= 0.0 && dq < 0.0 {
                let t = dp / (dp - dq);
                last = Some((line.lengths[k - 1] + t * (line.lengths[k] - line.lengths[k - 1]), lerp(p, q, t)));
            }
            if length(sub(q, heart)) > 2.0 * radius_at(&wheel.ring, angle_of(heart, q)) + 1.0 {
                break;
            }
        }
        last?
    };
    let out = unit(sub(x, heart));
    let arm = arms.iter().copied().max_by(|p, q| dot(*p, out).total_cmp(&dot(*q, out)))?;
    let along = arm[1].atan2(arm[0]);
    // It leaves the core some way round toward its gate, along the core's ring street (as Milan's corsi left the
    // Roman town by its own gates, not all by one).
    let from = along + 0.8 * between(along, angle_of(heart, x));
    if wheel.thin(along) || wheel.thin(from) {
        return gridded(heart, &wheel.ring, arms, line).map(|l| (l, None));
    }
    let to = {
        let gate = angle_of(heart, x);
        let (r0, r1) = (wheel.core_r(gate), length(sub(wheel.at(gate, 1.0), heart)));
        (length(sub(x, heart)) - r0) / (r1 - r0)
    };
    if to < 0.15 {
        return gridded(heart, &wheel.ring, arms, line).map(|l| (l, None));
    }
    let spoke = Spoke { from, by: between(from, angle_of(heart, x)), half: MAIN + 0.022 * FINE, to };
    let core = wheel.core_r(along);
    let steps = (core / 0.08).ceil() as usize;
    let mut points: Vec<P2> = (0..steps).map(|s| add(heart, mul(arm, core * s as f32 / steps as f32))).collect();
    let round = between(along, from);
    let steps = (round.abs() * core / 0.08).ceil() as usize;
    points.extend((0..steps).map(|s| wheel.at(along + round * s as f32 / steps as f32, 0.0)));
    let core = wheel.core_r(from);
    let deep = length(sub(x, heart)) - core;
    let steps = (deep / 0.08).ceil().max(2.0) as usize;
    points.extend((0..=steps).map(|s| {
        let rho = to * s as f32 / steps as f32;
        wheel.at(spoke.angle(rho), rho)
    }));
    let k = line.lengths.partition_point(|l| *l <= a);
    points.extend(line.points[k..].iter().copied());
    Some((Line::new(points), Some(spoke)))
}

/// `line` (out from the town's heart) as a street of a town that grew out of its Roman grid (Florence, Pavia, Verona:
/// not Milan's wheel): out along whichever of the grid's `arms` its way out is nearest to the Roman core's edge (its
/// old gate), then on to its gate in the walls nearly straight, bending a little toward it as it goes (Via San Gallo,
/// Borgo Pinti, Borgo la Croce, Borgo Ognissanti: the roads the borghi grew along, taken in by the walls of 1284-1333),
/// then on as it went. `None` if it does not leave the walls; where the core reaches the walls, round inside them as
/// on the grid (`gridded`).
///
/// Where the town outgrew an older circuit (`old`, a share of its walls' radius: Florence's of 1172-75), each leaves
/// the old town by an old gate of its own on that line, not all from the core's: out of the core along the arm, along
/// the street round the core to a lane of the grid, out along that lane to the old gate, then on to its gate (the user,
/// 2 December, of Florence's streets fanning out from the Duomo: they "should leave from the old gates of the 1172
/// circuit, not from the centre"). `taken` keeps the lanes already gone out along.
fn outward(
    wheel: &Wheel,
    arms: &[P2; 4],
    line: &Line,
    old: Option<f32>,
    grid: &Grid,
    taken: &mut Vec<(usize, i32)>,
) -> Option<Line> {
    let heart = wheel.heart;
    let (a, x) = {
        let mut last = None;
        for k in 1..line.points.len() {
            let (p, q) = (line.points[k - 1], line.points[k]);
            let (dp, dq) = (within_ring(heart, &wheel.ring, p), within_ring(heart, &wheel.ring, q));
            if dp >= 0.0 && dq < 0.0 {
                let t = dp / (dp - dq);
                last = Some((line.lengths[k - 1] + t * (line.lengths[k] - line.lengths[k - 1]), lerp(p, q, t)));
            }
            if length(sub(q, heart)) > 2.0 * radius_at(&wheel.ring, angle_of(heart, q)) + 1.0 {
                break;
            }
        }
        last?
    };
    let out = unit(sub(x, heart));
    let arm = arms.iter().copied().max_by(|p, q| dot(*p, out).total_cmp(&dot(*q, out)))?;
    let along = arm[1].atan2(arm[0]);
    if wheel.thin(along) {
        return gridded(heart, &wheel.ring, arms, line);
    }
    // Out of the core by its own gate on the arm's line (on the core's middle, as its cardo and decumanus ran).
    let core = wheel.core_r(along);
    let gate = add(heart, mul(arm, core));
    let room = length(sub(x, gate));
    if room < 0.25 || dot(sub(x, gate), arm) < 0.0 {
        return gridded(heart, &wheel.ring, arms, line);
    }
    let steps = (core / 0.08).ceil() as usize;
    let mut points: Vec<P2> = (0..steps).map(|s| add(heart, mul(arm, core * s as f32 / steps as f32))).collect();
    if let Some(o) = old {
        let r_old = |p: P2| o * radius_at(&wheel.shape, angle_of(heart, p));
        // Its lane across the grid: the grid's rows run along its axis, its columns across.
        let index = arms.iter().position(|a| dot(*a, arm) > 0.99).unwrap_or(0);
        let along_axis = index % 2 == 0;
        let lat = if along_axis { turn(grid.axis) } else { grid.axis };
        let list = if along_axis { &grid.rows } else { &grid.cols };
        let lanes: Vec<f32> = list.windows(2).map(|w| 0.5 * (w[0].1 + w[1].0)).collect();
        let g = add(heart, mul(unit(sub(x, heart)), r_old(x)));
        let vg = dot(sub(g, heart), lat);
        let mut by_near: Vec<f32> = lanes.iter().copied().filter(|l| (l - vg).abs() < 0.35).collect();
        by_near.sort_by(|a, b| (a - vg).abs().total_cmp(&(b - vg).abs()));
        let key = |l: f32| (index, (l * 1000.0).round() as i32);
        if let Some(v) = by_near.iter().copied().find(|l| !taken.contains(&key(*l))).or(by_near.first().copied()) {
            // Along the street round the core to the lane, then out along it to the old walls' line.
            let turn_at = add(gate, mul(lat, v));
            let mut old_gate = None;
            let mut t = 0.0;
            while t < 3.0 {
                let p = add(turn_at, mul(arm, t));
                if length(sub(p, heart)) >= r_old(p) {
                    old_gate = Some(p);
                    break;
                }
                t += 0.02;
            }
            if let Some(og) = old_gate
                && within_ring(heart, &wheel.ring, og) > 0.25
                && dot(sub(x, og), arm) > 0.1
            {
                taken.push(key(v));
                let sideways = (v.abs() / 0.06).ceil().max(1.0) as usize;
                points.extend((0..sideways).map(|s| lerp(gate, turn_at, s as f32 / sideways as f32)));
                let out_steps = (t / 0.06).ceil().max(1.0) as usize;
                points.extend((0..out_steps).map(|s| lerp(turn_at, og, s as f32 / out_steps as f32)));
                // From the old gate on to the new, nearly straight, setting out the way it came.
                let room = length(sub(x, og));
                let control = add(og, mul(unit(add(arm, unit(sub(x, og)))), 0.3 * room));
                let steps = (room / 0.06).ceil().max(3.0) as usize;
                points.extend((0..=steps).map(|s| {
                    let t = s as f32 / steps as f32;
                    add(add(mul(og, (1.0 - t) * (1.0 - t)), mul(control, 2.0 * t * (1.0 - t))), mul(x, t * t))
                }));
                let k = line.lengths.partition_point(|l| *l <= a);
                points.extend(line.points[k..].iter().copied());
                return Some(Line::new(points));
            }
        }
    }
    // Leaving the old gate along the arm, then bending toward the new gate: a curve drawn by its two ends and a
    // point a third of the way out along the arm.
    let control = add(gate, mul(arm, 0.35 * room * dot(unit(sub(x, gate)), arm).max(0.3)));
    let steps = (room / 0.06).ceil().max(3.0) as usize;
    points.extend((0..=steps).map(|s| {
        let t = s as f32 / steps as f32;
        add(add(mul(gate, (1.0 - t) * (1.0 - t)), mul(control, 2.0 * t * (1.0 - t))), mul(x, t * t))
    }));
    let k = line.lengths.partition_point(|l| *l <= a);
    points.extend(line.points[k..].iter().copied());
    Some(Line::new(points))
}

/// A stretch of ground along a street, `t0` to `t1` off its middle on its `hand` side, from `s0` to `s1` along it:
/// its four corners, the first side on the street.
fn beside(line: &Line, hand: f32, (s0, s1): (f32, f32), (t0, t1): (f32, f32)) -> [P2; 4] {
    let at = |s: f32, t: f32| {
        let (p, u) = line.at(s);
        add(p, mul(turn(u), hand * t))
    };
    [at(s0, t0), at(s1, t0), at(s1, t1), at(s0, t1)]
}

/// Whether a block is a fair four-sided one: turning the same way at every corner, none sharper than some 50 degrees
/// (a street that turns hard, or a bridge's squared approach, would twist a strip laid along it).
fn sane(q: &[P2; 4]) -> bool {
    let turns: Vec<f32> = (0..4)
        .map(|k| {
            let (a, b, c) = (q[(k + 3) % 4], q[k], q[(k + 1) % 4]);
            let (u, v) = (sub(b, a), sub(c, b));
            u[0] * v[1] - u[1] * v[0]
        })
        .collect();
    let same = turns.iter().all(|t| *t > 0.0) || turns.iter().all(|t| *t < 0.0);
    same && (0..4).all(|k| {
        let (u, v) = (unit(sub(q[(k + 1) % 4], q[k])), unit(sub(q[(k + 3) % 4], q[k])));
        dot(u, v).abs() < 0.65
    })
}

/// The blocks a town lays along its streets beyond its Roman core, as Florence's quarters grew between the borghi
/// out to its gates (the Catena view, Bonsignori's plan of 1584: the blocks long along the streets out, their lanes
/// behind and parallel to them, few cross-streets): along each of `streets` (its line and half width), on both hands,
/// two strips of blocks one behind the other (what lies further back is laid on the core's grid, as the ground
/// between the borghi was filled), each a block's depth with a lane between, cut by a cross lane every so often
/// (never at the same place in the next strip); the first strip of every street before the second of any, so each
/// street has its houses before the ground between them is shared out. Each block as much of it as `free` holds
/// (`fitted`), what it takes claimed in `taken`. Its blocks, and for each how many strips back from its street it is.
fn strips(
    streets: &[(Line, f32)],
    taken: &mut Taken,
    free: &dyn Fn(P2) -> bool,
    rng: &mut Rng,
    fine: bool,
) -> Vec<([P2; 4], usize)> {
    // (A town laid out as it stood, its streets as close as they ran, four shallower strips: each a double row of
    // houses, so that the ground between its streets is filled from them, along them.)
    let strips_count = if fine { 4 } else { 2 };
    let open = |taken: &Taken, p: P2| taken.index(p).is_some_and(|k| !taken.cells[k]) && free(p);
    // Each street's hands: how far out its next strip starts.
    let mut from: Vec<[f32; 2]> = streets.iter().map(|(_, half)| [*half + 0.004, *half + 0.004]).collect();
    let mut out = Vec::new();
    for strip in 0..strips_count {
        for (i, (line, _)) in streets.iter().enumerate() {
            let long = line.length();
            if long < 0.2 * BLOCKS {
                continue;
            }
            for (h, hand) in [-1.0f32, 1.0].into_iter().enumerate() {
                let t0 = from[i][h];
                // Two rows of houses back to back, or round a little yard.
                let deep = if fine {
                    rng.range(0.22, 0.3)
                } else if strip == 0 {
                    rng.range(0.3, 0.4)
                } else {
                    rng.range(0.32, 0.46)
                } * BLOCKS;
                let t1 = t0 + deep;
                from[i][h] = t1 + 2.0 * LANE * rng.range(0.8, 1.1);
                let mut s = rng.range(0.0, 0.3) * BLOCKS;
                while s < long - 0.15 * BLOCKS {
                    let l = rng.range(0.7, 1.3) * BLOCKS;
                    let s1 = (s + l).min(long);
                    let quad = beside(line, hand, (s, s1), (t0, t1));
                    let fits = |p: P2| open(taken, p);
                    for q in fitted_by(&quad, &fits, if fine { 0.024 } else { 0.012 }).into_iter().filter(sane) {
                        taken.claim(&grown(&q, LANE));
                        out.push((q, strip));
                    }
                    s = s1 + 2.0 * LANE * rng.range(0.7, 1.0);
                }
            }
        }
    }
    out
}

/// The parts of a block `quad` (its first side along it, its second across) where `ok` holds across it, each no
/// shorter than a few houses; where none is, a single row of houses on either long side of it, as by the walls
/// or the river.
fn fitted(quad: &[P2; 4], ok: &dyn Fn(P2) -> bool) -> Vec<[P2; 4]> {
    fitted_by(quad, ok, 0.012)
}

/// The same, read every `step` along it.
fn fitted_by(quad: &[P2; 4], ok: &dyn Fn(P2) -> bool, step: f32) -> Vec<[P2; 4]> {
    let at = |a: f32, b: f32| lerp(lerp(quad[0], quad[1], a), lerp(quad[3], quad[2], a), b);
    let long = length(sub(quad[1], quad[0])).max(length(sub(quad[2], quad[3])));
    let wide = length(sub(quad[3], quad[0])).max(length(sub(quad[2], quad[1])));
    if long < 0.2 * BLOCKS || wide < 0.05 * BLOCKS {
        return Vec::new();
    }
    let runs = |(b0, b1): (f32, f32)| -> Vec<[P2; 4]> {
        let edge = (0.01 * BLOCKS / wide).min(0.25 * (b1 - b0));
        let fits = |a: f32| [b0 + edge, 0.5 * (b0 + b1), b1 - edge].iter().all(|b| ok(at(a, *b)));
        let steps = (long / step).round().max(1.0) as usize;
        let mut out = Vec::new();
        let mut run: Option<usize> = None;
        for k in 0..=steps + 1 {
            if k <= steps && fits(k as f32 / steps as f32) {
                run.get_or_insert(k);
            } else if let Some(from) = run.take() {
                let (a0, a1) = (from as f32 / steps as f32, (k - 1) as f32 / steps as f32);
                if (a1 - a0) * long >= 0.2 * BLOCKS {
                    out.push([at(a0, b0), at(a1, b0), at(a1, b1), at(a0, b1)]);
                }
            }
        }
        out
    };
    let whole = runs((0.0, 1.0));
    if !whole.is_empty() || wide < 0.26 * BLOCKS {
        return whole;
    }
    let row = 0.12 * BLOCKS / wide;
    [(0.0, row), (1.0 - row, 1.0)].into_iter().flat_map(runs).collect()
}

/// A main road of the town: its way out from its heart (on along the network's road), how far of it the town draws,
/// and the town it leads to.
struct Main {
    line: Line,
    own: f32,
    other: Option<Neighbor>,
    /// Its rank (`MAESTRA`, `STRADA`; `VICINALE` for a road of the town's own), and where it leaves the town's
    /// circle for the network's road (none for a road of its own).
    rank: u8,
    leaves: Option<P2>,
}

/// A precinct of one of the town's great buildings: what it holds, its own frame (its front on its street at `t` 0)
/// and its ground in it, at the town's own measure (it is drawn GRAND about `at`, the middle of its front); and its
/// outline as drawn.
struct Precinct {
    kind: Kind,
    at: P2,
    frame: Frame,
    block: Block,
    outline: [P2; 4],
}

impl Precinct {
    /// `wide` and `deep` as drawn.
    fn new(kind: Kind, at: P2, facing: P2, (wide, deep): (f32, f32)) -> Self {
        let scale = if kind == Kind::Friary { CONVENT_ACROSS } else { GRAND };
        let way = mul(turn(facing), -1.0);
        let frame = Frame::straight(at, way, 0.0, 2.0);
        let (wide, deep) = (wide / scale, deep / scale);
        let block = Block { s0: -wide / 2.0, s1: wide / 2.0, t0: 0.0, t1: deep };
        let outline = [
            frame.at(-wide / 2.0, 0.0),
            frame.at(wide / 2.0, 0.0),
            frame.at(wide / 2.0, deep),
            frame.at(-wide / 2.0, deep),
        ]
        .map(|p| add(at, mul(sub(p, at), scale)));
        Self { kind, at, frame, block, outline }
    }
}

/// A block between the town's streets, and how near the heart it lies (1 there, 0 at the walls).
struct Plot {
    quad: [P2; 4],
    heart: f32,
}

/// A small town's houses along its streets, as such towns grew (along their road, from their piazza on it): its
/// parish church facing its piazza; houses round the piazza and wall to wall along each main street from it out to
/// the gates, thinning toward the walls, each with its garden behind; the lane behind the gardens with a row of its
/// own, sparser; lanes cut back between the houses. It gives back its lanes.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn street_town(
    fabric: &Fabric,
    (standing, near, soil, rng): (&mut Geometry, &mut Geometry, &mut Geometry, &mut Rng),
    (heart, extent, walls): (P2, f32, &[f32]),
    (square, squares, streets): (&[P2], &[Vec<P2>], &[Vec<P2>]),
    mains: &[Main],
    precincts: &[Precinct],
    outside: &dyn Fn(P2) -> f32,
    (is_town, is_walled, built): (bool, bool, f32),
    (spine, towers): (Option<&Line>, Option<usize>),
) -> (Vec<Vec<P2>>, Taken) {
    let mut taken = Taken::fine(heart, extent, TAKEN);
    taken.claim(square);
    for s in squares {
        taken.claim(s);
    }
    for s in streets {
        taken.claim_line(s, MAIN);
    }
    for p in precincts {
        taken.claim(&grown(&p.outline, 0.03));
    }
    let fits = |p: P2| outside(p) < -0.05 && fabric.dry(p) && fabric.keep_off.iter().all(|o| !within(o, p));
    // How far out toward the walls (0 at the heart, 1 at the walls).
    let out_by = |p: P2| (length(sub(p, heart)) / radius_at(walls, angle_of(heart, p)).max(0.2)).min(1.0);
    let edge = Line::new(square.iter().chain(square.first()).copied().collect());
    let outward = |a: f32| {
        let (p, u) = edge.at(a);
        if within(square, add(p, mul(turn(u), 0.02))) { mul(turn(u), -1.0) } else { turn(u) }
    };
    // The parish church on the piazza, its front to it, where a street does not come in.
    for k in 0..24 {
        let a = edge.length() * (k as f32 + 0.5) / 24.0;
        let (p, u) = edge.at(a);
        let n = outward(a);
        let u = if dot(turn(u), n) > 0.0 { u } else { mul(u, -1.0) };
        let quad = framed(add(p, mul(n, 0.012 * FINE)), u, n, (-0.11 * CHURCH, 0.11 * CHURCH), (0.0, 0.44 * CHURCH));
        let plot = Plot { quad, heart: 0.9 };
        if quad.iter().all(|c| fits(*c)) && taken.free(&quad) && fabric.church(standing, soil, &plot, rng) {
            taken.claim(&quad);
            break;
        }
    }
    // Its noble towers where the evidence counts them (`landmarks-1490.json`: Sansepolcro's twenty, Albenga's ten),
    // slender among its houses about its piazza and along its main streets, kept in `standing` so they read in
    // silhouette from afar; none where it counts none. (A terra murata laid along its spine has them there: below.)
    let along_spine = spine.is_some() && is_town && is_walled;
    if let Some(want_towers) = towers.filter(|_| !along_spine) {
        let lines: Vec<Line> = streets.iter().filter(|l| l.len() >= 2).map(|l| Line::new(l.clone())).collect();
        let mut towers_placed = 0;
        for attempt in 0..40 * want_towers {
            if towers_placed >= want_towers {
                break;
            }
            let side = rng.range(0.085, 0.115) * FINE;
            let (at, u, n) = if attempt < 24 || lines.is_empty() {
                let a = edge.length() * ((attempt as f32 * 0.37 + 0.13) % 1.0);
                let (p, u) = edge.at(a);
                let n = outward(a);
                (add(p, mul(n, rng.range(0.03, 0.18) * FINE + 0.5 * side)), u, n)
            } else {
                let line = &lines[((rng.unit() * lines.len() as f32) as usize).min(lines.len() - 1)];
                let (p, u) = line.at(line.length() * rng.range(0.04, 0.96));
                let n = mul(turn(u), if rng.chance(0.5) { 1.0 } else { -1.0 });
                (add(p, mul(n, MAIN + rng.range(0.01, 0.1) * FINE + 0.5 * side)), u, n)
            };
            let quad = framed(at, u, n, (-0.5 * side, 0.5 * side), (-0.5 * side, 0.5 * side));
            if quad.iter().all(|c| fits(*c)) && taken.free(&grown(&quad, 0.02 * FINE)) {
                taken.claim(&quad);
                let c = middle(&quad);
                let tall_outline = quad.map(|q| add(c, mul(sub(q, c), 1.0 / FINE)));
                let from = standing.mark();
                standing.tower(
                    &tall_outline,
                    rng.range(0.36, 0.55),
                    shade(fabric.stuff.stone, rng.range(0.86, 1.06)),
                    None,
                );
                standing.shrink(from, c, FINE, true);
                towers_placed += 1;
            }
        }
    }
    // A terra murata packed to its walls (the user's hard rule: no empty ground within them): besides its main street,
    // streets along it a row of houses back to back apart (as the contour runs, on a hill: San Gimignano's Via del
    // Castello and Via Quercecchio, Montepulciano's Via di Gracciano and Via del Poggiolo), and lanes and steps
    // across them between, each on its own (never in line across the main street), out to the walls. Laid before any
    // house, so the houses keep off them.
    let murata = spine.filter(|_| is_town && is_walled);
    // An open market town: its main street wall to wall about its piazza, thinning toward its ends; a lane behind
    // the gardens on each hand with its own row, and a few ways through between; its fields up to the gardens.
    let open_town = spine.filter(|_| is_town && !is_walled);
    let mut rows: Vec<Line> = Vec::new();
    let mut steps: Vec<Line> = Vec::new();
    if let Some(spine) = open_town {
        for hand in [-1.0f32, 1.0] {
            let off = rng.range(0.15, 0.19);
            let mut pieces: Vec<Vec<P2>> = vec![Vec::new()];
            let mut a = 0.0;
            while a <= spine.length() {
                let (p, u) = spine.at(a);
                let o = off + 0.05 * (smooth2(a * 1.8, hand * 5.0, rng.0 ^ 0x44) - 0.5);
                let q = add(p, mul(turn(u), hand * o));
                let r = 0.012 * FINE;
                let clear = fits(q)
                    && out_by(q) < 0.8
                    && taken.free(&[add(q, [-r, -r]), add(q, [r, -r]), add(q, [r, r]), add(q, [-r, r])]);
                if clear {
                    if let Some(piece) = pieces.last_mut() {
                        piece.push(q);
                    }
                } else if pieces.last().is_some_and(|piece| !piece.is_empty()) {
                    pieces.push(Vec::new());
                }
                a += 0.025;
            }
            for piece in pieces.into_iter().filter(|piece| piece.len() >= 4) {
                // A way through from the main street to it now and then.
                let line = Line::new(piece);
                let mut b = rng.range(0.05, 0.2);
                while b < line.length() {
                    let (q, _) = line.at(b);
                    let (on, _) = spine.at(spine.along(q));
                    let way = vec![add(on, mul(unit(sub(q, on)), MAIN + 0.004)), q];
                    taken.claim_line(&way, 0.012 * FINE);
                    steps.push(Line::new(way));
                    b += rng.range(0.22, 0.38);
                }
                taken.claim_line(&line.points, 0.014 * FINE);
                rows.push(line);
            }
        }
    }
    // Where history counts its noble towers (San Gimignano's, along Via San Giovanni and Via San Matteo and about
    // its two piazzas), they rise among its houses by the main street, tall and slender.
    if let (Some(spine), Some(count)) = (murata, towers) {
        let mut placed = 0;
        for _ in 0..40 * count {
            if placed >= count {
                break;
            }
            let a = spine.length() * (0.08 + 0.84 * rng.unit());
            let (p, u) = spine.at(a);
            let n = mul(turn(u), if rng.chance(0.5) { 1.0 } else { -1.0 });
            let side = rng.range(0.085, 0.115) * FINE;
            let at = add(p, mul(n, MAIN + rng.range(0.01, 0.1) * FINE + 0.5 * side));
            let quad = framed(at, u, n, (-0.5 * side, 0.5 * side), (-0.5 * side, 0.5 * side));
            if quad.iter().all(|c| fits(*c)) && taken.free(&grown(&quad, 0.02 * FINE)) {
                taken.claim(&quad);
                let c = middle(&quad);
                let tall_outline = quad.map(|q| add(c, mul(sub(q, c), 1.0 / FINE)));
                let from = standing.mark();
                standing.tower(
                    &tall_outline,
                    rng.range(0.42, 0.62),
                    shade(fabric.stuff.stone, rng.range(0.86, 1.06)),
                    None,
                );
                standing.shrink(from, c, FINE, true);
                placed += 1;
            }
        }
    }
    if let Some(spine) = murata {
        let seed = rng.0;
        let clear = |taken: &Taken, q: P2| {
            let r = 0.012 * FINE;
            fits(q) && taken.free(&[add(q, [-r, -r]), add(q, [r, -r]), add(q, [r, r]), add(q, [-r, r])])
        };
        for hand in [-1.0f32, 1.0] {
            let mut off = 0.0;
            for row in 0..10 {
                off += rng.range(0.12, 0.17);
                let wob = row as f32 * 7.3 + hand;
                let mut pieces: Vec<Vec<P2>> = vec![Vec::new()];
                let mut a = rng.range(0.0, 0.1);
                while a <= spine.length() {
                    let (p, u) = spine.at(a);
                    let o = off + 0.07 * (smooth2(a * 1.6, wob, seed ^ 0x40) - 0.5);
                    let q = add(p, mul(turn(u), hand * o));
                    // A street now and then ends, and another takes up a way on (no row runs the town's length).
                    if rng.chance(0.03) {
                        if pieces.last().is_some_and(|piece| !piece.is_empty()) {
                            pieces.push(Vec::new());
                        }
                        a += rng.range(0.06, 0.18);
                        continue;
                    }
                    if clear(&taken, q) {
                        if let Some(piece) = pieces.last_mut() {
                            piece.push(q);
                        }
                    } else if pieces.last().is_some_and(|piece| !piece.is_empty()) {
                        pieces.push(Vec::new());
                    }
                    a += 0.025;
                }
                for piece in pieces.into_iter().filter(|piece| piece.len() >= 4) {
                    taken.claim_line(&piece, 0.014 * FINE);
                    rows.push(Line::new(piece));
                }
            }
            let mut a = rng.range(0.04, 0.16);
            while a < spine.length() - 0.04 {
                let (p, u) = spine.at(a);
                let lean = rng.range(-0.2, 0.2);
                let d = add(mul(turn(u), hand), mul(u, lean));
                let mut lane: Vec<P2> = Vec::new();
                let mut r = MAIN + 0.004;
                while r < 1.6 {
                    let bend = 0.02 * (smooth2(r * 4.0, a * 3.0, seed ^ 0x41) - 0.5);
                    let q = add(add(p, mul(d, r)), mul(u, bend));
                    if !fits(q) {
                        break;
                    }
                    lane.push(q);
                    r += 0.025;
                }
                if lane.len() >= 3 {
                    taken.claim_line(&lane, 0.012 * FINE);
                    steps.push(Line::new(lane));
                }
                a += rng.range(0.16, 0.3);
            }
        }
    }
    // Small towns of `places.bin` write individual houses to `near` and merged wall-to-wall runs to `fabric.far`
    // (same LOD as the larger inland towns); existing small seats keep their approved path unchanged.
    let (houses_out, far_opt): (&mut Geometry, Option<&std::cell::RefCell<Geometry>>) =
        if is_town { (near, Some(&fabric.far)) } else { (standing, None) };
    // Round the piazza.
    let hand = if dot(turn(edge.at(0.0).1), outward(0.0)) > 0.0 { 1.0 } else { -1.0 };
    let round = Street {
        hand,
        from: 0.0,
        to: edge.length(),
        setback: 0.014 * FINE,
        plot: 0.1 * FINE,
        lanes: false,
        fine: FINE,
    };
    frontage_lod(houses_out, far_opt, soil, &mut taken, rng, &edge, round, &|_| 0.99, &fits);
    // Along the main streets from the piazza to the gates, both hands, and behind.
    let mut lanes: Vec<Vec<P2>> = Vec::new();
    let mut behind: Vec<(Line, f32, f32, usize, usize)> = Vec::new();
    let plot_main = if is_town && is_walled { 0.10 * FINE } else { 0.16 * FINE };
    let rows_behind: usize = if murata.is_some() || open_town.is_some() {
        0
    } else if is_town {
        if is_walled { 4 } else { 2 }
    } else {
        1
    };
    for (k, m) in mains.iter().enumerate() {
        let mut last = 0.0;
        let mut a = 0.0;
        while a < m.line.length().min(m.own + 1.0) {
            if outside(m.line.at(a).0) < 0.0 {
                last = a;
            }
            a += 0.03;
        }
        let dense = |a: f32| {
            let out = out_by(m.line.at(a).0);
            match (is_town, is_walled) {
                (true, true) => 1.0 - 0.1 * out.powf(1.6),
                // An open town's main street wall to wall about its piazza, thinning only toward its ends.
                (true, false) => 1.0 - 0.6 * out.powf(3.0),
                _ => 1.0 - 0.3 * out.powf(1.6),
            }
        };
        for hand in [-1.0, 1.0] {
            let street = Street {
                hand,
                from: 0.02,
                to: last - 0.12 * WALLED,
                setback: MAIN + 0.006 * FINE,
                plot: plot_main,
                lanes: true,
                fine: FINE,
            };
            lanes.extend(
                frontage_lod(houses_out, far_opt, soil, &mut taken, rng, &m.line, street, &dense, &fits)
                    .iter()
                    .map(|l| l.to_vec()),
            );
            for tier in 0..rows_behind {
                let offset = street.setback + 0.13 * FINE + street.plot + tier as f32 * (0.28 * FINE);
                for lane in back_lanes(&m.line, street, offset, &dense, &fits) {
                    let start = m.line.along(lane[0]);
                    behind.push((Line::new(lane), hand, start, k, tier));
                }
            }
        }
    }
    for (lane, _, _, _, _) in &behind {
        taken.claim_line(&lane.points, 0.016 * FINE);
        lanes.push(lane.points.clone());
    }
    for (lane, hand, start, k, tier) in &behind {
        let main = &mains[*k];
        let tier_fade = if is_town {
            if is_walled { (1.0 - 0.05 * *tier as f32).max(0.8) } else { (0.85 - 0.25 * *tier as f32).max(0.4) }
        } else {
            0.8
        };
        let dense = |a: f32| {
            let out = out_by(main.line.at(start + a).0);
            match (is_town, is_walled) {
                (true, true) => tier_fade * (1.0 - 0.12 * out.powf(1.5)),
                (true, false) => tier_fade * (1.0 - 0.35 * out.powf(1.5)),
                // A seat's, as approved.
                _ => 0.8 * (1.0 - 0.3 * out.powf(1.6)),
            }
        };
        let street = Street {
            hand: *hand,
            from: 0.0,
            to: lane.length(),
            setback: if is_town { 0.026 * FINE } else { 0.03 * FINE },
            plot: if is_town && is_walled { 0.09 * FINE } else { 0.12 * FINE },
            lanes: false,
            fine: FINE,
        };
        frontage_lod(houses_out, far_opt, soil, &mut taken, rng, lane, street, &dense, &fits);
        // Inside a walled small town, fill the inner side of deeper parallel lanes too so the core reads as a
        // tight-knit medieval cluster of houses and gardens rather than thin spokes with empty wedges.
        if is_town && is_walled && *tier >= 1 {
            let inner_street = Street { hand: -*hand, plot: 0.07 * FINE, ..street };
            frontage_lod(houses_out, far_opt, soil, &mut taken, rng, lane, inner_street, &dense, &fits);
        }
    }
    // The terra murata's rows and steps built up on both hands, wall to wall; then whatever ground is still left within
    // the walls built over with houses each square to the street nearest it, a garden among them now and then (the
    // gardens were pockets: Bonsignori's and the Catena's towns are roofs to their walls).
    if open_town.is_some() {
        for row in &rows {
            for hand in [-1.0, 1.0] {
                let s = Street {
                    hand,
                    from: 0.0,
                    to: row.length(),
                    setback: 0.024 * FINE,
                    plot: 0.1 * FINE,
                    lanes: false,
                    fine: FINE,
                };
                let dense = |a: f32| 0.92 - 0.35 * out_by(row.at(a).0).powi(3);
                frontage_lod(houses_out, far_opt, soil, &mut taken, rng, row, s, &dense, &fits);
            }
        }
        lanes.extend(rows.iter().chain(&steps).map(|l| l.points.clone()));
    }
    if let Some(spine) = murata {
        let street = |hand: f32, to: f32, setback: f32| Street {
            hand,
            from: 0.0,
            to,
            setback,
            plot: 0.05 * FINE,
            lanes: false,
            fine: FINE,
        };
        for row in rows.iter().chain(&steps) {
            for hand in [-1.0, 1.0] {
                let s = street(hand, row.length(), 0.024 * FINE);
                frontage_lod(houses_out, far_opt, soil, &mut taken, rng, row, s, &|_| 0.97, &fits);
            }
        }
        let mut lines: Vec<Vec<P2>> = vec![spine.points.clone()];
        lines.extend(rows.iter().chain(&steps).map(|l| l.points.clone()));
        lines.extend(mains.iter().map(|m| m.line.points.clone()));
        let reach = walls.iter().copied().fold(0.0, f32::max) + 0.05;
        let fallback = |p: P2| spine.at(spine.along(p)).1;
        fill_within((houses_out, far_opt, soil, &mut taken, rng), (heart, reach), &lines, &fallback, &fits, 0.88);
        lanes.extend(rows.iter().chain(&steps).map(|l| l.points.clone()));
    }
    // A small seat within its walls likewise (no bare ground inside them): what its streets leave built over with
    // houses as full as its walls were in 1490 (`sizes`: Volterra's 115 people a hectare, Gubbio's 69), the rest its
    // orti and orchards (Gubbio's, Assisi's, Aosta's walls stood round far more than they filled).
    if !is_town && is_walled {
        let mut lines: Vec<Vec<P2>> = mains.iter().map(|m| m.line.points.clone()).collect();
        lines.extend(lanes.iter().cloned());
        let reach = walls.iter().copied().fold(0.0, f32::max) + 0.05;
        let axis = mains.first().map_or([1.0, 0.0], |m| m.line.at(0.0).1);
        let fallback = |_: P2| axis;
        fill_within(
            (houses_out, far_opt, soil, &mut taken, rng),
            (heart, reach),
            &lines,
            &fallback,
            &fits,
            0.9 * built,
        );
    }
    // Within a terra murata the gardens were pockets behind the houses, a fruit tree now and then, not an orchard:
    // one garden tree in twelve kept inside the walls; in an open town's gardens one in four.
    if is_town {
        let one_in = if is_walled { 12 } else { 4 };
        houses_out.trees.retain(|t| {
            let inside = out_by(t.at) < 0.97;
            !inside || mix(t.at[0].to_bits() ^ t.at[1].to_bits().rotate_left(13)).is_multiple_of(one_in)
        });
    }
    (lanes, taken)
}

/// Builds over whatever ground is still free within a small town's walls (`fits`, about `heart` out to `reach`):
/// a house square to the way nearest it (`lines`, else `fallback`) where `share` of them stood, else its kitchen
/// garden's beds, an orchard's tree now and then (the gardens were pockets: Bonsignori's and the Catena's towns are
/// roofs to their walls).
#[allow(clippy::type_complexity)]
fn fill_within(
    (houses_out, far_opt, soil, taken, rng): (
        &mut Geometry,
        Option<&std::cell::RefCell<Geometry>>,
        &mut Geometry,
        &mut Taken,
        &mut Rng,
    ),
    (heart, reach): (P2, f32),
    lines: &[Vec<P2>],
    fallback: &dyn Fn(P2) -> P2,
    fits: &dyn Fn(P2) -> bool,
    share: f32,
) {
    let near_lines = Near::new(lines);
    let step = 0.02;
    let seed = rng.0;
    let mut y = -reach;
    while y < reach {
        let mut x = -reach;
        while x < reach {
            let jitter = [
                hash((x * 997.0) as i32, (y * 991.0) as i32, seed),
                hash((y * 983.0) as i32, (x * 977.0) as i32, seed ^ 1),
            ];
            let p = add(heart, [x + step * (jitter[0] - 0.5), y + step * (jitter[1] - 0.5)]);
            x += step;
            if !fits(p) {
                continue;
            }
            let way = near_lines.way(p).unwrap_or_else(|| fallback(p));
            let n = turn(way);
            let back = if near_lines.away(add(p, mul(n, 0.01))) > near_lines.away(add(p, mul(n, -0.01))) {
                n
            } else {
                mul(n, -1.0)
            };
            for (w, d) in [(0.09, 0.1), (0.07, 0.085), (0.055, 0.07)] {
                let (w, d) = (w * FINE * rng.range(0.85, 1.1), d * FINE * rng.range(0.85, 1.1));
                let quad = framed(p, way, back, (-0.5 * w, 0.5 * w), (-0.5 * d, 0.5 * d));
                if !(quad.iter().all(|c| fits(*c)) && taken.free(&quad)) {
                    continue;
                }
                taken.claim(&quad);
                if rng.chance(share) {
                    let storeys = rng.pick(&[1.0, 2.0, 2.0, 3.0]);
                    let (tall, wall, tiles) = cottage_by(houses_out, FINE, &quad, storeys, false, rng);
                    #[cfg(test)]
                    TOWN_HOUSES.with(|h| h.set(h.get() + 1));
                    if let Some(far) = far_opt {
                        let mut far = far.borrow_mut();
                        let mark = far.mark();
                        far.hall_by(FINE, &quad, tall, wall, PLASTER, STOREY, tiles, false);
                        far.one_by_one(mark.0);
                    }
                } else {
                    let (kind, crop) = rng.pick(&[(SOWN, (0.31, 0.39, 0.2)), (MEADOW, (0.33, 0.4, 0.25))]);
                    beds(soil, &quad, way[1].atan2(way[0]), shade(rgb_of(crop), rng.range(0.9, 1.08)), kind, rng);
                    // (An orchard's tree among the beds where the walls held more garden than houses.)
                    if share < 0.6 && rng.chance(0.25) {
                        let kind = rng.pick(&[TREE_WALNUT, TREE_OLIVE, TREE_SHRUB]);
                        houses_out.tree(middle(&quad), rng.range(0.55, 0.8) * TREE_FINE, kind, rng.unit());
                    }
                }
                break;
            }
        }
        y += step;
    }
}

/// What the houses of a town are built with and where they stand.
struct Fabric<'a, 'g> {
    ground: &'a Ground<'g>,
    land: &'a Land<'a>,
    stuff: Stuff,
    /// The main streets inside the walls, whose houses stand over porticoes.
    mains: Vec<Vec<P2>>,
    /// The precincts of its great buildings, which its houses keep off.
    keep_off: Vec<[P2; 4]>,
    /// Its houses as drawn from further off (`City::far`): each run of them along a street one long house.
    far: std::cell::RefCell<Geometry>,
    /// Whether its river runs between embankments, its houses right behind them (`Ground::buildable_embanked`).
    embanked: bool,
    /// How far off the sea its houses keep (a port laid from its survey: up to its quay).
    waterfront: f32,
    /// The share of its houses at its heart that rise as nobles' towers, and how many more may rise: as many as its
    /// evidence counts (`landmarks-1490.json`'s `nobleTowers`: Pavia's some 65, Bologna's two dozen, Lucca's), spread
    /// over its heart's houses; a small town's are its own (`street_town`); a seat the evidence gives no count keeps
    /// the share its region had (P-62: still to be researched).
    towers: std::cell::Cell<(f32, usize)>,
}

/// What a lot was built with: nothing, a house still to draw (`Hall`), or a noble's tower.
enum Built {
    Nothing,
    Hall(Hall),
    Tower,
}

/// A house planned, to draw when its neighbours are known (`Hall::draw`): its outline at the town's own measure about
/// its middle, its height (at that measure), plaster, front's stuff and tiles, and whether hipped.
struct Hall {
    outline: [P2; 4],
    middle: P2,
    tall: f32,
    plaster: Rgb,
    material: f32,
    tiles: Rgb,
    hipped: bool,
}

impl Hall {
    /// Drawn FINE, its side walls left out where a neighbour as tall stands wall to wall with it (`left` beside its
    /// first corner, `right` beside its second): of a town's thousands of houses, faces no one sees.
    fn draw(&self, out: &mut Geometry, (left, right): (bool, bool)) {
        let from = out.mark();
        #[cfg(test)]
        TOWN_HOUSES.with(|h| h.set(h.get() + 1));
        let hidden = [false, right, false, left];
        out.hall_but(&self.outline, self.tall, self.plaster, self.material, STOREY, self.tiles, self.hipped, hidden);
        out.shrink(from, self.middle, FINE, true);
    }
}

impl Fabric<'_, '_> {
    fn dry(&self, p: P2) -> bool {
        if self.embanked {
            self.ground.buildable_embanked(self.land, p, self.waterfront)
        } else {
            self.ground.buildable(self.land, p, self.waterfront)
        }
    }

    /// Whether `outline` is clear of the great buildings' precincts.
    fn free(&self, outline: &[P2]) -> bool {
        self.keep_off.iter().all(|o| !overlap(o, outline))
    }

    /// A house on `outline` (its first side on its street), as tall as the town is dense there (`heart`); a noble's
    /// tower now and then at the heart. It is built at the town's own measure and drawn FINE; a house is drawn by
    /// its row (`Hall::draw`), when its neighbours are known.
    fn house(&self, out: &mut Geometry, outline: &[P2; 4], heart: f32, rng: &mut Rng) -> Built {
        let probes =
            [outline[0], outline[1], outline[2], outline[3], middle(outline), lerp(outline[0], outline[1], 0.5)];
        if !probes.iter().all(|p| self.dry(*p)) || !self.free(outline) {
            return Built::Nothing;
        }
        HOUSES.with(|h| h.set(h.get() + 1));
        let front = lerp(outline[0], outline[1], 0.5);
        let on_main = self.mains.iter().any(|m| away(m, front) < MAIN + 0.03 * FINE);
        let c = middle(outline);
        let outline = &outline.map(|p| add(c, mul(sub(p, c), 1.0 / FINE)));
        let mut built = Geometry::default();
        let storeys = (1.4 + 3.8 * heart * rng.range(0.4, 1.0) + rng.range(0.0, 1.1)).round().max(1.0);
        let plaster = self.stuff.plaster(shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.05)));
        let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.78, 1.1));
        // A noble's tower among the houses at the heart, as many as the evidence counts (`Fabric::towers`).
        let (towers, left) = self.towers.get();
        if heart > 0.55 && rng.chance(towers) && left > 0 {
            self.towers.set((towers, left - 1));
            // (As they stood: Lucca's and San Gimignano's 30 to 55 metres high on squares of 6 to 9, at the one scale.)
            let side = length(sub(outline[1], outline[0])).min(length(sub(outline[3], outline[0]))).min(life(8.5));
            let (along, across) = (unit(sub(outline[1], outline[0])), unit(sub(outline[3], outline[0])));
            let square = [
                outline[0],
                add(outline[0], mul(along, side)),
                add(add(outline[0], mul(along, side)), mul(across, side)),
                add(outline[0], mul(across, side)),
            ];
            built.tower(&square, life(rng.range(32.0, 55.0)), shade(self.stuff.stone, rng.range(0.85, 1.05)), None);
            built.shrink((0, 0), c, FINE, true);
            // A tower stands out over the roofs from afar too.
            self.far.borrow_mut().append(built.clone());
            out.append(built);
            return Built::Tower;
        }
        let material = if on_main && heart > 0.3 { ARCADE } else { PLASTER };
        let tall = STOREY * storeys + rng.range(0.0, 0.015);
        let hipped = rng.chance(0.12);
        Built::Hall(Hall { outline: *outline, middle: c, tall, plaster, material, tiles, hipped })
    }

    /// A row of houses wall to wall on `row` (its front from its first corner to its second, its back from its
    /// fourth to its third), as many standing as `keep` says (a garden where one does not).
    fn terrace(&self, out: &mut Geometry, soil: &mut Geometry, row: &[P2; 4], heart: f32, keep: f32, rng: &mut Rng) {
        // Every house square to its street (the user, 20 November: houses cut askew by a block's slanting end
        // looked skewed): the row's lots run where both its front and its back do, each as deep as the row; what a
        // slanting end leaves over is a little open corner.
        let u = unit(sub(row[1], row[0]));
        let n = if dot(turn(u), sub(row[3], row[0])) > 0.0 { turn(u) } else { mul(turn(u), -1.0) };
        let deep = dot(sub(row[3], row[0]), n).min(dot(sub(row[2], row[0]), n));
        let first = dot(sub(row[3], row[0]), u).max(0.0);
        let last = dot(sub(row[2], row[0]), u).min(length(sub(row[1], row[0])));
        if deep < 0.05 * FINE {
            return;
        }
        let long = last - first;
        let mut f = 0.0;
        // The run of houses wall to wall so far (from, to, their heights summed, how many, the first's plaster and
        // the middle one's tiles), drawn from afar as one.
        let mut run: Option<(f32, f32, f32, f32, Rgb, Rgb)> = None;
        let flush = |run: &mut Option<(f32, f32, f32, f32, Rgb, Rgb)>| {
            if let Some((from, to, sum, count, plaster, tiles)) = run.take() {
                let (a, b) = (add(row[0], mul(u, first + from)), add(row[0], mul(u, first + to)));
                let whole = [a, b, add(b, mul(n, deep)), add(a, mul(n, deep))];
                let mut far = self.far.borrow_mut();
                let mark = far.mark();
                far.hall_by(FINE, &whole, sum / count, plaster, PLASTER, STOREY, tiles, false);
                far.one_by_one(mark.0);
            }
        };
        // The last house planned, not yet drawn, and whether its left side is hidden.
        let mut pending: Option<(Hall, bool)> = None;
        while f < long - 0.04 * FINE {
            let mut wide = rng.range(0.07, 0.14) * FINE;
            if long - (f + wide) < 0.06 * FINE {
                wide = long - f;
            }
            let (a, b) = (add(row[0], mul(u, first + f)), add(row[0], mul(u, first + f + wide)));
            let lot = [a, b, add(b, mul(n, deep)), add(a, mul(n, deep))];
            let at = f;
            f += wide;
            if rng.unit() < keep {
                match self.house(out, &lot, heart, rng) {
                    Built::Hall(hall) => {
                        let r = run.get_or_insert((at, at, 0.0, 0.0, hall.plaster, hall.tiles));
                        r.1 = f;
                        r.2 += hall.tall;
                        r.3 += 1.0;
                        if r.3 == 2.0 {
                            r.5 = hall.tiles;
                        }
                        // The last house drawn, its right side hidden if this one is as tall; this one's left if
                        // that one is.
                        let left = match pending.take() {
                            Some((last, its_left)) => {
                                last.draw(out, (its_left, hall.tall >= last.tall));
                                last.tall >= hall.tall
                            }
                            None => false,
                        };
                        pending = Some((hall, left));
                        continue;
                    }
                    _ => flush(&mut run),
                }
            } else if lot.iter().all(|p| self.dry(*p)) && self.free(&lot) {
                flush(&mut run);
                soil.lay(&lot, &[[1.0, 0.0]], shade(rgb(0.42, 0.47, 0.26), rng.range(0.88, 1.08)), GRASS);
                // Now and then a tree on the empty lot (on a stream of its own).
                let mut trees = rng.trees(0x107e);
                if trees.chance(0.3) {
                    let kind = trees.pick(&[TREE_WALNUT, TREE_OAK, TREE_SHRUB]);
                    out.tree(middle(&lot), trees.range(0.6, 0.85) * TREE_FINE, kind, trees.unit());
                }
            } else {
                flush(&mut run);
            }
            // The row broken here: the last house planned stands free on its right.
            if let Some((last, its_left)) = pending.take() {
                last.draw(out, (its_left, false));
            }
        }
        if let Some((last, its_left)) = pending.take() {
            last.draw(out, (its_left, false));
        }
        flush(&mut run);
    }

    /// A block filled as a town's were: houses wall to wall along every street round it, a courtyard or a garden
    /// in the middle (more garden toward the walls); a thin block, two rows back to back; now and then at the heart
    /// one noble's palace round its court with its tower.
    fn block(&self, out: &mut Geometry, soil: &mut Geometry, plot: &Plot, rng: &mut Rng) {
        // Its rows first along its long sides: a long narrow block (a wedge between two streets out from the heart)
        // is built along them, not left open between houses at its two short ends.
        let side = |k: usize| length(sub(plot.quad[(k + 1) % 4], plot.quad[k]));
        let q = &if side(0) + side(2) < side(1) + side(3) {
            [plot.quad[1], plot.quad[2], plot.quad[3], plot.quad[0]]
        } else {
            plot.quad
        };
        let heart = plot.heart;
        let deep = dot(sub(q[3], q[0]), inward(q, 0)).min(dot(sub(q[2], q[1]), inward(q, 0)));
        // Its houses deeper than wide, as a town's lots were (Florence's some 5 to 8 metres on the street, 15 to 20
        // deep), so its yards are what is left behind them, not a field in every block.
        let d = rng.range(0.13, 0.16) * (1.0 + 0.2 * heart) * FINE;
        let keep = 0.74 + 0.3 * heart;
        // A side's row, `by` deep, its ends cut by the lines `from` and `to`.
        let row = |k: usize, by: f32, from: (P2, P2), to: (P2, P2)| -> Option<[P2; 4]> {
            let (front, back) = (side_line(q, k, 0.0), side_line(q, k, by));
            Some([meet_lines(front, from)?, meet_lines(front, to)?, meet_lines(back, to)?, meet_lines(back, from)?])
        };
        let ends = |k: usize| (side_line(q, (k + 3) % 4, 0.0), side_line(q, (k + 1) % 4, 0.0));
        if deep < 0.07 * FINE {
            return;
        }
        if deep < 2.0 * d + 0.07 * FINE {
            let by = if deep < 0.13 * FINE { deep - 0.01 * FINE } else { deep / 2.0 };
            for k in if deep < 0.13 * FINE { vec![0] } else { vec![0, 2] } {
                let (a, b) = ends(k);
                if let Some(r) = row(k, by, a, b) {
                    self.terrace(out, soil, &r, heart, keep, rng);
                }
            }
            return;
        }
        // Only a block near enough square holds a palace (its wings run along the block's sides).
        let square_enough = (0..4).all(|k| {
            let (a, b) = (unit(sub(q[(k + 1) % 4], q[k])), unit(sub(q[(k + 3) % 4], q[k])));
            dot(a, b).abs() < 0.2
        });
        let noble = heart > 0.5 && square_enough && rng.chance(0.1);
        let backs = [side_line(q, 0, d), side_line(q, 2, d)];
        // A narrow block has no room for rows along its ends.
        let wide = length(sub(q[1], q[0])).min(length(sub(q[2], q[3]))) > 2.0 * d + 0.06 * FINE;
        let rows = [
            row(0, d, ends(0).0, ends(0).1),
            if wide { row(1, d, backs[0], backs[1]) } else { None },
            row(2, d, ends(2).0, ends(2).1),
            if wide { row(3, d, backs[1], backs[0]) } else { None },
        ];
        let court = [
            meet_lines(side_line(q, 3, d), backs[0]),
            meet_lines(backs[0], side_line(q, 1, d)),
            meet_lines(side_line(q, 1, d), backs[1]),
            meet_lines(backs[1], side_line(q, 3, d)),
        ];
        if noble && self.free(q) && rows.iter().all(|r| r.is_some_and(|r| r.iter().all(|p| self.dry(*p)))) {
            let plaster = self.stuff.plaster(shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.9, 1.05)));
            let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.9, 1.05));
            let storey = STOREY * 1.25;
            let tall = storey * rng.pick(&[3.0, 4.0]);
            for r in rows.iter().flatten() {
                out.hall_by(FINE, r, tall, plaster, PLASTER, storey, tiles, true);
                self.far.borrow_mut().hall_by(FINE, r, tall, plaster, PLASTER, storey, tiles, true);
            }
            if let [Some(a), Some(b), Some(c), Some(e)] = court {
                soil.lay(&[a, b, c, e], &[[1.0, 0.0]], rgb(0.79, 0.69, 0.53), PAVED);
            }
            let corner = rows[0].map_or(q[0], |r| lerp(r[0], r[2], 0.3));
            let angle = {
                let a = unit(sub(q[1], q[0]));
                PI / 4.0 + a[1].atan2(a[0])
            };
            let mut tower = Geometry::default();
            tower.great_tower(corner, 0.055, 4, angle, tall + 0.2, shade(self.stuff.stone, 1.02), None);
            tower.shrink((0, 0), corner, FINE, true);
            self.far.borrow_mut().append(tower.clone());
            out.append(tower);
            return;
        }
        for r in rows.iter().flatten() {
            self.terrace(out, soil, r, heart, keep, rng);
        }
        if let [Some(a), Some(b), Some(c), Some(e)] = court {
            let mut yard = [a, b, c, e];
            // Toward the heart, the yard is built over behind the houses: back wings and workshops, lower.
            let yard_deep = dot(sub(e, a), inward(&yard, 0));
            if heart > 0.25 && yard_deep > 0.13 * FINE && wide {
                let by = (0.3 * yard_deep).min(0.085 * FINE);
                let ends = (side_line(&yard, 3, 0.0), side_line(&yard, 1, 0.0));
                for k in [0, 2] {
                    let (from, to) = if k == 0 { ends } else { (ends.1, ends.0) };
                    let (front, back) = (side_line(&yard, k, 0.0), side_line(&yard, k, by));
                    if let (Some(p0), Some(p1), Some(p2), Some(p3)) =
                        (meet_lines(front, from), meet_lines(front, to), meet_lines(back, to), meet_lines(back, from))
                    {
                        self.terrace(out, soil, &[p0, p1, p2, p3], 0.25 * heart, 0.75, rng);
                    }
                }
                if let Some(inner) = inset(&yard, [by, 0.0, by, 0.0]) {
                    yard = inner;
                }
            }
            let [a, _, c, _] = yard;
            if area(&yard).abs() > 0.004 * FINE * FINE && yard.iter().all(|p| self.dry(*p)) && self.free(&yard) {
                // Worked yards mostly, paved or trodden; gardens more toward the walls.
                let green = rng.chance(0.25 + 0.45 * (1.0 - heart));
                let (color, stuff) = if green {
                    (shade(rgb(0.4, 0.46, 0.25), rng.range(0.85, 1.1)), GRASS)
                } else {
                    (shade(rgb(0.64, 0.55, 0.4), rng.range(0.9, 1.05)), EARTH)
                };
                soil.lay(&yard, &[[1.0, 0.1]], color, stuff);
                // A green courtyard's garden has its trees: a cypress, a fig or a walnut, a bush; few at the crowded
                // heart, more toward the walls, where the gardens were.
                let mut trees = rng.trees(0x9a7d);
                if green && trees.chance(0.5 * (1.0 - heart)) {
                    let at = lerp(lerp(a, c, trees.range(0.35, 0.65)), middle(&yard), 0.5);
                    let from = out.mark();
                    grove(out, at, 0.03, 2, &[TREE_CYPRESS, TREE_WALNUT, TREE_OAK], &mut trees, |_| true);
                    out.shrink(from, at, FINE, true);
                }
            }
        }
    }

    /// A block of the green belt toward the walls (the Catena view and Bonsignori's plan: the streets out built along
    /// both sides right to the gates, the gardens and orchards behind the houses inside the blocks): a row of houses
    /// on each side of it that `faces` a street, and behind them its ground shared out in walled gardens, each its own
    /// width and its own use (an orchard in loose rows, a kitchen garden dug in beds, a vineyard, a meadow), now and
    /// then a shed, a garden house or a cloth-drying shed (a tiratoio). The user, 2 December, of pass 2's flat green and
    /// dark grids: "if you can make it look natural and not empty, we can give a try".
    fn garden_block(&self, out: &mut Geometry, soil: &mut Geometry, plot: &Plot, faces: [u8; 4], rng: &mut Rng) {
        let q = &plot.quad;
        let d = rng.range(0.13, 0.16) * FINE;
        let by: [f32; 4] = faces.map(|f| if f == 2 { d } else { 0.0 });
        // The houses on its streets, wall to wall: the rows on its first and third sides from end to end, those on
        // its second and fourth between them. (Along its lanes, none: the gardens' walls.)
        for k in (0..4).filter(|k| faces[*k] == 2) {
            let end = |j: usize| side_line(q, j, if k % 2 == 1 && faces[j] == 2 { d } else { 0.0 });
            let (from, to) = (end((k + 3) % 4), end((k + 1) % 4));
            let (front, back) = (side_line(q, k, 0.0), side_line(q, k, d));
            if let (Some(p0), Some(p1), Some(p2), Some(p3)) =
                (meet_lines(front, from), meet_lines(front, to), meet_lines(back, to), meet_lines(back, from))
            {
                let keep = if faces[k] == 2 { 0.92 } else { 0.0 };
                self.terrace(out, soil, &[p0, p1, p2, p3], plot.heart, keep, rng);
            }
        }
        let Some(inner) = inset(q, by.map(|b| b + 0.004)) else { return };
        // Shared out along its longer way, each garden its own width.
        let (long, wide) = (length(sub(inner[1], inner[0])), length(sub(inner[3], inner[0])));
        let turned = long < wide;
        let inner = if turned { [inner[1], inner[2], inner[3], inner[0]] } else { inner };
        // Whether the side of the block that the garden's side `j` (of `inner`'s) lies along has houses on it.
        let housed = |j: usize| faces[if turned { (j + 1) % 4 } else { j }] == 2;
        let long = long.max(wide);
        let mut cuts = vec![0.0];
        let mut at = 0.0;
        while at < long {
            let w = rng.range(0.05, 0.11);
            at += w;
            if long - at < 0.035 {
                break;
            }
            cuts.push(at / long);
        }
        cuts.push(1.0);
        let mut own = rng.trees(0x6a7d);
        let plaster = self.stuff.plaster(shade(rgb_of(own.pick(&PLASTERS)), own.range(0.88, 1.0)));
        // Its walls of rubble, plastered long ago and weathered: greyer and darker than a house's front.
        let mortar = shade(mix_rgb(plaster, rgb(0.55, 0.52, 0.45), 0.5), 0.82);
        for pair in cuts.windows(2) {
            let (u0, u1) = (pair[0], pair[1]);
            let at = |u: f32, v: f32| lerp(lerp(inner[0], inner[1], u), lerp(inner[3], inner[2], u), v);
            // Its corners a little off true: a garden walled by hand.
            let jog = |p: P2, own: &mut Rng| add(p, [own.range(-0.004, 0.004), own.range(-0.004, 0.004)]);
            let g = [
                jog(at(u0, 0.0), &mut own),
                jog(at(u1, 0.0), &mut own),
                jog(at(u1, 1.0), &mut own),
                jog(at(u0, 1.0), &mut own),
            ];
            if !g.iter().chain([middle(&g)].iter()).all(|p| self.dry(*p)) || !self.free(&g) {
                continue;
            }
            let way = unit(sub(g[3], g[0]));
            let across = unit(sub(g[1], g[0]));
            let (gl, gw) = (length(sub(g[3], g[0])), length(sub(g[1], g[0])));
            let kind = own.unit();
            // Winter grass, each garden its own: greener where watered, olive or straw where not.
            let green = shade(
                own.pick(&[rgb(0.4, 0.46, 0.26), rgb(0.44, 0.46, 0.29), rgb(0.37, 0.42, 0.25), rgb(0.47, 0.47, 0.31)]),
                own.range(0.88, 1.06),
            );
            if kind < 0.66 {
                // An orchard: grass under its trees, in loose rows, now and then one gone or another kind.
                soil.lay(&g, &[[1.0, 0.0]], green, GRASS);
                let step = own.range(0.026, 0.033);
                let (rows, cols) = ((gw / step).floor().max(1.0) as usize, (gl / step).floor().max(1.0) as usize);
                let tilt = own.range(-0.12, 0.12);
                let kind = own.pick(&[TREE_OLIVE, TREE_OLIVE, TREE_WALNUT, TREE_SHRUB]);
                for i in 0..rows {
                    for j in 0..cols {
                        if own.chance(0.15) {
                            continue;
                        }
                        let a = (i as f32 + 0.5 + own.range(-0.2, 0.2)) / rows as f32;
                        let b = ((j as f32 + 0.5 + own.range(-0.2, 0.2)) / cols as f32 + tilt * (a - 0.5))
                            .clamp(0.08, 0.92);
                        let p = lerp(lerp(g[0], g[1], a), lerp(g[3], g[2], a), b);
                        let k = if own.chance(0.12) { TREE_CYPRESS } else { kind };
                        out.tree(p, own.range(0.55, 0.8) * TREE_FINE, k, own.unit());
                    }
                }
                // A great family's garden house at its head, now and then, its loggia to the trees.
                if gl > 0.07 && gw > 0.05 && own.chance(0.18) {
                    let c = lerp(lerp(g[2], g[3], 0.5), middle(&g), 0.2);
                    let house = framed(c, across, way, (-0.018, 0.018), (-0.011, 0.011));
                    let from = out.mark();
                    out.hall(
                        &house.map(|p| add(c, mul(sub(p, c), 1.0 / FINE))),
                        STOREY * 2.0,
                        plaster,
                        ARCADE,
                        STOREY,
                        shade(rgb_of(own.pick(&TILES)), 0.95),
                        true,
                    );
                    out.shrink(from, c, FINE, true);
                }
            } else if kind < 0.88 {
                // A kitchen garden dug in beds: bare and dark where turned for the winter, green where the cabbages
                // and leeks stand, a path down it; a fruit tree or two along its wall.
                soil.lay(&g, &[[1.0, 0.0]], shade(rgb(0.5, 0.47, 0.33), own.range(0.94, 1.04)), GRASS);
                let tones = [
                    rgb(0.5, 0.44, 0.31),
                    rgb(0.4, 0.44, 0.26),
                    rgb(0.43, 0.47, 0.29),
                    rgb(0.46, 0.46, 0.3),
                    rgb(0.38, 0.43, 0.25),
                ];
                let beds = own.pick(&[2usize, 3, 3, 4]);
                let mut from = 0.04;
                for k in 0..beds {
                    let to = if k + 1 == beds { 0.96 } else { from + (0.92 / beds as f32) * own.range(0.7, 1.3) };
                    let to = to.min(0.96);
                    let (v0, v1) = (own.range(0.04, 0.1), own.range(0.86, 0.96));
                    let bed = [
                        lerp(lerp(g[0], g[3], v0), lerp(g[1], g[2], v0), from),
                        lerp(lerp(g[0], g[3], v0), lerp(g[1], g[2], v0), to - 0.03),
                        lerp(lerp(g[0], g[3], v1), lerp(g[1], g[2], v1), to - 0.03),
                        lerp(lerp(g[0], g[3], v1), lerp(g[1], g[2], v1), from),
                    ];
                    soil.lay(
                        &bed,
                        &[[1.0, 0.0]],
                        shade(own.pick(&tones), own.range(0.94, 1.06)),
                        if own.chance(0.7) { GRASS } else { EARTH },
                    );
                    from = to;
                    if from >= 0.95 {
                        break;
                    }
                }
                for _ in 0..own.pick(&[1usize, 2, 2, 3]) {
                    let p = lerp(
                        lerp(g[0], g[1], own.range(0.1, 0.9)),
                        lerp(g[3], g[2], own.range(0.1, 0.9)),
                        own.pick(&[0.08, 0.92]),
                    );
                    out.tree(
                        p,
                        own.range(0.42, 0.6) * TREE_FINE,
                        own.pick(&[TREE_WALNUT, TREE_SHRUB, TREE_OLIVE]),
                        own.unit(),
                    );
                }
            } else if kind < 0.9 {
                // A vineyard.
                let lie = way[1].atan2(way[0]);
                soil.field(middle(&g), &g, |_| 1.0, lie, shade(rgb(0.52, 0.46, 0.33), own.range(0.92, 1.06)), VINES);
            } else if kind < 0.97 {
                // A meadow, a tree or two.
                soil.lay(&g, &[[1.0, 0.0]], shade(rgb(0.42, 0.48, 0.27), own.range(0.9, 1.08)), GRASS);
                for _ in 0..own.pick(&[1usize, 2]) {
                    let p = lerp(lerp(g[0], g[1], own.range(0.2, 0.8)), lerp(g[3], g[2], own.range(0.2, 0.8)), 0.5);
                    out.tree(p, own.range(0.5, 0.7) * TREE_FINE, own.pick(&[TREE_WALNUT, TREE_OAK]), own.unit());
                }
            } else {
                // A tiratoio: the wool guild's long shed where the cloth was stretched to dry, open on arcades.
                soil.lay(&g, &[[1.0, 0.0]], shade(rgb(0.6, 0.53, 0.4), own.range(0.92, 1.04)), EARTH);
                let c = middle(&g);
                let shed = framed(c, way, across, (-0.42 * gl, 0.42 * gl), (-0.012, 0.012));
                let from = out.mark();
                out.hall(
                    &shed.map(|p| add(c, mul(sub(p, c), 1.0 / FINE))),
                    STOREY * 2.0,
                    plaster,
                    ARCADE,
                    STOREY,
                    shade(rgb_of(own.pick(&TILES)), 0.9),
                    false,
                );
                out.shrink(from, c, FINE, true);
            }
            // A shed in a corner now and then.
            if kind < 0.88 && own.chance(0.22) {
                let c = lerp(g[0], middle(&g), 0.25);
                let shed = framed(c, across, way, (-0.008, 0.008), (-0.006, 0.006));
                let from = out.mark();
                out.hall(
                    &shed.map(|p| add(c, mul(sub(p, c), 1.0 / FINE))),
                    STOREY,
                    shade(plaster, 0.92),
                    PLASTER,
                    STOREY,
                    shade(rgb_of(own.pick(&TILES)), 0.9),
                    false,
                );
                out.shrink(from, c, FINE, true);
            }
            // Its wall, low, of rubble plastered, its gate on one side; none along the houses' backs, and one between
            // two gardens.
            let gate = (own.unit() * 4.0) as usize % 4;
            for k in 0..4 {
                let along_houses = match k {
                    0 => housed(0),
                    2 => housed(2),
                    1 => u1 >= 1.0 && housed(1),
                    _ => u0 <= 0.0 && housed(3),
                };
                if along_houses || (k == 3 && u0 > 0.0) {
                    continue;
                }
                let (a, b) = (g[k], g[(k + 1) % 4]);
                let pieces: Vec<(P2, P2)> =
                    if k == gate { vec![(a, lerp(a, b, 0.42)), (lerp(a, b, 0.58), b)] } else { vec![(a, b)] };
                // Standing on the block's edge, by its lane or street; between two gardens of the block, its line
                // on the ground (as low and as thin, it shows from above as a line: the GPU's houses are dearer).
                let edge = (k == 1 && u1 >= 1.0) || (k == 3 && u0 <= 0.0) || k == 0 || k == 2;
                for (a, b) in pieces {
                    if edge {
                        garden_wall(out, a, b, (0.0016, 0.0055), mortar);
                    } else {
                        let side = mul(turn(unit(sub(b, a))), 0.0016);
                        soil.lay(
                            &[sub(a, side), sub(b, side), add(b, side), add(a, side)],
                            &[[1.0, 0.0]],
                            shade(mortar, 0.85),
                            EARTH,
                        );
                    }
                }
            }
        }
    }

    /// A parish church on its own little square in `plot`: its nave across the block, its bell tower beside it,
    /// a row of houses behind. Built at the town's own measure and drawn CHURCH.
    fn church(&self, out: &mut Geometry, soil: &mut Geometry, plot: &Plot, rng: &mut Rng) -> bool {
        let k = CHURCH;
        let q = &plot.quad;
        let Some(paved) = inset(q, [-0.01 * FINE; 4]) else { return false };
        let n = inward(q, 0);
        let along = unit(sub(q[1], q[0]));
        let c = middle(q);
        let (half_long, half_wide) = (0.17 * k, 0.075 * k);
        let at = sub(c, mul(n, 0.04 * k));
        let nave = [
            add(sub(at, mul(along, half_wide)), mul(n, -half_long + 0.17 * k)),
            add(add(at, mul(along, half_wide)), mul(n, -half_long + 0.17 * k)),
            add(add(at, mul(along, half_wide)), mul(n, half_long + 0.17 * k)),
            add(sub(at, mul(along, half_wide)), mul(n, half_long + 0.17 * k)),
        ];
        let nave = [nave[0], nave[3], nave[2], nave[1]];
        if !nave.iter().all(|p| within(q, *p) && self.dry(*p)) || !paved.iter().all(|p| self.dry(*p)) || !self.free(q) {
            return false;
        }
        soil.lay(&paved, &[[1.0, 0.0]], rgb(0.79, 0.69, 0.53), PAVED);
        let plaster = rgb_of(rng.pick(&PLASTERS));
        let brick = self.stuff.brick || rng.chance(0.3);
        let (wall, material) = if brick { (rgb(0.74, 0.52, 0.4), BRICK) } else { (plaster, STONE) };
        out.hall_by(k, &nave, 0.17, wall, material, STOREY, rgb_of(rng.pick(&TILES)), false);
        let bell_at = add(add(at, mul(along, half_wide + 0.06 * k)), mul(n, 0.3 * k));
        if within(q, bell_at) {
            let angle = PI / 4.0 + along[1].atan2(along[0]);
            let from = out.mark();
            out.tower(&ngon(bell_at, 0.045, 4, angle), 0.34, shade(wall, 0.95), Some((0.1, rgb(0.62, 0.36, 0.26))));
            out.shrink(from, bell_at, k, true);
        }
        true
    }
}

/// A well (`well`) drawn FINE.
fn well_by(out: &mut Geometry, at: P2) {
    let from = out.mark();
    well(out, at);
    out.shrink(from, at, FINE, true);
}

/// A market stall (`stall`) drawn FINE.
fn stall_by(out: &mut Geometry, at: P2, way: P2, rng: &mut Rng) {
    let from = out.mark();
    stall(out, at, way, rng);
    out.shrink(from, at, FINE, true);
}

/// Builds the inland town at `site`, of its region's `style`.
/// Clears the town's own coast (`super::COAST`) however its building ends.
struct CoastGuard;

impl Drop for CoastGuard {
    fn drop(&mut self) {
        super::COAST.with(|c| *c.borrow_mut() = None);
    }
}

/// A port's own coast (`Laid::coast`): its coast of 1490 laid at the town's scale within `reach` of its centre, joined
/// to the map's coast beyond it (walked along the drawn shore), as a field of signed distances (`super::Coast`).
fn coast_of(ground: &Ground, survey: &Survey, laid: &Laid) -> Option<super::Coast> {
    let reach = laid.coast_reach? * survey.per_m;
    let centre = survey.place(laid.centre);
    let own: Vec<P2> =
        laid.coast.iter().map(|p| survey.place(*p)).filter(|p| length(sub(*p, centre)) < reach).collect();
    if own.len() < 2 {
        return None;
    }
    let span = reach * 2.2 + 3.0;
    let frame = Frame::new(ground, centre, span + 1.0)?;
    let along = |p: P2| -> f32 {
        let mut best = (f32::MAX, 0.0);
        let mut s = -span;
        while s <= span {
            let d = length(sub(frame.shore(s), p));
            if d < best.0 {
                best = (d, s);
            }
            s += 0.05;
        }
        best.1
    };
    let mut own = own;
    if along(own[0]) > along(own[own.len() - 1]) {
        own.reverse();
    }
    let drawn = |from: f32, to: f32| -> Vec<P2> {
        let n = ((to - from).abs() / 0.05).ceil().max(1.0) as usize;
        (0..=n).map(|k| frame.shore(from + (to - from) * k as f32 / n as f32)).collect::<Vec<P2>>()
    };
    // Each end of its own coast is brought back to the map's some way on along it, on a long smooth curve that leaves
    // its own coast the way it ran and meets the map's the way that runs (a Hermite curve: no straight cut across the
    // sea or the land, no point where the two meet); the farther its own end lies off the map's coast, the farther on
    // it comes back, so the coast eases back to the map's as a shore does, not as a cape.
    let (o0, o1) = (own[0], own[own.len() - 1]);
    let off = |p: P2| length(sub(frame.shore(along(p)), p));
    let (s_west, s_east) = (
        (along(o0) - (1.6 + 2.2 * off(o0)).min(0.5 * span)).max(-0.8 * span),
        (along(o1) + (1.6 + 2.2 * off(o1)).min(0.5 * span)).min(0.8 * span),
    );
    let runs = |s: f32| unit(sub(frame.shore(s + 0.05), frame.shore(s - 0.05)));
    let curve = |from: P2, leave: P2, to: P2, meet: P2| -> Vec<P2> {
        let d = length(sub(to, from));
        let (m0, m1) = (mul(leave, 0.9 * d), mul(meet, 0.9 * d));
        let n = ((d / 0.04).ceil() as usize).max(12);
        (1..n)
            .map(|k| {
                let t = k as f32 / n as f32;
                let (t2, t3) = (t * t, t * t * t);
                add(
                    add(mul(from, 2.0 * t3 - 3.0 * t2 + 1.0), mul(m0, t3 - 2.0 * t2 + t)),
                    add(mul(to, -2.0 * t3 + 3.0 * t2), mul(m1, t3 - t2)),
                )
            })
            .collect()
    };
    let (w_to, e_to) = (frame.shore(s_west), frame.shore(s_east));
    let mut line = drawn(-span, s_west);
    let leave_west = unit(sub(o0, own[1.min(own.len() - 1)]));
    let mut west_curve = curve(o0, leave_west, w_to, mul(runs(s_west), -1.0));
    west_curve.reverse();
    line.extend(west_curve);
    line.extend(&own);
    let leave_east = unit(sub(o1, own[own.len().saturating_sub(2)]));
    line.extend(curve(o1, leave_east, e_to, runs(s_east)));
    line.extend(drawn(s_east, span));
    // How far from the centre the town's coast is its own: to the farthest of where it rejoins the map's.
    let inner = line
        .iter()
        .filter(|p| {
            let a = along(**p);
            a > s_west - 0.01 && a < s_east + 0.01
        })
        .map(|p| length(sub(*p, centre)))
        .fold(reach, f32::max)
        .max(length(sub(w_to, centre)))
        .max(length(sub(e_to, centre)))
        + 0.1;
    let outer = inner + 0.5;
    let line = simplified(&line, 0.004);
    // The land: the coast closed far inland at both ends (which hand is the land, from its heart), so a point's side
    // is whether the land holds it, never the nearest stretch's (which a sharp turn gets wrong).
    let (first, last) = (line[0], line[line.len() - 1]);
    let inland_at = |s: f32| mul(frame.inland(s), 4.0 * outer);
    let mut land_ring = line.clone();
    land_ring.push(add(last, inland_at(span)));
    land_ring.push(add(first, inland_at(-span)));
    let heart = survey.place(laid.near_heart);
    if !within(&land_ring, heart) {
        land_ring.truncate(line.len());
        land_ring.push(sub(last, inland_at(span)));
        land_ring.push(sub(first, inland_at(-span)));
    }
    let cell = 0.03;
    let low = sub(centre, [outer + 0.1, outer + 0.1]);
    let n = ((2.0 * outer + 0.2) / cell).ceil() as usize + 1;
    let field: Vec<f32> = (0..n * n)
        .map(|k| {
            let p = add(low, [(k % n) as f32 * cell, (k / n) as f32 * cell]);
            let d = away(&line, p);
            if within(&land_ring, p) { d } else { -d }
        })
        .collect();
    Some(super::Coast { low, cell, nx: n, ny: n, field, centre, inner, outer })
}

/// What a port's own coast changes of the map's (`super::Coast`), laid on its ground: water where the map draws land
/// (Genoa's harbour), land where it draws water (the Capo di Faro under the Lanterna), each cell of a fine grid cut to
/// where it changes, so the water's edge runs smooth.
fn lay_coast(ground: &Ground, around: (P2, f32), free: &dyn Fn(P2) -> bool) -> (Geometry, Geometry) {
    let (mut dry_ground, mut wet_ground) = (Geometry::default(), Geometry::default());
    let (centre, reach) = around;
    let cell = 0.025;
    let low = sub(centre, [reach, reach]);
    let n = (2.0 * reach / cell).ceil() as usize + 1;
    let at = |i: usize, j: usize| add(low, [i as f32 * cell, j as f32 * cell]);
    let mut water = vec![0.0f32; n * n];
    let mut dry = vec![0.0f32; n * n];
    for j in 0..n {
        for i in 0..n {
            let p = at(i, j);
            let (map, own) = (ground.drawn_shore(p), ground.shore(p));
            // (Its water laid a way out over the map's too, over the pale shallows the map draws along its own coast
            // wherever that lies within the town's (across its harbour's mouth, off its capes), fading into the map's
            // deep sea and, toward the edge of what it lays, into the map's own coast.)
            water[j * n + i] = (map + 1.5).min(-own);
            dry[j * n + i] = (-map).min(own);
        }
    }
    let sea = rgb(0.2, 0.37, 0.44);
    let earth = rgb(0.33, 0.36, 0.23);
    for (field, color, material) in [(&water, sea, CANAL), (&dry, earth, GRASS)] {
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let f: Vec<f32> = corners.iter().map(|(a, b)| field[b * n + a]).collect();
                if f.iter().all(|v| *v <= 0.0) {
                    continue;
                }
                let mut piece: Vec<P2> = Vec::new();
                for k in 0..4 {
                    let (a, b) = (corners[k], corners[(k + 1) % 4]);
                    let (fa, fb) = (f[k], f[(k + 1) % 4]);
                    if fa > 0.0 {
                        piece.push(at(a.0, a.1));
                    }
                    if (fa > 0.0) != (fb > 0.0) {
                        piece.push(lerp(at(a.0, a.1), at(b.0, b.1), fa / (fa - fb)));
                    }
                }
                if piece.len() >= 3 {
                    if material == CANAL {
                        let marks: Vec<[f32; 2]> = piece
                            .iter()
                            .map(|p| {
                                let rim = smoothstep(0.7 * reach, 0.95 * reach, length(sub(*p, centre)));
                                [(1.0 - smoothstep(0.6, 1.45, -ground.drawn_shore(*p))) * (1.0 - rim), 0.0]
                            })
                            .collect();
                        let from = wet_ground.feet.len();
                        wet_ground.lay(&piece, &marks, color, material);
                        // (Kept where the map draws its own water too: city_ground.gdshader's CUSTOM0.x 3.)
                        for foot in &mut wet_ground.feet[from..] {
                            foot[0] = 3.0;
                        }
                    } else {
                        dry_ground.lay(&piece, &[[1.0, 0.0]], color, material);
                        // Scrub and a few pines on what it makes land of the map's water (the Capo di Faro), never on
                        // what the town has built there (its houses, streets and walls).
                        let m = middle(&piece);
                        if hash((m[0] * 97.0) as i32, (m[1] * 89.0) as i32, 0x5c2b) < 0.05 && free(m) {
                            let kind = if hash((m[0] * 31.0) as i32, (m[1] * 37.0) as i32, 7) < 0.5 {
                                TREE_PINE
                            } else {
                                TREE_HOLM_OAK
                            };
                            dry_ground.tree(m, 0.5, kind, hash((m[0] * 13.0) as i32, (m[1] * 17.0) as i32, 3));
                        }
                    }
                }
            }
        }
    }
    (dry_ground, wet_ground)
}

/// Keeps the town's ground drawn where its own coast makes land of the map's water (`super::Coast`): its points
/// there are marked (CUSTOM0.x 3: city_ground.gdshader draws the ground only on the land but there, as on Venice's
/// islands).
fn keep_on_water(soil: &mut Geometry, ground: &Ground) {
    for ((p, color), foot) in soil.positions.iter().zip(&soil.colors).zip(soil.feet.iter_mut()) {
        let made_of = color[3];
        if [PLOT, ROAD, CANAL].iter().any(|m| (made_of - m).abs() < 0.01) {
            continue;
        }
        let at = [p[0], p[2]];
        if ground.drawn_shore(at) < 0.03 && ground.shore(at) > -0.01 {
            foot[0] = 3.0;
        }
    }
}

pub(super) fn town(ground: &Ground, site: &Site, style: u8) -> Option<City> {
    HOUSES.with(|h| h.set(0));
    #[cfg(test)]
    TOWN_HOUSES.with(|h| h.set(0));
    EMBANKED_WATER.with(|cache| cache.borrow_mut().clear());
    BUILDABLE.with(|cache| cache.borrow_mut().clear());
    let mut rng = Rng(mix(site.seed ^ 0x51ed_270b));
    // Its people of 1490 as the evidence gives them (`sizes`): how many parishes, squares, mills and villas it had.
    let size = site.size.of_people();
    // What the evidence gives it (`evidence`, P-62): a seat's great buildings and waterworks, a small town's castle,
    // cathedral and noble towers. A town the files do not list has none of them.
    let marks = if site.is_town { None } else { super::evidence::seat(ground.lat_lon(site.at)) };
    let small_marks = if site.is_town { super::evidence::small(ground.lat_lon(site.at)) } else { None };
    // Its moat round its walls where it had one, filled from its canals (Milan's Fossa Interna, fed by the Naviglio
    // Grande and the Martesana): as many canals out to the country as the evidence names.
    let moated = marks.is_some_and(|m| m.waterworks().iter().any(|w| w.kind == "moat-canal"));
    let navigli = marks.filter(|_| moated).map_or(0, |m| m.waterworks().iter().filter(|w| w.kind == "canal").count());
    let rome = site.special == ROME;
    let stuff = Stuff::of(style);
    let tiles = rgb(0.62, 0.36, 0.26);
    // How far it has outgrown its walls.
    let growth = smoothstep(4.0, 9.5, size);
    // Its walls as great as they stood in 1490 (`sizes`: a circle `walled` across each way, in the layout's units, of
    // the area its circuit enclosed, `sizes::DRAWN` times its true size); Rome's Aurelian walls held far more than its
    // people filled (the abitato in a corner of them, the rest vineyards and ruins).
    let walled = site.size.radius * if rome { 1.45 } else { 1.0 };
    // How far its borghi grow out along its roads, in the cost of growing (about three times as far along a road as
    // across the fields).
    let spread = walled * (0.1 + 0.25 * growth) * if rome { 0.4 } else { 1.0 };
    // How far about it it lays its ground. A seat's contado was tilled all about it in 1490 whatever the town's own
    // size (Sereni's Italy of the communes: the plain and the hills farmed from town to town), so its country
    // reaches some way past its walls however small they were; a small town's as its land lets it (below).
    let extent = if site.is_town { walled * 2.2 + 3.4 } else { walled * 2.2 + 4.0 };
    // A small town is laid along its streets, not in rings of blocks (the user, 20 November, of small towns as
    // rectangles of blocks round a square: "Ah, you're killing me"): it grew along its roads more than across.
    let small = site.is_town || (!rome && walled < 1.05);
    let first = Land::own(site, ground);
    // Its own plan, if history gives it one (`data/map/towns-1490.json`): Milan alone of the drawn towns laid out as a
    // wheel; the rest grown out of their Roman grids.
    let own = plan_of(ground.lat_lon(site.at), site.is_town);
    let radial = own.is_some_and(|p| p.plan == "radial");
    // Laid out as it stood, where the file has its survey (Florence).
    let laid = own.and_then(|p| p.laid.as_ref()).filter(|_| !rome);
    let survey = laid.map(|l| Survey::new(ground, l));
    // How far off the sea it builds: a port laid from its survey up to its quay, else well back from the water.
    // A port that draws its own coast (Genoa's bay) builds on it while it is built.
    let _coast_guard = CoastGuard;
    let own_coast = match (laid, &survey) {
        (Some(l), Some(s)) if l.coast.len() >= 2 => coast_of(ground, s, l),
        _ => None,
    };
    let coast_around = own_coast.as_ref().map(|c| (c.centre, c.outer));
    if let Some(c) = own_coast {
        super::COAST.with(|cell| *cell.borrow_mut() = Some(c));
        BUILDABLE.with(|cache| cache.borrow_mut().clear());
    }
    let waterfront =
        if survey.as_ref().is_some_and(|s| s.shore.is_some()) || coast_around.is_some() { 0.035 } else { 0.12 };

    // Its heart: the seat, or the dry ground nearest it a way off its river (the floods), on whichever bank.
    let heart = {
        let dry = |p: P2| {
            ground.buildable(&first, p, 0.2)
                && (0..8).all(|k| {
                    let a = TAU * k as f32 / 8.0;
                    !ground.river(add(p, [0.3 * a.cos(), 0.3 * a.sin()]))
                })
        };
        // The bank the seat's true position is on, as the river is drawn: the heart stays on it, never across the
        // water from it (Florence's seat lies a few hundred metres north of the Arno; the river nearest it by the
        // bands' lines put its heart on the Oltrarno).
        // A seat on the river's bank stamp is on the bank it is nearest out of it.
        let ashore = (0..64)
            .filter_map(|k| {
                let a = TAU * k as f32 / 64.0;
                let d = [a.cos(), a.sin()];
                (0..60).map(|s| s as f32 * 0.02).find(|r| !ground.river(add(site.at, mul(d, *r)))).map(|r| (r, d))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(site.at, |(r, d)| add(site.at, mul(d, r + 0.01)));
        let same_bank = |p: P2| {
            let steps = (length(sub(p, ashore)) / 0.02).ceil().max(1.0) as usize;
            (1..=steps).all(|k| !ground.river(lerp(ashore, p, k as f32 / steps as f32)))
        };
        let mut best = site.at;
        if !dry(best) {
            'look: for ring in 1..=30 {
                let r = 0.05 * ring as f32;
                for k in 0..8 * ring {
                    let a = TAU * k as f32 / (8 * ring) as f32;
                    let p = add(site.at, [r * a.cos(), r * a.sin()]);
                    if same_bank(p) && dry(p) {
                        best = p;
                        break 'look;
                    }
                }
            }
        }
        match (laid, &survey) {
            (Some(l), Some(s)) => s.place(l.near_heart),
            _ => best,
        }
    };

    // Its main roads: from its heart out to where the network's roads leave its circle (each finding its way as a
    // road does beyond the old town, straight on within it, over the river where it must), then on along the
    // network's road. Roads going the same way share it.
    let circle = if site.circle > 0.0 { site.circle } else { crate::roads::reach(site.size.radius) };
    let tread = |p: P2| ((p[0] / 0.1).round() as i32, (p[1] / 0.1).round() as i32);
    let mut trodden: HashSet<(i32, i32)> = HashSet::new();
    // The ground as the town will lie on it (crates/mapmesh's flats, near enough): its old town level at the mean of
    // the relief under it, back to the land over a map pixel. Its roads find their way up to it on that, slanting up
    // its bank or round to where the land comes level with it, not straight up the slope.
    let level = {
        let mut sum = (0.0, 0.0);
        for i in -6..=6 {
            for j in -6..=6 {
                let p = add(heart, mul([i as f32, j as f32], 0.5 * walled / 6.0));
                if length(sub(p, heart)) <= 0.5 * walled && ground.shore(p) > 0.0 {
                    sum = (sum.0 + ground.raised(p), sum.1 + 1.0);
                }
            }
        }
        if sum.1 > 0.0 { sum.0 / sum.1 } else { ground.raised(heart) }
    };
    let (flat, ramp) = (0.55 * walled + 0.15, 1.0 / ground.scale);
    // The ground the roads find their way on: as it is shaded, its valleys and ridges (the relief is smoothed over some
    // seven kilometres), level under the town.
    let lie = |p: P2| {
        let w = 1.0 - smoothstep(flat, flat + ramp, length(sub(p, heart)));
        ground.metres(p) + (level - ground.metres(p)) * w
    };
    let cost = |p: P2, q: P2, trodden: &HashSet<(i32, i32)>| -> Option<f32> {
        let worn = trodden.contains(&tread(p)) && trodden.contains(&tread(q));
        let m = lerp(p, q, 0.5);
        if length(sub(m, heart)) < 1.1 * walled {
            if ground.shore(q) < 0.06 {
                return None;
            }
            let ford = if ground.river(m) { 6.0 } else { 0.0 };
            return Some(if worn { 1.0 } else { 1.25 } + 0.5 * climb(ground, p, q, &lie, EASY_GRADE) + ford);
        }
        going(ground, p, q, worn, site.seed, (&lie, EASY_GRADE))
    };
    let mut mains: Vec<Main> = Vec::new();
    let tread_all = |path: &[P2], trodden: &mut HashSet<(i32, i32)>| {
        for p in &path[1..path.len().saturating_sub(1)] {
            trodden.insert(tread(*p));
        }
    };
    for link in &site.links {
        let line: Vec<P2> = link.points.iter().map(|p| ground.local(*p)).collect();
        let Some(k) = line.iter().position(|p| length(sub(*p, site.at)) > circle) else {
            continue;
        };
        let leaves_at = line[k];
        // Roads that leave the town together and part beyond it are one road out of it, by one gate.
        if let Some(m) = mains.iter_mut().find(|m| m.leaves.is_some_and(|l| length(sub(l, leaves_at)) < 0.45)) {
            m.rank = m.rank.min(link.rank);
            continue;
        }
        let path = route(heart, leaves_at, 0.1, |p, q| cost(p, q, &trodden));
        if path.len() < 2 || length(sub(path[path.len() - 1], leaves_at)) > 0.3 {
            continue;
        }
        tread_all(&path, &mut trodden);
        // Out past the walls it wanders a little as a road does, but by a river (its bridge) and where it meets the
        // network's road.
        let swing = |p: P2| {
            let by_river = (0..8).any(|k| {
                let a = TAU * k as f32 / 8.0;
                ground.river(add(p, mul([a.cos(), a.sin()], 0.15)))
            });
            if by_river { 0.0 } else { 0.06 * smoothstep(1.1 * walled, 1.8 * walled, length(sub(p, heart))) }
        };
        let mut way = wandering(&natural(&path, 0.045), (1.6, 0.5), site.seed, swing);
        let own = Line::new(way.clone()).length();
        let mut gone = 0.0;
        for pair in line[k..].windows(2) {
            gone += length(sub(pair[1], pair[0]));
            if gone > 7.0 {
                break;
            }
            way.push(pair[1]);
        }
        mains.push(Main {
            line: Line::new(way),
            own,
            other: link.other.clone(),
            rank: link.rank,
            leaves: Some(leaves_at),
        });
    }
    // A town no road of the network reaches still has its roads out, to its fields and villages and on: one on the
    // far side of the one it has, or two across its land.
    for _ in 0..6 {
        if mains.len() >= 2 {
            break;
        }
        let angle = match mains.first() {
            Some(m) => angle_of(heart, m.line.at(1.0).0) + PI + rng.range(-0.5, 0.5),
            None => rng.range(0.0, TAU),
        };
        let to = add(heart, mul([angle.cos(), angle.sin()], circle));
        let path = route(heart, to, 0.1, |p, q| cost(p, q, &trodden));
        if path.len() < 2 || length(sub(path[path.len() - 1], heart)) < 0.7 * circle {
            continue;
        }
        tread_all(&path, &mut trodden);
        let way = natural(&path, 0.045);
        let own = Line::new(way.clone()).length();
        mains.push(Main { line: Line::new(way), own, other: None, rank: VICINALE, leaves: None });
    }

    // A town by a river has its bridge, the road over it straight from its heart square across the stream where the
    // river runs nearest (the user, 20 November: bridges "should meet the closest point across the river, diagonal
    // bridges do not make sense"), on to where its quarter across stands a way off the water, then on its way: the
    // road of its own that crossed the river nearest, or one of its own over to the far bank.
    let clear_of_river = (0.3 * walled).max(0.4);
    let away_from_river = |p: P2| {
        ground.buildable(&first, p, 0.15)
            && (0..16).all(|k| {
                let a = TAU * k as f32 / 16.0;
                (1..=6).all(|r| !ground.river(add(p, mul([a.cos(), a.sin()], clear_of_river * r as f32 / 6.0))))
            })
    };
    let river_way = (0..144)
        .filter_map(|k| {
            let a = TAU * k as f32 / 144.0;
            let d = [a.cos(), a.sin()];
            (1..(1.3 * walled / 0.02) as usize)
                .map(|s| s as f32 * 0.02)
                .find(|r| ground.river(add(heart, mul(d, *r))))
                .map(|r| (r, d))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let mut bridge_main: Option<usize> = None;
    if let Some((reach, d)) = river_way {
        let along = |t: f32| add(heart, mul(d, t));
        let mut bank = reach;
        while bank < reach + 1.5 && ground.river(along(bank)) {
            bank += 0.02;
        }
        let mut f = bank + 0.2;
        while f < bank + 0.4 + 1.5 * clear_of_river && !away_from_river(along(f)) {
            f += 0.03;
        }
        let far = along(if away_from_river(along(f)) { f } else { bank + 0.2 });
        // The road it carries on: the one of its own that crossed nearest, from a way past the far bank.
        let crossing = |m: &Main| -> Option<f32> {
            let mut a = 0.0;
            while a < m.line.length().min(m.own) && length(sub(m.line.at(a).0, heart)) < 1.6 * walled {
                if ground.river(m.line.at(a).0) {
                    return Some(a);
                }
                a += 0.02;
            }
            None
        };
        // Every road of its own that crossed the river near it goes over by its bridge, as a town's roads came to
        // its bridge, and on from the far bank its own way; the nearest crossing's is the bridge's road.
        let mut crossing_ones: Vec<(usize, f32)> =
            (0..mains.len()).filter_map(|i| crossing(&mains[i]).map(|a| (i, a))).collect();
        crossing_ones.sort_by(|x, y| x.1.total_cmp(&y.1));
        let beyond = length(sub(far, heart)) + 0.3;
        let over = |to: P2, rest: Vec<P2>, trodden: &HashSet<(i32, i32)>| -> Option<Line> {
            let on = route(far, to, 0.1, |p, q| cost(p, q, trodden));
            if on.len() < 2 || length(sub(on[on.len() - 1], to)) > 0.3 {
                return None;
            }
            let steps = (length(sub(far, heart)) / 0.08).ceil() as usize;
            let mut points: Vec<P2> = (0..=steps).map(|s| lerp(heart, far, s as f32 / steps as f32)).collect();
            points.extend(natural(&on, 0.045).into_iter().skip(1));
            points.extend(rest);
            Some(Line::new(points))
        };
        if crossing_ones.is_empty()
            && let Some(line) = over(add(heart, mul(d, circle.max(beyond + 0.5))), Vec::new(), &trodden)
        {
            tread_all(&line.points, &mut trodden);
            let own = line.length();
            mains.push(Main { line, own, other: None, rank: VICINALE, leaves: None });
            bridge_main = Some(mains.len() - 1);
        }
        for (i, a) in crossing_ones {
            let m = &mains[i].line;
            let mut b = a;
            while b < m.length() && (ground.river(m.at(b).0) || length(sub(m.at(b).0, heart)) < beyond) {
                b += 0.03;
            }
            let k = m.lengths.partition_point(|l| *l <= b);
            let (to, rest) = (m.at(b).0, m.points[k..].to_vec());
            if let Some(line) = over(to, rest, &trodden) {
                tread_all(&line.points, &mut trodden);
                let old = mains[i].line.length();
                mains[i].own = (mains[i].own - (old - line.length())).max(length(sub(far, heart)) + 0.5);
                mains[i].line = line;
                bridge_main.get_or_insert(i);
            }
        }
    }
    // The neighbors' counties it may grow into: those of the towns its main roads lead to, near the roads.
    let mut held = Land::own(site, ground);
    {
        let r = (ALONG / Share::CELL).ceil() as i32;
        for m in &mains {
            let mut a = 0.0;
            while a <= m.line.length() {
                let (i, j) = Share::cell(m.line.at(a).0);
                for di in -r..=r {
                    for dj in -r..=r {
                        if ((di * di + dj * dj) as f32).sqrt() * Share::CELL <= ALONG {
                            held.near.insert((i + di, j + dj));
                        }
                    }
                }
                a += Share::CELL;
            }
        }
        for other in mains.iter().filter_map(|m| m.other.as_ref()) {
            if other.county != site.county && held.shares.iter().all(|s| s.county != other.county) {
                held.shares.push(Share { county: other.county, seat: ground.local(other.at), pull: pull(&other.size) });
            }
        }
    }
    let land = &held;

    // How it grew: the cost of reaching each point of its land from its heart; its old town all that its people
    // fill, nearest first.
    let roads: Vec<Vec<P2>> = mains.iter().map(|m| m.line.points.clone()).collect();
    let lie = Lie::new(ground, land, heart, extent, site.seed, &roads, site.is_town, waterfront);
    let start = lie.index(heart)?;
    // The old town grew along its main streets too, though less than its borghi did along the roads.
    // A walled small town of `places.bin` (a terra murata) grew round its piazza within one circuit, its walls
    // rounded on its hilltop or about its square, not drawn out along its roads into a star.
    let murata = site.is_town && site.walls > 0;
    let plain = lie.spread(
        &[(start, 0.0)],
        if murata {
            0.9
        } else if small {
            0.4
        } else {
            0.7
        },
    );
    let mut level = {
        let mut costs: Vec<f32> =
            (0..plain.len()).filter(|k| lie.kind[*k] == LAND && plain[*k].is_finite()).map(|k| plain[k]).collect();
        costs.sort_by(f32::total_cmp);
        let wanted = (PI * walled * walled / (lie.cell * lie.cell)) as usize;
        *costs.get(wanted.min(costs.len().checked_sub(1)?))?
    };
    // Its old town about its heart; across the river, where a main road lands on the far bank near enough, a
    // quarter of its own about its bridgehead, its own little square at the bridge's foot. As much as its people
    // fill: where its rivers hem a quarter in, it grows on further elsewhere.
    // Where the bridge's road lands on the far bank, and the heart of the quarter across: on along the road to where
    // the ground is dry a way off the river, as the old town's own heart is.
    let landings: Vec<(P2, P2)> = mains
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) == bridge_main)
        .filter_map(|(_, m)| {
            let mut wet_seen = false;
            let mut a = 0.0;
            while a < m.line.length().min(m.own) {
                if ground.river(m.line.at(a).0) {
                    wet_seen = true;
                } else if wet_seen {
                    let landing = m.line.at(a + 0.2).0;
                    let mut b = a + 0.2;
                    while b < (a + 0.4 + 1.5 * clear_of_river).min(m.line.length()) && !away_from_river(m.line.at(b).0)
                    {
                        b += 0.03;
                    }
                    let own_heart = if away_from_river(m.line.at(b).0) { m.line.at(b).0 } else { landing };
                    return Some((landing, own_heart));
                }
                a += 0.02;
            }
            None
        })
        .filter(|(landing, _)| lie.at(&plain, *landing) < 0.75 * level && !ground.river(*landing))
        .collect();
    // A town not small grows from both banks at once, as one town (the user, 20 November, of Verona, Florence and
    // Pavia half empty across their rivers: "Since both sides are the same city, they should be equally
    // developed"): its old town from its heart and the quarter across from its own, both as far as the same cost
    // of growing; a small town grows from its heart only, and across its bridge only as far as that reaches.
    let both = !small && !landings.is_empty();
    let grown_from: Vec<f32> = if both {
        // The old town on the seat's bank is the greater, the quarter across the bridge a lesser one in its own style:
        // it starts some way behind (the user: both banks built alike, but Florence's walled city north of the Arno
        // was some two thirds of the whole, the Oltrarno the rest).
        let mut from = vec![(start, 0.0)];
        let behind = own.and_then(|p| p.far_bank).unwrap_or(FAR_BANK);
        from.extend(landings.iter().filter_map(|(_, h)| lie.index(*h)).map(|k| (k, behind * walled)));
        let field = lie.spread(&from, 0.7);
        let mut costs: Vec<f32> =
            (0..field.len()).filter(|k| lie.kind[*k] == LAND && field[*k].is_finite()).map(|k| field[k]).collect();
        costs.sort_by(f32::total_cmp);
        let wanted = (PI * walled * walled / (lie.cell * lie.cell)) as usize;
        level = *costs.get(wanted.min(costs.len().checked_sub(1)?))?;
        field
    } else {
        plain.clone()
    };
    let rays = Rays::new(&lie, &grown_from, heart, extent);
    let target = PI * walled * walled;
    // A small town whose walls are surveyed (`towns-1490.json`, OpenStreetMap): its circuit read out round its heart
    // ray by ray, at the town's own size (as great as its people make it), with its main street.
    let (lat0, lon0) = ground.lat_lon(heart);
    let metres = |[lon, lat]: [f32; 2]| -> P2 {
        let r = 40_075_000.0 / TAU;
        [(lon - lon0).to_radians() * r * lat0.to_radians().cos(), -(lat - lat0).to_radians() * r]
    };
    // (About the surveyed town's own middle, set on the town's heart: GeoNames' point may stand a little off it.)
    let middle_m = own.filter(|_| site.is_town).map(|p| {
        let from: &[[f32; 2]] = if p.walls.len() >= 8 { &p.walls } else { &p.spine };
        let sum = from.iter().map(|w| metres(*w)).fold([0.0, 0.0], add);
        mul(sum, 1.0 / from.len().max(1) as f32)
    });
    let placed = |w: [f32; 2]| sub(metres(w), middle_m.unwrap_or([0.0, 0.0]));
    let surveyed: Option<(Vec<f32>, f32)> =
        own.filter(|p| site.is_town && (p.walls.len() >= 8 || p.spine.len() >= 2)).map(|p| {
            let mut ring = vec![0.0f32; Rays::COUNT];
            if p.walls.len() >= 8 {
                for m in p.walls.iter().map(|w| placed(*w)) {
                    let k =
                        ((m[1].atan2(m[0]).rem_euclid(TAU) / TAU * Rays::COUNT as f32).round() as usize) % Rays::COUNT;
                    ring[k] = ring[k].max(length(m));
                }
            }
            if p.spine.len() >= 2 {
                // Its walls not surveyed (or in part only): round its main street as its ridge carries it, some a
                // sixth of the street's length either side of it (Montepulciano some 1,300 by 350 metres along its
                // Corso); where its walls are surveyed in part, the circuit takes its main street in as well.
                let line: Vec<P2> = p.spine.iter().map(|w| placed(*w)).collect();
                let long: f32 = line.windows(2).map(|w| length(sub(w[1], w[0]))).sum();
                let wide = if p.walls.len() >= 8 { 0.12 } else { 0.13 } * long;
                // (The ground read where the street truly runs: metres off the town's middle, at its true size.)
                let per_unit = ground.metres_a_unit(heart).max(1.0);
                let at_ground = |m: P2| add(heart, mul(m, 1.0 / per_unit));
                let fall = |foot: P2, n: P2| {
                    ground.metres(at_ground(foot)) - ground.metres(at_ground(add(foot, mul(n, wide))))
                };
                let shape = along_ridge(&line, wide, site.seed, &fall);
                for (r, s) in ring.iter_mut().zip(&shape) {
                    *r = r.max(*s);
                }
            }
            // Rays no stretch of wall was read on take their neighbours' reach.
            let known: Vec<usize> = (0..Rays::COUNT).filter(|k| ring[*k] > 0.0).collect();
            let filled: Vec<f32> = (0..Rays::COUNT)
                .map(|k| {
                    if ring[k] > 0.0 {
                        return ring[k];
                    }
                    let after = known.iter().copied().find(|j| *j > k).unwrap_or(known[0] + Rays::COUNT);
                    let before = known
                        .iter()
                        .rev()
                        .copied()
                        .find(|j| *j < k)
                        .map_or(known[known.len() - 1] as i32 - Rays::COUNT as i32, |j| j as i32);
                    let t = (k as i32 - before) as f32 / (after as i32 - before) as f32;
                    ring[before.rem_euclid(Rays::COUNT as i32) as usize] * (1.0 - t) + ring[after % Rays::COUNT] * t
                })
                .collect();
            let ring = smoothed(&filled, 1);
            let area: f32 = ring.iter().map(|r| 0.5 * r * r * TAU / Rays::COUNT as f32).sum();
            let per_m = walled / (area / PI).sqrt().max(1.0);
            (ring.iter().map(|r| r * per_m).collect(), per_m)
        });
    let mut ridge_axis: Option<P2> = None;
    let mut quarters: Vec<Quarter> = Vec::new();
    for attempt in 0..4 {
        // (Not where the water or the slopes leave it far less than its walls held: a seat as small as its evidence
        // makes it is built all the same, Empoli's few hectares as Volterra's.)
        let least = (0.6 * walled).min(if site.is_town { 0.22 } else { 0.4 });
        quarters = vec![Quarter::at_least(&rays, heart, level, 1.0, least)?];
        for (landing, own_heart) in &landings {
            // (Where history gives the quarter its share, it grows from its bridgehead, along the river and up
            // the slope behind, as Florence's Oltrarno did.)
            let at = if both && own.and_then(|p| p.far_share).is_none() { *own_heart } else { *landing };
            let taken_already = quarters.iter().any(|q| q.outside(at) < 0.3);
            if !taken_already && !ground.river(at) {
                let rays_here = Rays::new(&lie, &grown_from, at, extent);
                let rank = if both { 0.92 } else { 0.75 };
                if let Some(q) = Quarter::new(&rays_here, at, level, rank) {
                    quarters.push(q);
                }
            }
        }
        if site.is_town && quarters.len() == 1 {
            // Its circuit as such walls ran: a rounded line along the brow of its hill or about its square, giving
            // a little here and there (Monteriggioni, Montepulciano, Lucignano, Cittadella), never a star.
            let q = &mut quarters[0];
            let wander: Vec<f32> = (0..Rays::COUNT)
                .map(|k| {
                    let a = TAU * k as f32 / Rays::COUNT as f32;
                    1.0 + 0.3 * (smooth2(1.3 * a.cos() + 3.0, 1.3 * a.sin() + 5.0, site.seed ^ 0x3a11) - 0.5)
                        + 0.1 * (smooth2(3.1 * a.cos() + 9.0, 3.1 * a.sin() + 1.0, site.seed ^ 0x3a12) - 0.5)
                })
                .collect();
            // Drawn out along its hill's ridge where it stands on one (San Gimignano, Colle Alta, Montepulciano,
            // Cortona along their brows), else a little along the street that runs through it from gate to gate.
            let height = |d: P2, r: f32| ground.metres(add(heart, mul(d, r)));
            let mut ridge = ([1.0f32, 0.0f32], f32::NEG_INFINITY, f32::INFINITY);
            for k in 0..18 {
                let a = PI * k as f32 / 18.0;
                let d = [a.cos(), a.sin()];
                let score = [0.7, 1.1, 1.5]
                    .iter()
                    .map(|f| height(d, f * walled) + height(mul(d, -1.0), f * walled))
                    .sum::<f32>();
                if score > ridge.1 {
                    ridge = (d, score, ridge.2);
                }
                ridge.2 = ridge.2.min(score);
            }
            let drop = (ridge.1 - ridge.2) / 6.0;
            let through = {
                let ways: Vec<P2> = mains
                    .iter()
                    .filter(|m| m.line.length() > 0.2)
                    .map(|m| unit(sub(m.line.at((0.8 * walled).min(m.line.length())).0, heart)))
                    .collect();
                let mut best = (None, 0.0);
                for (i, a) in ways.iter().enumerate() {
                    for b in &ways[i + 1..] {
                        if -dot(*a, *b) > best.1 {
                            best = (Some(unit(sub(*a, *b))), -dot(*a, *b));
                        }
                    }
                }
                best.0
            };
            let lean = hash(site.seed as i32, 0x51, 0x7a3);
            // (A hill town long along its ridge: San Gimignano some 1,100 by 450 metres, Montepulciano 1,300 by 350.)
            let (axis, aspect) = if drop > 12.0 {
                (ridge.0, 1.8 + 0.4 * lean + ((drop - 12.0) / 80.0).min(1.0) * 1.0)
            } else if let Some(t) = through {
                (t, 1.4 + 0.5 * lean)
            } else {
                (ridge.0, 1.3 + 0.3 * lean)
            };
            let (long, short) = (aspect.sqrt(), 1.0 / aspect.sqrt());
            let round = smoothed(&q.walls, 7);
            let axis = match own.filter(|p| p.spine.len() >= 2) {
                Some(p) => unit(sub(placed(p.spine[p.spine.len() - 1]), placed(p.spine[0]))),
                None => axis,
            };
            ridge_axis = Some(axis);
            let wet_at = |k: usize| match rays.reach(k, f32::INFINITY) {
                (r, true) => (r - 0.1).max(0.25),
                _ => f32::INFINITY,
            };
            // (An open town keeps the outline its roads drew; only its main street runs along its long way.)
            if !murata {
                // (nothing to redraw)
            } else if let Some((ring, _)) = &surveyed {
                q.walls = (0..Rays::COUNT).map(|k| ring[k].min(wet_at(k)).max(0.2)).collect();
            } else {
                // Along its crest as the ground runs (the contour just below it), never a capsule: the crest found
                // across the town at each step along its long way, a little wandering; the circuit round it as wide
                // as the ground lets it be on each side (`along_ridge`), as great as its people make it.
                let side = turn(axis);
                let area_of = |ring: &[f32]| ring.iter().map(|r| 0.5 * r * r * TAU / Rays::COUNT as f32).sum::<f32>();
                let r0 = (area_of(&round) / PI).sqrt();
                let (half, wide) = (r0 * long, 0.85 * r0 * short);
                // (Its two ends reach out unevenly from its heart.)
                let (behind, ahead) = (
                    half * (0.75 + 0.5 * hash(site.seed as i32, 3, 0x5e3)),
                    half * (0.75 + 0.5 * hash(site.seed as i32, 4, 0x5e3)),
                );
                let n = 24;
                let mut crest: Vec<(f32, f32)> = (0..=n)
                    .map(|i| {
                        let t = -behind + (ahead + behind) * i as f32 / n as f32;
                        let base = add(heart, mul(axis, t));
                        let best = (-5..=5)
                            .map(|j| j as f32 / 5.0 * 0.35 * wide)
                            .max_by(|a, b| {
                                let h = |o: f32| ground.metres(add(base, mul(side, o))) - 30.0 * (o / wide).powi(2);
                                h(*a).total_cmp(&h(*b))
                            })
                            .unwrap_or(0.0);
                        (t, best + 0.3 * wide * (smooth2(t * 1.9 / r0, 0.7, site.seed ^ 0x5e2) - 0.5))
                    })
                    .collect();
                for _ in 0..2 {
                    let o: Vec<f32> = crest.iter().map(|x| x.1).collect();
                    for i in 1..crest.len() - 1 {
                        crest[i].1 = 0.25 * o[i - 1] + 0.5 * o[i] + 0.25 * o[i + 1];
                    }
                }
                let line: Vec<P2> = crest
                    .iter()
                    .map(|(t, o)| add(mul(axis, *t), mul(side, o * smoothstep(0.0, 0.3 * r0, t.abs()))))
                    .collect();
                let fall = |foot: P2, n: P2| {
                    ground.metres(add(heart, foot)) - ground.metres(add(heart, add(foot, mul(n, wide))))
                };
                let shape = along_ridge(&line, wide, site.seed, &fall);
                let k = (area_of(&round) / area_of(&shape).max(1e-4)).sqrt();
                q.walls = (0..Rays::COUNT)
                    .map(|i| (shape[i] * k * (0.97 + 0.06 * wander[i])).min(wet_at(i)).max(0.2))
                    .collect();
            }
        }
        let got: f32 = quarters.iter().map(Quarter::area).sum();
        if got > 0.85 * target || attempt == 3 {
            break;
        }
        level *= (target / got.max(0.1)).sqrt().clamp(1.05, 1.6);
    }
    // Where history gives the quarter across the river its share of the walled town (Florence's Oltrarno some
    // quarter of it, along the river and up the slope of San Giorgio and Boboli behind), each quarter grown as far
    // as its share of what they hold together.
    if let Some(share) = own.and_then(|p| p.far_share).filter(|_| quarters.len() > 1) {
        let total: f32 = quarters.iter().map(Quarter::area).sum();
        // The quarter across no deeper from its river than a band along it (the Oltrarno some 600 to 900 metres from
        // the Arno to the walls on the hill, along nearly all the town's length of river).
        let depth = 0.36 * walled;
        let fit = |rays: &Rays, at: P2, rank: f32, want: f32, band: Option<P2>| -> Option<Quarter> {
            let make = |level: f32| {
                Quarter::new(rays, at, level, rank).map(|mut q| {
                    if let Some(n) = band {
                        for (k, r) in q.walls.iter_mut().enumerate() {
                            // Its walls' line wandering as the land took it, up the hill here and there.
                            let a = TAU * k as f32 / Rays::COUNT as f32;
                            let wander =
                                0.8 + 0.45 * smooth2(1.6 * a.cos() + 7.0, 1.6 * a.sin() + 3.0, site.seed ^ 0x0175);
                            *r = r.min(depth * wander / dot(ray(k), n).abs().max(0.08)).max(0.25);
                        }
                        q.walls = smoothed(&q.walls, 2);
                    }
                    q
                })
            };
            let (mut low, mut high) = (0.0f32, 4.0 * level);
            for _ in 0..24 {
                let mid = 0.5 * (low + high);
                if make(mid).map_or(0.0, |q| q.area()) < want {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            make(high)
        };
        let across = quarters.len() - 1;
        let mut refit: Vec<Quarter> = Vec::new();
        if let Some(q) = fit(&rays, heart, quarters[0].rank, (1.0 - share) * total, None) {
            refit.push(q);
            for q in &quarters[1..] {
                let rays_here = Rays::new(&lie, &grown_from, q.heart, extent);
                let away = unit(sub(q.heart, heart));
                if let Some(q) = fit(&rays_here, q.heart, q.rank, share * total / across as f32, Some(away)) {
                    refit.push(q);
                }
            }
        }
        if refit.len() == quarters.len() {
            quarters = refit;
        }
    }
    // The circuits of its walls: one round all its quarters and the river between them; a quarter it does not
    // reach (none, as a rule) walled on its own.
    let mut circuits: Vec<Vec<P2>> = {
        let tolerance = if site.is_town { 0.018 } else { 0.04 + 0.012 * walled };
        let one = circuit(ground, &quarters).map(|line| corners_of(&line, tolerance));
        let mut all: Vec<Vec<P2>> = one.iter().cloned().collect();
        for q in &quarters {
            if !one.as_ref().is_some_and(|c| within(c, q.heart)) {
                let line: Vec<P2> = (0..Rays::COUNT).map(|k| q.wall_point(k, 0.0)).collect();
                all.push(corners_of(&line, tolerance));
            }
        }
        all
    };
    // Laid out as it stood: its walls where they ran, both banks within one circuit (the user, 2 December: "Follow the
    // walls on both sides of Arno"); the town on the seat's bank about its heart, the quarter across about its own,
    // each out to the walls or to the river's embankment.
    if let (Some(l), Some(s)) = (laid, &survey) {
        let ring = s.line(&l.walls);
        let reach = |from: P2| -> Vec<f32> {
            (0..Rays::COUNT)
                .map(|k| {
                    let d = ray(k);
                    let mut r = 0.0;
                    while r < 9.0 {
                        let p = add(from, mul(d, r + 0.01));
                        if !within(&ring, p) || ground.embanked_water(p) {
                            break;
                        }
                        r += 0.01;
                    }
                    r.max(0.02)
                })
                .collect()
        };
        let far = s.place(l.far_heart);
        quarters = vec![
            Quarter { heart, walls: reach(heart), rank: 1.0 },
            Quarter { heart: far, walls: reach(far), rank: 0.92 },
        ];
        circuits = vec![ring];
    }
    let in_walls = |p: P2| circuits.iter().any(|c| within(c, p));
    #[cfg(test)]
    CIRCUITS.with(|c| *c.borrow_mut() = circuits.clone());
    let walls_ring = quarters[0].walls.clone();

    // The town laid out in order (the user, 20 November, of towns laid in wedges about their hearts: "there is no
    // order at all! The city settlements must be organized, there should be rows, blocks"): its Roman core on a grid
    // (as the Roman grids still order Verona, Pavia, Turin, Piacenza and Florence's heart) along its bridge's road,
    // square across its river, or else along its road to the greatest town it leads to; across the river the same
    // grid goes on about the quarter there. Its main streets run out along the grid's lines through its heart (the
    // cardo and the decumanus) to the core's edge, then out to their gates (`spoked`); where the core reaches the
    // walls, round inside them (`gridded`).
    let axis = match (laid, bridge_main, river_way) {
        // Laid out as it stood: along its castrum's decumanus (Florence's Via Strozzi and Via del Corso).
        (Some(l), _, _) => survey.as_ref().map_or(Survey::way(l.grid), |s| s.way_at(l.castrum_at, l.grid)),
        (_, Some(_), Some((_, d))) => d,
        _ => mains
            .iter()
            .max_by(|a, b| {
                let pop = |m: &Main| m.other.as_ref().map_or(0.0, |o| o.size.people);
                pop(a).total_cmp(&pop(b))
            })
            .map_or([1.0, 0.0], |m| unit(sub(m.line.at(0.8).0, heart))),
    };
    let arms = [axis, turn(axis), mul(axis, -1.0), mul(turn(axis), -1.0)];
    let inner = |q: &Quarter| q.walls.iter().map(|r| r - 0.1).collect::<Vec<f32>>();
    // Its Roman core about its heart (nearly every seat of Italy's north and middle was a Roman town on its grid),
    // some 700 m a side as Mediolanum's, Turin's and Pavia's were: in a lesser town all its walls hold, in Milan a
    // third of the way out, in Florence less.
    let half = {
        // Room in it about the heart's square for the palace and the cathedral facing it.
        let room =
            if size > 5.5 { (0.21 + 0.012 * size) * SQUARE + 0.62 * GRAND + RING + MAIN + 0.05 * FINE } else { 0.0 };
        // A lesser town of 1490 had hardly outgrown its Roman grid (Turin, Pavia, Piacenza, Verona in the Adige's
        // bend): its core nearly all its walls hold; only a great city spread far past it (Milan, Florence, Bologna).
        let share = 0.62 + (0.36 - 0.62) * smoothstep(1.9, 2.8, walled);
        let h = rng.range(0.68, 0.82).max(share * walled).max(room);
        let w = h * rng.range(0.78, 0.95);
        // Where its castrum is known, at its own size (Florence's some 500 by 400 metres about the Mercato Vecchio,
        // its forum: the Duomo and the Signoria stood outside it, as they do here).
        match own.and_then(|p| p.castrum) {
            Some([long, wide]) => {
                let per_m = survey.as_ref().map_or(ENLARGED / ground.metres_a_unit(heart), |s| s.per_m);
                (0.5 * long * per_m, 0.5 * wide * per_m)
            }
            None => (h, w),
        }
    };
    let centre = match (laid, &survey, river_way) {
        (Some(l), Some(s), _) => s.place(l.castrum_at),
        (_, _, Some((reach, d))) => {
            let out = Wheel::reach(half, axis, d);
            sub(heart, mul(d, (out - (reach - 0.1)).clamp(0.0, out - 0.2)))
        }
        _ => heart,
    };
    let wheel =
        Wheel { heart, centre, axis, half, ring: inner(&quarters[0]), shape: smoothed(&inner(&quarters[0]), 12) };
    // The core's grid, its streets through every quarter's heart (laid out over all its walls hold, used where the
    // core and the quarters across the river are).
    let grid = {
        let hearts: Vec<P2> = quarters.iter().map(|q| q.heart).collect();
        let reach = circuits.iter().flatten().map(|p| length(sub(*p, heart))).fold(0.0, f32::max) + 0.3;
        Grid::new(heart, axis, &hearts, reach, &mut rng)
    };
    // The line of the walls the town outgrew (a share of its last walls' radius), where its streets out to the
    // gates left the old town by its old gates.
    let old_walls = own.and_then(|p| p.old_walls).filter(|_| !radial && !small);
    // A terra murata is laid along its main street, from gate to gate along its ridge (or its long way): San
    // Gimignano's Via San Giovanni and Via San Matteo through its two piazzas, Montepulciano's Corso up to the Piazza
    // Grande, Cortona's Via Nazionale level along the slope. Where it is surveyed, as it runs; else along the crest.
    let spine: Option<Line> = ridge_axis.filter(|_| site.is_town && quarters.len() == 1).and_then(|axis| {
        let ring = &quarters[0].walls;
        let inside = |p: P2| within_ring(heart, ring, p) > 0.03;
        if let (Some(p), Some((_, per_m))) = (own.filter(|p| p.spine.len() >= 2), &surveyed) {
            let points: Vec<P2> = p.spine.iter().map(|w| add(heart, mul(placed(*w), *per_m))).collect();
            let fine = natural(&points, 0.03);
            let kept: Vec<P2> = fine.into_iter().filter(|q| inside(*q)).collect();
            if kept.len() >= 3 {
                return Some(Line::new(kept));
            }
        }
        let side = turn(axis);
        let reach = |d: P2| radius_at(ring, angle_of(heart, add(heart, d)));
        let (ahead, behind) = (reach(axis), reach(mul(axis, -1.0)));
        let across = 0.3 * reach(side).min(reach(mul(side, -1.0)));
        let n = ((ahead + behind) / 0.035).ceil().max(4.0) as usize;
        let mut offsets: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let t = -behind + (ahead + behind) * i as f32 / n as f32;
                let base = add(heart, mul(axis, t));
                // Along the crest: the highest ground across the town here, a little wandering.
                let best = (-6..=6)
                    .map(|j| j as f32 / 6.0 * across)
                    .max_by(|a, b| {
                        let h = |o: f32| ground.metres(add(base, mul(side, o))) - 40.0 * (o / across.max(0.05)).powi(2);
                        h(*a).total_cmp(&h(*b))
                    })
                    .unwrap_or(0.0);
                (t, best + 0.25 * across * (smooth2(t * 2.5, 0.3, site.seed ^ 0x5e1) - 0.5))
            })
            .collect();
        for _ in 0..3 {
            let o: Vec<f32> = offsets.iter().map(|x| x.1).collect();
            for i in 1..offsets.len() - 1 {
                offsets[i].1 = 0.25 * o[i - 1] + 0.5 * o[i] + 0.25 * o[i + 1];
            }
        }
        // Through the piazza at its heart.
        let points: Vec<P2> = offsets
            .iter()
            .map(|(t, o)| add(heart, add(mul(axis, *t), mul(side, o * smoothstep(0.0, 0.25, t.abs())))))
            .filter(|q| inside(*q))
            .collect();
        (points.len() >= 3).then(|| Line::new(points))
    });
    let mut taken_lanes: Vec<(usize, i32)> = Vec::new();
    let mut spokes: Vec<Spoke> = Vec::new();
    // Laid out as it stood: each main road in from its gate along the town's own street to the heart (Florence's
    // Via San Gallo, Via de' Ginori and Borgo San Lorenzo from Porta San Gallo; Via Romana, Via de' Guicciardini, the
    // Ponte Vecchio and Por Santa Maria from Porta Romana), the gate the one where it leaves the walls.
    if let (Some(l), Some(s)) = (laid, &survey) {
        let ring = &circuits[0];
        let closed: Vec<P2> = ring.iter().chain(ring.first()).copied().collect();
        let gates: Vec<P2> = l.gates.iter().map(|g| s.place(g.at)).collect();
        let mut used = vec![false; gates.len()];
        for m in &mut mains {
            let mut a = 0.0;
            while a < m.line.length() && within(ring, m.line.at(a).0) {
                a += 0.02;
            }
            if a >= m.line.length() {
                continue;
            }
            let x = m.line.at(a).0;
            // Its gate: the one whose road led where it leads (the road to Siena and Rome by Porta Romana, to Bologna
            // by Porta San Gallo: `towns-1490.json`'s `toward`), or else the nearest where it leaves the walls (the
            // user, 3 December: "the tip of the wall and the main road do not meet. In reality Porta Romana is the
            // end point and the road passes through it").
            let far = sub(m.line.at((m.own + 2.0).min(m.line.length())).0, heart);
            let by_way = (0..gates.len())
                .filter_map(|g| {
                    let [lon, lat] = l.gates[g].toward?;
                    Some((g, dot(unit(far), unit(sub(ground.at_lon_lat(lon, lat), heart)))))
                })
                .filter(|(_, d)| *d > 0.6)
                .max_by(|x, y| x.1.total_cmp(&y.1))
                .map(|(g, _)| g);
            let Some(g) = by_way.or_else(|| {
                (0..gates.len())
                    .filter(|g| length(sub(gates[*g], x)) < 1.5)
                    .min_by(|i, j| length(sub(gates[*i], x)).total_cmp(&length(sub(gates[*j], x))))
            }) else {
                continue;
            };
            used[g] = true;
            let mut points = s.line(&l.gates[g].street);
            // Out through the gate's arch the way its street came, then on over the land to the road it was, well
            // clear of the walls: never along their outside.
            let n = points.len();
            let way = unit(sub(points[n - 1], points[n.saturating_sub(3).min(n - 2)]));
            let lead: Vec<P2> = (1..=5).map(|k| add(gates[g], mul(way, 0.06 * k as f32))).collect();
            let from = lead[lead.len() - 1];
            let mut j = m.line.lengths.partition_point(|l| *l <= a);
            while j + 1 < m.line.points.len() {
                let p = m.line.points[j];
                if away(&closed, p) > 0.7 && length(sub(p, gates[g])) > 0.9 {
                    break;
                }
                j += 1;
            }
            let to = m.line.points[j];
            let path = route(from, to, 0.08, |p, q| {
                if within(ring, q) || away(&closed, q) < 0.12 { None } else { cost(p, q, &trodden) }
            });
            points.extend(lead);
            if path.len() >= 2 && length(sub(path[path.len() - 1], to)) < 0.2 {
                points.extend(natural(&path, 0.045).into_iter().skip(1));
            }
            points.extend(m.line.points[j..].iter().copied());
            let line = Line::new(points);
            m.own = (m.own - (m.line.length() - line.length())).max(0.0);
            m.line = line;
        }
        // Every gate had its road out, the network's or a lesser one to the villages and the hills (the user, of
        // pass 3: only one street went out through the north): on from the gate the way its street came, a while.
        for g in (0..gates.len()).filter(|g| !used[*g]) {
            let mut points = s.line(&l.gates[g].street);
            let n = points.len();
            if n < 2 {
                continue;
            }
            let way = unit(sub(points[n - 1], points[n.saturating_sub(3)]));
            let out: Vec<P2> = (1..=30).map(|k| add(gates[g], mul(way, 0.05 * k as f32))).collect();
            if out.iter().any(|p| ground.river(*p) || ground.shore(*p) < 0.1) {
                continue;
            }
            let wandering_out = wandering(&natural(&out, 0.045), (1.2, 0.3), site.seed ^ g as u32, |_| 0.03);
            points.extend(wandering_out);
            let line = Line::new(points);
            let own = line.length();
            mains.push(Main { line, own, other: None, rank: VICINALE, leaves: None });
        }
    } else if let Some(spine) = spine.as_ref() {
        // Each road comes in by its gate and on along the main street: by its end where its gate is there, else by a
        // lane (as often a flight of steps) up from its gate to the main street.
        let ring = &quarters[0].walls;
        let along_heart = spine.along(heart);
        let run = |from: f32, to: f32| -> Vec<P2> {
            let mut out = vec![spine.at(from).0];
            for (p, l) in spine.points.iter().zip(&spine.lengths) {
                if (from < to && *l > from && *l < to) || (from > to && *l < from && *l > to) {
                    out.push(*p);
                }
            }
            if from > to {
                out[1..].reverse();
            }
            out.push(spine.at(to).0);
            out
        };
        for (k, m) in mains.iter_mut().enumerate() {
            let Some(out) = m.line.points.iter().position(|p| within_ring(heart, ring, *p) < 0.0) else { continue };
            if out == 0 {
                continue;
            }
            let gate = m.line.points[out - 1];
            let a = spine.along(gate);
            let mut points = vec![heart];
            points.extend(run(along_heart, a));
            let foot = spine.at(a).0;
            let off = length(sub(gate, foot));
            if off > 0.04 {
                let steps = (off / 0.03).ceil() as usize;
                let d = unit(sub(gate, foot));
                for i in 1..steps {
                    let t = i as f32 / steps as f32;
                    let wob = 0.25 * off * (smooth2(t * 3.0, k as f32, site.seed ^ 0x77) - 0.5) * (t * (1.0 - t) * 4.0);
                    points.push(add(lerp(foot, gate, t), mul(turn(d), wob)));
                }
            }
            points.extend(m.line.points[out - 1..].iter().copied());
            points.dedup_by(|a, b| length(sub(*a, *b)) < 1e-4);
            let line = Line::new(points);
            m.own = (m.own - (m.line.length() - line.length())).max(0.0);
            m.line = line;
        }
    } else if !small {
        for m in &mut mains {
            if radial {
                if let Some((line, spoke)) = spoked(&wheel, &arms, &m.line) {
                    m.own = (m.own - (m.line.length() - line.length())).max(0.0);
                    m.line = line;
                    spokes.extend(spoke);
                }
            } else if let Some(line) = outward(&wheel, &arms, &m.line, old_walls, &grid, &mut taken_lanes) {
                m.own = (m.own - (m.line.length() - line.length())).max(0.0);
                m.line = line;
            }
        }
        for q in &quarters[1..] {
            let ring = inner(q);
            for m in &mut mains {
                let a = m.line.along(q.heart);
                if length(sub(m.line.at(a).0, q.heart)) > 0.06 {
                    continue;
                }
                let k = m.line.lengths.partition_point(|l| *l <= a);
                let on = Line::new(std::iter::once(q.heart).chain(m.line.points[k..].iter().copied()).collect());
                if let Some(on) = gridded(q.heart, &ring, &arms, &on) {
                    let mut points = m.line.points[..k].to_vec();
                    points.extend(on.points);
                    let line = Line::new(points);
                    m.own = (m.own - (m.line.length() - line.length())).max(0.0);
                    m.line = line;
                }
            }
        }
    }
    // Its streets bend a little within its walls, and its blocks with them (`Bend`).
    let bend = Bend {
        rings: if small || laid.is_some() {
            Vec::new()
        } else {
            quarters.iter().map(|q| (q.heart, q.walls.clone())).collect()
        },
        seed: site.seed ^ 0x2b3c,
        by: 0.055,
    };
    // Every road square over its river, to its bridge.
    for m in &mut mains {
        let mut points: Vec<P2> = Vec::with_capacity(m.line.points.len());
        for pair in m.line.points.windows(2) {
            let bent = bend.at(pair[0]) != pair[0] || bend.at(pair[1]) != pair[1];
            let steps = if bent { (length(sub(pair[1], pair[0])) / 0.08).ceil().max(1.0) as usize } else { 1 };
            points.extend((0..steps).map(|s| bend.at(lerp(pair[0], pair[1], s as f32 / steps as f32))));
        }
        points.extend(m.line.points.last().map(|p| bend.at(*p)));
        let line = Line::new(squared(ground, &points));
        m.own = (m.own - (m.line.length() - line.length())).max(0.0);
        m.line = line;
    }
    let outside = |p: P2| quarters.iter().map(|q| q.outside(p)).fold(f32::MAX, f32::min);
    let keep_in = |p: P2| if laid.is_some() { in_walls(p) } else { outside(p) < 0.3 };
    let mut streets_in: Vec<Vec<P2>> = mains
        .iter()
        .flat_map(|m| {
            let mut pieces: Vec<Vec<P2>> = vec![Vec::new()];
            for p in &m.line.points {
                if keep_in(*p) {
                    if let Some(piece) = pieces.last_mut() {
                        piece.push(*p);
                    }
                } else if pieces.last().is_some_and(|piece| !piece.is_empty()) {
                    pieces.push(Vec::new());
                }
            }
            pieces.into_iter().filter(|piece| piece.len() >= 2)
        })
        .collect();
    // Laid out as it stood: every gate's street and the other main streets (Florence's Via de' Calzaiuoli, Via
    // Maggio, Via Larga, Via de' Servi ...), each square over the river where it crosses on a bridge.
    if let (Some(l), Some(s)) = (laid, &survey) {
        for line in l.gates.iter().map(|g| &g.street).chain(l.streets.iter().filter(|w| w.main).map(|w| &w.line)) {
            let line = squared(ground, &s.line(line));
            if streets_in.iter().all(|other| other.len() != line.len() || other[0] != line[0]) {
                streets_in.push(line);
            }
        }
    }

    // Its square at the heart where the main streets cross, on the grid; each quarter across the river its own.
    let side = turn(axis);
    // (Milan's piazza before its Duomo was a smaller square crowded by houses in 1490, cleared and widened in the
    // 1860s.)
    let crowded = if own.is_some_and(|p| p.cathedral.is_some()) { 0.6 } else { 1.0 };
    let (half_long, half_wide) = (crowded * (0.16 + 0.012 * size) * SQUARE, crowded * (0.12 + 0.008 * size) * SQUARE);
    let laid_square = |market: bool| -> Vec<Vec<P2>> {
        match (laid, &survey) {
            (Some(l), Some(s)) => l.squares.iter().filter(|q| q.market == market).map(|q| s.line(&q.outline)).collect(),
            _ => Vec::new(),
        }
    };
    let square: Vec<P2> = if let Some(market) = laid_square(true).into_iter().next() {
        market
    } else if small {
        // A small town's piazza is its main street widening, longer than it is wide, to one hand of it.
        let crossroads = mains.len() > 2;
        let long = rng.range(0.17, 0.25) * if crossroads { 0.75 } else { 1.0 } * SMALL_PIAZZA;
        let wide = rng.range(0.08, 0.11) * SMALL_PIAZZA;
        let c = add(heart, mul(side, wide * rng.range(-0.5, 0.5)));
        (0..16)
            .map(|k| {
                let t = TAU * k as f32 / 16.0;
                let wob = 1.0 + 0.45 * (smooth2(2.0 * t.cos() + 3.0, 2.0 * t.sin() + 3.0, site.seed ^ 0x91) - 0.5);
                add(c, add(mul(axis, long * t.cos() * wob), mul(side, wide * t.sin() * wob)))
            })
            .collect()
    } else {
        bend.quad(&framed(heart, axis, side, (-half_long, half_long), (-half_wide, half_wide))).to_vec()
    };
    let squares: Vec<Vec<P2>> = if laid.is_some() {
        laid_square(false)
    } else {
        quarters[1..]
            .iter()
            .map(|q| {
                bend.quad(&framed(
                    q.heart,
                    axis,
                    side,
                    (-0.75 * half_long, 0.75 * half_long),
                    (-0.75 * half_wide, 0.75 * half_wide),
                ))
                .to_vec()
            })
            .collect()
    };

    // Where the grid runs (before its streets' bend): the Roman core, and what the walls hold beyond the old town's
    // own walls' line (the quarters across the river, laid square to it as Florence's Oltrarno was).
    let on_grid = |p: P2| wheel.on_grid(p) || quarters[0].outside(p) > 0.0;
    let on_grid_cell =
        |m: P2| wheel.in_core(m, -0.12) || wheel.thin(angle_of(heart, m)) || quarters[0].outside(m) > 0.0;
    // Within the walls, by `by` at least.
    let closed_circuits: Vec<Vec<P2>> = circuits.iter().map(|c| c.iter().chain(c.first()).copied().collect()).collect();
    let inside_by =
        |p: P2, by: f32| circuits.iter().zip(&closed_circuits).any(|(c, ring)| within(c, p) && away(ring, p) > by);

    // Its river's course within its walls, walked both ways from where it runs nearest the heart (its streets by the
    // river and its bridges are laid along it).
    let course: Option<Line> = match (ground.wet, river_way) {
        (Some(wet), Some((reach, d))) if !small => {
            let start = add(heart, mul(d, reach + 0.02));
            let walk = |sign: f32| -> Vec<P2> {
                let (mut points, mut p, mut last): (Vec<P2>, P2, Option<P2>) = (Vec::new(), start, None);
                for _ in 0..240 {
                    let Some((q, w, _)) = wet.nearest(ground.real(p), 0.6) else { break };
                    let q = ground.local(q);
                    if !in_walls(q) {
                        break;
                    }
                    let w = match last {
                        None => mul(w, sign),
                        Some(l) if dot(w, l) < 0.0 => mul(w, -1.0),
                        Some(_) => w,
                    };
                    points.push(q);
                    last = Some(w);
                    p = add(q, mul(w, 0.04));
                }
                points
            };
            let mut points: Vec<P2> = walk(-1.0).into_iter().rev().collect();
            points.extend(walk(1.0).into_iter().skip(1));
            (points.len() >= 4).then(|| Line::new(points)).filter(|l| l.length() > 0.4)
        }
        _ => None,
    };
    // Its bridges as history had them (`towns-1490.json`, the user, 2 December: "I feel like we should add more
    // bridges to the river cities. I remember that there are many parallel bridges in such places"): within its
    // walls as many as the town had in 1490 (Florence four, Verona four, Pisa three), its roads' own first, the rest
    // where its streets came down to the river, never at an even pitch, each square to the stream and its street on
    // into the town on both banks along the grid's lanes (as Via Maggio runs on from the Ponte Santa Trinita and Por
    // Santa Maria from the Ponte Vecchio).
    // Where a thing of the town's history stood (`towns-1490.json`, its lon and lat), as the town is drawn: some 1.4
    // times its size about its seat (`ENLARGED`); in a river town along the river and out from it as it runs, so what
    // stood across the water stays across it and a bridge on it.
    // Where the file gives the walls' true extent (`extent`: the river's length within them, and how far they stood
    // from it on the seat's bank and across it), along the river and out from it each by how much larger the town is
    // drawn there; so a convent near the walls stands near them, one across the river across it.
    let mpu = ground.metres_a_unit(heart);
    let scales: Option<(f32, f32, f32, f32)> = match (&course, own.and_then(|p| p.extent)) {
        (Some(course), Some([along, near, far])) => {
            let a0 = course.along(heart);
            let (c, w) = course.at(a0);
            let n = turn(w);
            let side = if dot(sub(heart, c), n) >= 0.0 { 1.0 } else { -1.0 };
            let depth = |hand: f32| {
                let mut t = 0.1;
                while t < 6.0 && (in_walls(add(c, mul(n, hand * t))) || ground.river(add(c, mul(n, hand * t)))) {
                    t += 0.02;
                }
                t
            };
            Some((course.length() * mpu / along, depth(side) * mpu / near, depth(-side) * mpu / far, side))
        }
        _ => None,
    };
    let true_place = |at: [f32; 2]| -> P2 {
        if let Some(s) = &survey {
            return s.place(at);
        }
        let q = ground.at_lon_lat(at[0], at[1]);
        match &course {
            Some(course) => {
                let (a, a0) = (course.along(q), course.along(site.at));
                let (c, w) = course.at(a);
                let across = dot(sub(q, c), turn(w));
                let (k_along, k_across) = match scales {
                    Some((k, near, far, side)) => (k, if across * side >= 0.0 { near } else { far }),
                    None => (ENLARGED, ENLARGED),
                };
                let (c, w) = course.at((a0 + k_along * (a - a0)).clamp(0.0, course.length()));
                add(c, mul(turn(w), k_across * across))
            }
            None => add(heart, mul(sub(q, site.at), ENLARGED)),
        }
    };
    let mut bridge_streets: Vec<Vec<P2>> = Vec::new();
    if let (Some(course), Some(listed)) = (&course, own.and_then(|p| p.bridges.as_ref()))
        && let Some(wet) = ground.wet
    {
        let want = listed.drawn;
        let long = course.length();
        let mut have: Vec<f32> = Vec::new();
        for street in &streets_in {
            let real: Vec<P2> = street.iter().map(|p| ground.real(*p)).collect();
            for (at, _, _) in wet.crossings(&real) {
                let at = ground.local(at);
                if in_walls(at) {
                    have.push(course.along(at));
                }
            }
        }
        have.sort_by(f32::total_cmp);
        have.dedup_by(|a, b| (*a - *b).abs() < 0.15);
        let (lo, hi) = (0.25, long - 0.25);
        // Where they stood, if the file says (Florence's four from the Carraia to the Rubaconte), each a road's own
        // where one already crosses near; or else spread along the river within the walls, each a little off its even
        // place, so no two stretches between them are alike.
        let places: Vec<(f32, Span)> = if !listed.list.is_empty() && listed.list.iter().all(|b| b.at.is_some()) {
            listed
                .list
                .iter()
                .filter_map(|b| b.at.map(|at| (course.along(true_place(at)).clamp(lo, hi.max(lo)), Span::of(&b.kind))))
                .collect()
        } else if want > 0 && hi > lo {
            let step = (hi - lo) / want as f32;
            (0..want).map(|k| (lo + step * (k as f32 + 0.5 + rng.range(-0.28, 0.28)), Span::Plain)).collect()
        } else {
            Vec::new()
        };
        let mut wanted: Vec<(f32, Span)> = Vec::new();
        let mut matched = vec![false; places.len()];
        for h in &have {
            if let Some(k) = (0..places.len())
                .filter(|k| !matched[*k])
                .min_by(|a, b| (places[*a].0 - h).abs().total_cmp(&(places[*b].0 - h).abs()))
                .filter(|k| (places[*k].0 - h).abs() < 0.45)
            {
                matched[k] = true;
            }
        }
        for (k, place) in places.iter().enumerate() {
            if !matched[k] && have.iter().all(|h| (place.0 - h).abs() > 0.12) {
                wanted.push(*place);
            }
        }
        let near_streets = Near::new(&streets_in);
        for (s, _) in wanted {
            // Where the river runs straight near its place, not on a bend.
            let bend_at = |s: f32| {
                let (a, b) = (course.at((s - 0.25).max(0.0)).1, course.at((s + 0.25).min(long)).1);
                1.0 - dot(a, b)
            };
            let s = [0.0f32, 0.05, -0.05, 0.1, -0.1, 0.15, -0.15]
                .iter()
                .map(|d| (s + d).clamp(lo, hi.max(lo)))
                .find(|s| bend_at(*s) < 0.01)
                .unwrap_or(s);
            // Square across the river where it stands (the user, 20 November: "bridges should meet the closest point
            // across the river, diagonal bridges do not make sense"), its street on square to it into the town on
            // both banks, until it meets a street of the town's or nears the walls.
            let (q, w) = course.at(s);
            let water = wet.nearest(ground.real(q), 0.6).map_or(0.05, |r| r.2);
            let way = across_river(ground, q, turn(w), water);
            let reach = |hand: f32| -> Vec<P2> {
                let mut points = Vec::new();
                let mut t = 0.0;
                let mut dry = false;
                while t < 0.7 {
                    let p = add(q, mul(way, hand * t));
                    if !inside_by(p, 0.12) && !ground.river(p) {
                        break;
                    }
                    points.push(p);
                    dry |= !ground.river(p) && t > 0.1;
                    if dry && t > 0.25 && near_streets.away(p) < MAIN + 0.02 {
                        break;
                    }
                    t += 0.03;
                }
                points
            };
            let (back, ahead) = (reach(-1.0), reach(1.0));
            if back.len() < 6 || ahead.len() < 6 {
                continue;
            }
            let mut points: Vec<P2> = back.into_iter().rev().collect();
            points.extend(ahead.into_iter().skip(1));
            // Bent with the town's streets away from the water, never on it.
            let bent: Vec<P2> = points
                .iter()
                .map(|p| {
                    let from_river = length(sub(*p, q));
                    lerp(*p, bend.at(*p), smoothstep(0.15, 0.4, from_river))
                })
                .collect();
            bridge_streets.push(squared(ground, &bent));
        }
    }
    let streets_in: Vec<Vec<P2>> = streets_in.into_iter().chain(bridge_streets.iter().cloned()).collect();

    // Its great buildings, each where it belongs if it fits there: the commune's palace and the cathedral on its
    // square, the market on a main street near it, a basilica among the houses, the friars by the walls (the orders
    // came last and settled at the edge), the castle on the walls' highest ground.
    let mut precincts: Vec<Precinct> = Vec::new();
    // The ground each takes: its precinct, or on the grid the cells it fills.
    let mut yards: Vec<[P2; 4]> = Vec::new();
    // A town not laid out as it stood: its great buildings as the evidence gives them (`landmarks-1490.json`), each
    // where it stood as the town is drawn (`true_place`), in the form of its kind (`evidence::Mark::building`); a
    // small town's cathedral where it was a see. What its own plan already holds (Milan's Duomo, Pisa's, Ancona's;
    // a castle its plan draws as its citadel) is not drawn twice. Each with where it stood.
    let own_cathedral_drawn = own.is_some_and(|p| p.cathedral.is_some() || p.replaces.iter().any(|r| r == "cathedral"));
    let has_citadel = own.is_some_and(|p| p.citadel.is_some());
    let mut evidenced: Vec<(super::named::Building, P2)> = Vec::new();
    // Where its heart stood, as its evidence places its communal palace and its cathedral (the seat's point is not
    // always the old town's heart: Pavia's lies by its castle, at the walls): what stood about it is placed about the
    // town's heart as drawn.
    let shift = marks
        .map(|m| {
            m.buildings
                .iter()
                .filter(|b| b.kind == "palazzo-comunale" || b.kind == "cathedral")
                .map(|b| b.at)
                .collect::<Vec<_>>()
        })
        .filter(|at| !at.is_empty())
        .map(|at| {
            let (lat, lon) = ground.lat_lon(site.at);
            let n = at.len() as f32;
            let c = at.iter().fold([0.0, 0.0], |c, p| [c[0] + p[0] / n, c[1] + p[1] / n]);
            [c[0] - lon, c[1] - lat]
        })
        .filter(|d| d[0].hypot(d[1]) < 0.02)
        .unwrap_or([0.0, 0.0]);
    let evidence_place = |at: [f32; 2]| true_place([at[0] - shift[0], at[1] - shift[1]]);
    // The castles that stood on or by its walls: drawn as its citadel is, on its walls the way each lay.
    let mut wall_castles: Vec<P2> = Vec::new();
    if laid.is_none() {
        const ORDER: [&str; 12] = [
            "castle",
            "cathedral",
            "palazzo-comunale",
            "baptistery",
            "bell-tower",
            "signorial-palace",
            "friary",
            "monastery",
            "church",
            "hospital",
            "loggia",
            "tower",
        ];
        let mut list: Vec<&super::evidence::Mark> = marks.map(|m| m.buildings.iter().collect()).unwrap_or_default();
        list.sort_by_key(|m| ORDER.iter().position(|k| *k == m.kind).unwrap_or(ORDER.len()));
        for m in list {
            if (m.kind == "cathedral" && own_cathedral_drawn) || (m.kind == "castle" && has_citadel) {
                continue;
            }
            let at = evidence_place(m.at);
            // A castle on or by the walls stands on them (as the rule's citadel did); one far out in the country
            // (San Vigilio over Bergamo) is left for the country's own drawing.
            if m.kind == "castle" && outside(at) > -0.25 {
                if outside(at) < 0.6 {
                    wall_castles.push(at);
                }
                continue;
            }
            let right = hash((m.at[0] * 1e4) as i32, (m.at[1] * 1e4) as i32, 0x0c1a) < 0.5;
            if let Some(mut b) = m.building(site.style, right, false) {
                // (Its dome where it had one in 1490: Siena's, over its crossing.)
                if m.kind == "cathedral" && own.is_some_and(|p| p.dome) {
                    let high = 0.32 * b.long;
                    b.dome = Some([0.72 * b.long, 0.36 * b.wide, high + 8.0, 0.4 * b.wide]);
                }
                evidenced.push((b, at));
            }
        }
        if let Some(c) = small_marks.and_then(|s| s.cathedral.as_ref()) {
            let m = super::evidence::Mark { kind: "cathedral".to_string(), at: c.at, ..Default::default() };
            if let Some(b) = m.building(site.style, false, true) {
                evidenced.push((b, true_place(c.at)));
            }
        }
    }
    // A seat's noble towers where the evidence counts them, less those drawn in their own form (Bologna's Asinelli
    // and Garisenda, Lucca's Guinigi and delle Ore): risen among its houses (`Fabric::towers`).
    let seat_towers = if laid.is_some() {
        None
    } else {
        marks.and_then(|m| m.noble_towers.as_ref()).and_then(|t| t.standing()).map(|count| {
            let drawn = own
                .map_or(0, |p| p.buildings.iter().filter(|b| matches!(b.form.as_str(), "tower" | "leaning")).count())
                + evidenced.iter().filter(|(b, _)| b.form == "tower").count();
            count.saturating_sub(drawn)
        })
    };
    // Laid out as it stood: its great buildings first, each at its place, its front the way it looked, in its own
    // form (`named`); none sought by rule.
    let mut named: Vec<(super::named::Mason, &super::named::Building)> = Vec::new();
    // The castles on their hills above the town, each given its road up to the nearest way (below).
    let mut hill_castles: Vec<P2> = Vec::new();
    if let (Some(l), Some(s)) = (laid, &survey) {
        for b in &l.buildings {
            // (Its group's `anchor` no longer moves it: the group is drawn at the one scale it stood at.)
            let origin = s.place(b.front);
            // (A castle on its hill stands on the highest ground about its place, as Sant'Elmo over Naples: the map's
            // relief is not drawn at the town's scale.)
            // The town is drawn larger than life and its hill is not: the castle is first brought in toward the town
            // till it stands a short climb above its walls, then onto the highest ground near there, never far off
            // in the fields.
            let origin = if b.hill {
                let mut near = origin;
                for _ in 0..200 {
                    if outside(near) < 0.32 || length(sub(near, heart)) < 0.05 {
                        break;
                    }
                    near = add(near, mul(unit(sub(heart, near)), 0.02));
                }
                let above = |p: P2| (0.12..0.5).contains(&outside(p)) && ground.shore(p) > 0.3;
                let mut best = (if above(near) { ground.metres(near) } else { f32::MIN }, near);
                for ring in 1..=3 {
                    let r = 0.06 * ring as f32;
                    for k in 0..(8 * ring) {
                        let a = TAU * k as f32 / (8 * ring) as f32;
                        let p = add(near, [r * a.cos(), r * a.sin()]);
                        let m = ground.metres(p);
                        if above(p) && m > best.0 + 2.0 * ring as f32 {
                            best = (m, p);
                        }
                    }
                }
                hill_castles.push(best.1);
                best.1
            } else {
                origin
            };
            let mason =
                super::named::Mason { origin, inward: mul(s.way_at(b.front, b.facing), -1.0), h: s.per_m, v: s.per_m };
            let [x0, x1, y0, y1] = super::named::extent(b);
            yards.push(mason.ground(x0, x1, y0, y1));
            named.push((mason, b));
        }
    }
    // A town not laid out as it stood, its great buildings still at their places (`Plan::buildings`), at the same
    // measure as Florence's: placed about its heart as they lie about the real one, each group moved the least it
    // must to stand inside its walls, on land, clear of its main streets and squares; a castle astride the walls the
    // way it lay.
    if let Some(p) = own.filter(|p| laid.is_none() && !small && !p.buildings.is_empty()) {
        let mpu = ground.metres_a_unit(heart);
        let [lon, lat] = p.heart_at.unwrap_or_else(|| {
            let (lat, lon) = ground.lat_lon(heart);
            [lon, lat]
        });
        let sv = Survey { lon, lat, centre: heart, per_m: K / mpu, shore: None };
        let h = K / mpu;
        let near_mains = Near::new(&streets_in);
        let square_ring: Vec<P2> = square.iter().chain(square.first()).copied().collect();
        let clear = |q: &[P2; 4], yards: &[[P2; 4]]| {
            let probes: Vec<P2> = (0..=3)
                .flat_map(|i| (0..=3).map(move |j| (i as f32 / 3.0, j as f32 / 3.0)))
                .map(|(a, b)| lerp(lerp(q[0], q[1], a), lerp(q[3], q[2], a), b))
                .collect();
            probes.iter().all(|p| {
                inside_by(*p, 0.08)
                    && ground.buildable(land, *p, waterfront)
                    && near_mains.away(*p) > MAIN + 0.01
                    && !within(&square, *p)
                    && away(&square_ring, *p) > 0.02
                    && yards.iter().all(|y| !within(y, *p))
            })
        };
        let mut groups: Vec<([f32; 2], Vec<&super::named::Building>)> = Vec::new();
        for b in &p.buildings {
            let key = b.anchor.unwrap_or(b.front);
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, list)) => list.push(b),
                None => groups.push((key, vec![b])),
            }
        }
        for (key, list) in groups {
            let masons: Vec<(super::named::Mason, &super::named::Building)> = list
                .iter()
                .map(|b| {
                    let origin = if b.by_river {
                        // At its true place along the river and across it, as the town's bridges are.
                        true_place(b.front)
                    } else if b.on_walls {
                        // Where the walls run the way it lies from the heart (out to the last of the town).
                        let d = unit(sub(sv.place(b.front), heart));
                        let mut r = 0.0;
                        let mut last = heart;
                        while r < 12.0 {
                            let q = add(heart, mul(d, r));
                            if in_walls(q) {
                                last = q;
                            }
                            r += 0.02;
                        }
                        last
                    } else {
                        add(sv.place(key), mul(sub(sv.place(b.front), sv.place(key)), h / sv.per_m))
                    };
                    (super::named::Mason { origin, inward: mul(Survey::way(b.facing), -1.0), h, v: h }, *b)
                })
                .collect();
            let grounds = |offset: P2| -> Vec<[P2; 4]> {
                masons
                    .iter()
                    .map(|(m, b)| {
                        let [x0, x1, y0, y1] = super::named::extent(b);
                        m.ground(x0, x1, y0, y1).map(|c| add(c, offset))
                    })
                    .collect()
            };
            let astride = masons.iter().all(|(_, b)| b.on_walls || b.by_river);
            let offset = if astride {
                Some([0.0, 0.0])
            } else {
                (0..=24)
                    .flat_map(|ring| {
                        let r = 0.04 * ring as f32;
                        let n = if ring == 0 { 1 } else { 12 + ring };
                        (0..n).map(move |k| {
                            let a = TAU * k as f32 / n as f32;
                            [r * a.cos(), r * a.sin()]
                        })
                    })
                    .find(|o| grounds(*o).iter().all(|g| clear(g, &yards)))
            };
            let Some(offset) = offset else { continue };
            for g in grounds(offset) {
                yards.push(g);
            }
            for (mut mason, b) in masons {
                mason.origin = add(mason.origin, offset);
                named.push((mason, b));
            }
        }
    }
    // The evidence's great buildings, each as near where it stood as there is room for it: inside the walls, on land,
    // clear of the main streets, the squares and what stands already; its front toward the street or the square
    // nearest it, square to the town's grid where it has one; as near that street as it may come. One with no room
    // for it near its place is left out.
    if !evidenced.is_empty() {
        let h = K / ground.metres_a_unit(heart);
        let near_mains = Near::new(&streets_in);
        let square_ring: Vec<P2> = square.iter().chain(square.first()).copied().collect();
        let fronts: Vec<&[P2]> = streets_in.iter().map(|l| l.as_slice()).chain([square_ring.as_slice()]).collect();
        let nearest_front = |p: P2| -> Option<(P2, f32)> {
            fronts
                .iter()
                .flat_map(|l| l.windows(2))
                .map(|pair| {
                    let along = sub(pair[1], pair[0]);
                    let t = (dot(sub(p, pair[0]), along) / dot(along, along).max(1e-9)).clamp(0.0, 1.0);
                    let q = add(pair[0], mul(along, t));
                    (q, length(sub(p, q)))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let probes = |q: &[P2; 4]| -> Vec<P2> {
            (0..=3)
                .flat_map(|i| (0..=3).map(move |j| (i as f32 / 3.0, j as f32 / 3.0)))
                .map(|(a, b)| lerp(lerp(q[0], q[1], a), lerp(q[3], q[2], a), b))
                .collect()
        };
        // The building itself clear of the main streets, the squares and what stands; its piazza only on the town's
        // land within its walls and clear of what stands (a street may run into it, as into Florence's).
        let clear = |q: &[P2; 4], yards: &[[P2; 4]]| {
            probes(q).iter().all(|p| {
                inside_by(*p, if site.is_town { 0.03 } else { 0.06 })
                    && ground.buildable(land, *p, waterfront)
                    && near_mains.away(*p) > MAIN + 0.01
                    && !within(&square, *p)
                    && away(&square_ring, *p) > if site.is_town { 0.005 } else { 0.02 }
                    && yards.iter().all(|y| !within(y, *p))
            }) && yards.iter().all(|y| !overlap(y, q))
        };
        let open = |q: &[P2; 4], yards: &[[P2; 4]]| {
            probes(q).iter().all(|p| {
                inside_by(*p, 0.02) && ground.buildable(land, *p, waterfront) && yards.iter().all(|y| !within(y, *p))
            }) && yards.iter().all(|y| !overlap(y, q))
        };
        for (b, target) in &evidenced {
            // (Where its place falls outside the walls as drawn, it is brought in toward the heart to just within
            // them: a small town's point (GeoNames', in places.bin) is not always its old heart, and drawn at the one
            // scale a few hundred metres off is the whole town's width.)
            let target = if inside_by(*target, 0.06) {
                *target
            } else {
                (1..=40).map(|i| lerp(*target, heart, i as f32 / 40.0)).find(|p| inside_by(*p, 0.06)).unwrap_or(heart)
            };
            let [x0, x1, y0, y1] = super::named::extent(b);
            let [b0, b1, c0, c1] = super::named::body(b);
            let (mx, my) = (0.5 * (b0 + b1), 0.5 * (c0 + c1));
            let mut best: Option<(f32, super::named::Mason, [P2; 4])> = None;
            for ring in 0..=22 {
                let r = 0.03 * ring as f32;
                if best.as_ref().is_some_and(|(score, ..)| *score < r) {
                    break;
                }
                let n = if ring == 0 { 1 } else { 8 + 4 * ring };
                for k in 0..n {
                    let a = TAU * (k as f32 + 0.5 * (ring % 2) as f32) / n as f32;
                    let c = add(target, [r * a.cos(), r * a.sin()]);
                    let Some((q, d)) = nearest_front(c) else { continue };
                    let way = if d > 1e-4 { mul(sub(q, c), 1.0 / d) } else { axis };
                    let way = if small {
                        way
                    } else {
                        arms.iter().copied().max_by(|p, q| dot(*p, way).total_cmp(&dot(*q, way))).unwrap_or(way)
                    };
                    // In a small town its front to the street or the square where there is room, else its flank
                    // along the street, its sagrato on the lane beside (as many a small see's cathedral stood
                    // in its narrow town: Pienza's, Volterra's).
                    let turns: &[f32] = if site.is_town { &[0.0, 1.0, -1.0] } else { &[0.0] };
                    for &t in turns {
                        let way = if t == 0.0 { way } else { mul(turn(way), t) };
                        let inward = mul(way, -1.0);
                        // (Its own middle where it stood, its piazza before it.)
                        let origin = sub(c, mul(add(mul(inward, mx), mul(turn(inward), my)), h));
                        let mason = super::named::Mason { origin, inward, h, v: h };
                        let own_ground = mason.ground(b0, b1, c0, c1);
                        if !clear(&own_ground, &yards) {
                            continue;
                        }
                        let whole = mason.ground(x0, x1, y0, y1);
                        if b.piazza.is_some() && !open(&mason.ground(x0, b0, y0, y1), &yards) {
                            continue;
                        }
                        // (As near its place as it may stand, its piazza's edge as near its street.)
                        let gap = nearest_front(mason.drawn(x0, 0.0)).map_or(0.0, |(_, d)| (d - MAIN).max(0.0));
                        let score = r + 0.5 * gap + if t == 0.0 { 0.0 } else { 0.03 };
                        if best.as_ref().is_none_or(|(s, ..)| score < *s) {
                            best = Some((score, mason, whole));
                        }
                    }
                }
            }
            if let Some((_, mason, quad)) = best {
                yards.push(quad);
                named.push((mason, b));
            }
        }
    }
    let replaced = |kind: &str| own.is_some_and(|p| p.replaces.iter().any(|r| r == kind));
    // (The great buildings by rule have their yards after those of the named ones.)
    let named_yards = yards.len();
    if laid.is_none() {
        let clear_of_mains = |outline: &[P2; 4]| {
            let probes = [outline[0], outline[1], outline[2], outline[3], middle(outline)];
            streets_in.iter().all(|m| {
                m.iter().all(|q| !within(outline, *q)) && probes.iter().all(|p| away(m, *p) > MAIN + 0.03 * FINE)
            })
        };
        let fits = |outline: &[P2; 4], precincts: &[Precinct]| {
            let probes = [
                outline[0],
                outline[1],
                outline[2],
                outline[3],
                middle(outline),
                lerp(outline[0], outline[2], 0.25),
                lerp(outline[1], outline[3], 0.75),
            ];
            probes.iter().all(|p| outside(*p) < -0.06 * WALLED && ground.buildable(land, *p, waterfront))
                && clear_of_mains(outline)
                && precincts.iter().all(|o| !overlap(&grown(&o.outline, 0.06 * GRAND), outline))
                && !overlap(outline, &square)
                && squares.iter().all(|s| !overlap(outline, s))
        };
        #[derive(Clone, Copy, PartialEq)]
        enum Where {
            Square,
            /// On its walls' highest ground.
            Walls,
            /// On its walls the way it lay from the heart (where it stood, as the town is drawn).
            Toward(P2),
            /// As near where it stood as there is room (`towns-1490.json`'s `convents`).
            At(P2),
        }
        // Only what stood in 1490, as the evidence gives it: its citadel where its plan has one (`towns-1490.json`:
        // Milan's Castello di Porta Giovia, Pavia's Castello Visconteo, Verona's Castelvecchio; none in Florence,
        // whose Fortezza da Basso is of 1534; the user, 2 December: "There is not a citadel in the city if I don't
        // misread"), on its walls the way it lay; the castles on its walls the evidence lists (`wall_castles`); a
        // small town's rocca on its walls the way it lay (`landmarks-1490.json`'s `castle`); a cathedral of its own
        // form on its square (Milan's).
        let mut wants: Vec<(Kind, Where, (f32, f32))> = Vec::new();
        if let Some(c) = own.and_then(|p| p.citadel.as_ref()).filter(|_| !replaced("citadel")) {
            // (Its size as the plan gives it, its front and depth in metres; else as the citadels are drawn.)
            let sizes = match c.get("size").and_then(|v| serde_json::from_value::<[f32; 2]>(v.clone()).ok()) {
                Some([across, deep]) => {
                    let h = K / ground.metres_a_unit(heart);
                    (across * h, deep * h)
                }
                None => (life(100.0) * GRAND, life(75.0) * GRAND),
            };
            let toward = marks
                .and_then(|m| m.buildings.iter().find(|b| b.kind == "castle"))
                .map(|b| evidence_place(b.at))
                .filter(|at| length(sub(*at, heart)) > 0.15);
            wants.push((Kind::Citadel, toward.map_or(Where::Walls, Where::Toward), sizes));
        }
        for at in &wall_castles {
            wants.push((Kind::Citadel, Where::Toward(*at), (life(100.0) * GRAND, life(75.0) * GRAND)));
        }
        if let Some(c) = small_marks.and_then(|s| s.castle.as_ref()) {
            // (Some 50 metres by 37 in life, as San Gimignano's Montestaffoli and Montalcino's rocca.)
            wants.push((Kind::Rocca, Where::Toward(true_place(c.at)), (life(50.0) * GRAND, life(37.0) * GRAND)));
        }
        if own.is_some_and(|p| p.cathedral.is_some()) && !replaced("cathedral") {
            // (A cathedral of its own form runs back from its front on the square, as Milan's from its piazza.)
            let sizes = if let Some(c) = own.and_then(|p| p.cathedral.as_ref()) {
                let h = K / ground.metres_a_unit(heart);
                (2.0 * (0.5 * c.wide + 50.0) * h, (c.long + 34.0) * h)
            } else {
                (GRAND * 0.86, GRAND * 0.56)
            };
            wants.push((Kind::Cathedral, Where::Square, sizes));
        }
        // Its convents where they stood, as the file lists them (each a church, its cloisters and ranges, its walled
        // orto behind).
        let listed: Vec<P2> = own
            .filter(|_| !small)
            .map(|p| p.convents.iter().filter_map(|c| c.at.map(true_place)).collect())
            .unwrap_or_default();
        for at in &listed {
            wants.push((Kind::Friary, Where::At(*at), CONVENT));
        }
        let edge = Line::new(square.iter().chain(square.first()).copied().collect());
        let turned = rng.unit();
        // A town not small: each on the grid, filling as many of its cells as it needs (its yard the rest of them),
        // as near where it belongs as there is room; its front on a street.
        let span_fits = |rect: &[P2; 4], yards: &[[P2; 4]]| {
            let probes: Vec<P2> = (0..=4)
                .flat_map(|i| (0..=4).map(move |j| (i, j)))
                .map(|(i, j)| {
                    lerp(lerp(rect[0], rect[1], i as f32 / 4.0), lerp(rect[3], rect[2], i as f32 / 4.0), j as f32 / 4.0)
                })
                .collect();
            probes.iter().all(|p| inside_by(*p, 0.1 * WALLED) && ground.buildable(land, *p, waterfront))
                && streets_in
                    .iter()
                    .all(|m| m.iter().all(|q| !within(rect, *q)) && probes.iter().all(|p| away(m, *p) > MAIN))
                && !overlap(rect, &square)
                && squares.iter().all(|q| !overlap(rect, q))
                && yards.iter().all(|y| !overlap(y, rect))
        };
        for (kind, at, sizes) in
            wants.iter().copied().filter(|w| !small && !matches!(w.1, Where::Walls | Where::Toward(_)))
        {
            let mut best: Option<(f32, [P2; 4], P2, P2)> = None;
            // The palace and the cathedral on the heart's square, in the Roman core about it, or where the core has
            // no room for them (by a river), on the grid on the heart's own bank.
            // (As a last resort, wherever the grid has room for them, as before the core was.)
            for wider in 0..3 {
                if best.is_some() || (wider > 0 && !matches!(at, Where::Square)) {
                    break;
                }
                // On the grid's cells where the grid runs (the Roman core, the quarters across the river), its front on
                // one of the grid's streets; or out among the streets to the gates, its front toward the heart.
                let mut candidates: Vec<([P2; 4], P2, P2)> = Vec::new();
                for facing in arms {
                    for (rect, front) in grid.spans(facing, sizes) {
                        let here = match at {
                            Where::Square if wider == 2 => true,
                            Where::Square if wider == 1 => {
                                quarters[0].outside(front) < 0.0 && quarters[0].outside(middle(&rect)) < 0.0
                            }
                            Where::Square => wheel.in_core(front, 0.0) && wheel.in_core(middle(&rect), 0.0),
                            Where::At(p) => length(sub(middle(&rect), p)) < 0.6,
                            _ => rect.iter().chain([middle(&rect)].iter()).all(|p| on_grid(*p)),
                        };
                        if here {
                            candidates.push((bend.quad(&rect), bend.at(front), facing));
                        }
                    }
                }
                if let Where::At(p) = at {
                    for ring in 0..12 {
                        let r = 0.05 * ring as f32;
                        let n = (TAU * r / 0.05).ceil().max(1.0) as usize;
                        for k in 0..n {
                            let a = TAU * k as f32 / n as f32;
                            let c = add(p, [r * a.cos(), r * a.sin()]);
                            for facing in arms {
                                let front = sub(c, mul(facing, 0.5 * sizes.1));
                                let rect = grown(&Precinct::new(kind, front, facing, sizes).outline, 0.02 * GRAND);
                                candidates.push((bend.quad(&rect), bend.at(front), facing));
                            }
                        }
                    }
                }
                {
                    for (rect, front, facing) in candidates {
                        let c = middle(&rect);
                        let jitter = 0.08 * hash((c[0] * 9.0) as i32, (c[1] * 9.0) as i32, site.seed ^ kind as u32);
                        let apart = precincts.iter().map(|o| length(sub(middle(&o.outline), c))).fold(2.0, f32::min);
                        let score = match at {
                            Where::Square => {
                                if dot(facing, sub(front, heart)) <= 0.0 {
                                    continue;
                                }
                                // (Its front the way it looked: Milan's Duomo west onto its piazza.)
                                if let Some(c) =
                                    own.and_then(|p| p.cathedral.as_ref()).filter(|_| kind == Kind::Cathedral)
                                    && dot(facing, Survey::way(c.facing + 180.0)) < 0.7
                                {
                                    continue;
                                }
                                away(&edge.points, front)
                            }
                            Where::At(p) => 4.0 * length(sub(c, p)),
                            Where::Walls | Where::Toward(_) => continue,
                        } + jitter
                            - 0.1 * apart;
                        if best.as_ref().is_none_or(|b| score < b.0) && span_fits(&rect, &yards) {
                            best = Some((score, rect, front, facing));
                        }
                    }
                }
            }
            // The palace and the cathedral are never left out (a town of their rank had them): where neither the
            // core nor the grid has room (a river hems the old town in at its heart, as at Asti), the nearest open
            // ground of the old town on the seat's bank that holds one, clear of the main streets and the squares,
            // whatever blocks stood there giving way to it (they are laid after).
            if best.is_none() && matches!(at, Where::Square) {
                let near_streets = Near::new(&streets_in);
                let probes = |rect: &[P2; 4]| -> Vec<P2> {
                    (0..=4)
                        .flat_map(|i| (0..=4).map(move |j| (i, j)))
                        .map(|(i, j)| {
                            let (a, b) = (i as f32 / 4.0, j as f32 / 4.0);
                            lerp(lerp(rect[0], rect[1], a), lerp(rect[3], rect[2], a), b)
                        })
                        .collect()
                };
                let open = |rect: &[P2; 4], by: f32, yards: &[[P2; 4]]| {
                    probes(rect).iter().all(|p| {
                        quarters[0].outside(*p) < -by
                            && inside_by(*p, by)
                            && ground.buildable(land, *p, waterfront)
                            && near_streets.away(*p) > MAIN
                    }) && streets_in.iter().all(|m| m.iter().all(|q| !within(rect, *q)))
                        && !overlap(rect, &square)
                        && squares.iter().all(|q| !overlap(rect, q))
                        && yards.iter().all(|y| !overlap(y, rect))
                };
                let reach = walls_ring.iter().fold(0.0, |a: f32, b| a.max(*b));
                'find: for by in [0.08 * GRAND, 0.02 * GRAND] {
                    for ring in 0..=((reach / 0.06) as usize) {
                        let r = 0.06 * ring as f32;
                        let n = (TAU * r / 0.06).ceil().max(1.0) as usize;
                        for k in 0..n {
                            let a = TAU * (k as f32 + 0.5 * (ring % 2) as f32) / n as f32;
                            let d = [a.cos(), a.sin()];
                            let front = add(heart, mul(d, r));
                            // Square to the town's grid, its front toward the heart.
                            for facing in arms.iter().copied().filter(|f| r < 1e-3 || dot(*f, d) > 0.3) {
                                let rect = Precinct::new(kind, front, facing, sizes).outline;
                                if open(&rect, by, &yards) {
                                    best = Some((0.0, rect, front, facing));
                                    break 'find;
                                }
                            }
                        }
                    }
                }
            }
            if let Some((_, rect, front, facing)) = best {
                precincts.push(Precinct::new(kind, front, facing, sizes));
                yards.push(rect);
            }
        }
        for (kind, at, sizes) in wants.into_iter().filter(|w| small || matches!(w.1, Where::Walls | Where::Toward(_))) {
            // Each tries every way round, starting where the last of its kind is not.
            let start = turned + 0.37 * precincts.len() as f32;
            let candidates: Vec<(P2, P2)> = match at {
                Where::Square => (0..32)
                    .map(|k| {
                        let (p, way) = edge.at(edge.length() * ((start + k as f32 / 32.0) % 1.0));
                        let n = if dot(turn(way), sub(p, heart)) > 0.0 { turn(way) } else { mul(turn(way), -1.0) };
                        (add(p, mul(n, MAIN)), n)
                    })
                    .collect(),
                Where::At(p) => vec![(p, axis)],
                Where::Walls | Where::Toward(_) => {
                    let mut by_height: Vec<usize> = (0..Rays::COUNT).collect();
                    if let Where::Toward(p) = at {
                        // (The rays nearest the way it lay first, then on round.)
                        let want = angle_of(heart, p);
                        let off =
                            |k: usize| ((TAU * k as f32 / Rays::COUNT as f32 - want + PI).rem_euclid(TAU) - PI).abs();
                        by_height.sort_by(|a, b| off(*a).total_cmp(&off(*b)));
                    } else {
                        by_height.sort_by(|a, b| {
                            let h = |k: usize| {
                                ground.metres(on_ring(heart, &walls_ring, TAU * k as f32 / Rays::COUNT as f32))
                            };
                            h(*b).total_cmp(&h(*a))
                        });
                    }
                    by_height
                        .into_iter()
                        .take(if matches!(at, Where::Toward(_)) { Rays::COUNT } else { 40 })
                        .map(|k| {
                            let d = ray(k);
                            (
                                sub(
                                    on_ring(heart, &walls_ring, TAU * k as f32 / Rays::COUNT as f32),
                                    mul(d, sizes.1 + 0.16 * WALLED),
                                ),
                                d,
                            )
                        })
                        .collect()
                }
            };
            for (p, facing) in candidates {
                // Square to the town's grid.
                let facing = if small {
                    facing
                } else {
                    arms.iter().copied().max_by(|a, b| dot(*a, facing).total_cmp(&dot(*b, facing))).unwrap_or(facing)
                };
                let precinct = Precinct::new(kind, p, facing, sizes);
                if fits(&precinct.outline, &precincts) && yards.iter().all(|y| !overlap(y, &precinct.outline)) {
                    yards.push(grown(&precinct.outline, 0.02 * GRAND));
                    precincts.push(precinct);
                    break;
                }
            }
        }
    }
    // A cathedral of its own form takes only its own ground and its court's (Milan's Duomo, the Corte dell'Arengo on
    // its south side), the houses crowding the rest of its precinct as they did its piazza in 1490.
    // (Its ground as its parts: the body with the little square before its front, the transepts, the apse, and the
    // Corte dell'Arengo on its south side; the houses come right up to each, no bare ground left between.)
    let mut own_parts: Vec<[P2; 4]> = Vec::new();
    if let Some(c) = own.and_then(|p| p.cathedral.as_ref()) {
        for (i, precinct) in precincts.iter_mut().enumerate() {
            if precinct.kind == Kind::Cathedral {
                let h = K / ground.metres_a_unit(heart);
                let m = own_cathedral(precinct, h);
                let body = m.ground(-14.0, c.long - 32.0, -37.0, 37.0);
                precinct.outline = body;
                if let Some(y) = yards.get_mut(named_yards + i) {
                    *y = body;
                }
                own_parts = vec![
                    m.ground(84.0, 116.0, -0.5 * c.wide - 2.0, 0.5 * c.wide + 2.0),
                    m.ground(c.long - 34.0, c.long + 2.0, -37.0, 37.0),
                    m.ground(28.0, 112.0, 37.0, 87.0),
                ];
            }
        }
    }
    yards.extend(own_parts.iter().copied());
    // Florence's Roman amphitheatre, outside the castrum toward Santa Croce: its oval kept by the houses built into
    // its ring, Via Torta round it and Piazza de' Peruzzi within (`towns-1490.json`). Some 126 by 100 metres, drawn
    // a little larger than the town's measure so its curve reads among the houses.
    let laid_oval = match (laid.and_then(|l| l.amphitheatre), &survey) {
        (Some([lon, lat, bearing, a, b]), Some(s)) => {
            Some((s.place([lon, lat]), s.way_at([lon, lat], bearing), (a * s.per_m, b * s.per_m)))
        }
        _ => None,
    };
    let amphitheatre: Option<(P2, P2, (f32, f32))> = if laid_oval.is_some() {
        laid_oval
    } else {
        own.filter(|p| p.amphitheatre && !small).and_then(|_| {
            let m = ground.metres_a_unit(heart) / ENLARGED;
            let (a, b) = (1.3 * 63.0 / m, 1.3 * 50.0 / m);
            let way = unit([1.0, -0.35]);
            [0.0f32, 0.25, -0.25, 0.5, -0.5].iter().find_map(|turned| {
                let east = [turned.cos(), turned.sin()];
                let r = wheel.core_r(angle_of(heart, add(heart, east))) + RING + 2.0 * LANE + b;
                let c = add(add(heart, mul(east, r)), [0.0, 0.3 * wheel.half.1]);
                let c = bend.at(c);
                let bound = framed(c, way, turn(way), (-a - 0.03, a + 0.03), (-b - 0.03, b + 0.03));
                let clear = bound.iter().chain([c].iter()).all(|p| {
                    inside_by(*p, 0.15)
                        && ground.buildable(land, *p, waterfront)
                        && streets_in.iter().all(|s| away(s, *p) > MAIN)
                }) && yards.iter().all(|y| !overlap(y, &bound))
                    && !overlap(&bound, &square);
                clear.then_some((c, way, (a, b)))
            })
        })
    };
    if let Some((c, way, (a, b))) = amphitheatre {
        yards.push(framed(c, way, turn(way), (-a - 0.02, a + 0.02), (-b - 0.02, b + 0.02)));
    }
    // Its lesser ways within the walls, laid only in a town grown out of its Roman grid: lesser streets out toward
    // the walls between its gates, the ring street on the line of the walls it outgrew, and a street along its river
    // on each bank a row of houses back from the water (Borgo San Jacopo and Via de' Bardi in Florence's Oltrarno);
    // each cut where a great building's ground lies.
    let mut byways: Vec<Vec<P2>> = Vec::new();
    // Laid out as it stood: its lesser streets where they run.
    if let (Some(l), Some(s)) = (laid, &survey) {
        byways = l.streets.iter().filter(|w| !w.main).map(|w| s.line(&w.line)).collect();
    }
    if !small && !radial {
        if laid.is_none() {
            let shape = &wheel.shape;
            let old = own.and_then(|p| p.old_walls);
            let starts = |angle: f32| {
                let r0 = wheel.core_r(angle) + RING + 0.01;
                old.map_or(r0, |o| r0.max(o * radius_at(shape, angle)))
            };
            let usable =
                |p: P2| inside_by(p, 0.1 * WALLED) && !ground.river(p) && ground.buildable(land, p, waterfront);
            // Lesser streets out, between gates far apart, never at an even pitch: each runs the way its neighbours out
            // to the gates run there (Florence's streets toward its northern gates, Via San Gallo, Via Larga, Via de'
            // Servi, Via della Colonna and Borgo Pinti, run nearly side by side, not fanned out from its heart), from the
            // line of the walls the town outgrew out to the walls.
            let mut gates: Vec<(f32, P2)> = mains
                .iter()
                .filter_map(|m| {
                    let inside: Vec<P2> =
                        m.line.points.iter().copied().filter(|p| quarters[0].outside(*p) < 0.0).collect();
                    let last = *inside.last()?;
                    let before = inside.iter().rev().find(|p| length(sub(last, **p)) > 0.4).copied().unwrap_or(heart);
                    Some((angle_of(heart, last), unit(sub(last, before))))
                })
                .collect();
            gates.sort_by(|a, b| a.0.total_cmp(&b.0));
            if gates.is_empty() {
                let a = rng.range(0.0, TAU);
                gates.push((a, [a.cos(), a.sin()]));
            }
            for j in 0..gates.len() {
                let (from, way_a) = gates[j];
                let (to, way_b) = if j + 1 < gates.len() { gates[j + 1] } else { (gates[0].0 + TAU, gates[0].1) };
                let d = to - from;
                let arc = d * radius_at(shape, from + 0.5 * d);
                let more = (arc / rng.range(0.9, 1.4)).floor() as usize;
                for i in 1..=more {
                    let f = (i as f32 + rng.range(-0.3, 0.3)) / (more + 1) as f32;
                    let angle = from + d * f;
                    let radial = [angle.cos(), angle.sin()];
                    // Side by side with the street out nearer it, not fanned between the two (the user, 2 December:
                    // the lesser streets between the streets out "should not converge").
                    let mut way = if f < 0.5 { way_a } else { way_b };
                    if dot(way, radial) < 0.35 {
                        way = unit(add(way, radial));
                    }
                    let turned = rng.range(-0.07, 0.07);
                    let way =
                        [way[0] * turned.cos() - way[1] * turned.sin(), way[0] * turned.sin() + way[1] * turned.cos()];
                    let p0 = on_ring(heart, &[starts(angle)], angle);
                    // Out until it nears the walls, bowing a little.
                    let bow = rng.range(-0.04, 0.04);
                    let mut line: Vec<P2> = Vec::new();
                    let mut t = 0.0;
                    while t < 3.0 {
                        let p = add(add(p0, mul(way, t)), mul(turn(way), bow * (t * 1.2).sin()));
                        let p = bend.at(p);
                        if !usable(p) {
                            break;
                        }
                        line.push(p);
                        t += 0.05;
                    }
                    if line.len() >= 6 {
                        byways.push(line);
                    }
                }
            }
            // The ring street on the old walls' line.
            if let Some(o) = old {
                let mut piece: Vec<P2> = Vec::new();
                for k in 0..=240 {
                    let angle = TAU * k as f32 / 240.0;
                    let r = o * radius_at(shape, angle);
                    let p = bend.at(on_ring(heart, &[r], angle));
                    if r > wheel.core_r(angle) + 0.15 && usable(p) {
                        piece.push(p);
                    } else if piece.len() > 1 {
                        byways.push(std::mem::take(&mut piece));
                    } else {
                        piece.clear();
                    }
                }
                if piece.len() > 1 {
                    byways.push(piece);
                }
            }
            // Along the river on each bank, a row of houses back from the water.
            if let (Some(course), Some(wet)) = (&course, ground.wet) {
                for hand in [-1.0f32, 1.0] {
                    let mut piece: Vec<P2> = Vec::new();
                    let mut a = 0.0;
                    while a <= course.length() {
                        let (c, w) = course.at(a);
                        let water = wet.nearest(ground.real(c), 0.6).map_or(0.05, |(_, _, r)| r / ground.scale);
                        let p = add(c, mul(turn(w), hand * (1.5 * water + 0.07)));
                        if usable(p) && quarters.iter().any(|q| q.outside(p) < -0.05) {
                            piece.push(p);
                        } else if piece.len() > 1 {
                            byways.push(std::mem::take(&mut piece));
                        } else {
                            piece.clear();
                        }
                        a += 0.04;
                    }
                    if piece.len() > 1 {
                        byways.push(piece);
                    }
                }
            }
        }
        // Cut where a great building's ground lies, and kept only where long enough to be a street.
        let mut cut: Vec<Vec<P2>> = Vec::new();
        let (near_mains, grown_yards) =
            (Near::new(&streets_in), yards.iter().map(|y| grown(y, 0.02)).collect::<Vec<_>>());
        for way in byways {
            let mut piece: Vec<P2> = Vec::new();
            for p in way {
                if grown_yards.iter().all(|y| !within(y, p)) && near_mains.away(p) > MAIN {
                    piece.push(p);
                } else if piece.len() > 1 {
                    cut.push(std::mem::take(&mut piece));
                } else {
                    piece.clear();
                }
            }
            if piece.len() > 1 {
                cut.push(piece);
            }
        }
        byways = cut.into_iter().filter(|w| Line::new(w.clone()).length() > 0.12).collect();
    }

    // Its streets' half widths and how far its houses keep off its squares. (Narrower streets for a town laid out as
    // it stood put some 250 more houses in Florence and cost a third of a millisecond up close: its streets are
    // drawn in darker cobbles instead, so they no longer read as wide light strips.)
    let (main_half, lane_half, square_gap) = (MAIN, 1.2 * LANE, 2.0 * LANE);
    // Laid out as it stood: the lines of its river's embankments within its walls, at the water's edge as drawn.
    let embankments: Vec<Vec<P2>> = match (laid, &course) {
        (Some(_), Some(course)) => [-1.0f32, 1.0]
            .iter()
            .flat_map(|hand| {
                let mut pieces: Vec<Vec<P2>> = vec![Vec::new()];
                let mut a = 0.0;
                while a <= course.length() {
                    let (c, w) = course.at(a);
                    let n = mul(turn(w), *hand);
                    let (mut low, mut high) = (0.0f32, 0.6f32);
                    for _ in 0..9 {
                        let mid = 0.5 * (low + high);
                        if ground.embanked_water(add(c, mul(n, mid))) {
                            low = mid;
                        } else {
                            high = mid;
                        }
                    }
                    let p = add(c, mul(n, high));
                    if in_walls(p) && high < 0.55 {
                        if let Some(piece) = pieces.last_mut() {
                            piece.push(p);
                        }
                    } else if pieces.last().is_some_and(|piece| !piece.is_empty()) {
                        pieces.push(Vec::new());
                    }
                    a += 0.025;
                }
                pieces.into_iter().filter(|piece| piece.len() >= 3)
            })
            .collect(),
        _ => Vec::new(),
    };

    // Its blocks (on the core's grid, `Grid::blocks`, and beyond it, `Wheel::cells` in Milan, along its streets out
    // elsewhere: `strips`) in all its walls hold, clear of its squares, its main streets, its great buildings' grounds
    // and the river; toward the walls of a town that had not filled them, gardens and orchards (`open`).
    let mut plots: Vec<Plot> = Vec::new();
    // The green belt's blocks: each with which of its sides face a street (a row of houses on it).
    let mut gardens: Vec<(Plot, [u8; 4])> = Vec::new();
    // The yards inside a laid-out town's blocks, behind its houses: grass and a tree or two.
    let mut yards_in: Vec<[P2; 4]> = Vec::new();
    // Little squares where a ring street meets a street out to a gate.
    let mut piazzas: Vec<[P2; 4]> = Vec::new();
    if !small && !radial {
        let near_streets = Near::new(&streets_in);
        let near_byways = Near::new(&byways);
        // (Each square's ring and each yard grown, with their bounds, made once: asked of every point laid.)
        let bounds = |shape: &[P2], by: f32| {
            shape.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| {
                [b[0].min(p[0] - by), b[1].min(p[1] - by), b[2].max(p[0] + by), b[3].max(p[1] + by)]
            })
        };
        let near_bounds = |b: &[f32; 4], p: P2| p[0] >= b[0] && p[1] >= b[1] && p[0] <= b[2] && p[1] <= b[3];
        let square_rings: Vec<(Vec<P2>, Vec<P2>, [f32; 4])> = std::iter::once(&square)
            .chain(&squares)
            .map(|sq| (sq.clone(), sq.iter().chain(sq.first()).copied().collect(), bounds(sq, square_gap)))
            .collect();
        let grown_yards: Vec<([P2; 4], [f32; 4])> = yards
            .iter()
            .map(|y| {
                let g = grown(y, LANE);
                (g, bounds(&g, 0.0))
            })
            .collect();
        // (Kept on a grid some four metres fine as it is read: the strips along every street ask it of each point.)
        let ok_known: std::cell::RefCell<HashMap<(i32, i32), bool>> = Default::default();
        let ok_here = |p: P2| {
            near_streets.away(p) > main_half + 0.01 * FINE
                && near_byways.away(p) > lane_half
                && square_rings
                    .iter()
                    .all(|(sq, ring, b)| !near_bounds(b, p) || (!within(sq, p) && away(ring, p) > square_gap))
                && grown_yards.iter().all(|(g, b)| !near_bounds(b, p) || !within(g, p))
                && inside_by(p, 0.1 * WALLED)
                && if laid.is_some() {
                    ground.buildable_embanked(land, p, waterfront)
                } else {
                    ground.buildable(land, p, waterfront)
                }
        };
        let ok = |p: P2| {
            if laid.is_none() {
                return ok_here(p);
            }
            let key = ((p[0] / 0.003).round() as i32, (p[1] / 0.003).round() as i32);
            if let Some(known) = ok_known.borrow().get(&key) {
                return *known;
            }
            let here = ok_here(p);
            ok_known.borrow_mut().insert(key, here);
            here
        };
        let heart_of = |p: P2| {
            quarters
                .iter()
                .map(|q| {
                    q.rank
                        * (1.0
                            - (length(sub(p, q.heart)) / radius_at(&q.walls, angle_of(q.heart, p)).max(0.2)).min(1.0))
                })
                .fold(0.0, f32::max)
        };
        // How near the heart the gardens begin: Florence's belt of orchards and convents' land within its walls.
        let open = own.and_then(|p| p.open).unwrap_or(0.2);
        // A town whose walls stood round more than it filled in 1490 (`sizes::FULL`: Pistoia's 41 people a hectare,
        // Pisa's 54, Verona's 88) has its streets built and the ground between them in orti, vineyards and orchards:
        // the gardens reach further in, and more of the blocks there are gardens, by how much of its walled ground
        // stood empty of houses. Never bare earth, and never more houses than it had.
        let empty = (1.0 - site.size.built).clamp(0.0, 0.8);
        let garden_below = 0.5 * open + 0.9 * empty * (1.0 - 0.5 * open);
        // The core's blocks on its grid (laid out, then bent with its streets).
        // The core's grid runs out to the line of the walls the town outgrew, where it has one (Florence's blocks
        // within the circuit of 1172 carry on the castrum's lines, more or less), and where the core nears the walls.
        let old_line = own.and_then(|p| p.old_walls).map(|o| {
            let shape = wheel.shape.clone();
            move |m: P2| length(sub(m, heart)) < o * radius_at(&shape, angle_of(heart, m)) - 0.06
        });
        let gridded = laid.is_none_or(|l| l.roman);
        let core_cell = |m: P2| {
            gridded && wheel.in_core(m, -0.12)
                || (wheel.thin(angle_of(heart, m)) && quarters[0].outside(m) < 0.0)
                || old_line.as_ref().is_some_and(|within| within(m))
        };
        let mut quads: Vec<[P2; 4]> = Vec::new();
        grid.blocks(&core_cell, &|p: P2| ok(bend.at(p)), &mut quads);
        let core: Vec<[P2; 4]> = quads.iter().map(|q| bend.quad(q)).collect();
        let reach = circuits.iter().flatten().map(|p| length(sub(*p, heart))).fold(0.0, f32::max) + 0.3;
        let mut taken = Taken::fine(heart, reach, TAKEN);
        for q in &core {
            taken.claim(&grown(q, LANE));
        }
        // Beyond it, strips along every street: its main streets, its bridges' streets and its lesser ones.
        let mut along: Vec<(Line, f32)> = streets_in
            .iter()
            .map(|s| (Line::new(s.clone()), main_half + 0.012 * FINE))
            .chain(byways.iter().map(|s| (Line::new(s.clone()), lane_half)))
            .collect();
        // Laid out as it stood: its river's embankments too, its houses built right behind them (the Catena's Arno),
        // the ground beyond its streets filled from them wherever the core's grid did not.
        along.splice(0..0, embankments.iter().map(|e| (Line::new(e.clone()), 0.006)));
        along.retain(|(l, _)| l.length() > 0.2 * BLOCKS);
        let free = |p: P2| {
            ok(p)
                && (laid.is_some() || (!wheel.in_core(p, -RING) && !old_line.as_ref().is_some_and(|within| within(p))))
        };
        let laid_strips = strips(&along, &mut taken, &free, &mut rng, laid.is_some());
        // What they leave, on the core's grid as blocks were laid against the old ones.
        let mut rest: Vec<[P2; 4]> = Vec::new();
        {
            let open_at = |p: P2| {
                let b = bend.at(p);
                taken.index(b).is_some_and(|k| !taken.cells[k]) && ok(b) && !wheel.in_core(p, -RING)
            };
            if gridded {
                grid.blocks(&|m: P2| !core_cell(m), &open_at, &mut rest);
            }
        }
        // Which sides of a block face a street out or a lesser street (not a lane behind houses).
        // (2: a street out or a lesser street, its houses wall to wall; 1: a lane; 0: taken in between two gardens.)
        let faces = |quad: &[P2; 4]| -> [u8; 4] {
            std::array::from_fn(|k| {
                let mid = lerp(quad[k], quad[(k + 1) % 4], 0.5);
                let probe = sub(mid, mul(inward(quad, k), LANE + 0.012));
                if near_streets.away(probe) < MAIN + 0.02 || near_byways.away(probe) < 1.2 * LANE + 0.02 {
                    2
                } else {
                    1
                }
            })
        };
        // The green toward the walls as pockets bitten into the built blocks, uneven in size and spacing, never a
        // belt (the user, 2 December, of Florence's: "The green belt is too wide, too uniformed ... If they look subtle
        // indents with trees, etc. it would be better. Saying this for the other cities, too"): a block there is
        // gardens only where a slow noise over the town says so, some third of them; the rest built like any.
        let pocket = |m: P2| smooth2(2.2 * m[0] + 5.0, 2.2 * m[1] - 3.0, site.seed ^ 0x6a2d) > 0.6 - 0.4 * empty;
        // The core's blocks built, but in a town whose walls held far more than it filled, where its gardens were
        // even within the old core (Pistoia's and Pisa's orti behind their streets).
        for quad in core {
            let h = heart_of(middle(&quad));
            if empty > 0.2 && h < garden_below && pocket(middle(&quad)) {
                gardens.push((Plot { quad, heart: h }, faces(&quad)));
            } else {
                plots.push(Plot { quad, heart: h });
            }
        }
        for (quad, strip) in laid_strips {
            let h = heart_of(middle(&quad));
            if strip > 0 && h < garden_below && pocket(middle(&quad)) {
                gardens.push((Plot { quad, heart: h }, faces(&quad)));
            } else {
                plots.push(Plot { quad, heart: h });
            }
        }
        for q in &rest {
            let quad = bend.quad(q);
            let h = heart_of(middle(&quad));
            if h < garden_below + 0.05 && pocket(middle(&quad)) {
                gardens.push((Plot { quad, heart: h }, faces(&quad)));
            } else {
                plots.push(Plot { quad, heart: h });
            }
        }
        // Two gardens side by side across a lane are walled against each other, the lane between taken in (only the
        // streets with houses on them run on through the belt).
        let all = Quads::new(&gardens.iter().map(|(g, _)| g.quad).collect::<Vec<_>>());
        for (g, faces) in &mut gardens {
            let q = g.quad;
            let by: [f32; 4] = std::array::from_fn(|k| {
                let mid = lerp(q[k], q[(k + 1) % 4], 0.5);
                let beyond = sub(mid, mul(inward(&q, k), 2.0 * LANE + 0.012));
                if faces[k] < 2 && all.any_within(beyond) { -LANE } else { 0.0 }
            });
            for k in 0..4 {
                if by[k] < 0.0 {
                    faces[k] = 0;
                }
            }
            if let Some(grown) = inset(&q, by) {
                g.quad = grown;
            }
        }
        // Laid out as it stood: what the strips and the grid left between them (by the piazzas, the great buildings'
        // grounds, the river's embankments, where streets meet askew) filled with little blocks, each square to the
        // street or bank nearest it (the user, of pass 4: bare earth gaps; "many empty areas" his least liked).
        if laid.is_some() {
            let lines: Vec<Vec<P2>> = streets_in.iter().chain(&byways).chain(&embankments).cloned().collect();
            let near_lines = Near::new(&lines);
            let near_banks = Near::new(&embankments);
            let index = Quads::new(
                &plots.iter().map(|p| p.quad).chain(gardens.iter().map(|(g, _)| g.quad)).collect::<Vec<_>>(),
            );
            let mut added: HashMap<(i32, i32), Vec<[P2; 4]>> = HashMap::new();
            let key = |p: P2| ((p[0] / 0.1).floor() as i32, (p[1] / 0.1).floor() as i32);
            let taken_by_added = |added: &HashMap<(i32, i32), Vec<[P2; 4]>>, p: P2| {
                added.get(&key(p)).is_some_and(|list| list.iter().any(|q| within(q, p)))
            };
            let (low, high) = circuits.iter().flatten().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
                ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])
            });
            let step = 0.03;
            let mut fills: Vec<(Plot, [u8; 4])> = Vec::new();
            let mut y = low[1];
            while y < high[1] {
                let mut x = low[0];
                while x < high[0] {
                    let p = [x + step * (hash((x * 97.0) as i32, (y * 89.0) as i32, site.seed) - 0.5), y];
                    x += step;
                    if !ok(p) || index.any_within(p) || taken_by_added(&added, p) {
                        continue;
                    }
                    let way = near_lines.way(p).unwrap_or(axis);
                    for (long, deep) in [(0.09, 0.06), (0.06, 0.045), (0.045, 0.035)] {
                        let quad = framed(p, way, turn(way), (-0.5 * long, 0.5 * long), (-0.5 * deep, 0.5 * deep));
                        let probe = grown(&quad, 0.4 * LANE);
                        let samples: Vec<P2> = (0..=2)
                            .flat_map(|i| (0..=2).map(move |j| (i as f32 / 2.0, j as f32 / 2.0)))
                            .map(|(a, b)| lerp(lerp(probe[0], probe[1], a), lerp(probe[3], probe[2], a), b))
                            .collect();
                        if samples.iter().all(|q| ok(*q) && !index.any_within(*q) && !taken_by_added(&added, *q)) {
                            for corner in quad.iter().chain([&p]) {
                                added.entry(key(*corner)).or_default().push(quad);
                            }
                            // (On the river's embankment or a square, houses; elsewhere, behind the houses of its
                            // streets, a yard of grass and a tree, as the yards behind Florence's houses were.)
                            let on_bank = near_banks.away(p) < 0.06;
                            let on_square = square_rings.iter().any(|(_, ring, _)| away(ring, p) < 0.06);
                            // (A town filled from its streets alone, with no grid's blocks behind them, builds
                            // there too: Genoa's caruggi had no yards behind their houses.)
                            if on_bank || on_square || !gridded {
                                plots.push(Plot { quad, heart: heart_of(p) });
                            } else {
                                fills.push((Plot { quad, heart: heart_of(p) }, [0; 4]));
                            }
                            break;
                        }
                    }
                }
                y += step;
            }
            yards_in.extend(fills.into_iter().map(|(p, _)| p.quad));
        }
    }
    if !small && radial {
        let near_streets = Near::new(&streets_in);
        let off_square = |sq: &[P2], p: P2| {
            let ring: Vec<P2> = sq.iter().chain(sq.first()).copied().collect();
            !within(sq, p) && away(&ring, p) > 2.0 * LANE
        };
        let ok = |p: P2| {
            inside_by(p, 0.1 * WALLED)
                && ground.buildable(land, p, waterfront)
                && off_square(&square, p)
                && squares.iter().all(|q| off_square(q, p))
                && near_streets.away(p) > MAIN + 0.01 * FINE
                && yards.iter().all(|y| !within(&grown(y, LANE), p))
        };
        let heart_of = |p: P2| {
            quarters
                .iter()
                .map(|q| {
                    q.rank
                        * (1.0
                            - (length(sub(p, q.heart)) / radius_at(&q.walls, angle_of(q.heart, p)).max(0.2)).min(1.0))
                })
                .fold(0.0, f32::max)
        };
        // The core's blocks on its grid, and beyond it the old town's between its streets out to the gates; each laid
        // out, then bent with its streets.
        let mut quads: Vec<[P2; 4]> = Vec::new();
        // A cell of the core's grid is kept whole where its middle is in the core (its blocks along the core's edge
        // reach a little past it, as blocks do past an old wall's line; the streets beyond keep off them).
        grid.blocks(&on_grid_cell, &|p: P2| ok(bend.at(p)), &mut quads);
        let near_grid = Near::new(&quads.iter().map(|q| vec![q[0], q[1], q[2], q[3], q[0]]).collect::<Vec<_>>());
        let gridded_blocks = Quads::new(&quads);
        let (cells, little) = wheel.cells(&spokes, &mut rng);
        let ok_wheel = |p: P2| {
            let d = near_grid.away(p);
            wheel.on_wheel(p) && d > 2.0 * RING && (d >= Near::CELL || !gridded_blocks.any_within(p)) && ok(bend.at(p))
        };
        for (cell, by) in &cells {
            if let Some(q) = inset(cell, *by) {
                quads.extend(fitted(&q, &ok_wheel));
            }
        }
        // What neither left (where a river hems the old town in and its streets out to the gates find no room, by
        // the core's edge) is built on the core's grid, as the blocks there were laid against the old ones.
        {
            let mut taken: Vec<[P2; 4]> = quads.clone();
            taken.extend(little.iter().filter_map(|(cell, by)| inset(cell, *by)));
            let near = Near::new(&taken.iter().map(|q| vec![q[0], q[1], q[2], q[3], q[0]]).collect::<Vec<_>>());
            let taken = Quads::new(&taken);
            let free = |p: P2| {
                let d = near.away(p);
                d > 2.0 * LANE && (d >= Near::CELL || !taken.any_within(p)) && ok(bend.at(p))
            };
            grid.blocks(&|m: P2| !on_grid_cell(m), &free, &mut quads);
        }
        for (cell, by) in &little {
            if let Some(q) = inset(cell, *by)
                && q.iter().chain([middle(&q)].iter()).all(|p| ok_wheel(*p))
            {
                piazzas.push(bend.quad(&q));
            }
        }
        plots.extend(quads.iter().map(|q| {
            let quad = bend.quad(q);
            Plot { quad, heart: heart_of(middle(&quad)) }
        }));
    }
    plots.retain(|p| p.quad.iter().all(|c| in_walls(*c)));
    gardens.retain(|(g, _)| g.quad.iter().all(|c| in_walls(*c)));

    // Rome: within its ancient walls only its heart is lived in (the abitato); round it vineyards and gardens among
    // ruins, the Colosseum among them, Castel Sant'Angelo by the river, Old St Peter's beside it.
    let mut monuments: Vec<(P2, f32)> = Vec::new();
    let mut vineyards: Vec<[P2; 4]> = Vec::new();
    if rome {
        let open = |p: P2, r: f32, monuments: &[(P2, f32)]| {
            (0..8).all(|k| {
                let a = TAU * k as f32 / 8.0;
                let q = add(p, [r * a.cos(), r * a.sin()]);
                outside(q) < -0.05 && ground.buildable(land, q, 0.1) && streets_in.iter().all(|m| away(m, q) > MAIN)
            }) && monuments.iter().all(|(c, m)| length(sub(p, *c)) > r + m + 0.05)
                && precincts.iter().all(|o| !within(&grown(&o.outline, r), p))
        };
        let find = |r: f32, near: &dyn Fn(P2) -> f32, monuments: &[(P2, f32)]| -> Option<P2> {
            let mut best: Option<(P2, f32)> = None;
            for (k, wall) in walls_ring.iter().enumerate() {
                for f in [0.5, 0.6, 0.7, 0.8] {
                    let p = add(heart, mul(ray(k), f * wall));
                    let score = near(p);
                    if best.is_none_or(|(_, b)| score < b) && open(p, r, monuments) {
                        best = Some((p, score));
                    }
                }
            }
            best.map(|(p, _)| p)
        };
        if let Some(p) = find(0.24, &|p| -length(sub(p, heart)) + 0.3 * smooth2(p[0], p[1], 3), &monuments) {
            monuments.push((p, 0.24));
        }
        let by_river = |p: P2| {
            (0..12)
                .filter_map(|k| {
                    let a = TAU * k as f32 / 12.0;
                    (1..8).find(|s| ground.river(add(p, mul([a.cos(), a.sin()], 0.06 * *s as f32)))).map(|s| s as f32)
                })
                .fold(9.0, f32::min)
        };
        if let Some(p) = find(0.22, &by_river, &monuments) {
            monuments.push((p, 0.22));
            let beside = |q: P2| {
                let across_water = (1..10).any(|k| ground.river(lerp(p, q, k as f32 / 10.0)));
                (length(sub(q, p)) - 0.75).abs() + if across_water { 9.0 } else { 0.0 }
            };
            if let Some(q) = find(0.35, &beside, &monuments) {
                monuments.push((q, 0.35));
            }
        }
        plots.retain(|plot| {
            let open_land = plot.heart < 0.55;
            if open_land && monuments.iter().all(|(c, r)| length(sub(middle(&plot.quad), *c)) > r + 0.2) {
                vineyards.push(plot.quad);
            }
            !open_land && monuments.iter().all(|(c, r)| length(sub(middle(&plot.quad), *c)) > r + 0.1)
        });
    }
    let own_form = own.is_some_and(|p| p.cathedral.is_some());
    let keep_off: Vec<[P2; 4]> = precincts
        .iter()
        .map(|p| {
            // (A cathedral of its own form has its ground already measured close: the houses crowd it.)
            let by = if own_form && p.kind == Kind::Cathedral { 0.004 } else { 0.04 * GRAND };
            grown(&p.outline, by)
        })
        .chain(named.iter().map(|(m, b)| {
            let [x0, x1, y0, y1] = super::named::extent(b);
            m.ground(x0 - 4.0, x1 + 4.0, y0 - 4.0, y1 + 4.0)
        }))
        .chain(own_parts.iter().map(|q| grown(q, 0.004)))
        .collect();
    let fabric = Fabric {
        ground,
        land,
        stuff,
        mains: streets_in.clone(),
        keep_off,
        far: Default::default(),
        embanked: laid.is_some(),
        waterfront,
        towers: std::cell::Cell::new(match (site.is_town, seat_towers) {
            (true, _) => (0.0, 0),
            // (Some 210 houses a walled radius squared stand at the heart: Lucca's, Pavia's, Bologna's, Siena's.)
            (false, Some(count)) => ((count as f32 / (210.0 * walled * walled)).min(0.6), count),
            (false, None) => (
                match stuff.style {
                    LOMBARD => 0.09,
                    TUSCAN => 0.08,
                    _ => 0.045,
                } * 0.35,
                usize::MAX,
            ),
        }),
    };
    // Its houses within its walls, drawn up close (`City::near`); `fabric.far` from further off.
    let mut near = Geometry::default();
    let mut standing = Geometry::default();
    let mut soil = Geometry::default();
    let mut fields = Geometry::default();

    // The town's ground: trodden earth within its walls and a little beyond, greener toward them; cobbles in its
    // streets; its square paved.
    {
        let earth = rgb(0.6, 0.51, 0.37);
        // A small town's ground is trodden along its streets, warmer inside a walled terra murata.
        let (heart_green, edge_green) = if site.is_town && site.walls > 0 {
            (0.22, 0.65)
        } else if small {
            (0.45, 0.9)
        } else {
            (0.15, 0.5)
        };
        // (An open town has no ground of its own laid round it: its streets, its houses' yards and gardens, and the
        // fields up to them, with no pad of other green beneath.)
        for q in quarters.iter().filter(|_| !(site.is_town && site.walls == 0)) {
            for k in 0..Rays::COUNT {
                let next = (k + 1) % Rays::COUNT;
                soil.lay(
                    &[q.heart, q.wall_point(k, 0.0), q.wall_point(next, 0.0)],
                    &[[1.0, heart_green], [1.0, edge_green], [1.0, edge_green]],
                    earth,
                    EARTH,
                );
                // Out to the river's water and no further: over it, the trodden earth fading out from the walls
                // hid the water's own bank, the river seemed to run along the town's line and its bridges stood
                // askew to it (Pisa's); short of it, the bank between showed dark.
                let out_to = |j: usize| {
                    // (No river under it at all, as most of a town's rays have: out the whole way.)
                    if (0..=9).all(|s| !ground.river(q.wall_point(j, 0.05 * s as f32))) {
                        return 0.45;
                    }
                    let mut t = 0.0;
                    while t < 0.45 && !ground.in_water(q.wall_point(j, t + 0.02)) {
                        t += 0.02;
                    }
                    t
                };
                let (tk, tn) = (out_to(k), out_to(next));
                if tk.min(tn) > 0.01 {
                    let apron =
                        [q.wall_point(k, 0.0), q.wall_point(k, tk), q.wall_point(next, tn), q.wall_point(next, 0.0)];
                    let fade = |t: f32| [1.0 - t / 0.45, 0.55 + 0.25 * t / 0.45];
                    soil.lay(&apron, &[[1.0, 0.55], fade(tk), fade(tn), [1.0, 0.55]], earth, EARTH);
                }
            }
        }
        let cobble = if laid.is_some() { rgb(0.6, 0.52, 0.41) } else { rgb(0.67, 0.58, 0.44) };
        for plot in &plots {
            if let Some(street) = inset(&plot.quad, [-(LANE + 0.012 * FINE); 4])
                && (0..4).all(|k| length(sub(street[k], plot.quad[k])) < 0.06)
            {
                let tone = shade(
                    cobble,
                    0.94 + 0.12 * hash((plot.quad[0][0] * 50.0) as i32, (plot.quad[0][1] * 50.0) as i32, site.seed),
                );
                soil.lay(&street, &[[1.0, 0.0]], tone, COBBLE);
            }
        }
        for street in &streets_in {
            for pair in street.windows(2) {
                let n = mul(turn(unit(sub(pair[1], pair[0]))), main_half + 0.012 * FINE);
                let piece = [sub(pair[0], n), sub(pair[1], n), add(pair[1], n), add(pair[0], n)];
                // (Down to the water's edge as it is drawn, over its bank, to the bridge.)
                if piece.iter().all(|p| !ground.in_water_by(*p, 1.0)) {
                    soil.lay(&piece, &[[1.0, 0.0]], cobble, COBBLE);
                }
            }
        }
        // The great buildings' grounds on the grid: paved before a church or a palace, a friary's its garden.
        for (yard, precinct) in yards[named_yards..].iter().zip(&precincts).filter(|_| !small) {
            if precinct.kind == Kind::Cathedral && own.is_some_and(|p| p.cathedral.is_some()) {
                continue;
            }
            if precinct.kind == Kind::Friary {
                soil.lay(yard, &[[1.0, 0.0]], rgb(0.42, 0.47, 0.26), GRASS);
            } else {
                soil.lay(yard, &[[1.0, 0.0]], rgb(0.77, 0.67, 0.52), PAVED);
            }
        }
        for piazza in &piazzas {
            let tone = shade(rgb(0.77, 0.67, 0.51), 0.95 + 0.08 * hash((piazza[0][0] * 40.0) as i32, 3, site.seed));
            soil.lay(piazza, &[[1.0, 0.0]], tone, PAVED);
        }
        for paved in std::iter::once(&square).chain(&squares) {
            let fan: Vec<P2> =
                std::iter::once(middle(paved)).chain(paved.iter().copied()).chain(paved.first().copied()).collect();
            for k in 1..fan.len() - 1 {
                soil.lay(&[fan[0], fan[k], fan[k + 1]], &[[1.0, 0.0]], rgb(0.79, 0.69, 0.53), PAVED);
            }
        }
    }
    // A great inland city's moat, filled from its canals, all around its walls (Milan's circle of the Naviglio).
    if moated {
        for q in &quarters {
            for k in 0..Rays::COUNT {
                let next = (k + 1) % Rays::COUNT;
                let band = [
                    q.wall_point(k, MOAT.0),
                    q.wall_point(next, MOAT.0),
                    q.wall_point(next, MOAT.1),
                    q.wall_point(k, MOAT.1),
                ];
                if band.iter().all(|c| ground.shore(*c) > 0.05 && !ground.river(*c) && outside(*c) > 0.05) {
                    soil.lay(&band, &[[1.0, 0.0]], rgb_of(STILL_WATER), CANAL);
                }
            }
        }
    }

    // The square at the heart, its market and its well (a town without a market hall holds it here).
    {
        let c = middle(&square);
        well_by(&mut standing, c);
        let stalls = 10;
        for _ in 0..stalls {
            let at = lerp(c, rng.pick(&square), rng.range(0.25, 0.75));
            if streets_in.iter().all(|m| away(m, at) > MAIN + 0.02 * FINE) && length(sub(at, c)) > 0.05 * SQUARE {
                stall_by(&mut standing, at, unit(sub(at, c)), &mut rng);
            }
        }
        // The little squares at the crossings, each with its well, a stall or two.
        for piazza in &piazzas {
            let c = middle(piazza);
            well_by(&mut standing, c);
            if rng.chance(0.5) {
                let at = lerp(c, piazza[(rng.unit() * 4.0) as usize % 4], 0.55);
                stall_by(&mut standing, at, unit(sub(at, c)), &mut rng);
            }
        }
        // The squares across the river, each with its well and a few stalls.
        for own in squares.iter().filter(|_| !small) {
            let c = middle(own);
            if fabric.dry(c) {
                well_by(&mut standing, c);
            }
            for _ in 0..4 {
                let at = lerp(c, rng.pick(own), rng.range(0.3, 0.7));
                if fabric.dry(at)
                    && streets_in.iter().all(|m| away(m, at) > MAIN + 0.02 * FINE)
                    && length(sub(at, c)) > 0.04 * SQUARE
                {
                    stall_by(&mut standing, at, unit(sub(at, c)), &mut rng);
                }
            }
        }
    }

    // The blocks: a parish church on its square in some, the houses in the rest.
    // As many parishes as its people need (Florence had some fifty in 1490), each block a chance of one.
    let mut churches = 2 + (size / 1.5) as usize;
    for plot in &plots {
        let roomy = area(&plot.quad).abs() > 0.12 * CHURCH * CHURCH && (0.2..0.85).contains(&plot.heart);
        if churches > 0 && roomy && rng.chance(0.05) && fabric.church(&mut standing, &mut soil, plot, &mut rng) {
            churches -= 1;
            continue;
        }
        fabric.block(&mut near, &mut soil, plot, &mut rng);
    }
    // Its green belt toward the walls (the Catena view's green within Florence's walls): houses on its streets, walled
    // gardens and orchards behind them (`Fabric::garden_block`).
    for (k, quad) in yards_in.iter().enumerate() {
        let tone = shade(rgb(0.42, 0.47, 0.27), 0.9 + 0.15 * hash(k as i32, 7, site.seed));
        soil.lay(quad, &[[1.0, 0.0]], tone, GRASS);
        let mut trees = rng.trees(0x7a4d ^ k as u32);
        if trees.chance(0.6) {
            let at = lerp(middle(quad), quad[k % 4], trees.range(0.0, 0.4));
            near.tree(
                at,
                trees.range(0.6, 0.85) * TREE_FINE,
                trees.pick(&[TREE_WALNUT, TREE_OLIVE, TREE_SHRUB]),
                trees.unit(),
            );
        }
    }
    for (plot, faces) in &gardens {
        fabric.garden_block(&mut near, &mut soil, plot, *faces, &mut rng);
    }
    // Its lesser ways, cobbled as its lanes.
    for way in &byways {
        lay_road(
            &mut soil,
            way,
            lane_half,
            if laid.is_some() { rgb(0.6, 0.52, 0.41) } else { rgb(0.66, 0.57, 0.43) },
            |_| 1.0,
        );
    }
    // The amphitheatre's houses: a ring of them facing out onto Via Torta, a ring within facing the little square
    // inside, wall to wall, each lot as wide on its street as any in the town.
    if let Some((c, way, (a, b))) = amphitheatre {
        let side = turn(way);
        // Its oval as the houses keep it, a little uneven (no line the town drew is a perfect curve).
        let seed = site.seed ^ 0xa3f1;
        let oval = |t: f32, k: f32| {
            let wobble = 1.0 + 0.09 * (smooth2(1.3 * t.cos() + 4.0, 1.3 * t.sin() + 4.0, seed) - 0.5);
            add(c, mul(add(mul(way, k * a * t.cos()), mul(side, k * b * t.sin())), wobble))
        };
        // Where lanes run in through its ring: Via de' Bentaccordi on one side, the way into Piazza de' Peruzzi on
        // another.
        let gaps = [rng.range(0.0, TAU), rng.range(0.0, TAU)];
        let gaps = [gaps[0], gaps[0] + PI * rng.range(0.6, 1.3), gaps[1]];
        let in_gap = |t: f32, wide: f32| gaps.iter().any(|g| ((t - g + PI).rem_euclid(TAU) - PI).abs() < wide);
        let ring = |out: &mut Geometry, rng: &mut Rng, (k0, k1): (f32, f32), facing_out: bool| {
            let front = if facing_out { k1 } else { k0 };
            // Equal fronts along the street's curve.
            let edge: Vec<P2> = (0..=96).map(|i| oval(TAU * i as f32 / 96.0, front)).collect();
            let line = Line::new(edge);
            let lots = (line.length() / (0.1 * FINE)).round().max(6.0) as usize;
            let at = |s: f32| {
                let p = line.at(line.length() * s).0;
                let rel = sub(p, c);
                let (u, v) = (dot(rel, way) / (front * a), dot(rel, side) / (front * b));
                v.atan2(u)
            };
            for i in 0..lots {
                let (t0, t1) = (at(i as f32 / lots as f32), at((i + 1) as f32 / lots as f32));
                let t1 = if t1 < t0 { t1 + TAU } else { t1 };
                let (f0, f1, b0, b1) = if facing_out {
                    (oval(t0, k1), oval(t1, k1), oval(t1, k0), oval(t0, k0))
                } else {
                    (oval(t1, k0), oval(t0, k0), oval(t0, k1), oval(t1, k1))
                };
                // Each lot its own depth; none where a lane runs in.
                let deep = rng.range(0.82, 1.0);
                let (b0, b1) = (lerp(f1, b0, deep), lerp(f0, b1, deep));
                let lot = [f0, f1, b0, b1];
                if in_gap(0.5 * (t0 + t1), if facing_out { 0.22 } else { 0.35 }) || rng.chance(0.06) {
                    continue;
                }
                if let Built::Hall(hall) = fabric.house(out, &lot, 0.8, rng) {
                    hall.draw(out, (false, false));
                }
            }
        };
        ring(&mut near, &mut rng, (0.62, 1.0), true);
        ring(&mut near, &mut rng, (0.3, 0.6), false);
        let street: Vec<P2> = (0..=64).map(|i| oval(TAU * i as f32 / 64.0, 1.0 + LANE / b + 0.06)).collect();
        lay_road(&mut soil, &street, 1.1 * LANE, rgb(0.66, 0.57, 0.43), |_| 1.0);
        let piazza: Vec<P2> = (0..24).map(|i| oval(TAU * i as f32 / 24.0, 0.28)).collect();
        let fan: Vec<P2> = std::iter::once(c).chain(piazza.iter().copied()).chain(piazza.first().copied()).collect();
        for k in 1..fan.len() - 1 {
            soil.lay(&[fan[0], fan[k], fan[k + 1]], &[[1.0, 0.0]], rgb(0.77, 0.67, 0.51), PAVED);
        }
    }
    let mut lanes_in = Vec::new();
    let mut street_taken: Option<Taken> = None;
    // A terra murata is built up to its walls as they are drawn.
    let outside_walls = |p: P2| -> f32 {
        match (circuits.first(), closed_circuits.first()) {
            (Some(c), Some(ring)) => {
                let d = away(ring, p);
                if within(c, p) { -d } else { d }
            }
            _ => outside(p),
        }
    };
    if small {
        let laid_out = street_town(
            &fabric,
            (&mut standing, &mut near, &mut soil, &mut rng),
            (heart, extent, &walls_ring),
            (&square, &squares, &streets_in),
            &mains,
            &precincts,
            if spine.is_some() { &outside_walls } else { &outside },
            (site.is_town, site.walls > 0, site.size.built),
            (
                spine.as_ref(),
                own.and_then(|p| p.towers)
                    .or_else(|| small_marks.and_then(|s| s.noble_towers.as_ref()).and_then(|t| t.standing())),
            ),
        );
        lanes_in = laid_out.0;
        // (A small town's houses and gardens kept off by all that is laid after them: the fields come up to them.)
        if site.is_town {
            street_taken = Some(laid_out.1);
        }
    }
    for lane in &lanes_in {
        lay_road(&mut soil, lane, 0.016 * FINE, rgb(0.64, 0.56, 0.43), |_| 1.0);
    }
    #[cfg(test)]
    BUILT.with(|b| *b.borrow_mut() = precincts.iter().map(|p| p.kind).collect());
    #[cfg(test)]
    NAMED_BUILT.with(|b| *b.borrow_mut() = named.iter().map(|(_, b)| b.form.clone()).collect());
    for (kind, precinct) in precincts.iter().map(|p| (p.kind, p)) {
        let town = Town {
            frame: &precinct.frame,
            stone: stuff.stone,
            tiles,
            church: stuff.church,
            special: site.special,
            dome: own.is_some_and(|p| p.dome),
        };
        let b = precinct.block;
        if let Some(c) = own.and_then(|p| p.cathedral.as_ref()).filter(|_| kind == Kind::Cathedral) {
            let mason = own_cathedral(precinct, K / ground.metres_a_unit(heart));
            let stuffs = super::named::Stuffs { marble: stuff.church, stone: stuff.stone, tiles };
            super::named::build(&mut standing, &mut soil, &mason, c, &stuffs, &mut rng);
            // Its crane where the evidence has one standing on it in 1490 (Milan's, at the tiburio begun that year).
            if marks.is_some_and(|m| m.buildings.iter().any(|b| b.kind == "cathedral" && b.crane)) {
                let at = mason.drawn(0.38 * c.long, 0.22 * c.wide);
                scaled(&mut standing, &mut soil, at, GRAND, |standing, _| crane(standing, at, mason.inward));
            }
            continue;
        }
        // Built at the town's own measure, drawn at the one scale about its front (a convent's plan at its own,
        // `CONVENT_ACROSS`).
        let scale = if kind == Kind::Friary { (CONVENT_ACROSS, GRAND) } else { (GRAND, GRAND) };
        scaled_by(&mut standing, &mut soil, precinct.at, scale, |standing, soil| match kind {
            Kind::Citadel => town.citadel(standing, soil, b),
            Kind::Rocca => town.rocca(standing, soil, b),
            Kind::Cathedral => town.cathedral(standing, soil, b, &mut rng),
            Kind::Friary => town.convent(standing, soil, b, &mut rng),
        });
    }
    {
        let stuffs = super::named::Stuffs { marble: stuff.church, stone: stuff.stone, tiles };
        for (mason, b) in &named {
            super::named::build(&mut standing, &mut soil, mason, b, &stuffs, &mut rng);
            // (A crane standing on it where the evidence has one: Pavia's new Duomo, begun 1488.)
            if b.crane {
                let at = mason.drawn(0.7 * b.long, 0.0);
                scaled(&mut standing, &mut soil, at, GRAND, |standing, _| crane(standing, at, mason.inward));
            }
        }
    }
    if rome {
        let way = axis;
        if let Some((p, _)) = monuments.first() {
            colosseum(&mut standing, &mut soil, *p, way);
        }
        if let Some((p, _)) = monuments.get(1) {
            castle_of_the_angel(&mut standing, &mut soil, *p, way, stuff.stone, tiles);
        }
        if let Some((p, _)) = monuments.get(2) {
            old_st_peters(&mut standing, &mut soil, *p, way, tiles);
        }
        for quad in &vineyards {
            if !quad.iter().all(|p| ground.buildable(land, *p, 0.1)) {
                continue;
            }
            let (kind, crop) = rng.pick(&[
                (VINES, (0.55, 0.46, 0.35)),
                (VINES, (0.52, 0.44, 0.33)),
                (MEADOW, (0.33, 0.4, 0.25)),
                (SOWN, (0.5, 0.46, 0.34)),
            ]);
            let lie = unit(sub(quad[1], quad[0]));
            soil.field(
                middle(quad),
                quad,
                |_| 1.0,
                lie[1].atan2(lie[0]),
                shade(rgb_of(crop), rng.range(0.9, 1.08)),
                kind,
            );
            if rng.chance(0.15) {
                let c = middle(quad);
                let ruin = framed(c, lie, turn(lie), (-0.08, 0.08), (-0.015, 0.015));
                standing.prism(c, &ruin, 0.0, rng.range(0.03, 0.08), rgb(0.8, 0.72, 0.58), STONE);
            }
        }
    }

    // The walls: a great tower at every turn, the curtain between, a gatehouse where a main road leaves; over a
    // river a tower on each bank and the curtain on arches between them. As the sim has them: none for an open
    // town; a town's lower and thinner, with smaller towers; stone walls as great as Genoa's.
    let mut gates: Vec<(P2, P2)> = Vec::new();
    for turns in circuits.iter().filter(|_| site.walls > 0) {
        let walls = Line::new(turns.iter().chain(turns.first()).copied().collect());
        if walls.length() < 1.0 {
            continue;
        }
        let k = if site.is_town {
            if site.walls >= 2 { 0.7 } else { 0.55 }
        } else if site.walls >= 2 {
            1.0
        } else {
            0.7
        };
        let wet = |p: P2| ground.river(p) || ground.shore(p) < 0.0;
        let total = walls.length();
        let mut stops: Vec<(f32, bool, bool)> = Vec::new();
        let mut gate_at: Vec<f32> = Vec::new();
        // (Laid out as it stood, a gate is one tall square tower over its archway, as Florence's were.)
        let gate_half = if laid.is_some() {
            0.022
        } else if site.is_town {
            0.105 * WALLED
        } else {
            0.13 * WALLED
        };
        let gate_min = if site.is_town { 0.18 } else { 0.4 };
        for m in &mains {
            for (_, a) in crossings(&m.line, &walls) {
                // (A road that comes in over its bridge meets the walls where they go over the river: its gate
                // stands at the bridgehead on the nearer bank, and the walls go on over the water from bank to bank.)
                let dry = |b: f32, by: f32| [-1.0, 0.0, 1.0].iter().all(|h| !wet(walls.at(b + h * by).0));
                let a = if !dry(a, gate_half) {
                    let tries = || (1..=60).flat_map(|k| [a + 0.02 * k as f32, a - 0.02 * k as f32]);
                    tries()
                        .find(|b| dry(*b, gate_half + 0.03))
                        .or_else(|| tries().find(|b| dry(*b, 0.03)))
                        .map_or(a, |b| b.rem_euclid(total))
                } else {
                    a
                };
                if gate_at.iter().any(|g| (g - a).abs() < gate_min || total - (g - a).abs() < gate_min) {
                    continue;
                }
                gate_at.push(a);
                stops.push(((a - gate_half).rem_euclid(total), true, false));
                stops.push(((a + gate_half).rem_euclid(total), false, false));
                let (p, u) = walls.at(a);
                let out = if within(turns, add(p, mul(turn(u), 0.05))) { mul(turn(u), -1.0) } else { turn(u) };
                gates.push((p, out));
            }
        }
        // Laid out as it stood: a gatehouse at each of its gates, a road out of it or not.
        let mut forecourts: Vec<f32> = Vec::new();
        if let (Some(l), Some(s)) = (laid, &survey) {
            for g in &l.gates {
                let a = walls.along(s.place(g.at));
                if g.antiporto {
                    forecourts.push(a);
                }
                if gate_at.iter().any(|g| (g - a).abs() < 0.12 || total - (g - a).abs() < 0.12) {
                    continue;
                }
                gate_at.push(a);
                stops.push(((a - gate_half).rem_euclid(total), true, false));
                stops.push(((a + gate_half).rem_euclid(total), false, false));
                let (p, u) = walls.at(a);
                let out = if within(turns, add(p, mul(turn(u), 0.05))) { mul(turn(u), -1.0) } else { turn(u) };
                gates.push((p, out));
            }
        }
        let near_gate = |a: f32, by: f32| gate_at.iter().any(|g| (g - a).abs() < by || total - (g - a).abs() < by);
        let n_turns = walls.lengths.len() - 1;
        let mut last_corner = f32::MIN;
        for (i, &a) in walls.lengths[..n_turns].iter().enumerate() {
            // (Laid out as it stood, a tower only where its line truly turns, and not hard by another: its surveyed
            // line has a point every few dozen metres, and a tower on each stood them shoulder to shoulder.)
            if laid.is_some() {
                let prev = walls.points[(i + n_turns - 1) % n_turns];
                let next = walls.points[(i + 1) % n_turns];
                let here = walls.points[i];
                let bend = dot(unit(sub(here, prev)), unit(sub(next, here)));
                if bend > 0.9 || a - last_corner < 0.12 {
                    continue;
                }
                last_corner = a;
            }
            if !near_gate(a, 0.24 * WALLED) {
                stops.push((a, false, true));
            }
        }
        // The banks of the rivers it crosses.
        let mut a = 0.0;
        let mut was = wet(walls.at(0.0).0);
        while a < total {
            let now = wet(walls.at(a).0);
            if now != was && !near_gate(a, 0.2 * WALLED) {
                stops.push((if now { a - 0.04 * WALLED } else { a + 0.04 * WALLED }.rem_euclid(total), false, true));
            }
            was = now;
            a += 0.02;
        }
        stops.sort_by(|x, y| x.0.total_cmp(&y.0));
        // A tower at least every bowshot (Florence's some 115 metres apart), as far as drawn.
        let mut all: Vec<(f32, bool, bool)> = Vec::new();
        for i in 0..stops.len() {
            all.push(stops[i]);
            let next = if i + 1 < stops.len() { stops[i + 1].0 } else { stops[0].0 + total };
            if stops[i].1 {
                continue;
            }
            let gap = next - stops[i].0;
            // (Laid out as it stood, at its true spacing: Florence's 73 towers on 8.5 km of wall.)
            let count = if laid.is_some() {
                ((gap / 0.22).round() as usize).saturating_sub(1)
            } else {
                (gap / 0.55).floor() as usize
            };
            for c in 1..=count {
                let at = stops[i].0 + gap * c as f32 / (count + 1) as f32;
                if !near_gate(at.rem_euclid(total), 0.22 * WALLED) && !wet(walls.at(at.rem_euclid(total)).0) {
                    all.push((at.rem_euclid(total), false, false));
                }
            }
        }
        all.sort_by(|x, y| x.0.total_cmp(&y.0));
        // (Two stops hard by each other are one; a gate's never gives way to a tower's or a bank's.)
        all.dedup_by(|x, y| {
            let close = (x.0 - y.0).abs() < 0.08 * WALLED;
            if close && x.1 && !y.1 {
                *y = *x;
            }
            close
        });
        // No turn of the walls in the water (the user, 20 November: the wall "left one side open on the river"; a
        // corner fell in the river there and neither stretch from it was built): the walls go over from bank to
        // bank instead. A gate's own ends stay.
        let count = all.len();
        let all: Vec<(f32, bool, bool)> = (0..count)
            .filter(|&i| all[i].1 || all[(i + count - 1) % count].1 || !wet(walls.at(all[i].0).0))
            .map(|i| all[i])
            .collect();
        let nodes: Vec<Node> =
            all.iter().map(|(a, gate, corner)| Node { at: walls.at(*a).0, gate: *gate, corner: *corner }).collect();
        let stone = stuff.stone;
        // Each curtain stands on dry ground (its ends may touch the bank); where it goes over the river from bank to
        // bank it stands on arches with the water running under them; never out into the sea or a lake. A tower
        // stands where a curtain or a gate does.
        let over_river: Vec<bool> = (0..nodes.len())
            .map(|i| {
                let (p, q) = (nodes[i].at, nodes[(i + 1) % nodes.len()].at);
                // (Where a road comes over the river on its bridge there, the bridge is the walls' way over, its gate
                // at the bridgehead; no second wall across the water beside it.)
                let span = Line::new(vec![p, q]);
                !wet(p)
                    && !wet(q)
                    && (1..12).any(|s| ground.river(lerp(p, q, s as f32 / 12.0)))
                    && (1..12).all(|s| ground.shore(lerp(p, q, s as f32 / 12.0)) > 0.0)
                    && length(sub(q, p)) < 2.5
                    && mains.iter().all(|m| crossings(&m.line, &span).iter().all(|(_, b)| !ground.river(span.at(*b).0)))
            })
            .collect();
        let built: Vec<bool> = (0..nodes.len())
            .map(|i| {
                let (p, q) = (nodes[i].at, nodes[(i + 1) % nodes.len()].at);
                over_river[i] || (1..6).all(|s| !wet(lerp(p, q, s as f32 / 6.0)))
            })
            .collect();
        for i in 0..nodes.len() {
            let p = nodes[i].at;
            let before = (i + nodes.len() - 1) % nodes.len();
            if wet(p) || !(built[i] || built[before]) {
                continue;
            }
            let next = &nodes[(i + 1) % nodes.len()];
            let along = unit(sub(next.at, p));
            let angle = PI / 4.0 + along[1].atan2(along[0]);
            let tone = shade(stone, rng.range(0.94, 1.05));
            // Laid out as it stood (Florence's walls of 1333 some 2 metres thick and 12 high, 73 square towers some
            // 23 metres high every 115 metres or so, its gates tall square towers over their arches): drawn as its
            // houses are, a thin battlemented curtain between square towers, each gate one tower.
            if laid.is_some() {
                let from = standing.mark();
                let before_gate = nodes[before].gate;
                if nodes[i].gate {
                    // The gate: a tall square tower over the wall, broader and twice as high as its towers, the road
                    // through its arch (as Porta San Niccolo still stands; Cosimo I cut the rest down after 1526).
                    let at = lerp(p, next.at, 0.5);
                    let (radius, tall) = (0.1 * k, 0.5 * k);
                    standing.great_tower(at, radius, 4, angle, tall, stone, None);
                    let half = radius * std::f32::consts::FRAC_1_SQRT_2;
                    let n = turn(along);
                    for hand in [-1.0f32, 1.0] {
                        let face = add(at, mul(n, hand * (half + 0.003)));
                        let (l, r) = (sub(face, mul(along, 0.45 * half)), add(face, mul(along, 0.45 * half)));
                        let arch = [
                            up(l, 0.0),
                            up(r, 0.0),
                            up(r, 0.36 * tall),
                            up(lerp(l, r, 0.5), 0.42 * tall),
                            up(l, 0.36 * tall),
                        ];
                        standing.face(
                            &arch,
                            &[[0.0, 0.0]],
                            at,
                            [n[0] * hand, 0.0, n[1] * hand],
                            &[rgb(0.11, 0.09, 0.08)],
                            PLAIN,
                        );
                    }
                    standing.shrink_by(from, at, (WALLED, TOWERS_HIGH), true);
                    // Porta Romana's antiporto: a walled forecourt before the gate, the road through its far side.
                    let here = walls.along(at);
                    if forecourts.iter().any(|f| (f - here).abs() < 0.1) {
                        let out = if within(turns, add(at, mul(n, 0.05))) { mul(n, -1.0) } else { n };
                        let (w, d) = (0.05, 0.1);
                        let c = [
                            add(at, mul(along, w)),
                            add(add(at, mul(along, w)), mul(out, d)),
                            add(add(at, mul(along, 0.25 * w)), mul(out, d)),
                            add(add(at, mul(along, -0.25 * w)), mul(out, d)),
                            add(add(at, mul(along, -w)), mul(out, d)),
                            add(at, mul(along, -w)),
                        ];
                        for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[3], c[4]), (c[4], c[5])] {
                            stretched(&mut standing, a, b, (WALLED, WALLED_HIGH), |o, a, b| {
                                o.curtain(a, b, 0.13 * k, 0.03 * k, stone)
                            });
                        }
                    }
                    continue;
                }
                if !before_gate {
                    let roof = if rng.chance(0.15) { Some(tiles) } else { None };
                    standing.great_tower(p, 0.042 * k, 4, angle, 0.27 * k, tone, roof);
                    standing.shrink_by(from, p, (WALLED, TOWERS_HIGH), true);
                }
                if !built[i] {
                    continue;
                }
                let by = (WALLED, WALLED_HIGH);
                if over_river[i] {
                    let channel = {
                        let wet: Vec<f32> =
                            (1..40).map(|s| s as f32 / 40.0).filter(|t| ground.river(lerp(p, next.at, *t))).collect();
                        if wet.is_empty() { 0.5 } else { wet.iter().sum::<f32>() / wet.len() as f32 }
                    };
                    stretched(&mut standing, p, next.at, by, |out, a, b| {
                        water_wall(out, channel, a, b, (0.17 * k, 0.03 * k), (stone, tiles))
                    });
                } else {
                    stretched(&mut standing, p, next.at, by, |out, a, b| out.curtain(a, b, 0.17 * k, 0.03 * k, stone));
                }
                continue;
            }
            // Each built in life at the town's own measure and drawn at the one scale (WALLED across, WALLED_HIGH up): a
            // great town's stone curtain some 12 metres high and 2.5 thick, its towers 8 to 10 metres square and some
            // 20 to 24 high, its gate towers higher; a lesser circuit and a small town's as much lower and thinner as
            // `k` says (Florence's of 1333 12 metres high and 2 thick, its towers 23; Siena's, Lucca's medieval
            // circuits about as high; a terra murata's some 7 to 9).
            let from = standing.mark();
            if nodes[i].gate || nodes[(i + nodes.len() - 1) % nodes.len()].gate {
                if site.is_town {
                    standing.great_tower(p, life(7.0) * k, 4, angle, life(24.0) * k, stone, None);
                } else {
                    standing.great_tower(p, life(7.0) * k, 10, 0.0, life(26.0) * k, stone, None);
                }
            } else if nodes[i].corner {
                standing.great_tower(p, life(7.5) * k, 4, angle, life(24.0) * k, tone, Some(tiles));
            } else if site.is_town || rng.chance(0.6) {
                let roof = if rng.chance(0.25) { Some(tiles) } else { None };
                standing.great_tower(p, life(6.0) * k, 4, angle, life(20.0) * k, tone, roof);
            } else {
                standing.great_tower(p, life(5.5) * k, 10, 0.0, life(20.0) * k, tone, None);
            }
            standing.shrink_by(from, p, (WALLED, TOWERS_HIGH), true);
            if !built[i] {
                continue;
            }
            let by = (WALLED, WALLED_HIGH);
            if over_river[i] {
                // The channel: the wettest stretch's middle, where boats go.
                let channel = {
                    let wet: Vec<f32> =
                        (1..40).map(|s| s as f32 / 40.0).filter(|t| ground.river(lerp(p, next.at, *t))).collect();
                    if wet.is_empty() { 0.5 } else { wet.iter().sum::<f32>() / wet.len() as f32 }
                };
                stretched(&mut standing, p, next.at, by, |out, a, b| {
                    water_wall(out, channel, a, b, (life(12.0) * k, life(2.5) * k), (stone, tiles))
                });
            } else if nodes[i].gate {
                stretched(&mut standing, p, next.at, (WALLED, TOWERS_HIGH), |out, a, b| {
                    gatehouse(out, a, b, life(18.0) * k, stone, Some(tiles))
                });
            } else if site.is_town {
                // A small town's curtain between its towers wanders a little, out from the town, as it was built
                // along the ground (the coordinator: "walls drawn as short straight runs between towers should wander a
                // little"): in three pieces, its two bends pushed out by a few metres each, unevenly.
                let (a, b) = (p, next.at);
                let along = sub(b, a);
                let mut out_way = unit(turn(along));
                if dot(out_way, sub(lerp(a, b, 0.5), heart)) < 0.0 {
                    out_way = mul(out_way, -1.0);
                }
                let swing = |f: f32, salt: u32| {
                    let m = lerp(a, b, f);
                    let w = 0.004 + 0.008 * hash((m[0] * 211.0) as i32, (m[1] * 197.0) as i32, site.seed ^ salt);
                    add(m, mul(out_way, w.min(0.08 * length(along))))
                };
                let points = [a, swing(0.33, 0x1d), swing(0.67, 0x2e), b];
                for pair in points.windows(2) {
                    stretched(&mut standing, pair[0], pair[1], by, |out, a, b| {
                        out.curtain(a, b, life(12.0) * k, life(2.5) * k, stone)
                    });
                }
            } else {
                stretched(&mut standing, p, next.at, by, |out, a, b| {
                    out.curtain(a, b, life(12.0) * k, life(2.5) * k, stone)
                });
            }
        }
    }

    // Laid out as it stood: the river between low walls on both banks within the town walls (the Catena's Arno, its
    // houses right behind them or rising from the water), the bridges from one to the other.
    {
        let stone = shade(stuff.stone, 0.92);
        for line in &embankments {
            for pair in line.windows(2) {
                garden_wall(&mut standing, pair[0], pair[1], (0.006, 0.016), stone);
            }
        }
    }

    // Outside the walls. The cost of reaching each point from the old town, much cheaper along the roads: the
    // borghi run out along them from the gates, thick at first and thinning; between them up to the walls, kitchen
    // gardens and fields.
    let inside_cells: Vec<usize> =
        (0..lie.kind.len()).filter(|k| lie.kind[*k] == LAND && outside(lie.point(*k)) < 0.0).collect();
    let grown_field = lie.spread(&inside_cells.iter().map(|&k| (k, 0.0)).collect::<Vec<_>>(), 0.33);
    let suburb = |p: P2| 1.0 - smoothstep(0.0, spread.max(0.05), lie.at(&grown_field, p));
    let mut taken = Taken::fine(heart, extent, TAKEN);
    if let Some(street) = &street_taken {
        taken.absorb(street);
    }
    let mut streams: Vec<Vec<(P2, f32)>> = Vec::new();
    // (An open town holds no ground of its own beyond what its houses and gardens took.)
    let unwalled_town = site.is_town && site.walls == 0;
    {
        for q in quarters.iter().filter(|_| !unwalled_town) {
            let edge: Vec<P2> = (0..Rays::COUNT).map(|k| q.wall_point(k, 0.08)).collect();
            taken.claim(&edge);
            let mut closed = edge.clone();
            closed.push(edge[0]);
            taken.claim_line(&closed, 0.03);
        }
        for c in circuits.iter().filter(|_| !unwalled_town) {
            taken.claim(c);
        }
        for m in &mains {
            taken.claim_line(&m.line.points, MAIN);
        }
        // A great inland city's radial Navigli canals feeding its moat (Milan's Naviglio Grande and Martesana).
        if moated {
            let mut angles: Vec<f32> = mains.iter().map(|m| angle_of(heart, m.line.at(1.2).0)).collect();
            angles.sort_by(f32::total_cmp);
            let mut gaps: Vec<(f32, f32)> = (0..angles.len())
                .map(|i| {
                    let a = angles[i];
                    let b = if i + 1 < angles.len() { angles[i + 1] } else { angles[0] + TAU };
                    (b - a, a + 0.5 * (b - a))
                })
                .filter(|(g, _)| *g > 0.55)
                .collect();
            gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, theta) in gaps.into_iter().take(navigli) {
                let k = ((theta.rem_euclid(TAU) / TAU * Rays::COUNT as f32).round() as usize) % Rays::COUNT;
                let dir = [theta.cos(), theta.sin()];
                let side = turn(dir);
                let moat_pt = quarters[0].wall_point(k, MOAT_MIDDLE);
                let mut canal: Vec<(P2, f32)> = Vec::new();
                let mut cur = moat_pt;
                for s in 0..36 {
                    let wobble = 0.06 * (smooth2(cur[0] * 0.9, cur[1] * 0.9, site.seed ^ 0x4e61) - 0.5);
                    let next =
                        if s == 0 { cur } else { add(moat_pt, add(mul(dir, s as f32 * 0.16), mul(side, wobble))) };
                    if s > 2
                        && (!ground.buildable(land, next, 0.2)
                            || mains.iter().any(|m| away(&m.line.points, next) < 0.28))
                    {
                        break;
                    }
                    canal.push((next, 0.032));
                    cur = next;
                    if length(sub(cur, heart)) > extent - 0.4 {
                        break;
                    }
                }
                if canal.len() >= 8 {
                    lay_stream(&mut soil, &canal, false, false);
                    taken.claim_line(&canal.iter().map(|(p, _)| *p).collect::<Vec<_>>(), 0.07);
                    streams.push(canal);
                }
            }
        }
    }
    let fits = |p: P2| {
        land.holds(ground.county(p), p)
            && !ground.river(p)
            && ground.shore(p) > 0.1
            && ground.grade(p) < GRADE_MOST * 1.5
            && outside(p) > 0.1
            && !in_walls(p)
    };
    // Where a main road leaves the town for the last time (past its quarters across the river).
    let gate_of = |m: &Main| {
        let (mut last, mut a) = (0.0, 0.0);
        while a < m.line.length().min(m.own + 1.0) {
            if outside(m.line.at(a).0) <= 0.0 {
                last = a;
            }
            a += 0.03;
        }
        last
    };
    // The ways it knows on its land (`Ways`): the network's drawn about it, the lanes among its own streets, its main
    // roads from their gates out to its circle (where the network's go on); then each lane, track and path it lays,
    // as it is laid, so that the next joins the nearest and its fields keep off them all.
    let mut ways = Ways::new();
    for stretch in &site.roads {
        ways.known(stretch.points.iter().map(|p| ground.local(*p)).collect(), stretch.rank);
    }
    let inner = ways.list.len();
    for lane in &lanes_in {
        ways.known(lane.clone(), CARRAIA);
    }
    let own_ways = ways.list.len();
    for m in &mains {
        let gate = gate_of(m);
        if !site.is_town {
            // A seat's, as approved.
            let drawn: Vec<P2> = m
                .line
                .points
                .iter()
                .zip(&m.line.lengths)
                .filter(|(_, l)| **l >= gate - 0.05 && **l <= m.own + 1e-4)
                .map(|(p, _)| *p)
                .collect();
            ways.lay_as_is(drawn, m.rank);
            continue;
        }
        let start = (gate - 0.06).max(0.0);
        let end = m.own.min(m.line.length());
        if end <= start + 0.02 {
            continue;
        }
        let mut drawn: Vec<P2> = Vec::new();
        drawn.push(m.line.at(start).0);
        if gate > start + 0.01 && gate < end - 0.01 {
            drawn.push(m.line.at(gate).0);
        }
        for (p, l) in m.line.points.iter().zip(&m.line.lengths) {
            if *l > gate.max(start) + 1e-4 && *l < end - 1e-4 {
                drawn.push(*p);
            }
        }
        drawn.push(m.line.at(end).0);
        ways.lay_as_is(drawn, m.rank);
    }
    // A lane over the land as a road finds its way (`going`: slanting up a slope, round rough ground), taking to
    // the lanes already trodden where one goes its way, so lanes fork; never through the walls.
    let mut lane = |from: P2, to: P2| -> Option<Vec<P2>> {
        let path =
            route_by(from, to, 0.1, (1.0, 1.2), |p, q| if outside(q) < 0.1 { None } else { cost(p, q, &trodden) });
        if path.len() < 2 || length(sub(path[path.len() - 1], to)) > 0.15 {
            return None;
        }
        tread_all(&path, &mut trodden);
        Some(wandering(&natural(&path, 0.045), (1.2, 0.3), site.seed ^ 0x1a2e, |_| 0.035))
    };
    // A road of its own that ends at its circle (over its bridge, or out to its fields) goes on to the nearest way
    // ahead of it, as a lane, if one is near.
    for (i, m) in mains.iter().enumerate().filter(|(_, m)| m.leaves.is_none() && m.line.points.len() >= 2) {
        let n = m.line.points.len();
        let (end, ahead) = (m.line.points[n - 1], unit(sub(m.line.points[n - 1], m.line.points[n - 2])));
        let onward = ways.nearest(end, 3.5, |k, _| k != own_ways + i && !(inner..own_ways).contains(&k));
        if let Some((to, _, gap)) = onward
            && gap > 0.3
            && dot(unit(sub(to, end)), ahead) > 0.2
            && let Some(line) = lane(end, to)
        {
            ways.lay(ground, &line, VICINALE);
        }
    }
    ways.claim(&mut taken, 0.01);
    // On each main road an inn near the gate and a church of the borgo further out; a friary outside a city's gate.
    for (k, m) in mains.iter().enumerate().filter(|_| growth > 0.2) {
        let gate = gate_of(m);
        for (what, a, hand) in
            [(0, gate + 0.3 + 0.1 * k as f32, 1.0), (1, gate + 0.7 + 0.1 * k as f32, -1.0), (2, gate + 0.25, -1.0)]
        {
            if what == 2 && (k % 2 == 1 || size < 8.0) {
                continue;
            }
            let (p, u) = m.line.at(a);
            let n = mul(turn(u), hand);
            let at = add(p, mul(n, 0.05));
            // The inn and the chapel drawn as fine as the houses about them, the friary at a convent's measure across
            // (`CONVENT_ACROSS`), all at the one scale.
            let k = if what == 2 { CONVENT_ACROSS } else { CHURCH };
            let foot = if what == 2 {
                framed(at, u, n, (-0.19 * k, 0.19 * k), (0.0, 0.36 * k))
            } else {
                framed(at, u, n, (-0.13 * k, 0.13 * k), (0.0, 0.3 * k))
            };
            if foot.iter().all(|q| fits(*q)) && taken.free(&foot) {
                taken.claim(&foot);
                let up = if what == 2 { GRAND } else { k };
                scaled_by(&mut standing, &mut soil, at, (k, up), |standing, soil| match what {
                    0 => inn(standing, soil, at, u, n, &mut rng),
                    1 => chapel(standing, soil, at, u, n, &mut rng),
                    _ => friars(standing, soil, at, u, n, &mut rng),
                });
            }
        }
    }
    // The borghi: both hands of each main road from its gate, as thick as the town grew there; their gardens run
    // back to the fields, with no lane behind them (the user, 20 November: "There too many roads, make them
    // simpler"), and the outskirts fill in between.
    for m in &mains {
        let gate = gate_of(m);
        let to = m.line.length().min(gate + 7.0);
        let dense = |a: f32| 0.97 * suburb(m.line.at(a).0);
        for hand in [-1.0, 1.0] {
            let street = Street {
                hand,
                from: gate + 0.1 * WALLED,
                to,
                setback: 0.048,
                plot: 0.28 * BORGO,
                lanes: false,
                fine: FINE,
            };
            if site.is_town {
                frontage_lod(
                    &mut near,
                    Some(&fabric.far),
                    &mut soil,
                    &mut taken,
                    &mut rng,
                    &m.line,
                    street,
                    &dense,
                    &fits,
                );
            } else {
                frontage(&mut standing, &mut soil, &mut taken, &mut rng, &m.line, street, &dense, &fits);
            }
        }
    }

    // The villages, out on the main roads where the borghi have thinned, each a little off its road on a lane of its
    // own, among its fields. Small towns of `places.bin` leave villages to P-50.
    let mut villages: Vec<(P2, P2, P2)> = Vec::new();
    {
        let wanted = if site.is_town { 0 } else { 2 + (size / 5.0) as usize };
        for _ in 0..240 {
            if villages.len() >= wanted || mains.is_empty() {
                break;
            }
            let m = &mains[((rng.unit() * mains.len() as f32) as usize).min(mains.len() - 1)];
            let gate = gate_of(m);
            // Close by, just past where the borghi thin out (the user, 20 November: "the villages are too far from
            // the city, make them closer").
            let a = rng.range(gate + 0.5 + 1.4 * spread, gate + 1.5 + 1.8 * spread);
            if a > m.line.length() - 0.2 {
                continue;
            }
            let (q, u) = m.line.at(a);
            let n = mul(turn(u), rng.pick(&[-1.0, 1.0]));
            let v = add(q, mul(n, rng.range(0.5, 0.7)));
            let level = [[0.0, 0.0], [0.4, 0.0], [-0.4, 0.0], [0.0, 0.4], [0.0, -0.4]]
                .iter()
                .all(|o| ground.buildable(land, add(v, *o), 0.25) && ground.grade(add(v, *o)) < 700.0);
            let apart = villages.iter().all(|(w, _, _)| length(sub(*w, v)) > 1.3)
                && mains.iter().all(|o| away(&o.line.points, v) > 0.45)
                && outside(v) > 0.75;
            if level && apart && taken.free(&ngon(v, 0.45, 10, 0.0)) {
                villages.push((v, n, q));
            }
        }
    }
    // Each village on its street, its lane found over the land to its road; then lanes between the villages and to
    // the roads about them.
    for (v, way, q) in &villages {
        for poly in village(&mut standing, &mut soil, &mut ways, ground, land, *v, *way, (style, FINE), &mut rng) {
            taken.claim(&poly);
        }
        let from = sub(*v, mul(*way, 0.42));
        let line = lane(from, *q).unwrap_or_else(|| vec![from, *q]);
        ways.lay(ground, &line, VICINALE);
    }
    cross_lanes(&mut ways, ground, &villages, &mut lane);
    // A castle on its hill above the town (Sant'Elmo over Naples) has its road up from the nearest way below.
    for &castle in &hill_castles {
        let from = add(castle, mul(unit(sub(heart, castle)), 0.12));
        if let Some((to, _, gap)) = ways.nearest(from, 2.5, |_, _| true)
            && gap > 0.05
            && let Some(line) = lane(from, to)
        {
            ways.lay(ground, &line, VICINALE);
        }
    }
    for k in own_ways..ways.list.len() {
        taken.claim_line(&ways.list[k].line, ways.list[k].half + 0.01);
    }

    // The villas out in the country by the main roads, each in its walled garden, its gate toward the road with a
    // drive down to it; the first the greatest.
    let mut estates: Vec<(P2, [P2; 4], [P2; 2], f32)> = Vec::new();
    // (How many at most: a small town of 4,000 one, a smaller none; a seat as approved.)
    let max_estates =
        if site.is_town { usize::from(site.size.people >= 4000.0) } else { (2.0 * growth + size / 3.0) as usize + 1 };
    for _ in 0..600 {
        if estates.len() >= max_estates || mains.is_empty() {
            break;
        }
        let m = &mains[((rng.unit() * mains.len() as f32) as usize).min(mains.len() - 1)];
        let gate = gate_of(m);
        let a = rng.range(gate + 0.5 + 1.5 * spread, gate + 4.5);
        if a > m.line.length() - 0.2 {
            continue;
        }
        let (on, u) = m.line.at(a);
        let back = mul(turn(u), rng.pick(&[-1.0, 1.0]));
        let big = if estates.len() < 2 && growth > 0.5 { 1.45 } else { 1.0 };
        let p = add(on, mul(back, rng.range(0.35, 0.9)));
        let (way, at) = (turn(back), sub(p, mul(back, 0.17 * big * FINE)));
        let foot = framed(at, way, back, (-0.21 * big * FINE, 0.21 * big * FINE), (-0.01 * FINE, 0.35 * big * FINE));
        let avenue_line = [at, add(on, mul(back, MAIN + 0.01))];
        let open = foot.iter().chain([&p]).all(|q| fits(*q) && ground.buildable(land, *q, 0.1))
            && taken.free(&foot)
            && outside(p) > 0.5
            && villages.iter().all(|(v, _, _)| length(sub(*v, p)) > 0.95)
            && estates.iter().all(|e| length(sub(e.0, at)) > 0.75)
            && (1..10).all(|k| {
                let q = lerp(avenue_line[0], avenue_line[1], k as f32 / 10.0);
                fits(q) && !taken.taken(q)
            });
        if open {
            taken.claim(&foot);
            taken.claim_line(&avenue_line, 0.03);
            scaled(&mut standing, &mut soil, at, FINE, |standing, soil| {
                villa(standing, soil, at, way, back, big, &mut rng)
            });
            avenue(&mut standing, avenue_line[0], avenue_line[1], &mut rng.trees(0xa7e3));
            ways.lay(ground, &avenue_line, CARRAIA);
            estates.push((at, foot, avenue_line, big));
        }
    }

    // Between the borghi, the outskirts out from the walls (`outskirts`), thickest by the walls and toward the
    // roads.
    {
        let reach = 0.3 + 1.1 * spread;
        let pick = |rng: &mut Rng| {
            let q = &quarters[(rng.unit() * quarters.len() as f32) as usize % quarters.len()];
            let k = (rng.unit() * Rays::COUNT as f32) as usize % Rays::COUNT;
            q.wall_point(k, rng.range(0.12, reach))
        };
        let chance = |p: P2, by_road: f32| {
            let by_walls = 1.0 - smoothstep(0.1, reach, outside(p));
            (0.15 + 0.85 * suburb(p)) * (0.35 + 0.65 * by_walls.max(1.0 - smoothstep(0.1, 0.6, by_road)))
        };
        let road_at = |p: P2| {
            mains
                .iter()
                .map(|m| (m.line.at(m.line.along(p)).0, away(&m.line.points, p)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        // More tries than the larger houses had: the finer fill as much ground.
        let tries = ((160.0 * walled * (0.35 + growth)) as usize).max(96);
        outskirts(
            (&mut standing, &mut soil, &mut taken, &mut rng),
            (&mut ways, ground),
            (tries, FINE),
            &pick,
            &chance,
            &road_at,
            &fits,
        );
    }

    // Kitchen gardens in strips and grass patches round the walls between the borghi.
    for _ in 0..(60.0 * walled) as usize {
        let q = &quarters[(rng.unit() * quarters.len() as f32) as usize % quarters.len()];
        let k = (rng.unit() * Rays::COUNT as f32) as usize % Rays::COUNT;
        let p = q.wall_point(k, rng.range(0.18, 0.7 + 1.5 * spread));
        if !fits(p) {
            continue;
        }
        // Square to the town's grid, as the fields beyond are.
        let (way, across) = (unit(axis), turn(unit(axis)));
        let roll = rng.unit();
        if roll < 0.6 {
            let (long, wide) = (rng.range(0.16, 0.32), rng.range(0.12, 0.22));
            let block = framed(p, way, across, (-long / 2.0, long / 2.0), (-wide / 2.0, wide / 2.0));
            if !block.iter().all(|q| fits(*q)) || !taken.free(&block) {
                continue;
            }
            taken.claim(&block);
            let strips = rng.pick(&[3, 4, 5]);
            for s in 0..strips {
                let u0 = -long / 2.0 + long * s as f32 / strips as f32;
                let strip = framed(p, way, across, (u0, u0 + long / strips as f32), (-wide / 2.0, wide / 2.0));
                let (kind, crop) = rng.pick(&[
                    (SOWN, (0.31, 0.39, 0.2)),
                    (SOWN, (0.5, 0.41, 0.32)),
                    (VINES, (0.55, 0.46, 0.35)),
                    (MEADOW, (0.33, 0.4, 0.25)),
                ]);
                let tone = shade(rgb_of(crop), rng.range(0.9, 1.08));
                soil.field(middle(&strip), &strip, |_| 1.0, way[1].atan2(way[0]), tone, kind);
            }
        } else if roll < 0.85 {
            let plot = framed(p, way, across, (-0.1, 0.1), (-0.07, 0.07));
            if !plot.iter().all(|q| fits(*q)) || !taken.free(&plot) {
                continue;
            }
            taken.claim(&plot);
            // Its grass patch has no true corners: each gives a little and feathers softly into the land around.
            let mut wob = Rng(mix(rng.0 ^ 0x51e3_9a07));
            let loose = plot.map(|q| add(q, [wob.range(-0.025, 0.025), wob.range(-0.025, 0.025)]));
            let tone = shade(rgb(0.54, 0.5, 0.36), rng.range(0.9, 1.08));
            soft_patch(&mut soil, middle(&loose), &loose, [0.82, 1.0], [0.0, 1.0], tone);
            orchard_trees(&mut standing, p, way, across, &rng);
        }
    }

    // Downhill valley brooks outside the walls, suburbs and built yards where no river or Naviglio runs nearby.
    if !has_windmills(style) && !moated && !has_wet_river(ground, heart, walled + 2.0) {
        let mut avoid_roads: Vec<Vec<P2>> = mains.iter().map(|m| m.line.points.clone()).collect();
        avoid_roads.extend(ways.list.iter().map(|w| w.line.clone()));
        let at_villages: Vec<P2> = villages.iter().map(|(v, _, _)| *v).collect();
        let want_streams = if size > 7.0 { 2 } else { 1 };
        for k in 0..32 {
            if streams.len() >= want_streams {
                break;
            }
            let r_idx = (k * Rays::COUNT / 32) % Rays::COUNT;
            let p = quarters[0].wall_point(r_idx, rng.range(0.6, 1.4));
            if outside(p) < 0.5 || taken.taken(p) || in_walls(p) {
                continue;
            }
            let traced = {
                let can_flow = |q: P2| !in_walls(q) && outside(q) > 0.35 && !taken.taken(q);
                trace_stream(
                    ground,
                    land,
                    p,
                    &avoid_roads,
                    &at_villages,
                    &streams,
                    &can_flow,
                    heart,
                    extent - 0.3,
                    site.seed ^ (k as u32),
                )
            };
            if let Some((stream, fade_end)) = traced {
                lay_stream(&mut soil, &stream, true, fade_end);
                taken.claim_line(&stream.iter().map(|(q, _)| *q).collect::<Vec<_>>(), 0.045);
                streams.push(stream);
            }
        }
    }

    // Mills: windmills only where attested; in Italy, watermills on rivers, streams and the Navigli, and floating
    // mills on the Po, Adige and Tiber.
    if has_windmills(style) {
        let mut mills: Vec<P2> = Vec::new();
        for _ in 0..120 {
            if mills.len() > (size / 8.0) as usize {
                break;
            }
            let q = &quarters[(rng.unit() * quarters.len() as f32) as usize % quarters.len()];
            let k = (rng.unit() * Rays::COUNT as f32) as usize % Rays::COUNT;
            let p = q.wall_point(k, rng.range(0.6 + 2.0 * spread, 2.0 + 3.0 * spread));
            let around = [[0.3, 0.0], [-0.3, 0.0], [0.0, 0.3], [0.0, -0.3]]
                .iter()
                .map(|o| ground.metres(add(p, *o)))
                .sum::<f32>()
                / 4.0;
            if !taken.taken(p)
                && ground.buildable(land, p, 0.2)
                && ground.metres(p) >= around
                && mills.iter().all(|m| length(sub(*m, p)) > 0.6)
                && villages.iter().all(|(v, _, _)| length(sub(*v, p)) > 0.7)
                && mains.iter().all(|m| away(&m.line.points, p) > 0.1)
            {
                mills.push(p);
                taken.claim(&ngon(p, 0.07, 8, 0.0));
                windmill(&mut standing, p, unit([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]));
            }
        }
    } else {
        let want = (1 + (size / 5.5) as usize).clamp(1, 3);
        let at_villages: Vec<P2> = villages.iter().map(|(v, _, _)| *v).collect();
        let mut avoid_pts: Vec<P2> = gates.iter().map(|(g, _)| *g).collect();
        avoid_pts.extend(at_villages.iter().copied());
        let mut avoid_lines: Vec<Vec<P2>> = mains.iter().map(|m| m.line.points.clone()).collect();
        avoid_lines.extend(circuits.iter().cloned());
        avoid_lines.extend(ways.list.iter().map(|w| w.line.clone()));
        let placed = river_mills(
            &mut standing,
            &mut soil,
            &mut taken,
            ground,
            land,
            (heart, walled + 2.5, style),
            &avoid_pts,
            &avoid_lines,
            want,
            &mut rng,
        );
        if moated {
            // Watermills along Milan's circular Naviglio moat and its feeding canals.
            let mut moat_mills: Vec<P2> = Vec::new();
            for step in (2..Rays::COUNT).step_by(3) {
                if moat_mills.len() >= 2 {
                    break;
                }
                let q = &quarters[0];
                let moat_pt = q.wall_point(step, MOAT_MIDDLE);
                let mill_at = q.wall_point(step, MOAT.1 + 0.008);
                let toward_water = unit(sub(moat_pt, mill_at));
                let along = turn(toward_water);
                let foot = framed(mill_at, along, toward_water, (-0.08, 0.08), (-0.1, -0.004));
                let yard = framed(mill_at, along, toward_water, (-0.105, 0.105), (-0.12, 0.02));
                let dry_ok = foot.iter().all(|p| ground.buildable(land, *p, 0.14) && ground.grade(*p) < 750.0);
                let clear = avoid_pts.iter().all(|g| length(sub(*g, mill_at)) > 0.4)
                    && avoid_lines.iter().all(|l| away(l, mill_at) > 0.17)
                    && mains.iter().all(|m| away(&m.line.points, mill_at) > 0.24)
                    && moat_mills.iter().all(|m| length(sub(*m, mill_at)) > 1.2);
                if dry_ok && clear && taken.free(&yard) {
                    taken.claim(&yard);
                    scaled(&mut standing, &mut soil, mill_at, FINE, |standing, soil| {
                        watermill(standing, soil, mill_at, toward_water, style, &mut rng)
                    });
                    moat_mills.push(mill_at);
                }
            }
            stream_mills(
                &mut standing,
                &mut soil,
                &mut taken,
                ground,
                land,
                (style, 2),
                &streams,
                &avoid_lines,
                &avoid_pts,
                &mut rng,
            );
        } else if placed == 0 {
            stream_mills(
                &mut standing,
                &mut soil,
                &mut taken,
                ground,
                land,
                (style, want.min(2)),
                &streams,
                &avoid_lines,
                &avoid_pts,
                &mut rng,
            );
        }
    }

    // The country (`country`): its fields fill the land between the ways, the water, the slopes and what the town
    // built outside its walls, thinning into the wild a way beyond the town and round its villages, with their
    // farmsteads; laid when every way is, so that they keep off them all. Their tracks and field paths are laid
    // with the town's own ways.
    {
        let belt = if site.is_town { 1.85 + 0.3 * walled } else { 3.5 + 0.3 * walled };
        // A small town's farmland reaches as the land lets it, not in a ring: far down the valley floors and over the
        // gentle slopes, short of the steep ones (where the woods and the pasture are), its edge ragged.
        let reach = |p: P2| -> f32 {
            if !site.is_town {
                return belt;
            }
            let steep = smoothstep(180.0, 520.0, ground.grade(p));
            let h = ground.metres(p);
            let around = [[0.7, 0.0], [-0.7, 0.0], [0.0, 0.7], [0.0, -0.7]]
                .iter()
                .map(|d| ground.metres(add(p, *d)))
                .sum::<f32>()
                / 4.0;
            let valley = ((around - h) / 40.0).clamp(-0.6, 1.0);
            let ragged = 0.7 + 0.6 * smooth2(p[0] * 0.45, p[1] * 0.45, site.seed ^ 0x3b);
            (belt * (1.2 - 0.8 * steep + 0.5 * valley) * ragged).max(0.3)
        };
        let farmed = |p: P2| -> f32 {
            let mut most = 1.0 - (outside(p) - 0.3 - 3.0 * spread).max(0.0) / reach(p);
            if site.is_town {
                // (Ragged short of the ground its country is laid on, never cut square by it.)
                let ragged = 0.9 * (smooth2(p[0] * 0.7 + 4.0, p[1] * 0.7, site.seed ^ 0x3c) - 0.5);
                most = most.min((0.9 * extent - length(sub(p, heart))) / 0.7 + ragged);
            }
            for (v, _, _) in &villages {
                most = most.max(0.78 - length(sub(p, *v)) / 1.1);
            }
            most + 0.5 * (smooth2(p[0] * 0.9, p[1] * 0.9, site.seed ^ 0x3a) - 0.5)
        };
        let open_town = site.is_town && site.walls == 0;
        let open = |p: P2| land.holds(ground.county(p), p) && (open_town || (outside(p) > 0.15 && !in_walls(p)));
        let at_villages: Vec<P2> = villages.iter().map(|(v, _, _)| *v).collect();
        let country = country::Country {
            ground,
            seed: site.seed,
            style,
            heart,
            reach: extent,
            axis: unit(axis),
            farmed: &farmed,
            open: &open,
            taken: Some(&taken),
            villages: &at_villages,
            streams: &streams,
            fine: FINE,
        };
        for track in country::lay(&country, &ways.list, &mut fields, &mut standing) {
            ways.lay_as_is(track.line, track.rank);
        }
    }

    // Bridges where its roads and streets cross a river (the main roads, its streets where they cross square, the
    // lanes); over the moat at every gate. Those within its walls drawn as its history has them (`towns-1490.json`:
    // the Ponte Vecchio's shops, the Rubaconte's chapels, Pavia's roof, the Scaligero's battlements).
    {
        let mut crossings: Vec<(Vec<P2>, bool, bool)> = Vec::new();
        for m in &mains {
            let near: Vec<P2> = m
                .line
                .points
                .iter()
                .copied()
                .zip(&m.line.lengths)
                .take_while(|(_, l)| **l <= m.own + 2.0)
                .map(|(p, _)| p)
                .collect();
            crossings.push((near, false, false));
        }
        for (k, way) in ways.list.iter().enumerate() {
            if !(inner..own_ways).contains(&k) {
                crossings.push((way.line.clone(), false, false));
            }
        }
        let mut built: Vec<[P2; 2]> = Vec::new();
        let stone = stuff.bridges();
        if moated {
            for (at, out) in &gates {
                let (a, b) = (add(*at, mul(*out, MOAT.0 - 0.02)), add(*at, mul(*out, MOAT.1 + 0.02)));
                stretched(&mut standing, a, b, BRIDGES, |out, a, b| arched(out, a, b, Span::Plain, stone, tiles));
            }
        }
        let mut decks: Vec<([P2; 2], bool)> = Vec::new();
        let marks: Vec<(P2, Span)> = own
            .and_then(|p| p.bridges.as_ref())
            .map(|b| b.list.iter().filter_map(|l| l.at.map(|at| (true_place(at), Span::of(&l.kind)))).collect())
            .unwrap_or_default();
        bridges(
            &mut standing,
            ground,
            &crossings,
            (heart, extent),
            (stone, tiles),
            &mut built,
            (BRIDGES, 0.3),
            Some(&mut decks),
        );
        // Then the town's own bridges within its walls (they stand closer together than roads' crossings may).
        let own_bridges: Vec<(Vec<P2>, bool, bool)> =
            bridge_streets.iter().map(|l| (l.clone(), false, false)).collect();
        bridges(
            &mut standing,
            ground,
            &own_bridges,
            (heart, extent),
            (stone, tiles),
            &mut built,
            (BRIDGES, 0.16),
            Some(&mut decks),
        );
        for ([a, b], _) in decks {
            let mid = lerp(a, b, 0.5);
            // The listed bridge it is: the nearest where the file has one stand.
            let span = marks
                .iter()
                .map(|(p, kind)| (length(sub(*p, mid)), *kind))
                .filter(|(d, _)| *d < 0.4)
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .map_or(Span::Plain, |(_, kind)| kind);
            stretched(&mut standing, a, b, BRIDGES, |out, a, b| arched(out, a, b, span, stone, tiles));
        }
        stream_bridges(&mut standing, ground, &ways.list, &streams, (stuff.bridges(), tiles));
    }

    // A great port's harbour works (P-60): as they stood where its survey gives them (Genoa's, Naples'), else as its
    // coast makes them; by the sea or a lake, a small port's boats drawn up on the beach before it, a timber jetty or
    // two out from it, fishing boats off the shore.
    let stones = super::harbour::Stones { pale: stuff.pale_stone, tiles };
    let surveyed = laid.and_then(|l| l.harbour.as_ref()).zip(survey.as_ref());
    let built_haven = if surveyed.is_none() { super::harbour::of(ground, site) } else { None };
    // (An open town's waterfront is its own edge.)
    let open_ring: Vec<P2> = (0..48).map(|k| on_ring(heart, &walls_ring, TAU * k as f32 / 48.0)).collect();
    // Boats drawn up on the beach before it where its port was an open beach (`harbours-1490.json`), or on its lake's
    // shore; none on a sea shore where it had no port.
    let beach = super::evidence::port(ground.lat_lon(site.at), site.is_town).is_some_and(|p| p.form == "open-beach");
    if let Some((works, s)) = surveyed {
        super::harbour::laid(&mut standing, ground, s, works, &stones, &mut rng);
    } else if let Some(g) = built_haven {
        let ring = circuits.first().map_or(open_ring.as_slice(), |c| c.as_slice());
        let lee = own.and_then(|p| {
            let at = p.haven_at?;
            let mpu = ground.metres_a_unit(heart);
            let [lon, lat] = p.heart_at?;
            let sv = Survey { lon, lat, centre: heart, per_m: K / mpu, shore: None };
            Some((sv.place(at), p.mole_from.map(|m| sv.place(m))))
        });
        super::harbour::by_rule(&mut standing, ground, g, ring, walled, lee, &stones, &mut rng);
    } else {
        let mut drawn: Vec<P2> = Vec::new();
        let mut jetties: Vec<P2> = Vec::new();
        for k in 0..96 {
            let a = TAU * k as f32 / 96.0;
            let d = [a.cos(), a.sin()];
            let Some(edge) = (1..((walled * 1.8 + 1.2) / 0.03) as usize)
                .map(|s| add(heart, mul(d, s as f32 * 0.03)))
                .find(|p| ground.shore(*p) < 0.0)
            else {
                continue;
            };
            let lake = !super::open_sea(ground, edge);
            if !beach && !lake {
                continue;
            }
            let up = unit(ground.inland(edge));
            if rng.chance(0.6) && drawn.iter().all(|b| length(sub(*b, edge)) > 0.11) {
                let at = add(edge, mul(up, rng.range(0.02, 0.06)));
                let way = unit(add(up, [rng.range(-0.3, 0.3), rng.range(-0.3, 0.3)]));
                boat(&mut standing, at, way, rng.range(0.09, 0.12), None, &mut rng);
                drawn.push(at);
            }
            let end = sub(edge, mul(up, rng.range(0.35, 0.5)));
            // (A timber jetty or two on a lake's shore; on the sea none the evidence does not give.)
            if lake
                && jetties.len() < 2
                && rng.chance(0.3)
                && ground.shore(end) < -0.15
                && jetties.iter().all(|j| length(sub(*j, edge)) > 0.8)
            {
                jetty(&mut standing, add(edge, mul(up, 0.06)), end);
                jetties.push(edge);
                let moored = add(lerp(edge, end, 0.7), mul(turn(up), 0.07));
                boat(&mut standing, moored, mul(up, -1.0), 0.11, Some(false), &mut rng);
            }
            let off = sub(edge, mul(up, rng.range(0.4, 1.2)));
            if rng.chance(0.12) && ground.shore(off) < -0.25 {
                let heading = rng.range(0.0, TAU);
                boat(&mut standing, off, [heading.cos(), heading.sin()], rng.range(0.1, 0.13), Some(true), &mut rng);
            }
        }
    }

    fields.append(soil);
    let far = fabric.far.take();
    if let Some(around) = coast_around {
        // What it makes land under its own ground, what it makes water over it.
        let free = |p: P2| outside(p) > 0.3 && !taken.index(p).is_some_and(|k| taken.cells[k]);
        let (mut dry_ground, wet_ground) = lay_coast(ground, around, &free);
        dry_ground.append(fields);
        fields = dry_ground;
        fields.append(wet_ground);
        keep_on_water(&mut fields, ground);
    }
    let mut city = finish_all(ground, (standing, near, far), fields, ways.drawn);
    city.terraced = laid.is_some_and(|l| l.terraced);
    Some(city)
}

/// A timber jetty on piles from the beach at `from` out over the water to `to`.
pub(super) fn jetty(out: &mut Geometry, from: P2, to: P2) {
    let wood = rgb(0.5, 0.39, 0.27);
    let side = mul(unit(turn(sub(to, from))), 0.024);
    let deck = [sub(from, side), sub(to, side), add(to, side), add(from, side)];
    let foot = lerp(from, to, 0.5);
    out.prism(
        foot,
        &framed(from, unit(sub(to, from)), turn(unit(sub(to, from))), (-0.02, 0.02), (-0.03, 0.03)),
        0.0,
        0.03,
        wood,
        WOOD,
    );
    out.walls(foot, &deck, 0.018, 0.03, wood, WOOD, (BAY, STOREY, 0.0), 0.8);
    out.top(foot, &deck, 0.03, wood, WOOD);
    let piles = (length(sub(to, from)) / 0.08) as usize;
    for pile in 0..=piles {
        let at = lerp(from, to, pile as f32 / piles.max(1) as f32);
        for hand in [-1.0, 1.0] {
            let post = ngon(add(at, mul(side, hand)), 0.007, 4, 0.0);
            out.prism(foot, &post, -0.03, 0.038, rgb(0.3, 0.23, 0.17), WOOD);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The map's own ground about the town at (`lon`, `lat`), as the bridge has towns built (its data read once).
    fn real_ground<T>(lon: f32, lat: f32, then: impl Fn(&Ground, [f32; 2]) -> T) -> T {
        use std::io::Read;
        use std::sync::OnceLock;
        type Map = (Vec<u8>, Vec<u8>, crate::heights::HeightField, crate::heights::HeightField);
        static MAP: OnceLock<Map> = OnceLock::new();
        let (ids, coast, heights, relief) = MAP.get_or_init(|| {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let zst = |rel: &str| {
                let mut out = Vec::new();
                ruzstd::decoding::StreamingDecoder::new(std::fs::File::open(root.join(rel)).unwrap())
                    .unwrap()
                    .read_to_end(&mut out)
                    .unwrap();
                out
            };
            (
                zst("godot/data/map/county_ids.rg8.zst"),
                zst("godot/data/map/coast.r8.zst"),
                crate::heights::HeightField::from_row_deltas(
                    &zst("godot/data/terrain/height.i16.zst"),
                    16384,
                    8192,
                    0.5,
                )
                .unwrap(),
                crate::heights::HeightField::from_row_deltas(
                    &zst("godot/data/terrain/relief.i16.zst"),
                    8192,
                    4096,
                    1.0,
                )
                .unwrap(),
            )
        });
        let w = 8192.0f32;
        let miller = |d: f32| 1.25 * (PI / 4.0 + 0.4 * d.to_radians()).tan().ln();
        let at = [(lon + 180.0) / 360.0 * w, (miller(84.0) - miller(lat)) * (w / TAU)];
        let ground = Ground {
            width: 8192,
            height: 4096,
            ids,
            coast,
            zero: 128.0,
            steps: 12.0,
            heights,
            relief,
            anchor: at,
            scale: 0.37,
            wet: None,
        };
        then(&ground, at)
    }

    #[test]
    fn a_measured_town_is_walled_round_the_ground_its_walls_enclosed() {
        // (Pisa's walls held 185 hectares in 1490, Siena's 155, Volterra's 26, Ferrara's 183: `sizes-1490.json`.)
        for (name, lon, lat, hectares) in [
            ("Pisa", 10.40, 43.72, 185.0),
            ("Siena", 11.33, 43.32, 155.0),
            ("Volterra", 10.86, 43.40, 26.0),
            ("Ferrara", 11.62, 44.84, 183.0),
        ] {
            let drawn = real_ground(lon, lat, |ground, at| {
                let size = crate::sizes::town_size(8192, at, true, 0.37);
                assert_eq!(size.hectares, hectares, "{name}");
                let site = Site {
                    at,
                    county: ground.county(at),
                    size,
                    seed: 3,
                    walls: 2,
                    links: vec![],
                    roads: vec![],
                    near: vec![],
                    style: TUSCAN,
                    special: 0,
                    is_town: false,
                    circle: 0.0,
                    evidence: 0,
                };
                town(ground, &site, TUSCAN).expect(name);
                let per_unit = ground.metres_a_unit(at) / crate::sizes::DRAWN;
                CIRCUITS.with(|c| c.borrow().iter().map(|ring| area(ring).abs()).sum::<f32>()) * per_unit * per_unit
                    / 1.0e4
            });
            assert!((drawn / hectares - 1.0).abs() < 0.12, "{name}'s walls enclose {drawn:.0} ha, not its {hectares}");
        }
    }

    /// Builds every seat and small town of `sizes-1490.json` at its size from the map's own data and names those that
    /// would not stand (`cargo test --release -p portolan-mapmesh every_town_builds_audit -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn every_town_builds_audit() {
        let text = include_str!("../../../../data/map/sizes-1490.json");
        let v: serde_json::Value = serde_json::from_str(text).unwrap();
        let mut failed = Vec::new();
        let mut n = 0;
        for (key, is_seat) in [("seats", true), ("smallTowns", false)] {
            for e in v[key].as_array().unwrap() {
                let (lon, lat) = (e["at"][0].as_f64().unwrap() as f32, e["at"][1].as_f64().unwrap() as f32);
                let name = e["name"].as_str().unwrap().to_string();
                let (ok, ha) = real_ground(lon, lat, |ground, at| {
                    let size = crate::sizes::town_size(8192, at, is_seat, 0.37);
                    let site = Site {
                        at,
                        county: ground.county(at),
                        size,
                        seed: 3,
                        walls: 2,
                        links: vec![],
                        roads: vec![],
                        near: vec![],
                        style: TUSCAN,
                        special: 0,
                        is_town: !is_seat,
                        circle: 0.0,
                        evidence: 0,
                    };
                    (super::super::city(ground, &site).is_some(), size.hectares)
                });
                n += 1;
                if !ok {
                    failed.push((name, ha));
                }
            }
        }
        println!("{n} towns, {} not built: {failed:?}", failed.len());
    }

    /// Builds the one-scale trial's towns (P-62, 5 December) from the map's own data and prints, for each, its
    /// ground, its people and households (five a household), the houses built within its walls, its great buildings
    /// and how long it took (`cargo test --release -p portolan-mapmesh trial_towns_audit -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn trial_towns_audit() {
        use std::io::Read;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut raw = Vec::new();
        ruzstd::decoding::StreamingDecoder::new(
            std::fs::File::open(root.join("godot/data/map/places.bin.zst")).unwrap(),
        )
        .unwrap()
        .read_to_end(&mut raw)
        .unwrap();
        let places = crate::parse_places(&raw).unwrap();
        // (name, lon, lat, seat, style, special)
        let towns = [
            ("Florence", 11.25, 43.772, true, TUSCAN, FLORENCE),
            ("Pisa", 10.40, 43.72, true, TUSCAN, PISA),
            ("Siena", 11.33, 43.32, true, TUSCAN, 0),
            ("Lucca", 10.50, 43.84, true, TUSCAN, 0),
            ("Volterra", 10.86, 43.40, true, TUSCAN, 0),
            ("Legnano", 8.91506, 45.59788, false, LOMBARD, 0),
            ("Certaldo", 11.03924, 43.54768, false, TUSCAN, 0),
            ("Figline Valdarno", 11.47191, 43.61995, false, TUSCAN, 0),
            ("Narni", 12.52758, 42.51956, false, ROMAN, 0),
        ];
        for (name, lon, lat, seat, style, special) in towns {
            real_ground(lon, lat, |ground, at| {
                let size = crate::sizes::town_size(8192, at, seat, 0.37);
                let place = places
                    .places
                    .iter()
                    .filter(|p| !seat && p.kind == crate::PLACE_TOWN)
                    .min_by(|a, b| (a.x - at[0]).hypot(a.y - at[1]).total_cmp(&(b.x - at[0]).hypot(b.y - at[1])));
                let (walls, evidence) = match place {
                    Some(p) => (if p.walls == crate::places::WALLS_UNKNOWN { 0 } else { p.walls }, p.evidence),
                    None => (2, 0),
                };
                let walls = match size.walls {
                    Some(false) => 0,
                    Some(true) if walls == 0 => 1,
                    _ => walls,
                };
                let site = Site {
                    at,
                    county: ground.county(at),
                    size,
                    seed: 3,
                    walls,
                    links: vec![],
                    roads: vec![],
                    near: vec![],
                    style,
                    special,
                    is_town: !seat,
                    circle: 0.0,
                    evidence,
                };
                let t = std::time::Instant::now();
                let built = super::super::city(ground, &site).is_some();
                let ms = t.elapsed().as_millis();
                let houses = HOUSES.with(|h| h.get());
                let all_houses = TOWN_HOUSES.with(|h| h.get());
                let named = NAMED_BUILT.with(|b| b.borrow().clone());
                let kinds = BUILT.with(|b| b.borrow().len());
                println!(
                    "{name}: built {built}, {:.1} ha, {:.0} people, {:.0} households, {houses} houses within its walls, {all_houses} in all, \
                     walls {walls}, radius {:.3}, {} named {named:?}, {kinds} precincts, {ms} ms",
                    size.hectares,
                    size.people,
                    size.people / 5.0,
                    size.radius,
                    named.len(),
                );
            });
        }
    }

    #[test]
    fn the_towns_plans_are_read_with_milan_alone_a_wheel() {
        let florence = plan_of((43.772, 11.25), false).expect("Florence is listed");
        assert_eq!(florence.plan, "roman");
        assert_eq!(florence.bridges.as_ref().map(|b| b.drawn), Some(4));
        assert!(florence.castrum.is_some() && florence.amphitheatre);
        let laid = florence.laid.as_ref().expect("Florence is laid out as it stood");
        assert!(laid.walls.len() > 20 && laid.gates.len() >= 10 && laid.buildings.len() >= 20);
        assert_eq!(plan_of((45.46, 9.19), false).map(|p| p.plan.as_str()), Some("radial"));
        assert!(plan_of((44.0, 8.0), false).is_none());
        assert!(plan_of((45.46, 9.19), true).is_none());
    }
}
