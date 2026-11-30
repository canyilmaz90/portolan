//! One sim day. The day's commands apply first, then the clock moves on and the systems due on the new day run, in
//! a fixed order. So a game's first monthly tick is on 1 February 1490, and a year has exactly twelve.

use crate::calendar;
use crate::command::{self, Queued};
use crate::content::Content;
use crate::event::Event;
use crate::state::State;
use crate::{claims, counties, economy, knowledge, military, war};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    Daily,
    Monthly,
    Yearly,
}

impl Cadence {
    pub fn is_due(self, day: u32) -> bool {
        match self {
            Cadence::Daily => true,
            Cadence::Monthly => calendar::is_first_of_month(day),
            Cadence::Yearly => calendar::is_first_of_year(day),
        }
    }
}

pub struct System {
    pub name: &'static str,
    pub cadence: Cadence,
    pub run: fn(&Content, &mut State, &mut Vec<Event>),
}

/// Every system, in the order they run within a day. The order is part of the rules: changing it changes games.
pub const SYSTEMS: &[System] = &[
    System { name: "march", cadence: Cadence::Daily, run: military::march },
    System { name: "battles", cadence: Cadence::Daily, run: military::battles },
    System { name: "sieges", cadence: Cadence::Daily, run: military::sieges },
    System { name: "construction", cadence: Cadence::Daily, run: counties::construction },
    System { name: "economy", cadence: Cadence::Monthly, run: economy::monthly },
    System { name: "counties", cadence: Cadence::Monthly, run: counties::monthly },
    System { name: "armies", cadence: Cadence::Monthly, run: military::monthly },
    System { name: "war", cadence: Cadence::Monthly, run: war::monthly },
    System { name: "claims", cadence: Cadence::Monthly, run: claims::monthly },
    System { name: "knowledge", cadence: Cadence::Yearly, run: knowledge::spread },
];

pub fn step(content: &Content, state: &mut State, commands: &[Queued], events: &mut Vec<Event>) {
    apply_commands(content, state, commands, events);
    state.day += 1;
    run_systems(SYSTEMS, content, state, events);
}

/// Applies a day's commands in (issuer, seq) order, each checked against what the earlier ones left.
pub fn apply_commands(content: &Content, state: &mut State, commands: &[Queued], events: &mut Vec<Event>) {
    let mut ordered: Vec<&Queued> = commands.iter().collect();
    ordered.sort_by_key(|q| (q.issuer, q.seq));
    for queued in ordered {
        assert_eq!(queued.day, state.day, "a command for day {} applied on day {}", queued.day, state.day);
        match command::validate(content, state, queued.issuer, &queued.command) {
            Ok(()) => command::apply(content, state, queued, events),
            Err(reason) => {
                events.push(Event::CommandRejected { issuer: queued.issuer, command: queued.command.clone(), reason })
            }
        }
    }
}

fn run_systems(systems: &[System], content: &Content, state: &mut State, events: &mut Vec<Event>) {
    for system in systems {
        if system.cadence.is_due(state.day) {
            (system.run)(content, state, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::DAYS_PER_YEAR;
    use crate::testing::tiny;

    #[test]
    fn systems_run_on_their_cadence_in_order() {
        fn daily(_: &Content, state: &mut State, _: &mut Vec<Event>) {
            state.nations[0].treasury += 1;
        }
        fn monthly(_: &Content, state: &mut State, _: &mut Vec<Event>) {
            state.nations[0].treasury *= 2;
        }
        fn yearly(_: &Content, state: &mut State, _: &mut Vec<Event>) {
            state.nations[1].treasury += 1;
        }
        let systems = [
            System { name: "daily", cadence: Cadence::Daily, run: daily },
            System { name: "monthly", cadence: Cadence::Monthly, run: monthly },
            System { name: "yearly", cadence: Cadence::Yearly, run: yearly },
        ];
        let world = tiny();
        let mut state = State::start(&world.content, 1);
        state.nations[0].treasury = 0;
        state.nations[1].treasury = 0;
        let mut events = Vec::new();
        for _ in 0..31 {
            state.day += 1;
            run_systems(&systems, &world.content, &mut state, &mut events);
        }
        // Thirty days of +1, then on 1 February +1 and doubled.
        assert_eq!(state.nations[0].treasury, 62);
        for _ in 31..DAYS_PER_YEAR {
            state.day += 1;
            run_systems(&systems, &world.content, &mut state, &mut events);
        }
        assert_eq!(state.nations[1].treasury, 1);
    }
}
