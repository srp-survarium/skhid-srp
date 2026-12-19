//! The frame warp's pictures between frames (docs/notes/frame-warp.md,
//! "Pictures between frames"): whenever the mouse has moved and the display
//! can show another picture, the newest published frame's world turned to
//! the newest mouse reading (patch 420's own turn, `Sight::turned`), its
//! first person kept, its HUD laid over, presented with no sync interval.
//! A game of 30 frames a second on a 144 Hz display turns at 144 pictures a
//! second.
//!
//! All of it on the render thread, the one that owns the Direct3D context
//! (no second thread on Direct3D): a picture is drawn where the render
//! thread is when it is due,
//!
//! - at a draw call of the game ([`on_due`]: patch 423's check point, entered
//!   while the device context's byte is raised),
//! - in its wait for the logic's commands ([`on_logic_wait`]),
//! - in patch 255's frame limit's wait, which with the pictures is at the
//!   frame's screen image ([`before_screen_image`]).
//!
//! The trigger is the mouse: the stream's thread (patch 419), at each
//! packet, raises the byte and sets the show's event when a picture is due
//! by the clock it already reads, or arms its own wait for the moment one
//! will be ([`trigger`], from the schedule the render thread publishes after
//! each Present, [`Armed`]). Whether a picture is drawn is one decision
//! ([`decide`]) of the moment's typed inputs ([`Ask`]).
//!
//! Off (the switch), none of it runs: patch 420's sites are not written.
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use super::layers::{self, Moment, Published, Record};
use super::shown::Showing;
use super::{FrameView, SHOWN, Sight, Turned};
use crate::by_frame;
use crate::frame_warp_stats::{Histogram, Scale, Summary, measuring, pieces};
use crate::low_latency::Span as Ticks;
use crate::mouse_stream::{Counts, Kind, Mark, Stamp, Step};
use crate::vostok::clock::{divide, frequency};
use crate::vostok::device_context::{self, Caller, DueCall, Real};
use crate::vostok::frame_show::{self as d3d, Kit, LogicWait, Object, Refused, Screen, Waker};
use crate::vostok::frame_warp_gate_Pictures as PICTURES;
use crate::vostok::log::{Piece::*, line, parts};
use crate::vostok::mouse_stream as stream;
use crate::vostok::renderer::get_environment;
use crate::vostok::{Context, Flow, FrameWarpOnLogicWaitExit, Lock, NoExit, Thread, ThreadBound};

// ---- the decision -------------------------------------------------------------------

/// A display's refresh rate as Windows tells it (EnumDisplaySettingsW's
/// whole Hz of the window's monitor's current mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rate {
    Hz(u32),
    /// Not told (0 or 1, "the hardware's default", or no answer).
    Unknown,
}

impl Rate {
    /// The refreshes a second the pictures are paced to: the mode's (with a
    /// variable refresh rate the most the display allows), 60 when not told.
    pub fn hz(self) -> u32 {
        match self {
            Rate::Hz(hz) => hz,
            Rate::Unknown => 60,
        }
    }
}

/// The least time between two Presents, the display's refresh period, in
/// the counter's ticks (never 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval(u64);

impl Interval {
    /// `rate`'s period of a counter of `second` ticks a second.
    pub fn of(rate: Rate, second: u64) -> Interval {
        Interval(divide(second, u64::from(rate.hz().max(1))).max(1))
    }

    pub fn ticks(self) -> u64 {
        self.0
    }
}

/// Where a picture is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// At a draw call of the game's (patch 423's check point).
    Draw,
    /// In the render thread's wait for the logic's commands.
    LogicWait,
    /// In patch 255's frame limit's wait.
    LimitWait,
}

impl Place {
    const COUNT: usize = 3;

    fn index(self) -> usize {
        match self {
            Place::Draw => 0,
            Place::LogicWait => 1,
            Place::LimitWait => 2,
        }
    }
}

/// Whose call asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// The render thread, which owns the context.
    Render,
    /// Another (a bake's, a texture load's callbacks).
    Other,
}

/// The game's window, to a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Shown,
    Minimised,
    /// Its back buffer no longer the published layers' size (a resize the
    /// next frame makes the layers again for).
    Resized,
}

/// The sync interval of the game's own Presents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncInterval {
    /// 0: a Present goes at once.
    Free,
    /// 1 (the game's Vertical sync): a Present waits for the display.
    Vsync,
}

/// The GPU, to a picture: the event query ended before each Present (the
/// game's and the pictures').
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gpu {
    /// Every Present's commands done.
    Idle,
    /// Some not yet (or the query answered an error).
    Busy,
}

/// The newest published frame, to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    /// None published.
    None,
    /// Shown as drawn (not first person, a cursor, an optic aimed; or its own
    /// picture not turned: no host, no depth).
    Fixed,
    /// A first-person frame whose own picture was turned: its pictures are.
    Turned { frame: by_frame::Frame, sight: Sight },
}

impl Frame {
    /// What the published frame's record says.
    pub fn of(record: Option<Record>) -> Frame {
        match record {
            None => Frame::None,
            Some(Record { frame: Some(frame), view: Some(FrameView::Turnable(sight)), showing: Showing::Turned { .. }, .. }) => {
                Frame::Turned { frame, sight }
            }
            Some(_) => Frame::Fixed,
        }
    }

    fn turned(&self) -> bool {
        matches!(self, Frame::Turned { .. })
    }
}

/// What a Present showed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Showed {
    /// A picture turned to the stream's `mark` (a frame's own or ours).
    Turned(Mark),
    /// A frame as drawn.
    Unturned,
    /// Not renderer::render's (a loading screen's, flush_hw_commands').
    Elsewhere,
}

/// A Present, when it returned (a frame's or a picture's) or was called
/// (another's), and what it showed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presented {
    pub at: Stamp,
    pub showed: Showed,
}

/// The pictures' timing: the display's interval and the last Present.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    interval: Interval,
    last: Option<Presented>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaceEvent {
    /// The display's interval read (again).
    Display(Interval),
    Presented(Presented),
}

impl Pace {
    pub fn new(interval: Interval) -> Pace {
        Pace { interval, last: None }
    }

    pub fn step(self, event: PaceEvent) -> Pace {
        match event {
            PaceEvent::Display(interval) => Pace { interval, ..self },
            PaceEvent::Presented(presented) => Pace { last: Some(presented), ..self },
        }
    }

    /// One interval after the last Present.
    fn due(&self) -> Option<Stamp> {
        self.last.map(|last| Stamp::at(last.at.ticks().saturating_add(self.interval.0)))
    }

    /// What the mouse stream's thread is told: open while the last Present
    /// was a turned picture of a turnable frame and the game's Presents go
    /// at once, with that picture's reading and the moment the next may go.
    pub fn armed(&self, turned: bool, sync: SyncInterval) -> Armed {
        match (self.last, self.due(), turned, sync) {
            (Some(Presented { showed: Showed::Turned(shown), .. }), Some(due), true, SyncInterval::Free) => {
                Armed::Open { shown: shown.counts(), due }
            }
            _ => Armed::Closed,
        }
    }
}

/// A moment a picture is asked at, its inputs read once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ask {
    pub now: Stamp,
    pub asker: Asker,
    /// The layers' (None: no layers).
    pub moment: Option<Moment>,
    pub frame: Frame,
    /// The stream's newest mark.
    pub newest: Mark,
    /// None before the game's first Present.
    pub window: Option<Window>,
    pub sync: SyncInterval,
}

/// Why no picture was drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The mouse has not moved since the reading on screen.
    Still,
    /// Less than the display's interval since the last Present.
    NotYet,
    /// Inside the frame's tail (the screen image's draw to its Present's return).
    InTail,
    /// The GPU has a Present's commands to finish: a picture would wait or queue behind them.
    GpuBusy,
    /// Not the render thread.
    Other,
    /// The published frame shown as drawn.
    Fixed,
    /// No frame published, no Present yet.
    NoFrame,
    /// The game presented elsewhere since (a loading screen).
    Elsewhere,
    /// The game's vsync on.
    Vsync,
    Minimised,
    Resized,
    /// The layers not ready (made again, stood down).
    NoLayers,
}

impl Why {
    const COUNT: usize = 12;
    const ALL: [Why; Why::COUNT] = [Why::Still, Why::NotYet, Why::InTail, Why::GpuBusy, Why::Other, Why::Fixed,
                                     Why::NoFrame, Why::Elsewhere, Why::Vsync, Why::Minimised, Why::Resized,
                                     Why::NoLayers];

