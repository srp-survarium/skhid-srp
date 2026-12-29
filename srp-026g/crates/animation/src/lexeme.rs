//! What plays: a lexeme, some clips one after another with a speed and weights of its own.

use engine_math::{GameTime, Vec3};

use crate::clip::{Clip, FRAMES_A_SECOND, SECONDS_A_FRAME};
use crate::events::{Due, Events, Happens};
use crate::kept_within;
use crate::order::Identity;
use crate::speed::{self, Before, Kind, Speed};
use crate::weight::{self, Weight};

/// A part of a clip: where in the clip it starts and how long it is, in seconds. It may go past the clip's end and on
/// from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub start: f32,
    pub length: f32,
}

impl Interval {
    /// The intervals a clip is cut into, in order (0x394E20): from each cut to the next, and from the last one past the
    /// clip's end to the first.
    pub fn of(clip: Clip<'_>) -> impl ExactSizeIterator<Item = Self> + '_ {
        let cuts = clip.cuts();
        let count = cuts.as_ref().map_or(1, ExactSizeIterator::len);
        (0..count).map(move |at| {
            let length = clip.seconds();
            let Some(mut frames) = cuts.clone() else { return Self { start: 0.0, length } };
            let first = frames.clone().next().expect("a cut");
            let start = frames.nth(at).expect("one of the cuts");
            let length = match frames.next() {
                Some(end) => (end - start) * SECONDS_A_FRAME,
                None => (first - start) * SECONDS_A_FRAME + length,
            };
            Self { start: start * SECONDS_A_FRAME, length }
        })
    }
}

/// What a lexeme does at the end of its last clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Playback {
    /// It goes on with the first of those that repeat.
    Repeats,
    /// It stays there.
    Stays,
    /// It is over.
    Ends,
}

/// How a lexeme's clip has moved its object since that was last set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Movement {
    /// With steady weights: from where the clip's first bone was.
    From(Vec3),
    /// While weights change it is gathered as time goes; `last` is where the first bone was the last time.
    Gathered { last: Vec3, sum: Vec3 },
}

impl Movement {
    /// Initial origin and every later reset use exactly the same clip sample.
    pub fn origin(clip: Clip<'_>, seconds: f32, gathers: bool) -> Self {
        let place = clip.root().place(seconds * FRAMES_A_SECOND);
        if gathers { Self::Gathered { last: place, sum: Vec3::ZERO } } else { Self::From(place) }
    }
}

/// Where a lexeme is.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub movement: Movement,
    /// Which of its intervals plays, and which one did before it.
    pub interval: u32,
    pub before: u32,
    /// How far into the interval.
    pub seconds: f32,
    pub weight: f32,
    /// How far into the clip.
    pub clip_seconds: f32,
    /// The clip's length once the interval has gone past its end.
    pub past: f32,
    /// It has come to the end and stays there.
    pub stays: bool,
}

/// How a lexeme's record begins, in a new tree or after a change of what plays.
#[derive(Clone, Copy, Debug)]
pub struct Begins {
    pub time: GameTime,
    /// What happens to it right then.
    pub what: Happens,
    pub interval: u32,
    pub before: u32,
    pub seconds: f32,
    pub past: f32,
    pub weight: f32,
    pub stays: bool,
    /// The lists of its clip whose marks of this very moment were heard already, a bit each.
    pub told: u8,
}

impl Begins {
    /// Writes the record of a lexeme that has its operands (0x3B0F70). What its clip moves counts from its first event on.
    pub fn record<L: Lexeme>(self, lexeme: L) {
        let Self { time, what, interval, before, seconds, past, weight, stays, told } = self;
        let clip_seconds = lexeme.interval(interval).start + seconds;
        let movement = Movement::From(Vec3::ZERO);
        let mut record = Record { movement, interval, before, seconds, weight, clip_seconds, past, stays };
        let length = lexeme.clip_length(interval);
        if lexeme.playback() == Playback::Repeats && clip_seconds >= length {
            record.clip_seconds -= length;
            record.past = length;
        }
        lexeme.set_record(record);
        lexeme.set_events(Events::first(lexeme, time, what, told));
    }
}

