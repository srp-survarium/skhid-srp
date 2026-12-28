//! What a man calls out to his mates. Until he does, what he knows is his own.

use super::super::view::Place;
use super::{News, Sign, Time, Where};

/// One thing that a man has to tell, and the place he means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trouble {
    pub(crate) news: News,
    pub(crate) at: Where,
}

impl News {
    /// Whether it says all that `other` does: the same, or something graver of the same mate.
    pub(super) fn covers(self, other: Self) -> bool {
        self == other || self > other && self.mate().is_some() && self.mate() == other.mate()
    }

    /// Whom of his group it is about. None: it is of an enemy.
    pub(crate) fn mate(self) -> Option<Place> {
        match self {
            Self::Missed(mate) | Self::Body(mate) | Self::ManDown(mate) => Some(mate),
            Self::ShotAt | Self::Enemy => None,
        }
    }
}

/// What a man calls out. How far a call carries is not his to know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Call {
    /// He goes to look into this.
    Look(Sign),
    /// He sets out after a silent group, and is back by then or says what keeps him.
    Goes { to: Where, until: Time },
    /// He has looked into this, and there was nothing.
    Nothing(Sign),
    /// He looks no farther: something else calls him.
    BreaksOff,
    /// His first shot at an enemy is this call too.
    Trouble(Trouble),
}
