//! What a mission is beside its story: its card, its players, its facts and what is drawn at its start.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::names::{Asks, NameKind, all};
use crate::{Metres, Name, Seconds, Text};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Head {
    pub name: Name,
    pub version: i64,
    /// Its name on the card and in Tab.
    pub title: Text,
    /// The story on the card.
    pub about: Text,
    pub map: String,
    pub humans: Humans,
    /// Then the mission is lost.
    pub time_limit: Seconds,
    /// How often the squad may start again from a checkpoint.
    pub restarts: i64,
    /// The respawn group where the players begin.
    pub start: Name,
    /// The light of the sky the mission begins with; none: the map's own day.
    pub light: Option<Name>,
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
    /// A named friend farther than this from a player is left behind for him, and his name shows him where. None:
    /// [`LEFT_BEHIND`].
    pub left_behind: Option<Metres>,
    /// Story outcomes evaluated and shown on the results screen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outcomes: Vec<Outcome>,
}

/// One replay-relevant story outcome shown on the results screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub label: Text,
    pub condition: Condition,
    pub good: Text,
    pub other: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
}

/// The distance from which a friend is left behind where a mission says none, in metres.
pub const LEFT_BEHIND: f64 = 25.0;

impl Head {
    pub fn left_behind_metres(&self) -> f64 {
        self.left_behind.map_or(LEFT_BEHIND, |metres| metres.0)
    }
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

impl Head {
    /// The longest that it can be played. A restart sets the mission's clock back to the checkpoint, so the squad has at
    /// most the whole time limit again.
    pub fn longest(&self) -> Seconds {
        let tries = self.restarts + 1;
        Seconds(tries as f64 * self.time_limit.0)
    }
}

impl Asks for Head {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Head {
            name: _,
            version: _,
            title,
            about,
            map: _,
            humans: _,
            time_limit: _,
            restarts: _,
            start,
            light,
            difficulties,
            distances: _,
            facts: _,
            // What an alias stands for is looked up where the alias asks for it.
            variants: _,
            stages,
            tracks,
            bonus: _,
            left_behind: _,
            outcomes,
        } = self;
        title.asks(each);
        about.asks(each);
        each(NameKind::RespawnGroup, start);
        light.iter_mut().for_each(|light| each(NameKind::Light, light));
        all(NameKind::Difficulty, difficulties, each);
        all(NameKind::Stage, stages, each);
        all(NameKind::Track, tracks, each);
        for outcome in outcomes {
            outcome.label.asks(each);
            outcome.condition.asks(each);
            outcome.good.asks(each);
            outcome.other.asks(each);
            if let Some(when) = &mut outcome.when {
                when.asks(each);
            }
        }
    }
}

impl Variant {
    /// What this alias stands for with each option; None: the options do not give it.
    pub(crate) fn things(&self, alias: &Name) -> Option<Vec<&Name>> {
        let things = self.options.iter().map(|option| {
            let mut aliases = option.aliases.iter();
            let own = aliases.find(|own| own.name == *alias)?;
            Some(&own.names)
        });
        let things: Vec<_> = things.collect::<Option<_>>()?;
        (!things.is_empty()).then_some(things)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Seconds, kept_mission};

    #[test]
    fn every_restart_may_take_the_whole_time_again() {
        let mut head = kept_mission().head;
        head.time_limit = Seconds(1020.0);
        let mut longest = |restarts| {
            head.restarts = restarts;
            head.longest()
        };
        assert_eq!([0, 2].map(&mut longest), [Seconds(1020.0), Seconds(3060.0)]);
    }
}
