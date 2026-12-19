//! Patch 285: the performance readout (docs/notes/perf-readout.md). With the
//! Graphics tab's "Performance readout" on (`srp_perf_readout`, patch 83's
//! setting), the match hud shows, each second, the frame rate, the frame time
//! and the second's worst frame, how busy the render thread and the game's
//! logic thread were, how long the render thread waited for the GPU and in the
//! swap chain's Present, the video memory used of its budget, and which of
//! them limits the frame rate; the hud keeps the last minute (its worst
//! second, a graph).
//!
//! The render thread's frame, by its moments (each on the render thread):
//!
//! - its Present (`render_output.present`, after patch 255's wait and patch
//!   152's screenshot): a frame of the second counted (not one a screenshot
//!   was saved in: its pause is the screenshot's), its moment kept; once a
//!   second has passed the second closes: the logic thread's CPU time read
//!   (GetThreadTimes), the video memory asked (IDXGIAdapter3), the readout
//!   made ([`Readout::of`]) and handed to the logic thread ([`Board`]); a drop
//!   against the last minute ([`History`]) goes to the log at once;
//! - the Present returned (`renderer.presented`): the time in Present (the
//!   vertical sync, a driver's or an overlay's frame limit; under DXVK also the
//!   GPU, which Present waits for there);
//! - the frame synced (`renderer.frame_synced`): the time renderer::render
//!   waited for the GPU to finish the frame before (r_gpu_sync's event query);
//! - the wait for the logic thread's frame (`render_channel.wait` to
//!   `render_channel.waited`): render_process_commands with no command of the
//!   next frame in, spinning and then waiting on the channel's event for the
//!   logic thread to push them (patch 286: apart from the render thread's own
//!   work, so a simulation that limits the frame rate no longer reads as
//!   "render thread").
//!
//! The logic thread counts its frames (`player_icons.update_start`) and its
//! rollbacks (`world_core.rollback`, move taking a kept world before its
//! newest and playing the ticks again): the render thread takes their
//! totals at each second's close, as it takes the logic thread's CPU time.
//!
//! Each match frame's player icons update (`player_icons.update_start`, the
//! logic thread): the logic thread's id given to the render thread once, and
//! the hud told each new second's readout, every one it has not had
//! (`root.srp_perf_readout`), or told to hide it when the setting goes off.
//!
//! The seconds are measured while the readout or the launcher's "Measure
//! performance" (patch 286, which writes them down) is on; the hud shows them
//! only with the readout. Both off, each hook reads the settings and returns:
//! nothing is counted, asked or shown. Nothing a match computes.

#![forbid(unsafe_code)]

use crate::hud_options::{PERF_COLLECT, PERF_READOUT, running_frame_limit};
use crate::vostok::clock::{counter, frequency};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::perf::{Budget, CpuTime, OpenThread, Presenter, ThreadClock, VideoMemory, VideoMemoryUse,
                          present_synced};
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, Lock, NoExit, PerfReadoutOnRenderWaitExit, Thread, ThreadId};

/// Whether the seconds are measured: for the hud, or for patch 286.
fn measured(thread: &Thread) -> bool {
    PERF_READOUT.on(thread) || PERF_COLLECT.on(thread)
}

/// A share of a second, 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Percent(u32);

impl Percent {
    /// `part` of `whole`, rounded, at most 100.
    fn of(part: u64, whole: u64) -> Percent {
        Percent(ratio(part, 100, whole).min(100) as u32)
    }

    pub fn get(self) -> u32 {
        self.0
    }

    /// A made-up share for the patches' unit tests.
    #[cfg(test)]
    pub const fn test(share: u32) -> Percent {
        Percent(share)
    }
}

/// `value * by / over`, rounded to the nearest; 0 over nothing.
fn ratio(value: u64, by: u64, over: u64) -> u64 {
    if over == 0 {
        return 0;
    }
    ((u128::from(value) * u128::from(by) + u128::from(over) / 2) / u128::from(over)) as u64
}

/// FILETIME's 100 ns a second, GetThreadTimes' unit.
const CPU_SECOND: u64 = 10u64.pow(7);

/// What limits the frame rate in a second, by the first of these rules:
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// The frame rate is within 5 % of the frame rate limit (Settings).
    FrameCap,
    /// The video memory used is 95 % of a measured budget or more (Windows',
    /// DXVK's; never wined3d's guess): what does not fit is moved in and out
    /// over the bus.
    VideoMemory,
    /// Then the most over its threshold of: the wait for the GPU (30 %),
    Gpu,
    /// the time in Present (30 %): with DXVK, whose Present waits for the GPU,
    /// the GPU or the vertical sync; with the game's vertical sync on, the
    /// sync; else something outside the game holding the frames (a driver's
    /// vsync or frame limit, an overlay's limit),
    GpuOrVsync,
    Vsync,
    Outside,
    /// the logic thread's (the simulation, the hud) CPU time (85 %), or the
    /// render thread's wait for its frame (30 %),
    GameThread,
    /// the render thread's own work: the second less its waits (85 %).
    RenderThread,
    /// None of these: the frame rate is what the work is (or another program
    /// takes the time).
    None,
}

