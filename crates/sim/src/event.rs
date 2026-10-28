//! What happened during a day. Events are for the UI, logs and the AI; they never feed back into the state.

use crate::command::Command;
use crate::ids::{CountyId, NationId, ProvinceId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A command that passed when it was given failed when its day ran, after earlier commands changed things.
    CommandRejected { issuer: NationId, command: Command, reason: String },
    /// A county changed hands.
    CountyTaken { county: CountyId, from: Option<NationId>, to: NationId },
    /// A holder rearranged its provinces: a county moved (from a province that may now be gone), or a province was
    /// made, renamed or given a new capital.
    ProvincesChanged { nation: NationId, county: Option<CountyId>, from: Option<ProvinceId>, province: ProvinceId },
}
