//! The click split (patch 421; docs/notes/frame-warp.md, "Click split"): a
//! frame's own input cut at a press of the fire button, so that a shot leaves
//! with the turn the picture on screen at the press showed. Pure: the glue
//! (`frame_split.rs`, `vostok/frame_split.rs`) reads the frame and the stream
//! and makes the pieces through the game's own change_local_input.
//!
//! - A bullet reads the eye of the step boundary before its millisecond
//!   (weapon_fire.md, "Which eye a shot reads"): the press's own turn is not
//!   in it, an input's at least a millisecond before it is. So the frame's
//!   input becomes, in time order: the turn up to the picture's look a
//!   millisecond before the press (none when it is no turn); the press at
//!   its own millisecond with the frame's keys; the rest of the frame's turn
//!   at the frame's time (none when nothing moved after the cut).
//! - The proof's three conditions (`check_click_split_026g.py`): a snap after
//!   each piece before the frame's time (the glue's); the press off the
//!   50 ms grid as the core measures it; the turn piece after the frame
//!   before's own input. And change_input's two refusals: a piece at or
//!   before the last world loaded, or before the game's first own time.
//!   Where one cannot be met, the proof's fallback: the turn goes into the
//!   press, or the press is the frame's own input as today ([`AsMade`]).
#![forbid(unsafe_code)]

use super::half::Half;
use super::look::{self, Factors, Look, Turn, apply, turn};
use super::shown::{Picture, Showing};
use crate::mouse_stream::{Counts, Edge, Event, Kind, Mark, Seq, Stamp, Step};
use crate::vostok::clock::divide;
use crate::vostok::ActionMask;
use crate::vostok::raw_mouse::Buttons;
use crate::vostok::types::GameTime;

/// The world's step, ms: a time is on the grid when it is a whole number of
/// steps from the core's origin (change_input's precise test, 0x1FB2CB).
const STEP_MS: u32 = 50;

/// The game's clock (`floating_timer`, game+52D8h) as the frame found it: a
/// frame's time is [`GameClock::ms_at`] of the performance counter its read
/// took (0x1EC9EE: 0x1EEA90, 0x147110's ticks x 1000 / the counter's rate).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameClock {
    /// Its ticks at `start` (+0h).
    pub base: u64,
    /// The counter at its last set (+8h): 0xE5's set_time_in_ms 0x1EE4A0 and
    /// 0xE7's set_offset 0x1EE9E0 rebase it to the counter then (0x146B60).
    pub start: u64,
    /// The counter where a correction's extra rate ends (+10h): `start` with
    /// none running (0x146C0A), never before it.
    pub end: u64,
    /// A counter it reads in place of the performance counter's (+18h; 0:
    /// none, the live clock).
    pub held: u64,
    /// Its rate (+20h: game+52F8h at a set, 1 in a match).
    pub rate: f32,
    /// A correction's extra rate (+24h, the sign of the offset x +28h) up to
    /// `end`.
    pub extra: f32,
    /// The performance counter's ticks a second (QueryPerformanceFrequency,
    /// the thread's copy the clock divides by).
    pub frequency: u64,
}

/// `_ftol2` (0x424B86, truncating) of `ticks` x `factor` as 0x147110 makes
/// it: the ticks loaded whole as an unsigned 64-bit integer, times the float
/// at the x87's 53 bits (Windows' default control word, 27Fh; for a factor
/// that is a power of two, the rate 1, and for the correction's 0.3 over
/// fewer than 2^28 ticks the product is the same at 64 bits).
fn scaled(ticks: u64, factor: f32) -> u64 {
    ((ticks as f64) * f64::from(factor)) as i64 as u64
}

impl GameClock {
    /// The clock's ticks at the performance counter `counter` (0x147110):
    /// base + (min(now, end) - start) x extra + (now - start) x rate. None
    /// before its start: the game's unsigned subtraction makes no time of it
    /// (the clock was set after that moment).
    fn ticks_at(&self, counter: u64) -> Option<u64> {
        let now = if self.held != 0 { self.held } else { counter };
        let run = now.checked_sub(self.start)?;
        let extra = now.min(self.end).checked_sub(self.start)?;
        Some(self.base.wrapping_add(scaled(extra, self.extra)).wrapping_add(scaled(run, self.rate)))
    }

