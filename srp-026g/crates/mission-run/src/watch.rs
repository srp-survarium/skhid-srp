//! What the players do, as the story hears of it: somebody comes into an area, uses a thing of the story's, looks at
//! something, fires or throws a grenade in an area, falls, is helped up or dies. And one of the mission's people comes into
//! an area, a character of the story comes to a point, and a thing is taken, falls or is delivered.
//!
//! **A use** is the game's own: it begins only as the key goes down, on what the player looks at within the key's reach. It
//! lasts while he holds the key and looks at the same. Whoever lets go or looks away has to press the key anew. A key that
//! was down before the player came into the match, or lived again, uses nothing.
//!
//! Only what fires a rule now can be used ([`Run::uses`]), and just that is offered to whoever looks at it ([`offered`]).
//!
//! **A fallen mate goes first**: while a player looks at one within his reach the key is for helping him up, as in the
//! player's own game, and nothing of the story's is offered to him or used by him.
//!
//! **At a friend** who takes a player's word and at whom no rule waits for a use, the key is that word.

#![forbid(unsafe_code)]

mod aim;
mod gaze;
#[cfg(test)]
mod tests;

pub use aim::Eye;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::cast::Cast;
use mission::map::Position;
use mission::story::{DoorWord, Happening, PlayersPart};
use mission::words::HumanEvent;
use mission::{Company, Map, Mission, Name, Seconds, Spot, Who};

use self::gaze::Gazes;

use super::carried::{Things, changes};
use super::doors::DoorNow;
use super::run::{Happened, Run, Use, UseDoes, World};
use super::word::{Friend, FriendWord};

/// The match as the watch sees it at one moment.
pub struct Sight<'a> {
    pub at: Duration,
    /// The players who live and stand, by their places in the match.
    pub players: BTreeMap<usize, Player>,
    /// The players who lie and wait to be helped up, by their places.
    pub down: BTreeMap<usize, Lying>,
    /// The places of the players who are shown dead.
    pub dead: BTreeSet<usize>,
    /// The mission's people who are dead, by their places among them ([`mission::cast::Cast::men`]).
    pub dead_men: BTreeSet<usize>,
    /// Where the feet of the mission's people are who live in the match, by the same places.
    pub men: BTreeMap<usize, Position>,
    /// The places of the players at whom somebody has just been shooting.
    pub under_fire: BTreeSet<usize>,
    /// The places of the players whose voices are heard now, in the voice chat.
    pub speaking: BTreeSet<usize>,
    /// Where the feet of the story's characters are who live in the match.
    pub characters: BTreeMap<Name, Position>,
    /// Those of the story's characters who go with the players.
    pub friends: BTreeMap<Name, Friend>,
    /// Where players have fired guns without silencers since the last look, and where their grenades have gone off.
    pub shots: Vec<Position>,
    pub blasts: Vec<Position>,
    /// Those of the story's characters who are themselves among the bodies that a fight threatens ([`Sight::threatened`]).
    pub threatened_men: BTreeSet<Name>,
    /// What men have just called out for their groups: that one saw a player, misses a mate or found one dead. One for
    /// each man who called.
    pub groups_call: Vec<Happening>,
    /// The places of the match whose bodies a foe sees now, or by whom a shot has just fallen.
    pub threatened: BTreeSet<usize>,
    /// The places of the match whose own bots are at `Alert::Suspicious` or higher (breaks ambient world scenes without
    /// mutating `threatened`).
    pub alerted: BTreeSet<usize>,
    pub things: Things,
    /// How each of the mission's doors stands.
    pub doors: BTreeMap<Name, DoorNow>,
    /// The characters who wait for a player to make a motion of two with them, each with what that player does.
    pub waiting: BTreeMap<Spot, PlayersPart>,
    /// Whether nothing of the map stands between two places.
    pub is_clear: &'a dyn Fn(Position, Position) -> bool,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub feet: Position,
    pub eye: Eye,
    pub medkit: bool,
    /// He holds his sights up.
    pub aims: bool,
    /// What the server reckons of his health: a hit takes from it.
    pub health: f64,
    /// Every press of the use key that has not ended before the last look, in their order.
    pub presses: Vec<Press>,
}

