//! The lexemes that play, as the rules of `crates/animation` see them (patch 561): the nodes of the game's tree with
//! their records, their speeds and their weights, all where the game has them; and who listens to them.

pub mod channels;
mod listeners;
pub mod player;
#[path = "lexeme_target.rs"]
pub mod target;

use alloc::vec::Vec;
use core::ffi::c_void;
use core::iter::successors;
use core::marker::PhantomData;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicU32, Ordering};

use animation::blend::{Blend, Change};
use animation::clip::Marks;
use animation::events::{Due, Event, Events, Happens, Next};
use animation::lexeme::{Asked, Begins, Interval, Lexeme, Movement, Playback, Record};
use animation::matrix::Matrix;
use animation::order::{self, Comparison, Identity, Queue};
use animation::speed::{self, Speed, Steady};
use animation::tree::{self, Object, ObjectId, Removal, Said};
use animation::weight::{self, Join, Weight};
use engine_math::{GameTime, Vec3};

use super::context::{Context, Reg};
use super::pose::PinnedClip;
use super::world::{floats, read, write_floats};
use crate::raw::{self, image, site};
use listeners::Listeners;

/// A tree of lexemes on its thread. What is found through it is a part of it, and lives as long: the tree's memory goes
/// all at once, with the tree.
pub(super) struct Tree<'t> {
    tree: raw::NAryTree,
    thread: PhantomData<&'t ()>,
}

/// A lexeme of a live tree.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Node<'t>(raw::AnimationNode, PhantomData<&'t ()>);

/// A speed or a weight of a live tree, a change of one, or weights joined.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct SpeedNode<'t>(raw::AnimationOperand, PhantomData<&'t ()>);

#[derive(Clone, Copy, PartialEq)]
pub(super) struct WeightNode<'t>(raw::AnimationOperand, PhantomData<&'t ()>);

/// An object of a live tree.
#[derive(Clone, Copy)]
pub(super) struct Holder<'t>(raw::AnimatedObjectHolder, PhantomData<&'t ()>);

/// # Safety
/// The blend is alive.
pub(super) unsafe fn read_blend(blend: raw::AnimationBlend) -> Blend {
    // SAFETY: the caller's; its fields are its class's.
    unsafe {
        match read(blend.class()) {
            image::BLEND_AT_ONCE => Blend::Instant,
            image::BLEND_EVEN => Blend::Linear { seconds: read(blend.seconds()) },
            image::BLEND_SOFT => Blend::Soft { seconds: read(blend.seconds()), edge: read(blend.edge()) },
            class => panic!("lexemes: a blend of class {class:#x}"),
        }
    }
}

pub(super) fn playback(word: u32) -> Playback {
    match word {
        0 => Playback::Repeats,
        1 => Playback::Stays,
        2 => Playback::Ends,
        other => panic!("lexemes: playback {other}"),
    }
}

/// A change's two ends, as `of` takes them, how it goes and since when.
///
/// # Safety
/// `operand` is a change of a live tree.
unsafe fn change<T>(operand: raw::AnimationOperand, of: impl Fn(raw::AnimationOperand) -> T) -> Change<T> {
    // SAFETY: the caller's; a change has both its ends.
    unsafe {
        Change {
            from: of(operand.from().expect("lexemes: what a change goes from")),
            to: of(operand.to().expect("lexemes: what a change goes to")),
            blend: read_blend(operand.blend().expect("lexemes: a change's blend")),
            starts: GameTime(read(operand.starts())),
        }
    }
}

impl Speed for SpeedNode<'_> {
    fn kind(self) -> speed::Kind<Self> {
        // SAFETY: a speed of a live tree; its fields are its class's.
        unsafe {
            match read(self.0.class()) {
                image::STEADY_SPEED => speed::Kind::Steady(Steady {
                    speed: read(self.0.value()),
                    since: GameTime(read(self.0.since())),
                    at: read(self.0.at()),
                }),
                image::CHANGING_SPEED => speed::Kind::Changing(change(self.0, |end| Self(end, PhantomData))),
                class => panic!("lexemes: a speed of class {class:#x}"),
            }
        }
    }

    fn set_from(self, from: Self) {
        // SAFETY: the class word belongs to every operand.
        assert_eq!(unsafe { read(self.0.class()) }, image::CHANGING_SPEED);
        // SAFETY: a change of a live tree, another speed of the same.
        unsafe { self.0.set_from(Some(from.0)) };
    }

    fn count_from(self, since: GameTime, at: f32) {
        // SAFETY: the class word belongs to every operand.
        assert_eq!(unsafe { read(self.0.class()) }, image::STEADY_SPEED);
        // SAFETY: a steady speed of a live tree.
        unsafe {
            self.0.since().write(since.0);
            self.0.at().write(at);
        }
    }
}

impl WeightNode<'_> {
    fn slot(self, at: usize) -> raw::AnimationOperandSlot {
        assert!(at < self.joined(), "lexemes: one of the joined weights");
        // SAFETY: a joined weight of a live tree has `joined` slots side by side.
        unsafe { self.0.joined().at(at) }
    }
}

