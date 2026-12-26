//! Whether a condition holds, asked of what the story remembers and of the match around it.

use crate::doors::DoorNow;
use std::time::Duration;

use mission::cast::Cast;
use mission::condition::{Condition, Level, Quantity, Reading};
use mission::story::{Fires, Happening, Rule};
use mission::words::{Alarm, Alert, Relation};
use mission::{Drawn, Name};

use super::live::LiveRule;
use super::{State, Task};

#[cfg(test)]
mod tests;

/// The match around the story, as it is at this moment.
pub trait World {
    /// What the reading says, but for [`Reading::Radio`], [`Reading::Found`], [`Reading::Stashes`] and [`Reading::Thrown`], which the story knows.
    /// Where it asks whether something is so: 1 or 0.
    fn number(&self, reading: &Reading) -> f64;

    /// How sure of somebody the group is.
    /// How the door of this name stands.
    fn door(&self, door: &Name) -> DoorNow;
    fn alert(&self, group: &Name) -> Alert;

    /// The highest that the group has been told so far.
    fn alarm(&self, group: &Name) -> Alarm;

    fn relation(&self, sides: &[Name; 2]) -> Relation;

    /// Who holds this post now, by his place among the mission's people; None: nobody.
    fn holder(&self, post: &Name) -> Option<usize>;

    /// Whether what this happening leaves is so. Asked only of one that lasts ([`mission::story::Event::lasts`]).
    fn is_so(&self, happening: &Happening) -> bool;

    /// Where the men of the wave of this number stand.
    fn wave(&self, wave: u16) -> WaveMen;
}

/// The men of one wave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaveMen {
    /// Who has been let come and is not dead or gone: in the match or on the way into it.
    pub fighting: usize,
    /// Who waits to be let come.
    pub held: usize,
}

/// Everything that a condition can ask.
pub(super) struct Asked<'a> {
    pub mission: &'a Drawn,
    pub state: &'a State,
    pub world: &'a dyn World,
}

impl Asked<'_> {
    /// Whether this live rule fires if what it waits for comes at this time.
    pub fn may_fire(&self, live: &LiveRule, at: Duration) -> bool {
        self.would_fire(live, at) && self.lacks(live.rule).is_none()
    }

    /// Whether only what the rule's use needs can keep it from firing.
    pub fn would_fire(&self, live: &LiveRule, at: Duration) -> bool {
        let last = self.state.fired.get(&live.at).copied();
        self.is_due(last, live.rule.fires, live.rule.only_if.as_ref(), at)
    }

    /// The key or document that the rule's use needs and the squad has not found.
    pub fn lacks<'r>(&self, rule: &'r Rule) -> Option<&'r Name> {
        rule.needs.as_ref().filter(|thing| !self.state.found.contains(*thing))
    }

    /// Whether what last fired at `last` may fire again at `at`.
    pub fn is_due(
        &self,
        last: Option<Duration>,
        fires: Fires,
        only_if: Option<&Condition>,
        at: Duration,
    ) -> bool {
        let ready = match (last, fires) {
            (None, _) => true,
            (Some(_), Fires::Once | Fires::OnceFromNow) => false,
            (Some(last), Fires::Again(apart)) => at >= last.saturating_add(apart.duration()),
        };
        ready && only_if.is_none_or(|condition| self.holds(condition))
    }

    /// Whether a group that is against the players fights somebody.
    pub fn is_fight(&self) -> bool {
        let foes = self.mission.cast.foes();
        let mut groups = self.mission.cast.groups.iter();
        groups.any(|(name, group)| foes.contains(&group.side) && self.world.alert(name) == Alert::Fighting)
    }

    pub fn holds(&self, condition: &Condition) -> bool {
        match condition {
            Condition::All(parts) => parts.iter().all(|part| self.holds(part)),
            Condition::Any(parts) => parts.iter().any(|part| self.holds(part)),
            Condition::Not(part) => !self.holds(part),
            Condition::Numbers { left, is, right } => {
                is.holds(self.number(left).partial_cmp(&self.number(right)))
            }
            Condition::Alert { group, is, level } => {
                let alert = |group: &Name| self.world.alert(group);
                is.holds(Some(alert(group).cmp(&of(level, alert))))
            }
            Condition::Alarm { group, is, level } => {
                let alarm = |group: &Name| self.world.alarm(group);
                is.holds(Some(alarm(group).cmp(&of(level, alarm))))
            }
            Condition::Relation { sides: [one, other], is } => {
                // What a step of this very round has changed the match does not show yet.
                let changed = self.state.relations.get(&Cast::pair(one, other)).copied();
                changed.unwrap_or_else(|| self.world.relation(&[one.clone(), other.clone()])) == *is
            }
            Condition::Drawn { variant, option } => self.mission.has(variant, option),
            Condition::Answered { question, answer } => self.state.answers.get(question) == answer.as_ref(),
            Condition::Difficulty(level) => self.mission.level() == level,
        }
    }

    pub(super) fn number(&self, quantity: &Quantity) -> f64 {
        match quantity {
            Quantity::Number(number) => *number,
            Quantity::Fact(fact) => self.state.facts[fact] as f64,
            Quantity::Done(task) => self.whether(task, Task::Done),
            Quantity::Failed(task) => self.whether(task, Task::Failed),
            Quantity::RestartsUsed => f64::from(self.state.restarts_used),
            Quantity::Reading(Reading::There(part)) => f64::from(u8::from(self.state.parts.contains_key(part))),
            Quantity::Reading(Reading::Radio(site)) => f64::from(u8::from(has_radio(self.mission, self.state, site))),
            Quantity::Reading(Reading::Lives(target)) => f64::from(self.state.lives[target]),
            Quantity::Reading(Reading::Asked(question)) => {
                f64::from(u8::from(self.state.asked.contains(question)))
            }
            Quantity::Reading(Reading::Found(thing)) => f64::from(u8::from(self.state.found.contains(thing))),
            Quantity::Reading(Reading::Stashes) => {
                let is_stash = |name: &&Name| self.mission.finds[*name].is_stash();
                self.state.found.iter().filter(is_stash).count() as f64
            }
            Quantity::Reading(Reading::Thrown(thing)) => f64::from(u8::from(self.state.thrown.contains(thing))),
            Quantity::Reading(reading) => self.world.number(reading),
        }
    }

    fn whether(&self, task: &Name, is: Task) -> f64 {
        f64::from(u8::from(self.state.tasks[task] == is))
    }
}

pub(super) fn has_radio(mission: &Drawn, state: &State, site: &Name) -> bool {
    mission.map.sites[site].radio.is_some() && !state.cut_radios.contains(site)
}

fn of<T: Copy>(level: &Level<T>, group: impl Fn(&Name) -> T) -> T {
    match level {
        Level::Is(level) => *level,
        Level::Of(other) => group(other),
    }
}
