//! A town's great buildings where they stood, each in its own form (P-58, pass 4; the user, 2 December, of Florence
//! against the Pianta della Catena: "the locations and the orientations of the great buildings are wrong in our map.
//! Put the great buildings first, then fill the others ... Basilica di Santa Croce and the other great buildings are
//! missing"). Each is laid from `towns-1490.json` (its front's middle, the way its front looks, its measures in metres
//! as surveyed), drawn at the town's own scale across the ground (`Mason::h`) and a little taller than that up
//! (`Mason::v`), so that it stands at its true place among the houses and rises over their roofs.

use super::*;

/// How much finer than they are built the named buildings are drawn, across and up: their windows and courses (BAY,
/// STOREY) come out some four and five metres as drawn, a great building's bays and storeys.
const SHRINK: (f32, f32) = (0.25, 0.33);

/// What a named building is laid from (`towns-1490.json`'s `laid.buildings`).
#[derive(serde::Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct Building {
    pub form: String,
    /// Its front's middle (lon, lat); a tower's or a baptistery's own middle.
    pub front: [f32; 2],
    /// The way its front looks out, in degrees from north.
    pub facing: f32,
    /// How far it runs back from its front and how wide it is, in metres.
    pub long: f32,
    pub wide: f32,
    /// Its walls' height (a church's nave, a palace's cornice), in metres.
    #[serde(default)]
    pub high: f32,
    /// A church with aisles (lower, either side of its nave).
    #[serde(default)]
    pub aisles: bool,
    /// A church's transept at its far end: how deep along the nave, and how wide across.
    pub transept: Option<[f32; 2]>,
    /// Its bell tower or its own tower: how far back from the front, how far to the right (looking in), its side
    /// and its height, in metres; `spire`, a pointed roof on it.
    pub tower: Option<[f32; 4]>,
    #[serde(default)]
    pub spire: bool,
    /// What its front is faced with: `rough` (left unfinished), `brick` (bare), `plaster`, `marble` (striped, as
    /// Alberti's of Santa Maria Novella and San Miniato's).
    #[serde(default)]
    pub face: String,
    /// A dome over its crossing: how far back from the front, its radius, its drum's height and its rise, metres.
    pub dome: Option<[f32; 4]>,
    /// Its cloisters, each `[x0, x1, y0, y1]` in metres (back from the front, to the right looking in).
    #[serde(default)]
    pub cloisters: Vec<[f32; 4]>,
    /// Its walled garden, the same way.
    pub orto: Option<[f32; 4]>,
    /// A palace's storeys.
    #[serde(default)]
    pub storeys: f32,
    /// Where it is enlarged about with its neighbours (the Baptistery and the bell tower with the Duomo's front, the
    /// Loggia with the Palazzo Vecchio's), so that the group keeps its spacing as it grows (`Laid::grand`).
    pub anchor: Option<[f32; 2]>,
    /// A dome under lead, not tile (Pisa's).
    #[serde(default)]
    pub lead: bool,
    /// How far a tower leans (degrees), the way its front looks (Pisa's tower, Bologna's Garisenda).
    #[serde(default)]
    pub lean: f32,
    /// A castle that stands astride the town's walls (Milan's Castello di Porta Giovia, Verona's Castelvecchio):
    /// drawn where the walls run the way it lies from the town's heart.
    #[serde(default)]
    pub on_walls: bool,
    /// A building on its town's river (Verona's Castelvecchio by the Ponte Scaligero): placed along the river and
    /// across it where it stood, as the town's bridges are.
    #[serde(default)]
    pub by_river: bool,
    /// A church still building in 1490, its far end closed by a plain wall (Bologna's San Petronio).
    #[serde(default)]
    pub unfinished: bool,
    /// What a castle is built of: `brick` (the Po plain's, the default), `stone` (Liguria's grey), `piperno` (Naples'
    /// dark grey lava stone, Castel Nuovo's towers), `tuff` (Naples' yellow tuff).
    #[serde(default)]
    pub stuff: String,
    /// A castle's towers round (Castel Nuovo's, Alfonso of Aragon's of 1443-79), not square.
    #[serde(default)]
    pub round: bool,
    /// A castle's gate on its front between two of its towers as a triumphal arch of white marble (Castel Nuovo's,
    /// 1453-71), the towers drawn in to flank it and a fifth on its back.
    #[serde(default)]
    pub arch: bool,
    /// A castle on its hill (Sant'Elmo's, the Castelletto): it stands on the highest ground about its place.
    #[serde(default)]
    pub hill: bool,
    /// The piazza or sagrato before its front, paved and clear of houses: how deep and how wide, metres; a `shell`
    /// as Siena's Campo, fanning out from its front.
    pub piazza: Option<[f32; 2]>,
    #[serde(default)]
    pub shell: bool,
    /// Only its building site in 1490: its first walls a few metres high on its ground (Pavia's new Duomo, begun
    /// 1488).
    #[serde(default)]
    pub site: bool,
    /// A crane standing on it in 1490.
    #[serde(default)]
    pub crane: bool,
}

/// Where a named building stands as drawn, and how big its metres are.
pub(super) struct Mason {
    /// Its front's middle, as drawn.
    pub origin: P2,
    /// The way from its front into it.
    pub inward: P2,
    /// Layout units a metre, across the ground and up.
    pub h: f32,
    pub v: f32,
}

impl Mason {
    /// The point `x` metres in from the front and `y` to the right (looking in), as built (before `SHRINK`).
    fn at(&self, x: f32, y: f32) -> P2 {
        let k = self.h / SHRINK.0;
        add(self.origin, mul(add(mul(self.inward, x), mul(turn(self.inward), y)), k))
    }

    /// The same, as drawn.
    pub fn drawn(&self, x: f32, y: f32) -> P2 {
        add(self.origin, mul(add(mul(self.inward, x), mul(turn(self.inward), y)), self.h))
    }

    /// `metres` up, as built.
    fn y(&self, metres: f32) -> f32 {
        metres * self.v / SHRINK.1
    }

    /// `metres` across, as built.
    fn r(&self, metres: f32) -> f32 {
        metres * self.h / SHRINK.0
    }

    /// Four corners, the first side running back from the front (a nave's ridge runs that way).
    fn back(&self, x0: f32, x1: f32, y0: f32, y1: f32) -> [P2; 4] {
        [self.at(x0, y0), self.at(x1, y0), self.at(x1, y1), self.at(x0, y1)]
    }

    /// Four corners, the first side along the front (a palace's ridge runs that way).
    fn across(&self, x0: f32, x1: f32, y0: f32, y1: f32) -> [P2; 4] {
        [self.at(x0, y0), self.at(x0, y1), self.at(x1, y1), self.at(x1, y0)]
    }

    /// The angle that turns a square (`ngon` of 4) square to the front.
    fn square(&self) -> f32 {
        PI / 4.0 + self.inward[1].atan2(self.inward[0])
    }

    /// The angle that sets an octagon's faces square to the front.
    fn octagon(&self) -> f32 {
        PI / 8.0 + self.inward[1].atan2(self.inward[0])
    }

    /// Its ground as drawn: the rectangle from `x0` to `x1` and `y0` to `y1`.
    pub fn ground(&self, x0: f32, x1: f32, y0: f32, y1: f32) -> [P2; 4] {
        [self.drawn(x0, y0), self.drawn(x1, y0), self.drawn(x1, y1), self.drawn(x0, y1)]
    }
}

/// What the town's great buildings are built with.
pub(super) struct Stuffs {
    pub marble: (Rgb, f32),
    pub stone: Rgb,
    pub tiles: Rgb,
}

/// The extent of a named building's ground (metres, as `Mason::ground` takes them): its own and its cloisters' and
/// garden's, and the little paved square before a church's front.
pub(super) fn extent(b: &Building) -> [f32; 4] {
    let mut e = body(b);
    if let Some([deep, wide]) = b.piazza {
        e = [e[0] - deep, e[1], e[2].min(-0.5 * wide), e[3].max(0.5 * wide)];
    }
    e
}

