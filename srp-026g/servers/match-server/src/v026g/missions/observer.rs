//! The match around a mission at one moment, as the server reckons it between the games' worlds: what the story's
//! conditions ask, what the players do and where its characters are, as one [`Scene`].

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::condition::Reading;
use mission::map::Position;
use mission::story::{Happening, PlayersPart};
use mission::cast::Changed;
use mission::words::{Alarm, Alert, Bark, Relation};
use mission::{Company, Member, Mission, Name, Spot, Who};

use super::bodies::Presence;
use super::crowd::{Crowd, Somebody};
use mission_run::carried::{ThingAt, Things};
use mission_run::doors::DoorNow;
use mission_run::in_play::Scene;
use super::men_in_places::MenInPlaces;
use mission_run::run::{WaveMen, World};
use mission_run::tell::{Around, Does, MATES_WITHIN};
use mission_run::watch::{Eye, Lying, Player, Press, Sight, is_at};
use mission_run::word::Friend;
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
    /// A player dead by the mission's rule: whoever was away from the match, this death is his own, not a life yet to show.
    Killed,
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
    /// Where each of those was who has given up his body and lives on without one.
    pub away: &'a dyn Fn(usize) -> Option<Position>,
    pub reckoned: &'a [Reckoned],
    /// How it stands with each of the mission's people.
    pub presence: &'a dyn Fn(usize) -> Presence,
    /// Whether the match holds each of the mission's people back until the story lets him come.
    pub is_held: &'a dyn Fn(usize) -> bool,
    /// The same for those who go with the players.
    pub friends: &'a dyn Fn(usize) -> Option<Friend>,
    /// How alert the group of each of the mission's people is now, and how alarmed it ever was; None: he is no man of a group
    /// on watch.
    pub watch: &'a dyn Fn(usize) -> Option<(Alert, Alarm)>,
    /// Whether his group counts on each of the mission's people who has come: on one who died and whom nobody has found or missed as on any
    /// other.
    pub counts_on: &'a dyn Fn(usize) -> bool,
    /// What the bots who play the people have done since the last look. The players read no more of what the dead have done;
    /// the story still hears that one saw a player, if he told of it while he lived.
    pub done: &'a [Did],
    /// The things that they have wrecked a part of since the last look.
    pub wrecked: &'a [Name],
    /// The places of the match that a fight threatens now (`Bots::threatened`).
    pub threatened: &'a BTreeSet<usize>,
    /// The things at which they work now, each with the time that the work still takes.
    pub at_work: &'a [(Name, Duration)],
    /// Who works at which, and who calls for help by radio, by the mission's list of its people.
    pub workers: &'a [(Name, usize)],
    pub calling: &'a [usize],
    pub things: &'a Things,
    /// Whether the man at the first place of the match sees the man at the second at this moment (`Bots::sees`).
    /// It is asked only for a story that reads it.
    pub sees: &'a dyn Fn(usize, usize) -> bool,
    /// Who holds this post now, by his number in the mission's list.
    pub holder: &'a dyn Fn(&Name) -> Option<usize>,
    /// How each of the mission's doors stands.
    pub doors: &'a BTreeMap<Name, DoorNow>,
    /// The places of the players at whom one of the people has just been shooting.
    pub under_fire: &'a BTreeSet<usize>,
    /// Where players have fired guns without silencers since the last look, and where their grenades have gone off.
    pub shots: &'a [Position],
    pub blasts: &'a [Position],
    /// How sides stand to each other where the story's steps have changed it.
    pub relations: &'a Changed,
    /// The characters who wait for a player to make a motion of two ([`Sight::waiting`]).
    pub waiting: &'a BTreeMap<Spot, PlayersPart>,
}

/// What is kept of a match between two looks at it.
#[derive(Default)]
pub struct Observer {
    /// The presses of each place's use key that no look has seen the end of.
    presses: BTreeMap<usize, Vec<Press>>,
    /// The places of the players who hold the aim key down now.
    aiming: BTreeSet<usize>,
    /// The places of the players whose voices are heard now.
    speaking: BTreeSet<usize>,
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

    /// These are the places of the players whose voices are heard from now on.
    pub fn hears(&mut self, speaking: BTreeSet<usize>) {
        self.speaking = speaking;
    }

