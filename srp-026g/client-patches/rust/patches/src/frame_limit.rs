//! Patch 255: the Graphics tab's frame rate limit with DirectX 11
//! (docs/notes/dxvk-option.md, "Frame rate limit"). DXVK limits its own
//! Presents (`dxvk.maxFrameRate`, patch 83); without it, right before each
//! Present of the game's swap chain (`render_output.present`, the render on
//! the window's thread), this waits until the frame is due on the limit's
//! schedule: one period after the last frame's due moment, so the frames
//! keep the rate exactly; a frame that is late (vsync, a slow frame) is
//! presented at once, and one more than a period late starts the schedule
//! again from itself. The logic thread runs at most a frame ahead of the
//! render, as with vsync; the match's simulation and its clock are its own.

#![forbid(unsafe_code)]

use crate::hud_options::{FrameLimit, own_frame_limit};
use crate::vostok::clock::{SleepKind, Sleeper, counter, divide, frequency};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::{Context, Flow, GameCell, NoExit, Thread};

/// Where the Presents are on the limit's schedule, in the performance
/// counter's ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pacing {
    /// No limit.
    Free,
    /// The next Present is due at `due`, `period` after the last one's.
    Paced { due: u64, period: u64 },
}

/// The Present at `now` with `period` the limit's (None: no limit): the
/// schedule after it, and the moment to wait for first, if any.
pub fn step(pacing: Pacing, period: Option<u64>, now: u64) -> (Pacing, Option<u64>) {
    match (pacing, period) {
        (_, None) => (Pacing::Free, None),
        (Pacing::Paced { due, period: last }, Some(period)) if last == period => {
            if now < due {
                (Pacing::Paced { due: due + period, period }, Some(due))
            } else if now - due < period {
                (Pacing::Paced { due: due + period, period }, None)
            } else {
                (Pacing::Paced { due: now + period, period }, None)
            }
        }
        (_, Some(period)) => (Pacing::Paced { due: now + period, period }, None),
    }
}

#[derive(Clone, Copy)]
struct Limiter {
    pacing: Pacing,
    sleeper: Sleeper,
    /// The limit the log last said.
    told: FrameLimit,
}

/// The ticks the limiter has waited in all (patch 285's readout tells its
/// wait from the render thread's work by it).
static WAITED: GameCell<u64> = GameCell::new(0);

/// The performance counter's ticks the limit has held the Presents back, in
/// all, on the render thread.
pub fn waited(thread: &Thread) -> u64 {
    WAITED.get(thread)
}

static LIMITER: GameCell<Limiter> =
    GameCell::new(Limiter { pacing: Pacing::Free, sleeper: Sleeper::UNMADE, told: FrameLimit::Off });

pub fn on_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let mut limiter = LIMITER.get(thread);
    let limit = own_frame_limit(thread);
    if limit == FrameLimit::Off && limiter.told == FrameLimit::Off {
        return Flow::Continue;
    }
    let ticks = frequency(thread);
    let period = limit.per_second().map(|fps| divide(ticks, u64::from(fps))).filter(|&p| p > 0);
    if limit != limiter.told {
        limiter.told = limit;
        match limit.per_second() {
            Some(fps) => {
                let how = match limiter.sleeper.make(thread) {
                    SleepKind::Timer => "a high-resolution timer",
                    SleepKind::Coarse => "Sleep at 1 ms",
                };
                line(&[Text("frame limit: "), Dec(fps), Text(" a second before each Present ("), Text(how), Text(")")]);
            }
            None => line(&[Text("frame limit: off")]),
        }
    }
    let (pacing, wait) = step(limiter.pacing, period, counter(thread));
    limiter.pacing = pacing;
    LIMITER.set(thread, limiter);
    if let Some(due) = wait {
        let before = counter(thread);
        limiter.sleeper.sleep_until(thread, due, ticks);
        WAITED.set(thread, WAITED.get(thread).wrapping_add(counter(thread).saturating_sub(before)));
        LIMITER.update(thread, |l| Limiter { sleeper: limiter.sleeper, ..l });
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: u64 = 1000;

    #[test]
    fn waits_for_the_schedule() {
        let (pacing, wait) = step(Pacing::Free, Some(P), 5000);
        assert_eq!((pacing, wait), (Pacing::Paced { due: 6000, period: P }, None));
        // a fast frame waits for its due moment, the next is due a period after it
        let (pacing, wait) = step(pacing, Some(P), 5300);
        assert_eq!((pacing, wait), (Pacing::Paced { due: 7000, period: P }, Some(6000)));
        // a frame a little late is presented at once, the schedule kept (no drift)
        let (pacing, wait) = step(pacing, Some(P), 7400);
        assert_eq!((pacing, wait), (Pacing::Paced { due: 8000, period: P }, None));
        let (_, wait) = step(pacing, Some(P), 7600);
        assert_eq!(wait, Some(8000));
    }

    #[test]
    fn slow_frames_never_wait() {
        // vsync or a slow GPU under the limit: every frame late, none waits
        let mut pacing = step(Pacing::Free, Some(P), 0).0;
        for frame in 1..100 {
            let (next, wait) = step(pacing, Some(P), frame * 1700);
            assert_eq!(wait, None);
            pacing = next;
        }
        // a stall starts the schedule again from the late frame
        assert_eq!(step(Pacing::Paced { due: 1000, period: P }, Some(P), 5000).0, Pacing::Paced { due: 6000, period: P });
    }

    #[test]
    fn a_new_limit_starts_again() {
        let pacing = Pacing::Paced { due: 9000, period: P };
        assert_eq!(step(pacing, Some(500), 8000), (Pacing::Paced { due: 8500, period: 500 }, None));
        assert_eq!(step(pacing, None, 8000), (Pacing::Free, None));
    }

    #[test]
    fn holds_the_rate() {
        // frames that take 300 ticks under a 1000-tick limit: presented every 1000 exactly
        let (mut pacing, mut now, mut presents) = (Pacing::Free, 0u64, vec![]);
        for _ in 0..50 {
            let (next, wait) = step(pacing, Some(P), now);
            pacing = next;
            now = wait.unwrap_or(now).max(now);
            presents.push(now);
            now += 300;
        }
        assert!(presents.windows(2).skip(1).all(|w| w[1] - w[0] == P), "{presents:?}");
    }
}
