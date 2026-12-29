//! A tree in a world. What a world says of it, bit for bit, is `world_frame::animation`; here is what of a lexeme goes
//! into it, and what a game makes of that again.
//!
//! A world has no addresses. An object is said as which one it is, a clip as its number, a driver as whose it is: the
//! player whom the tree is for finds them again ([`bound`]). Until then a lexeme does not know how long its clip is.

use engine_math::{GameTime, Vec3};
use world_frame::animation::{self as world, Fade, Optional, Small};

use crate::blend::{Blend, Gone, between};
use crate::clip::{Clip, Marks};
use crate::events::{Due, Event, Events, Happens};
use crate::lexeme::{Interval, Lexeme, Movement, Record};
use crate::weight::{Kind, Weight};

/// The moment a kept tree's times count from (0x395AAA, 0x395B9C): how old it is says nothing of the match's time.
pub const CLOCK: GameTime = GameTime(1_000_000_000);

/// How long the changes take that a world tells by what they are for: settings of the game's, the same in every game of a
/// match. All others take [`SLOW`].
#[derive(Clone, Copy, Debug)]
pub struct Lengths {
    pub jump_prepares: f32,
    pub short_jump: f32,
}

/// 0x921804
pub const SLOW: f32 = 0.3;

impl Lengths {
    /// How a change goes, as a world tells it (0x396310); none for one that is slow at both ends. The game has no word for
    /// those and calls what is not there (0xA23DC4).
    pub fn fade(self, blend: Blend) -> Option<Fade> {
        match blend {
            Blend::Instant => Some(Fade::AtOnce),
            Blend::Linear { seconds } if seconds == self.jump_prepares => Some(Fade::JumpPrepares),
            Blend::Linear { seconds } if seconds == self.short_jump => Some(Fade::ShortJump),
            Blend::Linear { .. } => Some(Fade::Slow),
            Blend::Soft { .. } => None,
        }
    }

    /// And as it goes again (0x3A8A00): how long it takes, none for one at once.
    pub fn seconds(self, fade: Fade) -> Option<f32> {
        match fade {
            Fade::AtOnce => None,
            Fade::JumpPrepares => Some(self.jump_prepares),
            Fade::ShortJump => Some(self.short_jump),
            Fade::Slow => Some(SLOW),
        }
    }
}

/// Where a lexeme is (0x396410). A clip's length is told by the clip: only whether the interval has gone past it is said.
pub fn state(record: &Record) -> world::State {
    world::State {
        interval: Small::low(record.interval),
        before: Small::low(record.before),
        seconds: record.seconds,
        weight: record.weight,
        past: record.past != 0.0,
        stays: record.stays,
    }
}

/// What it comes to (0x396530). A lexeme's start has no bit: whoever saves a tree has let it go on, and so its lexemes
/// have started.
pub fn events(events: Events) -> world::Events {
    let clips = events.clips.map(|event| world::ClipEvent {
        what: Small::low(u32::from(event.what.0 >> 1)),
        time: event.time.0,
        interval: Small::low(event.interval),
        seconds: event.seconds,
        lists: Small::low(event.lists.into()),
        mark: Optional::low((event.mark != Marks::NONE).then_some(event.mark.into())),
    });
    let weights = events.weights.map(|settled| world::WeightEvent {
        time: settled.time.0,
        rests: settled.what.has(Happens::WEIGHTS_REST),
        ends: settled.what.has(Happens::LEXEME_ENDS),
    });
    world::Events { clips, weights }
}

/// What a world says of its clips' events and its weights' again.
pub fn events_of(said: world::Events) -> Events {
    let clips = said.clips.map(|event| Event {
        time: GameTime(event.time),
        what: Happens((event.what.get() << 1) as u16),
        interval: event.interval.get(),
        seconds: event.seconds,
        lists: event.lists.get() as u8,
        mark: event.mark.get().map_or(Marks::NONE, |mark| mark as u8),
    });
    let happens = |is, what| if is { what } else { Happens(0) };
    let weights = said.weights.map(|event| Due {
        time: GameTime(event.time),
        what: happens(event.rests, Happens::WEIGHTS_REST) | happens(event.ends, Happens::LEXEME_ENDS),
    });
    Events { clips, weights }
}

