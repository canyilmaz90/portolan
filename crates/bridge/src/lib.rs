//! The bridge Godot loads (a GDExtension): `SimHost` runs a game on its own thread, takes orders in and hands the
//! day's changes to GDScript. No game rule lives here.
//!
//! GDScript numbers counties, nations and provinces from 1, as the map does: 0 is water, no one or none.

mod runner;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock, mpsc};

use godot::prelude::*;
use portolan_sim::calendar;
use portolan_sim::command::Command;
use portolan_sim::content::{BuildingScope, Content, County, GovernmentForm, World};
use portolan_sim::event::Event;
use portolan_sim::fx;
use portolan_sim::ids::{ArmyId, BuildingId, CountyId, NationId, ProvinceId, ResourceId, UnitId, WarId};
use portolan_sim::session::Session;
use portolan_sim::state::Side;
use portolan_sim::{claims, counties, economy, military, war};
use runner::{Field, Politics, Request, Runner};

struct Portolan;

#[gdextension]
unsafe impl ExtensionLibrary for Portolan {}

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct SimHost {
    runner: Option<Runner>,
    world: Option<Arc<World>>,
    day: u32,
    /// Who holds what as of the last poll.
    politics: Politics,
    /// The armies, sieges and treasuries as of the last poll.
    field: Field,
    /// The nation the player plays, if any.
    player: Option<NationId>,
    /// What happened that GDScript hasn't taken yet, in words.
    /// News for the player: the line, a symbol's name, the nation it's about (0 for none), and whether it's near (of
    /// their realm or its known world: a slip) or far (of the world beyond: the ledger).
    messages: Vec<(String, &'static str, i32, bool)>,
    /// The realms whose tidings the player hears: their own, their allies', the realms they war with and those along
    /// their borders (see `known_realms`). Near news makes a slip; the rest goes to the ledger.
    known: Vec<bool>,
    /// Peace offered to the player, waiting for them to answer.
    offers: Vec<portolan_sim::session::PeaceOffer>,
}

#[godot_api]
impl SimHost {
    /// Starts a new game from the content file's bytes (data/content.bin). Returns what went wrong, or "".
    #[func]
    fn start(&mut self, content: PackedByteArray, seed: i64, days_per_second: i32, paused: bool) -> GString {
        match Content::load(content.as_slice()) {
            Ok(world) => {
                let world = Arc::new(world);
                self.run(Session::new_game(Arc::clone(&world), seed as u64), world, days_per_second, paused);
                GString::new()
            }
            Err(e) => GString::from(&e.to_string()),
        }
    }

    /// Continues a saved game. Returns what went wrong, or "".
    #[func]
    fn load_game(
        &mut self,
        content: PackedByteArray,
        save: PackedByteArray,
        days_per_second: i32,
        paused: bool,
    ) -> GString {
        let world = match Content::load(content.as_slice()) {
            Ok(world) => Arc::new(world),
            Err(e) => return GString::from(&e.to_string()),
        };
        match Session::load(Arc::clone(&world), save.as_slice()) {
            Ok(session) => {
                self.run(session, world, days_per_second, paused);
                GString::new()
            }
            Err(e) => GString::from(&format!("this save is {e}")),
        }
    }

    /// Each county's holder as of the last poll (0 for no one), county 1 first.
    #[func]
    fn holders(&self) -> PackedInt32Array {
        self.politics.counties.iter().map(|c| c.holder.map_or(0, |h| number(h.0))).collect()
    }

    /// Each county's province as of the last poll, county 1 first.
    #[func]
    fn province_numbers(&self) -> PackedInt32Array {
        self.politics.counties.iter().map(|c| number(c.province.0)).collect()
    }

    /// Each province's name as of the last poll ("" for one that's gone), province 1 first.
    #[func]
    fn province_names(&self) -> PackedStringArray {
        self.politics.provinces.iter().map(|p| GString::from(p.as_ref().map_or("", |p| p.name.as_str()))).collect()
    }

    /// Each nation's overlord (0 for none), nation 1 first.
    #[func]
    fn overlords(&self) -> PackedInt32Array {
        self.politics.overlords.iter().map(|o| o.map_or(0, |n| number(n.0))).collect()
    }

    /// A nation as of the last poll: {number, id, name, color, overlord, subjects, capital (a county), playable,
    /// counties, provinces (how many it holds), treasury, tax, tribute_in, tribute_out, upkeep (its regiments'),
    /// income, building_upkeep, minted, sold (its buildings' earnings and costs, its coin and goods), balance (last month's,
    /// money in hundredths), manpower, manpower_cap, exhaustion (basis points), men, regiments, allies, wars,
    /// access_from (the realms whose land its armies may cross), access_to (those whose armies may cross its)}; empty
    /// if there's no such nation.
    #[func]
    fn nation(&self, n: i32) -> VarDictionary {
        let (Some(world), Some(id)) = (&self.world, nation_of(n)) else { return VarDictionary::new() };
        let Some(nation) = world.content.nations.get(id.index()) else { return VarDictionary::new() };
        let p = &self.politics;
        let subjects: PackedInt32Array =
            (p.overlords.iter().enumerate()).filter(|(_, o)| **o == Some(id)).map(|(i, _)| number(i as u32)).collect();
        let [r, g, b] = nation.color;
        let f = &self.field;
        let (state, budget) = (f.nations.get(id.index()), f.budgets.get(id.index()).copied().unwrap_or_default());
        let allies: PackedInt32Array = (p.alliances.iter())
            .filter_map(|&(a, b)| {
                if a == id {
                    Some(b)
                } else if b == id {
                    Some(a)
                } else {
                    None
                }
            })
            .map(|n| number(n.0))
            .collect();
        let wars: PackedInt32Array = p.wars.iter().filter(|w| w.side_of(id).is_some()).map(|w| w.id.0 as i32).collect();
        let hosts: PackedInt32Array = p.access.iter().filter(|&&(_, g)| g == id).map(|&(h, _)| number(h.0)).collect();
        let guests: PackedInt32Array = p.access.iter().filter(|&&(h, _)| h == id).map(|&(_, g)| number(g.0)).collect();
        let men: i64 = f.armies.iter().filter(|(a, _)| a.owner == id).map(|(a, _)| a.men as i64).sum();
        let regiments: i64 = f.armies.iter().filter(|(a, _)| a.owner == id).map(|(a, _)| a.regiments() as i64).sum();
        vdict! {
            "number" => &n.to_variant(),
            "id" => &nation.id.to_variant(),
            "name" => &nation.name.to_variant(),
            "color" => &Color::from_rgba8(r, g, b, 255).to_variant(),
            "overlord" => &p.overlords[id.index()].map_or(0, |o| number(o.0)).to_variant(),
            "subjects" => &subjects.to_variant(),
            "capital" => &number(nation.capital.0).to_variant(),
            "playable" => &nation.playable.to_variant(),
            "counties" => &(p.counties.iter().filter(|c| c.holder == Some(id)).count() as i64).to_variant(),
            "provinces" => &(p.provinces.iter().flatten().filter(|pr| pr.holder == Some(id)).count() as i64).to_variant(),
            "treasury" => &state.map_or(0, |s| s.treasury).to_variant(),
            "tax" => &budget.tax.to_variant(),
            "tribute_in" => &budget.tribute_in.to_variant(),
            "tribute_out" => &budget.tribute_out.to_variant(),
            "upkeep" => &budget.upkeep.to_variant(),
            "income" => &budget.income.to_variant(),
            "building_upkeep" => &budget.buildings.to_variant(),
            "minted" => &budget.minted.to_variant(),
            "sold" => &budget.sold.to_variant(),
            "balance" => &budget.balance().to_variant(),
            "manpower" => &state.map_or(0, |s| s.manpower).to_variant(),
            "manpower_cap" => &f.caps.get(id.index()).copied().unwrap_or(0).to_variant(),
            "exhaustion" => &state.map_or(0, |s| s.exhaustion).to_variant(),
            "men" => &men.to_variant(),
            "regiments" => &regiments.to_variant(),
            "allies" => &allies.to_variant(),
            "wars" => &wars.to_variant(),
            "fabricating" => &state.and_then(|s| s.fabricating).map_or(0, |f| number(f.county.0)).to_variant(),
            "fabricated" => &state.and_then(|s| s.fabricating).map_or_else(String::new, |f| calendar::format(f.done)).to_variant(),
            "access_from" => &hosts.to_variant(),
            "access_to" => &guests.to_variant(),
            "government" => &match nation.government {
                GovernmentForm::Monarchy => "monarchy",
                GovernmentForm::Republic => "republic",
                GovernmentForm::Theocracy => "theocracy",
                GovernmentForm::Tribal => "tribal",
            }.to_variant(),
            "title" => &nation.title.to_variant(),
            "house" => &nation.house.clone().unwrap_or_default().to_variant(),
            "religion" => &world.content.religions.get(nation.religion as usize).map_or_else(VarDictionary::new, |r| {
                let [r2, g, b] = r.color;
                vdict! {
                    "name" => &r.name.to_variant(),
                    "group" => &r.group.to_variant(),
                    "icon" => &r.icon.to_variant(),
                    "color" => &Color::from_rgba8(r2, g, b, 255).to_variant(),
                }
            }).to_variant(),
            "culture" => &world.content.cultures.get(nation.culture as usize).map_or_else(VarDictionary::new, |c| vdict! {
                "name" => &c.name.to_variant(),
                "group" => &c.group.to_variant(),
            }).to_variant(),
        }
    }

    /// What a nation's land yields and holds, asked of the sim: {resources ([{name, icon, counties, richness}], the most
    /// counties first), buildings ([{name, icon, count}], the most first), walled (counties with walls), people}.
    #[func]
    fn realm(&self, n: i32) -> VarDictionary {
        let Some(id) = nation_of(n) else { return VarDictionary::new() };
        let Some((resources, buildings, walled, people)) = self.inspect(move |session| {
            let (content, state) = (&session.world().content, session.state());
            let mut resources = vec![(0u32, 0u32); content.resources.len()];
            let mut buildings = vec![0u32; content.buildings.len()];
            let (mut walled, mut people) = (0u32, 0u64);
            for (c, county) in state.counties.iter().enumerate().filter(|(_, c)| c.holder == Some(id)) {
                for &(r, richness) in &content.counties[c].resources {
                    resources[r.index()].0 += 1;
                    resources[r.index()].1 += richness;
                }
                for b in &county.buildings {
                    buildings[b.index()] += 1;
                }
                walled += u32::from(counties::walls(content, state, CountyId(c as u32)) > 0);
                people += u64::from(county.pop);
            }
            (resources, buildings, walled, people)
        }) else {
            return VarDictionary::new();
        };
        let Some(world) = &self.world else { return VarDictionary::new() };
        let mut held: Vec<(usize, (u32, u32))> = resources.into_iter().enumerate().filter(|(_, r)| r.0 > 0).collect();
        held.sort_by_key(|&(i, (count, richness))| (std::cmp::Reverse(count), std::cmp::Reverse(richness), i));
        let resources: Array<VarDictionary> = held
            .iter()
            .map(|&(i, (count, richness))| {
                let r = &world.content.resources[i];
                vdict! {
                    "name" => &r.name.to_variant(),
                    "icon" => &r.icon.to_variant(),
                    "counties" => &(count as i64).to_variant(),
                    "richness" => &(richness as i64).to_variant(),
                }
            })
            .collect();
        let mut built: Vec<(usize, u32)> = buildings.into_iter().enumerate().filter(|(_, n)| *n > 0).collect();
        built.sort_by_key(|&(i, count)| (std::cmp::Reverse(count), i));
        let buildings: Array<VarDictionary> = built
            .iter()
            .map(|&(i, count)| {
                let b = &world.content.buildings[i];
                vdict! {
                    "name" => &b.name.to_variant(),
                    "icon" => &b.icon.clone().unwrap_or_else(|| "hammer-nails".into()).to_variant(),
                    "count" => &(count as i64).to_variant(),
                }
            })
            .collect();
        vdict! {
            "resources" => &resources.to_variant(),
            "buildings" => &buildings.to_variant(),
            "walled" => &(walled as i64).to_variant(),
            "people" => &(people as i64).to_variant(),
        }
    }

    /// Every nation's id, in the content's order (nation 1 first): its banner is godot/ui/flags/<id>.png, drawn by
    /// `npm run flags:build` from the content's arms.
    #[func]
    fn flags(&self) -> PackedStringArray {
        let Some(world) = &self.world else { return PackedStringArray::new() };
        world.content.nations.iter().map(|n| GString::from(&n.id)).collect()
    }

    /// A war as of the last poll: {id, name, attackers, defenders (nations, leaders first), score (for the
    /// attackers, in percent), start (a date), losses ([attackers', defenders'] men)}; empty if it's over.
    #[func]
    fn war(&self, w: i32) -> VarDictionary {
        let Some(world) = &self.world else { return VarDictionary::new() };
        let Some(war) = self.politics.wars.iter().find(|x| x.id.0 as i32 == w) else { return VarDictionary::new() };
        let score = self.field.scores.iter().find(|(id, _)| *id == war.id).map_or(0, |(_, s)| *s);
        let side = |list: &[NationId]| list.iter().map(|n| number(n.0)).collect::<PackedInt32Array>();
        let name = |n: NationId| world.content.nations[n.index()].name.clone();
        vdict! {
            "id" => &(war.id.0 as i64).to_variant(),
            "name" => &format!("{} against {}", name(war.leader(Side::Attackers)), name(war.leader(Side::Defenders))).to_variant(),
            "attackers" => &side(&war.attackers).to_variant(),
            "defenders" => &side(&war.defenders).to_variant(),
            "score" => &(score as f64 / 100.0).to_variant(),
            "start" => &calendar::format(war.start).to_variant(),
            "losses" => &PackedInt64Array::from(war.losses.as_slice()).to_variant(),
        }
    }

    /// What a peace in war `w` offered by `issuer` would be worth: {cost, acceptance (percent), problem ("" if it
    /// would be accepted)}. `counties` are those to change hands.
    #[func]
    fn peace_value(&self, issuer: i32, w: i32, counties: PackedInt32Array, subjugate: bool) -> VarDictionary {
        let (Some(issuer), Ok(w)) = (nation_of(issuer), u32::try_from(w)) else { return VarDictionary::new() };
        let counties: Vec<CountyId> =
            counties.as_slice().iter().filter(|&&c| c > 0).map(|&c| CountyId(c as u32 - 1)).collect();
        let answer = self.inspect(move |session| {
            let terms = war::Terms { war: WarId(w), counties: &counties, subjugate };
            let (content, state) = (&session.world().content, session.state());
            (war::value_peace(content, state, issuer, &terms), war::peace_problem(content, state, issuer, &terms))
        });
        match answer {
            Some((Ok(value), problem)) => vdict! {
                "cost" => &(value.cost as f64 / 100.0).to_variant(),
                "acceptance" => &(value.acceptance as f64 / 100.0).to_variant(),
                "problem" => &problem.err().unwrap_or_default().to_variant(),
            },
            Some((Err(problem), _)) => {
                vdict! { "cost" => &0.0.to_variant(), "acceptance" => &0.0.to_variant(), "problem" => &problem.to_variant() }
            }
            None => VarDictionary::new(),
        }
    }

    /// Every army as of the last poll, as parallel arrays: {id, owner, county, next (the county it marches to, or
    /// 0), along (0 to 1 of the way there), men, regiments, morale (0 to 1), battle (1 if fighting), arms (each army's
    /// regiments of foot, horse and guns)}.
    #[func]
    fn armies(&self) -> VarDictionary {
        let list = &self.field.armies;
        let ints = |f: &dyn Fn(&portolan_sim::state::Army) -> i32| {
            list.iter().map(|(a, _)| f(a)).collect::<PackedInt32Array>()
        };
        let battle = |a: &portolan_sim::state::Army| i32::from(self.field.battles.contains(&a.county));
        vdict! {
            "id" => &ints(&|a| a.id.0 as i32).to_variant(),
            "owner" => &ints(&|a| number(a.owner.0)).to_variant(),
            "county" => &ints(&|a| number(a.county.0)).to_variant(),
            "next" => &ints(&|a| a.path.first().map_or(0, |c| number(c.0))).to_variant(),
            "along" => &list.iter().map(|(_, along)| *along).collect::<PackedFloat32Array>().to_variant(),
            "men" => &ints(&|a| a.men as i32).to_variant(),
            "regiments" => &ints(&|a| a.regiments() as i32).to_variant(),
            "morale" => &list.iter().map(|(a, _)| a.morale as f32 / 10_000.0).collect::<PackedFloat32Array>().to_variant(),
            "battle" => &ints(&battle).to_variant(),
            "arms" => &self.arms().to_variant(),
        }
    }

    /// Each army's regiments of foot, horse and guns, as of the last poll.
    fn arms(&self) -> Array<PackedInt32Array> {
        let Some(world) = &self.world else { return Array::new() };
        self.field
            .armies
            .iter()
            .map(|(a, _)| {
                let mut arms = [0i32; 3];
                for (&n, u) in a.units.iter().zip(&world.content.units) {
                    arms[u.arm as usize] += n as i32;
                }
                PackedInt32Array::from(arms.as_slice())
            })
            .collect()
    }

    /// An army as of the last poll: {id, owner, county, men, regiments, morale (0 to 1), path (counties still to
    /// march through), battle, units ([{name, icon, regiments}]), speed (percent of a day's march)}; empty if it's
    /// gone.
    #[func]
    fn army(&self, id: i32) -> VarDictionary {
        let Some((a, _)) = self.field.armies.iter().find(|(a, _)| a.id.0 as i32 == id) else {
            return VarDictionary::new();
        };
        let path: PackedInt32Array = a.path.iter().map(|c| number(c.0)).collect();
        vdict! {
            "id" => &(a.id.0 as i64).to_variant(),
            "owner" => &number(a.owner.0).to_variant(),
            "county" => &number(a.county.0).to_variant(),
            "men" => &(a.men as i64).to_variant(),
            "regiments" => &(a.regiments() as i64).to_variant(),
            "morale" => &(a.morale as f32 / 10_000.0).to_variant(),
            "path" => &path.to_variant(),
            "battle" => &self.field.battles.contains(&a.county).to_variant(),
            "units" => &self.units_of(a.owner, &a.units).to_variant(),
            "speed" => &self.world.as_ref().map_or(100, |w| military::speed_pct(&w.content, a) as i64).to_variant(),
        }
    }

    /// An army's regiments by unit, as the owner calls them: [{name, icon, regiments}], the units it has.
    fn units_of(&self, owner: NationId, units: &[u32]) -> Array<VarDictionary> {
        let Some(world) = &self.world else { return Array::new() };
        units
            .iter()
            .zip(&world.content.units)
            .filter(|(n, _)| **n > 0)
            .map(|(&n, u)| {
                vdict! {
                    "name" => &u.name_for(owner).to_variant(),
                    "icon" => &u.icon.to_variant(),
                    "regiments" => &(n as i64).to_variant(),
                }
            })
            .collect()
    }

    /// Where an army may march, asked of the sim now: for each county (county 1 first) the days to reach it plus 1, or
    /// 0 if no land way leads there (across the sea), or -1 if the way crosses a realm closed to the army.
    #[func]
    fn reach(&self, army: i32) -> PackedInt32Array {
        let Ok(id) = u32::try_from(army) else { return PackedInt32Array::new() };
        let answer = self.inspect(move |session| {
            let (content, state) = (&session.world().content, session.state());
            let Some(a) = state.army(ArmyId(id)) else { return Vec::new() };
            let may = military::Reach::new(content, state, a.owner, a.county, u32::MAX - 1);
            let open = military::Reach::open(content, a.county, u32::MAX - 1);
            (0..content.counties.len())
                .map(|c| {
                    let c = CountyId(c as u32);
                    if may.reaches(c) {
                        may.days[c.index()] as i32 + 1
                    } else if open.reaches(c) {
                        -1
                    } else {
                        0
                    }
                })
                .collect()
        });
        answer.unwrap_or_default().into_iter().collect()
    }

    /// Why an army can't march to a county, in words for the player; "" if it can.
    #[func]
    fn march_problem(&self, army: i32, county: i32) -> GString {
        let (Ok(id), Some(to)) = (u32::try_from(army), u32::try_from(county - 1).ok().map(CountyId)) else {
            return GString::new();
        };
        let answer = self.inspect(move |session| {
            let (content, state) = (&session.world().content, session.state());
            let a = state.army(ArmyId(id))?;
            (to.index() < content.counties.len())
                .then(|| military::blocker(content, state, a.owner, a.county, to))
                .flatten()
                .map(|b| military::blocker_text(content, state, to, b))
        });
        GString::from(&answer.flatten().unwrap_or_default())
    }

    /// Every siege as of the last poll, as parallel arrays: {county, by, days, need}.
    #[func]
    fn sieges(&self) -> VarDictionary {
        let list = &self.field.sieges;
        let ints = |f: &dyn Fn(&runner::SiegeView) -> i32| list.iter().map(f).collect::<PackedInt32Array>();
        vdict! {
            "county" => &ints(&|s| number(s.0.0)).to_variant(),
            "by" => &ints(&|s| number(s.1.0)).to_variant(),
            "days" => &ints(&|s| s.2 as i32).to_variant(),
            "need" => &ints(&|s| s.3 as i32).to_variant(),
        }
    }

    /// Each county's occupier as of the last poll (0 for none), county 1 first.
    #[func]
    fn occupiers(&self) -> PackedInt32Array {
        self.politics.counties.iter().map(|c| c.occupier.map_or(0, |o| number(o.0))).collect()
    }

    /// The nation people play (0 for none: the AI plays every nation). Its orders come from the player only.
    #[func]
    fn set_player(&mut self, n: i32) {
        self.player = nation_of(n);
        self.known = self.known_realms();
        self.send(Request::Players(self.player.into_iter().collect()));
    }

    #[func]
    fn player(&self) -> i32 {
        self.player.map_or(0, |p| number(p.0))
    }

    /// Money in hundredths as text: 12345 is "123.45".
    #[func]
    fn money(hundredths: i64) -> GString {
        GString::from(&fx::format_money(hundredths))
    }

    /// A province as of the last poll: {name, holder, capital (a county), counties}; empty if it's gone.
    #[func]
    fn province(&self, p: i32) -> VarDictionary {
        let Some(Some(province)) = (p > 0).then(|| self.politics.provinces.get(p as usize - 1)).flatten() else {
            return VarDictionary::new();
        };
        let counties: PackedInt32Array = (self.politics.counties.iter().enumerate())
            .filter(|(_, c)| number(c.province.0) == p)
            .map(|(i, _)| number(i as u32))
            .collect();
        vdict! {
            "name" => &province.name.to_variant(),
            "holder" => &province.holder.map_or(0, |h| number(h.0)).to_variant(),
            "capital" => &number(province.capital.0).to_variant(),
            "counties" => &counties.to_variant(),
        }
    }

    /// A county as of the last poll: {id, name, holder, occupier, siege ({by, days, need}, or empty), province,
    /// terrain, people (who lives there, where no state holds it), pop, port (whether it has a harbor), landmarks};
    /// empty if there's no such county.
    #[func]
    fn county(&self, c: i32) -> VarDictionary {
        let Some(world) = &self.world else { return VarDictionary::new() };
        let Some((county, state)) = (c > 0)
            .then(|| world.content.counties.get(c as usize - 1).zip(self.politics.counties.get(c as usize - 1)))
            .flatten()
        else {
            return VarDictionary::new();
        };
        let landmarks: PackedStringArray =
            county.landmarks.iter().map(|l| GString::from(&world.content.landmarks[l.index()].name)).collect();
        let siege = self.field.sieges.iter().find(|s| s.0.index() == c as usize - 1);
        let siege = siege.map_or_else(VarDictionary::new, |&(_, by, days, need)| {
            vdict! { "by" => &number(by.0).to_variant(), "days" => &(days as i64).to_variant(), "need" => &(need as i64).to_variant() }
        });
        vdict! {
            "id" => &county.id.to_variant(),
            "name" => &county.name.to_variant(),
            "holder" => &state.holder.map_or(0, |h| number(h.0)).to_variant(),
            "occupier" => &state.occupier.map_or(0, |h| number(h.0)).to_variant(),
            "siege" => &siege.to_variant(),
            "province" => &number(state.province.0).to_variant(),
            "terrain" => &format!("{:?}", county.terrain).to_lowercase().to_variant(),
            "people" => &county.people.clone().unwrap_or_default().to_variant(),
            "pop" => &(state.pop as i64).to_variant(),
            "port" => &county.port.is_some().to_variant(),
            "landmarks" => &landmarks.to_variant(),
        }
    }

    /// A county as it stands now, asked of the sim, for its province's panel: {number, name, pop, pop_start, slots,
    /// used (slots taken), port, walls (0 to 3), garrison, garrison_cap, buildings ([{name, icon, level, province (true
    /// for a province's building)}]), building ({name, days, total}, or empty), training ({name, count, days, total},
    /// or empty), resources ([{name, icon, richness}]), output ([{name, icon, amount}] a month), options ([{building
    /// (its number), name, icon, cost, days, walls (1 for walls), problem ("" if `player` may build it now)}], what its
    /// land allows), units ([{unit, name, icon, cost, upkeep, days, problem}]), train_limit}; empty if there's no such
    /// county.
    #[func]
    fn county_view(&self, c: i32, player: i32) -> VarDictionary {
        self.county_views(PackedInt32Array::from(&[c][..]), player).get(0).unwrap_or_default()
    }

    /// `county_view` for each of several counties (a province's), asked of the sim at once.
    #[func]
    fn county_views(&self, counties: PackedInt32Array, player: i32) -> Array<VarDictionary> {
        let Some(world) = self.world.clone() else { return Array::new() };
        let n = world.content.counties.len();
        let ids: Vec<CountyId> = counties
            .as_slice()
            .iter()
            .filter_map(|&c| u32::try_from(c - 1).ok().map(CountyId))
            .filter(|id| id.index() < n)
            .collect();
        let issuer = nation_of(player);
        let asked = ids.clone();
        let Some(views) = self
            .inspect(move |session| asked.iter().map(|&id| CountyView::of(session, id, issuer)).collect::<Vec<_>>())
        else {
            return Array::new();
        };
        ids.iter().zip(&views).map(|(&id, view)| county_dict(&world.content, id, view, issuer)).collect()
    }

    /// Each county's people and walls now, asked of the sim, in the content's order: {pop, walls}.
    #[func]
    fn county_sizes(&self) -> VarDictionary {
        let Some(answer) = self.inspect(|session| {
            let (content, state) = (&session.world().content, session.state());
            let pop: Vec<i32> = state.counties.iter().map(|c| c.pop as i32).collect();
            let walls: Vec<i32> =
                (0..state.counties.len()).map(|c| counties::walls(content, state, CountyId(c as u32)) as i32).collect();
            (pop, walls)
        }) else {
            return VarDictionary::new();
        };
        vdict! {
            "pop" => &PackedInt32Array::from(answer.0.as_slice()).to_variant(),
            "walls" => &PackedInt32Array::from(answer.1.as_slice()).to_variant(),
        }
    }

    /// Each county's walls as they stood in 1490 by the evidence (the content's `walls`, 0 where none is found yet), in
    /// the content's order: what the map draws, whatever the sim has built since.
    #[func]
    fn county_walls(&self) -> PackedInt32Array {
        let Some(world) = &self.world else { return PackedInt32Array::new() };
        world.content.counties.iter().map(|c| c.walls as i32).collect()
    }

    /// Every county's chief resource (the richest; 0 for none), and the resources by number: {county ([resource
    /// number]), names, icons, kinds ("need", "coin" or "trade")}.
    #[func]
    fn resources(&self) -> VarDictionary {
        let Some(world) = &self.world else { return VarDictionary::new() };
        let content = &world.content;
        let chief: PackedInt32Array = content
            .counties
            .iter()
            .map(|c| {
                c.resources
                    .iter()
                    .filter(|(r, _)| content.resources[r.index()].era <= counties::ERA)
                    .max_by_key(|&&(r, n)| (n, content.resources[r.index()].value, std::cmp::Reverse(r)))
                    .map_or(0, |&(r, _)| number(r.0))
            })
            .collect();
        let names: PackedStringArray = content.resources.iter().map(|r| GString::from(&r.name)).collect();
        let icons: PackedStringArray = content.resources.iter().map(|r| GString::from(&r.icon)).collect();
        let kinds: PackedStringArray =
            content.resources.iter().map(|r| GString::from(&format!("{:?}", r.kind).to_lowercase())).collect();
        vdict! {
            "county" => &chief.to_variant(),
            "names" => &names.to_variant(),
            "icons" => &icons.to_variant(),
            "kinds" => &kinds.to_variant(),
        }
    }

    /// What the player's nation knows of the world: {known, one byte per county (1 known, 0 unknown), county 1
    /// first; version, which goes up whenever it learns a new county, so the map redraws only then}. Empty if no
    /// game is running or no nation is played. The chart over the unknown is drawn later.
    #[func]
    fn knowledge(&self) -> VarDictionary {
        let Some(player) = self.player else { return VarDictionary::new() };
        let answer = self.inspect(move |session| {
            let state = session.state();
            let k = &state.knowledge[player.index()];
            let mut known = vec![0u8; state.counties.len()];
            for (i, byte) in known.iter_mut().enumerate() {
                *byte = (k.bits[i / 64] >> (i % 64)) as u8 & 1;
            }
            (known, k.version as i64)
        });
        match answer {
            Some((known, version)) => vdict! {
                "known" => &PackedByteArray::from(known.as_slice()).to_variant(),
                "version" => &version.to_variant(),
            },
            None => VarDictionary::new(),
        }
    }

    /// Where each county stands, in the content's order: {names, seat (lon, lat in degrees), port (its harbor; NAN
    /// for none), pop (in 1490)}.
    #[func]
    fn seats(&self) -> VarDictionary {
        let Some(world) = &self.world else { return VarDictionary::new() };
        let counties = &world.content.counties;
        let degrees = |p: [i32; 2]| Vector2::new(p[0] as f32 / 1e6, p[1] as f32 / 1e6);
        let names: PackedStringArray = counties.iter().map(|c| GString::from(&c.name)).collect();
        let seat: PackedVector2Array = counties.iter().map(|c| degrees(c.seat)).collect();
        let port: PackedVector2Array =
            counties.iter().map(|c| c.port.map_or(Vector2::new(f32::NAN, f32::NAN), degrees)).collect();
        let pop: PackedInt32Array = counties.iter().map(|c| c.pop as i32).collect();
        vdict! {
            "names" => &names.to_variant(),
            "seat" => &seat.to_variant(),
            "port" => &port.to_variant(),
            "pop" => &pop.to_variant(),
        }
    }

    /// A nation's number by its content id ("ottomans"), or 0.
    #[func]
    fn nation_number(&self, id: GString) -> i32 {
        let nation = self.world.as_ref().and_then(|w| w.content.nation(&id.to_string()));
        nation.map_or(0, |n| number(n.0))
    }

    /// Queues an order for today: a dictionary with a "type" (raise_army, move_army, split_army, merge_armies,
    /// disband_army, declare_war, make_peace, propose_alliance, break_alliance, move_county, new_province,
    /// rename_province, set_province_capital or debug_conquer) and its fields, as `command_of` reads them. Returns why it can't be sent, or ""; an order the sim
    /// refuses shows up in `take_messages`.
    #[func]
    fn submit(&mut self, issuer: i32, command: VarDictionary) -> GString {
        match (self.runner.as_ref(), nation_of(issuer), command_of(&command)) {
            (Some(runner), Some(issuer), Ok(command)) => {
                runner.send(Request::Submit { issuer, command });
                GString::new()
            }
            (None, ..) => GString::from("no game is running"),
            (_, None, _) => GString::from("no such nation"),
            (.., Err(e)) => GString::from(&e),
        }
    }

    /// Why an order can't be carried out now, in words for the player, or "" if it can.
    #[func]
    fn validate(&mut self, issuer: i32, command: VarDictionary) -> GString {
        let (Some(runner), Some(issuer)) = (self.runner.as_ref(), nation_of(issuer)) else {
            return GString::from("no game is running");
        };
        let command = match command_of(&command) {
            Ok(command) => command,
            Err(e) => return GString::from(&e),
        };
        match runner.ask(|reply| Request::Validate { issuer, command, reply }) {
            Some(Ok(())) => GString::new(),
            Some(Err(reason)) => GString::from(&reason),
            None => GString::from("the game has stopped"),
        }
    }

    #[func]
    fn set_days_per_second(&mut self, days: i32) {
        self.send(Request::DaysPerSecond(days.max(0) as u32));
    }

    #[func]
    fn set_paused(&mut self, paused: bool) {
        self.send(Request::Paused(paused));
    }

    /// What changed since the last poll: {holders, provinces}, each as flat pairs (county, holder, county, holder...
    /// and county, province...), oldest first; {occupiers, overlords, wars}, whether those changed; and {days}, how
    /// many days passed.
    #[func]
    fn poll(&mut self) -> VarDictionary {
        let (mut holders, mut provinces) = (Vec::new(), Vec::new());
        let mut latest = None;
        let mut days = 0;
        let updates: Vec<runner::Update> = self.runner.as_ref().map(|r| r.drain().collect()).unwrap_or_default();
        for update in updates {
            days += update.day.saturating_sub(self.day);
            self.day = update.day;
            for event in &update.events {
                if let Event::CountyTaken { county, to, .. } = event {
                    holders.extend([number(county.0), number(to.0)]);
                }
                if let Some((line, icon, nation)) = self.describe(event) {
                    let text = format!("{}: {line}", calendar::format(self.day));
                    let near = self.is_near(event);
                    let nation = nation.map_or(0, |n| number(n.0));
                    self.messages.push((text, icon, nation, near));
                }
            }
            self.offers.extend(update.offers.into_iter().filter(|o| self.player == Some(o.to)));
            latest = update.politics.or(latest);
            self.field = update.field;
        }
        let (mut occupiers, mut overlords, mut wars) = (false, false, false);
        if let Some(now) = latest {
            for (i, (before, after)) in self.politics.counties.iter().zip(&now.counties).enumerate() {
                if before.province != after.province {
                    provinces.extend([number(i as u32), number(after.province.0)]);
                }
                occupiers |= before.occupier != after.occupier;
            }
            overlords = self.politics.overlords != now.overlords;
            wars = self.politics.wars != now.wars || self.politics.alliances != now.alliances;
            self.politics = now;
            self.known = self.known_realms();
        }
        vdict! {
            "holders" => &PackedInt32Array::from(holders.as_slice()).to_variant(),
            "provinces" => &PackedInt32Array::from(provinces.as_slice()).to_variant(),
            "occupiers" => &occupiers.to_variant(),
            "overlords" => &overlords.to_variant(),
            "wars" => &wars.to_variant(),
            "days" => &(days as i64).to_variant(),
        }
    }

    /// Peace offered to the player since the last call: [{war, from (a nation), take (counties the player would
    /// get), give (counties they'd give up), counties (all of them, for the order that accepts)}].
    #[func]
    fn take_offers(&mut self) -> Array<VarDictionary> {
        let politics = &self.politics;
        std::mem::take(&mut self.offers)
            .iter()
            .map(|o| {
                let mine = |c: &CountyId| {
                    politics.counties[c.index()].holder == Some(o.to)
                        || politics.counties[c.index()]
                            .holder
                            .is_some_and(|h| politics.overlords[h.index()] == Some(o.to))
                };
                let give: PackedInt32Array = o.counties.iter().filter(|c| mine(c)).map(|c| number(c.0)).collect();
                let take: PackedInt32Array = o.counties.iter().filter(|c| !mine(c)).map(|c| number(c.0)).collect();
                let all: PackedInt32Array = o.counties.iter().map(|c| number(c.0)).collect();
                vdict! {
                    "war" => &(o.war.0 as i64).to_variant(),
                    "from" => &number(o.from.0).to_variant(),
                    "take" => &take.to_variant(),
                    "give" => &give.to_variant(),
                    "counties" => &all.to_variant(),
                }
            })
            .collect()
    }

    /// The counties of `target`'s realm that `nation` has a claim on, asked of the sim now.
    #[func]
    fn claims_on(&self, nation: i32, target: i32) -> PackedInt32Array {
        let (Some(nation), Some(target)) = (nation_of(nation), nation_of(target)) else {
            return PackedInt32Array::new();
        };
        let answer =
            self.inspect(move |session| claims::claims_on(&session.world().content, session.state(), nation, target));
        answer.unwrap_or_default().iter().map(|c| number(c.0)).collect()
    }

    /// How angry `of`'s realm is at `at`'s, in percent (100 or more: it joins wars `at` declares), as of the last poll.
    #[func]
    fn anger(&self, of: i32, at: i32) -> i64 {
        let (Some(of), Some(at)) = (nation_of(of), nation_of(at)) else { return 0 };
        let heads: Vec<NationId> = {
            let o = &self.politics.overlords;
            (0..o.len())
                .map(|i| {
                    let mut n = NationId(i as u32);
                    for _ in 0..16 {
                        match o[n.index()] {
                            Some(up) => n = up,
                            None => break,
                        }
                    }
                    n
                })
                .collect()
        };
        let (of, at) = (heads[of.index()], heads[at.index()]);
        let bp = self.politics.anger.iter().find(|a| a.of == of && a.at == at).map_or(0, |a| a.bp);
        bp * 100 / claims::COALITION
    }

    /// Messages for the player since the last call, oldest first. `near` says whether the news is of their realm or
    /// its known world (the slips at the foot of the screen) or of the world beyond (the ledger).
    #[func]
    fn take_messages(&mut self) -> Array<VarDictionary> {
        std::mem::take(&mut self.messages)
            .iter()
            .map(|(text, icon, nation, near)| {
                vdict! {
                    "text" => &text.to_variant(),
                    "icon" => &icon.to_variant(),
                    "nation" => &nation.to_variant(),
                    "near" => &near.to_variant(),
                }
            })
            .collect()
    }

    /// The sim's date as of the last poll, for example "1 Feb 1490".
    #[func]
    fn date(&self) -> GString {
        GString::from(&calendar::format(self.day))
    }

    /// The game as a save file's bytes; empty if no game is running.
    #[func]
    fn save(&self) -> PackedByteArray {
        let bytes = self.runner.as_ref().and_then(|r| r.ask(Request::Save)).unwrap_or_default();
        PackedByteArray::from(bytes.as_slice())
    }

    /// The hash of the game's state, as hex: equal hashes mean identical games.
    #[func]
    fn state_hash(&self) -> GString {
        let hash = self.runner.as_ref().and_then(|r| r.ask(Request::Hash));
        hash.map_or_else(GString::new, |h| GString::from(&portolan_sim::hash::hex(h)))
    }

    #[func]
    fn stop(&mut self) {
        self.runner = None;
    }
}

impl SimHost {
    fn run(&mut self, session: Session, world: Arc<World>, days_per_second: i32, paused: bool) {
        self.runner = None;
        self.day = session.state().day;
        self.politics = Politics::of(session.state());
        self.field = Field::of(&session);
        self.world = Some(world);
        self.known = self.known_realms();
        self.runner = Some(Runner::start(session, days_per_second.max(0) as u32, paused));
        self.send(Request::Players(self.player.into_iter().collect()));
    }

    /// Asks the sim thread a question about the game, between days; `None` if no game is running.
    fn inspect<T: Send + 'static>(&self, question: impl FnOnce(&Session) -> T + Send + 'static) -> Option<T> {
        let runner = self.runner.as_ref()?;
        let (reply, answer) = mpsc::channel();
        runner.send(Request::Inspect(Box::new(move |session| {
            let _ = reply.send(question(session));
        })));
        answer.recv().ok()
    }

    /// An event in words for the player: what touches the nation they play, and the world's wars and peaces.
    fn describe(&self, event: &Event) -> Option<(String, &'static str, Option<NationId>)> {
        let world = self.world.as_ref()?;
        let name = |n: &NationId| world.content.nations[n.index()].name.clone();
        let county = |c: &CountyId| world.content.counties[c.index()].name.clone();
        let mine = |n: &NationId| self.player == Some(*n);
        let thousands = |men: &i64| format!("{:.1}k", *men as f64 / 1000.0);
        let news = |text: String, icon: &'static str, nation: &NationId| Some((text, icon, Some(*nation)));
        match event {
            Event::CommandRejected { issuer, reason, .. } if mine(issuer) => {
                news(format!("Order refused: {reason}"), "tired-eye", issuer)
            }
            Event::WarDeclared { attacker, defender, .. } => {
                news(format!("{} declares war on {}", name(attacker), name(defender)), "crossed-swords", attacker)
            }
            Event::PeaceMade { attacker, defender, counties, subject, .. } => {
                let mut line = format!("Peace between {} and {}", name(attacker), name(defender));
                if *counties > 0 {
                    line +=
                        &format!(": {counties} {} change hands", if *counties == 1 { "county" } else { "counties" });
                }
                if let Some(s) = subject {
                    line += &format!("; {} becomes a subject", name(s));
                }
                news(line, "dove", attacker)
            }
            Event::BattleFought { county: c, winner, loser, winner_losses, loser_losses }
                if mine(winner) || mine(loser) || self.player.is_none() && winner_losses + loser_losses >= 10_000 =>
            {
                let line = format!(
                    "Battle of {}: {} beat {} (losses {} to {})",
                    county(c),
                    name(winner),
                    name(loser),
                    thousands(winner_losses),
                    thousands(loser_losses)
                );
                news(line, "sword-clash", winner)
            }
            Event::CountyControlChanged { county: c, holder, occupier: Some(o) } if mine(holder) || mine(o) => {
                news(format!("{} takes {} from {}", name(o), county(c), name(holder)), "flying-flag", o)
            }
            Event::CountyControlChanged { county: c, holder, occupier: None } if mine(holder) => {
                news(format!("{} is freed", county(c)), "flying-flag", holder)
            }
            Event::ArmyDestroyed { owner, county: c, .. } if mine(owner) => {
                news(format!("Your army at {} was destroyed", county(c)), "sword-clash", owner)
            }
            Event::AllianceMade { a, b } => news(format!("{} and {} ally", name(a), name(b)), "shaking-hands", a),
            Event::AllianceBroken { a, b } if mine(a) || mine(b) => {
                news(format!("{} and {} part ways", name(a), name(b)), "shaking-hands", a)
            }
            Event::ClaimMade { nation, county: c } if mine(nation) => {
                news(format!("Your claim on {} is ready", county(c)), "scales", nation)
            }
            Event::Trained { nation, county: c, unit, count } if mine(nation) => news(
                format!(
                    "{count} {} trained in {}",
                    world.content.units[unit.index()].name_for(*nation).to_lowercase(),
                    county(c)
                ),
                "rally-the-troops",
                nation,
            ),
            Event::BuildingDone { nation, county: c, building } if mine(nation) => news(
                format!("{} built in {}", world.content.buildings[building.index()].name, county(c)),
                "hammer-nails",
                nation,
            ),
            Event::AccessGranted { host, guest } if mine(host) || mine(guest) => {
                news(format!("{} lets {}'s armies cross its land", name(host), name(guest)), "walking-boot", host)
            }
            Event::AccessEnded { host, guest } if mine(host) || mine(guest) => news(
                format!("{}'s armies may no longer cross {}'s land", name(guest), name(host)),
                "walking-boot",
                host,
            ),
            Event::NationFell { nation } => news(format!("{} has fallen", name(nation)), "crown", nation),
            _ => None,
        }
    }

    /// The realms whose tidings the player hears: their own, their allies', the realms they war with, and the realms
    /// along their borders. Each counts with its subjects, since a realm answers as one.
    fn known_realms(&self) -> Vec<bool> {
        let counties = self.world.as_ref().map_or(&[][..], |w| &w.content.counties[..]);
        known_realms(counties, &self.politics, self.player)
    }

    /// Whether an event is near (of the player's realm or its known world, a slip at the foot of the screen) or far
    /// (of the world beyond, the ledger). With nobody playing, the whole world is near: that's what watching is for.
    fn is_near(&self, event: &Event) -> bool {
        is_near(&self.politics.overlords, &self.known, self.player, event)
    }

    fn send(&self, request: Request) {
        if let Some(runner) = &self.runner {
            runner.send(request);
        }
    }
}

