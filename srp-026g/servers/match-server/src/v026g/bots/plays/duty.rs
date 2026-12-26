//! What a man of a mission does while nothing is wrong, as the mission has it (`Bots::give_duty`).

use mission_run::refuge;

use super::Ctx;
use super::carry::Carry;
use super::follow::Follow;
use super::intercept::Hunt;
use super::lead::Lead;
use super::round::Round;
use super::sentry::Post;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Duty {
    /// He stands at his post (`Sentry`).
    Post(Post),
    /// He goes round (`Round`).
    Round(Round),
    /// He goes with the players (`Follow`).
    Follow(Follow),
    /// He goes before the players (`Lead`).
    Lead(Lead),
    /// He carries a thing of the mission (`Carry`).
    Carry(Carry),
    /// He lies in wait at his post (`Sentry`): crouched there, with no shot, and deaf to what goes on.
    LieInWait(Post),
    /// He goes for whoever carries a thing of the mission (`Intercept`), in a fight too.
    Hunt(Hunt),
    /// He goes to the very spot at which he makes a motion with another, and faces him (`Sentry`).
    Meet(Post),
}

/// Whether a man who is not to fight goes low here: an enemy is near enough to hear him or to make him out.
pub(super) fn goes_low(cx: &Ctx) -> bool {
    let enemies = cx.view.enemies_of(cx.me.side).filter(|enemy| enemy.alive);
    refuge::goes_low(cx.me.feet.to_array(), enemies.map(|enemy| enemy.feet.to_array()))
}

/// What a man who goes with the players does once their enemies are alarmed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum InAFight {
    /// He fights at their side.
    #[default]
    Joins,
    /// He never fires: he gets down when the fire comes near him, and goes on when the way is clear.
    KeepsOut,
}

/// What a player has told a man who goes with them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Told {
    /// Nothing, or to come along: he does his duty.
    #[default]
    ToCome,
    /// To wait where he is.
    ToWait,
}

impl Duty {
    /// The bot's, while nothing else has it stop.
    pub(super) fn now<'a>(cx: &Ctx<'a>) -> Option<&'a Self> {
        cx.bot.duty.filter(|_| cx.bot.errand.is_none())
    }

    pub(in super::super) fn post(&self) -> Option<&Post> {
        match self {
            Self::Post(post) | Self::LieInWait(post) | Self::Meet(post) => Some(post),
            Self::Round(_) | Self::Follow(_) | Self::Lead(_) | Self::Carry(_) | Self::Hunt(_) => None,
        }
    }

    pub(in super::super) fn round(&self) -> Option<&Round> {
        match self {
            Self::Round(round) => Some(round),
            Self::Post(_) | Self::Follow(_) | Self::Lead(_) | Self::Carry(_) | Self::LieInWait(_) | Self::Hunt(_) | Self::Meet(_) => None,
        }
    }

    pub(super) fn follow(&self) -> Option<Follow> {
        match self {
            Self::Follow(follow) => Some(*follow),
            Self::Post(_) | Self::Round(_) | Self::Lead(_) | Self::Carry(_) | Self::LieInWait(_) | Self::Hunt(_) | Self::Meet(_) => None,
        }
    }

    pub(in super::super) fn in_a_fight(&self) -> InAFight {
        match self {
            Self::Lead(lead) => lead.in_a_fight,
            // Whoever is sent for a thing never walks into a fight for it.
            Self::Carry(_) => InAFight::KeepsOut,
            Self::Post(_) | Self::Round(_) | Self::Follow(_) | Self::LieInWait(_) | Self::Hunt(_) | Self::Meet(_) => InAFight::Joins,
        }
    }

    pub(super) fn lead(&self) -> Option<&Lead> {
        match self {
            Self::Lead(lead) => Some(lead),
            Self::Post(_) | Self::Round(_) | Self::Follow(_) | Self::Carry(_) | Self::LieInWait(_) | Self::Hunt(_) | Self::Meet(_) => None,
        }
    }

    pub(in super::super) fn lies_in_wait(&self) -> bool {
        matches!(self, Self::LieInWait(_))
    }
}
