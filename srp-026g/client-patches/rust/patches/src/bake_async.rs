//! Patch 121: the camouflage/decal bake does not wait for the GPU
//! (docs/notes/baked-textures.md; client_patch.md 3.57, "The bake's GPU
//! round trips").
//!
//! Stock, a bake read its target back, uploaded it again and read each of
//! its ten compressed levels back, each time waiting for the GPU on the
//! game's thread (the hitch of a player joining with an item nobody baked
//! yet). Here (vostok::bake_gpu does the work):
//! - `on_issue`: the bake's target is copied on the GPU into the
//!   compressor's level 0, the levels are drawn and copied to stagings with
//!   no wait, the last copy flushed, and process_compression ends, its query
//!   not finished (patch 70 keeps its waiting queries waiting). No DDS
//!   memory is held while the GPU has the bake. At most IN_FLIGHT bakes are
//!   on the GPU: with every place taken, the oldest is completed first, on
//!   the spot (read back, waiting only when the GPU has not done it, and its
//!   tail run), and the new bake takes its place. A bake never waits for a
//!   place and is never asked for again.
//! - `on_dispatched`, each resources dispatch on the bakes' thread: the
//!   oldest bakes whose last staging maps without waiting are completed
//!   (their DDS allocated then, MT memory) by process_compression's own
//!   tail (`on_resume`): the texture, its sharing, its save (`on_save`,
//!   `on_free`: the descriptor owns the DDS, no copy), its record and the
//!   "camouflage/decal cook" line, while the frame's BUDGET lasts. One the
//!   GPU has had LATE is read back waiting, and logged. That is when the
//!   bakes' thread ticks frames (it comes back every frame). A thread that
//!   ticks none may not dispatch again for minutes (measured 2026-11-09:
//!   bakes left on the GPU a minute, until new ones came), so its bakes all
//!   complete before its dispatch ends, waiting if the GPU has not done them.
//! - `on_frame`, engine_world::tick: a new frame, a new budget, and the
//!   thread that ticks frames.
//! - `on_exit`, game::exit's start: every bake on the GPU completed,
//!   waiting; after it, bakes take the stock path.
//! - `on_draw`, on_textures_loaded before its draw: a bake's start (the
//!   engine's draw into its targets, then `on_issue`) waits its turn while a
//!   match is shown and its frames tick on this thread: a frame starts bakes
//!   while its START_BUDGET lasts (one at least); the others are held there
//!   (vostok::bake_hold: nothing asked again, the query unfinished) and
//!   start at the next frames' dispatches, oldest first (`on_redraw` gives
//!   one back to its draw); one held WAIT_MAX starts whatever the budget. A
//!   start in the budget leaves its Flushes to its dispatch's end, one for
//!   the frame's starts (`on_draw_flush`, `on_render_flush`); every other
//!   start (the lobby, a match's load, a wait loop, another thread, HELD
//!   held, the exit) is at once, as before, with its own Flush after its
//!   last copy. Patch 121's compress never flushes a level (`on_mips_flush`,
//!   `on_level_flush`). A held bake's model is not made until it completes
//!   (a model's query waits for its bakes, 0x126830, 0x1297E0, and a
//!   player's for its model), so no player is shown, or installed into a
//!   match, without his bakes.
//! - SKHID_BAKE_LOG=on: a line for each frame with bake work (its length,
//!   the starts and their ms, the Flushes, the completions, the bakes held);
//!   `unpaced`, the same lines with every start at once and each of its
//!   Flushes, as before this pacing (to compare in one build).
//!
//! A bake whose levels cannot be read back (the device lost), that finds no
//! MT memory, whose level 0 finds no GPU memory, or whose compressor does
//! not fit its DDS fails its query, as a bake that fails does. Textures
//! only: nothing a match computes changes.

#![forbid(unsafe_code)]

use crate::vostok::bake_gpu::{self, CaptureError, Completion, CompressError, IssueFailed, Issued, Ms, Outcome,
                              Progress, ReadError, Stamp, Submit};
use crate::vostok::bake_hold::{self, Draw, Held};
use crate::vostok::log::{line, parts, Limited, Piece};
use crate::vostok::renderer::get_environment;
use crate::vostok::world::match_shown;
use crate::vostok::{BakeAsyncOnDrawExit, BakeAsyncOnDrawFlushExit, BakeAsyncOnIssueExit, BakeAsyncOnLevelFlushExit,
                    BakeAsyncOnMipsFlushExit, BakeAsyncOnReadbackExit, BakeAsyncOnRedrawExit,
                    BakeAsyncOnRenderFlushExit, BakeAsyncOnResumeExit, BakeAsyncOnSaveExit, Context, Flow, Lock,
                    NoExit, Thread, ThreadBound, ThreadId};

/// Bakes on the GPU at once (their stagings, up to 5.6 MB each, 1.5 MB on
/// average). 8 made a burst of a player's kit wait for the GPU while
/// playing (the oldest completed for its place, 13-21 ms, 2026-11-29).
const IN_FLIGHT: usize = 16;
/// A bake on the GPU this long is read back waiting.
const LATE: Ms = Ms::new(1000.0);
/// A frame's time for completing bakes (each makes its texture from its
/// DDS, runs its CRC and saves it); the rest complete in the next frames,
/// oldest first. A frame's first pass always completes one done bake (a
/// completion is 0.4-1.2 ms: one or two a frame).
const BUDGET: Ms = Ms::new(1.5);
/// A frame engine_world::tick has not ended in this long counts as ended
/// (apc's wait loops dispatch with no tick): its budget starts again.
const FRAME: Ms = Ms::new(100.0);
/// An issue (with its draw) this long is logged: the cook line's "bake".
const LONG_ISSUE: Ms = Ms::new(250.0);
/// A frame's time for starting bakes while a match is shown (a start is
/// the engine's draw into the bake's targets, then the issue: level 0's
/// copy, the mips, the compress draws; 0.8-1.1 ms each, 2026-12-02); one at
/// least. The rest wait for the next frames.
const START_BUDGET: Ms = Ms::new(2.0);
/// Bakes held before their draw at most: past them a bake starts at once.
/// Each holds its query, its copy's texture references (camouflage and
/// decal textures, shared), its model and its surface's share of the
/// asker's parameters (8.9 KB of resources helper memory for a surface's
/// four, held by every bake on the GPU too).
const HELD: usize = 64;
/// A bake held this long starts whatever the budget: the most a start is
/// put off (a late joiner's place is installed once his bakes complete;
/// the match server waits 15 s for that; patch 70 lets a path's next query
/// take over a bake 10 s old).
const WAIT_MAX: Ms = Ms::new(3000.0);

// ---- the places ------------------------------------------------------------------

/// A place on the GPU.
enum Slot {
    Free,
    /// A hook of the places' thread holds it ([`Ticket`]): a bake being
    /// issued into it, or one out of it being polled or completed.
    Held,
    Bake(Issued),
}

/// The GPU's places, one thread's (its immediate context does their work).
struct Places([Slot; IN_FLIGHT]);

impl Places {
    const fn new() -> Places {
        Places([const { Slot::Free }; IN_FLIGHT])
    }

    fn bakes(&self) -> usize {
        self.0.iter().filter(|slot| matches!(slot, Slot::Bake(_))).count()
    }

    fn empty(&self) -> bool {
        self.0.iter().all(|slot| matches!(slot, Slot::Free))
    }

