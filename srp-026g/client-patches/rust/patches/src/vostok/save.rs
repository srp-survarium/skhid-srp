//! What is saved of a world, by the game's own writers: they are given each value's name for the dump of a world that is not
//! the others'.

use core::ffi::{CStr, c_void};

use crate::raw;

pub(super) struct Writer {
    raw: Option<raw::BufferWriter>,
    /// Who writes.
    who: &'static CStr,
}

impl Writer {
    /// # Safety
    /// `raw` is a world's writer that lives while this does.
    pub(super) unsafe fn of(raw: Option<raw::BufferWriter>, who: &'static CStr) -> Writer {
        Writer { raw, who }
    }

    fn who(&self) -> *const u8 {
        self.who.as_ptr().cast()
    }

    pub(super) fn u8(&self, name: &CStr, value: u8) {
        // SAFETY: a live writer; it copies its value, a local, before it returns, and the names are terminated statics.
        unsafe { raw::engine_write_u8((&raw const value).cast(), self.raw, self.who(), 0, self.who(), name.as_ptr().cast()) }
    }

    pub(super) fn bool(&self, name: &CStr, value: bool) {
        let value = u8::from(value);
        // SAFETY: as `u8`.
        unsafe { raw::engine_write_bool((&raw const value).cast(), self.raw, self.who(), 0, self.who(), name.as_ptr().cast()) }
    }

    pub(super) fn u16(&self, name: &CStr, value: u16) {
        let writer = self.raw.map_or(core::ptr::null_mut(), |writer| writer.address() as usize as *mut c_void);
        // SAFETY: as `u8`.
        unsafe { raw::engine_write_u16((&raw const value).cast(), writer, self.who(), 0, self.who(), name.as_ptr().cast()) }
    }

    pub(super) fn u32(&self, name: &CStr, value: u32) {
        // SAFETY: as `u8`.
        unsafe { raw::engine_write_u32((&raw const value).cast(), self.raw, self.who(), 0, self.who(), name.as_ptr().cast()) }
    }

    pub(super) fn f32(&self, name: &CStr, value: f32) {
        // SAFETY: as `u8`.
        unsafe { raw::engine_write_f32((&raw const value).cast(), self.raw, self.who(), 0, self.who(), name.as_ptr().cast()) }
    }
}
