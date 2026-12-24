//! Who and what a line of a mission can speak of. A name in a [`Name`] may be an alias, which stands for what the
//! option that was drawn says.

use serde::{Deserialize, Serialize};

use crate::Name;

/// A character, a group, a side or all players.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    Humans,
    Character(Name),
    Company(Company),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Company {
    Group(Name),
    Side(Name),
}

/// Whose line it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speaker {
    Radio,
    Character(Name),
}

/// Somewhere a player can stand by or look at.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Spot {
    Point(Name),
    Character(Name),
    Crate(Name),
    Thing(Name),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// Where the player is who is nearest to whatever the place is for.
    NearestHuman,
    At(Spot),
}

/// Where somebody gets a body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arrival {
    Point(Name),
    /// At one of its entries.
    Site(Name),
}

/// Something that plays for the players and ends.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Played {
    Talk(Name),
    Scene(Name),
    Cutscene(Name),
}

/// What a death that the story does not survive does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeadEnd {
    /// From the last checkpoint.
    Restart,
    /// The mission is lost.
    Fail,
    Stage(Name),
}
