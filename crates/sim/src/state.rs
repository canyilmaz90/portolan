//! The state: everything that changes in a game, and what a save holds. Integers and names only, in vectors indexed
//! by id (or sorted by id), so it is always walked in id order and serializes the same way every time.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::economy;
use crate::event::Event;
use crate::hash;
use crate::ids::{ArmyId, BuildingId, CountyId, NationId, ProvinceId, UnitId, WarId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub seed: u64,
    /// Days since 1 January 1490 (calendar.rs).
    pub day: u32,
    pub nations: Vec<NationState>,
    /// The provinces of 1490, then those made in the game; a province left with no county is gone (`None`).
    pub provinces: Vec<Option<ProvinceState>>,
    pub counties: Vec<CountyState>,
    /// Every army in the field, by id.
    pub armies: Vec<Army>,
    pub next_army: u32,
    /// Every war being fought, by id.
    pub wars: Vec<War>,
    pub next_war: u32,
    /// Pairs of allied nations, the lower id first, in order.
    pub alliances: Vec<(NationId, NationId)>,
    /// Military access, as (host, guest) realm heads in order: the guest's armies may cross the host's realm.
    pub access: Vec<(NationId, NationId)>,
    /// Fabricated claims, in order (claims.rs).
    pub claims: Vec<crate::claims::Claim>,
    /// How angry realms are at others for their conquests, by (of, at).
    pub anger: Vec<crate::claims::Anger>,
    /// Pairs of nations that made peace and may not fight again before `until`, the lower id first.
    pub truces: Vec<Truce>,
    /// Battles being fought, by county.
    pub battles: Vec<Battle>,
    /// What each nation knows of the world's counties, in nation order (knowledge.rs). Knowledge only grows.
    pub knowledge: Vec<Knowledge>,
}

/// What a nation knows of the world: one bit per county in county-id order, and a version that goes up whenever the
/// nation learns a new county (so the map can redraw only on change).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Knowledge {
    /// One bit per county: bit `c` set means the nation knows county `c`.
    pub bits: Vec<u64>,
    /// Bumped each time a new county is learned.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NationState {
    /// Hundredths; may go negative (debt).
    pub treasury: i64,
    /// The nation it's subject to; `None` if it answers to no one.
    pub overlord: Option<NationId>,
    /// Men it can call up now.
    pub manpower: i64,
    /// How tired of war its people are, in basis points: 0 at peace, rising with war, losses and occupation.
    pub exhaustion: i64,
    /// Its needs in store (food, timber, stone, iron...), by resource id; other resources are always 0.
    pub stock: Vec<i64>,
    /// The food its counties lacked last month: while above 0, they go hungry.
    pub hunger: i64,
    /// Its last month in money, and the most men it could call up then (economy.rs); at the start, its first month's.
    pub budget: economy::Budget,
    pub manpower_cap: i64,
    /// The claim its clerks are working on.
    pub fabricating: Option<crate::claims::Fabrication>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Training {
    pub unit: UnitId,
    pub count: u32,
    pub done: u32,
}

/// A building under way, done on day `done`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Construction {
    pub building: BuildingId,
    pub done: u32,
}

/// A holder's grouping of its counties, which it draws as it likes; its counties are those whose `province` is its
/// id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvinceState {
    pub holder: Option<NationId>,
    pub name: String,
    /// The county that leads the province.
    pub capital: CountyId,
}

/// A county as it stands: who holds it and in which province, who occupies or besieges it, its people, what's built
/// there and being built, the regiments it trains and the men holding its walls (counties.rs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountyState {
    pub holder: Option<NationId>,
    pub province: ProvinceId,
    /// The enemy of its holder whose armies took it, until a peace or its holder's side takes it back.
    pub occupier: Option<NationId>,
    pub siege: Option<Siege>,
    pub pop: u32,
    /// In the order they were built.
    pub buildings: Vec<BuildingId>,
    pub construction: Option<Construction>,
    /// Regiments being trained, done on day `done`.
    pub training: Option<Training>,
    pub garrison: u32,
}

/// A siege under way: by whom, and the days it has lasted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Siege {
    pub by: NationId,
    pub days: u32,
}