impl Weight for WeightNode<'_> {
    fn kind(self) -> weight::Kind<Self> {
        // SAFETY: a weight of a live tree; its fields are its class's.
        unsafe {
            match read(self.0.class()) {
                image::STEADY_WEIGHT => weight::Kind::Steady(read(self.0.value())),
                image::CHANGING_WEIGHT => weight::Kind::Changing(change(self.0, |end| Self(end, PhantomData))),
                image::WEIGHTS_ADDED => weight::Kind::Joined(Join::Sum),
                image::WEIGHTS_SUBTRACTED => weight::Kind::Joined(Join::Difference),
                image::WEIGHTS_MULTIPLIED => weight::Kind::Joined(Join::Product),
                class => panic!("lexemes: a weight of class {class:#x}"),
            }
        }
    }

    fn set_from(self, from: Self) {
        // SAFETY: the class word belongs to every operand.
        assert_eq!(unsafe { read(self.0.class()) }, image::CHANGING_WEIGHT);
        // SAFETY: a change of a live tree, another weight of the same.
        unsafe { self.0.set_from(Some(from.0)) };
    }

    fn joined(self) -> usize {
        // SAFETY: the class word belongs to every operand.
        let class = unsafe { read(self.0.class()) };
        assert!(matches!(class, image::WEIGHTS_ADDED | image::WEIGHTS_SUBTRACTED | image::WEIGHTS_MULTIPLIED));
        // SAFETY: a joined weight of a live tree.
        unsafe { read(self.0.joined_count()) as usize }
    }

    fn part(self, at: usize) -> Self {
        // SAFETY: `slot`'s, filled.
        Self(unsafe { self.slot(at).operand() }.expect("lexemes: a joined weight"), PhantomData)
    }

    fn set_part(self, at: usize, part: Self) {
        // SAFETY: `slot`'s; another weight of the same tree.
        unsafe { self.slot(at).set_operand(Some(part.0)) };
    }
}

/// What a world, and what of the game is not Rust yet, find of an event that is none.
const NOTHING: Event = Event {
    time: GameTime::NEVER,
    what: Happens(0),
    interval: u32::MAX,
    seconds: NO_SECONDS,
    lists: 0,
    mark: Marks::NONE,
};
const NO_SECONDS: f32 = f32::from_be_bytes([0xFD, 0xFD, 0xCD, 0xCD]);

/// # Safety
/// `at` is an event of a live record.
unsafe fn event(at: raw::AnimationEvent) -> Event {
    // SAFETY: the caller's.
    unsafe {
        Event {
            time: GameTime(read(at.time())),
            what: Happens(read(at.what())),
            interval: read(at.interval()),
            seconds: read(at.seconds()),
            lists: read(at.lists()),
            mark: read(at.mark()),
        }
    }
}

/// # Safety
/// As [`event`]'s.
unsafe fn write_event(at: raw::AnimationEvent, event: Event) {
    // SAFETY: the caller's.
    unsafe {
        at.time().write(event.time.0);
        at.what().write(event.what.0);
        at.interval().write(event.interval);
        at.seconds().write(event.seconds);
        at.lists().write(event.lists);
        at.mark().write(event.mark);
    }
}

impl<'t> Node<'t> {
    fn state(self) -> raw::AnimationState {
        // SAFETY: a lexeme of a live tree has its record.
        unsafe { self.0.state() }.expect("lexemes: a lexeme's record")
    }

    fn operands(self) -> usize {
        // SAFETY: a lexeme of a live tree.
        unsafe { read(self.0.operand_count()) as usize }
    }

    fn slot(self, at: usize) -> raw::AnimationOperandSlot {
        assert!(at < self.operands(), "lexemes: one of a lexeme's operands");
        // SAFETY: a lexeme of a live tree has its operands side by side.
        unsafe { self.0.operands().at(at) }
    }

    fn operand(self, at: usize) -> raw::AnimationOperand {
        // SAFETY: `slot`'s, filled.
        unsafe { self.slot(at).operand() }.expect("lexemes: an operand")
    }

    fn set_operand(self, at: usize, operand: raw::AnimationOperand) {
        // SAFETY: `slot`'s; another operand of the same tree.
        unsafe { self.slot(at).set_operand(Some(operand)) };
    }

    /// The others move up.
    fn drop_operand(self, at: usize) {
        assert!(at < self.operands());
        let last = self.operands() - 1;
        for at in at..last {
            self.set_operand(at, self.operand(at + 1));
        }
        // SAFETY: a lexeme of a live tree; one operand fewer.
        unsafe { self.0.operand_count().write(last as u32) };
    }

    /// Where its weights start: after its speed.
    fn first_weight(self) -> usize {
        usize::from(self.speed().is_some())
    }

    fn raw_interval(self, at: u32) -> raw::AnimationInterval {
        assert!(at < self.intervals(), "lexemes: one of a lexeme's intervals");
        // SAFETY: a lexeme of a live tree has its intervals side by side.
        unsafe { self.0.intervals().expect("lexemes: a lexeme's intervals").at(at as usize) }
    }

