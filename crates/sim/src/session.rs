//! A session: the one driver of a running game, for the bridge, tests and tools alike. Everything that changes the
//! state goes through `submit` and then `advance`.

use std::sync::Arc;

use crate::ai;
use crate::command::{self, Check, Command, Queued};
use crate::content::World;
use crate::event::Event;
use crate::ids::NationId;
use crate::save::{self, Replay, Save, SaveError};
use crate::state::State;
use crate::step;

pub struct Session {
    world: Arc<World>,
    state: State,
    /// Commands given today, carried out when the day runs (a paused game shows them as orders).
    queue: Vec<Queued>,
    /// Every command that reached the sim, in order; with the seed, a complete replay. `None` for a loaded game.
    log: Option<Vec<Queued>>,
    /// Today's state with today's commands applied, for `validate`; `None` when stale.
    preview: Option<State>,
}

impl Session {
    pub fn new_game(world: Arc<World>, seed: u64) -> Self {
        let state = State::start(&world.content, seed);
        Self { world, state, queue: Vec::new(), log: Some(Vec::new()), preview: None }
    }

    pub fn load(world: Arc<World>, bytes: &[u8]) -> Result<Self, SaveError> {
        let Save { state, pending } = save::read_save(world.hash, bytes)?;
        Ok(Self { world, state, queue: pending, log: None, preview: None })
    }

