//! How fast a lexeme's clips play: a number, or a change from one to another.

use engine_math::GameTime;

use crate::blend::{Change, Gone, between};
use crate::lexeme::Lexeme;
use crate::{exact, kept_within};

/// A speed that does not change: since when, and how far into its interval the lexeme was then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steady {
    pub speed: f32,
    pub since: GameTime,
    pub at: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind<S> {
    Steady(Steady),
    Changing(Change<S>),
}

/// A speed in a tree.
pub trait Speed: Copy + PartialEq {
    fn kind(self) -> Kind<Self>;
    /// A change goes on from another speed.
    fn set_from(self, from: Self);
    /// A steady speed counts from this moment on, with the lexeme this far into its interval.
    fn count_from(self, since: GameTime, at: f32);
}

/// Where a lexeme was before, for the changes that are over since.
#[derive(Clone, Copy, Debug)]
pub struct Before {
    pub time: GameTime,
    pub seconds: f32,
    /// How long its interval is.
    pub length: f32,
}

struct Measured<S> {
    speed: f32,
    rest: Option<S>,
    /// How many changes were asked on the way.
    changes: u32,
}

/// The speed at a moment. With `before` the changes inside it that are over are taken out.
fn measure<S: Speed>(speed: S, now: GameTime, before: Option<Before>) -> Measured<S> {
    let change = match speed.kind() {
        Kind::Steady(steady) => return Measured { speed: steady.speed, rest: None, changes: 0 },
        Kind::Changing(change) => change,
    };
    let inner = |speed| measure(speed, now, before);
    let (ends_at, changes) = match change.gone(now) {
        Gone::All => {
            let to = inner(change.to);
            (to.speed, 1 + to.changes)
        }
        Gone::Part(part) => {
            let from = inner(change.from);
            if let Some(rest) = from.rest {
                speed.set_from(rest);
            }
            let to = inner(change.to);
            let changes = 1 + from.changes + to.changes;
            if from.rest.is_none() || from.speed != to.speed {
                return Measured { speed: between(from.speed, to.speed, part), rest: to.rest, changes };
            }
            (to.speed, changes)
        }
    };
    let rest = before.map(|before| {
        let ended = GameTime(change.ends().0.min(now.0));
        let since = if ended.0 >= before.time.0 { ended.elapsed(before.time) as f32 } else { 0.0 };
        change.to.count_from(ended, kept_within(since * 0.001 * ends_at + before.seconds, before.length));
        change.to
    });
    Measured { speed: ends_at, rest, changes }
}

/// The speed at a moment; the tree stays as it is.
pub fn at<S: Speed>(speed: S, now: GameTime) -> f32 {
    measure(speed, now, None).speed
}

/// The same, and how many changes it was asked of on the way (0x3B1450 for one who only looks at a tree).
pub fn seen<S: Speed>(speed: S, now: GameTime) -> (f32, u32) {
    let measured = measure(speed, now, None);
    (measured.speed, measured.changes)
}

/// The speed of a lexeme at a moment, one without any. The changes that are over by then are taken out of the tree, and
/// so is a speed of one that is left of them (0x3B1450, 0x3B1300).
pub fn settled<L: Lexeme>(lexeme: L, now: GameTime, before: Before) -> f32 {
    let Some(speed) = lexeme.speed() else { return 1.0 };
    let measured = measure(speed, now, Some(before));
    if let Some(rest) = measured.rest {
        if measured.speed == 1.0 {
            lexeme.drop_speed();
        } else {
            lexeme.set_speed(rest);
        }
    }
    measured.speed
}

/// How fast a lexeme plays beside the match's time: one that is driven goes with its driver (0x3A15D0).
pub fn of<L: Lexeme>(lexeme: L, now: GameTime) -> f32 {
    match lexeme.driver() {
        Some(driver) => of(driver, now) * (lexeme.playing().length / driver.playing().length),
        None => lexeme.speed().map_or(1.0, |speed| at(speed, now)),
    }
}

/// How far into its interval a lexeme gets that goes on at `speed` from `from`, where it was `before` seconds in
/// (0x39FD00).
pub fn gone_on(before: f32, from: GameTime, to: GameTime, speed: f32) -> f32 {
    (exact(to.elapsed(from)) * f64::from(speed)) as f32 * 0.001 + before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_playback_uses_elapsed_time_across_frame_rates_and_clock_wrap() {
        let since = GameTime(u32::MAX - 75);
        let sample = |ms| gone_on(0.125, since, since.after(ms), 1.5);
        for hz in [20, 40, 50, 60, 120, 144, 240] {
            let mut previous = sample(0);
            for frame in 1..=hz {
                let ms = frame * 1000 / hz;
                let next = sample(ms);
                assert!(next > previous);
                assert!((next - (0.125 + ms as f32 * 0.0015)).abs() < 0.000001);
                previous = next;
            }
            assert!((previous - 1.625).abs() < 0.000001);
        }
    }
}