/// The head of a nation's realm: itself, or the nation at the top of its chain of overlords.
fn realm_head(overlords: &[Option<NationId>], n: NationId) -> NationId {
    let mut head = n;
    for _ in 0..8 {
        match overlords.get(head.index()).copied().flatten() {
            Some(overlord) if overlord != head => head = overlord,
            _ => break,
        }
    }
    head
}

/// The realms whose tidings the player hears: their own, their allies', the realms they war with, and the realms
/// along their borders. Each counts with its subjects, since a realm answers as one. With nobody playing, none.
fn known_realms(counties: &[County], politics: &Politics, player: Option<NationId>) -> Vec<bool> {
    let mut known = vec![false; politics.overlords.len()];
    let Some(player) = player else { return known };
    let home = realm_head(&politics.overlords, player);
    known[home.index()] = true;
    let member = |n: NationId| realm_head(&politics.overlords, n) == home;
    for &(a, b) in &politics.alliances {
        if member(a) {
            known[realm_head(&politics.overlords, b).index()] = true;
        }
        if member(b) {
            known[realm_head(&politics.overlords, a).index()] = true;
        }
    }
    for war in &politics.wars {
        if war.attackers.iter().chain(&war.defenders).any(|&n| member(n)) {
            for &n in war.attackers.iter().chain(&war.defenders) {
                known[realm_head(&politics.overlords, n).index()] = true;
            }
        }
    }
    // The realms whose land touches the player's own (or their subjects'): the world they can see from home.
    for (c, county) in politics.counties.iter().enumerate() {
        let Some(holder) = county.holder else { continue };
        if !member(holder) {
            continue;
        }
        let links = counties.get(c).map_or(&[][..], |county| &county.links[..]);
        for link in links {
            let neighbour = politics.counties.get(link.to.index()).and_then(|c| c.holder).filter(|&n| !member(n));
            if let Some(neighbour) = neighbour {
                known[realm_head(&politics.overlords, neighbour).index()] = true;
            }
        }
    }
    known
}

