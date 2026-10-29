//! Commands are the only way anyone (a player, the AI, a network peer) changes the state. Each has a pure check,
//! `validate`, which the UI also calls to grey out an order and say why, and an `apply` that runs only after it.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::event::Event;
use crate::ids::{ArmyId, BuildingId, CountyId, NationId, ProvinceId, TownId, WarId};
use crate::military::{self, MAX_RAISE};
use crate::rng::Rng;
use crate::state::State;
use crate::war::{self, Terms};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Provinces are administration: a holder moves its counties between them, makes new ones, names them, and
    /// chooses which county leads each.
    MoveCounty {
        county: CountyId,
        province: ProvinceId,
    },
    NewProvince {
        county: CountyId,
        name: String,
    },
    RenameProvince {
        province: ProvinceId,
        name: String,
    },
    SetProvinceCapital {
        province: ProvinceId,
        county: CountyId,
    },
    /// Raises regiments in one of the issuer's counties from its manpower and treasury; they join an army of its
    /// standing there, or form a new one.
    RaiseArmy {
        county: CountyId,
        regiments: u32,
    },
    /// Sends an army to a county by the quickest way it may march; to its own county, it stops.
    MoveArmy {
        army: ArmyId,
        to: CountyId,
    },
    /// Takes regiments out of an army into a new one in the same county.
    SplitArmy {
        army: ArmyId,
        regiments: u32,
    },
    /// Joins `from` into `into`, both standing in the same county.
    MergeArmies {
        into: ArmyId,
        from: ArmyId,
    },
    /// Sends an army's men home to the manpower pool.
    DisbandArmy {
        army: ArmyId,
    },
    DeclareWar {
        target: NationId,
    },
    /// A peace a war's leader offers: the counties to change hands (its side's occupations to take, its own land to
    /// give) and whether the other leader becomes its subject. It holds if the other side accepts (war.rs).
    MakePeace {
        war: WarId,
        counties: Vec<CountyId>,
        subjugate: bool,
    },
    /// Made at once if the other nation accepts (war.rs).
    ProposeAlliance {
        with: NationId,
    },
    BreakAlliance {
        with: NationId,
    },
    /// Asks a realm to let the issuer's armies cross its land; granted at once if it agrees (war.rs).
    RequestAccess {
        from: NationId,
    },
    /// Ends military access between the issuer and another nation, either way; armies left where they may no longer
    /// be go home.
    CancelAccess {
        with: NationId,
    },
    /// Starts a building in one of the issuer's towns (towns.rs).
    Build {
        town: TownId,
        building: BuildingId,
    },
    /// Stops the building under way in a town; part of its cost comes back.
    CancelBuild {
        town: TownId,
    },
    /// Hands `count` random counties to random nations, for tests and the bench.
    DebugConquer {
        count: u32,
    },
}

/// A command stamped with its day and its place in the issuer's orders of that day. A day's commands apply in
/// (issuer, seq) order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queued {
    pub day: u32,
    pub issuer: NationId,
    pub seq: u32,
    pub command: Command,
}

/// Why a command can't be carried out, in words for the player.
pub type Check = Result<(), String>;

pub const PROVINCE_NAME_MAX: usize = 40;

