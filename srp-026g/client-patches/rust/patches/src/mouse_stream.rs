//! Patch 419: the mouse stream (docs/notes/frame-warp.md, "Mouse stream").
//!
//! With the frame warp's switch on ([`frame_warp`]) a thread of its own
//! owns the window the mouse's raw input is posted to
//! (`vostok::mouse_stream`) and waits in GetMessageW; each packet becomes
//! events here as it comes, in its order, stamped with the performance
//! counter: a move, a button's edge, a wheel step. Any thread reads the
//! stream with a [`Reader`] (`vostok::mouse_stream::reader`): its newest
//! [`Mark`] and the [`Event`]s between two marks. The thread never waits
//! for a reader: what they share is atomics, a reader reading again what
//! the thread wrote meanwhile (a seqlock).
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

use core::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use core::sync::atomic::{AtomicU32, AtomicU64, fence};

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
        Err(NotStarted::Lacks) => line(&[NOT, Text("user32 or kernel32 lacks MsgWaitForMultipleObjectsEx, PeekMessageW, GetCurrentThread, SetThreadPriority or CreateThread")]),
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
/// 8000 Hz makes some 8000 a second.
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

/// A mark's words, as [`Shared`] keeps the newest.
const MARK_WORDS: usize = 11;

/// A slot's words: the stamp's two, the counts' two, the kind's three.
const SLOT_WORDS: usize = 7;

impl Mark {
    fn words(self) -> [u32; MARK_WORDS] {
        let Mark { seq, stamp, totals: Totals { counts, wheel, edges, packets } } = self;
        let pair = |low: u16, high: u16| u32::from(low) | u32::from(high) << 16;
        [
            seq.0 as u32,
            (seq.0 >> 32) as u32,
            stamp.0 as u32,
            (stamp.0 >> 32) as u32,
            counts.x as u32,
            counts.y as u32,
            wheel as u32,
            pair(edges[0], edges[1]),
            pair(edges[2], edges[3]),
            u32::from(edges[4]),
            packets,
        ]
    }

    fn of_words(words: [u32; MARK_WORDS]) -> Mark {
        let wide = |low: u32, high: u32| u64::from(low) | u64::from(high) << 32;
        let edges = [words[7] as u16, (words[7] >> 16) as u16, words[8] as u16, (words[8] >> 16) as u16, words[9] as u16];
        Mark {
            seq: Seq(wide(words[0], words[1])),
            stamp: Stamp(wide(words[2], words[3])),
            totals: Totals { counts: Counts { x: words[4] as i32, y: words[5] as i32 }, wheel: words[6] as i32, edges, packets: words[10] },
        }
    }
}

/// An event as the ring keeps it (its number is its place): words the
/// stream's thread writes and readers copy, checked afterwards against
/// [`Shared`]'s `claimed` (a slot is all zeros, a move of nothing, before
/// its first event).
pub struct Slot([AtomicU32; SLOT_WORDS]);

impl Slot {
    #[cfg(test)]
    const fn empty() -> Slot {
        Slot([const { AtomicU32::new(0) }; SLOT_WORDS])
    }

    fn store(&self, stamp: Stamp, counts: Counts, kind: Kind) {
        let (tag, a, b) = match kind {
            Kind::Move(moved) => (0, moved.x as u32, moved.y as u32),
            Kind::Wheel(turn) => (1, turn as u32, 0),
            Kind::Button(button, edge) => (2, button.index() as u32, if edge == Edge::Down { 0 } else { 1 }),
        };
        let words = [stamp.0 as u32, (stamp.0 >> 32) as u32, counts.x as u32, counts.y as u32, tag, a, b];
        for (word, value) in self.0.iter().zip(words) {
            word.store(value, Relaxed);
        }
    }

