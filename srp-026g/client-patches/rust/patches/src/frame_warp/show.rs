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
            Some(Record { frame: Some(frame), view: Some(FrameView::Turnable(sight)), showing: Showing::Turned { .. } }) => {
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

/// The pictures of a window of the game's frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
    scale: Scale,
    second: u64,
    frames: u32,
    /// The window's first frame's Present.
    since: Option<Stamp>,
    drawn: [u32; Place::COUNT],
    not: [u32; Why::COUNT],
    reading: Histogram<BINS>,
    late: [Histogram<BINS>; Place::COUNT],
    cost: Histogram<BINS>,
}

/// A window's lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub frames: u32,
    /// The window's time, in milliseconds.
    pub milliseconds: u32,
    pub drawn: [u32; Place::COUNT],
    pub not: [u32; Why::COUNT],
    pub reading: Option<Summary>,
    pub late: [Option<Summary>; Place::COUNT],
    pub cost: Option<Summary>,
}

impl Report {
    /// `count` a second of the window.
    fn per_second(&self, count: u32) -> u32 {
        divide(u64::from(count) * 1000, u64::from(self.milliseconds.max(1))) as u32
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
            not: [0; Why::COUNT],
            reading: Histogram::EMPTY,
            late: [Histogram::EMPTY; Place::COUNT],
            cost: Histogram::EMPTY,
        }
    }

    pub fn drew(&mut self, drawn: Drawn) {
        self.drawn[drawn.place.index()] += 1;
        self.late[drawn.place.index()].add(drawn.late, self.scale);
        self.reading.add(drawn.reading, self.scale);
        self.cost.add(drawn.cost, self.scale);
    }

    pub fn not_drawn(&mut self, why: Why, count: u32) {
        let slot = &mut self.not[why.index()];
        *slot = slot.saturating_add(count);
    }

    /// A frame of the game's presented at `at`: a full window's report.
    pub fn frame(&mut self, at: Stamp) -> Option<Report> {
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
            not: self.not,
            reading: self.reading.summary(scale),
            late: self.late.map(|late| late.summary(scale)),
            cost: self.cost.summary(scale),
        };
        *self = Tally::new(self.second);
        Some(report)
    }
}

fn say(report: &Report) {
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
/// render output kept for the pictures, the GPU's query ended before it, and
/// a Present not of the frame's tail (a loading screen's) told: no picture
/// until the next frame is published.
pub fn on_game_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    d3d::keep_output(ctx);
    let thread = ctx.thread();
    let frame = matches!(layers::moment(thread), Some(Moment::InTail));
    let real = device_context::real(thread);
    let at = Stamp::now(thread);
    SHOW.with(thread, |show| {
        let Show::Running { kit, pace, .. } = show else { return };
        if let (Some(kit), Some(real)) = (kit.get(thread), real.as_ref()) {
            kit.end(real);
        }
        if !frame {
            *pace = pace.step(PaceEvent::Presented(Presented { at, showed: Showed::Elsewhere }));
            ARMED.set(Armed::Closed);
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
        ARMED.set(armed);
        if let (Armed::Open { shown, .. }, Some(reader)) = (armed, reader)
            && reader.newest().counts() != shown
        {
            kit.wake_stream(thread);
        }
        tally.not_drawn(Why::Other, OTHER.swap(0, Ordering::Relaxed));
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
        say(&report);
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
                    let turned = sight.turned(newest);
                    if !kit.draw(real, &published, &screen, &turned.warp.constant()) {
                        return Err(Not::Skip(Why::NoFrame));
                    }
                    Ok(Ready { frame, turned, shown, due, screen })
                }
                Verdict::NotYet(at) => Err(Not::Yet(at)),
                Verdict::Skip(why) => Err(Not::Skip(why)),
            }
        });
        drawn.map_err(|not| match not {
            Not::Yet(at) => {
                tally.not_drawn(Why::NotYet, 1);
                Outcome::NotYet(at)
            }
            Not::Skip(why) => {
                tally.not_drawn(why, 1);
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

/// Patch 423's check point (from `device_context::on_due`): a draw call of
/// the game's while the byte is raised. On the render thread, the byte
/// lowered and a picture asked for (raised again when one is due later: the
/// next draws ask); on another, the byte left for the render thread.
pub fn on_due(call: &DueCall<'_>) {
    match call.caller() {
        Caller::Other(_) => {
            OTHER.fetch_add(1, Ordering::Relaxed);
        }
        Caller::Render(real) => {
            call.lower();
            if let Outcome::NotYet(_) = picture(call.thread(), real, Place::Draw) {
                d3d::raise(call.thread());
            }
        }
    }
}

/// The milliseconds render_process_commands waits for the logic's commands
/// at a time (its push 10h at 0x21394).
const LOGIC_WAIT: u32 = 16;

/// `render_channel.event_wait`: the render thread's wait for the logic's
/// commands, while the pictures run, made by us: the same wait (the
/// channel's event, the same 16 ms, the task pool told), woken for a due
/// picture too; else the game's own.
pub fn on_logic_wait(ctx: &mut Context<'_>) -> Flow<FrameWarpOnLogicWaitExit> {
    let thread = ctx.thread();
    let Some(waker) = waker(thread) else { return Flow::Continue };
    let Some(wait) = LogicWait::at(ctx) else { return Flow::Continue };
    let real = device_context::real(thread);
    wait.wait(thread, waker, LOGIC_WAIT, &mut |thread| asked(thread, real.as_ref(), Place::LogicWait));
    Flow::Exit(FrameWarpOnLogicWaitExit::Waited)
}

/// `screen.warp` before the frame's turn (from patch 420's `on_screen`):
/// while the pictures run, patch 255's frame limit waits here, between two
/// frames, woken for due pictures; the frame is then turned to the reading
/// after its wait and presented at the end of its tail.
pub fn before_screen_image(thread: &Thread) {
    let Some(waker) = waker(thread) else { return };
    let Some(due) = crate::frame_limit::step_at_screen_image(thread) else { return };
    let real = device_context::real(thread);
    let waited = d3d::wait_until(thread, waker, due, &mut |thread| asked(thread, real.as_ref(), Place::LimitWait));
    crate::frame_limit::add_waited(thread, waited);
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
        tally.not_drawn(Why::GpuBusy, 3);
        tally.not_drawn(Why::Still, 1);
        for frame in 0..WINDOW - 1 {
            assert_eq!(tally.frame(Stamp::at(u64::from(frame) * 33_333)), None);
        }
        let report = tally.frame(Stamp::at(u64::from(WINDOW - 1) * 33_333 + 33_333)).unwrap();
        assert_eq!((report.frames, report.milliseconds), (WINDOW, 33_333));
        assert_eq!(report.per_second(report.frames), 30);
        assert_eq!(report.drawn, [1, 0, 1]);
        assert_eq!((report.not[Why::GpuBusy.index()], report.not[Why::Still.index()]), (3, 1));
        let reading = report.reading.unwrap();
        assert_eq!((reading.count, reading.mean, reading.worst), (2, 1200, 1500));
        assert_eq!(report.late[Place::LogicWait.index()], None);
        assert_eq!(report.late[Place::LimitWait.index()].unwrap().worst, 1100);
        // the next window starts empty
        assert_eq!(tally.frame(Stamp::at(40_000_000)), None);
        assert_eq!(tally.drawn, [0; Place::COUNT]);
    }
}
