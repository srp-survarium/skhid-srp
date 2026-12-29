//! What a lexeme comes to and when: the end of a clip, a mark in it, a weight that is at rest.

use core::cmp::Ordering;
use core::ops::{BitOr, BitOrAssign};

use engine_math::{GameTime, floor};

use crate::clip::{Clip, Marks, SECONDS_A_FRAME};
use crate::lexeme::{Interval, Lexeme, Playback};
use crate::speed::{self, Kind, Speed};
use crate::weight;

/// What happens to a lexeme at one moment, a bit each (`time_event_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Happens(pub u16);

impl Happens {
    pub const LEXEME_STARTS: Self = Self(0x1);
    pub const LEXEME_ENDS: Self = Self(0x2);
    pub const INTERVAL_ENDS: Self = Self(0x4);
    /// Its clip is over, forwards or backwards.
    pub const CLIP_ENDS: Self = Self(0x8);
    pub const CLIP_ENDS_BACKWARDS: Self = Self(0x10);
    /// A mark in the clip: a step, a part of a reload.
    pub const MARK: Self = Self(0x20);
    /// Its speed goes the other way from here on.
    pub const TURNS: Self = Self(0x40);
    pub const WEIGHTS_CHANGE: Self = Self(0x80);
    pub const WEIGHTS_REST: Self = Self(0x100);

    /// Those a lexeme's object has to be set anew at.
    pub const MOVES_ANEW: Self = Self(0x1DF);
    /// Those somebody may listen to.
    pub const HEARD: Self = Self(0x3E);

    pub const fn has(self, any: Self) -> bool {
        self.0 & any.0 != 0
    }

    pub const fn only(self, those: Self) -> Self {
        Self(self.0 & those.0)
    }

    pub const fn without(self, those: Self) -> Self {
        Self(self.0 & !those.0)
    }
}

impl BitOr for Happens {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for Happens {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// What a lexeme's clips come to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub time: GameTime,
    pub what: Happens,
    /// Where the lexeme is from then on.
    pub interval: u32,
    pub seconds: f32,
    /// Which lists of the clip have a mark there, a bit each, and the last one's mark ([`Marks::NONE`]).
    pub lists: u8,
    pub mark: u8,
}

/// Time and type are sufficient for weight changes and for the head of the event queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due {
    pub time: GameTime,
    pub what: Happens,
}

/// What a lexeme comes to next, by its clips and by its weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Events {
    pub clips: Option<Event>,
    pub weights: Option<Due>,
}

/// The sooner of the two, or both at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    Nothing,
    Clips(Event),
    Weights(Due),
    Both(Event, Due),
}

impl Next {
    pub fn due(self) -> Option<Due> {
        let time = match self {
            Self::Nothing => return None,
            Self::Clips(event) | Self::Both(event, _) => event.time,
            Self::Weights(settled) => settled.time,
        };
        Some(Due { time, what: self.what() })
    }

    pub fn what(self) -> Happens {
        match self {
            Self::Nothing => Happens(0),
            Self::Clips(event) => event.what,
            Self::Weights(settled) => settled.what,
            Self::Both(event, settled) => event.what | settled.what,
        }
    }
}

impl Events {
    /// 0x3B17E0
    pub fn next(self) -> Next {
        match (self.clips, self.weights) {
            (None, None) => Next::Nothing,
            (Some(event), None) => Next::Clips(event),
            (None, Some(settled)) => Next::Weights(settled),
            (Some(event), Some(settled)) => match settled.time.0.cmp(&event.time.0) {
                Ordering::Less => Next::Weights(settled),
                Ordering::Equal => Next::Both(event, settled),
                Ordering::Greater => Next::Clips(event),
            },
        }
    }

    /// What comes first to a lexeme that begins at `time` with `what` (`n_ary_tree_event_iterator`, 0x3B1740): its start or
    /// a change of its weights at once, else what they come to from there. `told` are the lists of its clip whose marks of
    /// that very moment were heard already, a bit each.
    pub(crate) fn first<L: Lexeme>(lexeme: L, time: GameTime, what: Happens, told: u8) -> Self {
        let record = lexeme.record();
        let begins = Event {
            time,
            what: what.only(Happens::LEXEME_STARTS),
            interval: record.interval,
            seconds: record.seconds,
            lists: 0,
            mark: Marks::NONE,
        };
        let starts = begins.what.has(Happens::LEXEME_STARTS);
        let changes = what.only(Happens::WEIGHTS_CHANGE);
        Self {
            clips: if starts { Some(starting(lexeme, begins, told)) } else { after(lexeme, begins, told) },
            weights: weight::settles(lexeme).map(|rest| if changes == Happens(0) { rest } else { Due { time, what: changes } }),
        }
    }

