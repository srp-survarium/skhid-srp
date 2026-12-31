//! The lexemes of a player together: they go on from one thing that happens to the next, and move their objects.

use alloc::vec::Vec;
use core::iter::successors;

use engine_math::{GameTime, Vec3};

use crate::events::{Happens, Next};
use crate::lexeme::{self, Lexeme, Movement, Playback, Record};
use crate::matrix::Matrix;
use crate::order::{self, Identity, Queue};
use crate::speed::{self, Speed};
use crate::weight;

/// How much time to hold the current pose after an absence. Only the
/// outermost update of an active tree can skip elapsed time. Move the
/// origins and pending events together to preserve the phase of a fade.
pub fn pause_elapsed(from: GameTime, to: GameTime, max_gap_ms: u32, depth: u16, count: usize) -> Option<u32> {
    (depth == 0 && count != 0 && from.after(max_gap_ms).0 <= to.0).then(|| to.elapsed(from))
}

/// What clips move: a player, the gun in their hands. A name, the engine's address of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectId(pub u32);

/// An object in a tree.
pub trait Object: Copy {
    fn id(self) -> ObjectId;
    fn set(self, stands: Matrix);
    /// Whether it is to be set anew, and where.
    fn is_moved(self) -> bool;
    fn be_moved(self, moved: bool);
    fn moved_to(self) -> Matrix;
    fn set_moved_to(self, stands: Matrix);
}

pub trait Tree {
    type Lexeme: Lexeme;
    type Object: Object;
    /// What somebody hears of a lexeme. It outlives it.
    type Heard;

    /// Up to when its lexemes have gone on.
    fn time(&self) -> GameTime;
    fn set_time(&mut self, time: GameTime);

    /// Its lexemes in the order they are mixed in.
    fn lexemes(&self) -> impl Iterator<Item = Self::Lexeme> + Clone + use<Self>;
    /// The first of them in the order they go on in: those in step with each other side by side, who leads them first.
    fn first_in_time(&self) -> Option<Self::Lexeme>;
    fn sort_in_time(&mut self);

    /// Its lexemes by what comes to them, the soonest first.
    fn queued(&self) -> usize;
    fn queue(&mut self) -> impl Queue<Node = Self::Lexeme> + '_;

    /// The current transform from A1, in the same record order as a pose query.
    fn stands(&self, id: ObjectId) -> Matrix;
    fn objects(&self) -> impl Iterator<Item = Self::Object> + Clone;

    fn hear(&self, lexeme: Self::Lexeme, said: Said) -> Self::Heard;
    /// Relink the lists, release the removed nodes, compact the records
    /// and holders and restore the event queue before returning.
    fn take_out(&mut self, removal: Removal);
}

/// Nodes leave either at a scheduled end or when their object leaves.
/// Both list traversals must use the same test.
#[derive(Clone, Copy)]
pub enum Removal {
    Finished(GameTime),
    Object(ObjectId),
}

impl Removal {
    pub fn removes(self, node: impl Lexeme) -> bool {
        match self {
            Self::Finished(now) => happens(node, now).has(Happens::LEXEME_ENDS),
            Self::Object(id) => node.object() == id,
        }
    }
}

/// What there is to hear of a lexeme.
#[derive(Clone, Copy, Debug)]
pub struct Said {
    pub what: Happens,
    /// The interval it is of, and how far into it; of an end of its weights alone there is no place.
    pub interval: u32,
    pub seconds: Option<f32>,
    pub clip_seconds: f32,
    pub speed: f32,
    /// Which lists of the clip have a mark there.
    pub lists: u8,
}

/// A moment something happened at, and what there is to hear of it.
pub struct Moment<H> {
    pub time: GameTime,
    pub heard: Vec<H>,
}

/// The lexemes that go on right after one, those in step with it.
fn in_step<L: Lexeme>(lexeme: L) -> impl Iterator<Item = L> + Clone {
    let group = lexeme.group();
    successors(lexeme.next_in_time(), |lexeme| lexeme.next_in_time())
        .take_while(move |other| group.is_some() && other.group() == group)
}

pub(crate) fn in_time<T: Tree>(tree: &T) -> impl Iterator<Item = T::Lexeme> + use<T> {
    successors(tree.first_in_time(), |lexeme| lexeme.next_in_time())
}

/// Every lexeme goes on from one time to another (0x3A0230).
fn go_on<T: Tree>(tree: &mut T, to: GameTime) {
    let from = tree.time();
    // one with a driver goes on with its driver
    for lexeme in in_time(tree).filter(|lexeme| lexeme.driver().is_none()) {
        lexeme::go_on_in_step(lexeme, in_step(lexeme), from, to);
    }
    tree.set_time(to);
}

/// An object of a tree.
fn object<T: Tree>(tree: &T, id: ObjectId) -> T::Object {
    tree.objects().find(|object| object.id() == id).expect("animation: an object of the tree")
}

