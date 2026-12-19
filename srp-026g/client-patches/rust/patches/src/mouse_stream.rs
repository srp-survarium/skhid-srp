//! Patch 419: the mouse stream (docs/notes/frame-warp.md, "Mouse stream").
//!
//! With the frame warp's switch on ([`frame_warp`]) a thread of its own
//! owns the window the mouse's raw input is posted to
//! (`vostok::mouse_stream`) and waits in GetMessageW; each packet becomes
//! events here as it comes, in its order, stamped with the performance
//! counter: a move, a button's edge, a wheel step. Any thread reads the
//! stream: its newest [`Mark`] (`vostok::mouse_stream::newest`) and the
//! [`Event`]s between two marks (`vostok::mouse_stream::events`).
//!
//! A mark carries the stream's running totals (the counts, the wheel, each
//! button's edges, the packets), so what came between two marks is a
//! subtraction, never a walk of the ring: patch 271's poll ([`Polling`])
//! hands the game all that came since its last poll however far behind it
//! fell, and the turn between two marks is [`Mark::moved_since`]. The ring
//! keeps the events themselves, in order, for a reader that needs each one;
//! one that fell further behind than it holds is told ([`Step::Lost`]).
//!
//! Off (the default) none of it runs: no thread, no window, and patch 271
//! reads its own inbox as before.

#![forbid(unsafe_code)]

use crate::vostok::clock::{self, divide};
use crate::vostok::log::{Piece, Piece::*, line};
use crate::vostok::mouse_stream::{self as stream, NotStarted, Started};
use crate::vostok::raw_mouse::{Button, Buttons, Motion, Packet, Sample, User32};
use crate::vostok::renderer::get_environment;
use crate::vostok::{Lock, Thread};

/// The frame warp's switch (frame-warp.md, "Rules").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameWarp {
    Off,
    /// `SKHID_FRAME_WARP=on` in the game's environment.
    On,
}

/// The switch as read; None until it is first asked.
static SWITCH: Lock<Option<FrameWarp>> = Lock::new(None);

/// The frame warp's switch, read once: at the first ask (the mouse's first
/// hook, at the game's start). Every piece of the warp asks here.
pub fn frame_warp(thread: &Thread) -> FrameWarp {
    SWITCH.with(thread, |switch| {
        *switch.get_or_insert_with(|| {
            let mut room = [0u8; 4];
            let len = get_environment(thread, c"SKHID_FRAME_WARP", &mut room);
            if room.get(..len) == Some(&b"on"[..]) { FrameWarp::On } else { FrameWarp::Off }
        })
    })
}

/// Starts the stream (the switch on): its thread, its window, the mouse's
/// raw input registered for that window as patch 271 registers its inbox
/// (flags 0). One line says it started, or why not.
pub fn start(thread: &Thread, user: User32) -> Result<Started, NotStarted> {
    let started = stream::start(thread, user);
    const NOT: Piece = Text("mouse stream: not started: ");
    match started {
        Ok(Started { thread: id, .. }) => line(&[
            Text("mouse stream: started (SKHID_FRAME_WARP=on): thread "),
            Dec(id),
            Text(" owns the mouse's raw input window and takes each packet as it comes"),
        ]),
        Err(NotStarted::Lacks) => line(&[NOT, Text("user32 or kernel32 lacks GetMessageW, GetCurrentThread, SetThreadPriority or CreateThread")]),
        Err(NotStarted::Event(error)) => line(&[NOT, Text("CreateEventA failed, error "), Dec(error)]),
        Err(NotStarted::Thread(error)) => line(&[NOT, Text("CreateThread failed, error "), Dec(error)]),
        Err(NotStarted::Memory(error)) => line(&[NOT, Text("no pages for its ring, error "), Dec(error)]),
        Err(NotStarted::Window(error)) => line(&[NOT, Text("no window for raw input on its thread, error "), Dec(error)]),
        Err(NotStarted::Input(error)) => line(&[NOT, Text("RegisterRawInputDevices refused, error "), Dec(error)]),
    }
    started
}

