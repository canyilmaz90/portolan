//! Saves and replays. A save is the state and the day's orders not yet carried out; a replay is the seed and every
//! command given since the start. Each names the content it was made with (by its hash) and loads only with it.
//!
//! A file is a magic tag, the format and the content hash (little-endian), then the body in postcard.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::command::Queued;
use crate::state::State;

const SAVE_MAGIC: &[u8; 4] = b"PSAV";
const REPLAY_MAGIC: &[u8; 4] = b"PRPL";
/// 1: step 3's state (nations, provinces, counties). 2: the field, wars, claims. 3: what each nation knows.
pub const FORMAT: u32 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Save {
    pub state: State,
    /// Orders given on the save's day, carried out when it runs.
    pub pending: Vec<Queued>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub seed: u64,
    /// Days run since the start.
    pub days: u32,
    /// Every command that reached the sim, in order.
    pub log: Vec<Queued>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SaveError {
    NotThisKind,
    Format(u32),
    OtherContent,
    Corrupt(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::NotThisKind => write!(f, "not a save of this kind"),
            SaveError::Format(format) => write!(f, "a save of format {format}, which this version can't read"),
            SaveError::OtherContent => write!(f, "made with different game content"),
            SaveError::Corrupt(why) => write!(f, "damaged: {why}"),
        }
    }
}

impl std::error::Error for SaveError {}

pub fn write_save(content_hash: u64, save: &Save) -> Vec<u8> {
    write(SAVE_MAGIC, content_hash, save)
}

pub fn read_save(content_hash: u64, bytes: &[u8]) -> Result<Save, SaveError> {
    read(SAVE_MAGIC, content_hash, bytes)
}

pub fn write_replay(content_hash: u64, replay: &Replay) -> Vec<u8> {
    write(REPLAY_MAGIC, content_hash, replay)
}

pub fn read_replay(content_hash: u64, bytes: &[u8]) -> Result<Replay, SaveError> {
    read(REPLAY_MAGIC, content_hash, bytes)
}

fn write<T: Serialize>(magic: &[u8; 4], content_hash: u64, body: &T) -> Vec<u8> {
    let mut out = magic.to_vec();
    out.extend(FORMAT.to_le_bytes());
    out.extend(content_hash.to_le_bytes());
    postcard::to_extend(body, out).expect("saves always serialize")
}

fn read<T: DeserializeOwned>(magic: &[u8; 4], content_hash: u64, bytes: &[u8]) -> Result<T, SaveError> {
    let rest = bytes.strip_prefix(magic).ok_or(SaveError::NotThisKind)?;
    let (format, rest) = rest.split_first_chunk::<4>().ok_or(SaveError::NotThisKind)?;
    let format = u32::from_le_bytes(*format);
    if format != FORMAT {
        return Err(SaveError::Format(format));
    }
    let (hash, body) = rest.split_first_chunk::<8>().ok_or(SaveError::NotThisKind)?;
    if u64::from_le_bytes(*hash) != content_hash {
        return Err(SaveError::OtherContent);
    }
    postcard::from_bytes(body).map_err(|e| SaveError::Corrupt(e.to_string()))
}