impl Limit {
    /// The hud's code of it (HUD.as `srp_perf_readout`).
    pub fn hud(self) -> u32 {
        match self {
            Limit::FrameCap => 1,
            Limit::VideoMemory => 2,
            Limit::Gpu => 3,
            Limit::GpuOrVsync => 4,
            Limit::GameThread => 5,
            Limit::RenderThread => 6,
            Limit::None => 7,
            Limit::Vsync => 8,
            Limit::Outside => 9,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Limit::FrameCap => "frame rate limit",
            Limit::VideoMemory => "video memory",
            Limit::Gpu => "GPU",
            Limit::GpuOrVsync => "GPU or vsync",
            Limit::Vsync => "vsync",
            Limit::Outside => "a frame limit or vsync outside the game",
            Limit::GameThread => "game thread",
            Limit::RenderThread => "render thread",
            Limit::None => "none",
        }
    }
}

const WAIT_THRESHOLD: u32 = 30;
const THREAD_THRESHOLD: u32 = 85;
const CAP_SHARE: u64 = 95;
const MEMORY_SHARE: u64 = 95;

/// A closed second of the render thread, in the performance counter's ticks
/// (`frequency` a second), the frames a screenshot was saved in left out
/// (their time too), the logic thread's CPU time and its frames and
/// rollbacks in the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Second {
    pub wall: u64,
    pub frequency: u64,
    pub frames: u32,
    /// The longest time from one Present to the next.
    pub worst: u64,
    /// In Present (render_output.present to renderer.presented).
    pub in_present: u64,
    /// Waiting for the GPU (renderer.presented to renderer.frame_synced).
    pub gpu_wait: u64,
    /// Held by patch 255's frame rate limit.
    pub limiter: u64,
    /// Waiting for the logic thread's frame (render_channel.wait to .waited).
    pub logic_wait: u64,
    /// Frames longer than 33, 50 and 100 ms.
    pub over: [u32; 3],
    pub game_cpu: CpuTime,
    /// The logic thread's frames, rollbacks and re-run ticks.
    pub logic: LogicTotals,
    /// A Present of the second asked for the vertical sync (the game's).
    pub vsync: bool,
    pub presenter: Presenter,
}

/// Video memory in MiB, and whose the budget is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub used: u32,
    pub budget: u32,
    pub source: Budget,
}

impl Memory {
    fn of(bytes: VideoMemoryUse) -> Memory {
        let mib = |b: u64| (b >> 20).min(u64::from(u32::MAX)) as u32;
        Memory { used: mib(bytes.used), budget: mib(bytes.budget), source: bytes.source }
    }

    fn full(self) -> bool {
        self.source == Budget::Measured
            && self.budget > 0
            && u64::from(self.used) * 100 >= u64::from(self.budget) * MEMORY_SHARE
    }
}

/// Whether a second is a drop against the minute before it ([`History`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judged {
    Steady,
    Drop,
}

/// What the hud shows of a second (and patch 286 writes down).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readout {
    pub fps: u32,
    /// The frames of the second, and those longer than 33, 50 and 100 ms.
    pub frames: u32,
    pub over: [u32; 3],
    /// The render thread's wait for the logic thread's frame.
    pub logic_wait: Percent,
    /// The logic thread's CPU time a frame, tenths of a ms; None when it
    /// played no match frame in the second.
    pub game_frame_tenths: Option<u32>,
    /// The logic thread's rollbacks and re-run ticks in the second.
    pub rollbacks: u32,
    pub reruns: u32,
    /// The mean frame time, in tenths of a millisecond.
    pub frame_tenths: u32,
    /// The worst frame, ms.
    pub worst_ms: u32,
    pub render: Percent,
    pub game: Percent,
    pub gpu_wait: Percent,
    pub in_present: Percent,
    pub memory: Option<Memory>,
    pub limit: Limit,
    pub presenter: Presenter,
    pub judged: Judged,
}

impl Readout {
    /// The readout of `second`, with the frame rate limit running (None: off)
    /// and the video memory, if known.
    pub fn of(second: Second, cap: Option<u32>, memory: Option<Memory>) -> Readout {
        let Second { wall, frequency, frames, worst, in_present, gpu_wait, limiter, logic_wait, over, game_cpu, logic, vsync,
                     presenter } = second;
        let fps = ratio(u64::from(frames), frequency, wall) as u32;
        let frame_tenths = ratio(wall, 10_000, u64::from(frames).max(1) * frequency) as u32;
        let worst_ms = ratio(worst, 1000, frequency) as u32;
        // The render thread's own work: the second less its waits, by the clock
        // (its CPU time cannot say it: the waits spin, yield and block by turns).
        let render = Percent::of(wall.saturating_sub(in_present + gpu_wait + limiter + logic_wait), wall);
        let game = Percent::of(ratio(game_cpu.0, frequency, CPU_SECOND), wall);
        let waits_for_game = Percent::of(logic_wait, wall);
        // 100 ns a tick of the CPU time, a thousand of them a tenth of a ms
        let game_frame_tenths = (logic.frames > 0).then(|| ratio(game_cpu.0, 1, 1000 * u64::from(logic.frames)) as u32);
        let (gpu, present) = (Percent::of(gpu_wait, wall), Percent::of(in_present, wall));
        let present_limit = match (presenter, vsync) {
            (Presenter::Dxvk, _) => Limit::GpuOrVsync,
            (Presenter::Dxgi, true) => Limit::Vsync,
            (Presenter::Dxgi, false) => Limit::Outside,
        };
        let limit = if cap.is_some_and(|cap| u64::from(fps) * 100 >= u64::from(cap) * CAP_SHARE) {
            Limit::FrameCap
        } else if memory.is_some_and(Memory::full) {
            Limit::VideoMemory
        } else {
            // each against its threshold: the most over it, if any is
            [(gpu, WAIT_THRESHOLD, Limit::Gpu), (present, WAIT_THRESHOLD, present_limit),
             (game, THREAD_THRESHOLD, Limit::GameThread), (waits_for_game, WAIT_THRESHOLD, Limit::GameThread),
             (render, THREAD_THRESHOLD, Limit::RenderThread)]
                .into_iter()
                .filter(|&(share, threshold, _)| share.0 >= threshold)
                .max_by_key(|&(share, threshold, _)| share.0 * 1000 / threshold)
                .map_or(Limit::None, |(_, _, limit)| limit)
        };
        Readout { fps, frames, over, logic_wait: waits_for_game, game_frame_tenths, rollbacks: logic.rollbacks,
                  reruns: logic.reruns, frame_tenths, worst_ms, render, game, gpu_wait: gpu, in_present: present, memory, limit,
                  presenter, judged: Judged::Steady }
    }

