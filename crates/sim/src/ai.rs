//! Orders for the nations no one plays. The AI keeps no memory: it reads the state a player sees and gives orders
//! through the same commands, checked by the same `validate`, so a game with AI nations saves and replays like any
//! other. It is deterministic: its few choices by chance draw from the game's seed.
//!
//! Each nation thinks every `THINK_EVERY` days, nations staggered across the days:
//! - **Money and men:** it keeps as many regiments as most of its tax pays for (more in war, and more again from
//!   savings) and its manpower allows, trains them in its most populous counties in its template's mix (building the
//!   stables and foundry its units need at its capital), and disbands when in debt.
//! - **Building:** with money to spare, it starts the building that pays for itself soonest in its counties.
//! - **War:** a nation at peace may declare war for a claim on a neighboring realm it far outmatches, counting the
//!   target's allies and the realms angry enough at it to join (claims.rs); some nations are bolder than others. Now
//!   and then it fabricates a claim on a weaker neighbor's richest county. A leader makes peace when the score lets it
//!   take what it occupies (claimed counties first), or gives up land when it is losing.
//! - **Alliances:** a nation with a much stronger neighbor seeks an ally that also borders it.
//! - **Armies:** at war, each army attacks an enemy army it can beat in or near its realm, or else besieges the
//!   nearest enemy county; with no enemy in reach, it asks the realm in the way for military access. A broken army
//!   falls back home. At peace, armies gather at the capital.

use crate::command::{Command, validate};
use crate::content::Content;
use crate::economy;
use crate::fx;
use crate::ids::{BuildingId, CountyId, NationId};
use crate::military::{self, Blocker, FULL_MORALE, Reach};
use crate::rng::Rng;
use crate::state::{State, pair};
use crate::{claims, counties, war};

/// Days between a nation's turns to think.
pub const THINK_EVERY: u32 = 5;
/// A nation at peace considers war on one turn in this many.
const WAR_ODDS: u32 = 150;
/// How far (days of marching) an army looks for its next target.
const LOOK_DAYS: u32 = 120;
/// The longest a building may take to pay for itself for the AI to build it.
const PAYBACK_MONTHS: i64 = 120;

/// What every AI nation's turn on one day reads, worked out once for the day.
pub struct View {
    /// Pairs of realm heads whose land touches.
    pub borders: Vec<(NationId, NationId)>,
    /// Each realm's men under arms and manpower, by its head.
    pub strengths: Vec<i64>,
    /// Each nation's month in money.
    pub budgets: Vec<economy::Budget>,
}

impl View {
    pub fn new(content: &Content, state: &State) -> Self {
        Self {
            borders: war::borders(content, state),
            strengths: war::strengths(state),
            budgets: state.nations.iter().map(|n| n.budget).collect(),
        }
    }

    fn borders(&self, a: NationId, b: NationId) -> bool {
        self.borders.binary_search(&pair(a, b)).is_ok()
    }
}

/// Whether the nation thinks today.
pub fn thinks_today(nation: NationId, day: u32) -> bool {
    nation.0 % THINK_EVERY == day % THINK_EVERY
}

/// A nation's orders for today, each valid against the state as it stands.
pub fn orders(content: &Content, state: &State, view: &View, nation: NationId) -> Vec<Command> {
    if state.holdings_of(nation).next().is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let give = |command: Command, out: &mut Vec<Command>| {
        if validate(content, state, nation, &command).is_ok() {
            out.push(command);
        }
    };
    for command in diplomacy(content, state, view, nation) {
        give(command, &mut out);
    }
    // A peace changes where armies may go: they wait for the next turn.
    if out.iter().any(|c| matches!(c, Command::MakePeace { .. })) {
        return out;
    }
    for command in money(content, state, view, nation) {
        give(command, &mut out);
    }
    if let Some(command) = construction(content, state, view, nation) {
        give(command, &mut out);
    }
    for command in armies(content, state, nation) {
        give(command, &mut out);
    }
    out
}

