//! Patch 349: "Reduce input lag" with either renderer (docs/notes/low-latency.md):
//! retail 0.69d0's "Minimize input lag" (its console variable
//! `minimaze_input_lag`), which lets the engine's logic thread run no frame
//! ahead of the render instead of one; with it off and asked for, the
//! logic's tick started just in time.
//!
//! The engine reads the mouse and the keyboard at the start of each logic
//! tick, and its logic thread ticks frame N+1 while the render thread still
//! draws frame N (engine_world::logic, `vostok::logic_pace`): a frame's input
//! waits about a frame for the render. With `srp_dxvk_low_latency on` (the
//! Vulkan options' "Reduce input lag", which DXVK is also given at the start)
//! the logic ticks a frame only once the render has ended the one before
//! (its Present returned), as 0.69d0's logic does with its option: the input
//! is read a frame later and drawn as soon. The cost: the two threads no
//! longer work at once, so a frame takes the logic's time and the render's
//! one after the other (0.69d0's hint: "May cause lower frame rate").
//!
//! With it off the game's own wait runs, as revision 100's. Only with
//! `SKHID_LOGIC_JUST_IN_TIME=on` in the game's environment (the owner,
//! 2026-12-17: input timing is changed for players only once he has played
//! it) does the logic, still a frame ahead, hold a tick the render will not
//! take before it ends the frame it draws in that wait (its turns: the
//! callbacks, the apc call or Sleep(1), the test) until it can still be in
//! by then (`pace`): the input is read later by about the render's frame
//! less the tick, and the frame rate is the render's as before.
//!
//! - After the tick and at each test in its wait (`engine.logic_lead`,
//!   `engine.logic_lead_again`): the lead the setting allows, read at once
//!   (the Settings' Apply takes effect at the next frame), or the tick held.
//! - The wait's poll (`engine.logic_wait_poll`: with no apc call queued, the
//!   game polls, Sleep(1), then tests again): with the setting on, a wait of
//!   at most the same 1 ms for the render's end of a frame, which an event
//!   wakes, and then the test again (0.69d0's logic waits
//!   for its render the same way, an event its render sets), so the wait ends
//!   with the render rather than at the next poll. Without the event (Windows
//!   refused it), the game's Sleep.
//! - The render's end of a frame (`render.frame_ended`, end_frame_logic after
//!   its count of frames ended went up): its number and moment told to the
//!   logic, and the event set, once it is made.
//!
//! `SKHID_LOW_LATENCY_STATS=1` in the game's environment logs every 1000
//! logic frames how far the logic was ahead of the render after each tick,
//! the render's frame, its wait for the tick, the input's age at the end of
//! its frame and the ticks held; it changes nothing by itself. With
//! `SKHID_LOGIC_JUST_IN_TIME=on` too (and the setting off) the windows take
//! the stock wait and the just-in-time start by turns, so one run shows both:
//! an A/B run, which the log's first line says.
//! Nothing a match computes changes: the simulation steps by its own clock,
//! whatever the frames' timing.

#![forbid(unsafe_code)]

mod pace;

use crate::hud_options::LOW_LATENCY;
use crate::vostok::clock::{counter, divide, frequency};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::logic_pace::{self, Lead, LeadTest, Wake};
use crate::vostok::renderer::get_environment;
use crate::vostok::{Context, Flow, GameCell, Lock, LowLatencyOnWaitPollExit, NoExit, Thread};
use pace::{Allows, Event, Lateness, Pacer, Path, Scale, Start, Step, Test, Verdict};
pub use pace::{Frame, Moment, Shown, Span};

/// The logic frames a stats line counts.
const WINDOW: u32 = 1000;

/// The event the logic's wait listens on.
#[derive(Clone, Copy)]
enum Waking {
    /// Not needed yet: the setting was never on at a wait.
    Unmade,
    Made(Wake),
    /// Windows made none: the game's Sleep.
    Refused,
}

/// One stats line's counts: a window of logic frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Counts {
    /// How the window's ticks started (with the setting off).
    path: Path,
    ticks: u32,
    /// After each tick, how far the logic was ahead of the render: the
    /// frames it ticked that the render had not ended (0, 1, 2, more).
    ahead: [u32; 4],
    /// The render's ends of frames taken in, the time from each to the next
    /// (counter ticks), and the tick's commands after the end before.
    frames: u32,
    period: u64,
    waited: u64,
    /// The ends whose tick's start is known, and the input's age at each
    /// (from the tick's start), in all and the worst.
    aged: u32,
    age: u64,
    worst: u64,
    /// Ticks held back, and of them late.
    held: u32,
    late: u32,
}

impl Counts {
    fn new(path: Path) -> Counts {
        Counts { path, ticks: 0, ahead: [0; 4], frames: 0, period: 0, waited: 0, aged: 0, age: 0, worst: 0, held: 0,
                 late: 0 }
    }
}