    /// # Safety
    /// The caller is removing this node. Each owned resource must be
    /// released exactly once, while the interval array is still live.
    unsafe fn release_intervals(self) {
        for at in 0..self.intervals() {
            let interval = self.raw_interval(at);
            // SAFETY: the two intrusive pointers start at the first word
            // of a live interval. Release them in reverse field order.
            unsafe {
                let resources = interval.resources();
                raw::engine_managed_release(resources.add(1).cast());
                raw::engine_managed_release(resources.cast());
            }
        }
    }

    /// A lexeme that was just laid has a reference of each of its clips.
    ///
    /// # Safety
    /// Once for a new lexeme, while somebody else holds its clips.
    pub(super) unsafe fn hold_clips(self) {
        for at in 0..self.intervals() {
            // SAFETY: the caller's; `release_intervals` gives the reference back.
            unsafe {
                let clip = self.raw_interval(at).clip().expect("lexemes: the clip of an interval");
                AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
            }
        }
    }

    /// Its record begins (0x3B0F70). A record's own pin is empty: only the original's question for a pose filled it.
    ///
    /// # Safety
    /// The lexeme has its operands and its record, which is nought but for what this writes.
    pub(super) unsafe fn begin(self, begins: Begins) {
        let state = self.state();
        // SAFETY: the caller's. What a record has for its clips' events when there are none is written once, when they
        // end, so `set_events` is to find some.
        unsafe {
            state.set_node(Some(self.0));
            state.set_clip_event_node(Some(self.0));
        }
        begins.record(self);
    }

    fn next(self) -> Option<Self> {
        // SAFETY: a lexeme of a live tree; the next is one too.
        unsafe { self.0.next_animation() }.map(|next| Self(next, PhantomData))
    }
}

fn group(value: u32) -> Option<u32> {
    (value != u32::MAX).then_some(value)
}

impl Identity for Node<'_> {
    fn weight_group(self) -> Option<u32> {
        // SAFETY: immutable metadata of this node, initialized before comparison.
        group(unsafe { read(self.0.weight_group()) })
    }

    fn leads(self) -> bool {
        // SAFETY: a live node's leader flag.
        unsafe { read(self.0.leads()) != 0 }
    }

    fn parts(self) -> u32 {
        // SAFETY: the part mask of a live node.
        unsafe { read(self.0.parts()) }
    }

    fn weight_driver(self) -> Option<Self> {
        // SAFETY: a weight driver belongs to the same mix as the node.
        unsafe { self.0.weight_driver() }.map(|driver| Self(driver, PhantomData))
    }

    fn unique_id(self) -> u8 {
        // SAFETY: the animation id of a live node.
        unsafe { read(self.0.unique_id()) }
    }

    fn clip_id(self, at: u32) -> u32 {
        // SAFETY: raw_interval checks the index before returning the interval.
        unsafe { read(self.raw_interval(at).id()) }
    }

    fn overrides(self) -> bool {
        // SAFETY: the override flag of a live node.
        unsafe { read(self.0.overrides()) != 0 }
    }

    fn playback(self) -> Playback {
        // SAFETY: a lexeme of a live tree.
        playback(unsafe { read(self.0.playback()) })
    }

    fn intervals(self) -> u32 {
        // SAFETY: a lexeme of a live tree.
        unsafe { read(self.0.interval_count()) }
    }

    fn interval(self, at: u32) -> Interval {
        let interval = self.raw_interval(at);
        // SAFETY: an interval of a live tree.
        unsafe { Interval { start: read(interval.start()), length: read(interval.length()) } }
    }

    fn repeats_from(self) -> u32 {
        // SAFETY: a lexeme of a live tree.
        unsafe { read(self.0.repeats_from()) }
    }

    fn group(self) -> Option<u32> {
        // SAFETY: a lexeme of a live tree.
        group(unsafe { read(self.0.group()) } as u32)
    }

    fn object(self) -> ObjectId {
        // SAFETY: a lexeme of a live tree.
        ObjectId(unsafe { read(self.0.animated_object()) })
    }

    fn moves_object(self) -> bool {
        // SAFETY: a lexeme of a live tree.
        unsafe { read(self.0.moves_object()) != 0 }
    }

    fn is_heard(self) -> bool {
        // SAFETY: a lexeme of a live tree.
        unsafe { read(self.0.is_heard()) != 0 }
    }
}

impl<'t> Lexeme for Node<'t> {
    type Speed = SpeedNode<'t>;
    type Weight = WeightNode<'t>;
    type Clip = PinnedClip;