/// The extent of the building itself, without its piazza.
pub(super) fn body(b: &Building) -> [f32; 4] {
    let church = matches!(b.form.as_str(), "church" | "duomo");
    let mut e = match b.form.as_str() {
        "campanile" | "baptistery" | "tower" | "round" | "leaning" | "arena" | "castle" => {
            [-0.5 * b.long, 0.5 * b.long, -0.5 * b.wide, 0.5 * b.wide]
        }
        _ => [if church { -6.0 } else { 0.0 }, b.long, -0.5 * b.wide, 0.5 * b.wide],
    };
    if let Some([x0, x1]) = b.transept.map(|[deep, wide]| [b.long - deep, wide]) {
        e[2] = e[2].min(-0.5 * x1);
        e[3] = e[3].max(0.5 * x1);
        let _ = x0;
    }
    for c in b.cloisters.iter().chain(b.orto.iter()) {
        e = [e[0].min(c[0]), e[1].max(c[1]), e[2].min(c[2]), e[3].max(c[3])];
    }
    if let Some([x, y, side, _]) = b.tower {
        e = [e[0].min(x - side), e[1].max(x + side), e[2].min(y - side), e[3].max(y + side)];
    }
    e
}

/// Draws `b` (`standing` what stands, `soil` its ground), built at its own measure and drawn at the town's.
pub(super) fn build(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs, rng: &mut Rng) {
    let (from_out, from_soil) = (out.mark(), soil.mark());
    if b.piazza.is_some() {
        piazza(soil, m, b, s);
    }
    if b.site {
        site(out, soil, m, b);
        out.shrink_by(from_out, m.origin, SHRINK, true);
        soil.shrink_by(from_soil, m.origin, SHRINK, false);
        return;
    }
    match b.form.as_str() {
        "duomo" => duomo(out, soil, m, b, s),
        "campanile" => campanile(out, m, b, s),
        "baptistery" => baptistery(out, soil, m, b, s),
        "signoria" => signoria(out, m, b, s),
        "loggia" => loggia(out, soil, m, b, s),
        "bargello" => bargello(out, m, b, s),
        "orsanmichele" => orsanmichele(out, m, b, s),
        "palazzo" => palazzo(out, m, b, s),
        "innocenti" => innocenti(out, soil, m, b, s, rng),
        "milan" => milan(out, soil, m, b, s),
        "round" => round(out, soil, m, b, s),
        "leaning" => leaning(out, m, b, s),
        "tower" => plain_tower(out, m, b, s),
        "camposanto" => camposanto(out, soil, m, b, s, rng),
        "arena" => arena(out, soil, m, b),
        "castle" => castle(out, soil, m, b, s),
        _ => church(out, soil, m, b, s, rng),
    }
    for c in &b.cloisters {
        cloister(out, soil, m, *c, s, rng);
    }
    if let Some(o) = b.orto {
        orto(out, soil, m, o, rng);
    }
    out.shrink_by(from_out, m.origin, SHRINK, true);
    soil.shrink_by(from_soil, m.origin, SHRINK, false);
}

/// The piazza or sagrato before a great building's front, paved (in brick in the Po plain and in a shell as Siena's
/// Campo, its brick laid in herringbone; elsewhere in stone), as Florence's squares are.
fn piazza(soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let Some([deep, wide]) = b.piazza else { return };
    let x0 = body(b)[0];
    let brick = b.shell || s.marble.1 == BRICK;
    let color = if brick { rgb(0.6, 0.47, 0.39) } else { rgb(0.76, 0.69, 0.57) };
    if b.shell {
        // A fan out from its front: a half oval `deep` out and `wide` across.
        let n = 24;
        let rim: Vec<P2> = (0..=n)
            .map(|k| {
                let a = PI * k as f32 / n as f32;
                // (Its rim as the houses round it left it, never drawn with compasses.)
                let r = 1.0 + 0.035 * (3.0 * a + 0.7).sin() + 0.02 * (7.0 * a).sin();
                m.at(x0 - r * deep * a.sin(), -0.5 * r * wide * a.cos())
            })
            .collect();
        let middle = m.at(x0, 0.0);
        for k in 0..n {
            soil.lay(&[middle, rim[k], rim[k + 1]], &[[1.0, 0.0]], color, PAVED);
        }
    } else {
        soil.lay(&m.back(x0 - deep, x0, -0.5 * wide, 0.5 * wide), &[[1.0, 0.0]], color, PAVED);
    }
}

/// A great church only begun: its ground of trodden earth and stone heaps, its first walls a few metres up round its
/// east end and the stubs of its piers.
fn site(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building) {
    let stone = rgb(0.74, 0.66, 0.55);
    let half = 0.5 * b.wide;
    soil.lay(&m.back(-4.0, b.long + 4.0, -half - 4.0, half + 4.0), &[[1.0, 0.1]], rgb(0.6, 0.52, 0.4), EARTH);
    let from = 0.45 * b.long;
    for (x0, x1, y0, y1, high) in [
        (from, b.long, -half, -half + 2.0, 7.0),
        (from, b.long, half - 2.0, half, 5.0),
        (b.long - 2.0, b.long, -half, half, 9.0),
        (from + 0.3 * (b.long - from), from + 0.3 * (b.long - from) + 3.0, -0.3 * half, -0.3 * half + 3.0, 4.0),
        (from + 0.3 * (b.long - from), from + 0.3 * (b.long - from) + 3.0, 0.3 * half - 3.0, 0.3 * half, 3.0),
    ] {
        let wall = m.back(x0, x1, y0, y1);
        out.prism(middle(&wall), &wall, 0.0, m.y(high), stone, STONE);
    }
}

/// Pietraforte, the golden-brown sandstone of Florence's palaces (the Palazzo Vecchio, the Bargello, the Pitti).
fn pietraforte(s: &Stuffs) -> Rgb {
    mix_rgb(s.stone, rgb(0.7, 0.58, 0.42), 0.6)
}

/// A church's front as it stood: `rough` (Santa Maria del Fiore's and San Lorenzo's, never finished), `brick` (Santa
/// Croce's until 1863), `plaster` (Santo Spirito's), `marble` (striped, Santa Maria Novella's of 1470).
fn front_stuff(face: &str, s: &Stuffs) -> (Rgb, f32) {
    match face {
        "marble" => s.marble,
        "brick" => (rgb(0.7, 0.49, 0.37), BRICK),
        "plaster" => (rgb(0.86, 0.8, 0.68), PLASTER),
        "white" => (rgb(0.9, 0.88, 0.82), STONE),
        "striped" => (rgb(0.9, 0.88, 0.82), STRIPED),
        "tuff" => (rgb(0.8, 0.7, 0.52), STONE),
        "travertine" => (rgb(0.86, 0.83, 0.74), STONE),
        "sandstone" => (rgb(0.8, 0.72, 0.58), STONE),
        _ => (rgb(0.6, 0.53, 0.43), STONE),
    }
}