    fn index(self) -> usize {
        Why::ALL.iter().position(|&why| why == self).unwrap_or(0)
    }

    fn words(self) -> &'static str {
        match self {
            Why::Still => "the mouse still ",
            Why::NotYet => ", not yet due ",
            Why::InTail => ", in the frame's tail ",
            Why::GpuBusy => ", the GPU busy ",
            Why::Other => ", another thread ",
            Why::Fixed => ", the view fixed ",
            Why::NoFrame => ", no frame ",
            Why::Elsewhere => ", a loading screen ",
            Why::Vsync => ", vsync ",
            Why::Minimised => ", minimised ",
            Why::Resized => ", resized ",
            Why::NoLayers => ", no layers ",
        }
    }
}

/// What the decision says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// Draw the frame turned by `sight` (its frame's `frame`); `shown` the
    /// reading on screen, `due` the moment the interval allowed it.
    Draw { frame: by_frame::Frame, sight: Sight, shown: Mark, due: Stamp },
    /// The mouse has moved; the display allows a picture at that moment.
    NotYet(Stamp),
    Skip(Why),
}

/// Whether a picture is drawn now: on the render thread, between frames
/// (the back buffer free), of a published frame turned as its own picture
/// was, after no loading screen's Present, the window shown at the layers'
/// size, the game's Presents free of vsync, the mouse moved since the
/// reading on screen (the last Present's), one display interval since that
/// Present, and the GPU done with every Present (asked last: a GetData).
pub fn decide(pace: &Pace, ask: &Ask, gpu: impl FnOnce() -> Gpu) -> Verdict {
    if ask.asker == Asker::Other {
        return Verdict::Skip(Why::Other);
    }
    match ask.moment {
        None => return Verdict::Skip(Why::NoLayers),
        Some(Moment::InTail) => return Verdict::Skip(Why::InTail),
        Some(Moment::BetweenFrames) => {}
    }
    let (frame, sight) = match ask.frame {
        Frame::None => return Verdict::Skip(Why::NoFrame),
        Frame::Fixed => return Verdict::Skip(Why::Fixed),
        Frame::Turned { frame, sight } => (frame, sight),
    };
    let (shown, due) = match (pace.last, pace.due()) {
        (Some(Presented { showed: Showed::Turned(shown), .. }), Some(due)) => (shown, due),
        (Some(Presented { showed: Showed::Elsewhere, .. }), _) => return Verdict::Skip(Why::Elsewhere),
        (Some(Presented { showed: Showed::Unturned, .. }), _) => return Verdict::Skip(Why::Fixed),
        (None, _) | (_, None) => return Verdict::Skip(Why::NoFrame),
    };
    match ask.window {
        None => return Verdict::Skip(Why::NoFrame),
        Some(Window::Minimised) => return Verdict::Skip(Why::Minimised),
        Some(Window::Resized) => return Verdict::Skip(Why::Resized),
        Some(Window::Shown) => {}
    }
    if ask.sync == SyncInterval::Vsync {
        return Verdict::Skip(Why::Vsync);
    }
    if ask.newest.moved_since(shown) == Counts::ZERO {
        return Verdict::Skip(Why::Still);
    }
    if ask.now < due {
        return Verdict::NotYet(due);
    }
    match gpu() {
        Gpu::Busy => Verdict::Skip(Why::GpuBusy),
        Gpu::Idle => Verdict::Draw { frame, sight, shown, due },
    }
}

/// When the picture became due: the interval's moment, or the first move
/// after the reading on screen when it came later.
pub fn became_due(due: Stamp, first_move: Option<Stamp>) -> Stamp {
    first_move.map_or(due, |moved| moved.max(due))
}

// ---- the trigger, the mouse stream's thread -------------------------------------------

/// The pictures' schedule as the stream's thread knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Armed {
    /// No picture can be due (no turnable frame on screen, vsync, a loading
    /// screen, the show not running).
    Closed,
    /// One is due once the mouse's totals are not `shown`'s (the reading on
    /// screen) and the counter is at `due`.
    Open { shown: Counts, due: Stamp },
}

/// What the stream's thread does after its packets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// A picture is due: the byte raised and the show's event set.
    Raise,
    /// One will be at this moment: wake then.
    Arm(Stamp),
    Nothing,
}

impl Armed {
    pub fn trigger(self, newest: Counts, now: Stamp) -> Trigger {
        match self {
            Armed::Closed => Trigger::Nothing,
            Armed::Open { shown, .. } if newest == shown => Trigger::Nothing,
            Armed::Open { due, .. } if now >= due => Trigger::Raise,
            Armed::Open { due, .. } => Trigger::Arm(due),
        }
    }
}

/// [`Armed`] in atomics: the render thread writes it after each Present,
/// the stream's thread reads it after its packets. No lock, no spin: a read
/// during a write may mix two schedules, which makes one hint wrong (a
/// raise the render thread finds not due, or none until the next packet or
/// the render thread's next message), never a picture: the render thread
/// decides each one itself.
pub struct ArmedCell {
    open: AtomicU32,
    shown: AtomicU64,
    due: AtomicU64,
}

impl ArmedCell {
    pub const fn new() -> ArmedCell {
        ArmedCell { open: AtomicU32::new(0), shown: AtomicU64::new(0), due: AtomicU64::new(0) }
    }

    pub fn set(&self, armed: Armed) {
        match armed {
            Armed::Closed => self.open.store(0, Ordering::Release),
            Armed::Open { shown, due } => {
                self.open.store(0, Ordering::Release);
                self.shown.store(u64::from(shown.x as u32) | u64::from(shown.y as u32) << 32, Ordering::Relaxed);
                self.due.store(due.ticks(), Ordering::Relaxed);
                self.open.store(1, Ordering::Release);
            }
        }
    }

    pub fn get(&self) -> Armed {
        if self.open.load(Ordering::Acquire) == 0 {
            return Armed::Closed;
        }
        let shown = self.shown.load(Ordering::Relaxed);
        Armed::Open {
            shown: Counts { x: shown as u32 as i32, y: (shown >> 32) as u32 as i32 },
            due: Stamp::at(self.due.load(Ordering::Relaxed)),
        }
    }
}

static ARMED: ArmedCell = ArmedCell::new();

/// The stream's thread after its packets (or its armed moment): what to do,
/// by the schedule the render thread published.
pub fn trigger(newest: Mark, now: Stamp) -> Trigger {
    ARMED.get().trigger(newest.counts(), now)
}

// ---- the waits --------------------------------------------------------------------

/// The render thread's waits for something else that a picture may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// For the logic's commands (render_process_commands).
    Logic,
    /// Patch 255's frame limit, at the screen image.
    Limit,
}

impl Wait {
    const COUNT: usize = 2;

    fn index(self) -> usize {
        match self {
            Wait::Logic => 0,
            Wait::Limit => 1,
        }
    }
}

/// What ended a wait's system wait (a turn of it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woke {
    /// The show's event: the stream's thread raised a picture.
    Event,
    /// Its timer or timeout: the moment a picture said it will be due, or the
    /// wait's own end.
    Timeout,
}

/// Whether a wait asks for a picture after a turn: at the show's event; at a
/// timeout only once the moment the last ask named has come (a system wait
/// that answers early, or a timer signal left from before, waits again for
/// the rest, and the wait's own end asks nothing).
pub fn asks(woke: Woke, asked: Option<Stamp>, now: Stamp) -> bool {
    match woke {
        Woke::Event => true,
        Woke::Timeout => asked.is_some_and(|at| now >= at),
    }
}

/// How often a wait asked for a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wakes {
    /// At the show's event.
    pub event: u32,
    /// At the moment a picture said it will be due.
    pub moment: u32,
}

impl Wakes {
    pub const NONE: Wakes = Wakes { event: 0, moment: 0 };

    pub fn count(&mut self, woke: Woke) {
        match woke {
            Woke::Event => self.event += 1,
            Woke::Timeout => self.moment += 1,
        }
    }
}

/// One wait of the render thread's that a picture may use, ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waited {
    pub wait: Wait,
    /// From its start to its end, the pictures drawn in it left out.
    pub length: Ticks,
    pub wakes: Wakes,
    /// It ended before the next picture was due by the schedule at its start
    /// (none could be drawn in it).
    pub short: bool,
}

// ---- the stats --------------------------------------------------------------------

/// The pictures' histograms' bins: 0.1 ms each, to 25.6 ms (the last also
/// every longer span).
const BINS: usize = 256;

/// The game's frames a report counts (patch 422's window).
const WINDOW: u32 = 1000;

