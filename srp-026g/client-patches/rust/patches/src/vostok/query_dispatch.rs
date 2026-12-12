//! A thread's finished queries, as the resources manager hands them to their
//! callbacks (resources_manager::dispatch_callbacks 0x102370, on the thread
//! that asked). Each dispatch pops the thread's whole list of finished
//! queries_results and ends each one in turn (end_and_delete_self 0xE7710,
//! its one caller 0x1024A7): its callback, the results to the cache, then
//! the queries_result destroyed and freed. A query is finished when its
//! results are loaded and it was pushed on that list; nothing else holds the
//! popped queries_result (the list was the one way to it, and its uid is
//! only for a cancel, which marks it and is read at its end), and its
//! results stay referenced by it until its end, whenever that is.
//!
//! So a query taken off the dispatch's walk ([`hold_model_creation`]) and
//! ended at a later dispatch of the same thread ([`HeldQuery::end`]) is a
//! query that finished later, as a slower load would have: its callback, the
//! cache and the free run as the game's own code runs them, with the
//! thread's dispatch state the game's (inside its dispatching flag), only
//! frames later.
//!
//! The one callback taken is render_model_cook::finish_model_creation
//! (0x125060): the boost function query_materail_effects binds (its manager
//! MODEL_COOK_CALLBACK_MANAGER, member FINISH_MODEL_CREATION at 0x124921),
//! which makes a render model's surfaces (their geometry put in the pools)
//! once its material effects are ready, and finishes the model's own query.

use super::{Context, Flow, ModelBudgetOnReadyExit, Reg, Thread, ThreadId};
use crate::raw;

/// The boost function's manager word: its low bit marks a functor kept
/// inside the function (query_materail_effects' `or eax,1`, 0x124954).
const SMALL_FUNCTOR: u32 = 1;

/// A finished query of render_model_cook::finish_model_creation taken off
/// its dispatch's walk: it must be [`end`](HeldQuery::end)ed, once, on the
/// thread that took it (the model's query is not finished until then). Not
/// `Copy`, not `Send` (the raw handle): one owner, ended on its thread.
#[must_use = "a held query must be ended, or its model is never made"]
pub struct HeldQuery {
    query: raw::QueriesResult,
    /// The thread whose dispatch took it (whose list it was on).
    thread: ThreadId,
}

/// The dispatch a hook of `resources.queries_ended` runs in: whether the
/// thread is being finalized (the game's own walk then skips every callback).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dispatch {
    finalizing: bool,
}

impl Dispatch {
    /// The dispatch's own: its argument (dispatch_callbacks' [ebp+8]).
    pub fn at(ctx: &Context<'_>) -> Dispatch {
        // SAFETY: the context is resources.queries_ended's: EBP is
        // dispatch_callbacks' frame, its argument a byte the call pushed.
        let finalizing = unsafe {
            raw::site::resources_queries_ended::frame(ctx).is_some_and(|frame| frame.finalizing().read() != 0)
        };
        Dispatch { finalizing }
    }

    pub fn finalizing(self) -> bool {
        self.finalizing
    }
}

impl HeldQuery {
    /// The query ended as the dispatch's walk ends one (end_and_delete_self
    /// with this dispatch's argument): its callback, its results to the
    /// cache, the queries_result freed. On another thread than the one that
    /// took it, nothing (it is given back).
    pub fn end(self, thread: &Thread, dispatch: Dispatch) -> Result<(), HeldQuery> {
        if ThreadId::current(thread) != self.thread {
            return Err(self);
        }
        // SAFETY: the queries_result is alive: it was finished, popped off
        // this thread's list by a dispatch and taken off its walk before
        // end_and_delete_self, and `self` (not Copy, consumed here) is the
        // one way to it; end_and_delete_self frees it, after which nothing
        // names it. On the thread whose list it was, inside a dispatch
        // (resources.queries_ended), with that dispatch's argument, as the
        // walk calls it (0x1024A0..0x1024A7).
        unsafe { raw::engine_end_and_delete_self(Some(self.query), u32::from(dispatch.finalizing)) };
        Ok(())
    }
}

/// `resources.query_ready`: the dispatch's walk at a finished query (EAX).
/// A finish_model_creation query is handed to `keep`; kept, it is taken off
/// the walk (ESI the next, as the walk's own load would make it, and the
/// `held` exit past the end), else the walk ends it now. Any other query:
/// the walk ends it now.
pub fn hold_model_creation(ctx: &mut Context<'_>,
                           keep: impl FnOnce(&Thread, HeldQuery) -> Result<(), HeldQuery>)
                           -> Flow<ModelBudgetOnReadyExit> {
    // SAFETY: the context is resources.query_ready's: EAX the finished
    // queries_result the walk is at, popped off this thread's list and not
    // yet ended; its callback (+0) and next (+24h) are its own words.
    let taken = unsafe {
        let Some(query) = raw::site::resources_query_ready::query(ctx) else { return Flow::Continue };
        let manager = query.callback_manager().read() & !SMALL_FUNCTOR;
        let member = query.callback_member().read();
        if manager != raw::image::MODEL_COOK_CALLBACK_MANAGER || member != raw::image::FINISH_MODEL_CREATION {
            return Flow::Continue;
        }
        let next = query.next_ready().map_or(0, |next| next.address());
        (HeldQuery { query, thread: ThreadId::current(ctx.thread()) }, next)
    };
    let (held, next) = taken;
    match keep(ctx.thread(), held) {
        Ok(()) => {
            ctx.set_reg(Reg::Esi, next);
            Flow::Exit(ModelBudgetOnReadyExit::Held)
        }
        // given back: the walk's own end_and_delete_self (the span replayed)
        Err(_) => Flow::Continue,
    }
}