/// An event's number in the stream: the first is 1, the stream's start
/// (before any event) 0. It never wraps: 2^64 events, where a mouse of
/// 8000 Hz makes at most 24,000 a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seq(u64);

impl Seq {
    /// The number, for a log line or a record.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The events after `earlier` through this one; 0 when `earlier` is
    /// not earlier.
    pub const fn since(self, earlier: Seq) -> u64 {
        self.0.saturating_sub(earlier.0)
    }

    const fn next(self) -> Seq {
        Seq(self.0 + 1)
    }

    /// Its slot in the ring.
    const fn place(self) -> usize {
        (self.0 & (SIZE as u64 - 1)) as usize
    }
}

/// A moment of the performance counter (QueryPerformanceCounter), in its
/// ticks: when the stream's thread took a packet off its queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp(u64);

impl Stamp {
    /// The counter's `ticks`.
    pub const fn at(ticks: u64) -> Stamp {
        Stamp(ticks)
    }

    /// Now.
    pub fn now(thread: &Thread) -> Stamp {
        Stamp(clock::counter(thread))
    }

    pub const fn ticks(self) -> u64 {
        self.0
    }

    /// The time from `earlier` to this moment; none when `earlier` is not
    /// earlier.
    pub const fn since(self, earlier: Stamp) -> Span {
        Span(self.0.saturating_sub(earlier.0))
    }
}

/// A time of the performance counter, in its ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span(u64);

impl Span {
    pub const fn ticks(self) -> u64 {
        self.0
    }

    /// In whole milliseconds (at most u32::MAX).
    pub fn milliseconds(self, rate: Rate) -> u32 {
        u32::try_from(divide(self.0.saturating_mul(1000), rate.0)).unwrap_or(u32::MAX)
    }

    /// In whole microseconds (at most u32::MAX: 71 minutes).
    pub fn microseconds(self, rate: Rate) -> u32 {
        u32::try_from(divide(self.0.saturating_mul(1000 * 1000), rate.0)).unwrap_or(u32::MAX)
    }
}

/// The performance counter's ticks a second (QueryPerformanceFrequency,
/// fixed while the machine runs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate(u64);

impl Rate {
    pub fn now(thread: &Thread) -> Rate {
        Rate(clock::frequency(thread).max(1))
    }

    #[cfg(test)]
    const fn of(ticks_a_second: u64) -> Rate {
        Rate(ticks_a_second)
    }
}

/// The mouse's counts, right (x) and towards the player (y): a move, or
/// the running totals of every move since the stream's start. The totals
/// wrap at i32's range; the move between two totals is their difference
/// ([`Counts::since`]), exact whenever the move itself fits in an i32.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub x: i32,
    pub y: i32,
}

impl Counts {
    pub const ZERO: Counts = Counts { x: 0, y: 0 };

    /// The move from the totals `earlier` to these.
    pub const fn since(self, earlier: Counts) -> Counts {
        Counts { x: self.x.wrapping_sub(earlier.x), y: self.y.wrapping_sub(earlier.y) }
    }

    /// These totals after `moved`.
    const fn plus(self, moved: Counts) -> Counts {
        Counts { x: self.x.wrapping_add(moved.x), y: self.y.wrapping_add(moved.y) }
    }

    /// These totals before `moved`.
    const fn less(self, moved: Counts) -> Counts {
        Counts { x: self.x.wrapping_sub(moved.x), y: self.y.wrapping_sub(moved.y) }
    }
}

/// The stream's running totals since its start, every one wrapping: what
/// came between two marks is their difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Totals {
    counts: Counts,
    /// The wheel's turn, 120 a notch.
    wheel: i32,
    /// Each button's edges, in [`Button`]'s order. They alternate from up
    /// (see [`Ring::push`]), so an odd count is a button held.
    edges: [u16; 5],
    /// The mouse's packets (its WM_INPUTs).
    packets: u32,
}

impl Totals {
    const ZERO: Totals = Totals { counts: Counts::ZERO, wheel: 0, edges: [0; 5], packets: 0 };

    fn held(self) -> Buttons {
        buttons(|button| self.edges[button.index()] & 1 != 0)
    }

