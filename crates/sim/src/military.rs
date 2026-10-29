//! Armies: raised from manpower, marching county to county over the content's links, fighting battles that last
//! days, besieging counties to occupy them, and wearing down or filling up month by month.
//!
//! - **Marching:** each link takes its length over a day's march, longer into rough ground, plus days for a strait. An
//!   army may enter land no state holds, its own realm's, its allies' and its enemies'.
//! - **Battles:** two armies of nations at war meet in a county and fight each day until one side's morale breaks.
//!   Each side's men inflict 1.5% of their number a day, scaled by morale and a roll of 75% to 125%; the side at home
//!   in rough ground takes less. Morale falls with the day's losses. The broken side loses a twentieth more in the
//!   rout and falls back to a neighboring county with no enemy in it, or is destroyed.
//! - **Sieges:** an army of at least a regiment standing in a county its enemy controls besieges its seat; when the
//!   days run out, the county is occupied (or freed, if it was its own side's, in half the time). Rough ground and
//!   each level of the seat's walls take longer; a garrison holds out unless the besiegers are three to one, and
//!   wears down as the siege goes on.
//! - **Each month:** armies in their realm's land fill up from manpower and recover morale; in enemy land they lose
//!   a hundredth of their men; beyond what a county can feed, a fiftieth of the excess.

use crate::content::{Content, Link, Terrain};
use crate::event::Event;
use crate::fx;
use crate::ids::{ArmyId, CountyId, NationId};
use crate::rng::Rng;
use crate::state::{Battle, Side, State};

/// Morale at its fullest, in basis points.
pub const FULL_MORALE: i64 = 10_000;
/// The most regiments one order trains.
pub const MAX_TRAIN: u32 = 50;

/// `regiments` split by a template's shares (percent by unit id), the largest remainders rounded up.
pub fn by_template(template: &[u32], regiments: u32) -> Vec<u32> {
    let total: u32 = template.iter().sum::<u32>().max(1);
    let mut out: Vec<u32> = template.iter().map(|&s| regiments * s / total).collect();
    let mut rest: Vec<(u32, usize)> = template.iter().enumerate().map(|(i, &s)| (regiments * s % total, i)).collect();
    rest.sort_by(|a, b| b.cmp(a));
    let short = regiments - out.iter().sum::<u32>();
    for &(_, i) in rest.iter().take(short as usize) {
        out[i] += 1;
    }
    out
}

/// A regiment's monthly upkeep in a template's mix.
pub fn template_upkeep(content: &Content, template: &[u32]) -> i64 {
    let total: u32 = template.iter().sum::<u32>().max(1);
    template.iter().zip(&content.units).map(|(&s, u)| u.upkeep * s as i64).sum::<i64>() / total as i64
}

/// An army's monthly upkeep.
pub fn upkeep(content: &Content, army: &crate::state::Army) -> i64 {
    army.units.iter().zip(&content.units).map(|(&n, u)| n as i64 * u.upkeep).sum()
}

/// An army's marching speed: its slowest unit's, in percent of a day's march.
pub fn speed_pct(content: &Content, army: &crate::state::Army) -> u32 {
    army.units.iter().zip(&content.units).filter(|(n, _)| **n > 0).map(|(_, u)| u.speed_pct).min().unwrap_or(100)
}

/// An army's men in each unit, in proportion to its regiments.
fn men_by_unit(army: &crate::state::Army) -> impl Iterator<Item = i64> + '_ {
    let regiments = army.regiments().max(1) as i64;
    army.units.iter().map(move |&n| army.men as i64 * n as i64 / regiments)
}

/// What a county's ground does to armies: percent of the time to march in, percent of the time to besiege it, and
/// percent fewer losses its defenders take.
pub fn ground(terrain: Terrain) -> (u32, u32, i64) {
    match terrain {
        Terrain::Plains => (100, 100, 0),
        Terrain::Steppe => (90, 100, 0),
        Terrain::Desert => (150, 125, 0),
        Terrain::Tundra => (150, 100, 10),
        Terrain::Plateau => (125, 125, 10),
        Terrain::Hills => (125, 150, 25),
        Terrain::Forest => (125, 125, 25),
        Terrain::Marsh => (150, 150, 30),
        Terrain::Jungle => (175, 150, 30),
        Terrain::Mountains => (175, 200, 50),
    }
}