/// Regiments under one command, standing in a county or marching along a path of counties.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Army {
    pub id: ArmyId,
    pub owner: NationId,
    pub county: CountyId,
    /// Its regiments of each unit, by unit id.
    pub units: Vec<u32>,
    /// Its men now, at most its regiments at full strength, spread over them in proportion.
    pub men: u32,
    /// Its will to fight, in basis points: an army breaks at 0.
    pub morale: i64,
    /// The counties still to march through, the next first.
    pub path: Vec<CountyId>,
    /// Days marched toward the next county.
    pub marched: u32,
}

impl Army {
    pub fn regiments(&self) -> u32 {
        self.units.iter().sum()
    }
}

/// Two sides, each led by its first nation; every member's subjects are in it too, and the defenders' allies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    pub id: WarId,
    pub attackers: Vec<NationId>,
    pub defenders: Vec<NationId>,
    /// The day it was declared.
    pub start: u32,
    /// The county claimed that it was declared for; `None` if it was declared with no claim.
    pub claim: Option<CountyId>,
    /// Men each side has lost in battle: the attackers', the defenders'.
    pub losses: [i64; 2],
}

/// A battle lasting days in one county, between two sides of a war, until one side breaks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battle {
    pub county: CountyId,
    pub war: WarId,
    pub start: u32,
    /// Men lost so far: the war's attackers', the defenders'.
    pub losses: [i64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Truce {
    pub a: NationId,
    pub b: NationId,
    /// The first day they may fight again.
    pub until: u32,
}

/// Which side of a war a nation is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Attackers,
    Defenders,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Attackers => Side::Defenders,
            Side::Defenders => Side::Attackers,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

impl War {
    pub fn side(&self, side: Side) -> &[NationId] {
        match side {
            Side::Attackers => &self.attackers,
            Side::Defenders => &self.defenders,
        }
    }

    pub fn side_of(&self, nation: NationId) -> Option<Side> {
        if self.attackers.contains(&nation) {
            Some(Side::Attackers)
        } else if self.defenders.contains(&nation) {
            Some(Side::Defenders)
        } else {
            None
        }
    }

    pub fn leader(&self, side: Side) -> NationId {
        self.side(side)[0]
    }
}

impl State {
    /// The world as it stood on 1 January 1490: each nation with a year's tax in its treasury, an army at its capital
    /// as big as its manpower and half its tax allow, and the rest of its manpower to call up.
    pub fn start(content: &Content, seed: u64) -> Self {
        let rules = &content.rules;
        let provinces = content
            .provinces
            .iter()
            .map(|p| Some(ProvinceState { holder: p.holder, name: p.name.clone(), capital: p.capital }))
            .collect();
        let counties = content
            .counties
            .iter()
            .map(|c| CountyState {
                holder: content.provinces[c.province.index()].holder,
                province: c.province,
                occupier: None,
                siege: None,
                pop: c.pop,
                buildings: Vec::new(),
                construction: None,
                training: None,
                garrison: 0,
            })
            .collect();
        let mut stock = vec![0i64; content.resources.len()];
        for &(r, n) in &rules.starting_stock {
            stock[r.index()] = n as i64;
        }
        let nations = content
            .nations
            .iter()
            .map(|n| NationState {
                treasury: 0,
                overlord: n.overlord,
                manpower: 0,
                exhaustion: 0,
                stock: stock.clone(),
                hunger: 0,
                budget: economy::Budget::default(),
                manpower_cap: 0,
                fabricating: None,
            })
            .collect();
        let mut state = Self {
            seed,
            day: 0,
            nations,
            provinces,
            counties,
            armies: Vec::new(),
            next_army: 0,
            wars: Vec::new(),
            next_war: 0,
            alliances: Vec::new(),
            access: Vec::new(),
            claims: Vec::new(),
            anger: Vec::new(),
            truces: Vec::new(),
            battles: Vec::new(),
            knowledge: Vec::new(),
        };
        state.knowledge = crate::knowledge::start(content, &state);
        crate::counties::start(content, &mut state);
        let ledgers = economy::ledgers(content, &state);
        for (i, nation) in content.nations.iter().enumerate() {
            let tax = ledgers[i].budget.tax;
            let manpower = ledgers[i].manpower_cap;
            let n = &mut state.nations[i];
            n.budget = ledgers[i].budget;
            n.manpower_cap = manpower;
            n.treasury = tax * rules.starting_treasury_months;
            // Its forces of 1490 where content gives them; else as many as its manpower and half its tax allow, in
            // its template's mix.
            let units = nation.forces.clone().unwrap_or_else(|| {
                let upkeep = crate::military::template_upkeep(content, &nation.template).max(1);
                let afford = tax / 2 / upkeep;
                let regiments = (manpower * rules.starting_army_pct / 100 / rules.regiment_men as i64).min(afford);
                crate::military::by_template(&nation.template, regiments.max(0) as u32)
            });
            let regiments: u32 = units.iter().sum();
            let men = regiments * rules.regiment_men;
            n.manpower = (manpower - men as i64).max(0);
            if regiments > 0 && state.counties[nation.capital.index()].holder == Some(NationId::new(i)) {
                state.add_army(NationId::new(i), nation.capital, units, men);
            }
        }
        state
    }

    /// The hash of the whole state: equal hashes mean the same game (golden tests, desync checks).
    pub fn hash(&self) -> u64 {
        hash::fnv1a(&postcard::to_allocvec(self).expect("state always serializes"))
    }

    /// A province that exists now.
    pub fn province(&self, id: ProvinceId) -> Option<&ProvinceState> {
        self.provinces.get(id.index())?.as_ref()
    }

    /// A province's counties now, in id order.
    pub fn counties_of(&self, province: ProvinceId) -> impl Iterator<Item = CountyId> + '_ {
        CountyId::all(self.counties.len()).filter(move |c| self.counties[c.index()].province == province)
    }

    /// The counties a nation holds, in id order.
    pub fn holdings_of(&self, nation: NationId) -> impl Iterator<Item = CountyId> + '_ {
        CountyId::all(self.counties.len()).filter(move |c| self.counties[c.index()].holder == Some(nation))
    }

    /// The nation at the head of a realm: up the chain of overlords to one that answers to no one.
    pub fn realm_of(&self, nation: NationId) -> NationId {
        let mut head = nation;
        // Content forbids circles; the bound keeps a bad state from hanging the game.
        for _ in 0..16 {
            match self.nations[head.index()].overlord {
                Some(up) => head = up,
                None => break,
            }
        }
        head
    }

    /// A realm's members: its head first, then its subjects at any depth, in id order.
    pub fn realm_members(&self, head: NationId) -> Vec<NationId> {
        let mut members = vec![head];
        members.extend(NationId::all(self.nations.len()).filter(|&n| n != head && self.realm_of(n) == head));
        members
    }

    /// Who controls a county: its occupier, or else its holder.
    pub fn controller(&self, county: CountyId) -> Option<NationId> {
        let c = &self.counties[county.index()];
        c.occupier.or(c.holder)
    }

    pub fn army(&self, id: ArmyId) -> Option<&Army> {
        self.armies.binary_search_by_key(&id, |a| a.id).ok().map(|i| &self.armies[i])
    }

    pub fn army_mut(&mut self, id: ArmyId) -> Option<&mut Army> {
        self.armies.binary_search_by_key(&id, |a| a.id).ok().map(|i| &mut self.armies[i])
    }

    /// Puts a new army in the field; returns its id.
    pub fn add_army(&mut self, owner: NationId, county: CountyId, units: Vec<u32>, men: u32) -> ArmyId {
        let id = ArmyId(self.next_army);
        self.next_army += 1;
        self.armies.push(Army {
            id,
            owner,
            county,
            units,
            men,
            morale: crate::military::FULL_MORALE,
            path: Vec::new(),
            marched: 0,
        });
        id
    }

    pub fn war(&self, id: WarId) -> Option<&War> {
        self.wars.binary_search_by_key(&id, |w| w.id).ok().map(|i| &self.wars[i])
    }

    /// Whether two nations fight each other in some war.
    pub fn hostile(&self, a: NationId, b: NationId) -> bool {
        self.wars.iter().any(|w| matches!((w.side_of(a), w.side_of(b)), (Some(x), Some(y)) if x != y))
    }

    /// The war in which `a` fights `b`, the oldest if there are several.
    pub fn war_between(&self, a: NationId, b: NationId) -> Option<&War> {
        self.wars.iter().find(|w| matches!((w.side_of(a), w.side_of(b)), (Some(x), Some(y)) if x != y))
    }

    pub fn at_war(&self, nation: NationId) -> bool {
        self.wars.iter().any(|w| w.side_of(nation).is_some())
    }

    pub fn allied(&self, a: NationId, b: NationId) -> bool {
        self.alliances.binary_search(&pair(a, b)).is_ok()
    }

    /// Whether `host` lets `guest`'s armies cross its realm.
    pub fn grants_access(&self, host: NationId, guest: NationId) -> bool {
        self.access.binary_search(&(host, guest)).is_ok()
    }

    pub fn allies_of(&self, nation: NationId) -> impl Iterator<Item = NationId> + '_ {
        self.alliances.iter().filter_map(move |&(a, b)| match (a == nation, b == nation) {
            (true, _) => Some(b),
            (_, true) => Some(a),
            _ => None,
        })
    }

    /// The day a truce between two nations ends, if one holds today.
    pub fn truce(&self, a: NationId, b: NationId) -> Option<u32> {
        let (a, b) = pair(a, b);
        self.truces.iter().find(|t| t.a == a && t.b == b && t.until > self.day).map(|t| t.until)
    }

    /// The province a nation's new counties join: the one its capital county is in while it holds it, else that of
    /// its first county; `None` if it holds no land.
    pub fn home_province(&self, content: &Content, nation: NationId) -> Option<ProvinceId> {
        let capital = content.nations[nation.index()].capital;
        let county = if self.counties[capital.index()].holder == Some(nation) {
            capital
        } else {
            self.holdings_of(nation).next()?
        };
        Some(self.counties[county.index()].province)
    }

    /// Takes a county out of its province, which is gone if it was the last, or led by its first other county if
    /// this one led it. Returns the province it left.
    pub fn leave_province(&mut self, county: CountyId) -> ProvinceId {
        let from = self.counties[county.index()].province;
        let next = self.counties_of(from).find(|&c| c != county);
        match next {
            None => self.provinces[from.index()] = None,
            Some(next) => {
                let province = self.provinces[from.index()].as_mut().expect("a county's province exists");
                if province.capital == county {
                    province.capital = next;
                }
            }
        }
        from
    }

    /// Makes a province of one county, led by it; returns its id.
    pub fn new_province(&mut self, holder: Option<NationId>, name: String, county: CountyId) -> ProvinceId {
        let id = ProvinceId::new(self.provinces.len());
        self.provinces.push(Some(ProvinceState { holder, name, capital: county }));
        self.counties[county.index()].province = id;
        id
    }

    /// Hands a county to another nation. It joins the new holder's home province, or makes a province of its own
    /// if the new holder has no land. A peace hands counties over with `cede`, which keeps provinces together.
    pub fn transfer_county(&mut self, content: &Content, county: CountyId, to: NationId, events: &mut Vec<Event>) {
        let from = self.counties[county.index()].holder;
        if from == Some(to) {
            return;
        }
        let home = self.home_province(content, to);
        self.leave_province(county);
        let c = &mut self.counties[county.index()];
        c.holder = Some(to);
        c.occupier = None;
        c.siege = None;
        crate::knowledge::on_hold(content, self, to, county);
        match home {
            Some(province) => self.counties[county.index()].province = province,
            None => {
                self.new_province(Some(to), content.counties[county.index()].name.clone(), county);
            }
        }
        events.push(Event::CountyTaken { county, from, to });
    }

    /// Hands counties to new holders, as a peace does. A province that goes whole to one nation keeps its name and
    /// capital under its new holder; the counties taken from a province that's split go to a new province of the same
    /// name, led by its old capital if that went too, else by the most populous of them.
    pub fn cede(&mut self, content: &Content, transfers: &[(CountyId, NationId)], events: &mut Vec<Event>) {
        let mut groups: Vec<(ProvinceId, NationId, Vec<CountyId>)> = Vec::new();
        for &(county, to) in transfers {
            if self.counties[county.index()].holder == Some(to) {
                continue;
            }
            let from = self.counties[county.index()].province;
            match groups.iter_mut().find(|g| g.0 == from && g.1 == to) {
                Some(group) => group.2.push(county),
                None => groups.push((from, to, vec![county])),
            }
        }
        for (province, to, counties) in groups {
            let whole = self.counties_of(province).all(|c| counties.contains(&c));
            for &county in &counties {
                let from = self.counties[county.index()].holder;
                let c = &mut self.counties[county.index()];
                c.holder = Some(to);
                c.occupier = None;
                c.siege = None;
                events.push(Event::CountyTaken { county, from, to });
                crate::knowledge::on_hold(content, self, to, county);
            }
            if whole {
                self.provinces[province.index()].as_mut().expect("a county's province exists").holder = Some(to);
                continue;
            }
            let old = self.province(province).expect("a county's province exists");
            let name = old.name.clone();
            let lead = if counties.contains(&old.capital) {
                old.capital
            } else {
                *counties
                    .iter()
                    .max_by_key(|c| (content.counties[c.index()].pop, std::cmp::Reverse(**c)))
                    .expect("a group")
            };
            // The rest of the province stays led as before, or by its first other county.
            for &county in &counties {
                self.leave_province(county);
            }
            let new = self.new_province(Some(to), name, lead);
            for &county in &counties {
                self.counties[county.index()].province = new;
            }
        }
    }
}

