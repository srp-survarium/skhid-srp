//! A motion of two with a player waits until he has turned where he was told to look: his own game turns him, which
//! takes a moment, and the character's place is by the way the player heads. It does not wait for ever: a player whose
//! game does not turn him is met as he stands.

use std::time::Duration;

use mission_rule::Gaze;

/// A player's turn is waited for so long at the most. Half a circle takes his game a little over a second.
pub const TURN_AT_MOST: Duration = Duration::from_millis(2_000);
/// He has turned once he heads this near to where he was told to look, parts of the circle: seven degrees.
const NEAR_TURNS: f32 = 0.02;

/// Whether the motion may be begun: `told` is where the player was last told to look, none if he was told to stand or
/// walk, `yaw_turns` the way he heads, `waited` how long the motion has waited for him.
pub fn may_begin(told: Option<Gaze>, yaw_turns: f32, waited: Duration) -> bool {
    waited >= TURN_AT_MOST || told.is_none_or(|gaze| gaze.is_headed(yaw_turns, NEAR_TURNS))
}

/// Whether a teleport of the man at `moved` ends the motion of two between those at `two`. One that no tick has taken on
/// yet was asked for in the same round as the teleport: it is begun from where that sets its two down.
pub fn cut_by_a_move(taken_on: bool, moved: usize, two: [Option<usize>; 2]) -> bool {
    taken_on && two.contains(&Some(moved))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_for_the_turn_and_no_longer_than_its_limit() {
        let gaze = Some(Gaze::toward(0.5, 0.0));
        for tick_ms in [20, 25, 50] {
            let tick = Duration::from_millis(tick_ms);
            let never = (0..).map(|n| tick * n).find(|&waited| may_begin(gaze, 0.36, waited));
            assert_eq!(never, Some(TURN_AT_MOST), "{tick_ms}");
        }
        assert!(may_begin(gaze, 0.49, Duration::ZERO), "he has turned");
        assert!(may_begin(gaze, -0.5, Duration::ZERO), "the other way round the circle is the same heading");
        assert!(may_begin(None, 0.36, Duration::ZERO), "he was told no look");
    }

    #[test]
    fn a_teleport_ends_an_older_motion_of_either_of_its_two() {
        let two = [Some(0), Some(3)];
        assert!(cut_by_a_move(true, 0, two) && cut_by_a_move(true, 3, two));
        assert!(!cut_by_a_move(true, 1, two), "another man");
        assert!(!cut_by_a_move(false, 3, two), "asked for in the teleport's own round");
    }
}
