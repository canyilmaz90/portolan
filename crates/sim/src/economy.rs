//! The economy, from the towns up: each town of a county a nation holds and controls pays tax and gives manpower by
//! its people, raised by its county's and province's buildings (a city hall, barracks). Its buildings earn and cost
//! money, and produce by the town's richness in their resource, raised by those that boost it (a mill): coin is minted
//! into the treasury, trade goods sell at their value, needs go into the nation's stock. Towns eat food from the
//! stock (their slots times `food_per_slot`); what they lack makes them hungry. Needs beyond `stock_months` of food
//! sell at a quarter of their value. A subject pays a share of its tax to its overlord; regiments cost their upkeep. Markets come
//! later (M7).

use serde::{Deserialize, Serialize};

use crate::content::{BuildingScope, Content, ResourceKind};
use crate::event::Event;
use crate::fx;
use crate::ids::{NationId, ResourceId, TownId};
use crate::state::State;
use crate::towns;

/// A month's tax from `pop` people, in hundredths.
pub fn tax_of_pop(content: &Content, pop: i64) -> i64 {
    fx::mul_div(pop, content.rules.tax_per_1000_pop, 1000)
}

/// The men `pop` people can give at most.
pub fn manpower_of_pop(content: &Content, pop: i64) -> i64 {
    fx::of_bp(pop, content.rules.manpower_bp)
}

/// A nation's month in money, in hundredths: what it earns and what it pays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub tax: i64,
    /// Received from its subjects.
    pub tribute_in: i64,
    /// Paid to its overlord.
    pub tribute_out: i64,
    /// Its regiments' upkeep.
    pub upkeep: i64,
    /// Its buildings' own earnings, and their upkeep.
    pub income: i64,
    pub buildings: i64,
    /// Gold and silver minted, trade goods and spare needs sold.
    pub minted: i64,
    pub sold: i64,
}

impl Budget {
    pub fn balance(&self) -> i64 {
        self.earnings() - self.tribute_out - self.upkeep - self.buildings
    }

    /// All it takes in.
    pub fn earnings(&self) -> i64 {
        self.tax + self.tribute_in + self.income + self.minted + self.sold
    }
}

/// A nation's month: its budget, the needs its towns make, the food they eat, and the men they can give at most.
#[derive(Clone, Debug, Default)]
pub struct Ledger {
    pub budget: Budget,
    /// By resource id; needs only.
    pub made: Vec<i64>,
    pub appetite: i64,
    pub manpower_cap: i64,
}

/// The percent by which a county's and province's buildings raise its towns' tax and manpower.
fn bonuses(content: &Content, state: &State, county: usize) -> (i64, i64) {
    let (mut tax, mut men) = (0i64, 0i64);
    let mut add = |seat: TownId, scope: BuildingScope| {
        for b in &state.towns[seat.index()].buildings {
            let b = &content.buildings[b.index()];
            if b.scope == scope {
                tax += b.tax_pct as i64;
                men += b.manpower_pct as i64;
            }
        }
    };
    add(towns::seat(content, crate::ids::CountyId::new(county)), BuildingScope::County);
    if let Some(p) = state.province(state.counties[county].province) {
        add(towns::seat(content, p.capital), BuildingScope::Province);
    }
    (tax, men)
}

/// Calls `each` with what each of a town's buildings makes of its resource every month.
pub fn for_each_output(content: &Content, state: &State, town: TownId, mut each: impl FnMut(ResourceId, i64)) {
    let t = &content.towns[town.index()];
    let built = &state.towns[town.index()].buildings;
    for b in built {
        let Some((resource, per)) = content.buildings[b.index()].produces else { continue };
        let richness = t.resources.iter().find(|&&(r, _)| r == resource).map_or(0, |&(_, n)| n);
        let boost: u32 = built
            .iter()
            .filter_map(|x| content.buildings[x.index()].boosts.as_ref())
            .filter(|boost| boost.resources.contains(&resource))
            .map(|boost| boost.pct)
            .sum();
        each(resource, fx::of_pct((per * richness) as i64, 100 + boost as i64));
    }
}

/// What a town's buildings make of each resource every month.
pub fn output(content: &Content, state: &State, town: TownId) -> Vec<(ResourceId, i64)> {
    let mut out = Vec::new();
    for_each_output(content, state, town, |r, n| out.push((r, n)));
    out
}

