//! Content: the world of 1 January 1490 and the rules, compiled at build time from `data/content/` (crates/content)
//! into one file the sim loads without validating. Never saved; state refers to it by id.
//!
//! Nations hold counties, the smallest piece of the world: each has its seat, its people, who pay tax, and its land's
//! resources. A nation groups its counties into provinces, which it can reorganize in the game; content gives the
//! provinces as they were in 1490. Each list is sorted by its string id, and an entity's id is its index in that list.
//!
//! Money is in hundredths and coordinates in millionths of a degree: content holds no floats, so nothing the sim
//! computes from it depends on floating point.

use serde::{Deserialize, Serialize};

use crate::hash;
use crate::ids::{BuildingId, CountyId, LandmarkId, NationId, ProvinceId, ResourceId, UnitId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    pub rules: Rules,
    pub resources: Vec<Resource>,
    pub buildings: Vec<Building>,
    pub units: Vec<Unit>,
    pub nations: Vec<Nation>,
    pub provinces: Vec<Province>,
    pub counties: Vec<County>,
    pub landmarks: Vec<Landmark>,
    /// The nations' faiths and peoples (for the panels; no rule reads them yet).
    pub religions: Vec<Religion>,
    pub cultures: Vec<Culture>,
    /// Worked out at load, never stored: for each county, the buildings its land allows (its harbor, its resources,
    /// the age), whatever is built there; a province's building also needs the province's capital (counties.rs).
    #[serde(skip)]
    pub buildable: Vec<Vec<BuildingId>>,
    /// What each nation knew of the world on 1 January 1490 (knowledge.rs).
    pub knowledge: Knowledge,
}

/// The game starts on 1 January 1490, in the renaissance: gunpowder, printing, the ocean-going ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Era {
    Renaissance,
    EarlyModern,
    Industrial,
    Modern,
    Information,
    Future,
    Stellar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceKind {
    /// People and construction use it up: food, timber, stone, iron.
    Need,
    /// Minted straight into the treasury: gold, silver.
    Coin,
    /// A regional good that's sold or traded: cotton, silk, spices.
    Trade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// Months of its tax each nation starts with.
    pub starting_treasury_months: i64,
    /// Needs every nation starts with.
    pub starting_stock: Vec<(ResourceId, u32)>,
    /// Monthly tax per 1000 people.
    pub tax_per_1000_pop: i64,
    /// Food a county eats each month, per building slot (its size).
    pub food_per_slot: u32,
    /// Percent of the cost returned when a construction is cancelled.
    pub cancel_refund_pct: u32,
    /// Whether counties start with what such a place had built, or with nothing.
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
    /// A county gains a building slot for each this many people it grows beyond its size in 1490, up to
    /// `max_new_slots`.
    pub pop_per_slot: u32,
    pub max_new_slots: u32,
    /// A walled county's garrison at full strength: men for each level of its walls, plus basis points of its people.
    pub garrison_per_wall: u32,
    pub garrison_pop_bp: i64,
    /// Percent each level of a county's walls adds to the days of its siege.
    pub wall_siege_pct: u32,
    /// Months of its counties' food a nation keeps in stock; needs beyond that many months of food sell at a quarter of
    /// their value.
    pub stock_months: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub kind: ResourceKind,
    /// A need that feeds people.
    pub food: bool,
    /// The first era it's of any use.
    pub era: Era,
    /// What a unit is worth, in hundredths.
    pub value: i64,
    /// Its symbol: a game-icons.net name.
    pub icon: String,
}

/// Where a building may go: any county, one of each per county; or its province's capital county, one per province.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingScope {
    County,
    Province,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub scope: BuildingScope,
    /// Only in a county with a harbor.
    pub port: bool,
    pub era: Era,
    pub cost: i64,
    /// Needs the construction uses up, besides money.
    pub materials: Vec<(ResourceId, u32)>,
    pub build_days: u32,
    /// Paid monthly.
    pub upkeep: i64,
    /// Earned monthly for each 10,000 people of its county.
    pub income: i64,
    /// Monthly output per point of the county's richness in that resource.
    pub produces: Option<(ResourceId, u32)>,
    /// Raises its county's output of these resources by `pct` percent.
    pub boosts: Option<Boost>,
    /// Raises the tax of its county, or of every county in its province (by its scope), by this percentage.
    pub tax_pct: u32,
    /// Raises the manpower of its county, or of every county in its province (by its scope), by this percentage.
    pub manpower_pct: u32,
    /// The level of walls it gives its county (1 to 3); walls take no slot.
    pub fort: u32,
    /// A building its county must have first.
    pub needs: Option<BuildingId>,
    /// Which counties have it when the game starts.
    pub start: Option<StartRule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Boost {
    pub resources: Vec<ResourceId>,
    pub pct: u32,
}

