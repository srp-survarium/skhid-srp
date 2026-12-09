//! The engine's task pool (vostok::tasks, the pool at 0xA86680): the join of
//! a task list, at its one function (`tasks.wait`, thread_pool::
//! wait_for_task_list 0x10D530; patch 319, docs/notes/client_patch.md 3.138).
//!
//! A task list is a task (vostok::tasks::task) whose children were spawned
//! (task_manager::spawn_task 0xFE810, the parent its third argument or the
//! spawning thread's current task). Its `pending` (+20h) counts the children
//! not yet ended: each ended child's task::execute (0x10CED0) takes one off
//! with `lock xadd` after its function returned, re-reads it and, at 0, sets
//! the list's `waiter` (+24h), an auto-reset event, if one is named.
//!
//! Every field is fields_026g.tsv's, the site sites_026g.tsv's.

use core::sync::atomic::{AtomicU32, Ordering};

use super::context::Context;
use crate::raw;

/// A list being joined at `tasks.wait`, on the joining thread.
pub struct Joined {
    pool: raw::ThreadPool,
    list: raw::Task,
    /// The joining thread's own event (its thread_tls +100h).
    event: raw::WaitEvent,
}

/// How a run of the list's children ended (thread_pool::execute_children).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    /// No child left to take: each is ended or running on another thread.
    OutOfChildren,
    /// The pool asked the thread to sleep (its core has more task threads
    /// than it should); children may be left to take.
    Yielded,
}

/// The list at `tasks.wait` (None only for a frame the game never makes: a
/// pool, a list or a joining thread without its tls).
pub fn joined(ctx: &Context<'_>) -> Option<Joined> {
    // SAFETY: the site's own registers and frame (the handler is that
    // site's): EAX the engine's pool, alive for the process; ESP+4 the task
    // whose children are joined, alive until its joiner returns (a user
    // thread's root task or a task the caller holds); the joining thread's
    // tls (the pool's TLS index), alive for the thread.
    unsafe {
        let pool = raw::site::tasks_wait::pool(ctx)?;
        let list = raw::site::tasks_wait::frame(ctx)?.parent()?;
        let tls = (raw::engine_tls_get_value)(*pool.tls_index())?;
        Some(Joined { pool, list, event: tls.wait_event() })
    }
}

impl Joined {
    /// Whether a joining thread runs the list's children itself (the pool's
    /// execute_while_wait_for_children: 1 in 0.26g).
    pub fn runs_children(&self) -> bool {
        // SAFETY: the pool's field, written once by its constructor.
        unsafe { *self.pool.children_while_waiting() != 0 }
    }

    /// Runs the list's children no other thread has taken, on this thread,
    /// until none is left or the pool asks the thread to sleep.
    pub fn run_children(&self) -> Ran {
        // SAFETY: the engine's own call of it (0x10D56A): the list and the
        // pool of this join, on the joining thread.
        match unsafe { raw::engine_execute_children(Some(self.list), Some(self.pool)) } {
            0 => Ran::Yielded,
            _ => Ran::OutOfChildren,
        }
    }

    /// The list's children not yet ended.
    pub fn pending(&self) -> u32 {
        // SAFETY: the list's counter, alive for the join; every writer of it
        // is a locked instruction, so an atomic load reads it whole.
        unsafe { AtomicU32::from_ptr(self.list.pending()) }.load(Ordering::SeqCst)
    }

    /// Waits a while for the list's children to end: the thread's event
    /// named as the list's waiter (xchg, as the game names it), the count
    /// read again after it, then up to `milliseconds` for the event. Returns
    /// at once when the count is 0 by then. The event may have been set by
    /// an earlier list's child (it is auto-reset and the thread's own); the
    /// caller reads the count again, whatever woke it.
    pub fn wait(&self, milliseconds: u32) {
        self.waiter().store(self.event.address(), Ordering::SeqCst);
        if self.pending() == 0 {
            return;
        }
        // SAFETY: the exe's import on the event's own handle, which lives as
        // long as the thread.
        unsafe { (raw::engine_wait_for_single_object)(*self.event.handle() as usize as *mut _, milliseconds) };
    }

    /// The list no longer names the thread's event (the game's own last
    /// step, 0x10D5B2).
    pub fn release(self) {
        self.waiter().store(0, Ordering::SeqCst);
    }

    /// The list's waiter, the address of the event an ended child sets.
    fn waiter(&self) -> &AtomicU32 {
        // SAFETY: the list's field, alive for the join; its every writer
        // is an xchg and its readers (task::execute) read it whole.
        unsafe { AtomicU32::from_ptr(self.list.waiter()) }
    }
}