/// A picture drawn and presented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub place: Place,
    /// From the moment it became due to its draw.
    pub late: Ticks,
    /// From its mouse reading (the stream's last packet then) to its Present called.
    pub reading: Ticks,
    /// Its time on the render thread: the decision, the draw, the Present.
    pub cost: Ticks,
}

/// What the mouse stream's thread did with the pictures' schedule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamCounts {
    /// Raised a picture (the device context's byte and the show's event).
    pub raised: u32,
    /// Armed its wait for a picture's moment.
    pub armed: u32,
    /// Raised at the moment it had armed for.
    pub fired: u32,
    /// Looked again at the render thread's message.
    pub looked: u32,
}

impl StreamCounts {
    fn add(self, more: StreamCounts) -> StreamCounts {
        StreamCounts {
            raised: self.raised.saturating_add(more.raised),
            armed: self.armed.saturating_add(more.armed),
            fired: self.fired.saturating_add(more.fired),
            looked: self.looked.saturating_add(more.looked),
        }
    }
}

/// The asks of one place that drew nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asks {
    pub not_yet: u32,
    /// Any other refusal.
    pub refused: u32,
}

/// A wait's counts in a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaitCounts {
    pub waits: u32,
    /// Their time in all, in the counter's ticks.
    pub ticks: u64,
    pub wakes: Wakes,
    /// Ended before the next picture was due.
    pub short: u32,
}

/// Where the render thread was in the window's frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Parts {
    /// A frame's Present returned to the next screen image.
    scene: Histogram<BINS>,
    /// The frame limit's wait at a screen image.
    limit: Histogram<BINS>,
    /// The screen image after its wait to the frame's Present called.
    tail: Histogram<BINS>,
}

/// The moments a frame's parts are timed from (kept across windows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Marks {
    /// The last frame's Present returned.
    presented: Option<Stamp>,
    /// The frame's tail began (its screen image after the wait).
    tail: Option<Stamp>,
}

/// The pictures of a window of the game's frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
    scale: Scale,
    second: u64,
    frames: u32,
    /// The window's first frame's Present.
    since: Option<Stamp>,
    drawn: [u32; Place::COUNT],
    asks: [Asks; Place::COUNT],
    not: [u32; Why::COUNT],
    reading: Histogram<BINS>,
    late: [Histogram<BINS>; Place::COUNT],
    cost: Histogram<BINS>,
    waits: [WaitCounts; Wait::COUNT],
    parts: Parts,
    marks: Marks,
    stream: StreamCounts,
}

/// A window's lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub frames: u32,
    /// The window's time, in milliseconds.
    pub milliseconds: u32,
    pub drawn: [u32; Place::COUNT],
    pub asks: [Asks; Place::COUNT],
    pub not: [u32; Why::COUNT],
    pub reading: Option<Summary>,
    pub late: [Option<Summary>; Place::COUNT],
    pub cost: Option<Summary>,
    pub waits: [WaitCounts; Wait::COUNT],
    pub scene: Option<Summary>,
    pub limit: Option<Summary>,
    pub tail: Option<Summary>,
    pub stream: StreamCounts,
}

impl Report {
    /// `count` a second of the window.
    fn per_second(&self, count: u32) -> u32 {
        divide(u64::from(count) * 1000, u64::from(self.milliseconds.max(1))) as u32
    }

    fn milliseconds_of(&self, ticks: u64, second: u64) -> u32 {
        divide(ticks.saturating_mul(1000), second.max(1)) as u32
    }
}

impl Tally {
    /// `second`: the counter's ticks a second.
    pub fn new(second: u64) -> Tally {
        Tally {
            scale: Scale::of(second),
            second: second.max(1),
            frames: 0,
            since: None,
            drawn: [0; Place::COUNT],
            asks: [Asks::default(); Place::COUNT],
            not: [0; Why::COUNT],
            reading: Histogram::EMPTY,
            late: [Histogram::EMPTY; Place::COUNT],
            cost: Histogram::EMPTY,
            waits: [WaitCounts::default(); Wait::COUNT],
            parts: Parts { scene: Histogram::EMPTY, limit: Histogram::EMPTY, tail: Histogram::EMPTY },
            marks: Marks { presented: None, tail: None },
            stream: StreamCounts::default(),
        }
    }

    pub fn drew(&mut self, drawn: Drawn) {
        self.drawn[drawn.place.index()] += 1;
        self.late[drawn.place.index()].add(drawn.late, self.scale);
        self.reading.add(drawn.reading, self.scale);
        self.cost.add(drawn.cost, self.scale);
    }

    /// An ask at `place` refused for `why`.
    pub fn not_drawn(&mut self, place: Place, why: Why) {
        let asks = &mut self.asks[place.index()];
        match why {
            Why::NotYet => asks.not_yet = asks.not_yet.saturating_add(1),
            _ => asks.refused = asks.refused.saturating_add(1),
        }
        self.refused(why, 1);
    }

    /// `count` refusals for `why` (another thread's, counted aside).
    pub fn refused(&mut self, why: Why, count: u32) {
        let slot = &mut self.not[why.index()];
        *slot = slot.saturating_add(count);
    }

    pub fn waited(&mut self, waited: Waited) {
        let counts = &mut self.waits[waited.wait.index()];
        counts.waits += 1;
        counts.ticks = counts.ticks.saturating_add(waited.length.0);
        counts.wakes.event = counts.wakes.event.saturating_add(waited.wakes.event);
        counts.wakes.moment = counts.wakes.moment.saturating_add(waited.wakes.moment);
        counts.short += u32::from(waited.short);
        if waited.wait == Wait::Limit {
            self.parts.limit.add(waited.length, self.scale);
        }
    }

    pub fn stream(&mut self, counts: StreamCounts) {
        self.stream = self.stream.add(counts);
    }

    /// A screen image reached at `arrived` (before its wait), its tail begun
    /// at `tail`.
    pub fn screen_image(&mut self, arrived: Stamp, tail: Stamp) {
        if let Some(presented) = self.marks.presented {
            self.parts.scene.add(Ticks(arrived.since(presented).ticks()), self.scale);
        }
        self.marks.tail = Some(tail);
    }

    /// The frame's own Present about to be called at `at`.
    pub fn game_present(&mut self, at: Stamp) {
        if let Some(tail) = self.marks.tail.take() {
            self.parts.tail.add(Ticks(at.since(tail).ticks()), self.scale);
        }
    }

    /// A frame of the game's presented at `at` (its Present returned): a
    /// full window's report.
    pub fn frame(&mut self, at: Stamp) -> Option<Report> {
        self.marks.presented = Some(at);
        let since = *self.since.get_or_insert(at);
        self.frames += 1;
        if self.frames < WINDOW {
            return None;
        }
        let scale = self.scale;
        let report = Report {
            frames: self.frames,
            milliseconds: divide(at.since(since).ticks().saturating_mul(1000), self.second) as u32,
            drawn: self.drawn,
            asks: self.asks,
            not: self.not,
            reading: self.reading.summary(scale),
            late: self.late.map(|late| late.summary(scale)),
            cost: self.cost.summary(scale),
            waits: self.waits,
            scene: self.parts.scene.summary(scale),
            limit: self.parts.limit.summary(scale),
            tail: self.parts.tail.summary(scale),
            stream: self.stream,
        };
        let marks = self.marks;
        *self = Tally { marks, ..Tally::new(self.second) };
        Some(report)
    }
}