/// `SKHID_LOW_LATENCY_STATS`'s counting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stats {
    Off,
    Counting(Counts),
}

impl Stats {
    /// A test's step (and after a tick, how far the logic is ahead): the
    /// counts after it, and a window's counts when it is full (the next
    /// window takes the other way of starting, when the stock is not asked).
    fn count(self, step: &Step, ahead: Option<u32>, allowed: Path) -> (Stats, Option<Counts>) {
        let Stats::Counting(mut c) = self else { return (self, None) };
        if let Some(frame) = step.frame {
            c.frames += 1;
            c.period += frame.period.0;
            c.waited += frame.waited.0;
            if let Some(age) = frame.age {
                c.aged += 1;
                c.age += age.0;
                c.worst = c.worst.max(age.0);
            }
        }
        if let Some(tick) = step.tick.filter(|t| t.start == Start::Held) {
            c.held += 1;
            c.late += u32::from(tick.lateness == Lateness::Late);
        }
        let Some(ahead) = ahead else { return (Stats::Counting(c), None) };
        c.ahead[ahead.min(3) as usize] += 1;
        c.ticks += 1;
        if c.ticks < WINDOW {
            return (Stats::Counting(c), None);
        }
        let next = match (allowed, c.path) {
            (Path::JustInTime, Path::Stock) => Path::JustInTime,
            (Path::JustInTime, Path::JustInTime) | (Path::Stock, _) => Path::Stock,
        };
        (Stats::Counting(Counts::new(next)), Some(c))
    }
}

/// The pacing, from the first tick on.
#[derive(Clone, Copy)]
enum Timing {
    /// The environment not read yet (the first tick reads it).
    Unread,
    /// `allowed`: how ticks may start (`SKHID_LOGIC_JUST_IN_TIME=on`: just
    /// in time; else the stock wait).
    Read { allowed: Path, stats: Stats, pacer: Pacer },
}

#[derive(Clone, Copy)]
struct Pace {
    /// The lead the log last said (the engine's own until the setting is on).
    told: Lead,
    waking: Waking,
    timing: Timing,
}

static PACE: GameCell<Pace> = GameCell::new(Pace { told: Lead::OneFrame, waking: Waking::Unmade, timing: Timing::Unread });

/// The render's last end of a frame: written by the render thread, read by
/// the logic's.
static SHOWN: Lock<Option<Shown>> = Lock::new(None);

/// The render's last end of a logic frame, its number and moment (patch 422
/// pairs a Present with the frame after it: the render presents a frame
/// before it ends it).
pub fn last_ended(thread: &Thread) -> Option<Shown> {
    SHOWN.with(thread, |shown| *shown)
}

/// The lead the setting allows now.
fn lead(thread: &Thread) -> Lead {
    match LOW_LATENCY.on(thread) {
        true => Lead::None,
        false => Lead::OneFrame,
    }
}

fn environment_is(thread: &Thread, name: &core::ffi::CStr, value: &[u8]) -> bool {
    let mut room = [0u8; 4];
    let len = get_environment(thread, name, &mut room);
    room.get(..len) == Some(value)
}

/// What the log says of the environment's switches, first, when they change
/// how ticks start: never for the stock wait, which is the game's own.
fn told(allowed: Path, stats: Stats) -> Option<&'static str> {
    match (allowed, stats) {
        (Path::Stock, _) => None,
        (Path::JustInTime, Stats::Off) => Some("low latency: SKHID_LOGIC_JUST_IN_TIME=on: with the setting off the logic's \
                                                ticks start just in time"),
        (Path::JustInTime, Stats::Counting(_)) => Some("low latency: an A/B run, not normal play \
                                                        (SKHID_LOGIC_JUST_IN_TIME=on, SKHID_LOW_LATENCY_STATS=1): with \
                                                        the setting off each 1000 logic frames take the stock wait and \
                                                        the just-in-time start by turns"),
    }
}

/// How this test's tick may start: the stock with the setting on (its lead
/// none), else the window's (stats) or the allowed way.
fn path(lead: Lead, allowed: Path, stats: Stats) -> Path {
    match (lead, allowed, stats) {
        (Lead::None, _, _) | (Lead::OneFrame, Path::Stock, _) => Path::Stock,
        (Lead::OneFrame, Path::JustInTime, Stats::Counting(c)) => c.path,
        (Lead::OneFrame, Path::JustInTime, Stats::Off) => Path::JustInTime,
    }
}

/// Microseconds of `ticks` of the counter, over `count`.
fn micros(ticks: u64, count: u32, scale: Scale) -> u32 {
    let per = divide(ticks, u64::from(count.max(1)));
    divide(per.saturating_mul(1000 * 1000), scale.second.max(1)) as u32
}

