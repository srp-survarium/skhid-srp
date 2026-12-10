//! The engine's task pool (vostok::tasks, the pool at [0xA86730]): the join
//! of a task list, at its one function (`tasks.wait`, thread_pool::
//! wait_for_task_list 0x10D530; patch 319, docs/notes/client_patch.md 3.140),
//! and the join a patch makes of the tasks it spawned ([`join_own_tasks`]).
//!
//! A task list is a task (vostok::tasks::task) whose children were spawned
//! (task_manager::spawn_task 0xFE810, the parent its third argument or the
//! spawning thread's current task, its tls +10Ch). Its `pending` (+20h)
//! counts the children not yet ended: each ended child's task::execute
//! (0x10CED0) takes one off with `lock xadd` after its function returned,
//! re-reads it and, at 0, sets the list's `waiter` (+24h), an auto-reset
//! event, if one is named. After that decrement the child still reads the
//! list's +20h and +24h, may set the event, changes its own state, unlinks
//! its own children and gives back its reference (0x10CF49..0x10CF8B): a
//! list must outlive every join of it, and a join covers its direct
//! children only.
//!
//! Every field is fields_026g.tsv's, the site sites_026g.tsv's.

use core::sync::atomic::{AtomicU32, Ordering};

use super::context::Context;
use super::hook::Thread;
use super::log::{line, Piece::Text};
use crate::raw;

/// A join at `tasks.wait`, on the joining thread: what it joins, and the
/// thread's current task as the join found it, given back when it ends
/// (on drop: a child the joiner runs itself leaves it 0, 0x10CF02, and
/// spawn_task with no parent would take that).
pub struct Joining {
    pool: raw::ThreadPool,
    tls: raw::ThreadTls,
    current: u32,
    list: Option<raw::Task>,
}

/// A list being joined (not 0).
pub struct Joined<'a> {
    joining: &'a Joining,
    list: raw::Task,
}

/// How a run of the list's children ended (thread_pool::execute_children).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    /// No child left to take: each is ended or running on another thread.
    OutOfChildren,
    /// The pool asked the thread to sleep (its core counts more than one
    /// thread); children may be left to take.
    Yielded,
}

/// The join at `tasks.wait` (None only where the game's own join would read
/// through a null pool or tls, a frame it never makes).
pub fn joining(ctx: &Context<'_>) -> Option<Joining> {
    // SAFETY: the site's own registers and frame (the handler is that
    // site's): EAX the engine's pool, alive for the process; ESP+4 the task
    // whose children are joined (or 0); the joining thread's tls (the
    // pool's TLS index), alive for the thread.
    unsafe {
        let pool = raw::site::tasks_wait::pool(ctx)?;
        let list = raw::site::tasks_wait::frame(ctx)?.parent();
        let tls = (raw::engine_tls_get_value)(*pool.tls_index())?;
        Some(Joining { pool, tls, current: *tls.current_task(), list })
    }
}

impl Joining {
    /// The list, or None for a join of no list (a null parent: the game's
    /// own join would read through it), logged.
    pub fn list(&self) -> Option<Joined<'_>> {
        match self.list {
            Some(list) => Some(Joined { joining: self, list }),
            None => {
                line(&[Text("task_join: a join of no task list (a null parent), returned at once")]);
                None
            }
        }
    }
}

impl Drop for Joining {
    fn drop(&mut self) {
        // SAFETY: the joining thread's own tls (alive for the thread), its
        // current-task word written by this thread alone.
        unsafe { *self.tls.current_task() = self.current };
    }
}

impl Joined<'_> {
    /// Whether a joining thread runs the list's children itself (the pool's
    /// execute_while_wait_for_children: 1 in 0.26g).
    pub fn runs_children(&self) -> bool {
        // SAFETY: the pool's field, written once by its constructor.
        unsafe { *self.joining.pool.children_while_waiting() != 0 }
    }

    /// Runs the list's children no other thread has taken, on this thread,
    /// until none is left or the pool asks the thread to sleep.
    pub fn run_children(&self) -> Ran {
        // SAFETY: the engine's own call of it (0x10D56A): the list and the
        // pool of this join, on the joining thread.
        match unsafe { raw::engine_execute_children(Some(self.list), Some(self.joining.pool)) } {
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

    /// Waits for the list's children to end: the thread's event named as
    /// the list's waiter (xchg, as the game names it), the count read again
    /// after it, and unless it is 0 the engine's wait on the event (0xED210:
    /// it tells the pool the thread blocks, so another task thread may run
    /// for its core). No timeout: the last child's decrement is locked
    /// before it reads the waiter, which is named before the count is read,
    /// so a count read not 0 here means the last child will set this event.
    /// A set left by an earlier list's child, or by this list's after its
    /// count was read, wakes it early; the caller reads the count again.
    pub fn wait(&self) {
        let event = self.event();
        self.waiter().store(event.address(), Ordering::SeqCst);
        if self.pending() == 0 {
            return;
        }
        // SAFETY: the engine's wait on the thread's own event (alive with the
        // thread), as wait_for_task_list waits (0x10D5AB).
        unsafe { raw::engine_event_wait(Some(event), u32::MAX) };
    }

    /// The list no longer names the thread's event (the game's own last
    /// step, 0x10D5B2).
    pub fn release(&self) {
        self.waiter().store(0, Ordering::SeqCst);
    }

    fn event(&self) -> raw::WaitEvent {
        // SAFETY: the joining thread's tls, alive for the thread: its event.
        unsafe { self.joining.tls.wait_event() }
    }

    /// The list's waiter, the address of the event an ended child sets.
    fn waiter(&self) -> &AtomicU32 {
        // SAFETY: the list's field, alive for the join; its every writer
        // is an xchg and its readers (task::execute) read it whole.
        unsafe { AtomicU32::from_ptr(self.list.waiter()) }
    }
}

/// Joins the tasks the calling thread spawned under its current task
/// (spawn_task with no parent): thread_pool::wait_for_all_children, the
/// game's own join (game_world::tick 0x1F7D7F, bullet_manager::tick
/// 0x321E86), patch 319's underneath. The list is the thread's own current
/// task (a user thread's root task, or the task a task thread runs), which
/// outlives the join: there is no way to name another. When it returns,
/// every task spawned so had its function return. On a thread the pool does
/// not know (no tls: a hook on a system or driver thread) there is nothing
/// to join: it returns at once, logged.
pub fn join_own_tasks(_: &Thread) {
    let pool = raw::image::task_pool();
    // SAFETY: the engine's pool (a static, constructed at the engine's
    // start): its TLS index, read on this thread.
    if unsafe { (raw::engine_tls_get_value)(*pool.tls_index()) }.is_none() {
        line(&[Text("task_join: a join on a thread without the pool's tls, returned at once")]);
        return;
    }
    // SAFETY: the engine's pool, joined on a thread it knows (its tls read
    // just above; wait_for_all_children reads it again, 0x10D4EC).
    unsafe { raw::engine_wait_for_all_children(Some(pool)) };
}