    /// `root.srp_perf_readout`'s numbers before the video memory: fps, frame
    /// time (tenths of a ms), worst frame (ms), render %, game %, GPU wait %,
    /// in Present %, the limit's code.
    pub fn numbers(&self) -> [u32; 8] {
        [self.fps, self.frame_tenths, self.worst_ms, self.render.0, self.game.0, self.gpu_wait.0, self.in_present.0,
         self.limit.hud()]
    }
}

/// Where the render thread's frame is, between its moments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Its Present not reached (or presented by another path than
    /// renderer::render's: a loading screen; no wait counted).
    Drawing,
    /// In Present since that moment.
    Presenting(u64),
    /// Present returned at that moment: the wait for the GPU follows.
    Presented(u64),
}

/// The render thread's second being counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Counting {
    start: u64,
    frequency: u64,
    last: u64,
    frames: u32,
    worst: u64,
    in_present: u64,
    gpu_wait: u64,
    /// The wait for the logic thread's frame so far, and since when it waits now.
    logic_wait: u64,
    waiting: Option<u64>,
    /// Frames longer than 33, 50 and 100 ms.
    over: [u32; 3],
    /// The time of the frames a screenshot was saved in, and how many.
    left_out: u64,
    screenshots: u32,
    stage: Stage,
    vsync: bool,
    /// Patch 255's waits in all, the logic thread's CPU time and its totals, at the start.
    limiter: u64,
    game: Option<CpuTime>,
    logic: LogicTotals,
}

/// What the render thread's clocks say at a moment: the limiter's waits in
/// all, the logic thread's CPU time (None until it is known) and totals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Clocks {
    limiter: u64,
    game: Option<CpuTime>,
    logic: LogicTotals,
}

/// The logic thread's counts since the game's start (wrapping): its match
/// frames, its rollbacks and the ticks they played again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogicTotals {
    pub frames: u32,
    pub rollbacks: u32,
    pub reruns: u32,
}

impl LogicTotals {
    fn since(self, start: LogicTotals) -> LogicTotals {
        LogicTotals {
            frames: self.frames.wrapping_sub(start.frames),
            rollbacks: self.rollbacks.wrapping_sub(start.rollbacks),
            reruns: self.reruns.wrapping_sub(start.reruns),
        }
    }
}

/// The logic thread's totals, which it adds to and the render thread reads.
static LOGIC_TOTALS: Lock<LogicTotals> = Lock::new(LogicTotals { frames: 0, rollbacks: 0, reruns: 0 });

/// A rollback the logic thread's move took: the world's time before it, the
/// kept world's it loaded, the tick (ms). The ticks it plays again are the
/// grid ticks the world had played after the kept one: none when the kept
/// one is the newest (a move's every-frame load), which is then no rollback.
pub fn rerun_ticks(world: u32, loaded: u32, tick: u32) -> u32 {
    let played = world.saturating_sub(world.checked_rem(tick).unwrap_or(0));
    played.saturating_sub(loaded).checked_div(tick).unwrap_or(0)
}

impl Counting {
    fn new(now: u64, frequency: u64, clocks: Clocks) -> Counting {
        Counting { start: now, frequency, last: now, frames: 0, worst: 0, in_present: 0, gpu_wait: 0, logic_wait: 0,
                   waiting: None, over: [0; 3], left_out: 0, screenshots: 0, stage: Stage::Drawing, vsync: false,
                   limiter: clocks.limiter, game: clocks.game, logic: clocks.logic }
    }

    /// A Present at `now`; `screenshot`: a screenshot was saved in this frame
    /// (its pause is in it), which is left out.
    fn present(&mut self, now: u64, vsync: bool, screenshot: bool) {
        let frame = now.saturating_sub(self.last);
        if screenshot {
            self.left_out += frame;
            self.screenshots += 1;
        } else {
            self.frames += 1;
            self.worst = self.worst.max(frame);
            for (count, ms) in self.over.iter_mut().zip([33, 50, 100]) {
                if u128::from(frame) * 1000 > u128::from(self.frequency) * ms {
                    *count += 1;
                }
            }
        }
        self.last = now;
        self.stage = Stage::Presenting(now);
        self.vsync |= vsync;
    }

    /// renderer::render's Present returned at `now`.
    fn presented(&mut self, now: u64) {
        if let Stage::Presenting(at) = self.stage {
            self.in_present += now.saturating_sub(at);
            self.stage = Stage::Presented(now);
        }
    }