    fn speed(self) -> Option<SpeedNode<'t>> {
        let first = (self.operands() > 0).then(|| self.operand(0))?;
        // SAFETY: an operand of a live tree.
        let class = unsafe { read(first.class()) };
        matches!(class, image::STEADY_SPEED | image::CHANGING_SPEED).then_some(SpeedNode(first, PhantomData))
    }

    fn set_speed(self, speed: SpeedNode<'t>) {
        self.set_operand(0, speed.0);
    }

    fn drop_speed(self) {
        self.drop_operand(0);
    }

    fn weights(self) -> usize {
        self.operands() - self.first_weight()
    }

    fn weight(self, at: usize) -> WeightNode<'t> {
        WeightNode(self.operand(self.first_weight() + at), PhantomData)
    }

    fn set_weight(self, at: usize, weight: WeightNode<'t>) {
        self.set_operand(self.first_weight() + at, weight.0);
    }

    fn drop_weight(self, at: usize) {
        self.drop_operand(self.first_weight() + at);
    }

    fn driven_weight(self, now: GameTime) -> Option<f32> {
        // SAFETY: a lexeme of a live tree; its driver is a live object's and its method, called as the game calls it.
        unsafe {
            let method = NonNull::new(read(self.0.weight_driver_method()) as usize as *mut c_void)?;
            let object = read(self.0.weight_driver_object()) as usize as *mut c_void;
            Some(raw::engine_ask_weight_driver(method, object, now.0))
        }
    }

    fn is_driven(self) -> bool {
        // SAFETY: a lexeme of a live tree.
        unsafe { read(self.0.time_driver_method()) != 0 }
    }

    fn driven_seconds(self, asked: Asked) -> Option<f32> {
        let Asked { length, seconds, since, now, to, speed } = asked;
        // SAFETY: as `driven_weight`'s.
        unsafe {
            let method = NonNull::new(read(self.0.time_driver_method()) as usize as *mut c_void)?;
            let object = read(self.0.time_driver_object()) as usize as *mut c_void;
            Some(raw::engine_ask_time_driver(method, object, length, seconds, since.0, now.0, to.0, speed))
        }
    }

    fn clip(self, at: u32) -> PinnedClip {
        // SAFETY: an interval of a live tree that goes on: it has its clip.
        unsafe { PinnedClip::of(self.raw_interval(at), None) }
    }

    fn driver(self) -> Option<Self> {
        // SAFETY: a lexeme of a live tree; its driver is another one of it.
        unsafe { self.0.driver() }.map(|driver| Self(driver, PhantomData))
    }

    fn leave_driver(self) {
        // SAFETY: a lexeme of a live tree.
        unsafe { self.0.set_driver(None) };
    }

    fn next_in_time(self) -> Option<Self> {
        // SAFETY: a lexeme of a live tree; the next is one too.
        unsafe { self.0.next_in_time() }.map(|next| Self(next, PhantomData))
    }

    fn leaves(self) -> bool {
        // SAFETY: a lexeme of a live tree.
        unsafe { read(self.0.leaves()) != 0 }
    }

    fn record(self) -> Record {
        let state = self.state();
        // SAFETY: a record of a live tree.
        unsafe {
            let place = Vec3::from_array(floats(state.gathered()));
            Record {
                movement: if read(state.gathers()) != 0 {
                    Movement::Gathered { last: Vec3::from_array(floats(state.last())), sum: place }
                } else {
                    Movement::From(place)
                },
                interval: read(state.interval()),
                before: read(state.before()),
                seconds: read(state.seconds()),
                weight: read(state.weight()),
                clip_seconds: read(state.clip_seconds()),
                past: read(state.past()),
                stays: read(state.stays()) != 0,
            }
        }
    }

    fn gathers(self) -> bool {
        // SAFETY: the live node owns its record.
        unsafe { read(self.state().gathers()) != 0 }
    }

    fn due(self) -> Option<Due> {
        // SAFETY: the live record contains the minimum at +98h, maintained by the engine and set_events.
        unsafe {
            let next = self.state().next_event();
            let time = GameTime(read(next.time()));
            (time != GameTime::NEVER).then(|| Due { time, what: Happens(read(next.what())) })
        }
    }

    fn events(self) -> Events {
        let state = self.state();
        // SAFETY: the iterator node pointers distinguish live events from the engine's empty representation.
        unsafe {
            Events {
                clips: state.clip_event_node().map(|_| event(state.clip_event())),
                weights: state.weight_event_node().map(|_| Due {
                    time: GameTime(read(state.weight_event_time())),
                    what: Happens(read(state.weight_event_what())),
                }),
            }
        }
    }

    fn set_record(self, record: Record) {
        let state = self.state();
        let Record { movement, interval, before, seconds, weight, clip_seconds, past, stays } = record;
        // SAFETY: a record of a live tree, ours to change on its thread.
        unsafe {
            let place = match movement {
                Movement::From(place) => place,
                Movement::Gathered { last, sum } => {
                    write_floats(state.last(), last.to_array());
                    sum
                }
            };
            write_floats(state.gathered(), place.to_array());
            state.gathers().write(u8::from(matches!(movement, Movement::Gathered { .. })));
            state.interval().write(interval);
            state.before().write(before);
            state.seconds().write(seconds);
            state.weight().write(weight);
            state.clip_seconds().write(clip_seconds);
            state.past().write(past);
            state.stays().write(u8::from(stays));
        }
    }

    fn set_events(self, events: Events) {
        let state = self.state();
        let node = Some(self.0);
        // SAFETY: one live record, including both iterators and their cached minimum.
        unsafe {
            // Restore leaves an inactive clip iterator zeroed except for its time.
            // A weight-only event must preserve it. Only a retiring clip writes
            // the native end marker (0x3B4800), which differs from that layout.
            let clip = match events.clips {
                None if state.clip_event_node().is_none() => event(state.clip_event()),
                next => {
                    let stored = next.unwrap_or(NOTHING);
                    write_event(state.clip_event(), stored);
                    state.set_clip_event_node(node.filter(|_| next.is_some()));
                    stored
                }
            };
            let settled = events.weights.unwrap_or(Due { time: GameTime::NEVER, what: Happens(0) });
            state.weight_event_time().write(settled.time.0);
            state.weight_event_what().write(settled.what.0);
            state.set_weight_event_node(node.filter(|_| events.weights.is_some()));
            let (next, of) = match events.next() {
                Next::Nothing => (clip, 3),
                Next::Clips(event) => (event, 1),
                Next::Weights(settled) => (Event { time: settled.time, what: settled.what, ..NOTHING }, 2),
                Next::Both(event, settled) => (Event { what: event.what | settled.what, ..event }, 3),
            };
            write_event(state.next_event(), next);
            state.next_of().write(of);
        }
    }
}