/// An object is set to a place: its clips move it from there on (0x39F690).
pub fn set<T: Tree>(tree: &T, id: ObjectId, stands: Matrix) {
    if tree.queued() == 0 {
        return;
    }
    // An event may just have removed an active item. A queued placement
    // of that item is stale. Never write into the next holder's storage.
    let Some(holder) = tree.objects().find(|object| object.id() == id) else {
        return;
    };
    for lexeme in tree.lexemes().filter(|lexeme| lexeme.object() == id) {
        let mut record = lexeme.record();
        record.move_anew(lexeme);
        lexeme.set_record(record);
    }
    holder.set(stands);
}

/// What happens to a lexeme at a moment.
fn happens<L: Lexeme>(lexeme: L, now: GameTime) -> Happens {
    lexeme.due().filter(|due| due.time == now).map_or(Happens(0), |due| due.what)
}

/// A lexeme's steady speed counts from now on.
fn count_from_now<L: Lexeme>(lexeme: L, now: GameTime) {
    if let Some(speed) = lexeme.speed()
        && let speed::Kind::Steady(_) = speed.kind()
    {
        speed.count_from(now, lexeme.record().seconds);
    }
}

/// A lexeme starts: what its clip moves counts from where the clip is.
fn start<L: Lexeme>(lexeme: L, now: GameTime) {
    let speed_at = |time| lexeme.driver().unwrap_or(lexeme).speed().map_or(1.0, |speed| speed::at(speed, time));
    let mut speed = speed_at(now);
    if speed == 0.0 {
        speed = speed_at(now.after(1));
    }
    let mut record = lexeme.record();
    if speed >= 0.0 && record.seconds + lexeme.playing().start == lexeme.clip_length(record.interval) {
        record.clip_seconds = 0.0;
    }
    record.start_moving(lexeme);
    lexeme.set_record(record);
}

/// A lexeme comes to a clip's end, another interval, another way or steady weights (0x3A0360). Whether it has left who
/// it went in step with.
fn come_to<L: Lexeme>(lexeme: L, what: Happens, now: GameTime) -> bool {
    let mut record = lexeme.record();
    let stays = lexeme.playback() == Playback::Stays;
    let goes_on = what.has(Happens::INTERVAL_ENDS);
    let ends = what.has(Happens::CLIP_ENDS) || what.has(Happens::CLIP_ENDS_BACKWARDS);
    if what.has(Happens::CLIP_ENDS) {
        if stays {
            let last = lexeme.intervals() - 1;
            let start = lexeme.interval(last).start;
            record.past = lexeme.clip_length(last);
            record.seconds = record.past - start;
            record.clip_seconds = record.seconds + start;
        } else {
            record.clip_seconds = 0.0;
            if !goes_on {
                record.past = lexeme.clip_length(record.interval);
            }
        }
    }
    if what.has(Happens::CLIP_ENDS_BACKWARDS) {
        if stays {
            record.past = 0.0;
            record.seconds = 0.0;
            record.clip_seconds = lexeme.interval(0).start;
        } else {
            record.clip_seconds = lexeme.clip_length(record.interval);
            if !goes_on {
                record.past = 0.0;
            }
        }
    }
    let leaves = stays && ends;
    if leaves {
        record.stays = true;
        lexeme.leave_driver();
    }
    if goes_on
        && !record.stays
        && let Next::Clips(event) | Next::Both(event, _) = lexeme.events().next()
    {
        record.before = record.interval;
        record.interval = event.interval;
        record.seconds = event.seconds;
        let (interval, length) = (lexeme.interval(event.interval), lexeme.clip_length(event.interval));
        let wraps = interval.length + interval.start > length && record.seconds + interval.start > length;
        record.past = if wraps { length } else { 0.0 };
        record.find_in_clip(interval.start, length);
    }
    lexeme.set_record(record);
    if (goes_on || what.has(Happens::TURNS)) && lexeme.driver().is_none() {
        count_from_now(lexeme, now);
    }
    if what.has(Happens::WEIGHTS_CHANGE) {
        change_weights(lexeme, true);
    }
    if what.has(Happens::WEIGHTS_REST) {
        weight::settled(lexeme, now);
        change_weights(lexeme, weight::settles(lexeme).is_some());
        count_from_now(lexeme.driver().unwrap_or(lexeme), now);
    }
    leaves
}

/// Its weights change from now on, or not any more. Its object is set anew right after.
fn change_weights<L: Lexeme>(lexeme: L, change: bool) {
    let movement =
        if change { Movement::Gathered { last: Vec3::ZERO, sum: Vec3::ZERO } } else { Movement::From(Vec3::ZERO) };
    lexeme.set_record(Record { movement, ..lexeme.record() });
}

