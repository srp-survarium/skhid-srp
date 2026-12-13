//! The game's command line as the engine keeps it: the text after the
//! program's name, which vostok::command_line::initialize (0xDE300) copies
//! from `GetCommandLineA` into the image's buffer_string
//! (`raw::image::command_line`, its buffer at 0xA7DDDC) once at the start,
//! before any hook runs, and the engine's keys are parsed from
//! (iterate_keys 0xDF020; `docs/notes/client_patch.md` 3.27).

use super::hook::Thread;
use crate::raw;

/// The command line's bytes, as the engine wrote them at the start.
pub fn read(_: &Thread) -> &'static [u8] {
    let text = raw::image::command_line();
    // SAFETY: the image's own buffer_string, whose begin..end are the bytes
    // 0xDE300 wrote (its end at 0xDE4A0) before any hook ran; nothing writes
    // it after, so they stay as they are for the process's life.
    unsafe {
        let begin = text.begin();
        core::slice::from_raw_parts(begin, text.end().offset_from_unsigned(begin))
    }
}
