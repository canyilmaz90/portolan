//! Reasons for war and the anger of conquest.
//!
//! - **Claims:** a nation has a claim on the land its realm held on 1 January 1483 and has lost (its cores, for
//!   `CORE_YEARS`), and on counties it fabricates a claim to: a county of another realm bordering its own, for money
//!   and a year's work, good for `CLAIM_YEARS`. A war is declared for a claim; one declared without starts its
//!   attacker tired of war. A claimed county costs half as much in a peace.
//! - **Anger:** each county taken in a peace angers the realms near it, twice as much if it wasn't claimed; anger fades
//!   month by month. A realm angry enough at a conqueror joins the defenders of any war it declares: a coalition.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::event::Event;
use crate::ids::{CountyId, NationId};
use crate::state::State;

/// Years a nation's 1483 land stays its core.
pub const CORE_YEARS: u32 = 100;
/// What fabricating a claim costs (hundredths) and how long it takes.
pub const FABRICATE_COST: i64 = 10_000;
pub const FABRICATE_DAYS: u32 = 365;
/// Years a fabricated claim lasts.
pub const CLAIM_YEARS: u32 = 25;
/// The anger (basis points) a county taken gives each realm near it, doubled if the taker had no claim.
pub const ANGER_PER_COUNTY: i64 = 800;
/// The anger at which a realm joins wars against the one it's angry at.
pub const COALITION: i64 = 5_000;
/// War exhaustion (basis points) an attacker starts with when it declares war with no claim.
pub const NO_CLAIM_EXHAUSTION: i64 = 1_500;

/// A fabricated claim on a county, good until `until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Claim {
    pub nation: NationId,
    pub county: CountyId,
    pub until: u32,
}

/// A claim being fabricated, done on day `done`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fabrication {
    pub county: CountyId,
    pub done: u32,
}

/// How angry the realm `of` is at the realm `at`, in basis points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anger {
    pub of: NationId,
    pub at: NationId,
    pub bp: i64,
}

/// Who held a county on 1 January 1483.
pub fn core_of(content: &Content, county: CountyId) -> Option<NationId> {
    content.provinces[content.counties[county.index()].province.index()].holder
}

/// Whether `nation` has a claim on a county another realm holds: its realm's core, or one it fabricated.
pub fn has_claim(content: &Content, state: &State, nation: NationId, county: CountyId) -> bool {
    let realm = state.realm_of(nation);
    let holder = state.counties[county.index()].holder;
    if holder.is_some_and(|h| state.realm_of(h) == realm) {
        return false;
    }
    let core = state.day < CORE_YEARS * crate::calendar::DAYS_PER_YEAR
        && core_of(content, county).is_some_and(|c| state.realm_of(c) == realm);
    core || state.claims.iter().any(|c| c.nation == nation && c.county == county)
}

/// The counties of `target`'s realm that `nation` has a claim on, in id order.
pub fn claims_on(content: &Content, state: &State, nation: NationId, target: NationId) -> Vec<CountyId> {
    let realm = state.realm_of(target);
    (0..state.counties.len())
        .map(CountyId::new)
        .filter(|&c| state.counties[c.index()].holder.is_some_and(|h| state.realm_of(h) == realm))
        .filter(|&c| has_claim(content, state, nation, c))
        .collect()
}

/// Whether a county lies next to `nation`'s realm.
pub fn borders_realm(content: &Content, state: &State, nation: NationId, county: CountyId) -> bool {
    let realm = state.realm_of(nation);
    content.counties[county.index()]
        .links
        .iter()
        .any(|l| state.counties[l.to.index()].holder.is_some_and(|h| state.realm_of(h) == realm))
}

pub fn fabricate_problem(content: &Content, state: &State, issuer: NationId, county: CountyId) -> Result<(), String> {
    let c = state.counties.get(county.index()).ok_or("unknown county")?;
    let name = &content.counties[county.index()].name;
    let n = &state.nations[issuer.index()];
    if let Some(overlord) = n.overlord {
        return Err(format!("you answer to {}, who makes claims", content.nations[overlord.index()].name));
    }
    let Some(holder) = c.holder else { return Err(format!("no one holds {name}: march in and take it")) };
    let realm = state.realm_of(holder);
    if realm == state.realm_of(issuer) {
        return Err(format!("{name} is your realm's already"));
    }
    if state.allied(realm, issuer) {
        return Err(format!("{name} is your ally's"));
    }
    if has_claim(content, state, issuer, county) {
        return Err(format!("you already have a claim on {name}"));
    }
    if let Some(f) = n.fabricating {
        return Err(format!(
            "your clerks are busy with {} until {}",
            content.counties[f.county.index()].name,
            crate::calendar::format(f.done)
        ));
    }
    if !borders_realm(content, state, issuer, county) {
        return Err(format!("{name} doesn't border your realm"));
    }
    if n.treasury < FABRICATE_COST {
        return Err(format!("a claim costs {}", crate::fx::format_money(FABRICATE_COST)));
    }
    Ok(())
}

pub fn fabricate(state: &mut State, issuer: NationId, county: CountyId) {
    let n = &mut state.nations[issuer.index()];
    n.treasury -= FABRICATE_COST;
    n.fabricating = Some(Fabrication { county, done: state.day + FABRICATE_DAYS });
}

