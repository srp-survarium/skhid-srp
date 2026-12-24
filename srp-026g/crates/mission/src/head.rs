//! What a mission is beside its story: its card, its players, its facts and what is drawn at its start.

use serde::{Deserialize, Serialize};

use crate::{Metres, Name, Seconds};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Head {
    pub name: Name,
    pub version: i64,
    /// Its name on the card and in Tab.
    pub title: String,
    /// The story on the card.
    pub about: String,
    pub map: String,
    pub humans: Humans,
    /// Then the mission is lost.
    pub time_limit: Seconds,
    /// How often the squad may start again from a checkpoint.
    pub restarts: i64,
    /// The respawn group where the players begin.
    pub start: Name,
    /// The levels offered.
    pub difficulties: Vec<Name>,
    pub distances: Option<Distances>,
    pub facts: Vec<Fact>,
    pub variants: Vec<Variant>,
    /// The stages of the main line, the first one first.
    pub stages: Vec<Name>,
    /// The side tracks that run from the start.
    pub tracks: Vec<Name>,
    /// Silver on top of what a match against bots pays.
    pub bonus: Option<i64>,
}

/// How many may play it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Humans {
    pub least: i64,
    pub most: i64,
}

/// Who gets a body.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Distances {
    pub near: Option<Metres>,
    pub far: Option<Metres>,
    /// The bodies owed to each player's surroundings.
    pub floor: Option<i64>,
}

/// A whole number the mission keeps; `min <= start <= max`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    pub name: Name,
    pub start: i64,
    pub min: i64,
    pub max: i64,
}

/// One of its options is drawn when the match starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variant {
    pub name: Name,
    pub options: Vec<Choice>,
}

/// An option of a variant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub name: Name,
    /// None: as often as the others.
    pub weight: Option<i64>,
    pub aliases: Vec<Alias>,
}

/// Another name for a thing, while its option is the one drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alias {
    pub name: Name,
    pub names: Name,
}
