//! What a `no_std` crate in the game needs and the game does not give it.
//!
//! **A panic** is a bug of ours (an index past a slice, a broken
//! invariant), never a way to refuse input: a hook refuses what it cannot
//! take with a value (an `Option`, an enum of outcomes) and its NASM entry
//! takes the game's own path then. There is no unwinding (panic=abort): the
//! handler writes the panic's place to `srp_patches.log` and stops at `ud2`,
//! so the game's crash reporter catches it with our code's address, the line
//! in the log beside its dump. A loud stop, never a world computed wrong and
//! never undefined behaviour; nothing goes on with a half-done change.
//!
//! **Memory** for `alloc`'s boxes and vectors comes from the process's heap, not from one of the game's arenas: those
//! have a size each, set for what the game keeps in them, and any thread may ask here.
//!
//! **memcpy, memmove, memset, memcmp and bcmp**: LLVM calls them for a large copy, move
//! or fill, or a comparison, and the game gives none to the arena (one crate: one copy); `rep
//! movsb` (backward for a move onto its own tail) and `rep stosb`, which
//! LLVM cannot turn back into a call of themselves. Not in `cargo test`'s
//! binaries (std has its own).

/// `(unsigned)value` as gcc -m32 compiles it (the C patches' flags): x87
/// `fistp` to 64 bits, truncating, and the low 32 bits. A negative value
/// wraps (-1.0 is FFFFFFFFh), NaN and a value of 2^63 or more either way
/// (the x87's "integer indefinite") give 0, where Rust's `as u32` saturates:
/// a port of C that converts a float keeps the C's results with this.
#[inline(never)]
pub fn c_u32(value: f32) -> u32 {
    const LIMIT: f32 = 9_223_372_036_854_775_808.0; // 2^63
    if value > -LIMIT && value < LIMIT { value as i64 as u32 } else { 0 }
}

#[cfg(not(test))]
mod game {
    use core::alloc::{GlobalAlloc, Layout};
    use core::ffi::c_void;

    use crate::raw;

    /// # Safety
    /// As C's: `to` and `from` valid for `size` bytes, not overlapping.
    #[unsafe(no_mangle)]
    #[linkage = "weak"]
    pub unsafe extern "C" fn memcpy(to: *mut c_void, from: *const c_void, size: usize) -> *mut c_void {
        // ESI is LLVM's to keep (no operand may name it): swapped in and back.
        unsafe {
            core::arch::asm!("xchg esi, {from}", "rep movsb", "mov esi, {from}", from = inout(reg) from => _,
                             inout("ecx") size => _, inout("edi") to => _, options(nostack, preserves_flags));
        }
        to
    }

    /// # Safety
    /// As C's: `to` and `from` valid for `size` bytes; they may overlap.
    #[unsafe(no_mangle)]
    #[linkage = "weak"]
    pub unsafe extern "C" fn memmove(to: *mut c_void, from: *const c_void, size: usize) -> *mut c_void {
        if (to as usize) <= (from as usize) || (to as usize) >= (from as usize).wrapping_add(size) {
            // SAFETY: a forward copy is right when `to` is below `from` or
            // past its end.
            return unsafe { memcpy(to, from, size) };
        }
        // `to` inside `from`'s run: from the last byte down (the direction
        // flag set for it, cleared after, as the ABI keeps it).
        unsafe {
            core::arch::asm!("xchg esi, {from}", "std", "rep movsb", "cld", "mov esi, {from}",
                             from = inout(reg) from.cast::<u8>().add(size - 1) => _, inout("ecx") size => _,
                             inout("edi") to.cast::<u8>().add(size - 1) => _, options(nostack));
        }
        to
    }

    /// # Safety
    /// As C's: `to` valid for `size` bytes.
    #[unsafe(no_mangle)]
    #[linkage = "weak"]
    pub unsafe extern "C" fn memset(to: *mut c_void, value: i32, size: usize) -> *mut c_void {
        unsafe {
            core::arch::asm!("rep stosb", inout("ecx") size => _, inout("edi") to => _, in("al") value as u8,
                             options(nostack, preserves_flags));
        }
        to
    }