/// Whether the player hears of a nation's doings: it's of their realm or of its known world.
fn heard_of(overlords: &[Option<NationId>], known: &[bool], n: NationId) -> bool {
    known.get(realm_head(overlords, n).index()).copied().unwrap_or(false)
}

/// Whether an event is near (of the player's realm or its known world, a slip at the foot of the screen) or far (of
/// the world beyond, the ledger). With nobody playing, the whole world is near: that's what watching is for.
fn is_near(overlords: &[Option<NationId>], known: &[bool], player: Option<NationId>, event: &Event) -> bool {
    if player.is_none() {
        return true;
    }
    let near = |n: &NationId| heard_of(overlords, known, *n);
    match event {
        Event::CommandRejected { issuer, .. } => near(issuer),
        Event::WarDeclared { attacker, defender, .. } => near(attacker) || near(defender),
        Event::PeaceMade { attacker, defender, subject, .. } => {
            near(attacker) || near(defender) || subject.is_some_and(|s| near(&s))
        }
        Event::BattleFought { winner, loser, .. } => near(winner) || near(loser),
        Event::CountyControlChanged { holder, occupier, .. } => near(holder) || occupier.is_some_and(|o| near(&o)),
        Event::ArmyDestroyed { owner, .. } => near(owner),
        Event::ClaimMade { nation, .. }
        | Event::Trained { nation, .. }
        | Event::BuildingDone { nation, .. }
        | Event::NationFell { nation } => near(nation),
        Event::AccessGranted { host, guest } | Event::AccessEnded { host, guest } => near(host) || near(guest),
        Event::AllianceMade { a, b } | Event::AllianceBroken { a, b } => near(a) || near(b),
        Event::CountyTaken { .. } | Event::ProvincesChanged { .. } => false,
    }
}

