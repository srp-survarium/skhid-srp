//! [read-set keys] What a memo job reads of its grid's floors, recorded as it runs.
//!
//! The floor tables ([`super::WalkGrid`]'s `start`, `cell_of`, `height`, `ceiling`, `walk_low`) are [`Recorded`]: reading an
//! entry by its index notes it while this thread's recorder is open ([`Recording`]), and a whole-table read ([`Recorded::raw`])
//! is refused while it is open. So a job can read a floor only through a noted index: what it read is complete by
//! construction, not by review. A memo job's key then holds the floors of the cells it read ([`crate::grid::memo`]), not of
//! every cell in a window about it.
//!
//! Writes are not noted: a job holds its grid by shared reference only.

use std::cell::{Cell, RefCell};
use std::ops::{Index, IndexMut};

thread_local! {
    /// Whether this thread's recorder is open.
    static OPEN: Cell<bool> = const { Cell::new(false) };
    /// The per-node entries read (`cell_of`, `height`, `ceiling`, `walk_low`), and the per-cell ones (`start`).
    static NODES: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static CELLS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// Whether this thread's recorder is open.
#[inline]
pub fn recording() -> bool {
    OPEN.with(|o| o.get())
}

#[inline(always)]
fn note(cell: bool, i: usize) {
    if OPEN.with(|o| o.get()) {
        let table = if cell { &CELLS } else { &NODES };
        table.with(|t| t.borrow_mut().push(i as u32));
    }
}

/// This thread's recorder, open while it lives: what it noted is taken by [`Self::end`]. One at a time on a thread.
#[must_use]
pub struct Recording(());

impl Recording {
    /// Opens this thread's recorder.
    pub fn begin() -> Recording {
        assert!(!recording(), "read-set recorder opened twice on one thread");
        NODES.with(|t| t.borrow_mut().clear());
        CELLS.with(|t| t.borrow_mut().clear());
        OPEN.with(|o| o.set(true));
        Recording(())
    }

    /// Closes it: the nodes and the cells whose entries were read (each as often as it was read, in no order).
    pub fn end(self) -> Reads {
        OPEN.with(|o| o.set(false));
        let reads = Reads {
            nodes: NODES.with(|t| std::mem::take(&mut *t.borrow_mut())),
            cells: CELLS.with(|t| std::mem::take(&mut *t.borrow_mut())),
        };
        std::mem::forget(self);
        reads
    }
}

impl Drop for Recording {
    /// A recorder dropped without [`Recording::end`] (a job that panicked) closes, its notes dropped.
    fn drop(&mut self) {
        OPEN.with(|o| o.set(false));
        NODES.with(|t| t.borrow_mut().clear());
        CELLS.with(|t| t.borrow_mut().clear());
    }
}

/// What a recorder noted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reads {
    /// Nodes whose per-node entries were read.
    pub nodes: Vec<u32>,
    /// The indices of the `start` entries read: `start[c]` begins cell `c`'s floors and ends cell `c - 1`'s, so it names both.
    pub cells: Vec<u32>,
}

/// A floor table whose reads by index are noted while the thread's recorder is open: per node (`CELL` false) or per cell
/// (`start`, `CELL` true).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recorded<T, const CELL: bool>(Vec<T>);

impl<T, const CELL: bool> Recorded<T, CELL> {
    /// The entry at `i`, noted; none past the end. Past the end inside a memo job is refused: the answer would read the
    /// table's length, which no read set holds.
    #[inline]
    pub fn get(&self, i: usize) -> Option<&T> {
        note(CELL, i);
        let got = self.0.get(i);
        assert!(got.is_some() || !recording(), "a floor table read past its end inside a memo job (its length is in no read set)");
        got
    }

    /// The entry at `i`, noted, or `or` past the end: for a table that may be empty (`walk_low`: empty, every floor's low is its
    /// own height). A read set holds the value given: the floors' digest takes it the same way (`memo::cell_state`).
    #[inline]
    pub fn get_or(&self, i: usize, or: T) -> T
    where
        T: Copy,
    {
        note(CELL, i);
        self.0.get(i).copied().unwrap_or(or)
    }

    /// The whole table, not noted: for the build's own passes, its files and its digests, never a memo job's. Refused while the
    /// thread's recorder is open.
    #[inline]
    pub fn raw(&self) -> &[T] {
        assert!(!recording(), "a whole floor table read inside a memo job: read it by index, so the read is noted");
        &self.0
    }

    /// The whole table to change: the build's own passes only (a job holds the grid by shared reference).
    #[inline]
    pub fn raw_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }

    /// The table's length: the build's own passes only, as [`Self::raw`].
    #[inline]
    pub fn len(&self) -> usize {
        self.raw().len()
    }

    /// Whether the table is empty: as [`Self::len`].
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.raw().is_empty()
    }
}

impl<T, const CELL: bool> From<Vec<T>> for Recorded<T, CELL> {
    fn from(v: Vec<T>) -> Self {
        Self(v)
    }
}

impl<T, const CELL: bool> Index<usize> for Recorded<T, CELL> {
    type Output = T;

    #[inline(always)]
    fn index(&self, i: usize) -> &T {
        note(CELL, i);
        &self.0[i]
    }
}

impl<T, const CELL: bool> IndexMut<usize> for Recorded<T, CELL> {
    #[inline(always)]
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.0[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_by_index_are_noted_only_while_recording() {
        let t: Recorded<f32, false> = vec![1.0, 2.0, 3.0].into();
        let _ = t[0];
        let rec = Recording::begin();
        let _ = t[2];
        let _ = t.get(1);
        let reads = rec.end();
        let _ = t[1];
        let _ = t.get(7);
        assert_eq!(reads.nodes, vec![2, 1]);
        assert!(reads.cells.is_empty());
        assert!(!recording());
    }

    #[test]
    #[should_panic(expected = "whole floor table read inside a memo job")]
    fn a_whole_table_read_while_recording_is_refused() {
        let t: Recorded<u32, true> = vec![0, 1].into();
        let _rec = Recording::begin();
        let _ = t.raw();
    }

    #[test]
    #[should_panic(expected = "read past its end inside a memo job")]
    fn a_read_past_the_end_while_recording_is_refused() {
        let t: Recorded<f32, false> = vec![1.0].into();
        let _rec = Recording::begin();
        let _ = t.get(1);
    }

    #[test]
    fn a_dropped_recorder_closes() {
        {
            let _rec = Recording::begin();
            let t: Recorded<u32, true> = vec![0, 1].into();
            let _ = t[1];
        }
        assert!(!recording());
        let rec = Recording::begin();
        assert_eq!(rec.end(), Reads::default());
    }
}