    /// A free place, held.
    fn hold_free(&mut self) -> Option<Hold> {
        let at = self.0.iter().position(|slot| matches!(slot, Slot::Free))?;
        self.0[at] = Slot::Held;
        Some(Hold { at })
    }

    /// The oldest bake, out of its place (held).
    fn take_oldest(&mut self) -> Option<(Hold, Issued)> {
        let at = self.0.iter().enumerate()
            .filter_map(|(at, slot)| match slot {
                Slot::Bake(bake) => Some((at, bake.since())),
                Slot::Free | Slot::Held => None,
            })
            .min_by_key(|&(_, since)| since)?.0;
        match core::mem::replace(&mut self.0[at], Slot::Held) {
            Slot::Bake(bake) => Some((Hold { at }, bake)),
            other => {
                self.0[at] = other;
                None
            }
        }
    }

    /// A held place filled; the bake given back when the place is not held.
    fn fill(&mut self, hold: Hold, bake: Issued) -> Result<(), Issued> {
        match &mut self.0[hold.at] {
            slot @ Slot::Held => {
                *slot = Slot::Bake(bake);
                Ok(())
            }
            Slot::Free | Slot::Bake(_) => Err(bake),
        }
    }

    /// A held place let go.
    fn free(&mut self, hold: Hold) {
        if let slot @ Slot::Held = &mut self.0[hold.at] {
            *slot = Slot::Free;
        }
    }
}

/// A place a hook holds ([`Slot::Held`]): the table gives it, and takes it
/// back by fill or free.
#[derive(Clone, Copy)]
struct Hold {
    at: usize,
}

// ---- the table ---------------------------------------------------------------------

/// The game's state as the patch sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Playing,
    /// game::exit started: bakes on the GPU complete, waiting; new ones are stock.
    Exiting,
}

/// Whether a completion is under way (a pass, or a bake completed on the
/// spot): one at a time, so none starts inside another's tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Idle,
    Completing,
}

/// What began a frame's budgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Began {
    /// engine_world::tick: frames tick.
    Tick,
    /// A pass that found no frame for FRAME (a wait loop's dispatches).
    Dispatch,
}

/// A frame's budgets: when it began, the bakes completed in it and their
/// time, the bakes started and theirs; for SKHID_BAKE_LOG, the Flushes its
/// starts made and the bakes it held.
#[derive(Clone, Copy, Debug)]
struct Frame {
    started: Stamp,
    began: Began,
    completed: u32,
    spent: Ms,
    starts: Starts,
    flushes: u32,
    held: u32,
}

impl Frame {
    fn new(now: Stamp, began: Began) -> Frame {
        Frame { started: now, began, completed: 0, spent: Ms::default(), starts: Starts::default(), flushes: 0,
                held: 0 }
    }

    fn worked(&self) -> bool {
        self.completed + self.starts.count + self.flushes + self.held > 0
    }
}

// ---- the starts' turns ------------------------------------------------------------

/// The bakes a frame started (their draw and issue) and their time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Starts {
    count: u32,
    spent: Ms,
}

/// How bakes start on a thread now.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pace {
    /// A match is shown and this thread ticks its frames: a frame starts
    /// bakes while START_BUDGET lasts, one at least; its starts so far.
    Budget(Starts),
    /// Anything else (the lobby, a match's load, a wait loop's dispatches,
    /// another thread, the exit, SKHID_BAKE_LOG=unpaced): at once.
    AtOnce,
}

/// Who asks for a start.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// A bake at its draw, in the callback its textures' load came to,
    /// `held` bakes held before it.
    Draw { held: usize },
    /// The oldest bake held, `waited` so far, at a dispatch's end.
    Held { waited: Ms },
}

/// A start's turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    /// Now, in the frame's budget: its work submitted at its dispatch's end.
    Paced,
    /// Now, whatever the budget: its work submitted after its last copy.
    AtOnce,
    /// Held for a later frame.
    Wait,
}

impl Turn {
    /// How a started bake's work is submitted; none while it waits.
    fn submit(self) -> Option<Submit> {
        match self {
            Turn::Paced => Some(Submit::AtDispatchEnd),
            Turn::AtOnce => Some(Submit::AfterLastCopy),
            Turn::Wait => None,
        }
    }
}

/// The starts' one rule. Unpaced, every bake starts at once. Paced, a
/// frame starts bakes while START_BUDGET lasts, one at least; a bake at its
/// draw starts only when none is held (the oldest first), at once when HELD
/// are; the oldest held starts when the frame has room, or once WAIT_MAX old.
fn turn(ask: Ask, pace: Pace) -> Turn {
    let Pace::Budget(starts) = pace else { return Turn::AtOnce };
    let room = starts.count == 0 || starts.spent < START_BUDGET;
    match ask {
        Ask::Draw { held } if held >= HELD => Turn::AtOnce,
        Ask::Draw { held: 0 } if room => Turn::Paced,
        Ask::Draw { .. } => Turn::Wait,
        Ask::Held { .. } if room => Turn::Paced,
        Ask::Held { waited } if waited >= WAIT_MAX => Turn::AtOnce,
        Ask::Held { .. } => Turn::Wait,
    }
}

/// A Flush a bake's start makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlushAt {
    /// on_textures_loaded's before its draw, render_bake's after it.
    Draw,
    /// make_mips' and compress_mip's, one a level.
    Level,
}

/// Whose compress a level's Flush is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Compress {
    /// Patch 121's: nothing waits for a level.
    Ours,
    /// The stock one's, which reads each level back waiting.
    Stock,
}

/// Whether a Flush of a bake's start is made: in patch 121's compress no
/// level's is (its copies go with the last one's or the dispatch's), and a
/// start in the frame's budget leaves its draw's to its dispatch's end.
/// SKHID_BAKE_LOG=unpaced makes every one, as before.
fn flushed(at: FlushAt, submit: Option<Submit>, compress: Compress, log: Log) -> bool {
    match at {
        FlushAt::Level => compress == Compress::Stock || log == Log::Unpaced,
        FlushAt::Draw => submit != Some(Submit::AtDispatchEnd),
    }
}

/// Bakes in the order they came, at most HELD: the frame thread's bakes
/// held for their turn.
struct Queue<T> {
    slots: [Option<T>; HELD],
    /// The oldest's slot; the others follow it, `len` in all.
    head: usize,
    len: usize,
}

impl<T> Queue<T> {
    const fn new() -> Queue<T> {
        Queue { slots: [const { None }; HELD], head: 0, len: 0 }
    }

    fn len(&self) -> usize {
        self.len
    }

    fn oldest(&self) -> Option<&T> {
        self.slots[self.head].as_ref()
    }

    /// The oldest, out.
    fn pop(&mut self) -> Option<T> {
        let oldest = self.slots[self.head].take()?;
        self.head = (self.head + 1) % HELD;
        self.len -= 1;
        Some(oldest)
    }

    /// The place after the youngest; none when HELD are held.
    fn vacancy(&mut self) -> Option<Vacancy<'_, T>> {
        (self.len < HELD).then_some(Vacancy { queue: self })
    }
}

/// A free place at a queue's end, filled once.
struct Vacancy<'q, T> {
    queue: &'q mut Queue<T>,
}

impl<T> Vacancy<'_, T> {
    fn fill(self, value: T) {
        let q = self.queue;
        q.slots[(q.head + q.len) % HELD] = Some(value);
        q.len += 1;
    }
}