/// A county as the sim sees it now, gathered on the sim thread.
struct CountyView {
    pop: i64,
    slots: i64,
    used: i64,
    walls: i64,
    garrison: i64,
    garrison_cap: i64,
    buildings: Vec<BuildingId>,
    building: Option<(String, i64, i64)>,
    /// Name, icon and a number: resources' richness, output's amount.
    resources: Vec<(String, String, i64)>,
    output: Vec<(String, String, i64)>,
    /// What its land allows, with why the player can't build it now ("" if they can).
    options: Vec<(BuildingId, String)>,
    /// What it's training: the unit, regiments, days left and in all.
    training: Option<(UnitId, i64, i64, i64)>,
    /// Each unit, with why the player can't train a regiment of it here now ("" if they can).
    units: Vec<(UnitId, String)>,
    train_limit: i64,
    /// What it gives its holder a month (economy::county_yield).
    tax: i64,
    manpower: i64,
}

impl CountyView {
    fn of(session: &Session, county: CountyId, issuer: Option<NationId>) -> Self {
        let (content, state) = (&session.world().content, session.state());
        let c = &state.counties[county.index()];
        let place = &content.counties[county.index()];
        let resource = |r: ResourceId, n: i64| {
            let r = &content.resources[r.index()];
            (r.name.clone(), r.icon.clone(), n)
        };
        let options = content.buildable[county.index()]
            .iter()
            .filter(|&&b| !c.buildings.contains(&b))
            .map(|&b| {
                let problem = match issuer {
                    Some(n) => counties::build_problem(content, state, n, county, b).err().unwrap_or_default(),
                    None => "you are watching".into(),
                };
                (b, problem)
            })
            .collect();
        Self {
            pop: c.pop as i64,
            slots: counties::slots(content, state, county) as i64,
            used: counties::slots_used(content, state, county) as i64,
            walls: counties::walls(content, state, county) as i64,
            garrison: c.garrison as i64,
            garrison_cap: counties::garrison_cap(content, state, county) as i64,
            buildings: c.buildings.clone(),
            building: c.construction.map(|x| {
                let b = &content.buildings[x.building.index()];
                (b.name.clone(), x.done.saturating_sub(state.day) as i64, b.build_days as i64)
            }),
            resources: place
                .resources
                .iter()
                .filter(|(r, _)| content.resources[r.index()].era <= counties::ERA)
                .map(|&(r, n)| resource(r, n as i64))
                .collect(),
            output: economy::output(content, state, county).into_iter().map(|(r, n)| resource(r, n)).collect(),
            options,
            training: c.training.map(|x| {
                let days = content.units[x.unit.index()].train_days as i64;
                (x.unit, x.count as i64, x.done.saturating_sub(state.day) as i64, days)
            }),
            units: (0..content.units.len())
                .map(|u| {
                    let unit = UnitId(u as u32);
                    let problem = match issuer {
                        Some(n) => {
                            counties::train_problem(content, state, n, county, unit, 1).err().unwrap_or_default()
                        }
                        None => "you are watching".into(),
                    };
                    (unit, problem)
                })
                .collect(),
            train_limit: counties::training_limit(state, county) as i64,
            tax: economy::county_yield(content, state, county).tax,
            manpower: economy::county_yield(content, state, county).manpower,
        }
    }
}

/// A building's symbol: its own, or its resource's.
fn icon_of(content: &Content, b: &portolan_sim::content::Building) -> String {
    b.icon.clone().or_else(|| b.produces.map(|(r, _)| content.resources[r.index()].icon.clone())).unwrap_or_default()
}

/// A county's view as GDScript reads it (`SimHost.county_view`).
fn county_dict(content: &Content, id: CountyId, view: &CountyView, issuer: Option<NationId>) -> VarDictionary {
    let county = &content.counties[id.index()];
    let named = |list: &[(String, String, i64)], key: &str| -> Array<VarDictionary> {
        list.iter()
            .map(|(name, icon, n)| vdict! { "name" => &name.to_variant(), "icon" => &icon.to_variant(), key => &n.to_variant() })
            .collect()
    };
    let buildings: Array<VarDictionary> = view
        .buildings
        .iter()
        .map(|&b| {
            let b = &content.buildings[b.index()];
            vdict! {
                "name" => &b.name.to_variant(),
                "icon" => &icon_of(content, b).to_variant(),
                "level" => &i64::from(b.fort).to_variant(),
                "province" => &(b.scope == BuildingScope::Province).to_variant(),
            }
        })
        .collect();
    let building = view.building.as_ref().map_or_else(VarDictionary::new, |(name, days, total)| {
        vdict! { "name" => &name.to_variant(), "days" => &days.to_variant(), "total" => &total.to_variant() }
    });
    let options: Array<VarDictionary> = view
        .options
        .iter()
        .map(|o| {
            let b = &content.buildings[o.0.index()];
            vdict! {
                "building" => &number(o.0.0).to_variant(),
                "name" => &b.name.to_variant(),
                "icon" => &icon_of(content, b).to_variant(),
                "cost" => &b.cost.to_variant(),
                "days" => &(b.build_days as i64).to_variant(),
                "walls" => &i64::from(b.fort > 0).to_variant(),
                "problem" => &o.1.to_variant(),
            }
        })
        .collect();
    let training = view.training.as_ref().map_or_else(VarDictionary::new, |(unit, count, days, total)| {
        let u = &content.units[unit.index()];
        let name = issuer.map_or(u.name.as_str(), |n| u.name_for(n));
        vdict! {
            "name" => &name.to_variant(), "count" => &count.to_variant(),
            "days" => &days.to_variant(), "total" => &total.to_variant(),
        }
    });
    let units: Array<VarDictionary> = view
        .units
        .iter()
        .map(|(unit, problem)| {
            let u = &content.units[unit.index()];
            vdict! {
                "unit" => &number(unit.0).to_variant(),
                "name" => &issuer.map_or(u.name.as_str(), |n| u.name_for(n)).to_variant(),
                "icon" => &u.icon.to_variant(),
                "cost" => &u.cost.to_variant(),
                "upkeep" => &u.upkeep.to_variant(),
                "days" => &(u.train_days as i64).to_variant(),
                "problem" => &problem.to_variant(),
            }
        })
        .collect();
    vdict! {
        "number" => &number(id.0).to_variant(),
        "name" => &county.name.to_variant(),
        "pop" => &view.pop.to_variant(),
        "pop_start" => &(county.pop as i64).to_variant(),
        "slots" => &view.slots.to_variant(),
        "used" => &view.used.to_variant(),
        "port" => &county.port.is_some().to_variant(),
        "walls" => &view.walls.to_variant(),
        "garrison" => &view.garrison.to_variant(),
        "garrison_cap" => &view.garrison_cap.to_variant(),
        "buildings" => &buildings.to_variant(),
        "building" => &building.to_variant(),
        "training" => &training.to_variant(),
        "resources" => &named(&view.resources, "richness").to_variant(),
        "output" => &named(&view.output, "amount").to_variant(),
        "options" => &options.to_variant(),
        "units" => &units.to_variant(),
        "train_limit" => &view.train_limit.to_variant(),
        "tax" => &view.tax.to_variant(),
        "manpower" => &view.manpower.to_variant(),
    }
}