    /// The frame synced at `now`: the wait for the GPU since Present returned.
    fn synced(&mut self, now: u64) {
        if let Stage::Presented(at) = self.stage {
            self.gpu_wait += now.saturating_sub(at);
            self.stage = Stage::Drawing;
        }
    }

    /// The render thread waits for the logic thread's frame from `now`.
    fn wait(&mut self, now: u64) {
        self.waiting = Some(now);
    }

    /// The wait for the logic thread's frame, if any, is over at `now`.
    fn waited(&mut self, now: u64) {
        if let Some(at) = self.waiting.take() {
            self.logic_wait += now.saturating_sub(at);
        }
    }

    fn over(&self, now: u64) -> bool {
        now.saturating_sub(self.start) >= self.frequency
    }

    /// The closed second, with the clocks at its end; None while the logic
    /// thread's is not known at both ends, or with no frame counted.
    fn close(&self, now: u64, end: Clocks, presenter: Presenter) -> Option<Second> {
        let game = end.game?.0.checked_sub(self.game?.0)?;
        let wall = now.saturating_sub(self.start).saturating_sub(self.left_out);
        (self.frames > 0).then_some(Second {
            wall,
            frequency: self.frequency,
            frames: self.frames,
            worst: self.worst,
            in_present: self.in_present,
            gpu_wait: self.gpu_wait,
            limiter: end.limiter.wrapping_sub(self.limiter),
            logic_wait: self.logic_wait,
            over: self.over,
            game_cpu: CpuTime(game),
            logic: end.logic.since(self.logic),
            vsync: self.vsync,
            presenter,
        })
    }
}

/// A system object looked for once.
#[derive(Clone, Copy)]
enum Found<T> {
    Unasked,
    Yes(T),
    No,
}

impl<T: Copy> Found<T> {
    fn get(&mut self, find: impl FnOnce() -> Option<T>) -> Option<T> {
        if let Found::Unasked = self {
            *self = find().map_or(Found::No, Found::Yes);
        }
        self.found()
    }

    fn found(&self) -> Option<T> {
        match *self {
            Found::Yes(t) => Some(t),
            _ => None,
        }
    }
}

/// The render thread's meter: off, a second being counted, or on without a
/// thread's CPU time to read (said once; until the setting goes off).
#[derive(Clone, Copy)]
enum Meter {
    Off,
    Counting(Counting),
    Unreadable,
}

/// What the render thread reads its seconds with.
#[derive(Clone, Copy)]
struct Sources {
    clock: Found<ThreadClock>,
    game: Option<OpenThread>,
    video: Found<VideoMemory>,
    presenter: Found<Presenter>,
    /// patch 152's pictures as last seen.
    screenshots: u32,
}

static METER: GameCell<Meter> = GameCell::new(Meter::Off);
static SOURCES: GameCell<Sources> =
    GameCell::new(Sources { clock: Found::Unasked, game: None, video: Found::Unasked, presenter: Found::Unasked,
                            screenshots: 0 });

/// The logic thread, as it gave itself (the render thread opens it).
static LOGIC: Lock<Option<ThreadId>> = Lock::new(None);

/// One run of the readout's seconds, from the setting turned on (or the
/// readout's start) to its turning off: its number tells it from the runs
/// before, so seconds are never compared across runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Run(u32);

/// The newest seconds' readouts of a run for the logic thread to show, by
/// their number: the newest [`PENDING`], so a logic thread that stalls over
/// a second (a drop) still shows each second of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Seconds {
    pub(crate) run: Run,
    newest: u32,
    readouts: [Option<Readout>; PENDING],
}

const PENDING: usize = 8;

impl Seconds {
    fn new(run: Run, readout: Readout) -> Seconds {
        let mut readouts = [None; PENDING];
        readouts[0] = Some(readout);
        Seconds { run, newest: 0, readouts }
    }

    /// `readout` as the run's next second; its number.
    fn push(&mut self, readout: Readout) -> u32 {
        self.newest += 1;
        self.readouts[self.newest as usize % PENDING] = Some(readout);
        self.newest
    }

    /// The readout of second `number`, while it is one of the newest.
    pub(crate) fn get(&self, number: u32) -> Option<Readout> {
        let kept = number <= self.newest && self.newest - number < PENDING as u32;
        kept.then(|| self.readouts[number as usize % PENDING]).flatten()
    }

    /// The seconds to show after `told` (the last of this run shown to this
    /// movie; None: none): the ones after it still kept, else the newest alone.
    pub(crate) fn after(&self, told: Option<u32>) -> core::ops::RangeInclusive<u32> {
        let oldest = (self.newest + 1).saturating_sub(PENDING as u32);
        match told {
            Some(t) => (t + 1).max(oldest)..=self.newest,
            None => self.newest..=self.newest,
        }
    }
}

/// The readouts' board between the threads: the run now, and its seconds
/// once it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Board {
    run: Run,
    seconds: Option<Seconds>,
}

impl Board {
    /// A second's readout: its number.
    fn post(&mut self, readout: Readout) -> u32 {
        match &mut self.seconds {
            Some(seconds) => seconds.push(readout),
            None => {
                self.seconds = Some(Seconds::new(self.run, readout));
                0
            }
        }
    }

    /// The run ends (the setting goes off): the next is another.
    fn end_run(&mut self) {
        self.run = Run(self.run.0.wrapping_add(1));
        self.seconds = None;
    }
}

static BOARD: Lock<Board> = Lock::new(Board { run: Run(0), seconds: None });

