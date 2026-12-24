//! Who and what a line of a mission can speak of. A name may be an alias until the options of the mission are
//! drawn ([`crate::Mission::drawn`]).

use serde::{Deserialize, Serialize};

use crate::Name;
use crate::names::{Asks, Kind};

/// A character, a group, a side or all players.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    Humans,
    Character(Name),
    Company(Company),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Company {
    Group(Name),
    Side(Name),
}

/// Whose line it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speaker {
    Radio,
    Character(Name),
}

/// Somewhere a player can stand by or look at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spot {
    Point(Name),
    Character(Name),
    Crate(Name),
    Thing(Name),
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Played {
    Talk(Name),
    Scene(Name),
    Cutscene(Name),
}

/// What a death that the story does not survive does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeadEnd {
    /// From the last checkpoint.
    Restart,
    /// The mission is lost.
    Fail,
    Stage(Name),
}

impl Asks for Who {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            Who::Humans => {}
            Who::Character(name) => each(Kind::Character, name),
            Who::Company(company) => company.asks(each),
        }
    }
}

impl Asks for Company {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            Company::Group(name) => each(Kind::Group, name),
            Company::Side(name) => each(Kind::Side, name),
        }
    }
}

impl Asks for Speaker {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            Speaker::Radio => {}
            Speaker::Character(name) => each(Kind::Character, name),
        }
    }
}

impl Asks for Spot {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            Spot::Point(name) => each(Kind::Point, name),
            Spot::Character(name) => each(Kind::Character, name),
            Spot::Crate(name) => each(Kind::Crate, name),
            Spot::Thing(name) => each(Kind::Thing, name),
        }
    }
}

impl Asks for Whereabouts {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            Whereabouts::NearestHuman => {}
            Whereabouts::At(spot) => spot.asks(each),
        }
    }
}

impl Asks for Arrival {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            Arrival::Point(name) => each(Kind::Point, name),
            Arrival::Site(name) => each(Kind::Site, name),
        }
    }
}

impl Asks for Played {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            Played::Talk(name) => each(Kind::Talk, name),
            Played::Scene(name) => each(Kind::Scene, name),
            Played::Cutscene(name) => each(Kind::Cutscene, name),
        }
    }
}

impl Asks for DeadEnd {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            DeadEnd::Restart | DeadEnd::Fail => {}
            DeadEnd::Stage(name) => each(Kind::Stage, name),
        }
    }
}
