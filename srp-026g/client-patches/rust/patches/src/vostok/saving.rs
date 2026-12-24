//! What a part of ours writes into a world: each value by the game's own writer of its kind, which takes its name too, for
//! the dump of a world that is not the others'.

use core::ffi::{CStr, c_void};
use core::marker::PhantomData;

use engine_math::GameTime;

use super::hook::Thread;
use crate::raw;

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
