//! The match around a mission at one moment, as the server reckons it between the games' worlds: what the story's
//! conditions ask, what the players do and where its characters are, as one [`Scene`].

use std::collections::BTreeMap;
use std::time::Duration;

use mission::condition::Reading;
use mission::map::Position;
use mission::story::Happening;
use mission::words::{Alarm, Alert, Bark, Relation};
use mission::{Mission, Name};

use super::bodies::Presence;
use super::crowd::{Crowd, Somebody};
use super::in_play::Scene;
use super::men_in_places::MenInPlaces;
use super::run::World;
use super::tell::{Around, Does};
use super::watch::{Eye, Player, Press, Sight, is_at};
use super::word::Friend;
use crate::v026g::bots::Did;

#[cfg(test)]
mod tests;

/// A place of the match as the server reckons it now.
#[derive(Clone, Copy, Debug)]
pub enum Reckoned {
    /// Nobody is in the match there.
    Empty,
    /// No world has shown who is there yet.
    Unseen,
    Dead,
    Alive {
        feet: Position,
        eye: Eye,
        /// In per cent.
        health: f64,
    },
}

/// How it stands with one of the mission's people.
#[derive(Clone, Debug)]
pub struct OfMan {
    pub presence: Presence,
    /// For one who goes with the players.
    pub friend: Option<Friend>,
    /// How alert his group is now, and how alarmed it ever was; None: he is no man of a group on watch.
    pub watch: Option<(Alert, Alarm)>,
}

/// What is kept of a match between two looks at it.
#[derive(Default)]
pub struct Observer {
    /// The presses of each place's use key that no look has seen the end of.
    presses: BTreeMap<usize, Vec<Press>>,
}

impl Observer {
    /// From this time of the story on, the player at `place` holds the use key down, or not.
    pub fn use_key(&mut self, place: usize, at: Duration, is_down: bool) {
        let presses = self.presses.entry(place).or_default();
        let held = presses.last_mut().filter(|press| press.up.is_none());
        match (held, is_down) {
            (None, true) => presses.push(Press { down: at, up: None }),
            (Some(press), false) => press.up = Some(at),
            (None, false) | (Some(_), true) => {}
        }
    }

    /// The match at this time of the story. `places`: which of the mission's people has which. `of_man`: how it stands with each
    /// of them. `done`: what the bots who play them have done since the last look. The players read no more of what the dead have
    /// done; the story still hears that one saw a player, if he told of it while he lived.
    pub fn look<'m>(
        &mut self,
        mission: &'m Mission,
        places: &MenInPlaces,
        at: Duration,
        reckoned: &[Reckoned],
        of_man: impl Fn(usize) -> OfMan,
        done: &[Did],
    ) -> Look<'m> {
        let there = |place: usize| reckoned.get(place).copied().unwrap_or(Reckoned::Empty);
        let of_men: Vec<OfMan> = (0..places.of_men().count()).map(of_man).collect();
        let men: Vec<Somebody> = (places.of_men().zip(&of_men))
            .map(|(place, his)| Somebody {
                presence: his.presence,
                feet: place.and_then(|place| feet(there(place))),
            })
            .collect();
        let (mut players, mut living) = (Vec::new(), BTreeMap::new());
        for place in places.players() {
            let now = there(place);
            if matches!(now, Reckoned::Empty) {
                self.presses.remove(&place);
                continue;
            }
            let presence = match now {
                Reckoned::Dead => Presence::Dead,
                Reckoned::Empty | Reckoned::Unseen | Reckoned::Alive { .. } => Presence::Alive,
            };
            let feet = feet(now);
            players.push(Somebody { presence, feet });
            if let Reckoned::Alive { feet, eye, .. } = now {
                let presses = self.presses.get(&place).cloned().unwrap_or_default();
                living.insert(place, Player { feet, eye, presses });
            }
        }
        for presses in self.presses.values_mut() {
            presses.retain(|press| press.up.is_none());
        }
        let named = || mission.cast.men().into_iter().enumerate();
        let friends = named().filter_map(|(man, someone)| {
            let character = someone.character?;
            Some((character.name.clone(), of_men[man].friend.clone()?))
        });
        let characters = named().filter_map(|(man, someone)| {
            let name = someone.character?.name.clone();
            let is_there = men[man].presence == Presence::Alive;
            let place = places.place_of(man)?;
            let feet = men[man].feet.filter(|_| is_there)?;
            let health = match there(place) {
                Reckoned::Alive { health, .. } => health,
                Reckoned::Empty | Reckoned::Unseen | Reckoned::Dead => return None,
            };
            Some((
                name,
                Character {
                    place,
                    feet,
                    health,
                },
            ))
        });
        let does = |did: &Did| {
            let man = places.man_at(did.by)?;
            Some(Does {
                man,
                what: did.what,
                at: men[man].feet?,
                caused_by: did.caused_by,
                within: did.within_m.map(f64::from),
            })
        };
        let cast = mission.cast.men();
        let mut watches = BTreeMap::new();
        for (man, his) in cast.iter().zip(&of_men) {
            if let Some(watch) = his.watch {
                watches.entry(man.group.clone()).or_insert(watch);
            }
        }
        // A man names whom he saw. A deed that names nobody was of no sight (a hit from nowhere), and one that names another of the
        // mission's people was of no player.
        let of_a_player = |did: &&Did| did.caused_by.is_some_and(|place| places.man_at(place).is_none());
        let has_seen = done.iter().filter(|did| did.what == Bark::SawYou).filter(of_a_player);
        let has_seen = has_seen.filter_map(|did| Some(cast[places.man_at(did.by)?].group.clone()));
        Look {
            at,
            watches,
            has_seen: has_seen.collect(),
            done: done.iter().filter_map(does).collect(),
            characters: characters.collect(),
            friends: friends.collect(),
            living,
            crowd: Crowd {
                mission,
                men,
                players,
            },
        }
    }
}