/// Counties of `pop` people or more that lead their nation or province (if `capital` says), and, for a producer,
/// whose resource is at least `richness`, take such buildings by `rank`, lowest first and one per rank, until half
/// their slots are built. Walls come from each county's `walls` level instead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartRule {
    pub rank: u32,
    pub pop: u32,
    pub capital: Option<Capital>,
    pub richness: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Capital {
    Nation,
    Province,
}

/// A kind of regiment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub id: String,
    pub name: String,
    pub arm: Arm,
    pub icon: String,
    /// What training a regiment costs, and its monthly upkeep (hundredths).
    pub cost: i64,
    pub upkeep: i64,
    pub train_days: u32,
    /// Harm from afar, harm at close quarters, and how well its men stand harm, 0 to 5.
    pub fire: u32,
    pub shock: u32,
    pub defence: u32,
    /// How much it shortens a siege, 0 to 5.
    pub siege: u32,
    /// Its marching speed, in percent of a day's march.
    pub speed_pct: u32,
    /// Blunts horse charging it.
    pub anti_horse: bool,
    /// A building the training county must have.
    pub building: Option<BuildingId>,
    pub materials: Vec<(ResourceId, u32)>,
    /// What some nations call it.
    pub local_names: Vec<(NationId, String)>,
}

impl Unit {
    /// Its name for `nation`.
    pub fn name_for(&self, nation: NationId) -> &str {
        self.local_names.iter().find(|(n, _)| *n == nation).map_or(&self.name, |(_, name)| name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arm {
    Foot,
    Horse,
    Guns,
}

/// A color as red, green and blue.
pub type Rgb = [u8; 3];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nation {
    pub id: String,
    pub name: String,
    pub color: Rgb,
    /// The county of its capital in 1490.
    pub capital: CountyId,
    /// The nation it was subject to in 1490: a vassal, a tributary that was truly subject, a member of the Holy Roman
    /// Empire.
    pub overlord: Option<NationId>,
    /// A major country a player may choose; never a subject.
    pub playable: bool,
    /// How it was ruled in 1490 (monarchy, republic, theocracy or tribal), its title and its ruling house.
    pub government: GovernmentForm,
    pub title: String,
    pub house: Option<String>,
    /// Indices into `Content::religions` and `Content::cultures`.
    pub religion: u16,
    pub culture: u16,
    /// The share of each unit it keeps, in percent, by unit id.
    pub template: Vec<u32>,
    /// Regiments of each unit at its capital on 1 January 1490, by unit id; without them its manpower and tax decide.
    pub forces: Option<Vec<u32>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GovernmentForm {
    Monarchy,
    Republic,
    Theocracy,
    Tribal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Religion {
    pub id: String,
    pub name: String,
    pub group: String,
    pub icon: String,
    pub color: Rgb,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Culture {
    pub id: String,
    pub name: String,
    pub group: String,
}

/// A province as it was on 1 January 1490.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Province {
    pub id: String,
    pub name: String,
    /// Who held it in 1490; `None` where no state did.
    pub holder: Option<NationId>,
    /// The county that led it.
    pub capital: CountyId,
    /// In content order.
    pub counties: Vec<CountyId>,
}

/// The smallest piece of the world: conquered on its own, with its people, resources and (in the state) buildings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct County {
    pub id: String,
    /// Its seat's name today (İzmir, not Smyrna).
    pub name: String,
    /// The province it was in in 1490.
    pub province: ProvinceId,
    pub terrain: Terrain,
    /// Where its seat stands: longitude and latitude in millionths of a degree.
    pub seat: [i32; 2],
    /// Its harbor, if it has one on the sea.
    pub port: Option<[i32; 2]>,
    /// Its people in 1490.
    pub pop: u32,
    /// Building capacity in 1490.
    pub slots: u32,
    /// Historical walls of its seat in 1490, 0 to 3.
    pub walls: u32,
    /// Each resource with its richness, 1 to 5, the richest first.
    pub resources: Vec<(ResourceId, u32)>,
    pub landmarks: Vec<LandmarkId>,
    /// Who lived there, where no state held it.
    pub people: Option<String>,
    /// The counties an army can march to from here, in id order.
    pub links: Vec<Link>,
}

impl County {
    /// Its richness in a resource, 0 if it has none.
    pub fn richness(&self, resource: ResourceId) -> u32 {
        self.resources.iter().find(|&&(r, _)| r == resource).map_or(0, |&(_, n)| n)
    }

    pub fn has(&self, resource: ResourceId) -> bool {
        self.richness(resource) > 0
    }
}

/// A way from one county to another: across their border, or over a strait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub to: CountyId,
    /// Between the two counties' middles.
    pub km: u32,
    pub strait: bool,
}

/// A named place worth seeing: Hagia Sophia, Mount Ararat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Landmark {
    pub id: String,
    pub name: String,
    pub county: CountyId,
    pub built: bool,
    pub lon_lat: [i32; 2],
    pub note: Option<String>,
}

/// What each nation knew on 1 January 1490, by sphere (knowledge.rs). The sim has no sea zones yet (seas are M9), so
/// knowledge is of counties only; a second bitset over sea zones joins it when they exist.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Knowledge {
    /// Counties within this many links of a nation's own that it also knows at the start.
    pub link_depth: u32,
    /// The spheres of 1490, in the content's order.
    pub spheres: Vec<Sphere>,
    /// Each nation's sphere, as an index into `spheres`.
    pub nation_sphere: Vec<u16>,
    /// Each sphere's counties known in 1490 (from its regions), sorted and deduplicated.
    pub sphere_counties: Vec<Vec<CountyId>>,
}

/// A sphere of 1490: a named world of knowledge, such as Christendom or the Indian Ocean.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sphere {
    pub id: String,
    pub name: String,
    pub note: String,
    pub source: String,
}

