//! Portolan's simulation: headless and deterministic. The same seed and the same orders always give the same game:
//! seeded randomness only, integers in state, no wall clock. Godot reaches it through `portolan-bridge`.
//!
//! For now this is step 1's stub: a calendar, a seeded generator and a world whose counties change hands in
//! batches, enough to test the map's recoloring and the threading.

pub mod calendar;
pub mod rng;
pub mod stub;