fn say(lead: Lead, c: &Counts, scale: Scale) {
    let led = match (lead, c.path) {
        (Lead::None, _) => "none",
        (Lead::OneFrame, Path::Stock) => "one, the stock wait",
        (Lead::OneFrame, Path::JustInTime) => "one, just in time",
    };
    let [none, one, two, more] = c.ahead;
    line(&[Text("low latency: "), Dec(c.ticks), Text(" ticks (lead "), Text(led),
           Text("): the logic ahead of the render after its tick by 0 frames "), Dec(none), Text(", 1 "), Dec(one),
           Text(", 2 "), Dec(two), Text(", more "), Dec(more), Text("; "), Dec(c.frames), Text(" frames of "),
           Dec(micros(c.period, c.frames, scale)), Text(" us, the tick in "), Dec(micros(c.waited, c.frames, scale)),
           Text(" us after the frame before ended; input to its frame's end "), Dec(micros(c.age, c.aged, scale)),
           Text(" us (worst "), Dec(micros(c.worst, 1, scale)), Text("); held "), Dec(c.held), Text(", late "),
           Dec(c.late)]);
}

/// Which of the two tests.
#[derive(Clone, Copy)]
enum Site {
    AfterTick,
    InWait,
}

/// A test of the lead: the pacing stepped, then the test made to allow the
/// lead or to hold the tick.
fn test_lead(mut test: LeadTest<'_, '_>, lead: Lead, site: Site) {
    let thread = test.thread();
    let mut pace = PACE.get(thread);
    let (Timing::Read { allowed, stats, pacer }, Some(ticked)) = (pace.timing, test.ticked()) else {
        test.allow(lead);
        return;
    };
    let rendered = test.rendered();
    let at = Test {
        now: Moment(counter(thread)),
        ticked: Frame(ticked),
        rendered: Frame(rendered),
        allows: if test.goes(ticked, lead) { Allows::Tick } else { Allows::Wait },
        path: path(lead, allowed, stats),
        shown: SHOWN.with(thread, |shown| *shown),
    };
    let (pacer, step, ahead) = match site {
        Site::AfterTick => {
            let (pacer, step) = pacer.step(Event::TickEnded(at));
            (pacer, step, Some(ticked.wrapping_sub(rendered)))
        }
        Site::InWait => {
            let (pacer, step) = pacer.step(Event::Tested(at));
            (pacer, step, None)
        }
    };
    let (stats, full) = stats.count(&step, ahead, allowed);
    if let Some(counts) = full {
        say(lead, &counts, pacer.scale());
    }
    pace.timing = Timing::Read { allowed, stats, pacer };
    PACE.set(thread, pace);
    match step.verdict {
        Verdict::Stock => test.allow(lead),
        Verdict::Hold => test.hold(ticked),
    }
}

/// engine_world::logic after the tick (0x1A404).
pub fn on_tick_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let test = LeadTest::after_tick(ctx);
    let thread = test.thread();
    let lead = lead(thread);
    let mut pace = PACE.get(thread);
    if let Timing::Unread = pace.timing {
        let allowed = match environment_is(thread, c"SKHID_LOGIC_JUST_IN_TIME", b"on") {
            true => Path::JustInTime,
            false => Path::Stock,
        };
        let stats = match environment_is(thread, c"SKHID_LOW_LATENCY_STATS", b"1") {
            true => Stats::Counting(Counts::new(Path::Stock)),
            false => Stats::Off,
        };
        if let Some(text) = told(allowed, stats) {
            line(&[Text(text)]);
        }
        pace.timing = Timing::Read { allowed, stats, pacer: Pacer::new(Scale::of(frequency(thread))) };
    }
    if lead != pace.told {
        pace.told = lead;
        match lead {
            Lead::None => line(&[Text("low latency: on: the logic ticks a frame once the render has ended the one before")]),
            Lead::OneFrame => line(&[Text("low latency: off: the logic ticks up to a frame ahead of the render")]),
        }
    }
    PACE.set(thread, pace);
    test_lead(test, lead, Site::AfterTick);
    Flow::Continue
}

/// The wait's test again (0x1A593).
pub fn on_wait_test(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let test = LeadTest::in_wait(ctx);
    let lead = lead(test.thread());
    test_lead(test, lead, Site::InWait);
    Flow::Continue
}

