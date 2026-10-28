//! The sim on its own thread, paced by the wall clock (which the sim itself never sees). Orders go in as requests;
//! what each day did comes out as updates. No Godot in here.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use portolan_sim::command::{Check, Command};
use portolan_sim::event::Event;
use portolan_sim::ids::NationId;
use portolan_sim::session::Session;
use portolan_sim::state::{CountyState, ProvinceState, State};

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
    Stop,
}

/// What the sim did: the day it reached and what happened on the way, with who holds what if that changed.
pub struct Update {
    pub day: u32,
    pub events: Vec<Event>,
    pub politics: Option<Politics>,
}

/// Who holds what: each county's holder and province, the provinces, and each nation's overlord. The map and the UI
/// read it between days.
#[derive(Clone, Debug, Default)]
pub struct Politics {
    pub counties: Vec<CountyState>,
    pub provinces: Vec<Option<ProvinceState>>,
    pub overlords: Vec<Option<NationId>>,
}

impl Politics {
    pub fn of(state: &State) -> Self {
        Self {
            counties: state.counties.clone(),
            provinces: state.provinces.clone(),
            overlords: state.nations.iter().map(|n| n.overlord).collect(),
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
            Ok(Request::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                session.advance(&mut events);
                next_day += Duration::from_secs(1) / days_per_second.max(1);
                // After a stall, don't race to catch up.
                next_day = next_day.max(Instant::now() - Duration::from_millis(100));
            }
        }
        let changed = events.iter().any(|e| matches!(e, Event::CountyTaken { .. } | Event::ProvincesChanged { .. }));
        let politics = changed.then(|| Politics::of(session.state()));
        if outbox.send(Update { day: session.state().day, events, politics }).is_err() {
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
        runner.send(Request::Submit { issuer: ottomans, command: Command::DebugConquer { count: 500 } });
        runner.send(Request::Submit { issuer: ottomans, command: Command::DebugConquer { count: 0 } });
        let deadline = Instant::now() + Duration::from_secs(5);
        let (mut day, mut taken, mut rejected) = (0, 0, 0);
        while (day < 40 || taken < 450) && Instant::now() < deadline {
            for u in runner.drain() {
                day = u.day;
                for e in u.events {
                    match e {
                        Event::CountyTaken { .. } => taken += 1,
                        Event::CommandRejected { .. } => rejected += 1,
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
