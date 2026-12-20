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
//! ([`decide`]) of the moment's typed inputs ([`Ask`]); when one may go is
//! one rule of the schedule ([`Pace::next`]): never two Presents closer than
//! the display's interval, the frame's own counted.
//!
//! While the pictures run every Present, a frame's and a picture's, goes at
//! sync interval 0, and Vertical sync is how it is shown, not whether it
//! waits ([`Presentation`]).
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
use crate::vostok::frame_show::{self as d3d, Display, Kit, LogicWait, Object, Refused, Screen, Waker};
use crate::vostok::frame_warp_gate_Pictures as PICTURES;
use crate::vostok::log::{Piece, Piece::*, line, parts};
use crate::vostok::mouse_stream as stream;
use crate::vostok::renderer::get_environment;
use crate::vostok::{Context, Flow, FrameWarpOnFrameSwapExit, FrameWarpOnLogicWaitExit, GameCell, Lock, NoExit, Thread,
                   ThreadBound};

// ---- the display, and how a Present is shown ------------------------------------------

/// A display's refresh rate as the system tells it, of the window's
/// monitor's current mode (with a variable refresh rate the most the display
/// allows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rate {
    /// `numerator / denominator` refreshes a second, the mode's signal as the
    /// system's display configuration has it (QueryDisplayConfig: 60000/1001
    /// for a 59.94 Hz mode).
    Exact { numerator: u32, denominator: u32 },
    /// Whole refreshes a second (EnumDisplaySettingsW's dmDisplayFrequency:
    /// 59 for a 59.94 Hz mode).
    Whole(u32),
    /// Not told (0 or 1, "the hardware's default", or no answer): 60.
    Unknown,
}

/// The fastest display taken: a rate above is not one.
const MOST_HZ: u32 = 1000;

impl Rate {
    /// EnumDisplaySettingsW's dmDisplayFrequency.
    pub fn whole(hz: u32) -> Rate {
        match hz {
            2..=MOST_HZ => Rate::Whole(hz),
            _ => Rate::Unknown,
        }
    }

    /// A rational rate of the display configuration, when it is one of a
    /// display (1 to 1000 Hz) and, `whole` told, the same mode (within a
    /// hertz of it): a path of another display is not taken.
    pub fn exact(numerator: u32, denominator: u32, whole: Rate) -> Option<Rate> {
        if denominator == 0 {
            return None;
        }
        let rate = Rate::Exact { numerator, denominator };
        let millihertz = rate.millihertz();
        let same = match whole {
            Rate::Whole(hz) => millihertz.abs_diff(hz * 1000) <= 1000,
            Rate::Exact { .. } | Rate::Unknown => true,
        };
        ((1000..=MOST_HZ * 1000).contains(&millihertz) && same).then_some(rate)
    }

    /// Thousandths of a hertz (the rate taken: 60 not told).
    pub fn millihertz(self) -> u32 {
        match self {
            Rate::Exact { numerator, denominator } => {
                divide(u64::from(numerator) * 1000, u64::from(denominator.max(1))).min(u64::from(u32::MAX)) as u32
            }
            Rate::Whole(hz) => hz * 1000,
            Rate::Unknown => 60_000,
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
        let ticks = match rate {
            Rate::Exact { numerator, denominator } => {
                divide(second.saturating_mul(u64::from(denominator)), u64::from(numerator.max(1)))
            }
            Rate::Whole(hz) => divide(second, u64::from(hz.max(1))),
            Rate::Unknown => divide(second, 60),
        };
        Interval(ticks.max(1))
    }

    pub fn ticks(self) -> u64 {
        self.0
    }
}

/// The game's Vertical sync as user.cfg had it at the run's start (the
/// engine's `r_vsync`, options +105h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalSync {
    On,
    Off,
}

/// What else decides how a Present at sync interval 0 is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presenter {
    /// DXVK loaded by the game (patch 83); `tear_free` its Vulkan options'
    /// "Tear-free with vsync off".
    Dxvk { tear_free: bool },
    /// Windows' own DXGI, or a DXVK the game did not load (a Wine prefix's).
    System,
}

/// How every Present goes while the pictures run, a frame's and a
/// picture's, each at sync interval 0 (none waits for the display): decided
/// once, at the run's start (patch 83's, before the device), from Vertical
/// sync and the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    /// Vertical sync on: whole pictures, never torn (DXVK's mailbox,
    /// `dxvk.tearFree`; on Windows' DXGI the flip-model swap chain without
    /// the tearing flag, which the system's compositor shows whole); the
    /// game's frames held to the display's rate by patch 255, as vsync held
    /// them.
    Vsync,
    /// Vertical sync off with DXVK's Tear-free: whole pictures, the frames free.
    TearFree,
    /// Vertical sync off: tearing allowed (DXVK's immediate mode; the tearing
    /// flag where the flip-model swap chain has it), the frames free.
    Tearing,
}

impl Presentation {
    pub fn of(vsync: VerticalSync, presenter: Presenter) -> Presentation {
        match (vsync, presenter) {
            (VerticalSync::On, _) => Presentation::Vsync,
            (VerticalSync::Off, Presenter::Dxvk { tear_free: true }) => Presentation::TearFree,
            (VerticalSync::Off, Presenter::Dxvk { tear_free: false } | Presenter::System) => Presentation::Tearing,
        }
    }

    /// DXVK given `dxvk.tearFree = True`: its mailbox at sync interval 0
    /// (FIFO where the surface has no mailbox).
    pub fn dxvk_tear_free(self) -> bool {
        match self {
            Presentation::Vsync | Presentation::TearFree => true,
            Presentation::Tearing => false,
        }
    }

    /// A flip-model Present given DXGI_PRESENT_ALLOW_TEARING (where its swap
    /// chain was made with it).
    pub fn tears(self) -> bool {
        matches!(self, Presentation::Tearing)
    }

    /// The game's frames held to the display's rate (patch 255).
    pub fn holds_frames(self) -> bool {
        matches!(self, Presentation::Vsync)
    }

    pub fn words(self) -> &'static str {
        match self {
            Presentation::Vsync => "tear-free, the frames held to the display's rate (Vertical sync)",
            Presentation::TearFree => "tear-free (DXVK's Tear-free with vsync off)",
            Presentation::Tearing => "tearing allowed (Vertical sync off)",
        }
    }
}

/// The display's rate last read (the render thread's, at the game's
/// Presents while the pictures may run): None before the first.
static RATE: GameCell<Option<Rate>> = GameCell::new(None);

fn rate(thread: &Thread) -> Rate {
    RATE.get(thread).unwrap_or(Rate::Unknown)
}

/// How the Presents go while the pictures may run (from patch 420's start
/// to a stand-down); None otherwise: the game's own sync interval.
pub fn presentation(thread: &Thread) -> Option<Presentation> {
    match PICTURES.read(thread) {
        Pictures::On => crate::hud_options::presentation(thread),
        Pictures::Off => None,
    }
}

/// What patch 255 holds the game's frames to for the pictures: with
/// Vertical sync, the display's interval once its rate was read.
pub fn frames_held(thread: &Thread) -> Option<Interval> {
    let held = presentation(thread).is_some_and(Presentation::holds_frames);
    RATE.get(thread).filter(|_| held).map(|rate| Interval::of(rate, frequency(thread)))
}

// ---- the decision -------------------------------------------------------------------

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

/// The frames' tails the next one's is expected from.
const TAILS: usize = 4;

/// How much of an interval a picture may come nearer the frame's own
/// Present than an interval: 1/16 (a shift of 4), room for the display's and
/// the frames' clocks' small difference (30 frames a second on a display of
/// 59.94 Hz leave 16.65 ms for an interval of 16.68) and the tail's jitter;
/// the Presents a second then exceed the display's by at most 1/15, and only
/// for frame rates within that of the display's over a whole number.
const NEAR_SHIFT: u32 = 4;

/// The frames' intervals the frames' showing is decided from.
const FRAMES: usize = 8;

/// How the game's own frames reach the screen while the pictures run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameShowing {
    /// Presented at their tail's end, as the game presents them: the game
    /// draws at the display's rate or above (or fewer than eight frames
    /// measured).
    AtOnce,
    /// Published at their tail's end and shown at the schedule's next slot,
    /// as a picture is (turned to the newest reading then): the game draws
    /// slower than the display, so every Present, a frame's first showing
    /// included, is an interval after the last.
    AtSlot,
}

impl FrameShowing {
    /// The showing after a frame whose frames' interval (the median of the
    /// last eight, tail end to tail end) is `frames`, the display's
    /// `interval`: at their slot once the frames come 1/16 of an interval
    /// slower than the display, at once again at 1/64 (the hysteresis: a
    /// game near the display's rate does not change at every frame).
    pub fn next(self, frames: Option<u64>, interval: u64) -> FrameShowing {
        let Some(frames) = frames else { return FrameShowing::AtOnce };
        match self {
            FrameShowing::AtOnce if frames >= interval + (interval >> 4) => FrameShowing::AtSlot,
            FrameShowing::AtSlot if frames <= interval + (interval >> 6) => FrameShowing::AtOnce,
            same => same,
        }
    }
}

/// The pictures' timing: the display's interval, the last Present, the
/// moment the next picture is counted from, the frames' tails and
/// intervals, how the frames are shown and a frame waiting for its slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    interval: Interval,
    /// A millisecond of the counter: a picture up to this late keeps the
    /// schedule (the stream's thread wakes in whole milliseconds).
    slack: u64,
    last: Option<Presented>,
    /// What the next picture's moment is counted from: a frame's Present
    /// returned, or a picture's own moment ([`Next::moment`]).
    anchor: Option<Stamp>,
    /// The tail of the frame being presented began (its screen image, after
    /// the limit's wait).
    began: Option<Stamp>,
    /// The last frames' tails, the screen image to the Present returned, in
    /// ticks (0: none yet).
    tails: [u64; TAILS],
    /// The last frame's tail end, and the last frames' intervals (0: none yet).
    finished: Option<Stamp>,
    intervals: [u64; FRAMES],
    showing: FrameShowing,
    /// A frame published and not shown yet (held for its slot): its tail.
    held: Option<Tail>,
}

