//! Towns: where a county's people live, what they build and the walls they hold.
//!
//! - **Buildings** go in a town's slots, one construction at a time: paid for in money and needs up front, done after
//!   their days. A county's buildings stand in its capital town, a province's in its capital county's. Walls take no
//!   slot.
//! - **People** grow each month at peace and fed, faster with each building; they fall under siege, under occupation
//!   and in hunger. A town that grows gains slots.
//! - **Garrisons** hold walled towns: men for each level of walls and a share of the people, filling up month by month
//!   and worn down by a siege.
//!
//! The game starts with what such a place had built in 1483, by its size, what it leads and its land, as the
//! buildings' start rules say: about half its slots, so there's room to build.

use crate::content::{BuildingScope, Capital, Content, Era};
use crate::event::Event;
use crate::fx;
use crate::ids::{BuildingId, CountyId, NationId, TownId, UnitId};
use crate::state::{Construction, State, Training};

/// The era the world is in: the renaissance until knowledge comes (M8).
pub const ERA: Era = Era::Renaissance;

/// The town that leads a county.
pub fn seat(content: &Content, county: CountyId) -> TownId {
    content.counties[county.index()].capital
}

/// The town where a building of this scope goes for `town`'s county or province.
fn home_of(content: &Content, state: &State, town: TownId, scope: BuildingScope) -> TownId {
    let county = content.towns[town.index()].county;
    match scope {
        BuildingScope::Town => town,
        BuildingScope::County => seat(content, county),
        BuildingScope::Province => {
            let province = state.counties[county.index()].province;
            state.province(province).map_or(town, |p| seat(content, p.capital))
        }
    }
}

/// The level of a town's walls, 0 to 3.
pub fn walls(content: &Content, state: &State, town: TownId) -> u32 {
    state.towns[town.index()].buildings.iter().map(|b| content.buildings[b.index()].fort).max().unwrap_or(0)
}

/// A town's building slots: its own, and one more for each `pop_per_slot` people it has grown.
pub fn slots(content: &Content, state: &State, town: TownId) -> u32 {
    let t = &content.towns[town.index()];
    let grown = state.towns[town.index()].pop.saturating_sub(t.pop) / content.rules.pop_per_slot.max(1);
    t.slots + grown.min(content.rules.max_new_slots)
}

/// Slots taken by buildings and the one under way; walls take none.
pub fn slots_used(content: &Content, state: &State, town: TownId) -> u32 {
    let t = &state.towns[town.index()];
    let takes = |b: &BuildingId| content.buildings[b.index()].fort == 0;
    t.buildings.iter().filter(|b| takes(b)).count() as u32
        + t.construction.iter().filter(|c| takes(&c.building)).count() as u32
}

fn has(state: &State, town: TownId, building: BuildingId) -> bool {
    let t = &state.towns[town.index()];
    t.buildings.contains(&building) || t.construction.is_some_and(|c| c.building == building)
}