fn say(report: &Report, second: u64) {
    let [draw, logic, limit] = report.drawn;
    let pictures = draw + logic + limit;
    parts(&[
        &[Text("frame warp pictures: "), Dec(report.frames), Text(" frames in "), Dec(report.milliseconds),
          Text(" ms ("), Dec(report.per_second(report.frames)), Text(" a second) and "), Dec(pictures),
          Text(" pictures between them ("), Dec(report.per_second(pictures)), Text(" a second): "), Dec(draw),
          Text(" at draw calls, "), Dec(logic), Text(" in the wait for the logic, "), Dec(limit),
          Text(" in the frame limit's; a picture's mouse reading to its Present called ")],
        &pieces(report.reading),
        &[Text("; a picture's time on the render thread ")],
        &pieces(report.cost),
    ]);
    let [draw, logic, limit] = report.late;
    parts(&[
        &[Text("frame warp pictures: drawn after due at draw calls ")],
        &pieces(draw),
        &[Text(", in the wait for the logic ")],
        &pieces(logic),
        &[Text(", in the frame limit's ")],
        &pieces(limit),
    ]);
    let mut not = [Text(""); 2 * Why::COUNT + 1];
    not[0] = Text("frame warp pictures: not drawn: ");
    for (i, why) in Why::ALL.iter().enumerate() {
        not[1 + 2 * i] = Text(why.words());
        not[2 + 2 * i] = Dec(report.not[i]);
    }
    line(&not);
    // where the asks came from, and the stream's thread's part
    let [draw, logic, limit] = report.asks;
    let s = report.stream;
    line(&[Text("frame warp pictures: asks not drawn at draw calls "), Dec(draw.not_yet), Text(" not yet, "),
           Dec(draw.refused), Text(" refused; in the wait for the logic "), Dec(logic.not_yet), Text(" not yet, "),
           Dec(logic.refused), Text(" refused; in the frame limit's "), Dec(limit.not_yet), Text(" not yet, "),
           Dec(limit.refused), Text(" refused; the stream's thread raised "), Dec(s.raised), Text(", armed "),
           Dec(s.armed), Text(", raised at its armed moment "), Dec(s.fired), Text(", looked again "),
           Dec(s.looked)]);
    // where the render thread was
    let [logic, limit] = report.waits;
    parts(&[
        &[Text("frame warp pictures: waits for the logic "), Dec(logic.waits), Text(" ("),
          Dec(report.milliseconds_of(logic.ticks, second)), Text(" ms; woken "), Dec(logic.wakes.event),
          Text(" by the show, "), Dec(logic.wakes.moment), Text(" at a due moment), the frame limit's "),
          Dec(limit.waits), Text(" ("), Dec(report.milliseconds_of(limit.ticks, second)), Text(" ms; woken "),
          Dec(limit.wakes.event), Text(", "), Dec(limit.wakes.moment), Text("; "), Dec(limit.short),
          Text(" ended before a picture was due); a frame's Present to its next screen image ")],
        &pieces(report.scene),
        &[Text(", the limit's wait ")],
        &pieces(report.limit),
        &[Text(", the screen image to its Present ")],
        &pieces(report.tail),
    ]);
}

// ---- the show -------------------------------------------------------------------

/// Why the pictures stood down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// The kit could not be made.
    Refused(Refused),
    /// A picture's Present failed (its HRESULT: the device removed or reset).
    Present(u32),
}

/// The pictures' state: one enum, `K` the kit of Direct3D objects (the
/// render thread's).
pub enum Show<K> {
    /// The switch off.
    Off,
    /// On, nothing made: the first published frame makes the kit.
    Unmade,
    Running { kit: K, pace: Pace, tally: Tally },
    Lost(Lost),
}

pub enum Event<K> {
    Started,
    Made { kit: K, interval: Interval, second: u64 },
    Refused(Refused),
    /// A picture's Present failed.
    Failed(u32),
    Pace(PaceEvent),
}

impl<K> Show<K> {
    /// The one transition, total over the events (one that does not apply
    /// to the state leaves it).
    pub fn step(self, event: Event<K>) -> Show<K> {
        match (self, event) {
            (Show::Off, Event::Started) => Show::Unmade,
            (Show::Unmade, Event::Made { kit, interval, second }) => {
                Show::Running { kit, pace: Pace::new(interval), tally: Tally::new(second) }
            }
            (Show::Unmade, Event::Refused(why)) => Show::Lost(Lost::Refused(why)),
            (Show::Running { .. }, Event::Failed(code)) => Show::Lost(Lost::Present(code)),
            (Show::Running { kit, pace, tally }, Event::Pace(event)) => Show::Running { kit, pace: pace.step(event), tally },
            (state, _) => state,
        }
    }
}

static SHOW: Lock<Show<ThreadBound<Kit>>> = Lock::new(Show::Off);

/// A picture asked for by another thread than the render thread (counted
/// without the show's lock: a bake's draw never waits for a picture).
static OTHER: AtomicU32 = AtomicU32::new(0);

fn drive(thread: &Thread, event: Event<ThreadBound<Kit>>) {
    SHOW.with(thread, |show| *show = core::mem::replace(show, Show::Off).step(event));
}

/// The render output's member of the Present's chain (`render_output.present`)
/// runs while the pictures may: from the start to a stand-down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pictures {
    Off,
    On,
}

impl crate::vostok::GateState for Pictures {
    const INACTIVE: Self = Pictures::Off;
}

/// Patch 420's start with the switch on (its sites written): the pictures
/// wait for the first published frame; with `SKHID_FRAME_WARP_PICTURES=off`
/// (a diagnostic, the A/B of the feel test) none, each frame's own turn
/// alone, the frame limit's wait at the Present as without the warp.
pub fn start(thread: &Thread) {
    let mut room = [0u8; 4];
    let len = get_environment(thread, c"SKHID_FRAME_WARP_PICTURES", &mut room);
    if room.get(..len) == Some(&b"off"[..]) {
        line(&[Text("frame warp: SKHID_FRAME_WARP_PICTURES=off: no pictures between frames, "),
               Text("each frame's own turn alone")]);
        return;
    }
    drive(thread, Event::Started);
    PICTURES.update(thread, |pictures| *pictures = Pictures::On);
}

/// The show's event and wait while the pictures run.
fn waker(thread: &Thread) -> Option<Waker> {
    SHOW.with(thread, |show| match show {
        Show::Running { kit, .. } => kit.get(thread).map(Kit::waker),
        Show::Off | Show::Unmade | Show::Lost(_) => None,
    })
}

fn stood_down(thread: &Thread, lost: Lost) {
    ARMED.set(Armed::Closed);
    PICTURES.update(thread, |pictures| *pictures = Pictures::Off);
    let head = Text("frame warp: no pictures between frames: ");
    match lost {
        Lost::Refused(Refused::NoDevice) => line(&[head, Text("no render device")]),
        Lost::Refused(Refused::Lacks) => {
            line(&[head, Text("no WaitForMultipleObjects, PostThreadMessageW, MonitorFromWindow or EnumDisplaySettingsW")])
        }
        Lost::Refused(Refused::Event(error)) => line(&[head, Text("CreateEventA failed, error "), Dec(error)]),
        Lost::Refused(Refused::Call(object, code)) => {
            let object = match object {
                Object::VertexShader => "vertex shader",
                Object::PixelShader => "pixel shader",
                Object::Sampler => "sampler",
                Object::Buffer => "constant buffer",
                Object::Rasterizer => "rasterizer state",
                Object::Query => "query",
            };
            line(&[head, Text("the device made no "), Text(object), Text(", "), Hex(code)])
        }
        Lost::Present(code) => line(&[head, Text("a picture's Present failed, "), Hex(code)]),
    }
}

/// `render_output.present`, its chain's last member (gated: while the
/// pictures may run): a Present of the game's about to be called. Its
/// render output kept for the pictures, the GPU's query ended before it, the
/// frame's tail timed, and a Present not of the frame's tail (a loading
/// screen's) told: no picture until the next frame is published.
pub fn on_game_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    d3d::keep_output(ctx);
    let thread = ctx.thread();
    let frame = matches!(layers::moment(thread), Some(Moment::InTail));
    let real = device_context::real(thread);
    let at = Stamp::now(thread);
    SHOW.with(thread, |show| {
        let Show::Running { kit, pace, tally } = show else { return };
        if let (Some(kit), Some(real)) = (kit.get(thread), real.as_ref()) {
            kit.end(real);
        }
        match frame {
            true => tally.game_present(at),
            false => {
                *pace = pace.step(PaceEvent::Presented(Presented { at, showed: Showed::Elsewhere }));
                ARMED.set(Armed::Closed);
            }
        }
    });
    Flow::Continue
}

