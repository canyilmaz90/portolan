//! The content files as people and agents write them (`data/content/`), with their defaults. Unknown keys are
//! errors, so a typo is caught, not ignored. `portolan-content schemas` writes JSON Schemas from these types for
//! editors (`data/schemas/`).
//!
//!   rules.json, resources.json, buildings.json   one file each
//!   nations/<id>.json                            one nation per file
//!   provinces/<continent>/<id>.json              one province of 1483 (its holder, counties, towns, landmarks) per file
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
    /// Food a town eats each month, per building slot (its size).
    pub food_per_slot: u32,
    /// Share of the cost returned when a construction is cancelled, in percent.
    pub cancel_refund_pct: u32,
    /// Whether towns start with what such a place had built, or with nothing.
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
    /// Percent of its manpower each nation has under arms on 1 January 1483, as far as half its tax pays for them.
    pub starting_army_pct: i64,
    /// How far an army marches in a day on open ground, in km.
    pub march_km_per_day: u32,
    /// Days to cross a strait.
    pub strait_days: u32,
    /// Days to take a county by siege, before its rank and ground make it longer.
    pub siege_days: u32,
    /// Years after a peace before the same nations may fight again.
    pub truce_years: u32,
    /// How a town's people change each month, in basis points: growth at peace and fed, plus more for each building;
    /// losses under siege, under occupation and in hunger.
    pub town_growth_bp: i64,
    pub building_growth_bp: i64,
    pub siege_loss_bp: i64,
    pub occupation_loss_bp: i64,
    pub hunger_loss_bp: i64,
    /// A town gains a building slot for each this many people it grows beyond its size in 1483, up to `maxNewSlots`.
    pub pop_per_slot: u32,
    pub max_new_slots: u32,
    /// A walled town's garrison at full strength: men for each level of its walls, plus basis points of its people.
    pub garrison_per_wall: u32,
    pub garrison_pop_bp: i64,
    /// Percent each level of a county seat's walls adds to the days of its siege.
    pub wall_siege_pct: u32,
    /// Months of its towns' food a nation keeps in stock; needs beyond that sell at a quarter of their value.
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

/// Where a building may go: any town; its county's capital, one per county; its province's capital, one per province.
#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    #[default]
    Town,
    County,
    Province,
}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Capital {
    Nation,
    Province,
    County,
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
    /// Earned monthly for each 10,000 people of its town.
    #[serde(default)]
    pub income: i64,
    /// Monthly output: perRichness times the town's richness in that resource, which it must have.
    pub produces: Option<Produces>,
    /// Raises its town's output of these resources by this percentage; the town must have one of them.
    pub boosts: Option<Boosts>,
    /// Raises the tax of every town in its county or province (by its scope) by this percentage.
    #[serde(default)]
    pub tax_pct: u32,
    /// Raises the manpower of every town in its county or province (by its scope) by this percentage.
    #[serde(default)]
    pub manpower_pct: u32,
    /// The level of walls it gives its town, 1 to 3; walls take no slot.
    #[serde(default)]
    pub fort: u32,
    /// A building its town must have first.
    pub needs: Option<String>,
    /// Which towns have it when the game starts: those of `pop` people or more that lead their nation, province or
    /// county (if `capital` says), and, for a producer, whose resource is at least `richness`. A town takes such
    /// buildings by `rank`, lowest first and one per rank, until half its slots are built (rounded up, always leaving
    /// one free). Walls go by `pop` or `capital`, either, and a town takes the strongest that fits.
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
    /// A building the training town must have.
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

/// armies.json: what each nation had under arms on 1 January 1483, and the mix of regiments it keeps.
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
    /// Regiments of each unit at its capital on 1 January 1483; without them, its manpower and tax decide.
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

/// A place in a county: a city, town or village with the land around it. Its people pay tax and its land holds
/// resources.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Town {
    pub id: String,
    /// Its name today (İzmir, not Smyrna).
    pub name: String,
    pub lon_lat: [f64; 2],
    /// The people of the place and its land.
    pub pop: u32,
    /// Building capacity, 1 to 12.
    pub slots: u32,
    /// On the sea, with a harbor's worth of coast.
    #[serde(default)]
    pub port: bool,
    #[serde(default)]
    pub resources: Vec<Richness>,
    /// What it was or is known for: "Smyrna, the Aegean's great port".
    pub note: Option<String>,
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

/// What nations hold: a county is conquered on its own, and belongs to one of its holder's provinces. The same id as
/// on the map, where it's a subregion.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct County {
    pub id: String,
    pub name: String,
    pub terrain: Terrain,
    /// The town that leads it.
    pub capital: String,
    /// 1 to 10.
    pub towns: Vec<Town>,
    #[serde(default)]
    pub landmarks: Vec<Landmark>,
    /// Who lived there, where no state held it in 1483: "Haudenosaunee", "Sámi".
    pub people: Option<String>,
}

/// A province as it was on 1 January 1483: its holder's grouping of counties, which the holder can redraw in the
/// game. The same id as on the map, where it's a region.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Province {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    pub id: String,
    pub name: String,
    /// Who held it in 1483; null where no state did.
    pub holder: Option<String>,
    /// The town that leads the province; it leads its county too.
    pub capital: String,
    pub counties: Vec<County>,
}

/// A nation's banner, 3 wide by 2 high: a picture of the real one (`image`, "flags/<nation>.png"), or drawn as
/// heraldry is: a field, parted in two colors or not; an ordinary, a band across it (a cross, a fess...); and a
/// charge in the middle, a game-icons.net icon.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Flag {
    pub field: String,
    pub image: Option<String>,
    /// The field's second color, and where: the right half (pale), the lower half (fess), below the diagonal (bend),
    /// or the second and third quarters (quarterly).
    pub parted: Option<Band>,
    /// cross, saltire, pale, fess, bend, chevron, chief or bordure.
    pub ordinary: Option<Band>,
    pub charge: Option<Charge>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Band {
    pub kind: String,
    pub color: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Charge {
    pub icon: String,
    pub color: String,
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
    pub flag: Option<Flag>,
    /// The county of its capital in 1483; the county's capital town is the nation's.
    pub capital: String,
    /// The nation it was subject to in 1483: a vassal, a tributary that was truly subject (Wallachia to the
    /// Ottomans), a member of the Holy Roman Empire, a daimyo of the shogunate.
    pub overlord: Option<String>,
    /// A major country a player may choose; never a subject.
    #[serde(default)]
    pub playable: bool,
}