/// What a time that is not the match's own is asked with: for a lexeme whose clip is moved by something else (how far a
/// gun is lifted by its recoil).
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    pub length: f32,
    pub seconds: f32,
    pub since: GameTime,
    pub now: GameTime,
    pub to: GameTime,
    pub speed: f32,
}

/// A lexeme in a tree. Where one names another it is one of the same tree.
pub trait Lexeme: Identity + PartialEq {
    type Speed: Speed;
    type Weight: Weight;
    /// A clip whose bytes stay where they are while this lives.
    type Clip: AsRef<[u8]>;

    /// Its speed, none for that of the match.
    fn speed(self) -> Option<Self::Speed>;
    fn set_speed(self, speed: Self::Speed);
    fn drop_speed(self);

    fn weights(self) -> usize;
    fn weight(self, at: usize) -> Self::Weight;
    fn set_weight(self, at: usize, weight: Self::Weight);
    fn drop_weight(self, at: usize);

    /// What something else says its weight is, before its own.
    fn driven_weight(self, now: GameTime) -> Option<f32>;
    fn is_driven(self) -> bool;
    /// How far into its interval something else says it is.
    fn driven_seconds(self, asked: Asked) -> Option<f32>;

    /// The clip of an interval.
    fn clip(self, at: u32) -> Self::Clip;

    /// Another lexeme whose time it takes, its own interval stretched to that one's.
    fn driver(self) -> Option<Self>;
    fn leave_driver(self);
    /// Next in time order, with synchronized nodes adjacent.
    fn next_in_time(self) -> Option<Self>;

    /// It is on its way out of the pose.
    fn leaves(self) -> bool;

    fn record(self) -> Record;
    fn set_record(self, record: Record);

    fn gathers(self) -> bool {
        matches!(self.record().movement, Movement::Gathered { .. })
    }

    /// The two iterators and their cached minimum. Only advancing the queue changes them.
    fn events(self) -> Events;
    fn set_events(self, events: Events);
    fn due(self) -> Option<Due> {
        self.events().next().due()
    }

    /// The interval that plays.
    fn playing(self) -> Interval {
        self.interval(self.record().interval)
    }

    /// How long the clip of an interval is.
    fn clip_length(self, at: u32) -> f32 {
        Clip::new(self.clip(at).as_ref()).seconds()
    }
}

/// Where the first bone of a lexeme's clip is.
fn root<L: Lexeme>(lexeme: L, record: &Record) -> Vec3 {
    Clip::new(lexeme.clip(record.interval).as_ref()).root().place(record.clip_seconds * FRAMES_A_SECOND)
}

impl Record {
    /// Where in the clip it is, by where in the interval (0x39FFD0).
    pub(crate) fn find_in_clip(&mut self, start: f32, length: f32) {
        self.clip_seconds = kept_within(self.seconds + start - self.past, length);
    }

    /// It starts: what its clip moves counts from where that is now.
    pub(crate) fn start_moving<L: Lexeme>(&mut self, lexeme: L) {
        let place = root(lexeme, self);
        self.movement = match self.movement {
            Movement::From(_) => Movement::From(place),
            Movement::Gathered { last, .. } => Movement::Gathered { last, sum: place },
        };
    }

    /// Its object is set anew: what its clip moves counts from here on (0x39F450).
    pub(crate) fn move_anew<L: Lexeme>(&mut self, lexeme: L) {
        let clip = lexeme.clip(self.interval);
        let gathers = matches!(self.movement, Movement::Gathered { .. });
        self.movement = Movement::origin(Clip::new(clip.as_ref()), self.clip_seconds, gathers);
    }
}

/// How far into its interval a lexeme is that goes on from there at a speed, by the match's time or what drives it.
fn step<L: Lexeme>(lexeme: L, before: Before, since: GameTime, now: GameTime, to: GameTime, speed: f32) -> f32 {
    let asked = Asked { length: lexeme.interval(0).length, seconds: before.seconds, since, now, to, speed };
    let seconds = lexeme.driven_seconds(asked).unwrap_or_else(|| speed::gone_on(before.seconds, since, to, speed));
    kept_within(seconds, before.length)
}

/// The steps a changing speed is followed in.
const STEP: u32 = 10;