fn feet(there: Reckoned) -> Option<Position> {
    match there {
        Reckoned::Alive { feet, .. } => Some(feet),
        Reckoned::Empty | Reckoned::Unseen | Reckoned::Dead => None,
    }
}

/// A character of the mission who has a body that lives.
#[derive(Clone, Copy)]
struct Character {
    place: usize,
    feet: Position,
    health: f64,
}

/// The match at one moment. What it has no answer for no story asks: a mission that would is refused as the server starts
/// ([`super::unmet`]).
pub struct Look<'m> {
    at: Duration,
    /// By group: how alert it is now, and how alarmed it ever was.
    watches: BTreeMap<Name, (Alert, Alarm)>,
    /// The groups of which a man has just told of a player that he saw him, a name for each who told.
    has_seen: Vec<Name>,
    done: Vec<Does>,
    crowd: Crowd<'m>,
    /// The players who live, by their places.
    living: BTreeMap<usize, Player>,
    characters: BTreeMap<Name, Character>,
    friends: BTreeMap<Name, Friend>,
}

impl Look<'_> {
    /// `is_clear`: whether nothing of the map stands between two places.
    pub fn scene<'a>(&'a self, is_clear: &'a dyn Fn(Position, Position) -> bool) -> Scene<'a> {
        let characters = self.characters.iter();
        let characters = characters.map(|(name, character)| (name.clone(), character.feet));
        Scene {
            sight: Sight {
                at: self.at,
                players: self.living.clone(),
                characters: characters.collect(),
                friends: self.friends.clone(),
                has_seen: self.has_seen.clone(),
                is_clear,
            },
            world: self,
            around: self,
            done: &self.done,
        }
    }

    /// Whether he lives, and a player's word holds him.
    fn waits(&self, character: &Name) -> bool {
        let friend = self.friends.get(character).filter(|_| self.characters.contains_key(character));
        friend.is_some_and(Friend::waits)
    }

    fn health(&self, character: &Name) -> f64 {
        let man = self.crowd.mission.cast.man(character);
        let is_dead = self.crowd.men[man].presence == Presence::Dead;
        match self.characters.get(character) {
            Some(character) => character.health,
            None if is_dead => 0.0,
            // He has no body that could be hurt.
            None => 100.0,
        }
    }
}

impl World for Look<'_> {
    fn number(&self, reading: &Reading) -> f64 {
        match reading {
            Reading::Health(character) => self.health(character),
            Reading::Waiting(character) => f64::from(u8::from(self.waits(character))),
            reading => (self.crowd.number(reading, &|sides| self.relation(sides)))
                .unwrap_or_else(|| unreachable!("a mission that asks {reading:?} is not played")),
        }
    }

    /// A group none of whose men is on watch knows of nobody.
    fn alert(&self, group: &Name) -> Alert {
        self.watches.get(group).map_or(Alert::Calm, |&(alert, _)| alert)
    }

    fn alarm(&self, group: &Name) -> Alarm {
        self.watches.get(group).map_or(Alarm::Calm, |&(_, alarm)| alarm)
    }

    fn relation(&self, sides: &[Name; 2]) -> Relation {
        let [one, other] = sides;
        self.crowd.mission.cast.relation(one, other)
    }

    fn answer(&self, _: &Name) -> Option<Name> {
        None
    }

    fn is_so(&self, happening: &Happening) -> bool {
        match happening {
            Happening::Enter(area) => {
                let map = &self.crowd.mission.map;
                let mut players = self.living.values();
                players.any(|player| map.is_inside(area, player.feet))
            }
            Happening::Arrived { who, at } => {
                let character = self.characters.get(who);
                character.is_some_and(|character| is_at(&self.crowd.mission.map, at, character.feet))
            }
            // Nothing is played to its end yet, and what else happens does not last.
            Happening::Done(_) | Happening::Use { .. } | Happening::Seen(_) => false,
        }
    }
}

impl Around for Look<'_> {
    fn place_of(&self, character: &Name) -> Option<usize> {
        Some(self.characters.get(character)?.place)
    }

    fn distance(&self, player: usize, character: &Name) -> Option<f64> {
        self.away(player, self.characters.get(character)?.feet)
    }

    fn away(&self, player: usize, from: Position) -> Option<f64> {
        Some(self.living.get(&player)?.feet.distance(from))
    }
}