    /// `button`'s edges from the totals `earlier` to these.
    const fn edges_since(self, earlier: Totals, button: Button) -> u16 {
        self.edges[button.index()].wrapping_sub(earlier.edges[button.index()])
    }
}

/// The stream as of a moment: its events through [`Mark::seq`], its totals
/// then, and when it was last brought up to date (its last packet's stamp;
/// the stream's start before any). Only the stream makes one, so a mark's
/// number and totals always belong together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    seq: Seq,
    stamp: Stamp,
    totals: Totals,
}

impl Mark {
    const START: Mark = Mark { seq: Seq(0), stamp: Stamp(0), totals: Totals::ZERO };

    /// The newest event it counts.
    pub const fn seq(self) -> Seq {
        self.seq
    }

    /// When the stream was last brought up to date.
    pub const fn stamp(self) -> Stamp {
        self.stamp
    }

    /// The running totals of the mouse's counts.
    pub const fn counts(self) -> Counts {
        self.totals.counts
    }

    /// The mouse's move from `earlier` to this mark.
    pub const fn moved_since(self, earlier: Mark) -> Counts {
        self.totals.counts.since(earlier.totals.counts)
    }

    /// The buttons held in the stream.
    pub fn held(self) -> Buttons {
        self.totals.held()
    }
}

/// A button's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Down,
    Up,
}

/// What an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The mouse moved by these counts.
    Move(Counts),
    Button(Button, Edge),
    /// The wheel turned, 120 a notch, positive away from the player.
    Wheel(i32),
}

impl Kind {
    const fn moved(self) -> Counts {
        match self {
            Kind::Move(moved) => moved,
            Kind::Button(..) | Kind::Wheel(_) => Counts::ZERO,
        }
    }
}

/// An event of the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub seq: Seq,
    /// Its packet's.
    pub stamp: Stamp,
    /// The running totals of the counts after it.
    pub counts: Counts,
    pub kind: Kind,
}

impl Event {
    const NONE: Event = Event { seq: Seq(0), stamp: Stamp(0), counts: Counts::ZERO, kind: Kind::Move(Counts::ZERO) };
}

/// The events the ring keeps: half a second of a mouse of 8000 Hz, four
/// seconds of one of 1000 Hz (a move a packet; a click two more).
pub const SIZE: usize = 4096;
const _: () = assert!(SIZE.is_power_of_two());

/// An event as the ring keeps it (its number is its place).
#[derive(Clone, Copy)]
pub struct Slot {
    stamp: Stamp,
    counts: Counts,
    kind: Kind,
}

impl Slot {
    /// A slot no event has been put in yet (never read: a slot is read
    /// only for a number the ring has reached).
    pub const EMPTY: Slot = Slot { stamp: Stamp(0), counts: Counts::ZERO, kind: Kind::Move(Counts::ZERO) };
}

/// The stream's events and totals: the stream's thread writes it, readers
/// copy out of it (`vostok::mouse_stream` keeps it under its lock). Fixed
/// in size: its slots are given it once, when the stream starts (pages of
/// the stream's own, only with the switch on), and nothing is allocated
/// after.
pub struct Ring {
    slots: &'static mut [Slot; SIZE],
    newest: Mark,
    /// Where a pointer that tells its place was last (patch 271's
    /// treatment: it moves by the pixels between its places).
    place: Option<(i32, i32)>,
}

impl Ring {
    /// An empty ring in `slots`, the stream beginning at `stamp` (its start
    /// mark's, before any packet).
    pub fn new(slots: &'static mut [Slot; SIZE], stamp: Stamp) -> Ring {
        Ring { slots, newest: Mark { stamp, ..Mark::START }, place: None }
    }

