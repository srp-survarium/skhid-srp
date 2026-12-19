//! The shooting range desk's menus over the match (`docs/notes/shooting-range-desk.md`, 2.9): the
//! lobby movie's weapon lists and sandbox shown into the game world's scene in a desk mode, its own
//! input handler before the game world's, closed by Esc, Use, a pick, the player's death and the
//! match's end. Not built yet: Use at the desk is logged and opens nothing.
#![forbid(unsafe_code)]

use crate::vostok::log::{self, Piece::Text};
use crate::vostok::Thread;

/// Use at the desk (`range_desk::on_input_end`): the menus opened on the build in hand.
pub fn open(thread: &Thread) {
    log::refusal(thread, &[Text("range desk: Use at the desk: the menus over the match are not built yet (nothing opens)")]);
}