/// Every nation's month, as things stand.
pub fn ledgers(content: &Content, state: &State) -> Vec<Ledger> {
    let rules = &content.rules;
    let n = state.nations.len();
    let mut out: Vec<Ledger> =
        (0..n).map(|_| Ledger { made: vec![0; content.resources.len()], ..Ledger::default() }).collect();
    for (c, county) in state.counties.iter().enumerate() {
        let (Some(holder), None) = (county.holder, county.occupier) else { continue };
        let (tax_pct, men_pct) = bonuses(content, state, c);
        let ledger = &mut out[holder.index()];
        for &town in &content.counties[c].towns {
            let pop = state.towns[town.index()].pop as i64;
            ledger.budget.tax += fx::of_pct(tax_of_pop(content, pop), 100 + tax_pct);
            ledger.manpower_cap += fx::of_pct(manpower_of_pop(content, pop), 100 + men_pct);
            ledger.appetite += (content.towns[town.index()].slots * rules.food_per_slot) as i64;
            for b in &state.towns[town.index()].buildings {
                let b = &content.buildings[b.index()];
                ledger.budget.income += fx::mul_div(b.income, pop, 10_000);
                ledger.budget.buildings += b.upkeep;
            }
            for_each_output(content, state, town, |resource, amount| {
                let r = &content.resources[resource.index()];
                match r.kind {
                    ResourceKind::Coin => ledger.budget.minted += amount * r.value,
                    ResourceKind::Trade => ledger.budget.sold += amount * r.value,
                    ResourceKind::Need => ledger.made[resource.index()] += amount,
                }
            });
        }
    }
    for (i, nation) in state.nations.iter().enumerate() {
        // Needs beyond what it keeps sell at a quarter of their value, after the towns have eaten.
        let ledger = &mut out[i];
        let keep = ledger.appetite * rules.stock_months;
        let mut hungry = ledger.appetite;
        for (r, resource) in content.resources.iter().enumerate() {
            if resource.kind != ResourceKind::Need {
                continue;
            }
            let mut have = nation.stock[r] + ledger.made[r];
            if resource.food {
                let eat = hungry.min(have.max(0));
                have -= eat;
                hungry -= eat;
            }
            ledger.budget.sold += (have - keep).max(0) * resource.value / 4;
        }
        if let Some(overlord) = nation.overlord {
            let tribute = fx::of_pct(out[i].budget.tax, rules.tribute_pct);
            out[i].budget.tribute_out = tribute;
            out[overlord.index()].budget.tribute_in += tribute;
        }
    }
    for army in &state.armies {
        out[army.owner.index()].budget.upkeep += army.regiments as i64 * rules.regiment_upkeep;
    }
    out
}

/// Every nation's budget for this month, as things stand. The state keeps each nation's last month's (`budget`),
/// which is what the AI and the UI read.
pub fn budgets(content: &Content, state: &State) -> Vec<Budget> {
    ledgers(content, state).into_iter().map(|l| l.budget).collect()
}

/// The most manpower each nation can have, from the people it holds and controls.
pub fn manpower_caps(content: &Content, state: &State) -> Vec<i64> {
    ledgers(content, state).into_iter().map(|l| l.manpower_cap).collect()
}

/// Monthly: each nation's budget goes into its treasury, its needs into its stock (its towns eat, and what's beyond
/// what it keeps is sold), and its manpower refills toward its cap.
pub fn monthly(content: &Content, state: &mut State, _events: &mut Vec<Event>) {
    let rules = &content.rules;
    let ledgers = ledgers(content, state);
    for (i, nation) in state.nations.iter_mut().enumerate() {
        let ledger = &ledgers[i];
        nation.treasury += ledger.budget.balance();
        let keep = ledger.appetite * rules.stock_months;
        let mut hungry = ledger.appetite;
        for (r, resource) in content.resources.iter().enumerate() {
            if resource.kind != ResourceKind::Need {
                continue;
            }
            let mut have = nation.stock[r] + ledger.made[r];
            if resource.food {
                let eat = hungry.min(have.max(0));
                have -= eat;
                hungry -= eat;
            }
            nation.stock[r] = have.min(keep);
        }
        nation.hunger = hungry;
        nation.budget = ledger.budget;
        nation.manpower_cap = ledger.manpower_cap;
        let refill = ledger.manpower_cap / rules.manpower_refill_months.max(1);
        nation.manpower = (nation.manpower + refill).min(ledger.manpower_cap.max(nation.manpower));
    }
}

/// The nation's budget, for the UI and the AI.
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
        // Cora's one county pays 700 a month, a fifth of it to Alba, and its regiments cost nothing. Its 100 grain
        // feed its town (3 a month) and keep a year's worth (36): the other 61 sell at a quarter of their 20. Alba's three
        // pay 2,100, its two regiments cost 1,000, and its grain is all kept.
        assert_eq!(budgets[cora.index()], Budget { tax: 700, tribute_out: 140, sold: 305, ..Budget::default() });
        assert_eq!(budgets[alba.index()], Budget { tax: 2_100, tribute_in: 140, upkeep: 1_000, ..Budget::default() });
        let before = state.nations[alba.index()].treasury;
        // An occupied county pays nothing and eats nothing: 22 grain are now spare.
        state.counties[tiny_id::county(&world, "alba-3").index()].occupier = Some(tiny_id::nation(&world, "brem"));
        monthly(content, &mut state, &mut Vec::new());
        assert_eq!(state.nations[alba.index()].treasury, before + 1_400 + 140 - 1_000 + 110);
        assert_eq!(state.nations[alba.index()].stock[0], 72);
        assert_eq!(state.nations[alba.index()].hunger, 0);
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