/// Santa Maria del Fiore as it stood in 1490: its nave and aisles of striped marble from its front (left rough, as it
/// stayed until 1887) back to the crossing; the octagon of the crossing with its three apses, each ringed with its
/// chapels; over it Brunelleschi's dome (1420-36), its red tiles between eight white ribs, on its drum, and its
/// lantern (1446-61) with Verrocchio's gilt ball (1471).
fn duomo(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let (marble, banded) = s.marble;
    let grand = (BAY, STOREY, 0.0);
    let foot = m.at(0.5 * b.long, 0.0);
    soil.lay(
        &m.back(-14.0, b.long + 6.0, -0.5 * b.wide - 6.0, 0.5 * b.wide + 6.0),
        &[[1.0, 0.0]],
        rgb(0.8, 0.72, 0.58),
        PAVED,
    );
    let nave_end = 0.6 * b.long;
    let high = b.high.max(30.0);
    // The nave, the aisles either side.
    let nave = m.back(0.0, nave_end, -10.0, 10.0);
    out.walls(foot, &nave, 0.0, m.y(high), marble, banded, grand, 0.7);
    out.roof(foot, &nave, m.y(high), m.y(7.0), s.tiles, marble, false);
    for side in [-1.0f32, 1.0] {
        let (y0, y1) = if side < 0.0 { (-20.0, -10.0) } else { (10.0, 20.0) };
        let aisle = m.back(0.0, nave_end, y0, y1);
        out.walls(foot, &aisle, 0.0, m.y(0.62 * high), marble, banded, grand, 0.7);
        out.top(foot, &aisle, m.y(0.62 * high), shade(s.tiles, 0.9), ROOF);
    }
    // The crossing's octagon, the three apses about it.
    let (cx, r) = b.dome.map_or((0.74 * b.long, 26.0), |d| (d[0], d[1]));
    let crossing = m.at(cx, 0.0);
    let arm = 0.5 * b.wide - r - 0.3 * r;
    for (x, y) in [(cx + r + 0.5 * arm, 0.0), (cx, -(r + 0.5 * arm)), (cx, r + 0.5 * arm)] {
        let along = if y == 0.0 {
            m.back(x - 0.5 * arm - 2.0, x + 0.5 * arm, -0.5 * r, 0.5 * r)
        } else {
            m.across(x - 0.5 * r, x + 0.5 * r, y - 0.5 * arm - 2.0 * y.signum(), y + 0.5 * arm)
        };
        out.walls(foot, &along, 0.0, m.y(0.8 * high), marble, banded, grand, 0.7);
        out.top(foot, &along, m.y(0.8 * high), shade(s.tiles, 0.92), ROOF);
        // Its apse: a half octagon ringed with chapels, under a low roof.
        let out_way = if y == 0.0 { [1.0, 0.0] } else { [0.0, y.signum()] };
        let c = [x + out_way[0] * 0.5 * arm, y + out_way[1] * 0.5 * arm];
        let apse = ngon(m.at(c[0], c[1]), m.r(0.55 * r), 8, m.octagon());
        out.walls(foot, &apse, 0.0, m.y(0.62 * high), marble, banded, grand, 0.7);
        out.spire(foot, &apse, m.y(0.62 * high), m.y(5.0), s.tiles, ROOF);
        let tribune =
            ngon(m.at(c[0] - 0.15 * out_way[0] * r, c[1] - 0.15 * out_way[1] * r), m.r(0.36 * r), 8, m.octagon());
        out.walls(foot, &tribune, m.y(0.62 * high), m.y(0.9 * high), marble, banded, grand, 0.7);
        out.dome(foot, middle(&tribune), m.r(0.37 * r), 8, m.octagon(), m.y(0.9 * high), m.y(5.0), s.tiles, ROOF);
    }
    // The drum and the dome, Florence's red tiles between eight white marble ribs, its lantern.
    let (drum, rise) = b.dome.map_or((55.0, 34.0), |d| (d[2], d[3]));
    let angle = m.octagon();
    out.walls(foot, &ngon(crossing, m.r(r), 8, angle), 0.0, m.y(drum), marble, banded, grand, 1.0);
    let dome_tiles = rgb(0.68, 0.33, 0.22);
    out.dome(foot, crossing, m.r(r * 1.03), 8, angle, m.y(drum), m.y(rise), dome_tiles, ROOF);
    for corner in ngon(crossing, m.r(r * 1.04), 8, angle) {
        for k in 0..6 {
            let (f0, f1) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
            let lift = |f: f32| m.y(drum) + m.y(rise) * (1.0 - (1.0 - f) * (1.0 - f)).sqrt() * 0.98 + m.y(0.4);
            let (a, c) = (lerp(corner, crossing, f0), lerp(corner, crossing, f1));
            let side = mul(unit(turn(sub(c, a))), m.r(0.9));
            out.face(
                &[
                    up(sub(a, side), lift(f0)),
                    up(add(a, side), lift(f0)),
                    up(add(c, side), lift(f1)),
                    up(sub(c, side), lift(f1)),
                ],
                &[[0.0, 0.0]],
                foot,
                [0.0, 1.0, 0.0],
                &[rgb(0.9, 0.88, 0.82)],
                PLAIN,
            );
        }
    }
    let white = rgb(0.9, 0.88, 0.83);
    let top = m.y(drum) + m.y(rise) * 0.93;
    let lantern = ngon(crossing, m.r(5.0), 8, angle);
    out.walls(foot, &lantern, top, top + m.y(15.0), white, STONE, grand, 1.0);
    out.spire(foot, &ngon(crossing, m.r(4.0), 8, angle), top + m.y(15.0), m.y(7.0), white, STONE);
    out.dome(foot, crossing, m.r(1.4), 6, 0.0, top + m.y(22.0), m.y(2.6), rgb(0.85, 0.68, 0.3), PLAIN);
    // Its front, left rough above the marble Arnolfo began: a screen a little higher and wider than the nave.
    let (rough, rough_stuff) = front_stuff(&b.face, s);
    let screen = m.back(-1.6, 0.0, -21.5, 21.5);
    out.walls(foot, &screen, 0.0, m.y(0.3 * high), marble, banded, grand, 0.7);
    out.walls(foot, &screen, m.y(0.3 * high), m.y(high + 3.0), rough, rough_stuff, grand, 0.85);
    out.top(foot, &screen, m.y(high + 3.0), shade(rough, 0.9), STONE);
    out.prism(foot, &m.back(-1.6, 0.0, -9.0, 9.0), m.y(high + 3.0), m.y(high + 8.0), rough, rough_stuff);
}

/// Giotto's bell tower (1334-59): a square shaft of striped marble, 85 metres, flat-topped under its cornice.
fn campanile(out: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    // (A brick shaft under its stone crown where it was so built: Siena's Torre del Mangia, crowned in travertine.)
    let (marble, banded) = match b.face.as_str() {
        "brick" => (rgb(0.7, 0.47, 0.36), BRICK),
        "" => s.marble,
        face => front_stuff(face, s),
    };
    if b.face == "brick" {
        let at = m.at(0.0, 0.0);
        let half = 0.5 * b.wide;
        let crown = 0.14 * b.high;
        let shaft = ngon(at, m.r(half * std::f32::consts::SQRT_2), 4, m.square());
        out.walls(at, &shaft, 0.0, m.y(b.high - crown), marble, banded, (BAY, STOREY, 0.0), 0.7);
        let travertine = rgb(0.88, 0.85, 0.77);
        let flare = ngon(at, m.r((half + 1.5) * std::f32::consts::SQRT_2), 4, m.square());
        out.walls(
            at,
            &flare,
            m.y(b.high - crown),
            m.y(b.high - 0.4 * crown),
            travertine,
            BATTLEMENT,
            (MERLON, m.y(3.0), 0.0),
            0.8,
        );
        out.top(at, &flare, m.y(b.high - 0.4 * crown), shade(travertine, 0.85), STONE);
        let bell = ngon(at, m.r((half - 1.0) * std::f32::consts::SQRT_2), 4, m.square());
        out.walls(
            at,
            &bell,
            m.y(b.high - 0.4 * crown),
            m.y(b.high),
            travertine,
            ARCADE,
            (BAY, m.y(0.3 * crown), 0.0),
            0.9,
        );
        out.spire(at, &bell, m.y(b.high), m.y(3.0), shade(travertine, 0.9), STONE);
        return;
    }
    let at = m.at(0.0, 0.0);
    let half = 0.5 * b.wide;
    let shaft = ngon(at, m.r(half * std::f32::consts::SQRT_2), 4, m.square());
    out.walls(at, &shaft, 0.0, m.y(b.high - 4.0), marble, banded, (BAY, STOREY, 0.0), 0.7);
    out.prism(
        at,
        &ngon(at, m.r((half + 1.2) * std::f32::consts::SQRT_2), 4, m.square()),
        m.y(b.high - 4.0),
        m.y(b.high),
        marble,
        STONE,
    );
}

