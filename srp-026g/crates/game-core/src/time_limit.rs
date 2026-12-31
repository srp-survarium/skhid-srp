//! When a match begins, and when its time is up (0.26g `timelimit_rule_core`, 0x317EE0 to 0x318397): it waits for enough of
//! its players, counts down, and is played for so long.

use engine_math::{GameTime, floor};

/// The numbers are the game's own, in a world too. Any other is a match that is not on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Phase {
    Waiting = 1,
    Countdown = 2,
    Playing = 3,
}

impl Phase {
    pub fn of(number: u32) -> Option<Phase> {
        [Phase::Waiting, Phase::Countdown, Phase::Playing].into_iter().find(|&phase| phase as u32 == number)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begins {
    Countdown,
    /// From when the countdown was to end, not from the step that saw it.
    Play { start: GameTime },
}

/// How long each phase lasts, ms, and who has to be there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub wait: u32,
    pub countdown: u32,
    pub play: u32,
    /// The places the match's options have.
    pub places: u8,
    /// The part of them that is enough.
    pub share: f32,
}

impl Limits {
    fn are_enough(&self, entered: u32) -> bool {
        entered != 0 && entered.count_ones() >= floor(f32::from(self.places) * self.share) as u32
    }

    /// What begins at this step. `entered` has a bit of each place in the match.
    pub fn next(&self, phase: Phase, since: GameTime, entered: u32, now: GameTime) -> Option<Begins> {
        match phase {
            Phase::Waiting => self.are_enough(entered).then_some(Begins::Countdown),
            Phase::Countdown => {
                let start = since.after(self.countdown);
                (start.0 <= now.0).then_some(Begins::Play { start })
            }
            Phase::Playing => None,
        }
    }

    /// Whether the match ends: it was played, or waited, for long enough.
    pub fn is_over(&self, phase: Phase, since: GameTime, now: GameTime) -> bool {
        match phase {
            Phase::Waiting => now.elapsed(since) >= self.wait,
            Phase::Countdown => false,
            Phase::Playing => now.elapsed(since) >= self.play,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits { wait: 60_000, countdown: 20_000, play: 900_000, places: 20, share: 0.8 };

    #[test]
    fn a_match_goes_through_its_phases() {
        let at = GameTime;
        assert_eq!(LIMITS.next(Phase::Waiting, at(0), (1 << 15) - 1, at(500)), None, "15 of 16");
        assert_eq!(LIMITS.next(Phase::Waiting, at(0), 0xFFFF, at(500)), Some(Begins::Countdown));
        assert_eq!(LIMITS.next(Phase::Countdown, at(500), 0, at(20_499)), None);
        assert_eq!(LIMITS.next(Phase::Countdown, at(500), 0, at(20_520)), Some(Begins::Play { start: at(20_500) }));
        assert_eq!(LIMITS.next(Phase::Playing, at(20_500), 0xFFFF, at(u32::MAX)), None);
    }

    #[test]
    fn nobody_is_never_enough() {
        let nobody_needed = Limits { places: 1, ..LIMITS };
        assert_eq!(nobody_needed.next(Phase::Waiting, GameTime(0), 0, GameTime(50)), None);
        assert!(nobody_needed.next(Phase::Waiting, GameTime(0), 1, GameTime(50)).is_some());
    }

    #[test]
    fn the_time_is_up() {
        assert!(!LIMITS.is_over(Phase::Playing, GameTime(500), GameTime(900_499)));
        assert!(LIMITS.is_over(Phase::Playing, GameTime(500), GameTime(900_500)));
        assert!(LIMITS.is_over(Phase::Waiting, GameTime(u32::MAX), GameTime(59_999)));
        assert!(!LIMITS.is_over(Phase::Countdown, GameTime(0), GameTime(u32::MAX)));
    }
}