/// `renderer.present_kept` (from patch 420's `on_presented`, the frame just
/// published): the kit made at the first frame, the display's rate read
/// again when the window's monitor or size changed, the frame's Present and
/// what it showed taken into the schedule, the stream's thread told.
pub fn presented(thread: &Thread) {
    let at = Stamp::now(thread);
    let record = layers::with_published(thread, |published| published.as_ref().map(Published::record));
    let frame = Frame::of(record);
    let showed = match record.map(|record| record.showing) {
        Some(Showing::Turned { mark, .. }) => Showed::Turned(mark),
        Some(Showing::Unturned) | None => Showed::Unturned,
    };
    let second = frequency(thread);
    let unmade = SHOW.with(thread, |show| matches!(show, Show::Unmade));
    if unmade && record.is_some() {
        match Kit::make(thread) {
            Ok(kit) => {
                drive(thread, Event::Made { kit: ThreadBound::new(thread, kit), interval: Interval::of(Rate::Unknown, second),
                                            second });
                line(&[Text("frame warp: pictures between frames: ready (present.ps compiled again, its turn and "),
                       Text("the layers of the newest frame, presented with no sync interval)")]);
            }
            Err(why) => {
                drive(thread, Event::Refused(why));
                stood_down(thread, Lost::Refused(why));
            }
        }
    }
    let screen = d3d::screen(thread);
    let reader = stream::reader(thread);
    let (report, display) = SHOW.with(thread, |show| {
        let Show::Running { kit, pace, tally } = show else { return (None, None) };
        let Some(kit) = kit.get(thread) else { return (None, None) };
        let display = screen.as_ref().and_then(|screen| kit.display_changed(thread, screen));
        if let Some((rate, _)) = display {
            *pace = pace.step(PaceEvent::Display(Interval::of(rate, second)));
        }
        *pace = pace.step(PaceEvent::Presented(Presented { at, showed }));
        let sync = screen.map_or(SyncInterval::Free, |screen| screen.sync());
        let armed = pace.armed(frame.turned(), sync);
        // the schedule for the frames' next part (the tail closed it): the stream's thread looks
        // again when a move came after the frame's own reading
        ARMED.set(armed);
        if let (Armed::Open { shown, .. }, Some(reader)) = (armed, reader)
            && reader.newest().counts() != shown
        {
            kit.wake_stream(thread);
        }
        tally.refused(Why::Other, OTHER.swap(0, Ordering::Relaxed));
        tally.stream(d3d::stream_counts(thread));
        (tally.frame(at), display.map(|(rate, name)| (rate, name, Interval::of(rate, second))))
    });
    if let Some((rate, name, interval)) = display {
        let name = core::str::from_utf8(&name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())]).unwrap_or("?");
        let told = match rate {
            Rate::Hz(_) => "",
            Rate::Unknown => " (its rate not told: 60)",
        };
        let micros = divide(interval.ticks().saturating_mul(1000 * 1000), second.max(1)) as u32;
        line(&[Text("frame warp: pictures paced to the display's "), Dec(rate.hz()), Text(" Hz"), Text(told),
               Text(", "), Text(name), Text(": at most one each "), Dec(micros), Text(" us")]);
    }
    if let Some(report) = report
        && measuring(thread)
    {
        say(&report, second);
    }
}

/// What a picture asked for came to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Outcome {
    Drawn,
    /// Due at this moment.
    NotYet(Stamp),
    Skipped,
}

/// A picture drawn, before its Present.
struct Ready {
    frame: by_frame::Frame,
    turned: Turned,
    shown: Mark,
    due: Stamp,
    screen: Screen,
}

/// Why a picture asked for was not drawn.
enum Not {
    Yet(Stamp),
    Skip(Why),
}

/// A picture asked for at `place`, on the render thread, `real` the real
/// context: decided, and drawn and presented when the decision says so.
fn picture(thread: &Thread, real: &Real<'_>, place: Place) -> Outcome {
    let now = Stamp::now(thread);
    let moment = layers::moment(thread);
    let Some(reader) = stream::reader(thread) else { return Outcome::Skipped };
    let newest = reader.newest();
    let screen = d3d::screen(thread);
    // decided and drawn under the show's lock and the layers' (the published frame borrowed)
    let ready = SHOW.with(thread, |show| {
        let Show::Running { kit, pace, tally } = show else { return Err(Outcome::Skipped) };
        let Some(kit) = kit.get(thread) else { return Err(Outcome::Skipped) };
        let pace = *pace;
        let drawn = layers::with_published(thread, |published| {
            let frame = Frame::of(published.as_ref().map(Published::record));
            let window = match (&screen, &published) {
                (Some(screen), Some(published)) => Some(screen.window(published.made().shape().hud())),
                _ => None,
            };
            let sync = screen.map_or(SyncInterval::Free, |screen| screen.sync());
            let ask = Ask { now, asker: Asker::Render, moment, frame, newest, window, sync };
            match decide(&pace, &ask, || kit.gpu(real)) {
                Verdict::Draw { frame, sight, shown, due } => {
                    // the decision had both (a frame, a window)
                    let (Some(published), Some(screen)) = (published, screen) else { return Err(Not::Skip(Why::NoFrame)) };
                    // with the margin the published frame was drawn with (its record's crop)
                    let crop = published.record().crop;
                    let turned = sight.turned(newest, crop);
                    if !kit.draw(real, &published, &screen, &turned.warp.constant(crop)) {
                        return Err(Not::Skip(Why::NoFrame));
                    }
                    // no raise on this schedule while the picture is presented: the next is published after
                    ARMED.set(Armed::Closed);
                    Ok(Ready { frame, turned, shown, due, screen })
                }
                Verdict::NotYet(at) => Err(Not::Yet(at)),
                Verdict::Skip(why) => Err(Not::Skip(why)),
            }
        });
        drawn.map_err(|not| match not {
            Not::Yet(at) => {
                tally.not_drawn(place, Why::NotYet);
                Outcome::NotYet(at)
            }
            Not::Skip(why) => {
                tally.not_drawn(place, why);
                Outcome::Skipped
            }
        })
    });
    let Ready { frame, turned, shown, due, screen } = match ready {
        Ok(ready) => ready,
        Err(outcome) => return outcome,
    };
    // the record before the Present, as a frame's own at its screen image
    let showing = Showing::Turned { mark: newest, turn: turned.turn, look: turned.look };
    SHOWN.with(thread, |shown| shown.drawn(frame, showing));
    let presented = d3d::present(thread, &screen);
    let first_move = reader.events(shown, newest).find_map(|step| match step {
        Step::Event(event) if matches!(event.kind, Kind::Move(_)) => Some(event.stamp),
        Step::Event(_) | Step::Lost { .. } => None,
    });
    let after = reader.newest();
    let failed = SHOW.with(thread, |show| {
        let Show::Running { kit, pace, tally } = show else { return None };
        let presented = match presented {
            Some(presented) if presented.code & 1 << 31 == 0 => presented,
            Some(presented) => return Some(presented.code),
            None => return Some(0),
        };
        *pace = pace.step(PaceEvent::Presented(Presented { at: presented.returned, showed: Showed::Turned(newest) }));
        tally.drew(Drawn {
            place,
            late: Ticks(now.since(became_due(due, first_move)).ticks()),
            reading: Ticks(presented.called.since(newest.stamp()).ticks()),
            cost: Ticks(presented.returned.since(now).ticks()),
        });
        let armed = pace.armed(true, screen.sync());
        ARMED.set(armed);
        if after.counts() != newest.counts()
            && let Some(kit) = kit.get(thread)
        {
            kit.wake_stream(thread);
        }
        None
    });
    match failed {
        None => {
            SHOWN.with(thread, |shown| shown.presented(after.seq()));
            Outcome::Drawn
        }
        Some(code) => {
            drive(thread, Event::Failed(code));
            stood_down(thread, Lost::Present(code));
            Outcome::Skipped
        }
    }
}

/// What a wait's wake asks: the moment a picture will be due, to wake again then.
fn asked(thread: &Thread, real: Option<&Real<'_>>, place: Place) -> Option<u64> {
    match picture(thread, real?, place) {
        Outcome::NotYet(at) => Some(at.ticks()),
        Outcome::Drawn | Outcome::Skipped => None,
    }
}

/// The stream's thread told to look at the schedule again: after a draw
/// call found a picture not due yet, it arms for the moment (the draw calls
/// do not ask again meanwhile: the byte stays low until the stream raises it).
fn look_again(thread: &Thread) {
    SHOW.with(thread, |show| {
        if let Show::Running { kit, .. } = show
            && let Some(kit) = kit.get(thread)
        {
            kit.wake_stream(thread);
        }
    });
}

/// Patch 423's check point (from `device_context::on_due`): a draw call of
/// the game's while the byte is raised. On the render thread, the byte
/// lowered and a picture asked for; one not due yet leaves the byte low and
/// tells the stream's thread to raise it at its moment. On another thread
/// the byte is left for the render thread.
pub fn on_due(call: &DueCall<'_>) {
    match call.caller() {
        Caller::Other(_) => {
            OTHER.fetch_add(1, Ordering::Relaxed);
        }
        Caller::Render(real) => {
            call.lower();
            if let Outcome::NotYet(_) = picture(call.thread(), real, Place::Draw) {
                look_again(call.thread());
            }
        }
    }
}

/// The milliseconds render_process_commands waits for the logic's commands
/// at a time (its push 10h at 0x21394, after 64 yields).
const LOGIC_WAIT: u32 = 16;

