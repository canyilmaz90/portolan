//! Counties, the smallest piece of the world: their people, what they build, the regiments they train and the walls
//! they hold. A player runs them from their province (the UI's province panel); the sim keeps each county's own.
//!
//! - **Buildings** go in a county's slots, one construction at a time: paid for in money and needs up front, done
//!   after their days. A province's buildings stand in its capital county. Walls take no slot.
//! - **People** grow each month at peace and fed, faster with each building; they fall under siege, under occupation
//!   and in hunger. A county that grows gains slots.
//! - **Training:** regiments are trained in a county, more at once the more people it has, and join an army there.
//! - **Garrisons** hold walled counties: men for each level of walls and a share of the people, filling up month by
//!   month and worn down by a siege.
//!
//! The game starts with what such a place had built in 1490: its historical walls from its content, and about half
//! its slots by its size, what it leads and its land, as the buildings' start rules say, so there's room to build.

use crate::content::{BuildingScope, Capital, Content, Era};
use crate::event::Event;
use crate::fx;
use crate::ids::{BuildingId, CountyId, NationId, UnitId};
use crate::state::{Construction, State, Training};

/// The era the world is in: the renaissance until knowledge comes (M8).
pub const ERA: Era = Era::Renaissance;

/// People a county needs for each regiment it trains at once.
pub const PEOPLE_PER_REGIMENT: u32 = 25_000;

/// The county where a building of this scope goes for `county`: the county itself, or its province's capital.
fn home_of(state: &State, county: CountyId, scope: BuildingScope) -> CountyId {
    match scope {
        BuildingScope::County => county,
        BuildingScope::Province => {
            state.province(state.counties[county.index()].province).map_or(county, |p| p.capital)
        }
    }
}

/// The level of a county's walls, 0 to 3.
pub fn walls(content: &Content, state: &State, county: CountyId) -> u32 {
    state.counties[county.index()].buildings.iter().map(|b| content.buildings[b.index()].fort).max().unwrap_or(0)
}

/// A county's building slots: its own, and one more for each `pop_per_slot` people it has grown.
pub fn slots(content: &Content, state: &State, county: CountyId) -> u32 {
    let c = &content.counties[county.index()];
    let grown = state.counties[county.index()].pop.saturating_sub(c.pop) / content.rules.pop_per_slot.max(1);
    c.slots + grown.min(content.rules.max_new_slots)
}

/// Slots taken by buildings and the one under way; walls take none.
pub fn slots_used(content: &Content, state: &State, county: CountyId) -> u32 {
    let c = &state.counties[county.index()];
    let takes = |b: &BuildingId| content.buildings[b.index()].fort == 0;
    c.buildings.iter().filter(|b| takes(b)).count() as u32
        + c.construction.iter().filter(|x| takes(&x.building)).count() as u32
}

fn has(state: &State, county: CountyId, building: BuildingId) -> bool {
    let c = &state.counties[county.index()];
    c.buildings.contains(&building) || c.construction.is_some_and(|x| x.building == building)
}

