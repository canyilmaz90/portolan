//! The lean economy of step 5: each county a nation holds and controls yields tax and manpower in proportion to its
//! people. A subject pays a share of its tax to its overlord; regiments cost their upkeep. Markets come later (M7).

use crate::content::Content;
use crate::event::Event;
use crate::fx;
use crate::ids::NationId;
use crate::state::State;

/// The people of the counties each nation holds and controls (no enemy occupies them), nation by nation.
pub fn held_pops(content: &Content, state: &State) -> Vec<i64> {
    let mut pops = vec![0i64; state.nations.len()];
    for (c, county) in state.counties.iter().enumerate() {
        if let (Some(holder), None) = (county.holder, county.occupier) {
            pops[holder.index()] += content.counties[c].pop as i64;
        }
    }
    pops
}

/// A month's tax from `pop` people, in hundredths.
pub fn tax_of_pop(content: &Content, pop: i64) -> i64 {
    fx::mul_div(pop, content.rules.tax_per_1000_pop, 1000)
}

/// The men `pop` people can give at most.
pub fn manpower_of_pop(content: &Content, pop: i64) -> i64 {
    fx::of_bp(pop, content.rules.manpower_bp)
}

/// A nation's month in money, in hundredths: what it earns and what it pays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Budget {
    pub tax: i64,
    /// Received from its subjects.
    pub tribute_in: i64,
    /// Paid to its overlord.
    pub tribute_out: i64,
    pub upkeep: i64,
}

impl Budget {
    pub fn balance(&self) -> i64 {
        self.tax + self.tribute_in - self.tribute_out - self.upkeep
    }
}

/// Every nation's budget for this month, as things stand.
pub fn budgets(content: &Content, state: &State) -> Vec<Budget> {
    let rules = &content.rules;
    let pops = held_pops(content, state);
    let mut budgets: Vec<Budget> =
        pops.iter().map(|&pop| Budget { tax: tax_of_pop(content, pop), ..Budget::default() }).collect();
    for (i, nation) in state.nations.iter().enumerate() {
        if let Some(overlord) = nation.overlord {
            let tribute = fx::of_pct(budgets[i].tax, rules.tribute_pct);
            budgets[i].tribute_out = tribute;
            budgets[overlord.index()].tribute_in += tribute;
        }
    }
    for army in &state.armies {
        budgets[army.owner.index()].upkeep += army.regiments as i64 * rules.regiment_upkeep;
    }
    budgets
}

/// The most manpower each nation can have, from the people it holds and controls.
pub fn manpower_caps(content: &Content, state: &State) -> Vec<i64> {
    held_pops(content, state).into_iter().map(|pop| manpower_of_pop(content, pop)).collect()
}

/// Monthly: each nation's budget goes into its treasury, and its manpower refills toward its cap.
pub fn monthly(content: &Content, state: &mut State, _events: &mut Vec<Event>) {
    let budgets = budgets(content, state);
    let caps = manpower_caps(content, state);
    for (i, nation) in state.nations.iter_mut().enumerate() {
        nation.treasury += budgets[i].balance();
        let refill = caps[i] / content.rules.manpower_refill_months.max(1);
        nation.manpower = (nation.manpower + refill).min(caps[i].max(nation.manpower));
    }
}

/// The nation's budget and manpower cap, for the UI and the AI.
pub fn budget_of(content: &Content, state: &State, nation: NationId) -> Budget {
    budgets(content, state)[nation.index()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn counties_pay_tax_subjects_tribute_and_regiments_cost_upkeep() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, cora) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "cora"));
        let budgets = budgets(content, &state);
        // Cora's one county pays 700 a month, a fifth of it to Alba, and half of it pays for no regiment; Alba's three
        // pay 2,100, and its two regiments cost 1,000.
        assert_eq!(budgets[cora.index()], Budget { tax: 700, tribute_in: 0, tribute_out: 140, upkeep: 0 });
        assert_eq!(budgets[alba.index()], Budget { tax: 2_100, tribute_in: 140, tribute_out: 0, upkeep: 1_000 });
        let before = state.nations[alba.index()].treasury;
        // An occupied county pays nothing.
        state.counties[tiny_id::county(&world, "alba-3").index()].occupier = Some(tiny_id::nation(&world, "brem"));
        monthly(content, &mut state, &mut Vec::new());
        assert_eq!(state.nations[alba.index()].treasury, before + 1_400 + 140 - 1_000);
    }

    #[test]
    fn manpower_refills_toward_its_cap() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let brem = tiny_id::nation(&world, "brem");
        state.nations[brem.index()].manpower = 0;
        monthly(content, &mut state, &mut Vec::new());
        // Two counties of 100,000 give 20,000 men at most, a sixtieth of it a month.
        assert_eq!(state.nations[brem.index()].manpower, 333);
        state.nations[brem.index()].manpower = 19_900;
        monthly(content, &mut state, &mut Vec::new());
        assert_eq!(state.nations[brem.index()].manpower, 20_000);
    }
}
