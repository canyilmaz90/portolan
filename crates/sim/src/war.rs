//! War and diplomacy: declaring war, its score, peace, alliances and truces.
//!
//! - **Declaring:** only a nation that answers to no one declares war, on another such nation whose realm borders
//!   its own, with no alliance or truce between them. Each side brings its whole realm (its subjects at any depth);
//!   the defender's allies join it unless they're allied to the attacker too.
//! - **The score**, from the attackers' side, in basis points: the share of the enemy side's people whose counties
//!   it occupies, less the share it lost, plus the balance of battle losses against both sides' manpower (at most
//!   30%).
//! - **Peace:** a side's leader names the counties to change hands (its side's occupations to take, its own land to
//!   give) and whether the other leader becomes its subject. The other side accepts if the terms are worth no more
//!   than the score for the side asking, moved by half the difference in their leaders' war exhaustion. A taken
//!   county goes to the ally that occupies it, or else to the side's leader. The leaders then keep a truce.
//! - **Alliances** are made between nations that answer to no one, when a third realm stronger than the one asked
//!   borders them both.

use crate::claims;
use crate::content::Content;
use crate::economy;
use crate::event::Event;
use crate::fx;
use crate::ids::{CountyId, NationId, WarId};
use crate::military::Access;
use crate::state::{Side, State, Truce, War, pair};

/// The most alliances a nation keeps.
pub const MAX_ALLIES: usize = 3;
/// Peace terms in which a county is worth at least this much (basis points).
const MIN_COUNTY_COST: i64 = 100;

/// Each nation's realm head, nation by nation.
pub fn heads(state: &State) -> Vec<NationId> {
    NationId::all(state.nations.len()).map(|n| state.realm_of(n)).collect()
}

/// Whether two realms' land touches, by their heads.
pub fn realms_border(content: &Content, state: &State, a: NationId, b: NationId) -> bool {
    let heads = heads(state);
    let realm = |c: CountyId| state.counties[c.index()].holder.map(|h| heads[h.index()]);
    (0..state.counties.len())
        .any(|i| realm(CountyId::new(i)) == Some(a) && content.counties[i].links.iter().any(|l| realm(l.to) == Some(b)))
}