/// The newest seconds measured, for patch 286 on the logic thread.
pub(crate) fn seconds(thread: &Thread) -> Option<Seconds> {
    BOARD.with(thread, |board| board.seconds)
}

/// The seconds a drop is judged against: the worst frames of the last
/// [`WINDOW`] seconds (the hud's graph shows as many).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct History {
    worst: [u32; WINDOW],
    len: usize,
    next: usize,
}

const WINDOW: usize = 60;
/// A drop is judged once this many seconds are known.
const JUDGED_AFTER: usize = 10;
/// A drop: a worst frame at least twice the window's median worst frame, and
/// this many ms over it (at 300 fps 3 ms against 7 ms is no drop).
const DROP_OVER_MS: u32 = 8;

impl History {
    const EMPTY: History = History { worst: [0; WINDOW], len: 0, next: 0 };

    /// Whether a second whose worst frame is `worst_ms` is a drop against
    /// these seconds, then it is one of them.
    fn judge(&mut self, worst_ms: u32) -> bool {
        let drop = self.median().is_some_and(|m| worst_ms >= 2 * m && worst_ms >= m + DROP_OVER_MS);
        self.worst[self.next] = worst_ms;
        self.next = (self.next + 1) % WINDOW;
        self.len = (self.len + 1).min(WINDOW);
        drop
    }

    fn median(&self) -> Option<u32> {
        if self.len < JUDGED_AFTER {
            return None;
        }
        let mut sorted = self.worst;
        let known = &mut sorted[..self.len];
        known.sort_unstable();
        Some(known[self.len / 2])
    }
}

static HISTORY: GameCell<History> = GameCell::new(History::EMPTY);

/// The clocks now: patch 255's waits, and the logic thread's CPU time once
/// it is open. None without GetThreadTimes.
fn clocks_now(thread: &Thread, sources: &mut Sources) -> Option<Clocks> {
    let clock = sources.clock.get(|| ThreadClock::find(thread))?;
    if sources.game.is_none()
        && let Some(id) = LOGIC.with(thread, |id| *id)
    {
        sources.game = clock.open(thread, id);
    }
    Some(Clocks {
        limiter: crate::frame_limit::waited(thread),
        game: sources.game.and_then(|game| clock.of(thread, game)),
        logic: LOGIC_TOTALS.with(thread, |totals| *totals),
    })
}

pub fn on_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let meter = METER.get(thread);
    if !measured(thread) {
        if !matches!(meter, Meter::Off) {
            METER.set(thread, Meter::Off);
            HISTORY.set(thread, History::EMPTY);
            BOARD.with(thread, Board::end_run);
        }
        return Flow::Continue;
    }
    let now = counter(thread);
    let mut sources = SOURCES.get(thread);
    let saves = crate::screenshot::saves(thread);
    let screenshot = core::mem::replace(&mut sources.screenshots, saves) != saves;
    let meter = match meter {
        Meter::Unreadable => Meter::Unreadable,
        Meter::Off => {
            let video = sources.video.get(|| VideoMemory::at_present(ctx));
            sources.presenter.get(|| Presenter::at_present(ctx));
            match clocks_now(thread, &mut sources) {
                Some(clocks) => {
                    line(&[Text("perf readout: on, video memory "), Text(if video.is_some() { "read" } else { "unknown" })]);
                    Meter::Counting(Counting::new(now, frequency(thread), clocks))
                }
                None => {
                    line(&[Text("perf readout: no thread times (GetThreadTimes), nothing shown")]);
                    Meter::Unreadable
                }
            }
        }
        Meter::Counting(mut counting) => {
            counting.present(now, present_synced(ctx).unwrap_or(false), screenshot);
            if !counting.over(now) {
                Meter::Counting(counting)
            } else if let Some(end) = clocks_now(thread, &mut sources) {
                close(thread, &counting, now, end, &sources);
                Meter::Counting(Counting::new(now, counting.frequency, end))
            } else {
                Meter::Unreadable
            }
        }
    };
    SOURCES.set(thread, sources);
    METER.set(thread, meter);
    Flow::Continue
}

/// A second closed: its readout on the board, a drop or every tenth in the log.
fn close(thread: &Thread, counting: &Counting, now: u64, end: Clocks, sources: &Sources) {
    let presenter = sources.presenter.found().unwrap_or(Presenter::Dxgi);
    if counting.screenshots > 0 {
        line(&[Text("perf readout: "), Dec(counting.screenshots), Text(" frame(s) left out for a screenshot")]);
    }
    let Some(second) = counting.close(now, end, presenter) else { return };
    let memory = sources.video.found().and_then(|video| video.now(thread)).map(Memory::of);
    let mut readout = Readout::of(second, running_frame_limit(thread).per_second(), memory);
    let mut history = HISTORY.get(thread);
    if history.judge(readout.worst_ms) {
        readout.judged = Judged::Drop;
    }
    HISTORY.set(thread, history);
    let number = BOARD.with(thread, |board| board.post(readout));
    if readout.judged == Judged::Drop {
        log("perf drop: ", &readout);
    } else if number.is_multiple_of(LOG_EVERY) {
        log("perf readout: ", &readout);
    }
}

/// One readout in this many goes to `srp_patches.log` too (one each 10 s);
/// a drop's at once.
const LOG_EVERY: u32 = 10;

