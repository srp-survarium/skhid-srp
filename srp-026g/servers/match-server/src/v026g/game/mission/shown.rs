//! The targets that the world of a mission's match shows: the points of damage that the games' worlds say each has
//! taken, for the story, and what the games are told to show of it once the story has destroyed it.

use mission::{Drawn, Name};
use mission_rule::{Command, SceneryRow, State, Tables};

use crate::v026g::bots::view::SparedThing;
use crate::v026g::missions::{shown_targets, tables_of};

/// A sum that has grown by more than this has gone back instead: the world is of a game that computed it anew.
const MOST_GROWTH: u16 = u16::MAX / 2;

struct Shown {
    target: Name,
    row: SceneryRow,
    /// The sum over all shooters that the last world showed.
    sum: u16,
    /// The games have been told to show it destroyed.
    turned: bool,
    spared: Option<SparedThing>,
}

pub(super) struct ShownTargets {
    /// None: the mission's match has no tables, and no world of it is read.
    tables: Option<Tables>,
    things: Vec<Shown>,
    /// The run that the sums are of.
    restarts: u8,
    /// What has been taken and the story not yet heard of.
    taken: Vec<(Name, u32)>,
}

impl ShownTargets {
    pub(super) fn of(mission: &Drawn) -> ShownTargets {
        let shown = shown_targets(mission).into_iter();
        let things = shown.map(|shown| Shown { target: shown.name, row: shown.row, sum: 0, turned: false, spared: shown.spared });
        ShownTargets { tables: tables_of(mission).ok(), things: things.collect(), restarts: 0, taken: Vec::new() }
    }

    /// The rule of a world that the match trusts.
    pub(super) fn seen(&mut self, rule: &State) {
        let Some(tables) = &self.tables else { return };
        // A world of a run that is over tells nothing of the one that is played.
        if rule.restarts() < self.restarts {
            return;
        }
        if rule.restarts() > self.restarts {
            self.restarts = rule.restarts();
            self.things.iter_mut().for_each(|thing| (thing.sum, thing.turned) = (0, false));
            self.taken.clear();
        }
        for thing in &mut self.things {
            let Some(sums) = rule.hits(tables, thing.row) else { continue };
            let sum = sums.iter().fold(0u16, |all, &one| all.wrapping_add(one));
            let grown = sum.wrapping_sub(thing.sum);
            if (1..=MOST_GROWTH).contains(&grown) {
                thing.sum = sum;
                self.taken.push((thing.target.clone(), u32::from(grown)));
            }
        }
    }

    /// What the targets have taken since the last call.
    pub(super) fn take(&mut self) -> Vec<(Name, u32)> {
        std::mem::take(&mut self.taken)
    }

    /// The things that stand now and that the bots of their own sides spare.
    pub(super) fn spared(&self, is_destroyed: impl Fn(&Name) -> bool) -> Vec<SparedThing> {
        let standing = self.things.iter().filter(|thing| !is_destroyed(&thing.target));
        standing.filter_map(|thing| thing.spared).collect()
    }

    /// What the games are to be told now.
    pub(super) fn turns(&mut self, is_destroyed: impl Fn(&Name) -> bool) -> Vec<Command> {
        let changed = self.things.iter_mut().filter(|thing| is_destroyed(&thing.target) != thing.turned);
        let turns = changed.map(|thing| {
            thing.turned = !thing.turned;
            Command::Turn { row: thing.row, turned: thing.turned }
        });
        turns.collect()
    }
}

#[cfg(test)]
mod tests;