pub fn validate(content: &Content, state: &State, issuer: NationId, command: &Command) -> Check {
    match command {
        Command::MoveCounty { county, province } => {
            leave_problem(content, state, issuer, *county)?;
            let to = holders_province(state, issuer, *province)?;
            if state.counties[county.index()].province == *province {
                return Err(format!("{} is already in {}", content.counties[county.index()].name, to.name));
            }
            Ok(())
        }
        Command::NewProvince { county, name } => {
            leave_problem(content, state, issuer, *county)?;
            name_problem(name)
        }
        Command::RenameProvince { province, name } => {
            holders_province(state, issuer, *province)?;
            name_problem(name)
        }
        Command::SetProvinceCapital { province, county } => {
            let p = holders_province(state, issuer, *province)?;
            let c = state.counties.get(county.index()).ok_or("unknown county")?;
            let name = &content.counties[county.index()].name;
            if c.province != *province {
                return Err(format!("{name} isn't in {}", p.name));
            }
            if p.capital == *county {
                return Err(format!("{name} already leads {}", p.name));
            }
            Ok(())
        }
        Command::RaiseArmy { county, regiments } => {
            let rules = &content.rules;
            let c = state.counties.get(county.index()).ok_or("unknown county")?;
            let name = &content.counties[county.index()].name;
            if c.holder != Some(issuer) {
                return Err(format!("you don't hold {name}"));
            }
            if c.occupier.is_some() || military::enemy_in(state, issuer, *county) {
                return Err(format!("the enemy holds {name}"));
            }
            if !(1..=MAX_RAISE).contains(regiments) {
                return Err(format!("an order raises 1 to {MAX_RAISE} regiments"));
            }
            let nation = &state.nations[issuer.index()];
            let cost = rules.regiment_cost * *regiments as i64;
            if nation.treasury < cost {
                return Err(format!("{regiments} regiments cost {}", crate::fx::format_money(cost)));
            }
            let men = rules.regiment_men as i64 * *regiments as i64;
            if nation.manpower < men {
                return Err(format!(
                    "{regiments} regiments need {men} men; you can call up {}",
                    nation.manpower.max(0)
                ));
            }
            Ok(())
        }
        Command::MoveArmy { army, to } => {
            let a = own_army(state, issuer, *army)?;
            state.counties.get(to.index()).ok_or("unknown county")?;
            if a.county == *to {
                return if a.path.is_empty() { Err("the army is already there".into()) } else { Ok(()) };
            }
            if military::enemy_in(state, issuer, a.county) {
                return Err("the army is in battle".into());
            }
            match military::blocker(content, state, issuer, a.county, *to) {
                Some(blocker) => Err(military::blocker_text(content, state, *to, blocker)),
                None => Ok(()),
            }
        }
        Command::SplitArmy { army, regiments } => {
            let a = own_army(state, issuer, *army)?;
            if *regiments == 0 || *regiments >= a.regiments {
                return Err(format!("split off 1 to {} regiments", a.regiments.saturating_sub(1)));
            }
            if military::enemy_in(state, issuer, a.county) {
                return Err("the army is in battle".into());
            }
            Ok(())
        }
        Command::MergeArmies { into, from } => {
            let (a, b) = (own_army(state, issuer, *into)?, own_army(state, issuer, *from)?);
            if into == from || a.county != b.county {
                return Err("only two armies in the same county merge".into());
            }
            Ok(())
        }
        Command::DisbandArmy { army } => own_army(state, issuer, *army).map(|_| ()),
        Command::DeclareWar { target } => war::declare_problem(content, state, issuer, *target),
        Command::MakePeace { war, counties, subjugate } => {
            war::peace_problem(content, state, issuer, &Terms { war: *war, counties, subjugate: *subjugate })
        }
        Command::ProposeAlliance { with } => war::alliance_problem(content, state, issuer, *with),
        Command::BreakAlliance { with } => {
            if !state.allied(issuer, *with) {
                return Err("you have no such alliance".into());
            }
            Ok(())
        }
        Command::Build { town, building } => crate::towns::build_problem(content, state, issuer, *town, *building),
        Command::CancelBuild { town } => {
            let t = content.towns.get(town.index()).ok_or("unknown town")?;
            if state.counties[t.county.index()].holder != Some(issuer) {
                return Err(format!("you don't hold {}", t.name));
            }
            if state.towns[town.index()].construction.is_none() {
                return Err(format!("nothing is being built in {}", t.name));
            }
            Ok(())
        }
        Command::RequestAccess { from } => war::access_problem(content, state, issuer, *from),
        Command::CancelAccess { with } => {
            if !state.grants_access(*with, issuer) && !state.grants_access(issuer, *with) {
                return Err("there's no military access between you".into());
            }
            Ok(())
        }
        Command::DebugConquer { count } => {
            if *count == 0 || *count as usize > state.counties.len() {
                return Err(format!("a conquest takes 1 to {} counties", state.counties.len()));
            }
            Ok(())
        }
    }
}