/// A player who lies and waits to be helped up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lying {
    pub feet: Position,
    pub medkit: bool,
}

/// The use key went down, and up again if it is not held any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub down: Duration,
    pub up: Option<Duration>,
}

/// What the watch remembers from one look to the next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Watch {
    /// When it last looked.
    looked: Duration,
    players: BTreeMap<usize, Before>,
    /// The points that each character was at.
    characters: BTreeMap<Name, BTreeSet<Name>>,
    /// The areas that each of the mission's people was in.
    men: BTreeMap<usize, BTreeSet<Name>>,
    things: Things,
    /// The places of the players who stood then, and of those who lay, from whom what has become of them is told.
    stood: BTreeSet<usize>,
    down: BTreeSet<usize>,
    /// The mission's people who were dead then.
    dead_men: BTreeSet<usize>,
}

/// A player as he was last seen.
#[derive(Clone, Debug, PartialEq)]
struct Before {
    /// The areas that he was in.
    inside: BTreeSet<Name>,
    /// When the last press of his key began that is known. News of a press can come late, so a later one is new even if it
    /// began before the last look.
    pressed: Duration,
    hold: Option<Hold>,
    gazes: Gazes,
    health: f64,
}

/// The key is held at the spot, and has been counted for so long.
#[derive(Clone, Debug, PartialEq)]
struct Hold {
    spot: Spot,
    counted: Duration,
}

/// What the watch has seen since its last look.
#[derive(Debug, Default, PartialEq)]
pub struct Seen {
    pub happened: Vec<Happened>,
    pub told: Vec<ToldAFriend>,
    /// The player who has just taken a thing with the use key, by the thing; of two at once the one at the earlier place.
    pub takers: BTreeMap<Name, usize>,
    /// What players have done with a carried thing. The story hears of it as the world shows it changing hands.
    pub handled: Vec<Handled>,
    /// What players have told doors with the use key, one word each: two who open at once open once.
    pub turned: BTreeMap<Name, DoorWord>,
    /// The player who has pressed to make a motion of two with a waiting character, by the character: of several the
    /// first to press, and of two in one moment the one at the earlier place.
    pub joined: BTreeMap<Name, usize>,
    /// The players who hold the key at a use that has them make a motion, each with the work's name.
    pub working: Vec<(usize, Name)>,
    /// What has become of players, each with his place in the match; the story hears the same without the places.
    pub fates: Vec<(usize, HumanEvent)>,
}

/// The player at this place in the match tells this character something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToldAFriend {
    pub by: usize,
    pub friend: Name,
    pub word: FriendWord,
}

/// The player at this place in the match has held the use key for as long as it takes to take the carried thing up, or to
/// put it down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handled {
    pub by: usize,
    pub handling: Handling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handling {
    TakeUp,
    /// At the place where the mission has a player put it down for good.
    PutDown,
}

