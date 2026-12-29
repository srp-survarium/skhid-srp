//! A thread's resource dispatch (resources_manager::dispatch_callbacks,
//! 0x102370), for patch 411's per-frame budget (dispatch_pace).
//!
//! A dispatch pops two lists of its thread whole and walks each popped
//! chain: to_create_resource (create_resources 0x103460: each query's
//! do_create_resource, its cook's create: an effect compiled, its shaders
//! made) and finished_queries (each queries_result ended by
//! end_and_delete_self 0xE7710: its callback, its results to the cache, the
//! free). A walk reads an item's next before it dispatches the item, and
//! nothing else reaches a popped chain (the list was the one way to it). So
//! the item a walk is at and the rest of its chain, put back at the front of
//! the thread's list under the list's lock ([`Item::leave`]), are what they
//! were before the pop, with what was pushed since behind them: the next
//! dispatch of that thread (the next frame's, or a wait loop's) walks them
//! first, in their order, as if they had come after this dispatch's pop, as
//! a slower load's do. A list left so is not empty, as the engine's own
//! checks of a thread's work read it (thread_can_exit).
//!
//! [`Item::at_create`] and [`Item::at_end`] give the items of
//! engine_world::tick's per-frame dispatch alone ([`per_frame`]); a wait
//! loop's dispatch, the engine's other calls and other threads' are never
//! given.
//!
//! The query of a match's level is put off apart ([`Level`]), alone and to the end of the list: what comes after
//! it, the files it waits for among them, still ends in each dispatch.

use core::marker::PhantomData;

use super::context::{Context, Reg};
use crate::raw;

/// A list a dispatch walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    /// to_create_resource: each query made.
    Create,
    /// finished_queries: each queries_result ended (its callback).
    End,
}

/// The chain a walk is at: its item and, by their links, the rest.
#[derive(Clone, Copy)]
enum Chain {
    Create(raw::QueryResult),
    End(raw::QueriesResult),
}

/// The per-frame dispatch's walk at an item not yet dispatched, while its
/// hook runs (`'c`).
pub struct Item<'c> {
    chain: Chain,
    data: raw::ThreadLocalData,
    _site: PhantomData<&'c ()>,
}

/// Whether `frame`, resources_manager::dispatch_callbacks', is
/// engine_world::tick's per-frame dispatch: it returns into
/// resources::dispatch_callbacks (0xE5B01), and that one into
/// engine_world::tick (0x13CE5).
fn per_frame(frame: raw::DispatchCallbacksFrame) -> bool {
    // SAFETY: the frame of dispatch_callbacks under the hook (its prologue
    // made it): its return address, a word of the live stack.
    if unsafe { frame.returns_to().read() } != raw::image::DISPATCH_RETURN {
        return false;
    }
    // SAFETY: returning into resources::dispatch_callbacks, the saved EBP is
    // that function's frame (push ebp / mov ebp,esp, 0xE5AB0), live under
    // this one.
    let caller = unsafe { frame.caller() };
    // SAFETY: that frame's return address, a word of the live stack.
    caller.is_some_and(|caller| unsafe { caller.returns_to().read() } == raw::image::FRAME_DISPATCH_RETURN)
}

/// `resources.queries_ended`: whether the walks that ended are the
/// per-frame dispatch's.
pub fn frame_walks_ended(ctx: &Context<'_>) -> bool {
    // SAFETY: the context is resources.queries_ended's: EBP is
    // dispatch_callbacks' frame.
    unsafe { raw::site::resources_queries_ended::frame(ctx) }.is_some_and(per_frame)
}

impl<'c> Item<'c> {
    /// `resources.create_next`: the query create_resources is at, when its
    /// dispatch is the per-frame one.
    pub fn at_create(ctx: &'c Context<'_>) -> Option<Item<'c>> {
        // SAFETY: the context is resources.create_next's: create_resources'
        // one caller is dispatch_callbacks, which it leaves EBP and EDI to
        // (its frame, its thread's thread_local_data); EAX the query.
        let (frame, data, query) = unsafe {
            (raw::site::resources_create_next::frame(ctx)?, raw::site::resources_create_next::data(ctx)?,
             raw::site::resources_create_next::query(ctx)?)
        };
        per_frame(frame).then_some(Item { chain: Chain::Create(query), data, _site: PhantomData })
    }

    /// `resources.query_ready`: the queries_result the walk is at, when its
    /// dispatch is the per-frame one.
    pub fn at_end(ctx: &'c Context<'_>) -> Option<Item<'c>> {
        // SAFETY: the context is resources.query_ready's: EBP
        // dispatch_callbacks' frame, EDI its thread's thread_local_data, EAX
        // the queries_result.
        let (frame, data, query) = unsafe {
            (raw::site::resources_query_ready::frame(ctx)?, raw::site::resources_query_ready::data(ctx)?,
             raw::site::resources_query_ready::query(ctx)?)
        };
        per_frame(frame).then_some(Item { chain: Chain::End(query), data, _site: PhantomData })
    }

    pub fn walk(&self) -> Walk {
        match self.chain {
            Chain::Create(_) => Walk::Create,
            Chain::End(_) => Walk::End,
        }
    }

    /// This item and the rest of its walk's chain back at the front of the
    /// thread's list, in their order: how many. The walk must end now (its
    /// hook's `left` exit), dispatching none of them.
    pub fn leave(self) -> u32 {
        match self.chain {
            // SAFETY: the thread's to_create_resource, and the chain the
            // walk popped from it at its item (see `put_back_created`).
            Chain::Create(first) => unsafe { put_back_created(self.data.to_create(), first) },
            // SAFETY: as above, finished_queries.
            Chain::End(first) => unsafe { put_back_finished(self.data.finished(), first) },
        }
    }
}