/// A bake held before its draw (its query unfinished, its references and
/// its draw's values out of its frame), and since when: a bake waiting for
/// its turn.
struct Waiting {
    since: Stamp,
    bake: Held,
}

/// A start under way on the frame thread: its draw went on at `since`, its
/// work submitted as `submit` says (until its issue's end).
#[derive(Clone, Copy, Debug)]
struct Drawing {
    since: Stamp,
    submit: Submit,
}

/// The frame thread's starts (their references are its): the bakes held,
/// the start under way, and the starts whose work waits for its
/// dispatch's end.
struct Starter {
    queue: Queue<Waiting>,
    drawing: Option<Drawing>,
    unsubmitted: u32,
}

impl Starter {
    const fn new() -> Starter {
        Starter { queue: Queue::new(), drawing: None, unsubmitted: 0 }
    }
}

/// What became of a bake at its draw.
enum Asked {
    /// It starts now: its draw goes on.
    Start,
    /// It is held: its frame leaves by `held`.
    Held,
}

/// SKHID_BAKE_LOG, as the game was started with it, read at the first frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Log {
    Unread,
    Off,
    /// A line for each frame with bake work.
    On,
    /// The lines, and every start at once with each of its Flushes.
    Unpaced,
}

/// Where a bake goes at its issue.
enum Admit {
    /// The free place it holds.
    Place(Hold),
    /// Every place taken: the oldest bake out, to complete first, and its
    /// place held for this one.
    AfterOldest(Hold, Issued),
    /// The stock bake.
    Stock(Why),
}

/// Why a bake takes the stock path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// game::exit started.
    Exiting,
    /// The GPU's places are another thread's (the immediate context is one
    /// thread's).
    Thread(ThreadId),
    /// Every place taken while a completion is under way (a bake asked for
    /// inside another's tail).
    Busy,
}

/// Who has bakes on the GPU.
enum OnGpu {
    Nobody,
    Me(usize),
    Thread(ThreadId),
}

/// What a dispatch's pass does.
enum Start {
    /// It looks at this thread's bakes so.
    Pass(Look),
    /// Nothing: no bake of this thread's on the GPU, or a completion under way.
    Nothing,
    /// The GPU's bakes are this thread's: only it completes them.
    Theirs(ThreadId),
}

/// The owner of the pending bakes: the GPU's places (one thread's while it
/// has any), the thread that ticks frames and its starts, the frame's
/// budgets, the completion under way, the mode. Every change of a place or
/// of a held bake is a method here.
struct Table {
    gpu: Option<ThreadBound<Places>>,
    /// The thread engine_world::tick last ran on (none before a frame).
    ticker: Option<ThreadId>,
    /// That thread's starts (made at its first frame).
    starter: Option<ThreadBound<Starter>>,
    frame: Option<Frame>,
    work: Work,
    mode: Mode,
    log: Log,
}

static TABLE: Lock<Table> = Lock::new(Table { gpu: None, ticker: None, starter: None, frame: None, work: Work::Idle,
                                              mode: Mode::Playing, log: Log::Unread });

impl Table {
    /// How bakes start on this thread now (`shown`: a match is shown): by
    /// the frame's budget while playing, on the thread that ticks frames,
    /// its frame begun by a tick FRAME ago at most; else at once.
    fn pace(&self, thread: &Thread, now: Stamp, shown: bool) -> Pace {
        let ticking = self.ticker == Some(ThreadId::current(thread));
        match self.frame {
            Some(frame) if shown && ticking && self.mode == Mode::Playing && self.log != Log::Unpaced
                && frame.began == Began::Tick && frame.started.ms_to(now, thread) < FRAME =>
            {
                Pace::Budget(frame.starts)
            }
            _ => Pace::AtOnce,
        }
    }

    fn starter(&mut self, thread: &Thread) -> Option<&mut Starter> {
        self.starter.as_mut().and_then(|bound| bound.get_mut(thread))
    }

    /// The bakes this thread holds.
    fn waiting(&self, thread: &Thread) -> usize {
        self.starter.as_ref().and_then(|bound| bound.get(thread)).map_or(0, |s| s.queue.len())
    }

    /// A bake at its draw on this thread: started now (its start under way
    /// on the frame thread), or held for its turn (`draw` moved out of its
    /// frame: its hook leaves by `held`). A bake the hold cannot read starts.
    fn ask(&mut self, thread: &Thread, now: Stamp, shown: bool, draw: Draw<'_>) -> Asked {
        let pace = self.pace(thread, now, shown);
        let Some(starter) = self.starter(thread) else { return Asked::Start };
        let turn = turn(Ask::Draw { held: starter.queue.len() }, pace);
        if turn == Turn::Wait
            && let Some(vacancy) = starter.queue.vacancy()
            && let Some(bake) = draw.hold()
        {
            vacancy.fill(Waiting { since: now, bake });
            self.frame(now, thread).held += 1;
            return Asked::Held;
        }
        let submit = turn.submit().unwrap_or(Submit::AfterLastCopy);
        starter.drawing = Some(Drawing { since: now, submit });
        Asked::Start
    }

    /// The oldest held bake, out, when its turn has come (its start under
    /// way from now).
    fn next_start(&mut self, thread: &Thread, now: Stamp, shown: bool) -> Option<Waiting> {
        let pace = self.pace(thread, now, shown);
        let starter = self.starter(thread)?;
        let waited = starter.queue.oldest()?.since.ms_to(now, thread);
        let submit = turn(Ask::Held { waited }, pace).submit()?;
        let waiting = starter.queue.pop()?;
        starter.drawing = Some(Drawing { since: now, submit });
        Some(waiting)
    }

    /// How this thread's start under way submits its work; none when no
    /// start of the frame thread's is under way.
    fn submit(&mut self, thread: &Thread) -> Option<Submit> {
        Some(self.starter(thread)?.drawing?.submit)
    }

    /// This thread's start issued now (`flushed`: by patch 121, its work
    /// submitted after its last copy): one start more in its frame, with
    /// its time; its work left for the dispatch's end counted.
    fn started(&mut self, thread: &Thread, now: Stamp, flushed: bool) {
        let Some(starter) = self.starter(thread) else { return };
        let Some(Drawing { since, submit }) = starter.drawing.take() else { return };
        starter.unsubmitted += u32::from(submit == Submit::AtDispatchEnd);
        let frame = self.frame(since, thread);
        frame.starts.count += 1;
        frame.starts.spent += since.ms_to(now, thread);
        frame.flushes += u32::from(flushed);
    }

    /// A Flush of a start at `at`: made or skipped ([`flushed`]); a made
    /// one of the frame thread's starts counted.
    fn flush(&mut self, thread: &Thread, at: FlushAt, compress: Compress) -> bool {
        let submit = self.submit(thread);
        let made = flushed(at, submit, compress, self.log);
        if made && submit.is_some() && let Some(frame) = self.frame.as_mut() {
            frame.flushes += 1;
        }
        made
    }

    /// Whether this thread's starts left work for the dispatch's end (its
    /// one Flush, counted, made by the caller now).
    fn take_unsubmitted(&mut self, thread: &Thread, now: Stamp) -> bool {
        let Some(starter) = self.starter(thread) else { return false };
        let any = starter.unsubmitted > 0;
        starter.unsubmitted = 0;
        if any {
            self.frame(now, thread).flushes += 1;
        }
        any
    }