/// The Baptistery of San Giovanni: eight-sided in striped marble, its attic, its low pyramid of white marble and its
/// lantern; its square apse (the scarsella) behind, away from the cathedral it faces.
fn baptistery(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let (marble, banded) = s.marble;
    let at = m.at(0.0, 0.0);
    let r = 0.5 * b.wide / (PI / 8.0).cos();
    let angle = m.octagon();
    soil.lay(
        &m.back(-0.5 * b.long - 4.0, 0.5 * b.long + 6.0, -0.5 * b.wide - 4.0, 0.5 * b.wide + 4.0),
        &[[1.0, 0.0]],
        rgb(0.8, 0.72, 0.58),
        PAVED,
    );
    out.walls(at, &ngon(at, m.r(r), 8, angle), 0.0, m.y(b.high), marble, banded, (BAY, STOREY, 0.0), 0.7);
    out.walls(
        at,
        &ngon(at, m.r(0.93 * r), 8, angle),
        m.y(b.high),
        m.y(b.high + 4.0),
        marble,
        banded,
        (BAY, STOREY, 0.0),
        0.8,
    );
    let white = rgb(0.88, 0.86, 0.8);
    out.spire(at, &ngon(at, m.r(0.95 * r), 8, angle), m.y(b.high + 4.0), m.y(8.0), white, STONE);
    let lantern = ngon(at, m.r(2.6), 8, angle);
    out.walls(at, &lantern, m.y(b.high + 10.0), m.y(b.high + 15.0), white, STONE, (BAY, STOREY, 0.0), 1.0);
    out.spire(at, &lantern, m.y(b.high + 15.0), m.y(4.0), white, STONE);
    let scarsella = m.back(-0.5 * b.wide - 9.0, -0.5 * b.wide + 2.0, -6.0, 6.0);
    out.walls(at, &scarsella, 0.0, m.y(0.6 * b.high), marble, banded, (BAY, STOREY, 0.0), 0.7);
    out.top(at, &scarsella, m.y(0.6 * b.high), white, STONE);
}

/// The Palazzo Vecchio (Arnolfo, 1299-1314): a block of rough pietraforte, three storeys under the crown of its
/// battlemented gallery out on its corbels, and its tower (94 metres) rising from its front, its own gallery and the
/// belfry on its columns above.
fn signoria(out: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let stone = pietraforte(s);
    let foot = m.at(0.5 * b.long, 0.0);
    let (half, high) = (0.5 * b.wide, b.high.max(30.0));
    let block = m.across(0.0, b.long, -half, half);
    out.walls(foot, &block, 0.0, m.y(high), stone, STONE, (BAY, STOREY * 1.2, 0.0), 0.65);
    let crown = m.across(-1.2, b.long + 1.2, -half - 1.2, half + 1.2);
    out.walls(foot, &crown, m.y(high), m.y(high + 6.0), stone, BATTLEMENT, (MERLON, m.y(6.0), 0.0), 0.8);
    out.top(foot, &block, m.y(high + 2.0), shade(stone, 0.8), STONE);
    out.roof(
        foot,
        &m.across(3.0, b.long - 3.0, -half + 3.0, half - 3.0),
        m.y(high + 2.0),
        m.y(5.0),
        s.tiles,
        stone,
        true,
    );
    tower(out, m, b, stone);
}

/// A great house's tower on `b.tower` (the Torre di Arnolfo, 94 metres): its plain shaft, the gallery of
/// machicolations standing out round it near the top, battlemented; over it the belfry open on its four piers, its own
/// little crown and the cap.
fn tower(out: &mut Geometry, m: &Mason, b: &Building, stone: Rgb) {
    let Some([x, y, side, high]) = b.tower else { return };
    let at = m.at(x, y);
    let gallery = high * 0.72;
    let radius = m.r(0.5 * side * std::f32::consts::SQRT_2);
    out.walls(at, &ngon(at, radius, 4, m.square()), 0.0, m.y(gallery - 6.0), stone, STONE, (BAY, STOREY, 0.0), 0.62);
    // The machicolated gallery, out on its corbels.
    let corbels = ngon(at, 1.12 * radius, 4, m.square());
    out.walls(
        at,
        &corbels,
        m.y(gallery - 6.0),
        m.y(gallery - 3.0),
        shade(stone, 0.85),
        ARCADE,
        (m.r(2.0), m.y(3.0), 0.0),
        0.8,
    );
    let crown = ngon(at, 1.25 * radius, 4, m.square());
    out.walls(at, &crown, m.y(gallery - 3.0), m.y(gallery + 3.0), stone, BATTLEMENT, (MERLON, m.y(6.0), 0.0), 0.8);
    out.top(at, &crown, m.y(gallery), shade(stone, 0.78), STONE);
    let belfry = ngon(at, 0.72 * radius, 4, m.square());
    out.walls(at, &belfry, m.y(gallery), m.y(0.88 * high), stone, ARCADE, (BAY, m.y(0.16 * high), 0.0), 0.9);
    let cap = ngon(at, 0.86 * radius, 4, m.square());
    out.walls(at, &cap, m.y(0.88 * high), m.y(0.92 * high), stone, BATTLEMENT, (MERLON, m.y(0.04 * high), 0.0), 0.9);
    out.spire(
        at,
        &ngon(at, 0.6 * radius, 4, m.square()),
        m.y(0.92 * high),
        m.y(0.08 * high),
        shade(stone, 0.85),
        STONE,
    );
}

/// The Loggia dei Lanzi (1376-82): three great round arches on the square, flat-roofed behind its parapet.
fn loggia(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let stone = mix_rgb(pietraforte(s), rgb(0.72, 0.7, 0.64), 0.4);
    let block = m.across(0.0, b.long, -0.5 * b.wide, 0.5 * b.wide);
    let foot = middle(&block);
    soil.lay(&block, &[[1.0, 0.0]], rgb(0.62, 0.56, 0.47), PAVED);
    out.walls(foot, &block, 0.0, m.y(b.high), stone, ARCADE, (m.r(b.wide / 3.0), m.y(b.high), 0.0), 0.75);
    out.prism(
        foot,
        &m.across(-0.6, b.long + 0.6, -0.5 * b.wide - 0.6, 0.5 * b.wide + 0.6),
        m.y(b.high),
        m.y(b.high + 3.0),
        stone,
        STONE,
    );
}

/// The Bargello (from 1255): a fortress of a palace, battlemented, its tower (the Volognana, 57 metres) on its front.
fn bargello(out: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let stone = shade(pietraforte(s), 0.94);
    let foot = m.at(0.5 * b.long, 0.0);
    let block = m.across(0.0, b.long, -0.5 * b.wide, 0.5 * b.wide);
    out.walls(foot, &block, 0.0, m.y(b.high + 3.0), stone, BATTLEMENT, (MERLON, m.y(b.high), 0.0), 0.65);
    out.top(foot, &block, m.y(b.high), shade(stone, 0.8), STONE);
    out.roof(
        foot,
        &m.across(2.0, b.long - 2.0, -0.5 * b.wide + 2.0, 0.5 * b.wide - 2.0),
        m.y(b.high),
        m.y(4.0),
        s.tiles,
        stone,
        true,
    );
    tower(out, m, b, stone);
}

/// Orsanmichele (1337-80): the guilds' tall block, its ground-floor arches (walled in, their niches holding the
/// guilds' saints) and the granary over them, under a low roof.
fn orsanmichele(out: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let stone = pietraforte(s);
    let foot = m.at(0.5 * b.long, 0.0);
    let block = m.back(0.0, b.long, -0.5 * b.wide, 0.5 * b.wide);
    out.walls(foot, &block, 0.0, m.y(13.0), stone, ARCADE, (m.r(8.0), m.y(13.0), 0.0), 0.7);
    out.walls(foot, &block, m.y(13.0), m.y(b.high), stone, STONE, (BAY, STOREY * 1.3, 0.0), 0.85);
    out.roof(foot, &block, m.y(b.high), m.y(4.0), s.tiles, stone, true);
}

/// A great family's palace (the Medici's on Via Larga, Michelozzo 1444-60; Luca Pitti's, from 1458, seven bays): its
/// rusticated block, `storeys` high, round its court, under its cornice and a low hipped roof.
fn palazzo(out: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let stone = pietraforte(s);
    let (half, high) = (0.5 * b.wide, b.high.max(18.0));
    let storey = high / b.storeys.max(2.0);
    let range = (0.3 * b.long).clamp(10.0, 16.0);
    let pieces = [
        m.across(0.0, range, -half, half),
        m.across(b.long - range, b.long, -half, half),
        m.back(range, b.long - range, -half, -half + range),
        m.back(range, b.long - range, half - range, half),
    ];
    for (k, piece) in pieces.iter().enumerate() {
        let foot = middle(piece);
        out.walls(foot, piece, 0.0, m.y(high), stone, STONE, (BAY, m.y(storey), 0.0), 0.7);
        out.top(foot, piece, m.y(high), shade(stone, 0.85), STONE);
        if b.long > 2.5 * range || k == 0 {
            out.roof(foot, piece, m.y(high), m.y(3.5), s.tiles, stone, true);
        }
    }
    let front = m.across(-0.8, 0.8, -half - 0.8, half + 0.8);
    out.prism(middle(&front), &front, m.y(high - 1.5), m.y(high), shade(stone, 0.9), STONE);
}