/// Of how a lexeme has moved its object only the place of its clip's first bone is said (0x397567): where that was as
/// the object was last set, or, while the weights change, the last time. What it gathered until then is given up, by who
/// saves the tree as by who reads it, so that both go on alike.
pub fn moved(movement: Movement) -> ([f32; 3], Movement) {
    match movement {
        Movement::From(place) => (place.to_array(), movement),
        Movement::Gathered { last, .. } => (last.to_array(), Movement::Gathered { last, sum: Vec3::ZERO }),
    }
}

/// Where a lexeme is again (0x3A9C26). It gathers what it moves as long as its weights have an event to come. How long its
/// clip is it learns as it is [`bound`].
///
/// One that stays at its end is said to be as far in its clip as in its interval, wherever that starts: the original's way,
/// kept.
pub fn record_of(state: world::State, weights_change: bool, moved: [f32; 3]) -> Record {
    let place = Vec3::from_array(moved);
    Record {
        movement: if weights_change {
            Movement::Gathered { last: place, sum: Vec3::ZERO }
        } else {
            Movement::From(place)
        },
        interval: state.interval.get(),
        before: state.before.get(),
        seconds: state.seconds,
        weight: state.weight,
        clip_seconds: if state.stays { state.seconds } else { f32::MAX },
        past: if state.past { f32::MAX } else { 0.0 },
        stays: state.stays,
    }
}

/// It has its clips again, and is where they say (0x39594F).
pub fn bound<L: Lexeme>(lexeme: L) {
    let mut record = lexeme.record();
    let length = lexeme.clip_length(record.interval);
    if record.past != 0.0 {
        record.past = length;
    }
    if !record.stays {
        record.find_in_clip(lexeme.playing().start, length);
    }
    lexeme.set_record(record);
}

/// It is on its way out of the pose: the last of its weights that counts ends at nothing (0x3A9C5A). Those behind one that
/// is nothing now do not count.
pub fn leaves<L: Lexeme>(lexeme: L, now: GameTime) -> bool {
    let mut leaves = false;
    let mut all = 1.0;
    for weight in (0..lexeme.weights()).map(|at| lexeme.weight(at)) {
        leaves = rests_at(weight) == 0.0;
        all *= weighs(weight, now);
        if all == 0.0 {
            break;
        }
    }
    leaves
}

/// What a weight of a world comes to in the end.
fn rests_at<W: Weight>(weight: W) -> f32 {
    match weight.kind() {
        Kind::Steady(weight) => weight,
        Kind::Changing(change) => rests_at(change.to),
        Kind::Joined(_) => panic!("{JOINED}"),
    }
}

/// What it is at a moment. The tree keeps its changes, also one that is over: the next tick takes that out.
fn weighs<W: Weight>(weight: W, now: GameTime) -> f32 {
    match weight.kind() {
        Kind::Steady(weight) => weight,
        Kind::Changing(change) => match change.gone(now) {
            Gone::All => weighs(change.to, now),
            Gone::Part(part) => between(weighs(change.from, now), weighs(change.to, now), part),
        },
        Kind::Joined(_) => panic!("{JOINED}"),
    }
}

const JOINED: &str = "a world joins no weights";

/// Tells of each lexeme, given in the order they go on in, whom it goes in step with (0x3A9EF7): the first of its group,
/// but one that stays at its end goes on no more.
pub fn in_step<L: Lexeme>(in_time: impl Iterator<Item = L>, mut follows: impl FnMut(L, L)) {
    let mut first: Option<L> = None;
    for lexeme in in_time {
        match first.filter(|first| first.group() == lexeme.group()) {
            None => first = Some(lexeme),
            Some(first) if lexeme.group().is_some() && !lexeme.record().stays => follows(lexeme, first),
            Some(_) => {}
        }
    }
}

/// Which of its clip's intervals one of a lexeme's is, of as many as the lexeme has (0x396930).
pub fn nth(interval: Interval, clip: Clip<'_>, count: u32) -> Option<u32> {
    (0..count).find(|&nth| clip.interval(nth) == interval)
}