/// Carries out a command that has just passed `validate`.
pub fn apply(content: &Content, state: &mut State, queued: &Queued, events: &mut Vec<Event>) {
    let issuer = queued.issuer;
    match &queued.command {
        Command::MoveCounty { county, province } => {
            let from = state.leave_province(*county);
            state.counties[county.index()].province = *province;
            events.push(Event::ProvincesChanged {
                nation: issuer,
                county: Some(*county),
                from: Some(from),
                province: *province,
            });
        }
        Command::NewProvince { county, name } => {
            let from = state.leave_province(*county);
            let province = state.new_province(Some(issuer), name.trim().to_owned(), *county);
            events.push(Event::ProvincesChanged { nation: issuer, county: Some(*county), from: Some(from), province });
        }
        Command::RenameProvince { province, name } => {
            province_mut(state, *province).name = name.trim().to_owned();
            events.push(Event::ProvincesChanged { nation: issuer, county: None, from: None, province: *province });
        }
        Command::SetProvinceCapital { province, county } => {
            province_mut(state, *province).capital = *county;
            events.push(Event::ProvincesChanged {
                nation: issuer,
                county: Some(*county),
                from: None,
                province: *province,
            });
        }
        Command::RaiseArmy { county, regiments } => {
            let rules = &content.rules;
            let nation = &mut state.nations[issuer.index()];
            nation.treasury -= rules.regiment_cost * *regiments as i64;
            nation.manpower -= rules.regiment_men as i64 * *regiments as i64;
            let men = rules.regiment_men * regiments;
            match state.armies.iter_mut().find(|a| a.owner == issuer && a.county == *county && a.path.is_empty()) {
                Some(army) => {
                    army.morale =
                        (army.morale * army.men as i64 + military::FULL_MORALE * men as i64) / (army.men + men) as i64;
                    army.regiments += regiments;
                    army.men += men;
                }
                None => {
                    state.add_army(issuer, *county, *regiments, men);
                }
            }
        }
        Command::MoveArmy { army, to } => {
            let at = state.army(*army).expect("validated").county;
            let path = if at == *to {
                Vec::new()
            } else {
                military::route(content, state, issuer, at, *to).expect("validated")
            };
            let a = state.army_mut(*army).expect("validated");
            if a.path.first() != path.first() {
                a.marched = 0;
            }
            a.path = path;
        }
        Command::SplitArmy { army, regiments } => {
            let a = state.army_mut(*army).expect("validated");
            let men = (a.men as u64 * *regiments as u64 / a.regiments as u64) as u32;
            a.regiments -= regiments;
            a.men -= men;
            let (county, morale) = (a.county, a.morale);
            let id = state.add_army(issuer, county, *regiments, men);
            state.army_mut(id).expect("just raised").morale = morale;
        }
        Command::MergeArmies { into, from } => {
            let b = state.army(*from).expect("validated").clone();
            let a = state.army_mut(*into).expect("validated");
            a.morale = (a.morale * a.men as i64 + b.morale * b.men as i64) / (a.men + b.men).max(1) as i64;
            a.regiments += b.regiments;
            a.men += b.men;
            a.path.clear();
            a.marched = 0;
            state.armies.retain(|x| x.id != *from);
        }
        Command::DisbandArmy { army } => {
            let men = state.army(*army).expect("validated").men;
            state.nations[issuer.index()].manpower += men as i64;
            state.armies.retain(|x| x.id != *army);
        }
        Command::DeclareWar { target } => war::declare(state, issuer, *target, events),
        Command::MakePeace { war, counties, subjugate } => {
            war::make_peace(content, state, issuer, &Terms { war: *war, counties, subjugate: *subjugate }, events)
        }
        Command::ProposeAlliance { with } => war::ally(state, issuer, *with, events),
        Command::BreakAlliance { with } => {
            war::break_alliance(state, issuer, *with, events);
            war::send_home(content, state);
        }
        Command::Build { town, building } => crate::towns::build(content, state, issuer, *town, *building),
        Command::CancelBuild { town } => crate::towns::cancel(content, state, issuer, *town),
        Command::RequestAccess { from } => war::grant_access(state, *from, issuer, events),
        Command::CancelAccess { with } => {
            war::end_access(state, issuer, *with, events);
            war::send_home(content, state);
        }
        Command::DebugConquer { count } => {
            let mut rng =
                Rng::stream(state.seed, "debug-conquer", &[queued.day as u64, issuer.0 as u64, queued.seq as u64]);
            // A partial Fisher-Yates shuffle picks distinct counties.
            let n = state.counties.len();
            let mut order: Vec<CountyId> = CountyId::all(n).collect();
            for i in 0..*count as usize {
                let j = i + rng.below((n - i) as u32) as usize;
                order.swap(i, j);
                let to = NationId::new(rng.below(content.nations.len() as u32) as usize);
                let from = state.counties[order[i].index()].holder;
                state.transfer_county(content, order[i], to, events);
                if let Some(from) = from
                    && state.holdings_of(from).next().is_none()
                {
                    war::fall(content, state, from, events);
                }
            }
            war::send_home(content, state);
        }
    }
}