/// What a player could do with the use key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Offer<'a> {
    Use(Use<'a>),
    /// A word for the friend of this name.
    Word(&'a Name, FriendWord),
}

impl Watch {
    /// The same as it is kept to go on from: nobody holds a key at anything or looks at anything, and nothing is told of what became of the
    /// players in between, only what becomes of them from the next look on.
    pub fn as_kept(&self) -> Watch {
        let mut watch = self.clone();
        for before in watch.players.values_mut() {
            before.hold = None;
            before.gazes.clear();
        }
        watch.stood.clear();
        watch.down.clear();
        watch
    }

    /// What has happened since the last look. A player who comes into the match, or lives again, comes into the areas
    /// where he stands.
    pub fn look(&mut self, sight: &Sight, run: &Run, world: &dyn World) -> Seen {
        let map = &run.mission().map;
        let uses = uses_now(sight, run, world);
        let looked_for = run.looked_for(sight.at, world);
        let cast = &run.mission().cast;
        let mut seen = Seen::default();
        let happened = &mut seen.happened;
        seen.fates = self.fates(sight).collect();
        let told = |&(_, what): &(usize, HumanEvent)| Happened { at: sight.at, what: Happening::Human(what) };
        happened.extend(seen.fates.iter().map(told));
        happened.extend(self.deaths(sight, cast));
        // A target is mended by one player at a time: who holds the key at it keeps it from the others.
        let mends = |spot: &Spot| uses.iter().any(|one| matches!(one.does, UseDoes::Mends(_)) && one.spot == spot);
        let holds = self.players.iter().filter_map(|(place, before)| Some((before.hold.as_ref()?.spot.clone(), *place)));
        let mut mending: BTreeMap<Spot, usize> = holds.filter(|(spot, _)| mends(spot)).collect();
        let mut players = BTreeMap::new();
        let mut first_presses: BTreeMap<Name, (Duration, usize)> = BTreeMap::new();
        for (place, player) in &sight.players {
            let before = self.players.remove(place);
            let mut before = before.unwrap_or_else(|| Before::first_after(self.looked, player.health));
            // A hit while he mends, or is at a motion of his hands, loses what he has done, as when a mate is helped up.
            let moves = |spot: &Spot| uses.iter().any(|one| one.spot == spot && one.motion.is_some());
            if player.health < before.health && before.hold.as_ref().is_some_and(|hold| mends(&hold.spot) || moves(&hold.spot)) {
                before.hold = None;
            }
            let inside = areas_at(map, player.feet);
            let entered = inside.difference(&before.inside).cloned();
            happened.extend(entered.map(|area| Happened {
                at: sight.at,
                what: Happening::Enter { area, who: Who::Humans },
            }));
            let his_uses = open_to(&uses, *place, sight);
            let friends = friends(sight, &his_uses);
            let (gazes, looked) = gaze::goes_on(&before.gazes, player, &looked_for, sight, run.mission());
            happened.extend(looked);
            let looks_at = player.looks_at(spots(&his_uses, &friends), sight, run.mission());
            mending.retain(|spot, holder| holder != place || looks_at == Some(spot));
            let looks_at = looks_at.filter(|spot| mending.get(*spot).is_none_or(|holder| holder == place));
            let (hold, used) = before.goes_on(&player.presses, looks_at, sight.at, &his_uses);
            if let Some(hold) = hold.as_ref().filter(|hold| mends(&hold.spot)) {
                mending.insert(hold.spot.clone(), *place);
            }
            for (at, one) in used {
                let what = match one.does {
                    UseDoes::Fires(_) => {
                        if let Spot::Thing(thing) = &one.spot {
                            seen.takers.entry(thing.clone()).or_insert(*place);
                        }
                        Happening::Use { spot: one.spot.clone(), hold: one.hold }
                    }
                    UseDoes::Mends(target) => Happening::Mended(target.clone()),
                    UseDoes::Pulls(levers) => {
                        let Spot::Point(point) = one.spot else { unreachable!("a lever is at a point") };
                        let standing = sight.players.len();
                        Happening::Pulled { levers: levers.clone(), at: point.clone(), by: *place, standing }
                    }
                    UseDoes::TakesUp(_) => {
                        seen.handled.push(Handled { by: *place, handling: Handling::TakeUp });
                        continue;
                    }
                    UseDoes::PutsDown(_) => {
                        seen.handled.push(Handled { by: *place, handling: Handling::PutDown });
                        continue;
                    }
                    UseDoes::Turns(door, turn) => {
                        let Some(word) = turn.word() else { continue };
                        if seen.turned.insert(door.clone(), word).is_some() || word != DoorWord::Open {
                            continue;
                        }
                        Happening::Opened { door: door.clone(), by: Some(Who::Humans) }
                    }
                    UseDoes::Joins(_) => {
                        if let Spot::Character(man) = one.spot {
                            let press = (at, *place);
                            let first = first_presses.entry(man.clone()).or_insert(press);
                            *first = press.min(*first);
                        }
                        continue;
                    }
                };
                happened.push(Happened { at, what });
            }
            let at_work = hold.as_ref().and_then(|hold| {
                let is_it = |one: &&Use| one.spot == &hold.spot && one.lacks.is_none();
                let one = his_uses.iter().find(is_it).filter(|one| one.hold.is_some_and(|takes| hold.counted < takes.duration()));
                one.and_then(|one| one.motion)
            });
            seen.working.extend(at_work.map(|work| (*place, work.clone())));
            if let Some((friend, word)) = looks_at.and_then(|spot| word_at(spot, sight, &friends))
                && player.presses.iter().any(|press| press.down > before.pressed)
            {
                seen.told.push(ToldAFriend {
                    by: *place,
                    friend: friend.clone(),
                    word,
                });
            }
            let last = player.presses.last();
            let pressed = last.map_or(before.pressed, |press| press.down);
            let his = Before {
                inside,
                pressed,
                hold,
                gazes,
                health: player.health,
            };
            players.insert(*place, his);
        }
        seen.joined = first_presses.into_iter().map(|(man, (_, place))| (man, place)).collect();
        for (who, &feet) in &sight.characters {
            let is_at = points_at(map, feet);
            let was_at = self.characters.insert(who.clone(), is_at.clone()).unwrap_or_default();
            happened.extend(is_at.difference(&was_at).map(|at| Happened {
                at: sight.at,
                what: Happening::Arrived {
                    who: who.clone(),
                    at: at.clone(),
                },
            }));
        }
        self.characters.retain(|who, _| sight.characters.contains_key(who));
        happened.extend(self.comings(sight, map, cast));
        happened.extend(bangs(sight, map));
        happened.extend(sight.groups_call.iter().map(|what| Happened {
            at: sight.at,
            what: what.clone(),
        }));
        let changes = changes(&self.things, &sight.things);
        happened.extend(changes.map(|what| Happened { at: sight.at, what }));
        self.things = sight.things.clone();
        self.looked = sight.at;
        self.stood = players.keys().copied().collect();
        self.players = players;
        self.down = sight.down.keys().copied().collect();
        seen
    }

    /// One of the mission's people who comes into an area does so as himself, if he is a character, as one of his group and
    /// as one of his side.
    fn comings(&mut self, sight: &Sight, map: &Map, cast: &Cast) -> Vec<Happened> {
        let men = cast.men();
        let mut came = BTreeSet::new();
        for (&man, &feet) in &sight.men {
            let inside = areas_at(map, feet);
            let was_in = self.men.insert(man, inside.clone()).unwrap_or_default();
            let man = &men[man];
            let himself = man.character.map(|character| Who::Character(character.name.clone()));
            let group = Who::Company(Company::Group(man.group.clone()));
            let side = Who::Company(Company::Side(cast.groups[man.group].side.clone()));
            let as_one_of: Vec<Who> = himself.into_iter().chain([group, side]).collect();
            for area in inside.difference(&was_in) {
                came.extend(as_one_of.iter().map(|who| (area.clone(), who.clone())));
            }
        }
        self.men.retain(|man, _| sight.men.contains_key(man));
        let came = came.into_iter().map(|(area, who)| Happening::Enter { area, who });
        came.map(|what| Happened { at: sight.at, what }).collect()
    }

    /// A death of the mission's people is one of the man himself, if he is a character, and one in his group.
    fn deaths(&mut self, sight: &Sight, cast: &Cast) -> Vec<Happened> {
        let men = cast.men();
        let new = sight.dead_men.difference(&self.dead_men).map(|&place| &men[place]);
        let of_them = new.flat_map(|man| {
            let himself = man.character.map(|character| Who::Character(character.name.clone()));
            let in_group = Who::Company(Company::Group(man.group.clone()));
            himself.into_iter().chain([in_group])
        });
        let happened = of_them.map(|who| Happened { at: sight.at, what: Happening::Killed(who) });
        let happened = happened.collect();
        self.dead_men = sight.dead_men.clone();
        happened
    }

    /// What has become of the players who stood or lay at the last look. One who lay and is neither lying nor standing now
    /// is dead for good, also if he has left the match.
    fn fates<'a>(&'a self, sight: &'a Sight) -> impl Iterator<Item = (usize, HumanEvent)> + 'a {
        let stood = self.stood.iter().filter_map(|place| {
            let fell = sight.down.contains_key(place).then_some(HumanEvent::Down);
            Some((*place, fell.or_else(|| sight.dead.contains(place).then_some(HumanEvent::Died))?))
        });
        let lay = self.down.iter().filter(|place| !sight.down.contains_key(place));
        let lay = lay.map(|place| {
            let fate = if sight.players.contains_key(place) { HumanEvent::Helped } else { HumanEvent::Died };
            (*place, fate)
        });
        stood.chain(lay)
    }
}

impl Player {
    /// Of these spots the one that the use key is for.
    fn looks_at<'a>(&self, spots: impl Iterator<Item = &'a Spot>, sight: &Sight, mission: &Mission) -> Option<&'a Spot> {
        let mut lying = sight.down.values();
        // a help takes the medkit of either
        let helps = lying.any(|mate| (self.medkit || mate.medkit) && self.eye.is_at_a_mate(self.feet, mate.feet, sight));
        if helps { None } else { self.eye.looks_at(spots, sight, mission) }
    }
}