/// GDScript's number for an id's index: one more.
fn number(index: u32) -> i32 {
    index as i32 + 1
}

fn nation_of(n: i32) -> Option<NationId> {
    (n > 0).then(|| NationId(n as u32 - 1))
}

/// An order from GDScript's dictionary.
fn command_of(d: &VarDictionary) -> Result<Command, String> {
    let field = |key: &str| d.get(&key.to_variant()).ok_or_else(|| format!("the order has no \"{key}\""));
    let int = |key: &str| field(key)?.try_to::<i64>().map_err(|_| format!("\"{key}\" isn't a number"));
    let text = |key: &str| {
        Ok::<_, String>(field(key)?.try_to::<GString>().map_err(|_| format!("\"{key}\" isn't text"))?.to_string())
    };
    // Numbered from 1, as GDScript numbers them.
    let id = |key: &str| {
        let n = int(key)?;
        u32::try_from(n - 1).map_err(|_| format!("\"{key}\" is {n}, which names nothing"))
    };
    let county = |key: &str| id(key).map(CountyId);
    let province = |key: &str| id(key).map(ProvinceId);
    let count = |key: &str| u32::try_from(int(key)?).map_err(|_| format!("\"{key}\" isn't a count"));
    let army = |key: &str| u32::try_from(int(key)?).map(ArmyId).map_err(|_| format!("\"{key}\" isn't an army"));
    let nation = |key: &str| id(key).map(NationId);
    match text("type")?.as_str() {
        "debug_conquer" => Ok(Command::DebugConquer { count: u32::try_from(int("count")?).unwrap_or(0) }),
        "train" => {
            Ok(Command::Train { county: county("county")?, unit: id("unit").map(UnitId)?, count: count("count")? })
        }
        "move_army" => Ok(Command::MoveArmy { army: army("army")?, to: county("to")? }),
        "split_army" => Ok(Command::SplitArmy { army: army("army")? }),
        "merge_armies" => Ok(Command::MergeArmies { into: army("into")?, from: army("from")? }),
        "disband_army" => Ok(Command::DisbandArmy { army: army("army")? }),
        "declare_war" => Ok(Command::DeclareWar {
            target: nation("target")?,
            claim: if d.contains_key("claim") { Some(county("claim")?) } else { None },
        }),
        "fabricate_claim" => Ok(Command::FabricateClaim { county: county("county")? }),
        "propose_alliance" => Ok(Command::ProposeAlliance { with: nation("with")? }),
        "break_alliance" => Ok(Command::BreakAlliance { with: nation("with")? }),
        "build" => Ok(Command::Build { county: county("county")?, building: id("building").map(BuildingId)? }),
        "cancel_build" => Ok(Command::CancelBuild { county: county("county")? }),
        "request_access" => Ok(Command::RequestAccess { from: nation("from")? }),
        "cancel_access" => Ok(Command::CancelAccess { with: nation("with")? }),
        "make_peace" => {
            let counties = field("counties")?
                .try_to::<PackedInt32Array>()
                .map_err(|_| "\"counties\" isn't a list of counties".to_string())?;
            let counties =
                counties.as_slice().iter().map(|&c| u32::try_from(c - 1).map(CountyId)).collect::<Result<Vec<_>, _>>();
            Ok(Command::MakePeace {
                war: WarId(u32::try_from(int("war")?).map_err(|_| "\"war\" isn't a war".to_string())?),
                counties: counties.map_err(|_| "a county in \"counties\" names nothing".to_string())?,
                subjugate: field("subjugate")?
                    .try_to::<bool>()
                    .map_err(|_| "\"subjugate\" isn't true or false".to_string())?,
            })
        }
        "move_county" => Ok(Command::MoveCounty { county: county("county")?, province: province("province")? }),
        "new_province" => Ok(Command::NewProvince { county: county("county")?, name: text("name")? }),
        "rename_province" => Ok(Command::RenameProvince { province: province("province")?, name: text("name")? }),
        "set_province_capital" => {
            Ok(Command::SetProvinceCapital { province: province("province")?, county: county("county")? })
        }
        other => Err(format!("no such order: \"{other}\"")),
    }
}

/// Builds the map's meshes from a shapes file (crates/mapmesh) for map/world_map.gd to turn into ArrayMeshes.
/// How many times its layout's size a town is drawn, in map pixels: about four times its true size (Genoa some 6 km
/// along its shore, Milan some 10 km across; the user, 16 November: the towns were "huge", "almost will touch to each
/// other by their walls"), a house's front some 25 screen pixels at the closest zoom.
const CITY_SCALE: f32 = 0.37;
/// The scale the roads between the towns are found at (their lattice's step in map pixels is 0.2 of it).
const NETWORK_SCALE: f32 = 1.3;

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct MapMeshes;

#[godot_api]
impl MapMeshes {
    /// One dictionary per tile with rivers: {tile, positions, custom (per vertex: the push direction, the river's
    /// stroke weight, how far it may be pushed inward at a bend), custom1 (per vertex: how far from either end, and its meanders' phase and swing:
    /// build_rivers), custom2 (per vertex: its width's swelling, its gravel bed, its islands and its bend, from the
    /// terrain's `heights`; in one channel by the `towns`, the seats in map pixels), custom3 (per vertex: how many of
    /// its bed's widths along it is), indices}. Rivers are cut to the land of `shapes` (the finest detail level's file), reach
    /// its shores, and are drawn on the borders they run along. Empty if the rivers file can't be read.
    #[func]
    fn rivers(
        bytes: PackedByteArray,
        shapes: PackedByteArray,
        heights: Gd<Heights>,
        towns: PackedVector2Array,
        map_width: f32,
        tile_size: f32,
    ) -> Array<VarDictionary> {
        let rivers = match portolan_mapmesh::parse_rivers(bytes.as_slice()) {
            Ok(rivers) => rivers,
            Err(e) => {
                godot_error!("rivers: {e}");
                return Array::new();
            }
        };
        let (borders, shores) = match portolan_mapmesh::parse(shapes.as_slice()) {
            Ok(mut shapes) => {
                portolan_mapmesh::smooth_borders(&mut shapes);
                (portolan_mapmesh::borders(&shapes), portolan_mapmesh::shores(&shapes))
            }
            Err(e) => {
                godot_error!("rivers: the shapes: {e}");
                (Vec::new(), Vec::new())
            }
        };
        let mut out = Array::new();
        let field = heights.bind().field.clone();
        let towns: Vec<[f32; 2]> = towns.as_slice().iter().map(|t| [t.x, t.y]).collect();
        for (tile, mesh) in
            portolan_mapmesh::build_rivers(&rivers, &borders, &shores, field.as_deref(), &towns, map_width, tile_size)
        {
            let positions: PackedVector3Array = mesh.positions.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
            let indices: PackedInt32Array = mesh.indices.iter().map(|&i| i as i32).collect();
            out.push(&vdict! {
                "tile" => &(tile as i64).to_variant(),
                "positions" => &positions.to_variant(),
                "custom" => &PackedFloat32Array::from(mesh.custom.as_slice()).to_variant(),
                "custom1" => &PackedFloat32Array::from(mesh.custom1.as_slice()).to_variant(),
                "custom2" => &PackedFloat32Array::from(mesh.custom2.as_slice()).to_variant(),
                "custom3" => &PackedFloat32Array::from(mesh.custom3.as_slice()).to_variant(),
                "indices" => &indices.to_variant(),
            });
        }
        out
    }

    /// A `size` x `size` RGBA8 tile of four independent noises that repeat across its edges, for the terrain.
    #[func]
    fn noise(size: i32, seed: i32) -> PackedByteArray {
        PackedByteArray::from(portolan_mapmesh::tiling_noise(size.max(1) as usize, seed as u32).as_slice())
    }

    /// The built region (crates/mapmesh's built.rs: Italy, where everything on the land stands at one scale, P-62): a
    /// `size` x `size` L8 image of how much it holds (0 to 255, soft at its edge) over `rect` (x, y of its corner and its
    /// width and height, in map pixels of a map `map_width` across).
    #[func]
    fn built_region(size: i32, rect: Rect2, map_width: f32) -> PackedByteArray {
        let size = size.max(1) as usize;
        let mut out = Vec::with_capacity(size * size);
        for j in 0..size {
            for i in 0..size {
                let p = [
                    rect.position.x + (i as f32 + 0.5) / size as f32 * rect.size.x,
                    rect.position.y + (j as f32 + 0.5) / size as f32 * rect.size.y,
                ];
                let (lat, lon) = portolan_mapmesh::miller_lat_lon(map_width as usize, p);
                out.push((portolan_mapmesh::built_share(lon, lat) * 255.0).round() as u8);
            }
        }
        PackedByteArray::from(out.as_slice())
    }

    /// One dictionary per tile and kind of mesh, the borders between counties smoothed (smooth_borders): {tile, kind
    /// ("fills", "lakes", "lines" or "bands"), positions, custom (per vertex: 1 float for fills, none for lakes, 4 for
    /// lines and for bands: bands.rs), indices}. Empty if the file can't be read.
    #[func]
    fn build(shapes: PackedByteArray, map_width: f32, tile_size: f32) -> Array<VarDictionary> {
        let shapes = match portolan_mapmesh::parse(shapes.as_slice()) {
            Ok(mut shapes) => {
                portolan_mapmesh::smooth_borders(&mut shapes);
                shapes
            }
            Err(e) => {
                godot_error!("map shapes: {e}");
                return Array::new();
            }
        };
        let mut out = Array::new();
        for tile in portolan_mapmesh::build(&shapes, map_width, tile_size) {
            for (kind, mesh) in
                [("fills", &tile.fills), ("lakes", &tile.lakes), ("lines", &tile.lines), ("bands", &tile.bands)]
            {
                if mesh.is_empty() {
                    continue;
                }
                let positions: PackedVector3Array =
                    mesh.positions.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
                let indices: PackedInt32Array = mesh.indices.iter().map(|&i| i as i32).collect();
                out.push(&vdict! {
                    "tile" => &(tile.index as i64).to_variant(),
                    "kind" => &kind.to_variant(),
                    "positions" => &positions.to_variant(),
                    "custom" => &PackedFloat32Array::from(mesh.custom.as_slice()).to_variant(),
                    "indices" => &indices.to_variant(),
                });
            }
        }
        out
    }
}

/// The terrain's heights (crates/mapmesh), for map/terrain.gd: the texture's data, and the ground under a point or a
/// ray, as the terrain shader draws it.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct Heights {
    field: Option<Arc<portolan_mapmesh::HeightField>>,
    /// The towns' level ground over it (`share_flats`), for the relief.
    flats: Option<Arc<RwLock<portolan_mapmesh::Flats>>>,
}

