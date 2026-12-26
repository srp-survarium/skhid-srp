//! Who is in a mission.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind, all};
use crate::words::{Formation, Gun, Relation};
use crate::{Company, DeadEnd, Metres, Name, Seconds, Span, Who};

/// How sides stand to each other since steps have changed it, by [`Cast::pair`].
pub type Changed = BTreeMap<[Name; 2], Relation>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cast {
    pub sides: BTreeSet<Name>,
    /// The players' own side.
    pub players: Name,
    /// How two sides stand to each other at the start, as far as the author says it: [`Cast::relation`].
    pub relations: Vec<Standing>,
    pub groups: BTreeMap<Name, Group>,
    pub roll_calls: Vec<RollCall>,
    /// The men who are of another group than their own by now, by their places in [`Cast::men`]: [`Cast::join`]. It is
    /// of a match that is being played, and no part of the mission as it is written.
    #[serde(skip)]
    pub joined: BTreeMap<usize, Name>,
}

/// A man at a radio asks groups that are elsewhere now and then whether all is well. A group that does not answer is missed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RollCall {
    /// The group of the man who asks.
    pub caller: Name,
    /// Where he stands for it.
    pub at: Name,
    /// The groups that he asks, none of them his own.
    pub asks: Vec<Name>,
    /// From one call to the next, seconds.
    pub every: Span,
}

/// Somebody of a mission's people. Which bodies he can have: [`crate::bodies`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Man<'a> {
    pub group: &'a Name,
    /// None: one without a name of his own.
    pub character: Option<&'a Character>,
    pub person: &'a Person,
    /// The number of his side: [`Cast::side_number`].
    pub side: u8,
    /// The number of the wave that brings him; None: the story does not bring him by a wave.
    pub wave: Option<u16>,
}

impl Man<'_> {
    /// Whether he has a body when the mission begins: no wave brings him, and no step of the story.
    pub fn is_there_at_the_start(&self) -> bool {
        let start = self.character.and_then(|character| character.starts.as_ref());
        self.wave.is_none() && start.is_none_or(|start| start.has_body)
    }
}

impl Cast {
    /// Whether every player is one of these.
    pub fn has_players(&self, who: &Who) -> bool {
        match who {
            Who::Humans => true,
            Who::Company(Company::Side(side)) => *side == self.players,
            Who::Company(Company::Group(_)) | Who::Character(_) => false,
        }
    }