    /// The game's time at the performance counter `stamp`, as the frame's
    /// read would have made it then (0x1EEA90: x 1000, _allmul; / the rate,
    /// _aulldiv; the low 32 bits).
    pub fn ms_at(&self, stamp: Stamp) -> Option<GameTime> {
        let ticks = self.ticks_at(stamp.ticks())?;
        Some(GameTime(divide(ticks.wrapping_mul(1000), self.frequency.max(1)) as u32))
    }
}

/// Which cut a press takes. Both are kept while the owner compares them in a
/// test; one will be deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// At what the picture on screen at the press showed (the default); at
    /// the press's place in the stream where no record says.
    Picture,
    /// At the press's place in the stream, always (`SKHID_FRAME_WARP_CLICK=hand`).
    Hand,
}

/// What the frame's input is cut from, read at game_world::tick's own input
/// (0x1F7903) by the glue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The frame's time (game_world::tick's), and the frame before's
    /// (game+5854h, written at game::tick's end, 0x1ECC47): every own input
    /// so far is at or before it.
    pub now: GameTime,
    pub before: GameTime,
    /// The core's grid origin (core+18FBCh, 50; 0x1FB2CD).
    pub origin: GameTime,
    /// The last world loaded from the network (core+18FD4h): change_input
    /// refuses a time at or before it (0x1FAD10).
    pub resync: GameTime,
    /// The game makes no own input at a time before this (the network
    /// client's +18h, one past its newest own input's event at a 0xE5;
    /// game_world::tick 0x1F78BE).
    pub first_own: GameTime,
    /// The frame's own input as the game made it: the turn (the handler's
    /// +338h) and the keys (+33Ch).
    pub turn: Turn,
    pub keys: ActionMask,
    /// The keys last sent (the handler's +344h): the turn piece's.
    pub sent: ActionMask,
    /// The keys of the newest node of the local place's list, the one
    /// change_input compares FIRE with (0x1FB2AE); none for an empty list.
    pub newest: Option<ActionMask>,
    /// The local player's look before the frame's input (its step to the
    /// frame before has run).
    pub look: Look,
    /// What on_mouse_move turned this poll's counts by.
    pub factors: Factors,
    pub clock: GameClock,
    /// The stream's marks this frame's poll handed the game between: the
    /// simulation has the counts through `from` before this input, `turn`
    /// is the counts from `from` to `to`.
    pub from: Mark,
    pub to: Mark,
}

/// An input the cut makes: at its time, a turn and the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub at: GameTime,
    pub turn: Turn,
    pub keys: ActionMask,
}

/// Where the press is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Before the frame's time: ours (a snap after it); then the rest, when
    /// there is one, is the game's own input at the frame's time with that
    /// turn (none: the game's own input is not made).
    Before { press: Piece, rest: Option<Turn> },
    /// At the frame's time, as the game's own input with the rest of the turn
    /// (there is a turn piece before it: else it is the input as made).
    AtFrame { rest: Turn },
}

/// Where the cut was taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// The picture on screen at the press.
    Picture,
    /// The press's place in the stream: the rule says so, or no picture
    /// record says what was on screen.
    Hand(Hand),
}

/// Why the cut is at the press's place in the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// `SKHID_FRAME_WARP_CLICK=hand`.
    Chosen,
    /// No picture of the record had its Present returned before the press.
    NoPicture,
    /// The picture on screen was unturned (not first person then, the warp
    /// just started).
    Unturned,
}

/// Why change_input would refuse an own input at a time, or the game not
/// make one there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// At or before the last world loaded.
    Resync,
    /// Before the game's first own time.
    FirstOwn,
}

