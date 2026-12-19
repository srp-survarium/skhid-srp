//! Patch 421: the click split (issue #3864, docs/notes/frame-warp.md, "Click
//! split"). A click shoots where the picture on screen at the click showed:
//! the frame's own input is cut at a press of the fire button into the turn
//! that picture showed (a millisecond before the press), the press at its own
//! millisecond, and the rest of the frame's turn at the frame's time
//! (`frame_warp::split`, pure; `vostok::frame_split`, the game's side).
//! Everything behind `SKHID_FRAME_WARP=on`: off, its site keeps the game's
//! bytes and nothing here runs.
//!
//! `SKHID_FRAME_WARP_CLICK=hand` (read once at the start) cuts every press at
//! its place in the stream instead of at the picture's look; the owner
//! compares the two, and one goes.
#![forbid(unsafe_code)]

use crate::frame_warp::split::{self, Cut, Press, Rule, Tally};
use crate::mouse_stream::{FrameWarp, frame_warp};
use crate::vostok::frame_split::{OwnInput, StartRefused};
use crate::vostok::log::{Piece::*, line, parts};
use crate::vostok::memory_profile::environment;
use crate::vostok::mouse_stream as stream;
use crate::vostok::{Context, Flow, FrameSplitOnInputExit, InstallRefused, Lock, NoExit, Thread};

/// The rule, once the site is written; None before (and with the switch off).
static RULE: Lock<Option<Rule>> = Lock::new(None);

/// The counters since the stats line last said them.
static TALLY: Lock<Tally> = Lock::new(Tally::ZERO);

const CLICK: &[u8] = b"SKHID_FRAME_WARP_CLICK\0";

/// `memory.arenas_ready` (the process's start, after patch 420's and 423's
/// members): with the switch on, the rule read and the site written.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !crate::vostok::frame_split::at_start(ctx) || frame_warp(thread) == FrameWarp::Off {
        return Flow::Continue;
    }
    let mut room = [0u8; 8];
    let rule = if environment(thread, CLICK, &mut room) == Some(b"hand".as_slice()) { Rule::Hand } else { Rule::Picture };
    let head = Text("frame warp: SKHID_FRAME_WARP=on, no click split: ");
    match crate::vostok::frame_split::start(ctx) {
        Ok(()) => {
            RULE.with(thread, |held| *held = Some(rule));
            line(&[Text(match rule {
                Rule::Picture => "frame warp: a press of fire cut at the picture on screen at it (SKHID_FRAME_WARP_CLICK=hand: at its place in the stream)",
                Rule::Hand => "frame warp: a press of fire cut at its place in the stream (SKHID_FRAME_WARP_CLICK=hand)",
            })]);
        }
        Err(StartRefused::NotTheStart) => line(&[head, Text("not the start")]),
        Err(StartRefused::Site(InstallRefused::Changed { site })) => line(&[head, Text("its site is not the game's, "), Hex(site)]),
        Err(StartRefused::Site(InstallRefused::Protect { site })) => line(&[head, Text("its site's page refused, "), Hex(site)]),
        Err(StartRefused::Site(InstallRefused::TooMany)) => line(&[head, Text("too many sites")]),
    }
    Flow::Continue
}

/// `frame_split.input` (game_world::tick, the logic thread): the frame's own
/// input about to be made; a press cut out of it.
pub fn on_input(ctx: &mut Context<'_>) -> Flow<FrameSplitOnInputExit> {
    let thread = ctx.thread();
    let Some(input) = OwnInput::at(ctx) else { return Flow::Continue };
    let (keys, sent) = input.keys();
    if !split::rises(keys, sent) {
        return Flow::Continue;
    }
    let Some(rule) = RULE.with(thread, |rule| *rule) else { return Flow::Continue };
    let (Some((from, to)), Some(reader)) = (crate::raw_mouse::polled_range(thread), stream::reader(thread)) else {
        return Flow::Continue;
    };
    let Some(held) = input.held(from, to) else { return Flow::Continue };
    let cut = split::cut(&held.frame, reader.events(from, to), || input.fire_buttons(), rule, |press| {
        crate::frame_warp::on_screen_at(thread, press)
    });
    TALLY.with(thread, |tally| tally.count(&cut));
    let Cut::Split(split) = cut else { return Flow::Continue };
    if let Some(piece) = split.turn {
        held.make(piece);
    }
    match split.press {
        Press::Before { press, rest } => {
            held.make(press);
            match rest {
                Some(turn) => {
                    input.set_turn(turn);
                    Flow::Continue
                }
                // nothing after the press: the game's own input is not made
                None => Flow::Exit(FrameSplitOnInputExit::Skip),
            }
        }
        Press::AtFrame { rest } => {
            input.set_turn(rest);
            Flow::Continue
        }
    }
}

/// The stats line's (patch 422, every 1000 frames, with the warp on): the
/// counters since the last, then from 0.
pub fn say(thread: &Thread) {
    let tally = TALLY.with(thread, |tally| core::mem::replace(tally, Tally::ZERO));
    let micro = |radians: f32| (radians * 1_000_000.0) as u32;
    let [chosen, no_picture, unturned] = tally.by_hand;
    let [resync, first_own] = tally.dropped;
    let [clock, at_frame, on_grid, past_world, before_own] = tally.fallback;
    parts(&[
        &[Text("frame warp stats: presses cut "), Dec(tally.split), Text(" (at the picture "), Dec(tally.by_picture),
          Text(", at the press "), Dec(chosen), Text(" by the switch, "), Dec(no_picture), Text(" with no picture, "),
          Dec(unturned), Text(" unturned), "), Dec(tally.still), Text(" with no input more, "), Dec(tally.extra),
          Text(" inputs more")],
        &[Text("; turned back "), Dec(tally.back), Text(" (mean "), Dec(micro(tally.back_mean())), Text(" urad, worst "),
          Dec(micro(tally.back_worst)), Text(")")],
        &[Text("; the turn in the press "), Dec(resync), Text(" at the last world, "), Dec(first_own),
          Text(" before the first own time")],
        &[Text("; as today: the clock set "), Dec(clock), Text(", at the frame "), Dec(at_frame), Text(", on the grid "),
          Dec(on_grid), Text(", at the last world "), Dec(past_world), Text(", before the first own time "), Dec(before_own)],
        &[Text("; not cut: the turn not the counts' "), Dec(tally.other_turn), Text(", fire held in the list "),
          Dec(tally.held), Text(", no fire button down "), Dec(tally.not_in_stream), Text(", lost "), Dec(tally.lost)],
    ]);
}