    /// `packet`, taken off the queue at `stamp`, as events after the
    /// newest: the move first (the counts a report sums came before it),
    /// then each button's edges in their order, then the wheel. A button
    /// is pressed only while up and let go only while held (a lost report
    /// would break the alternation), as patch 271's buttons are made of
    /// presses and releases, a release winning in one packet. A pointer
    /// that tells its place moves by the pixels between its places, its
    /// first place by nothing (patch 271's `Pending::with`).
    pub fn push(&mut self, packet: Packet, stamp: Stamp) {
        let moved = match (packet.motion, self.place) {
            (Motion::By { x, y }, _) => {
                self.place = None;
                Counts { x, y }
            }
            (Motion::To { x, y }, Some((from_x, from_y))) => {
                self.place = Some((x, y));
                Counts { x: x.wrapping_sub(from_x), y: y.wrapping_sub(from_y) }
            }
            (Motion::To { x, y }, None) => {
                self.place = Some((x, y));
                Counts::ZERO
            }
        };
        let mut totals = self.newest.totals;
        totals.packets = totals.packets.wrapping_add(1);
        if moved != Counts::ZERO {
            totals.counts = totals.counts.plus(moved);
            self.append(stamp, totals.counts, Kind::Move(moved));
        }
        for button in Button::ALL {
            let edges = &mut totals.edges[button.index()];
            if packet.pressed.holds(button) && *edges & 1 == 0 {
                *edges = edges.wrapping_add(1);
                self.append(stamp, totals.counts, Kind::Button(button, Edge::Down));
            }
            let edges = &mut totals.edges[button.index()];
            if packet.released.holds(button) && *edges & 1 != 0 {
                *edges = edges.wrapping_add(1);
                self.append(stamp, totals.counts, Kind::Button(button, Edge::Up));
            }
        }
        if packet.wheel != 0 {
            totals.wheel = totals.wheel.wrapping_add(packet.wheel);
            self.append(stamp, totals.counts, Kind::Wheel(packet.wheel));
        }
        self.newest = Mark { seq: self.newest.seq, stamp, totals };
    }

    fn append(&mut self, stamp: Stamp, counts: Counts, kind: Kind) {
        let seq = self.newest.seq.next();
        self.slots[seq.place()] = Slot { stamp, counts, kind };
        self.newest.seq = seq;
    }

    pub const fn newest(&self) -> Mark {
        self.newest
    }

    /// A pointer that tells its place moves by nothing at its next one
    /// (patch 271's poll letting go of what came: `Pending::NONE`).
    pub fn forget_place(&mut self) {
        self.place = None;
    }

    /// The events after `from` through `to`, as many as `room` holds, put
    /// in `room`; or, when the ring no longer holds the event after
    /// `from`, the range it lost from there.
    pub fn chunk(&self, from: Seq, to: Seq, room: &mut [Event]) -> Chunk {
        let newest = self.newest.seq;
        let oldest = Seq(newest.0.saturating_sub(SIZE as u64 - 1).max(1));
        if from.next() < oldest {
            let first = self.slots[oldest.place()];
            return Chunk::Lost { through: Seq(oldest.0 - 1), counts: first.counts.less(first.kind.moved()) };
        }
        let count = to.min(newest).since(from).min(room.len() as u64) as usize;
        for (at, event) in room[..count].iter_mut().enumerate() {
            let seq = Seq(from.0 + 1 + at as u64);
            let Slot { stamp, counts, kind } = self.slots[seq.place()];
            *event = Event { seq, stamp, counts, kind };
        }
        Chunk::Events(count)
    }
}

/// A chunk of a read of the ring.
pub enum Chunk {
    /// The events after the reader's place through `through` are gone;
    /// `counts` are the totals after `through`.
    Lost { through: Seq, counts: Counts },
    /// This many events, the first after the reader's place.
    Events(usize),
}

/// What a read of the stream gives, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The events after the last step through `through` are no longer in
    /// the ring (the reader fell further behind than it keeps): `moved` is
    /// their summed move; which clicks and wheel steps were among them is
    /// not known (a mark's totals still count them).
    Lost { moved: Counts, through: Seq },
    Event(Event),
}

/// The events a read copies out at a time.
const CHUNK: usize = 32;

/// The events after one mark through another, in order (made by
/// `vostok::mouse_stream::events`): a chunk at a time, each copied under
/// the ring's lock, which is never held while the reader looks at one.
pub struct Events<F> {
    fetch: F,
    /// Read through here, with the totals of the counts there.
    at: Seq,
    counts: Counts,
    to: Mark,
    room: [Event; CHUNK],
    next: usize,
    have: usize,
}