/// The Spedale degli Innocenti (Brunelleschi, 1419-45): its loggia of nine arches on the square, the hospital round
/// its courts behind.
fn innocenti(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs, rng: &mut Rng) {
    let grey = rgb(0.82, 0.8, 0.75);
    let loggia = m.across(0.0, 8.0, -0.5 * b.wide, 0.5 * b.wide);
    out.walls(middle(&loggia), &loggia, 0.0, m.y(12.0), grey, ARCADE, (m.r(b.wide / 9.0), m.y(12.0), 0.0), 0.8);
    out.roof(middle(&loggia), &loggia, m.y(12.0), m.y(2.5), s.tiles, grey, false);
    let plaster = rgb(0.9, 0.86, 0.76);
    let ranges = [
        m.across(8.0, 20.0, -0.5 * b.wide, 0.5 * b.wide),
        m.across(b.long - 12.0, b.long, -0.5 * b.wide, 0.5 * b.wide),
        m.back(20.0, b.long - 12.0, -0.5 * b.wide, -0.5 * b.wide + 12.0),
        m.back(20.0, b.long - 12.0, 0.5 * b.wide - 12.0, 0.5 * b.wide),
    ];
    for piece in &ranges {
        out.hall(piece, m.y(17.0), plaster, PLASTER, m.y(8.0), s.tiles, false);
    }
    soil.lay(
        &m.back(20.0, b.long - 12.0, -0.5 * b.wide + 12.0, 0.5 * b.wide - 12.0),
        &[[1.0, 0.0]],
        rgb(0.42, 0.47, 0.27),
        GRASS,
    );
    let mut trees = rng.trees(0x1440);
    out.tree(m.at(0.5 * (b.long + 8.0), 0.0), 0.7, TREE_CYPRESS, trees.unit());
}

/// A church as the orders and the parishes built them: its nave (with aisles in the greater), its transept and the
/// chapels behind it at the far end, its front of what it was faced with, its bell tower; a dome over its crossing
/// where it had one in 1490 (Santo Spirito's of 1479-81), in red tile.
fn church(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs, rng: &mut Rng) {
    let lombard = s.marble.1 == BRICK;
    // (Its walls of its town's stuff; of the stuff of its front where that was banded marble (Siena's Duomo) or
    // brick.)
    let (wall, stuff) = match b.face.as_str() {
        "striped" => (rgb(0.88, 0.86, 0.8), STRIPED),
        "brick" => (rgb(0.74, 0.52, 0.4), BRICK),
        _ if lombard => (rgb(0.74, 0.52, 0.4), BRICK),
        _ => (rgb(0.84, 0.77, 0.63), STONE),
    };
    let wall = shade(wall, rng.range(0.95, 1.04));
    let foot = m.at(0.5 * b.long, 0.0);
    let half = 0.5 * b.wide;
    let high = if b.high > 0.0 { b.high } else { 0.32 * b.long };
    soil.lay(&m.back(-6.0, 0.0, -half, half), &[[1.0, 0.0]], rgb(0.78, 0.69, 0.54), PAVED);
    let (chapels, body_end) = match b.transept {
        Some([deep, _]) => (b.long - (b.long - deep).max(0.0), b.long - deep),
        None => (0.0, b.long),
    };
    let _ = chapels;
    if b.aisles {
        let nave = m.back(0.0, body_end, -0.35 * half, 0.35 * half);
        out.walls(foot, &nave, 0.0, m.y(high), wall, stuff, (BAY, STOREY, 0.0), 0.65);
        out.roof(foot, &nave, m.y(high), m.y(0.25 * b.wide * 0.35), s.tiles, wall, false);
        for (y0, y1) in [(-half, -0.35 * half), (0.35 * half, half)] {
            let aisle = m.back(0.0, body_end, y0, y1);
            out.walls(foot, &aisle, 0.0, m.y(0.6 * high), wall, stuff, (BAY, STOREY, 0.0), 0.65);
            out.roof(foot, &aisle, m.y(0.6 * high), m.y(3.0), s.tiles, wall, false);
        }
    } else {
        let nave = m.back(0.0, body_end, -half, half);
        out.hall(&nave, m.y(high), wall, stuff, STOREY, s.tiles, false);
    }
    if let Some([deep, across]) = b.transept {
        let arm = m.across(body_end, b.long - 0.35 * deep, -0.5 * across, 0.5 * across);
        out.hall(&arm, m.y(high), wall, stuff, STOREY, s.tiles, false);
        // The chapels in a row along its far wall (Santa Croce's, the Bardi's and the Peruzzi's among them).
        let row = m.across(b.long - 0.35 * deep, b.long, -0.4 * across, 0.4 * across);
        out.hall(&row, m.y(0.55 * high), wall, stuff, STOREY, shade(s.tiles, 0.95), false);
    } else if b.unfinished {
        // Its far end closed by a plain wall until it is built on.
        let end = m.back(b.long - 1.0, b.long, -half, half);
        out.prism(foot, &end, 0.0, m.y(high), shade(wall, 0.92), stuff);
    } else {
        let apse = ngon(m.at(b.long, 0.0), m.r(0.3 * b.wide), 8, m.octagon());
        out.walls(foot, &apse, 0.0, m.y(0.75 * high), wall, stuff, (BAY, STOREY, 0.0), 0.65);
        out.spire(foot, &apse, m.y(0.75 * high), m.y(4.0), s.tiles, ROOF);
    }
    if let Some([x, r, drum, rise]) = b.dome {
        let c = m.at(x, 0.0);
        out.walls(
            foot,
            &ngon(c, m.r(r), 8, m.octagon()),
            m.y(high * 0.8),
            m.y(drum),
            wall,
            stuff,
            (BAY, STOREY, 0.0),
            0.8,
        );
        let (covering, stuff_of) = if b.lead { (LEAD_GREY, LEAD) } else { (s.tiles, ROOF) };
        out.dome(foot, c, m.r(r * 1.03), 8, m.octagon(), m.y(drum), m.y(rise), covering, stuff_of);
        let lantern = ngon(c, m.r(0.18 * r), 8, m.octagon());
        out.walls(
            foot,
            &lantern,
            m.y(drum + 0.9 * rise),
            m.y(drum + 0.9 * rise + 4.0),
            wall,
            STONE,
            (BAY, STOREY, 0.0),
            1.0,
        );
        out.spire(foot, &lantern, m.y(drum + 0.9 * rise + 4.0), m.y(2.5), wall, STONE);
    }
    // Its front: a screen a little higher than the nave, gabled over it.
    let (face, face_stuff) = front_stuff(&b.face, s);
    let screen = m.back(-1.2, 0.0, -half - 0.4, half + 0.4);
    let eaves = if b.aisles { 0.6 * high } else { high };
    out.walls(foot, &screen, 0.0, m.y(eaves + 1.0), face, face_stuff, (BAY, STOREY, 0.0), 0.75);
    out.top(foot, &screen, m.y(eaves + 1.0), shade(face, 0.9), STONE);
    let gable_half = if b.aisles { 0.35 * half + 0.4 } else { half + 0.4 };
    let gable = m.back(-1.2, 0.0, -gable_half, gable_half);
    let peak = m.y(high + 0.25 * gable_half);
    out.prism(foot, &gable, m.y(eaves + 1.0), m.y(high + 1.0), face, face_stuff);
    out.face(
        &[up(gable[0], m.y(high + 1.0)), up(gable[3], m.y(high + 1.0)), up(lerp(gable[0], gable[3], 0.5), peak)],
        &[[0.0, 0.0], [2.0, 0.0], [1.0, 1.0]],
        foot,
        [-m.inward[0], 0.0, -m.inward[1]],
        &[face],
        face_stuff,
    );
    if let Some([x, y, side, tall]) = b.tower {
        let at = m.at(x, y);
        let shaft = ngon(at, m.r(0.5 * side * std::f32::consts::SQRT_2), 4, m.square());
        out.walls(at, &shaft, 0.0, m.y(tall), shade(wall, 0.96), stuff, (BAY, STOREY, 0.0), 0.65);
        let roof = if b.spire { m.y(0.3 * tall) } else { m.y(0.08 * tall) };
        out.spire(
            at,
            &ngon(at, m.r(0.55 * side * std::f32::consts::SQRT_2), 4, m.square()),
            m.y(tall),
            roof,
            s.tiles,
            ROOF,
        );
    }
}

