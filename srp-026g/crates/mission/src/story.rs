//! What happens in a mission: its stages, their rules, and the steps that a rule or a talk takes.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::words::TaskVerb;
use crate::{Arrival, Name, Place, Played, Seconds, Speaker, Spot, Who};

/// Something that is asked of the players.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Objective {
    /// Its place in the list of all, the lowest first.
    pub order: i64,
    /// The line at the top of the screen while it is the present one.
    pub goal: String,
}

/// A part of the story. Its rules are live while it is the present stage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    pub goal: Option<Goal>,
    /// From top to bottom, as they are asked.
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    pub objective: Name,
    /// Where its pin stands.
    pub marker: Option<Place>,
}

/// On this event, if this holds, these steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Where it begins in the file of its stage.
    pub line: u32,
    pub on: Event,
    pub only_if: Option<Condition>,
    pub fires: Fires,
    pub steps: Vec<Step>,
}

/// How often a rule fires, and whether what was before its stage counts for it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fires {
    /// What is already so as the stage begins counts, too.
    Once,
    /// Only what happens from the stage's beginning on counts.
    OnceFromNow,
    /// Each time from the stage's beginning on, but not sooner than so long after the last.
    Again(Seconds),
}

/// Everything but a [`Happening`] is made by the story itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    /// The stage has begun.
    Entered,
    /// This clock has run out.
    Timer(Name),
    /// It has become true.
    When(Condition),
    /// So long since the story last moved on.
    NoProgress(Seconds),
    Happening(Happening),
}

/// Something that happens in the match around the story.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Happening {
    /// A player comes into this area.
    Enter(Name),
    /// A player holds the use key at it.
    Use {
        spot: Spot,
        /// None: as long as every use takes.
        hold: Option<Seconds>,
        /// What he reads there. None: the word that the panel has for a man, a thing or a crate.
        prompt: Option<String>,
    },
    /// A member of this group has seen a player and told it.
    Seen(Name),
    /// It has ended.
    Done(Played),
}

/// Everything but a [`Deed`] is done by the story itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Step {
    Goto(Name),
    Win,
    /// The mission is lost, and why.
    Fail(String),
    Set {
        fact: Name,
        value: i64,
    },
    /// The fact goes up or down.
    Add {
        fact: Name,
        by: i64,
    },
    /// Starts this clock, anew if it runs.
    Timer {
        clock: Name,
        runs: Seconds,
    },
    /// Stops this clock, if it runs.
    Cancel(Name),
    Objective {
        objective: Name,
        verb: TaskVerb,
    },
    Deed(Deed),
}

/// What the story has others do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Deed {
    /// A line under the goal.
    Hint(String),
    Say {
        speaker: Speaker,
        line: String,
    },
    Talk(Name),
    /// They get bodies now; None: at an entry that nobody sees.
    Bring {
        who: Who,
        at: Option<Arrival>,
    },
    /// Instead of their daily life, until the next order or a release.
    Order {
        who: Who,
        order: Order,
    },
    Release(Who),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    /// Go to this point and stay.
    Stay(Name),
    Follow(Who),
}