/// The press, cut out of the frame's input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    /// The turn up to the cut, a millisecond before the press (a snap after it).
    pub turn: Option<Piece>,
    pub press: Press,
    pub at: At,
    /// The turn piece could not be made at its time: its turn is in the
    /// press (the proof's fallback).
    pub dropped: Option<Refused>,
    /// The picture's reading older than the simulation's: the cut turns back
    /// by this angle (radians, the larger of the yaw and the view's pitch).
    pub back: Option<f32>,
}

impl Split {
    /// The inputs made beyond the one the game makes today.
    pub fn extra(&self) -> u32 {
        match self.press {
            Press::Before { rest, .. } => u32::from(self.turn.is_some()) + u32::from(rest.is_some()),
            Press::AtFrame { .. } => u32::from(self.turn.is_some()),
        }
    }
}

/// Why the frame's input is made as the game made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsMade {
    /// FIRE did not rise in the frame's keys against those last sent: no
    /// press (nearly every frame).
    NoPress,
    /// FIRE rose, and the frame's turn is not the one the poll's counts make
    /// (on_mouse_move's, `look::turn`): something else made it (the warmup's
    /// orbit takes the turn, the input journal, a key's look), so the stream
    /// does not say where it came from.
    OtherTurn,
    /// FIRE rose, and the newest own input already holds it (a release
    /// merged away): change_input would not make the press precise.
    HeldInList,
    /// FIRE rose, but no fire button went down in the poll's events (fire on
    /// a key, a hold's binding, or its edge in an earlier poll).
    NotInStream,
    /// FIRE rose, and a range of the poll's events was lost (the ring) before
    /// any press was found: which click it was is not known.
    Lost,
    /// A press, fallen back to today's input.
    Fallback(Fallback),
}

/// A press made as today: the frame's own input at the frame's time, the
/// whole turn in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// The clock was set after the press (a 0xE5 or 0xE7 since): its
    /// millisecond is not the clock's now.
    ClockSet,
    /// The press's millisecond is the frame's, with no turn piece before it
    /// (a click after the frame's time was read, a frame of a millisecond):
    /// nothing to cut.
    AtFrame,
    /// The press on the grid, and no millisecond beside it in the frame.
    OnGrid,
    /// change_input would refuse the press, or the game not make it, before
    /// the frame's time.
    Refused(Refused),
}

impl Fallback {
    pub const KINDS: usize = 5;

    /// Its place among the counters: the clock set, at the frame, on the
    /// grid, past the last world, before the first own time.
    pub const fn index(self) -> usize {
        match self {
            Fallback::ClockSet => 0,
            Fallback::AtFrame => 1,
            Fallback::OnGrid => 2,
            Fallback::Refused(Refused::Resync) => 3,
            Fallback::Refused(Refused::FirstOwn) => 4,
        }
    }
}

/// What becomes of the frame's own input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    AsMade(AsMade),
    Split(Split),
}

/// The first press of a fire button in the poll's events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Press(Event),
    /// A range lost before any press.
    Lost,
    None,
}

/// The first down edge of a button of `fire` among `steps`; Lost when a range
/// the ring no longer held came before it (an earlier press may be there).
pub fn press_in(steps: impl Iterator<Item = Step>, fire: Buttons) -> Found {
    let mut lost = false;
    for step in steps {
        match step {
            Step::Lost { .. } => lost = true,
            Step::Event(event @ Event { kind: Kind::Button(button, Edge::Down), .. }) if fire.holds(button) => {
                return if lost { Found::Lost } else { Found::Press(event) };
            }
            Step::Event(_) => {}
        }
    }
    if lost { Found::Lost } else { Found::None }
}