/// The regiments a nation keeps: what most of its tax pays for (all of it at war), and as many more as its savings
/// would keep for ten years, at its template's upkeep.
fn regiment_goal(content: &Content, state: &State, view: &View, nation: NationId) -> i64 {
    let budget = &view.budgets[nation.index()];
    let income = budget.tax + budget.tribute_in - budget.tribute_out;
    let pct = if state.at_war(nation) { 95 } else { 60 };
    let upkeep = military::template_upkeep(content, &content.nations[nation.index()].template).max(1);
    let savings = state.nations[nation.index()].treasury.max(0) / (upkeep * 120);
    fx::of_pct(income, pct) / upkeep + savings
}

/// How many counties train at once for the AI.
const TRAINING_COUNTIES: usize = 3;

fn money(content: &Content, state: &State, view: &View, nation: NationId) -> Vec<Command> {
    let rules = &content.rules;
    let n = &state.nations[nation.index()];
    let mine: Vec<_> = state.armies.iter().filter(|a| a.owner == nation).collect();
    if n.treasury < 0 && view.budgets[nation.index()].balance() < 0 {
        // In debt and losing money: the smallest army goes.
        return mine
            .iter()
            .min_by_key(|a| (a.regiments(), a.id))
            .map(|a| Command::DisbandArmy { army: a.id })
            .into_iter()
            .collect();
    }
    // What it has and is training, by unit.
    let mut have = vec![0i64; content.units.len()];
    for a in &mine {
        for (t, &k) in a.units.iter().enumerate() {
            have[t] += k as i64;
        }
    }
    let mut free: Vec<CountyId> = Vec::new();
    for county in state.holdings_of(nation) {
        match state.counties[county.index()].training {
            Some(t) => have[t.unit.index()] += t.count as i64,
            None => free.push(county),
        }
    }
    let goal = regiment_goal(content, state, view, nation);
    let total: i64 = have.iter().sum();
    let mut short = goal - total;
    if short <= 0 {
        return Vec::new();
    }
    // The most populous free counties train, each the unit furthest below the template's share that it can.
    free.sort_by_key(|c| (std::cmp::Reverse(state.counties[c.index()].pop), *c));
    let template = &content.nations[nation.index()].template;
    let want = military::by_template(template, goal.max(0) as u32);
    let (mut money, mut men) = (n.treasury, n.manpower);
    let mut stock = n.stock.clone();
    let mut out = Vec::new();
    for county in free.into_iter().take(TRAINING_COUNTIES * 4) {
        if out.len() >= TRAINING_COUNTIES || short <= 0 {
            break;
        }
        let built = &state.counties[county.index()].buildings;
        let unit = (0..content.units.len())
            .filter(|&u| want[u] as i64 > have[u])
            .filter(|&u| content.units[u].building.is_none_or(|b| built.contains(&b)))
            .max_by_key(|&u| (want[u] as i64 - have[u], std::cmp::Reverse(u)));
        let Some(u) = unit else { continue };
        let kind = &content.units[u];
        let mut count = (want[u] as i64 - have[u]).min(short).min(counties::training_limit(state, county) as i64);
        count = count.min(money / kind.cost.max(1)).min(men / rules.regiment_men as i64);
        for &(r, amount) in &kind.materials {
            count = count.min(stock[r.index()] / amount.max(1) as i64);
        }
        if count < 1 {
            continue;
        }
        money -= kind.cost * count;
        men -= rules.regiment_men as i64 * count;
        for &(r, amount) in &kind.materials {
            stock[r.index()] -= amount as i64 * count;
        }
        have[u] += count;
        short -= count;
        out.push(Command::Train { county, unit: crate::ids::UnitId::new(u), count: count as u32 });
    }
    out
}

