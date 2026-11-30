//! What each nation knows of the world: the counties it has seen, and how that knowledge starts and grows.
//!
//! A nation's knowledge is a bitset, one bit per county in county-id order. It only grows: a bit is set and never
//! cleared, so a save holds it as plain integers and it serializes the same way every time.
//!
//! - **The start of 1490** (`start`): every nation knows its own counties and every county within a few links of
//!   them, plus the regions of its sphere, as the content says (`data/content/knowledge.json`): Christendom, the
//!   Islamic world, the Indian Ocean, East Asia, Mesoamerica, the Andes and the rest. The sim has no sea zones yet
//!   (seas are M9), so knowledge is of counties only; the hook for sea zones is below.
//! - **Growth** is incremental, on the events that cause it, never by scanning every county each tick:
//!   - an army of the nation learns the county it enters and its neighbours (`on_army_at`, from `military::march`);
//!   - a county the nation comes to hold learns that county and its neighbours (`on_hold`, from conquests);
//!   - nations at war or allied learn each other's capital and the counties next to the war (`on_war`);
//!   - knowledge also spreads slowly along the land's links, one link each year (`spread`).
//!
//! The AI plays by the same rule: it may only pick counties its nation knows (ai.rs).
//!
//! **Sea zones (M9) do not exist in the sim yet.** When they do, give `Knowledge` a second bitset over sea-zone ids,
//! learn a sea zone beside the county an exploring fleet enters (`on_fleet_at`, the same shape as `on_army_at`), and
//! let the bridge's `knowledge` carry both arrays. Nothing else in this module assumes the world is land-only.

use crate::content::Content;
use crate::ids::{CountyId, NationId};
use crate::state::{Knowledge, State};

/// Bits in a word of the bitset.
const BITS: usize = 64;

impl Knowledge {
    /// A nation that knows nothing.
    pub fn empty(counties: usize) -> Self {
        Knowledge { bits: vec![0; counties.div_ceil(BITS)], version: 0 }
    }

    pub fn knows(&self, county: CountyId) -> bool {
        let (word, bit) = (county.index() / BITS, county.index() % BITS);
        self.bits.get(word).is_some_and(|w| w >> bit & 1 == 1)
    }

    /// Learns a county: true if it was new (and so the version went up).
    pub fn learn(&mut self, county: CountyId) -> bool {
        let (word, bit) = (county.index() / BITS, county.index() % BITS);
        let Some(w) = self.bits.get_mut(word) else { return false };
        let mask = 1u64 << bit;
        if *w & mask != 0 {
            return false;
        }
        *w |= mask;
        self.version += 1;
        true
    }

    /// How many counties it knows.
    pub fn count(&self) -> usize {
        self.bits.iter().map(|w| w.count_ones() as usize).sum()
    }
}

/// Whether a nation knows a county.
pub fn knows(state: &State, nation: NationId, county: CountyId) -> bool {
    state.knowledge[nation.index()].knows(county)
}

/// The knowledge of 1 January 1490: each nation's own counties, the counties within `link_depth` links of them, and
/// the regions of its sphere.
pub fn start(content: &Content, state: &State) -> Vec<Knowledge> {
    let mut out = Vec::with_capacity(content.nations.len());
    for i in 0..content.nations.len() {
        let nation = NationId::new(i);
        let mut k = Knowledge::empty(content.counties.len());
        for county in state.holdings_of(nation) {
            k.learn(county);
        }
        // A few links around its own land.
        let mut frontier: Vec<CountyId> = state.holdings_of(nation).collect();
        for _ in 0..content.knowledge.link_depth {
            let mut next = Vec::new();
            for &county in &frontier {
                for link in &content.counties[county.index()].links {
                    if k.learn(link.to) {
                        next.push(link.to);
                    }
                }
            }
            frontier = next;
        }
        // Its sphere's regions.
        let sphere = content.knowledge.nation_sphere[i] as usize;
        if let Some(counties) = content.knowledge.sphere_counties.get(sphere) {
            for &county in counties {
                k.learn(county);
            }
        }
        out.push(k);
    }
    out
}

/// An army of `nation` has reached `county`: it learns the county and its neighbours.
pub fn on_army_at(content: &Content, state: &mut State, nation: NationId, county: CountyId) {
    learn_county_and_neighbours(content, state, nation, county);
}

/// `nation` now holds `county`: it learns the county and its neighbours.
pub fn on_hold(content: &Content, state: &mut State, nation: NationId, county: CountyId) {
    learn_county_and_neighbours(content, state, nation, county);
}

/// The sides of a war or an alliance now know each other: each member learns the others' capitals and the counties
/// next to the war (the frontier, and one link past it).
pub fn on_war(content: &Content, state: &mut State, attackers: &[NationId], defenders: &[NationId]) {
    for &a in attackers {
        for &d in defenders {
            if a != d {
                learn_capital_and_frontier(content, state, a, d);
            }
        }
    }
    for &d in defenders {
        for &a in attackers {
            if d != a {
                learn_capital_and_frontier(content, state, d, a);
            }
        }
    }
}

fn learn_county_and_neighbours(content: &Content, state: &mut State, nation: NationId, county: CountyId) {
    let k = &mut state.knowledge[nation.index()];
    k.learn(county);
    for link in &content.counties[county.index()].links {
        k.learn(link.to);
    }
}

/// `learner` learns `other`'s capital, and `other`'s counties that border what `learner` already knows — the war's
/// frontier — each with its neighbours.
fn learn_capital_and_frontier(content: &Content, state: &mut State, learner: NationId, other: NationId) {
    let capital = content.nations[other.index()].capital;
    state.knowledge[learner.index()].learn(capital);
    let holdings: Vec<CountyId> = state.holdings_of(other).collect();
    for county in holdings {
        if borders_known(content, state, learner, county) {
            learn_county_and_neighbours(content, state, learner, county);
        }
    }
}