/// The finished query of a match's level (game_world::load's), at the walk that is about to end it: its callback puts
/// the project into the world and takes the loading screen down. In any thread's dispatch but the engine's last ones.
pub struct Level {
    query: raw::QueriesResult,
    data: raw::ThreadLocalData,
}

/// How a walk goes on without the query it was at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// At the next one.
    Next,
    /// It was the last: the walk ends (its hook's `left` exit).
    Done,
}

impl Level {
    /// `resources.query_ready`: the level's query, when the walk is at it.
    pub fn at(ctx: &Context<'_>) -> Option<Level> {
        // SAFETY: the context is resources.query_ready's: EBP dispatch_callbacks' frame (its argument a word of the
        // live stack), EDI its thread's thread_local_data, EAX the queries_result, not ended yet.
        unsafe {
            let query = raw::site::resources_query_ready::query(ctx)?;
            let level = query.callback().read() & !1 == raw::image::LEVEL_LOADED;
            let ends = raw::site::resources_query_ready::frame(ctx)?.finalizing().read() != 0;
            (level && !ends).then_some(Level { query, data: raw::site::resources_query_ready::data(ctx)? })
        }
    }

    /// Back to the end of its thread's finished queries, for the next dispatch; the walk goes on without it.
    pub fn put_off(self, ctx: &mut Context<'_>) -> Rest {
        // SAFETY: the chain's link, its queries_results alive (not ended).
        let next = unsafe { self.query.next_ready() };
        // SAFETY: the query is alive and on no list once the walk goes on past it.
        unsafe {
            self.query.set_next_ready(None);
            push_back_finished(self.data.finished(), self.query);
        }
        match next {
            Some(next) => {
                ctx.set_reg(Reg::Eax, next.address());
                Rest::Next
            }
            None => Rest::Done,
        }
    }
}

/// A list's lock (its threading::mutex, a CRITICAL_SECTION), held: let go
/// when dropped.
struct Locked(raw::CriticalSection);

impl Locked {
    /// # Safety
    /// `section` is a live list's lock, not held by this thread.
    unsafe fn enter(section: raw::CriticalSection) -> Locked {
        // SAFETY: kernel32's EnterCriticalSection on an initialised section;
        // Drop leaves it on this thread, once.
        unsafe { (raw::engine_enter_critical_section)(Some(section)) };
        Locked(section)
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        // SAFETY: entered by `enter` on this thread.
        unsafe { (raw::engine_leave_critical_section)(Some(self.0)) };
    }
}

/// `first` and the queries linked after it put at the front of `list`, as
/// its push_front would one by one from the last: how many.
///
/// # Safety
/// `list` is the thread's to_create_resource and `first` a query of the
/// chain a walk of this thread popped from it, at which the walk is: that
/// query and the ones after it are alive, undispatched, and on no list.
unsafe fn put_back_created(list: raw::CreateList, first: raw::QueryResult) -> u32 {
    let (mut last, mut count) = (first, 1);
    // SAFETY: the chain's links, its queries alive (the function's contract).
    while let Some(next) = unsafe { last.next_queued() } {
        (last, count) = (next, count + 1);
    }
    // SAFETY: the list's own lock, which its push_back takes.
    let _locked = unsafe { Locked::enter(list.lock()) };
    // SAFETY: under the lock, the list's push_front of the chain: its last
    // linked to the list's first (or the list's last when it is empty), its
    // first the list's, its count added.
    unsafe {
        let head = list.first();
        last.set_next_queued(head);
        if head.is_none() {
            list.set_last(Some(last));
        }
        list.set_first(Some(first));
        *list.size() += count;
    }
    count
}

/// As [`put_back_created`], for finished_queries.
///
/// # Safety
/// `list` is the thread's finished_queries and `first` a queries_result of
/// the chain a walk of this thread popped from it, at which the walk is.
unsafe fn put_back_finished(list: raw::FinishedList, first: raw::QueriesResult) -> u32 {
    let (mut last, mut count) = (first, 1);
    // SAFETY: the chain's links, its queries_results alive (not ended).
    while let Some(next) = unsafe { last.next_ready() } {
        (last, count) = (next, count + 1);
    }
    // SAFETY: the list's own lock, which on_query_finished's push_back takes.
    let _locked = unsafe { Locked::enter(list.lock()) };
    // SAFETY: under the lock, the list's push_front of the chain.
    unsafe {
        let head = list.first();
        last.set_next_ready(head);
        if head.is_none() {
            list.set_last(Some(last));
        }
        list.set_first(Some(first));
        *list.size() += count;
    }
    count
}

/// `query` put at the end of `list`, as its push_back does.
///
/// # Safety
/// `list` is a thread's finished_queries, and `query` a queries_result alive, on no list and with none linked after it.
unsafe fn push_back_finished(list: raw::FinishedList, query: raw::QueriesResult) {
    // SAFETY: the list's own lock, which on_query_finished's push_back takes.
    let _locked = unsafe { Locked::enter(list.lock()) };
    // SAFETY: under the lock, the list's push_back.
    unsafe {
        match list.last() {
            Some(last) => last.set_next_ready(Some(query)),
            None => list.set_first(Some(query)),
        }
        list.set_last(Some(query));
        *list.size() += 1;
    }
}