    /// The words as `seq`'s event: what the stream's thread wrote for it
    /// when the caller's check finds no write begun over it since (else
    /// words of two events, which the caller drops).
    fn load(&self, seq: Seq) -> Event {
        let words = self.0.each_ref().map(|word| word.load(Relaxed));
        let kind = match (words[4], Button::ALL.get(words[5] as usize)) {
            (1, _) => Kind::Wheel(words[5] as i32),
            (2, Some(&button)) => Kind::Button(button, if words[6] == 0 { Edge::Down } else { Edge::Up }),
            _ => Kind::Move(Counts { x: words[5] as i32, y: words[6] as i32 }),
        };
        let stamp = Stamp(u64::from(words[0]) | u64::from(words[1]) << 32);
        Event { seq, stamp, counts: Counts { x: words[2] as i32, y: words[3] as i32 }, kind }
    }
}

/// What the stream's thread and its readers share, all atomics: the
/// stream's thread never waits for a reader, and a reader that read while
/// the thread wrote reads again (a seqlock), so no reader can hold the
/// thread up, whatever its priority or wherever it is preempted.
pub struct Shared {
    /// Even while the newest mark is whole, odd while the thread writes it.
    version: AtomicU32,
    newest: [AtomicU32; MARK_WORDS],
    /// The newest event whose slot is written, stored before the newest
    /// mark: a reader that has a mark finds its events written.
    published: AtomicU64,
    /// The newest event whose slot the thread has begun to write: the slot
    /// of an event less than [`SIZE`] older still holds it.
    claimed: AtomicU64,
    /// The readers' asks to forget a pointer's place, counted.
    forgets: AtomicU32,
}

impl Shared {
    /// No stream yet ([`begin`] starts one).
    pub const fn unbegun() -> Shared {
        Shared {
            version: AtomicU32::new(0),
            newest: [const { AtomicU32::new(0) }; MARK_WORDS],
            published: AtomicU64::new(0),
            claimed: AtomicU64::new(0),
            forgets: AtomicU32::new(0),
        }
    }
}

/// The stream in `shared` and `slots`, beginning at `stamp` (its start
/// mark's): its one writer, for the stream's thread, and a reader for any
/// thread. Once a `shared` (a second stream of one panics: its writer
/// would not be the one).
pub fn begin(shared: &'static Shared, slots: &'static [Slot; SIZE], stamp: Stamp) -> (Writer, Reader) {
    assert!(shared.version.load(Relaxed) == 0, "a mouse stream begun twice");
    let reader = Reader { shared, slots };
    let writer = Writer { reader, newest: Mark { stamp, ..Mark::START }, place: None, forgets: shared.forgets.load(Relaxed) };
    writer.publish();
    (writer, reader)
}

/// The stream's one writer: its thread's. Its own state (the newest, a
/// pointer's place) is its alone; it shares only what it publishes.
pub struct Writer {
    reader: Reader,
    newest: Mark,
    /// Where a pointer that tells its place was last (patch 271's
    /// treatment: it moves by the pixels between its places).
    place: Option<(i32, i32)>,
    /// The readers' asks to forget the place, as far as seen.
    forgets: u32,
}

impl Writer {
    /// `packet`, taken off the queue at `stamp`, as events after the
    /// newest: the move first (the counts a report sums came before it),
    /// then each button's edges in their order, then the wheel; then the
    /// newest mark published. A button is pressed only while up and let go
    /// only while held (a lost report would break the alternation), as
    /// patch 271's buttons are made of presses and releases, a release
    /// winning in one packet. A pointer that tells its place moves by the
    /// pixels between its places, its first place by nothing (patch 271's
    /// `Pending::with`), and its next place by nothing after a reader's
    /// [`Reader::forget_place`].
    pub fn push(&mut self, packet: Packet, stamp: Stamp) {
        let forgets = self.reader.shared.forgets.load(Relaxed);
        if forgets != self.forgets {
            (self.forgets, self.place) = (forgets, None);
        }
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
        self.publish();
    }

    /// An event in the next slot: the write over the slot's old event
    /// claimed first, so that a reader of that one sees it is gone.
    fn append(&mut self, stamp: Stamp, counts: Counts, kind: Kind) {
        let seq = self.newest.seq.next();
        let Reader { shared, slots } = self.reader;
        shared.claimed.store(seq.0, Relaxed);
        fence(Release);
        slots[seq.place()].store(stamp, counts, kind);
        self.newest.seq = seq;
    }