/// The frame's own input cut at the first press of a `fire` button among the
/// poll's `steps`, by `rule`; `on_screen` answers which picture was on screen
/// when the stream's event came (`frame_warp::on_screen_at`). The steps and
/// the buttons are asked only for a frame whose keys have a press.
pub fn cut(
    frame: &Frame,
    steps: impl Iterator<Item = Step>,
    fire: impl FnOnce() -> Buttons,
    rule: Rule,
    on_screen: impl FnOnce(Seq) -> Option<Picture>,
) -> Cut {
    if !rises(frame.keys, frame.sent) {
        return Cut::AsMade(AsMade::NoPress);
    }
    let polled = frame.to.moved_since(frame.from);
    if frame.turn != turn(look::Counts { x: polled.x, y: polled.y }, &frame.factors) {
        return Cut::AsMade(AsMade::OtherTurn);
    }
    if frame.newest.is_some_and(holds_fire) {
        return Cut::AsMade(AsMade::HeldInList);
    }
    let press = match press_in(steps, fire()) {
        Found::Press(event) => event,
        Found::Lost => return Cut::AsMade(AsMade::Lost),
        Found::None => return Cut::AsMade(AsMade::NotInStream),
    };
    let shown = match rule {
        Rule::Hand => Err(Hand::Chosen),
        Rule::Picture => match on_screen(press.seq) {
            Some(Picture { showing: Showing::Turned { mark, look, .. }, .. }) => Ok((mark, look)),
            Some(Picture { showing: Showing::Unturned, .. }) => Err(Hand::Unturned),
            None => Err(Hand::NoPicture),
        },
    };
    // the counts the cut is at, the turn up to it and the back's size
    let (at, counts, back) = match shown {
        Ok((mark, _)) => (At::Picture, mark.counts(), mark.seq() < frame.from.seq()),
        Err(hand) => (At::Hand(hand), press.counts, false),
    };
    let before = counts.since(frame.from.counts());
    let after = frame.to.counts().since(counts);
    let up_to = if before == Counts::ZERO {
        Turn::ZERO
    } else if after == Counts::ZERO {
        frame.turn
    } else {
        let counted = turn(look::Counts { x: before.x, y: before.y }, &frame.factors);
        match shown {
            Ok((_, shown)) => Turn { yaw: shown_yaw(frame.look.yaw, shown.yaw, counted.yaw), pitch: counted.pitch },
            Err(_) => counted,
        }
    };
    let rest = if after == Counts::ZERO {
        None
    } else if up_to == Turn::ZERO {
        Some(frame.turn)
    } else {
        let end = apply(frame.look, frame.turn).yaw;
        let cut = apply(frame.look, up_to).yaw;
        Some(Turn { yaw: nearest(cut, end), pitch: nearest(up_to.pitch.to_f32(), frame.turn.pitch.to_f32()) })
    }
    .filter(|&rest| rest != Turn::ZERO);
    let back = (back && up_to != Turn::ZERO).then(|| size(up_to, frame.look));
    place(frame, press.stamp, up_to, rest, at, back)
}

/// FIRE (bit 5, the bit change_input's precise test reads).
fn holds_fire(keys: ActionMask) -> bool {
    keys.intersection(ActionMask::FIRE) != ActionMask::NONE
}

/// Whether the frame's `keys` press fire against those last `sent`: the one
/// test every frame's input pays (the glue asks it before reading the rest).
pub fn rises(keys: ActionMask, sent: ActionMask) -> bool {
    holds_fire(keys) && !holds_fire(sent)
}