/// Whether a county borders anything `learner` already knows.
fn borders_known(content: &Content, state: &State, learner: NationId, county: CountyId) -> bool {
    content.counties[county.index()].links.iter().any(|l| state.knowledge[learner.index()].knows(l.to))
}

/// Knowledge also spreads by contact and trade along the land's links: each nation learns the counties one link past
/// what it already knows. Run once a year, so it stays slow and cheap.
pub fn spread(content: &Content, state: &mut State, _events: &mut Vec<crate::event::Event>) {
    for i in 0..state.nations.len() {
        let learn = frontier(content, &state.knowledge[i]);
        let k = &mut state.knowledge[i];
        for county in learn {
            k.learn(county);
        }
    }
}

/// The counties one link past `k`'s known set, in id order.
fn frontier(content: &Content, k: &Knowledge) -> Vec<CountyId> {
    let mut out = Vec::new();
    for (word, &w) in k.bits.iter().enumerate() {
        let mut w = w;
        while w != 0 {
            let bit = w.trailing_zeros() as usize;
            let county = CountyId::new(word * BITS + bit);
            if county.index() >= content.counties.len() {
                break;
            }
            for link in &content.counties[county.index()].links {
                if !k.knows(link.to) {
                    out.push(link.to);
                }
            }
            w &= w - 1;
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn a_nation_starts_knowing_its_own_and_its_neighbours() {
        let world = tiny();
        let content = &world.content;
        let state = State::start(content, 1);
        let (alba, brem, cora) =
            (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"), tiny_id::nation(&world, "cora"));
        let c = |id| tiny_id::county(&world, id);
        // Alba's own three counties, and one link out: Cora's and Brem One (across the strait).
        for id in ["alba-1", "alba-2", "alba-3", "cora-1", "brem-1"] {
            assert!(knows(&state, alba, c(id)), "alba should know {id}");
        }
        // Not the island or Brem Two, two links away.
        assert!(!knows(&state, alba, c("brem-2")));
        assert!(!knows(&state, alba, c("wild-1")));
        assert!(!knows(&state, alba, c("isle-1")));
        // Cora is Alba's subject, not the same nation: it knows its own and Alba's bordering land, not Brem.
        assert!(knows(&state, cora, c("cora-1")));
        assert!(knows(&state, cora, c("alba-1")));
        assert!(!knows(&state, cora, c("brem-1")));
        assert!(knows(&state, brem, c("brem-1")));
    }

    #[test]
    fn an_army_learns_what_it_marches_into_and_what_borders_it() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba = tiny_id::nation(&world, "alba");
        let c = |id| tiny_id::county(&world, id);
        // Alba doesn't know the wilds yet.
        assert!(!knows(&state, alba, c("wild-1")));
        let version = state.knowledge[alba.index()].version;
        on_army_at(content, &mut state, alba, c("wild-1"));
        assert!(knows(&state, alba, c("wild-1")));
        assert!(knows(&state, alba, c("brem-2")), "the county next to the army is learned too");
        assert!(state.knowledge[alba.index()].version > version);
    }

    #[test]
    fn holding_a_county_learns_it_and_its_neighbours() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba = tiny_id::nation(&world, "alba");
        let c = |id| tiny_id::county(&world, id);
        assert!(!knows(&state, alba, c("brem-2")));
        on_hold(content, &mut state, alba, c("brem-2"));
        assert!(knows(&state, alba, c("brem-2")));
        assert!(knows(&state, alba, c("wild-1")));
    }

    #[test]
    fn war_reveals_the_other_sides_capital_and_frontier() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let c = |id| tiny_id::county(&world, id);
        on_war(content, &mut state, &[alba], &[brem]);
        // Brem's capital and both its counties (the frontier) are known to Alba.
        assert!(knows(&state, alba, c("brem-1")));
        assert!(knows(&state, alba, c("brem-2")));
    }

    #[test]
    fn what_a_nation_has_learned_survives_a_save_and_load() {
        use std::sync::Arc;

        use crate::command::Command;
        use crate::session::Session;

        let world = Arc::new(tiny());
        let alba = tiny_id::nation(&world, "alba");
        let mut session = Session::new_game(Arc::clone(&world), 1);
        // Take every county, so its holder learns them all.
        session.submit(alba, Command::DebugConquer { count: 8 }).unwrap();
        session.advance(&mut Vec::new());
        let before = session.state().knowledge.clone();
        assert_eq!(before[alba.index()].count(), 8, "conquest taught it the world");
        let loaded = Session::load(world, &session.save()).unwrap();
        assert_eq!(loaded.state().knowledge, before);
    }

    #[test]
    fn an_alliance_reveals_the_other_side_as_a_war_does() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let c = |id| tiny_id::county(&world, id);
        crate::war::ally(content, &mut state, alba, brem, &mut Vec::new());
        assert!(knows(&state, alba, c("brem-1")), "the ally's capital is learned");
    }

    #[test]
    fn knowledge_spreads_one_link_a_year_and_never_shrinks() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba = tiny_id::nation(&world, "alba");
        let c = |id| tiny_id::county(&world, id);
        assert!(!knows(&state, alba, c("wild-1")));
        let mut events = Vec::new();
        spread(content, &mut state, &mut events);
        assert!(knows(&state, alba, c("wild-1")));
        let known = state.knowledge[alba.index()].count();
        let version = state.knowledge[alba.index()].version;
        spread(content, &mut state, &mut events);
        assert_eq!(state.knowledge[alba.index()].count(), known, "no county within one more link");
        assert_eq!(state.knowledge[alba.index()].version, version, "learning nothing keeps the version");
    }
}
