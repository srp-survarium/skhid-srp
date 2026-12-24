//! What a man of a mission does while nothing is wrong, as the mission has it (`Bots::give_duty`).

use super::round::Round;
use super::sentry::Post;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Duty {
    /// He stands at his post (`Sentry`).
    Post(Post),
    /// He goes round (`Round`).
    #[cfg_attr(not(test), expect(dead_code, reason = "no match gives a round yet"))]
    Round(Round),
}

impl Duty {
    pub(super) fn post(&self) -> Option<&Post> {
        match self {
            Self::Post(post) => Some(post),
            Self::Round(_) => None,
        }
    }

    pub(super) fn round(&self) -> Option<&Round> {
        match self {
            Self::Round(round) => Some(round),
            Self::Post(_) => None,
        }
    }
}
