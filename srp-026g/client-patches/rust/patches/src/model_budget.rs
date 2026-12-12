//! Patch 356: a frame makes render models for at most BUDGET (the join
//! freeze, #3598).
//!
//! A model's last step, render_model_cook::finish_model_creation (0x125060),
//! makes its surfaces and puts their geometry in the render's pools (99 % of
//! its time, patch 277's section); it is the callback of the model's material
//! effects query, and the resources manager runs every such callback that is
//! ready in one dispatch of the thread that asked: the render thread's, once
//! a frame (engine_world::tick's, 0x13CE0). A player who joins brings his
//! kit's models, ready together, made in one frame.
//!
//! Here (vostok::query_dispatch holds and ends the queries):
//! - `on_ready`, the dispatch's walk at a finished query: one of
//!   finish_model_creation on the thread that ticks frames is taken off the
//!   walk into the queue (QUEUE_ROOM; a full queue leaves it to the walk).
//! - `on_ended`, after the walk: the queue's oldest are ended, as the walk
//!   would have ended them. In the frame's dispatch (its first on the ticking
//!   thread after engine_world::tick) while BUDGET lasts, at least one;
//!   in any other dispatch of that thread (a wait loop's: query_resources_
//!   and_wait, a match's load, no frame drawn) or a finalizing one, all.
//! - `on_frame`, engine_world::tick: a new frame.
//!
//! A query held is a query that finished later, as a slower load would:
//! the queries_result and the results it references live until its end, the
//! model's own query (the parent) is unfinished until then, and the game
//! already waits for it. Other threads' queries and every other callback are
//! the game's. Drawing only: nothing a match computes changes.
//!
//! `SKHID_MODEL_LOG` (read once): `on` logs each dispatch that made models
//! (how many, the time, the largest, how many still wait); `stock` logs the
//! same and makes every one in the dispatch it was ready in, as the game.

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicBool, Ordering};

use crate::vostok::clock;
use crate::vostok::log::{line, Piece};
use crate::vostok::query_dispatch::{hold_model_creation, Dispatch, HeldQuery};
use crate::vostok::renderer::get_environment;
use crate::vostok::{Context, Flow, Lock, ModelBudgetOnReadyExit, NoExit, Thread, ThreadBound, ThreadId};

/// A frame's time for making models (a model is 0.3 to 30 ms, 1.5 ms on
/// average in a match's load); the frame makes at least one.
const BUDGET_US: u64 = 2000;
/// Models waiting at most; one more is made by the walk at once.
const QUEUE_ROOM: usize = 512;
/// Microseconds a second.
const MICROS: u64 = 1000 * 1000;

/// The ticking thread's frame, as its dispatches see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    /// No engine_world::tick yet: nothing is held.
    Unticked,
    /// engine_world::tick ran on `ticker`; its dispatch has not ended its walk.
    Ticked { ticker: ThreadId },
    /// The frame's dispatch is over: until the next tick, a dispatch of the
    /// ticker is a wait loop's.
    Dispatched { ticker: ThreadId },
}

impl Frame {
    fn ticker(self) -> Option<ThreadId> {
        match self {
            Frame::Unticked => None,
            Frame::Ticked { ticker } | Frame::Dispatched { ticker } => Some(ticker),
        }
    }
}

/// What a walk's end does with the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drain {
    /// The frame's dispatch: while the budget lasts, at least one.
    Budget,
    /// Every one (a wait loop's dispatch, a finalizing one, `stock`).
    All,
}

/// SKHID_MODEL_LOG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Quiet,
    Logged,
    /// Logged, and nothing waits for a later frame.
    Stock,
}

/// The models waiting, oldest first: a ring of the ticking thread's.
struct Queue {
    slots: [Option<HeldQuery>; QUEUE_ROOM],
    first: usize,
    len: usize,
}

impl Queue {
    const fn new() -> Queue {
        Queue { slots: [const { None }; QUEUE_ROOM], first: 0, len: 0 }
    }

    fn push(&mut self, held: HeldQuery) -> Result<(), HeldQuery> {
        if self.len == QUEUE_ROOM {
            return Err(held);
        }
        self.slots[(self.first + self.len) % QUEUE_ROOM] = Some(held);
        self.len += 1;
        Ok(())
    }

    fn pop(&mut self) -> Option<HeldQuery> {
        let held = self.slots[self.first].take()?;
        self.first = (self.first + 1) % QUEUE_ROOM;
        self.len -= 1;
        Some(held)
    }

    /// Back at the front (one that could not be ended now).
    fn unpop(&mut self, held: HeldQuery) {
        self.first = (self.first + QUEUE_ROOM - 1) % QUEUE_ROOM;
        self.slots[self.first] = Some(held);
        self.len += 1;
    }
}

/// The one owner of the frame, the queue and the mode.
struct Budget {
    frame: Frame,
    /// The ticking thread's queue (made at its first hold).
    queue: Option<ThreadBound<Queue>>,
    mode: Option<Mode>,
}

static BUDGET: Lock<Budget> = Lock::new(Budget { frame: Frame::Unticked, queue: None, mode: None });