/// The pieces at their times: the press at its millisecond, off the grid and
/// after the frame before's input, the turn piece one before it.
fn place(frame: &Frame, stamp: Stamp, up_to: Turn, rest: Option<Turn>, at: At, back: Option<f32>) -> Cut {
    let as_made = |why| Cut::AsMade(AsMade::Fallback(why));
    let Some(clicked) = frame.clock.ms_at(stamp) else { return as_made(Fallback::ClockSet) };
    // the frame's time after the frame before's, ms: every piece is in (before, now]
    let span = if frame.before.not_after(frame.now) { frame.now.since(frame.before) } else { 0 };
    // the press's least offset: with a turn piece, that one a millisecond after the frame before
    let first = if up_to != Turn::ZERO { 2 } else { 1 };
    if span < first {
        // a frame of a millisecond: no time for a piece before the frame's own input
        return as_made(Fallback::AtFrame);
    }
    let clicked = if frame.before.not_after(clicked) { clicked.since(frame.before) } else { 0 };
    let mut offset = clicked.clamp(first, span);
    if on_grid(frame.before.after(offset), frame.origin) {
        // the proof's millisecond later; past the frame's time, one earlier (the proof leaves it open)
        if offset < span {
            offset += 1;
        } else if offset > first {
            offset -= 1;
        } else {
            return as_made(Fallback::OnGrid);
        }
    }
    let press_at = frame.before.after(offset);
    if let Some(why) = refused(frame, press_at) {
        return as_made(Fallback::Refused(why));
    }
    let (turn_piece, dropped) = if up_to == Turn::ZERO {
        (None, None)
    } else {
        let at = frame.before.after(offset - 1);
        match refused(frame, at) {
            Some(why) => (None, Some(why)),
            None => (Some(Piece { at, turn: up_to, keys: frame.sent }), None),
        }
    };
    let press = match (press_at == frame.now, turn_piece) {
        (true, None) => return as_made(Fallback::AtFrame),
        (true, Some(_)) => Press::AtFrame { rest: rest.unwrap_or(Turn::ZERO) },
        (false, piece) => {
            let carried = if piece.is_some() { Turn::ZERO } else { up_to };
            Press::Before { press: Piece { at: press_at, turn: carried, keys: frame.keys }, rest }
        }
    };
    Cut::Split(Split { turn: turn_piece, press, at, dropped, back })
}

/// Why change_input would refuse an own input at `at`, or the game not make
/// it there.
fn refused(frame: &Frame, at: GameTime) -> Option<Refused> {
    if at.not_after(frame.resync) {
        Some(Refused::Resync)
    } else if !frame.first_own.not_after(at) {
        Some(Refused::FirstOwn)
    } else {
        None
    }
}

/// On the core's grid (change_input's (T - origin) mod 50, 0x1FB2CB).
fn on_grid(at: GameTime, origin: GameTime) -> bool {
    at.since(origin) % STEP_MS == 0
}

/// The yaw half that takes the simulation's yaw `from` to the picture's
/// `to`, when that is the counts' `counted` turn up to their halves'
/// rounding; else the counts' own (a picture of another look: a spawn, a
/// world loaded; or the zoom changed the factors since its frame).
fn shown_yaw(from: f32, to: f32, counted: Half) -> Half {
    let looked = nearest(from, to);
    let counted_f = counted.to_f32();
    let tolerance = counted_f.abs() / 64.0 + 1.0 / 1024.0;
    if (looked.to_f32() - counted_f).abs() <= tolerance { looked } else { counted }
}

/// The half `h` for which `from + h` (single precision, as apply_rotation
/// adds a turn to the yaw) comes nearest `to`: half(to - from) or one of its
/// two neighbours on either side, the first of the nearest.
pub fn nearest(from: f32, to: f32) -> Half {
    let first = Half::from_f32(to - from);
    let error = |half: Half| (f64::from(from + half.to_f32()) - f64::from(to)).abs();
    let mut best = (first, error(first));
    for step in [-2, -1, 1, 2] {
        if let Some(half) = beside(first, step) {
            let e = error(half);
            if e < best.1 {
                best = (half, e);
            }
        }
    }
    best.0
}

/// The half `steps` places along the halves' order from `half` (both signs,
/// through zero); none past the largest finite one or from a NaN.
fn beside(half: Half, steps: i32) -> Option<Half> {
    let bits = half.to_bits();
    if bits & 0x7C00 == 0x7C00 {
        return None;
    }
    // the halves in order: -max .. -0, +0 .. max as -0x7BFF .. 0, 0 .. 0x7BFF
    let place = if bits & 0x8000 != 0 { -i32::from(bits & 0x7FFF) } else { i32::from(bits) };
    let place = place + steps;
    let magnitude = place.unsigned_abs();
    if magnitude > 0x7BFF {
        return None;
    }
    Some(Half::from_bits(if place < 0 { 0x8000 | magnitude as u16 } else { magnitude as u16 }))
}

