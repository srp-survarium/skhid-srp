//! What a mission puts at places of its map.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{Mission, Name, Seconds, Text, Who};
use crate::map::{Leaf, Map, Position};
use crate::names::{Asks, NameKind, all};
use crate::words::ShownHow;

/// A body whose feet are this near a trap's point, over the ground, sets it off.
pub const TRAP_REACH_M: f64 = 0.6;

/// Further apart in height than this, two points are on floors of their own.
pub const TRAP_FLOOR_M: f64 = 1.0;

/// Whether a body whose feet are here sets off a trap that lies there.
pub fn is_in_reach(trap: Position, feet: Position) -> bool {
    let flat = (feet.x - trap.x).hypot(feet.z - trap.z);
    flat <= TRAP_REACH_M && (feet.y - trap.y).abs() <= TRAP_FLOOR_M
}

/// Bear traps, one at each of these points.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trap {
    /// As the file orders them.
    pub at: Vec<Name>,
    /// The sides whose men it does not catch.
    pub spares: BTreeSet<Name>,
    /// Who of the cast knows where they lie, and walks round.
    pub told: BTreeSet<Name>,
}

impl Trap {
    /// Whether one of them lies where this is.
    pub fn lies_at(&self, place: Position, map: &Map) -> bool {
        self.at.iter().any(|point| is_in_reach(map.points[point].position, place))
    }

    /// Whether a man of this side whose feet are here is caught by one of them.
    pub fn catches(&self, side: &Name, feet: Position, map: &Map) -> bool {
        let mut traps = self.at.iter().map(|point| map.points[point].position);
        !self.spares.contains(side) && traps.any(|trap| is_in_reach(trap, feet))
    }
}

/// A door in a doorway of the map, shut or open. Which leaf of the map it is, its point says: the nearest one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    /// Before its doorway.
    pub at: Name,
    pub title: Option<Text>,
    pub starts_open: bool,
}

/// A door's point is at most this far from the middle of its shut leaf.
pub const DOOR_REACH_M: f64 = 3.0;

impl Door {
    /// Its leaf among the map's, by its number: the one whose shut pose is nearest to its point, if any is in reach.
    pub fn leaf(&self, map: &Map) -> Option<usize> {
        let at = map.points[&self.at].position;
        let off = |leaf: &Leaf| {
            let middle = leaf.middle(false);
            (middle.x - at.x).hypot(middle.z - at.z).hypot(middle.y - at.y)
        };
        let leaves = map.leaves.iter().enumerate().map(|(number, leaf)| (number, off(leaf)));
        let nearest = leaves.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        (nearest.1 <= DOOR_REACH_M).then_some(nearest.0)
    }
}

impl Asks for Door {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Door { at, title, starts_open: _ } = self;
        each(NameKind::Point, at);
        title.asks(each);
    }
}

/// A thing with lives that can be wrecked. One that is hurt by work, the only kind that is built: a man under the order
/// "wreck" who finishes his work at it takes a life, and bullets and grenades do not hurt it. With no life left it is
/// destroyed, for good.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// Where it stands.
    pub at: Name,
    pub title: Text,
    /// What it has as the mission begins, 1 to 9.
    pub lives: u8,
    /// So long a player holds the use key at it for one life back; None: nobody mends it.
    pub mend: Option<Seconds>,
    /// The motion of a man who works at it. None: the table's usual one.
    pub work: Option<Name>,
    /// The side whose it is.
    pub of: Option<Name>,
    /// The task whose thing it is.
    pub task: Option<Name>,
}

impl Asks for Target {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Target { at, title, lives: _, mend: _, work, of, task } = self;
        each(NameKind::Point, at);
        title.asks(each);
        for (kind, name) in [(NameKind::Work, work), (NameKind::Side, of), (NameKind::Objective, task)] {
            if let Some(name) = name {
                each(kind, name);
            }
        }
    }
}

/// A stash: it lies hidden at one of its points until a player searches it, and then the whole squad has found it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stash {
    /// Of several points a match draws one, so that in a match there is one.
    pub at: Vec<Name>,
    /// So long the use key is held to search it.
    pub seconds: Seconds,
}

impl Stash {
    /// Where it lies in a match.
    pub fn place(&self) -> &Name {
        &self.at[0]
    }
}

impl Asks for Stash {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Stash { at, seconds: _ } = self;
        all(NameKind::Point, at, each);
    }
}

impl Mission {
    /// Whether a trap would catch a man of this side whose feet are here. All of them lie from a match's start on.
    pub fn has_trap_for(&self, side: &Name, feet: Position) -> bool {
        let mut traps = self.traps.values();
        traps.any(|trap| trap.catches(side, feet, &self.map))
    }
}

/// A thing that is carried in both hands, with the gun put away. It lies where its carrier falls, and anybody who may carry it
/// can take it up there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carried {
    /// The points it can lie at when a match begins. In a drawn mission it is one.
    pub at: Vec<Name>,
    /// Of the kind that is carried.
    pub model: Option<Name>,
    /// What players call it.
    pub title: Option<Text>,
    /// None: nothing shows where it is.
    pub shown: Option<ShownHow>,
    /// It is shown only while this task is open.
    pub task: Option<Name>,
    /// How long it takes to take it up, and to put it down for good.
    pub seconds: Seconds,
    /// Nobody else takes it.
    pub carriers: Vec<Who>,
    /// Where a player who carries it puts it down for good.
    pub deliver: Option<Name>,
    /// Whoever carries it may strike with it, as with a battery.
    pub strike: bool,
}

impl Asks for Carried {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Carried {
            at,
            model,
            title,
            shown: _,
            task,
            seconds: _,
            carriers,
            deliver,
            strike: _,
        } = self;
        all(NameKind::Point, at, each);
        all(NameKind::Prop, model, each);
        title.asks(each);
        all(NameKind::Objective, task, each);
        carriers.asks(each);
        all(NameKind::Point, deliver, each);
    }
}

impl Asks for Trap {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Trap { at, spares, told } = self;
        all(NameKind::Point, at, each);
        let characters = std::mem::take(told).into_iter();
        told.extend(characters.map(|mut character| {
            each(NameKind::Character, &mut character);
            character
        }));
        let sides = std::mem::take(spares).into_iter();
        spares.extend(sides.map(|mut side| {
            each(NameKind::Side, &mut side);
            side
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate's trap lies at the well and spares nobody, the ditch's spare the millers.
    #[test]
    fn a_trap_catches_who_steps_near_it_on_its_own_floor() {
        let mission = crate::kept_mission();
        let [gate, ditch] = ["gate", "ditch"].map(|name| &mission.traps[&Name::new(name).unwrap()]);
        let [millers, locals] = ["millers", "locals"].map(|side| Name::new(side).unwrap());
        let map = &mission.map;
        let well = map.points[&Name::new("well").unwrap()].position;
        let off = |x: f64, y: f64| Position {
            x: well.x - x,
            y: well.y + y,
            ..well
        };
        for (feet, is_caught) in [
            (off(0.0, 0.0), true),
            (off(0.59, 0.0), true),
            (off(0.61, 0.0), false),
            (off(0.0, 0.9), true),
            (off(0.0, 1.1), false),
        ] {
            assert_eq!(gate.catches(&millers, feet, map), is_caught, "{feet:?}");
        }
        let room = map.points[&Name::new("room").unwrap()].position;
        assert!(!ditch.catches(&millers, room, map) && ditch.catches(&locals, room, map));
    }
}
