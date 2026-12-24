//! State a patch keeps between hooks, and shares with the patches that name
//! it (`uses` in the TOML, rust_patches.md). It lives in a `static` (the
//! arena's `patches.state`, zeros at load); the game is single-threaded
//! through the hooks, so a [`GameCell`] gives `&mut` while a
//! [`Thread`](super::Thread) proves we are inside a hook.

use super::hook::Thread;
use core::cell::UnsafeCell;

/// A cell a patch reaches only from inside a hook. `T: Copy` and small (a
/// flag, a handle value, a counter): no `Drop`, no borrow kept past the
/// hook.
pub struct GameCell<T> {
    value: UnsafeCell<T>,
}

// SAFETY: the game drives every hook on one thread (Thread is not Send), so
// the `&mut` get_mut gives never overlaps another; nothing here is touched
// off that thread.
unsafe impl<T> Sync for GameCell<T> {}

impl<T: Copy> GameCell<T> {
    pub const fn new(value: T) -> GameCell<T> {
        GameCell { value: UnsafeCell::new(value) }
    }

    pub fn get(&self, _: &Thread) -> T {
        // SAFETY: on the game's thread (the Thread), the only one that
        // touches the cell; no other borrow is live across a call here.
        unsafe { *self.value.get() }
    }

    pub fn set(&self, _: &Thread, value: T) {
        // SAFETY: as get.
        unsafe { *self.value.get() = value }
    }

    /// Its place, for the game to read in the same hook's call (a vostok
    /// wrapper hands it over; never out of vostok).
    pub(in crate::vostok) fn as_ptr(&self, _: &Thread) -> *const T {
        self.value.get()
    }

    /// Reads, maps and writes back in one step (no borrow kept).
    pub fn update(&self, thread: &Thread, f: impl FnOnce(T) -> T) {
        let next = f(self.get(thread));
        self.set(thread, next);
    }
}

/// What a patch keeps and that is too big to be copied at every look (a mission's tables): it is read
/// where it lies. A reader borrows the hook's [`Thread`] and a writer needs it whole, so nothing is
/// written under a reader in one hook. A reader calls no game function that could enter a hook that
/// writes it.
pub struct GameTable<T> {
    value: UnsafeCell<T>,
}

// SAFETY: as GameCell's.
unsafe impl<T> Sync for GameTable<T> {}

impl<T> GameTable<T> {
    pub const fn new(value: T) -> GameTable<T> {
        GameTable { value: UnsafeCell::new(value) }
    }

    pub fn get<'t>(&'t self, _: &'t Thread) -> &'t T {
        // SAFETY: on the game's thread (the Thread), whose borrow keeps `set` out of this hook; the
        // type's doc keeps other hooks out.
        unsafe { &*self.value.get() }
    }

    pub fn set(&self, _: &mut Thread, value: T) {
        // SAFETY: as get: the whole Thread, so no borrow of the value is alive in this hook.
        unsafe { *self.value.get() = value }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_read_where_it_lies() {
        static ROWS: GameTable<[u32; 3]> = GameTable::new([0; 3]);
        // SAFETY: the test is the only thread.
        let mut thread = unsafe { Thread::new() };
        assert_eq!(ROWS.get(&thread), &[0; 3]);
        ROWS.set(&mut thread, [1, 2, 3]);
        assert!(core::ptr::eq(ROWS.get(&thread), ROWS.value.get()));
        assert_eq!(ROWS.get(&thread), &[1, 2, 3]);
    }

    #[test]
    fn holds_and_updates() {
        static COUNT: GameCell<u32> = GameCell::new(0);
        // SAFETY: the test is the only thread.
        let thread = unsafe { Thread::new() };
        assert_eq!(COUNT.get(&thread), 0);
        COUNT.update(&thread, |n| n + 2);
        assert_eq!(COUNT.get(&thread), 2);
    }
}