/// Every pair of realms whose land touches, by their heads, the lower id first, in order.
pub fn borders(content: &Content, state: &State) -> Vec<(NationId, NationId)> {
    let heads = heads(state);
    let realm = |c: usize| state.counties[c].holder.map(|h| heads[h.index()]);
    let mut out = Vec::new();
    for (i, county) in content.counties.iter().enumerate() {
        let Some(a) = realm(i) else { continue };
        for link in &county.links {
            if let Some(b) = realm(link.to.index())
                && a != b
            {
                out.push(pair(a, b));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// A realm's strength: its men under arms and the manpower it can still call up.
pub fn strengths(state: &State) -> Vec<i64> {
    let heads = heads(state);
    let mut out = vec![0i64; state.nations.len()];
    for (i, nation) in state.nations.iter().enumerate() {
        out[heads[i].index()] += nation.manpower.max(0);
    }
    for army in &state.armies {
        out[heads[army.owner.index()].index()] += army.men as i64;
    }
    out
}

pub fn declare_problem(
    content: &Content,
    state: &State,
    issuer: NationId,
    target: NationId,
    claim: Option<CountyId>,
) -> Result<(), String> {
    let name = |n: NationId| &content.nations[n.index()].name;
    if let Some(county) = claim {
        let c = state.counties.get(county.index()).ok_or("unknown county")?;
        let county_name = &content.counties[county.index()].name;
        if !c.holder.is_some_and(|h| state.realm_of(h) == state.realm_of(target)) {
            return Err(format!("{county_name} isn't {}'s", name(target)));
        }
        if !claims::has_claim(content, state, issuer, county) {
            return Err(format!("you have no claim on {county_name}"));
        }
    }
    let t = state.nations.get(target.index()).ok_or("no such nation")?;
    if let Some(overlord) = state.nations[issuer.index()].overlord {
        return Err(format!("you answer to {}, who decides on war", name(overlord)));
    }
    if target == issuer {
        return Err("a nation can't fight itself".into());
    }
    if let Some(overlord) = t.overlord {
        return Err(format!(
            "{} is a subject of {}; war on it is war on {}",
            name(target),
            name(overlord),
            name(state.realm_of(target))
        ));
    }
    if state.hostile(issuer, target) {
        return Err(format!("you are already at war with {}", name(target)));
    }
    if state.allied(issuer, target) {
        return Err(format!("you are allied with {}", name(target)));
    }
    if let Some(until) = state.truce(issuer, target) {
        return Err(format!("your truce with {} lasts until {}", name(target), crate::calendar::format(until)));
    }
    if !realms_border(content, state, issuer, target) {
        return Err(format!("your realm doesn't border {}'s", name(target)));
    }
    Ok(())
}

/// Starts a war that has passed `declare_problem`: the defender's allies join it, and so do the realms angry enough
/// at the attacker (a coalition). With no claim, the attacker starts tired of war.
pub fn declare(
    content: &Content,
    state: &mut State,
    issuer: NationId,
    target: NationId,
    claim: Option<CountyId>,
    events: &mut Vec<Event>,
) {
    let attackers = state.realm_members(issuer);
    let mut defenders = state.realm_members(target);
    let mut allies: Vec<NationId> = state.allies_of(target).collect();
    for n in claims::coalition_against(state, issuer) {
        if !allies.contains(&n) && n != target && !state.hostile(n, issuer) {
            allies.push(n);
        }
    }
    if claim.is_none() {
        let n = &mut state.nations[issuer.index()];
        n.exhaustion = (n.exhaustion + claims::NO_CLAIM_EXHAUSTION).min(fx::WHOLE);
    }
    for ally in allies {
        if !state.allied(ally, issuer) && !attackers.contains(&ally) && !defenders.contains(&ally) {
            for member in state.realm_members(ally) {
                if !defenders.contains(&member) && !attackers.contains(&member) {
                    defenders.push(member);
                }
            }
        }
    }
    let id = WarId(state.next_war);
    state.next_war += 1;
    crate::knowledge::on_war(content, state, &attackers, &defenders);
    state.wars.push(War { id, attackers, defenders, start: state.day, claim, losses: [0, 0] });
    events.push(Event::WarDeclared { war: id, attacker: issuer, defender: target });
    tidy_access(state, events);
}

/// People held by each side's members, and of those the people the other side occupies.
fn stakes(content: &Content, state: &State, war: &War) -> ([i64; 2], [i64; 2]) {
    let (mut pop, mut lost) = ([0i64; 2], [0i64; 2]);
    for (i, c) in state.counties.iter().enumerate() {
        let Some(side) = c.holder.and_then(|h| war.side_of(h)) else { continue };
        let p = content.counties[i].pop as i64;
        pop[side.index()] += p;
        if c.occupier.is_some_and(|o| war.side_of(o) == Some(side.other())) {
            lost[side.index()] += p;
        }
    }
    (pop, lost)
}

/// The war's score for the attackers, in basis points from -10,000 to 10,000.
pub fn score(content: &Content, state: &State, war: &War) -> i64 {
    let (pop, lost) = stakes(content, state, war);
    let taken = fx::mul_div(lost[1], fx::WHOLE, pop[1].max(1)) - fx::mul_div(lost[0], fx::WHOLE, pop[0].max(1));
    let manpower = economy::manpower_of_pop(content, pop[0] + pop[1]).max(1_000);
    let battles = fx::mul_div(war.losses[1] - war.losses[0], 2 * fx::WHOLE, manpower).clamp(-3_000, 3_000);
    (taken + battles).clamp(-fx::WHOLE, fx::WHOLE)
}

/// What a peace is worth to the side asking, against what the other side will give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeaceValue {
    /// What the terms are worth (basis points); negative when they give more than they take.
    pub cost: i64,
    /// The most the other side accepts.
    pub acceptance: i64,
}

pub struct Terms<'a> {
    pub war: WarId,
    pub counties: &'a [CountyId],
    pub subjugate: bool,
}

/// Why these terms can't be offered, or what they're worth.
pub fn value_peace(content: &Content, state: &State, issuer: NationId, terms: &Terms) -> Result<PeaceValue, String> {
    let name = |n: NationId| &content.nations[n.index()].name;
    let war = state.war(terms.war).ok_or("no such war")?;
    let side = war.side_of(issuer).ok_or("you aren't in this war")?;
    if war.leader(side) != issuer {
        return Err(format!("{} leads your side and makes the peace", name(war.leader(side))));
    }
    let other = war.leader(side.other());
    let (pop, _) = stakes(content, state, war);
    let mut cost = 0i64;
    let mut seen = Vec::new();
    for &county in terms.counties {
        let c = state.counties.get(county.index()).ok_or("no such county")?;
        let county_name = &content.counties[county.index()].name;
        if seen.contains(&county) {
            return Err(format!("{county_name} is named twice"));
        }
        seen.push(county);
        let p = content.counties[county.index()].pop as i64;
        match c.holder.and_then(|h| war.side_of(h)) {
            Some(s) if s == side.other() => {
                if !c.occupier.is_some_and(|o| war.side_of(o) == Some(side)) {
                    return Err(format!("your side doesn't occupy {county_name}"));
                }
                let worth = fx::mul_div(p, fx::WHOLE, pop[s.index()].max(1)).max(MIN_COUNTY_COST);
                // A claimed county comes at half the price.
                cost += if claims::has_claim(content, state, issuer, county) { worth / 2 } else { worth };
            }
            Some(s) => cost -= fx::mul_div(p, fx::WHOLE, pop[s.index()].max(1)).max(MIN_COUNTY_COST),
            None => return Err(format!("{county_name} isn't held by anyone in this war")),
        }
    }
    if terms.subjugate {
        let realm_pop = |head: NationId| -> i64 {
            (state.counties.iter().enumerate())
                .filter(|(_, c)| c.holder.is_some_and(|h| state.realm_of(h) == head))
                .map(|(i, _)| content.counties[i].pop as i64)
                .sum()
        };
        let (mine, theirs) = (realm_pop(issuer), realm_pop(other));
        if theirs > mine {
            return Err(format!("{} is too great to be made your subject", name(other)));
        }
        let left = state.holdings_of(other).any(|c| !terms.counties.contains(&c));
        if !left {
            return Err(format!("{} would have no land left to rule as your subject", name(other)));
        }
        cost += 6_000 + fx::mul_div(theirs, 4_000, mine.max(1));
    }
    let mine = if side == Side::Attackers { score(content, state, war) } else { -score(content, state, war) };
    let tired = state.nations[other.index()].exhaustion - state.nations[issuer.index()].exhaustion;
    Ok(PeaceValue { cost, acceptance: mine + tired / 2 })
}

pub fn peace_problem(content: &Content, state: &State, issuer: NationId, terms: &Terms) -> Result<(), String> {
    let value = value_peace(content, state, issuer, terms)?;
    if value.cost > value.acceptance {
        let war = state.war(terms.war).expect("valued");
        let other = war.leader(war.side_of(issuer).expect("valued").other());
        return Err(format!(
            "{} won't accept: the terms are worth {}%, and they'd give {}%",
            content.nations[other.index()].name,
            value.cost / 100,
            value.acceptance / 100
        ));
    }
    Ok(())
}

/// Makes a peace that has passed `peace_problem`.
pub fn make_peace(content: &Content, state: &mut State, issuer: NationId, terms: &Terms, events: &mut Vec<Event>) {
    let war = state.war(terms.war).expect("validated").clone();
    let side = war.side_of(issuer).expect("validated");
    let other = war.leader(side.other());
    let transfers: Vec<(CountyId, NationId)> = terms
        .counties
        .iter()
        .map(|&county| {
            let c = &state.counties[county.index()];
            let to_side = if c.holder.and_then(|h| war.side_of(h)) == Some(side) { side.other() } else { side };
            // To an ally that occupies it; what the leader's own realm occupies goes to the leader.
            let leader = war.leader(to_side);
            let to = c
                .occupier
                .filter(|&o| war.side_of(o) == Some(to_side) && state.realm_of(o) != state.realm_of(leader))
                .unwrap_or(leader);
            (county, to)
        })
        .collect();
    let losers: Vec<NationId> = transfers.iter().filter_map(|&(c, _)| state.counties[c.index()].holder).collect();
    let claimed: Vec<bool> = transfers.iter().map(|&(c, to)| claims::has_claim(content, state, to, c)).collect();
    state.cede(content, &transfers, events);
    // The winners' gains anger the realms near them; the claims on what they took are spent.
    for (&(county, to), claimed) in transfers.iter().zip(claimed) {
        if war.side_of(to) == Some(side) || to == war.leader(side) {
            claims::anger_at_taking(content, state, to, county, claimed);
        }
    }
    let realms = heads(state);
    let won: Vec<(CountyId, NationId)> = transfers.iter().map(|&(c, to)| (c, realms[to.index()])).collect();
    state.claims.retain(|c| !won.contains(&(c.county, realms[c.nation.index()])));
    end_war(content, state, war.id);
    if terms.subjugate {
        state.nations[other.index()].overlord = Some(issuer);
        state.alliances.retain(|&(a, b)| a != other && b != other);
        leave_wars(content, state, other, events);
    }
    events.push(Event::PeaceMade {
        war: war.id,
        attacker: war.leader(Side::Attackers),
        defender: war.leader(Side::Defenders),
        counties: transfers.len() as u32,
        subject: terms.subjugate.then_some(other),
    });
    for nation in losers {
        if state.holdings_of(nation).next().is_none() {
            fall(content, state, nation, events);
        }
    }
    tidy_access(state, events);
    send_home(content, state);
}

/// Ends a war: its occupations go back to their holders, and its leaders keep a truce.
fn end_war(content: &Content, state: &mut State, id: WarId) {
    let Ok(at) = state.wars.binary_search_by_key(&id, |w| w.id) else { return };
    let war = state.wars.remove(at);
    for c in &mut state.counties {
        let sides = (c.holder.and_then(|h| war.side_of(h)), c.occupier.and_then(|o| war.side_of(o)));
        if let (Some(a), Some(b)) = sides
            && a != b
        {
            c.occupier = None;
        }
        if c.siege.is_some_and(|s| war.side_of(s.by).is_some()) && c.holder.is_some_and(|h| war.side_of(h).is_some()) {
            c.siege = None;
        }
    }
    state.battles.retain(|b| b.war != id);
    let (a, b) = pair(war.leader(Side::Attackers), war.leader(Side::Defenders));
    let until = state.day + content.rules.truce_years * crate::calendar::DAYS_PER_YEAR;
    state.truces.retain(|t| (t.a, t.b) != (a, b) && t.until > state.day);
    state.truces.push(Truce { a, b, until });
    state.truces.sort_by_key(|t| (t.a, t.b));
}

/// Takes a nation and its realm out of every war: a war it leads ends with nothing changing hands.
fn leave_wars(content: &Content, state: &mut State, nation: NationId, events: &mut Vec<Event>) {
    let members = state.realm_members(nation);
    let led: Vec<War> = state
        .wars
        .iter()
        .filter(|w| members.iter().any(|&m| w.leader(Side::Attackers) == m || w.leader(Side::Defenders) == m))
        .cloned()
        .collect();
    for war in led {
        end_war(content, state, war.id);
        events.push(Event::PeaceMade {
            war: war.id,
            attacker: war.leader(Side::Attackers),
            defender: war.leader(Side::Defenders),
            counties: 0,
            subject: None,
        });
    }
    for war in &mut state.wars {
        war.attackers.retain(|n| !members.contains(n));
        war.defenders.retain(|n| !members.contains(n));
    }
}

/// A nation left with no land: its armies go, its subjects answer to no one, and it leaves its wars and alliances.
pub fn fall(content: &Content, state: &mut State, nation: NationId, events: &mut Vec<Event>) {
    state.armies.retain(|a| a.owner != nation);
    state.alliances.retain(|&(a, b)| a != nation && b != nation);
    for n in &mut state.nations {
        if n.overlord == Some(nation) {
            n.overlord = None;
        }
    }
    let led: Vec<WarId> = state
        .wars
        .iter()
        .filter(|w| w.leader(Side::Attackers) == nation || w.leader(Side::Defenders) == nation)
        .map(|w| w.id)
        .collect();
    for id in led {
        let war = state.war(id).expect("listed").clone();
        end_war(content, state, id);
        events.push(Event::PeaceMade {
            war: id,
            attacker: war.leader(Side::Attackers),
            defender: war.leader(Side::Defenders),
            counties: 0,
            subject: None,
        });
    }
    for war in &mut state.wars {
        war.attackers.retain(|&n| n != nation);
        war.defenders.retain(|&n| n != nation);
    }
    state.nations[nation.index()].overlord = None;
    events.push(Event::NationFell { nation });
    tidy_access(state, events);
}

/// Armies left in land they may no longer enter go home: to their nation's capital, or its first county; with no
/// land left, they disband.
pub fn send_home(content: &Content, state: &mut State) {
    for i in 0..state.armies.len() {
        let (owner, county) = (state.armies[i].owner, state.armies[i].county);
        if Access::new(state, owner).may_enter(county) {
            continue;
        }
        let capital = content.nations[owner.index()].capital;
        let home = if state.counties[capital.index()].holder == Some(owner) {
            Some(capital)
        } else {
            state.holdings_of(owner).next()
        };
        let army = &mut state.armies[i];
        army.path.clear();
        army.marched = 0;
        match home {
            Some(home) => army.county = home,
            None => army.men = 0,
        }
    }
    state.armies.retain(|a| a.men > 0);
}

pub fn alliance_problem(content: &Content, state: &State, issuer: NationId, with: NationId) -> Result<(), String> {
    let name = |n: NationId| &content.nations[n.index()].name;
    let w = state.nations.get(with.index()).ok_or("no such nation")?;
    if with == issuer {
        return Err("a nation can't ally with itself".into());
    }
    if state.nations[issuer.index()].overlord.is_some() {
        return Err("a subject makes no alliances of its own".into());
    }
    if w.overlord.is_some() {
        return Err(format!("{} is a subject and makes no alliances of its own", name(with)));
    }
    if state.allied(issuer, with) {
        return Err(format!("you are already allied with {}", name(with)));
    }
    if state.hostile(issuer, with) {
        return Err(format!("you are at war with {}", name(with)));
    }
    for n in [issuer, with] {
        if state.allies_of(n).count() >= MAX_ALLIES {
            return Err(format!("{} already has {MAX_ALLIES} allies", name(n)));
        }
    }
    let borders = borders(content, state);
    let strengths = strengths(state);
    let threat = NationId::all(state.nations.len()).find(|&r| {
        r != issuer
            && r != with
            && strengths[r.index()] > strengths[with.index()]
            && borders.binary_search(&pair(r, issuer)).is_ok()
            && borders.binary_search(&pair(r, with)).is_ok()
            && !state.allied(r, with)
    });
    if threat.is_none() {
        return Err(format!("{} sees no common threat to ally against", name(with)));
    }
    Ok(())
}

pub fn ally(content: &Content, state: &mut State, a: NationId, b: NationId, events: &mut Vec<Event>) {
    let p = pair(a, b);
    if let Err(at) = state.alliances.binary_search(&p) {
        state.alliances.insert(at, p);
        events.push(Event::AllianceMade { a: p.0, b: p.1 });
        let a_members = state.realm_members(state.realm_of(a));
        let b_members = state.realm_members(state.realm_of(b));
        crate::knowledge::on_war(content, state, &a_members, &b_members);
    }
}

pub fn break_alliance(state: &mut State, a: NationId, b: NationId, events: &mut Vec<Event>) {
    let p = pair(a, b);
    if let Ok(at) = state.alliances.binary_search(&p) {
        state.alliances.remove(at);
        events.push(Event::AllianceBroken { a: p.0, b: p.1 });
    }
}

pub fn access_problem(content: &Content, state: &State, issuer: NationId, host: NationId) -> Result<(), String> {
    let name = |n: NationId| &content.nations[n.index()].name;
    let h = state.nations.get(host.index()).ok_or("no such nation")?;
    if host == issuer {
        return Err("your armies already cross your own land".into());
    }
    if let Some(overlord) = state.nations[issuer.index()].overlord {
        return Err(format!("you answer to {}, who asks for access", name(overlord)));
    }
    if let Some(overlord) = h.overlord {
        return Err(format!("{} is a subject of {}: ask {}", name(host), name(overlord), name(state.realm_of(host))));
    }
    if state.hostile(issuer, host) {
        return Err(format!("you are at war with {}", name(host)));
    }
    if state.allied(issuer, host) {
        return Err(format!("your armies already cross your ally {}'s land", name(host)));
    }
    if state.grants_access(host, issuer) {
        return Err(format!("{} already lets your armies cross", name(host)));
    }
    if let Some(ally) = state.allies_of(host).find(|&a| state.hostile(issuer, a)) {
        return Err(format!("{} won't let the enemy of its ally {} cross", name(host), name(ally)));
    }
    Ok(())
}

pub fn grant_access(state: &mut State, host: NationId, guest: NationId, events: &mut Vec<Event>) {
    if let Err(at) = state.access.binary_search(&(host, guest)) {
        state.access.insert(at, (host, guest));
        events.push(Event::AccessGranted { host, guest });
    }
}

/// Ends military access between two nations, either way.
pub fn end_access(state: &mut State, a: NationId, b: NationId, events: &mut Vec<Event>) {
    state.access.retain(|&(host, guest)| {
        let keep = !((host, guest) == (a, b) || (host, guest) == (b, a));
        if !keep {
            events.push(Event::AccessEnded { host, guest });
        }
        keep
    });
}

/// Access holds only between realm heads that still hold land and aren't at war with each other.
pub fn tidy_access(state: &mut State, events: &mut Vec<Event>) {
    let ended: Vec<(NationId, NationId)> = (state.access.iter().copied())
        .filter(|&(host, guest)| {
            [host, guest]
                .iter()
                .any(|n| state.nations[n.index()].overlord.is_some() || state.holdings_of(*n).next().is_none())
                || state.hostile(host, guest)
        })
        .collect();
    for (host, guest) in ended {
        end_access(state, host, guest, events);
    }
}

/// Monthly: war wears on nations, the more so as their land is occupied; peace eases it.
pub fn monthly(content: &Content, state: &mut State, _events: &mut Vec<Event>) {
    let mut held = vec![0i64; state.nations.len()];
    let mut lost = vec![0i64; state.nations.len()];
    for (i, c) in state.counties.iter().enumerate() {
        if let Some(h) = c.holder {
            held[h.index()] += content.counties[i].pop as i64;
            if c.occupier.is_some() {
                lost[h.index()] += content.counties[i].pop as i64;
            }
        }
    }
    for i in 0..state.nations.len() {
        let change = if state.at_war(NationId::new(i)) { 40 + fx::mul_div(lost[i], 300, held[i].max(1)) } else { -150 };
        let nation = &mut state.nations[i];
        nation.exhaustion = (nation.exhaustion + change).clamp(0, fx::WHOLE);
    }
    state.truces.retain(|t| t.until > state.day);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny, tiny_id};

    #[test]
    fn war_needs_independence_a_border_and_no_truce() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let n = |id| tiny_id::nation(&world, id);
        let (alba, brem, cora) = (n("alba"), n("brem"), n("cora"));
        assert_eq!(
            declare_problem(content, &state, cora, brem, None),
            Err("you answer to Alba, who decides on war".into())
        );
        assert!(
            declare_problem(content, &state, brem, cora, None).unwrap_err().starts_with("Cora is a subject of Alba")
        );
        assert_eq!(declare_problem(content, &state, brem, alba, None), Ok(()));
        let mut events = Vec::new();
        declare(content, &mut state, brem, alba, None, &mut events);
        // Alba brings its subject.
        assert_eq!((state.wars[0].attackers.clone(), state.wars[0].defenders.clone()), (vec![brem], vec![alba, cora]));
        assert!(state.hostile(cora, brem));
        assert!(declare_problem(content, &state, brem, alba, None).unwrap_err().contains("already at war"));
        state.wars.clear();
        state.truces.push(Truce { a: alba, b: brem, until: 10 });
        assert!(declare_problem(content, &state, alba, brem, None).unwrap_err().contains("truce"));
    }

    #[test]
    fn the_score_counts_occupation_and_a_peace_takes_what_it_occupies() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let n = |id| tiny_id::nation(&world, id);
        let c = |id| tiny_id::county(&world, id);
        let (alba, brem) = (n("alba"), n("brem"));
        let mut events = Vec::new();
        declare(content, &mut state, alba, brem, None, &mut events);
        // Declared with no claim; the weariness that costs is left out here.
        state.nations[alba.index()].exhaustion = 0;
        let id = state.wars[0].id;
        // Half of Brem's people occupied: half the score.
        state.counties[c("brem-2").index()].occupier = Some(alba);
        assert_eq!(score(content, &state, &state.wars[0]), 5_000);
        let take = [c("brem-2")];
        let terms = Terms { war: id, counties: &take, subjugate: false };
        assert_eq!(value_peace(content, &state, alba, &terms), Ok(PeaceValue { cost: 5_000, acceptance: 5_000 }));
        // Brem may give it up of its own accord; Alba may not ask for more than it occupies.
        assert_eq!(peace_problem(content, &state, brem, &Terms { war: id, counties: &take, subjugate: false }), Ok(()));
        let both = [c("brem-1"), c("brem-2")];
        assert!(
            value_peace(content, &state, alba, &Terms { war: id, counties: &both, subjugate: false })
                .unwrap_err()
                .contains("doesn't occupy Brem One")
        );
        make_peace(content, &mut state, alba, &terms, &mut events);
        assert_eq!(state.counties[c("brem-2").index()].holder, Some(alba));
        assert!(state.wars.is_empty());
        assert!(state.truce(alba, brem).is_some());
        // Brem-2 left Brem's province: a new province of the same name, led by it.
        let province = state.province(state.counties[c("brem-2").index()].province).unwrap();
        assert_eq!((province.name.as_str(), province.holder, province.capital), ("Brem", Some(alba), c("brem-2")));
    }

    #[test]
    fn a_beaten_leader_becomes_a_subject_or_falls() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let n = |id| tiny_id::nation(&world, id);
        let c = |id| tiny_id::county(&world, id);
        let (alba, brem) = (n("alba"), n("brem"));
        let mut events = Vec::new();
        declare(content, &mut state, alba, brem, None, &mut events);
        // Declared with no claim; the weariness that costs is left out here.
        state.nations[alba.index()].exhaustion = 0;
        for county in ["brem-1", "brem-2"] {
            state.counties[c(county).index()].occupier = Some(alba);
        }
        let id = state.wars[0].id;
        let terms = Terms { war: id, counties: &[], subjugate: true };
        assert_eq!(value_peace(content, &state, alba, &terms).unwrap().acceptance, 10_000);
        let mut s = state.clone();
        make_peace(content, &mut s, alba, &terms, &mut events);
        assert_eq!(s.nations[brem.index()].overlord, Some(alba));
        // Taking all its land instead: Brem falls.
        let all = [c("brem-1"), c("brem-2")];
        make_peace(content, &mut state, alba, &Terms { war: id, counties: &all, subjugate: false }, &mut events);
        assert!(events.contains(&Event::NationFell { nation: brem }));
        assert!(state.armies.iter().all(|a| a.owner != brem));
    }

    #[test]
    fn allies_join_against_a_common_threat() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let n = |id| tiny_id::nation(&world, id);
        let (alba, brem) = (n("alba"), n("brem"));
        // Only two realms: no third to fear.
        assert!(alliance_problem(content, &state, alba, brem).unwrap_err().contains("no common threat"));
        let mut events = Vec::new();
        ally(content, &mut state, alba, brem, &mut events);
        assert!(declare_problem(content, &state, alba, brem, None).unwrap_err().contains("allied"));
        break_alliance(&mut state, alba, brem, &mut events);
        assert_eq!(events.len(), 2);
    }
}
