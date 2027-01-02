//! What a part of ours writes into a world: each value by the game's own writer of its kind, which takes its name too, for
//! the dump of a world that is not the others'.

use core::ffi::{CStr, c_void};
use core::marker::PhantomData;

use engine_math::GameTime;

use super::hook::Thread;
use crate::raw;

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

    fn write<T>(&self, write: Write, name: &'static CStr, value: T) {
        // SAFETY: `of`'s contract. A writer copies its value, a local, before it returns; the names are terminated statics.
        unsafe {
            let of = self.of.as_ptr().cast();
            write((&raw const value).cast(), Some(self.writer), of, 0, of, name.as_ptr().cast());
        }
    }

    pub fn f32(&self, name: &'static CStr, value: f32) {
        self.write(raw::engine_write_f32, name, value);
    }

    pub fn floats<const N: usize>(&self, name: &'static CStr, values: [f32; N]) {
        values.into_iter().for_each(|value| self.f32(name, value));
    }

    /// A place whole, by the game's writer of one (0x301DE0): the same 64 bytes as sixteen floats, in one call.
    pub fn matrix(&self, name: &'static CStr, value: [f32; 16]) {
        self.write(raw::engine_write_matrix, name, value);
    }

    /// Three floats by the game's writer of them (0x81A70): the same 12 bytes, in one call.
    pub fn float3(&self, name: &'static CStr, value: [f32; 3]) {
        self.write(raw::engine_write_float3, name, value);
    }

    pub fn u32(&self, name: &'static CStr, value: u32) {
        self.write(raw::engine_write_u32, name, value);
    }

    pub fn u16(&self, name: &'static CStr, value: u16) {
        self.write(raw::engine_write_u16, name, value);
    }

    pub fn time(&self, name: &'static CStr, value: GameTime) {
        self.u32(name, value.0);
    }

    pub fn u8(&self, name: &'static CStr, value: u8) {
        self.write(raw::engine_write_u8, name, value);
    }

    pub fn bool(&self, name: &'static CStr, value: bool) {
        self.write(raw::engine_write_bool, name, value);
    }
}