fn log(what: &str, r: &Readout) {
    let (used, budget) = r.memory.map_or((0, 0), |m| (m.used, m.budget));
    line(&[Text(what), Dec(r.fps), Text(" fps, frame "), Dec(r.frame_tenths), Text("/10 ms, worst "),
           Dec(r.worst_ms), Text(" ms, render "), Dec(r.render.0), Text("%, game "), Dec(r.game.0), Text("%, GPU wait "),
           Dec(r.gpu_wait.0), Text("%, in Present "), Dec(r.in_present.0), Text("%, video memory "), Dec(used),
           Text("/"), Dec(budget), Text(" MiB, limit: "), Text(r.limit.word())]);
}

pub fn on_presented(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Meter::Counting(mut counting) = METER.get(thread) {
        counting.presented(counter(thread));
        METER.set(thread, Meter::Counting(counting));
    }
    Flow::Continue
}

/// render_process_commands about to wait for the logic thread's frame (the
/// site's exit is the frame warp's, patch 420, the chain's next member).
pub fn on_render_wait(ctx: &mut Context<'_>) -> Flow<PerfReadoutOnRenderWaitExit> {
    let thread = ctx.thread();
    if let Meter::Counting(mut counting) = METER.get(thread) {
        counting.wait(counter(thread));
        METER.set(thread, Meter::Counting(counting));
    }
    Flow::Continue
}

/// render_process_commands past that wait (or with none).
pub fn on_render_waited(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Meter::Counting(mut counting) = METER.get(thread) {
        counting.waited(counter(thread));
        METER.set(thread, Meter::Counting(counting));
    }
    Flow::Continue
}

/// game_world_core::move taking a rollback (`world_core.rollback`), on the
/// logic thread: counted while the seconds are measured.
pub fn on_rollback(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !measured(thread) {
        return Flow::Continue;
    }
    let Some(rollback) = crate::vostok::perf::Rollback::at(ctx) else { return Flow::Continue };
    let reruns = rerun_ticks(rollback.world, rollback.loaded, rollback.tick);
    if reruns > 0 {
        LOGIC_TOTALS.with(thread, |totals| {
            totals.rollbacks = totals.rollbacks.wrapping_add(1);
            totals.reruns = totals.reruns.wrapping_add(reruns);
        });
    }
    Flow::Continue
}

pub fn on_frame_synced(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Meter::Counting(mut counting) = METER.get(thread) {
        counting.synced(counter(thread));
        METER.set(thread, Meter::Counting(counting));
    }
    Flow::Continue
}

/// What the hud movie was last told: hidden, or a run's second shown to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    Hidden,
    Shown { movie: usize, run: Run, number: u32 },
}

static TOLD: GameCell<Told> = GameCell::new(Told::Hidden);

pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if measured(thread) {
        LOGIC.with(thread, |id| {
            id.get_or_insert_with(|| ThreadId::current(thread));
        });
        LOGIC_TOTALS.with(thread, |totals| totals.frames = totals.frames.wrapping_add(1));
    }
    let on = PERF_READOUT.on(thread);
    if !on && TOLD.get(thread) == Told::Hidden {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.hud_movie() else { return Flow::Continue };
    if !on {
        movie.invoke_uints(c"root.srp_perf_readout", &[]);
        TOLD.set(thread, Told::Hidden);
        return Flow::Continue;
    }
    let Some(seconds) = seconds(thread) else { return Flow::Continue };
    let told = match TOLD.get(thread) {
        Told::Shown { movie: shown, run, number } if shown == movie.id() && run == seconds.run => Some(number),
        _ => None,
    };
    for number in seconds.after(told) {
        let Some(readout) = seconds.get(number) else { continue };
        let numbers = readout.numbers();
        let taken = match readout.memory {
            Some(memory) => {
                let mut all = [0; 10];
                all[..8].copy_from_slice(&numbers);
                all[8..].copy_from_slice(&[memory.used, memory.budget]);
                movie.invoke_uints(c"root.srp_perf_readout", &all)
            }
            None => movie.invoke_uints(c"root.srp_perf_readout", &numbers),
        };
        if !taken {
            break;
        }
        TOLD.set(thread, Told::Shown { movie: movie.id(), run: seconds.run, number });
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: u64 = 10u64.pow(7); // a performance counter of 10 MHz

    /// A second at 100 fps with the given shares (of 100) waiting for the
    /// GPU, in Present, the render thread working (the rest of the second the
    /// limiter's) and the game thread busy.
    fn second(gpu: u64, present: u64, render: u64, game: u64) -> Second {
        Second {
            wall: F,
            frequency: F,
            frames: 100,
            worst: F / 50,
            in_present: F * present / 100,
            gpu_wait: F * gpu / 100,
            limiter: F * (100 - gpu - present - render) / 100,
            logic_wait: 0,
            over: [0; 3],
            game_cpu: CpuTime(CPU_SECOND * game / 100),
            logic: LogicTotals { frames: 100, rollbacks: 0, reruns: 0 },
            vsync: false,
            presenter: Presenter::Dxgi,
        }
    }

    fn memory(used: u32, source: Budget) -> Option<Memory> {
        Some(Memory { used, budget: 4000, source })
    }

    #[test]
    fn the_numbers() {
        let r = Readout::of(second(40, 10, 50, 60), None, None);
        assert_eq!((r.fps, r.frame_tenths, r.worst_ms), (100, 100, 20));
        assert_eq!((r.gpu_wait.get(), r.in_present.get(), r.render.get(), r.game.get()), (40, 10, 50, 60));
        assert_eq!(r.limit, Limit::Gpu);
        assert_eq!(r.numbers(), [100, 100, 20, 50, 60, 40, 10, 3]);
    }

    #[test]
    fn the_limit_is_the_most_over_its_threshold() {
        assert_eq!(Readout::of(second(5, 0, 40, 97), None, None).limit, Limit::GameThread);
        assert_eq!(Readout::of(second(5, 0, 95, 60), None, None).limit, Limit::RenderThread);
        // 31 % of 30 is less over than 99 % of 85
        assert_eq!(Readout::of(second(31, 0, 20, 99), None, None).limit, Limit::GameThread);
        assert_eq!(Readout::of(second(60, 0, 20, 90), None, None).limit, Limit::Gpu);
        assert_eq!(Readout::of(second(10, 0, 40, 50), None, None).limit, Limit::None);
    }

    #[test]
    fn time_in_present_is_not_the_gpu() {
        // a frame limit outside the game (a driver's, an overlay's), an idle GPU: not "GPU"
        let outside = Readout::of(second(2, 70, 25, 40), None, None);
        assert_eq!((outside.limit, outside.gpu_wait.get(), outside.in_present.get()), (Limit::Outside, 2, 70));
        // the render thread's share is its work, the time blocked in Present left out
        assert_eq!(outside.render.get(), 25);
        let vsync = Second { vsync: true, ..second(2, 70, 25, 40) };
        assert_eq!(Readout::of(vsync, None, None).limit, Limit::Vsync);
        // DXVK's Present waits for the GPU too
        let dxvk = Second { presenter: Presenter::Dxvk, ..second(2, 70, 25, 40) };
        assert_eq!(Readout::of(dxvk, None, None).limit, Limit::GpuOrVsync);
        // the GPU's wait after Present is the GPU's, whatever the sync
        let gpu = Second { vsync: true, ..second(60, 5, 30, 40) };
        assert_eq!(Readout::of(gpu, None, None).limit, Limit::Gpu);
    }

    #[test]
    fn a_cap_or_measured_full_video_memory_comes_first() {
        assert_eq!(Readout::of(second(5, 0, 40, 97), Some(100), None).limit, Limit::FrameCap);
        assert_eq!(Readout::of(second(5, 0, 40, 97), Some(144), None).limit, Limit::GameThread);
        assert_eq!(Readout::of(second(60, 0, 20, 30), None, memory(3900, Budget::Measured)).limit, Limit::VideoMemory);
        assert_eq!(Readout::of(second(60, 0, 20, 30), None, memory(3000, Budget::Measured)).limit, Limit::Gpu);
        // wined3d's guessed budget names nothing
        assert_eq!(Readout::of(second(60, 0, 20, 30), None, memory(3990, Budget::Guessed)).limit, Limit::Gpu);
    }

    fn clocks(game: u64) -> Clocks {
        Clocks { limiter: 0, game: Some(CpuTime(game)), logic: LogicTotals::default() }
    }

    #[test]
    fn a_frame_counted_by_its_moments() {
        let mut c = Counting::new(0, F, clocks(500));
        for frame in 1..=50u64 {
            let at = frame * F / 50;
            c.present(at, false, false);
            c.presented(at + F / 1000); // 1 ms in Present
            c.synced(at + F / 1000 + F / 500); // then 2 ms for the GPU
        }
        assert!(c.over(F));
        let s = c.close(F, clocks(500 + CPU_SECOND / 4), Presenter::Dxgi).unwrap();
        assert_eq!((s.frames, s.worst, s.in_present, s.gpu_wait), (50, F / 50, 50 * F / 1000, 50 * F / 500));
        let r = Readout::of(s, None, None);
        assert_eq!((r.fps, r.in_present.get(), r.gpu_wait.get(), r.render.get(), r.game.get()), (50, 5, 10, 85, 25));
        // a sync without its Present returned, a second sync: nothing counted twice
        c.synced(F);
        c.presented(F);
        assert_eq!((c.in_present, c.gpu_wait), (50 * F / 1000, 50 * F / 500));
        // the logic thread unknown closes nothing
        assert_eq!(c.close(F, Clocks { limiter: 0, game: None, logic: LogicTotals::default() }, Presenter::Dxgi), None);
    }

    #[test]
    fn the_wait_for_the_logic_thread_is_apart_from_the_render_threads_work() {
        // the render thread waits 40 % of the second for the logic thread's frame, works 50 %
        let mut c = Counting::new(0, F, clocks(0));
        for frame in 1..=50u64 {
            let at = frame * F / 50;
            c.wait(at - F / 50 + F / 1000);
            c.waited(at - F / 50 + F / 1000 + 8 * F / 1000);
            c.waited(at - F / 50 + F / 1000 + 9 * F / 1000); // a join with no wait adds nothing
            c.present(at, false, false);
        }
        let end = Clocks { limiter: 0, game: Some(CpuTime(CPU_SECOND / 2)),
                           logic: LogicTotals { frames: 50, rollbacks: 47, reruns: 101 } };
        let s = c.close(F, end, Presenter::Dxgi).unwrap();
        let r = Readout::of(s, None, None);
        assert_eq!((r.logic_wait.get(), r.render.get(), r.game.get()), (40, 60, 50));
        // the game thread's CPU over its frames: 500 ms over 50 frames, 10 ms
        assert_eq!((r.game_frame_tenths, r.rollbacks, r.reruns), (Some(100), 47, 101));
        // waiting for the game thread 40 % names it, though its own CPU is at 50 %
        assert_eq!(r.limit, Limit::GameThread);
        // no game frame in the second: its time a frame is unknown
        let idle = Second { logic: LogicTotals::default(), ..s };
        assert_eq!(Readout::of(idle, None, None).game_frame_tenths, None);
    }

    #[test]
    fn long_frames_are_counted_by_their_length() {
        let mut c = Counting::new(0, F, clocks(0));
        let mut at = 0;
        for ms in [10, 34, 51, 101, 33, 50, 100] {
            at += ms * F / 1000;
            c.present(at, false, false);
        }
        assert_eq!(c.over, [5, 3, 1]);
        let totals = LogicTotals { frames: u32::MAX, rollbacks: 3, reruns: 0 };
        let later = LogicTotals { frames: 4, rollbacks: 5, reruns: 7 };
        assert_eq!(later.since(totals), LogicTotals { frames: 5, rollbacks: 2, reruns: 7 });
    }

    #[test]
    fn a_rollback_replays_the_grid_ticks_after_the_kept_world() {
        // the world at 10 120 ms (played to the tick of 10 100), the kept world of 10 000: two ticks again
        assert_eq!(rerun_ticks(10_120, 10_000, 50), 2);
        assert_eq!(rerun_ticks(10_100, 9_850, 50), 5);
        // the newest kept world: the every-frame restore, no tick again
        assert_eq!(rerun_ticks(10_120, 10_100, 50), 0);
        assert_eq!(rerun_ticks(10_000, 10_050, 50), 0);
        assert_eq!(rerun_ticks(10_000, 9_000, 0), 0);
    }

    #[test]
    fn a_screenshots_frame_is_left_out() {
        let mut c = Counting::new(0, F, clocks(0));
        for frame in 1..=10u64 {
            c.present(frame * F / 100, false, false);
        }
        // the screenshot's frame: 300 ms, then normal frames to the second's end
        c.present(F / 10 + 3 * F / 10, false, true);
        for frame in 1..=50u64 {
            c.present(4 * F / 10 + frame * F / 100, false, false);
        }
        let s = c.close(9 * F / 10, clocks(0), Presenter::Dxgi).unwrap();
        assert_eq!((s.frames, s.worst, s.wall), (60, F / 100, 6 * F / 10));
        assert_eq!(Readout::of(s, None, None).worst_ms, 10);
    }

    #[test]
    fn a_drop_is_twice_the_median_and_more() {
        let mut history = History::EMPTY;
        // nothing judged in the first seconds
        assert!(!history.judge(100));
        for _ in 0..20 {
            assert!(!history.judge(10));
        }
        assert!(!history.judge(19));
        assert!(history.judge(20));
        // at a high frame rate, twice is not enough
        let mut fast = History::EMPTY;
        for _ in 0..20 {
            fast.judge(3);
        }
        assert!(!fast.judge(7));
        assert!(fast.judge(11));
        // the window forgets: after 60 seconds of 40 ms, 40 is no drop
        for _ in 0..WINDOW {
            history.judge(40);
        }
        assert!(!history.judge(41));
    }

    fn a_readout(worst_ms: u32) -> Readout {
        Readout { worst_ms, ..Readout::of(second(5, 0, 40, 50), None, None) }
    }

    #[test]
    fn each_second_shown_after_a_stall() {
        let mut board = Board { run: Run(0), seconds: None };
        for worst in 0..3 {
            board.post(a_readout(worst));
        }
        let s = board.seconds.unwrap();
        // a new movie: the newest alone
        assert_eq!(s.after(None), 2..=2);
        // the seconds after the one shown, none when it is the newest
        assert_eq!(s.after(Some(0)), 1..=2);
        assert!(s.after(Some(2)).is_empty());
        assert_eq!(s.get(1).map(|r| r.worst_ms), Some(1));
        // a stall past the kept ones: the kept ones, in order
        for worst in 3..20 {
            board.post(a_readout(worst));
        }
        let s = board.seconds.unwrap();
        assert_eq!(s.after(Some(2)), 12..=19);
        assert_eq!(s.after(Some(2)).map(|n| s.get(n).unwrap().worst_ms).collect::<std::vec::Vec<_>>(),
                   (12..20).collect::<std::vec::Vec<_>>());
        assert_eq!(s.get(11), None);
    }

    #[test]
    fn a_new_run_starts_its_seconds_afresh() {
        let mut board = Board { run: Run(0), seconds: None };
        for worst in 0..30 {
            board.post(a_readout(worst));
        }
        let told = (board.run, board.seconds.unwrap().newest);
        // the setting off and on again: a run of its own, its first second shown at once
        board.end_run();
        assert_eq!(board.seconds, None);
        assert_eq!(board.post(a_readout(99)), 0);
        let s = board.seconds.unwrap();
        assert_ne!(s.run, told.0);
        // the movie told the old run's second 29 is told nothing of it: the new run's newest
        let after = if s.run == told.0 { Some(told.1) } else { None };
        assert_eq!(s.after(after), 0..=0);
        assert_eq!(s.get(0).map(|r| r.worst_ms), Some(99));
    }

    #[test]
    fn found_once() {
        let mut found = Found::Unasked;
        assert_eq!(found.get(|| None::<u32>), None);
        assert_eq!(found.get(|| Some(1)), None);
        let mut found = Found::Unasked;
        assert_eq!(found.get(|| Some(2)), Some(2));
        assert_eq!(found.get(|| Some(3)), Some(2));
    }
}