/// The pictures' schedule's next due moment, for a wait that begins: None
/// when no picture can be due (the schedule closed).
fn next_due() -> Option<Stamp> {
    match ARMED.get() {
        Armed::Open { due, .. } => Some(due),
        Armed::Closed => None,
    }
}

/// `render_channel.wait` (after patch 286's stamp): render_process_commands
/// about to wait for the logic's commands, while the pictures run: the wait
/// made by us from its start (in place of its 64 yields and its event's
/// wait of 16 ms): the channel's event, the same 16 ms, the task pool told,
/// woken for a due picture too. With the wait argument 0, or the pictures
/// not running, the game's own.
pub fn on_logic_wait(ctx: &mut Context<'_>) -> Flow<FrameWarpOnLogicWaitExit> {
    let thread = ctx.thread();
    let Some(waker) = waker(thread) else { return Flow::Continue };
    let Some(wait) = LogicWait::at(ctx) else { return Flow::Continue };
    let real = device_context::real(thread);
    let due = next_due();
    let (length, wakes) = wait.wait(thread, waker, LOGIC_WAIT, &mut |thread| asked(thread, real.as_ref(), Place::LogicWait));
    let short = due.is_none_or(|due| Stamp::now(thread) < due);
    SHOW.with(thread, |show| {
        if let Show::Running { tally, .. } = show {
            tally.waited(Waited { wait: Wait::Logic, length: Ticks(length), wakes, short });
        }
    });
    Flow::Exit(FrameWarpOnLogicWaitExit::Waited)
}

