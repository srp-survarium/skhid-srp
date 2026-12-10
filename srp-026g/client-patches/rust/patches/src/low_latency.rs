//! Patch 347: "Reduce input lag" with either renderer (docs/notes/low-latency.md):
//! retail 0.69d0's "Minimize input lag" (its console variable
//! `minimaze_input_lag`), which lets the engine's logic thread run no frame
//! ahead of the render instead of one.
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
//! - After the tick and at each test in its wait (`engine.logic_lead`,
//!   `engine.logic_lead_again`): the lead the setting allows, read at once
//!   (the Settings' Apply takes effect at the next frame).
//! - The wait's poll (`engine.logic_wait_poll`: with no apc call queued, the
//!   game polls, Sleep(1), then tests again): with the setting on, a wait of
//!   at most the same 1 ms for the render's end of a frame, which an event
//!   wakes, and then the test again (0.69d0's logic waits
//!   for its render the same way, an event its render sets), so the wait ends
//!   with the render rather than at the next poll. Without the event (Windows
//!   refused it), the game's Sleep.
//! - The render's end of a frame (`render.frame_ended`, end_frame_logic after
//!   its count of frames ended went up): the event set, once it is made.
//!
//! With the setting off the game's own code runs: the same tests and
//! Sleep. `SKHID_LOW_LATENCY_STATS=1` in the game's environment logs every
//! 1000 logic frames how far the logic was ahead of the render after each
//! tick. Nothing a match computes changes: the simulation steps by its own
//! clock, whatever the frames' timing.

#![forbid(unsafe_code)]

use crate::hud_options::LOW_LATENCY;
use crate::vostok::log::{Piece::*, line};
use crate::vostok::logic_pace::{self, Lead, LeadTest, Wake};
use crate::vostok::renderer::get_environment;
use crate::vostok::{Context, Flow, GameCell, LowLatencyOnWaitPollExit, NoExit, Thread};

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

/// How far the logic was ahead of the render after each tick: frames it
/// ticked that the render had not ended (0, 1, 2, more).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stats {
    /// `SKHID_LOW_LATENCY_STATS` not read yet (the first tick reads it).
    Unread,
    Off,
    Counting { frames: u32, ahead: [u32; 4] },
}

impl Stats {
    /// A tick's end with the logic `ahead` frames ahead: the counts after
    /// it, and a window's counts when it is full (counting starts again).
    pub fn count(self, ahead: u32) -> (Stats, Option<[u32; 4]>) {
        match self {
            Stats::Counting { frames, ahead: mut counts } => {
                counts[ahead.min(3) as usize] += 1;
                if frames + 1 >= WINDOW {
                    (Stats::Counting { frames: 0, ahead: [0; 4] }, Some(counts))
                } else {
                    (Stats::Counting { frames: frames + 1, ahead: counts }, None)
                }
            }
            other => (other, None),
        }
    }
}

#[derive(Clone, Copy)]
struct Pace {
    /// The lead the log last said (the engine's own until the setting is on).
    told: Lead,
    waking: Waking,
    stats: Stats,
}

static PACE: GameCell<Pace> = GameCell::new(Pace { told: Lead::OneFrame, waking: Waking::Unmade, stats: Stats::Unread });

/// The lead the setting allows now.
fn lead(thread: &Thread) -> Lead {
    match LOW_LATENCY.on(thread) {
        true => Lead::None,
        false => Lead::OneFrame,
    }
}

fn stats_asked(thread: &Thread) -> bool {
    let mut room = [0u8; 4];
    let len = get_environment(thread, c"SKHID_LOW_LATENCY_STATS", &mut room);
    room.get(..len) == Some(b"1")
}

/// engine_world::logic after the tick (0x1A404).
pub fn on_tick_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let mut test = LeadTest::after_tick(ctx);
    let thread = test.thread();
    let lead = lead(thread);
    let mut pace = PACE.get(thread);
    if lead != pace.told {
        pace.told = lead;
        match lead {
            Lead::None => line(&[Text("low latency: on: the logic ticks a frame once the render has ended the one before")]),
            Lead::OneFrame => line(&[Text("low latency: off: the logic ticks up to a frame ahead of the render")]),
        }
    }
    if pace.stats == Stats::Unread {
        pace.stats = match stats_asked(thread) {
            true => Stats::Counting { frames: 0, ahead: [0; 4] },
            false => Stats::Off,
        };
    }
    if let (Stats::Counting { .. }, Some(ticked)) = (pace.stats, test.ticked()) {
        let (stats, full) = pace.stats.count(ticked.wrapping_sub(test.rendered()));
        pace.stats = stats;
        if let Some([none, one, two, more]) = full {
            let led = match lead {
                Lead::None => "none",
                Lead::OneFrame => "one",
            };
            line(&[Text("low latency: "), Dec(WINDOW), Text(" ticks (lead "), Text(led),
                   Text("): the logic ahead of the render after its tick by 0 frames "), Dec(none), Text(", 1 "), Dec(one),
                   Text(", 2 "), Dec(two), Text(", more "), Dec(more)]);
        }
    }
    PACE.set(test.thread(), pace);
    test.allow(lead);
    Flow::Continue
}

/// The wait's test again (0x1A593).
pub fn on_wait_test(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let lead = lead(ctx.thread());
    LeadTest::in_wait(ctx).allow(lead);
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

/// The render's end of a frame (0x1F1B6).
pub fn on_frame_ended(ctx: &mut Context<'_>) -> Flow<NoExit> {
    logic_pace::render_frame_ended(ctx.thread());
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_of_ticks_is_counted_then_starts_again() {
        let mut stats = Stats::Counting { frames: 0, ahead: [0; 4] };
        for i in 0..WINDOW - 1 {
            let (next, full) = stats.count([0, 1, 2, 7][(i % 4) as usize]);
            assert_eq!(full, None);
            stats = next;
        }
        let (next, full) = stats.count(1);
        assert_eq!(full, Some([250, 251, 250, 249]));
        assert_eq!(next, Stats::Counting { frames: 0, ahead: [0; 4] });
    }

    #[test]
    fn nothing_counted_unless_asked() {
        assert_eq!(Stats::Off.count(1), (Stats::Off, None));
        assert_eq!(Stats::Unread.count(1), (Stats::Unread, None));
    }
}