/// A cloister: its arcaded walks round a grassed garth with a cypress, the friars' ranges round them.
fn cloister(out: &mut Geometry, soil: &mut Geometry, m: &Mason, [x0, x1, y0, y1]: [f32; 4], s: &Stuffs, rng: &mut Rng) {
    let plaster = rgb_of(rng.pick(&PLASTERS));
    let tiles = shade(s.tiles, rng.range(0.92, 1.06));
    let walk = 5.0;
    let low = m.y(6.0);
    for q in [
        m.back(x0, x1, y0, y0 + walk),
        m.back(x0, x1, y1 - walk, y1),
        m.across(x0, x0 + walk, y0 + walk, y1 - walk),
        m.across(x1 - walk, x1, y0 + walk, y1 - walk),
    ] {
        out.hall(&q, low, plaster, ARCADE, low, tiles, false);
    }
    soil.lay(&m.back(x0 + walk, x1 - walk, y0 + walk, y1 - walk), &[[1.0, 0.0]], rgb(0.4, 0.47, 0.25), GRASS);
    let mut trees = rng.trees(0xc105);
    out.tree(m.at(0.5 * (x0 + x1), 0.5 * (y0 + y1)), 0.7, TREE_CYPRESS, trees.unit());
    // The range behind its far walk: the friars' dormitory over the chapter house and refectory.
    let deep = 10.0;
    let range = m.across(x1, x1 + deep, y0, y1);
    out.hall(&range, m.y(14.0), plaster, PLASTER, m.y(5.0), tiles, false);
}

/// A convent's orto, walled: beds dug in part of it, fruit trees in loose rows in the rest.
fn orto(out: &mut Geometry, soil: &mut Geometry, m: &Mason, [x0, x1, y0, y1]: [f32; 4], rng: &mut Rng) {
    let mut trees = rng.trees(0x0a70);
    soil.lay(&m.back(x0, x1, y0, y1), &[[1.0, 0.0]], shade(rgb(0.41, 0.47, 0.26), trees.range(0.92, 1.05)), GRASS);
    let beds = [rgb(0.45, 0.39, 0.27), rgb(0.38, 0.43, 0.25), rgb(0.43, 0.46, 0.28)];
    let split = x0 + (x1 - x0) * trees.range(0.3, 0.5);
    let mut x = x0 + 2.0;
    while x < split - 4.0 {
        let w = trees.range(4.0, 7.0).min(split - x);
        soil.lay(
            &m.back(x, x + w - 1.0, y0 + 2.0, y1 - 2.0),
            &[[1.0, 0.0]],
            shade(trees.pick(&beds), trees.range(0.92, 1.08)),
            EARTH,
        );
        x += w;
    }
    let step = 9.0;
    let mut u = split + 0.5 * step;
    while u < x1 - 2.0 {
        let mut v = y0 + 0.5 * step;
        while v < y1 - 2.0 {
            if !trees.chance(0.15) {
                let kind = trees.pick(&[TREE_WALNUT, TREE_OLIVE, TREE_SHRUB]);
                out.tree(
                    m.at(u + trees.range(-2.0, 2.0), v + trees.range(-2.0, 2.0)),
                    trees.range(0.6, 0.85),
                    kind,
                    trees.unit(),
                );
            }
            v += step;
        }
        u += step;
    }
    let plaster = rgb(0.84, 0.78, 0.66);
    let corners = [m.at(x0, y0), m.at(x1, y0), m.at(x1, y1), m.at(x0, y1)];
    for k in 0..4 {
        garden_wall(out, corners[k], corners[(k + 1) % 4], (m.r(0.4), m.y(2.5)), plaster);
    }
}

