//! The sim on its own thread, paced by the wall clock (which the sim itself never sees). No Godot in here.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use portolan_sim::stub::{Conquest, World};

pub enum Command {
    DaysPerSecond(u32),
    Paused(bool),
    Conquer(usize),
    Stop,
}

/// What the sim did since the last update: the day it reached and the counties that changed hands.
pub struct Update {
    pub day: u32,
    pub changes: Vec<Conquest>,
}

pub struct Runner {
    commands: Sender<Command>,
    updates: Receiver<Update>,
    thread: Option<JoinHandle<()>>,
}

impl Runner {
    pub fn start(world: World, days_per_second: u32) -> Self {
        let (commands, inbox) = mpsc::channel();
        let (outbox, updates) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("sim".into())
            .spawn(move || run(world, days_per_second, inbox, outbox))
            .expect("could not start the sim thread");
        Self { commands, updates, thread: Some(thread) }
    }

    pub fn send(&self, command: Command) {
        // The thread only stops when told to, so a failed send means it panicked; drain() then reports nothing new.
        let _ = self.commands.send(command);
    }

    /// Every update since the last call, oldest first; never blocks.
    pub fn drain(&self) -> impl Iterator<Item = Update> + '_ {
        self.updates.try_iter()
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(mut world: World, mut days_per_second: u32, inbox: Receiver<Command>, outbox: Sender<Update>) {
    let mut paused = false;
    let mut next_day = Instant::now();
    loop {
        let wait = if paused || days_per_second == 0 {
            Duration::from_secs(3600)
        } else {
            next_day.saturating_duration_since(Instant::now())
        };
        let mut changes = Vec::new();
        match inbox.recv_timeout(wait) {
            Ok(Command::DaysPerSecond(n)) => {
                days_per_second = n;
                next_day = Instant::now();
                continue;
            }
            Ok(Command::Paused(p)) => {
                paused = p;
                next_day = Instant::now();
                continue;
            }
            Ok(Command::Conquer(count)) => world.conquer(count, &mut changes),
            Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                world.tick(&mut changes);
                next_day += Duration::from_secs(1) / days_per_second.max(1);
                // After a stall, don't race to catch up.
                next_day = next_day.max(Instant::now() - Duration::from_millis(100));
            }
        }
        if outbox.send(Update { day: world.day(), changes }).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_days_and_hands_over_conquests_off_the_calling_thread() {
        let runner = Runner::start(World::new(vec![0; 4534], 249, 1), 1000);
        runner.send(Command::Conquer(500));
        let deadline = Instant::now() + Duration::from_secs(5);
        let (mut day, mut conquests) = (0, 0);
        while (day < 40 || conquests < 1000) && Instant::now() < deadline {
            for u in runner.drain() {
                day = u.day;
                conquests += u.changes.len();
            }
            thread::sleep(Duration::from_millis(5));
        }
        // The batch asked for plus the one on 1 February (day 31).
        assert!(day >= 40 && conquests >= 1000, "day {day}, {conquests} conquests");
    }
}