impl Object for Holder<'_> {
    fn id(self) -> ObjectId {
        // SAFETY: an object of a live tree.
        ObjectId(unsafe { read(self.0.object()) })
    }

    fn set(self, stands: Matrix) {
        // SAFETY: an object of a live tree with a sixteen-float matrix, ours to change on its thread.
        unsafe { self.0.stands().cast::<[[f32; 4]; 4]>().write_unaligned(stands.0) };
    }

    fn is_moved(self) -> bool {
        // SAFETY: an object of a live tree.
        unsafe { read(self.0.is_moved()) != 0 }
    }

    fn be_moved(self, moved: bool) {
        // SAFETY: an object of a live tree.
        unsafe { self.0.is_moved().write(u8::from(moved)) };
    }

    fn moved_to(self) -> Matrix {
        // SAFETY: an object of a live tree with a sixteen-float matrix.
        Matrix(unsafe { self.0.moved_to().cast::<[[f32; 4]; 4]>().read_unaligned() })
    }

    fn set_moved_to(self, stands: Matrix) {
        // SAFETY: as `set`'s.
        unsafe { self.0.moved_to().cast::<[[f32; 4]; 4]>().write_unaligned(stands.0) };
    }
}

impl Node<'_> {
    /// # Safety
    /// The caller owns a vacant notice and releases its reference once
    /// the tick or the target change has dispatched all events.
    unsafe fn write_heard(self, event: raw::HeardEvent, said: Said) {
        let interval = self.raw_interval(said.interval);
        // SAFETY: a live interval owns a clip. The notice borrows neither
        // the interval nor the node and takes a separate reference.
        unsafe {
            let clip = interval.clip().expect("the clip of an interval");
            AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
            event.set_clip(Some(clip));
            event.object().write(self.object().0);
            event.set_next(None);
            event.clip_id().write(read(interval.id()));
            event.clip_seconds().write(said.clip_seconds);
            event.speed().write(said.speed);
            event.seconds().write(said.seconds.unwrap_or(NO_SECONDS));
            event.what().write(said.what.0);
            event.lists().write(said.lists);
            event.interval().write(said.interval as u8);
            event.of_user().write(read(self.0.moves_object()));
        }
    }
}

/// What somebody may hear of a lexeme, with the clip it is of.
pub(super) struct Heard(raw::HeardEventStorage);

impl Drop for Heard {
    fn drop(&mut self) {
        // SAFETY: filled by `hear` with a reference of its own, let go once.
        unsafe { raw::engine_managed_release((&raw mut self.0).cast()) };
    }
}

impl<'t> Tree<'t> {
    /// # Safety
    /// The tree is alive, and nobody else's to change, while the context is.
    pub(super) unsafe fn of(_: &'t Context<'_>, tree: raw::NAryTree) -> Tree<'t> {
        Tree { tree, thread: PhantomData }
    }

    fn holder(&self, at: usize) -> Holder<'t> {
        // SAFETY: a live tree has its objects side by side; who asks counts.
        Holder(unsafe { self.tree.objects().expect("lexemes: a tree's objects").at(at) }, PhantomData)
    }

    fn holders(&self) -> usize {
        // SAFETY: a live tree.
        unsafe { read(self.tree.object_count()) as usize }
    }

    /// The lexemes linked one after another in the order they go on in.
    fn link_in_time(&mut self, lexemes: &[Node<'t>]) {
        let nexts = lexemes.iter().skip(1).map(|next| Some(next.0)).chain([None]);
        // SAFETY: a live tree and its own lexemes, ours to change on its thread.
        unsafe {
            self.tree.set_first_in_time(lexemes.first().map(|first| first.0));
            for (lexeme, next) in lexemes.iter().zip(nexts) {
                lexeme.0.set_next_in_time(next);
            }
        }
    }
}

impl<'t> tree::Tree for Tree<'t> {
    type Lexeme = Node<'t>;
    type Object = Holder<'t>;
    type Heard = Heard;

    fn time(&self) -> GameTime {
        // SAFETY: a live tree.
        GameTime(unsafe { read(self.tree.actual_time()) })
    }

    fn set_time(&mut self, time: GameTime) {
        // SAFETY: a live tree, ours to change on its thread.
        unsafe { self.tree.actual_time().write(time.0) };
    }

