//! The match around a mission at one moment, as the server reckons it between the games' worlds: what the story's
//! conditions ask, what the players do and where its characters are, as one [`Scene`].

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::condition::Reading;
use mission::map::Position;
use mission::story::Happening;
use mission::words::{Alarm, Alert, Relation};
use mission::{Mission, Name};

use super::bodies::Presence;
use super::crowd::{Crowd, Somebody};
use super::in_play::Scene;
use super::men_in_places::MenInPlaces;
use super::run::World;
use super::tell::{Around, Does};
use super::watch::{Eye, Lying, Player, Press, Sight, is_at};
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
    /// A player who was hit dead lies, and waits for a mate to help him up.
    Fallen(Lying),
    Alive {
        feet: Position,
        eye: Eye,
        /// In per cent.
        health: f64,
        medkit: bool,
    },
}

/// What the server reckons of a match, for one look at it.
#[derive(Clone, Copy)]
pub struct Reckoning<'a> {
    /// Which of the mission's people has which place.
    pub places: &'a MenInPlaces,
    pub reckoned: &'a [Reckoned],
    /// How it stands with each of the mission's people.
    pub presence: &'a dyn Fn(usize) -> Presence,
    /// The same for those who go with the players.
    pub friends: &'a dyn Fn(usize) -> Option<Friend>,
    /// What the bots who play the people have done since the last look; what the dead have done is told no more.
    pub done: &'a [Did],
}

/// What is kept of a match between two looks at it.
#[derive(Default)]
pub struct Observer {
    /// The presses of each place's use key that no look has seen the end of.
    presses: BTreeMap<usize, Vec<Press>>,
    /// The players' places that have been empty and have not shown a life since: whoever is there now has just come.
    empty: BTreeSet<usize>,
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

    /// The match at this time of the story.
    pub fn look<'m>(&mut self, mission: &'m Mission, at: Duration, reckoning: &Reckoning) -> Look<'m> {
        let Reckoning { places, reckoned, presence, friends, done } = *reckoning;
        let there = |place: usize| reckoned.get(place).copied().unwrap_or(Reckoned::Empty);
        let men: Vec<Somebody> = (places.of_men().enumerate())
            .map(|(man, place)| Somebody {
                presence: presence(man),
                feet: place.and_then(|place| feet(there(place))),
            })
            .collect();
        let (mut players, mut living, mut lying) = (Vec::new(), BTreeMap::new(), BTreeMap::new());
        let mut dead = BTreeSet::new();
        for place in places.players() {
            let now = match there(place) {
                Reckoned::Empty => {
                    self.presses.remove(&place);
                    self.empty.insert(place);
                    continue;
                }
                // One who has come back is dead to the tracker until a world shows his new life: he is not yet seen.
                Reckoned::Dead if self.empty.contains(&place) => Reckoned::Unseen,
                shown @ (Reckoned::Alive { .. } | Reckoned::Fallen(_)) => {
                    self.empty.remove(&place);
                    shown
                }
                other => other,
            };
            // A fallen player uses nothing and is in no area, but he is in the match and hears.
            if let Reckoned::Fallen(fallen) = now {
                self.presses.remove(&place);
                lying.insert(place, fallen);
                continue;
            }
            if let Reckoned::Dead = now {
                dead.insert(place);
            }
            let presence = match now {
                Reckoned::Dead => Presence::Dead,
                Reckoned::Empty | Reckoned::Unseen | Reckoned::Fallen(_) | Reckoned::Alive { .. } => Presence::Alive,
            };
            let feet = feet(now);
            players.push(Somebody { presence, feet });
            if let Reckoned::Alive { feet, eye, medkit, .. } = now {
                let presses = self.presses.get(&place).cloned().unwrap_or_default();
                living.insert(place, Player { feet, eye, medkit, presses });
            }
        }
        for presses in self.presses.values_mut() {
            presses.retain(|press| press.up.is_none());
        }
        let named = || mission.cast.men().into_iter().enumerate();
        let friends = named().filter_map(|(man, someone)| {
            let character = someone.character?;
            Some((character.name.clone(), friends(man)?))
        });
        let characters = named().filter_map(|(man, someone)| {
            let name = someone.character?.name.clone();
            let is_there = men[man].presence == Presence::Alive;
            let place = places.place_of(man)?;
            let feet = men[man].feet.filter(|_| is_there)?;
            let health = match there(place) {
                Reckoned::Alive { health, .. } => health,
                Reckoned::Empty | Reckoned::Unseen | Reckoned::Dead | Reckoned::Fallen(_) => return None,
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
        Look {
            at,
            done: done.iter().filter_map(does).collect(),
            characters: characters.collect(),
            friends: friends.collect(),
            living,
            crowd: Crowd {
                mission,
                men,
                players,
                fallen: lying.len(),
            },
            lying,
            dead,
        }
    }
}

fn feet(there: Reckoned) -> Option<Position> {
    match there {
        Reckoned::Alive { feet, .. } | Reckoned::Fallen(Lying { feet, .. }) => Some(feet),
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
    done: Vec<Does>,
    crowd: Crowd<'m>,
    /// The players who live and stand, by their places.
    living: BTreeMap<usize, Player>,
    /// Where the players lie who have fallen, by their places.
    lying: BTreeMap<usize, Lying>,
    /// The places of the players who are dead.
    dead: BTreeSet<usize>,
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
                down: self.lying.clone(),
                dead: self.dead.clone(),
                characters: characters.collect(),
                friends: self.friends.clone(),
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
                .unwrap_or_else(|| {
                    // No mission that asks it is offered.
                    log::error!("A mission asks {reading:?}, which no match of this server answers: it reads 0");
                    0.0
                }),
        }
    }

    fn alert(&self, group: &Name) -> Alert {
        // No mission that asks it is offered.
        log::error!("A mission asks how alert '{group}' is, which no match of this server answers: it reads calm");
        Alert::Calm
    }

    fn alarm(&self, group: &Name) -> Alarm {
        // No mission that asks it is offered.
        log::error!("A mission asks for the alarm of '{group}', which no match of this server answers: it reads calm");
        Alarm::Calm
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
            Happening::Done(_) | Happening::Use { .. } | Happening::Seen(_) | Happening::Human(_) => false,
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
        let standing = self.living.get(&player).map(|player| player.feet);
        Some(standing.or_else(|| self.lying.get(&player).map(|fallen| fallen.feet))?.distance(from))
    }
}