    /// The one admission: where a bake of this thread goes now.
    fn admit(&mut self, thread: &Thread) -> Admit {
        if self.mode == Mode::Exiting {
            return Admit::Stock(Why::Exiting);
        }
        let bound = self.gpu.get_or_insert_with(|| ThreadBound::new(thread, Places::new()));
        let owner = bound.owner();
        let Some(places) = bound.get_mut(thread) else { return Admit::Stock(Why::Thread(owner)) };
        if let Some(hold) = places.hold_free() {
            return Admit::Place(hold);
        }
        match self.work {
            Work::Idle => match places.take_oldest() {
                Some((hold, oldest)) => {
                    self.work = Work::Completing;
                    Admit::AfterOldest(hold, oldest)
                }
                None => Admit::Stock(Why::Busy),
            },
            Work::Completing => Admit::Stock(Why::Busy),
        }
    }

    fn places(&mut self, thread: &Thread) -> Option<&mut Places> {
        self.gpu.as_mut().and_then(|bound| bound.get_mut(thread))
    }

    /// A held place filled; the bake given back (to let go out of the lock)
    /// when the place is not this thread's held one.
    fn fill(&mut self, thread: &Thread, hold: Hold, bake: Issued) -> Result<(), Issued> {
        match self.places(thread) {
            Some(places) => places.fill(hold, bake),
            None => Err(bake),
        }
    }

    /// A held place let go; with none in use, the GPU is no thread's.
    fn free(&mut self, thread: &Thread, hold: Hold) {
        let Some(places) = self.places(thread) else { return };
        places.free(hold);
        if places.empty() {
            self.gpu = None;
        }
    }

    /// A pass started on this thread: how it looks at its bakes. With
    /// game::exit started, every one ends. A thread that ticks frames comes
    /// back every frame, so its bakes wait for the frame's budget; any other
    /// (or any, before a frame is ticked) may not dispatch again for long,
    /// so its bakes end with its dispatch. Not started while a completion is
    /// under way or the thread has no bake on the GPU; the owner named when
    /// the GPU's bakes are another thread's.
    fn start_pass(&mut self, thread: &Thread) -> Start {
        let me = ThreadId::current(thread);
        let bakes = match &self.gpu {
            None => 0,
            Some(bound) => match bound.get(thread) {
                Some(places) => places.bakes(),
                None => return Start::Theirs(bound.owner()),
            },
        };
        if self.work != Work::Idle || bakes == 0 {
            return Start::Nothing;
        }
        self.work = Work::Completing;
        Start::Pass(match (self.mode, self.ticker) {
            (Mode::Exiting, _) => Look::Exit,
            (Mode::Playing, Some(ticker)) if ticker == me => Look::Pass,
            (Mode::Playing, _) => Look::Drain,
        })
    }

    /// The pass's next bake, the oldest, out of its place: while the frame's
    /// budget lasts (a pass that drains its thread's bakes, or the exit's: always).
    fn next(&mut self, thread: &Thread, now: Stamp, look: Look) -> Option<(Hold, Issued)> {
        let budget = look != Look::Pass || self.frame(now, thread).spent < BUDGET;
        if budget { self.places(thread)?.take_oldest() } else { None }
    }

    /// The time since `started` spent completing a bake, in its frame.
    fn spend(&mut self, thread: &Thread, started: Stamp) {
        let spent = started.elapsed(thread);
        let frame = self.frame(started, thread);
        frame.completed += 1;
        frame.spent += spent;
    }

    fn end_work(&mut self) {
        self.work = Work::Idle;
    }

    /// The frame's budget at `now`: this frame's, or a new one when none is
    /// or it began FRAME ago.
    fn frame(&mut self, now: Stamp, thread: &Thread) -> &mut Frame {
        let frame = self.frame.filter(|frame| frame.started.ms_to(now, thread) < FRAME);
        self.frame.insert(frame.unwrap_or(Frame::new(now, Began::Dispatch)))
    }

    /// game::exit: who has bakes on the GPU now.
    fn exit(&mut self, thread: &Thread) -> OnGpu {
        self.mode = Mode::Exiting;
        match &self.gpu {
            None => OnGpu::Nobody,
            Some(bound) => match bound.get(thread) {
                Some(places) => OnGpu::Me(places.bakes()),
                None => OnGpu::Thread(bound.owner()),
            },
        }
    }
}

/// A place this hook holds ([`Slot::Held`]): filled with a bake, or freed
/// when dropped. Never dropped inside the table's lock (it takes it).
struct Ticket<'t> {
    thread: &'t Thread,
    hold: Hold,
}

impl Ticket<'_> {
    fn fill(self, bake: Issued) {
        let (thread, hold) = (self.thread, self.hold);
        core::mem::forget(self);
        let refused = TABLE.with(thread, |t| t.fill(thread, hold, bake));
        // let go out of the lock (never: the place is this hook's)
        drop(refused);
    }
}

impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        let (thread, hold) = (self.thread, self.hold);
        TABLE.with(thread, |t| t.free(thread, hold));
    }
}

// ---- the transition ---------------------------------------------------------------

/// Why a bake on the GPU is looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// A dispatch's pass on the thread that ticks frames, while the frame's
    /// budget lasts: what it leaves comes back the next frame.
    Pass,
    /// A dispatch's pass on a thread that ticks no frames (or before a
    /// frame): it may not dispatch again for long, so every bake ends now.
    Drain,
    /// The pass after game::exit: every bake ends.
    Exit,
    /// Its place is wanted by a new bake: it ends now.
    Place,
}

/// What is seen of a bake on the GPU.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seen {
    /// Its last staging maps without waiting: the GPU has done it.
    Done,
    /// The GPU has not, after `waited`.
    Busy { waited: Ms },
}

/// What a bake on the GPU does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Stays (and the ones younger with it: the GPU runs them in order).
    Wait,
    /// Read back and completed.
    Complete,
    /// Read back waiting for the GPU (late: logged), then completed.
    CompleteLate,
    /// Read back waiting for the GPU (draining a thread that ticks no
    /// frames, at the exit, or for its place), then
    /// completed.
    CompleteWaiting,
}

/// A bake on the GPU: the one transition.
fn step(look: Look, seen: Seen) -> Step {
    match (look, seen) {
        (_, Seen::Done) => Step::Complete,
        (Look::Pass, Seen::Busy { waited }) if waited >= LATE => Step::CompleteLate,
        (Look::Pass, Seen::Busy { .. }) => Step::Wait,
        (Look::Drain | Look::Exit | Look::Place, Seen::Busy { .. }) => Step::CompleteWaiting,
    }
}

fn seen(thread: &Thread, bake: &Issued) -> Seen {
    match bake.progress() {
        Progress::Done => Seen::Done,
        Progress::Busy => Seen::Busy { waited: bake.since().elapsed(thread) },
    }
}

// ---- the log ---------------------------------------------------------------------

/// The bakes completed for their place (one line a second, the count between).
static FOR_PLACE: Limited = Limited::new("completed for their place");
/// The bakes that took the stock path while playing.
static STOCK: Limited = Limited::new("stock bakes");
/// The dispatches of a thread whose bakes are another's.
static THEIRS: Limited = Limited::new("such dispatches");
/// The passes that drained a thread that ticks no frames.
static DRAINED: Limited = Limited::new("such passes");
/// The bakes not saved while the saves not written yet hold their bound.
static UNSAVED: Limited = Limited::new("not saved");
/// The bakes whose issue (with its draw) took LONG_ISSUE or more.
static SLOW: Limited = Limited::new("slow issues");