    /// Everybody, in the order of the match's bodies: the players' own side first, then the others;
    /// among them by the groups' names, and in a group as its file has them.
    pub fn men(&self) -> Vec<Man<'_>> {
        let mut men: Vec<Man> = self
            .groups
            .iter()
            .flat_map(|(name, group)| {
                let side = self.side_number(&group.side);
                group.people.iter().flat_map(move |people| {
                    let (count, character, person, wave) = match people {
                        People::Character(character) => {
                            (1, Some(character), &character.person, None)
                        }
                        People::Unnamed { count, person, .. } => (*count, None, person, None),
                        People::Wave {
                            wave,
                            count,
                            person,
                        } => (*count, None, person, Some(*wave)),
                    };
                    (0..count).map(move |_| Man {
                        group: name,
                        character,
                        person,
                        side,
                        wave,
                    })
                })
            })
            .collect();
        men.sort_by_key(|man| man.side != 0);
        for (&man, group) in &self.joined {
            men[man].group = group;
        }
        men
    }

    /// This man is of `group` from now on, which is of his own side: it has him in all that goes by a group. His place
    /// in [`Cast::men`] and what he is stay as they were.
    pub fn join(&mut self, man: usize, group: Name) {
        debug_assert_eq!(self.side_number(&self.groups[&group].side), self.men()[man].side, "a man changes no side");
        self.joined.insert(man, group);
    }

    /// The group of this man's side that lives at the site `site`, if it is not his own.
    pub fn host_at(&self, site: &Name, man: usize) -> Option<&Name> {
        let someone = self.men()[man];
        let side = &self.groups[someone.group].side;
        let lives_there = |group: &Group| group.side == *side && group.life == Some(Routine::Site(site.clone()));
        let mut hosts = self.groups.iter().filter(|(_, group)| lives_there(group)).map(|(name, _)| name);
        hosts.find(|&host| host != someone.group)
    }

    /// The number of this side: the players' own has 0, the others have 1 and up in the order of their names.
    pub fn side_number(&self, side: &Name) -> u8 {
        let others = self.sides.iter().filter(|other| **other != self.players);
        let mut numbered = iter::once(&self.players).chain(others).zip(0..);
        let own = numbered.find(|(other, _)| *other == side);
        own.map(|(_, number)| number)
            .unwrap_or_else(|| panic!("the cast has no side '{side}'"))
    }

    /// The sides that are hostile to the players at the start: a level's factor counts for them.
    pub fn foes(&self) -> BTreeSet<Name> {
        let is_foe = |side: &&Name| self.relation(side, &self.players) == Relation::Hostile;
        self.sides.iter().filter(is_foe).cloned().collect()
    }

    /// How these two sides stand to each other at the start. Two of whom the author says nothing are hostile.
    pub fn relation(&self, one: &Name, other: &Name) -> Relation {
        if one == other {
            return Relation::Allied;
        }
        let is_of_both = |standing: &&Standing| {
            [one, other]
                .iter()
                .all(|side| standing.sides.contains(side))
        };
        let said = self.relations.iter().find(is_of_both);
        said.map_or(Relation::Hostile, |standing| standing.relation)
    }

    /// The same after steps have changed some of it (`changed`, by [`Cast::pair`]).
    pub fn relation_since(&self, changed: &Changed, one: &Name, other: &Name) -> Relation {
        let said = changed.get(&Cast::pair(one, other)).copied();
        said.unwrap_or_else(|| self.relation(one, other))
    }

    /// Two sides as they are a key of [`Changed`]: the same either way round.
    pub fn pair(one: &Name, other: &Name) -> [Name; 2] {
        let mut pair = [one.clone(), other.clone()];
        pair.sort();
        pair
    }

    /// The place among [`Cast::men`] of a character of this cast.
    pub fn man(&self, character: &Name) -> usize {
        let men = self.men();
        let is_he = |man: &Man| man.character.is_some_and(|own| own.name == *character);
        let place = men.iter().position(is_he);
        place.unwrap_or_else(|| panic!("the cast has no character '{character}'"))
    }

    pub fn character(&self, name: &Name) -> &Character {
        let man = self.men().swap_remove(self.man(name));
        man.character.expect("the place is a character's")
    }

    /// The places among [`Cast::men`] of all of them. The players have none.
    pub fn of(&self, who: &Who) -> Vec<usize> {
        let is_meant = |man: &Man| match who {
            Who::Humans => false,
            Who::Character(name) => man.character.is_some_and(|own| own.name == *name),
            Who::Company(Company::Group(group)) => man.group == group,
            Who::Company(Company::Side(side)) => self.groups[man.group].side == *side,
        };
        let men = self.men();
        let men = men.iter().enumerate();
        men.filter(|(_, man)| is_meant(man))
            .map(|(place, _)| place)
            .collect()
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
    /// The kinds of people that the waves of this group bring, each in its share. A group with none is no template.
    pub mix: Vec<Mix>,
    /// Where they live while nothing is wrong; None: where they are.
    pub life: Option<Routine>,
    /// How they take it when one of them does not come where he is waited for. None: they wait for nobody.
    pub missing: Option<Missing>,
    /// The groups to whose fights it comes.
    pub helps: Vec<Helps>,
    /// Who comes to it for the dead of other groups. It lives at a site.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub returns: Vec<Returns>,
    /// Its men look through night vision: by night they see almost as by day.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub night_vision: bool,
    /// Its men stay on the ground of its site: only a fight of its own takes them so far beyond. None: they go as others do.
    pub stays_home: Option<Metres>,
}

/// For each man of the group `of` who has died, one more man comes to this group, out of every player's sight, while it
/// has not fought yet. Each comes once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Returns {
    pub of: Name,
    /// So many come at the most with one player, and `per_player` more for each further one, but never more than `most`.
    /// None, too, once they are counted for a match.
    pub count: i64,
    pub per_player: Option<f64>,
    pub most: i64,
    pub person: Person,
    /// Where they may come in; none: the entries of the site.
    pub from: Vec<Name>,
    /// So long after a death the man for it sets out, seconds: drawn for each.
    pub after: Span,
    /// The number of the wave that they are in the cast: [`crate::Mission::number_waves`].
    pub wave: u16,
}