/// Days to march a link into the county it leads to, at the usual pace.
pub fn leg_days(content: &Content, link: &Link) -> u32 {
    leg_days_at(content, link, 100)
}

/// Days to march a link at `speed_pct` of the usual pace.
pub fn leg_days_at(content: &Content, link: &Link, speed_pct: u32) -> u32 {
    let (march_pct, _, _) = ground(content.counties[link.to.index()].terrain);
    let per_day = content.rules.march_km_per_day * speed_pct.max(1);
    (link.km * march_pct).div_ceil(per_day).max(1) + if link.strait { content.rules.strait_days } else { 0 }
}

/// The link from one county to a neighbor.
pub fn link(content: &Content, from: CountyId, to: CountyId) -> Option<&Link> {
    content.counties[from.index()].links.iter().find(|l| l.to == to)
}

/// Days a siege of the county takes: longer in rough ground, and for each level of its seat's walls.
pub fn siege_days(content: &Content, state: &State, county: CountyId) -> u32 {
    let (_, siege_pct, _) = ground(content.counties[county.index()].terrain);
    let walls = crate::towns::walls(content, state, crate::towns::seat(content, county));
    content.rules.siege_days * siege_pct / 100 * (100 + walls * content.rules.wall_siege_pct) / 100
}

/// Whether besiegers of `men` are enough to invest a county seat's garrison: three to one.
pub fn invests(state: &State, content: &Content, county: CountyId, men: u32) -> bool {
    men >= 3 * state.towns[crate::towns::seat(content, county).index()].garrison
}

/// Who may enter which counties: their own realm's, their allies', their enemies', the realms that grant them
/// military access, and land no state holds. Worked out per holder as asked, so a route asks each holder once.
pub struct Access<'a> {
    state: &'a State,
    nation: NationId,
    realm: NationId,
    known: Vec<Option<bool>>,
}

impl<'a> Access<'a> {
    pub fn new(state: &'a State, nation: NationId) -> Self {
        Self { state, nation, realm: state.realm_of(nation), known: vec![None; state.nations.len()] }
    }

    pub fn may_enter(&mut self, county: CountyId) -> bool {
        let Some(holder) = self.state.counties[county.index()].holder else { return true };
        *self.known[holder.index()].get_or_insert_with(|| {
            let realm = self.state.realm_of(holder);
            realm == self.realm
                || self.state.allied(realm, self.realm)
                || self.state.hostile(self.nation, holder)
                || self.state.grants_access(realm, self.realm)
        })
    }
}

/// The days to reach each county from `from`, marching as `nation` may, and the county each is reached from; `None`
/// where it can't be reached within `max_days`.
pub struct Reach {
    pub days: Vec<u32>,
    pub from: Vec<Option<CountyId>>,
}

impl Reach {
    pub fn new(content: &Content, state: &State, nation: NationId, start: CountyId, max_days: u32) -> Self {
        let mut access = Access::new(state, nation);
        Self::search(content, start, max_days, |c| access.may_enter(c))
    }

    /// The way over land with every border open, as if the army might go anywhere: what's left out lies across the
    /// sea.
    pub fn open(content: &Content, start: CountyId, max_days: u32) -> Self {
        Self::search(content, start, max_days, |_| true)
    }

    fn search(content: &Content, start: CountyId, max_days: u32, mut may_enter: impl FnMut(CountyId) -> bool) -> Self {
        let n = content.counties.len();
        let mut days = vec![u32::MAX; n];
        let mut from = vec![None; n];
        let mut queue = std::collections::BinaryHeap::new();
        days[start.index()] = 0;
        queue.push(std::cmp::Reverse((0u32, start)));
        while let Some(std::cmp::Reverse((d, at))) = queue.pop() {
            if d > days[at.index()] {
                continue;
            }
            for link in &content.counties[at.index()].links {
                let next = d + leg_days(content, link);
                if next < days[link.to.index()] && next <= max_days && may_enter(link.to) {
                    days[link.to.index()] = next;
                    from[link.to.index()] = Some(at);
                    queue.push(std::cmp::Reverse((next, link.to)));
                }
            }
        }
        Self { days, from }
    }

