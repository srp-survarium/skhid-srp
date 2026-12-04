//! Patch 285: the performance readout (docs/notes/perf-readout.md). With the
//! Graphics tab's "Performance readout" on (`srp_perf_readout`, patch 83's
//! setting), the match hud shows, each second, the frame rate, the frame time
//! and the second's worst frame, how busy the render thread and the game's
//! logic thread were, how long the render thread waited for the GPU, the video
//! memory used of Windows' budget, and which of them limits the frame rate;
//! the hud keeps the last minute (its worst second, a graph).
//!
//! - Every Present (`render_output.present`, after patch 255's wait, on the
//!   render thread): a frame of the second counted, and its moment kept; once a
//!   second has passed the second closes: the two threads' CPU time read
//!   (GetThreadTimes), the video memory asked (IDXGIAdapter3), the readout made
//!   ([`Readout::of`]) and handed to the logic thread ([`Seconds`]); a drop
//!   against the last minute ([`History`]) goes to the log at once.
//! - The frame synced (`renderer.frame_synced`): renderer::render after the
//!   Present and its wait for the GPU to finish the frame before (r_gpu_sync, a
//!   spin on an event query): the time from the Present to here is the render
//!   thread's wait for the GPU (or for the vertical sync).
//! - Each match frame's player icons update (`player_icons.update_start`, the
//!   logic thread): the logic thread's id given to the render thread once, and
//!   the hud told each new second's readout, every one it has not had
//!   (`root.srp_perf_readout`), or told to hide it
//!   when the setting goes off.
//!
//! Off, each hook reads the setting and returns: nothing is counted, asked or
//! shown. Nothing a match computes.

#![forbid(unsafe_code)]

use crate::hud_options::{PERF_READOUT, running_frame_limit};
use crate::vostok::clock::{counter, frequency};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::perf::{CpuTime, OpenThread, ThreadClock, VideoMemory, VideoMemoryUse, present_synced};
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, Lock, NoExit, Thread, ThreadId};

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
    /// The video memory used is 95 % of Windows' budget or more: what does
    /// not fit is moved in and out over the bus.
    VideoMemory,
    /// The render thread waited for the GPU for 30 % of the second or more,
    /// more (against its threshold) than either thread was busy (against
    /// 85 %); with vertical sync on that wait may be the sync's.
    Gpu,
    GpuOrVsync,
    /// The logic thread (the game's simulation, the hud) was busy 85 % of the
    /// second or more, more than the others against theirs.
    GameThread,
    /// The render thread was busy (its wait for the GPU left out) 85 % of the
    /// second or more, more than the others against theirs.
    RenderThread,
    /// None of these: the frame rate is what the work is (or something
    /// outside the game, another program, takes the time).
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
        }
    }
}

const GPU_THRESHOLD: u32 = 30;
const THREAD_THRESHOLD: u32 = 85;
const CAP_SHARE: u64 = 95;
const MEMORY_SHARE: u64 = 95;

/// A closed second of the render thread, in the performance counter's ticks
/// (`frequency` a second) and the threads' CPU time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Second {
    pub wall: u64,
    pub frequency: u64,
    pub frames: u32,
    /// The longest time from one Present to the next.
    pub worst: u64,
    /// The time from the Presents to their frames synced.
    pub gpu_wait: u64,
    pub render_cpu: CpuTime,
    pub game_cpu: CpuTime,
    /// A Present of the second waited for the vertical sync.
    pub vsync: bool,
}

/// Video memory in MiB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub used: u32,
    pub budget: u32,
}

impl Memory {
    fn of(bytes: VideoMemoryUse) -> Memory {
        let mib = |b: u64| (b >> 20).min(u64::from(u32::MAX)) as u32;
        Memory { used: mib(bytes.used), budget: mib(bytes.budget) }
    }
}

/// What the hud shows of a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readout {
    pub fps: u32,
    /// The mean frame time, in tenths of a millisecond.
    pub frame_tenths: u32,
    /// The worst frame, ms.
    pub worst_ms: u32,
    pub render: Percent,
    pub game: Percent,
    pub gpu_wait: Percent,
    pub memory: Option<Memory>,
    pub limit: Limit,
}

