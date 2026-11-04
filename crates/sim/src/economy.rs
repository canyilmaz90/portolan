//! The economy, from the counties up: each county a nation holds and controls pays tax and gives manpower by its
//! people, raised by its own and its province's buildings (a city hall, barracks, a university). Its buildings earn and
//! cost money, and produce by the county's richness in their resource, raised by those that boost it (a mill): coin is
//! minted into the treasury, trade goods sell at their value, needs go into the nation's stock. Counties eat food from
//! the stock (their slots times `food_per_slot`); what they lack makes them hungry. Needs beyond `stock_months` of food
//! sell at a quarter of their value. A subject pays a share of its tax to its overlord; regiments cost their upkeep.
//! Markets come later (M7).

use serde::{Deserialize, Serialize};

use crate::content::{BuildingScope, Content, ResourceKind};
use crate::event::Event;
use crate::fx;
use crate::ids::{CountyId, NationId, ResourceId};
use crate::state::State;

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

/// A nation's month: its budget, the needs its counties make, the food they eat, and the men they can give at most.
#[derive(Clone, Debug, Default)]
pub struct Ledger {
    pub budget: Budget,
    /// By resource id; needs only.
    pub made: Vec<i64>,
    pub appetite: i64,
    pub manpower_cap: i64,
}

/// The percent by which a county's own buildings and its province's raise its tax and manpower.
fn bonuses(content: &Content, state: &State, county: CountyId) -> (i64, i64) {
    let (mut tax, mut men) = (0i64, 0i64);
    let mut add = |home: CountyId, scope: BuildingScope| {
        for b in &state.counties[home.index()].buildings {
            let b = &content.buildings[b.index()];
            if b.scope == scope {
                tax += b.tax_pct as i64;
                men += b.manpower_pct as i64;
            }
        }
    };
    add(county, BuildingScope::County);
    if let Some(p) = state.province(state.counties[county.index()].province) {
        add(p.capital, BuildingScope::Province);
    }
    (tax, men)
}

/// Calls `each` with what each of a county's buildings makes of its resource every month.
pub fn for_each_output(content: &Content, state: &State, county: CountyId, mut each: impl FnMut(ResourceId, i64)) {
    let c = &content.counties[county.index()];
    let built = &state.counties[county.index()].buildings;
    for b in built {
        let Some((resource, per)) = content.buildings[b.index()].produces else { continue };
        let richness = c.richness(resource);
        let boost: u32 = built
            .iter()
            .filter_map(|x| content.buildings[x.index()].boosts.as_ref())
            .filter(|boost| boost.resources.contains(&resource))
            .map(|boost| boost.pct)
            .sum();
        each(resource, fx::of_pct((per * richness) as i64, 100 + boost as i64));
    }
}

/// What a county's buildings make of each resource every month.
pub fn output(content: &Content, state: &State, county: CountyId) -> Vec<(ResourceId, i64)> {
    let mut out = Vec::new();
    for_each_output(content, state, county, |r, n| out.push((r, n)));
    out
}

/// What a county gives its holder each month: tax and manpower by its people, raised by its own and its province's
/// buildings, and its buildings' earnings and upkeep. Nothing while it's occupied or no state holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Yield {
    pub tax: i64,
    pub manpower: i64,
    pub income: i64,
    pub upkeep: i64,
}

pub fn county_yield(content: &Content, state: &State, county: CountyId) -> Yield {
    let c = &state.counties[county.index()];
    if c.holder.is_none() || c.occupier.is_some() {
        return Yield::default();
    }
    let (tax_pct, men_pct) = bonuses(content, state, county);
    let pop = c.pop as i64;
    let mut out = Yield {
        tax: fx::of_pct(tax_of_pop(content, pop), 100 + tax_pct),
        manpower: fx::of_pct(manpower_of_pop(content, pop), 100 + men_pct),
        ..Yield::default()
    };
    for b in &c.buildings {
        let b = &content.buildings[b.index()];
        out.income += fx::mul_div(b.income, pop, 10_000);
        out.upkeep += b.upkeep;
    }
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
        let id = CountyId::new(c);
        let y = county_yield(content, state, id);
        let ledger = &mut out[holder.index()];
        ledger.budget.tax += y.tax;
        ledger.manpower_cap += y.manpower;
        ledger.budget.income += y.income;
        ledger.budget.buildings += y.upkeep;
        ledger.appetite += (content.counties[c].slots * rules.food_per_slot) as i64;
        for_each_output(content, state, id, |resource, amount| {
            let r = &content.resources[resource.index()];
            match r.kind {
                ResourceKind::Coin => ledger.budget.minted += amount * r.value,
                ResourceKind::Trade => ledger.budget.sold += amount * r.value,
                ResourceKind::Need => ledger.made[resource.index()] += amount,
            }
        });
    }
    for (i, nation) in state.nations.iter().enumerate() {
        // Needs beyond what it keeps sell at a quarter of their value, after the counties have eaten.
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
        out[army.owner.index()].budget.upkeep += crate::military::upkeep(content, army);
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

/// Monthly: each nation's budget goes into its treasury, its needs into its stock (its counties eat, and what's beyond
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
        // feed its county (3 a month) and keep a year's worth (36): the other 61 sell at a quarter of their 20. Alba's three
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
    fn a_nations_counties_yield_what_its_ledger_counts() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba = tiny_id::nation(&world, "alba");
        let alba_1 = tiny_id::county(&world, "alba-1");
        state.counties[alba_1.index()].buildings.push(content.building("farm").unwrap());
        state.counties[tiny_id::county(&world, "alba-2").index()].occupier = Some(tiny_id::nation(&world, "brem"));
        let ledger = &ledgers(content, &state)[alba.index()];
        let yields: Vec<Yield> = state.holdings_of(alba).map(|c| county_yield(content, &state, c)).collect();
        assert_eq!(yields.iter().map(|y| y.tax).sum::<i64>(), ledger.budget.tax);
        assert_eq!(yields.iter().map(|y| y.manpower).sum::<i64>(), ledger.manpower_cap);
        assert_eq!(yields.iter().map(|y| y.upkeep).sum::<i64>(), ledger.budget.buildings);
        assert_eq!(county_yield(content, &state, tiny_id::county(&world, "alba-2")), Yield::default());
        assert_eq!(county_yield(content, &state, alba_1), Yield { tax: 700, manpower: 10_000, income: 0, upkeep: 100 });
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