#[godot_api]
impl Heights {
    /// Reads data/terrain/height.i16.zst or relief.i16.zst after zstd: `width` x `height` cells of `cell` map pixels.
    /// Returns what went wrong, or "".
    #[func]
    fn load(&mut self, bytes: PackedByteArray, width: i32, height: i32, cell: f32) -> GString {
        match portolan_mapmesh::HeightField::from_row_deltas(bytes.as_slice(), width as usize, height as usize, cell) {
            Ok(field) => {
                self.field = Some(Arc::new(field));
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// The heights as half floats, for an Image of FORMAT_RH.
    #[func]
    fn half_floats(&self) -> PackedByteArray {
        self.field.as_ref().map(|f| PackedByteArray::from(f.half_floats().as_slice())).unwrap_or_default()
    }

    /// The ground's height in metres at a point of the map, never below sea level; level under the towns.
    #[func]
    fn surface_at(&self, x: f32, y: f32) -> f32 {
        let Some(field) = &self.field else { return 0.0 };
        let relief = field.surface_at(x, y);
        match &self.flats {
            Some(flats) => flats.read().unwrap_or_else(|e| e.into_inner()).apply(x, y, relief),
            None => relief,
        }
    }

    /// From now on, the ground under `towns`' towns is level as they level it (crates/mapmesh's flats), as the
    /// shaders draw it.
    #[func]
    fn share_flats(&mut self, towns: Gd<Towns>) {
        self.flats = towns.bind().work.as_ref().map(|work| Arc::clone(&work.flats));
    }

    /// The portolan chart's hill symbols about `spacing` map pixels apart (crates/mapmesh's hills), north to south:
    /// x, y, size (map pixels) and which drawing (0 to 2), four floats a hill.
    #[func]
    fn hills(&self, spacing: f32, seed: i32) -> PackedFloat32Array {
        let Some(field) = &self.field else { return PackedFloat32Array::new() };
        portolan_mapmesh::hills(field, spacing, seed as u32)
            .iter()
            .flat_map(|h| [h.at[0], h.at[1], h.size, h.variant as f32])
            .collect()
    }

    /// Where a ray first meets the ground drawn `scale` world units a metre high, or null.
    #[func]
    fn raycast(&self, origin: Vector3, dir: Vector3, scale: f32) -> Variant {
        let flats = self.flats.as_ref().map(|f| f.read().unwrap_or_else(|e| e.into_inner()));
        let hit = self.field.as_ref().and_then(|f| {
            f.raycast_on([origin.x, origin.y, origin.z], [dir.x, dir.y, dir.z], scale, |x, y| {
                let relief = f.surface_at(x, y);
                flats.as_ref().map_or(relief, |flats| flats.apply(x, y, relief))
            })
        });
        hit.map_or_else(Variant::nil, |[x, y, z]| Vector3::new(x, y, z).to_variant())
    }
}

/// The towns of a region built the Genoa way (crates/mapmesh's city and roads), for map/settlements.gd: the roads
/// between the region's seats found once, then each town built on threads of its own when it is wanted, nearest
/// first, so the camera never waits on one. No Godot object is touched off the main thread: the map's data are copied
/// in once and shared.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct Towns {
    work: Option<Arc<TownWork>>,
}

/// What the towns' threads share: the map, and what is wanted and done.
struct TownWork {
    ids: Vec<u8>,
    coast: Vec<u8>,
    width: usize,
    height: usize,
    zero: f32,
    steps: f32,
    heights: Arc<portolan_mapmesh::HeightField>,
    relief: Arc<portolan_mapmesh::HeightField>,
    seats: Vec<portolan_mapmesh::RoadSeat>,
    /// Number of county seats at the front of `seats`; entries from `seat_count..` are small towns of `places.bin`.
    seat_count: usize,
    /// Each seat's town style, own landmarks (crates/mapmesh's `Site`), and `places.bin` evidence bits.
    styles: Vec<u8>,
    specials: Vec<u8>,
    evidence: Vec<u8>,
    /// Historical 1490 wall levels for small towns (`seat_count..`).
    small_walls: Vec<i32>,
    /// The villages of 1490 (`places.bin`'s, map pixels) and the great roads of 1490 (`roads.bin`'s).
    villages: Vec<[f32; 2]>,
    village_counties: Vec<u16>,
    great: Vec<portolan_mapmesh::GreatRoad>,
    state: Mutex<TownState>,
    wake: Condvar,
    /// The level ground of the towns built so far (crates/mapmesh's flats), over the region; and whether it changed
    /// since Godot last took it.
    flats: Arc<RwLock<portolan_mapmesh::Flats>>,
    flats_changed: AtomicBool,
}

/// The road net, the rivers about the region, and each village's town (`TownState::roads`).
type Roads = (Arc<portolan_mapmesh::RoadNetwork>, Arc<portolan_mapmesh::Wet>, Arc<Vec<usize>>);

#[derive(Default)]
struct TownState {
    /// The roads between the region's seats, where the rivers run about it, and which town builds each village (the
    /// one it stands nearest; `usize::MAX` for none).
    roads: Option<Roads>,
    /// The towns wanted, nearest first: each seat and its walls.
    wanted: Vec<(usize, u8)>,
    done: Vec<TownBuilt>,
    stop: bool,
}

enum TownBuilt {
    /// The net as it is drawn outside the towns' circles, and within each town's circle (by seat).
    Roads(portolan_mapmesh::CityGeometry, Vec<(usize, portolan_mapmesh::CityGeometry)>),
    Town(usize, u8, Option<Box<portolan_mapmesh::City>>),
}

impl TownWork {
    /// Where the rivers run as drawn, over the region's seats and some way around them.
    fn wet(&self, rivers: &[u8], shapes: &[u8], wanted: &[bool]) -> portolan_mapmesh::Wet {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        // (Over the seats alone: the small towns stand among them, and the rivers' raster stays as the seats had it.)
        for (seat, _) in self.seats[..self.seat_count].iter().zip(wanted).filter(|(_, w)| **w) {
            low = [low[0].min(seat.at[0] - 30.0), low[1].min(seat.at[1] - 30.0)];
            high = [high[0].max(seat.at[0] + 30.0), high[1].max(seat.at[1] + 30.0)];
        }
        // Every river, as world_map.gd draws them: each one's meanders follow from all of them (where it meets
        // others, its place among them), so a river left out would move the others' bends.
        let bands = match (portolan_mapmesh::parse_rivers(rivers), portolan_mapmesh::parse(shapes)) {
            (Ok(rivers), Ok(mut shapes)) if low[0] < high[0] => {
                portolan_mapmesh::smooth_borders(&mut shapes);
                let (borders, shores) = (portolan_mapmesh::borders(&shapes), portolan_mapmesh::shores(&shapes));
                let near = |b: &portolan_mapmesh::RiverBand| {
                    b.points.iter().any(|p| p[0] > low[0] && p[0] < high[0] && p[1] > low[1] && p[1] < high[1])
                };
                let bands = portolan_mapmesh::river_bands(
                    &rivers,
                    &borders,
                    &shores,
                    Some(&self.heights),
                    // (Tamed only by the towns drawn: settlements.gd's `drawn_towns`.)
                    &self
                        .seats
                        .iter()
                        .zip(&self.styles)
                        .filter(|(_, style)| **style != 0)
                        .map(|(s, _)| s.at)
                        .collect::<Vec<_>>(),
                    self.width as f32,
                );
                bands.into_iter().filter(near).collect()
            }
            _ => Vec::new(),
        };
        portolan_mapmesh::Wet::new(bands, low, high)
    }

    /// The map read through a town's layout about `anchor` (or the map's corner, for the network), with where the
    /// rivers run.
    fn ground<'a>(
        &'a self,
        anchor: [f32; 2],
        wet: Option<&'a portolan_mapmesh::Wet>,
        scale: f32,
    ) -> portolan_mapmesh::CityGround<'a> {
        portolan_mapmesh::CityGround {
            width: self.width,
            height: self.height,
            ids: &self.ids,
            coast: &self.coast,
            zero: self.zero,
            steps: self.steps,
            heights: &self.heights,
            relief: &self.relief,
            anchor,
            scale,
            wet,
        }
    }

    /// What seat `k` is built from: the roads that leave it, each from its middle outward and the town at its far end,
    /// the net's stretches drawn near it, and the seats about it.
    fn site(
        &self,
        k: usize,
        walls: u8,
        net: &portolan_mapmesh::RoadNetwork,
        owners: &[usize],
    ) -> portolan_mapmesh::CitySite {
        let seat = &self.seats[k];
        let circle =
            net.circles.get(k).copied().unwrap_or_else(|| portolan_mapmesh::seat_reach(seat.size.radius, seat.is_seat));
        // Its villages, and the network's ways about them as about the town.
        let villages: Vec<[f32; 2]> =
            owners.iter().zip(&self.villages).filter(|(o, _)| **o == k).map(|(_, p)| *p).collect();
        let far = villages.iter().map(|p| (p[0] - seat.at[0]).hypot(p[1] - seat.at[1])).fold(0.0, f32::max);
        let around = if seat.is_seat {
            (portolan_mapmesh::town_reach(seat.size.radius) + 8.0) * CITY_SCALE
        } else {
            (circle + 6.0) * CITY_SCALE
        }
        .max(far + 1.5 * CITY_SCALE);
        let mut links = Vec::new();
        for road in &net.roads {
            let (other, leads) = match road.ends {
                [Some(a), b] if a == k => (b, road.leads[0]),
                [a, Some(b)] if b == k => (a, road.leads[1]),
                _ => continue,
            };
            // A seat's road chained through a small town leads on to the seat beyond it, as it did before the small
            // towns stood on it: the seat is laid out toward that.
            let other =
                if seat.is_seat && other.is_some_and(|j| !self.seats[j].is_seat) { leads.or(other) } else { other };
            let mut points = road.points.clone();
            if road.ends[0] != Some(k) {
                points.reverse();
            }
            let other = other.map(|j| portolan_mapmesh::CityNeighbor {
                at: self.seats[j].at,
                size: self.seats[j].size,
                county: self.seats[j].county,
                is_seat: self.seats[j].is_seat,
            });
            links.push(portolan_mapmesh::CityLink { points, other, rank: road.rank });
        }
        // A small town's road that comes into a seat along a road the seat has already is that road within the
        // seat's circle: the seat is laid out as before, by the gates it had, and the small town's road forks off
        // outside them.
        if seat.is_seat {
            let r = circle * CITY_SCALE;
            let inside = |l: &portolan_mapmesh::CityLink| -> Vec<[f32; 2]> {
                l.points.iter().filter(|p| (p[0] - seat.at[0]).hypot(p[1] - seat.at[1]) < r).copied().collect()
            };
            let off_line = |p: [f32; 2], line: &[[f32; 2]]| -> f32 {
                line.windows(2).fold(f32::INFINITY, |best, w| {
                    let (a, b) = (w[0], w[1]);
                    let ab = [b[0] - a[0], b[1] - a[1]];
                    let t = (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1])
                        / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9))
                    .clamp(0.0, 1.0);
                    best.min((p[0] - a[0] - t * ab[0]).hypot(p[1] - a[1] - t * ab[1]))
                })
            };
            let to_seat: Vec<Vec<[f32; 2]>> =
                links.iter().filter(|l| l.other.as_ref().is_some_and(|n| n.is_seat)).map(&inside).collect();
            links.retain(|l| {
                l.other.as_ref().is_none_or(|n| n.is_seat) || {
                    let own = inside(l);
                    own.is_empty()
                        || !to_seat.iter().any(|line| line.len() > 1 && own.iter().all(|p| off_line(*p, line) < 0.12))
                }
            });
        }
        let near = |p: &[f32; 2]| (p[0] - seat.at[0]).hypot(p[1] - seat.at[1]) < around;
        let passing: Vec<portolan_mapmesh::RoadStretch> =
            net.drawn.iter().filter(|stretch| stretch.points.iter().any(near)).cloned().collect();
        // The seats and towns about it, whose circles or fields may reach its own.
        let near = self
            .seats
            .iter()
            .enumerate()
            .filter(|(j, other)| *j != k && (other.at[0] - seat.at[0]).hypot(other.at[1] - seat.at[1]) < 2.0 * around)
            .map(|(_, other)| portolan_mapmesh::CityNeighbor {
                at: other.at,
                size: other.size,
                county: other.county,
                is_seat: other.is_seat,
            })
            .collect();
        portolan_mapmesh::CitySite {
            at: seat.at,
            county: seat.county,
            size: seat.size,
            seed: k as u32,
            walls,
            links,
            roads: passing,
            near,
            style: self.styles[k],
            // Its landmarks (settlements.gd's SPECIAL).
            special: self.specials[k] & 0x0f,
            is_town: !seat.is_seat,
            circle,
            evidence: self.evidence[k],
            villages,
        }
    }

    /// A builder's work: the next town wanted, until told to stop.
    fn build_towns(&self) {
        loop {
            let (k, walls, roads) = {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if state.stop {
                        return;
                    }
                    if let Some(roads) = state.roads.clone()
                        && !state.wanted.is_empty()
                    {
                        let (k, walls) = state.wanted.remove(0);
                        break (k, walls, roads);
                    }
                    state = self.wake.wait(state).unwrap_or_else(|e| e.into_inner());
                }
            };
            let (roads, wet, owners) = roads;
            let site = self.site(k, walls, &roads, &owners);
            let ground = self.ground(site.at, Some(&wet), CITY_SCALE);
            let started = std::time::Instant::now();
            let city = portolan_mapmesh::city(&ground, &site);
            if std::env::var_os("PORTOLAN_TOWN_STATS").is_some() {
                let tris = |g: &portolan_mapmesh::CityGeometry| g.indices.len() / 3;
                let (standing, near, far, soil) = city
                    .as_ref()
                    .map_or((0, 0, 0, 0), |c| (tris(&c.standing), tris(&c.near), tris(&c.far), tris(&c.ground)));
                println!(
                    "TOWN {k} of {} ha built in {} ms: {} houses in its walls, {standing} triangles standing, {near} near, {far} far, {soil} on the ground, {} trees",
                    site.size.hectares,
                    started.elapsed().as_millis(),
                    portolan_mapmesh::houses_built(),
                    city.as_ref().map_or(0, |c| c.trees.len())
                );
            }
            // (A town built up its hills as they lie, Genoa's amphitheatre, has no flat of its own.)
            if let Some(flat) = city.as_ref().filter(|city| !city.terraced).and_then(|city| {
                portolan_mapmesh::town_flat(&ground, city, k >= self.seat_count, k >= self.seat_count && walls == 0)
            }) {
                self.flats.write().unwrap_or_else(|e| e.into_inner()).merge(&flat);
                self.flats_changed.store(true, Ordering::Release);
            }
            self.state.lock().unwrap_or_else(|e| e.into_inner()).done.push(TownBuilt::Town(
                k,
                walls,
                city.map(Box::new),
            ));
        }
    }
}