impl<F: FnMut(Seq, Seq, &mut [Event]) -> Chunk> Events<F> {
    /// The events after `from` through `to`; `fetch` copies a chunk of the
    /// ring ([`Ring::chunk`]).
    pub fn new(from: Mark, to: Mark, fetch: F) -> Events<F> {
        Events { fetch, at: from.seq, counts: from.totals.counts, to, room: [Event::NONE; CHUNK], next: 0, have: 0 }
    }
}

impl<F: FnMut(Seq, Seq, &mut [Event]) -> Chunk> Iterator for Events<F> {
    type Item = Step;

    fn next(&mut self) -> Option<Step> {
        if self.next == self.have {
            if self.at >= self.to.seq {
                return None;
            }
            match (self.fetch)(self.at, self.to.seq, &mut self.room) {
                Chunk::Lost { through, counts } => {
                    // lost past the read's end: it ends there, at the end's totals
                    let (through, counts) = if through >= self.to.seq { (self.to.seq, self.to.counts()) } else { (through, counts) };
                    let moved = counts.since(self.counts);
                    (self.at, self.counts) = (through, counts);
                    return Some(Step::Lost { moved, through });
                }
                // nothing more (a mark the ring has not reached: not this ring's)
                Chunk::Events(0) => return None,
                Chunk::Events(have) => (self.next, self.have) = (0, have),
            }
        }
        let event = self.room[self.next];
        self.next += 1;
        (self.at, self.counts) = (event.seq, event.counts);
        Some(Step::Event(event))
    }
}

/// The buttons `test` holds for.
fn buttons(test: impl Fn(Button) -> bool) -> Buttons {
    Button::ALL.into_iter().filter(|&button| test(button)).fold(Buttons::NONE, |all, button| all.after(Buttons::only(button), Buttons::NONE))
}

/// `a` with `b`.
const fn either(a: Buttons, b: Buttons) -> Buttons {
    a.after(b, Buttons::NONE)
}

/// `a` without `b`.
const fn less(a: Buttons, b: Buttons) -> Buttons {
    a.after(Buttons::NONE, b)
}

/// Patch 271's poll reading the stream (the switch on) in place of its
/// inbox's packets. What it hands the game is what the inbox's sum was:
/// the move and the wheel since the last poll and the buttons held, and
/// besides a button pressed and let go between two polls is held at the
/// first and let go at the next (the inbox's sum lost it). The totals make
/// it exact however long the poll was away: nothing it hands depends on
/// the ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Polling {
    /// Handed the game (or let go of) up to here.
    handed: Mark,
    /// Taken up to here: the next hand's end.
    taken: Mark,
    /// The buttons the game was last handed held.
    game: Buttons,
    /// Held in the stream when the poll last let go, with no edge since:
    /// not held for the game until pressed again (the device's state began
    /// anew at each Acquire, as patch 271's `Pending::NONE`).
    ignored: Buttons,
}

impl Polling {
    /// From `start`, the stream's newest when the poll begins to read it.
    pub fn new(start: Mark) -> Polling {
        Polling { handed: start, taken: start, game: Buttons::NONE, ignored: start.held() }
    }

    /// The stream taken up to `newest`: the packets that came since the
    /// last take.
    pub fn take(&mut self, newest: Mark) -> u32 {
        let packets = newest.totals.packets.wrapping_sub(self.taken.totals.packets);
        self.taken = newest;
        packets
    }

    /// The ignored buttons with no edge from the hand to the take.
    fn still_ignored(&self) -> Buttons {
        less(self.ignored, buttons(|button| self.taken.totals.edges_since(self.handed.totals, button) != 0))
    }

    /// The buttons held as taken, as raw input has reported them to the
    /// game (patch 271's `Pending`'s): without one pressed and let go
    /// since the last hand.
    pub fn held(&self) -> Buttons {
        less(self.taken.held(), self.still_ignored())
    }

    /// What was taken let go of: the movement, the wheel and the buttons.
    pub fn let_go(&mut self) {
        self.handed = self.taken;
        self.ignored = self.taken.held();
    }

