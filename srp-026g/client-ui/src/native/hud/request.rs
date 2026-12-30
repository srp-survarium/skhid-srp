//! What the HUD asks of the game.
#![forbid(unsafe_code)]
use crate::Value;
use crate::native::game::Sound;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Request {
    Play(Sound),
}

impl Request {
    pub fn name(self) -> &'static str {
        match self {
            Self::Play(_) => Sound::CALL,
        }
    }

    pub fn arguments(self) -> Vec<Value> {
        match self {
            Self::Play(sound) => vec![sound.argument()],
        }
    }
}
