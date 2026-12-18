//! Research's team plays (`plays/capture.rs`): the switches of what its cover does. The numbers are the play's own.

use super::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ResearchTuning {
    /// A cover watches the way an enemy comes (`capture::watch_point`). Off: the station its mate is by.
    pub(crate) cover_look: bool,
    /// A cover stands where it sees a way the enemy comes in by (`plays/cover_spot.rs`). Off: on a watch spot of the map's that
    /// sees the station.
    pub(crate) cover_spot: bool,
}

impl Default for ResearchTuning {
    fn default() -> Self {
        Self { cover_look: true, cover_spot: true }
    }
}