impl Budget {
    fn mode(&mut self, thread: &Thread) -> Mode {
        *self.mode.get_or_insert_with(|| {
            let mut value = [0u8; 8];
            let len = get_environment(thread, c"SKHID_MODEL_LOG", &mut value);
            match &value[..len] {
                b"on" => Mode::Logged,
                b"stock" => Mode::Stock,
                _ => Mode::Quiet,
            }
        })
    }

    /// engine_world::tick on `me`: a new frame.
    fn tick(&mut self, me: ThreadId) {
        self.frame = Frame::Ticked { ticker: me };
    }

    /// A finished model's query on this thread: queued when it is the
    /// ticking thread's and there is room, else given back to the walk.
    fn hold(&mut self, thread: &Thread, held: HeldQuery) -> Result<(), HeldQuery> {
        let me = ThreadId::current(thread);
        if self.frame.ticker() != Some(me) {
            return Err(held);
        }
        let queue = self.queue.get_or_insert_with(|| ThreadBound::new(thread, Queue::new()));
        match queue.get_mut(thread) {
            Some(queue) => queue.push(held),
            None => Err(held),
        }
    }

    /// A walk ended on this thread: how its queue drains (none when nothing
    /// of this thread's waits). The ticker's first after a tick is the frame's.
    fn ended(&mut self, thread: &Thread, dispatch: Dispatch) -> Option<Drain> {
        let me = ThreadId::current(thread);
        let mode = self.mode(thread);
        let drain = match self.frame {
            Frame::Ticked { ticker } if ticker == me => {
                self.frame = Frame::Dispatched { ticker };
                if dispatch.finalizing() || mode == Mode::Stock { Drain::All } else { Drain::Budget }
            }
            _ => Drain::All,
        };
        (self.waiting(thread) > 0).then_some(drain)
    }

    fn pop(&mut self, thread: &Thread) -> Option<HeldQuery> {
        self.queue.as_mut()?.get_mut(thread)?.pop()
    }

    fn unpop(&mut self, thread: &Thread, held: HeldQuery) {
        if let Some(queue) = self.queue.as_mut().and_then(|queue| queue.get_mut(thread)) {
            queue.unpop(held);
        }
    }

    fn waiting(&mut self, thread: &Thread) -> usize {
        self.queue.as_mut().and_then(|queue| queue.get_mut(thread)).map_or(0, |queue| queue.len)
    }
}

/// `resources.query_ready`.
pub fn on_ready(ctx: &mut Context<'_>) -> Flow<ModelBudgetOnReadyExit> {
    hold_model_creation(ctx, |thread, held| {
        let (kept, ticker, mode) = BUDGET.with(thread, |b| (b.hold(thread, held), b.frame.ticker(), b.mode(thread)));
        if kept.is_err() && mode != Mode::Quiet && !TOLD.swap(true, Ordering::Relaxed) {
            line(&[Piece::Text("model_budget: a model made where it is not held, on thread "),
                   Piece::Dec(ThreadId::current(thread).id()), Piece::Text(", frames ticked on "),
                   Piece::Dec(ticker.map_or(0, ThreadId::id))]);
        }
        kept
    })
}

/// A model made where it is not held was logged (once).
static TOLD: AtomicBool = AtomicBool::new(false);

/// `resources.queries_ended`.
pub fn on_ended(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let dispatch = Dispatch::at(ctx);
    let Some(drain) = BUDGET.with(thread, |b| b.ended(thread, dispatch)) else { return Flow::Continue };
    let frequency = clock::frequency(thread).max(1);
    let budget = clock::divide(BUDGET_US * frequency, MICROS);
    let (began, mut made, mut largest) = (clock::counter(thread), 0u32, 0u64);
    loop {
        let now = clock::counter(thread);
        if drain == Drain::Budget && made > 0 && now.wrapping_sub(began) >= budget {
            break;
        }
        let Some(held) = BUDGET.with(thread, |b| b.pop(thread)) else { break };
        // the lock is let go: the callback may dispatch again on this thread
        if let Err(held) = held.end(thread, dispatch) {
            BUDGET.with(thread, |b| b.unpop(thread, held));
            break;
        }
        made += 1;
        largest = largest.max(clock::counter(thread).wrapping_sub(now));
    }
    if made > 0 && BUDGET.with(thread, |b| b.mode(thread)) != Mode::Quiet {
        let us = |ticks: u64| clock::divide(ticks.saturating_mul(MICROS), frequency) as u32;
        let waiting = BUDGET.with(thread, |b| b.waiting(thread));
        line(&[Piece::Text("model_budget: "),
               Piece::Text(if drain == Drain::Budget { "frame" } else { "other" }),
               Piece::Text(" dispatch made "), Piece::Dec(made), Piece::Text(" models in us "),
               Piece::Dec(us(clock::counter(thread).wrapping_sub(began))), Piece::Text(" (largest "),
               Piece::Dec(us(largest)), Piece::Text("), waiting "), Piece::Dec(waiting as u32),
               Piece::Text(", at ms "), Piece::Dec(clock::milliseconds(thread))]);
    }
    Flow::Continue
}

/// `engine.tick`.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let me = ThreadId::current(thread);
    BUDGET.with(thread, |b| b.tick(me));
    Flow::Continue
}
