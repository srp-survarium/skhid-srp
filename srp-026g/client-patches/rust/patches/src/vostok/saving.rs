//! What a part of ours writes into a world: each value as the game's own writer of its kind writes it.
//!
//! A writer (`buffer_writer::w<T>`, 0x1F48A0 and its kin) does three things with a value: it notes the value's names for the
//! dump of a world that is not the others' (`-debug_hash_mismatch`, the bytes 0x1F1D32C and 0x1F1D32D), makes the packet a
//! value longer (`mutable_buffer::resize` 0x7AB30: within the packet's room that is its new length and nothing else) and
//! stores the value at the old length; then it logs the value if the byte 0x1F1D32E says so, which the game never sets. In the
//! games players run both switches are off and a world's parts have room, so a value is its bytes at the packet's end:
//! those are written here, by 10 instructions where the call of the game's writer through our two hooks took about 45. With a
//! switch on, or where the packet has to grow, the game's writer is called as before, names and all.

use core::ffi::{CStr, c_void};
use core::marker::PhantomData;

use engine_math::GameTime;

use super::hook::Thread;
use super::world::read;
use crate::raw;

/// The dump's switch and the log's, of the writers' three bytes: with either on, the game's writer writes.
const NAMED_OR_LOGGED: u32 = 0xFF | 0xFF << 16;

/// A thing is saved with its world from now on, after those that came before it.
///
/// # Safety
/// `thing` lives as long as `world`, which it comes into on the thread that changes it, and is in no other's list.
pub(super) unsafe fn keep(world: raw::CoreWorld, thing: raw::Serializable) {
    // SAFETY: the caller's; the list's links lead to live things.
    unsafe {
        let list = world.saved();
        thing.set_next(None);
        thing.set_previous(list.tail());
        match list.head() {
            Some(_) => list.tail().expect("saving: a list's last").set_next(Some(thing)),
            None => list.set_head(Some(thing)),
        }
        list.set_tail(Some(thing));
    }
}

/// Bytes at the end of a writer's packet, which is that much longer: if neither of the writers' switches is on and the packet
/// has room for them. Else nothing is written, and the game's writer is to write them.
///
/// # Safety
/// `writer` is the live writer of the world the thread saves: its packet has as many bytes from its beginning as it says it
/// has room for, of which the first `count` are written.
#[inline]
pub(super) unsafe fn append(writer: raw::BufferWriter, bytes: &[u8]) -> bool {
    // SAFETY: the caller's. The switches are three bytes of the game's own, and a fourth beside them.
    unsafe {
        if read(raw::image::writer_switches().all()) & NAMED_OR_LOGGED != 0 {
            return false;
        }
        let Some(packet) = writer.packet_buffer() else { return false };
        let count = read(packet.count());
        let end = u32::try_from(bytes.len()).ok().and_then(|size| count.checked_add(size));
        let Some(end) = end.filter(|&end| end <= read(packet.capacity())) else { return false };
        packet.count().write(end);
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), packet.begin().add(count as usize), bytes.len());
        true
    }
}

/// A world being written.
pub struct Saving<'t> {
    writer: raw::BufferWriter,
    /// The part whose values these are.
    of: &'static CStr,
    _thread: PhantomData<&'t Thread>,
}

type Write = unsafe extern "C" fn(*const c_void, Option<raw::BufferWriter>, *const u8, u32, *const u8, *const u8);

impl<'t> Saving<'t> {
    /// # Safety
    /// `writer` is the live writer of the world the thread saves.
    pub(in crate::vostok) unsafe fn of(writer: Option<raw::BufferWriter>, of: &'static CStr, _: &'t Thread) -> Self {
        Saving { writer: writer.expect("saving: a world"), of, _thread: PhantomData }
    }

    /// `stored` at the end of the packet, which is that much longer; or `given` to the game's writer, which stores the same.
    #[inline]
    fn write<const N: usize>(&self, write: Write, name: &'static CStr, stored: [u8; N], given: [u8; N]) {
        // SAFETY: `of`'s contract.
        if !unsafe { append(self.writer, &stored) } {
            self.named(write, name, given.as_ptr().cast());
        }
    }

    /// The game's writer of the value's kind: with the dump or the log on, or when the packet has to grow.
    #[cold]
    #[inline(never)]
    fn named(&self, write: Write, name: &'static CStr, value: *const c_void) {
        // SAFETY: `of`'s contract. A writer copies its value, the caller's local, before it returns; the names are
        // terminated statics.
        unsafe {
            let of = self.of.as_ptr().cast();
            write(value, Some(self.writer), of, 0, of, name.as_ptr().cast());
        }
    }

    pub fn f32(&self, name: &'static CStr, value: f32) {
        let bytes = value.to_le_bytes();
        self.write(raw::engine_write_f32, name, bytes, bytes);
    }

    pub fn floats<const N: usize>(&self, name: &'static CStr, values: [f32; N]) {
        values.into_iter().for_each(|value| self.f32(name, value));
    }

    /// A place whole, as the game's writer of one has it (0x301DE0): the same 64 bytes as sixteen floats, in one call.
    pub fn matrix(&self, name: &'static CStr, value: [f32; 16]) {
        self.together(raw::engine_write_matrix, name, value);
    }

    /// Three floats, as the game's writer of them has them (0x81A70): the same 12 bytes, in one call.
    pub fn float3(&self, name: &'static CStr, value: [f32; 3]) {
        self.together(raw::engine_write_float3, name, value);
    }

    /// Floats that the game has one writer for.
    fn together<const N: usize>(&self, write: Write, name: &'static CStr, value: [f32; N]) {
        // SAFETY: the floats' own bytes, which a world has as they lie here; `of`'s contract.
        let written = unsafe { append(self.writer, core::slice::from_raw_parts(value.as_ptr().cast(), 4 * N)) };
        if !written {
            self.named(write, name, value.as_ptr().cast());
        }
    }

    pub fn u32(&self, name: &'static CStr, value: u32) {
        let bytes = value.to_le_bytes();
        self.write(raw::engine_write_u32, name, bytes, bytes);
    }

    pub fn u16(&self, name: &'static CStr, value: u16) {
        let bytes = value.to_le_bytes();
        self.write(raw::engine_write_u16, name, bytes, bytes);
    }

    pub fn time(&self, name: &'static CStr, value: GameTime) {
        self.u32(name, value.0);
    }

    pub fn u8(&self, name: &'static CStr, value: u8) {
        self.write(raw::engine_write_u8, name, [value], [value]);
    }

    /// A yes is FFh in a world (the writer's `neg al` / `sbb al, al`, 0x80FA0), of whatever is no nought.
    pub fn bool(&self, name: &'static CStr, value: bool) {
        self.write(raw::engine_write_bool, name, [if value { 0xFF } else { 0 }], [value.into()]);
    }
}
