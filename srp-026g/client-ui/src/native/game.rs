//! What every movie with controls asks of the game.
#![forbid(unsafe_code)]
use crate::Value;

/// The interface's sounds, by their place in the game's own list. The host
/// lets each movie play those it had, and a test of the movie's requests
/// holds that (`src/game`, `src/login.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(super) enum Sound {
    Click = 0,
    Hover = 1,
    Type = 4,
    Erase = 8,
    Message = 13,
}

impl Sound {
    pub const CALL: &str = "sound_play";

    pub fn argument(self) -> Value {
        Value::Number(f64::from(self as u8))
    }
}

/// The pointer's picture, by its frame in the cursor's movie.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub(super) enum Cursor {
    #[default]
    Arrow = 1,
    Button = 2,
    IBeam = 6,
}

impl Cursor {
    pub const CALL: &str = "set_mouse_cursor";

    pub fn argument(self) -> Value {
        Value::Number(f64::from(self as u8))
    }
}