/// The building that pays for itself soonest in the nation's counties, if it can spare the money: at peace, keeping a
/// year of its regiments' upkeep; at war, only from twice the cost.
fn construction(content: &Content, state: &State, view: &View, nation: NationId) -> Option<Command> {
    // Once a month: its first turn of the month.
    if crate::calendar::date_of(state.day).day > THINK_EVERY {
        return None;
    }
    let treasury = state.nations[nation.index()].treasury;
    let reserve = view.budgets[nation.index()].upkeep * 12;
    let spare = if state.at_war(nation) { treasury / 2 } else { treasury - reserve };
    if spare <= 0 {
        return None;
    }
    let stock = &state.nations[nation.index()].stock;
    // A building its template's units need and none of its counties has: at its capital first.
    let capital = content.nations[nation.index()].capital;
    if state.counties[capital.index()].holder == Some(nation) {
        let template = &content.nations[nation.index()].template;
        let needed = content.units.iter().zip(template).filter(|(_, s)| **s > 0).filter_map(|(u, _)| u.building);
        for b in needed {
            let anywhere = state.holdings_of(nation).any(|c| {
                let c = &state.counties[c.index()];
                c.buildings.contains(&b) || c.construction.is_some_and(|x| x.building == b)
            });
            if !anywhere && content.buildings[b.index()].cost <= spare {
                return Some(Command::Build { county: capital, building: b });
            }
        }
    }
    // The people of each of its provinces, for the buildings that raise their tax.
    let mut province_pop = vec![0i64; state.provinces.len()];
    for county in state.holdings_of(nation) {
        province_pop[state.counties[county.index()].province.index()] += state.counties[county.index()].pop as i64;
    }
    let mut best: Option<(i64, CountyId, BuildingId)> = None;
    for county in state.holdings_of(nation) {
        let c = &state.counties[county.index()];
        if c.occupier.is_some() || c.construction.is_some() {
            continue;
        }
        let full = counties::slots_used(content, state, county) >= counties::slots(content, state, county);
        for &id in &content.buildable[county.index()] {
            let b = &content.buildings[id.index()];
            // The cheap checks first; walls and buildings that earn nothing here are left to players.
            if b.cost > spare || b.fort > 0 || full || c.buildings.contains(&id) {
                continue;
            }
            if b.materials.iter().any(|&(r, n)| stock[r.index()] < n as i64)
                || !counties::fits(content, state, county, id)
            {
                continue;
            }
            let worth = monthly_worth(content, state, &province_pop, county, b) - b.upkeep;
            if worth <= 0 {
                continue;
            }
            let months = b.cost / worth;
            if months <= PAYBACK_MONTHS && best.is_none_or(|(m, _, _)| months < m) {
                best = Some((months, county, id));
            }
        }
    }
    best.map(|(_, county, building)| Command::Build { county, building })
}

/// What a building would bring its county each month, in money: its own earnings, what it makes (needs at a quarter
/// of their value, as they sell when spare), and the tax it raises in its county or its province.
fn monthly_worth(
    content: &Content,
    state: &State,
    province_pop: &[i64],
    county: CountyId,
    b: &crate::content::Building,
) -> i64 {
    let c = &content.counties[county.index()];
    let value = |r: crate::ids::ResourceId, amount: i64| {
        let resource = &content.resources[r.index()];
        if resource.kind == crate::content::ResourceKind::Need {
            amount * resource.value / 4
        } else {
            amount * resource.value
        }
    };
    let pop = state.counties[county.index()].pop as i64;
    let mut worth = fx::mul_div(b.income, pop, 10_000);
    if let Some((r, per)) = b.produces {
        worth += value(r, (per * c.richness(r)) as i64);
    }
    if let Some(boost) = &b.boosts {
        for (r, amount) in economy::output(content, state, county) {
            if boost.resources.contains(&r) {
                worth += value(r, fx::of_pct(amount, boost.pct as i64));
            }
        }
    }
    if b.tax_pct > 0 {
        let pop = match b.scope {
            crate::content::BuildingScope::Province => province_pop[state.counties[county.index()].province.index()],
            crate::content::BuildingScope::County => pop,
        };
        worth += fx::of_pct(economy::tax_of_pop(content, pop), b.tax_pct as i64);
    }
    worth
}

