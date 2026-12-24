//! How alarmed a man of a mission's group gets (`alert`): what he hears while he is not fighting, and from how far. First values
//! of the right size, chosen or read from the game's sounds; play sets them.

use super::limits::Metres;
use super::{Deserialize, Serialize};

/// How far each sound carries to a man who is not fighting. One table for every kind of man and every difficulty: what a player
/// learns by ear must not change under him.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HearingTuning {
    /// More than the reach of a gun's stock (1.7 m), less than two men keep between them: a man can be taken by hand, but not the
    /// one whose mate walks beside him.
    pub(crate) crouched_step_m: Metres,
    pub(crate) use_m: Metres,
    /// The game plays a step a tenth as loud here.
    pub(crate) step_m: Metres,
    /// The game's own sound of a reload ends here.
    pub(crate) handling_m: Metres,
    pub(crate) stock_blow_m: Metres,
    /// The game's own sound of a step ends here: he hears a run from as far as a player would.
    pub(crate) run_m: Metres,
    pub(crate) trap_snap_m: Metres,
    /// Of the guns with a silencer built in, from the gun.
    pub(crate) silenced_shot_m: Metres,
    /// Of the two air guns, where the game's own sounds of them end.
    pub(crate) helsing_shot_m: Metres,
    pub(crate) tikhar_shot_m: Metres,
    /// From where the bullet strikes.
    pub(crate) bullet_strike_m: Metres,
    /// The game plays a dying man's cry a tenth as loud here.
    pub(crate) cry_m: Metres,
    /// A gun with no silencer, or a blast, is near within this. Farther off it is only far away...
    pub(crate) near_bang_m: Metres,
    /// ...unless its bullet passes the man within this.
    pub(crate) passing_shot_m: Metres,
}

impl Default for HearingTuning {
    fn default() -> Self {
        Self {
            crouched_step_m: Metres::of(3.0),
            use_m: Metres::of(5.0),
            step_m: Metres::of(9.0),
            handling_m: Metres::of(9.0),
            stock_blow_m: Metres::of(4.0),
            run_m: Metres::of(17.0),
            trap_snap_m: Metres::of(10.0),
            silenced_shot_m: Metres::of(20.0),
            helsing_shot_m: Metres::of(12.0),
            tikhar_shot_m: Metres::of(18.0),
            bullet_strike_m: Metres::of(10.0),
            cry_m: Metres::of(8.0),
            near_bang_m: Metres::of(60.0),
            passing_shot_m: Metres::of(10.0),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AlertTuning {
    pub(crate) hears: HearingTuning,
}
