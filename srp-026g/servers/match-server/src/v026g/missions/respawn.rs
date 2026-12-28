//! How soon a dead player of a mission comes back: his level says it.
//!
//! The games reckon it themselves, at the death: the seconds of the match's mode, times one and the sum of the respawn modifiers of
//! the kit he had and of what he carried in it (the respawn rule 0x316AA0, `docs/notes/battery_respawn.md`). The mode's
//! seconds are the same for every match of it, and a player's kits are written for each match. So the level's time is a modifier
//! of each of his kits. What he carries shortens the time as it does in the mode's other matches, by a part of the mode's seconds.

#![forbid(unsafe_code)]

use mission::Seconds;
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::skills::RESPAWN_TIME;

/// Lets this player come back after the level's time in a mode that has this one, in seconds.
pub(crate) fn comes_back_after(profile: &mut MatchProfile, level: Seconds, mode: u32) {
    // A part of nothing is nothing: such a mode has everybody back at once.
    if mode == 0 {
        return;
    }
    let modifier = level.0 / f64::from(mode) - 1.0;
    for kit in &mut profile.kits {
        kit.modifiers[RESPAWN_TIME] += modifier as f32;
    }
}

#[cfg(test)]
mod tests {
    use survarium::v026g::skills::MODIFIER_NAMES;

    use super::*;
    use crate::v026g::tests::{MAP_TDM, setup};

    /// As the games reckon it.
    fn seconds(profile: &MatchProfile, kit: usize, carries: f32, mode: u32) -> f32 {
        mode as f32 * (1.0 + profile.kits[kit].modifiers[RESPAWN_TIME] + carries).max(0.0)
    }

    #[test]
    fn a_player_comes_back_after_his_levels_time_in_every_kit() {
        assert_eq!(MODIFIER_NAMES[RESPAWN_TIME], "respawn_time");
        for (level, mode) in [(12.0, 8), (10.0, 10), (15.0, 8), (3.0, 10)] {
            let mut profile = setup(1, MAP_TDM).players.remove(0).profile;
            let kits = profile.kits.len();
            comes_back_after(&mut profile, Seconds(level), mode);
            for kit in 0..kits {
                let time = seconds(&profile, kit, 0.0, mode);
                assert!((time - level as f32).abs() < 0.001, "{level} s of {mode} s, kit {kit}: {time}");
            }
            // The radio takes a fifth of the mode's time.
            let with_a_radio = seconds(&profile, 0, -0.2, mode);
            assert!((with_a_radio - (level as f32 - 0.2 * mode as f32)).abs() < 0.001, "{with_a_radio}");
        }
    }

    #[test]
    fn a_mode_without_a_time_is_left_alone() {
        let mut profile = setup(1, MAP_TDM).players.remove(0).profile;
        let before = profile.kits.clone();
        comes_back_after(&mut profile, Seconds(12.0), 0);
        assert_eq!(profile.kits, before);
    }
}