fn diplomacy(content: &Content, state: &State, view: &View, nation: NationId) -> Vec<Command> {
    if state.nations[nation.index()].overlord.is_some() {
        return Vec::new();
    }
    let mut out = Vec::new();
    // Peace in the wars it leads.
    for w in state.wars.iter().filter(|w| w.attackers[0] == nation || w.defenders[0] == nation) {
        if let Some(command) = peace(content, state, w, nation) {
            out.push(command);
        }
    }
    if state.at_war(nation) || !out.is_empty() {
        return out;
    }
    let strength = view.strengths[nation.index()];
    let heads: Vec<NationId> = NationId::all(state.nations.len())
        .filter(|&r| r != nation && state.nations[r.index()].overlord.is_none() && view.borders(nation, r))
        .collect();
    // War: now and then, for a claim on a neighbor it outmatches three to two, counting the neighbor's allies and the
    // realms angry enough at itself to join. Its temperament (from the seed) makes it bolder or meeker.
    let temperament = Rng::stream(state.seed, "ai-temperament", &[nation.0 as u64]).below(3);
    let odds = [WAR_ODDS * 2, WAR_ODDS, WAR_ODDS / 2][temperament as usize];
    let mut rng = Rng::stream(state.seed, "ai-war", &[state.day as u64, nation.0 as u64]);
    let tired = state.nations[nation.index()].exhaustion > 1_000;
    let coalition: i64 = claims::coalition_against(state, nation).iter().map(|&n| view.strengths[n.index()]).sum();
    let defense = |r: NationId| -> i64 {
        view.strengths[r.index()]
            + coalition
            + state.allies_of(r).filter(|&a| !state.allied(a, nation)).map(|a| view.strengths[a.index()]).sum::<i64>()
    };
    if !tired && state.nations[nation.index()].treasury >= 0 && rng.below(odds) == 0 {
        let target = heads
            .iter()
            .copied()
            .filter(|&r| defense(r) * 3 < strength * 2)
            .filter_map(|r| {
                // Its claim on the target's most populous county it knows of (the fog of war binds the AI too).
                let claim = claims::claims_on(content, state, nation, r)
                    .into_iter()
                    .filter(|c| state.knowledge[nation.index()].knows(*c))
                    .max_by_key(|c| (content.counties[c.index()].pop, std::cmp::Reverse(*c)))?;
                war::declare_problem(content, state, nation, r, Some(claim)).is_ok().then_some((r, claim))
            })
            .min_by_key(|&(r, _)| (defense(r), r));
        if let Some((target, claim)) = target {
            out.push(Command::DeclareWar { target, claim: Some(claim) });
            return out;
        }
    }
    // Claims: on its turn now and then, its clerks set to the richest county of a weaker neighbor it has no claim on.
    if state.nations[nation.index()].fabricating.is_none()
        && state.nations[nation.index()].treasury >= 3 * claims::FABRICATE_COST
        && rng.below(odds / 6 + 1) == 0
    {
        let realm = state.realm_of(nation);
        let county = (0..state.counties.len())
            .map(CountyId::new)
            .filter(|&c| {
                state.counties[c.index()].holder.is_some_and(|h| {
                    let r = state.realm_of(h);
                    r != realm && heads.contains(&r) && defense(r) * 3 < strength * 2
                })
            })
            .filter(|&c| {
                claims::borders_realm(content, state, nation, c)
                    && !claims::has_claim(content, state, nation, c)
                    && state.knowledge[nation.index()].knows(c)
            })
            .max_by_key(|c| (content.counties[c.index()].pop, std::cmp::Reverse(*c)));
        if let Some(county) = county {
            out.push(Command::FabricateClaim { county });
        }
    }
    // Alliances against a neighbor much stronger than itself.
    if state.allies_of(nation).count() < 2 {
        let threat = heads
            .iter()
            .copied()
            .filter(|&r| view.strengths[r.index()] > strength * 3 / 2)
            .max_by_key(|&r| (view.strengths[r.index()], r));
        if let Some(threat) = threat {
            let ally = NationId::all(state.nations.len())
                .filter(|&a| {
                    a != nation && a != threat && state.nations[a.index()].overlord.is_none() && view.borders(a, threat)
                })
                .filter(|&a| war::alliance_problem(content, state, nation, a).is_ok())
                .max_by_key(|&a| (view.strengths[a.index()], a));
            if let Some(ally) = ally {
                out.push(Command::ProposeAlliance { with: ally });
            }
        }
    }
    out
}

