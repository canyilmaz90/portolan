//! The content files as people and agents write them (`data/content/`), with their defaults. Unknown keys are
//! errors, so a typo is caught, not ignored. `portolan-content schemas` writes JSON Schemas from these types for
//! editors (`data/schemas/`).
//!
//!   rules.json, resources.json, buildings.json   one file each
//!   religions.json, cultures.json               the nations' faiths and peoples
//!   knowledge.json                              what each nation knew of the world in 1490, by sphere
//!   nations/<id>.json                            one nation per file
//!   provinces/<continent>/<id>.json              one province of 1490 (its holder, counties, landmarks) per file
//!   links.json                                   which counties an army can march between, written by the map
//!                                                export (`npm run map:export`) from the map's borders and straits
//!
//! Money is in hundredths, like the state.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Rules {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    /// Months of its tax each nation starts with in its treasury.
    pub starting_treasury_months: i64,
    /// Needs every nation starts with.
    #[serde(default)]
    pub starting_stock: BTreeMap<String, u32>,
    /// Monthly tax per 1000 people.
    pub tax_per_1000_pop: i64,
    /// Food a county eats each month, per building slot (its size).
    pub food_per_slot: u32,
    /// Share of the cost returned when a construction is cancelled, in percent.
    pub cancel_refund_pct: u32,
    /// Whether counties start with what such a place had built, or with nothing.
    #[serde(default)]
    pub starting_buildings: bool,
    /// Percent of a subject's tax it pays its overlord each month.
    pub tribute_pct: i64,
    /// The men a nation can call up, in basis points of its people.
    pub manpower_bp: i64,
    /// Months for an empty pool of manpower to fill again.
    pub manpower_refill_months: i64,
    /// Men in a regiment at full strength.
    pub regiment_men: u32,
    /// Percent of its manpower each nation has under arms on 1 January 1490, as far as half its tax pays for them.
    pub starting_army_pct: i64,
    /// How far an army marches in a day on open ground, in km.
    pub march_km_per_day: u32,
    /// Days to cross a strait.
    pub strait_days: u32,
    /// Days to take a county by siege, before its rank and ground make it longer.
    pub siege_days: u32,
    /// Years after a peace before the same nations may fight again.
    pub truce_years: u32,
    /// How a county's people change each month, in basis points: growth at peace and fed, plus more for each
    /// building; losses under siege, under occupation and in hunger.
    pub growth_bp: i64,
    pub building_growth_bp: i64,
    pub siege_loss_bp: i64,
    pub occupation_loss_bp: i64,
    pub hunger_loss_bp: i64,
    /// A county gains a building slot for each this many people it grows beyond its size in 1490, up to `maxNewSlots`.
    pub pop_per_slot: u32,
    pub max_new_slots: u32,
    /// A walled county's garrison at full strength: men for each level of its walls, plus basis points of its people.
    pub garrison_per_wall: u32,
    pub garrison_pop_bp: i64,
    /// Percent each level of a county's walls adds to the days of its siege.
    pub wall_siege_pct: u32,
    /// Months of its counties' food a nation keeps in stock; needs beyond that sell at a quarter of their value.
    pub stock_months: i64,
}

/// links.json: which counties an army can march between, each pair once, with the distance between them; written by
/// the map export, never by hand.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Links {
    pub note: String,
    pub links: Vec<Link>,
}

/// Two counties sharing a border, `[a, b, km]`, or either side of a strait, `[a, b, km, strait]`.
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Link {
    Land(String, String, u32),
    Strait(String, String, u32, String),
}