/// A dispatch of a thread that ticks frames while the GPU's bakes are
/// another thread's (only that one completes them, at its own dispatches).
fn log_theirs(thread: &Thread, owner: ThreadId) {
    use Piece::{Hex, Text};
    let me = ThreadId::current(thread);
    if TABLE.with(thread, |t| t.ticker) == Some(me) {
        THEIRS.line(thread, &[Text("bake_async: the GPU's bakes are thread "), Hex(owner.id()),
                              Text("'s, not the frame thread "), Hex(me.id()),
                              Text("'s: they complete at that thread's dispatches")]);
    }
}

/// A pass of a thread that ticks no frames: its bakes completed before its
/// dispatch ends, `waited` of them read back waiting for the GPU.
fn log_drained(thread: &Thread, drained: u32, waited: u32) {
    use Piece::{Dec, Hex, Text};
    let me = ThreadId::current(thread).id();
    let ticker = TABLE.with(thread, |t| t.ticker).map_or(0, ThreadId::id);
    DRAINED.line(thread, &[Text("bake_async: thread "), Hex(me), Text(" ticks no frames (the frame thread "),
                           Hex(ticker), Text("): its "), Dec(drained), Text(" bakes completed at its dispatch's end, "),
                           Dec(waited), Text(" read back waiting")]);
}


/// What a completion that did not end well says.
fn log_completion(thread: &Thread, completion: &Completion) {
    use Piece::{Dec, Text};
    let name = completion.name.as_str();
    let head: &[Piece] = &[Text("bake_async: "), Text(name)];
    let size = completion.size.bytes();
    match completion.outcome {
        Outcome::Saved => {}
        Outcome::Unsaved => parts(&[head, &[Text(": no memory for its save; used, not saved")]]),
        Outcome::SavesFull(pending) => UNSAVED.parts(thread, &[head, &[
            Text(": used, not saved: "), Dec(pending.saves), Text(" saves not written yet hold "),
            Dec(pending.bytes >> 20), Text(" MB of MT")]]),
        Outcome::NoSave => parts(&[head, &[Text(": its tail did not reach the save")]]),
        Outcome::Failed(ReadError::NoMemory) => {
            parts(&[head, &[Text(": no MT memory for its DDS of "), Dec(size), Text("; failed")]])
        }
        Outcome::Failed(ReadError::Lost) => parts(&[head, &[
            Text(": its levels could not be read back (the device?); failed, size "), Dec(size)]]),
    }
}

/// What a compressor's failure says.
fn log_failed(failed: &IssueFailed) {
    use Piece::{Dec, Text};
    let head: &[Piece] = &[Text("bake_async: "), Text(failed.job.name())];
    let tail: &[Piece] = &[Text("; failed")];
    match failed.error {
        CompressError::NoDevice => parts(&[head, &[Text(": no render device")], tail]),
        CompressError::Levels(n) => parts(&[head, &[Text(": the compressor gives "), Dec(n), Text(" levels")], tail]),
        CompressError::Size { data, size } => parts(&[head, &[
            Text(": its levels' "), Dec(data), Text(" bytes do not fit its DDS of "), Dec(size.bytes())], tail]),
        CompressError::Busy => parts(&[head, &[Text(": another compress is being captured")], tail]),
        CompressError::Level0 => parts(&[head, &[Text(": no texture for its level 0 (the GPU's memory?)")], tail]),
        CompressError::Capture(CaptureError::Site) => {
            parts(&[head, &[Text(": a level's staging or cursor missing")], tail])
        }
        CompressError::Capture(CaptureError::TooMany) => {
            parts(&[head, &[Text(": more levels than a texture has")], tail])
        }
        CompressError::Capture(CaptureError::Fit { offset, size }) => parts(&[head, &[
            Text(": a level at "), Dec(offset.bytes()), Text(" not inside its DDS of "), Dec(size.bytes())], tail]),
        CompressError::End { end, size } => parts(&[head, &[
            Text(": the levels end at "), Dec(end.bytes()), Text(", past its DDS of "), Dec(size.bytes())], tail]),
    }
}

/// A bake whose issue took LONG_ISSUE or more: the cook line's "bake" is its
/// issue's ms and its draw's (2026-11-09: 1-65 s in a match load, not
/// explained by the code).
fn log_slow(thread: &Thread, issued: &Issued) {
    use Piece::{Dec, Text};
    let (issue, draw) = issued.issue_ms();
    if issue + draw >= LONG_ISSUE {
        SLOW.line(thread, &[Text("bake_async: "), Text(issued.name()), Text(": issued in "), Dec(issue.whole()),
                            Text(" ms after a draw of "), Dec(draw.whole()), Text(" ms")]);
    }
}

/// A bake on the stock path while playing, and why.
fn log_stock(thread: &Thread, why: Why) {
    use Piece::{Hex, Text};
    let me = ThreadId::current(thread).id();
    match why {
        Why::Exiting => {}
        Why::Thread(owner) => STOCK.line(thread, &[Text("bake_async: a bake of thread "), Hex(me),
                                                   Text(" while the GPU has thread "), Hex(owner.id()),
                                                   Text("'s: the stock bake")]),
        Why::Busy => STOCK.line(thread, &[Text("bake_async: a bake inside another's tail, every place in use: the stock \
                                                bake")]),
    }
}

// ---- the hooks -------------------------------------------------------------------------

/// A bake completed on this thread, logged when it did not end well;
/// given back, untouched, while another completion is under way.
fn complete(thread: &Thread, bake: Issued) -> Result<(), Issued> {
    let completion = bake.complete(thread)?;
    log_completion(thread, &completion);
    Ok(())
}

/// The oldest bake completed for its place (every place taken), waiting
/// when the GPU has not done it; given back when it cannot be now.
fn complete_for_place(thread: &Thread, oldest: Issued) -> Result<(), Issued> {
    let started = Stamp::now(thread);
    let step = step(Look::Place, seen(thread, &oldest));
    let completed = complete(thread, oldest);
    TABLE.with(thread, |t| {
        t.spend(thread, started);
        t.end_work();
    });
    completed?;
    use Piece::{Dec, Text};
    let how = if step == Step::CompleteWaiting { "read back waiting" } else { "the GPU had done it" };
    FOR_PLACE.line(thread, &[Text("bake_async: the GPU's "), Dec(IN_FLIGHT as u32),
                             Text(" places taken: the oldest completed for a new bake ("), Text(how), Text(", ms "),
                             Dec(started.elapsed(thread).whole()), Text(")")]);
    Ok(())
}