impl Readout {
    /// The readout of `second`, with the frame rate limit running (None: off)
    /// and the video memory, if known.
    pub fn of(second: Second, cap: Option<u32>, memory: Option<Memory>) -> Readout {
        let Second { wall, frequency, frames, worst, gpu_wait, render_cpu, game_cpu, vsync } = second;
        let ticks = |cpu: CpuTime| ratio(cpu.0, frequency, CPU_SECOND);
        let fps = ratio(u64::from(frames), frequency, wall) as u32;
        let frame_tenths = ratio(wall, 10_000, u64::from(frames).max(1) * frequency) as u32;
        let worst_ms = ratio(worst, 1000, frequency) as u32;
        // the wait for the GPU is a spin (event_query::wait): the render thread's CPU time has it
        let render = Percent::of(ticks(render_cpu).saturating_sub(gpu_wait), wall);
        let game = Percent::of(ticks(game_cpu), wall);
        let gpu = Percent::of(gpu_wait, wall);
        let limit = if cap.is_some_and(|cap| u64::from(fps) * 100 >= u64::from(cap) * CAP_SHARE) {
            Limit::FrameCap
        } else if memory.is_some_and(|m| m.budget > 0 && u64::from(m.used) * 100 >= u64::from(m.budget) * MEMORY_SHARE) {
            Limit::VideoMemory
        } else {
            let gpu_limit = if vsync { Limit::GpuOrVsync } else { Limit::Gpu };
            // each against its threshold: the most over it, if any is
            [(gpu, GPU_THRESHOLD, gpu_limit), (game, THREAD_THRESHOLD, Limit::GameThread),
             (render, THREAD_THRESHOLD, Limit::RenderThread)]
                .into_iter()
                .filter(|&(share, threshold, _)| share.0 >= threshold)
                .max_by_key(|&(share, threshold, _)| share.0 * 1000 / threshold)
                .map_or(Limit::None, |(_, _, limit)| limit)
        };
        Readout { fps, frame_tenths, worst_ms, render, game, gpu_wait: gpu, memory, limit }
    }

    /// `root.srp_perf_readout`'s numbers before the video memory: fps, frame
    /// time (tenths of a ms), worst frame (ms), render %, game %, GPU wait %,
    /// the limit's code.
    pub fn numbers(&self) -> [u32; 7] {
        [self.fps, self.frame_tenths, self.worst_ms, self.render.0, self.game.0, self.gpu_wait.0, self.limit.hud()]
    }
}

/// The threads' CPU time at a second's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CpuStart {
    render: CpuTime,
    /// None until the logic thread is known.
    game: Option<CpuTime>,
}

/// The render thread's second being counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Counting {
    start: u64,
    frequency: u64,
    last: u64,
    frames: u32,
    worst: u64,
    gpu_wait: u64,
    /// The last Present's moment, until its frame is synced.
    presented: Option<u64>,
    vsync: bool,
    cpu: CpuStart,
}

impl Counting {
    fn new(now: u64, frequency: u64, cpu: CpuStart) -> Counting {
        Counting { start: now, frequency, last: now, frames: 0, worst: 0, gpu_wait: 0, presented: None, vsync: false, cpu }
    }

    /// A Present at `now`.
    fn present(&mut self, now: u64, vsync: bool) {
        self.frames += 1;
        self.worst = self.worst.max(now.saturating_sub(self.last));
        self.last = now;
        self.presented = Some(now);
        self.vsync |= vsync;
    }

    /// The frame synced at `now`: its wait since the Present.
    fn synced(&mut self, now: u64) {
        if let Some(at) = self.presented.take() {
            self.gpu_wait += now.saturating_sub(at);
        }
    }

    fn over(&self, now: u64) -> bool {
        now.saturating_sub(self.start) >= self.frequency
    }

