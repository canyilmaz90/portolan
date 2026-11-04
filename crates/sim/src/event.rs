//! What happened during a day. Events are for the UI, logs and the AI; they never feed back into the state.

use crate::command::Command;
use crate::ids::{ArmyId, BuildingId, CountyId, NationId, ProvinceId, UnitId, WarId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A command that passed when it was given failed when its day ran, after earlier commands changed things.
    CommandRejected {
        issuer: NationId,
        command: Command,
        reason: String,
    },
    /// A county changed hands.
    CountyTaken {
        county: CountyId,
        from: Option<NationId>,
        to: NationId,
    },
    /// A holder rearranged its provinces: a county moved (from a province that may now be gone), or a province was
    /// made, renamed or given a new capital.
    ProvincesChanged {
        nation: NationId,
        county: Option<CountyId>,
        from: Option<ProvinceId>,
        province: ProvinceId,
    },
    /// A siege ended: the county is occupied, or back in its holder's hands (`occupier` is `None`).
    CountyControlChanged {
        county: CountyId,
        holder: NationId,
        occupier: Option<NationId>,
    },
    WarDeclared {
        war: WarId,
        attacker: NationId,
        defender: NationId,
    },
    /// A war ended, with `counties` changing hands and perhaps a leader made the other's subject.
    PeaceMade {
        war: WarId,
        attacker: NationId,
        defender: NationId,
        counties: u32,
        subject: Option<NationId>,
    },
    /// A battle ended with one side broken; the leaders are those of the first army on each side.
    BattleFought {
        county: CountyId,
        winner: NationId,
        loser: NationId,
        winner_losses: i64,
        loser_losses: i64,
    },
    /// A beaten army had nowhere to fall back to.
    ArmyDestroyed {
        army: ArmyId,
        owner: NationId,
        county: CountyId,
    },
    /// A fabricated claim is ready.
    ClaimMade {
        nation: NationId,
        county: CountyId,
    },
    /// Regiments finished their training.
    Trained {
        nation: NationId,
        county: CountyId,
        unit: UnitId,
        count: u32,
    },
    /// A building was finished.
    BuildingDone {
        nation: NationId,
        county: CountyId,
        building: BuildingId,
    },
    /// `host` lets `guest`'s armies cross its realm.
    AccessGranted {
        host: NationId,
        guest: NationId,
    },
    /// That access ended: cancelled by either, or by war between them.
    AccessEnded {
        host: NationId,
        guest: NationId,
    },
    AllianceMade {
        a: NationId,
        b: NationId,
    },
    AllianceBroken {
        a: NationId,
        b: NationId,
    },
    /// A nation lost its last county.
    NationFell {
        nation: NationId,
    },
}
