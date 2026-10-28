//! The content files as people and agents write them (`data/content/`), with their defaults. Unknown keys are
//! errors, so a typo is caught, not ignored. `portolan-content schemas` writes JSON Schemas from these types for
//! editors (`data/schemas/`).
//!
//!   rules.json, resources.json, buildings.json   one file each
//!   nations/<id>.json                            one nation per file
//!   provinces/<continent>/<id>.json              one province of 1483 (its holder, counties, towns, landmarks) per file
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
    pub starting_treasury: i64,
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
    /// Earned monthly.
    #[serde(default)]
    pub income: i64,
    /// Monthly output: perRichness times the town's richness in that resource, which it must have.
    pub produces: Option<Produces>,
    /// Raises its town's output of these resources by this percentage; the town must have one of them.
    pub boosts: Option<Boosts>,
    /// Raises the tax of every town in its county or province (by its scope) by this percentage.
    #[serde(default)]
    pub tax_pct: u32,
    /// Which towns have it when the game starts: those of `pop` people or more, or that lead their province or county
    /// (`capital`), and, for a producer, whose resource is at least `richness`. A town takes such buildings by
    /// `rank`, lowest first and one per rank, until half its slots are built (rounded up, always leaving one free).
    pub start: Option<Start>,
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