/// Two nations as a pair, the lower id first.
pub fn pair(a: NationId, b: NationId) -> (NationId, NationId) {
    if a < b { (a, b) } else { (b, a) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn starts_as_1490_was() {
        let world = tiny();
        let state = State::start(&world.content, 7);
        let alba = tiny_id::nation(&world, "alba");
        assert_eq!(state.holdings_of(alba).count(), 3);
        assert_eq!(state.counties[tiny_id::county(&world, "wild-1").index()].holder, None);
        assert_eq!(state.realm_of(tiny_id::nation(&world, "cora")), alba);
        // A year's tax of three counties of 100,000 at 7 a thousand; an army of 60% of 30,000 men, as half the tax
        // (1,050 a month) pays for two regiments only.
        assert_eq!(state.nations[alba.index()].treasury, 3 * 700 * 12);
        let army = &state.armies[0];
        assert_eq!(
            (army.owner, army.county, army.units.clone(), army.men),
            (alba, tiny_id::county(&world, "alba-1"), vec![0, 2], 2_000)
        );
        assert_eq!(state.nations[alba.index()].manpower, 28_000);
    }

    #[test]
    fn a_taken_county_joins_its_new_holders_home_and_its_old_province_moves_on() {
        let world = tiny();
        let mut state = State::start(&world.content, 7);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let (alba_1, alba_2) = (tiny_id::county(&world, "alba-1"), tiny_id::county(&world, "alba-2"));
        let north = tiny_id::province(&world, "alba-north");
        let mut events = Vec::new();
        // alba-1 leads Alba North; alba-2 takes over.
        state.transfer_county(&world.content, alba_1, brem, &mut events);
        assert_eq!(state.counties[alba_1.index()].holder, Some(brem));
        assert_eq!(state.counties[alba_1.index()].province, tiny_id::province(&world, "brem"));
        assert_eq!(state.province(north).unwrap().capital, alba_2);
        // The last county of Alba North goes, and the province with it.
        state.transfer_county(&world.content, alba_2, brem, &mut events);
        assert!(state.province(north).is_none());
        assert_eq!(events.len(), 2);
        // Alba's capital county is gone, so its new land joins the province of its first county left.
        let brem_1 = tiny_id::county(&world, "brem-1");
        state.transfer_county(&world.content, brem_1, alba, &mut events);
        assert_eq!(state.counties[brem_1.index()].province, tiny_id::province(&world, "alba-south"));
    }

    #[test]
    fn a_nation_with_no_land_makes_a_province_of_its_first_county() {
        let world = tiny();
        let mut state = State::start(&world.content, 7);
        let cora = tiny_id::nation(&world, "cora");
        let (cora_1, wild_1) = (tiny_id::county(&world, "cora-1"), tiny_id::county(&world, "wild-1"));
        let mut events = Vec::new();
        state.transfer_county(&world.content, cora_1, tiny_id::nation(&world, "alba"), &mut events);
        state.transfer_county(&world.content, wild_1, cora, &mut events);
        let province = state.counties[wild_1.index()].province;
        assert_eq!(province.index(), world.content.provinces.len());
        assert_eq!(state.province(province).unwrap().name, "Wild One");
        assert_eq!(state.province(province).unwrap().holder, Some(cora));
    }
}