    /// The newest mark, as published (the writer's own: no read of the
    /// shared words).
    pub fn newest(&self) -> Mark {
        self.newest
    }

    /// The newest mark for the readers, its events first.
    fn publish(&self) {
        let shared = self.reader.shared;
        shared.published.store(self.newest.seq.0, Release);
        let version = shared.version.load(Relaxed);
        shared.version.store(version.wrapping_add(1), Relaxed);
        fence(Release);
        for (word, value) in shared.newest.iter().zip(self.newest.words()) {
            word.store(value, Relaxed);
        }
        shared.version.store(version.wrapping_add(2), Release);
    }
}

/// A reader of the stream, for any thread (no lock, no thread of its own:
/// it may be kept and copied).
#[derive(Clone, Copy)]
pub struct Reader {
    shared: &'static Shared,
    slots: &'static [Slot; SIZE],
}

impl Reader {
    /// The newest mark (read again while the stream's thread writes it).
    pub fn newest(self) -> Mark {
        loop {
            let version = self.shared.version.load(Acquire);
            let words = self.shared.newest.each_ref().map(|word| word.load(Relaxed));
            fence(Acquire);
            if version & 1 == 0 && self.shared.version.load(Relaxed) == version {
                return Mark::of_words(words);
            }
            core::hint::spin_loop();
        }
    }

    /// The events after `from` through `to`, in order, a [`Step::Lost`]
    /// for a range the ring no longer holds.
    pub fn events(self, from: Mark, to: Mark) -> Events {
        Events { reader: self, at: from.seq, counts: from.totals.counts, to, gap: None, room: [Event::NONE; CHUNK], next: 0, have: 0 }
    }

    /// A pointer that tells its place moves by nothing at its next place:
    /// patch 271's poll letting go of what came (its `Pending::NONE`).
    pub fn forget_place(self) {
        self.shared.forgets.fetch_add(1, Relaxed);
    }

    /// The events after `from` through `to`, as many as `room` holds, put
    /// in `room`; or the range after `from` the ring no longer holds.
    fn chunk(self, from: Seq, to: Seq, room: &mut [Event]) -> Chunk {
        // the slots through `published` are written, and seen so after this
        let to = to.min(Seq(self.shared.published.load(Acquire)));
        // the oldest event no write has begun over
        let intact = || Seq((self.shared.claimed.load(Relaxed) + 1).saturating_sub(SIZE as u64));
        let oldest = intact();
        if from.next() < oldest {
            return Chunk::Lost { through: Seq(oldest.0 - 1) };
        }
        let count = to.since(from).min(room.len() as u64) as usize;
        for (at, event) in room[..count].iter_mut().enumerate() {
            let seq = Seq(from.0 + 1 + at as u64);
            *event = self.slots[seq.place()].load(seq);
        }
        // a write begun over a slot while it was copied: `claimed` says so
        fence(Acquire);
        let oldest = intact();
        match room[..count].iter().take_while(|event| event.seq < oldest).count() {
            0 => Chunk::Events(count),
            over => Chunk::Lost { through: Seq(from.0 + over as u64) },
        }
    }
}

/// A chunk of a read of the ring.
enum Chunk {
    /// The events after the reader's place through `through` are gone.
    Lost { through: Seq },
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

/// The events after one mark through another, in order ([`Reader::events`]),
/// copied a chunk at a time.
pub struct Events {
    reader: Reader,
    /// Read through here, with the totals of the counts there.
    at: Seq,
    counts: Counts,
    to: Mark,
    /// The events after `at` through this are lost: their move is told
    /// with the next event's totals before it, or with `to`'s.
    gap: Option<Seq>,
    room: [Event; CHUNK],
    next: usize,
    have: usize,
}

impl Events {
    /// The lost range through `through`, the totals there `counts`.
    fn lost(&mut self, through: Seq, counts: Counts) -> Step {
        let moved = counts.since(self.counts);
        (self.at, self.counts) = (through, counts);
        Step::Lost { moved, through }
    }
}

impl Iterator for Events {
    type Item = Step;