/// A held frame's tail: from its screen image to its end (its Present
/// called), and its publishing (the Present's return).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tail {
    pub began: Stamp,
    pub ended: Stamp,
    pub published: Stamp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaceEvent {
    /// The display's interval read (again).
    Display(Interval),
    /// A frame's tail began, at its screen image.
    TailBegan(Stamp),
    /// A Present of the game's: a frame's returned, or another's (a
    /// loading screen's) called.
    Presented(Presented),
    /// A frame published with its Present held for its slot (`at` its tail
    /// end), its publishing returned `returned`.
    Held { at: Stamp, returned: Stamp },
    /// A picture drawn for its moment `due`, its Present returned `at`,
    /// turned to `shown` (a held frame's first showing, when one waited).
    Picture { due: Stamp, at: Stamp, shown: Mark },
}

/// What holds the next picture until its moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// An interval since the last Present's moment.
    Interval,
    /// The coming frame's own Present is expected less than an interval
    /// after the picture: none before it, or before the frame is late (its
    /// screen image's moment passed without it).
    Frame,
}

/// When the next picture may go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Next {
    /// Not before this moment.
    pub at: Stamp,
    pub hold: Hold,
    /// A picture drawn now (once `at` came) stands for this moment: its
    /// slot, or now when it comes more than the slack after it.
    pub moment: Stamp,
}

impl Pace {
    /// `second`: the counter's ticks a second.
    pub fn new(interval: Interval, second: u64) -> Pace {
        Pace { interval, slack: divide(second, 1000).max(1), last: None, anchor: None, began: None, tails: [0; TAILS],
               finished: None, intervals: [0; FRAMES], showing: FrameShowing::AtOnce, held: None }
    }

    pub fn interval(&self) -> Interval {
        self.interval
    }

    /// How the frames are shown now.
    pub fn showing(&self) -> FrameShowing {
        self.showing
    }

    /// A frame published and not shown yet: its tail end.
    pub fn held(&self) -> Option<Stamp> {
        self.held.map(|tail| tail.ended)
    }

    pub fn step(self, event: PaceEvent) -> Pace {
        match event {
            PaceEvent::Display(interval) => Pace { interval, ..self },
            PaceEvent::TailBegan(at) => Pace { began: Some(at), ..self },
            PaceEvent::Presented(presented) => {
                let tails = match presented.showed {
                    Showed::Turned(_) | Showed::Unturned => self.tails_with(presented.at),
                    Showed::Elsewhere => self.tails,
                };
                Pace { last: Some(presented), anchor: Some(presented.at), began: None, tails, held: None, ..self }
            }
            PaceEvent::Held { at, returned } => {
                let held = Tail { began: self.began.unwrap_or(at), ended: at, published: returned };
                Pace { tails: self.tails_with(returned), began: None, held: Some(held), ..self }
            }
            PaceEvent::Picture { due, at, shown } => Pace {
                last: Some(Presented { at, showed: Showed::Turned(shown) }),
                anchor: Some(due),
                held: None,
                ..self
            },
        }
    }

    /// The tails with the frame's whose Present (or publishing) returned at `end`.
    fn tails_with(&self, end: Stamp) -> [u64; TAILS] {
        let mut tails = self.tails;
        if let Some(began) = self.began {
            tails.copy_within(..TAILS - 1, 1);
            tails[0] = end.since(began).ticks();
        }
        tails
    }

    /// The frame's tail expected: the longest of the last frames'.
    fn tail(&self) -> u64 {
        self.tails.iter().copied().max().unwrap_or(0)
    }

    /// The frames' interval: the median of the last eight (a pause or a slow
    /// frame among them moves it not); None before eight.
    pub fn frames(&self) -> Option<u64> {
        if self.intervals.contains(&0) {
            return None;
        }
        let mut sorted = self.intervals;
        sorted.sort_unstable();
        Some(sorted[FRAMES / 2])
    }

    /// A frame's tail ended at `at` (its Present about to be called): the
    /// frames' interval measured, the frames' showing decided from it
    /// ([`FrameShowing::next`]), and how this frame goes: at its slot only
    /// with the frames shown so, `holdable` (its own picture turned, the
    /// window the layers' size, the pictures running) and the screen's last
    /// Present a turned one (a picture can follow it); else at once.
    pub fn finished(self, at: Stamp, holdable: bool) -> (Pace, FrameShowing) {
        let mut intervals = self.intervals;
        if let Some(before) = self.finished {
            intervals.copy_within(..FRAMES - 1, 1);
            intervals[0] = at.since(before).ticks().max(1);
        }
        let measured = Pace { finished: Some(at), intervals, ..self };
        let follows = matches!(self.last, Some(Presented { showed: Showed::Turned(_), .. }));
        // a frame no picture can show goes at once, and so the showing is (the next frame, holdable,
        // takes the slot again by the rate's rule)
        let showing = match (self.showing.next(measured.frames(), self.interval.0), holdable && follows) {
            (FrameShowing::AtSlot, true) => FrameShowing::AtSlot,
            (FrameShowing::AtSlot | FrameShowing::AtOnce, _) => FrameShowing::AtOnce,
        };
        (Pace { showing, ..measured }, showing)
    }

    /// The schedule's one rule: when the next picture may go, as of `now`,
    /// `frame` the coming frame's screen image by patch 255's schedule (None
    /// with no limit: its Present is not known, and only an interval since
    /// the last Present holds). Never two Presents' moments nearer than an
    /// interval, the frame's own counted: a picture whose moment is less
    /// than an interval (less 1/16) before the frame's expected Present (its
    /// screen image's moment and the tail) is not drawn; a frame late at its
    /// screen image takes nothing more, the pictures go on an interval apart.
    /// With the frames shown at their slot ([`FrameShowing::AtSlot`]) the
    /// frame's own showing is one of the slots: only the interval holds.
    pub fn next(&self, frame: Option<Stamp>, now: Stamp) -> Option<Next> {
        let interval = self.interval.0;
        let slot = Stamp::at(self.anchor?.ticks().saturating_add(interval));
        // a slot that fell in a held frame's tail, or in the frame limit's last spin before it (1 ms with
        // the high-resolution timer, 2 with Sleep: no picture can be drawn in either), is the frame's
        // first showing at the tail's end: the schedule kept, as for a picture a little late
        let in_tail = self.held.is_some_and(|tail| {
            Stamp::at(tail.began.ticks().saturating_sub(2 * self.slack)) <= slot && slot <= tail.published
        });
        let moment = if in_tail || now.ticks() <= slot.ticks().saturating_add(self.slack) { slot } else { now };
        let nearer = interval - (interval >> NEAR_SHIFT);
        let frame = match self.showing {
            FrameShowing::AtOnce => frame,
            FrameShowing::AtSlot => None,
        };
        Some(match frame {
            Some(screen)
                if now < screen && moment.ticks().saturating_add(nearer) > screen.ticks().saturating_add(self.tail()) =>
            {
                Next { at: slot.max(screen), hold: Hold::Frame, moment }
            }
            Some(_) | None => Next { at: slot, hold: Hold::Interval, moment },
        })
    }