fn geometry_dict(g: &portolan_mapmesh::CityGeometry) -> VarDictionary {
    let positions: PackedVector3Array = g.positions.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
    let normals: PackedVector3Array = g.normals.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
    let colors: PackedColorArray = g.colors.iter().map(|c| Color::from_rgba(c[0], c[1], c[2], c[3])).collect();
    let uvs: PackedVector2Array = g.uvs.iter().map(|p| Vector2::new(p[0], p[1])).collect();
    let feet: PackedFloat32Array = g.feet.iter().flat_map(|p| *p).collect();
    let indices: PackedInt32Array = g.indices.iter().map(|&i| i as i32).collect();
    vdict! {
        "positions" => &positions.to_variant(),
        "normals" => &normals.to_variant(),
        "colors" => &colors.to_variant(),
        "uvs" => &uvs.to_variant(),
        "feet" => &feet.to_variant(),
        "indices" => &indices.to_variant(),
    }
}

#[godot_api]
impl Towns {
    /// Parses uncompressed `places.bin` bytes (`godot/data/map/places.bin.zst` after zstd) and returns all small towns
    /// (`kind == PLACE_TOWN`): `{positions, counties, evidence, walls, names}` (walls: what stood in 1490 by the
    /// evidence for that town, 0 to 3, or `WALLS_UNKNOWN` where none is found yet).
    #[func]
    fn read_towns(bytes: PackedByteArray) -> VarDictionary {
        let parsed = match portolan_mapmesh::parse_places(bytes.as_slice()) {
            Ok(p) => p,
            Err(e) => {
                godot_error!("places: {e}");
                return VarDictionary::new();
            }
        };
        let mut positions = PackedVector2Array::new();
        let mut counties = PackedInt32Array::new();
        let mut evidence = PackedByteArray::new();
        let mut walls = PackedByteArray::new();
        let mut names = PackedStringArray::new();
        let mut villages = PackedVector2Array::new();
        let mut village_counties = PackedInt32Array::new();
        for p in parsed.places {
            if p.kind == portolan_mapmesh::PLACE_VILLAGE {
                villages.push(Vector2::new(p.x, p.y));
                village_counties.push(p.county as i32);
            }
            if p.kind == portolan_mapmesh::PLACE_TOWN {
                positions.push(Vector2::new(p.x, p.y));
                counties.push(p.county as i32);
                evidence.push(p.evidence);
                walls.push(p.walls);
                names.push(&GString::from(&p.name));
            }
        }
        vdict! {
            "positions" => &positions.to_variant(),
            "counties" => &counties.to_variant(),
            "evidence" => &evidence.to_variant(),
            "walls" => &walls.to_variant(),
            "names" => &names.to_variant(),
            "villages" => &villages.to_variant(),
            "village_counties" => &village_counties.to_variant(),
        }
    }

    /// Starts the work: the county image (`ids`: county_ids.rg8), the coast field (`coast`: coast.r8, `zero` + `steps`
    /// x the distance to the shore), the heights and the relief (the ground as it is raised: what stands is stood on
    /// it); every seat and small town (x and z in map pixels, the first `seat_count` being county seats in content
    /// order and the rest small towns of `places.bin`) with its people, county number, town style (0 for none:
    /// crates/mapmesh's `Site::style`), landmarks (`Site::special`), and `places.bin` evidence bits; the rivers' file
    /// and the finest shapes' (after zstd). The rivers about the region and the roads between all towns are found on a
    /// thread of their own. Returns, for each entry, whether it is built as a town (1).
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        ids: PackedByteArray,
        coast: PackedByteArray,
        width: i32,
        height: i32,
        zero: f32,
        steps: f32,
        heights: Gd<Heights>,
        relief: Gd<Heights>,
        places: VarDictionary,
        rivers: PackedByteArray,
        shapes: PackedByteArray,
    ) -> PackedByteArray {
        let seats: PackedVector2Array = places.get("seats").and_then(|v| v.try_to().ok()).unwrap_or_default();
        let counties: PackedInt32Array = places.get("counties").and_then(|v| v.try_to().ok()).unwrap_or_default();
        let seat_count: i32 = places.get("seat_count").and_then(|v| v.try_to().ok()).unwrap_or(seats.len() as i32);
        let region: PackedByteArray = places.get("region").and_then(|v| v.try_to().ok()).unwrap_or_default();
        let special: PackedByteArray = places.get("special").and_then(|v| v.try_to().ok()).unwrap_or_default();
        let evidence: PackedByteArray = places.get("evidence").and_then(|v| v.try_to().ok()).unwrap_or_default();
        let place_walls: PackedByteArray = places.get("walls").and_then(|v| v.try_to().ok()).unwrap_or_default();
        let villages: PackedVector2Array = places.get("villages").and_then(|v| v.try_to().ok()).unwrap_or_default();
        let village_counties: PackedInt32Array =
            places.get("village_counties").and_then(|v| v.try_to().ok()).unwrap_or_default();
        let great_bytes: PackedByteArray = places.get("roads").and_then(|v| v.try_to().ok()).unwrap_or_default();
        // The great roads of 1490 (roads.bin, after zstd): none if the file can't be read.
        let great = if great_bytes.is_empty() {
            Vec::new()
        } else {
            portolan_mapmesh::parse_great_roads(great_bytes.as_slice()).unwrap_or_else(|e| {
                godot_error!("roads: {e}");
                Vec::new()
            })
        };
        let (width, height) = (width as usize, height as usize);
        let Some(field) = heights.bind().field.clone() else { return PackedByteArray::new() };
        let Some(raised) = relief.bind().field.clone() else { return PackedByteArray::new() };
        if ids.len() != width * height * 2
            || portolan_mapmesh::coast_detail(coast.len(), width, height).is_none()
            || seats.len() != counties.len()
        {
            godot_error!("towns: the county image, the coast field or the seats don't fit");
            return PackedByteArray::new();
        }
        let seat_count = (seat_count.max(0) as usize).min(seats.len());
        // Each town as great as it stood in 1490, by its own evidence (`data/map/sizes-1490.json`): never by the people
        // the sim gives its county, nor by places.bin's share of them.
        let seats: Vec<portolan_mapmesh::RoadSeat> = seats
            .as_slice()
            .iter()
            .zip(counties.as_slice())
            .enumerate()
            .map(|(k, (at, county))| portolan_mapmesh::RoadSeat {
                at: [at.x, at.y],
                size: portolan_mapmesh::town_size(width, [at.x, at.y], k < seat_count, CITY_SCALE),
                county: *county as u16,
                is_seat: k < seat_count,
            })
            .collect();
        let wanted: Vec<bool> = (0..seats.len()).map(|k| region.get(k).is_some_and(|r| r != 0)).collect();
        let styles: Vec<u8> = (0..seats.len()).map(|k| region.get(k).unwrap_or(0)).collect();
        let specials: Vec<u8> = (0..seats.len()).map(|k| special.get(k).unwrap_or(0)).collect();
        let evidence_vec: Vec<u8> = (0..seats.len()).map(|k| evidence.get(k).unwrap_or(0)).collect();
        // Each small town's walls as they stood in 1490, from the evidence for that town (`data/places/places-1490.json`'s
        // `walls`, through `places.bin`, and `data/map/sizes-1490.json`'s `walled1490` where it says): no rule of size,
        // rank, see or hill decides them. A town with none found yet is drawn open until it is researched.
        let small_walls: Vec<i32> = (seat_count..seats.len())
            .map(|k| match (seats[k].size.walls, place_walls.get(k)) {
                (Some(false), _) => 0,
                (_, Some(w)) if (1..=3).contains(&w) => i32::from(w),
                (Some(true), _) => 1,
                (None, Some(w)) if w <= 3 => i32::from(w),
                _ => 0,
            })
            .collect();
        let mut work = TownWork {
            ids: ids.to_vec(),
            coast: coast.to_vec(),
            width,
            height,
            zero,
            steps,
            heights: field,
            relief: raised,
            seats,
            seat_count,
            styles,
            specials,
            evidence: evidence_vec,
            small_walls,
            villages: villages.as_slice().iter().map(|v| [v.x, v.y]).collect(),
            village_counties: (0..villages.len()).map(|k| village_counties.get(k).unwrap_or(0) as u16).collect(),
            great,
            state: Mutex::new(TownState::default()),
            wake: Condvar::new(),
            flats: Arc::new(RwLock::new(portolan_mapmesh::Flats::default())),
            flats_changed: AtomicBool::new(false),
        };
        // The level ground's raster: over the region's seats and the reach of their towns.
        {
            let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
            for (seat, _) in work.seats[..work.seat_count].iter().zip(&wanted).filter(|(_, w)| **w) {
                low = [low[0].min(seat.at[0] - 15.0), low[1].min(seat.at[1] - 15.0)];
                high = [high[0].max(seat.at[0] + 15.0), high[1].max(seat.at[1] + 15.0)];
            }
            if low[0] < high[0] {
                work.flats = Arc::new(RwLock::new(portolan_mapmesh::Flats::new(low, high)));
            }
        }
        // Venice stands on its lagoon: the mainland's roads come to Mestre, its town on the shore facing it.
        for k in 0..work.seats.len() {
            if work.specials[k] & 0x0f == portolan_mapmesh::VENICE {
                let at = work.seats[k].at;
                let mainland = portolan_mapmesh::venice_mainland(&work.ground(at, None, CITY_SCALE), at);
                work.seats[k].at = mainland;
            }
        }
        let work = Arc::new(work);
        // Every seat of the region: a port by the water, a town inland.
        let built = wanted.clone();
        {
            let (work, built) = (Arc::clone(&work), built.clone());
            let (rivers, shapes) = (rivers.to_vec(), shapes.to_vec());
            std::thread::spawn(move || {
                let wet = Arc::new(work.wet(&rivers, &shapes, &wanted));
                let ground = work.ground([0.0, 0.0], Some(&wet), NETWORK_SCALE);
                let net = portolan_mapmesh::road_network(
                    &ground,
                    &work.seats,
                    &wanted,
                    &built,
                    CITY_SCALE,
                    &work.villages,
                    &work.great,
                );
                // Each village standing on the land is built by the town of its county it stands nearest (the county
                // seat's or a small town's: what each town builds is its own county's), or the nearest of the region.
                let owners: Vec<usize> = work
                    .villages
                    .iter()
                    .zip(&net.villages)
                    .zip(&work.village_counties)
                    .map(|((p, status), county)| {
                        if *status != portolan_mapmesh::VILLAGE_JOINED && *status != portolan_mapmesh::VILLAGE_CUT_OFF {
                            return usize::MAX;
                        }
                        let d = |j: usize| (work.seats[j].at[0] - p[0]).hypot(work.seats[j].at[1] - p[1]);
                        let nearest = |own: bool| {
                            (0..work.seats.len())
                                .filter(|j| wanted[*j] && (!own || work.seats[*j].county == *county))
                                .min_by(|a, b| d(*a).total_cmp(&d(*b)).then(a.cmp(b)))
                        };
                        nearest(true).or_else(|| nearest(false)).unwrap_or(usize::MAX)
                    })
                    .collect();
                let laid = portolan_mapmesh::lay_roads(&ground, &net.drawn, CITY_SCALE);
                let mut within: std::collections::BTreeMap<usize, Vec<portolan_mapmesh::RoadStretch>> =
                    std::collections::BTreeMap::new();
                for (k, stretch) in &net.inner {
                    within.entry(*k).or_default().push(stretch.clone());
                }
                let inner = within
                    .into_iter()
                    .map(|(k, stretches)| (k, portolan_mapmesh::lay_roads(&ground, &stretches, CITY_SCALE)))
                    .collect();
                let mut state = work.state.lock().unwrap_or_else(|e| e.into_inner());
                state.roads = Some((Arc::new(net), wet, Arc::new(owners)));
                state.done.push(TownBuilt::Roads(laid, inner));
                work.wake.notify_all();
            });
        }
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).clamp(1, 4));
        for _ in 0..threads {
            let work = Arc::clone(&work);
            std::thread::spawn(move || work.build_towns());
        }
        self.work = Some(work);
        built.iter().map(|b| u8::from(*b)).collect()
    }

    /// The towns wanted now, nearest first (seats' places), with their walls (0 to 3); what was wanted before and isn't
    /// started is forgotten.
    #[func]
    fn want(&self, seats: PackedInt32Array, walls: PackedInt32Array) {
        let Some(work) = &self.work else { return };
        let mut state = work.state.lock().unwrap_or_else(|e| e.into_inner());
        state.wanted = seats
            .as_slice()
            .iter()
            .zip(walls.as_slice())
            .filter(|(k, _)| (**k as usize) < work.seats.len())
            .map(|(k, w)| (*k as usize, (*w).clamp(0, 255) as u8))
            .collect();
        work.wake.notify_all();
    }

    /// What is done since last asked: {kind: "roads", ground, inner} for the network's roads (once: outside the
    /// towns' circles, and within each [{seat, ground}], drawn while the town's own roads are not), {kind: "town", seat,
    /// walls, standing, ground, roads} for a town (its ways of earth apart from its ground, drawn over every
    /// town's ground), {kind: "none", seat, walls} for a seat that can't be built. Each mesh is {positions, normals,
    /// colors (what a face is made of in the alpha), uvs, feet, indices} (crates/mapmesh's city).
    #[func]
    fn poll(&self) -> Array<VarDictionary> {
        let mut out = Array::new();
        let Some(work) = &self.work else { return out };
        let done = std::mem::take(&mut work.state.lock().unwrap_or_else(|e| e.into_inner()).done);
        for built in done {
            out.push(&match built {
                TownBuilt::Roads(ground, inner) => {
                    let mut within: Array<VarDictionary> = Array::new();
                    for (k, laid) in &inner {
                        within.push(&vdict! { "seat" => *k as i64, "ground" => &geometry_dict(laid).to_variant() });
                    }
                    vdict! {
                        "kind" => "roads",
                        "ground" => &geometry_dict(&ground).to_variant(),
                        "inner" => &within.to_variant(),
                    }
                }
                TownBuilt::Town(k, walls, Some(city)) => vdict! {
                    "kind" => "town",
                    "seat" => k as i64,
                    "walls" => walls as i64,
                    "style" => work.styles[k] as i64,
                    "standing" => &geometry_dict(&city.standing).to_variant(),
                    "near" => &geometry_dict(&city.near).to_variant(),
                    "far" => &geometry_dict(&city.far).to_variant(),
                    "ground" => &geometry_dict(&city.ground).to_variant(),
                    "roads" => &geometry_dict(&city.roads).to_variant(),
                    "trees" => &trees_array(&city.trees).to_variant(),
                },
                TownBuilt::Town(k, walls, None) => {
                    vdict! { "kind" => "none", "seat" => k as i64, "walls" => walls as i64 }
                }
            });
        }
        out
    }

    /// Historical 1490 wall levels for the small towns (`seat_count..`), computed in `start`.
    #[func]
    fn small_walls(&self) -> PackedInt32Array {
        self.work.as_ref().map(|w| PackedInt32Array::from(w.small_walls.as_slice())).unwrap_or_default()
    }

    /// The small towns' sizes as they stood in 1490 (`seat_count..`), in hectares (`data/map/sizes-1490.json`): which
    /// of their names wins where two would overlap.
    #[func]
    fn town_hectares(&self) -> PackedFloat32Array {
        self.work
            .as_ref()
            .map(|w| w.seats[w.seat_count..].iter().map(|s| s.size.hectares).collect())
            .unwrap_or_default()
    }

    /// The size towns are drawn at, as against the map.
    #[func]
    fn scale() -> f32 {
        CITY_SCALE
    }

    /// The towns' level ground: where its raster lies on the map (map pixels) and how many cells it has.
    #[func]
    fn flat_rect(&self) -> Rect2 {
        let Some(work) = &self.work else { return Rect2::new(Vector2::new(-100.0, -100.0), Vector2::ONE) };
        let flats = work.flats.read().unwrap_or_else(|e| e.into_inner());
        let cell = 1.0 / portolan_mapmesh::FLAT_PER_PX;
        Rect2::new(
            Vector2::new(flats.i0 as f32 * cell, flats.j0 as f32 * cell),
            Vector2::new(flats.width as f32 * cell, flats.height as f32 * cell),
        )
    }

    #[func]
    fn flat_size(&self) -> Vector2i {
        let Some(work) = &self.work else { return Vector2i::ONE };
        let flats = work.flats.read().unwrap_or_else(|e| e.into_inner());
        Vector2i::new(flats.width as i32, flats.height as i32)
    }

    /// The level ground's raster (each cell its level in metres and how far the ground is brought to it, as half
    /// floats: an Image of FORMAT_RGH) if a town has levelled more of it since last asked; else empty.
    #[func]
    fn new_flats(&self) -> PackedByteArray {
        let Some(work) = &self.work else { return PackedByteArray::new() };
        if !work.flats_changed.swap(false, Ordering::AcqRel) {
            return PackedByteArray::new();
        }
        PackedByteArray::from(work.flats.read().unwrap_or_else(|e| e.into_inner()).half_floats().as_slice())
    }
}

