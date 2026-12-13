//! The game's command line as the engine keeps it: the text after the
//! program's name, which vostok::command_line::initialize (0xDE300) copies
//! from `GetCommandLineA` into the image's buffer_string
//! (`raw::image::command_line`, its 4 KiB at 0xA7DDDC) once at the start,
//! before any hook runs, and the engine's keys are parsed from
//! (iterate_keys 0xDF020; `docs/notes/client_patch.md` 3.27).

use super::hook::Thread;
use crate::raw;

/// The buffer's room (0xA7DDDC to its capacity end 0xA7EDDC).
const ROOM: usize = 0x1000;

/// A copy of the command line.
pub struct CommandLine {
    bytes: [u8; ROOM],
    len: usize,
}

impl CommandLine {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// The command line, copied.
pub fn read(_: &Thread) -> CommandLine {
    let mut line = CommandLine { bytes: [0; ROOM], len: 0 };
    let text = raw::image::command_line();
    // SAFETY: a static buffer_string of the image whose begin is its 4 KiB
    // buffer and whose end is within it (0xDE300 copies at most the 4 KiB
    // GetCommandLineA's converter gives, 0x12780, and writes nothing after
    // the start); its bytes from begin to end are read, at most ROOM.
    unsafe {
        let (begin, end) = (text.begin(), text.end());
        let len = (end as usize).saturating_sub(begin as usize).min(ROOM);
        core::ptr::copy_nonoverlapping(begin, line.bytes.as_mut_ptr(), len);
        line.len = len;
    }
    line
}
