//! Names a patch hands the engine for good. begin_pass and set_texture keep
//! the names they are given by name (the resource registries are keyed by
//! them), so a name read from a material's config, which lives only as long
//! as its compile data, is copied here first: an append-only pool in the
//! arena, each name once, alive as long as the process.

use core::ffi::CStr;
use core::sync::atomic::{AtomicU8, Ordering};

use super::hook::Thread;
use super::sync::Lock;

/// The pool's bytes: a few dozen names of materials' shaders, textures and
/// constants fit many times over.
const POOL: usize = 4096;

/// The names, each with its zero, one after another. A byte is written once,
/// before its name is handed out, and never again.
static BYTES: [AtomicU8; POOL] = [const { AtomicU8::new(0) }; POOL];
/// How many of the bytes hold names.
static USED: Lock<usize> = Lock::new(0);

/// The name at `at` (a start the pool handed out).
fn name_at(at: usize) -> &'static CStr {
    // SAFETY: a name's bytes up to its zero were written before its start
    // was handed out and are never written again (appends go past `USED`);
    // AtomicU8 is u8 in memory; the static lives as long as the process.
    // (c_string, not CStr::from_ptr: the arena has no strlen.)
    unsafe { super::ui::c_string(BYTES.as_ptr().add(at).cast(), POOL - at) }.expect("a pool name ends with its zero")
}

/// `name` for good: the pool's copy of it (the same copy for the same name),
/// or None when the pool is full.
pub fn intern(thread: &Thread, name: &CStr) -> Option<&'static CStr> {
    let wanted = name.to_bytes_with_nul();
    USED.with(thread, |used| {
        let mut at = 0;
        while at < *used {
            let held = name_at(at);
            if held.to_bytes_with_nul() == wanted {
                return Some(at);
            }
            at += held.to_bytes_with_nul().len();
        }
        if *used + wanted.len() > POOL {
            return None;
        }
        let start = *used;
        for (i, &byte) in wanted.iter().enumerate() {
            BYTES[start + i].store(byte, Ordering::Relaxed);
        }
        *used += wanted.len();
        Some(start)
    })
    .map(name_at)
}

/// A separate budget for model names from lobby messages. Keep slots
/// stable across inventory refreshes, as the engine retains their names.
pub struct NamePool<const N: usize, const LEN: usize> {
    count: Lock<usize>,
    slots: [[AtomicU8; LEN]; N],
}

impl<const N: usize, const LEN: usize> NamePool<N, LEN> {
    pub const fn new() -> Self {
        Self { count: Lock::new(0), slots: [const { [const { AtomicU8::new(0) }; LEN] }; N] }
    }

    /// The caller holds the lock and only passes a published index.
    fn slot(&'static self, index: usize) -> Option<&'static CStr> {
        let bytes = self.slots.get(index)?;
        // SAFETY: as for name_at, a published slot belongs to the static pool
        // and never changes. Its zero-initialised terminator stays in place.
        unsafe { super::ui::c_string(bytes.as_ptr().cast(), LEN) }
    }

    /// Keep a name once. Reject embedded zeros and names that cannot fit.
    pub fn intern(&'static self, text: &[u8]) -> Option<&'static CStr> {
        if text.len() >= LEN || text.contains(&0) {
            return None;
        }
        self.count.with_current(|count| {
            for index in 0..*count {
                let name = self.slot(index)?;
                if name.to_bytes() == text {
                    return Some(name);
                }
            }
            let index = *count;
            let slot = self.slots.get(index)?;
            for (dest, &byte) in slot.iter().zip(text) {
                dest.store(byte, Ordering::Relaxed);
            }
            *count += 1;
            self.slot(index)
        })
    }
}

impl<const N: usize, const LEN: usize> Default for NamePool<N, LEN> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::NamePool;

    #[test]
    fn an_entry_is_kept_once_and_never_moves() {
        static POOL: NamePool<2, 8> = NamePool::new();
        let dot = POOL.intern(b"dot").unwrap();
        assert_eq!(dot.to_bytes(), b"dot");
        let again = POOL.intern(b"dot").unwrap();
        assert!(core::ptr::eq(dot, again));
        let ring = POOL.intern(b"ring").unwrap();
        assert_eq!(ring.to_bytes(), b"ring");
        // full, too long, a zero inside
        assert_eq!(POOL.intern(b"cross"), None);
        assert_eq!(POOL.intern(b"dot").map(|name| name.as_ptr()), Some(dot.as_ptr()));
        assert_eq!(POOL.intern(b"12345678"), None);
        assert_eq!(POOL.intern(b"a\0b"), None);
        assert_eq!(dot.to_bytes(), b"dot");
    }
}