    fn lexemes(&self) -> impl Iterator<Item = Node<'t>> + Clone + use<'t> {
        // SAFETY: a live tree; its lexemes are its own.
        let first = unsafe { self.tree.first_animation() };
        successors(first.map(|first| Node(first, PhantomData)), |lexeme| lexeme.next())
    }

    fn first_in_time(&self) -> Option<Node<'t>> {
        // SAFETY: a live tree; its lexemes are its own.
        unsafe { self.tree.first_in_time() }.map(|first| Node(first, PhantomData))
    }

    fn sort_in_time(&mut self) {
        let mut lexemes: Vec<_> = self.lexemes().collect();
        lexemes.sort_unstable_by_key(|lexeme| {
            // SAFETY: a lexeme of a live tree.
            let (group, leads) = unsafe { (read(lexeme.0.group()) as u32, read(lexeme.0.leads()) != 0) };
            (group, !leads, lexeme.driver().is_some(), lexeme.0.address())
        });
        self.link_in_time(&lexemes);
    }

    fn queued(&self) -> usize {
        // SAFETY: a live tree.
        unsafe { read(self.tree.animation_count()) as usize }
    }

    fn queue(&mut self) -> impl Queue<Node = Self::Lexeme> + '_ {
        // SAFETY: the live prefix of the queue has one entry per node.
        // On compaction all entries are rewritten before the next borrow.
        let (first, rank) = unsafe { (self.tree.queue(), Rank::of(self.tree.object_order())) };
        Slots { first, count: self.queued(), rank }
    }

    fn stands(&self, id: ObjectId) -> Matrix {
        // SAFETY: this tree is live on the calling thread. place_of checks that it has this holder.
        unsafe { super::pose::place_of(self.tree, id.0) }
    }

    fn objects(&self) -> impl Iterator<Item = Holder<'t>> + Clone {
        (0..self.holders()).map(|at| self.holder(at))
    }

    fn hear(&self, lexeme: Node<'t>, said: Said) -> Heard {
        let mut heard = Heard(raw::HeardEventStorage::zeroed());
        // SAFETY: fresh storage with a matching owner which releases the reference.
        unsafe { lexeme.write_heard(heard.0.handle(), said) };
        heard
    }

    fn take_out(&mut self, removal: Removal) {
        let is_over = |node| removal.removes(node);
        if !self.lexemes().any(is_over) {
            if let Removal::Object(_) = removal {
                self.keep_holders();
            }
            return;
        }
        // Filter the time order while all records are still in their old
        // places. An iterator reads the successor before we change any link.
        let mut previous: Option<Node<'t>> = None;
        for lexeme in successors(self.first_in_time(), |lexeme| lexeme.next_in_time()).filter(|&node| !is_over(node)) {
            // SAFETY: link live nodes of this tree in their original order.
            unsafe {
                match previous {
                    Some(before) => before.0.set_next_in_time(Some(lexeme.0)),
                    None => self.tree.set_first_in_time(Some(lexeme.0)),
                }
            }
            previous = Some(lexeme);
        }
        // SAFETY: close the list, including removal of its last node.
        unsafe {
            match previous {
                Some(last) => last.0.set_next_in_time(None),
                None => self.tree.set_first_in_time(None),
            }
        }

        // SAFETY: a nonempty live tree has a contiguous array in mix order.
        let first = unsafe { self.tree.animations() }.expect("lexemes: a tree's records");
        // SAFETY: the same number of slots were allocated for the event queue.
        let slots = unsafe { self.tree.queue() }.expect("a nonempty event queue");
        let mut kept = 0;
        previous = None;
        for lexeme in self.lexemes() {
            if is_over(lexeme) {
                // SAFETY: the old record is still in place. Drop exactly
                // its interval ownership and pin before reusing its slot.
                unsafe {
                    lexeme.release_intervals();
                    raw::engine_unpin_resource(Some(lexeme.state().pinned()));
                }
                continue;
            }
            let from = lexeme.state();
            // SAFETY: kept never overtakes the read cursor. Move the record
            // and its pin as a unit. Only the compacted prefix remains live.
            unsafe {
                let to = first.at(kept);
                slots.at(kept).set_state(Some(to));
                if from != to {
                    to.bytes().copy_from_nonoverlapping(from.bytes(), raw::AnimationState::SIZE);
                    lexeme.0.set_state(Some(to));
                }
                match previous {
                    Some(before) => before.0.set_next_animation(Some(lexeme.0)),
                    None => self.tree.set_first_animation(Some(lexeme.0)),
                }
            }
            previous = Some(lexeme);
            kept += 1;
        }
        // SAFETY: the new head and links refer only to the compacted records.
        unsafe {
            match previous {
                Some(last) => last.0.set_next_animation(None),
                None => self.tree.set_first_animation(None),
            }
            self.tree.animation_count().write(kept as u32);
        }

        order::sort(&mut self.queue());
        self.keep_holders();
    }
}

impl Tree<'_> {
    fn keep_holders(&mut self) {
        use tree::Tree as _;
        let mut objects = 0;
        for at in 0..self.holders() {
            let from = self.holder(at);
            if self.lexemes().any(|lexeme| lexeme.object() == from.id()) {
                if objects != at {
                    let to = self.holder(objects);
                    // SAFETY: distinct entries. No unread holder can be overwritten.
                    unsafe { to.0.bytes().copy_from_nonoverlapping(from.0.bytes(), raw::AnimatedObjectHolder::SIZE) };
                }
                objects += 1;
            }
        }
        // SAFETY: every holder still referenced was moved into this prefix.
        unsafe { self.tree.object_count().write(objects as u32) };
    }
}