/// The peace a war's leader offers today, if any: the land it occupies that the score pays for, the most populous
/// first; or, losing, the land the enemy occupies (or a white peace) once the enemy would take it.
fn peace(content: &Content, state: &State, w: &crate::state::War, nation: NationId) -> Option<Command> {
    let side = w.side_of(nation)?;
    let months = (state.day - w.start) / 30;
    let terms = |counties: Vec<CountyId>, subjugate| Command::MakePeace { war: w.id, counties, subjugate };
    let value = |counties: &[CountyId], subjugate| {
        war::value_peace(content, state, nation, &war::Terms { war: w.id, counties, subjugate }).ok()
    };
    let base = value(&[], false)?;
    let mine = base.acceptance;
    // Winning: take what it occupies, as much as the score pays for; or make the enemy a subject when it holds it all.
    if mine >= 2_500 || (mine > 500 && months >= 18) {
        let mut taken: Vec<CountyId> = (0..state.counties.len())
            .map(CountyId::new)
            .filter(|&c| {
                let county = &state.counties[c.index()];
                county.holder.and_then(|h| w.side_of(h)) == Some(side.other())
                    && county.occupier.is_some_and(|o| w.side_of(o) == Some(side))
                    && state.knowledge[nation.index()].knows(c)
            })
            .collect();
        taken.sort_by_key(|&c| {
            let claimed = claims::has_claim(content, state, nation, c);
            (std::cmp::Reverse(claimed), std::cmp::Reverse(content.counties[c.index()].pop), c)
        });
        if mine >= 9_000 && value(&[], true).is_some_and(|v| v.cost <= v.acceptance) {
            return Some(terms(Vec::new(), true));
        }
        let mut chosen = Vec::new();
        for c in taken {
            chosen.push(c);
            if value(&chosen, false).is_none_or(|v| v.cost > v.acceptance) {
                chosen.pop();
            }
        }
        if !chosen.is_empty() {
            return Some(terms(chosen, false));
        }
    }
    // Losing or worn out: a white peace if they'll have it, else the land they occupy.
    let worn = state.nations[nation.index()].exhaustion >= 4_000 || months >= 36;
    if mine < -3_000 || worn {
        if base.cost <= base.acceptance {
            return Some(terms(Vec::new(), false));
        }
        let mut given: Vec<CountyId> = (0..state.counties.len())
            .map(CountyId::new)
            .filter(|&c| {
                let county = &state.counties[c.index()];
                county.holder.and_then(|h| w.side_of(h)) == Some(side)
                    && county.occupier.is_some_and(|o| w.side_of(o) == Some(side.other()))
                    && state.knowledge[nation.index()].knows(c)
            })
            .collect();
        given.sort_by_key(|c| (content.counties[c.index()].pop, *c));
        let mut chosen = Vec::new();
        for c in given {
            chosen.push(c);
            if value(&chosen, false).is_some_and(|v| v.cost <= v.acceptance) {
                return Some(terms(chosen, false));
            }
        }
    }
    None
}

