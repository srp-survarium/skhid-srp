//! Who is in a mission.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::names::{Asks, Kind, all};
use crate::words::{Formation, Relation};
use crate::{DeadEnd, Name, Span};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cast {
    pub sides: BTreeMap<Name, Side>,
    /// How two sides stand to each other at the start. Two that are not here are hostile.
    pub relations: Vec<Standing>,
    pub groups: BTreeMap<Name, Group>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    /// The players' own side.
    pub with_players: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub sides: [Name; 2],
    pub relation: Relation,
}

/// People who belong together: one alarm, one set of orders.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub side: Name,
    /// As the file orders them.
    pub people: Vec<People>,
    /// Where they live while nothing is wrong; None: where they are.
    pub life: Option<Life>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum People {
    Character(Character),
    /// So many without a name of their own.
    Unnamed {
        count: i64,
        person: Person,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub shown_name: Name,
    pub look: Name,
    pub profile: Name,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Character {
    pub name: Name,
    pub person: Person,
    /// The post he takes when it is free.
    pub prefers: Option<Name>,
    pub starts: Option<Start>,
    /// What his death does to the story; None: nothing.
    pub needed: Option<DeadEnd>,
}

/// Where a character is at the start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub at: Name,
    /// False: he has no body until the story brings him.
    pub has_body: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Life {
    /// They hold the posts of this site.
    Site(Name),
    Patrol(Patrol),
}

/// They walk this route together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patrol {
    pub route: Name,
    /// None: in no order.
    pub formation: Option<Formation>,
    /// In metres.
    pub gap: Option<Span>,
}

impl Asks for Cast {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        let Cast {
            sides: _,
            relations,
            groups,
        } = self;
        relations.asks(each);
        groups.asks(each);
    }
}

impl Asks for Standing {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        let Standing { sides, relation: _ } = self;
        all(Kind::Side, sides, each);
    }
}

impl Asks for Group {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        let Group { side, people, life } = self;
        each(Kind::Side, side);
        people.asks(each);
        life.asks(each);
    }
}

impl Asks for People {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            People::Character(character) => character.asks(each),
            People::Unnamed { count: _, person } => person.asks(each),
        }
    }
}

impl Asks for Person {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        let Person {
            shown_name,
            look,
            profile,
        } = self;
        each(Kind::ShownName, shown_name);
        each(Kind::Look, look);
        each(Kind::Profile, profile);
    }
}

impl Asks for Character {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        let Character {
            name: _,
            person,
            prefers,
            starts,
            needed,
        } = self;
        person.asks(each);
        all(Kind::Post, prefers, each);
        starts.asks(each);
        needed.asks(each);
    }
}

impl Asks for Start {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        let Start { at, has_body: _ } = self;
        each(Kind::Point, at);
    }
}

impl Asks for Life {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        match self {
            Life::Site(site) => each(Kind::Site, site),
            Life::Patrol(Patrol {
                route,
                formation: _,
                gap: _,
            }) => each(Kind::Route, route),
        }
    }
}
