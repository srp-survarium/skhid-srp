//! What the HUD asks of the game. A screen has no way to ask yet, so each
//! ends at `Unwritten::Requests`.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Request {
    /// `sound_play`.
    Play(Sound),
}

/// The game's sounds, by their number there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sound {
    /// The viewed player froze.
    Frozen = 12,
}