    /// What the poll hands the game: what was taken since the last hand.
    pub fn hand(&mut self) -> Sample {
        let (from, to) = (self.handed, self.taken);
        let ignored = self.still_ignored();
        let held = less(to.held(), ignored);
        // a press since: an edge from up, two from held
        let pressed = buttons(|button| to.totals.edges_since(from.totals, button) >= if from.held().holds(button) { 2 } else { 1 });
        // one the game did not have held: held for this poll (let go at the next)
        let game = either(held, less(pressed, self.game));
        let moved = to.moved_since(from);
        *self = Polling { handed: to, taken: to, game, ignored };
        Sample { x: moved.x, y: moved.y, wheel: to.totals.wheel.wrapping_sub(from.totals.wheel), held: game }
    }

    /// The stream's mark the poll handed the game (or let go of) up to.
    pub fn handed(&self) -> Mark {
        self.handed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::boxed::Box;
    use std::vec::Vec;

    fn moved(x: i32, y: i32) -> Packet {
        Packet { motion: Motion::By { x, y }, pressed: Buttons::NONE, released: Buttons::NONE, wheel: 0 }
    }

    fn pressed(button: Button) -> Packet {
        Packet { pressed: Buttons::only(button), ..moved(0, 0) }
    }

    fn released(button: Button) -> Packet {
        Packet { released: Buttons::only(button), ..moved(0, 0) }
    }

    fn ring() -> Ring {
        Ring::new(Box::leak(Box::new([Slot::EMPTY; SIZE])), Stamp(0))
    }

    /// Every step of a read of `ring` from `from` to `to`.
    fn read(ring: &Ring, from: Mark, to: Mark) -> Vec<Step> {
        Events::new(from, to, |at, through, room: &mut [Event]| ring.chunk(at, through, room)).collect()
    }

    fn kinds(steps: &[Step]) -> Vec<Kind> {
        steps.iter().map(|step| match step {
            Step::Event(event) => event.kind,
            Step::Lost { .. } => panic!("nothing lost"),
        }).collect()
    }

    #[test]
    fn a_packets_events_come_in_order_the_move_first() {
        let mut ring = Ring::new(Box::leak(Box::new([Slot::EMPTY; SIZE])), Stamp(5));
        let start = ring.newest();
        assert_eq!((start.seq(), start.stamp()), (Seq(0), Stamp(5)));
        ring.push(moved(3, 4), Stamp(10));
        let first = ring.newest();
        ring.push(Packet { pressed: Buttons::only(Button::Left), wheel: 120, ..moved(1, 0) }, Stamp(20));
        ring.push(Packet { released: Buttons::only(Button::Left), ..moved(0, 0) }, Stamp(30));
        let newest = ring.newest();
        assert_eq!((newest.seq(), newest.stamp(), newest.counts()), (Seq(5), Stamp(30), Counts { x: 4, y: 4 }));
        let steps = read(&ring, start, newest);
        assert_eq!(kinds(&steps), [
            Kind::Move(Counts { x: 3, y: 4 }),
            Kind::Move(Counts { x: 1, y: 0 }),
            Kind::Button(Button::Left, Edge::Down),
            Kind::Wheel(120),
            Kind::Button(Button::Left, Edge::Up),
        ]);
        let Step::Event(press) = steps[2] else { panic!("an event") };
        assert_eq!((press.seq, press.stamp, press.counts), (Seq(3), Stamp(20), Counts { x: 4, y: 4 }));
        // a read from the middle, the turn between two marks
        assert_eq!(read(&ring, first, newest)[..], steps[1..]);
        assert_eq!(newest.moved_since(first), Counts { x: 1, y: 0 });
        assert!(read(&ring, newest, newest).is_empty());
        assert!(read(&ring, newest, first).is_empty(), "a range that runs back is empty");
    }

    #[test]
    fn the_edges_alternate_and_tell_the_buttons_held() {
        let mut ring = ring();
        // a release of a button not held, a second press of one held: no edge
        ring.push(released(Button::Right), Stamp(1));
        ring.push(pressed(Button::Right), Stamp(2));
        ring.push(pressed(Button::Right), Stamp(3));
        assert_eq!(ring.newest().seq(), Seq(1));
        assert_eq!(ring.newest().held(), Buttons::only(Button::Right));
        // both of one button in one packet: a press and its release
        let click = Packet { pressed: Buttons::only(Button::Fifth), released: Buttons::only(Button::Fifth), ..moved(0, 0) };
        ring.push(click, Stamp(4));
        assert_eq!(ring.newest().held(), Buttons::only(Button::Right));
        assert_eq!(ring.newest().seq(), Seq(3));
        // the packets count every one
        assert_eq!(ring.newest().totals.packets, 4);
    }

    #[test]
    fn the_totals_wrap_and_their_difference_is_the_move() {
        let mut ring = ring();
        ring.push(moved(i32::MAX - 5, i32::MIN + 3), Stamp(1));
        let before = ring.newest();
        ring.push(moved(10, -7), Stamp(2));
        let after = ring.newest();
        assert_eq!(after.counts(), Counts { x: i32::MIN + 4, y: i32::MAX - 3 });
        assert_eq!(after.moved_since(before), Counts { x: 10, y: -7 });
        // and the poll hands the move across the wrap
        let mut poll = Polling::new(before);
        poll.take(after);
        let sample = poll.hand();
        assert_eq!((sample.x, sample.y), (10, -7));
        // the edge counts wrap too: 2^16 edges and one more is held
        let mut totals = Totals::ZERO;
        totals.edges[0] = u16::MAX;
        let later = Totals { edges: [0, 0, 0, 0, 0], ..totals };
        assert_eq!(later.edges_since(totals, Button::Left), 1);
    }

    #[test]
    fn a_reader_that_fell_behind_gets_the_lost_move_then_the_rest_in_order() {
        let mut ring = ring();
        let start = ring.newest();
        ring.push(moved(1, 2), Stamp(1));
        ring.push(pressed(Button::Left), Stamp(2));
        ring.push(released(Button::Left), Stamp(3));
        let behind = ring.newest();
        for at in 0..SIZE as u64 + 10 {
            ring.push(moved(1, 0), Stamp(10 + at));
        }
        let newest = ring.newest();
        assert_eq!(newest.seq(), Seq(3 + SIZE as u64 + 10));
        let steps = read(&ring, start, newest);
        // the ring keeps the SIZE newest: events 1 to 13 are gone
        assert_eq!(steps[0], Step::Lost { moved: Counts { x: 11, y: 2 }, through: Seq(13) });
        assert_eq!(steps.len(), 1 + SIZE);
        let mut x = 11;
        for (at, step) in steps[1..].iter().enumerate() {
            let Step::Event(event) = step else { panic!("an event") };
            x += 1;
            assert_eq!((event.seq, event.counts), (Seq(14 + at as u64), Counts { x, y: 2 }));
        }
        assert_eq!(Counts { x, y: 2 }, newest.counts());
        // a range lost whole: its move, nothing after
        assert_eq!(read(&ring, start, behind), [Step::Lost { moved: Counts { x: 1, y: 2 }, through: Seq(3) }]);
        // the poll still has the click the ring lost
        let mut poll = Polling::new(start);
        poll.take(newest);
        let sample = poll.hand();
        assert_eq!((sample.x, sample.y, sample.held), (1 + SIZE as i32 + 10, 2, Buttons::only(Button::Left)));
        poll.take(ring.newest());
        assert_eq!(poll.hand().held, Buttons::NONE);
    }

    /// A poll of `ring`'s newest.
    fn poll_now(poll: &mut Polling, ring: &Ring) -> Sample {
        poll.take(ring.newest());
        poll.hand()
    }

    #[test]
    fn a_press_and_release_in_one_poll_is_held_for_it_and_let_go_at_the_next() {
        let mut ring = ring();
        let mut poll = Polling::new(ring.newest());
        ring.push(pressed(Button::Left), Stamp(1));
        ring.push(released(Button::Left), Stamp(2));
        assert_eq!(poll.take(ring.newest()), 2);
        assert_eq!(poll.held(), Buttons::NONE, "raw input's report: not held now");
        assert_eq!(poll.hand().held, Buttons::only(Button::Left));
        assert_eq!(poll_now(&mut poll, &ring).held, Buttons::NONE);
        // a press held over polls, as before
        ring.push(pressed(Button::Right), Stamp(3));
        assert_eq!(poll_now(&mut poll, &ring).held, Buttons::only(Button::Right));
        assert_eq!(poll_now(&mut poll, &ring).held, Buttons::only(Button::Right));
        // a release and a press again within one poll while held: held, as the inbox's sum
        ring.push(released(Button::Right), Stamp(4));
        ring.push(pressed(Button::Right), Stamp(5));
        assert_eq!(poll_now(&mut poll, &ring).held, Buttons::only(Button::Right));
        ring.push(released(Button::Right), Stamp(6));
        assert_eq!(poll_now(&mut poll, &ring).held, Buttons::NONE);
        // the move and the wheel since the last poll
        ring.push(Packet { wheel: -240, ..moved(-3, 9) }, Stamp(7));
        ring.push(moved(1, 1), Stamp(8));
        assert_eq!(poll_now(&mut poll, &ring), Sample { x: -2, y: 10, wheel: -240, held: Buttons::NONE });
        assert_eq!(poll_now(&mut poll, &ring), Sample::default());
        assert_eq!(poll.handed(), ring.newest());
    }

    #[test]
    fn letting_go_forgets_the_buttons_held_until_pressed_again() {
        let mut ring = ring();
        let mut poll = Polling::new(ring.newest());
        ring.push(pressed(Button::Middle), Stamp(1));
        ring.push(moved(5, 5), Stamp(2));
        poll.take(ring.newest());
        poll.let_go();
        assert_eq!(poll.held(), Buttons::NONE);
        assert_eq!(poll.hand(), Sample::default(), "the move and the button let go");
        // its release does nothing, its next press holds it
        ring.push(released(Button::Middle), Stamp(3));
        poll.take(ring.newest());
        assert_eq!(poll.hand().held, Buttons::NONE);
        ring.push(pressed(Button::Middle), Stamp(4));
        poll.take(ring.newest());
        assert_eq!(poll.hand().held, Buttons::only(Button::Middle));
        // a button held through a let-go, let go and pressed again inside one poll: held
        poll.let_go();
        ring.push(released(Button::Middle), Stamp(5));
        ring.push(pressed(Button::Middle), Stamp(6));
        poll.take(ring.newest());
        assert_eq!(poll.held(), Buttons::only(Button::Middle));
        assert_eq!(poll.hand().held, Buttons::only(Button::Middle));
        // what comes after the take survives a let-go (the inbox's queue did)
        ring.push(moved(2, 0), Stamp(7));
        poll.let_go();
        poll.take(ring.newest());
        assert_eq!(poll.hand().x, 2);
    }

    #[test]
    fn a_pointers_places_move_it_by_the_pixels_between() {
        let at = |x, y| Packet { motion: Motion::To { x, y }, ..moved(0, 0) };
        let mut ring = ring();
        ring.push(at(100, 100), Stamp(1));
        assert_eq!((ring.newest().seq(), ring.newest().counts()), (Seq(0), Counts::ZERO), "the first place moves nothing");
        ring.push(at(110, 95), Stamp(2));
        assert_eq!(ring.newest().counts(), Counts { x: 10, y: -5 });
        ring.forget_place();
        ring.push(at(500, 500), Stamp(3));
        assert_eq!(ring.newest().counts(), Counts { x: 10, y: -5 }, "forgotten: a new first place");
        ring.push(moved(1, 1), Stamp(4));
        ring.push(at(0, 0), Stamp(5));
        assert_eq!(ring.newest().counts(), Counts { x: 11, y: -4 }, "a relative packet between: a new first place");
    }

    #[test]
    fn a_span_in_milliseconds() {
        let rate = Rate::of(10_000_000);
        assert_eq!(Stamp(25_000_000).since(Stamp(5_000_000)).milliseconds(rate), 2000);
        assert_eq!(Stamp(5_000_000).since(Stamp(5_004_999)).ticks(), 0);
        assert_eq!(Stamp(10_004_999).since(Stamp(10_000_000)).microseconds(rate), 499);
    }
}