/// "a farm", "an iron mine".
fn a(name: &str) -> String {
    let name = name.to_lowercase();
    format!("{} {name}", if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
}

/// Why a building can't stand in a county at all (a province's not in its capital, a harbor, the era, what it needs
/// there), whoever builds it and whatever they have; `Ok` if it can.
pub fn place_problem(content: &Content, state: &State, county: CountyId, building: BuildingId) -> Result<(), String> {
    let c = &content.counties[county.index()];
    let b = &content.buildings[building.index()];
    if b.scope == BuildingScope::Province {
        let home = home_of(state, county, b.scope);
        if home != county {
            let province = state.province(state.counties[county.index()].province).map_or("", |p| p.name.as_str());
            return Err(format!(
                "{} goes in {}, the capital of {province}",
                a(&b.name),
                content.counties[home.index()].name
            ));
        }
    }
    if has(state, county, building) {
        return Err(format!("{} already has {}", c.name, a(&b.name)));
    }
    if let Some(needs) = b.needs
        && !state.counties[county.index()].buildings.contains(&needs)
    {
        return Err(format!("{} needs {} first", a(&b.name), a(&content.buildings[needs.index()].name)));
    }
    if b.port && c.port.is_none() {
        return Err(format!("{} has no harbor", c.name));
    }
    if b.era > ERA {
        return Err(format!("{} can't be built in this age", a(&b.name)));
    }
    if let Some((resource, _)) = b.produces {
        let r = &content.resources[resource.index()];
        if r.era > ERA {
            return Err(format!("{} is of no use in this age", r.name));
        }
        if !c.has(resource) {
            return Err(format!("{} has no {}", c.name, r.name.to_lowercase()));
        }
    }
    if let Some(boost) = &b.boosts
        && !boost.resources.iter().any(|&r| c.has(r))
    {
        let names: Vec<String> =
            boost.resources.iter().map(|r| content.resources[r.index()].name.to_lowercase()).collect();
        return Err(format!("{} needs {} here", a(&b.name), names.join(" or ")));
    }
    Ok(())
}

/// Whether a building may stand in a county (as `place_problem`, without the words): quick enough to ask of every
/// building in every county.
pub fn fits(content: &Content, state: &State, county: CountyId, building: BuildingId) -> bool {
    let c = &content.counties[county.index()];
    let b = &content.buildings[building.index()];
    (b.scope == BuildingScope::County || home_of(state, county, b.scope) == county)
        && !(b.port && c.port.is_none())
        && b.era <= ERA
        && b.produces.is_none_or(|(r, _)| content.resources[r.index()].era <= ERA && c.has(r))
        && b.boosts.as_ref().is_none_or(|boost| boost.resources.iter().any(|&r| c.has(r)))
        && b.needs.is_none_or(|n| state.counties[county.index()].buildings.contains(&n))
        && !has(state, county, building)
}

/// Why `issuer` can't build in a county now; `Ok` if it can.
pub fn build_problem(
    content: &Content,
    state: &State,
    issuer: NationId,
    county: CountyId,
    building: BuildingId,
) -> Result<(), String> {
    let c = content.counties.get(county.index()).ok_or("unknown county")?;
    let b = content.buildings.get(building.index()).ok_or("unknown building")?;
    let s = &state.counties[county.index()];
    if s.holder != Some(issuer) {
        return Err(format!("you don't hold {}", c.name));
    }
    if s.occupier.is_some() {
        return Err(format!("the enemy holds {}", c.name));
    }
    if s.construction.is_some() {
        return Err(format!("{} is already building", c.name));
    }
    place_problem(content, state, county, building)?;
    if b.fort == 0 && slots_used(content, state, county) >= slots(content, state, county) {
        return Err(format!("{} has no free slot", c.name));
    }
    let nation = &state.nations[issuer.index()];
    if nation.treasury < b.cost {
        return Err(format!("{} costs {}", b.name, fx::format_money(b.cost)));
    }
    for &(r, amount) in &b.materials {
        let have = nation.stock[r.index()];
        if have < amount as i64 {
            let name = content.resources[r.index()].name.to_lowercase();
            return Err(format!("{} needs {amount} {name}; you have {have}", b.name));
        }
    }
    Ok(())
}

/// Starts a building that passed `build_problem`.
pub fn build(content: &Content, state: &mut State, issuer: NationId, county: CountyId, building: BuildingId) {
    let b = &content.buildings[building.index()];
    let nation = &mut state.nations[issuer.index()];
    nation.treasury -= b.cost;
    for &(r, amount) in &b.materials {
        nation.stock[r.index()] -= amount as i64;
    }
    state.counties[county.index()].construction = Some(Construction { building, done: state.day + b.build_days });
}

/// Stops a construction; part of the money comes back, the needs used don't.
pub fn cancel(content: &Content, state: &mut State, issuer: NationId, county: CountyId) {
    if let Some(c) = state.counties[county.index()].construction.take() {
        let cost = content.buildings[c.building.index()].cost;
        state.nations[issuer.index()].treasury += fx::of_pct(cost, content.rules.cancel_refund_pct as i64);
    }
}

/// Daily: constructions and trainings whose day has come are done. Trained regiments go to the county's holder, into
/// its army standing there or a new one.
pub fn construction(content: &Content, state: &mut State, events: &mut Vec<Event>) {
    let day = state.day;
    let mut trained = Vec::new();
    for (i, county) in state.counties.iter_mut().enumerate() {
        if let Some(c) = county.construction.filter(|c| c.done <= day) {
            county.construction = None;
            county.buildings.push(c.building);
            if let Some(nation) = county.holder {
                events.push(Event::BuildingDone { nation, county: CountyId::new(i), building: c.building });
            }
        }
        if let Some(t) = county.training.filter(|t| t.done <= day) {
            county.training = None;
            trained.push((CountyId::new(i), t));
        }
    }
    for (county, t) in trained {
        let Some(owner) = state.counties[county.index()].holder else { continue };
        let men = t.count * content.rules.regiment_men;
        match state.armies.iter_mut().find(|a| a.owner == owner && a.county == county && a.path.is_empty()) {
            Some(army) => {
                army.morale = (army.morale * army.men as i64 + crate::military::FULL_MORALE * men as i64)
                    / (army.men + men).max(1) as i64;
                army.units[t.unit.index()] += t.count;
                army.men += men;
            }
            None => {
                let mut units = vec![0; content.units.len()];
                units[t.unit.index()] = t.count;
                state.add_army(owner, county, units, men);
            }
        }
        events.push(Event::Trained { nation: owner, county, unit: t.unit, count: t.count });
    }
}

/// The most regiments a county trains at once: one for each `PEOPLE_PER_REGIMENT` people, at least one.
pub fn training_limit(state: &State, county: CountyId) -> u32 {
    (state.counties[county.index()].pop / PEOPLE_PER_REGIMENT).clamp(1, crate::military::MAX_TRAIN)
}

/// Why `issuer` can't train `count` regiments of a unit in a county now; `Ok` if it can.
pub fn train_problem(
    content: &Content,
    state: &State,
    issuer: NationId,
    county: CountyId,
    unit: UnitId,
    count: u32,
) -> Result<(), String> {
    let c = content.counties.get(county.index()).ok_or("unknown county")?;
    let u = content.units.get(unit.index()).ok_or("unknown unit")?;
    let s = &state.counties[county.index()];
    let name = u.name_for(issuer).to_lowercase();
    if s.holder != Some(issuer) {
        return Err(format!("you don't hold {}", c.name));
    }
    if s.occupier.is_some() || crate::military::enemy_in(state, issuer, county) {
        return Err(format!("the enemy holds {}", c.name));
    }
    if s.training.is_some() {
        return Err(format!("{} is already training", c.name));
    }
    if let Some(b) = u.building
        && !s.buildings.contains(&b)
    {
        return Err(format!("{name} train only where there are {}", content.buildings[b.index()].name.to_lowercase()));
    }
    let limit = training_limit(state, county);
    if !(1..=limit).contains(&count) {
        return Err(format!("{} trains 1 to {limit} regiments at once", c.name));
    }
    let nation = &state.nations[issuer.index()];
    let cost = u.cost * count as i64;
    if nation.treasury < cost {
        return Err(format!("{count} regiments of {name} cost {}", fx::format_money(cost)));
    }
    let men = (content.rules.regiment_men * count) as i64;
    if nation.manpower < men {
        return Err(format!("{count} regiments need {men} men; you can call up {}", nation.manpower.max(0)));
    }
    for &(r, amount) in &u.materials {
        let need = (amount * count) as i64;
        let have = nation.stock[r.index()];
        if have < need {
            let resource = content.resources[r.index()].name.to_lowercase();
            return Err(format!("{count} regiments of {name} need {need} {resource}; you have {have}"));
        }
    }
    Ok(())
}

/// Starts a training that passed `train_problem`: paid for and its men called up now.
pub fn train(content: &Content, state: &mut State, issuer: NationId, county: CountyId, unit: UnitId, count: u32) {
    let u = &content.units[unit.index()];
    let nation = &mut state.nations[issuer.index()];
    nation.treasury -= u.cost * count as i64;
    nation.manpower -= (content.rules.regiment_men * count) as i64;
    for &(r, amount) in &u.materials {
        nation.stock[r.index()] -= (amount * count) as i64;
    }
    state.counties[county.index()].training = Some(Training { unit, count, done: state.day + u.train_days });
}

/// A county's garrison at full strength: none without walls.
pub fn garrison_cap(content: &Content, state: &State, county: CountyId) -> u32 {
    let walls = walls(content, state, county);
    if walls == 0 {
        return 0;
    }
    let rules = &content.rules;
    walls * rules.garrison_per_wall + fx::of_bp(state.counties[county.index()].pop as i64, rules.garrison_pop_bp) as u32
}

/// Monthly: people grow or shrink, garrisons fill up.
pub fn monthly(content: &Content, state: &mut State, _events: &mut Vec<Event>) {
    let rules = &content.rules;
    for i in 0..state.counties.len() {
        let county = CountyId::new(i);
        let c = &state.counties[i];
        let besieged = c.siege.is_some();
        let hungry = c.holder.is_some_and(|h| state.nations[h.index()].hunger > 0);
        let bp = if besieged {
            -rules.siege_loss_bp
        } else if c.occupier.is_some() {
            -rules.occupation_loss_bp
        } else if hungry {
            -rules.hunger_loss_bp
        } else {
            rules.growth_bp + rules.building_growth_bp * c.buildings.len() as i64
        };
        let pop = c.pop as i64;
        state.counties[i].pop = (pop + fx::of_bp_rounded(pop, bp)).max(1) as u32;
        if !besieged {
            let cap = garrison_cap(content, state, county);
            let c = &mut state.counties[i];
            c.garrison = (c.garrison + cap.div_ceil(6)).min(cap.max(c.garrison));
        }
    }
}

/// What each county starts with: its buildings (if the rules say so) and a full garrison.
pub fn start(content: &Content, state: &mut State) {
    if content.rules.starting_buildings {
        for i in 0..state.counties.len() {
            let chosen = starting_buildings(content, state, CountyId::new(i));
            state.counties[i].buildings = chosen;
        }
    }
    for i in 0..state.counties.len() {
        state.counties[i].garrison = garrison_cap(content, state, CountyId::new(i));
    }
}

/// The buildings a county starts with, in the order they were chosen: its walls first, then by rank.
fn starting_buildings(content: &Content, state: &State, county: CountyId) -> Vec<BuildingId> {
    let c = &content.counties[county.index()];
    let of_nation =
        content.provinces[c.province.index()].holder.is_some_and(|h| content.nations[h.index()].capital == county);
    let of_province = of_nation || content.provinces[c.province.index()].capital == county;
    let leads = |capital: Capital| match capital {
        Capital::Province => of_province,
        Capital::Nation => of_nation,
    };
    let mut chosen: Vec<BuildingId> = Vec::new();
    // Walls: from the county's 1490 content, with the levels below it.
    let mut top = (c.walls > 0)
        .then(|| {
            BuildingId::all(content.buildings.len())
                .filter(|&b| {
                    let fort = content.buildings[b.index()].fort;
                    fort > 0 && fort <= c.walls
                })
                .max_by_key(|&b| (content.buildings[b.index()].fort, std::cmp::Reverse(b)))
        })
        .flatten();
    let mut walls = Vec::new();
    while let Some(b) = top {
        walls.push(b);
        top = content.buildings[b.index()].needs;
    }
    walls.reverse();
    chosen.extend(walls);
    // The rest by rank, until half the slots are built (always one left free).
    let richness = |b: BuildingId| content.buildings[b.index()].produces.map_or(0, |(r, _)| c.richness(r));
    let room = (c.slots.div_ceil(2)).min(c.slots.saturating_sub(1)).max(1) as usize;
    let mut candidates: Vec<BuildingId> = BuildingId::all(content.buildings.len())
        .filter(|&b| {
            let building = &content.buildings[b.index()];
            let Some(start) = &building.start else { return false };
            if building.fort > 0 || c.pop < start.pop || start.capital.is_some_and(|x| !leads(x)) {
                return false;
            }
            if building.produces.is_some() && richness(b) < start.richness {
                return false;
            }
            place_problem(content, state, county, b).is_ok()
        })
        .collect();
    candidates.sort_by_key(|&b| {
        (content.buildings[b.index()].start.as_ref().map_or(0, |s| s.rank), std::cmp::Reverse(richness(b)), b)
    });
    let mut ranks = Vec::new();
    let mut built = 0;
    for b in candidates {
        let rank = content.buildings[b.index()].start.as_ref().map_or(0, |s| s.rank);
        if built >= room {
            break;
        }
        if ranks.contains(&rank) {
            continue;
        }
        ranks.push(rank);
        chosen.push(b);
        built += 1;
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, Queued, apply, validate};
    use crate::military;
    use crate::state::War;
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn a_county_builds_in_its_slots_one_thing_at_a_time() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba = tiny_id::nation(&world, "alba");
        let county = tiny_id::county(&world, "alba-2");
        let (farm, walls) = (content.building("farm").unwrap(), content.building("walls").unwrap());
        let run = |state: &mut State, command: Command| {
            validate(content, state, alba, &command)?;
            apply(content, state, &Queued { day: state.day, issuer: alba, seq: 0, command }, &mut Vec::new());
            Ok::<(), String>(())
        };
        let mut events = Vec::new();
        let treasury = state.nations[alba.index()].treasury;
        run(&mut state, Command::Build { county, building: farm }).unwrap();
        assert_eq!(state.nations[alba.index()].treasury, treasury - 12_000);
        assert_eq!(
            run(&mut state, Command::Build { county, building: walls }),
            Err("Alba Two is already building".into())
        );
        // Cancelled, half comes back; built again, it's done after its 60 days.
        run(&mut state, Command::CancelBuild { county }).unwrap();
        assert_eq!(state.nations[alba.index()].treasury, treasury - 6_000);
        run(&mut state, Command::Build { county, building: farm }).unwrap();
        for _ in 0..60 {
            state.day += 1;
            construction(content, &mut state, &mut events);
        }
        assert_eq!(state.counties[county.index()].buildings, vec![farm]);
        assert!(matches!(events.last(), Some(Event::BuildingDone { .. })));
        assert_eq!(
            run(&mut state, Command::Build { county, building: farm }),
            Err("Alba Two already has a farm".into())
        );
        // Its farm makes 10 grain for each point of richness.
        assert_eq!(crate::economy::output(content, &state, county), vec![(crate::ids::ResourceId::new(0), 20)]);
        assert_eq!(
            run(&mut state, Command::Build { county: tiny_id::county(&world, "brem-1"), building: walls }),
            Err("you don't hold Brem One".into())
        );
    }

    #[test]
    fn counties_grow_in_peace_and_shrink_under_siege_and_gain_slots() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba_1 = tiny_id::county(&world, "alba-1");
        monthly(content, &mut state, &mut Vec::new());
        // 3 basis points of 100,000.
        assert_eq!(state.counties[alba_1.index()].pop, 100_030);
        state.counties[alba_1.index()].siege =
            Some(crate::state::Siege { by: tiny_id::nation(&world, "brem"), days: 1 });
        monthly(content, &mut state, &mut Vec::new());
        assert_eq!(state.counties[alba_1.index()].pop, 99_030);
        state.counties[alba_1.index()].pop = 145_000;
        assert_eq!(slots(content, &state, alba_1), 3 + 2);
    }

    #[test]
    fn walls_and_their_garrison_hold_off_a_small_siege() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let brem_2 = tiny_id::county(&world, "brem-2");
        state.counties[brem_2.index()].buildings.push(content.building("walls").unwrap());
        state.counties[brem_2.index()].garrison = garrison_cap(content, &state, brem_2);
        // 500 for its walls and half a percent of its 100,000 people.
        assert_eq!(state.counties[brem_2.index()].garrison, 1_000);
        // A level of walls makes the 30 days 52.
        assert_eq!(military::siege_days(content, &state, brem_2), 52);
        state.wars.push(War {
            id: crate::ids::WarId(0),
            attackers: vec![alba],
            defenders: vec![brem],
            start: 0,
            claim: None,
            losses: [0, 0],
        });
        state.armies.clear();
        let small = state.add_army(alba, brem_2, vec![0, 2], 2_000);
        let mut events = Vec::new();
        for _ in 0..60 {
            military::sieges(content, &mut state, &mut events);
        }
        assert_eq!(state.counties[brem_2.index()].occupier, None, "two to one can't invest the walls");
        state.army_mut(small).unwrap().men = 3_000;
        for _ in 0..52 {
            military::sieges(content, &mut state, &mut events);
        }
        assert_eq!(state.counties[brem_2.index()].occupier, Some(alba));
        assert_eq!(state.counties[brem_2.index()].garrison, 0);
    }

    #[test]
    fn a_province_building_stands_in_its_capital_county() {
        let world = tiny();
        let mut content = world.content.clone();
        content.buildings[0].scope = BuildingScope::Province;
        let state = State::start(&content, 1);
        let farm = content.building("farm").unwrap();
        assert_eq!(place_problem(&content, &state, tiny_id::county(&world, "alba-1"), farm), Ok(()));
        assert_eq!(
            place_problem(&content, &state, tiny_id::county(&world, "alba-2"), farm),
            Err("a farm goes in Alba One, the capital of Alba North".into())
        );
    }

    #[test]
    fn counties_start_with_the_walls_their_content_gives() {
        let world = tiny();
        let mut content = world.content.clone();
        content.rules.starting_buildings = true;
        let w1 = content.building("walls").unwrap();
        let mut stone = content.buildings[w1.index()].clone();
        stone.id = "walls-2".into();
        stone.name = "Stone walls".into();
        stone.fort = 2;
        stone.needs = Some(w1);
        let w2 = BuildingId::new(content.buildings.len());
        content.buildings.push(stone);
        let mut citadel = content.buildings[w1.index()].clone();
        citadel.id = "walls-3".into();
        citadel.name = "Citadel".into();
        citadel.fort = 3;
        citadel.needs = Some(w2);
        let w3 = BuildingId::new(content.buildings.len());
        content.buildings.push(citadel);

        let alba_1 = tiny_id::county(&world, "alba-1");
        let alba_2 = tiny_id::county(&world, "alba-2");
        let alba_3 = tiny_id::county(&world, "alba-3");
        let brem_1 = tiny_id::county(&world, "brem-1");
        // Even a nation's capital starts unwalled if content says 0, and small counties get their historical walls.
        content.counties[alba_1.index()].walls = 0;
        content.counties[alba_1.index()].pop = 2_000_000;
        content.counties[alba_2.index()].walls = 1;
        content.counties[alba_2.index()].pop = 5_000;
        content.counties[alba_3.index()].walls = 2;
        content.counties[alba_3.index()].pop = 5_000;
        content.counties[brem_1.index()].walls = 3;
        content.counties[brem_1.index()].pop = 5_000;

        let state = State::start(&content, 1);
        assert_eq!(walls(&content, &state, alba_1), 0);
        assert_eq!(state.counties[alba_1.index()].buildings, vec![]);
        assert_eq!(walls(&content, &state, alba_2), 1);
        assert_eq!(state.counties[alba_2.index()].buildings, vec![w1]);
        assert_eq!(walls(&content, &state, alba_3), 2);
        assert_eq!(state.counties[alba_3.index()].buildings, vec![w1, w2]);
        assert_eq!(walls(&content, &state, brem_1), 3);
        assert_eq!(state.counties[brem_1.index()].buildings, vec![w1, w2, w3]);
    }
}
