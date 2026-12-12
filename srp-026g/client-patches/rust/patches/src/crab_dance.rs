//! Five More Minutes. Only the local player's confirmed feed line starts
//! the illustration. The render thread samples the same clock as the HUD.
#![forbid(unsafe_code)]

use crate::vostok::{Lock, Thread, files};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Millis(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dance {
    Still,
    Playing(Millis),
}

enum Event {
    Reset,
    LocalKill(Millis),
    Draw(Millis),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pose {
    Rest,
    FarLeft,
    Left,
    Right,
    FarRight,
}

impl Pose {
    /// The two otherwise unused bake flags of an unbaked surface carry
    /// the tile's centre. Only the tagged material interprets fractions.
    pub(crate) fn channels(self) -> [f32; 4] {
        let (x, y) = match self {
            Pose::Rest => (0.0, 0.0),
            Pose::FarLeft => (0.25, 0.25),
            Pose::Left => (0.75, 0.25),
            Pose::Right => (0.25, 0.75),
            Pose::FarRight => (0.75, 0.75),
        };
        [x, y, 0.0, 0.0]
    }
}

impl Dance {
    fn step(self, event: Event) -> (Self, Pose) {
        use Pose::{FarLeft, FarRight, Left, Rest, Right};
        // Two full swings followed by a smaller one. The centre frame
        // samples the untouched diffuse, even in the middle of a swing.
        const SWING: [Pose; 10] = [Rest, Right, FarRight, FarRight, Right, Rest, Left, FarLeft, FarLeft, Left];
        const SETTLE: [Pose; 5] = [Rest, Right, Right, Left, Left];
        match (self, event) {
            (_, Event::Reset) | (Self::Still, Event::Draw(_)) => (Self::Still, Rest),
            (_, Event::LocalKill(start)) => (Self::Playing(start), Rest),
            (Self::Playing(start), Event::Draw(now)) => {
                let elapsed = now.0.wrapping_sub(start.0);
                if elapsed >= 2084 {
                    return (Self::Still, Rest);
                }
                let frame = (elapsed * 12 / 1000) as usize;
                (self, if frame < 20 { SWING[frame % 10] } else { SETTLE[frame - 20] })
            }
        }
    }
}

static DANCE: Lock<Dance> = Lock::new(Dance::Still);

pub(crate) fn reset(thread: &Thread) {
    DANCE.with(thread, |state| *state = state.step(Event::Reset).0);
}

pub(crate) fn local_kill(thread: &Thread) {
    DANCE.with(thread, |state| *state = state.step(Event::LocalKill(Millis(files::tick_count()))).0);
}

pub(crate) fn draw(thread: &Thread) -> Pose {
    DANCE.with(thread, |state| {
        if *state == Dance::Still {
            return Pose::Rest;
        }
        let (next, pose) = state.step(Event::Draw(Millis(files::tick_count())));
        *state = next;
        pose
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_swings_then_rest_across_clock_wrap() {
        let start = u32::MAX - 101;
        let (dance, _) = Dance::Still.step(Event::LocalKill(Millis(start)));
        let draw = |dt| dance.step(Event::Draw(Millis(start.wrapping_add(dt))));
        for offset in [0, 834] {
            assert_eq!(draw(offset + 180).1, Pose::FarRight);
            assert_eq!(draw(offset + 600).1, Pose::FarLeft);
        }
        for ms in 0..2084 {
            assert!(draw(ms).1.channels().iter().all(|&v| (0.0..1.0).contains(&v)));
        }
        assert_eq!(draw(1850).1, Pose::Right);
        assert_eq!(draw(2010).1, Pose::Left);
        assert_eq!(draw(2084), (Dance::Still, Pose::Rest));
        assert_eq!(draw(2500).1.channels(), [0.0; 4]);
    }

    #[test]
    fn a_second_kill_restarts_and_the_next_match_resets() {
        let (dance, _) = Dance::Still.step(Event::LocalKill(Millis(12)));
        let (again, _) = dance.step(Event::LocalKill(Millis(2012)));
        assert_eq!(again.step(Event::Draw(Millis(2220))).1, Pose::FarRight);
        assert_eq!(again.step(Event::Reset).0.step(Event::Draw(Millis(2220))), (Dance::Still, Pose::Rest));
    }
}
