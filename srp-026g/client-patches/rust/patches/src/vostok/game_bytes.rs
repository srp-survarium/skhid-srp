//! Bytes kept on the game's heap: what would take too much of the arena's own room as a static.

use core::ffi::CStr;
use core::ptr::NonNull;

use super::gun_cook::{allocator, free};
use crate::raw;

/// The allocation's name in the allocator's log.
const LABEL: &CStr = c"srp bytes";

/// A copy of some bytes on the game's heap, freed when dropped.
///
/// The rule of the type: every one is made and dropped on the lobby's thread. The resources' allocator has not been
/// shown to take calls from two threads at once, so a new user on another thread needs that shown first.
pub struct GameBytes {
    at: NonNull<u8>,
    length: usize,
}

// SAFETY: the buffer is this value's alone; `Send` is for the lock a static holds it in, and by the type's rule every
// call of the allocator is on the lobby's thread.
unsafe impl Send for GameBytes {}

impl GameBytes {
    /// A copy of `bytes`; None before the game has its allocator. A heap with no room left ends the game.
    pub fn of(bytes: &[u8]) -> Option<GameBytes> {
        let allocator = allocator()?;
        let size = u32::try_from(bytes.len().max(1)).ok()?;
        // SAFETY: the game's allocator, a size, a C string for its log.
        let memory = unsafe { raw::engine_malloc(allocator, size, LABEL.as_ptr().cast()) };
        let at = NonNull::new(memory.cast::<u8>())?;
        // SAFETY: at least `bytes.len()` bytes were just given, apart from the source.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), at.as_ptr(), bytes.len()) };
        Some(GameBytes { at, length: bytes.len() })
    }
}

impl AsRef<[u8]> for GameBytes {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: the allocation's `length` bytes, written by `of`, alive until this is dropped.
        unsafe { core::slice::from_raw_parts(self.at.as_ptr(), self.length) }
    }
}

impl Drop for GameBytes {
    fn drop(&mut self) {
        free(self.at.as_ptr() as usize as u32);
    }
}