/// After a county is taken by `taker`: the realms near it grow angry at the taker's realm.
pub fn anger_at_taking(content: &Content, state: &mut State, taker: NationId, county: CountyId, claimed: bool) {
    let at = state.realm_of(taker);
    // The realms holding land within two links of the county.
    let mut near: Vec<NationId> = Vec::new();
    let mut add = |c: CountyId, state: &State| {
        if let Some(h) = state.counties[c.index()].holder {
            let realm = state.realm_of(h);
            if realm != at && !state.allied(realm, at) && !near.contains(&realm) {
                near.push(realm);
            }
        }
    };
    for l in &content.counties[county.index()].links {
        add(l.to, state);
        for m in &content.counties[l.to.index()].links {
            add(m.to, state);
        }
    }
    let amount = if claimed { ANGER_PER_COUNTY } else { 2 * ANGER_PER_COUNTY };
    for of in near {
        match state.anger.binary_search_by_key(&(of, at), |a| (a.of, a.at)) {
            Ok(i) => state.anger[i].bp = (state.anger[i].bp + amount).min(2 * crate::fx::WHOLE),
            Err(i) => state.anger.insert(i, Anger { of, at, bp: amount }),
        }
    }
}

/// How angry the realm `of` is at the realm `at`.
pub fn anger(state: &State, of: NationId, at: NationId) -> i64 {
    let (of, at) = (state.realm_of(of), state.realm_of(at));
    state.anger.binary_search_by_key(&(of, at), |a| (a.of, a.at)).map_or(0, |i| state.anger[i].bp)
}

/// The realms angry enough at `nation`'s realm to join any war it declares, in id order.
pub fn coalition_against(state: &State, nation: NationId) -> Vec<NationId> {
    let at = state.realm_of(nation);
    let mut out: Vec<NationId> = state
        .anger
        .iter()
        .filter(|a| a.at == at && a.bp >= COALITION)
        .map(|a| a.of)
        .filter(|&of| state.nations[of.index()].overlord.is_none() && !state.allied(of, at))
        .collect();
    out.sort();
    out
}

/// Monthly: fabrications done become claims, old claims lapse, anger fades by 3% (at least 20).
pub fn monthly(_content: &Content, state: &mut State, events: &mut Vec<Event>) {
    let day = state.day;
    for i in 0..state.nations.len() {
        if let Some(f) = state.nations[i].fabricating.filter(|f| f.done <= day) {
            state.nations[i].fabricating = None;
            let claim = Claim {
                nation: NationId::new(i),
                county: f.county,
                until: day + CLAIM_YEARS * crate::calendar::DAYS_PER_YEAR,
            };
            if let Err(at) = state.claims.binary_search(&claim) {
                state.claims.insert(at, claim);
            }
            events.push(Event::ClaimMade { nation: NationId::new(i), county: f.county });
        }
    }
    state.claims.retain(|c| c.until > day);
    for a in &mut state.anger {
        a.bp -= (a.bp * 3 / 100).max(20);
    }
    state.anger.retain(|a| a.bp > 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, validate};
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn lost_land_is_a_claim_and_a_reason_for_war() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let c = |id| tiny_id::county(&world, id);
        assert!(!has_claim(content, &state, alba, c("brem-1")));
        state.transfer_county(content, c("alba-3"), brem, &mut Vec::new());
        assert!(has_claim(content, &state, alba, c("alba-3")));
        let declare =
            |claim| validate(content, &state, alba, &Command::DeclareWar { target: brem, claim: Some(claim) });
        assert_eq!(declare(c("alba-3")), Ok(()));
        assert_eq!(declare(c("brem-1")), Err("you have no claim on Brem One".into()));
        assert_eq!(declare(c("alba-1")), Err("Alba One isn't Brem's".into()));
    }

    #[test]
    fn a_claim_takes_a_year_to_fabricate_and_anger_fades() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let c = |id| tiny_id::county(&world, id);
        // Brem One lies across the strait from Alba Three; Brem Two doesn't border Alba's realm.
        assert_eq!(
            fabricate_problem(content, &state, alba, c("brem-2")),
            Err("Brem Two doesn't border your realm".into())
        );
        assert_eq!(fabricate_problem(content, &state, alba, c("brem-1")), Ok(()));
        let treasury = state.nations[alba.index()].treasury;
        fabricate(&mut state, alba, c("brem-1"));
        assert_eq!(state.nations[alba.index()].treasury, treasury - FABRICATE_COST);
        state.day += FABRICATE_DAYS;
        let mut events = Vec::new();
        monthly(content, &mut state, &mut events);
        assert!(has_claim(content, &state, alba, c("brem-1")));
        assert!(matches!(events[0], Event::ClaimMade { .. }));
        // Taking Brem One with a claim angers the realms near it: Brem, whose other county is next door.
        anger_at_taking(content, &mut state, alba, c("brem-1"), true);
        assert_eq!(anger(&state, brem, alba), ANGER_PER_COUNTY);
        monthly(content, &mut state, &mut events);
        assert_eq!(anger(&state, brem, alba), ANGER_PER_COUNTY - ANGER_PER_COUNTY * 3 / 100);
    }
}
