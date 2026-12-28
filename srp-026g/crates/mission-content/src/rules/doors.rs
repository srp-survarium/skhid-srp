//! The doors of a mission as a whole: each has a leaf of its own, the game holds them all, and no carried thing is
//! left where a leaf stands.

use std::collections::BTreeMap;
use std::fmt;

use mission::map::{Leaf, Position};
use mission::story::{Deed, Order, Step};
use mission::things::Found;
use mission::{Mission, Name};
use mission_rule::DOORS;

use super::Breach;
use crate::files::{FileFault, Sources};

/// A thing that lies or is put down so near to a leaf, shut or open, is in its way, metres.
const CLEAR_M: f64 = 1.0;
/// So far under the foot of its hinge a thing is still in a leaf's way, metres.
const UNDER_M: f64 = 0.5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DoorSlip {
    /// No leaf of the map is in reach of its point.
    NoLeaf { door: Name },
    /// Its leaf is another door's already.
    OnOneLeaf { door: Name, other: Name },
    /// With this door the mission has so many.
    TooMany { doors: usize },
    /// A carried thing can lie, or is put down, where this door's leaf stands.
    ThingInDoorway { door: Name, thing: Name, point: Name },
    /// Its "key=" names a thing that no player takes as a key.
    NoKey { door: Name, thing: Name },
    /// It has a key and no lock that the key could undo.
    KeyWithoutLock { door: Name },
}

/// The breaches of the doors, each at its door's line.
pub(crate) fn of_mission(mission: &Mission, sources: &Sources) -> Vec<FileFault> {
    let slips = slips(mission);
    let lines: Vec<_> = sources.lines_of("things", "door").collect();
    let told = slips.into_iter().filter_map(|(door, slip)| {
        let (file, line) = lines.iter().find(|(_, line)| line.one::<Name>("id") == door)?;
        Some(file.fault(line.node.line, Breach::Door(slip)))
    });
    told.collect()
}

/// Each breach with the door at whose line it is told.
fn slips(mission: &Mission) -> Vec<(Name, DoorSlip)> {
    let mut slips = Vec::new();
    let mut taken: BTreeMap<usize, &Name> = BTreeMap::new();
    let places = places_of_things(mission);
    for (number, (name, door)) in mission.doors.iter().enumerate() {
        let mut slip = |slip| slips.push((name.clone(), slip));
        if let Some(thing) = &door.key {
            if !matches!(mission.finds.get(thing).map(|find| &find.what), Some(Found::Key(_))) {
                slip(DoorSlip::NoKey { door: name.clone(), thing: thing.clone() });
            }
            if !door.locked {
                slip(DoorSlip::KeyWithoutLock { door: name.clone() });
            }
        }
        if number == usize::from(DOORS) {
            slip(DoorSlip::TooMany { doors: mission.doors.len() });
        }
        let Some(doorway) = door.doorway(&mission.map) else {
            slip(DoorSlip::NoLeaf { door: name.clone() });
            continue;
        };
        if let Some(other) = taken.insert(doorway.first, name) {
            slip(DoorSlip::OnOneLeaf { door: name.clone(), other: other.clone() });
        }
        for (thing, point) in &places {
            let place = mission.map.points[point].position;
            if doorway.leaves().any(|leaf| in_way(&mission.map.leaves[leaf], place)) {
                let (door, thing, point) = (name.clone(), thing.clone(), point.clone());
                slip(DoorSlip::ThingInDoorway { door, thing, point });
            }
        }
    }
    slips
}

fn in_way(leaf: &Leaf, place: Position) -> bool {
    let above = place.y - leaf.hinge.y;
    let near = |open| leaf.distance(place, open) < CLEAR_M;
    (-UNDER_M..=leaf.height.0).contains(&above) && (near(false) || near(true))
}

/// Every point at which a carried thing can come to lie: where it starts, where a player puts it down for good and
/// where a man is ordered to carry it.
fn places_of_things(mission: &Mission) -> Vec<(Name, Name)> {
    let mut places = Vec::new();
    for (name, thing) in &mission.carried {
        places.extend(thing.at.iter().chain(&thing.deliver).map(|point| (name.clone(), point.clone())));
    }
    // The walk over every step of a mission is one that may change them, so it gets a copy.
    mission.clone().each_step(&mut |step| {
        let order = match step {
            Step::Deed(Deed::Order { order, .. }) => Some(order),
            Step::Deed(Deed::Wave { order, .. }) => order.as_mut(),
            _ => None,
        };
        if let Some(Order::Carry { thing, to: Some(to), .. }) = order {
            places.push((thing.clone(), to.point().clone()));
        }
    });
    places
}

impl fmt::Display for DoorSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DoorSlip::NoLeaf { door } => write!(f, "the door '{door}' has no leaf of its map near its point"),
            DoorSlip::OnOneLeaf { door, other } => {
                write!(f, "the leaf of the door '{door}' is the door '{other}' already")
            }
            DoorSlip::TooMany { doors } => {
                write!(f, "the mission has {doors} doors, and the game holds {DOORS} of them in a match")
            }
            DoorSlip::ThingInDoorway { door, thing, point } => write!(
                f,
                "'{thing}' can lie at '{point}', within {CLEAR_M} m of the leaf of the door '{door}': the leaf would \
                 push it through the floor"
            ),
            DoorSlip::NoKey { door, thing } => {
                write!(f, "the door '{door}' names '{thing}' as its key, and '{thing}' is no key that a player takes")
            }
            DoorSlip::KeyWithoutLock { door } => {
                write!(f, "the door '{door}' has a key and no \"locked=#true\" for the key to undo")
            }
        }
    }
}
