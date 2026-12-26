//! What a mission puts at places of its map.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{Metres, Mission, Name, Seconds, Text, Who};
use crate::map::{Doorway, Leaf, Map, Position};
use crate::names::{Asks, NameKind, all};
use crate::words::{EffectKind, ShownHow};

/// Something that is seen at a point and that a step switches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effect {
    pub kind: EffectKind,
    pub at: Name,
    /// Whether it is on as the mission begins.
    pub on: bool,
}

/// A body whose feet are this near a trap's point, over the ground, sets it off.
pub const TRAP_REACH_M: f64 = 0.6;
/// A bot who knows a trap, and is not spared by it, walks on no floor this near to it, metres.
pub const TRAP_KEPT_M: f64 = 0.75;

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

/// A door in a doorway of the map, shut or open. Which doorway of the map it is, its point says: the one with the nearest
/// leaf.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    /// Before its doorway.
    pub at: Name,
    pub title: Option<Text>,
    pub starts_open: bool,
    /// The sides whose men may open and shut it; none: everybody.
    pub only: BTreeSet<Name>,
    /// It says "Locked" until a step unlocks it, or its key is found.
    pub locked: bool,
    /// The key, one of the mission's finds, that undoes the lock.
    pub key: Option<Name>,
}

/// A door's point is at most this far from the middle of a shut leaf of its doorway.
pub const DOOR_REACH_M: f64 = 3.0;

impl Door {
    /// Whether the men of this side may use it at all, locked or not.
    pub fn lets(&self, side: &Name) -> bool {
        self.only.is_empty() || self.only.contains(side)
    }

    /// Its doorway among the map's: the one of the leaf whose shut pose is nearest to its point, if any is in reach.
    pub fn doorway(&self, map: &Map) -> Option<Doorway> {
        let at = map.points[&self.at].position;
        let off = |leaf: &Leaf| {
            let middle = leaf.middle(false);
            (middle.x - at.x).hypot(middle.z - at.z).hypot(middle.y - at.y)
        };
        let nearest = |doorway: Doorway| doorway.leaves().map(|leaf| off(&map.leaves[leaf])).fold(f64::MAX, f64::min);
        let doorways = map.doorways().into_iter().map(|doorway| (doorway, nearest(doorway)));
        let (doorway, off_m) = doorways.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        (off_m <= DOOR_REACH_M).then_some(doorway)
    }
}

impl Asks for Door {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Door { at, title, starts_open: _, only, locked: _, key } = self;
        each(NameKind::Point, at);
        title.asks(each);
        let sides = std::mem::take(only).into_iter();
        only.extend(sides.map(|mut side| {
            each(NameKind::Side, &mut side);
            side
        }));
        if let Some(key) = key {
            each(NameKind::Thing, key);
        }
    }
}

/// A thing with lives that can be wrecked. A man under the order "wreck" who finishes his work at it takes a life, if
/// work hurts it; bullets and grenades take lives by the points of their damage, whoever fires them, if fire does. With
/// no life left it is destroyed, for good.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// Where it stands.
    pub at: Name,
    pub title: Text,
    /// What the panel says of a man who works at it, after his name: "is breaking the relay!". None: the panel's own
    /// words for a man who attacks.
    pub under_attack: Option<Text>,
    /// What it has as the mission begins, 1 to 9.
    pub lives: u8,
    /// Whether a man's work at it takes a life.
    pub by_work: bool,
    /// The points of the game's own damage that all its lives together bear. None: bullets and grenades do not hurt it.
    pub fire_life: Option<u16>,
    /// The prop that the game shows it by, whole and broken. None: it is scenery of the map.
    pub model: Option<Name>,
    /// So long a player holds the use key at it for one life back; None: nobody mends it.
    pub mend: Option<Seconds>,
    /// The motion of a man who works at it. None: the table's usual one.
    pub work: Option<Name>,
    /// The side whose it is.
    pub of: Option<Name>,
    /// The task whose thing it is.
    pub task: Option<Name>,
}

impl Target {
    /// The points of damage that take one life, if fire hurts it. A life is an equal share of them all.
    pub fn fire_per_life(&self) -> Option<u16> {
        self.fire_life.map(|life| (life / u16::from(self.lives.max(1))).max(1))
    }
}