    /// # Safety
    /// As C's: `a` and `b` valid for `size` bytes. A byte loop, which LLVM
    /// does not turn back into a call of itself (it forms memcpy and memset
    /// from loops, never memcmp).
    #[unsafe(no_mangle)]
    #[linkage = "weak"]
    pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, size: usize) -> i32 {
        let (a, b) = (a.cast::<u8>(), b.cast::<u8>());
        let mut i = 0;
        while i < size {
            // SAFETY: the caller's: both valid for `size` bytes.
            let (x, y) = unsafe { (*a.add(i), *b.add(i)) };
            if x != y {
                return i32::from(x) - i32::from(y);
            }
            i += 1;
        }
        0
    }

    /// # Safety
    /// As memcmp's; LLVM calls it for a slice's `==` (only zero or not
    /// matters).
    #[unsafe(no_mangle)]
    #[linkage = "weak"]
    pub unsafe extern "C" fn bcmp(a: *const c_void, b: *const c_void, size: usize) -> i32 {
        // SAFETY: the caller's contract is memcmp's.
        unsafe { memcmp(a, b, size) }
    }

    struct ProcessHeap;

    #[global_allocator]
    static HEAP: ProcessHeap = ProcessHeap;

    /// What HeapAlloc's blocks are aligned to in a 32-bit process.
    const ALIGNED: usize = 8;

    // SAFETY: HeapAlloc gives a block of its own of at least the size asked for, aligned to ALIGNED, or 0; it stays
    // until HeapFree. What is to be aligned to more begins further on in a bigger block, whose address is before it: at
    // least ALIGNED bytes are free there. Any thread may call both.
    unsafe impl GlobalAlloc for ProcessHeap {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let more = if layout.align() > ALIGNED { layout.align() } else { 0 };
            // SAFETY: the heap every process has; `more` bytes on, at most, are still in the block.
            unsafe {
                let size = (layout.size() + more) as u32;
                let block: *mut u8 = (raw::engine_heap_alloc)((raw::engine_get_process_heap)(), 0, size).cast();
                if more == 0 || block.is_null() {
                    return block;
                }
                let given = block.add(more - block as usize % more);
                given.cast::<*mut u8>().sub(1).write(block);
                given
            }
        }

        unsafe fn dealloc(&self, given: *mut u8, layout: Layout) {
            // SAFETY: the caller's: what `alloc` gave for the same layout, not given back yet.
            unsafe {
                let block = if layout.align() > ALIGNED { given.cast::<*mut u8>().sub(1).read() } else { given };
                (raw::engine_heap_free)((raw::engine_get_process_heap)(), 0, block.cast());
            }
        }
    }

    /// A panic's words, as many as fit: a panic has no heap to make them in.
    struct Said {
        words: [u8; 480],
        len: usize,
    }

    impl core::fmt::Write for Said {
        fn write_str(&mut self, more: &str) -> core::fmt::Result {
            let mut takes = more.len().min(self.words.len() - self.len);
            while !more.is_char_boundary(takes) {
                takes -= 1;
            }
            self.words[self.len..self.len + takes].copy_from_slice(&more.as_bytes()[..takes]);
            self.len += takes;
            Ok(())
        }
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        use crate::vostok::log::{Piece::*, line};
        // What the panic says is what tells its cause in one run: the log gets it with the place.
        let mut said = Said { words: [0; 480], len: 0 };
        let _ = core::fmt::write(&mut said, format_args!("{}", info.message()));
        let words = core::str::from_utf8(&said.words[..said.len]).unwrap_or("");
        match info.location() {
            Some(at) => line(&[Text("a patch panicked at "), Text(at.file()), Text(":"), Dec(at.line()), Text(": "), Text(words)]),
            None => line(&[Text("a patch panicked: "), Text(words)]),
        }
        // `ud2` faults; the crash reporter takes it, our address in the log.
        unsafe { core::arch::asm!("ud2", options(noreturn)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_made_unsigned_as_gcc_does() {
        assert_eq!(c_u32(5.9), 5);
        assert_eq!(c_u32(-1.0), u32::MAX);
        assert_eq!(c_u32(-5.5), (-5i32) as u32);
        assert_eq!(c_u32(4_294_967_296.0), 0); // 2^32: the low 32 bits
        assert_eq!(c_u32(1e19), 0); // past 2^63: indefinite
        assert_eq!(c_u32(f32::NAN), 0);
        assert_eq!(c_u32(f32::INFINITY), 0);
    }
}