impl Link {
    pub fn ends(&self) -> (&str, &str, u32, bool) {
        match self {
            Link::Land(a, b, km) => (a, b, *km, false),
            Link::Strait(a, b, km, _) => (a, b, *km, true),
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Era {
    #[default]
    Renaissance,
    EarlyModern,
    Industrial,
    Modern,
    Information,
    Future,
    Stellar,
}

/// need: people and construction use it up (food, timber, stone, iron); coin: minted straight into the treasury
/// (gold, silver); trade: a regional good that's sold or traded (cotton, silk, spices...).
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ResourceKind {
    Need,
    Coin,
    Trade,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub kind: ResourceKind,
    /// A need that feeds people.
    #[serde(default)]
    pub food: bool,
    /// The first era it's of any use. Deposits are there from the start; nothing extracts them before.
    #[serde(default)]
    pub era: Era,
    /// What a unit is worth.
    pub value: i64,
    /// Its symbol on the map and in panels: a game-icons.net name.
    pub icon: String,
}

/// Where a building may go: any county, one of each per county; or its province's capital county, one per province.
#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    #[default]
    County,
    Province,
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Capital {
    Nation,
    Province,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Building {
    pub id: String,
    pub name: String,
    /// Its symbol; a building that produces shows its resource's icon unless it has its own.
    pub icon: Option<String>,
    #[serde(default)]
    pub scope: Scope,
    /// Only at a port.
    #[serde(default)]
    pub port: bool,
    /// The first era it can be built in.
    #[serde(default)]
    pub era: Era,
    pub cost: i64,
    /// Needs the construction uses up, besides money.
    #[serde(default)]
    pub materials: Vec<Amount>,
    pub build_days: u32,
    /// Paid monthly.
    pub upkeep: i64,
    /// Earned monthly for each 10,000 people of its county.
    #[serde(default)]
    pub income: i64,
    /// Monthly output: perRichness times the county's richness in that resource, which it must have.
    pub produces: Option<Produces>,
    /// Raises its county's output of these resources by this percentage; the county must have one of them.
    pub boosts: Option<Boosts>,
    /// Raises the tax of its county, or of every county in its province (by its scope), by this percentage.
    #[serde(default)]
    pub tax_pct: u32,
    /// Raises the manpower of its county, or of every county in its province (by its scope), by this percentage.
    #[serde(default)]
    pub manpower_pct: u32,
    /// The level of walls it gives its county, 1 to 3; walls take no slot.
    #[serde(default)]
    pub fort: u32,
    /// A building its county must have first.
    pub needs: Option<String>,
    /// Which counties have it when the game starts: those of `pop` people or more that lead their nation or province
    /// (if `capital` says), and, for a producer, whose resource is at least `richness`. A county takes such buildings
    /// by `rank`, lowest first and one per rank, until half its slots are built (rounded up, always leaving one free).
    /// Walls do not use `start`: each county states its own 1490 `walls` level.
    pub start: Option<Start>,
}

/// units.json: the kinds of regiment every nation can train.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Unit {
    pub id: String,
    pub name: String,
    pub arm: Arm,
    /// Its symbol: a game-icons.net name.
    pub icon: String,
    /// What training a regiment costs, and its monthly upkeep.
    pub cost: i64,
    pub upkeep: i64,
    pub train_days: u32,
    /// What its men do in battle each day, 0 to 5: harm from afar, harm at close quarters, and how well they stand
    /// harm.
    pub fire: u32,
    pub shock: u32,
    pub defence: u32,
    /// How much it shortens a siege, 0 to 5.
    pub siege: u32,
    /// Its marching speed, in percent of a day's march.
    pub speed_pct: u32,
    /// Blunts horse charging it.
    #[serde(default)]
    pub anti_horse: bool,
    /// A building the training county must have.
    pub building: Option<String>,
    /// Needs a regiment's training uses up, besides money.
    #[serde(default)]
    pub materials: Vec<Amount>,
    /// What some nations call it.
    #[serde(default)]
    pub local_names: Vec<LocalName>,
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Arm {
    Foot,
    Horse,
    Guns,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LocalName {
    pub name: String,
    pub nations: Vec<String>,
}

/// armies.json: what each nation had under arms on 1 January 1490, and the mix of regiments it keeps.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Armies {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    pub note: String,
    /// Each template's share of each unit, in percent.
    pub templates: BTreeMap<String, BTreeMap<String, u32>>,
    /// Every nation's.
    pub nations: BTreeMap<String, NationArmy>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NationArmy {
    pub template: String,
    /// Regiments of each unit at its capital on 1 January 1490; without them, its manpower and tax decide.
    #[serde(default)]
    pub forces: BTreeMap<String, u32>,
    /// What the forces stand for, and the sources' word on them.
    pub note: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Amount {
    pub id: String,
    pub amount: u32,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Produces {
    pub resource: String,
    pub per_richness: u32,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Boosts {
    pub resources: Vec<String>,
    pub pct: u32,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub rank: u32,
    #[serde(default)]
    pub pop: u32,
    pub capital: Option<Capital>,
    #[serde(default = "one")]
    pub richness: u32,
}

fn one() -> u32 {
    1
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Richness {
    pub id: String,
    /// 1 to 5.
    pub richness: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LandmarkKind {
    Natural,
    Built,
}

/// A named place worth seeing: Hagia Sophia, Mount Ararat. Effects come later.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Landmark {
    pub id: String,
    pub name: String,
    pub kind: LandmarkKind,
    pub lon_lat: [f64; 2],
    pub note: Option<String>,
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Terrain {
    Plains,
    Hills,
    Mountains,
    Plateau,
    Steppe,
    Desert,
    Forest,
    Jungle,
    Marsh,
    Tundra,
}

/// The smallest piece of the world: a county is conquered on its own, holds its people, resources and buildings, and
/// belongs to one of its holder's provinces. The same id as on the map, where it's a subregion.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct County {
    pub id: String,
    /// Its seat's name today (İzmir, not Smyrna).
    pub name: String,
    /// Who lived there, where no state held it in 1490: "Haudenosaunee", "Sámi".
    pub people: Option<String>,
    pub terrain: Terrain,
    /// Where its seat stands, [lon, lat]: its walls, its settlement on the map.
    pub seat: [f64; 2],
    /// Its people in 1490.
    pub pop: u32,
    /// Building capacity, 1 to 12.
    pub slots: u32,
    /// Historical fortifications of its seat in 1490: 0 none, 1 town walls (earthen, palisade or simple masonry),
    /// 2 stone walls (full masonry circuit with towers), 3 a citadel.
    pub walls: u32,
    /// Evidence or regional rule attesting `walls` in 1490.
    #[serde(rename = "wallsSource")]
    pub walls_source: String,
    /// Its harbor, [lon, lat], if it has one on the sea.
    pub port: Option<[f64; 2]>,
    #[serde(default)]
    pub resources: Vec<Richness>,
    #[serde(default)]
    pub landmarks: Vec<Landmark>,
}

/// A province as it was on 1 January 1490: its holder's grouping of counties, which the holder can redraw in the
/// game. The same id as on the map, where it's a region.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Province {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    pub id: String,
    pub name: String,
    /// Who held it in 1490; null where no state did.
    pub holder: Option<String>,
    /// The county that leads the province.
    pub capital: String,
    pub counties: Vec<County>,
}

/// A nation's banner: its arms spread over a flag 3 wide by 2 high, as the age's banners of arms were, blazoned as
/// heraldry is and drawn by `npm run flags:build` into godot/ui/flags/<nation>.png: a field, divided or not; ordinaries
/// across it; charges on it (heraldic figures from data/flags/charges.json or drawn in data/flags/drawn/); or arms
/// marshalled from other arms (`parts`), with an inescutcheon over all. The sim never reads it.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arms {
    /// A tincture (or, argent, gules, azure, vert, sable, purpure, tenne, sanguine), a fur (ermine) or #rrggbb;
    /// omitted when `parts` cover the whole field.
    pub field: Option<String>,
    pub division: Option<Division>,
    /// Bands drawn over the field in order: crosses, bends, a chief, a bordure...
    #[serde(default)]
    pub ordinaries: Vec<Ordinary>,
    /// Figures drawn last, over the ordinaries.
    #[serde(default)]
    pub charges: Vec<Charge>,
    /// The field split between other arms: per pale (two or three, side by side), per fess (two, one over the
    /// other) or quarterly (four, read across then down).
    pub parts: Option<Parts>,
    /// A small shield of other arms in the middle, over all.
    pub inescutcheon: Option<Box<Arms>>,
    /// Where these arms or this banner are attested (an armorial, a portolan chart, seals, coins); or "devised:" and
    /// what they were devised from, where no banner of the time is known. Required on a nation's flag.
    pub source: Option<String>,
}

/// The field divided in two tinctures (the field's and this one), or into `count` pieces alternating them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Division {
    pub kind: DivisionKind,
    pub tincture: String,
    pub count: Option<u32>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum DivisionKind {
    PerPale,
    PerFess,
    PerBend,
    PerBendSinister,
    PerSaltire,
    PerChevron,
    Quarterly,
    Gyronny,
    Barry,
    Paly,
    Bendy,
    BendySinister,
    Chequy,
    Lozengy,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ordinary {
    pub kind: OrdinaryKind,
    pub tincture: String,
    /// The band's edge: plain (the default), indented, embattled or wavy; or drawn as linked chains (Navarre's).
    pub line: Option<Line>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum OrdinaryKind {
    Cross,
    /// A cross whose arms stop short of the edges (the Confederates' white cross).
    CrossCouped,
    /// A cross set toward the hoist, as on the Danish banner.
    NordicCross,
    Saltire,
    Pale,
    Fess,
    Bend,
    BendSinister,
    Chevron,
    Chief,
    Base,
    Bordure,
    Orle,
    /// A double orle set with fleurs-de-lis, Scotland's.
    Tressure,
    Canton,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Line {
    Plain,
    Indented,
    Embattled,
    Wavy,
    Chain,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Charge {
    /// A figure's id in data/flags/charges.json or data/flags/drawn/.
    pub charge: String,
    /// A tincture, #rrggbb, or "proper" (the figure's own colors).
    pub tincture: String,
    /// How many (1 if omitted).
    pub count: Option<u32>,
    /// How several are set: "2-1", "1-2", "2-2", "3-2-1", "2-1-2" (rows, top first), "in-fess", "in-pale",
    /// "in-bend", "in-saltire" (two crossed), "in-cross", "in-orle" or "semé" (strewn over the field).
    pub arrangement: Option<String>,
    /// Where: center (the default), chief, base, hoist, fly, canton (the upper hoist corner), or bordure (spaced
    /// around the bordure).
    pub at: Option<Place>,
    /// Its size against the space it's set in, 1 by default.
    pub size: Option<f32>,
    /// Facing the fly instead of the hoist.
    #[serde(default)]
    pub turned: bool,
    /// Turned clockwise by this many degrees (45 and -45 set two figures in saltire, as keys or a sword and key).
    pub angle: Option<i32>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    Center,
    Chief,
    Base,
    Hoist,
    Fly,
    Canton,
    Bordure,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Parts {
    pub kind: PartsKind,
    pub arms: Vec<Arms>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum PartsKind {
    PerPale,
    PerFess,
    Quarterly,
}

/// religions.json: the faiths the nations of 1490 held.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Religion {
    pub id: String,
    pub name: String,
    /// Christian, Muslim, Buddhist...
    pub group: String,
    /// Its symbol: a game-icons.net name.
    pub icon: String,
    /// Lowercase #rrggbb.
    pub color: String,
}

/// cultures.json: the peoples nations were of.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Culture {
    pub id: String,
    pub name: String,
    /// Iberian, Oghuz, Bantu...
    pub group: String,
}

/// How a nation was ruled in 1490, and what it called itself.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Government {
    pub form: GovernmentForm,
    /// Sultanate, Grand Duchy, Most Serene Republic, Prince-Bishopric...
    pub title: String,
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum GovernmentForm {
    Monarchy,
    Republic,
    Theocracy,
    /// A horde or confederation of tribes and clans.
    Tribal,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nation {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    pub id: String,
    pub name: String,
    /// Lowercase #rrggbb.
    pub color: String,
    pub flag: Arms,
    pub government: Government,
    /// Its ruling house in 1490 (Osman, Trastámara, Habsburg); none for most republics, or where it isn't known.
    pub house: Option<String>,
    /// Its state religion's id (religions.json).
    pub religion: String,
    /// Its people's culture's id (cultures.json).
    pub culture: String,
    /// The county of its capital in 1490.
    pub capital: String,
    /// The nation it was subject to in 1490: a vassal, a tributary that was truly subject (Wallachia to the
    /// Ottomans), a member of the Holy Roman Empire, a daimyo of the shogunate.
    pub overlord: Option<String>,
    /// A major country a player may choose; never a subject.
    #[serde(default)]
    pub playable: bool,
}

/// knowledge.json: what each nation knew of the world on 1 January 1490, by sphere (the sim's fog of war). Each
/// nation belongs to a sphere, and each sphere names the regions it knew in 1490; the sim also gives every nation its
/// own counties and those within `linkDepth` links of them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Knowledge {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    pub note: String,
    /// Counties within this many links of its own a nation also knows at the start.
    pub link_depth: u32,
    /// The spheres of 1490, in order.
    pub spheres: Vec<Sphere>,
    /// Each nation's sphere, by nation id; every nation must be named.
    pub nations: BTreeMap<String, String>,
}

/// A sphere of 1490: a named world of knowledge, such as Christendom or the Indian Ocean.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Sphere {
    pub id: String,
    pub name: String,
    /// What the sphere knew in 1490.
    pub note: String,
    /// The sources attesting the sphere's reach.
    pub source: String,
    /// The regions the sphere knows; a region is some nations' counties, some provinces' and some named counties.
    #[serde(default)]
    pub regions: Vec<Region>,
}

/// A region a sphere knows: some nations (their 1490 counties) and some counties by name.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Region {
    pub name: String,
    /// The nations of this region, whose 1490 counties the sphere knows.
    #[serde(default)]
    pub nations: Vec<String>,
    /// Counties the sphere knows beyond what the nations hold (islands, coasts).
    #[serde(default)]
    pub counties: Vec<String>,
    /// Where this region's reach is attested.
    pub source: Option<String>,
}
