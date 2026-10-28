//! The state: everything that changes in a game, and what a save holds. Integers and names only, in vectors indexed
//! by id, so it is always walked in id order and serializes the same way every time.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::event::Event;
use crate::hash;
use crate::ids::{CountyId, NationId, ProvinceId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub seed: u64,
    /// Days since 1 January 1483 (calendar.rs).
    pub day: u32,
    pub nations: Vec<NationState>,
    /// The provinces of 1483, then those made in the game; a province left with no county is gone (`None`).
    pub provinces: Vec<Option<ProvinceState>>,
    pub counties: Vec<CountyState>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NationState {
    /// Hundredths; may go negative (debt).
    pub treasury: i64,
    /// The nation it's subject to; `None` if it answers to no one.
    pub overlord: Option<NationId>,
}

/// A holder's grouping of its counties, which it draws as it likes; its counties are those whose `province` is its
/// id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvinceState {
    pub holder: Option<NationId>,
    pub name: String,
    /// The county whose capital town leads the province.
    pub capital: CountyId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountyState {
    pub holder: Option<NationId>,
    pub province: ProvinceId,
}

impl State {
    /// The world as it stood on 1 January 1483.
    pub fn start(content: &Content, seed: u64) -> Self {
        let nations = content
            .nations
            .iter()
            .map(|n| NationState { treasury: content.rules.starting_treasury, overlord: n.overlord })
            .collect();
        let provinces = content
            .provinces
            .iter()
            .map(|p| Some(ProvinceState { holder: p.holder, name: p.name.clone(), capital: p.capital }))
            .collect();
        let counties = content
            .counties
            .iter()
            .map(|c| CountyState { holder: content.provinces[c.province.index()].holder, province: c.province })
            .collect();
        Self { seed, day: 0, nations, provinces, counties }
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
    /// if the new holder has no land. (Provisional: step 5's peace treaties decide where a conquest goes.)
    pub fn transfer_county(&mut self, content: &Content, county: CountyId, to: NationId, events: &mut Vec<Event>) {
        let from = self.counties[county.index()].holder;
        if from == Some(to) {
            return;
        }
        let home = self.home_province(content, to);
        self.leave_province(county);
        self.counties[county.index()].holder = Some(to);
        match home {
            Some(province) => self.counties[county.index()].province = province,
            None => {
                self.new_province(Some(to), content.counties[county.index()].name.clone(), county);
            }
        }
        events.push(Event::CountyTaken { county, from, to });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn starts_as_1483_was() {
        let world = tiny();
        let state = State::start(&world.content, 7);
        let alba = tiny_id::nation(&world, "alba");
        assert_eq!(state.holdings_of(alba).count(), 3);
        assert_eq!(state.counties[tiny_id::county(&world, "wild-1").index()].holder, None);
        assert_eq!(state.realm_of(tiny_id::nation(&world, "cora")), alba);
        assert_eq!(state.nations[0].treasury, world.content.rules.starting_treasury);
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