/// What happens at a moment happens to every lexeme it does to; the objects of those are set where they are.
fn happen<T: Tree>(tree: &mut T, now: GameTime) {
    let moved = tree.lexemes().filter(|&lexeme| happens(lexeme, now).has(Happens::MOVES_ANEW));
    let mut any = false;
    for lexeme in moved {
        object(tree, lexeme.object()).be_moved(true);
        any = true;
    }
    if !any {
        return;
    }
    for lexeme in tree.lexemes().filter(|&lexeme| happens(lexeme, now).has(Happens::LEXEME_STARTS)) {
        start(lexeme, now);
    }
    for object in tree.objects().filter(|object| object.is_moved()) {
        object.set_moved_to(tree.stands(object.id()));
    }
    let mut left = false;
    for lexeme in tree.lexemes() {
        let what = happens(lexeme, now);
        if what.has(Happens::MOVES_ANEW) {
            left |= come_to(lexeme, what, now);
        }
    }
    if left {
        tree.sort_in_time();
    }
    for object in tree.objects().filter(|object| object.is_moved()) {
        set(tree, object.id(), object.moved_to());
        object.be_moved(false);
    }
}

/// What there is to hear of a lexeme at a moment.
fn said<L: Lexeme>(lexeme: L, now: GameTime) -> Option<Said> {
    let what = happens(lexeme, now);
    // of one that leaves the pose only its end is heard
    let heard = if lexeme.leaves() { Happens::LEXEME_ENDS } else { Happens::HEARD };
    if now == GameTime(0) || !what.has(heard) || !lexeme.is_heard() {
        return None;
    }
    let record = lexeme.record();
    let (seconds, lists) = match lexeme.events().next() {
        Next::Clips(event) | Next::Both(event, _) => (Some(event.seconds), event.lists),
        Next::Weights(_) | Next::Nothing => (None, 0),
    };
    Some(Said {
        what: if lexeme.leaves() { what.without(Happens::MARK) } else { what },
        interval: if what.has(Happens::INTERVAL_ENDS) { record.before } else { record.interval },
        seconds,
        clip_seconds: record.clip_seconds,
        speed: speed::of(lexeme, now),
        lists,
    })
}

/// Advance only the front of the queue, then restore event order.
fn look_ahead<Q: Queue>(mut queue: Q, now: GameTime) {
    if queue.count() == 0 {
        return;
    }
    loop {
        let node = queue.get(0);
        if node.due().is_none_or(|due| due.time != now) {
            break;
        }
        node.set_events(node.events().after_next(node));
        order::reschedule(&mut queue, node);
    }
}

/// The next thing that happens in the tree, none by `to`. Its lexemes have gone on up to it, and are past it.
fn next_moment<T: Tree>(tree: &mut T, to: GameTime) -> Option<Moment<T::Heard>> {
    if tree.queued() == 0 {
        return None;
    }
    let now = tree.queue().get(0).due()?.time;
    if now.0 > to.0 {
        return None;
    }
    if tree.time().0 < now.0 {
        go_on(tree, now);
    }
    happen(tree, now);
    tree.set_time(now);
    let heard = tree.lexemes().filter_map(|lexeme| Some(tree.hear(lexeme, said(lexeme, now)?))).collect();
    tree.take_out(Removal::Finished(now));
    look_ahead(tree.queue(), now);
    Some(Moment { time: now, heard })
}

/// A tree goes on to a time, and what happens on the way is told moment by moment, when the tree is past it (0x3A19F0).
/// A tree whose last lexeme ends on the way stays at that time.
pub fn tick<T: Tree>(tree: &mut T, to: GameTime, mut tell: impl FnMut(Moment<T::Heard>)) {
    if tree.queued() == 0 {
        tree.set_time(to);
        return;
    }
    while let Some(moment) = next_moment(tree, to) {
        tell(moment);
    }
    if tree.queued() == 0 {
        return;
    }
    if tree.time() != to {
        go_on(tree, to);
        return;
    }
    // what is moved by something else may be elsewhere at the same time
    for lexeme in in_time(tree).filter(|lexeme| lexeme.is_driven()) {
        lexeme::go_on_in_step(lexeme, in_step(lexeme), to, to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_long_outer_gap_holds_the_current_phase() {
        let elapsed = |to, depth, count| pause_elapsed(GameTime(1000), GameTime(to), 250, depth, count);
        for frame in [0, 4, 8, 16, 17, 33, 50, 100, 249] {
            assert_eq!(elapsed(1000 + frame, 0, 2), None);
        }
        assert_eq!(elapsed(1250, 0, 2), Some(250));
        assert_eq!(elapsed(1327, 0, 2), Some(327));
        assert_eq!(elapsed(1327, 1, 2), None);
        assert_eq!(elapsed(1327, 0, 0), None);
        assert_eq!(pause_elapsed(GameTime(u32::MAX - 99), GameTime(178), 250, 0, 1), Some(278));
    }
}
