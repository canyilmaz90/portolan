//! Portolan's content compiler: `data/content/` (JSON written by people and agents) into the one file the sim loads,
//! `godot/data/content.bin`, checked on the way. The sim never validates content at start-up.

pub mod authored;
pub mod compile;

use std::path::PathBuf;

/// The repository's root.
pub fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

pub const CONTENT_DIR: &str = "data/content";
/// Where the compiled content goes: Godot ships it and hands it to the sim.
pub const CONTENT_FILE: &str = "godot/data/content.bin";