/// Why a building can't stand in a town at all (its scope, a port, the era, what it needs there), whoever builds it
/// and whatever they have; `Ok` if it can.
pub fn place_problem(content: &Content, state: &State, town: TownId, building: BuildingId) -> Result<(), String> {
    let t = &content.towns[town.index()];
    let b = &content.buildings[building.index()];
    let a = |name: &str| {
        let name = name.to_lowercase();
        format!("{} {name}", if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
    };
    if b.scope != BuildingScope::Town {
        let home = home_of(content, state, town, b.scope);
        let whole = match b.scope {
            BuildingScope::Province => {
                let p = state.counties[t.county.index()].province;
                state.province(p).map_or_else(String::new, |p| p.name.clone())
            }
            _ => content.counties[t.county.index()].name.clone(),
        };
        if home != town {
            return Err(format!("{} goes in {}, the capital of {whole}", a(&b.name), content.towns[home.index()].name));
        }
    }
    if has(state, town, building) {
        return Err(format!("{} already has {}", t.name, a(&b.name)));
    }
    if let Some(needs) = b.needs
        && !state.towns[town.index()].buildings.contains(&needs)
    {
        return Err(format!("{} needs {} first", a(&b.name), a(&content.buildings[needs.index()].name)));
    }
    if b.port && !t.port {
        return Err(format!("{} isn't a port", t.name));
    }
    if b.era > ERA {
        return Err(format!("{} can't be built in this age", a(&b.name)));
    }
    if let Some((resource, _)) = b.produces {
        let r = &content.resources[resource.index()];
        if r.era > ERA {
            return Err(format!("{} is of no use in this age", r.name));
        }
        if !t.resources.iter().any(|&(x, _)| x == resource) {
            return Err(format!("{} has no {}", t.name, r.name.to_lowercase()));
        }
    }
    if let Some(boost) = &b.boosts
        && !boost.resources.iter().any(|x| t.resources.iter().any(|&(r, _)| r == *x))
    {
        let names: Vec<String> =
            boost.resources.iter().map(|r| content.resources[r.index()].name.to_lowercase()).collect();
        return Err(format!("{} needs {} here", a(&b.name), names.join(" or ")));
    }
    Ok(())
}

/// Whether a building may stand in a town (as `place_problem`, without the words): quick enough to ask of every
/// building in every town.
pub fn fits(content: &Content, state: &State, town: TownId, building: BuildingId) -> bool {
    let t = &content.towns[town.index()];
    let b = &content.buildings[building.index()];
    (b.scope == BuildingScope::Town || home_of(content, state, town, b.scope) == town)
        && !(b.port && !t.port)
        && b.era <= ERA
        && b.produces
            .is_none_or(|(r, _)| content.resources[r.index()].era <= ERA && t.resources.iter().any(|&(x, _)| x == r))
        && b.boosts
            .as_ref()
            .is_none_or(|boost| boost.resources.iter().any(|x| t.resources.iter().any(|&(r, _)| r == *x)))
        && b.needs.is_none_or(|n| state.towns[town.index()].buildings.contains(&n))
        && !has(state, town, building)
}

/// Why `issuer` can't build in a town now; `Ok` if it can.
pub fn build_problem(
    content: &Content,
    state: &State,
    issuer: NationId,
    town: TownId,
    building: BuildingId,
) -> Result<(), String> {
    let t = content.towns.get(town.index()).ok_or("unknown town")?;
    let b = content.buildings.get(building.index()).ok_or("unknown building")?;
    let county = &state.counties[t.county.index()];
    if county.holder != Some(issuer) {
        return Err(format!("you don't hold {}", t.name));
    }
    if county.occupier.is_some() {
        return Err(format!("the enemy holds {}", t.name));
    }
    if state.towns[town.index()].construction.is_some() {
        return Err(format!("{} is already building", t.name));
    }
    place_problem(content, state, town, building)?;
    if b.fort == 0 && slots_used(content, state, town) >= slots(content, state, town) {
        return Err(format!("{} has no free slot", t.name));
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
pub fn build(content: &Content, state: &mut State, issuer: NationId, town: TownId, building: BuildingId) {
    let b = &content.buildings[building.index()];
    let nation = &mut state.nations[issuer.index()];
    nation.treasury -= b.cost;
    for &(r, amount) in &b.materials {
        nation.stock[r.index()] -= amount as i64;
    }
    state.towns[town.index()].construction = Some(Construction { building, done: state.day + b.build_days });
}

/// Stops a construction; part of the money comes back, the needs used don't.
pub fn cancel(content: &Content, state: &mut State, issuer: NationId, town: TownId) {
    if let Some(c) = state.towns[town.index()].construction.take() {
        let cost = content.buildings[c.building.index()].cost;
        state.nations[issuer.index()].treasury += fx::of_pct(cost, content.rules.cancel_refund_pct as i64);
    }
}

/// Daily: constructions and trainings whose day has come are done. Trained regiments go to the county's holder, into
/// its army standing there or a new one.
pub fn construction(content: &Content, state: &mut State, events: &mut Vec<Event>) {
    let day = state.day;
    let mut trained = Vec::new();
    for (i, town) in state.towns.iter_mut().enumerate() {
        if let Some(c) = town.construction.filter(|c| c.done <= day) {
            town.construction = None;
            town.buildings.push(c.building);
            let county = content.towns[i].county;
            if let Some(nation) = state.counties[county.index()].holder {
                events.push(Event::BuildingDone { nation, town: TownId::new(i), building: c.building });
            }
        }
        if let Some(t) = town.training.filter(|t| t.done <= day) {
            town.training = None;
            trained.push((TownId::new(i), t));
        }
    }
    for (town, t) in trained {
        let county = content.towns[town.index()].county;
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
        events.push(Event::Trained { nation: owner, town, unit: t.unit, count: t.count });
    }
}

/// The most regiments a town trains at once: one for each 25,000 people, at least one.
pub fn training_limit(state: &State, town: TownId) -> u32 {
    (state.towns[town.index()].pop / 25_000).clamp(1, crate::military::MAX_TRAIN)
}

/// Why `issuer` can't train `count` regiments of a unit in a town now; `Ok` if it can.
pub fn train_problem(
    content: &Content,
    state: &State,
    issuer: NationId,
    town: TownId,
    unit: UnitId,
    count: u32,
) -> Result<(), String> {
    let t = content.towns.get(town.index()).ok_or("unknown town")?;
    let u = content.units.get(unit.index()).ok_or("unknown unit")?;
    let county = &state.counties[t.county.index()];
    let name = u.name_for(issuer).to_lowercase();
    if county.holder != Some(issuer) {
        return Err(format!("you don't hold {}", t.name));
    }
    if county.occupier.is_some() || crate::military::enemy_in(state, issuer, t.county) {
        return Err(format!("the enemy holds {}", t.name));
    }
    if state.towns[town.index()].training.is_some() {
        return Err(format!("{} is already training", t.name));
    }
    if let Some(b) = u.building
        && !state.towns[town.index()].buildings.contains(&b)
    {
        return Err(format!("{name} train only where there are {}", content.buildings[b.index()].name.to_lowercase()));
    }
    let limit = training_limit(state, town);
    if !(1..=limit).contains(&count) {
        return Err(format!("{} trains 1 to {limit} regiments at once", t.name));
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
pub fn train(content: &Content, state: &mut State, issuer: NationId, town: TownId, unit: UnitId, count: u32) {
    let u = &content.units[unit.index()];
    let nation = &mut state.nations[issuer.index()];
    nation.treasury -= u.cost * count as i64;
    nation.manpower -= (content.rules.regiment_men * count) as i64;
    for &(r, amount) in &u.materials {
        nation.stock[r.index()] -= (amount * count) as i64;
    }
    state.towns[town.index()].training = Some(Training { unit, count, done: state.day + u.train_days });
}

/// A town's garrison at full strength: none without walls.
pub fn garrison_cap(content: &Content, state: &State, town: TownId) -> u32 {
    let walls = walls(content, state, town);
    if walls == 0 {
        return 0;
    }
    let rules = &content.rules;
    walls * rules.garrison_per_wall + fx::of_bp(state.towns[town.index()].pop as i64, rules.garrison_pop_bp) as u32
}

/// Monthly: people grow or shrink, towns' garrisons fill up.
pub fn monthly(content: &Content, state: &mut State, _events: &mut Vec<Event>) {
    let rules = &content.rules;
    for i in 0..state.towns.len() {
        let town = TownId::new(i);
        let county = content.towns[i].county;
        let c = &state.counties[county.index()];
        let besieged = c.siege.is_some() && seat(content, county) == town;
        let hungry = c.holder.is_some_and(|h| state.nations[h.index()].hunger > 0);
        let bp = if besieged {
            -rules.siege_loss_bp
        } else if c.occupier.is_some() {
            -rules.occupation_loss_bp
        } else if hungry {
            -rules.hunger_loss_bp
        } else {
            rules.town_growth_bp + rules.building_growth_bp * state.towns[i].buildings.len() as i64
        };
        let pop = state.towns[i].pop as i64;
        state.towns[i].pop = (pop + fx::of_bp_rounded(pop, bp)).max(1) as u32;
        if !besieged {
            let cap = garrison_cap(content, state, town);
            let t = &mut state.towns[i];
            t.garrison = (t.garrison + cap.div_ceil(6)).min(cap.max(t.garrison));
        }
    }
}

/// The people of a county's towns now.
pub fn county_pop(content: &Content, state: &State, county: CountyId) -> i64 {
    content.counties[county.index()].towns.iter().map(|t| state.towns[t.index()].pop as i64).sum()
}

/// What each town starts with: its buildings (if the rules say so) and a full garrison.
pub fn start(content: &Content, state: &mut State) {
    if content.rules.starting_buildings {
        for i in 0..state.towns.len() {
            let chosen = starting_buildings(content, state, TownId::new(i));
            state.towns[i].buildings = chosen;
        }
    }
    for i in 0..state.towns.len() {
        state.towns[i].garrison = garrison_cap(content, state, TownId::new(i));
    }
}

/// The buildings a town starts with, in the order they were chosen: its walls first, then by rank.
fn starting_buildings(content: &Content, state: &State, town: TownId) -> Vec<BuildingId> {
    let t = &content.towns[town.index()];
    let county = &content.counties[t.county.index()];
    let leads = |capital: Capital| -> bool {
        let of_county = county.capital == town;
        let of_province = of_county && content.provinces[county.province.index()].capital == t.county;
        let of_nation = of_county
            && content.provinces[county.province.index()]
                .holder
                .is_some_and(|h| content.nations[h.index()].capital == t.county);
        match capital {
            Capital::County => of_county || of_province || of_nation,
            Capital::Province => of_province || of_nation,
            Capital::Nation => of_nation,
        }
    };
    let richness = |b: BuildingId| -> u32 {
        content.buildings[b.index()]
            .produces
            .and_then(|(r, _)| t.resources.iter().find(|&&(x, _)| x == r).map(|&(_, n)| n))
            .unwrap_or(0)
    };
    let mut chosen: Vec<BuildingId> = Vec::new();
    // Walls: the strongest whose rule fits, with the levels below it.
    let fits_walls = |b: BuildingId| {
        let start = content.buildings[b.index()].start.as_ref();
        start.is_some_and(|s| t.pop >= s.pop.max(1) || s.capital.is_some_and(leads))
    };
    let mut top = BuildingId::all(content.buildings.len())
        .filter(|&b| content.buildings[b.index()].fort > 0 && fits_walls(b))
        .max_by_key(|&b| (content.buildings[b.index()].fort, std::cmp::Reverse(b)));
    let mut walls = Vec::new();
    while let Some(b) = top {
        walls.push(b);
        top = content.buildings[b.index()].needs;
    }
    walls.reverse();
    chosen.extend(walls);
    // The rest by rank, until half the slots are built (always one left free).
    let room = (t.slots.div_ceil(2)).min(t.slots.saturating_sub(1)).max(1) as usize;
    let mut candidates: Vec<BuildingId> = BuildingId::all(content.buildings.len())
        .filter(|&b| {
            let building = &content.buildings[b.index()];
            let Some(start) = &building.start else { return false };
            if building.fort > 0 || t.pop < start.pop || start.capital.is_some_and(|c| !leads(c)) {
                return false;
            }
            if building.produces.is_some() && richness(b) < start.richness {
                return false;
            }
            place_problem(content, state, town, b).is_ok()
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
    fn a_town_builds_in_its_slots_one_thing_at_a_time() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba = tiny_id::nation(&world, "alba");
        let town = content.counties[tiny_id::county(&world, "alba-2").index()].capital;
        let (farm, walls) = (content.building("farm").unwrap(), content.building("walls").unwrap());
        let run = |state: &mut State, command: Command| {
            validate(content, state, alba, &command)?;
            apply(content, state, &Queued { day: state.day, issuer: alba, seq: 0, command }, &mut Vec::new());
            Ok::<(), String>(())
        };
        let mut events = Vec::new();
        let treasury = state.nations[alba.index()].treasury;
        run(&mut state, Command::Build { town, building: farm }).unwrap();
        assert_eq!(state.nations[alba.index()].treasury, treasury - 12_000);
        assert_eq!(
            run(&mut state, Command::Build { town, building: walls }),
            Err("Alba Two is already building".into())
        );
        // Cancelled, half comes back; built again, it's done after its 60 days.
        run(&mut state, Command::CancelBuild { town }).unwrap();
        assert_eq!(state.nations[alba.index()].treasury, treasury - 6_000);
        run(&mut state, Command::Build { town, building: farm }).unwrap();
        for _ in 0..60 {
            state.day += 1;
            construction(content, &mut state, &mut events);
        }
        assert_eq!(state.towns[town.index()].buildings, vec![farm]);
        assert!(matches!(events.last(), Some(Event::BuildingDone { .. })));
        assert_eq!(run(&mut state, Command::Build { town, building: farm }), Err("Alba Two already has a farm".into()));
        // Its farm makes 10 grain for each point of richness.
        assert_eq!(crate::economy::output(content, &state, town), vec![(ResourceIdOf::grain(), 20)]);
        assert_eq!(
            run(&mut state, Command::Build { town: TownId::new(3), building: walls }),
            Err("you don't hold Brem One".into())
        );
    }

    struct ResourceIdOf;
    impl ResourceIdOf {
        fn grain() -> crate::ids::ResourceId {
            crate::ids::ResourceId::new(0)
        }
    }

    #[test]
    fn towns_grow_in_peace_and_shrink_under_siege_and_gain_slots() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba_1 = tiny_id::county(&world, "alba-1");
        let town = seat(content, alba_1);
        monthly(content, &mut state, &mut Vec::new());
        // 3 basis points of 100,000.
        assert_eq!(state.towns[town.index()].pop, 100_030);
        state.counties[alba_1.index()].siege =
            Some(crate::state::Siege { by: tiny_id::nation(&world, "brem"), days: 1 });
        monthly(content, &mut state, &mut Vec::new());
        assert_eq!(state.towns[town.index()].pop, 99_030);
        state.towns[town.index()].pop = 145_000;
        assert_eq!(slots(content, &state, town), 3 + 2);
    }

    #[test]
    fn walls_and_their_garrison_hold_off_a_small_siege() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let brem_2 = tiny_id::county(&world, "brem-2");
        let town = seat(content, brem_2);
        state.towns[town.index()].buildings.push(content.building("walls").unwrap());
        state.towns[town.index()].garrison = garrison_cap(content, &state, town);
        // 500 for its walls and half a percent of its 100,000 people.
        assert_eq!(state.towns[town.index()].garrison, 1_000);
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
        assert_eq!(state.towns[town.index()].garrison, 0);
    }
}