/// An army that exists and is the issuer's.
fn own_army(state: &State, issuer: NationId, army: ArmyId) -> Result<&crate::state::Army, String> {
    let a = state.army(army).ok_or("no such army")?;
    if a.owner != issuer {
        return Err("that army isn't yours".into());
    }
    Ok(a)
}

fn name_problem(name: &str) -> Check {
    let name = name.trim();
    if name.is_empty() {
        return Err("a province needs a name".into());
    }
    if name.chars().count() > PROVINCE_NAME_MAX {
        return Err(format!("a province's name is at most {PROVINCE_NAME_MAX} characters"));
    }
    Ok(())
}

/// Why a county can't leave its province: it isn't the issuer's, or it leads a province that has others.
fn leave_problem(content: &Content, state: &State, issuer: NationId, county: CountyId) -> Check {
    let c = state.counties.get(county.index()).ok_or("unknown county")?;
    let name = &content.counties[county.index()].name;
    if c.holder != Some(issuer) {
        return Err(format!("you don't hold {name}"));
    }
    let from = state.province(c.province).expect("a county's province exists");
    if from.capital == county && state.counties_of(c.province).nth(1).is_some() {
        return Err(format!("{name} leads {}; choose another capital for it first", from.name));
    }
    Ok(())
}

/// A province that exists and is the issuer's.
fn holders_province(
    state: &State,
    issuer: NationId,
    province: ProvinceId,
) -> Result<&crate::state::ProvinceState, String> {
    let p = state.province(province).ok_or("no such province")?;
    if p.holder != Some(issuer) {
        return Err(format!("{} isn't yours", p.name));
    }
    Ok(p)
}