impl Tree<'_> {
    fn play(&mut self, to: GameTime, listeners: Listeners<'_>) -> bool {
        let mut stopped = false;
        tree::tick(self, to, |moment| stopped |= listeners.tell(moment));
        stopped
    }
}

pub fn tick(ctx: &mut Context<'_>) {
    // SAFETY: the caller holds this tree and its channel buffer for the
    // duration of n_ary_tree::tick.
    let stopped = unsafe {
        let args = site::lexemes_tick::arguments(ctx).expect("tick arguments");
        let mut tree = Tree::of(ctx, args.tree().expect("playing tree"));
        let listeners = Listeners::new(ctx, args.channels().expect("subscribed channel head"), args.actual());
        tree.play(GameTime(read(args.to())), listeners)
    };
    ctx.set_reg(Reg::Eax, u32::from(stopped));
}

/// What a tree is constructed of: arrays its builder has filled.
struct Parts {
    tree: raw::NAryTree,
    first: Option<raw::AnimationNode>,
    first_in_time: Option<raw::AnimationNode>,
    interpolators: u32,
    records: Option<raw::AnimationState>,
    queue: Option<raw::AnimationStateSlot>,
    objects: Option<raw::AnimatedObjectHolder>,
    count: u32,
    object_count: u32,
    interpolator_count: u32,
    time: GameTime,
}

/// Construct a tree from the arrays owned by its builder. It is not
/// published until the caller takes the initial reference after return.
///
/// # Safety
/// The storage of the tree is its builder's own, with a complete set of links, and `count` records and queue slots.
unsafe fn construct(parts: Parts) {
    let Parts { tree, records, count, .. } = parts;
    // SAFETY: exclusive storage for the tree and its complete set of links, owned by this constructor.
    unsafe {
        tree.references().write(0);
        tree.set_first_animation(parts.first);
        tree.set_first_in_time(parts.first_in_time);
        tree.interpolators().write(parts.interpolators);
        tree.set_animations(records);
        tree.set_queue(parts.queue);
        tree.set_objects(parts.objects);
        tree.set_object_order(None);
        tree.animation_count().write(count);
        tree.object_count().write(parts.object_count);
        tree.interpolator_count().write(parts.interpolator_count);
        tree.actual_time().write(parts.time.0);
        tree.logging().write(0);
    }
    for i in 0..count {
        // SAFETY: exactly count records are live. Only those with a
        // pending weight start have a new origin to establish (0x39ECE6).
        let record = unsafe { records.expect("tree records").at(i as usize) };
        // SAFETY: the builder has already initialized the pending event.
        let what = Happens(unsafe { read(record.next_event().what()) });
        if what.has(Happens::WEIGHTS_CHANGE) {
            // SAFETY: every such record has a node with a resolved current clip.
            let node = unsafe { record.node() }.expect("a record's node");
            Node(node, PhantomData).set_origin();
        }
    }
}

pub fn build(ctx: &mut Context<'_>) {
    use site::lexemes_build as at;
    let count = ctx.reg(Reg::Eax);
    // SAFETY: this is 0x39EC60, before the constructor touches the new
    // storage. ECX points to count records from the same allocation.
    let tree = unsafe {
        let args = at::arguments(ctx).expect("tree inputs");
        let parts = Parts {
            tree: at::tree(ctx).expect("a new tree"),
            first: args.first(),
            first_in_time: args.first_in_time(),
            interpolators: read(args.interpolators()),
            records: at::records(ctx),
            queue: args.queue(),
            objects: args.objects(),
            count,
            object_count: read(args.object_count()),
            interpolator_count: read(args.interpolator_count()),
            time: GameTime(read(args.time())),
        };
        let tree = parts.tree;
        construct(parts);
        tree
    };
    ctx.set_reg(Reg::Eax, tree.address());
}

impl Node<'_> {
    /// 0x39F450. The other fields of the state may still be under
    /// construction. Read only the interval, its time and the movement mode.
    fn set_origin(self) {
        let state = self.state();
        // SAFETY: initialized by the caller before handing this record to the constructor.
        let (interval, seconds) = unsafe { (read(state.interval()), read(state.clip_seconds())) };
        let clip = self.clip(interval);
        let movement = Movement::origin(animation::clip::Clip::new(clip.as_ref()), seconds, self.gathers());
        let rotation = [0., 0., 0., 1.];
        let scale = [1., 1., 1.];
        // SAFETY: only this constructor can access the new record.
        unsafe {
            let at = match movement {
                Movement::Gathered { last, sum } => {
                    write_floats(state.last_rotation(), rotation);
                    write_floats(state.last(), last.to_array());
                    write_floats(state.last_scale(), scale);
                    sum
                }
                Movement::From(place) => place,
            };
            write_floats(state.rotation(), rotation);
            write_floats(state.gathered(), at.to_array());
            write_floats(state.scale(), scale);
        }
    }
}