fn armies(content: &Content, state: &State, nation: NationId) -> Vec<Command> {
    let mut out = Vec::new();
    let mine: Vec<&crate::state::Army> = state.armies.iter().filter(|a| a.owner == nation).collect();
    // Armies standing together merge.
    for (k, a) in mine.iter().enumerate() {
        if let Some(b) = mine[..k].iter().find(|b| b.county == a.county && b.path.is_empty() && a.path.is_empty()) {
            out.push(Command::MergeArmies { into: b.id, from: a.id });
            return out;
        }
    }
    let capital = content.nations[nation.index()].capital;
    let realm = state.realm_of(nation);
    if !state.at_war(nation) {
        // At peace: to the capital.
        for army in mine {
            if army.county != capital && army.path.last() != Some(&capital) {
                out.push(Command::MoveArmy { army: army.id, to: capital });
            }
        }
        return out;
    }
    // The enemy's men in each county.
    let mut enemy_men = vec![0u32; state.counties.len()];
    for e in state.armies.iter().filter(|e| state.hostile(nation, e.owner)) {
        enemy_men[e.county.index()] += e.men;
    }
    let home = |c: CountyId| state.counties[c.index()].holder.is_some_and(|h| state.realm_of(h) == realm);
    let mut asked = false;
    for army in mine {
        if enemy_men[army.county.index()] > 0 {
            continue;
        }
        let reach = Reach::new(content, state, nation, army.county, LOOK_DAYS);
        // Broken: back to its realm's nearest county with no enemy, to recover.
        if army.morale < FULL_MORALE / 3 {
            let away = !home(army.county) || army.path.last().is_some_and(|&c| !home(c));
            if away
                && let Some(refuge) = nearest(&reach, |c| {
                    home(c) && enemy_men[c.index()] == 0 && state.knowledge[nation.index()].knows(c)
                })
            {
                out.push(Command::MoveArmy { army: army.id, to: refuge });
            }
            continue;
        }
        // An enemy army it can beat, the nearest; else the nearest enemy county to besiege, with no enemy army much
        // stronger than this one in it. It only picks counties it knows (its knowledge, the fog of war).
        let knows = |c: CountyId| state.knowledge[nation.index()].knows(c);
        let beatable = |c: CountyId| enemy_men[c.index()] * 5 <= army.men * 4;
        let prey = nearest(&reach, |c| enemy_men[c.index()] > 0 && beatable(c) && knows(c));
        let goal = prey.or_else(|| {
            nearest(&reach, |c| {
                state.controller(c).is_some_and(|o| state.hostile(nation, o)) && beatable(c) && knows(c)
            })
        });
        match goal {
            Some(goal) if army.path.last() != Some(&goal) && army.county != goal => {
                out.push(Command::MoveArmy { army: army.id, to: goal });
            }
            Some(_) => {}
            // Nothing in reach: ask the realm in the way to the nearest enemy land for access, once a turn.
            None if !asked && state.nations[nation.index()].overlord.is_none() => {
                let open = Reach::open(content, army.county, LOOK_DAYS);
                let enemy = nearest(&open, |c| {
                    state.controller(c).is_some_and(|o| state.hostile(nation, o))
                        && state.knowledge[nation.index()].knows(c)
                });
                if let Some(Blocker::Realm(host)) =
                    enemy.and_then(|to| military::blocker(content, state, nation, army.county, to))
                {
                    out.push(Command::RequestAccess { from: host });
                    asked = true;
                }
            }
            None => {}
        }
    }
    out
}

/// The nearest reached county that passes `wanted`, ties by id.
fn nearest(reach: &Reach, wanted: impl Fn(CountyId) -> bool) -> Option<CountyId> {
    (0..reach.days.len())
        .map(CountyId::new)
        .filter(|&c| reach.reaches(c) && wanted(c))
        .min_by_key(|&c| (reach.days[c.index()], c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn a_nation_at_war_marches_on_the_enemy_and_besieges_it() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let n = |id| tiny_id::nation(&world, id);
        let (alba, brem) = (n("alba"), n("brem"));
        war::declare(content, &mut state, alba, brem, None, &mut Vec::new());
        state.armies.retain(|a| a.owner == alba);
        let view = View::new(content, &state);
        let orders = orders(content, &state, &view, alba);
        let to = tiny_id::county(&world, "brem-2");
        // Brem-2 is nearer by the wilds than Brem-1 across the strait.
        assert!(orders.contains(&Command::MoveArmy { army: state.armies[0].id, to }), "{orders:?}");
    }

    #[test]
    fn the_ai_only_targets_counties_its_nation_knows() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let n = |id| tiny_id::nation(&world, id);
        let (alba, brem) = (n("alba"), n("brem"));
        let brem_2 = tiny_id::county(&world, "brem-2");
        war::declare(content, &mut state, alba, brem, None, &mut Vec::new());
        state.armies.retain(|a| a.owner == alba);
        // Forget everything the war taught it but one enemy county: the AI may still march only there.
        state.knowledge[alba.index()] = crate::state::Knowledge::empty(state.counties.len());
        state.knowledge[alba.index()].learn(brem_2);
        let view = View::new(content, &state);
        let orders = orders(content, &state, &view, alba);
        let known = |county: CountyId| state.knowledge[alba.index()].knows(county);
        for command in &orders {
            let counties: Vec<CountyId> = match command {
                Command::MoveArmy { to, .. } => vec![*to],
                Command::FabricateClaim { county } => vec![*county],
                Command::DeclareWar { claim, .. } => claim.iter().copied().collect(),
                Command::MakePeace { counties, .. } => counties.clone(),
                _ => Vec::new(),
            };
            for county in counties {
                assert!(
                    known(county),
                    "the AI picked the unknown {}: {command:?}",
                    content.counties[county.index()].name
                );
            }
        }
        assert!(orders.contains(&Command::MoveArmy { army: state.armies[0].id, to: brem_2 }), "{orders:?}");
    }
}
