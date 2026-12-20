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
//!
//! With the frame warp's pictures between frames (patch 420,
//! `SKHID_FRAME_WARP=on`; docs/notes/frame-warp.md, "Pictures between
//! frames") a frame's step of the same schedule is taken at its screen image
//! instead ([`step_at_screen_image`]): the wait is then between two frames,
//! where pictures are drawn, and the frame is turned to the mouse reading
//! after it; its Present follows the frame's tail at once. The warp also
//! limits under DXVK (DXVK would pace every picture's Present as a frame),
//! and `SKHID_FRAME_WARP_LIMIT=<n>` (a diagnostic) holds the frames to n a
//! second, to try the pictures as a PC of that frame rate. With Vertical sync
//! the pictures put every Present at sync interval 0, and the frames are held
//! here to the display's rate, as vsync held them, unless a lower limit is
//! set ([`Limit::of`]).

#![forbid(unsafe_code)]

use crate::hud_options::own_frame_limit;
use crate::mouse_stream::{FrameWarp, Stamp, frame_warp};
use crate::vostok::clock::{SleepKind, Sleeper, counter, divide, frequency};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::renderer::get_environment;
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

/// Where the coming Present's step of the schedule is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stepped {
    /// To be taken at the Present (the stock way).
    AtPresent,
    /// Taken at the frame's screen image (the warp's pictures): its Present
    /// goes at once. `at`: the moment its screen image was due (the wait's
    /// end, or the step's own moment for a frame late; None with no limit).
    AtScreenImage { at: Option<u64> },
}

impl Stepped {
    /// The Present's own step to take, and where the next one is.
    pub fn at_present(self) -> (bool, Stepped) {
        match self {
            Stepped::AtPresent => (true, Stepped::AtPresent),
            Stepped::AtScreenImage { .. } => (false, Stepped::AtPresent),
        }
    }

    /// When the coming frame's screen image is due: the one stepped at its
    /// screen image and not yet presented, else the schedule's next.
    pub fn coming(self, pacing: Pacing) -> Option<u64> {
        match (self, pacing) {
            (Stepped::AtScreenImage { at }, _) => at,
            (Stepped::AtPresent, Pacing::Paced { due, .. }) => Some(due),
            (Stepped::AtPresent, Pacing::Free) => None,
        }
    }
}

/// The frame warp's part, read once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Override {
    Unread,
    /// The warp off: the Settings' limit alone.
    Off,
    /// The warp on: `SKHID_FRAME_WARP_LIMIT` (None: the Settings' limit), and
    /// its pictures' hold of the frames.
    Warp(Option<u32>),
}

/// What the Presents are held to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Off,
    /// A whole number of frames a second: the Settings' (or `SKHID_FRAME_WARP_LIMIT`'s).
    PerSecond(u32),
    /// A frame each display interval, its ticks: Vertical sync with the frame
    /// warp's pictures (every Present at sync interval 0).
    Display(u64),
}

impl Limit {
    /// The frames a second `per_second` asks, and `display` the display's
    /// interval when the frames are held to it: the lower rate of the two.
    pub fn of(per_second: Option<u32>, display: Option<u64>, second: u64) -> Limit {
        match (per_second, display) {
            (Some(fps), Some(interval)) if divide(second, u64::from(fps)) >= interval => Limit::PerSecond(fps),
            (_, Some(interval)) => Limit::Display(interval),
            (Some(fps), None) => Limit::PerSecond(fps),
            (None, None) => Limit::Off,
        }
    }

    /// The schedule's period, in ticks; None with no limit.
    pub fn period(self, second: u64) -> Option<u64> {
        match self {
            Limit::Off => None,
            Limit::PerSecond(fps) => Some(divide(second, u64::from(fps))),
            Limit::Display(interval) => Some(interval),
        }
        .filter(|&period| period > 0)
    }
}

/// `SKHID_FRAME_WARP_LIMIT`'s text: a whole number of frames a second, 1 to 1000.
fn per_second(text: &[u8]) -> Option<u32> {
    let value = text.iter().try_fold(0u32, |n, &digit| {
        digit.is_ascii_digit().then(|| n.checked_mul(10)?.checked_add(u32::from(digit - b'0'))).flatten()
    })?;
    (!text.is_empty() && (1..=1000).contains(&value)).then_some(value)
}