/// `bake.issue`: the bake handed to the GPU (process_compression left by its
/// epilogue, its query not finished), in a free place or in the oldest's,
/// completed first; failed when its compressor does not fit its DDS or its
/// level 0 finds no GPU memory. The stock bake when the game exits, the
/// GPU has another thread's bakes, or the bake is not one this can read.
/// Its work submitted as its start's turn said (none followed: after its
/// last copy); the frame thread's start counted.
pub fn on_issue(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnIssueExit> {
    let ctx: &Context<'_> = ctx;
    let thread = ctx.thread();
    let submit = TABLE.with(thread, |t| t.submit(thread)).unwrap_or(Submit::AfterLastCopy);
    let (flow, issued) = issue(ctx, thread, submit);
    let flushed = issued && submit == Submit::AfterLastCopy;
    let now = Stamp::now(thread);
    TABLE.with(thread, |t| t.started(thread, now, flushed));
    flow
}

/// [`on_issue`]'s bake handed to the GPU; whether patch 121 issued it.
fn issue(ctx: &Context<'_>, thread: &Thread, submit: Submit) -> (Flow<BakeAsyncOnIssueExit>, bool) {
    let Some(issue) = bake_gpu::Issue::at(ctx) else { return (Flow::Continue, false) };
    let ticket = match TABLE.with(thread, |t| t.admit(thread)) {
        Admit::Place(hold) => Ticket { thread, hold },
        Admit::AfterOldest(hold, oldest) => {
            let ticket = Ticket { thread, hold };
            if let Err(oldest) = complete_for_place(thread, oldest) {
                ticket.fill(oldest);
                log_stock(thread, Why::Busy);
                return (Flow::Continue, false);
            }
            ticket
        }
        Admit::Stock(why) => {
            log_stock(thread, why);
            return (Flow::Continue, false);
        }
    };
    let Some(bake) = issue.take() else {
        line(&[Piece::Text("bake_async: a bake whose frame this does not read; the stock bake")]);
        return (Flow::Continue, false);
    };
    let issued = match bake.issue(submit) {
        Ok(issued) => {
            log_slow(thread, &issued);
            ticket.fill(issued);
            true
        }
        Err(failed) => {
            drop(ticket);
            log_failed(&failed);
            failed.job.fail();
            false
        }
    };
    (Flow::Exit(BakeAsyncOnIssueExit::Issued), issued)
}

/// `bake.resume`: a bake's tail, frames later.
pub fn on_resume(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnResumeExit> {
    if bake_gpu::resume(ctx) { Flow::Exit(BakeAsyncOnResumeExit::Tail) } else { Flow::Continue }
}

/// `bake.save`: the tail's save takes the bake's DDS.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnSaveExit> {
    if bake_gpu::save(ctx) { Flow::Exit(BakeAsyncOnSaveExit::Made) } else { Flow::Continue }
}

/// `save.freed`: a save descriptor destroyed; a bake's DDS it owned is no
/// longer a save not written yet.
pub fn on_save_freed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    bake_gpu::freed(ctx);
    Flow::Continue
}

/// `bake.free`: the tail does not free that DDS to the render allocator.
pub fn on_free(ctx: &mut Context<'_>) -> Flow<NoExit> {
    bake_gpu::free(ctx);
    Flow::Continue
}