impl Returns {
    /// How many can come in a match of so many players.
    pub fn seats(&self, players: u8) -> i64 {
        let beyond_the_first = f64::from(players.saturating_sub(1));
        let asked = crate::for_match::half_up(self.count as f64 + self.per_player.unwrap_or(0.0) * beyond_the_first);
        (asked as i64).min(self.most).max(0)
    }
}

/// A group that hears a real fight of another one of its side comes to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Helps {
    pub group: Name,
    pub how: HelpWay,
    /// So long it takes them to make up their mind.
    pub after: Seconds,
    /// So far they hear a loud gun of that fight.
    pub hears: Metres,
    /// So many loud shots that go on make a fight to their ears.
    pub shots: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HelpWay {
    /// Round the side of where they believe the enemy is.
    #[default]
    Flank,
    /// Across the way by which the enemy would leave.
    Watch,
}

/// A man who is waited for and does not come is missed after a time of `after`, in seconds, from when he set out; the group is on
/// guard from then on, and `send` of its men go to look on the way that he would have come.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Missing {
    pub after: Span,
    pub send: i64,
}

/// A kind of person of a template group, and how many of a wave are of it: `share` of the group's shares.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mix {
    pub person: Person,
    pub share: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum People {
    Character(Character),
    /// So many without a name of their own.
    Unnamed {
        count: i64,
        /// So many more for each player beyond the first; None, too, once they are counted for a match.
        per_player: Option<f64>,
        person: Person,
    },
    /// So many of the wave of this number, who have no body until its step comes. Written only for a match.
    Wave {
        wave: u16,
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
    /// The face of the game's list that he has in every match. None: the one that his name gives him.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<u8>,
}

/// Where a character is at the start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub at: Name,
    /// False: he has no body until the story brings him.
    pub has_body: bool,
    /// How he holds himself as the mission begins, until the story tells him otherwise.
    pub pose: Option<Name>,
    /// Where he has his gun then; none: as any man has it.
    pub gun: Option<Gun>,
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
    /// The routes that they walk, of which one is drawn for a run; never none.
    pub routes: Vec<Name>,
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
            roll_calls,
            joined: _,
        } = self;
        each(NameKind::Side, players);
        relations.asks(each);
        groups.asks(each);
        roll_calls.asks(each);
    }
}

impl Asks for RollCall {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let RollCall {
            caller,
            at,
            asks,
            every: _,
        } = self;
        each(NameKind::Group, caller);
        each(NameKind::Point, at);
        all(NameKind::Group, asks, each);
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
        let Group {
            side,
            people,
            mix,
            life,
            missing: _,
            helps,
            returns,
            night_vision: _,
            stays_home: _,
        } = self;
        each(NameKind::Side, side);
        for Returns { of, count: _, per_player: _, most: _, person, from, after: _, wave: _ } in returns {
            each(NameKind::Group, of);
            person.asks(each);
            all(NameKind::Point, from, each);
        }
        for Helps { group, how: _, after: _, hears: _, shots: _ } in helps {
            each(NameKind::Group, group);
        }
        people.asks(each);
        for Mix { person, share: _ } in mix {
            person.asks(each);
        }
        life.asks(each);
    }
}

impl Asks for People {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            People::Character(character) => character.asks(each),
            People::Unnamed {
                count: _,
                per_player: _,
                person,
            }
            | People::Wave {
                wave: _,
                count: _,
                person,
            } => person.asks(each),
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
            face: _,
        } = self;
        person.asks(each);
        all(NameKind::Post, prefers, each);
        starts.asks(each);
        needed.asks(each);
    }
}

impl Asks for Start {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Start { at, has_body: _, pose, gun: _ } = self;
        each(NameKind::Point, at);
        all(NameKind::Pose, pose, each);
    }
}