    pub fn reaches(&self, county: CountyId) -> bool {
        self.days[county.index()] != u32::MAX
    }

    /// The counties to march through to `to`, the next first; `None` if it isn't reached.
    pub fn path_to(&self, to: CountyId) -> Option<Vec<CountyId>> {
        if !self.reaches(to) {
            return None;
        }
        let mut path = vec![to];
        let mut at = to;
        while let Some(prev) = self.from[at.index()] {
            path.push(prev);
            at = prev;
        }
        path.pop();
        path.reverse();
        Some(path)
    }
}

/// The way `nation`'s army can march from one county to another, the next county first.
pub fn route(
    content: &Content,
    state: &State,
    nation: NationId,
    from: CountyId,
    to: CountyId,
) -> Option<Vec<CountyId>> {
    Reach::new(content, state, nation, from, u32::MAX - 1).path_to(to)
}

/// What keeps an army from a county it can't march to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    /// No way over land: the county lies across the sea, and armies cross it only by the straits.
    Sea,
    /// The first realm on the shortest way over land that doesn't let the army in, by its head.
    Realm(NationId),
}

/// Why `nation`'s army can't march from one county to another; `None` if it can.
pub fn blocker(content: &Content, state: &State, nation: NationId, from: CountyId, to: CountyId) -> Option<Blocker> {
    if route(content, state, nation, from, to).is_some() {
        return None;
    }
    let Some(way) = Reach::open(content, from, u32::MAX - 1).path_to(to) else { return Some(Blocker::Sea) };
    let mut access = Access::new(state, nation);
    let closed = way.into_iter().find(|&c| !access.may_enter(c))?;
    Some(Blocker::Realm(state.realm_of(state.counties[closed.index()].holder?)))
}

/// A blocker in words for the player.
pub fn blocker_text(content: &Content, state: &State, to: CountyId, blocker: Blocker) -> String {
    let county = &content.counties[to.index()].name;
    match blocker {
        Blocker::Sea => format!("{county} lies across the sea: armies cross it only by the straits until fleets come"),
        Blocker::Realm(realm) => {
            let name = &content.nations[realm.index()].name;
            if state.counties[to.index()].holder.is_some_and(|h| state.realm_of(h) == realm) {
                format!("{name} doesn't let your armies in: ask it for military access, or declare war")
            } else {
                format!("the way to {county} crosses {name}'s land: ask it for military access, or declare war")
            }
        }
    }
}

/// Each county where armies stand, with the indices of its armies (into `state.armies`), by county.
pub fn gatherings(state: &State) -> Vec<(CountyId, Vec<usize>)> {
    let mut at: Vec<(CountyId, usize)> = state.armies.iter().enumerate().map(|(i, a)| (a.county, i)).collect();
    at.sort();
    let mut out: Vec<(CountyId, Vec<usize>)> = Vec::new();
    for (county, i) in at {
        match out.last_mut() {
            Some((c, list)) if *c == county => list.push(i),
            _ => out.push((county, vec![i])),
        }
    }
    out
}

/// Whether an enemy of `nation` has an army in the county.
pub fn enemy_in(state: &State, nation: NationId, county: CountyId) -> bool {
    state.armies.iter().any(|a| a.county == county && state.hostile(nation, a.owner))
}

