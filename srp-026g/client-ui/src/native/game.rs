//! What every movie with controls asks of the game.
#![forbid(unsafe_code)]
use crate::Value;

/// The interface's sounds, by their place in the game's own list. The host
/// lets each movie play those it had, and a test of the movie's requests
/// holds that (`src/game`, `src/login.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
#[allow(dead_code, reason = "the parts of the lobby and the HUD in work")]
pub(super) enum Sound {
    Click = 0,
    Hover = 1,
    PlayPressed = 2,
    PlayReleased = 3,
    Type = 4,
    ChatLine = 5,
    Invitation = 6,
    Erase = 8,
    DrawerOut = 9,
    DrawerIn = 10,
    /// Freeze Tag: the viewed player froze.
    Frozen = 12,
    /// A dialog opens.
    Message = 13,
    PerkMoved = 14,
    MatchFound = 15,
    SquadPanel = 16,
    MissionsPanel = 17,
    SignedIn = 18,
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
#[allow(dead_code, reason = "the parts of the lobby in work")]
pub(super) enum Cursor {
    #[default]
    Arrow = 1,
    Button = 2,
    OpenHand = 3,
    Grab = 4,
    Rotate = 5,
    IBeam = 6,
    Move = 7,
    ResizeRight = 8,
    ResizeLeft = 9,
    Add = 10,
    Remove = 11,
    Wait = 12,
}

impl Cursor {
    pub const CALL: &str = "set_mouse_cursor";

    pub fn argument(self) -> Value {
        Value::Number(f64::from(self as u8))
    }
}