impl Drop for Towns {
    fn drop(&mut self) {
        if let Some(work) = &self.work {
            work.state.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
            work.wake.notify_all();
        }
    }
}

/// A town's trees for map/forest.gd: x, z, size, species, tone for each.
fn trees_array(trees: &[portolan_mapmesh::CityTree]) -> PackedFloat32Array {
    let mut out = Vec::with_capacity(trees.len() * 5);
    for t in trees {
        out.extend([t.at[0], t.at[1], t.size, t.kind as f32, t.tone]);
    }
    PackedFloat32Array::from(out.as_slice())
}

/// Where names go on the map (crates/mapmesh's labels), for map/names.gd: placed at once, or on a thread of their own
/// so a batch of conquests doesn't stall a frame.
#[derive(GodotClass)]
#[class(base = RefCounted, init)]
struct MapLabels {
    map: Option<Arc<portolan_mapmesh::LabelMap>>,
    coast: Option<portolan_mapmesh::CoastField>,
    /// Where placements running on their threads report.
    done: Option<(mpsc::Sender<Placed>, mpsc::Receiver<Placed>)>,
    running: usize,
}

#[godot_api]
impl MapLabels {
    /// Reads the coast field (coast.r8.zst after zstd) for placing ports' names. Returns what went wrong, or "".
    #[func]
    fn load_coast(&mut self, bytes: PackedByteArray, width: i32, height: i32, zero: f32, steps: f32) -> GString {
        match portolan_mapmesh::CoastField::new(bytes.to_vec(), width as usize, height as usize, zero, steps) {
            Ok(coast) => {
                self.coast = Some(coast);
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// Names for as many ports as fit with letters `letters` map pixels high, the weightiest first (crates/mapmesh's
    /// ports): [{port (its index), origin, axis, length}], in map pixels. `lengths` are the names' lengths in letter
    /// heights.
    #[func]
    fn ports(
        &self,
        at: PackedVector2Array,
        lengths: PackedFloat32Array,
        weights: PackedFloat32Array,
        letters: f32,
    ) -> Array<VarDictionary> {
        let Some(coast) = &self.coast else { return Array::new() };
        let ports: Vec<portolan_mapmesh::Port> = (at.as_slice().iter().zip(lengths.as_slice()).zip(weights.as_slice()))
            .map(|((p, &length), &weight)| portolan_mapmesh::Port { at: [p.x, p.y], length, weight })
            .collect();
        coast
            .place(&ports, letters)
            .iter()
            .map(|n| {
                vdict! {
                    "port" => &(n.port as i64).to_variant(),
                    "origin" => &Vector2::new(n.origin[0], n.origin[1]).to_variant(),
                    "axis" => &Vector2::new(n.axis[0], n.axis[1]).to_variant(),
                    "length" => &n.length.to_variant(),
                }
            })
            .collect()
    }

    /// Reads the county image (county_ids.rg8.zst after zstd). Returns what went wrong, or "".
    #[func]
    fn load(&mut self, ids: PackedByteArray, width: i32, height: i32, counties: i32) -> GString {
        match portolan_mapmesh::LabelMap::new(ids.as_slice(), width as usize, height as usize, counties as usize) {
            Ok(map) => {
                self.map = Some(Arc::new(map));
                GString::new()
            }
            Err(e) => GString::from(&e),
        }
    }

    /// A curve for each group in `wanted` that has land, where `group_of[n - 1]` is county n's group (0 for none):
    /// [{group, origin, axis, bend, slope, length, thickness}], in map pixels; the curve's point at t (-length / 2 to
    /// length / 2) is origin + axis t + across (bend t² + slope t), with across = (-axis.y, axis.x).
    #[func]
    fn place(&self, group_of: PackedInt32Array, wanted: PackedInt32Array) -> Array<VarDictionary> {
        let Some(map) = &self.map else { return Array::new() };
        labels_to_godot(&map.place(&groups_of(&group_of), &numbers(&wanted)))
    }

    /// As `place`, on a thread of its own; `take` hands the result back with `tag`.
    #[func]
    fn request(&mut self, tag: i64, group_of: PackedInt32Array, wanted: PackedInt32Array) {
        let Some(map) = &self.map else { return };
        let (send, _) = self.done.get_or_insert_with(mpsc::channel);
        let (send, map, groups, wanted) = (send.clone(), Arc::clone(map), groups_of(&group_of), numbers(&wanted));
        self.running += 1;
        std::thread::spawn(move || {
            let _ = send.send((tag, map.place(&groups, &wanted)));
        });
    }

    /// The placements finished since the last call: [{tag, labels}], labels as `place` gives them.
    #[func]
    fn take(&mut self) -> Array<VarDictionary> {
        let Some((_, receive)) = &self.done else { return Array::new() };
        let finished: Vec<_> = receive.try_iter().collect();
        self.running -= finished.len();
        finished
            .iter()
            .map(|(tag, labels)| vdict! { "tag" => &tag.to_variant(), "labels" => &labels_to_godot(labels).to_variant() })
            .collect()
    }

    /// Whether placements are still running.
    #[func]
    fn busy(&self) -> bool {
        self.running > 0
    }
}

/// A finished placement: the tag it was asked with, and its labels.
type Placed = (i64, Vec<portolan_mapmesh::Label>);

fn groups_of(group_of: &PackedInt32Array) -> Vec<u32> {
    std::iter::once(0).chain(group_of.as_slice().iter().map(|&g| g.max(0) as u32)).collect()
}

fn numbers(list: &PackedInt32Array) -> Vec<u32> {
    list.as_slice().iter().map(|&g| g.max(0) as u32).collect()
}

fn labels_to_godot(labels: &[portolan_mapmesh::Label]) -> Array<VarDictionary> {
    labels
        .iter()
        .map(|l| {
            vdict! {
                "group" => &(l.group as i64).to_variant(),
                "origin" => &Vector2::new(l.origin[0], l.origin[1]).to_variant(),
                "axis" => &Vector2::new(l.axis[0], l.axis[1]).to_variant(),
                "bend" => &l.bend.to_variant(),
                "slope" => &l.slope.to_variant(),
                "length" => &l.length.to_variant(),
                "thickness" => &l.thickness.to_variant(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use portolan_sim::content::{County, Link, Terrain};
    use portolan_sim::state::{CountyState, War};

    /// A county with no content but the ways out of it.
    fn county(links: Vec<Link>) -> County {
        County {
            id: String::new(),
            name: String::new(),
            province: ProvinceId(0),
            terrain: Terrain::Plains,
            seat: [0, 0],
            port: None,
            pop: 0,
            slots: 0,
            walls: 0,
            resources: Vec::new(),
            landmarks: Vec::new(),
            people: None,
            links,
        }
    }

    /// A county held by one nation in province 0, with nothing else about it.
    fn held(holder: Option<NationId>) -> CountyState {
        CountyState {
            holder,
            province: ProvinceId(0),
            occupier: None,
            siege: None,
            pop: 0,
            buildings: Vec::new(),
            construction: None,
            training: None,
            garrison: 0,
        }
    }

    fn link(to: u32) -> Link {
        Link { to: CountyId(to), km: 100, strait: false }
    }

    /// Four nations in a line of four counties: alba, its neighbour, and two realms beyond. Alba is the player's.
    fn world() -> (Vec<County>, Politics) {
        let counties = vec![
            county(vec![link(1)]),
            county(vec![link(0), link(2)]),
            county(vec![link(1), link(3)]),
            county(vec![link(2)]),
        ];
        let politics = Politics {
            counties: (0..4).map(|n| held(Some(NationId(n)))).collect(),
            overlords: vec![None; 4],
            ..Politics::default()
        };
        (counties, politics)
    }

    #[test]
    fn the_known_world_is_the_realm_its_allies_its_enemies_and_its_neighbours() {
        let (counties, mut politics) = world();
        let me = Some(NationId(0));
        let known = known_realms(&counties, &politics, me);
        assert!(known[0] && known[1], "the realm and the realm along its border");
        assert!(!known[2] && !known[3], "the realms beyond are not heard of yet");

        let ally = Event::AllianceMade { a: NationId(0), b: NationId(2) };
        let far = Event::AllianceMade { a: NationId(2), b: NationId(3) };
        assert!(is_near(&politics.overlords, &known, me, &ally));
        assert!(!is_near(&politics.overlords, &known, me, &far), "alliances beyond the known world go to the ledger");

        // An alliance brings the other realm into the known world, and its news with it.
        politics.alliances.push((NationId(0), NationId(2)));
        let known = known_realms(&counties, &politics, me);
        assert!(known[2]);
        assert!(is_near(&politics.overlords, &known, me, &far));

        // A war does the same for its other side, and a subject answers as its realm.
        politics.alliances.clear();
        politics.wars.push(War {
            id: WarId(0),
            attackers: vec![NationId(0)],
            defenders: vec![NationId(3)],
            start: 0,
            claim: None,
            losses: [0, 0],
        });
        let known = known_realms(&counties, &politics, me);
        assert!(known[3]);
        politics.overlords[3] = Some(NationId(0));
        assert!(is_near(
            &politics.overlords,
            &known,
            me,
            &Event::Trained { nation: NationId(3), county: CountyId(3), unit: UnitId(0), count: 1 }
        ));
    }

    #[test]
    fn watching_hears_of_the_whole_world() {
        let (counties, politics) = world();
        let known = known_realms(&counties, &politics, None);
        assert!(known.iter().all(|&k| !k));
        let far = Event::AllianceMade { a: NationId(2), b: NationId(3) };
        assert!(is_near(&politics.overlords, &known, None, &far));
    }
}