impl Before {
    /// A player who was not there at the last look. A key that was down by then is none that he presses now.
    fn first_after(looked: Duration, health: f64) -> Before {
        Before {
            inside: BTreeSet::new(),
            pressed: looked,
            hold: None,
            gazes: Gazes::new(),
            health,
        }
    }

    /// What he holds the key at now, and what he has used since the last look.
    fn goes_on<'u>(
        &self,
        presses: &[Press],
        looks_at: Option<&Spot>,
        now: Duration,
        uses: &[Use<'u>],
    ) -> (Option<Hold>, Vec<(Duration, Use<'u>)>) {
        let (mut hold, mut used) = (None, Vec::new());
        for press in presses {
            let Some((spot, counted)) = self.used_with(press, looks_at) else {
                continue;
            };
            let held = press.up.unwrap_or(now).saturating_sub(press.down);
            used.extend(done(uses, spot, press.down, counted, held));
            // A use that lacks something is read and not held: once it is there, the key is pressed anew.
            let is_barred = !uses.iter().any(|one| one.spot == spot && one.happens())
                && uses.iter().any(|one| one.spot == spot);
            hold = (press.up.is_none() && !is_barred).then(|| Hold {
                spot: spot.clone(),
                counted: held,
            });
        }
        (hold, used)
    }

    /// The spot that this press uses, and for how long it has been counted there by the last look. A new press is for what
    /// he looks at now.
    fn used_with<'a>(
        &'a self,
        press: &Press,
        looks_at: Option<&'a Spot>,
    ) -> Option<(&'a Spot, Option<Duration>)> {
        if press.down > self.pressed {
            return looks_at.map(|spot| (spot, None));
        }
        let hold = self.hold.as_ref()?;
        // As he lets go he may look away already.
        let is_at_it = press.up.is_some() || looks_at == Some(&hold.spot);
        is_at_it.then_some((&hold.spot, Some(hold.counted)))
    }
}

