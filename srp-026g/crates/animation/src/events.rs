//! What a lexeme comes to and when: the end of a clip, a mark in it, a weight that is at rest.

use core::cmp::Ordering;
use core::ops::{BitOr, BitOrAssign};

use engine_math::{GameTime, floor};

use crate::blend::Change;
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

/// What is next in an interval played backwards: ours ([`Looks::Along`]). A cut can cross the clip's end: this goes as far as
/// the nearer of that seam and the interval's start. What is at `from` is behind already, a mark at frame 0 in either of its
/// two places.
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
enum Reaches {
    /// Then; its speed may go the other way in the same step.
    Then { time: GameTime, turns: bool },
    /// Its speed goes the other way first, in a step of its change that gets it on by `by`: `seconds` in, in the middle.
    TurnsFirst { middle: GameTime, end: GameTime, by: f32, seconds: f32 },
    /// It stands still before, or goes away from it for good.
    Never,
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

/// When a lexeme that is `from` seconds into its interval at `now` is `to` seconds in (0x3B6F60, 0x3B6C00).
fn reaches<L: Lexeme>(lexeme: L, now: GameTime, from: f32, to: f32) -> Reaches {
    let then = |time| Reaches::Then { time, turns: false };
    let milliseconds = |seconds: f32| floor(seconds * 1000.0) as u32;
    let Some(speed) = lexeme.speed() else { return then(now.after(milliseconds(to - from))) };
    match speed.kind() {
        Kind::Steady(steady) if steady.speed == 0.0 => Reaches::Never,
        Kind::Steady(steady) if steady.since.0 > now.0 => {
            then(not_before(now, steady.since.after(milliseconds((to - steady.at) / steady.speed))))
        }
        Kind::Steady(steady) => then(not_before(now, now.after(milliseconds((to - from) / steady.speed)))),
        Kind::Changing(_) if from == to => then(now),
        Kind::Changing(change) => follow(speed, change, now, from, to),
    }
}

fn not_before(now: GameTime, time: GameTime) -> GameTime {
    GameTime(time.0.max(now.0))
}

/// The same while its speed changes: in steps of 10 ms from the change's start, each at the speed of its end (0x3B6C90).
fn follow<S: Speed>(speed: S, change: Change<S>, now: GameTime, from: f32, to: f32) -> Reaches {
    const STEP: u32 = 10;
    let mut start = change.starts.after(now.elapsed(change.starts) / STEP * STEP);
    let mut way = sign(speed::at(speed, now));
    let mut at = from;
    let mut goes = 0.0;
    let mut over = false;
    loop {
        if !over {
            goes = speed::at(speed, start.after(STEP));
            over = start.0 >= change.ends().0;
        }
        if way == 0.0 {
            way = sign(goes);
        }
        let turns = way != 0.0 && 0.0 >= sign(goes) * way;
        let by = goes * 0.01;
        if to > at && at + by >= to || at > to && to >= at + by {
            let time = start.after(floor((to - at) / by * 10.0) as u32);
            return Reaches::Then { time: not_before(now, time), turns };
        }
        if turns {
            let (middle, end) = (start.after(STEP / 2), start.after(STEP));
            return Reaches::TurnsFirst { middle, end, by, seconds: by * 0.5 + at };
        }
        // the change is over, so every step from here on is this one
        if over && (at + by == at || (to > at) != (by > 0.0)) {
            return Reaches::Never;
        }
        at += by;
        start = start.after(STEP);
    }
}

/// When a lexeme gets to a place of its interval, as a tree that is built asks it.
struct Arrives {
    time: GameTime,
    seconds: f32,
    /// Its speed goes the other way at that time, or before it gets there.
    turns: Turns,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Turns {
    No,
    There,
    Before,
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

/// [`reaches`] for a lexeme that is put into a tree: a turn whose moment is behind already is at the end of its step, and a place
/// that is never reached has no event.
fn arrives<L: Lexeme>(lexeme: L, now: GameTime, from: f32, to: f32) -> Option<Arrives> {
    Some(match reaches(lexeme, now, from, to) {
        Reaches::Then { time, turns } => Arrives { time, seconds: to, turns: if turns { Turns::There } else { Turns::No } },
        Reaches::TurnsFirst { middle, end, seconds, .. } => {
            Arrives { time: if middle.0 > now.0 { middle } else { end }, seconds, turns: Turns::Before }
        }
        Reaches::Never => return None,
    })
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

/// The original looks for what comes next and never comes back.
struct Endless;

/// Where a search looks for what comes next in an interval.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Looks {
    /// Ahead, also for a lexeme that plays backwards: the original's (0x3B4330 hands on the interval's length either way).
    /// So one that plays backwards comes to nothing but a turn of its speed. Without one the original hangs.
    Ahead,
    /// The way the lexeme plays, and a turn whose moment is behind already is at the end of its step: ours, where the
    /// original hangs.
    Along,
}

/// What a lexeme's clips come to after `last` (0x3B4800).
fn after<L: Lexeme>(lexeme: L, last: Event, told: u8) -> Option<Event> {
    let stays = lexeme.playback() == Playback::Stays;
    if stays && (lexeme.record().stays || last.what.has(Happens::CLIP_ENDS)) || lexeme.is_driven() {
        return None;
    }
    let look = |looks| search(lexeme, last, looks, told);
    look(Looks::Ahead).or_else(|Endless| look(Looks::Along)).unwrap_or(None)
}

fn search<L: Lexeme>(lexeme: L, last: Event, looks: Looks, told: u8) -> Result<Option<Event>, Endless> {
    let playback = lexeme.playback();
    let record = lexeme.record();
    let driving = lexeme.driver().unwrap_or(lexeme);
    let speed_at = |time| driving.speed().map_or(1.0, |speed| speed::at(speed, time));
    let now = last.time;
    let mut speed = speed_at(now);
    if speed == 0.0 {
        // it may be about to go
        speed = speed_at(now.after(1));
        if speed == 0.0 {
            return Ok(None);
        }
    }
    let forwards = speed >= 0.0;
    let mut event = last;
    let mut stood = Some(record.seconds);
    let mut rounds = Rounds::default();
    loop {
        let interval = lexeme.interval(event.interval);
        if event.seconds > interval.length {
            event.seconds = interval.length;
        }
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
            if forwards || looks == Looks::Ahead {
                next_in(interval, clip, playback == Playback::Repeats, event.seconds, told)
            } else {
                let terminal = event.interval == 0 && playback != Playback::Repeats;
                previous_in(interval, clip.seconds(), event.seconds, terminal, clip.marks())
            }
        };
        let to = found.seconds * share;
        let (time, what, seconds) = match reaches(driving, now, share * stands, to) {
            Reaches::Then { time, turns: false } => (time, found.what, to),
            Reaches::Then { time, turns: true } => (time, found.what | Happens::TURNS, to),
            Reaches::TurnsFirst { middle, seconds, .. } if middle.0 > now.0 => (middle, Happens::TURNS, seconds),
            Reaches::TurnsFirst { end, by, seconds, .. } => match looks {
                // The original turns now, half a step on, and looks again at the same speeds. Forwards that half step goes
                // back, further from what is next each time; backwards it goes there.
                Looks::Ahead if forwards => return Err(Endless),
                Looks::Ahead => (now, Happens::TURNS, creep(seconds, by, share, found.seconds)?),
                Looks::Along => (end, Happens::TURNS, seconds),
            },
            Reaches::Never => return Err(Endless),
        };
        event = Event {
            time,
            what,
            interval: event.interval,
            seconds: seconds / share,
            lists: found.lists,
            mark: found.mark,
        };
        if what.has(Happens::INTERVAL_ENDS) {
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
        if time != now {
            break;
        }
        // of this very moment only what was not heard yet is left to tell
        event.lists &= !told;
        if event.lists != 0 {
            event.what = Happens::MARK;
            break;
        }
        // A mark of this very millisecond is told no more: the queue asks what is after it, from where the lexeme is. An
        // interval's end goes on from the new interval's.
        if what.has(Happens::MARK) {
            stood = Some(record.seconds);
        }
        rounds.another((event.interval, event.seconds.to_bits(), stood.is_some()))?;
    }
    if playback == Playback::Ends && event.what.has(Happens::CLIP_ENDS | Happens::CLIP_ENDS_BACKWARDS) {
        event.what |= Happens::LEXEME_ENDS;
    }
    Ok(Some(event))
}

/// The original's rounds of half a step from `seconds` on, all but the last: the next one comes to the place that is next, or is
/// so near it that it looks past it.
fn creep(mut seconds: f32, by: f32, share: f32, place: f32) -> Result<f32, Endless> {
    /// The original is longer over this many rounds than a frame lasts.
    const MOST: f32 = 524_288.0;
    let to = place * share;
    if (to - seconds) / (by * 0.5) > MOST {
        return Err(Endless);
    }
    loop {
        let from = share * (seconds / share);
        if from + by >= to || similar(place, seconds / share) {
            return Ok(seconds);
        }
        let next = by * 0.5 + from;
        if next == seconds {
            return Err(Endless);
        }
        seconds = next;
    }
}

/// The rounds of a search within one millisecond. Where one starts decides all that follow, so a search that comes to where
/// it was goes round for ever. One place is kept, and a later one after twice as many rounds each time (Brent).
#[derive(Default)]
struct Rounds {
    kept: Option<(u32, u32, bool)>,
    span: u32,
    left: u32,
}

impl Rounds {
    fn another(&mut self, place: (u32, u32, bool)) -> Result<(), Endless> {
        if self.kept == Some(place) {
            return Err(Endless);
        }
        if self.left == 0 {
            self.kept = Some(place);
            self.span = if self.span == 0 { 1 } else { self.span * 2 };
            self.left = self.span;
        }
        self.left -= 1;
        Ok(())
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
    fn a_search_that_comes_to_where_it_was_ends() {
        let mut rounds = Rounds::default();
        for interval in 0..512 {
            assert!(rounds.another((interval, 0, false)).is_ok());
        }
        assert!(rounds.another((511, 0, true)).is_ok());
        assert!(rounds.another((511, 1, true)).is_ok());
        for cycle in 1..=32 {
            let mut rounds = Rounds::default();
            assert!((0..4 * cycle).any(|at| rounds.another((at % cycle, 17, false)).is_err()));
        }
    }
}
