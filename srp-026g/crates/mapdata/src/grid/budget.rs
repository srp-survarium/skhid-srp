//! [maps in parallel] One budget of running job threads for every grid build of the process, for a pre-build that builds
//! several maps at a time (`srp-build-maps`, `SRP_BUILD_MAPS_JOBS`).
//!
//! Without a budget (the server, the bench, a pre-build of one map at a time) [`super::controlled::parallel`] runs as before:
//! each call on the machine's threads, 16 at most. With one ([`set`]), each call starts as many workers as the budget is large,
//! and a worker holds one of the budget's places while it runs a block of jobs: at most the budget's count of job threads run
//! at once over all the builds, a build alone runs on all of them, and a build whose neighbours finish takes their places at
//! its next blocks. A job that calls `parallel` itself gives its place up for that call ([`lend`]) and takes one again after,
//! so nested calls neither wait for themselves nor run over the budget.
//!
//! The budget counts `parallel`'s workers only. Each build's own thread (the passes that run one job at a time, the sight tree,
//! the tactics) runs beside them, so with N builds at a time up to N more threads run than the budget has places.
//!
//! The budget decides when a job runs, never what it answers: `parallel` puts each result at its item's place whatever thread
//! ran it, so a grid built under a budget is the grid built without one, bit for bit.

use std::cell::Cell;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};

/// A count of places, taken and given back.
pub struct Budget {
    total: usize,
    free: Mutex<usize>,
    freed: Condvar,
}

impl Budget {
    /// A budget of `threads` places (at least one).
    pub fn new(threads: usize) -> Self {
        let total = threads.max(1);
        Self { total, free: Mutex::new(total), freed: Condvar::new() }
    }

    /// Its places.
    pub fn total(&self) -> usize {
        self.total
    }

    fn free(&self) -> MutexGuard<'_, usize> {
        self.free.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Takes a place, waiting for one.
    fn take(&self) {
        let mut free = self.free();
        while *free == 0 {
            free = self.freed.wait(free).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        *free -= 1;
    }

    /// Gives a place back.
    fn give(&self) {
        *self.free() += 1;
        self.freed.notify_one();
    }

    /// A place held until the answer is dropped; this thread holds it ([`Budget::lend`]).
    pub fn running(&self) -> Running<'_> {
        self.take();
        HOLDS.set(HOLDS.get() + 1);
        Running(Some(self), std::marker::PhantomData)
    }

    /// This thread's place, when it holds one, given up until the answer is dropped (a job that waits for jobs of its own).
    pub fn lend(&self) -> Lent<'_> {
        if HOLDS.get() == 0 {
            return Lent(None, std::marker::PhantomData);
        }
        self.give();
        Lent(Some(self), std::marker::PhantomData)
    }
}

thread_local! {
    /// The places this thread holds (a job's worker: one).
    static HOLDS: Cell<u32> = const { Cell::new(0) };
}

/// Stays on the thread it was made on: a thread's places are counted on that thread ([`HOLDS`]).
type OnItsThread = std::marker::PhantomData<*const ()>;

/// A place held ([`Budget::running`]); none without a budget.
pub struct Running<'a>(Option<&'a Budget>, OnItsThread);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if let Some(budget) = self.0 {
            HOLDS.set(HOLDS.get() - 1);
            budget.give();
        }
    }
}

/// A place given up for a while ([`Budget::lend`]): taken again at the drop.
pub struct Lent<'a>(Option<&'a Budget>, OnItsThread);

impl Drop for Lent<'_> {
    fn drop(&mut self) {
        if let Some(budget) = self.0 {
            budget.take();
        }
    }
}

static BUDGET: OnceLock<Budget> = OnceLock::new();

/// Gives the process a budget of `threads` running job threads, once: whether this call set it (a later call changes
/// nothing). For a program that builds several grids at a time; set before its first build.
#[must_use]
pub fn set(threads: usize) -> bool {
    BUDGET.set(Budget::new(threads)).is_ok()
}

/// The process's budget's places, with one set.
pub fn total() -> Option<usize> {
    BUDGET.get().map(Budget::total)
}

/// The workers a `parallel` call starts: the budget's places; without a budget the machine's threads, 16 at most.
pub(super) fn threads() -> usize {
    total().unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()).min(16))
}

/// A worker's place for one block of jobs (held until dropped); nothing to hold without a budget.
pub(super) fn running() -> Running<'static> {
    BUDGET.get().map_or(Running(None, std::marker::PhantomData), Budget::running)
}

/// The calling thread's place given up while its own `parallel` call runs (taken again at the drop).
pub(super) fn lend() -> Lent<'static> {
    BUDGET.get().map_or(Lent(None, std::marker::PhantomData), Budget::lend)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    /// No more threads run at once than the budget has places, every block runs, and a job that calls for jobs of its own
    /// (its place lent) finishes with every place taken by its like.
    #[test]
    fn a_budget_bounds_the_running_threads_and_nested_calls_end() {
        let budget = Budget::new(3);
        let (running, most, done) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        let block = || {
            let _place = budget.running();
            let now = running.fetch_add(1, SeqCst) + 1;
            most.fetch_max(now, SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(1));
            running.fetch_sub(1, SeqCst);
            done.fetch_add(1, SeqCst);
        };
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..20 {
                        block();
                    }
                });
            }
        });
        assert_eq!(done.load(SeqCst), 160);
        assert!(most.load(SeqCst) <= 3, "{} ran at once", most.load(SeqCst));
        // Nested: six outer jobs on three places, each waiting for four inner blocks.
        done.store(0, SeqCst);
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    let _place = budget.running();
                    let _lent = budget.lend();
                    std::thread::scope(|inner| {
                        for _ in 0..4 {
                            inner.spawn(block);
                        }
                    });
                });
            }
        });
        assert_eq!(done.load(SeqCst), 24);
        assert!(most.load(SeqCst) <= 3);
        assert_eq!(*budget.free(), 3, "every place given back");
        // A thread that holds no place lends none.
        drop(budget.lend());
        assert_eq!(*budget.free(), 3);
    }
}