    /// What comes after that.
    pub fn after_next<L: Lexeme>(self, lexeme: L) -> Self {
        let next = self.next();
        Self {
            clips: match next {
                Next::Clips(event) | Next::Both(event, _) => after(lexeme, event, ALL_TOLD),
                Next::Nothing | Next::Weights(_) => self.clips,
            },
            weights: match next {
                // No weights are evaluated a second time during queue insertion. If the
                // same deadline survives, it can only select itself again (an instant
                // change between two zeroes, for example).
                Next::Weights(last) | Next::Both(_, last) => weight::settles(lexeme).filter(|next| *next != last),
                Next::Nothing | Next::Clips(_) => self.weights,
            },
        }
    }
}

/// How near two times are the same.
fn similar(one: f32, other: f32) -> bool {
    const NEAR: f32 = 1.0e-5;
    let (a, b) = (one.abs(), other.abs());
    let most = if a > b { a } else { b };
    let apart = (one - other).abs();
    NEAR > if most == 0.0 { apart } else { apart / most }
}

/// A place in an interval that something happens at.
struct Found {
    seconds: f32,
    what: Happens,
    lists: u8,
    mark: u8,
}

/// Every list of a clip was heard at this moment: the tick has told all there was.
const ALL_TOLD: u8 = u8::MAX;

/// What is next in an interval after `from` seconds of it: a mark of its clip, the clip's end or its own (0x3B4400). A mark
/// right at `from` is next too, unless its list was `told`.
fn next_in(interval: Interval, clip: Clip<'_>, repeats: bool, from: f32, told: u8) -> Found {
    let length = clip.seconds();
    let mut found = Found { seconds: interval.length, what: Happens::INTERVAL_ENDS, lists: 0, mark: Marks::NONE };
    let end = interval.start + interval.length;
    if length >= interval.start + from && end >= length {
        found.what = if end == length { Happens::CLIP_ENDS | Happens::INTERVAL_ENDS } else { Happens::CLIP_ENDS };
        found.seconds = length - interval.start;
    }
    for (list, marks) in clip.marks().enumerate() {
        let bit = 1_u8.checked_shl(list as u32).unwrap_or(0);
        let place = |frames: f32| {
            let seconds = frames * SECONDS_A_FRAME;
            (if length > seconds { seconds } else { seconds - length }) - interval.start
        };
        for (at, frames) in marks.frames().enumerate() {
            let mut seconds = place(frames);
            if 0.0 > seconds {
                // the interval has gone past the clip's end by then
                seconds += length;
                if seconds > found.seconds && !similar(seconds, found.seconds) {
                    continue;
                }
            }
            if from > seconds || told & bit != 0 && (from == seconds || similar(seconds, from)) {
                // behind already: it comes again only in a clip that goes round
                if seconds + length > found.seconds || !repeats {
                    continue;
                }
                seconds += length;
            }
            if seconds > found.seconds && !similar(seconds, found.seconds) {
                break;
            }
            if seconds == found.seconds {
                found.what |= Happens::MARK;
                found.lists |= bit;
            } else {
                found.what = Happens::MARK;
                found.lists = bit;
            }
            found.seconds = seconds;
            found.mark = marks.mark(at);
            break;
        }
    }
    found
}

/// Search toward the start of the interval when playing in reverse.
/// A cut can cross the clip's end. Seek only as far as the nearer of
/// that seam and the interval's beginning. Keys at the cursor have
/// already been delivered, including either representation of frame 0.
fn previous_in<'a>(
    interval: Interval,
    length: f32,
    from: f32,
    first_and_finite: bool,
    lists: impl Iterator<Item = Marks<'a>>,
) -> Found {
    let seam = length - interval.start;
    let (seconds, what) = if seam > 0.0 && from > seam && !similar(from, seam) {
        (seam, Happens::CLIP_ENDS_BACKWARDS)
    } else {
        let boundary = if first_and_finite || interval.start == 0.0 {
            Happens::INTERVAL_ENDS | Happens::CLIP_ENDS_BACKWARDS
        } else {
            Happens::INTERVAL_ENDS
        };
        (0.0, boundary)
    };
    let mut found = Found { seconds, what, lists: 0, mark: Marks::NONE };
    for (list, marks) in lists.enumerate() {
        for (index, frame) in marks.frames().enumerate() {
            let time = frame * SECONDS_A_FRAME;
            let mut cursor = (if time >= length { time - length } else { time }) - interval.start;
            if cursor < 0.0 {
                cursor += length;
            }
            if cursor >= from || similar(cursor, from) || cursor < found.seconds {
                continue;
            }
            if cursor > found.seconds {
                found = Found { seconds: cursor, what: Happens::MARK, lists: 0, mark: Marks::NONE };
            }
            found.what |= Happens::MARK;
            found.lists |= 1_u8.checked_shl(list as u32).unwrap_or(0);
            found.mark = marks.mark(index);
        }
    }
    found
}

