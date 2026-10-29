//! Dense ids: an index into a content or state vector. Content keeps its entities sorted by their string ids, so an
//! entity's index is the same wherever the same content is loaded, and a save made with that content refers to the
//! same things.

use serde::{Deserialize, Serialize};

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub struct $name(pub u32);

        impl $name {
            pub fn new(index: usize) -> Self {
                Self(u32::try_from(index).expect(concat!(stringify!($name), " out of range")))
            }

            pub fn index(self) -> usize {
                self.0 as usize
            }

            /// Every id below `count`, in order.
            pub fn all(count: usize) -> impl Iterator<Item = Self> {
                (0..count).map(Self::new)
            }
        }
    )*};
}

ids! {
    NationId;
    /// The provinces of 1483 first, in content order; provinces made in the game follow, and their ids never return.
    ProvinceId;
    CountyId;
    TownId;
    LandmarkId;
    ResourceId;
    BuildingId;
    UnitId;
    /// An army's number, given in order as armies are raised and never reused.
    ArmyId;
    /// A war's number, given in order as wars are declared and never reused.
    WarId;
}