#[derive(Clone, Copy)]
struct Limiter {
    pacing: Pacing,
    sleeper: Sleeper,
    /// The limit the log last said.
    told: Limit,
    next: Stepped,
    warp_limit: Override,
}

/// The ticks the limiter has waited in all (patch 285's readout tells its
/// wait from the render thread's work by it).
static WAITED: GameCell<u64> = GameCell::new(0);

/// The performance counter's ticks the limit has held the Presents back, in
/// all, on the render thread.
pub fn waited(thread: &Thread) -> u64 {
    WAITED.get(thread)
}

/// More ticks of the limit's wait (the warp's, at a screen image).
pub fn add_waited(thread: &Thread, ticks: u64) {
    WAITED.set(thread, WAITED.get(thread).wrapping_add(ticks));
}

static LIMITER: GameCell<Limiter> = GameCell::new(Limiter {
    pacing: Pacing::Free,
    sleeper: Sleeper::UNMADE,
    told: Limit::Off,
    next: Stepped::AtPresent,
    warp_limit: Override::Unread,
});

/// What the Presents are held to now: the warp's `SKHID_FRAME_WARP_LIMIT`,
/// else the Settings' (patch 255's own), and with the frame warp's pictures
/// and Vertical sync the display's interval, the lower rate of them.
fn limit(thread: &Thread, limiter: &mut Limiter) -> Limit {
    if limiter.warp_limit == Override::Unread {
        limiter.warp_limit = match frame_warp(thread) {
            FrameWarp::Off => Override::Off,
            FrameWarp::On => {
                let mut room = [0u8; 8];
                let len = get_environment(thread, c"SKHID_FRAME_WARP_LIMIT", &mut room);
                Override::Warp(room.get(..len).and_then(per_second))
            }
        };
    }
    let (per_second, display) = match limiter.warp_limit {
        Override::Warp(Some(fps)) => (Some(fps), crate::frame_warp::show::frames_held(thread)),
        Override::Warp(None) => (own_frame_limit(thread).per_second(), crate::frame_warp::show::frames_held(thread)),
        Override::Unread | Override::Off => (own_frame_limit(thread).per_second(), None),
    };
    Limit::of(per_second, display.map(|interval| interval.ticks()), frequency(thread))
}

/// The schedule stepped at `now` for the limit of this moment, said when it
/// changed; the moment to wait for, if any.
fn take_step(thread: &Thread, limiter: &mut Limiter) -> Option<u64> {
    let limit = limit(thread, limiter);
    let ticks = frequency(thread);
    if limit != limiter.told {
        limiter.told = limit;
        let how = |limiter: &mut Limiter| match limiter.sleeper.make(thread) {
            SleepKind::Timer => "a high-resolution timer",
            SleepKind::Coarse => "Sleep at 1 ms",
        };
        match limit {
            Limit::PerSecond(fps) => {
                let how = how(limiter);
                let from = match limiter.warp_limit {
                    Override::Warp(Some(_)) => " (SKHID_FRAME_WARP_LIMIT)",
                    Override::Unread | Override::Off | Override::Warp(None) => "",
                };
                line(&[Text("frame limit: "), Dec(fps), Text(" a second before each Present ("), Text(how), Text(")"),
                       Text(from)]);
            }
            Limit::Display(interval) => {
                let how = how(limiter);
                let micros = divide(interval.saturating_mul(1000 * 1000), ticks.max(1)) as u32;
                line(&[Text("frame limit: one frame each display interval, "), Dec(micros), Text(" us, before each Present ("),
                       Text(how), Text(") (Vertical sync with the frame warp's pictures: every Present at sync interval 0)")]);
            }
            Limit::Off => line(&[Text("frame limit: off")]),
        }
    }
    let (pacing, wait) = step(limiter.pacing, limit.period(ticks), counter(thread));
    limiter.pacing = pacing;
    wait
}

/// The frame warp's pictures' question (patch 420): when the coming frame's
/// screen image is due by the schedule (in the limit's wait, the moment it
/// waits for; between frames, the next step); None with no limit.
pub fn next_step(thread: &Thread) -> Option<Stamp> {
    let limiter = LIMITER.get(thread);
    limiter.next.coming(limiter.pacing).map(Stamp::at)
}

