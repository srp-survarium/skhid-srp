//! How far a word goes among the bots of one scope ([`Scope`]). What a scope knows is there for all its bots
//! ([`super::TeamKnowledge`]). What goes into a bot's own memory or turns his head because a mate told him is a word, and who hears it is
//! asked here and nowhere else.

use mapdata::Vec3;

use crate::v026g::bots::side::{Part, Scope};
use crate::v026g::bots::tuning::AlertTuning;

/// What one bot has the others know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Word {
    /// An enemy he sees or hears.
    Callout,
    /// The kill feed's: a mate died here, and by whom.
    Death,
    /// The kill feed's too: a foe died.
    FoeDown,
    /// He was hit, and from that way.
    ShotFrom,
    /// What a man of a mission's group calls out (`alert::Call`).
    Call,
}

/// Who hears a word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reach {
    /// All the bots of the scope, wherever they are.
    Scope,
    /// Those within `within_m` of where it was said, walls or not.
    Shout { from: Vec3, within_m: f32 },
    /// None of them: each has to see or hear it himself.
    Nobody,
}

impl Reach {
    /// Whether a bot of the scope at `ear` hears it.
    pub(crate) fn reaches(self, ear: Vec3) -> bool {
        match self {
            Self::Scope => true,
            Self::Shout { from, within_m } => (ear - from).length() <= within_m,
            Self::Nobody => false,
        }
    }
}

/// By what the bots of a scope tell each other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Telling {
    /// The radio and the kill feed: all of them hear every word. A player alone shares its scope with nobody.
    #[default]
    Radio,
    /// The voice alone, which carries `shout_m`: what one man senses stays his own until he shouts, and a mate who falls unseen is not
    /// known to be dead.
    Voice { shout_m: f32 },
}

impl Telling {
    /// How the bots of `scope` do: a whole side by radio, the men of a group by voice.
    pub(crate) fn of(scope: Scope, tuning: &AlertTuning) -> Self {
        match scope.part() {
            Part::Whole => Self::Radio,
            Part::Group(_) => Self::Voice { shout_m: tuning.shout_m.get() },
        }
    }

    /// Who hears `word`, said at `from`.
    pub(crate) fn reach(self, word: Word, from: Vec3) -> Reach {
        match (self, word) {
            (Self::Radio, _) => Reach::Scope,
            (Self::Voice { .. }, Word::Callout | Word::Death | Word::FoeDown) => Reach::Nobody,
            (Self::Voice { shout_m }, Word::ShotFrom | Word::Call) => Reach::Shout { from, within_m: shout_m },
        }
    }
}
