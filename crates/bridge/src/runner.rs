//! The sim on its own thread, paced by the wall clock (which the sim itself never sees). Orders go in as requests;
//! what each day did comes out as updates. No Godot in here.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use portolan_sim::command::{Check, Command};
use portolan_sim::economy::Budget;
use portolan_sim::event::Event;
use portolan_sim::ids::{CountyId, NationId, WarId};
use portolan_sim::session::Session;
use portolan_sim::state::{Army, CountyState, NationState, ProvinceState, State, War};
use portolan_sim::{military, war};

pub enum Request {
    /// Speed and pause are the session's settings, not commands: they don't change the game.
    DaysPerSecond(u32),
    Paused(bool),
    /// Queues an order for today; one the sim refuses comes back as a `CommandRejected` event.
    Submit {
        issuer: NationId,
        command: Command,
    },
    Validate {
        issuer: NationId,
        command: Command,
        reply: Sender<Check>,
    },
    Save(Sender<Vec<u8>>),
    Hash(Sender<u64>),
    /// The nations people play; the AI plays the rest.
    Players(Vec<NationId>),
    /// Runs a question about the game on the sim thread, between days.
    Inspect(Box<dyn FnOnce(&Session) + Send>),
    Stop,
}

/// What the sim did: the day it reached and what happened on the way, with who holds what if that changed, and
/// where the armies are.
pub struct Update {
    pub day: u32,
    pub events: Vec<Event>,
    /// Peace the AI offers the players.
    pub offers: Vec<portolan_sim::session::PeaceOffer>,
    pub politics: Option<Politics>,
    pub field: Field,
}

/// Who holds what: each county's holder, province, occupier and siege, the provinces, each nation's overlord, the
/// wars and the alliances. The map and the UI read it between days.
#[derive(Clone, Debug, Default)]
pub struct Politics {
    pub counties: Vec<CountyState>,
    pub provinces: Vec<Option<ProvinceState>>,
    pub overlords: Vec<Option<NationId>>,
    pub wars: Vec<War>,
    pub alliances: Vec<(NationId, NationId)>,
    pub access: Vec<(NationId, NationId)>,
    pub anger: Vec<portolan_sim::claims::Anger>,
}

impl Politics {
    pub fn of(state: &State) -> Self {
        Self {
            counties: state.counties.clone(),
            provinces: state.provinces.clone(),
            overlords: state.nations.iter().map(|n| n.overlord).collect(),
            wars: state.wars.clone(),
            alliances: state.alliances.clone(),
            access: state.access.clone(),
            anger: state.anger.clone(),
        }
    }
}

/// A siege: the county, the besieger, the days it has lasted and the days it takes.
pub type SiegeView = (CountyId, NationId, u32, u32);

/// The armies as they stand at the end of a day, each with how far along its next leg it has marched (0 to 1), and
/// the counties where battles are fought.
#[derive(Clone, Debug, Default)]
pub struct Field {
    pub armies: Vec<(Army, f32)>,
    pub battles: Vec<CountyId>,
    pub sieges: Vec<SiegeView>,
    pub nations: Vec<NationState>,
    pub budgets: Vec<Budget>,
    /// The most manpower each nation can have.
    pub caps: Vec<i64>,
    /// Each war's score for its attackers, in basis points.
    pub scores: Vec<(WarId, i64)>,
}

impl Field {
    pub fn of(session: &Session) -> Self {
        let content = &session.world().content;
        let state = session.state();
        let armies = state
            .armies
            .iter()
            .map(|a| {
                let leg = a.path.first().and_then(|&next| military::link(content, a.county, next));
                let along = leg.map_or(0.0, |l| a.marched as f32 / military::leg_days(content, l) as f32);
                (a.clone(), along)
            })
            .collect();
        let sieges = (state.counties.iter().enumerate())
            .filter_map(|(i, c)| {
                let county = CountyId::new(i);
                c.siege.map(|s| (county, s.by, s.days, military::siege_days(content, state, county)))
            })
            .collect();
        Self {
            armies,
            battles: state.battles.iter().map(|b| b.county).collect(),
            sieges,
            nations: state.nations.clone(),
            budgets: state.nations.iter().map(|n| n.budget).collect(),
            caps: state.nations.iter().map(|n| n.manpower_cap).collect(),
            scores: state.wars.iter().map(|w| (w.id, war::score(content, state, w))).collect(),
        }
    }
}

pub struct Runner {
    requests: Sender<Request>,
    updates: Receiver<Update>,
    thread: Option<JoinHandle<()>>,
}

impl Runner {
    pub fn start(session: Session, days_per_second: u32, paused: bool) -> Self {
        let (requests, inbox) = mpsc::channel();
        let (outbox, updates) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("sim".into())
            .spawn(move || run(session, days_per_second, paused, inbox, outbox))
            .expect("could not start the sim thread");
        Self { requests, updates, thread: Some(thread) }
    }