/// Milan's Duomo as it stood in 1490 (begun 1386), its nave west to east: its east end up in pale Candoglia marble,
/// the polygonal apse and the choir and transepts, tall windows between rows of buttresses each crowned with its
/// pinnacle, the tall nave over two stepped aisles each side under low lead roofs; the crossing's tiburio just begun
/// (Amadeo and Dolcebuono, from 1490), a low stump, no spire; the nave's eastern bays roofed, its western ones lower
/// walls still rising in their scaffolding; at the west end, where the front is now, Santa Maria Maggiore's old brick
/// front still standing; and against its south side the Corte dell'Arengo, the dukes' old court.
fn milan(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let marble = rgb(0.9, 0.84, 0.8);
    let shadowed = rgb(0.8, 0.74, 0.7);
    let lead = rgb(0.5, 0.52, 0.54);
    let foot = m.at(0.5 * b.long, 0.0);
    let (nave_w, inner, outer) = (9.0f32, 21.0f32, 34.0f32);
    let (nave_h, inner_h, outer_h) = (45.0f32, 37.0f32, 25.0f32);
    let (roofed, cross0, cross1, choir_end) = (64.0f32, 86.0f32, 114.0f32, 124.0f32);
    soil.lay(&m.back(-14.0, 0.0, -outer - 3.0, outer + 3.0), &[[1.0, 0.0]], rgb(0.78, 0.71, 0.58), PAVED);
    let windows = |high: f32| (m.r(8.0), m.y(0.8 * high), 0.0);
    // A stretch of the body from `x0` to `x1`, `done` (roofed) or rising: the nave and its stepped aisles.
    let body = |out: &mut Geometry, x0: f32, x1: f32, done: bool| {
        let k = if done { 1.0 } else { 0.5 };
        let parts = [(-nave_w, nave_w, nave_h), (-inner, -nave_w, inner_h), (nave_w, inner, inner_h)];
        for (y0, y1, high) in parts.into_iter().chain([(-outer, -inner, outer_h), (inner, outer, outer_h)]) {
            let q = m.back(x0, x1, y0, y1);
            out.walls(foot, &q, 0.0, m.y(k * high), marble, ARCADE, windows(high), 0.75);
            if done {
                out.roof(foot, &q, m.y(high), m.y(0.06 * (y1 - y0)), lead, marble, false);
            } else {
                out.top(foot, &q, m.y(k * high), shade(marble, 0.85), STONE);
            }
        }
    };
    body(out, roofed, cross0, true);
    body(out, 22.0, roofed, false);
    // The transepts, the choir and the apse: finished.
    let transept = m.across(cross0, cross1, -0.5 * b.wide, 0.5 * b.wide);
    out.walls(foot, &transept, 0.0, m.y(nave_h), marble, ARCADE, windows(nave_h), 0.75);
    out.roof(foot, &transept, m.y(nave_h), m.y(4.0), lead, marble, false);
    let choir = m.back(cross1, choir_end, -outer, outer);
    out.walls(foot, &choir, 0.0, m.y(nave_h), marble, ARCADE, windows(nave_h), 0.75);
    out.roof(foot, &choir, m.y(nave_h), m.y(4.0), lead, marble, false);
    let apse_at = m.at(choir_end, 0.0);
    let apse: Vec<P2> = ngon(apse_at, m.r(outer), 8, m.octagon())
        .into_iter()
        .filter(|p| dot(sub(*p, apse_at), m.inward) > -1e-4)
        .collect();
    let apse: Vec<P2> = std::iter::once(m.at(choir_end, -outer)).chain(apse).chain([m.at(choir_end, outer)]).collect();
    out.walls(foot, &apse, 0.0, m.y(nave_h), marble, ARCADE, (m.r(9.0), m.y(0.85 * nave_h), 0.0), 0.75);
    // Its roof a low terrace of marble slabs, as Milan's roofs are walked on (no sharp facets).
    out.top(foot, &apse, m.y(nave_h), shade(marble, 0.88), STONE);
    // Its buttresses, a row each side and round the apse, each crowned with a pinnacle.
    let mut feet: Vec<(P2, P2)> = Vec::new();
    for side in [-1.0f32, 1.0] {
        let mut x = roofed;
        while x <= choir_end + 0.1 {
            if !(cross0 + 2.0..cross1 - 2.0).contains(&x) {
                feet.push((m.at(x, side * (outer + 1.5)), mul(turn(m.inward), side)));
            }
            x += 10.0;
        }
        for x in [cross0, cross1] {
            feet.push((m.at(x, side * (0.5 * b.wide + 1.5)), mul(turn(m.inward), side)));
        }
    }
    for k in 0..apse.len() {
        let (p, q) = (apse[k], apse[(k + 1) % apse.len()]);
        if k + 1 < apse.len() {
            feet.push((lerp(p, q, 0.0), unit(sub(p, apse_at))));
        }
    }
    for (p, way) in feet {
        let side = turn(way);
        let buttress = [
            sub(p, mul(side, m.r(1.6))),
            add(p, mul(side, m.r(1.6))),
            add(add(p, mul(side, m.r(1.6))), mul(way, m.r(3.0))),
            add(sub(p, mul(side, m.r(1.6))), mul(way, m.r(3.0))),
        ];
        out.prism(p, &buttress, 0.0, m.y(outer_h + 3.0), shadowed, STONE);
        let top = add(p, mul(way, m.r(1.5)));
        let pin = ngon(top, m.r(1.3), 4, m.square());
        out.walls(top, &pin, m.y(outer_h + 3.0), m.y(outer_h + 9.0), marble, STONE, (BAY, STOREY, 0.0), 1.0);
        out.spire(top, &pin, m.y(outer_h + 9.0), m.y(7.0), marble, STONE);
    }
    // Pinnacles along the nave's and transepts' eaves.
    for side in [-1.0f32, 1.0] {
        let mut x = roofed + 5.0;
        while x < choir_end {
            let y = if (cross0..cross1).contains(&x) { 0.5 * b.wide } else { inner };
            let p = m.at(x, side * y);
            let pin = ngon(p, m.r(1.0), 4, m.square());
            let h = if y > inner { nave_h } else { inner_h };
            out.walls(p, &pin, m.y(h), m.y(h + 6.0), marble, STONE, (BAY, STOREY, 0.0), 1.0);
            out.spire(p, &pin, m.y(h + 6.0), m.y(6.0), marble, STONE);
            x += 10.0;
        }
    }
    // The tiburio just begun over the crossing: an eight-sided stump a little above the roofs.
    let c = m.at(0.5 * (cross0 + cross1), 0.0);
    let stump = ngon(c, m.r(13.0), 8, m.octagon());
    out.walls(c, &stump, m.y(nave_h), m.y(nave_h + 9.0), marble, STONE, (BAY, STOREY, 0.0), 0.9);
    out.top(c, &stump, m.y(nave_h + 9.0), shade(marble, 0.85), STONE);
    // Scaffolding up the western bays still building: poles and their platforms.
    let wood = rgb(0.46, 0.36, 0.25);
    for side in [-1.0f32, 1.0] {
        for y in [side * outer, side * nave_w] {
            let mut x = 24.0;
            while x < roofed {
                let p = m.at(x, y);
                let pole = ngon(p, m.r(0.5), 4, m.square());
                let high = if y.abs() > nave_w + 0.1 { outer_h } else { nave_h };
                out.prism(p, &pole, 0.0, m.y(0.5 * high + 8.0), wood, WOOD);
                x += 6.0;
            }
            let high = if y.abs() > nave_w + 0.1 { outer_h } else { nave_h };
            let plank = m.back(24.0, roofed - 2.0, y - 1.2, y + 1.2);
            out.prism(middle(&plank), &plank, m.y(0.5 * high + 4.0), m.y(0.5 * high + 4.6), wood, WOOD);
        }
    }
    // Santa Maria Maggiore's old brick front and the first bays of its nave, at the west end.
    let brick = rgb(0.7, 0.47, 0.36);
    let old = m.back(0.0, 22.0, -15.0, 15.0);
    out.hall(&old, m.y(20.0), brick, BRICK, m.y(6.0), s.tiles, false);
    let bell = m.at(16.0, -20.0);
    out.tower(&ngon(bell, m.r(4.5), 4, m.square()), m.y(40.0), brick, Some((m.y(8.0), s.tiles)));
    // The Corte dell'Arengo against its south side: the Visconti's old court, its ranges round a yard.
    let plaster = rgb(0.84, 0.74, 0.6);
    let (y0, y1) = (outer + 6.0, outer + 50.0);
    for q in [
        m.back(30.0, 110.0, y0, y0 + 12.0),
        m.back(30.0, 110.0, y1 - 12.0, y1),
        m.across(30.0, 42.0, y0 + 12.0, y1 - 12.0),
        m.across(98.0, 110.0, y0 + 12.0, y1 - 12.0),
    ] {
        out.hall(&q, m.y(20.0), plaster, PLASTER, m.y(6.5), s.tiles, false);
    }
    soil.lay(&m.back(42.0, 98.0, y0 + 12.0, y1 - 12.0), &[[1.0, 0.0]], rgb(0.74, 0.66, 0.52), PAVED);
}

/// A round baptistery (Pisa's, 1152-1363): its drum of striped marble with its arcades, a second, narrower ring, and
/// its dome over them (half lead, half tile in life; drawn in lead).
fn round(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let (marble, banded) = s.marble;
    let at = m.at(0.0, 0.0);
    let r = 0.5 * b.wide;
    soil.lay(&m.back(-r - 4.0, r + 4.0, -r - 4.0, r + 4.0), &[[1.0, 0.0]], rgb(0.84, 0.8, 0.7), PAVED);
    out.walls(
        at,
        &ngon(at, m.r(r), 20, 0.0),
        0.0,
        m.y(0.55 * b.high),
        marble,
        ARCADE,
        (BAY, m.y(0.18 * b.high), 0.0),
        0.75,
    );
    out.walls(
        at,
        &ngon(at, m.r(0.86 * r), 20, 0.0),
        m.y(0.55 * b.high),
        m.y(0.75 * b.high),
        marble,
        banded,
        (BAY, STOREY, 0.0),
        0.8,
    );
    let covering = if b.lead { LEAD_GREY } else { s.tiles };
    let from = out.positions.len();
    out.dome(
        at,
        at,
        m.r(0.88 * r),
        20,
        0.0,
        m.y(0.75 * b.high),
        m.y(0.22 * b.high),
        covering,
        if b.lead { LEAD } else { ROOF },
    );
    // Pisa's: lead on its west half toward the sea, red tile on its east.
    if b.lead {
        let tiles = s.tiles;
        for k in from..out.positions.len() {
            if out.positions[k][0] > at[0] {
                out.colors[k] = [tiles[0], tiles[1], tiles[2], ROOF];
            }
        }
    }
    out.walls(
        at,
        &ngon(at, m.r(0.12 * r), 8, 0.0),
        m.y(0.95 * b.high),
        m.y(b.high),
        marble,
        STONE,
        (BAY, STOREY, 0.0),
        1.0,
    );
}

/// A round tower leaning (Pisa's, 1173-1372: some 56 metres, its six arcaded galleries and its belfry; in 1490 it
/// leaned some two degrees, toward the south).
fn leaning(out: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let at = m.at(0.0, 0.0);
    let lean = mul(mul(m.inward, -1.0), b.lean.to_radians().tan() * m.r(1.0) / m.y(1.0));
    leaning_tower(out, at, m.r(0.5 * b.wide), m.y(b.high), lean, s.marble.0);
}

