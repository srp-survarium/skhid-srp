//! Patch 319: a join of the engine's tasks that cannot return while a task
//! of the list still runs (docs/notes/client_patch.md section 3.138).
//!
//! The game's join (thread_pool::wait_for_task_list 0x10D530) runs the
//! list's children it can take, then names its thread's event as the list's
//! waiter and, if the count of children not yet ended is not 0, waits once on
//! that event and returns. The event is auto-reset and the thread's own for
//! all its joins, and an ended child sets it whenever its decrement leaves
//! the count at 0 and it reads a waiter: after a join that found the count 0
//! itself (the child set the event after the join named it and before it
//! read the count), or after two children both read the count 0 (each
//! re-reads it after its own decrement), the event stays set, and the
//! thread's next join returns at once with its children still running.
//! Here the join reads the count again after every wake and returns only at
//! 0: after it, every child's function has returned. Nothing is added to a
//! task; the counter and the waiter are the game's, written as the game
//! writes them.
//!
//! The join also gives the thread its current task back (tls +10Ch): a
//! child the joiner runs itself leaves it 0 (task::execute 0x10CF02), and
//! the game's own wait_for_task_list never restored it (only
//! wait_for_all_children does, for user threads), so the thread's next
//! spawn_task with no parent made tasks of no list, which no join counted.
//! A join of no list (a null parent; the game's would read through it)
//! returns at once.
//!
//! How a caller uses it: spawn the tasks (task_manager::spawn_task 0xFE810)
//! under the calling thread's current task (no parent) and join them with
//! thread_pool::wait_for_all_children (vostok::tasks::join_own_tasks from a
//! patch). When it returns, every task of the list had its function return;
//! a child still finishes its bookkeeping on the list after its decrement
//! (reads the list's count and waiter, may set the event, gives its own
//! reference back), so the list must outlive the join (the thread's own
//! current task does: a user thread's root task, or the task a task thread
//! runs), and the join covers the list's direct children only. The joining
//! thread runs the list's tasks itself first (the pool's setting), so a list
//! of one task costs no wait.

#![forbid(unsafe_code)]

use crate::vostok::tasks::{self, Joined, Ran};
use crate::vostok::{Context, Flow, TaskJoinOnWaitExit};

/// A list being joined: what the join reads and does (the engine's, or a
/// test's).
trait List {
    fn runs_children(&self) -> bool;
    fn run_children(&self) -> Ran;
    fn pending(&self) -> u32;
    fn wait(&self);
}

impl List for Joined<'_> {
    fn runs_children(&self) -> bool {
        Joined::runs_children(self)
    }
    fn run_children(&self) -> Ran {
        Joined::run_children(self)
    }
    fn pending(&self) -> u32 {
        Joined::pending(self)
    }
    fn wait(&self) {
        Joined::wait(self)
    }
}

/// Joins the list: runs what it can of it here, then waits until the count
/// is 0, reading it again after every wake.
fn join(list: &impl List) {
    loop {
        if list.runs_children() {
            list.run_children();
        }
        if list.pending() == 0 {
            return;
        }
        list.wait();
    }
}

/// `tasks.wait`: the whole join, then the game's `ret 4`.
/// The thread's current task is given back when `joining` drops.
pub fn on_wait(ctx: &mut Context<'_>) -> Flow<TaskJoinOnWaitExit> {
    let Some(joining) = tasks::joining(ctx) else { return Flow::Continue };
    if let Some(list) = joining.list() {
        join(&list);
        list.release();
    }
    drop(joining);
    Flow::Exit(TaskJoinOnWaitExit::Returned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A list whose children end on the waits named in `ends` (one child a
    /// wait), the event set or not; `left` children to take, run here.
    struct Fake {
        runs: bool,
        left: Cell<u32>,
        pending: Cell<u32>,
        ends: RefCell<Vec<bool>>,
        waits: Cell<u32>,
    }

    impl List for Fake {
        fn runs_children(&self) -> bool {
            self.runs
        }
        fn run_children(&self) -> Ran {
            self.pending.set(self.pending.get() - self.left.get());
            self.left.set(0);
            Ran::OutOfChildren
        }
        fn pending(&self) -> u32 {
            self.pending.get()
        }
        fn wait(&self) {
            self.waits.set(self.waits.get() + 1);
            let mut ends = self.ends.borrow_mut();
            if !ends.is_empty() && ends.remove(0) {
                self.pending.set(self.pending.get() - 1);
            }
        }
    }

    fn fake(runs: bool, left: u32, running: u32, ends: &[bool]) -> Fake {
        Fake { runs, left: Cell::new(left), pending: Cell::new(left + running), ends: RefCell::new(ends.to_vec()), waits: Cell::new(0) }
    }

    #[test]
    fn a_stale_wake_does_not_end_the_join() {
        // two children running elsewhere; the first wake is an earlier list's (no end)
        let list = fake(true, 0, 2, &[false, true, false, true]);
        join(&list);
        assert_eq!((list.pending(), list.waits.get()), (0, 4));
    }

    #[test]
    fn the_children_left_are_run_here_first() {
        let list = fake(true, 3, 0, &[]);
        join(&list);
        assert_eq!((list.pending(), list.waits.get()), (0, 0));
    }

    #[test]
    fn a_pool_that_does_not_run_children_only_waits() {
        let list = fake(false, 0, 1, &[false, false, true]);
        join(&list);
        assert_eq!((list.pending(), list.waits.get()), (0, 3));
    }
}