    fn next(&mut self) -> Option<Step> {
        loop {
            if let Some(&event) = self.room[..self.have].get(self.next) {
                if let Some(through) = self.gap.take() {
                    return Some(self.lost(through, event.counts.less(event.kind.moved())));
                }
                self.next += 1;
                (self.at, self.counts) = (event.seq, event.counts);
                return Some(Step::Event(event));
            }
            let at = self.gap.unwrap_or(self.at);
            if at >= self.to.seq {
                // lost through the end: the end's totals tell its move
                return self.gap.take().map(|_| self.lost(self.to.seq, self.to.counts()));
            }
            match self.reader.chunk(at, self.to.seq, &mut self.room) {
                Chunk::Lost { through } => (self.gap, self.next, self.have) = (Some(through.min(self.to.seq)), 0, 0),
                // nothing more (a mark the ring has not reached: not this stream's)
                Chunk::Events(0) => return None,
                Chunk::Events(have) => (self.next, self.have) = (0, have),
            }
        }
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
    /// Where the last hand began: it handed what came from here to `handed`
    /// (`handed` itself after a let-go, which hands nothing).
    began: Mark,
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
        Polling { began: start, handed: start, taken: start, game: Buttons::NONE, ignored: start.held() }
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
        self.began = self.taken;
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
        *self = Polling { began: from, handed: to, taken: to, game, ignored };
        Sample { x: moved.x, y: moved.y, wheel: to.totals.wheel.wrapping_sub(from.totals.wheel), held: game }
    }

    /// The stream's mark the poll handed the game (or let go of) up to.
    pub fn handed(&self) -> Mark {
        self.handed
    }

    /// The marks the last hand was between: the game was handed the counts
    /// and the buttons from the first to the second (none after a let-go).
    pub fn last_hand(&self) -> (Mark, Mark) {
        (self.began, self.handed)
    }
}

/// Streams of their own for the tests of the stream's readers (the frame
/// warp's): marks and numbers are made by a stream alone.
#[cfg(test)]
pub mod testing {
    use super::*;
    use std::boxed::Box;

    pub fn moved(x: i32, y: i32) -> Packet {
        Packet { motion: Motion::By { x, y }, pressed: Buttons::NONE, released: Buttons::NONE, wheel: 0 }
    }

    /// A stream of its own, begun at `stamp`.
    pub fn stream(stamp: Stamp) -> (Writer, Reader) {
        let shared = Box::leak(Box::new(Shared::unbegun()));
        let slots: Box<[Slot]> = (0..SIZE).map(|_| Slot::empty()).collect();
        let slots: Box<[Slot; SIZE]> = slots.try_into().unwrap_or_else(|_| panic!("SIZE slots"));
        begin(shared, Box::leak(slots), stamp)
    }

    /// A stream whose packets come a millisecond apart (of a counter of
    /// 1 MHz), from 0.
    pub struct Stream {
        writer: Writer,
        reader: Reader,
        at: u64,
    }

    impl Stream {
        pub fn new() -> Stream {
            let (writer, reader) = stream(Stamp(0));
            Stream { writer, reader, at: 0 }
        }

        pub fn push(&mut self, packet: Packet) {
            self.at += 1000;
            self.writer.push(packet, Stamp(self.at));
        }

        pub fn newest(&self) -> Mark {
            self.reader.newest()
        }
    }