    /// The player at `place` holds the aim key down from now on, or not.
    pub fn aim(&mut self, place: usize, is_down: bool) {
        if is_down {
            self.aiming.insert(place);
        } else {
            self.aiming.remove(&place);
        }
    }

    /// The match at this time of the story, in which the men of `parts` play their parts of its scenes.
    pub fn look<'m>(&mut self, mission: &'m Mission, at: Duration, reckoning: &Reckoning<'m>, parts: &BTreeMap<Name, usize>) -> Look<'m> {
        let Reckoning { places, away, reckoned, presence, is_held, friends, watch, counts_on, done, wrecked, threatened, at_work, workers, calling, things, doors, under_fire, shots, blasts, relations, holder, waiting, sees } =
            *reckoning;
        let there = |place: usize| reckoned.get(place).copied().unwrap_or(Reckoned::Empty);
        let men: Vec<Somebody> = (places.of_men().enumerate())
            .map(|(man, place)| Somebody {
                presence: presence(man),
                feet: place.and_then(|place| feet(there(place))).or_else(|| away(man)),
            })
            .collect();
        let (mut players, mut living, mut lying) = (Vec::new(), BTreeMap::new(), BTreeMap::new());
        let mut dead = BTreeSet::new();
        for place in places.players() {
            let now = match there(place) {
                Reckoned::Empty => {
                    self.presses.remove(&place);
                    self.aiming.remove(&place);
                    self.empty.insert(place);
                    continue;
                }
                // One who has come back is dead to the tracker until a world shows his new life: he is not yet seen.
                Reckoned::Dead if self.empty.contains(&place) => Reckoned::Unseen,
                shown @ (Reckoned::Alive { .. } | Reckoned::Fallen(_) | Reckoned::Killed) => {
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
            if let Reckoned::Dead | Reckoned::Killed = now {
                dead.insert(place);
            }
            let presence = match now {
                Reckoned::Dead | Reckoned::Killed => Presence::Dead,
                Reckoned::Empty | Reckoned::Unseen | Reckoned::Fallen(_) | Reckoned::Alive { .. } => Presence::Alive,
            };
            let feet = feet(now);
            players.push(Somebody { presence, feet });
            if let Reckoned::Alive { feet, eye, medkit, health, .. } = now {
                let presses = self.presses.get(&place).cloned().unwrap_or_default();
                let aims = self.aiming.contains(&place);
                living.insert(place, Player { feet, eye, medkit, aims, health, presses });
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
        let threatened_men = named().filter_map(|(man, someone)| {
            let is_one = places.place_of(man).is_some_and(|place| threatened.contains(&place));
            someone.character.filter(|_| is_one).map(|character| character.name.clone())
        });
        let character_of = |man: usize| {
            let is_there = men[man].presence == Presence::Alive;
            let place = places.place_of(man)?;
            let feet = men[man].feet.filter(|_| is_there)?;
            let health = match there(place) {
                Reckoned::Alive { health, .. } => health,
                Reckoned::Empty | Reckoned::Unseen | Reckoned::Dead | Reckoned::Killed | Reckoned::Fallen(_) => return None,
            };
            Some(Character {
                place,
                feet,
                health,
            })
        };
        // A part of a scene stands for its man wherever a character's name does.
        let own = named().filter_map(|(man, someone)| Some((someone.character?.name.clone(), man)));
        let played = parts.iter().map(|(part, &man)| (part.clone(), man));
        let characters = own.chain(played).filter_map(|(name, man)| Some((name, character_of(man)?)));
        let posts = mission.part_posts();
        let holders = posts.filter_map(|post| Some((post.clone(), holder(post)?)));
        let does = |did: &Did| {
            let man = places.man_at(did.by)?;
            // A call for help that nobody of the squad is near enough to know of is read by nobody.
            let is_near = || living.values().any(|player| men[man].feet.is_some_and(|feet| player.feet.distance(feet) <= MATES_WITHIN));
            if did.what == Bark::CallsHelp && !is_near() {
                return None;
            }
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
        let mut alerted = BTreeSet::new();
        for (man, someone) in cast.iter().enumerate() {
            if let Some(watch) = watch(man) {
                if watch.0 >= Alert::Suspicious
                    && let Some(place) = places.place_of(man)
                {
                    alerted.insert(place);
                }
                watches.entry(someone.group.clone()).or_insert(watch);
            }
        }
        // A man names whom he saw. A deed that names nobody was of no sight (a hit from nowhere), and one that names another of the
        // mission's people was of no player.
        let of_a_player = |did: &Did| did.caused_by.is_some_and(|place| places.man_at(place).is_none());
        let groups_call = done.iter().filter_map(|did| {
            let group = || Some(cast[places.man_at(did.by)?].group.clone());
            match did.what {
                Bark::SawYou if of_a_player(did) => group().map(Happening::Seen),
                Bark::Missing => group().map(Happening::Missing),
                Bark::FoundBody => group().map(Happening::BodyFound),
                _ => None,
            }
        });
        let groups_call = groups_call.collect();
        let of_thing = |(name, thing): (&Name, &ThingAt)| {
            let of_carrier = || feet(there(thing.carrier()?));
            Some((name.clone(), thing.lies().or_else(of_carrier)?))
        };
        let mut waves: BTreeMap<u16, WaveMen> = BTreeMap::new();
        for (man, member) in cast.iter().enumerate() {
            let Some(wave) = member.wave else {
                continue;
            };
            let men = waves.entry(wave).or_default();
            if is_held(man) {
                men.held += 1;
            } else if matches!(presence(man), Presence::Alive | Presence::Coming) {
                men.fighting += 1;
            }
        }
        Look {
            at,
            waves,
            watches,
            groups_call,
            threatened: threatened.clone(),
            alerted,
            shots: shots.to_vec(),
            blasts: blasts.to_vec(),
            threatened_men: threatened_men.collect(),
            counted_on: (0..cast.len()).map(counts_on).collect(),
            places,
            things,
            relations,
            doors,
            waiting,
            sees,
            done: done.iter().filter_map(does).collect(),
            wrecked: wrecked.to_vec(),
            under_fire: under_fire.clone(),
            speaking: self.speaking.clone(),
            at_work: at_work.to_vec(),
            workers: workers.to_vec(),
            calling: calling.to_vec(),
            characters: characters.collect(),
            holders: holders.collect(),
            parts: parts.clone(),
            friends: friends.collect(),
            living,
            crowd: Crowd {
                mission,
                men,
                players,
                fallen: lying.len(),
                things: things.iter().filter_map(of_thing).collect(),
            },
            lying,
            dead,
        }
    }
}

fn feet(there: Reckoned) -> Option<Position> {
    match there {
        Reckoned::Alive { feet, .. } | Reckoned::Fallen(Lying { feet, .. }) => Some(feet),
        Reckoned::Empty | Reckoned::Unseen | Reckoned::Dead | Reckoned::Killed => None,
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
    /// By the number of the wave: where its men stand.
    waves: BTreeMap<u16, WaveMen>,
    /// By group: how alert it is now, and how alarmed it ever was.
    watches: BTreeMap<Name, (Alert, Alarm)>,
    /// By the mission's list of its people: whether his group counts on him.
    counted_on: Vec<bool>,
    /// The groups of which a man has just told of a player that he saw him, a name for each who told.
    groups_call: Vec<Happening>,
    threatened: BTreeSet<usize>,
    alerted: BTreeSet<usize>,
    shots: Vec<Position>,
    blasts: Vec<Position>,
    threatened_men: BTreeSet<Name>,
    places: &'m MenInPlaces,
    things: &'m Things,
    relations: &'m Changed,
    doors: &'m BTreeMap<Name, DoorNow>,
    waiting: &'m BTreeMap<Spot, PlayersPart>,
    sees: &'m dyn Fn(usize, usize) -> bool,
    done: Vec<Does>,
    wrecked: Vec<Name>,
    /// The places of the players at whom one of the mission's people has just been shooting.
    under_fire: BTreeSet<usize>,
    speaking: BTreeSet<usize>,
    at_work: Vec<(Name, Duration)>,
    workers: Vec<(Name, usize)>,
    calling: Vec<usize>,
    crowd: Crowd<'m>,
    /// The players who live and stand, by their places.
    living: BTreeMap<usize, Player>,
    /// Where the players lie who have fallen, by their places.
    lying: BTreeMap<usize, Lying>,
    /// The places of the players who are dead.
    dead: BTreeSet<usize>,
    characters: BTreeMap<Name, Character>,
    friends: BTreeMap<Name, Friend>,
    /// Who holds each post that a part of a scene asks for.
    holders: BTreeMap<Name, usize>,
    parts: BTreeMap<Name, usize>,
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
                dead_men: self.crowd.dead_men(),
                men: self.crowd.living_men(),
                under_fire: self.under_fire.clone(),
                speaking: self.speaking.clone(),
                characters: characters.collect(),
                friends: self.friends.clone(),
                shots: self.shots.clone(),
                blasts: self.blasts.clone(),
                groups_call: self.groups_call.clone(),
                threatened: self.threatened.clone(),
                alerted: self.alerted.clone(),
                threatened_men: self.threatened_men.clone(),
                things: self.things.clone(),
                doors: self.doors.clone(),
                waiting: self.waiting.clone(),
                is_clear,
            },
            world: self,
            around: self,
            done: &self.done,
            wrecked: &self.wrecked,
            held_for: Duration::ZERO,
            at_work: &self.at_work,
            workers: &self.workers,
            calling: &self.calling,
        }
    }

    /// Whether he lives, and a player's word holds him.
    fn waits(&self, character: &Name) -> bool {
        let friend = self.friends.get(character).filter(|_| self.characters.contains_key(character));
        friend.is_some_and(Friend::waits)
    }

    fn counted(&self, member: &Member) -> usize {
        let who = match member {
            Member::Character(name) => Who::Character(name.clone()),
            Member::Group(name) => Who::Company(Company::Group(name.clone())),
        };
        let men = self.crowd.mission.cast.of(&who).into_iter();
        men.filter(|&man| self.counted_on[man]).count()
    }

    /// Whether whoever has this place of the match is one of these.
    fn is_one_of(&self, place: usize, who: &Who) -> bool {
        let cast = &self.crowd.mission.cast;
        match self.places.man_at(place) {
            Some(man) => cast.of(who).contains(&man),
            None => cast.has_players(who),
        }
    }

    /// Whether one of these has the thing in his hands. None: whether anybody has.
    fn is_carried(&self, thing: &Name, by: Option<&Who>) -> bool {
        self.things[thing].carrier().is_some_and(|carrier| by.is_none_or(|who| self.is_one_of(carrier, who)))
    }

    /// Whether one of these has put the thing down for good. None: whether anybody has.
    fn is_delivered(&self, thing: &Name, by: Option<&Who>) -> bool {
        match self.things[thing] {
            ThingAt::Delivered { by: carrier, .. } => by.is_none_or(|who| self.is_one_of(carrier, who)),
            ThingAt::Nowhere | ThingAt::Ground(_) | ThingAt::SetDown(_) | ThingAt::Hands(_) => false,
        }
    }

    /// How many living foes inside the area the character sees. He has to live, stand and have a body.
    fn foes_seen(&self, by: &Name, area: &Name) -> usize {
        let Some(eye) = self.characters.get(by) else {
            return 0;
        };
        let is_seen = |man| self.places.place_of(man).is_some_and(|him| (self.sees)(eye.place, him));
        self.crowd.foes_seen(area, &|sides| self.relation(sides), is_seen)
    }

    fn health(&self, character: &Name) -> f64 {
        let part = self.parts.get(character).copied();
        let man = part.unwrap_or_else(|| self.crowd.mission.cast.man(character));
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
    fn door(&self, door: &Name) -> DoorNow {
        self.doors.get(door).copied().unwrap_or_default()
    }

    fn number(&self, reading: &Reading) -> f64 {
        match reading {
            Reading::Open(door) => f64::from(u8::from(self.door(door).open)),
            Reading::Health(character) => self.health(character),
            Reading::Sees { by, area } => self.foes_seen(by, area) as f64,
            Reading::Waiting(character) => f64::from(u8::from(self.waits(character))),
            Reading::Counted(member) => self.counted(member) as f64,
            Reading::Carried(thing) => f64::from(u8::from(self.is_carried(thing, None))),
            Reading::HeldBy { thing, who } => f64::from(u8::from(self.is_carried(thing, Some(who)))),
            Reading::Delivered(thing) => f64::from(u8::from(self.is_delivered(thing, None))),
            reading => (self.crowd.number(reading, &|sides| self.relation(sides)))
                .unwrap_or_else(|| {
                    // No mission that asks it is offered.
                    log::error!("A mission asks {reading:?}, which no match of this server answers: it reads 0");
                    0.0
                }),
        }
    }

    /// A group none of whose men is on watch knows of nobody.
    fn alert(&self, group: &Name) -> Alert {
        self.watches.get(group).map_or(Alert::Calm, |&(alert, _)| alert)
    }

    fn alarm(&self, group: &Name) -> Alarm {
        self.watches.get(group).map_or(Alarm::Calm, |&(_, alarm)| alarm)
    }

    fn wave(&self, wave: u16) -> WaveMen {
        self.waves.get(&wave).copied().unwrap_or_default()
    }

    fn relation(&self, sides: &[Name; 2]) -> Relation {
        let [one, other] = sides;
        self.crowd.mission.cast.relation_since(self.relations, one, other)
    }

    fn holder(&self, post: &Name) -> Option<usize> {
        self.holders.get(post).copied()
    }

    fn is_so(&self, happening: &Happening) -> bool {
        match happening {
            Happening::Enter { area, who } => {
                let (map, cast) = (&self.crowd.mission.map, &self.crowd.mission.cast);
                let is_inside = |feet: Position| map.is_inside(area, feet);
                let men = self.crowd.living_men();
                let is_a_player = cast.has_players(who) && self.living.values().any(|player| is_inside(player.feet));
                is_a_player || cast.of(who).iter().any(|man| men.get(man).is_some_and(|&feet| is_inside(feet)))
            }
            Happening::Arrived { who, at } => {
                let character = self.characters.get(who);
                character.is_some_and(|character| is_at(&self.crowd.mission.map, at, character.feet))
            }
            Happening::Taken { thing, by } => self.is_carried(thing, by.as_ref()),
            Happening::Delivered { thing, by } => self.is_delivered(thing, by.as_ref()),
            // Nothing is played to its end yet, and what else happens does not last.
            Happening::Done(_)
            | Happening::Use { .. }
            | Happening::Seen(_)
            | Happening::Missing(_)
            | Happening::BodyFound(_)
            | Happening::Human(_)
            | Happening::Tripped(_)
            | Happening::Dropped(_)
            | Happening::Shot(_)
            | Happening::Grenade(_)
            | Happening::Look { .. }
            | Happening::Opened { .. }
            | Happening::Shouted { .. } => false,
            // The story knows what has been sprung, and which pressures are spent.
            Happening::Sprung(_) | Happening::Spent(_) => false,
            // What a target has left the story keeps itself, and the dead it counts by the reading.
            Happening::Damaged(_) | Happening::Mended(_) | Happening::Destroyed(_) | Happening::Killed(_) => false,
            // The story knows what has been found, thrown and pulled, and asks nobody.
            Happening::Found(_) | Happening::Thrown(_) | Happening::Pulled { .. } | Happening::Loses(_) | Happening::Does { .. } => false,
        }
    }
}

impl Look<'_> {
    /// Whether a living foe of the players of a group that `counts` stands within so many metres.
    fn has_foe_within(&self, from: Position, metres: f64, counts: impl Fn(&Name) -> bool) -> bool {
        let cast = &self.crowd.mission.cast;
        let foes = cast.foes();
        cast.men().iter().zip(&self.crowd.men).any(|(someone, man)| {
            man.presence == Presence::Alive
                && man.feet.is_some_and(|feet| feet.distance(from) <= metres)
                && foes.contains(&cast.groups[someone.group].side)
                && counts(someone.group)
        })
    }
}

impl Around for Look<'_> {
    fn place_of(&self, character: &Name) -> Option<usize> {
        Some(self.characters.get(character)?.place)
    }

    fn distance(&self, player: usize, character: &Name) -> Option<f64> {
        self.away(player, self.characters.get(character)?.feet)
    }

    fn is_foe_alarmed_within(&self, from: Position, metres: f64) -> bool {
        self.has_foe_within(from, metres, |group| self.alert(group) != Alert::Calm)
    }

    fn is_foe_within(&self, from: Position, metres: f64) -> bool {
        self.has_foe_within(from, metres, |_| true)
    }

    fn height(&self, player: usize) -> Option<f64> {
        let standing = self.living.get(&player).map(|player| player.feet);
        Some(standing.or_else(|| self.lying.get(&player).map(|fallen| fallen.feet))?.y)
    }

    fn away(&self, player: usize, from: Position) -> Option<f64> {
        let standing = self.living.get(&player).map(|player| player.feet);
        Some(standing.or_else(|| self.lying.get(&player).map(|fallen| fallen.feet))?.distance(from))
    }
}
