//! The threads that unpack a bake's bundles (`crate::bake_unpack`) and the exe's own LZMA2 decoder, which they use.
//!
//! The decoder is the LZMA SDK's one call (Lzma2Decode 0x3EE810), which the game's compressor_lzma2 (0x357EB0) uses for the
//! match's packets on its own thread. It has no state but the call's: the decoder's structure is on its stack, its
//! probabilities (28 KiB at most) come from the allocator it is given and go back before it returns, and the code from
//! 0x3ED400 to its end names no global. So a call of ours shares nothing with the game's. The window is the output buffer
//! itself: it writes nowhere else, and reads the input inside the length it is given.
//!
//! A thread is started for pieces to unpack and ends when it finds none: nothing sleeps between maps. They run below the
//! game's threads.

use core::ffi::c_void;
use core::ptr::null_mut;

use ao_grid::packed::{DICTIONARY, MOST_PACKED, PIECE, Packed};

use super::baked_ao::Bytes;
use super::baked_surface::{BundleFile, Refused};
use super::sync::YieldingLock;
use super::{generated, system_report::function};
use crate::bake_unpack::{Queue, Taken, Ticket};
use crate::raw;

/// A thread below the game's may be put aside with the lock in its hands (it copies a piece under it, some 0.1 ms): who waits
/// gives way, and the render thread does not wait ([`Unpacking::take`]).
static QUEUE: YieldingLock<Queue<Bytes>> = YieldingLock::new(Queue::new());

/// As many as unpack at once. One unpacks some 80 MB a second.
const THREADS: u32 = 3;
const STACK: u32 = 256 << 10;
/// CreateThread's STACK_SIZE_PARAM_IS_A_RESERVATION: the exe's own reserve is larger, of an address space that is short.
const RESERVE: u32 = 1 << 16;
const BELOW_NORMAL: u32 = -1i32 as u32;

/// A bundle's file in memory of ours, its table read.
pub struct PackedFile {
    bytes: Bytes,
    unpacked: usize,
}

impl PackedFile {
    /// A copy of the file `bytes` (the resources' own, pinned for the caller's call only), when it is a packed bundle.
    pub fn copy_of(bytes: &[u8]) -> Result<PackedFile, Refused> {
        let unpacked = Packed::parse(bytes).map_err(Refused::File)?.unpacked();
        let bytes = Bytes::copy_of(bytes).ok_or(Refused::Memory)?;
        Ok(PackedFile { bytes, unpacked })
    }
}

/// What came of [`Unpacking::begin`].
pub enum Begun {
    Begun(Unpacking),
    /// The bundles before it hold all the memory there is for them.
    Later(PackedFile),
    Refused(Refused),
}

/// A bundle being unpacked; dropped, it is let go.
pub struct Unpacking(Ticket);

impl Unpacking {
    /// Starts to unpack `file`, on whichever thread asks.
    pub fn begin(file: PackedFile) -> Begun {
        if !QUEUE.with_current(|queue| queue.room_for(file.unpacked)) {
            return Begun::Later(file);
        }
        let Some(bundle) = Bytes::allocate(file.unpacked) else { return Begun::Refused(Refused::Memory) };
        let added = QUEUE.with_current(|queue| queue.add(file.bytes, bundle).map(|ticket| (Unpacking(ticket), queue.threads_wanted(THREADS))));
        let Some((unpacking, threads)) = added else { return Begun::Refused(Refused::Memory) };
        let lost = (0..threads).filter(|_| !start()).count() as u32;
        if lost > 0 {
            QUEUE.with_current(|queue| queue.threads_lost(lost));
        }
        Begun::Begun(unpacking)
    }

    /// The bundle once it is whole; `Coming` until then, and while a thread has the queue: the next frame asks again.
    pub fn take(&self) -> Taken<BundleFile> {
        match QUEUE.try_with_current(|queue| queue.take(self.0)).unwrap_or(Taken::Coming) {
            Taken::Coming => Taken::Coming,
            Taken::Whole(bytes) => Taken::Whole(BundleFile::of(bytes)),
            Taken::Refused(refused) => Taken::Refused(refused),
        }
    }
}

impl Drop for Unpacking {
    fn drop(&mut self) {
        QUEUE.with_current(|queue| queue.let_go(self.0));
    }
}

/// A thread of [`worker`]; false when there is none.
fn start() -> bool {
    let Some(create) = function(c"kernel32.dll", c"CreateThread") else { return false };
    // SAFETY: CreateThread's own export: the generated ThreadProc entry (process lifetime), no parameter; null is valid
    // for the security and the thread's id.
    let handle = unsafe { raw::engine_create_thread(create, null_mut(), STACK, generated::baked_ao_unpack_worker as *const _, null_mut(), RESERVE, null_mut()) };
    if handle.is_null() {
        return false;
    }
    if let Some(set) = function(c"kernel32.dll", c"SetThreadPriority") {
        // SAFETY: SetThreadPriority's own export on the handle just made.
        unsafe { raw::engine_set_thread_priority(set, handle, BELOW_NORMAL) };
    }
    // SAFETY: the thread runs on without this handle of ours, closed once.
    unsafe { (raw::engine_close_handle)(handle) };
    true
}

/// A thread's run (the generated ThreadProc entry's handler): pieces until there are none.
pub(super) fn worker() {
    let room = Bytes::allocate(MOST_PACKED).zip(Bytes::allocate(PIECE));
    let Some((mut packed, mut plain)) = room else {
        QUEUE.with_current(|queue| queue.threads_lost(1));
        return;
    };
    while let Some(work) = QUEUE.with_current(|queue| queue.next(packed.get_mut())) {
        let to = &mut plain.get_mut()[..work.len];
        let sound = decode(&packed.get()[..work.packed], to) && work.sound(to);
        QUEUE.with_current(|queue| queue.done(work, sound.then_some(to)));
    }
}

/// The SDK's ISzAlloc: its two calls, cdecl, each with this structure first.
#[repr(C)]
struct Allocator {
    allocate: extern "C" fn(*const Allocator, u32) -> *mut u8,
    free: extern "C" fn(*const Allocator, *mut u8),
}

extern "C" fn allocate(_: *const Allocator, size: u32) -> *mut u8 {
    // SAFETY: the game's MT allocation, from any thread (Bytes::allocate); null when there is none, which the SDK takes.
    unsafe { raw::engine_mt_allocate(size.max(1), Some(raw::image::mt_allocator())) }
}

extern "C" fn free(_: *const Allocator, memory: *mut u8) {
    if !memory.is_null() {
        // SAFETY: what `allocate` gave, given back once (the SDK clears its pointer).
        unsafe { raw::engine_mt_free_memory(memory) }
    }
}

/// Unpacks the raw LZMA2 stream `packed`, which must fill `plain`. The decoder stops when it has: the stream's last byte, its
/// end mark, is then not read, and how much was says nothing.
fn decode(packed: &[u8], plain: &mut [u8]) -> bool {
    let allocator = Allocator { allocate, free };
    let (mut len, mut read, mut status) = (plain.len() as u32, packed.len() as u32, 0u32);
    // SAFETY: the exe's Lzma2Decode: `len` writable bytes, `read` readable ones, the three words it writes and an ISzAlloc,
    // all alive for the call, which keeps none of them; it stays inside both lengths whatever the stream says.
    let failed = unsafe {
        raw::engine_lzma2_decode(&raw mut read, u32::from(DICTIONARY), plain.as_mut_ptr(), &raw mut len, packed.as_ptr(), &raw mut status, (&raw const allocator).cast::<c_void>())
    };
    failed == 0 && len as usize == plain.len()
}