/// Daily: armies on the march move along their paths; an army facing an enemy where it stands holds there.
pub fn march(content: &Content, state: &mut State, _events: &mut Vec<Event>) {
    let held: Vec<bool> = (0..state.armies.len())
        .map(|i| {
            let a = &state.armies[i];
            !a.path.is_empty() && enemy_in(state, a.owner, a.county)
        })
        .collect();
    for (i, held) in held.into_iter().enumerate() {
        if state.armies[i].path.is_empty() || held {
            continue;
        }
        let (owner, at, next) = {
            let a = &state.armies[i];
            (a.owner, a.county, a.path[0])
        };
        let link = link(content, at, next).copied();
        let open = Access::new(state, owner).may_enter(next);
        let army = &mut state.armies[i];
        let Some(link) = link.filter(|_| open) else {
            army.path.clear();
            army.marched = 0;
            continue;
        };
        army.marched += 1;
        let speed = speed_pct(content, army);
        if army.marched >= leg_days_at(content, &link, speed) {
            army.county = next;
            army.path.remove(0);
            army.marched = 0;
        }
    }
}

/// Daily: in each county where enemies stand together, a day of battle.
pub fn battles(content: &Content, state: &mut State, events: &mut Vec<Event>) {
    // Each fight: its county, its war, and the armies of the war's attackers and defenders there.
    let mut fights = Vec::new();
    for (county, armies) in gatherings(state) {
        let owner = |i: usize| state.armies[i].owner;
        let war = armies.iter().find_map(|&i| armies.iter().find_map(|&j| state.war_between(owner(i), owner(j))));
        let Some(war) = war else { continue };
        let on = |side: Side| -> Vec<usize> {
            armies.iter().copied().filter(|&i| war.side_of(owner(i)) == Some(side)).collect()
        };
        fights.push((county, war.id, [on(Side::Attackers), on(Side::Defenders)]));
    }
    // Battles whose armies parted end without a result.
    state.battles.retain(|b| fights.iter().any(|f| f.0 == b.county && f.1 == b.war));
    if fights.is_empty() {
        return;
    }
    let caps: Vec<i64> = state.nations.iter().map(|n| n.manpower_cap).collect();
    let mut gone: Vec<ArmyId> = Vec::new();
    for (county, war, sides) in fights {
        let at = match state.battles.binary_search_by_key(&county, |b| b.county) {
            Ok(at) if state.battles[at].war == war => at,
            Ok(at) => {
                state.battles[at] = Battle { county, war, start: state.day, losses: [0, 0] };
                at
            }
            Err(at) => {
                state.battles.insert(at, Battle { county, war, start: state.day, losses: [0, 0] });
                at
            }
        };
        let men = [0, 1].map(|k| sides[k].iter().map(|&i| state.armies[i].men as i64).sum::<i64>());
        // Each side's men in each unit.
        let mix = [0, 1].map(|k| {
            let mut mix = vec![0i64; content.units.len()];
            for &i in &sides[k] {
                for (t, n) in men_by_unit(&state.armies[i]).enumerate() {
                    mix[t] += n;
                }
            }
            mix
        });
        let terrain = content.counties[county.index()].terrain;
        // Horse charges harder in the open and worse in rough ground, and against pikes.
        let horse_pct: i64 = match terrain {
            Terrain::Plains | Terrain::Steppe | Terrain::Desert => 125,
            Terrain::Plateau | Terrain::Tundra => 100,
            _ => 60,
        };
        let pike_share = [0, 1].map(|k| {
            let pikes: i64 = content.units.iter().zip(&mix[k]).filter(|(u, _)| u.anti_horse).map(|(_, n)| *n).sum();
            pikes * 100 / men[k].max(1)
        });
        // What each side's men deal, in hundredths of a levy spearman's, and how much of it the other side takes.
        let attack = [0, 1].map(|k| {
            let points: i64 = content
                .units
                .iter()
                .zip(&mix[k])
                .map(|(u, &n)| {
                    let mut shock = u.shock as i64 * 100;
                    if u.arm == crate::content::Arm::Horse {
                        shock = shock * horse_pct / 100 * (100 - pike_share[1 - k] / 2) / 100;
                    }
                    n * (u.fire as i64 * 100 + shock)
                })
                .sum();
            points / 2 / men[k].max(1)
        });
        let exposure = [0, 1].map(|k| {
            let taken: i64 = content.units.iter().zip(&mix[k]).map(|(u, &n)| n * 300 / (1 + u.defence as i64)).sum();
            taken / men[k].max(1)
        });
        let morale = [0, 1].map(|k| {
            let weighted: i64 = sides[k].iter().map(|&i| state.armies[i].men as i64 * state.armies[i].morale).sum();
            weighted / men[k].max(1)
        });
        // The side at home: the one that controls the county, which takes less in rough ground.
        let home = state.controller(county).and_then(|c| state.war(war).expect("fought").side_of(c));
        let (_, _, defense) = ground(content.counties[county.index()].terrain);
        let mut rng = Rng::stream(state.seed, "battle", &[state.day as u64, county.0 as u64]);
        let rolls = [rng.between(75, 125), rng.between(75, 125)];
        // What each side takes: hits[0] the attackers', hits[1] the defenders'.
        let hits = [1, 0].map(|k: usize| {
            let mut hits = fx::mul_div(men[k] * 150, rolls[k], 100 * fx::WHOLE);
            hits = fx::mul_div(hits, 5_000 + morale[k].max(0) / 2, fx::WHOLE);
            hits = fx::mul_div(hits, attack[k] * exposure[1 - k], 100 * 100);
            if home.is_some_and(|h| h.index() != k) {
                hits = fx::mul_div(hits, 100, 100 + defense);
            }
            hits.min(men[1 - k])
        });
        let mut lost = [0i64; 2];
        let mut after = [0i64; 2];
        for k in 0..2 {
            let blow = 600 + fx::mul_div(hits[k], 60_000, men[k].max(1));
            let mut left = hits[k];
            for (n, &i) in sides[k].iter().enumerate() {
                let army = &mut state.armies[i];
                let share =
                    if n + 1 == sides[k].len() { left } else { fx::mul_div(hits[k], army.men as i64, men[k].max(1)) };
                let share = share.min(army.men as i64).min(left);
                army.men -= share as u32;
                army.morale -= blow;
                left -= share;
                lost[k] += share;
                let nation = &mut state.nations[army.owner.index()];
                let weariness = fx::mul_div(share, 2_000, caps[army.owner.index()].max(1_000));
                nation.exhaustion = (nation.exhaustion + weariness).min(fx::WHOLE);
            }
            after[k] = morale[k] - blow;
        }
        let w = state.wars.binary_search_by_key(&war, |w| w.id).expect("fought");
        for (k, lost) in lost.into_iter().enumerate() {
            state.battles[at].losses[k] += lost;
            state.wars[w].losses[k] += lost;
        }
        let broken = [0, 1].map(|k| after[k] <= 0 || men[k] - lost[k] <= 0);
        let loser = match broken {
            [false, false] => continue,
            [true, false] => 0,
            [false, true] => 1,
            // Both broke: the side with more heart left holds the field, or else the one at home.
            [true, true] if after[0] != after[1] => usize::from(after[0] > after[1]),
            [true, true] => usize::from(home == Some(Side::Attackers)),
        };
        let battle = state.battles.remove(at);
        // The winner's horse cuts down the fleeing: a twentieth of the loser's men, and up to twice that.
        let horse: i64 = content
            .units
            .iter()
            .zip(&mix[1 - loser])
            .filter(|(u, _)| u.arm == crate::content::Arm::Horse)
            .map(|(_, n)| *n)
            .sum();
        let pursuit = 100 + horse * 100 / men[1 - loser].max(1);
        let mut rout = 0i64;
        for &i in &sides[loser] {
            let army = &mut state.armies[i];
            let fled = (army.men as i64 / 20 * pursuit / 100) as u32;
            army.men -= fled;
            rout += fled as i64;
        }
        state.wars[w].losses[loser] += rout;
        events.push(Event::BattleFought {
            county,
            winner: state.armies[sides[1 - loser][0]].owner,
            loser: state.armies[sides[loser][0]].owner,
            winner_losses: battle.losses[1 - loser],
            loser_losses: battle.losses[loser] + rout,
        });
        for &i in &sides[loser] {
            if !retreat(content, state, i) {
                let a = &state.armies[i];
                events.push(Event::ArmyDestroyed { army: a.id, owner: a.owner, county });
                gone.push(a.id);
            }
        }
    }
    state.armies.retain(|a| a.men > 0 && !gone.contains(&a.id));
}