/// `screen.warp` before the frame's turn (from patch 420's `on_screen`):
/// while the pictures run, patch 255's frame limit waits here, between two
/// frames, woken for due pictures; the frame is then turned to the reading
/// after its wait and presented at the end of its tail. The tail begins:
/// the schedule is closed until the frame's Present returned (no picture can
/// be drawn in it, so the stream's thread raises none there).
pub fn before_screen_image(thread: &Thread) {
    let Some(waker) = waker(thread) else { return };
    let arrived = Stamp::now(thread);
    let waited = crate::frame_limit::step_at_screen_image(thread).map(|due| {
        let next = next_due();
        let real = device_context::real(thread);
        let (length, wakes) =
            d3d::wait_until(thread, waker, due, &mut |thread| asked(thread, real.as_ref(), Place::LimitWait));
        let short = next.is_none_or(|next| Stamp::now(thread) < next);
        crate::frame_limit::add_waited(thread, length);
        Waited { wait: Wait::Limit, length: Ticks(length), wakes, short }
    });
    ARMED.set(Armed::Closed);
    let tail = Stamp::now(thread);
    SHOW.with(thread, |show| {
        if let Show::Running { tally, .. } = show {
            if let Some(waited) = waited {
                tally.waited(waited);
            }
            tally.screen_image(arrived, tail);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_warp::homography::Projection;
    use crate::frame_warp::look::{Climb, Factors, Invert, Look};
    use crate::mouse_pitch::Pitch;
    use crate::mouse_stream::testing::{Stream, moved};
    use crate::vostok::mouse::View;

    /// 1 tick = 1 us (the test stream's counter); a 144 Hz display.
    const SECOND: u64 = 1_000_000;

    fn sight(mark: Mark) -> Sight {
        Sight {
            mark,
            look: Look { yaw: 1.0, pitch: 0.25, climb: Climb::Rested(0.0) },
            factors: Factors { sensitivity: 1.0, fov_factor: 1.0, invert: Invert::Off, pitch: Pitch::Same, view: View::Up },
            projection: Projection::of_fov(65f32.to_radians(), 16.0 / 9.0).unwrap(),
        }
    }

    fn turned(frame: u32, mark: Mark) -> Frame {
        Frame::Turned { frame: by_frame::Frame(frame), sight: sight(mark) }
    }

    /// A frame's own picture, turned to `mark`, presented at `at`.
    fn pace_after(mark: Mark, at: u64) -> Pace {
        Pace::new(Interval::of(Rate::Hz(144), SECOND))
            .step(PaceEvent::Presented(Presented { at: Stamp::at(at), showed: Showed::Turned(mark) }))
    }

    fn ask(now: u64, frame: Frame, newest: Mark) -> Ask {
        Ask { now: Stamp::at(now), asker: Asker::Render, moment: Some(Moment::BetweenFrames), frame, newest,
              window: Some(Window::Shown), sync: SyncInterval::Free }
    }

    #[test]
    fn the_interval_is_the_displays() {
        assert_eq!(Interval::of(Rate::Hz(144), SECOND).ticks(), 6944);
        assert_eq!(Interval::of(Rate::Hz(60), 10_000_000).ticks(), 166_666);
        // not told (0, 1: the hardware's default): 60
        assert_eq!(Interval::of(Rate::Unknown, SECOND), Interval::of(Rate::Hz(60), SECOND));
    }

    /// A move after the reading on screen, one interval after the last
    /// Present, between frames, the GPU done: drawn; each condition alone
    /// refuses it, the GPU asked only when all the others hold.
    #[test]
    fn a_picture_is_drawn_when_every_condition_holds_and_not_otherwise() {
        let mut stream = Stream::new();
        stream.push(moved(10, 0));
        let shown = stream.newest();
        let frame = turned(7, shown);
        let pace = pace_after(shown, 2000);
        stream.push(moved(3, 1));
        let newest = stream.newest();
        let at = 2000 + 6944;
        let idle = || Gpu::Idle;
        match decide(&pace, &ask(at, frame, newest), idle) {
            Verdict::Draw { frame, shown: on_screen, due, .. } => {
                assert_eq!((frame, on_screen, due), (by_frame::Frame(7), shown, Stamp::at(at)));
            }
            other => panic!("{other:?}"),
        }
        let refused = |ask: Ask, pace: &Pace| {
            let mut asked = false;
            let verdict = decide(pace, &ask, || {
                asked = true;
                Gpu::Idle
            });
            assert!(!asked, "the GPU asked for a picture refused before it: {verdict:?}");
            verdict
        };
        let base = ask(at, frame, newest);
        // (a) the mouse still since the reading on screen (a click alone moves nothing)
        assert_eq!(refused(Ask { newest: shown, ..base }, &pace), Verdict::Skip(Why::Still));
        // (b) under one interval since the last Present
        assert_eq!(refused(Ask { now: Stamp::at(at - 1), ..base }, &pace), Verdict::NotYet(Stamp::at(at)));
        // (c) inside the frame's tail, or no layers
        assert_eq!(refused(Ask { moment: Some(Moment::InTail), ..base }, &pace), Verdict::Skip(Why::InTail));
        assert_eq!(refused(Ask { moment: None, ..base }, &pace), Verdict::Skip(Why::NoLayers));
        // (d) the published frame not turned, or none
        assert_eq!(refused(Ask { frame: Frame::Fixed, ..base }, &pace), Verdict::Skip(Why::Fixed));
        assert_eq!(refused(Ask { frame: Frame::None, ..base }, &pace), Verdict::Skip(Why::NoFrame));
        // (e) another thread
        assert_eq!(refused(Ask { asker: Asker::Other, ..base }, &pace), Verdict::Skip(Why::Other));
        // the window, vsync
        assert_eq!(refused(Ask { window: Some(Window::Minimised), ..base }, &pace), Verdict::Skip(Why::Minimised));
        assert_eq!(refused(Ask { window: Some(Window::Resized), ..base }, &pace), Verdict::Skip(Why::Resized));
        assert_eq!(refused(Ask { window: None, ..base }, &pace), Verdict::Skip(Why::NoFrame));
        assert_eq!(refused(Ask { sync: SyncInterval::Vsync, ..base }, &pace), Verdict::Skip(Why::Vsync));
        // a loading screen presented since, or nothing presented yet
        let elsewhere = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(2100), showed: Showed::Elsewhere }));
        assert_eq!(refused(base, &elsewhere), Verdict::Skip(Why::Elsewhere));
        let fresh = Pace::new(Interval::of(Rate::Hz(144), SECOND));
        assert_eq!(refused(base, &fresh), Verdict::Skip(Why::NoFrame));
        // the GPU busy: asked last
        assert_eq!(decide(&pace, &base, || Gpu::Busy), Verdict::Skip(Why::GpuBusy));
    }

    /// Each picture's Present is the next one's start: a picture at the
    /// display's rate while the mouse moves, none while it is still.
    #[test]
    fn pictures_follow_the_display_while_the_mouse_moves() {
        let mut stream = Stream::new();
        stream.push(moved(1, 0));
        let first = stream.newest();
        let frame = turned(1, first);
        let mut pace = pace_after(first, 1000);
        let mut drawn = vec![];
        // the stream's packets a millisecond apart, a decision at each
        for _ in 0..40 {
            stream.push(moved(2, 0));
            let newest = stream.newest();
            let now = newest.stamp().ticks();
            if let Verdict::Draw { .. } = decide(&pace, &ask(now, frame, newest), || Gpu::Idle) {
                drawn.push(now);
                pace = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(now), showed: Showed::Turned(newest) }));
            }
        }
        // 1 ms packets: the first at or past each 6.944 ms
        assert_eq!(drawn, [8000, 15_000, 22_000, 29_000, 36_000]);
        // the mouse stops: one picture more shows its last moves (37 to 41 ms), then none
        let last = stream.newest();
        let now = last.stamp().ticks() + 50_000;
        assert!(matches!(decide(&pace, &ask(now, frame, last), || Gpu::Idle), Verdict::Draw { .. }));
        pace = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(now), showed: Showed::Turned(last) }));
        assert_eq!(decide(&pace, &ask(now + 50_000, frame, last), || Gpu::Idle), Verdict::Skip(Why::Still));
    }

    /// The stream's thread raises when a move makes a picture due, arms for
    /// the moment it will be, and does nothing while closed or still.
    #[test]
    fn the_trigger_raises_or_arms() {
        let shown = Counts { x: 5, y: -2 };
        let open = Armed::Open { shown, due: Stamp::at(9000) };
        let moved = Counts { x: 6, y: -2 };
        assert_eq!(open.trigger(moved, Stamp::at(9000)), Trigger::Raise);
        assert_eq!(open.trigger(moved, Stamp::at(8000)), Trigger::Arm(Stamp::at(9000)));
        assert_eq!(open.trigger(shown, Stamp::at(9500)), Trigger::Nothing);
        assert_eq!(Armed::Closed.trigger(moved, Stamp::at(9500)), Trigger::Nothing);
        // the cell keeps it, negative counts included
        let cell = ArmedCell::new();
        assert_eq!(cell.get(), Armed::Closed);
        cell.set(open);
        assert_eq!(cell.get(), open);
        cell.set(Armed::Closed);
        assert_eq!(cell.get(), Armed::Closed);
    }

    /// Open only after a turned Present of a turnable frame with the game's
    /// Presents free.
    #[test]
    fn the_schedule_is_open_only_after_a_turned_picture() {
        let mut stream = Stream::new();
        stream.push(moved(1, 1));
        let mark = stream.newest();
        let pace = pace_after(mark, 500);
        assert_eq!(pace.armed(true, SyncInterval::Free), Armed::Open { shown: mark.counts(), due: Stamp::at(500 + 6944) });
        assert_eq!(pace.armed(false, SyncInterval::Free), Armed::Closed);
        assert_eq!(pace.armed(true, SyncInterval::Vsync), Armed::Closed);
        let unturned = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(600), showed: Showed::Unturned }));
        assert_eq!(unturned.armed(true, SyncInterval::Free), Armed::Closed);
        assert_eq!(Pace::new(Interval(1)).armed(true, SyncInterval::Free), Armed::Closed);
    }

    #[test]
    fn a_picture_is_due_from_the_later_of_the_interval_and_the_move() {
        let due = Stamp::at(1000);
        assert_eq!(became_due(due, None), due);
        assert_eq!(became_due(due, Some(Stamp::at(400))), due);
        assert_eq!(became_due(due, Some(Stamp::at(1300))), Stamp::at(1300));
    }

    /// The show's life: started, made, its pace stepped, lost; events that do
    /// not apply leave a state as it is.
    #[test]
    fn the_shows_transitions() {
        let interval = Interval::of(Rate::Hz(120), SECOND);
        let show: Show<u8> = Show::Off.step(Event::Pace(PaceEvent::Display(interval)));
        assert!(matches!(show, Show::Off));
        let show = show.step(Event::Started);
        assert!(matches!(show, Show::Unmade));
        let lost = Show::<u8>::Unmade.step(Event::Refused(Refused::NoDevice));
        assert!(matches!(lost, Show::Lost(Lost::Refused(Refused::NoDevice))));
        let show = show.step(Event::Made { kit: 7, interval, second: SECOND });
        let Show::Running { kit: 7, pace, .. } = show else { panic!("running") };
        assert_eq!(pace, Pace::new(interval));
        let at = Presented { at: Stamp::at(5), showed: Showed::Unturned };
        let show = show.step(Event::Pace(PaceEvent::Presented(at))).step(Event::Started);
        let Show::Running { pace, .. } = &show else { panic!("running") };
        assert_eq!(pace.last, Some(at));
        let show = show.step(Event::Failed(0x887A_0005));
        assert!(matches!(show, Show::Lost(Lost::Present(0x887A_0005))));
        assert!(matches!(show.step(Event::Started), Show::Lost(_)));
    }

    /// A window's report every 1000 frames: the pictures where they were
    /// drawn, why others were not, their spans.
    #[test]
    fn a_window_of_frames_reports_its_pictures() {
        let mut tally = Tally::new(SECOND);
        tally.drew(Drawn { place: Place::Draw, late: Ticks(300), reading: Ticks(900), cost: Ticks(250) });
        tally.drew(Drawn { place: Place::LimitWait, late: Ticks(1100), reading: Ticks(1500), cost: Ticks(350) });
        tally.refused(Why::GpuBusy, 3);
        tally.not_drawn(Place::LimitWait, Why::Still);
        tally.not_drawn(Place::Draw, Why::NotYet);
        tally.waited(Waited { wait: Wait::Limit, length: Ticks(20_000), wakes: Wakes { event: 2, moment: 1 }, short: false });
        tally.waited(Waited { wait: Wait::Logic, length: Ticks(4_000), wakes: Wakes::NONE, short: true });
        tally.stream(StreamCounts { raised: 4, armed: 7, fired: 2, looked: 1 });
        for frame in 0..WINDOW - 1 {
            // a screen image 5 ms after each Present, its tail 1.5 ms
            let at = u64::from(frame) * 33_333;
            assert_eq!(tally.frame(Stamp::at(at)), None);
            tally.screen_image(Stamp::at(at + 5_000), Stamp::at(at + 31_800));
            tally.game_present(Stamp::at(at + 33_300));
        }
        let report = tally.frame(Stamp::at(u64::from(WINDOW - 1) * 33_333 + 33_333)).unwrap();
        assert_eq!((report.frames, report.milliseconds), (WINDOW, 33_333));
        assert_eq!(report.per_second(report.frames), 30);
        assert_eq!(report.drawn, [1, 0, 1]);
        assert_eq!((report.not[Why::GpuBusy.index()], report.not[Why::Still.index()]), (3, 1));
        assert_eq!(report.asks[Place::Draw.index()], Asks { not_yet: 1, refused: 0 });
        assert_eq!(report.asks[Place::LimitWait.index()], Asks { not_yet: 0, refused: 1 });
        let [logic, limit] = report.waits;
        assert_eq!((logic.waits, logic.short, limit.waits, limit.wakes, limit.ticks), (1, 1, 1, Wakes { event: 2, moment: 1 },
                                                                                      20_000));
        assert_eq!(report.stream, StreamCounts { raised: 4, armed: 7, fired: 2, looked: 1 });
        let (scene, tail) = (report.scene.unwrap(), report.tail.unwrap());
        assert_eq!((scene.count, scene.mean, tail.count, tail.mean), (WINDOW - 1, 5_000, WINDOW - 1, 1_500));
        let reading = report.reading.unwrap();
        assert_eq!((reading.count, reading.mean, reading.worst), (2, 1200, 1500));
        assert_eq!(report.late[Place::LogicWait.index()], None);
        assert_eq!(report.late[Place::LimitWait.index()].unwrap().worst, 1100);
        // the next window starts empty
        assert_eq!(tally.frame(Stamp::at(40_000_000)), None);
        assert_eq!(tally.drawn, [0; Place::COUNT]);
    }

    /// The render thread's and the stream's thread's timeline of a game held
    /// to 30 frames a second on a 75 Hz display, simulated in steps of 25 us
    /// with this module's rules (the decision, the trigger, the schedule,
    /// the waits' asks) and the vostok waits' and threads' order of things:
    /// the stream's packets every millisecond, its armed wait in whole
    /// milliseconds rounded up; a frame's scene of `scene` us of draw calls
    /// (one every 50 us), the frame limit's wait at its screen image to the
    /// limit's moment (the system's part to 1 ms before it), the tail of
    /// 1.5 ms of draw calls (the schedule closed), the frame's Present; a
    /// picture 300 us on the render thread.
    struct Timeline {
        stream: Stream,
        packets: u64,
        armed: Armed,
        /// The stream's thread's armed wake, and whether the render thread
        /// asked it to look again.
        wake: Option<u64>,
        look: Option<u64>,
        event: bool,
        byte: bool,
        pace: Pace,
        frame: Frame,
        /// The limit's wait's asked moment.
        asked: Option<Stamp>,
        /// A picture's Present returns: its schedule published then.
        publish: Option<u64>,
        busy_until: u64,
        drawn: [u32; Place::COUNT],
        not_yet: [u32; Place::COUNT],
        raised: u32,
    }

    impl Timeline {
        fn new() -> Timeline {
            let stream = Stream::new();
            let frame = turned(0, stream.newest());
            Timeline {
                stream, packets: 0, armed: Armed::Closed, wake: None, look: None, event: false, byte: false,
                pace: Pace::new(Interval::of(Rate::Hz(75), SECOND)), frame, asked: None, publish: None, busy_until: 0,
                drawn: [0; Place::COUNT], not_yet: [0; Place::COUNT], raised: 0,
            }
        }

        /// The stream's thread at `now`: its packets, its armed moment, the
        /// render thread's message.
        fn stream_at(&mut self, now: u64) {
            if self.publish.is_some_and(|at| now >= at) {
                self.publish = None;
                self.armed = self.pace.armed(true, SyncInterval::Free);
                self.look_again(now);
            }
            let mut looked = false;
            while (self.packets + 1) * 1000 <= now {
                self.stream.push(moved(1, 0));
                self.packets += 1;
                looked = true;
            }
            if self.wake.is_some_and(|at| now >= at) || self.look.is_some_and(|at| now >= at) {
                looked = true;
                self.look = None;
            }
            if !looked {
                return;
            }
            self.wake = match self.armed.trigger(self.stream.newest().counts(), Stamp::at(now)) {
                Trigger::Raise => {
                    self.raised += 1;
                    self.byte = true;
                    self.event = true;
                    None
                }
                // the wait's timeout in whole milliseconds, rounded up
                Trigger::Arm(at) => Some(now + (at.ticks() - now).div_ceil(1000) * 1000),
                Trigger::Nothing => None,
            };
        }

        fn look_again(&mut self, now: u64) {
            self.look = Some(now + 20);
        }

        /// A picture asked for at `place`: the verdict, a picture drawn.
        fn ask(&mut self, now: u64, place: Place, moment: Moment) -> Option<Stamp> {
            let newest = self.stream.newest();
            let ask = Ask { now: Stamp::at(now), asker: Asker::Render, moment: Some(moment), frame: self.frame, newest,
                            window: Some(Window::Shown), sync: SyncInterval::Free };
            match decide(&self.pace, &ask, || Gpu::Idle) {
                Verdict::Draw { .. } => {
                    self.drawn[place.index()] += 1;
                    let returned = now + 300;
                    self.busy_until = returned;
                    self.pace = self.pace.step(PaceEvent::Presented(Presented { at: Stamp::at(returned),
                                                                              showed: Showed::Turned(newest) }));
                    // closed while it is presented, the new schedule published once its Present returned
                    self.armed = Armed::Closed;
                    self.publish = Some(returned);
                    None
                }
                Verdict::NotYet(at) => {
                    self.not_yet[place.index()] += 1;
                    Some(at)
                }
                Verdict::Skip(_) => None,
            }
        }

        /// Patch 423's check point at a draw call at `now`.
        fn draw(&mut self, now: u64, moment: Moment) {
            if !self.byte || now < self.busy_until {
                return;
            }
            self.byte = false;
            if self.ask(now, Place::Draw, moment).is_some() {
                self.look_again(now);
            }
        }

        /// One step of the limit's wait at `now`: its event, its asked moment.
        fn wait(&mut self, now: u64) {
            if now < self.busy_until {
                return;
            }
            let woke = if self.event {
                self.event = false;
                Some(Woke::Event)
            } else {
                self.asked.filter(|at| now >= at.ticks()).map(|_| Woke::Timeout)
            };
            if let Some(woke) = woke
                && asks(woke, self.asked, Stamp::at(now))
            {
                self.asked = self.ask(now, Place::LimitWait, Moment::BetweenFrames);
            }
        }

        /// `frames` frames of a scene of `scene` us; the pictures drawn.
        fn run(&mut self, frames: u64, scene: u64) {
            const STEP: u64 = 25;
            let period = SECOND / 30;
            let (tail, mut now) = (1_500, 0u64);
            let mut presented = 0u64;
            for k in 1..=frames {
                let due = k * period;
                // the scene, its draw calls
                while now < presented + scene {
                    self.stream_at(now);
                    if now % 50 == 0 {
                        self.draw(now, Moment::BetweenFrames);
                    }
                    now += STEP;
                }
                // the limit's wait at the screen image: its system part, then the spin
                self.asked = None;
                while now < due {
                    self.stream_at(now);
                    if now + 1000 < due {
                        self.wait(now);
                    }
                    now += STEP;
                }
                // the tail: the schedule closed, the frame turned to the newest reading
                self.armed = Armed::Closed;
                let mark = self.stream.newest();
                while now < due + tail {
                    self.stream_at(now);
                    if now % 50 == 0 {
                        self.draw(now, Moment::InTail);
                    }
                    now += STEP;
                }
                // its Present returned: published, the schedule opened
                presented = now;
                self.frame = turned(k as u32, mark);
                self.pace = self.pace.step(PaceEvent::Presented(Presented { at: Stamp::at(now), showed: Showed::Turned(mark) }));
                self.armed = self.pace.armed(true, SyncInterval::Free);
                if self.stream.newest().counts() != mark.counts() {
                    self.look_again(now);
                }
            }
        }
    }

    /// A game held to 30 frames a second on a 75 Hz display (13.3 ms between
    /// two Presents), the mouse moving: two pictures between each two frames
    /// (at 13.3 and 26.7 ms after a frame's Present, both in the limit's wait;
    /// the next picture would be after the next frame), in the limit's wait
    /// and none elsewhere, and about one ask not due a picture.
    #[test]
    fn a_game_at_30_shows_the_pictures_its_display_allows() {
        let mut timeline = Timeline::new();
        timeline.run(1000, 5_000);
        std::eprintln!("30 fps, a 5 ms scene: drawn {:?}, not yet {:?}, raised {}", timeline.drawn, timeline.not_yet,
                       timeline.raised);
        let [draw, logic, limit] = timeline.drawn;
        assert_eq!((draw, logic), (0, 0), "{:?}", timeline.drawn);
        assert!((1950..=2000).contains(&limit), "{limit} pictures in 1000 frames");
        let not_yet: u32 = timeline.not_yet.iter().sum();
        assert!(not_yet <= limit + 50, "{not_yet} asks not due for {limit} pictures");
        assert!(timeline.raised <= 4 * limit, "{} raises", timeline.raised);
    }

    /// A long scene (18 ms of draw calls): the first picture at a draw call,
    /// the second in the limit's wait; no ask at a draw call before one is due.
    #[test]
    fn a_long_scene_draws_its_picture_at_a_draw_call() {
        let mut timeline = Timeline::new();
        timeline.run(1000, 18_000);
        std::eprintln!("30 fps, an 18 ms scene: drawn {:?}, not yet {:?}, raised {}", timeline.drawn, timeline.not_yet,
                       timeline.raised);
        let [draw, _, limit] = timeline.drawn;
        assert!(draw >= 950 && limit >= 950, "{:?}", timeline.drawn);
        assert!(timeline.not_yet[Place::Draw.index()] <= 50, "{:?}", timeline.not_yet);
    }

    #[test]
    fn a_wait_asks_at_the_event_or_once_its_moment_came() {
        let at = Stamp::at(5000);
        assert!(asks(Woke::Event, None, Stamp::at(100)));
        assert!(asks(Woke::Event, Some(at), Stamp::at(100)));
        // a timeout before the moment (early, or a timer's signal left from before) asks nothing
        assert!(!asks(Woke::Timeout, Some(at), Stamp::at(4999)));
        assert!(asks(Woke::Timeout, Some(at), Stamp::at(5000)));
        // the wait's own end asks nothing
        assert!(!asks(Woke::Timeout, None, Stamp::at(9000)));
        let mut wakes = Wakes::NONE;
        wakes.count(Woke::Event);
        wakes.count(Woke::Timeout);
        wakes.count(Woke::Event);
        assert_eq!(wakes, Wakes { event: 2, moment: 1 });
    }
}