/// For each living player what he could do with the key now, if he looks at something of the kind.
pub fn offered<'a>(sight: &'a Sight, run: &'a Run, world: &dyn World) -> BTreeMap<usize, Offer<'a>> {
    let uses = uses_now(sight, run, world);
    let before = |place: usize, player: &Player| {
        let his_uses = open_to(&uses, place, sight);
        let friends = friends(sight, &his_uses);
        let spot = player.looks_at(spots(&his_uses, &friends), sight, run.mission())?;
        if let Some(&one) = his_uses.iter().find(|one| one.spot == spot) {
            return Some(Offer::Use(one));
        }
        word_at(spot, sight, &friends).map(|(name, word)| Offer::Word(name, word))
    };
    let players = sight.players.iter();
    let offered = players.filter_map(|(place, player)| Some((*place, before(*place, player)?)));
    offered.collect()
}

/// Every use that would do something now: the story's ([`Run::uses`]), and at each character who waits for a player the
/// motion of the two, which has the key there to itself: nobody is asked to talk to a man who holds something out.
fn uses_now<'a>(sight: &'a Sight, run: &'a Run, world: &dyn World) -> Vec<Use<'a>> {
    let mut uses = run.uses(sight.at, world);
    if run.state().end.is_none() {
        uses.retain(|one| !sight.waiting.contains_key(one.spot));
        uses.extend(sight.waiting.iter().map(|(man, &player)| Use::joining(man, player)));
    }
    uses
}