    impl Seq {
        /// A made-up number, for a reader's test.
        pub const fn of(n: u64) -> Seq {
            Seq(n)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{moved, stream};
    use super::*;
    use std::vec::Vec;

    fn pressed(button: Button) -> Packet {
        Packet { pressed: Buttons::only(button), ..moved(0, 0) }
    }

    fn released(button: Button) -> Packet {
        Packet { released: Buttons::only(button), ..moved(0, 0) }
    }

    fn read(reader: Reader, from: Mark, to: Mark) -> Vec<Step> {
        reader.events(from, to).collect()
    }

    fn kinds(steps: &[Step]) -> Vec<Kind> {
        steps
            .iter()
            .map(|step| match step {
                Step::Event(event) => event.kind,
                Step::Lost { .. } => panic!("nothing lost"),
            })
            .collect()
    }

    /// A poll of the stream's newest.
    fn poll_now(poll: &mut Polling, reader: Reader) -> Sample {
        poll.take(reader.newest());
        poll.hand()
    }

    #[test]
    fn a_packets_events_come_in_order_the_move_first() {
        let (mut writer, reader) = stream(Stamp(5));
        let start = reader.newest();
        assert_eq!((start.seq(), start.stamp()), (Seq(0), Stamp(5)));
        writer.push(moved(3, 4), Stamp(10));
        let first = reader.newest();
        writer.push(Packet { pressed: Buttons::only(Button::Left), wheel: 120, ..moved(1, 0) }, Stamp(20));
        writer.push(Packet { released: Buttons::only(Button::Left), ..moved(0, 0) }, Stamp(30));
        let newest = reader.newest();
        assert_eq!((newest.seq(), newest.stamp(), newest.counts()), (Seq(5), Stamp(30), Counts { x: 4, y: 4 }));
        let steps = read(reader, start, newest);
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
        assert_eq!(read(reader, first, newest)[..], steps[1..]);
        assert_eq!(newest.moved_since(first), Counts { x: 1, y: 0 });
        assert!(read(reader, newest, newest).is_empty());
        assert!(read(reader, newest, first).is_empty(), "a range that runs back is empty");
    }

    #[test]
    fn the_edges_alternate_and_tell_the_buttons_held() {
        let (mut writer, reader) = stream(Stamp(0));
        // a release of a button not held, a second press of one held: no edge
        writer.push(released(Button::Right), Stamp(1));
        writer.push(pressed(Button::Right), Stamp(2));
        writer.push(pressed(Button::Right), Stamp(3));
        assert_eq!(reader.newest().seq(), Seq(1));
        assert_eq!(reader.newest().held(), Buttons::only(Button::Right));
        // both of one button in one packet: a press and its release
        let click = Packet { pressed: Buttons::only(Button::Fifth), released: Buttons::only(Button::Fifth), ..moved(0, 0) };
        writer.push(click, Stamp(4));
        assert_eq!(reader.newest().held(), Buttons::only(Button::Right));
        assert_eq!(reader.newest().seq(), Seq(3));
        // the packets count every one
        assert_eq!(reader.newest().totals.packets, 4);
    }

    #[test]
    fn the_totals_wrap_and_their_difference_is_the_move() {
        let (mut writer, reader) = stream(Stamp(0));
        writer.push(moved(i32::MAX - 5, i32::MIN + 3), Stamp(1));
        let before = reader.newest();
        writer.push(moved(10, -7), Stamp(2));
        let after = reader.newest();
        assert_eq!(after.counts(), Counts { x: i32::MIN + 4, y: i32::MAX - 3 });
        assert_eq!(after.moved_since(before), Counts { x: 10, y: -7 });
        // and the poll hands the move across the wrap
        let mut poll = Polling::new(before);
        poll.take(after);
        let sample = poll.hand();
        assert_eq!((sample.x, sample.y), (10, -7));
        // the edges' counts wrap too: 2^16 edges and one more is held
        let mut totals = Totals::ZERO;
        totals.edges[0] = u16::MAX;
        let later = Totals { edges: [0; 5], ..totals };
        assert_eq!(later.edges_since(totals, Button::Left), 1);
        // a mark's words are the mark
        let mark = Mark { seq: Seq(u64::MAX - 1), stamp: Stamp(1 << 40 | 7), totals: Totals { edges: [1, 2, 65535, 4, 5], ..after.totals } };
        assert_eq!(Mark::of_words(mark.words()), mark);
    }

    #[test]
    fn a_reader_that_fell_behind_gets_the_lost_move_then_the_rest_in_order() {
        let (mut writer, reader) = stream(Stamp(0));
        let start = reader.newest();
        writer.push(moved(1, 2), Stamp(1));
        writer.push(pressed(Button::Left), Stamp(2));
        writer.push(released(Button::Left), Stamp(3));
        let behind = reader.newest();
        for at in 0..SIZE as u64 + 10 {
            writer.push(moved(1, 0), Stamp(10 + at));
        }
        let newest = reader.newest();
        assert_eq!(newest.seq(), Seq(3 + SIZE as u64 + 10));
        let steps = read(reader, start, newest);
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
        assert_eq!(read(reader, start, behind), [Step::Lost { moved: Counts { x: 1, y: 2 }, through: Seq(3) }]);
        // the poll still has the click the ring lost
        let mut poll = Polling::new(start);
        poll.take(newest);
        let sample = poll.hand();
        assert_eq!((sample.x, sample.y, sample.held), (1 + SIZE as i32 + 10, 2, Buttons::only(Button::Left)));
        assert_eq!(poll_now(&mut poll, reader).held, Buttons::NONE);
    }

    #[test]
    fn a_reader_on_another_thread_never_sees_half_a_write() {
        // every packet a move of (1, 2) at the stamp of its number: a mark,
        // an event or a lost range made of two writes would show it
        let (mut writer, reader) = stream(Stamp(0));
        const PACKETS: u64 = 200_000;
        let reading = std::thread::spawn(move || {
            let (mut last, mut steps) = (reader.newest(), 0u64);
            while last.seq() < Seq(PACKETS) {
                let newest = reader.newest();
                let counts = newest.counts();
                assert_eq!((counts.y, newest.stamp().ticks()), (2 * counts.x, newest.seq().get()), "a whole mark");
                assert!(newest.seq() >= last.seq());
                // now and then the writer laps the reader while it reads
                std::thread::sleep(std::time::Duration::from_micros(1500 * (newest.seq().get() % 5)));
                let mut at = last;
                for step in reader.events(last, newest) {
                    steps += 1;
                    let (seq, counts) = match step {
                        Step::Event(event) => {
                            assert_eq!(event.seq.get(), at.seq().get() + 1, "in order");
                            assert_eq!((event.stamp.ticks(), event.kind), (event.seq.get(), Kind::Move(Counts { x: 1, y: 2 })));
                            (event.seq, event.counts)
                        }
                        Step::Lost { moved, through } => {
                            assert_eq!(moved, Counts { x: through.since(at.seq()) as i32, y: 2 * through.since(at.seq()) as i32 });
                            (through, at.counts().plus(moved))
                        }
                    };
                    assert_eq!(counts, Counts { x: seq.get() as i32, y: 2 * seq.get() as i32 });
                    at = Mark { seq, stamp: Stamp(seq.get()), totals: Totals { counts, ..at.totals } };
                }
                assert_eq!(at.seq(), newest.seq());
                last = newest;
            }
            steps
        });
        for at in 1..=PACKETS {
            writer.push(moved(1, 2), Stamp(at));
        }
        assert!(reading.join().unwrap() > 0);
    }

    #[test]
    fn a_press_and_release_in_one_poll_is_held_for_it_and_let_go_at_the_next() {
        let (mut writer, reader) = stream(Stamp(0));
        let mut poll = Polling::new(reader.newest());
        writer.push(pressed(Button::Left), Stamp(1));
        writer.push(released(Button::Left), Stamp(2));
        assert_eq!(poll.take(reader.newest()), 2);
        assert_eq!(poll.held(), Buttons::NONE, "raw input's report: not held now");
        assert_eq!(poll.hand().held, Buttons::only(Button::Left));
        assert_eq!(poll_now(&mut poll, reader).held, Buttons::NONE);
        // a press held over polls, as before
        writer.push(pressed(Button::Right), Stamp(3));
        assert_eq!(poll_now(&mut poll, reader).held, Buttons::only(Button::Right));
        assert_eq!(poll_now(&mut poll, reader).held, Buttons::only(Button::Right));
        // a release and a press again within one poll while held: held, as the inbox's sum
        writer.push(released(Button::Right), Stamp(4));
        writer.push(pressed(Button::Right), Stamp(5));
        assert_eq!(poll_now(&mut poll, reader).held, Buttons::only(Button::Right));
        writer.push(released(Button::Right), Stamp(6));
        assert_eq!(poll_now(&mut poll, reader).held, Buttons::NONE);
        // the move and the wheel since the last poll
        writer.push(Packet { wheel: -240, ..moved(-3, 9) }, Stamp(7));
        writer.push(moved(1, 1), Stamp(8));
        assert_eq!(poll_now(&mut poll, reader), Sample { x: -2, y: 10, wheel: -240, held: Buttons::NONE });
        assert_eq!(poll_now(&mut poll, reader), Sample::default());
        assert_eq!(poll.handed(), reader.newest());
    }

    #[test]
    fn letting_go_forgets_the_buttons_held_until_pressed_again() {
        let (mut writer, reader) = stream(Stamp(0));
        let mut poll = Polling::new(reader.newest());
        writer.push(pressed(Button::Middle), Stamp(1));
        writer.push(moved(5, 5), Stamp(2));
        poll.take(reader.newest());
        poll.let_go();
        assert_eq!(poll.held(), Buttons::NONE);
        assert_eq!(poll.hand(), Sample::default(), "the move and the button let go");
        // its release does nothing, its next press holds it
        writer.push(released(Button::Middle), Stamp(3));
        assert_eq!(poll_now(&mut poll, reader).held, Buttons::NONE);
        writer.push(pressed(Button::Middle), Stamp(4));
        assert_eq!(poll_now(&mut poll, reader).held, Buttons::only(Button::Middle));
        // a button held through a let-go, let go and pressed again inside one poll: held
        poll.let_go();
        writer.push(released(Button::Middle), Stamp(5));
        writer.push(pressed(Button::Middle), Stamp(6));
        poll.take(reader.newest());
        assert_eq!(poll.held(), Buttons::only(Button::Middle));
        assert_eq!(poll.hand().held, Buttons::only(Button::Middle));
        // what comes after the take survives a let-go (the inbox's queue did)
        writer.push(moved(2, 0), Stamp(7));
        poll.let_go();
        assert_eq!(poll_now(&mut poll, reader).x, 2);
    }

    #[test]
    fn a_pointers_places_move_it_by_the_pixels_between() {
        let at = |x, y| Packet { motion: Motion::To { x, y }, ..moved(0, 0) };
        let (mut writer, reader) = stream(Stamp(0));
        writer.push(at(100, 100), Stamp(1));
        assert_eq!((reader.newest().seq(), reader.newest().counts()), (Seq(0), Counts::ZERO), "the first place moves nothing");
        writer.push(at(110, 95), Stamp(2));
        assert_eq!(reader.newest().counts(), Counts { x: 10, y: -5 });
        reader.forget_place();
        writer.push(at(500, 500), Stamp(3));
        assert_eq!(reader.newest().counts(), Counts { x: 10, y: -5 }, "forgotten: a new first place");
        writer.push(moved(1, 1), Stamp(4));
        writer.push(at(0, 0), Stamp(5));
        assert_eq!(reader.newest().counts(), Counts { x: 11, y: -4 }, "a relative packet between: a new first place");
    }

    #[test]
    fn a_span_in_milliseconds() {
        let rate = Rate::of(10_000_000);
        assert_eq!(Stamp(25_000_000).since(Stamp(5_000_000)).milliseconds(rate), 2000);
        assert_eq!(Stamp(5_000_000).since(Stamp(5_004_999)).ticks(), 0);
        assert_eq!(Stamp(10_004_999).since(Stamp(10_000_000)).microseconds(rate), 499);
    }
}