    /// What the mouse stream's thread is told: a held frame's slot (shown
    /// whatever the mouse does); else open while the last Present was a
    /// turned picture of a turnable frame, with that picture's reading and
    /// the moment the next may go.
    pub fn armed(&self, turned: bool, frame: Option<Stamp>, now: Stamp) -> Armed {
        match (self.last, self.next(frame, now), turned, self.held) {
            (_, Some(next), true, Some(_)) => Armed::Frame { due: next.at },
            (Some(Presented { showed: Showed::Turned(shown), .. }), Some(next), true, None) => {
                Armed::Open { shown: shown.counts(), due: next.at }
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
    /// The coming frame's screen image by patch 255's schedule (its next
    /// step); None with no limit.
    pub frame_due: Option<Stamp>,
}

/// Why no picture was drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The mouse has not moved since the reading on screen.
    Still,
    /// Less than the display's interval since the last Present's moment.
    NotYet,
    /// The frame's own Present expected less than an interval after it.
    FrameNear,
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
    Minimised,
    Resized,
    /// The layers not ready (made again, stood down).
    NoLayers,
}

impl Why {
    const COUNT: usize = 12;
    const ALL: [Why; Why::COUNT] = [Why::Still, Why::NotYet, Why::FrameNear, Why::InTail, Why::GpuBusy, Why::Other,
                                     Why::Fixed, Why::NoFrame, Why::Elsewhere, Why::Minimised, Why::Resized,
                                     Why::NoLayers];

    fn index(self) -> usize {
        Why::ALL.iter().position(|&why| why == self).unwrap_or(0)
    }

    fn words(self) -> &'static str {
        match self {
            Why::Still => "the mouse still ",
            Why::NotYet => ", not yet due ",
            Why::FrameNear => ", the frame's own Present near ",
            Why::InTail => ", in the frame's tail ",
            Why::GpuBusy => ", the GPU busy ",
            Why::Other => ", another thread ",
            Why::Fixed => ", the view fixed ",
            Why::NoFrame => ", no frame ",
            Why::Elsewhere => ", a loading screen ",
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
    /// reading on screen, `due` the moment the picture stands for (its slot
    /// of the schedule).
    Draw { frame: by_frame::Frame, sight: Sight, shown: Mark, due: Stamp },
    /// The mouse has moved; a picture may go at `at` (`why`: an interval
    /// since the last Present, or the frame's own Present near).
    NotYet { at: Stamp, why: Why },
    Skip(Why),
}

/// Whether a picture is drawn now: on the render thread, between frames
/// (the back buffer free), of a published frame turned as its own picture
/// was, after no loading screen's Present, the window shown at the layers'
/// size, the mouse moved since the reading on screen (the last Present's),
/// the schedule's moment come (an interval since the last Present's, the
/// frame's own Present not near: [`Pace::next`]), and the GPU done with
/// every Present (asked last: a GetData).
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
    let (shown, next) = match (pace.last, pace.next(ask.frame_due, ask.now)) {
        (Some(Presented { showed: Showed::Turned(shown), .. }), Some(next)) => (shown, next),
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
    // a frame held for its slot is shown at it whatever the mouse does
    if pace.held.is_none() && ask.newest.moved_since(shown) == Counts::ZERO {
        return Verdict::Skip(Why::Still);
    }
    if ask.now < next.at {
        let why = match next.hold {
            Hold::Interval => Why::NotYet,
            Hold::Frame => Why::FrameNear,
        };
        return Verdict::NotYet { at: next.at, why };
    }
    match (gpu(), pace.held) {
        (Gpu::Idle, _) => Verdict::Draw { frame, sight, shown, due: next.moment },
        (Gpu::Busy, None) => Verdict::Skip(Why::GpuBusy),
        // a held frame is asked for again a millisecond on: nothing else would show it
        (Gpu::Busy, Some(_)) => Verdict::NotYet { at: Stamp::at(ask.now.ticks().saturating_add(pace.slack)), why: Why::GpuBusy },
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
    /// No picture can be due (no turnable frame on screen, a loading screen,
    /// a frame's tail, the show not running).
    Closed,
    /// One is due once the mouse's totals are not `shown`'s (the reading on
    /// screen) and the counter is at `due`.
    Open { shown: Counts, due: Stamp },
    /// A frame held for its slot is due at `due`, whatever the mouse does.
    Frame { due: Stamp },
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
            Armed::Open { due, .. } | Armed::Frame { due } if now >= due => Trigger::Raise,
            Armed::Open { due, .. } | Armed::Frame { due } => Trigger::Arm(due),
        }
    }

    /// The same schedule, due at `at` instead (a held frame the GPU was not
    /// done for, asked again).
    pub fn due_at(self, at: Stamp) -> Armed {
        match self {
            Armed::Closed => Armed::Closed,
            Armed::Open { shown, .. } => Armed::Open { shown, due: at },
            Armed::Frame { .. } => Armed::Frame { due: at },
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

    /// `open`: 0 closed, 1 open (a move due), 2 a held frame due.
    pub fn set(&self, armed: Armed) {
        match armed {
            Armed::Closed => self.open.store(0, Ordering::Release),
            Armed::Open { shown, due } => {
                self.open.store(0, Ordering::Release);
                self.shown.store(u64::from(shown.x as u32) | u64::from(shown.y as u32) << 32, Ordering::Relaxed);
                self.due.store(due.ticks(), Ordering::Relaxed);
                self.open.store(1, Ordering::Release);
            }
            Armed::Frame { due } => {
                self.open.store(0, Ordering::Release);
                self.due.store(due.ticks(), Ordering::Relaxed);
                self.open.store(2, Ordering::Release);
            }
        }
    }

    pub fn get(&self) -> Armed {
        let open = self.open.load(Ordering::Acquire);
        let due = Stamp::at(self.due.load(Ordering::Relaxed));
        match open {
            0 => Armed::Closed,
            2 => Armed::Frame { due },
            _ => {
                let shown = self.shown.load(Ordering::Relaxed);
                Armed::Open { shown: Counts { x: shown as u32 as i32, y: (shown >> 32) as u32 as i32 }, due }
            }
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
    /// The last Present of any kind called.
    called: Option<Stamp>,
}

/// Every Present of a window (the frames', the pictures', a loading
/// screen's), timed at its call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Presents {
    pub count: u32,
    /// The shortest time from one to the next, in ticks.
    pub shortest: Option<u64>,
    /// Gaps shorter than the display's interval.
    pub under: u32,
}

/// How a window's frames reached the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FramesShown {
    /// Their own Present at their tail's end.
    pub at_once: u32,
    /// Held, shown by the schedule's next picture.
    pub at_slot: u32,
    /// Held, and replaced by the next frame (or a loading screen) before a
    /// picture showed them.
    pub never: u32,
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
    presents: Presents,
    frames_shown: FramesShown,
    waited: Histogram<BINS>,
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
    pub presents: Presents,
    pub frames_shown: FramesShown,
    /// A held frame's tail end to the Present that first showed it.
    pub waited: Option<Summary>,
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
            marks: Marks { presented: None, tail: None, called: None },
            stream: StreamCounts::default(),
            presents: Presents::default(),
            frames_shown: FramesShown::default(),
            waited: Histogram::EMPTY,
        }
    }

    /// A frame of the game's presented at its tail's end.
    pub fn shown_at_once(&mut self) {
        self.frames_shown.at_once = self.frames_shown.at_once.saturating_add(1);
    }

    /// A held frame first shown by a picture `waited` after its tail's end.
    pub fn shown_at_slot(&mut self, waited: Ticks) {
        self.frames_shown.at_slot = self.frames_shown.at_slot.saturating_add(1);
        self.waited.add(waited, self.scale);
    }

    /// A held frame replaced before a picture showed it.
    pub fn never_shown(&mut self) {
        self.frames_shown.never = self.frames_shown.never.saturating_add(1);
    }

    /// A Present of any kind called at `at`, `interval` the display's.
    pub fn present(&mut self, at: Stamp, interval: Interval) {
        let presents = &mut self.presents;
        presents.count = presents.count.saturating_add(1);
        if let Some(before) = self.marks.called {
            let gap = at.since(before).ticks();
            presents.shortest = Some(presents.shortest.map_or(gap, |shortest| shortest.min(gap)));
            presents.under += u32::from(gap < interval.ticks());
        }
        self.marks.called = Some(at);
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
            Why::NotYet | Why::FrameNear => asks.not_yet = asks.not_yet.saturating_add(1),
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
            presents: self.presents,
            frames_shown: self.frames_shown,
            waited: self.waited.summary(scale),
        };
        let marks = self.marks;
        *self = Tally { marks, ..Tally::new(self.second) };
        Some(report)
    }
}

/// A rate in hertz for the log: three decimals when exact.
fn hertz(rate: Rate) -> [Piece<'static>; 3] {
    match rate {
        Rate::Exact { .. } => {
            let millihertz = rate.millihertz();
            let point = match millihertz % 1000 {
                0..=9 => ".00",
                10..=99 => ".0",
                _ => ".",
            };
            [Dec(millihertz / 1000), Text(point), Dec(millihertz % 1000)]
        }
        Rate::Whole(hz) => [Dec(hz), Text(""), Text("")],
        Rate::Unknown => [Dec(60), Text(" (not told)"), Text("")],
    }
}

/// Microseconds of the counter's `ticks`.
fn micros(ticks: u64, second: u64) -> u32 {
    divide(ticks.saturating_mul(1000 * 1000), second.max(1)).min(u64::from(u32::MAX)) as u32
}

fn say(report: &Report, second: u64, presentation: Option<Presentation>, rate: Rate, showing: FrameShowing,
       frames: Option<u64>) {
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
    // how the Presents went, all of them against the display
    let p = report.presents;
    let interval = Interval::of(rate, second);
    let (shortest, unit) = match p.shortest {
        Some(ticks) => (Dec(micros(ticks, second)), " us, "),
        None => (Text("none"), ", "),
    };
    let (how, interval_zero) = match presentation {
        Some(presentation) => (presentation.words(), ", every Present at sync interval 0; "),
        None => ("at the game's own sync interval", "; "),
    };
    parts(&[
        &[Text("frame warp pictures: presented "), Text(how), Text(interval_zero), Dec(p.count), Text(" Presents in all ("),
          Dec(report.per_second(p.count)), Text(" a second) on a display of ")],
        &hertz(rate),
        &[Text(" Hz; the shortest gap between two "), shortest, Text(unit), Dec(p.under),
          Text(" under one interval ("), Dec(micros(interval.ticks(), second)), Text(" us)")],
    ]);
    // the game's own frames: at once, or at their slot
    let f = report.frames_shown;
    let how = match showing {
        FrameShowing::AtOnce => "at once",
        FrameShowing::AtSlot => "at their slot",
    };
    let (between, unit) = match frames {
        Some(ticks) => (Dec(micros(ticks, second)), " us apart"),
        None => (Text("not yet measured"), ""),
    };
    parts(&[
        &[Text("frame warp pictures: frames shown "), Text(how), Text(" (their median "), between, Text(unit),
          Text(", the display's interval "), Dec(micros(interval.ticks(), second)), Text(" us); at once "),
          Dec(f.at_once), Text(", at their slot "), Dec(f.at_slot), Text(", waited ")],
        &pieces(report.waited),
        &[Text(", never shown "), Dec(f.never)],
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
                Show::Running { kit, pace: Pace::new(interval, second), tally: Tally::new(second) }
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
    if let Some(presentation) = presentation(thread) {
        line(&[Text("frame warp: every Present at sync interval 0 while the pictures run, "), Text(presentation.words()),
               Text(" (user.cfg's Vertical sync at the start and the renderer: a change applies at the next start)")]);
    }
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
        Lost::Refused(Refused::Lacks) => line(&[head, Text("no WaitForMultipleObjects or PostThreadMessageW")]),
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
/// pictures may run): a Present of the game's about to be called. It goes at
/// sync interval 0 (Vertical sync is how it is shown: [`Presentation`]); its
/// render output kept for the pictures; the display's rate read again when
/// the window's monitor or size changed; the GPU's query ended before it;
/// the frame's tail timed, and a Present not of the frame's tail (a loading
/// screen's) told: no picture until the next frame is published.
pub fn on_game_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    d3d::keep_output(ctx);
    if presentation(ctx.thread()).is_some() {
        d3d::present_at_once(ctx);
    }
    let thread = ctx.thread();
    let frame = matches!(layers::moment(thread), Some(Moment::InTail));
    let real = device_context::real(thread);
    let at = Stamp::now(thread);
    let second = frequency(thread);
    let screen = d3d::screen(thread);
    let display = screen.as_ref().and_then(|screen| d3d::display_changed(thread, screen));
    if let Some(display) = &display {
        RATE.set(thread, Some(display.rate));
        tell_display(display, second);
    }
    let interval = Interval::of(rate(thread), second);
    // a picture can show this frame: its own picture turned, the window at the layers' size
    let size = layers::with_published(thread, |published| published.map(|published| published.made().shape().hud()));
    let holdable = frame
        && Frame::of(layers::presenting(thread)).turned()
        && matches!((screen, size), (Some(screen), Some(size)) if screen.window(size) == Window::Shown);
    let present = SHOW.with(thread, |show| {
        let Show::Running { kit, pace, tally } = show else { return FramePresent::None };
        if display.is_some() {
            *pace = pace.step(PaceEvent::Display(interval));
        }
        if let (Some(kit), Some(real)) = (kit.get(thread), real.as_ref()) {
            kit.end(real);
        }
        if !frame {
            if pace.held().is_some() {
                tally.never_shown();
            }
            tally.present(at, interval);
            *pace = pace.step(PaceEvent::Presented(Presented { at, showed: Showed::Elsewhere }));
            ARMED.set(Armed::Closed);
            return FramePresent::None;
        }
        tally.game_present(at);
        let (finished, showing) = pace.finished(at, holdable);
        *pace = finished;
        match showing {
            FrameShowing::AtOnce => {
                tally.present(at, interval);
                tally.shown_at_once();
                FramePresent::AtOnce
            }
            FrameShowing::AtSlot => FramePresent::Held(at),
        }
    });
    FRAME_PRESENT.set(thread, present);
    Flow::Continue
}

/// The game's frame Present under way (the render thread's), from its call
/// (`render_output.present`) to its return (`renderer.present_kept`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FramePresent {
    /// None under way, a loading screen's, or the pictures not running.
    None,
    AtOnce,
    /// Held for its slot (the swap chain's Present not made): `at` its tail end.
    Held(Stamp),
}

static FRAME_PRESENT: GameCell<FramePresent> = GameCell::new(FramePresent::None);

/// `render_output.swap_present`, before patch 275's member (gated: while the
/// pictures may run): a frame held for its slot is not presented. Its
/// commands are flushed to the GPU, as its Present would have (the GPU's
/// query ended before it completes, and the picture showing it waits for
/// that), and the Present answers S_OK: renderer::render goes on as after any
/// Present (patches 285, 422, the layers' publishing, `presented`, the
/// r_gpu_sync query), and the frame is shown by the schedule's next picture.
pub fn on_frame_swap(ctx: &mut Context<'_>) -> Flow<FrameWarpOnFrameSwapExit> {
    let thread = ctx.thread();
    let FramePresent::Held(_) = FRAME_PRESENT.get(thread) else { return Flow::Continue };
    let Some(real) = device_context::real(thread) else {
        FRAME_PRESENT.set(thread, FramePresent::AtOnce);
        return Flow::Continue;
    };
    real.flush();
    d3d::present_skipped(ctx);
    Flow::Exit(FrameWarpOnFrameSwapExit::Presented)
}

/// The display's line, at each change of it.
fn tell_display(display: &Display, second: u64) {
    let name = &display.name[..display.name.iter().position(|&b| b == 0).unwrap_or(display.name.len())];
    let name = core::str::from_utf8(name).unwrap_or("?");
    let source = match display.rate {
        Rate::Exact { .. } => " (QueryDisplayConfig's)",
        Rate::Whole(_) => " (EnumDisplaySettingsW's, whole)",
        Rate::Unknown => "",
    };
    let interval = Interval::of(display.rate, second);
    parts(&[
        &[Text("frame warp: pictures paced to the display's ")],
        &hertz(display.rate),
        &[Text(" Hz"), Text(source), Text(", "), Text(name), Text(": at most one Present each "),
          Dec(micros(interval.ticks(), second)), Text(" us")],
    ]);
}

/// `renderer.present_kept` (from patch 420's `on_presented`, the frame just
/// published): the kit made at the first frame, the frame's Present (or, held
/// for its slot, its publishing) and what it showed taken into the schedule
/// (its tail measured), the stream's thread told. Whether the frame's own
/// Present went (false: held, its first showing the next picture).
pub fn presented(thread: &Thread) -> bool {
    let present = FRAME_PRESENT.get(thread);
    FRAME_PRESENT.set(thread, FramePresent::None);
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
                drive(thread, Event::Made { kit: ThreadBound::new(thread, kit),
                                            interval: Interval::of(rate(thread), second), second });
                line(&[Text("frame warp: pictures between frames: ready (present.ps compiled again, its turn and "),
                       Text("the layers of the newest frame, presented at sync interval 0)")]);
            }
            Err(why) => {
                drive(thread, Event::Refused(why));
                stood_down(thread, Lost::Refused(why));
            }
        }
    }
    let reader = stream::reader(thread);
    let frame_due = crate::frame_limit::next_step(thread);
    let report = SHOW.with(thread, |show| {
        let Show::Running { kit, pace, tally } = show else { return None };
        let Some(kit) = kit.get(thread) else { return None };
        // a frame held before and not shown yet is replaced by this one
        if pace.held().is_some() {
            tally.never_shown();
        }
        *pace = match present {
            FramePresent::Held(finished) => pace.step(PaceEvent::Held { at: finished, returned: at }),
            FramePresent::AtOnce | FramePresent::None => pace.step(PaceEvent::Presented(Presented { at, showed })),
        };
        let armed = pace.armed(frame.turned(), frame_due, at);
        // the schedule for the frames' next part (the tail closed it): the stream's thread looks
        // again when a move came after the frame's own reading, or for a held frame's slot
        ARMED.set(armed);
        match (armed, reader) {
            (Armed::Frame { .. }, _) => kit.wake_stream(thread),
            (Armed::Open { shown, .. }, Some(reader)) if reader.newest().counts() != shown => kit.wake_stream(thread),
            (Armed::Open { .. } | Armed::Closed, _) => {}
        }
        tally.refused(Why::Other, OTHER.swap(0, Ordering::Relaxed));
        tally.stream(d3d::stream_counts(thread));
        tally.frame(at).map(|report| (report, pace.showing(), pace.frames()))
    });
    if let Some((report, showing, frames)) = report
        && measuring(thread)
    {
        say(&report, second, presentation(thread), rate(thread), showing, frames);
    }
    !matches!(present, FramePresent::Held(_))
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
    Yet(Stamp, Why),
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
    let frame_due = crate::frame_limit::next_step(thread);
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
            let ask = Ask { now, asker: Asker::Render, moment, frame, newest, window, frame_due };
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
                Verdict::NotYet { at, why } => Err(Not::Yet(at, why)),
                Verdict::Skip(why) => Err(Not::Skip(why)),
            }
        });
        drawn.map_err(|not| match not {
            Not::Yet(at, why) => {
                tally.not_drawn(place, why);
                // a held frame the GPU was not done for: the stream's thread raises it again then
                if why == Why::GpuBusy {
                    ARMED.set(ARMED.get().due_at(at));
                }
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
        // a held frame's first showing
        if let Some(finished) = pace.held() {
            tally.shown_at_slot(Ticks(presented.called.since(finished).ticks()));
        }
        *pace = pace.step(PaceEvent::Picture { due, at: presented.returned, shown: newest });
        tally.present(presented.called, pace.interval());
        tally.drew(Drawn {
            place,
            late: Ticks(now.since(became_due(due, first_move)).ticks()),
            reading: Ticks(presented.called.since(newest.stamp()).ticks()),
            cost: Ticks(presented.returned.since(now).ticks()),
        });
        let armed = pace.armed(true, frame_due, presented.returned);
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
        Armed::Open { due, .. } | Armed::Frame { due } => Some(due),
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
        if let Show::Running { pace, tally, .. } = show {
            if let Some(waited) = waited {
                tally.waited(waited);
            }
            tally.screen_image(arrived, tail);
            *pace = pace.step(PaceEvent::TailBegan(tail));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_limit::{Pacing, Stepped, step as limit_step};
    use crate::frame_warp::homography::Projection;
    use crate::frame_warp::look::{Climb, Factors, Invert, Look};
    use crate::mouse_pitch::Pitch;
    use crate::mouse_stream::testing::{Stream, moved};
    use crate::vostok::mouse::View;
    use std::vec::Vec;

    /// 1 tick = 1 us (the test stream's counter).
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

    /// A 144 Hz display's interval: 6944 us.
    fn at_144() -> Interval {
        Interval::of(Rate::Whole(144), SECOND)
    }

    /// A frame's own picture, turned to `mark`, presented at `at`, on a 144 Hz display.
    fn pace_after(mark: Mark, at: u64) -> Pace {
        Pace::new(at_144(), SECOND).step(PaceEvent::Presented(Presented { at: Stamp::at(at), showed: Showed::Turned(mark) }))
    }

    fn ask(now: u64, frame: Frame, newest: Mark) -> Ask {
        Ask { now: Stamp::at(now), asker: Asker::Render, moment: Some(Moment::BetweenFrames), frame, newest,
              window: Some(Window::Shown), frame_due: None }
    }

    #[test]
    fn the_interval_is_the_displays() {
        assert_eq!(at_144().ticks(), 6944);
        assert_eq!(Interval::of(Rate::Whole(60), 10_000_000).ticks(), 166_666);
        // not told (0, 1: the hardware's default): 60
        assert_eq!((Rate::whole(0), Rate::whole(1), Rate::whole(1001)), (Rate::Unknown, Rate::Unknown, Rate::Unknown));
        assert_eq!(Interval::of(Rate::Unknown, SECOND), Interval::of(Rate::Whole(60), SECOND));
        // a 59.94 Hz mode: exact from the display configuration; its whole 59 makes it 1.6 % long
        let ntsc = Rate::exact(60_000, 1001, Rate::whole(59)).unwrap();
        assert_eq!(ntsc.millihertz(), 59_940);
        assert_eq!(Interval::of(ntsc, 10_000_000).ticks(), 166_833);
        assert_eq!(Interval::of(Rate::Whole(59), 10_000_000).ticks(), 169_491);
        assert_eq!(Rate::exact(74_973, 1000, Rate::Unknown), Some(Rate::Exact { numerator: 74_973, denominator: 1000 }));
        // another mode's (over a hertz from the whole one), none, no denominator: not taken
        assert_eq!(Rate::exact(144_000, 1000, Rate::Whole(60)), None);
        assert_eq!(Rate::exact(0, 1, Rate::Unknown), None);
        assert_eq!(Rate::exact(60, 0, Rate::Unknown), None);
        assert_eq!(Rate::exact(2_000_000, 1000, Rate::Unknown), None);
    }

    #[test]
    fn vertical_sync_and_the_renderer_decide_how_every_present_is_shown() {
        use Presentation::*;
        for presenter in [Presenter::Dxvk { tear_free: false }, Presenter::Dxvk { tear_free: true }, Presenter::System] {
            assert_eq!(Presentation::of(VerticalSync::On, presenter), Vsync);
        }
        assert_eq!(Presentation::of(VerticalSync::Off, Presenter::Dxvk { tear_free: true }), TearFree);
        assert_eq!(Presentation::of(VerticalSync::Off, Presenter::Dxvk { tear_free: false }), Tearing);
        assert_eq!(Presentation::of(VerticalSync::Off, Presenter::System), Tearing);
        assert_eq!([Vsync, TearFree, Tearing].map(Presentation::dxvk_tear_free), [true, true, false]);
        assert_eq!([Vsync, TearFree, Tearing].map(Presentation::tears), [false, false, true]);
        assert_eq!([Vsync, TearFree, Tearing].map(Presentation::holds_frames), [true, false, false]);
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
        assert_eq!(refused(Ask { now: Stamp::at(at - 1), ..base }, &pace),
                   Verdict::NotYet { at: Stamp::at(at), why: Why::NotYet });
        // (c) inside the frame's tail, or no layers
        assert_eq!(refused(Ask { moment: Some(Moment::InTail), ..base }, &pace), Verdict::Skip(Why::InTail));
        assert_eq!(refused(Ask { moment: None, ..base }, &pace), Verdict::Skip(Why::NoLayers));
        // (d) the published frame not turned, or none
        assert_eq!(refused(Ask { frame: Frame::Fixed, ..base }, &pace), Verdict::Skip(Why::Fixed));
        assert_eq!(refused(Ask { frame: Frame::None, ..base }, &pace), Verdict::Skip(Why::NoFrame));
        // (e) another thread
        assert_eq!(refused(Ask { asker: Asker::Other, ..base }, &pace), Verdict::Skip(Why::Other));
        // the window
        assert_eq!(refused(Ask { window: Some(Window::Minimised), ..base }, &pace), Verdict::Skip(Why::Minimised));
        assert_eq!(refused(Ask { window: Some(Window::Resized), ..base }, &pace), Verdict::Skip(Why::Resized));
        assert_eq!(refused(Ask { window: None, ..base }, &pace), Verdict::Skip(Why::NoFrame));
        // (f) the frame's own Present expected less than an interval (less 1/16) after the picture:
        // none until it comes, or until its screen image's moment passed without it
        let soon = Ask { frame_due: Some(Stamp::at(at + 3000)), ..base };
        assert_eq!(refused(soon, &pace), Verdict::NotYet { at: Stamp::at(at + 3000), why: Why::FrameNear });
        let nearest = 6944 - 6944 / 16;
        let near = Ask { frame_due: Some(Stamp::at(at + nearest - 1)), ..base };
        assert_eq!(refused(near, &pace), Verdict::NotYet { at: Stamp::at(at + nearest - 1), why: Why::FrameNear });
        assert!(matches!(decide(&pace, &Ask { frame_due: Some(Stamp::at(at + nearest)), ..base }, idle), Verdict::Draw { .. }));
        let late = Ask { now: Stamp::at(at + 3000), frame_due: Some(Stamp::at(at + 3000)), ..base };
        assert!(matches!(decide(&pace, &late, idle), Verdict::Draw { .. }));
        // a loading screen presented since, or nothing presented yet
        let elsewhere = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(2100), showed: Showed::Elsewhere }));
        assert_eq!(refused(base, &elsewhere), Verdict::Skip(Why::Elsewhere));
        let fresh = Pace::new(at_144(), SECOND);
        assert_eq!(refused(base, &fresh), Verdict::Skip(Why::NoFrame));
        // the GPU busy: asked last
        assert_eq!(decide(&pace, &base, || Gpu::Busy), Verdict::Skip(Why::GpuBusy));
    }

    /// Each picture stands for a moment one interval after the last one's:
    /// a picture at the display's rate while the mouse moves, none while it
    /// is still.
    #[test]
    fn pictures_follow_the_display_while_the_mouse_moves() {
        let mut stream = Stream::new();
        stream.push(moved(1, 0));
        let first = stream.newest();
        let frame = turned(1, first);
        let mut pace = pace_after(first, 1000);
        let (mut drawn, mut moments) = (vec![], vec![]);
        // the stream's packets a millisecond apart, a decision at each
        for _ in 0..40 {
            stream.push(moved(2, 0));
            let newest = stream.newest();
            let now = newest.stamp().ticks();
            if let Verdict::Draw { due, .. } = decide(&pace, &ask(now, frame, newest), || Gpu::Idle) {
                drawn.push(now);
                moments.push(due.ticks());
                pace = pace.step(PaceEvent::Picture { due, at: Stamp::at(now), shown: newest });
            }
        }
        // 1 ms packets: the first at or past each 6.944 ms, each standing for its slot (no drift)
        assert_eq!(drawn, [8000, 15_000, 22_000, 29_000, 36_000]);
        assert_eq!(moments, [7944, 14_888, 21_832, 28_776, 35_720]);
        // the mouse stops: one picture more shows its last moves, then none
        let last = stream.newest();
        let now = last.stamp().ticks() + 50_000;
        let Verdict::Draw { due, .. } = decide(&pace, &ask(now, frame, last), || Gpu::Idle) else { panic!("drawn") };
        // long after its slot: it stands for its own moment
        assert_eq!(due, Stamp::at(now));
        pace = pace.step(PaceEvent::Picture { due, at: Stamp::at(now), shown: last });
        assert_eq!(decide(&pace, &ask(now + 50_000, frame, last), || Gpu::Idle), Verdict::Skip(Why::Still));
    }

    /// A picture asked up to a millisecond after its slot stands for the
    /// slot (the schedule kept); one asked later stands for its own moment:
    /// the next an interval after it.
    #[test]
    fn a_late_picture_moves_the_schedule_only_past_a_millisecond() {
        let mut stream = Stream::new();
        stream.push(moved(1, 0));
        let shown = stream.newest();
        let pace = pace_after(shown, 0);
        let next = |pace: &Pace, now: u64| pace.next(None, Stamp::at(now)).unwrap();
        assert_eq!(next(&pace, 0).at, Stamp::at(6944));
        assert_eq!((next(&pace, 6944 + 1000).moment, next(&pace, 6944 + 1001).moment),
                   (Stamp::at(6944), Stamp::at(6944 + 1001)));
        // asked 0.9 ms late, presented 0.3 ms after: the next one interval after its slot
        let pace = pace.step(PaceEvent::Picture { due: next(&pace, 7844).moment, at: Stamp::at(8144), shown });
        assert_eq!(next(&pace, 8144).at, Stamp::at(13_888));
        // asked 2.3 ms late: the next one interval after it
        let pace = pace.step(PaceEvent::Picture { due: next(&pace, 16_188).moment, at: Stamp::at(16_488), shown });
        assert_eq!(next(&pace, 16_488).at, Stamp::at(16_188 + 6944));
    }

    /// The frame's tail expected is the longest of the last four, each from
    /// its screen image to its Present's return.
    #[test]
    fn the_frames_tail_is_the_longest_of_the_last_four() {
        let mut stream = Stream::new();
        stream.push(moved(1, 0));
        let mark = stream.newest();
        let mut pace = Pace::new(at_144(), SECOND);
        for (k, tail) in [1500u64, 2100, 1400, 1300, 1450].into_iter().enumerate() {
            let began = 100_000 * k as u64;
            pace = pace.step(PaceEvent::TailBegan(Stamp::at(began)));
            pace = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(began + tail), showed: Showed::Turned(mark) }));
        }
        assert_eq!(pace.tail(), 2100);
        pace = pace.step(PaceEvent::TailBegan(Stamp::at(900_000)));
        pace = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(901_000), showed: Showed::Turned(mark) }));
        assert_eq!(pace.tail(), 1450);
        // a loading screen's Present measures none
        pace = pace.step(PaceEvent::TailBegan(Stamp::at(1_000_000)));
        pace = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(1_050_000), showed: Showed::Elsewhere }));
        assert_eq!(pace.tail(), 1450);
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

    /// Open only after a turned Present of a turnable frame, due at the
    /// schedule's next moment (the frame's own Present counted).
    #[test]
    fn the_schedule_is_open_only_after_a_turned_picture() {
        let mut stream = Stream::new();
        stream.push(moved(1, 1));
        let mark = stream.newest();
        let pace = pace_after(mark, 500);
        let now = Stamp::at(500);
        assert_eq!(pace.armed(true, None, now), Armed::Open { shown: mark.counts(), due: Stamp::at(500 + 6944) });
        // the frame's screen image 8 ms on: its Present takes the slot, a picture only if it is late
        assert_eq!(pace.armed(true, Some(Stamp::at(8500)), now), Armed::Open { shown: mark.counts(), due: Stamp::at(8500) });
        assert_eq!(pace.armed(false, None, now), Armed::Closed);
        let unturned = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(600), showed: Showed::Unturned }));
        assert_eq!(unturned.armed(true, None, now), Armed::Closed);
        assert_eq!(Pace::new(Interval(1), SECOND).armed(true, None, now), Armed::Closed);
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
        let interval = Interval::of(Rate::Whole(120), SECOND);
        let show: Show<u8> = Show::Off.step(Event::Pace(PaceEvent::Display(interval)));
        assert!(matches!(show, Show::Off));
        let show = show.step(Event::Started);
        assert!(matches!(show, Show::Unmade));
        let lost = Show::<u8>::Unmade.step(Event::Refused(Refused::NoDevice));
        assert!(matches!(lost, Show::Lost(Lost::Refused(Refused::NoDevice))));
        let show = show.step(Event::Made { kit: 7, interval, second: SECOND });
        let Show::Running { kit: 7, pace, .. } = show else { panic!("running") };
        assert_eq!(pace, Pace::new(interval, SECOND));
        let at = Presented { at: Stamp::at(5), showed: Showed::Unturned };
        let show = show.step(Event::Pace(PaceEvent::Presented(at))).step(Event::Started);
        let Show::Running { pace, .. } = &show else { panic!("running") };
        assert_eq!(pace.last, Some(at));
        let show = show.step(Event::Failed(0x887A_0005));
        assert!(matches!(show, Show::Lost(Lost::Present(0x887A_0005))));
        assert!(matches!(show.step(Event::Started), Show::Lost(_)));
    }

    /// A window's report every 1000 frames: the pictures where they were
    /// drawn, why others were not, their spans, every Present's gaps.
    #[test]
    fn a_window_of_frames_reports_its_pictures() {
        let mut tally = Tally::new(SECOND);
        tally.drew(Drawn { place: Place::Draw, late: Ticks(300), reading: Ticks(900), cost: Ticks(250) });
        tally.drew(Drawn { place: Place::LimitWait, late: Ticks(1100), reading: Ticks(1500), cost: Ticks(350) });
        tally.refused(Why::GpuBusy, 3);
        tally.not_drawn(Place::LimitWait, Why::Still);
        tally.not_drawn(Place::Draw, Why::NotYet);
        tally.not_drawn(Place::Draw, Why::FrameNear);
        tally.waited(Waited { wait: Wait::Limit, length: Ticks(20_000), wakes: Wakes { event: 2, moment: 1 }, short: false });
        tally.waited(Waited { wait: Wait::Logic, length: Ticks(4_000), wakes: Wakes::NONE, short: true });
        tally.stream(StreamCounts { raised: 4, armed: 7, fired: 2, looked: 1 });
        let interval = Interval::of(Rate::Whole(75), SECOND);
        for frame in 0..WINDOW - 1 {
            // a screen image 5 ms after each Present, its tail 1.5 ms; a picture 13.3 ms after each frame's
            let at = u64::from(frame) * 33_333;
            assert_eq!(tally.frame(Stamp::at(at)), None);
            tally.present(Stamp::at(at + 13_333), interval);
            tally.screen_image(Stamp::at(at + 5_000), Stamp::at(at + 31_800));
            tally.present(Stamp::at(at + 33_300), interval);
            tally.game_present(Stamp::at(at + 33_300));
        }
        let report = tally.frame(Stamp::at(u64::from(WINDOW - 1) * 33_333 + 33_333)).unwrap();
        assert_eq!((report.frames, report.milliseconds), (WINDOW, 33_333));
        assert_eq!(report.per_second(report.frames), 30);
        assert_eq!(report.drawn, [1, 0, 1]);
        assert_eq!((report.not[Why::GpuBusy.index()], report.not[Why::Still.index()]), (3, 1));
        assert_eq!(report.not[Why::FrameNear.index()], 1);
        assert_eq!(report.asks[Place::Draw.index()], Asks { not_yet: 2, refused: 0 });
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
        // every Present: two a frame, the picture's 20 ms after the frame's, the frame's 20 ms
        // after the picture's but its first 13.3 ms after the last of the window before
        assert_eq!(report.presents, Presents { count: 2 * (WINDOW - 1), shortest: Some(13_366), under: 0 });
        assert_eq!(report.per_second(report.presents.count), 59);
        // the next window starts empty, its first gap from the last Present of this one
        assert_eq!(tally.frame(Stamp::at(40_000_000)), None);
        assert_eq!(tally.drawn, [0; Place::COUNT]);
        tally.present(Stamp::at(u64::from(WINDOW - 2) * 33_333 + 33_300 + 5000), interval);
        assert_eq!(tally.presents, Presents { count: 1, shortest: Some(5000), under: 1 });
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

    // ---- the simulated timelines ----

    /// What a Present showed, in a simulated run.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Source {
        Frame,
        Picture,
    }

    /// A picture's time on the render thread, in the simulation.
    const COST: u64 = 300;
    /// A frame's tail: the screen image to its Present's return.
    const TAIL: u64 = 1500;
    /// The simulation's step.
    const STEP: u64 = 25;
    /// The frame limit's last spin before a screen image, where no picture is drawn.
    const SPIN: u64 = 1000;

    /// The render thread's and the stream's thread's timeline, simulated in
    /// steps of 25 us with this module's rules (the decision, the schedule,
    /// the trigger, the waits' asks) and patch 255's (`frame_limit::step` at
    /// each screen image), in the vostok waits' order of things: the
    /// stream's packets every millisecond (the mouse always moving), its
    /// armed wait in whole milliseconds rounded up; a frame's scene of draw
    /// calls (one every 50 us; a picture drawn at one puts the rest of the
    /// scene its 300 us later), the frame limit's wait at the screen image to
    /// the schedule's moment (its system part to 1 ms before it, asks only
    /// there), the tail of 1.5 ms of draw calls (the schedule closed), the
    /// frame's Present; a picture 300 us on the render thread.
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
        /// Patch 255's schedule, and where its step is.
        pacing: Pacing,
        stepped: Stepped,
        frame: Frame,
        /// The limit's wait's asked moment.
        asked: Option<Stamp>,
        /// A picture's Present returns: its schedule published then.
        publish: Option<u64>,
        busy_until: u64,
        /// Every Present's return, and whose.
        presents: Vec<(u64, Source)>,
        drawn: [u32; Place::COUNT],
        near: u32,
        /// Whether a frame may be held for its slot (false: every frame at
        /// once, the rule before slot-aligned frames).
        hold: bool,
        /// Every frame: its screen image, its tail end, its first showing.
        frames: Vec<Shown>,
        /// The frame held for its slot, by its index in `frames`.
        held: Option<usize>,
    }

    /// A simulated frame's moments.
    #[derive(Clone, Copy, Debug)]
    struct Shown {
        screen_image: u64,
        finished: u64,
        /// Its first showing's Present returned; None never shown.
        shown: Option<u64>,
        at_slot: bool,
    }

    /// A run's Presents, after its first frames.
    #[derive(Debug)]
    struct Measured {
        /// Presents a second, in thousandths.
        per_second_milli: u64,
        frames: usize,
        pictures: usize,
        /// The shortest gap between two Presents.
        shortest: u64,
        /// The longest gap ending at a picture, and at a frame's Present.
        before_picture: u64,
        before_frame: u64,
        /// The frames held for their slot, and never shown.
        at_slot: usize,
        never: usize,
        /// A frame's world at its first showing: from its screen image, and
        /// from its tail's end (the wait for its slot); mean and worst.
        age: (u64, u64),
        wait: (u64, u64),
        /// Every gap, and whose Present ends it.
        gaps: Vec<(u64, Source)>,
    }

    impl Timeline {
        /// Every frame presented at once (the rule before slot-aligned frames).
        fn new(hz: u32) -> Timeline {
            Timeline::with(hz, false)
        }

        /// Frames held for their slot when slower than the display.
        fn holding(hz: u32) -> Timeline {
            Timeline::with(hz, true)
        }

        fn with(hz: u32, hold: bool) -> Timeline {
            let stream = Stream::new();
            let frame = turned(0, stream.newest());
            Timeline {
                stream, packets: 0, armed: Armed::Closed, wake: None, look: None, event: false, byte: false,
                pace: Pace::new(Interval::of(Rate::Whole(hz), SECOND), SECOND), pacing: Pacing::Free,
                stepped: Stepped::AtPresent, frame, asked: None, publish: None, busy_until: 0, presents: Vec::new(),
                drawn: [0; Place::COUNT], near: 0, hold, frames: Vec::new(), held: None,
            }
        }

        /// Patch 255's answer (`frame_limit::next_step`): the coming frame's screen image.
        fn frame_due(&self) -> Option<Stamp> {
            self.stepped.coming(self.pacing).map(Stamp::at)
        }

        /// The stream's thread at `now`: its packets, its armed moment, the
        /// render thread's message.
        fn stream_at(&mut self, now: u64) {
            if self.publish.is_some_and(|at| now >= at) {
                self.publish = None;
                self.armed = self.pace.armed(true, self.frame_due(), Stamp::at(now));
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

        /// A picture asked for at `place`: drawn, or the moment it will be due.
        fn ask(&mut self, now: u64, place: Place, moment: Moment) -> Result<(), Option<Stamp>> {
            let newest = self.stream.newest();
            let ask = Ask { now: Stamp::at(now), asker: Asker::Render, moment: Some(moment), frame: self.frame, newest,
                            window: Some(Window::Shown), frame_due: self.frame_due() };
            match decide(&self.pace, &ask, || Gpu::Idle) {
                Verdict::Draw { due, .. } => {
                    self.drawn[place.index()] += 1;
                    let returned = now + COST;
                    self.busy_until = returned;
                    // a held frame's first showing
                    if self.pace.held().is_some()
                        && let Some(held) = self.held.take()
                    {
                        self.frames[held].shown = Some(returned);
                    }
                    self.pace = self.pace.step(PaceEvent::Picture { due, at: Stamp::at(returned), shown: newest });
                    self.presents.push((returned, Source::Picture));
                    // closed while it is presented, the new schedule published once its Present returned
                    self.armed = Armed::Closed;
                    self.publish = Some(returned);
                    Ok(())
                }
                Verdict::NotYet { at, why } => {
                    self.near += u32::from(why == Why::FrameNear);
                    Err(Some(at))
                }
                Verdict::Skip(_) => Err(None),
            }
        }

        /// Patch 423's check point at a draw call at `now`: whether a picture was drawn.
        fn draw(&mut self, now: u64, moment: Moment) -> bool {
            if !self.byte || now < self.busy_until {
                return false;
            }
            self.byte = false;
            match self.ask(now, Place::Draw, moment) {
                Ok(()) => true,
                Err(Some(_)) => {
                    self.look_again(now);
                    false
                }
                Err(None) => false,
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
                self.asked = self.ask(now, Place::LimitWait, Moment::BetweenFrames).err().flatten();
            }
        }

        /// `frames` frames, frame k's scene `scene(k)` us of draw calls, held
        /// to `limit` (a period, or none).
        fn run(&mut self, frames: u64, limit: Option<u64>, scene: impl Fn(u64) -> u64) {
            let mut now = 0u64;
            let mut presented = 0u64;
            for k in 1..=frames {
                // the scene, its draw calls
                let mut end = presented + scene(k);
                while now < end {
                    self.stream_at(now);
                    if now % 50 == 0 && self.draw(now, Moment::BetweenFrames) {
                        end += COST;
                    }
                    now += STEP;
                }
                // the screen image: patch 255's step, its wait (asks in its system part), a picture ending
                let (pacing, wait) = limit_step(self.pacing, limit, now);
                self.pacing = pacing;
                self.stepped = Stepped::AtScreenImage {
                    at: matches!(pacing, Pacing::Paced { .. }).then_some(wait.unwrap_or(now)),
                };
                self.asked = None;
                let due = wait.unwrap_or(now);
                while now < due || now < self.busy_until {
                    self.stream_at(now);
                    if now + 1000 < due {
                        self.wait(now);
                    }
                    now += STEP;
                }
                // the tail: the schedule closed, the frame turned to the newest reading
                self.armed = Armed::Closed;
                self.pace = self.pace.step(PaceEvent::TailBegan(Stamp::at(now)));
                let screen_image = now;
                let mark = self.stream.newest();
                let end = now + TAIL;
                while now < end {
                    self.stream_at(now);
                    if now % 50 == 0 {
                        self.draw(now, Moment::InTail);
                    }
                    now += STEP;
                }
                // the tail's end (`on_game_present`): at once, or held for its slot
                let (finished, showing) = self.pace.finished(Stamp::at(now), self.hold);
                self.pace = finished;
                // its Present returned, or its publishing (`presented`): the schedule opened
                self.stepped = Stepped::AtPresent;
                presented = now;
                self.frame = turned(k as u32, mark);
                // a frame held before and not shown yet is replaced
                self.held = None;
                let index = self.frames.len();
                let (shown, at_slot) = match showing {
                    FrameShowing::AtOnce => {
                        let at = Stamp::at(now);
                        self.pace = self.pace.step(PaceEvent::Presented(Presented { at, showed: Showed::Turned(mark) }));
                        self.presents.push((now, Source::Frame));
                        (Some(now), false)
                    }
                    FrameShowing::AtSlot => {
                        self.pace = self.pace.step(PaceEvent::Held { at: Stamp::at(now), returned: Stamp::at(now) });
                        self.held = Some(index);
                        (None, true)
                    }
                };
                self.frames.push(Shown { screen_image, finished: now, shown, at_slot });
                self.armed = self.pace.armed(true, self.frame_due(), Stamp::at(now));
                if at_slot || self.stream.newest().counts() != mark.counts() {
                    self.look_again(now);
                }
            }
        }

        /// The Presents from the `skip`th frame's on.
        fn measure(&self, skip: usize) -> Measured {
            let from = self.frames[skip].finished;
            let presents: Vec<_> = self.presents.iter().copied().filter(|(at, _)| *at >= from).collect();
            let span = presents.last().unwrap().0 - presents[0].0;
            let gaps: Vec<(u64, Source)> = presents.windows(2).map(|w| (w[1].0 - w[0].0, w[1].1)).collect();
            let longest = |source| gaps.iter().filter(|(_, s)| *s == source).map(|(gap, _)| *gap).max().unwrap_or(0);
            // the frames measured, the last one left out (its showing may be to come)
            let frames = &self.frames[skip..self.frames.len() - 1];
            let shown: Vec<_> = frames.iter().filter_map(|f| f.shown.map(|at| (at - f.screen_image, at - f.finished))).collect();
            let mean = |values: &mut dyn Iterator<Item = u64>| {
                let (sum, n) = values.fold((0, 0), |(sum, n), value| (sum + value, n + 1));
                sum / n.max(1)
            };
            Measured {
                per_second_milli: (presents.len() as u64 - 1) * SECOND * 1000 / span,
                frames: presents.iter().filter(|(_, s)| *s == Source::Frame).count(),
                pictures: presents.iter().filter(|(_, s)| *s == Source::Picture).count(),
                shortest: gaps.iter().map(|(gap, _)| *gap).min().unwrap(),
                before_picture: longest(Source::Picture),
                before_frame: longest(Source::Frame),
                at_slot: frames.iter().filter(|f| f.at_slot).count(),
                never: frames.iter().filter(|f| f.shown.is_none()).count(),
                age: (mean(&mut shown.iter().map(|s| s.0)), shown.iter().map(|s| s.0).max().unwrap_or(0)),
                wait: (mean(&mut shown.iter().map(|s| s.1)), shown.iter().map(|s| s.1).max().unwrap_or(0)),
                gaps,
            }
        }
    }

    /// A run held to `fps` on a display of `hz`, a scene of `scene` us.
    fn held(fps: u64, hz: u32, scene: u64) -> (Timeline, Measured) {
        let mut timeline = Timeline::new(hz);
        timeline.run(400, Some(SECOND / fps), |_| scene);
        let measured = timeline.measure(10);
        (timeline, measured)
    }

    /// Lateness the simulation's render thread has on the schedule's moment:
    /// the stream's wake in whole milliseconds, a draw call's 50 us, the step.
    const LATE: u64 = 1000 + 50 + STEP;

    /// 30 and 40 frames a second held by patch 255 on displays of 60, 75, 144
    /// and 240 Hz, a short scene (the render thread in the limit's wait) and a
    /// long one (in its draw calls): never more Presents a second than the
    /// display's rate, no two nearer than an interval less the render thread's
    /// lateness and a picture's time, a picture as soon as an interval has
    /// passed (no gap ending at a picture over an interval and that), and only
    /// the interval the frame's own Present takes left without a new one (no
    /// gap ending at a frame's of two intervals).
    #[test]
    fn the_presents_never_outrun_the_display_and_leave_no_interval_but_the_frames() {
        std::eprintln!("fps  Hz  scene  Presents/s  frames pictures  shortest  before a picture  before a frame (us)");
        for fps in [30u64, 40] {
            for hz in [60u32, 75, 144, 240] {
                for scene in [5_000, SECOND / fps - 8_000] {
                    let (timeline, m) = held(fps, hz, scene);
                    let interval = SECOND / u64::from(hz);
                    std::eprintln!("{fps:>3} {hz:>3} {scene:>6} {:>7}.{:03} {:>7} {:>8} {:>9} {:>17} {:>15}",
                                   m.per_second_milli / 1000, m.per_second_milli % 1000, m.frames, m.pictures,
                                   m.shortest, m.before_picture, m.before_frame);
                    let case = format!("{fps} a second on {hz} Hz, a scene of {scene} us: {m:?}");
                    // the display's rate as the simulation's interval has it (1e6 / 240 is 4166 us)
                    assert!(m.per_second_milli * interval <= SECOND * 1000, "more Presents than the display shows: {case}");
                    assert!(m.shortest + interval / 16 + LATE + COST >= interval, "two Presents nearer than an interval: {case}");
                    assert!(m.before_picture <= interval + LATE + COST, "a picture later than an interval: {case}");
                    assert!(m.before_frame < 2 * interval, "more than the frame's interval left: {case}");
                    assert_eq!(timeline.drawn[Place::LogicWait.index()], 0);
                }
            }
        }
    }

    /// A frame late at its screen image (a scene of 50 ms in a schedule of
    /// 33.3): the slot its Present was to take is lost once, then the
    /// pictures go on an interval apart until it comes; no more Presents than
    /// the display shows, and only the late frame's own Present nearer than
    /// an interval to the picture before it.
    #[test]
    fn a_late_frame_leaves_no_hole_but_its_own() {
        let interval = SECOND / 75;
        let mut timeline = Timeline::new(75);
        timeline.run(200, Some(SECOND / 30), |k| if k % 20 == 0 { 50_000 } else { 5_000 });
        let m = timeline.measure(10);
        std::eprintln!("30 a second on 75 Hz, every 20th frame's scene 50 ms: {} Presents/s ({} frames, {} pictures), \
                        shortest {} us, before a picture {} us, before a frame {} us",
                       m.per_second_milli as f64 / 1000.0, m.frames, m.pictures, m.shortest, m.before_picture, m.before_frame);
        assert!(m.per_second_milli * interval <= SECOND * 1000, "{m:?}");
        let near: Vec<_> = m.gaps.iter().filter(|(gap, _)| gap + LATE + COST < interval).collect();
        // the late frames' own Presents, one each (frames 20, 40, .., 200 after the 10th)
        assert!(near.iter().all(|(_, source)| *source == Source::Frame), "{near:?}");
        assert!(near.len() <= 10, "{near:?}");
        // the slot the late frame was to take, then pictures again: never two intervals without a Present
        assert!(m.before_picture < 2 * interval + LATE + COST, "{m:?}");
        assert!(m.before_frame < 2 * interval, "{m:?}");
    }

    /// No limit (the frames' Present not known): only an interval since the
    /// last Present's moment holds; the frame's own Present may come nearer,
    /// and the Presents a second outrun the display's (30 frames of 33.3 ms on
    /// 75 Hz: two pictures a frame, 90 a second).
    #[test]
    fn with_no_limit_only_an_interval_since_the_last_present_holds() {
        let interval = SECOND / 75;
        let mut timeline = Timeline::new(75);
        timeline.run(400, None, |_| SECOND / 30 - TAIL);
        let m = timeline.measure(10);
        std::eprintln!("no limit, frames of 33.3 ms on 75 Hz: {} Presents/s ({} frames, {} pictures), shortest {} us, \
                        before a picture {} us",
                       m.per_second_milli as f64 / 1000.0, m.frames, m.pictures, m.shortest, m.before_picture);
        let nearest_picture = m.gaps.iter().filter(|(_, s)| *s == Source::Picture).map(|(gap, _)| *gap).min().unwrap();
        assert!(nearest_picture + 1000 >= interval, "{m:?}");
        assert!(m.before_picture <= interval + LATE + COST, "{m:?}");
        assert!(m.pictures >= 2 * m.frames - 2, "{m:?}");
    }

    // ---- the frames at their slot ----

    /// At their slot once the frames come 1/16 of an interval slower than the
    /// display, at once again at 1/64: a game near the display's rate keeps
    /// its showing.
    #[test]
    fn the_frames_showing_follows_the_frame_rate_with_hysteresis() {
        use FrameShowing::*;
        let interval = 16_000;
        assert_eq!(AtOnce.next(None, interval), AtOnce);
        assert_eq!(AtSlot.next(None, interval), AtOnce);
        assert_eq!(AtOnce.next(Some(17_000), interval), AtSlot);
        assert_eq!(AtOnce.next(Some(16_999), interval), AtOnce);
        assert_eq!(AtSlot.next(Some(16_251), interval), AtSlot);
        assert_eq!(AtSlot.next(Some(16_250), interval), AtOnce);
        // frames at the display's rate (Vertical sync's hold), or faster: at once
        assert_eq!(AtOnce.next(Some(16_000), interval), AtOnce);
        assert_eq!(AtSlot.next(Some(8_000), interval), AtOnce);
        // 60 on 75 Hz, 40 on 60 Hz: at their slot
        assert_eq!(AtOnce.next(Some(16_667), 13_333), AtSlot);
        assert_eq!(AtOnce.next(Some(25_000), 16_667), AtSlot);
    }

    /// The frames' interval is the median of the last eight: none before,
    /// and a slow frame or a pause among them moves it not.
    #[test]
    fn the_frames_interval_is_the_median_of_eight() {
        let mut stream = Stream::new();
        stream.push(moved(1, 0));
        let mut pace = pace_after(stream.newest(), 0);
        let mut at = 0u64;
        for (k, step) in [33_000u64, 33_000, 33_000, 500_000, 33_000, 33_000, 33_000, 34_000, 33_000].into_iter().enumerate() {
            at += step;
            pace = pace.finished(Stamp::at(at), true).0;
            if k < 8 {
                assert_eq!(pace.frames(), None, "{k}");
            }
        }
        assert_eq!(pace.frames(), Some(33_000));
        assert_eq!(pace.showing(), FrameShowing::AtSlot);
    }

    /// A frame held for its slot: shown at it whatever the mouse does (a
    /// still mouse too), the stream's thread told to raise it then; with the
    /// GPU not done asked for again a millisecond on; replaced by the next
    /// frame's Present when that comes first.
    #[test]
    fn a_held_frame_is_shown_at_its_slot_whatever_the_mouse() {
        let mut stream = Stream::new();
        stream.push(moved(1, 0));
        let shown = stream.newest();
        let frame = turned(3, shown);
        let pace = pace_after(shown, 1000).step(PaceEvent::Held { at: Stamp::at(4000), returned: Stamp::at(4100) });
        assert_eq!(pace.held(), Some(Stamp::at(4000)));
        // still since the reading on screen, and yet the held frame is due at its slot
        assert_eq!(pace.armed(true, None, Stamp::at(4100)), Armed::Frame { due: Stamp::at(7944) });
        assert_eq!(Armed::Frame { due: Stamp::at(7944) }.trigger(shown.counts(), Stamp::at(8000)), Trigger::Raise);
        assert_eq!(Armed::Frame { due: Stamp::at(7944) }.trigger(shown.counts(), Stamp::at(5000)),
                   Trigger::Arm(Stamp::at(7944)));
        assert_eq!(decide(&pace, &ask(7000, frame, shown), || Gpu::Idle),
                   Verdict::NotYet { at: Stamp::at(7944), why: Why::NotYet });
        assert!(matches!(decide(&pace, &ask(7944, frame, shown), || Gpu::Idle), Verdict::Draw { .. }));
        assert_eq!(decide(&pace, &ask(7944, frame, shown), || Gpu::Busy),
                   Verdict::NotYet { at: Stamp::at(8944), why: Why::GpuBusy });
        // the cell keeps a held frame's schedule
        let cell = ArmedCell::new();
        cell.set(Armed::Frame { due: Stamp::at(7944) });
        assert_eq!(cell.get(), Armed::Frame { due: Stamp::at(7944) });
        assert_eq!(cell.get().due_at(Stamp::at(8944)), Armed::Frame { due: Stamp::at(8944) });
        // shown: the schedule goes on from its moment, nothing held
        let after = pace.step(PaceEvent::Picture { due: Stamp::at(7944), at: Stamp::at(8300), shown });
        assert_eq!((after.held(), after.next(None, Stamp::at(8300)).unwrap().at), (None, Stamp::at(14_888)));
        // replaced by a frame presented at once, or a loading screen
        let replaced = pace.step(PaceEvent::Presented(Presented { at: Stamp::at(6000), showed: Showed::Turned(shown) }));
        assert_eq!(replaced.held(), None);
        // a slot that fell in the held frame's tail: its showing at the tail's end stands for the slot
        let tailed = pace_after(shown, 1000).step(PaceEvent::TailBegan(Stamp::at(7000)))
            .step(PaceEvent::Held { at: Stamp::at(9400), returned: Stamp::at(9500) });
        assert_eq!(tailed.next(None, Stamp::at(9600)).unwrap().moment, Stamp::at(7944));
        assert_eq!(pace.next(None, Stamp::at(9600)).unwrap().moment, Stamp::at(9600));
        // with the frames at their slot the frame's own Present takes no slot of the pictures
        let slotted = Pace { showing: FrameShowing::AtSlot, ..pace_after(shown, 1000) };
        let near = Ask { frame_due: Some(Stamp::at(9000)), ..ask(7944, frame, stream.newest()) };
        assert_eq!(slotted.next(near.frame_due, near.now).unwrap().hold, Hold::Interval);
        // a frame is held only when a picture can follow it: the screen's last Present a turned one
        let after_fixed = Pace { intervals: [20_000; FRAMES], finished: Some(Stamp::at(0)), ..Pace::new(at_144(), SECOND) }
            .step(PaceEvent::Presented(Presented { at: Stamp::at(100), showed: Showed::Unturned }));
        assert_eq!(after_fixed.finished(Stamp::at(20_000), true).1, FrameShowing::AtOnce);
        let after_turned = Pace { intervals: [20_000; FRAMES], finished: Some(Stamp::at(0)), ..pace_after(shown, 100) };
        assert_eq!(after_turned.finished(Stamp::at(20_000), true).1, FrameShowing::AtSlot);
        assert_eq!(after_turned.finished(Stamp::at(20_000), false).1, FrameShowing::AtOnce);
    }

    /// A run held to `fps` on a display of `hz`, a scene of `scene` us, its
    /// frames held for their slot when slower than the display.
    fn slotted(fps: u64, hz: u32, scene: u64) -> (Timeline, Measured) {
        let mut timeline = Timeline::holding(hz);
        timeline.run(400, Some(SECOND / fps), |_| scene);
        let measured = timeline.measure(10);
        (timeline, measured)
    }

    /// The frames at their slot, against at once (the rule before): every
    /// slot of the display a Present while the mouse moves (the display's
    /// Presents a second), no gap without a new picture over an interval and
    /// the render thread's lateness and a picture's time (and, where a slot
    /// falls in the frame limit's last spin or a frame's tail, those: shown at
    /// the tail's end, the schedule kept, the next gap that much shorter), no
    /// frame never shown (frames held to a rate under the display's are never
    /// replaced before their slot), a frame's wait for its slot at most an
    /// interval and that; its world at its first showing that much older than
    /// at once.
    #[test]
    fn frames_at_their_slot_fill_every_interval() {
        std::eprintln!("fps  Hz  scene | at once: Presents/s  age mean/worst | at their slot: Presents/s  longest gap  \
                        held  never  wait mean/worst  age mean/worst (us)");
        let cases = [(30u64, [60u32, 75, 144, 240].as_slice()), (40, &[60, 75, 144, 240]), (60, &[75, 144])];
        for (fps, displays) in cases {
            for &hz in displays {
                for scene in [5_000, SECOND / fps - 8_000] {
                    let interval = SECOND / u64::from(hz);
                    let (_, before) = held(fps, hz, scene);
                    let (timeline, m) = slotted(fps, hz, scene);
                    let longest = m.gaps.iter().map(|(gap, _)| *gap).max().unwrap();
                    std::eprintln!("{fps:>3} {hz:>3} {scene:>6} | {:>7}.{:03} {:>6}/{:<6} | {:>7}.{:03} {:>6} {:>5} {:>4} \
                                    {:>6}/{:<6} {:>6}/{:<6}",
                                   before.per_second_milli / 1000, before.per_second_milli % 1000, before.age.0,
                                   before.age.1, m.per_second_milli / 1000, m.per_second_milli % 1000, longest,
                                   m.at_slot, m.never, m.wait.0, m.wait.1, m.age.0, m.age.1);
                    let case = format!("{fps} a second on {hz} Hz, a scene of {scene} us: {m:?}");
                    // the display's rate as the simulation's interval has it (a thousandth over it for the
                    // render thread's lateness at the run's two ends), within a hundredth under it
                    assert!(m.per_second_milli * interval <= SECOND * 1001, "more than the display shows: {case}");
                    assert!(m.per_second_milli * interval * 100 >= SECOND * 1000 * 99, "fewer than the display shows: {case}");
                    assert!(longest <= interval + SPIN + TAIL + LATE + COST, "an interval without a new picture: {case}");
                    assert!(m.shortest + SPIN + TAIL + LATE + COST >= interval, "two Presents nearer than an interval: {case}");
                    assert_eq!(m.never, 0, "{case}");
                    assert_eq!(m.at_slot, timeline.frames.len() - 11, "every frame at its slot: {case}");
                    assert!(m.wait.1 <= interval + LATE + COST, "{case}");
                }
            }
        }
        // at or above the display's rate the frames go at once: 60 on 60 Hz (Vertical sync's hold), 100 on 75
        for (fps, hz) in [(60u64, 60u32), (100, 75)] {
            let (timeline, m) = slotted(fps, hz, 3_000);
            std::eprintln!("{fps} a second on {hz} Hz: {} Presents/s, held {}", m.per_second_milli as f64 / 1000.0, m.at_slot);
            assert_eq!((m.at_slot, m.never), (0, 0), "{fps} on {hz}");
            assert!(timeline.frames.iter().all(|f| !f.at_slot));
        }
    }

    /// A game whose frame rate crosses the display's (no limit: 50 frames a
    /// second, 100, 50 again, on 75 Hz): at their slot, at once, at their slot;
    /// no frame shown twice (each frame's first showing is one Present), and a
    /// frame never shown only when the next came within an interval of it.
    #[test]
    fn a_frame_rate_crossing_the_display_rate_drops_and_doubles_no_frame() {
        let interval = SECOND / 75;
        let mut timeline = Timeline::holding(75);
        timeline.run(300, None, |k| if (100..200).contains(&k) { 10_000 - TAIL } else { 20_000 - TAIL });
        let frames = &timeline.frames;
        let modes: Vec<bool> = frames.iter().map(|f| f.at_slot).collect();
        let changes = modes.windows(2).filter(|w| w[0] != w[1]).count();
        let never: Vec<usize> = (0..frames.len() - 1).filter(|&i| frames[i].shown.is_none()).collect();
        std::eprintln!("50, 100, 50 frames a second on 75 Hz: {changes} changes of showing, held {}, never shown {:?}",
                       modes.iter().filter(|&&slot| slot).count(), never);
        assert!(changes <= 4, "{modes:?}");
        assert!(modes[50] && !modes[150] && modes[250], "{modes:?}");
        for i in never {
            assert!(frames[i + 1].finished - frames[i].finished < interval + LATE + COST, "frame {i}: {:?}", &frames[i..=i + 1]);
        }
        // a frame's first showing is after its tail's end and before the next frame's
        for pair in frames.windows(2) {
            if let Some(shown) = pair[0].shown {
                assert!(shown >= pair[0].finished && shown <= pair[1].finished + COST, "{pair:?}");
            }
        }
    }
}
