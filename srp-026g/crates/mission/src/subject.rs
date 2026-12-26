//! Who and what a line of a mission can speak of. A name may be an alias until the options of the mission are
//! drawn ([`crate::Mission::drawn`]).

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind};
use crate::{Name, Text};

/// A character, a group, a side or all players.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Who {
    Humans,
    Character(Name),
    Company(Company),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Company {
    Group(Name),
    Side(Name),
}

/// One man of a group, or the whole of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Member {
    Character(Name),
    Group(Name),
}

/// Whose line it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speaker {
    Radio,
    /// A voice on the radio with a name of its own, one of the shown names.
    Station(Name),
    Character(Name),
}

/// Somewhere a player can stand by or look at.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Spot {
    Point(Name),
    Character(Name),
    Crate(Name),
    Thing(Name),
    /// The leaf of a door, where it stands now.
    Door(Name),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Whereabouts {
    /// Where the player is who is nearest to whatever the place is for.
    NearestHuman,
    At(Spot),
}

/// Where somebody gets a body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arrival {
    Point(Name),
    /// At one of its entries.
    Site(Name),
}

/// Something that plays for the players and ends.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Played {
    Talk(Name),
    Scene(Name),
    Cutscene(Name),
}

/// What a death that the story does not survive does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeadEnd {
    /// From the last checkpoint, and players read this line. With no restart left the mission is lost, and it is the reason.
    Restart(Text),
    /// The mission is lost, and players read this line.
    Fail(Text),
    Stage(Name),
}

impl Asks for Who {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Who::Humans => {}
            Who::Character(name) => each(NameKind::Character, name),
            Who::Company(company) => company.asks(each),
        }
    }
}

impl Asks for Company {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Company::Group(name) => each(NameKind::Group, name),
            Company::Side(name) => each(NameKind::Side, name),
        }
    }
}

impl Asks for Member {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Member::Character(name) => each(NameKind::Character, name),
            Member::Group(name) => each(NameKind::Group, name),
        }
    }
}

impl Asks for Speaker {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Speaker::Radio => {}
            Speaker::Station(name) => each(NameKind::ShownName, name),
            Speaker::Character(name) => each(NameKind::Character, name),
        }
    }
}

impl Asks for Spot {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Spot::Point(name) => each(NameKind::Point, name),
            Spot::Character(name) => each(NameKind::Character, name),
            Spot::Crate(name) => each(NameKind::Crate, name),
            Spot::Thing(name) => each(NameKind::Thing, name),
            Spot::Door(name) => each(NameKind::Door, name),
        }
    }
}

impl Asks for Whereabouts {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Whereabouts::NearestHuman => {}
            Whereabouts::At(spot) => spot.asks(each),
        }
    }
}

impl Asks for Arrival {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Arrival::Point(name) => each(NameKind::Point, name),
            Arrival::Site(name) => each(NameKind::Site, name),
        }
    }
}

impl Asks for Played {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Played::Talk(name) => each(NameKind::Talk, name),
            Played::Scene(name) => each(NameKind::Scene, name),
            Played::Cutscene(name) => each(NameKind::Cutscene, name),
        }
    }
}

impl Asks for DeadEnd {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            DeadEnd::Restart(why) | DeadEnd::Fail(why) => why.asks(each),
            DeadEnd::Stage(name) => each(NameKind::Stage, name),
        }
    }
}