impl Asks for Routine {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Routine::Site(site) => each(NameKind::Site, site),
            Routine::Patrol(Patrol {
                routes,
                formation: _,
                gap: _,
            }) => all(NameKind::Route, routes, each),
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
            face: None,
        })
    }

    fn unnamed(count: i64, look: &str) -> People {
        let person = person(look);
        People::Unnamed {
            count,
            per_player: None,
            person,
        }
    }

    /// Two workers and their miller in the group `mill`, a herder in `barn`, and a weaver, who goes with the players.
    fn a_cast() -> Cast {
        let group = |side, people| Group {
            side: name(side),
            people,
            mix: Vec::new(),
            life: None,
            missing: None,
            helps: Vec::new(),
            returns: Vec::new(),
            night_vision: false,
            stays_home: None,
        };
        Cast {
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
            roll_calls: Vec::new(),
            joined: BTreeMap::new(),
        }
    }

    #[test]
    fn a_name_means_the_places_of_its_men() {
        let cast = a_cast();
        let side = Company::Side(name("millers"));
        let group = Company::Group(name("mill"));
        assert_eq!(cast.of(&Who::Company(side)), [1, 2, 3, 4]);
        assert_eq!(cast.of(&Who::Company(group)), [2, 3, 4]);
        assert_eq!(cast.of(&Who::Character(name("miller"))), [4]);
        assert_eq!(cast.man(&name("miller")), 4);
        assert_eq!(cast.character(&name("miller")).name, name("miller"));
        assert!(cast.of(&Who::Humans).is_empty());
    }

    #[test]
    fn the_players_side_has_the_number_0_and_the_others_follow_by_their_names() {
        let mut cast = a_cast();
        cast.sides.extend([name("army"), name("herders")]);
        let sides = ["guests", "army", "herders", "millers"].map(name);
        assert_eq!(sides.map(|side| cast.side_number(&side)), [0, 1, 2, 3]);
        let men = cast.men();
        assert_eq!(
            men.iter().map(|man| man.side).collect::<Vec<_>>(),
            [0, 3, 3, 3, 3]
        );
    }

    #[test]
    fn a_man_who_joins_a_group_is_of_it_and_keeps_his_place() {
        let mut cast = a_cast();
        let mill = Company::Group(name("mill"));
        assert_eq!(cast.of(&Who::Company(mill.clone())), [2, 3, 4]);
        cast.join(1, name("mill"));
        assert_eq!(cast.of(&Who::Company(mill)), [1, 2, 3, 4]);
        assert!(cast.of(&Who::Company(Company::Group(name("barn")))).is_empty());
        assert_eq!(cast.men()[1].person.look.as_str(), "herder");
    }

    #[test]
    fn a_man_finds_a_host_of_his_own_side_at_a_site() {
        let mut cast = a_cast();
        cast.groups.get_mut(&name("mill")).unwrap().life = Some(Routine::Site(name("wheel")));
        assert_eq!(cast.host_at(&name("wheel"), 1), Some(&name("mill")));
        assert_eq!(cast.host_at(&name("wheel"), 0), None, "a weaver is no miller's");
        assert_eq!(cast.host_at(&name("wheel"), 2), None, "he is of it already");
    }

    #[test]
    fn as_many_return_as_there_are_players_up_to_the_most() {
        let returns = Returns {
            of: name("barn"),
            count: 0,
            per_player: Some(1.0),
            most: 2,
            person: person("own"),
            from: Vec::new(),
            after: Span { low: 20.0, high: 60.0 },
            wave: 0,
        };
        assert_eq!([1, 2, 3, 4].map(|players| returns.seats(players)), [0, 1, 2, 2]);
    }

    #[test]
    fn two_sides_are_hostile_unless_the_author_says_otherwise() {
        let [millers, guests, herders] = ["millers", "guests", "herders"].map(name);
        let mut cast = a_cast();
        cast.relations.push(Standing {
            sides: [guests.clone(), millers.clone()],
            relation: Relation::Neutral,
        });
        assert_eq!(cast.relation(&guests, &millers), Relation::Neutral);
        assert_eq!(cast.relation(&millers, &guests), Relation::Neutral);
        assert_eq!(cast.relation(&herders, &guests), Relation::Hostile);
        assert_eq!(cast.relation(&millers, &millers), Relation::Allied);
    }

    /// The match gives its bodies out by this order, and dresses each for good.
    #[test]
    fn the_players_own_side_comes_first_then_the_groups_by_name_and_their_people_as_written() {
        let cast = a_cast();
        let men = cast.men();
        let told: Vec<_> = men
            .iter()
            .map(|man| {
                let own_name = man.character.map(|character| character.name.as_str());
                let look = man.person.look.as_str();
                (man.group.as_str(), own_name, look, man.side)
            })
            .collect();
        assert_eq!(
            told,
            [
                ("weavers", Some("weaver"), "own", 0),
                ("barn", None, "herder", 1),
                ("mill", None, "worker", 1),
                ("mill", None, "worker", 1),
                ("mill", Some("miller"), "own", 1),
            ]
        );
    }
}
