//! Portolan's simulation: headless and deterministic. The same seed and the same orders always give the same game:
//! seeded randomness only, integers in state, no wall clock. Godot reaches it through `portolan-bridge`.
//!
//! - `content`: the world of 1490 and the rules, compiled at build time (crates/content), never saved.
//! - `state`: everything that changes; with the day's pending orders, it is a save.
//! - `command`: the only way to change the state, checked by `validate` before `apply`.
//! - `step`: one day: its commands, then the systems due, in a fixed order.
//! - `session`: the driver of a running game: orders, days, saves and replays.
//! - `economy`, `military`, `war`: the systems of step 5's core loop: tax and manpower; armies, battles and sieges;
//!   war, peace and alliances.
//! - `counties`: what each county builds, trains and holds, and its people's growth.
//! - `ai`: orders for the nations no one plays, from the same state a player sees.

pub mod ai;
pub mod calendar;
pub mod claims;
pub mod command;
pub mod content;
pub mod counties;
pub mod economy;
pub mod event;
pub mod fx;
pub mod hash;
pub mod ids;
pub mod knowledge;
pub mod military;
pub mod rng;
pub mod save;
pub mod session;
pub mod state;
pub mod step;
pub mod war;

#[cfg(test)]
mod testing;