/// Sends a beaten army to a neighboring county it may enter with no enemy in it, its own side's first; false if
/// there's none.
fn retreat(content: &Content, state: &mut State, i: usize) -> bool {
    let (owner, from) = (state.armies[i].owner, state.armies[i].county);
    let realm = state.realm_of(owner);
    let mut access = Access::new(state, owner);
    let mut options: Vec<(bool, CountyId)> = content.counties[from.index()]
        .links
        .iter()
        .filter(|l| access.may_enter(l.to) && !enemy_in(state, owner, l.to))
        .map(|l| (state.controller(l.to).is_none_or(|c| state.realm_of(c) != realm), l.to))
        .collect();
    options.sort();
    let Some(&(_, to)) = options.first() else { return false };
    let army = &mut state.armies[i];
    army.county = to;
    army.path.clear();
    army.marched = 0;
    army.morale = 0;
    true
}

/// Daily: armies standing in a county their enemy controls besiege it; a siege that runs its days occupies the
/// county, or frees it if it's its own side's.
pub fn sieges(content: &Content, state: &mut State, events: &mut Vec<Event>) {
    let groups = gatherings(state);
    let mut besieged = Vec::new();
    for (county, armies) in groups {
        let c = &state.counties[county.index()];
        let (Some(holder), Some(controller)) = (c.holder, state.controller(county)) else { continue };
        if state.battles.binary_search_by_key(&county, |b| b.county).is_ok() {
            continue;
        }
        let besiegers: Vec<usize> = armies
            .iter()
            .copied()
            .filter(|&i| state.armies[i].path.is_empty() && state.hostile(state.armies[i].owner, controller))
            .collect();
        let men: u32 = besiegers.iter().map(|&i| state.armies[i].men).sum();
        let Some(&first) = besiegers.first() else { continue };
        if men < content.rules.regiment_men {
            continue;
        }
        let by = state.armies[first].owner;
        besieged.push(county);
        let freeing = !state.hostile(by, holder);
        // Guns: each regiment's siege power cuts the time by 3%, by at most 60%.
        let guns: u32 = besiegers
            .iter()
            .flat_map(|&i| state.armies[i].units.iter().zip(&content.units).map(|(&n, u)| n * u.siege))
            .sum();
        let need = siege_days(content, state, county) * (100 - (3 * guns).min(60)) / 100 / if freeing { 2 } else { 1 };
        // Too few to invest the walls: the siege holds where it is. Else the garrison wears down day by day.
        let invested = freeing || invests(state, content, county, men);
        let seat = crate::towns::seat(content, county);
        let days = match state.counties[county.index()].siege {
            Some(s) if s.by == by => s.days + u32::from(invested),
            _ => u32::from(invested),
        };
        let garrison = &mut state.towns[seat.index()].garrison;
        if invested && !freeing {
            *garrison -= (*garrison).div_ceil(need.saturating_sub(days).max(1));
        }
        let c = &mut state.counties[county.index()];
        if days >= need.max(1) {
            c.siege = None;
            c.occupier = if freeing { None } else { Some(by) };
            events.push(Event::CountyControlChanged { county, holder, occupier: c.occupier });
            if !freeing {
                state.towns[seat.index()].garrison = 0;
            }
        } else {
            c.siege = Some(crate::state::Siege { by, days });
        }
    }
    for (i, c) in state.counties.iter_mut().enumerate() {
        if c.siege.is_some() && besieged.binary_search(&CountyId::new(i)).is_err() {
            c.siege = None;
        }
    }
}

