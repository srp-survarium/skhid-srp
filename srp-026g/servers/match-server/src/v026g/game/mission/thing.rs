//! The thing of a mission that is carried, as its match commands it and reads it from the worlds.
//!
//! The server says where it is to be (`mission_rule::ThingTo`); the game holds it and lets it fall. So the match remembers
//! its last command, and takes from the newest trusted world whether that has come about.

use mission::Drawn;
use mission::Name;
use mission::map::Position;
use mission_rule::{Command, Moved, PointRow, State, ThingTo};

use crate::v026g::missions::carried::ThingAt;
use crate::v026g::missions::row_at;

pub(super) struct CarriedThing {
    name: Name,
    /// Where it lies as the match begins.
    starts: (PointRow, Position),
    /// The last command about it. None: it has not been laid out.
    moved: Option<Moved>,
    /// Where it is, by that command and the newest trusted world.
    is: ThingAt,
}

impl CarriedThing {
    /// The mission's, if it has one: the checker lets a mission have no more, drawn to one point of its map.
    pub(super) fn of(mission: &Drawn) -> Option<CarriedThing> {
        let (name, carried) = mission.carried.iter().next()?;
        let at = carried.at.first()?;
        let row = row_at(&mission.map, at)?;
        Some(CarriedThing {
            name: name.clone(),
            starts: (row, mission.map.points[at].position),
            moved: None,
            is: ThingAt::Nowhere,
        })
    }

    /// The command that lays it where the mission has it begin; none once it has been given.
    pub(super) fn lay_out(&mut self) -> Option<Command> {
        let (row, at) = self.starts;
        let command = self.moved.is_none().then(|| self.command(ThingTo::Point(row)))?;
        self.is = ThingAt::Ground(at);
        Some(command)
    }

    /// Takes what a trusted world shows of it: the rule's word on who has it, and where it lies if nobody does.
    pub(super) fn seen(&mut self, rule: &State, lies: Option<Position>) {
        if matches!(self.moved, None | Some(Moved { to: ThingTo::Nowhere, .. })) {
            return;
        }
        let holder = rule.carrier().filter(|_| rule.thing_taken());
        if let Some(is) = holder.map(|place| ThingAt::Hands(usize::from(place.get()))).or(lies.map(ThingAt::Ground)) {
            self.is = is;
        }
    }

    /// Its name and where it is, as the story is told.
    pub(super) fn told(&self) -> (Name, ThingAt) {
        (self.name.clone(), self.is)
    }

    /// A command that the games take for a new one: a late copy of the one before must change nothing, so they take turns.
    fn command(&mut self, to: ThingTo) -> Command {
        let turn = self.moved.is_some_and(|moved| !moved.turn);
        let moved = Moved { to, turn };
        self.moved = Some(moved);
        Command::Thing(moved)
    }
}

#[cfg(test)]
mod tests;