fn province_mut(state: &mut State, province: ProvinceId) -> &mut crate::state::ProvinceState {
    state.provinces[province.index()].as_mut().expect("a validated province exists")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn a_holder_rearranges_its_provinces() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let alba = tiny_id::nation(&world, "alba");
        let (alba_1, alba_2) = (tiny_id::county(&world, "alba-1"), tiny_id::county(&world, "alba-2"));
        let (north, south) = (tiny_id::province(&world, "alba-north"), tiny_id::province(&world, "alba-south"));
        let mut events = Vec::new();
        let mut run = |state: &mut State, command: Command| {
            validate(content, state, alba, &command)?;
            apply(content, state, &Queued { day: 0, issuer: alba, seq: 0, command }, &mut events);
            Ok::<(), String>(())
        };

        assert_eq!(
            run(&mut state, Command::MoveCounty { county: alba_1, province: south }),
            Err("Alba One leads Alba North; choose another capital for it first".into())
        );
        run(&mut state, Command::SetProvinceCapital { province: north, county: alba_2 }).unwrap();
        run(&mut state, Command::MoveCounty { county: alba_1, province: south }).unwrap();
        assert_eq!(state.counties_of(south).count(), 2);
        // The last county leaves Alba North for a province of its own, and Alba North is gone.
        run(&mut state, Command::NewProvince { county: alba_2, name: "  Highlands ".into() }).unwrap();
        assert!(state.province(north).is_none());
        let highlands = state.counties[alba_2.index()].province;
        assert_eq!(state.province(highlands).unwrap().name, "Highlands");
        run(&mut state, Command::RenameProvince { province: highlands, name: "Uplands".into() }).unwrap();
        assert_eq!(state.province(highlands).unwrap().name, "Uplands");
        assert_eq!(events.len(), 4);
    }

    #[test]
    fn only_the_holder_may_and_names_must_fit() {
        let world = tiny();
        let content = &world.content;
        let state = State::start(content, 1);
        let brem = tiny_id::nation(&world, "brem");
        let alba_3 = tiny_id::county(&world, "alba-3");
        let north = tiny_id::province(&world, "alba-north");
        let check = |command: Command| validate(content, &state, brem, &command);
        assert_eq!(
            check(Command::NewProvince { county: alba_3, name: "X".into() }),
            Err("you don't hold Alba Three".into())
        );
        assert_eq!(
            check(Command::RenameProvince { province: north, name: "X".into() }),
            Err("Alba North isn't yours".into())
        );
        let brem_1 = tiny_id::county(&world, "brem-1");
        assert!(check(Command::NewProvince { county: brem_1, name: " ".into() }).is_err());
        assert!(
            check(Command::NewProvince { county: tiny_id::county(&world, "brem-2"), name: "x".repeat(41) }).is_err()
        );
        assert!(check(Command::DebugConquer { count: 0 }).is_err());
        assert!(check(Command::RenameProvince { province: ProvinceId(99), name: "X".into() }).is_err());
    }

    #[test]
    fn armies_are_raised_marched_split_merged_and_disbanded() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let c = |id| tiny_id::county(&world, id);
        let mut events = Vec::new();
        let mut run = |state: &mut State, issuer: NationId, command: Command| {
            validate(content, state, issuer, &command)?;
            apply(content, state, &Queued { day: 0, issuer, seq: 0, command }, &mut events);
            Ok::<(), String>(())
        };
        let treasury = state.nations[alba.index()].treasury;
        // Raised at Alba's capital, the regiments join the army standing there.
        run(&mut state, alba, Command::RaiseArmy { county: c("alba-1"), regiments: 3 }).unwrap();
        let army = state.armies.iter().find(|a| a.owner == alba).unwrap().id;
        assert_eq!((state.army(army).unwrap().regiments, state.army(army).unwrap().men), (5, 5_000));
        assert_eq!(state.nations[alba.index()].treasury, treasury - 3 * 2_500);
        assert_eq!(
            run(&mut state, alba, Command::RaiseArmy { county: c("brem-1"), regiments: 1 }),
            Err("you don't hold Brem One".into())
        );
        assert!(run(&mut state, alba, Command::RaiseArmy { county: c("alba-1"), regiments: 400 }).is_err());
        // Brem's land is closed to Alba in peace.
        assert_eq!(
            run(&mut state, alba, Command::MoveArmy { army, to: c("brem-2") }),
            Err("Brem doesn't let your armies in: ask it for military access, or declare war".into())
        );
        assert!(run(&mut state, brem, Command::MoveArmy { army, to: c("alba-2") }).is_err());
        run(&mut state, alba, Command::MoveArmy { army, to: c("wild-1") }).unwrap();
        assert_eq!(state.army(army).unwrap().path, vec![c("cora-1"), c("wild-1")]);
        run(&mut state, alba, Command::SplitArmy { army, regiments: 2 }).unwrap();
        let split = state.armies.last().unwrap().id;
        assert_eq!((state.army(split).unwrap().men, state.army(army).unwrap().regiments), (2_000, 3));
        run(&mut state, alba, Command::MergeArmies { into: split, from: army }).unwrap();
        assert!(state.army(army).is_none());
        let manpower = state.nations[alba.index()].manpower;
        run(&mut state, alba, Command::DisbandArmy { army: split }).unwrap();
        assert_eq!(state.nations[alba.index()].manpower, manpower + 5_000);
        assert!(state.armies.iter().all(|a| a.owner != alba));
    }

    #[test]
    fn military_access_opens_a_realm_until_cancelled_or_war() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let cora = tiny_id::nation(&world, "cora");
        let c = |id| tiny_id::county(&world, id);
        let mut events = Vec::new();
        let mut run = |state: &mut State, issuer: NationId, command: Command| {
            validate(content, state, issuer, &command)?;
            apply(content, state, &Queued { day: 0, issuer, seq: 0, command }, &mut events);
            Ok::<(), String>(())
        };
        let army = state.armies.iter().find(|a| a.owner == alba).unwrap().id;
        assert_eq!(
            run(&mut state, cora, Command::RequestAccess { from: brem }),
            Err("you answer to Alba, who asks for access".into())
        );
        run(&mut state, alba, Command::RequestAccess { from: brem }).unwrap();
        assert!(run(&mut state, alba, Command::RequestAccess { from: brem }).is_err());
        // Granted to Alba's realm: Alba's army may cross Brem's land, and so may its subject's.
        run(&mut state, alba, Command::MoveArmy { army, to: c("brem-2") }).unwrap();
        assert!(military::route(content, &state, cora, c("cora-1"), c("brem-1")).is_some());
        state.army_mut(army).unwrap().county = c("brem-2");
        // Cancelled by the host: the army goes home.
        run(&mut state, brem, Command::CancelAccess { with: alba }).unwrap();
        assert_eq!(state.army(army).unwrap().county, c("alba-1"));
        assert!(state.access.is_empty());
        // War ends it too.
        run(&mut state, alba, Command::RequestAccess { from: brem }).unwrap();
        run(&mut state, brem, Command::DeclareWar { target: alba }).unwrap();
        assert!(state.access.is_empty());
        assert!(matches!(events.last(), Some(Event::AccessEnded { .. })));
    }

    #[test]
    fn a_debug_conquest_takes_distinct_counties_the_same_way_each_time() {
        let world = tiny();
        let content = &world.content;
        let conquer = |seed: u64| {
            let mut state = State::start(content, seed);
            let mut events = Vec::new();
            let queued = Queued { day: 3, issuer: NationId(0), seq: 0, command: Command::DebugConquer { count: 7 } };
            apply(content, &mut state, &queued, &mut events);
            (state, events)
        };
        let (a, events) = conquer(5);
        assert_eq!(a, conquer(5).0);
        let mut taken: Vec<CountyId> = events
            .iter()
            .map(|e| match e {
                Event::CountyTaken { county, .. } => *county,
                _ => panic!("{e:?}"),
            })
            .collect();
        taken.sort();
        taken.dedup();
        assert_eq!(taken.len(), events.len());
        // Every county still belongs to a province that exists and is its holder's.
        for c in &a.counties {
            assert_eq!(a.province(c.province).unwrap().holder, c.holder);
        }
    }
}