/// A tall square tower of a great house (Bologna's Asinelli, 97 metres, and the Garisenda, cut down to some 48 and
/// leaning): brick, battlemented, in pieces that lean with it; of the town's stone where it was built of stone
/// (`stuff`: Lucca's Torre Guinigi, Perugia's Torre degli Sciri).
fn plain_tower(out: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let (brick, stuff) =
        if b.stuff == "stone" { (shade(s.stone, 0.92), STONE) } else { (rgb(0.68, 0.46, 0.34), BRICK) };
    let at = m.at(0.0, 0.0);
    let half = 0.5 * b.wide * std::f32::consts::SQRT_2;
    let lean = mul(mul(m.inward, -1.0), b.lean.to_radians().tan() * m.r(1.0) / m.y(1.0));
    let pieces = 6;
    for k in 0..pieces {
        let (y0, y1) = (b.high * k as f32 / pieces as f32, b.high * (k + 1) as f32 / pieces as f32);
        let c = add(at, mul(lean, m.y(0.5 * (y0 + y1))));
        out.walls(c, &ngon(c, m.r(half), 4, m.square()), m.y(y0), m.y(y1), brick, stuff, (BAY, STOREY, 0.0), 0.7);
    }
    let c = add(at, mul(lean, m.y(b.high)));
    let crown = ngon(c, m.r(half * 1.12), 4, m.square());
    out.walls(c, &crown, m.y(b.high), m.y(b.high + 3.0), brick, BATTLEMENT, (MERLON, m.y(3.0), 0.0), 0.8);
    out.top(c, &crown, m.y(b.high), shade(brick, 0.8), STONE);
}

/// Pisa's Camposanto (1278-1464): a long cloister closed by blind marble walls, its arcades round a grassed garth.
fn camposanto(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs, rng: &mut Rng) {
    let (marble, _) = s.marble;
    let half = 0.5 * b.wide;
    cloister(out, soil, m, [0.0, b.long, -half, half], s, rng);
    for q in [
        m.back(0.0, b.long, -half - 2.0, -half),
        m.back(0.0, b.long, half, half + 2.0),
        m.across(-2.0, 0.0, -half, half),
        m.across(b.long, b.long + 2.0, -half, half),
    ] {
        out.prism(middle(&q), &q, 0.0, m.y(b.high), marble, STONE);
    }
}

/// A Roman amphitheatre as it stood in 1490 (Verona's Arena: its outer ring fallen in the earthquake of 1117 but for
/// the 'ala', its inner ring of two arcaded storeys whole, the cavea within, the arena's floor of sand).
fn arena(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building) {
    let stone = rgb(0.8, 0.66, 0.55);
    let at = m.at(0.0, 0.0);
    let (a, c) = (0.5 * b.long, 0.5 * b.wide);
    let oval = |k: f32, n: usize| -> Vec<P2> {
        (0..n)
            .map(|i| {
                let t = TAU * i as f32 / n as f32;
                m.at(k * a * t.cos(), k * c * t.sin())
            })
            .collect()
    };
    let n = 32;
    let (outer, inner, floor) = (oval(0.9, n), oval(0.55, n), oval(0.5, n));
    out.walls(at, &outer, 0.0, m.y(0.7 * b.high), stone, ARCADE, (m.r(5.0), m.y(0.35 * b.high), 0.0), 0.75);
    // The 'ala': four arches of the fallen outer ring, standing.
    let ala = oval(1.0, n);
    for k in 6..9 {
        let (p, q) = (ala[k], ala[k + 1]);
        let side = mul(unit(turn(sub(q, p))), m.r(1.5));
        let slab = [sub(p, side), sub(q, side), add(q, side), add(p, side)];
        out.walls(middle(&slab), &slab, 0.0, m.y(b.high), stone, ARCADE, (m.r(5.0), m.y(0.25 * b.high), 0.0), 0.75);
    }
    // The cavea: tiers rising from the arena's wall to the ring.
    for k in 0..n {
        let next = (k + 1) % n;
        out.face(
            &[
                up(inner[k], m.y(4.0)),
                up(inner[next], m.y(4.0)),
                up(outer[next], m.y(0.68 * b.high)),
                up(outer[k], m.y(0.68 * b.high)),
            ],
            &[[0.0, 0.0], [1.0, 0.0], [1.0, 6.0], [0.0, 6.0]],
            at,
            [0.0, 1.0, 0.0],
            &[shade(stone, 0.9)],
            STONE,
        );
    }
    out.walls(at, &inner, 0.0, m.y(4.0), stone, STONE, (BAY, STOREY, 0.0), 0.7);
    let fan: Vec<P2> = std::iter::once(at).chain(floor.iter().copied()).chain(floor.first().copied()).collect();
    for k in 1..fan.len() - 1 {
        soil.lay(&[fan[0], fan[k], fan[k + 1]], &[[1.0, 0.0]], rgb(0.82, 0.72, 0.55), EARTH);
    }
}

/// A lord's castle (Milan's Castello di Porta Giovia, Verona's Castelvecchio): its curtain of brick from square tower
/// to square tower round its court, battlemented, and its great tower over the gate (`tower`).
fn castle(out: &mut Geometry, soil: &mut Geometry, m: &Mason, b: &Building, s: &Stuffs) {
    let stone = match b.stuff.as_str() {
        "stone" => rgb(0.66, 0.62, 0.55),
        "piperno" => rgb(0.6, 0.59, 0.56),
        "tuff" => rgb(0.78, 0.68, 0.5),
        _ => rgb(0.66, 0.42, 0.32),
    };
    let (a, c) = (0.5 * b.long, 0.5 * b.wide);
    soil.lay(&m.back(-a, a, -c, c), &[[1.0, 0.1]], rgb(0.62, 0.53, 0.4), EARTH);
    let mut corners = vec![m.at(-a, -c), m.at(a, -c), m.at(a, c), m.at(-a, c)];
    let high = b.high.max(14.0);
    let (sides, angle) = if b.round { (14, 0.0) } else { (4, m.square()) };
    let radius = if b.round { m.r(0.12 * b.wide.min(b.long)) } else { m.r(9.0) };
    for k in 0..4 {
        let (p, q) = (corners[k], corners[(k + 1) % 4]);
        out.curtain(p, q, m.y(high), m.r(4.0), stone);
    }
    if b.arch {
        // The towers either side of the arch, drawn in toward the front's middle, and a fifth on the back.
        let flank = 0.3 * c;
        corners[0] = m.at(-a, -flank);
        corners[3] = m.at(-a, flank);
        corners.push(m.at(a, 0.0));
        let marble = rgb(0.9, 0.88, 0.82);
        let arch = m.back(-a - 3.0, -a + 3.0, -0.6 * flank, 0.6 * flank);
        out.walls(middle(&arch), &arch, 0.0, m.y(1.25 * high), marble, STONE, (BAY, STOREY, 0.0), 0.8);
        out.top(middle(&arch), &arch, m.y(1.25 * high), shade(marble, 0.86), STONE);
    }
    // A castle of stone, not the Po plain's brick, is a mass, not a ring of curtains (the coordinator, of the
    // Castelletto and Castel dell'Ovo drawn as frames): its ranges stand against its walls round a small court, as
    // high as its curtains, under their roofs.
    if !b.stuff.is_empty() {
        let ring = 0.32 * b.long.min(b.wide);
        let ranges = [
            m.back(-a + 3.0, -a + ring, -c + 3.0, c - 3.0),
            m.back(a - ring, a - 3.0, -c + 3.0, c - 3.0),
            m.back(-a + ring, a - ring, -c + 3.0, -c + ring),
            m.back(-a + ring, a - ring, c - ring, c - 3.0),
        ];
        for range in &ranges {
            out.hall(range, m.y(0.92 * high), shade(stone, 0.97), STONE, m.y(4.0), s.tiles, false);
        }
    }
    for p in corners {
        out.great_tower(p, radius, sides, angle, m.y(high * 1.5), stone, None);
    }
    if let Some([x, y, side, tall]) = b.tower {
        let at = m.at(x - a, y);
        out.great_tower(at, m.r(0.5 * side * std::f32::consts::SQRT_2), 4, m.square(), m.y(0.8 * tall), stone, None);
        let top = ngon(at, m.r(0.35 * side), 4, m.square());
        out.walls(at, &top, m.y(0.8 * tall), m.y(tall), stone, ARCADE, (BAY, m.y(0.1 * tall), 0.0), 0.9);
        out.spire(at, &top, m.y(tall), m.y(0.08 * tall), s.tiles, ROOF);
    }
}