    pub fn send(&self, request: Request) {
        // The thread only stops when told to, so a failed send means it panicked; drain() then reports nothing new.
        let _ = self.requests.send(request);
    }

    /// Sends a request that carries a reply channel, and waits for the answer; `None` if the sim thread is gone.
    pub fn ask<T>(&self, request: impl FnOnce(Sender<T>) -> Request) -> Option<T> {
        let (reply, answer) = mpsc::channel();
        self.send(request(reply));
        answer.recv().ok()
    }

    /// Every update since the last call, oldest first; never blocks.
    pub fn drain(&self) -> impl Iterator<Item = Update> + '_ {
        self.updates.try_iter()
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.send(Request::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    mut session: Session,
    mut days_per_second: u32,
    mut paused: bool,
    inbox: Receiver<Request>,
    outbox: Sender<Update>,
) {
    let mut next_day = Instant::now();
    let mut players: Vec<NationId> = Vec::new();
    loop {
        let wait = if paused || days_per_second == 0 {
            Duration::from_secs(3600)
        } else {
            next_day.saturating_duration_since(Instant::now())
        };
        let mut events = Vec::new();
        match inbox.recv_timeout(wait) {
            Ok(Request::DaysPerSecond(n)) => {
                days_per_second = n;
                next_day = Instant::now();
                continue;
            }
            Ok(Request::Paused(p)) => {
                paused = p;
                next_day = Instant::now();
                continue;
            }
            Ok(Request::Submit { issuer, command }) => {
                if let Err(reason) = session.submit(issuer, command.clone()) {
                    events.push(Event::CommandRejected { issuer, command, reason });
                }
            }
            Ok(Request::Validate { issuer, command, reply }) => {
                let _ = reply.send(session.validate(issuer, &command));
                continue;
            }
            Ok(Request::Save(reply)) => {
                let _ = reply.send(session.save());
                continue;
            }
            Ok(Request::Hash(reply)) => {
                let _ = reply.send(session.hash());
                continue;
            }
            Ok(Request::Players(list)) => {
                players = list;
                continue;
            }
            Ok(Request::Inspect(question)) => {
                question(&session);
                continue;
            }
            Ok(Request::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                session.run_ai(&players);
                session.advance(&mut events);
                next_day += Duration::from_secs(1) / days_per_second.max(1);
                // After a stall, don't race to catch up.
                next_day = next_day.max(Instant::now() - Duration::from_millis(100));
            }
        }
        let changed = events.iter().any(|e| {
            !matches!(e, Event::CommandRejected { .. } | Event::BattleFought { .. } | Event::ArmyDestroyed { .. })
        });
        let politics = changed.then(|| Politics::of(session.state()));
        let field = Field::of(&session);
        let offers = session.take_offers();
        if outbox.send(Update { day: session.state().day, events, offers, politics, field }).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use portolan_sim::content::Content;

    use super::*;

    fn world() -> Arc<portolan_sim::content::World> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/data/content.bin");
        Arc::new(Content::load(&std::fs::read(path).unwrap()).unwrap())
    }

    #[test]
    fn runs_days_and_carries_out_orders_off_the_calling_thread() {
        let world = world();
        let ottomans = world.content.nation("ottomans").unwrap();
        let runner = Runner::start(Session::new_game(world, 1), 1000, false);
        // Played, so the AI gives the Ottomans no orders of its own.
        runner.send(Request::Players(vec![ottomans]));
        runner.send(Request::Submit { issuer: ottomans, command: Command::DebugConquer { count: 500 } });
        runner.send(Request::Submit { issuer: ottomans, command: Command::DebugConquer { count: 0 } });
        // A cap, not a speed test: the loop ends as soon as the days are run, and agents may load the machine.
        let deadline = Instant::now() + Duration::from_secs(30);
        let (mut day, mut taken, mut rejected) = (0, 0, 0);
        while (day < 40 || taken < 450) && Instant::now() < deadline {
            for u in runner.drain() {
                day = u.day;
                for e in u.events {
                    match e {
                        Event::CountyTaken { .. } => taken += 1,
                        Event::CommandRejected { issuer, .. } if issuer == ottomans => rejected += 1,
                        _ => {}
                    }
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        // Some of the 500 counties may already have been the new holder's.
        assert!(day >= 40 && taken >= 450 && rejected == 1, "day {day}, {taken} taken, {rejected} rejected");
        let check = runner.ask(|reply| Request::Validate {
            issuer: ottomans,
            command: Command::DebugConquer { count: 0 },
            reply,
        });
        assert!(matches!(check, Some(Err(_))));
        assert!(runner.ask(Request::Save).is_some_and(|save| save.starts_with(b"PSAV")));
    }
}
