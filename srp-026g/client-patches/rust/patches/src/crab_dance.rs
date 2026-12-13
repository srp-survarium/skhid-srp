//! Five More Minutes. Every third confirmed local headshot kill in one
//! life starts the animation. The renderer samples the HUD's clock.
#![forbid(unsafe_code)]

use crate::vostok::world_event::{Life, LocalLine};
use crate::vostok::{Lock, Thread, files};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Millis(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Count {
    Zero,
    One,
    Two,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Motion {
    Still,
    Playing(Millis),
}

// The next group of three can start while the previous dance is playing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dance {
    Idle,
    Live { life: Life, count: Count, motion: Motion },
}

enum Event {
    Reset,
    Headshot(Life, Millis),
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
            (_, Event::Reset) => (Self::Idle, Rest),
            (Self::Live { life, count, motion }, Event::Headshot(current, now)) if current == life => {
                let (count, motion) = match count {
                    Count::Zero => (Count::One, motion),
                    Count::One => (Count::Two, motion),
                    Count::Two => (Count::Zero, Motion::Playing(now)),
                };
                (Self::Live { life, count, motion }, Rest)
            }
            (_, Event::Headshot(life, _)) => {
                (Self::Live { life, count: Count::One, motion: Motion::Still }, Rest)
            }
            (Self::Live { life, count, motion: Motion::Playing(start) }, Event::Draw(now)) => {
                let elapsed = now.0.wrapping_sub(start.0);
                if elapsed >= 2084 {
                    return (Self::Live { life, count, motion: Motion::Still }, Rest);
                }
                let frame = (elapsed * 12 / 1000) as usize;
                (self, if frame < 20 { SWING[frame % 10] } else { SETTLE[frame - 20] })
            }
            (_, Event::Draw(_)) => (self, Rest),
        }
    }
}

static DANCE: Lock<Dance> = Lock::new(Dance::Idle);

pub(crate) fn reset(thread: &Thread) {
    DANCE.with(thread, |state| *state = state.step(Event::Reset).0);
}

pub(crate) fn on_line(thread: &Thread, line: LocalLine) {
    match line {
        LocalLine::Death => reset(thread),
        LocalLine::Headshot(life) => DANCE.with(thread, |state| {
            *state = state.step(Event::Headshot(life, Millis(files::tick_count()))).0;
        }),
    }
}

pub(crate) fn draw(thread: &Thread) -> Pose {
    DANCE.with(thread, |state| {
        let Dance::Live { motion: Motion::Playing(_), .. } = state else {
            return Pose::Rest;
        };
        let (next, pose) = state.step(Event::Draw(Millis(files::tick_count())));
        *state = next;
        pose
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(dance: Dance, spawned: u32, now: u32) -> Dance {
        dance.step(Event::Headshot(Life::spawned_at(spawned), Millis(now))).0
    }

    fn three(now: u32) -> Dance {
        head(head(head(Dance::Idle, 1, 0), 1, 1), 1, now)
    }

    #[test]
    fn two_swings_then_rest_across_clock_wrap() {
        let start = u32::MAX - 101;
        let dance = three(start);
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
        assert_eq!(draw(2084).1, Pose::Rest);
        assert_eq!(draw(2500).1.channels(), [0.0; 4]);
    }

    #[test]
    fn every_third_headshot_in_a_life() {
        let mut dance = Dance::Idle;
        for n in 1..=9 {
            let time = n * 3000;
            dance = head(dance, 77, time);
            let expected = if n % 3 == 0 { Pose::FarRight } else { Pose::Rest };
            assert_eq!(dance.step(Event::Draw(Millis(time + 200))).1, expected);
            dance = dance.step(Event::Draw(Millis(time + 2084))).0;
        }
    }

    #[test]
    fn preserve_progress_when_a_dance_finishes_or_restarts() {
        let four = head(three(100), 1, 500);
        assert_eq!(four.step(Event::Draw(Millis(700))).1, Pose::FarLeft);
        let five = head(four, 1, 600);
        assert_eq!(head(five, 1, 700).step(Event::Draw(Millis(900))).1, Pose::FarRight);
        let rested = five.step(Event::Draw(Millis(2500))).0;
        assert_eq!(head(rested, 1, 3000).step(Event::Draw(Millis(3200))).1, Pose::FarRight);
    }

    #[test]
    fn death_match_start_or_changed_spawn_discards_progress_and_motion() {
        let five = head(head(three(100), 1, 110), 1, 120);
        let reset = five.step(Event::Reset).0;
        assert_eq!(reset, Dance::Idle);
        assert_eq!(head(reset, 1, 130).step(Event::Draw(Millis(330))).1, Pose::Rest);
        assert_eq!(head(five, 2, 130), head(Dance::Idle, 2, 130));
    }
}