/// What a content file holds: a header, then the content in postcard.
const MAGIC: &[u8; 4] = b"PCN1";

#[derive(Debug)]
pub struct ContentError(pub String);

impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "content: {}", self.0)
    }
}

impl std::error::Error for ContentError {}

/// Content as the sim uses it: the compiled content and the hash a save checks it by.
pub struct World {
    pub content: Content,
    /// The hash of the content file's bytes: a save loads only with the content it was made with.
    pub hash: u64,
}

impl Content {
    /// The content file's bytes (crates/content writes them).
    pub fn to_bytes(&self) -> Vec<u8> {
        postcard::to_extend(self, MAGIC.to_vec()).expect("content always serializes")
    }

    pub fn load(bytes: &[u8]) -> Result<World, ContentError> {
        let body =
            bytes.strip_prefix(MAGIC).ok_or_else(|| ContentError("not a content file of this version".into()))?;
        let mut content: Content = postcard::from_bytes(body).map_err(|e| ContentError(e.to_string()))?;
        content.buildable = (0..content.counties.len()).map(|c| content.buildable_in(CountyId::new(c))).collect();
        Ok(World { content, hash: hash::fnv1a(bytes) })
    }

    fn buildable_in(&self, county: CountyId) -> Vec<BuildingId> {
        let c = &self.counties[county.index()];
        BuildingId::all(self.buildings.len())
            .filter(|b| {
                let b = &self.buildings[b.index()];
                (!b.port || c.port.is_some())
                    && b.era <= crate::counties::ERA
                    && b.produces.is_none_or(|(r, _)| self.resources[r.index()].era <= crate::counties::ERA && c.has(r))
                    && b.boosts.as_ref().is_none_or(|boost| boost.resources.iter().any(|&r| c.has(r)))
            })
            .collect()
    }

    pub fn nation(&self, id: &str) -> Option<NationId> {
        find(&self.nations, id, |n| &n.id).map(NationId::new)
    }

    pub fn province(&self, id: &str) -> Option<ProvinceId> {
        find(&self.provinces, id, |p| &p.id).map(ProvinceId::new)
    }

    pub fn county(&self, id: &str) -> Option<CountyId> {
        find(&self.counties, id, |c| &c.id).map(CountyId::new)
    }

    pub fn resource(&self, id: &str) -> Option<ResourceId> {
        find(&self.resources, id, |r| &r.id).map(ResourceId::new)
    }

    pub fn unit(&self, id: &str) -> Option<UnitId> {
        find(&self.units, id, |u| &u.id).map(UnitId::new)
    }

    pub fn building(&self, id: &str) -> Option<BuildingId> {
        find(&self.buildings, id, |b| &b.id).map(BuildingId::new)
    }
}

/// An entity's index by its id, in a list sorted by id.
fn find<T>(items: &[T], id: &str, key: impl Fn(&T) -> &String) -> Option<usize> {
    items.binary_search_by(|x| key(x).as_str().cmp(id)).ok()
}
