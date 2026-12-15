//! The damage zones (`hazards`): how far a bot keeps from one, and the drift scale used to price band stands.

use super::limits::Metres;
use super::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HazardTuning {
    /// Metres kept from a damage zone: routes keep off this band except for the last leg to a stand
    /// on it (or the first from a start on it), priced by [`Self::band_drift_m`].
    pub(crate) margin_m: Metres,
    /// The motor's lateral error from its route, metres (the scale of a half-normal drift): a body walking on a floor
    /// of the margin's band is inside the zone for the share `E[drift] / band width` of the time, `E = drift *
    /// sqrt(2/pi)`; the band floors cost that share of the zone's hit (`HurtTest::of`).
    pub(crate) band_drift_m: Metres,
}

impl Default for HazardTuning {
    fn default() -> Self {
        Self {
            margin_m: Metres::of(1.0),
            band_drift_m: Metres::of(0.283),
        }
    }
}
