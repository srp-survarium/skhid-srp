//! Patch 422: how old the mouse reading is when its frame reaches the screen
//! (docs/notes/frame-warp.md, "Measure"), the frame warp's first number. A
//! diagnostic: `SKHID_FRAME_WARP_STATS=1` in the game's environment, read
//! once at the process's start. It only measures.
//!
//! - The logic thread's poll of the mouse (`mouse.polled`, its state just in
//!   the mouse): the counter, the frame the tick makes (the engine world's
//!   frames ticked, plus one) and whether a button went down at it.
//! - Each Present of the game's swap chain, the last of its chain
//!   (`render_output.present`, after patch 255's wait): the counter, for the
//!   frame after the render's last ended one (patch 349 records that end).
//! - renderer::render's Present returned (`renderer.present_ok`) and its wait
//!   for the GPU returned (`renderer.gpu_waited`, with r_gpu_sync): the
//!   counter.
//!
//! - With the frame warp on (patch 420), the stamp of the mouse reading each
//!   picture was turned to ([`turned`]), timed to its Present called.
//!
//! Every 1000 frames renderer::render presented, one line in srp_patches.log
//! (`measure`). Off (the default) the three sites keep the game's bytes and
//! the member of the Present's chain is gated off: nothing of this patch
//! runs and nothing is logged.

#![forbid(unsafe_code)]

mod measure;

use crate::by_frame;
use crate::low_latency::Moment;
use crate::mouse_stream::{FrameWarp, Stamp, frame_warp};
use crate::vostok::clock::{counter, frequency};
use crate::vostok::frame_warp_stats::{self as sites, MousePoll, StartRefused};
use crate::vostok::frame_warp_stats_gate_Measure as MEASURE;
use crate::vostok::log::{Piece::{self, *}, line, parts};
use crate::vostok::memory_profile::environment;
use crate::vostok::{Context, Flow, InstallRefused, NoExit, Thread};
use measure::{Buttons, Collecting, Event, Report, WINDOW};
pub(crate) use measure::{Histogram, Scale, Summary};

const VARIABLE: &[u8] = b"SKHID_FRAME_WARP_STATS\0";

/// Whether the measure runs (`SKHID_FRAME_WARP_STATS=1`): the frame warp's
/// pictures write their lines beside its own then.
pub fn measuring(thread: &Thread) -> bool {
    MEASURE.update(thread, |measure| matches!(measure, Measure::Collecting(_)))
}

/// The measure: off (the switch unset, or its sites refused), or collecting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Measure {
    Off,
    Collecting(Collecting),
}

impl crate::vostok::GateState for Measure {
    const INACTIVE: Self = Measure::Off;
}

/// One event through the measure, under its lock; a full window's line
/// written after.
fn step(thread: &Thread, event: Event) {
    let report = MEASURE.update(thread, |measure| match measure {
        Measure::Off => None,
        Measure::Collecting(collecting) => collecting.step(event),
    });
    if let Some(report) = report {
        say(thread, &report);
    }
}

/// `memory.arenas_ready` (the process's start): with the switch set, the
/// sites written and the measure started.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let mut value = [0u8; 4];
    if environment(thread, VARIABLE, &mut value) != Some(b"1".as_slice()) {
        return Flow::Continue;
    }
    match sites::start(ctx) {
        Ok(()) => {
            let scale = Scale::of(frequency(thread));
            MEASURE.update(thread, |measure| *measure = Measure::Collecting(Collecting::new(scale)));
            line(&[Text("frame warp stats: on (SKHID_FRAME_WARP_STATS=1): every "), Dec(WINDOW),
                   Text(" frames, the age of the mouse poll at its frame's Present")]);
        }
        Err(refused) => {
            let head = Text("frame warp stats: SKHID_FRAME_WARP_STATS=1, nothing measured: ");
            match refused {
                StartRefused::NotTheStart => line(&[head, Text("not the start")]),
                StartRefused::Site(InstallRefused::Changed { site }) => {
                    line(&[head, Text("a site is not the game's, "), Hex(site)])
                }
                StartRefused::Site(InstallRefused::Protect { site }) => {
                    line(&[head, Text("a site's page refused, "), Hex(site)])
                }
                StartRefused::Site(InstallRefused::TooMany) => line(&[head, Text("too many sites")]),
            }
        }
    }
    Flow::Continue
}

/// A poll of the mouse that read it (logic thread).
pub fn on_poll(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let at = Moment(counter(thread));
    if let Some(poll) = MousePoll::at(ctx) {
        let buttons = Buttons::of(poll.held, poll.before);
        step(thread, Event::Polled { frame: by_frame::ticking(poll.ticked), at, buttons });
    }
    Flow::Continue
}

/// A Present of the game's swap chain about to be called (render thread).
pub fn on_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let at = Moment(counter(thread));
    if let Some(frame) = by_frame::drawing(thread) {
        step(thread, Event::PresentCalled { frame, at });
    }
    Flow::Continue
}

/// The frame warp drew the picture of the coming Present turned to the
/// stream's reading stamped `reading`, an event after the frame's poll
/// (render thread).
pub fn turned(thread: &Thread, reading: Stamp) {
    step(thread, Event::Turned { reading: Moment(reading.ticks()) });
}

/// renderer::render's Present returned.
pub fn on_presented(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    step(thread, Event::PresentReturned(Moment(counter(thread))));
    Flow::Continue
}

/// renderer::render's wait for the GPU returned.
pub fn on_gpu_waited(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    step(thread, Event::GpuWaited(Moment(counter(thread))));
    Flow::Continue
}

/// A summary's pieces: `<mean> us (median <m>, p99 <p>, worst <w>)`.
pub(crate) fn pieces(summary: Option<Summary>) -> [Piece<'static>; 8] {
    match summary {
        Some(s) => [Dec(s.mean), Text(" us (median "), Dec(s.median), Text(", p99 "), Dec(s.p99), Text(", worst "),
                    Dec(s.worst), Text(")")],
        None => [Text("none"), Text(""), Text(""), Text(""), Text(""), Text(""), Text(""), Text("")],
    }
}

fn say(thread: &Thread, report: &Report) {
    let drawn = report.drawn.map_or(0, |s| s.count);
    let clicks = match report.clicks {
        Some(c) => [Text("; clicks "), Dec(c.count), Text(", poll to Present called "), Dec(c.mean), Text(" us (worst "),
                    Dec(c.worst), Text(")")],
        None => [Text("; no click"), Text(""), Text(""), Text(""), Text(""), Text(""), Text("")],
    };
    parts(&[
        &[Text("frame warp stats: "), Dec(report.frames), Text(" frames; poll to Present called ")],
        &pieces(report.called),
        &[Text(", to Present returned ")],
        &pieces(report.returned),
        &[Text(", to the GPU done (at most; "), Dec(drawn), Text(" frames) ")],
        &pieces(report.drawn),
        &[Text("; a picture up ")],
        &pieces(report.shown),
        &clicks,
        &[Text("; frames with no poll "), Dec(report.unpaired)],
    ]);
    // the warp's own line: one more would cut the line above (512 bytes)
    if frame_warp(thread) == FrameWarp::On {
        let turned = report.turned.map_or(0, |s| s.count);
        parts(&[
            &[Text("frame warp stats: "), Dec(turned),
              Text(" pictures turned to a mouse event after their frame's poll; that reading to Present called ")],
            &pieces(report.turned),
        ]);
        // patch 421's counters, a line of their own
        crate::frame_split::say(thread);
    }
}
