//! Who is in a mission.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind, all};
use crate::words::{Formation, Relation};
use crate::{DeadEnd, Metres, Name, Span};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cast {
    pub sides: BTreeSet<Name>,
    /// The players' own side.
    pub players: Name,
    /// How two sides stand to each other at the start. Two that are not here are hostile.
    pub relations: Vec<Standing>,
    pub groups: BTreeMap<Name, Group>,
}

/// Somebody of a mission's people. His body is his own for the whole of the match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Man<'a> {
    pub group: &'a Name,
    /// None: one without a name of his own.
    pub character: Option<&'a Character>,
    pub person: &'a Person,
    /// On the players' own side.
    pub with_players: bool,
}

impl Cast {
    /// Everybody, in the order of the match's bodies: the players' own side first, then the others;
    /// among them by the groups' names, and in a group as its file has them.
    pub fn men(&self) -> Vec<Man<'_>> {
        let mut men: Vec<Man> = self
            .groups
            .iter()
            .flat_map(|(name, group)| {
                let with_players = group.side == self.players;
                group.people.iter().flat_map(move |people| {
                    let (count, character, person) = match people {
                        People::Character(character) => (1, Some(character), &character.person),
                        People::Unnamed { count, person } => (*count, None, person),
                    };
                    (0..count).map(move |_| Man {
                        group: name,
                        character,
                        person,
                        with_players,
                    })
                })
            })
            .collect();
        men.sort_by_key(|man| !man.with_players);
        men
    }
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
    pub life: Option<Routine>,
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
pub enum Routine {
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

impl Asks for Cast {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Cast {
            sides: _,
            players,
            relations,
            groups,
        } = self;
        each(NameKind::Side, players);
        relations.asks(each);
        groups.asks(each);
    }
}

impl Asks for Standing {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Standing { sides, relation: _ } = self;
        all(NameKind::Side, sides, each);
    }
}

impl Asks for Group {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Group { side, people, life } = self;
        each(NameKind::Side, side);
        people.asks(each);
        life.asks(each);
    }
}

impl Asks for People {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            People::Character(character) => character.asks(each),
            People::Unnamed { count: _, person } => person.asks(each),
        }
    }
}

impl Asks for Person {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Person {
            shown_name,
            look,
            profile,
        } = self;
        each(NameKind::ShownName, shown_name);
        each(NameKind::Look, look);
        each(NameKind::Profile, profile);
    }
}

impl Asks for Character {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Character {
            name: _,
            person,
            prefers,
            starts,
            needed,
        } = self;
        person.asks(each);
        all(NameKind::Post, prefers, each);
        starts.asks(each);
        needed.asks(each);
    }
}

impl Asks for Start {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Start { at, has_body: _ } = self;
        each(NameKind::Point, at);
    }
}

impl Asks for Routine {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Routine::Site(site) => each(NameKind::Site, site),
            Routine::Patrol(Patrol {
                route,
                formation: _,
                gap: _,
            }) => each(NameKind::Route, route),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).unwrap()
    }

    fn person(look: &str) -> Person {
        Person {
            shown_name: name("man"),
            look: name(look),
            profile: name("man"),
        }
    }

    fn character(word: &str) -> People {
        People::Character(Character {
            name: name(word),
            person: person("own"),
            prefers: None,
            starts: None,
            needed: None,
        })
    }

    fn unnamed(count: i64, look: &str) -> People {
        let person = person(look);
        People::Unnamed { count, person }
    }

    /// The match gives its bodies out by this order, and dresses each for good.
    #[test]
    fn the_players_own_side_comes_first_then_the_groups_by_name_and_their_people_as_written() {
        let group = |side, people| Group {
            side: name(side),
            people,
            life: None,
        };
        let cast = Cast {
            sides: [name("millers"), name("guests")].into(),
            players: name("guests"),
            relations: Vec::new(),
            groups: [
                (
                    name("mill"),
                    group("millers", vec![unnamed(2, "worker"), character("miller")]),
                ),
                (name("barn"), group("millers", vec![unnamed(1, "herder")])),
                (name("weavers"), group("guests", vec![character("weaver")])),
            ]
            .into(),
        };
        let men = cast.men();
        let told: Vec<_> = men
            .iter()
            .map(|man| {
                let own_name = man.character.map(|character| character.name.as_str());
                let look = man.person.look.as_str();
                (man.group.as_str(), own_name, look, man.with_players)
            })
            .collect();
        assert_eq!(
            told,
            [
                ("weavers", Some("weaver"), "own", true),
                ("barn", None, "herder", false),
                ("mill", None, "worker", false),
                ("mill", None, "worker", false),
                ("mill", Some("miller"), "own", false),
            ]
        );
    }
}
