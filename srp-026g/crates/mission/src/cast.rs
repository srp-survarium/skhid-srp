//! Who is in a mission.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::words::{Formation, Relation};
use crate::{DeadEnd, Metres, Name, Span};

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

impl Patrol {
    /// Up to this distance the one of a pair misses the other once he is gone.
    pub const PAIR_APART: Metres = Metres(10.0);
}