    /// The closed second, with the CPU times at its end; None while the
    /// logic thread's is not known at both ends.
    fn close(&self, now: u64, end: CpuStart) -> Option<Second> {
        let game = end.game?.0.checked_sub(self.cpu.game?.0)?;
        Some(Second {
            wall: now - self.start,
            frequency: self.frequency,
            frames: self.frames,
            worst: self.worst,
            gpu_wait: self.gpu_wait,
            render_cpu: CpuTime(end.render.0.saturating_sub(self.cpu.render.0)),
            game_cpu: CpuTime(game),
            vsync: self.vsync,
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
}

static METER: GameCell<Meter> = GameCell::new(Meter::Off);
static SOURCES: GameCell<Sources> = GameCell::new(Sources { clock: Found::Unasked, game: None, video: Found::Unasked });

/// The logic thread, as it gave itself (the render thread opens it).
static LOGIC: Lock<Option<ThreadId>> = Lock::new(None);

/// The seconds' readouts for the logic thread to show, by their number: the
/// newest [`PENDING`], so a logic thread that stalls over a second (a drop)
/// still shows each second of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seconds {
    newest: u32,
    readouts: [Option<Readout>; PENDING],
}

const PENDING: usize = 8;

impl Seconds {
    /// `readout` as the next second (the first: number 0); its number.
    fn push(seconds: &mut Option<Seconds>, readout: Readout) -> u32 {
        let next = match seconds {
            Some(s) => {
                s.newest = s.newest.wrapping_add(1);
                s
            }
            None => seconds.insert(Seconds { newest: 0, readouts: [None; PENDING] }),
        };
        next.readouts[next.newest as usize % PENDING] = Some(readout);
        next.newest
    }

    /// The readout of second `number`, while it is one of the newest.
    fn get(&self, number: u32) -> Option<Readout> {
        (self.newest.wrapping_sub(number) < PENDING as u32).then(|| self.readouts[number as usize % PENDING]).flatten()
    }

    /// The seconds to show after `told` (None: none shown to this movie):
    /// the ones after it still kept, else the newest alone.
    fn after(&self, told: Option<u32>) -> core::ops::RangeInclusive<u32> {
        let oldest = self.newest.wrapping_sub(PENDING as u32 - 1);
        match told {
            Some(t) if self.newest.wrapping_sub(t) < PENDING as u32 => t.wrapping_add(1)..=self.newest,
            Some(_) => oldest..=self.newest,
            None => self.newest..=self.newest,
        }
    }
}

static SECONDS: Lock<Option<Seconds>> = Lock::new(None);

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

/// The CPU times now, of the render thread (the caller's) and the logic
/// thread once it is open.
fn cpu_now(thread: &Thread, sources: &mut Sources) -> Option<CpuStart> {
    let clock = sources.clock.get(|| ThreadClock::find(thread))?;
    if sources.game.is_none()
        && let Some(id) = LOGIC.with(thread, |id| *id)
    {
        sources.game = clock.open(thread, id);
    }
    Some(CpuStart { render: clock.own(thread)?, game: sources.game.and_then(|game| clock.of(thread, game)) })
}

pub fn on_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let meter = METER.get(thread);
    if !PERF_READOUT.on(thread) {
        if !matches!(meter, Meter::Off) {
            METER.set(thread, Meter::Off);
            HISTORY.set(thread, History::EMPTY);
            SECONDS.with(thread, |seconds| *seconds = None);
        }
        return Flow::Continue;
    }
    let now = counter(thread);
    let mut sources = SOURCES.get(thread);
    let meter = match meter {
        Meter::Unreadable => Meter::Unreadable,
        Meter::Off => {
            let video = sources.video.get(|| VideoMemory::at_present(ctx));
            match cpu_now(thread, &mut sources) {
                Some(cpu) => {
                    line(&[Text("perf readout: on, video memory "), Text(if video.is_some() { "read" } else { "unknown" })]);
                    Meter::Counting(Counting::new(now, frequency(thread), cpu))
                }
                None => {
                    line(&[Text("perf readout: no thread times (GetThreadTimes), nothing shown")]);
                    Meter::Unreadable
                }
            }
        }
        Meter::Counting(mut counting) => {
            counting.present(now, present_synced(ctx).unwrap_or(false));
            if !counting.over(now) {
                Meter::Counting(counting)
            } else if let Some(end) = cpu_now(thread, &mut sources) {
                if let Some(second) = counting.close(now, end) {
                    let memory = sources.video.found().and_then(|video| video.now(thread)).map(Memory::of);
                    let readout = Readout::of(second, running_frame_limit(thread).per_second(), memory);
                    let number = SECONDS.with(thread, |seconds| Seconds::push(seconds, readout));
                    let mut history = HISTORY.get(thread);
                    if history.judge(readout.worst_ms) {
                        log("perf drop: ", &readout);
                    } else if number.is_multiple_of(LOG_EVERY) {
                        log("perf readout: ", &readout);
                    }
                    HISTORY.set(thread, history);
                }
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

/// One readout in this many goes to `srp_patches.log` too (one each 10 s);
/// a drop's at once.
const LOG_EVERY: u32 = 10;

fn log(what: &str, r: &Readout) {
    let limit = match r.limit {
        Limit::FrameCap => "frame rate limit",
        Limit::VideoMemory => "video memory",
        Limit::Gpu => "GPU",
        Limit::GpuOrVsync => "GPU or vsync",
        Limit::GameThread => "game thread",
        Limit::RenderThread => "render thread",
        Limit::None => "none",
    };
    let (used, budget) = r.memory.map_or((0, 0), |m| (m.used, m.budget));
    line(&[Text(what), Dec(r.fps), Text(" fps, frame "), Dec(r.frame_tenths), Text("/10 ms, worst "),
           Dec(r.worst_ms), Text(" ms, render "), Dec(r.render.0), Text("%, game "), Dec(r.game.0), Text("%, GPU wait "),
           Dec(r.gpu_wait.0), Text("%, video memory "), Dec(used), Text("/"), Dec(budget), Text(" MiB, limit: "), Text(limit)]);
}

pub fn on_frame_synced(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Meter::Counting(mut counting) = METER.get(thread) {
        counting.synced(counter(thread));
        METER.set(thread, Meter::Counting(counting));
    }
    Flow::Continue
}

/// What the hud movie was last told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    Hidden,
    Shown { movie: usize, number: u32 },
}

static TOLD: GameCell<Told> = GameCell::new(Told::Hidden);

pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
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
    LOGIC.with(thread, |id| {
        id.get_or_insert_with(|| ThreadId::current(thread));
    });
    let Some(seconds) = SECONDS.with(thread, |seconds| *seconds) else { return Flow::Continue };
    let told = match TOLD.get(thread) {
        Told::Shown { movie: shown, number } if shown == movie.id() => Some(number),
        _ => None,
    };
    for number in seconds.after(told) {
        let Some(readout) = seconds.get(number) else { continue };
        let numbers = readout.numbers();
        let taken = match readout.memory {
            Some(memory) => {
                let mut all = [0; 9];
                all[..7].copy_from_slice(&numbers);
                all[7..].copy_from_slice(&[memory.used, memory.budget]);
                movie.invoke_uints(c"root.srp_perf_readout", &all)
            }
            None => movie.invoke_uints(c"root.srp_perf_readout", &numbers),
        };
        if !taken {
            break;
        }
        TOLD.set(thread, Told::Shown { movie: movie.id(), number });
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: u64 = 10u64.pow(7); // a performance counter of 10 MHz

    /// A second at 100 fps with the given shares (of 100) busy or waiting.
    fn second(gpu: u64, render: u64, game: u64) -> Second {
        Second {
            wall: F,
            frequency: F,
            frames: 100,
            worst: F / 50,
            gpu_wait: F * gpu / 100,
            // the render thread's CPU time has its spin on the GPU in it
            render_cpu: CpuTime(CPU_SECOND * (render + gpu) / 100),
            game_cpu: CpuTime(CPU_SECOND * game / 100),
            vsync: false,
        }
    }

    #[test]
    fn the_numbers() {
        let r = Readout::of(second(40, 50, 60), None, None);
        assert_eq!((r.fps, r.frame_tenths, r.worst_ms), (100, 100, 20));
        assert_eq!((r.gpu_wait.get(), r.render.get(), r.game.get()), (40, 50, 60));
        assert_eq!(r.limit, Limit::Gpu);
        assert_eq!(r.numbers(), [100, 100, 20, 50, 60, 40, 3]);
    }

    #[test]
    fn the_limit_is_the_most_over_its_threshold() {
        assert_eq!(Readout::of(second(5, 40, 97), None, None).limit, Limit::GameThread);
        assert_eq!(Readout::of(second(5, 95, 60), None, None).limit, Limit::RenderThread);
        // 31 % of 30 is less over than 99 % of 85
        assert_eq!(Readout::of(second(31, 20, 99), None, None).limit, Limit::GameThread);
        assert_eq!(Readout::of(second(60, 20, 90), None, None).limit, Limit::Gpu);
        assert_eq!(Readout::of(second(10, 40, 50), None, None).limit, Limit::None);
        let vsync = Second { vsync: true, ..second(50, 20, 30) };
        assert_eq!(Readout::of(vsync, None, None).limit, Limit::GpuOrVsync);
    }

    #[test]
    fn a_cap_or_full_video_memory_comes_first() {
        assert_eq!(Readout::of(second(5, 40, 97), Some(100), None).limit, Limit::FrameCap);
        assert_eq!(Readout::of(second(5, 40, 97), Some(144), None).limit, Limit::GameThread);
        let full = Some(Memory { used: 3900, budget: 4000 });
        assert_eq!(Readout::of(second(60, 20, 30), None, full).limit, Limit::VideoMemory);
        let room = Some(Memory { used: 3000, budget: 4000 });
        assert_eq!(Readout::of(second(60, 20, 30), None, room).limit, Limit::Gpu);
    }

    #[test]
    fn a_second_counted() {
        let start = CpuStart { render: CpuTime(1000), game: Some(CpuTime(500)) };
        let mut c = Counting::new(0, F, start);
        for frame in 1..=50u64 {
            let at = frame * F / 50;
            c.present(at, false);
            c.synced(at + F / 500); // 2 ms after each Present
        }
        assert!(c.over(F));
        let end = CpuStart { render: CpuTime(1000 + CPU_SECOND / 2), game: Some(CpuTime(500 + CPU_SECOND / 4)) };
        let s = c.close(F, end).unwrap();
        assert_eq!((s.frames, s.worst, s.gpu_wait), (50, F / 50, 50 * F / 500));
        let r = Readout::of(s, None, None);
        assert_eq!((r.fps, r.gpu_wait.get(), r.render.get(), r.game.get()), (50, 10, 40, 25));
        // a frame synced twice counts once; the logic thread unknown closes nothing
        c.synced(F);
        assert_eq!(c.gpu_wait, 50 * F / 500);
        assert_eq!(c.close(F, CpuStart { game: None, ..end }), None);
    }

    fn a_readout(worst_ms: u32) -> Readout {
        Readout { worst_ms, ..Readout::of(second(5, 40, 50), None, None) }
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

    #[test]
    fn each_second_shown_after_a_stall() {
        let mut seconds = None;
        for worst in 0..3 {
            Seconds::push(&mut seconds, a_readout(worst));
        }
        let s = seconds.unwrap();
        // a new movie: the newest alone
        assert_eq!(s.after(None), 2..=2);
        // the seconds after the one shown, none when it is the newest
        assert_eq!(s.after(Some(0)), 1..=2);
        assert!(s.after(Some(2)).is_empty());
        assert_eq!(s.get(1).map(|r| r.worst_ms), Some(1));
        // a stall past the kept ones: the kept ones, in order
        for worst in 3..20 {
            Seconds::push(&mut seconds, a_readout(worst));
        }
        let s = seconds.unwrap();
        assert_eq!(s.after(Some(2)), 12..=19);
        assert_eq!(s.after(Some(2)).map(|n| s.get(n).unwrap().worst_ms).collect::<Vec<_>>(), (12..20).collect::<Vec<_>>());
        assert_eq!(s.get(11), None);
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
