//! Portolan's simulation: headless and deterministic. The same seed and the same orders always give the same game:
//! seeded randomness only, integers in state, no wall clock. Godot reaches it through `portolan-bridge`.
//!
//! - `content`: the world of 1483 and the rules, compiled at build time (crates/content), never saved.
//! - `state`: everything that changes; with the day's pending orders, it is a save.
//! - `command`: the only way to change the state, checked by `validate` before `apply`.
//! - `step`: one day: its commands, then the systems due, in a fixed order.
//! - `session`: the driver of a running game: orders, days, saves and replays.

pub mod calendar;
pub mod command;
pub mod content;
pub mod event;
pub mod fx;
pub mod hash;
pub mod ids;
pub mod rng;
pub mod save;
pub mod session;
pub mod state;
pub mod step;

#[cfg(test)]
mod testing;