/// A turn's angle: the larger of the yaw's and the view pitch's, radians
/// (a unit of pitch 60 degrees up, 67.5 down from the look).
fn size(turn: Turn, look: Look) -> f32 {
    let pitch = turn.pitch.to_f32();
    let unit = if look.pitch + pitch >= 0.0 { core::f32::consts::FRAC_PI_3 } else { 3.0 * core::f32::consts::FRAC_PI_8 };
    turn.yaw.to_f32().abs().max((pitch * unit).abs())
}

/// The click split's counters since the stats line last said them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub split: u32,
    /// Of them, cut at the picture; at the press's place, by why.
    pub by_picture: u32,
    pub by_hand: [u32; 3],
    /// Of them, no input beyond today's one (nothing moved around the cut).
    pub still: u32,
    /// The inputs made beyond today's, all of them.
    pub extra: u32,
    /// A turn piece that went into the press, by why ([`Refused`]'s order).
    pub dropped: [u32; 2],
    /// Turned back to an older picture: how many, their sum and the largest
    /// (radians).
    pub back: u32,
    pub back_sum: f32,
    pub back_worst: f32,
    /// Made as today, by the fallback ([`Fallback::index`]).
    pub fallback: [u32; Fallback::KINDS],
    /// A rise of FIRE not split: the turn not the counts', held in the list,
    /// not in the stream, lost.
    pub other_turn: u32,
    pub held: u32,
    pub not_in_stream: u32,
    pub lost: u32,
}

impl Tally {
    pub const ZERO: Tally = Tally {
        split: 0,
        by_picture: 0,
        by_hand: [0; 3],
        still: 0,
        extra: 0,
        dropped: [0; 2],
        back: 0,
        back_sum: 0.0,
        back_worst: 0.0,
        fallback: [0; Fallback::KINDS],
        other_turn: 0,
        held: 0,
        not_in_stream: 0,
        lost: 0,
    };

    /// One frame's cut counted.
    pub fn count(&mut self, cut: &Cut) {
        let bump = |n: &mut u32| *n = n.saturating_add(1);
        match *cut {
            Cut::AsMade(AsMade::NoPress) => {}
            Cut::AsMade(AsMade::OtherTurn) => bump(&mut self.other_turn),
            Cut::AsMade(AsMade::HeldInList) => bump(&mut self.held),
            Cut::AsMade(AsMade::NotInStream) => bump(&mut self.not_in_stream),
            Cut::AsMade(AsMade::Lost) => bump(&mut self.lost),
            Cut::AsMade(AsMade::Fallback(why)) => bump(&mut self.fallback[why.index()]),
            Cut::Split(split) => {
                bump(&mut self.split);
                match split.at {
                    At::Picture => bump(&mut self.by_picture),
                    At::Hand(Hand::Chosen) => bump(&mut self.by_hand[0]),
                    At::Hand(Hand::NoPicture) => bump(&mut self.by_hand[1]),
                    At::Hand(Hand::Unturned) => bump(&mut self.by_hand[2]),
                }
                if split.extra() == 0 {
                    bump(&mut self.still);
                }
                self.extra = self.extra.saturating_add(split.extra());
                match split.dropped {
                    Some(Refused::Resync) => bump(&mut self.dropped[0]),
                    Some(Refused::FirstOwn) => bump(&mut self.dropped[1]),
                    None => {}
                }
                if let Some(angle) = split.back {
                    bump(&mut self.back);
                    self.back_sum += angle;
                    self.back_worst = self.back_worst.max(angle);
                }
            }
        }
    }

    /// The turns back's mean, radians (0 with none).
    pub fn back_mean(&self) -> f32 {
        if self.back == 0 { 0.0 } else { self.back_sum / self.back as f32 }
    }
}

#[cfg(test)]
mod tests;
