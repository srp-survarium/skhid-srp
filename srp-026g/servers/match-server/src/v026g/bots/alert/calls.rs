//! What a man calls out to his mates. Until he does, what he knows is his own.

use super::{News, Sign, Where};

/// What a man has to tell, and the place he means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trouble {
    pub(crate) news: News,
    pub(crate) at: Where,
}

/// What a man calls out. How far a call carries is not his to know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Call {
    /// He goes to look into this.
    Look(Sign),
    /// There was nothing.
    Nothing(Sign),
    /// His first shot at an enemy is this call too.
    Trouble(Trouble),
}

impl Trouble {
    pub(super) fn or_graver(self, other: Self) -> Self {
        if other.news >= self.news { other } else { self }
    }
}