/// Monthly: armies in their realm's land fill up from manpower and recover morale (less if their nation is in
/// debt); armies in enemy land lose men, and so do those beyond what their county can feed.
pub fn monthly(content: &Content, state: &mut State, _events: &mut Vec<Event>) {
    let full = content.rules.regiment_men;
    for i in 0..state.armies.len() {
        let (owner, county) = (state.armies[i].owner, state.armies[i].county);
        if state.battles.binary_search_by_key(&county, |b| b.county).is_ok() {
            continue;
        }
        let controller = state.controller(county);
        let home = controller.is_some_and(|c| state.realm_of(c) == state.realm_of(owner));
        let enemy = controller.is_some_and(|c| state.hostile(owner, c));
        let broke = state.nations[owner.index()].treasury < 0;
        let supply = 20_000 + content.counties[county.index()].pop / 4;
        let army = &state.armies[i];
        let mut men = army.men;
        if home && army.path.is_empty() {
            let want = (army.regiments() * full).saturating_sub(men).min(army.regiments() * full / 4);
            let take = (want as i64).min(state.nations[owner.index()].manpower.max(0)) as u32;
            men += take;
            state.nations[owner.index()].manpower -= take as i64;
        }
        if enemy {
            men -= men / 100;
        }
        if men > supply {
            men -= (men - supply) / 50;
        }
        let army = &mut state.armies[i];
        army.men = men;
        let recover = if broke {
            -1_500
        } else if home {
            3_000
        } else {
            1_500
        };
        army.morale = (army.morale + recover).clamp(0, FULL_MORALE);
    }
    state.armies.retain(|a| a.men > 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::War;
    use crate::testing::{tiny, tiny_id};

    fn at_war(state: &mut State, attackers: Vec<NationId>, defenders: Vec<NationId>) {
        state.wars.push(War { id: crate::ids::WarId(0), attackers, defenders, start: 0, claim: None, losses: [0, 0] });
    }

    #[test]
    fn legs_take_longer_over_straits_and_rough_ground() {
        let world = tiny();
        let content = &world.content;
        let (alba_2, alba_3) = (tiny_id::county(&world, "alba-2"), tiny_id::county(&world, "alba-3"));
        let brem_1 = tiny_id::county(&world, "brem-1");
        // 100 km at 25 a day on plains; the strait adds 3 days.
        assert_eq!(leg_days(content, link(content, alba_2, alba_3).unwrap()), 4);
        assert_eq!(leg_days(content, link(content, alba_3, brem_1).unwrap()), 7);
    }

    #[test]
    fn routes_go_only_where_the_army_may() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let c = |id| tiny_id::county(&world, id);
        // Alba may cross Cora's land (its subject) and the wilds, not Brem's at peace.
        assert_eq!(route(content, &state, alba, c("alba-1"), c("wild-1")), Some(vec![c("cora-1"), c("wild-1")]));
        assert_eq!(route(content, &state, alba, c("alba-1"), c("brem-2")), None);
        at_war(&mut state, vec![alba, tiny_id::nation(&world, "cora")], vec![brem]);
        assert_eq!(route(content, &state, alba, c("alba-2"), c("brem-1")), Some(vec![c("alba-3"), c("brem-1")]));
    }

    #[test]
    fn a_refused_march_names_the_realm_or_the_sea_in_its_way() {
        let world = tiny();
        let content = &world.content;
        let state = State::start(content, 1);
        let alba = tiny_id::nation(&world, "alba");
        let brem = tiny_id::nation(&world, "brem");
        let c = |id| tiny_id::county(&world, id);
        assert_eq!(blocker(content, &state, alba, c("alba-1"), c("wild-1")), None);
        // Brem-2 is nearest through Brem-1 across the strait; Brem's land is closed either way.
        assert_eq!(blocker(content, &state, alba, c("alba-1"), c("brem-2")), Some(Blocker::Realm(brem)));
        assert_eq!(blocker(content, &state, alba, c("alba-1"), c("isle-1")), Some(Blocker::Sea));
        assert_eq!(
            blocker_text(content, &state, c("isle-1"), Blocker::Sea),
            "Isle One lies across the sea: armies cross it only by the straits until fleets come"
        );
        // To land no one holds beyond Alba's, the way is named.
        let mut state = state;
        state.counties[c("alba-2").index()].holder = None;
        let way = blocker(content, &state, brem, c("brem-1"), c("alba-2")).unwrap();
        assert_eq!(way, Blocker::Realm(alba));
        assert_eq!(
            blocker_text(content, &state, c("alba-2"), way),
            "the way to Alba Two crosses Alba's land: ask it for military access, or declare war"
        );
    }

    #[test]
    fn armies_march_their_paths_day_by_day() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let c = |id| tiny_id::county(&world, id);
        state.armies[0].path = vec![c("alba-2"), c("alba-3")];
        for _ in 0..7 {
            march(content, &mut state, &mut Vec::new());
        }
        assert_eq!((state.armies[0].county, state.armies[0].marched), (c("alba-2"), 3));
        march(content, &mut state, &mut Vec::new());
        assert_eq!(state.armies[0].county, c("alba-3"));
        assert!(state.armies[0].path.is_empty());
    }

    #[test]
    fn the_bigger_army_wins_a_battle_and_the_loser_falls_back() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 3);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let c = |id| tiny_id::county(&world, id);
        at_war(&mut state, vec![alba], vec![brem]);
        state.armies.clear();
        let big = state.add_army(alba, c("brem-1"), vec![0, 30], 30_000);
        let small = state.add_army(brem, c("brem-1"), vec![0, 10], 10_000);
        let mut events = Vec::new();
        let mut days = 0;
        while state.battles.is_empty() == (days == 0) && days < 30 {
            battles(content, &mut state, &mut events);
            days += 1;
        }
        assert!((2..15).contains(&days), "{days} days");
        let won = events.iter().find_map(|e| match e {
            Event::BattleFought { winner, loser, winner_losses, loser_losses, .. } => {
                Some((*winner, *loser, *winner_losses, *loser_losses))
            }
            _ => None,
        });
        let (winner, loser, winner_losses, loser_losses) = won.expect("a battle was fought");
        assert_eq!((winner, loser), (alba, brem));
        assert!(loser_losses > winner_losses, "{winner_losses} against {loser_losses}");
        let small = state.army(small).unwrap();
        // Fell back to its own other county, broken.
        assert_eq!((small.county, small.morale), (c("brem-2"), 0));
        assert_eq!(state.army(big).unwrap().county, c("brem-1"));
        assert_eq!(state.wars[0].losses, [winner_losses, loser_losses]);
    }

    #[test]
    fn horse_beats_as_many_levies_in_the_open() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 3);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        at_war(&mut state, vec![alba], vec![brem]);
        state.armies.clear();
        let horse = state.add_army(alba, tiny_id::county(&world, "brem-1"), vec![10, 0], 10_000);
        state.add_army(brem, tiny_id::county(&world, "brem-1"), vec![0, 10], 10_000);
        let mut events = Vec::new();
        for _ in 0..30 {
            battles(content, &mut state, &mut events);
        }
        let winner = events.iter().find_map(|e| match e {
            Event::BattleFought { winner, .. } => Some(*winner),
            _ => None,
        });
        assert_eq!(winner, Some(alba));
        // Its charge cut down the fleeing, more than a twentieth.
        assert!(state.army(horse).is_some());
        assert_eq!(speed_pct(content, state.army(horse).unwrap()), 130);
    }

    #[test]
    fn a_siege_occupies_the_county_and_its_side_frees_it_again() {
        let world = tiny();
        let content = &world.content;
        let mut state = State::start(content, 1);
        let (alba, brem) = (tiny_id::nation(&world, "alba"), tiny_id::nation(&world, "brem"));
        let brem_2 = tiny_id::county(&world, "brem-2");
        at_war(&mut state, vec![alba], vec![brem]);
        state.armies.clear();
        let army = state.add_army(alba, brem_2, vec![0, 2], 2_000);
        let mut events = Vec::new();
        let need = siege_days(content, &state, brem_2);
        // Brem-2 isn't a capital: the plain siege of 30 days.
        assert_eq!(need, 30);
        for _ in 0..need {
            sieges(content, &mut state, &mut events);
        }
        assert_eq!(state.counties[brem_2.index()].occupier, Some(alba));
        state.armies.retain(|a| a.id != army);
        state.add_army(brem, brem_2, vec![0, 1], 1_000);
        for _ in 0..need / 2 {
            sieges(content, &mut state, &mut events);
        }
        assert_eq!(state.counties[brem_2.index()].occupier, None);
        assert_eq!(events.len(), 2);
    }
}
