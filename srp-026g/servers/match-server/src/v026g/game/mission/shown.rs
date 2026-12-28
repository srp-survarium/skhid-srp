//! The targets that the world of a mission's match shows: the points of damage that the games' worlds say each has
//! taken, for the story, and what the games are told to show of it once the story has destroyed it.

use std::sync::Arc;

use mapdata::Vec3;
use mission::map::Position;
use mission::words::Relation;
use mission::{Drawn, Name};
use mission_rule::{Command, RANKED_PLAYERS, SHOOTERS, SceneryRow, State, Tables, grown};

use crate::v026g::bots::side::Side;
use crate::v026g::bots::view::{SparedThing, ThingStrike};
use crate::v026g::missions::bots::side_of;
use crate::v026g::missions::shown_targets;

/// A thing of the squad's that fire hurts, and what a world shows of the players' fire on it.
pub(super) struct SquadThingSeen<'a> {
    pub name: &'a Name,
    /// Its point on the map.
    pub at: Position,
    /// The points of all its lives together.
    pub life: u16,
    /// The points of damage that each player has done to it, by rank.
    pub points: [u16; RANKED_PLAYERS],
}

struct Shown {
    target: Name,
    /// Where it stands and the points of its whole life, if it is the squad's own and fire hurts it.
    squads: Option<(Position, u16)>,
    row: SceneryRow,
    /// The sum over all shooters that the last world showed.
    sum: u16,
    /// The games have been told to show it destroyed.
    turned: bool,
    spared: Option<SparedThing>,
    foot: Vec3,
    /// The players' part of `sum`.
    players_sum: u16,
}

pub(super) struct ShownTargets {
    /// None: the mission's match has no tables, and no world of it is read.
    tables: Option<Arc<Tables>>,
    things: Vec<Shown>,
    /// The run that the sums are of.
    restarts: u8,
    /// What has been taken and the story not yet heard of.
    taken: Vec<(Name, u32)>,
    /// Where the players' fire has reached a thing and the bots have not yet heard of it.
    struck: Vec<Vec3>,
    players: Side,
}

impl ShownTargets {
    /// `tables`: those of the mission's match.
    pub(super) fn of(mission: &Drawn, tables: Option<Arc<Tables>>) -> ShownTargets {
        let shown = shown_targets(mission).into_iter();
        let things = shown.map(|shown| {
            let squads = squads(mission, &shown.name);
            let (row, spared, foot) = (shown.row, shown.spared, shown.foot);
            Shown { target: shown.name, squads, row, sum: 0, turned: false, spared, foot, players_sum: 0 }
        });
        ShownTargets {
            tables,
            things: things.collect(),
            restarts: 0,
            taken: Vec::new(),
            struck: Vec::new(),
            players: side_of(&mission.cast, &mission.cast.players),
        }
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
            self.things.iter_mut().for_each(|thing| (thing.sum, thing.players_sum, thing.turned) = (0, 0, false));
            self.taken.clear();
            self.struck.clear();
        }
        for thing in &mut self.things {
            let Some(sums) = rule.hits(tables, thing.row) else { continue };
            let total = |sums: &[u16]| sums.iter().fold(0u16, |all, &one| all.wrapping_add(one));
            let taken = grown(&mut thing.sum, total(&sums));
            if taken > 0 {
                self.taken.push((thing.target.clone(), u32::from(taken)));
            }
            // The last sum is of everyone who is no player.
            if grown(&mut thing.players_sum, total(&sums[..SHOOTERS - 1])) > 0 {
                self.struck.push(thing.foot);
            }
        }
    }

    /// The squad's own things as this world shows them.
    pub(super) fn squad_things<'a>(&'a self, rule: &'a State) -> impl Iterator<Item = SquadThingSeen<'a>> {
        let tables = self.tables.as_ref();
        self.things.iter().filter_map(move |thing| {
            let ((at, life), sums) = (thing.squads?, rule.hits(tables?, thing.row)?);
            let points = std::array::from_fn(|rank| sums[rank]);
            Some(SquadThingSeen { name: &thing.target, at, life, points })
        })
    }

    /// What the targets have taken since the last call.
    pub(super) fn take(&mut self) -> Vec<(Name, u32)> {
        std::mem::take(&mut self.taken)
    }

    /// The hits of the players since the last call, as the bots are to hear them at `time` of their clock.
    pub(super) fn take_struck(&mut self, time: u32) -> Vec<ThingStrike> {
        let by = self.players;
        self.struck.drain(..).map(|at| ThingStrike { at, by, time }).collect()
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

/// Where the target of this name stands and the points of its whole life, if fire hurts it and it is the squad's own:
/// its side is the players' or theirs.
fn squads(mission: &Drawn, name: &Name) -> Option<(Position, u16)> {
    let target = mission.targets.get(name)?;
    let cast = &mission.cast;
    target.of.as_ref().filter(|side| cast.relation(&cast.players, side) == Relation::Allied)?;
    Some((mission.map.points.get(&target.at)?.position, target.fire_life?))
}

#[cfg(test)]
mod tests;