/// `compress_mip.readback`: a level's staging kept, not mapped.
pub fn on_readback(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnReadbackExit> {
    if bake_gpu::readback(ctx) { Flow::Exit(BakeAsyncOnReadbackExit::Kept) } else { Flow::Continue }
}

/// Whether the Flush of a bake's start at `at` is made ([`flushed`]).
fn made(ctx: &Context<'_>, at: FlushAt) -> bool {
    let thread = ctx.thread();
    let compress = if bake_gpu::compressing(ctx) { Compress::Ours } else { Compress::Stock };
    TABLE.with(thread, |t| t.flush(thread, at, compress))
}

/// `bake.draw_flush`: on_textures_loaded's Flush before its draw.
pub fn on_draw_flush(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnDrawFlushExit> {
    if made(ctx, FlushAt::Draw) { Flow::Continue } else { Flow::Exit(BakeAsyncOnDrawFlushExit::Skip) }
}

/// `render_bake.flush`: render_bake's Flush after its draws.
pub fn on_render_flush(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnRenderFlushExit> {
    if made(ctx, FlushAt::Draw) { Flow::Continue } else { Flow::Exit(BakeAsyncOnRenderFlushExit::Skip) }
}

/// `make_mips.flush`: make_mips' Flush of a level.
pub fn on_mips_flush(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnMipsFlushExit> {
    if made(ctx, FlushAt::Level) { Flow::Continue } else { Flow::Exit(BakeAsyncOnMipsFlushExit::Skip) }
}

/// `compress_mip.flush`: compress_mip's Flush before a level's copy.
pub fn on_level_flush(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnLevelFlushExit> {
    if made(ctx, FlushAt::Level) { Flow::Continue } else { Flow::Exit(BakeAsyncOnLevelFlushExit::Skip) }
}

/// The bakes held while playing (one line a second, the count between).
static HOLDS: Limited = Limited::new("held");

/// `bake.draw`: on_textures_loaded before its draw. A held bake's start
/// goes on to its draw; any other bake starts now or is held for a later
/// frame ([`turn`]), its frame left by `held` (the query not finished).
pub fn on_draw(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnDrawExit> {
    let ctx: &Context<'_> = ctx;
    let thread = ctx.thread();
    if bake_hold::redrawing(thread) {
        return Flow::Continue;
    }
    let Some(draw) = Draw::at(ctx) else { return Flow::Continue };
    let now = Stamp::now(thread);
    let shown = match_shown(thread);
    match TABLE.with(thread, |t| t.ask(thread, now, shown, draw)) {
        Asked::Start => Flow::Continue,
        Asked::Held => {
            use Piece::{Dec, Text};
            let waiting = TABLE.with(thread, |t| t.waiting(thread)) as u32;
            HOLDS.line(thread, &[Text("bake_async: a bake held for its turn, "), Dec(waiting),
                                 Text(" waiting (a frame starts them while "), Dec(START_BUDGET.micros()),
                                 Text(" us last)")]);
            Flow::Exit(BakeAsyncOnDrawExit::Held)
        }
    }
}

/// `bake.redraw`: on_textures_loaded's prologue done; for a held bake's
/// start, its copy and values back in the frame, then its draw.
pub fn on_redraw(ctx: &mut Context<'_>) -> Flow<BakeAsyncOnRedrawExit> {
    if bake_hold::redraw(ctx) { Flow::Exit(BakeAsyncOnRedrawExit::Draw) } else { Flow::Continue }
}

/// The held bakes whose turn has come started, oldest first ([`turn`]).
fn start_waiting(thread: &Thread) {
    loop {
        let now = Stamp::now(thread);
        let shown = match_shown(thread);
        let Some(Waiting { bake, .. }) = TABLE.with(thread, |t| t.next_start(thread, now, shown)) else { break };
        bake.start(thread);
    }
}

/// The work of this thread's starts in the frame's budget submitted: one
/// Flush for them.
fn submit(thread: &Thread) {
    let now = Stamp::now(thread);
    if TABLE.with(thread, |t| t.take_unsubmitted(thread, now)) {
        bake_gpu::flush(thread);
    }
}

/// One pass of this thread's bakes, oldest first: each the GPU has done
/// completed while the frame's budget lasts, a busy one ending the pass
/// unless it is late; on a thread that ticks no frames, or at the exit,
/// every one, waiting.
fn pass(thread: &Thread) {
    let look = match TABLE.with(thread, |t| t.start_pass(thread)) {
        Start::Pass(look) => look,
        Start::Nothing => return,
        Start::Theirs(owner) => return log_theirs(thread, owner),
    };
    let (mut drained, mut waited) = (0u32, 0u32);
    loop {
        let now = Stamp::now(thread);
        let Some((hold, bake)) = TABLE.with(thread, |t| t.next(thread, now, look)) else { break };
        let ticket = Ticket { thread, hold };
        let step = step(look, seen(thread, &bake));
        match step {
            Step::Wait => {
                ticket.fill(bake);
                break;
            }
            Step::CompleteLate => {
                parts(&[&[Piece::Text("bake_async: "), Piece::Text(bake.name()),
                          Piece::Text(": the GPU had it 1 s; read back waiting, ms "),
                          Piece::Dec(bake.since().elapsed(thread).whole())]]);
            }
            Step::Complete | Step::CompleteWaiting => {}
        }
        if let Err(bake) = complete(thread, bake) {
            ticket.fill(bake);
            break;
        }
        drop(ticket);
        TABLE.with(thread, |t| t.spend(thread, now));
        drained += 1;
        waited += u32::from(step == Step::CompleteWaiting);
    }
    TABLE.with(thread, Table::end_work);
    if look == Look::Drain && drained > 0 {
        log_drained(thread, drained, waited);
    }
}

/// `resources.dispatched`: each dispatch, a pass for the thread's bakes on
/// the GPU, the held bakes whose turn has come started, and the work of
/// the starts in the frame's budget submitted.
pub fn on_dispatched(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    pass(thread);
    start_waiting(thread);
    submit(thread);
    Flow::Continue
}

/// `engine.tick`: engine_world::tick, a new frame and its budgets, and the
/// thread that ticks frames (its bakes wait for the next frames' budgets,
/// its starts are paced); with SKHID_BAKE_LOG, the frame that ended.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let now = Stamp::now(thread);
    let me = ThreadId::current(thread);
    if TABLE.with(thread, |t| t.log) == Log::Unread {
        let log = read_log(thread);
        TABLE.with(thread, |t| t.log = log);
    }
    let (ended, log, waiting) = TABLE.with(thread, |t| {
        let ended = t.frame.replace(Frame::new(now, Began::Tick));
        t.ticker = Some(me);
        t.starter.get_or_insert_with(|| ThreadBound::new(thread, Starter::new()));
        (ended, t.log, t.waiting(thread))
    });
    if matches!(log, Log::On | Log::Unpaced) && let Some(ended) = ended.filter(Frame::worked) {
        log_frame(thread, &ended, now, waiting);
    }
    Flow::Continue
}

/// SKHID_BAKE_LOG: `on` or `1`, `unpaced`; anything else off.
fn read_log(thread: &Thread) -> Log {
    let mut room = [0u8; 12];
    let len = get_environment(thread, c"SKHID_BAKE_LOG", &mut room);
    let value = room.get(..len).unwrap_or(&[]);
    let log = if value.eq_ignore_ascii_case(b"on") || value == b"1" {
        Log::On
    } else if value.eq_ignore_ascii_case(b"unpaced") {
        Log::Unpaced
    } else {
        Log::Off
    };
    match log {
        Log::On => line(&[Piece::Text("bake_async: SKHID_BAKE_LOG on: a line a frame with bake work")]),
        Log::Unpaced => line(&[Piece::Text("bake_async: SKHID_BAKE_LOG unpaced: a line a frame with bake work; every \
                                            bake started at once, with each of its Flushes")]),
        Log::Off | Log::Unread => {}
    }
    log
}

/// A frame's bake work (SKHID_BAKE_LOG): its length, the bakes it started
/// and their ms (draw and issue), the Flushes they made, the bakes it
/// completed and their ms, the bakes it held and those waiting at its end.
fn log_frame(thread: &Thread, frame: &Frame, now: Stamp, waiting: usize) {
    use Piece::{Dec, Text};
    line(&[Text("bake frame: us "), Dec(frame.started.ms_to(now, thread).micros()), Text(", starts "),
           Dec(frame.starts.count), Text(" us "), Dec(frame.starts.spent.micros()), Text(", flushes "),
           Dec(frame.flushes), Text(", completions "), Dec(frame.completed), Text(" us "), Dec(frame.spent.micros()),
           Text(", held "), Dec(frame.held), Text(", waiting "), Dec(waiting as u32)]);
}

/// `game.exit_start`: game::exit, every held bake started and every bake on
/// the GPU completed (waiting), here when they are this thread's, else at
/// their thread's next pass; new bakes the stock path.
pub fn on_exit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    use Piece::{Dec, Hex, Text};
    let thread = ctx.thread();
    match TABLE.with(thread, |t| t.exit(thread)) {
        OnGpu::Nobody | OnGpu::Me(0) => {}
        OnGpu::Me(n) => line(&[Text("bake_async: the game exits: bakes on the GPU "), Dec(n as u32)]),
        OnGpu::Thread(owner) => {
            line(&[Text("bake_async: the game exits: the GPU has the bakes of thread "), Hex(owner.id()),
                   Text(", completed at its next pass")])
        }
    }
    start_waiting(thread);
    submit(thread);
    pass(thread);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bake_on_the_gpu_ends_when_done_late_at_exit_or_for_its_place() {
        let busy = |ms| Seen::Busy { waited: Ms::new(ms) };
        for look in [Look::Pass, Look::Drain, Look::Exit, Look::Place] {
            assert_eq!(step(look, Seen::Done), Step::Complete);
        }
        assert_eq!(step(Look::Pass, busy(16.0)), Step::Wait);
        assert_eq!(step(Look::Pass, busy(999.9)), Step::Wait);
        assert_eq!(step(Look::Pass, busy(1000.0)), Step::CompleteLate);
        assert_eq!(step(Look::Drain, busy(0.0)), Step::CompleteWaiting);
        assert_eq!(step(Look::Exit, busy(0.0)), Step::CompleteWaiting);
        assert_eq!(step(Look::Place, busy(0.0)), Step::CompleteWaiting);
    }

    fn budget(count: u32, ms: f32) -> Pace {
        Pace::Budget(Starts { count, spent: Ms::new(ms) })
    }

    #[test]
    fn a_frame_starts_bakes_while_its_budget_lasts_one_at_least() {
        let draw = Ask::Draw { held: 0 };
        assert_eq!(turn(draw, budget(0, 0.0)), Turn::Paced);
        assert_eq!(turn(draw, budget(1, 1.9)), Turn::Paced);
        assert_eq!(turn(draw, budget(2, 2.0)), Turn::Wait, "the budget spent");
        assert_eq!(turn(draw, budget(0, 9.0)), Turn::Paced, "a frame's first start, whatever it cost");
        let held = Ask::Held { waited: Ms::new(16.0) };
        assert_eq!(turn(held, budget(0, 0.0)), Turn::Paced);
        assert_eq!(turn(held, budget(3, 2.5)), Turn::Wait);
    }

    #[test]
    fn a_bake_at_its_draw_never_goes_before_one_held() {
        assert_eq!(turn(Ask::Draw { held: 1 }, budget(0, 0.0)), Turn::Wait);
        assert_eq!(turn(Ask::Draw { held: HELD - 1 }, budget(5, 4.0)), Turn::Wait);
        assert_eq!(turn(Ask::Draw { held: HELD }, budget(5, 4.0)), Turn::AtOnce, "the queue full: at once");
    }

    #[test]
    fn a_held_bake_starts_past_the_budget_once_waited_its_most() {
        assert_eq!(turn(Ask::Held { waited: Ms::new(2999.0) }, budget(4, 3.0)), Turn::Wait);
        assert_eq!(turn(Ask::Held { waited: WAIT_MAX }, budget(4, 3.0)), Turn::AtOnce);
        assert_eq!(turn(Ask::Held { waited: WAIT_MAX }, budget(1, 1.0)), Turn::Paced, "in the budget still paced");
    }

    #[test]
    fn unpaced_every_bake_starts_at_once() {
        for ask in [Ask::Draw { held: 0 }, Ask::Draw { held: 7 }, Ask::Draw { held: HELD },
                    Ask::Held { waited: Ms::new(0.0) }] {
            assert_eq!(turn(ask, Pace::AtOnce), Turn::AtOnce);
        }
        assert_eq!(Turn::AtOnce.submit(), Some(Submit::AfterLastCopy));
        assert_eq!(Turn::Paced.submit(), Some(Submit::AtDispatchEnd));
        assert_eq!(Turn::Wait.submit(), None);
    }

    #[test]
    fn a_start_in_the_budget_leaves_its_flushes_to_the_dispatch_and_ours_flushes_no_level() {
        let paced = Some(Submit::AtDispatchEnd);
        let at_once = Some(Submit::AfterLastCopy);
        assert!(!flushed(FlushAt::Draw, paced, Compress::Stock, Log::Off));
        assert!(flushed(FlushAt::Draw, at_once, Compress::Stock, Log::Off));
        assert!(flushed(FlushAt::Draw, None, Compress::Stock, Log::On), "a start not followed: as before");
        for submit in [paced, at_once, None] {
            assert!(!flushed(FlushAt::Level, submit, Compress::Ours, Log::On));
            assert!(flushed(FlushAt::Level, submit, Compress::Stock, Log::Off), "the stock compress waits on them");
            assert!(flushed(FlushAt::Level, submit, Compress::Ours, Log::Unpaced), "unpaced: as before");
        }
    }

    #[test]
    fn the_queue_keeps_the_order_bakes_came_in_and_holds_at_most_held() {
        let mut queue = Queue::new();
        assert!(queue.oldest().is_none() && queue.pop().is_none());
        for round in 0..3u32 {
            for i in 0..HELD as u32 {
                queue.vacancy().expect("room").fill(round * 1000 + i);
            }
            assert!(queue.vacancy().is_none(), "HELD held");
            for i in 0..HELD as u32 / 2 {
                assert_eq!(queue.pop(), Some(round * 1000 + i));
            }
            for i in 0..HELD as u32 / 2 {
                queue.vacancy().expect("room").fill(round * 1000 + 500 + i);
            }
            let order: Vec<u32> = core::iter::from_fn(|| queue.pop()).collect();
            let want: Vec<u32> = (HELD as u32 / 2..HELD as u32).chain(500..500 + HELD as u32 / 2)
                .map(|i| round * 1000 + i).collect();
            assert_eq!(order, want, "oldest first, across the ring's end");
            assert_eq!(queue.len(), 0);
        }
    }

    /// The hooks' use of the rule, frame by frame: `burst` bakes' textures
    /// loaded in frame 0's callbacks, each start `cost` ms, frames
    /// `frame_ms` apart, a match `shown` until `shown_until`; each frame's
    /// pass starts held bakes as their turns say. The frame each bake
    /// started in, by bake.
    fn spread(burst: u32, cost: f32, frame_ms: f32, shown_until: usize) -> Vec<(u32, usize, Turn)> {
        let mut queue: Queue<(u32, f32)> = Queue::new();
        let mut started = Vec::new();
        for frame in 0..10_000 {
            let now = frame as f32 * frame_ms;
            let mut starts = Starts::default();
            let pace = |starts: Starts| if frame < shown_until { Pace::Budget(starts) } else { Pace::AtOnce };
            let mut start = |id, turn, starts: &mut Starts| {
                started.push((id, frame, turn));
                starts.count += 1;
                starts.spent += Ms::new(cost);
            };
            if frame == 0 {
                for id in 0..burst {
                    match turn(Ask::Draw { held: queue.len() }, pace(starts)) {
                        Turn::Wait => queue.vacancy().expect("Wait only with room").fill((id, now)),
                        turn => start(id, turn, &mut starts),
                    }
                }
            }
            while let Some(&(_, since)) = queue.oldest() {
                let turn = turn(Ask::Held { waited: Ms::new(now - since) }, pace(starts));
                if turn == Turn::Wait {
                    break;
                }
                let (id, _) = queue.pop().expect("the oldest");
                start(id, turn, &mut starts);
            }
            if started.len() == burst as usize {
                break;
            }
        }
        started
    }

    #[test]
    fn a_burst_is_spread_over_frames_in_its_order_each_bake_started_once() {
        let started = spread(20, 1.0, 16.0, usize::MAX);
        let ids: Vec<u32> = started.iter().map(|&(id, ..)| id).collect();
        assert_eq!(ids, (0..20).collect::<Vec<_>>(), "in order, each once");
        for frame in 0..10 {
            let n = started.iter().filter(|&&(_, f, _)| f == frame).count();
            assert_eq!(n, 2, "2 ms a frame: two 1 ms starts in frame {frame}");
        }
        assert!(started.iter().all(|&(.., turn)| turn == Turn::Paced));
    }

    #[test]
    fn a_burst_too_slow_for_its_frames_starts_at_once_past_wait_max() {
        let started = spread(64, 1.5, 500.0, usize::MAX);
        let ids: Vec<u32> = started.iter().map(|&(id, ..)| id).collect();
        assert_eq!(ids, (0..64).collect::<Vec<_>>(), "in order, each once");
        let last = WAIT_MAX.micros() as usize / 500_000;
        assert!(started.iter().all(|&(_, frame, _)| frame <= last), "none later than WAIT_MAX");
        assert!(started.iter().filter(|&&(_, frame, _)| frame < last).all(|&(.., turn)| turn == Turn::Paced));
        assert_eq!(started.iter().filter(|&&(.., turn)| turn == Turn::AtOnce).count(), 64 - 2 * (last + 1),
                   "frame {last}'s two in its budget, the rest at once");
    }

    #[test]
    fn the_held_bakes_start_at_once_when_the_match_is_no_longer_shown() {
        let started = spread(30, 1.0, 16.0, 3);
        assert_eq!(started.len(), 30);
        assert!(started.iter().all(|&(_, frame, _)| frame <= 3));
        assert_eq!(started.iter().filter(|&&(_, frame, turn)| frame == 3 && turn == Turn::AtOnce).count(), 24);
        let unpaced = spread(30, 1.0, 16.0, 0);
        assert!(unpaced.iter().all(|&(_, frame, turn)| frame == 0 && turn == Turn::AtOnce),
                "the lobby, a match's load: all at once, as before");
    }

    #[test]
    fn a_burst_past_held_starts_the_rest_at_once() {
        let started = spread(HELD as u32 + 10, 1.0, 16.0, usize::MAX);
        let first: Vec<(u32, Turn)> = started.iter().filter(|&&(_, f, _)| f == 0).map(|&(id, _, t)| (id, t)).collect();
        let mut want = vec![(0, Turn::Paced), (1, Turn::Paced)];
        want.extend((HELD as u32 + 2..HELD as u32 + 10).map(|id| (id, Turn::AtOnce)));
        assert_eq!(first, want, "two in the budget, HELD held, the ones past them at once");
        assert_eq!(started.len(), HELD + 10);
    }
}