/// An object of a tree that is to be set to a place.
struct Set<'t> {
    pub tree: Tree<'t>,
    pub object: ObjectId,
    pub stands: Matrix,
}

impl<'t> Set<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Set<'t> {
        use site::lexemes_set as at;
        // SAFETY: at set_object_transform's start: a live tree, one of its objects and the asker's matrix.
        unsafe {
            let told = at::arguments(ctx).expect("lexemes: the arguments");
            Set {
                tree: Tree::of(ctx, at::tree(ctx).expect("lexemes: a tree")),
                object: ObjectId(read(told.object())),
                stands: Matrix(told.matrix().cast::<[[f32; 4]; 4]>().read_unaligned()),
            }
        }
    }
}

pub fn set(ctx: &Context<'_>) {
    let Set { tree, object, stands } = Set::of(ctx);
    tree::set(&tree, object, stands);
}

pub fn forget(ctx: &Context<'_>) {
    use tree::Tree as _;
    // SAFETY: 0x391A03 holds a reference and passes a pointer to its
    // stack copy of the object key, valid throughout this call.
    let (mut tree, id) = unsafe {
        let args = site::lexemes_forget::arguments(ctx).expect("forget arguments");
        (Tree::of(ctx, args.tree().expect("player tree")), ObjectId(read(args.object())))
    };
    tree.take_out(Removal::Object(id));
}

/// The player supplies an optional, read-only order of its objects.
pub(super) struct Rank<'t>(Option<raw::EventFunctor>, PhantomData<&'t ()>);

impl Rank<'_> {
    /// # Safety
    /// The functor belongs to the caller for the comparison's duration.
    pub(super) unsafe fn of(order: Option<raw::EventFunctor>) -> Self {
        // SAFETY: a present functor is live. An empty one has a null manager.
        Self(order.filter(|order| unsafe { read(order.manager()) != 0 }), PhantomData)
    }

    pub(super) fn get(&self, object: ObjectId) -> u32 {
        match self.0 {
            // SAFETY: a nonempty object rank function, applied to a key from
            // this player's animations. Only AL belongs to its result.
            Some(order) => unsafe { u32::from(raw::engine_animation_rank(Some(order), object.0)) },
            None => object.0,
        }
    }
}

pub fn compare(ctx: &mut Context<'_>) {
    use site::lexemes_compare as at;
    // SAFETY: 0x39C5F0 takes a comparer and two initialized nodes. Neither
    // their playback records nor any clip resource is needed to compare.
    let (mode, rank, one, other) = unsafe {
        let comparer = at::comparer(ctx).expect("animation comparer");
        let mode = Comparison {
            include_drivers: read(comparer.drivers()) != 0,
            include_overrides: read(comparer.overrides()) != 0,
        };
        let args = at::arguments(ctx).expect("two nodes");
        let a = Node(args.first().expect("first node"), PhantomData);
        let b = Node(args.second().expect("second node"), PhantomData);
        (mode, Rank::of(comparer.order()), a, b)
    };
    let value = match mode.compare(one, other, &|id| rank.get(id)) {
        core::cmp::Ordering::Equal => 0,
        core::cmp::Ordering::Less => 1,
        core::cmp::Ordering::Greater => 2,
    };
    ctx.set_reg(Reg::Eax, value);
}

struct Slots<'t> {
    first: Option<raw::AnimationStateSlot>,
    count: usize,
    rank: Rank<'t>,
}

impl Slots<'_> {
    fn slot(&self, at: usize) -> raw::AnimationStateSlot {
        assert!(at < self.count);
        // SAFETY: the checked index belongs to the live range.
        unsafe { self.first.expect("event queue").at(at) }
    }
}

impl<'t> Queue for Slots<'t> {
    type Node = Node<'t>;

    fn count(&self) -> usize {
        self.count
    }

    fn get(&self, at: usize) -> Node<'t> {
        // SAFETY: a filled slot refers to its node's current record.
        let lexeme = unsafe { self.slot(at).state().and_then(|state| state.node()) };
        Node(lexeme.expect("the node of an event"), PhantomData)
    }

    fn put(&mut self, at: usize, node: Node<'t>) {
        // SAFETY: slot checks the index. Queue operations permute the same records.
        unsafe { self.slot(at).set_state(Some(node.state())) };
    }

    fn rank(&self, object: ObjectId) -> u32 {
        self.rank.get(object)
    }

    fn tie(&self, a: Node<'t>, b: Node<'t>) -> core::cmp::Ordering {
        a.0.address().cmp(&b.0.address())
    }
}

pub fn sort(ctx: &Context<'_>) {
    use site::lexemes_sort as at;
    // SAFETY: the caller passes the initialized queue range and its object
    // order. Empty ranges can have null endpoints.
    let (first, end, args) = unsafe { (at::first(ctx), at::end(ctx), at::arguments(ctx)) };
    if first == end {
        return;
    }
    let count = end.and_then(|end| end.index_from(first?)).expect("an integral event queue");
    // SAFETY: the player's rank function outlives this call.
    let rank = unsafe { Rank::of(args.expect("sort arguments").order()) };
    order::sort(&mut Slots { first, count, rank });
}