    /// Plays a replay's commands from the start again, day by day.
    pub fn replay(world: Arc<World>, bytes: &[u8]) -> Result<Self, SaveError> {
        let replay = save::read_replay(world.hash, bytes)?;
        let mut session = Self::new_game(world, replay.seed);
        let mut log = replay.log.iter().peekable();
        let mut events = Vec::new();
        for _ in 0..replay.days {
            while let Some(q) = log.next_if(|q| q.day == session.state.day) {
                session.queue.push(q.clone());
            }
            session.advance(&mut events);
            events.clear();
        }
        Ok(session)
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Commands given today, not yet carried out.
    pub fn pending(&self) -> &[Queued] {
        &self.queue
    }

    /// Would this command work if given now? Checked against today's state with today's earlier commands applied,
    /// as the day will run them: two orders that each fit may not fit together. Only an issuer's own orders can
    /// collide (its counties, its provinces, its money), so a nation with none queued is checked against the state
    /// as it is, without copying it.
    pub fn validate(&mut self, issuer: NationId, command: &Command) -> Check {
        let content = &self.world.content;
        if !self.queue.iter().any(|q| q.issuer == issuer) {
            return command::validate(content, &self.state, issuer, command);
        }
        let preview = self.preview.get_or_insert_with(|| {
            let mut preview = self.state.clone();
            step::apply_commands(content, &mut preview, &self.queue, &mut Vec::new());
            preview
        });
        command::validate(content, preview, issuer, command)
    }

    /// Queues a command for today. It is checked now and again when the day runs.
    pub fn submit(&mut self, issuer: NationId, command: Command) -> Check {
        self.validate(issuer, &command)?;
        let seq = self.queue.iter().filter(|q| q.issuer == issuer).count() as u32;
        self.queue.push(Queued { day: self.state.day, issuer, seq, command });
        self.preview = None;
        Ok(())
    }

    /// Gives today's orders for each nation the AI plays (every one but `players`) whose turn it is to think. They
    /// were checked against today's state by the AI, so they skip `validate`'s preview; the day checks them again.
    pub fn run_ai(&mut self, players: &[NationId]) {
        let day = self.state.day;
        let due: Vec<NationId> = NationId::all(self.state.nations.len())
            .filter(|n| !players.contains(n) && ai::thinks_today(*n, day))
            .collect();
        if due.is_empty() {
            return;
        }
        let world = Arc::clone(&self.world);
        let view = ai::View::new(&world.content, &self.state);
        for nation in due {
            for command in ai::orders(&world.content, &self.state, &view, nation) {
                let seq = self.queue.iter().filter(|q| q.issuer == nation).count() as u32;
                self.queue.push(Queued { day, issuer: nation, seq, command });
            }
        }
        self.preview = None;
    }

    /// Runs one day: today's commands, then the systems; what happened is added to `events`.
    pub fn advance(&mut self, events: &mut Vec<Event>) {
        let today = std::mem::take(&mut self.queue);
        self.preview = None;
        step::step(&self.world.content, &mut self.state, &today, events);
        if let Some(log) = &mut self.log {
            log.extend(today);
        }
    }

    pub fn save(&self) -> Vec<u8> {
        save::write_save(self.world.hash, &Save { state: self.state.clone(), pending: self.queue.clone() })
    }

    /// The game so far as a replay; `None` for a game that was loaded, whose start isn't known.
    pub fn replay_bytes(&self) -> Option<Vec<u8>> {
        let log = self.log.as_ref()?;
        let replay = Replay { seed: self.state.seed, days: self.state.day, log: log.clone() };
        Some(save::write_replay(self.world.hash, &replay))
    }

    /// The hash of the state: equal hashes mean identical games.
    pub fn hash(&self) -> u64 {
        self.state.hash()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{tiny, tiny_id};

    /// Two years of the tiny world with a few orders and conquests along the way; saved after `save_on` days.
    fn play(seed: u64, save_on: u32) -> (Session, Vec<u8>) {
        let world = Arc::new(tiny());
        let alba = tiny_id::nation(&world, "alba");
        let brem = tiny_id::nation(&world, "brem");
        let alba_2 = tiny_id::county(&world, "alba-2");
        let north = tiny_id::province(&world, "alba-north");
        let mut session = Session::new_game(world, seed);
        let mut saved = Vec::new();
        let mut events = Vec::new();
        for day in 0..730 {
            match day {
                0 => session.submit(alba, Command::SetProvinceCapital { province: north, county: alba_2 }).unwrap(),
                40 => session.submit(brem, Command::DebugConquer { count: 3 }).unwrap(),
                100 => session.submit(alba, Command::DebugConquer { count: 2 }).unwrap(),
                400 => session.submit(brem, Command::DebugConquer { count: 4 }).unwrap(),
                _ => {}
            }
            if day == save_on {
                saved = session.save();
            }
            session.advance(&mut events);
        }
        (session, saved)
    }

    #[test]
    fn the_same_seed_and_orders_give_the_same_game() {
        assert_eq!(play(1483, 0).0.hash(), play(1483, 0).0.hash());
        assert_ne!(play(1483, 0).0.hash(), play(1484, 0).0.hash());
    }

    #[test]
    fn golden_hash() {
        // Changes only when the rules, the state's layout or the generator change; update it deliberately then.
        assert_eq!(crate::hash::hex(play(1483, 0).0.hash()), GOLDEN);
    }

    const GOLDEN: &str = "d77761c6884b1ad8";

    #[test]
    fn a_save_reloads_to_the_same_game_and_carries_its_days_orders() {
        let (full, saved) = play(1483, 100);
        let mut loaded = Session::load(Arc::clone(&full.world), &saved).unwrap();
        assert_eq!(loaded.state().day, 100);
        assert_eq!(loaded.pending().len(), 1);
        let brem = tiny_id::nation(&full.world, "brem");
        let mut events = Vec::new();
        for day in 100..730 {
            if day == 400 {
                loaded.submit(brem, Command::DebugConquer { count: 4 }).unwrap();
            }
            loaded.advance(&mut events);
        }
        assert_eq!(loaded.hash(), full.hash());
        assert_eq!(loaded.replay_bytes(), None);
    }

    #[test]
    fn a_replay_plays_back_to_the_same_game() {
        let (full, _) = play(1483, 0);
        let replay = Session::replay(Arc::clone(&full.world), &full.replay_bytes().unwrap()).unwrap();
        assert_eq!(replay.state(), full.state());
    }

    #[test]
    fn a_save_loads_only_with_its_content_and_format() {
        let (full, saved) = play(1483, 10);
        let other = World { content: full.world.content.clone(), hash: full.world.hash ^ 1 };
        assert_eq!(Session::load(Arc::new(other), &saved).err(), Some(SaveError::OtherContent));
        let mut old = saved.clone();
        old[4] = 0;
        assert_eq!(Session::load(Arc::clone(&full.world), &old).err(), Some(SaveError::Format(0)));
        assert_eq!(Session::load(Arc::clone(&full.world), b"nope").err(), Some(SaveError::NotThisKind));
        assert!(matches!(
            Session::load(Arc::clone(&full.world), &saved[..saved.len() - 3]),
            Err(SaveError::Corrupt(_))
        ));
    }

    #[test]
    fn validation_sees_the_issuers_earlier_orders_of_the_day() {
        let world = Arc::new(tiny());
        let alba = tiny_id::nation(&world, "alba");
        let alba_3 = tiny_id::county(&world, "alba-3");
        let south = tiny_id::province(&world, "alba-south");
        let north = tiny_id::province(&world, "alba-north");
        let mut session = Session::new_game(world, 1);
        // Alba South's one county leaves it, so the province will be gone and can't be renamed.
        session.submit(alba, Command::MoveCounty { county: alba_3, province: north }).unwrap();
        assert_eq!(
            session.validate(alba, &Command::RenameProvince { province: south, name: "X".into() }),
            Err("no such province".into())
        );
        assert_eq!(session.state().counties[alba_3.index()].province, south);
    }

    #[test]
    fn a_command_that_no_longer_fits_when_its_day_runs_is_rejected() {
        let world = Arc::new(tiny());
        let brem = tiny_id::nation(&world, "brem");
        let brem_2 = tiny_id::county(&world, "brem-2");
        let mut session = Session::new_game(world, 1);
        // Checked when given; if the county changes hands before the day runs, the order fails then.
        session.submit(brem, Command::NewProvince { county: brem_2, name: "Marches".into() }).unwrap();
        session.state.counties[brem_2.index()].holder = Some(NationId(0));
        let mut events = Vec::new();
        session.advance(&mut events);
        assert!(matches!(&events[..], [Event::CommandRejected { reason, .. }] if reason == "you don't hold Brem Two"));
    }
}