/// Those of these uses that the player at this place could do now.
fn open_to<'a>(uses: &[Use<'a>], place: usize, sight: &Sight) -> Vec<Use<'a>> {
    let his = uses.iter().filter(|one| one.is_open_to(place, &sight.things) && !is_held_off(one, place, sight));
    his.copied().collect()
}

/// In a fight near him no talk is offered at a friend who takes a player's word, so that the key is for the word.
fn is_held_off(one: &Use, place: usize, sight: &Sight) -> bool {
    let Spot::Character(name) = one.spot else {
        return false;
    };
    let takes_a_word = sight.friends.get(name).is_some_and(|friend| friend.offers.is_some());
    let is_in_a_fight = sight.threatened.contains(&place) || sight.threatened_men.contains(name);
    one.opens_talk && takes_a_word && is_in_a_fight
}

/// The friends at whom the key is a player's word: no rule waits for a use at them.
fn friends(sight: &Sight, uses: &[Use]) -> Vec<Spot> {
    let listens = sight.friends.iter().filter(|(_, friend)| friend.offers.is_some());
    let listens = listens.map(|(name, _)| Spot::Character(name.clone()));
    listens
        .filter(|friend| uses.iter().all(|one| one.spot != friend))
        .collect()
}

/// Whom of these friends the key at this spot tells something, and what.
fn word_at<'a>(spot: &Spot, sight: &'a Sight, friends: &[Spot]) -> Option<(&'a Name, FriendWord)> {
    match spot {
        Spot::Character(name) if friends.contains(spot) => {
            let (name, friend) = sight.friends.get_key_value(name)?;
            Some((name, friend.offers?))
        }
        Spot::Character(_) | Spot::Point(_) | Spot::Crate(_) | Spot::Thing(_) | Spot::Door(_) => None,
    }
}

/// All at which the key does something now.
fn spots<'a>(uses: &'a [Use], friends: &'a [Spot]) -> impl Iterator<Item = &'a Spot> {
    uses.iter().map(|one| one.spot).chain(friends)
}

/// Whoever has his feet at this place has come to that point.
pub fn is_at(map: &Map, point: &Name, feet: Position) -> bool {
    /// Whoever goes to a point stands up to a metre beside it, and another when somebody stands there.
    const NEAR: f64 = 2.0;
    map.points[point].position.distance(feet) <= NEAR
}

fn points_at(map: &Map, feet: Position) -> BTreeSet<Name> {
    let points = map.points.keys();
    points.filter(|point| is_at(map, point, feet)).cloned().collect()
}

/// The areas in which players have fired or a grenade of theirs has gone off since the last look, each once.
fn bangs(sight: &Sight, map: &Map) -> impl Iterator<Item = Happened> {
    let areas_of = |places: &[Position]| -> BTreeSet<Name> { places.iter().flat_map(|&place| areas_at(map, place)).collect() };
    let shots = areas_of(&sight.shots).into_iter().map(Happening::Shot);
    let blasts = areas_of(&sight.blasts).into_iter().map(Happening::Grenade);
    let at = sight.at;
    shots.chain(blasts).map(move |what| Happened { at, what })
}

fn areas_at(map: &Map, feet: Position) -> BTreeSet<Name> {
    let areas = map.areas.keys();
    let inside = areas.filter(|area| map.is_inside(area, feet));
    inside.cloned().collect()
}

/// The uses of this spot whose time has come since the last look, each with the moment: the key went down at `down` and was
/// held for `held` by now, and for `counted` by the last look (None: it is a new press).
fn done<'u>(
    uses: &[Use<'u>],
    spot: &Spot,
    down: Duration,
    counted: Option<Duration>,
    held: Duration,
) -> Vec<(Duration, Use<'u>)> {
    let here = uses.iter().filter(|one| one.spot == spot && one.happens());
    let done = here.filter_map(|&one| {
        let takes = one.hold.map_or(Duration::ZERO, Seconds::duration);
        let is_new = counted.is_none_or(|counted| takes > counted);
        (is_new && takes <= held).then(|| (down.saturating_add(takes), one))
    });
    done.collect()
}
