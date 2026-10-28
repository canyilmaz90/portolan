//! Commands are the only way anyone (a player, the AI, a network peer) changes the state. Each has a pure check,
//! `validate`, which the UI also calls to grey out an order and say why, and an `apply` that runs only after it.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::event::Event;
use crate::ids::{CountyId, NationId, ProvinceId};
use crate::rng::Rng;
use crate::state::State;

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
    /// Hands `count` random counties to random nations, for tests and the bench until war exists (step 5).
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
                state.transfer_county(content, order[i], to, events);
            }
        }
    }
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