/// The wait's try of an apc call (0x1A4FF): with none queued, the poll.
pub fn on_wait_poll(ctx: &mut Context<'_>) -> Flow<LowLatencyOnWaitPollExit> {
    let thread = ctx.thread();
    if lead(thread) == Lead::OneFrame || logic_pace::apc_call_queued(ctx) {
        return Flow::Continue;
    }
    let mut pace = PACE.get(thread);
    if let Waking::Unmade = pace.waking {
        pace.waking = match Wake::make(thread) {
            Some(wake) => Waking::Made(wake),
            None => {
                line(&[Text("low latency: no event for the render's end of a frame: the logic polls (Sleep)")]);
                Waking::Refused
            }
        };
        PACE.set(thread, pace);
    }
    match pace.waking {
        Waking::Made(wake) => {
            wake.wait(thread, 1);
            Flow::Exit(LowLatencyOnWaitPollExit::Polled)
        }
        Waking::Unmade | Waking::Refused => Flow::Continue,
    }
}

/// The render's end of a frame (0x1F1B6): its number and moment for the
/// logic's pacing, then the logic's wait woken.
pub fn on_frame_ended(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(frame) = logic_pace::frames_ended(ctx) {
        let shown = Shown { frame: Frame(frame), at: Moment(counter(thread)) };
        SHOWN.with(thread, |last| *last = Some(shown));
    }
    logic_pace::render_frame_ended(thread);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use pace::{FrameDone, Span, TickDone};

    fn step(frame: Option<FrameDone>, tick: Option<TickDone>) -> Step {
        Step { verdict: Verdict::Stock, tick, frame }
    }

    #[test]
    fn a_window_of_ticks_is_counted_then_starts_again_the_other_way() {
        let mut stats = Stats::Counting(Counts::new(Path::Stock));
        let frame = FrameDone { period: Span(70_000), waited: Span(0), age: Some(Span(110_000)) };
        let held = TickDone { start: Start::Held, lateness: Lateness::InTime };
        for i in 0..WINDOW - 1 {
            let (next, full) = stats.count(&step(Some(frame), Some(held)), Some([0, 1, 2, 7][(i % 4) as usize]),
                                           Path::JustInTime);
            assert_eq!(full, None);
            stats = next;
        }
        let late = TickDone { start: Start::Held, lateness: Lateness::Late };
        let (next, full) = stats.count(&step(None, Some(late)), Some(1), Path::JustInTime);
        let full = full.unwrap();
        assert_eq!((full.path, full.ticks, full.ahead), (Path::Stock, WINDOW, [250, 251, 250, 249]));
        assert_eq!((full.frames, full.aged, full.held, full.late), (WINDOW - 1, WINDOW - 1, WINDOW, 1));
        assert_eq!(micros(full.period, full.frames, Scale::of(10_000_000)), 7000);
        assert_eq!(next, Stats::Counting(Counts::new(Path::JustInTime)));
        // the stock asked: every window the stock
        let mut stats = Stats::Counting(Counts::new(Path::Stock));
        for _ in 0..WINDOW {
            stats = stats.count(&step(None, None), Some(1), Path::Stock).0;
        }
        assert_eq!(stats, Stats::Counting(Counts::new(Path::Stock)));
    }

    #[test]
    fn nothing_counted_unless_asked() {
        assert_eq!(Stats::Off.count(&step(None, None), Some(1), Path::JustInTime), (Stats::Off, None));
    }

    #[test]
    fn the_stock_wait_unless_asked_and_said_first_when_not() {
        // SKHID_LOGIC_JUST_IN_TIME unset (or any value but on): the stock wait, nothing said, stats or not
        let counting = Stats::Counting(Counts::new(Path::Stock));
        for stats in [Stats::Off, counting] {
            assert_eq!(told(Path::Stock, stats), None);
            assert_eq!(path(Lead::OneFrame, Path::Stock, stats), Path::Stock);
        }
        let mut windows = counting;
        for _ in 0..3 * WINDOW {
            windows = windows.count(&step(None, None), Some(1), Path::Stock).0;
            assert_eq!(path(Lead::OneFrame, Path::Stock, windows), Path::Stock);
        }
        // on: said; with the stats an A/B run, said so
        assert!(told(Path::JustInTime, Stats::Off).unwrap().contains("start just in time"));
        assert!(told(Path::JustInTime, counting).unwrap().starts_with("low latency: an A/B run, not normal play"));
    }

    #[test]
    fn the_setting_on_bypasses_the_pacing() {
        let counting = Stats::Counting(Counts::new(Path::JustInTime));
        for stats in [Stats::Off, counting] {
            assert_eq!(path(Lead::None, Path::JustInTime, stats), Path::Stock);
            assert_eq!(path(Lead::OneFrame, Path::Stock, stats), Path::Stock);
        }
        assert_eq!(path(Lead::OneFrame, Path::JustInTime, Stats::Off), Path::JustInTime);
        assert_eq!(path(Lead::OneFrame, Path::JustInTime, Stats::Counting(Counts::new(Path::Stock))), Path::Stock);
        assert_eq!(path(Lead::OneFrame, Path::JustInTime, counting), Path::JustInTime);
    }
}
