//! What the players do, as the story hears of it: somebody comes into an area, uses a thing of the story's, falls, is
//! helped up or dies.
//!
//! **A use** is the game's own: it begins only as the key goes down, on what the player looks at within the key's reach. It
//! lasts while he holds the key and looks at the same. Whoever lets go or looks away has to press the key anew. A key that
//! was down before the player came into the match, or lived again, uses nothing.
//!
//! Only what fires a rule now can be used ([`Run::uses`]), and just that is offered to whoever looks at it ([`offered`]).

#![forbid(unsafe_code)]

mod aim;
#[cfg(test)]
mod tests;

pub use aim::Eye;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::map::Position;
use mission::story::Happening;
use mission::words::HumanEvent;
use mission::{Map, Name, Seconds, Spot};

use super::run::{Happened, Run, Use, World};

/// The match as the watch sees it at one moment.
pub struct Sight<'a> {
    pub at: Duration,
    /// The players who live and stand, by their places in the match.
    pub players: BTreeMap<usize, Player>,
    /// The places of the players who lie and wait to be helped up.
    pub down: BTreeSet<usize>,
    /// The places of the players who are shown dead.
    pub dead: BTreeSet<usize>,
    /// Where the feet of the story's characters are who live in the match.
    pub characters: BTreeMap<Name, Position>,
    /// Whether nothing of the map stands between two places.
    pub is_clear: &'a dyn Fn(Position, Position) -> bool,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub feet: Position,
    pub eye: Eye,
    /// Every press of the use key that has not ended before the last look, in their order.
    pub presses: Vec<Press>,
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
    players: BTreeMap<usize, Seen>,
    /// The places of the players who stood then, and of those who lay, from whom what has become of them is told.
    stood: BTreeSet<usize>,
    down: BTreeSet<usize>,
}

/// A player as he was last seen.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    /// The areas that he was in.
    inside: BTreeSet<Name>,
    /// When the last press of his key began that is known. News of a press can come late, so a later one is new even if it
    /// began before the last look.
    pressed: Duration,
    hold: Option<Hold>,
}

/// The key is held at the spot, and has been counted for so long.
#[derive(Clone, Debug, PartialEq)]
struct Hold {
    spot: Spot,
    counted: Duration,
}

impl Watch {
    /// The same as it is kept to go on from: nobody holds a key at anything, and nothing is told of what became of the
    /// players in between, only what becomes of them from the next look on.
    pub fn as_kept(&self) -> Watch {
        let mut watch = self.clone();
        watch.players.values_mut().for_each(|seen| seen.hold = None);
        watch.stood.clear();
        watch.down.clear();
        watch
    }

    /// What has happened since the last look. A player who comes into the match, or lives again, comes into the areas
    /// where he stands.
    pub fn look(&mut self, sight: &Sight, run: &Run, world: &dyn World) -> Vec<Happened> {
        let map = &run.mission().map;
        let uses = run.uses(sight.at, world);
        let told = |what| Happened { at: sight.at, what: Happening::Human(what) };
        let mut happened: Vec<Happened> = self.fates(sight).map(told).collect();
        let mut players = BTreeMap::new();
        for (place, player) in &sight.players {
            let before = self.players.remove(place);
            let before = before.unwrap_or_else(|| Seen::first_after(self.looked));
            let inside = areas_at(map, player.feet);
            let entered = inside.difference(&before.inside).cloned();
            happened.extend(entered.map(|area| Happened {
                at: sight.at,
                what: Happening::Enter(area),
            }));
            let looks_at = player
                .eye
                .looks_at(uses.iter().map(|one| one.spot), sight, map);
            let (hold, used) = before.goes_on(&player.presses, looks_at, sight.at, &uses);
            happened.extend(used);
            let last = player.presses.last();
            let pressed = last.map_or(before.pressed, |press| press.down);
            let seen = Seen {
                inside,
                pressed,
                hold,
            };
            players.insert(*place, seen);
        }
        self.looked = sight.at;
        self.stood = players.keys().copied().collect();
        self.players = players;
        self.down.clone_from(&sight.down);
        happened
    }

    /// What has become of the players who stood or lay at the last look. One who lay and is neither lying nor standing now
    /// is dead for good, also if he has left the match.
    fn fates<'a>(&'a self, sight: &'a Sight) -> impl Iterator<Item = HumanEvent> + 'a {
        let stood = self.stood.iter().filter_map(|place| {
            let fell = sight.down.contains(place).then_some(HumanEvent::Down);
            fell.or_else(|| sight.dead.contains(place).then_some(HumanEvent::Died))
        });
        let lay = self.down.iter().filter(|place| !sight.down.contains(place));
        let lay = lay.map(|place| if sight.players.contains_key(place) { HumanEvent::Helped } else { HumanEvent::Died });
        stood.chain(lay)
    }
}

impl Seen {
    /// A player who was not there at the last look. A key that was down by then is none that he presses now.
    fn first_after(looked: Duration) -> Seen {
        Seen {
            inside: BTreeSet::new(),
            pressed: looked,
            hold: None,
        }
    }

    /// What he holds the key at now, and what he has used since the last look.
    fn goes_on(
        &self,
        presses: &[Press],
        looks_at: Option<&Spot>,
        now: Duration,
        uses: &[Use],
    ) -> (Option<Hold>, Vec<Happened>) {
        let (mut hold, mut used) = (None, Vec::new());
        for press in presses {
            let Some((spot, counted)) = self.used_with(press, looks_at) else {
                continue;
            };
            let held = press.up.unwrap_or(now).saturating_sub(press.down);
            used.extend(done(uses, spot, press.down, counted, held));
            hold = press.up.is_none().then(|| Hold {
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

/// For each living player what he could use now, if he looks at something of the kind.
pub fn offered<'a>(sight: &Sight, run: &'a Run, world: &dyn World) -> BTreeMap<usize, Use<'a>> {
    let uses = run.uses(sight.at, world);
    let before = |player: &Player| {
        let spots = uses.iter().map(|one| one.spot);
        let spot = player.eye.looks_at(spots, sight, &run.mission().map)?;
        uses.iter().find(|one| one.spot == spot).copied()
    };
    let players = sight.players.iter();
    let offered = players.filter_map(|(place, player)| Some((*place, before(player)?)));
    offered.collect()
}

fn areas_at(map: &Map, feet: Position) -> BTreeSet<Name> {
    let areas = map.areas.keys();
    let inside = areas.filter(|area| map.is_inside(area, feet));
    inside.cloned().collect()
}

/// The uses of this spot whose time has come since the last look: the key went down at `down` and was held for `held` by
/// now, and for `counted` by the last look (None: it is a new press).
fn done(
    uses: &[Use],
    spot: &Spot,
    down: Duration,
    counted: Option<Duration>,
    held: Duration,
) -> Vec<Happened> {
    let here = uses.iter().filter(|one| one.spot == spot);
    let done = here.filter_map(|one| {
        let takes = one.hold.map_or(Duration::ZERO, Seconds::duration);
        let is_new = counted.is_none_or(|counted| takes > counted);
        (is_new && takes <= held).then(|| Happened {
            at: down.saturating_add(takes),
            what: Happening::Use {
                spot: spot.clone(),
                hold: one.hold,
            },
        })
    });
    done.collect()
}