impl Asks for Target {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Target { at, title, under_attack, lives: _, by_work: _, fire_life: _, model, mend: _, work, of, task } = self;
        each(NameKind::Point, at);
        title.asks(each);
        if let Some(words) = under_attack {
            words.asks(each);
        }
        let names = [(NameKind::Prop, model), (NameKind::Work, work), (NameKind::Side, of), (NameKind::Objective, task)];
        for (kind, name) in names {
            if let Some(name) = name {
                each(kind, name);
            }
        }
    }
}

/// What lies hidden at one of its points until a player takes it with the use key; then the whole squad has it, whoever's
/// game closes. A restart from a checkpoint takes back what was found since it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Find {
    /// Of several points a match draws one, so that in a match there is one.
    pub at: Vec<Name>,
    /// So long the use key is held to take it.
    pub seconds: Seconds,
    pub what: Found,
}

/// What a find is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Found {
    /// Searched for; what is in it is opened on the results screen.
    Stash {
        /// The container that lies there, closed until it is searched. None: it is something that the map has there.
        model: Option<Name>,
    },
    /// Read by all, in Tab.
    Document { page: Text, shows: Named },
    /// It opens nothing by itself: a rule asks whether the squad has it.
    Key(Named),
}

/// A thing that players know by its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub title: Text,
    /// Of the kind that lies to be found.
    pub model: Option<Name>,
    /// The task whose thing it is.
    pub task: Option<Name>,
    /// None: nothing shows where it is.
    pub shown: Option<ShownHow>,
    /// The width of the circle that shows it as an area: the radius.
    pub within: Option<Metres>,
}

impl Find {
    /// Where it lies in a match.
    pub fn place(&self) -> &Name {
        &self.at[0]
    }

    pub fn is_stash(&self) -> bool {
        matches!(self.what, Found::Stash { .. })
    }

    /// The prop that the world shows it by; None: nothing of its own lies there.
    pub fn model(&self) -> Option<&Name> {
        match &self.what {
            Found::Stash { model } => model.as_ref(),
            Found::Document { shows: named, .. } | Found::Key(named) => named.model.as_ref(),
        }
    }

    /// What players call it; None: a stash, which has no name.
    pub fn named(&self) -> Option<&Named> {
        match &self.what {
            Found::Stash { .. } => None,
            Found::Document { shows: named, .. } | Found::Key(named) => Some(named),
        }
    }
}

impl Asks for Find {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Find { at, seconds: _, what } = self;
        all(NameKind::Point, at, each);
        match what {
            Found::Stash { model } => all(NameKind::Prop, model, each),
            Found::Document { page, shows } => {
                page.asks(each);
                shows.asks(each);
            }
            Found::Key(named) => named.asks(each),
        }
    }
}

impl Asks for Named {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Named { title, model, task, shown: _, within: _ } = self;
        title.asks(each);
        all(NameKind::Prop, model, each);
        all(NameKind::Objective, task, each);
    }
}

impl Mission {
    /// Whether a trap would catch a man of this side whose feet are here. All of them lie from a match's start on.
    pub fn has_trap_for(&self, side: &Name, feet: Position) -> bool {
        let mut traps = self.traps.values();
        traps.any(|trap| trap.catches(side, feet, &self.map))
    }
}

/// Two or three levers, each at a place of its own, that players have to hold at once. A player takes hold of one with the use
/// key and holds it for a while; one player holds one. Once enough are held they are thrown, for good.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Levers {
    /// A point for each lever.
    pub at: Vec<Name>,
    /// So long the use key is held to take hold of one.
    pub seconds: Seconds,
    /// So long it stays held from then on.
    pub together: Seconds,
    /// What players read at each.
    pub title: Text,
}

impl Levers {
    /// How many have to be held at once: as many as there are, but never more than the players who stand.
    pub fn needed(&self, standing: usize) -> usize {
        self.at.len().min(standing).max(1)
    }
}

impl Asks for Levers {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Levers { at, seconds: _, together: _, title } = self;
        all(NameKind::Point, at, each);
        title.asks(each);
    }
}

/// A thing that is carried in both hands, with the gun put away. It lies where its carrier falls, and anybody who may carry it
/// can take it up there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carried {
    /// The points it can lie at when a match begins. In a drawn mission it is one.
    pub at: Vec<Name>,
    /// Of the kind that is carried.
    pub model: Option<Name>,
    /// What players call it.
    pub title: Option<Text>,
    /// None: nothing shows where it is.
    pub shown: Option<ShownHow>,
    /// The width of the circle on the maps, if it is shown as an area.
    pub within: Option<Metres>,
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
            within: _,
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

impl Asks for Effect {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Effect { kind: _, at, on: _ } = self;
        each(NameKind::Point, at);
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
