//! When a man who goes with the players uses his gun: while they fight ([`SquadFight`]). He goes by no alarm of his own.

use std::time::Duration;

use super::Time;

/// The players' fight. It begins with a shot of theirs, a grenade that they throw or a bullet that hits one of them, never with a quiet
/// kill.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SquadFight {
    /// None: they do not fight.
    last_shot: Option<Time>,
}

impl SquadFight {
    pub(crate) fn goes_on(&self) -> bool {
        self.last_shot.is_some()
    }

    /// `shots`: what of that has happened lately, up to `now`. It is over when nobody has fired for `lasts` and no enemy is after them
    /// (`hunted`).
    pub(crate) fn step(&mut self, now: Time, shots: impl IntoIterator<Item = Time>, hunted: bool, lasts: Duration) {
        let is_recent = |shot: &Time| now < shot.after(lasts);
        let kept = self.last_shot.filter(|shot| hunted || is_recent(shot));
        self.last_shot = shots.into_iter().filter(is_recent).chain(kept).max();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each row is a second, whether somebody fired then, whether they are hunted, and whether they fight.
    #[test]
    fn the_players_fight_from_the_first_shot_until_nobody_fires_or_hunts_them() {
        let stories: [&[(u32, bool, bool, bool)]; 3] = [
            &[(1, false, false, false), (2, true, false, true), (11, false, false, true), (12, false, false, false)],
            &[(2, true, false, true), (8, true, false, true), (17, false, false, true), (18, false, false, false)],
            // An enemy who searches before anybody has fired is no fight yet.
            &[(1, false, true, false), (2, true, true, true), (40, false, true, true), (41, false, false, false), (42, false, true, false)],
        ];
        for story in stories {
            let mut fight = SquadFight::default();
            let mut shots = Vec::new();
            for &(s, fires, hunted, fights) in story {
                let now = Time::of_clock(s * 1_000);
                shots.extend(fires.then_some(now));
                fight.step(now, shots.iter().copied(), hunted, Duration::from_secs(10));
                assert_eq!(fight.goes_on(), fights, "at {s} s of {story:?}");
            }
        }
    }
}