/// The frame warp's pictures (patch 420) at a frame's screen image: the
/// frame's step of the schedule taken here, the moment to wait for returned
/// (the caller waits, drawing pictures meanwhile, and adds its wait with
/// [`add_waited`]); the frame's Present then takes no step of its own.
pub fn step_at_screen_image(thread: &Thread) -> Option<u64> {
    let mut limiter = LIMITER.get(thread);
    let wait = take_step(thread, &mut limiter);
    let at = match limiter.pacing {
        Pacing::Paced { .. } => Some(wait.unwrap_or_else(|| counter(thread))),
        Pacing::Free => None,
    };
    limiter.next = Stepped::AtScreenImage { at };
    LIMITER.set(thread, limiter);
    wait
}

pub fn on_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let mut limiter = LIMITER.get(thread);
    let (own, next) = limiter.next.at_present();
    limiter.next = next;
    if !own {
        LIMITER.set(thread, limiter);
        return Flow::Continue;
    }
    if limit(thread, &mut limiter) == Limit::Off && limiter.told == Limit::Off {
        LIMITER.set(thread, limiter);
        return Flow::Continue;
    }
    let wait = take_step(thread, &mut limiter);
    LIMITER.set(thread, limiter);
    if let Some(due) = wait {
        let before = counter(thread);
        limiter.sleeper.sleep_until(thread, due, frequency(thread));
        add_waited(thread, counter(thread).saturating_sub(before));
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

    /// A step taken at a screen image is the frame's: its Present takes none,
    /// and the next frame's Present (a loading screen's, with no screen
    /// image) its own again.
    #[test]
    fn a_frame_steps_once_where_its_step_was_taken() {
        assert_eq!(Stepped::AtPresent.at_present(), (true, Stepped::AtPresent));
        assert_eq!(Stepped::AtScreenImage { at: Some(5) }.at_present(), (false, Stepped::AtPresent));
    }

    /// The coming frame's screen image: in the limit's wait the moment it
    /// waits for, between frames the schedule's next step.
    #[test]
    fn the_coming_frame_is_the_waited_one_until_it_is_presented() {
        let pacing = Pacing::Paced { due: 7000, period: P };
        assert_eq!(Stepped::AtScreenImage { at: Some(6000) }.coming(pacing), Some(6000));
        assert_eq!(Stepped::AtPresent.coming(pacing), Some(7000));
        assert_eq!(Stepped::AtPresent.coming(Pacing::Free), None);
        assert_eq!(Stepped::AtScreenImage { at: None }.coming(Pacing::Free), None);
    }

    /// With Vertical sync and the pictures, the frames are held to the
    /// display's interval, or to a limit of fewer frames a second.
    #[test]
    fn the_frames_are_held_to_the_lower_of_the_limit_and_the_display() {
        const SECOND: u64 = 10_000_000;
        let display = Some(SECOND / 75);
        assert_eq!(Limit::of(None, None, SECOND), Limit::Off);
        assert_eq!(Limit::of(Some(144), None, SECOND), Limit::PerSecond(144));
        assert_eq!(Limit::of(None, display, SECOND), Limit::Display(133_333));
        assert_eq!(Limit::of(Some(144), display, SECOND), Limit::Display(133_333));
        assert_eq!(Limit::of(Some(30), display, SECOND), Limit::PerSecond(30));
        assert_eq!(Limit::of(Some(75), display, SECOND), Limit::PerSecond(75));
        assert_eq!(Limit::Display(133_333).period(SECOND), Some(133_333));
        assert_eq!(Limit::PerSecond(30).period(SECOND), Some(333_333));
        assert_eq!(Limit::Off.period(SECOND), None);
    }

    #[test]
    fn the_warps_limit_is_a_whole_number_of_frames() {
        assert_eq!(per_second(b"30"), Some(30));
        assert_eq!(per_second(b"1000"), Some(1000));
        for bad in [&b""[..], b"0", b"1001", b"3o", b"-5", b"99999999999"] {
            assert_eq!(per_second(bad), None, "{bad:?}");
        }
    }
}