/// When a lexeme gets to a place of its interval.
struct Arrives {
    time: GameTime,
    seconds: f32,
    /// Its speed goes the other way at that time, or before it gets there.
    turns: Turns,
}

impl Arrives {
    /// As what happens to a lexeme that is `share` times slower than the one whose speed it goes by.
    fn at(self, found: Found, interval: u32, share: f32) -> Event {
        Event {
            time: self.time,
            what: match self.turns {
                Turns::No => found.what,
                Turns::There => found.what | Happens::TURNS,
                Turns::Before => Happens::TURNS,
            },
            interval,
            seconds: self.seconds / share,
            lists: found.lists,
            mark: found.mark,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Turns {
    No,
    There,
    Before,
}

fn sign(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if 0.0 > x {
        -1.0
    } else {
        0.0
    }
}

/// When a lexeme that is `from` seconds into its interval at `now` is `to` seconds in (0x3B6F60).
fn arrives<L: Lexeme>(lexeme: L, now: GameTime, from: f32, to: f32) -> Option<Arrives> {
    let there = |time| Some(Arrives { time, seconds: to, turns: Turns::No });
    let milliseconds = |seconds: f32| floor(seconds * 1000.0) as u32;
    let not_before = |time: GameTime| GameTime(time.0.max(now.0));
    let Some(speed) = lexeme.speed() else { return there(now.after(milliseconds(to - from))) };
    match speed.kind() {
        Kind::Steady(steady) if steady.speed == 0.0 => None,
        Kind::Steady(steady) if steady.since.0 > now.0 => {
            there(not_before(steady.since.after(milliseconds((to - steady.at) / steady.speed))))
        }
        Kind::Steady(steady) => there(not_before(now.after(milliseconds((to - from) / steady.speed)))),
        Kind::Changing(_) if from == to => there(now),
        Kind::Changing(change) => {
            const STEP: u32 = 10;
            let first = now.elapsed(change.starts) / STEP;
            let mut way = sign(speed::at(speed, now));
            let mut at = from;
            let mut step = first;
            let end = change.ends();
            loop {
                let start = change.starts.after(step.wrapping_mul(STEP));
                let speed = speed::at(speed, start.after(STEP));
                if way == 0.0 {
                    way = sign(speed);
                }
                let turns = way != 0.0 && 0.0 >= sign(speed) * way;
                let by = speed * 0.01;
                if to > at && at + by >= to || at > to && to >= at + by {
                    let time = start.after(floor((to - at) / by * 10.0) as u32);
                    let turns = if turns { Turns::There } else { Turns::No };
                    return Some(Arrives { time: not_before(time), seconds: to, turns });
                }
                if turns {
                    let midpoint = start.after(STEP / 2);
                    // The speed can still have its old sign at the predicted
                    // midpoint. Replaying a second turn in that millisecond
                    // moves the cursor by half a step on each search without
                    // advancing time. The end of this step has the new sign.
                    let time = if midpoint.0 > now.0 { midpoint } else { start.after(STEP) };
                    return Some(Arrives { time, seconds: by * 0.5 + at, turns: Turns::Before });
                }
                // Once the transition has finished its target is a constant speed.
                // A step that stands still or moves away cannot ever reach this mark.
                if start.0 >= end.0 && (at + by == at || (to > at) != (by > 0.0)) {
                    return None;
                }
                at += by;
                step += 1;
            }
        }
    }
}

/// What a lexeme comes to next in an interval, from a place in it on and what is right there, looking forwards whatever its
/// speed is (0x3B42F0).
pub(crate) fn ahead<L: Lexeme>(lexeme: L, interval: u32, seconds: f32, now: GameTime) -> Option<Event> {
    let driving = lexeme.driver().unwrap_or(lexeme);
    let share = driving.interval(interval).length / lexeme.interval(interval).length;
    let found = {
        let pin = lexeme.clip(interval);
        let repeats = lexeme.playback() == Playback::Repeats;
        next_in(lexeme.interval(interval), Clip::new(pin.as_ref()), repeats, seconds, 0)
    };
    let arrives = arrives(driving, now, share * seconds, found.seconds * share)?;
    Some(arrives.at(found, interval, share))
}

/// The start of a lexeme, and with it what is at the very place it starts at: a mark, the end of its interval or its clip
/// (0x3B4800, for a lexeme that starts).
fn starting<L: Lexeme>(lexeme: L, start: Event, told: u8) -> Event {
    if lexeme.is_driven() {
        return start;
    }
    let interval = lexeme.interval(start.interval);
    let seconds = if start.seconds > interval.length { interval.length } else { start.seconds };
    let start = Event { seconds, ..start };
    let driving = lexeme.driver().unwrap_or(lexeme);
    // one that plays backwards starts with nothing but its start
    if driving.speed().is_some_and(|speed| 0.0 > speed::at(speed, start.time)) {
        return start;
    }
    let share = driving.interval(start.interval).length / interval.length;
    let pin = lexeme.clip(start.interval);
    let playback = lexeme.playback();
    let found = next_in(interval, Clip::new(pin.as_ref()), playback == Playback::Repeats, seconds, told);
    let arrives = arrives(driving, start.time, share * seconds, found.seconds * share);
    let Some(there) = arrives.filter(|there| there.time == start.time) else { return start };
    let there = there.at(found, start.interval, share);
    let what = there.what;
    let mut event = Event { what: start.what | what, lists: there.lists & !told, ..there };
    if what.has(Happens::INTERVAL_ENDS) {
        let next = event.interval + 1;
        event.interval = if next == lexeme.intervals() { lexeme.repeats_from() } else { next };
        event.seconds = 0.0;
    }
    // the original's way, kept: without a mark there, a lexeme that starts at its end is not over with it
    if event.lists != 0 && playback == Playback::Ends && what.has(Happens::CLIP_ENDS) {
        event.what |= Happens::LEXEME_ENDS;
    }
    event
}

/// What a lexeme's clips come to after `last` (0x3B4800).
fn after<L: Lexeme>(lexeme: L, last: Event, told: u8) -> Option<Event> {
    let playback = lexeme.playback();
    let record = lexeme.record();
    if playback == Playback::Stays && (record.stays || last.what.has(Happens::CLIP_ENDS)) || lexeme.is_driven() {
        return None;
    }
    let driving = lexeme.driver().unwrap_or(lexeme);
    let speed_at = |time| driving.speed().map_or(1.0, |speed| speed::at(speed, time));
    let mut event = last;
    let mut stood = Some(record.seconds);
    let mut same_time = SameTime::default();
    loop {
        let before = event.time;
        let interval = lexeme.interval(event.interval);
        if event.seconds > interval.length {
            event.seconds = interval.length;
        }
        let mut speed = speed_at(before);
        if speed == 0.0 {
            speed = speed_at(before.after(1));
            if speed == 0.0 {
                return None;
            }
        }
        let forwards = speed >= 0.0;
        // the event may be ahead of where the lexeme is, never behind it
        let stands = match stood.take() {
            Some(stood) if forwards && event.seconds >= stood || !forwards && stood >= event.seconds => stood,
            _ => event.seconds,
        };
        // where the lexeme that drives this one is by then
        let share = driving.interval(event.interval).length / interval.length;
        let found = {
            let pin = lexeme.clip(event.interval);
            let clip = Clip::new(pin.as_ref());
            if forwards {
                next_in(interval, clip, playback == Playback::Repeats, event.seconds, told)
            } else {
                let terminal = event.interval == 0 && playback != Playback::Repeats;
                previous_in(interval, clip.seconds(), event.seconds, terminal, clip.marks())
            }
        };
        let arrives = arrives(driving, before, share * stands, found.seconds * share)?;
        event = arrives.at(found, event.interval, share);
        if event.what.has(Happens::INTERVAL_ENDS) {
            (event.interval, event.seconds) = if forwards {
                let next = event.interval + 1;
                (if next == lexeme.intervals() { lexeme.repeats_from() } else { next }, 0.0)
            } else {
                let next = match event.interval.checked_sub(1) {
                    Some(next) if next >= lexeme.repeats_from() => next,
                    _ => lexeme.intervals() - 1,
                };
                (next, lexeme.interval(next).length)
            };
        }
        if event.time != before {
            break;
        }
        // of this very moment only what was not heard yet is left to tell
        event.lists &= !told;
        if event.lists != 0 {
            event.what = Happens::MARK;
            break;
        }
        // A mark rounded down to this millisecond would immediately be consumed
        // by the queue, without dispatch. Its next search starts at the record
        // again. An interval boundary continues at the new interval's endpoint.
        if event.what.has(Happens::MARK) {
            stood = Some(record.seconds);
        }
        if same_time.repeated(event.interval, event.seconds, stood.is_some()) {
            return None;
        }
    }
    if playback == Playback::Ends && event.what.has(Happens::CLIP_ENDS | Happens::CLIP_ENDS_BACKWARDS) {
        event.what |= Happens::LEXEME_ENDS;
    }
    Some(event)
}

/// A zero-time search can cross several cuts and marks. At a fixed time the
/// interval, cursor and choice of origin determine the entire next step.
/// Brent's cycle detection needs one saved cursor and no allocation. A cycle
/// has no future event (for example reversing at the end of a single cut).
#[derive(Default)]
struct SameTime {
    cursor: Option<(u32, u32, bool)>,
    span: usize,
    left: usize,
}

impl SameTime {
    fn repeated(&mut self, interval: u32, seconds: f32, from_record: bool) -> bool {
        let cursor = Some((interval, seconds.to_bits(), from_record));
        if self.cursor == cursor {
            return true;
        }
        if self.left == 0 {
            self.cursor = cursor;
            self.span = self.span.saturating_mul(2).max(1);
            self.left = self.span;
        }
        self.left -= 1;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coincident_clip_and_weight_events_are_reported_together() {
        let time = GameTime(5257);
        let clip = Event { time, what: Happens::MARK, interval: 2, seconds: 0.25, lists: 1, mark: 0 };
        let fade = Due { time, what: Happens::WEIGHTS_REST };
        let mut events = Events { clips: Some(clip), weights: Some(fade) };
        assert_eq!(events.next(), Next::Both(clip, fade));
        assert_eq!(events.next().due(), Some(Due { time, what: Happens::MARK | Happens::WEIGHTS_REST }));
        events.weights = Some(Due { time: time.after(1), ..fade });
        assert_eq!(events.next(), Next::Clips(clip));
        events.clips = None;
        assert!(matches!(events.next(), Next::Weights(_)));
        events.weights = None;
        assert_eq!(events.next().due(), None);
    }

    #[test]
    fn reverse_cuts_stop_at_the_preceding_seam_or_start() {
        let cut = Interval { start: 0.75, length: 0.5 };
        let previous = |from, finite| previous_in(cut, 1.0, from, finite, core::iter::empty());
        let seam = previous(0.5, false);
        assert_eq!((seam.seconds, seam.what), (0.25, Happens::CLIP_ENDS_BACKWARDS));
        let begin = previous(seam.seconds, false);
        assert_eq!((begin.seconds, begin.what), (0.0, Happens::INTERVAL_ENDS));
        let end = previous(0.125, true);
        assert_eq!((end.seconds, end.what), (0.0, Happens::INTERVAL_ENDS | Happens::CLIP_ENDS_BACKWARDS));
    }

    #[test]
    fn reverse_plays_coincident_marks_once_in_descending_order() {
        let mut bytes = [0; 28 + 44 + 3 * 5];
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&20u32.to_le_bytes());
        bytes[60..64].copy_from_slice(&3u32.to_le_bytes());
        bytes[64..68].copy_from_slice(&12u32.to_le_bytes());
        bytes[72..75].copy_from_slice(&[1, 3, 5]);
        for (frame, time) in bytes[75..].chunks_exact_mut(4).zip([0_f32, 6., 24.]) {
            frame.copy_from_slice(&time.to_le_bytes());
        }
        let clip = Clip::new(&bytes);
        let full = Interval { start: 0.0, length: 1.0 };
        let previous = |from| previous_in(full, 1.0, from, true, clip.marks().chain(clip.marks()));
        let later = previous(1.0);
        let earlier = previous(later.seconds);
        let start = previous(earlier.seconds);
        assert_eq!((later.lists, later.mark), (3, 5));
        assert_eq!((earlier.lists, earlier.mark), (3, 3));
        assert_eq!((start.lists, start.mark), (3, 1));
        assert_eq!(start.what, Happens::INTERVAL_ENDS | Happens::CLIP_ENDS_BACKWARDS | Happens::MARK);
    }

    #[test]
    fn detect_same_millisecond_cycles_without_limiting_valid_cuts() {
        let mut search = SameTime::default();
        for interval in 0..512 {
            assert!(!search.repeated(interval, 0.0, false));
        }
        assert!(!search.repeated(511, 0.0, true));
        assert!(!search.repeated(511, 0.2, true));
        for cycle in 1..=32 {
            let mut search = SameTime::default();
            assert!((0..4 * cycle).any(|at| search.repeated(at % cycle, 0.17, false)));
        }
    }
}