/// The times from one to another a step apart, the last one with what is left: nought when they come out even.
fn steps(from: GameTime, to: GameTime) -> impl Iterator<Item = (GameTime, GameTime)> {
    let whole = to.elapsed(from) / STEP;
    (0..=whole).map(move |at| {
        let start = from.after(at * STEP);
        (start, if at < whole { start.after(STEP) } else { to })
    })
}

/// How far into its interval a lexeme gets by its own speed (0x3B3A70).
fn go_on<L: Lexeme>(lexeme: L, record: &Record, from: GameTime, to: GameTime) -> f32 {
    let length = lexeme.interval(record.interval).length;
    let before = Before { time: from, seconds: record.seconds, length };
    match lexeme.speed().map(Speed::kind) {
        None => step(lexeme, before, from, from, to, 1.0),
        // a steady speed counts from when it began
        Some(Kind::Steady(steady)) => {
            step(lexeme, Before { seconds: steady.at, ..before }, steady.since, from, to, steady.speed)
        }
        Some(Kind::Changing(_)) => {
            steps(from, to).fold(before.seconds, |seconds, (start, end)| go_a_step(lexeme, seconds, length, start, end))
        }
    }
}

fn go_a_step<L: Lexeme>(lexeme: L, seconds: f32, length: f32, start: GameTime, end: GameTime) -> f32 {
    let before = Before { time: start, seconds, length };
    let speed = speed::settled(lexeme, end, before);
    step(lexeme, before, start, start, end, speed)
}

/// A lexeme whose weights are steady goes on (0x3A00C0).
fn go_on_alone<L: Lexeme>(lexeme: L, from: GameTime, to: GameTime) {
    let weight = weight::settled(lexeme, to);
    let mut record = lexeme.record();
    record.weight = weight;
    if !record.stays {
        record.seconds = match lexeme.driver() {
            None => go_on(lexeme, &record, from, to),
            Some(driver) => {
                let driving = driver.record();
                let share = lexeme.interval(record.interval).length / driver.interval(driving.interval).length;
                share * driving.seconds
            }
        };
        record.find_in_clip(lexeme.interval(record.interval).start, lexeme.clip_length(record.interval));
    }
    lexeme.set_record(record);
}

/// A lexeme whose weights change goes on, and so does what it has moved its object by (0x39F860).
fn gather<L: Lexeme>(lexeme: L, now: GameTime, seconds: f32) {
    let weight = weight::settled(lexeme, now);
    let mut record = lexeme.record();
    record.weight = weight;
    // The length and the displacement come from the same clip. One pin
    // covers both reads and is dropped before we can call another driver.
    let pin = lexeme.clip(record.interval);
    let clip = Clip::new(pin.as_ref());
    if !record.stays {
        record.seconds = seconds;
        record.find_in_clip(lexeme.interval(record.interval).start, clip.seconds());
    }
    if let Movement::Gathered { last, sum } = record.movement {
        let place = clip.root().place(record.clip_seconds * FRAMES_A_SECOND);
        record.movement = Movement::Gathered { last: place, sum: sum + (place - last) };
    }
    lexeme.set_record(record);
}

/// A lexeme goes on from one time to another, and with it those in step with it (0x3A0190). Is one of them changing its
/// weight, they go in steps, so that what they move their object by has the weights of its time.
pub fn go_on_in_step<L: Lexeme>(lexeme: L, others: impl Iterator<Item = L> + Clone, from: GameTime, to: GameTime) {
    let own = lexeme.gathers();
    if own || others.clone().any(Lexeme::gathers) {
        let record = lexeme.record();
        let length = lexeme.interval(record.interval).length;
        steps(from, to).fold(record.seconds, |seconds, (start, end)| {
            let seconds = go_a_step(lexeme, seconds, length, start, end);
            if own {
                gather(lexeme, end, seconds);
            }
            for other in others.clone().filter(|&other| other.gathers()) {
                gather(other, end, other.playing().length / length * seconds);
            }
            seconds
        });
    }
    if !own {
        go_on_alone(lexeme, from, to);
    }
    for other in others.filter(|&other| !other.gathers()) {
        go_on_alone(other, from, to);
    }
}
