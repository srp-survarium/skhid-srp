//! What the players do, as the story hears of it: somebody comes into an area, somebody uses a thing of the story's.
//!
//! **A use** is the game's own: it begins only as the key goes down, on what the player looks at within the key's reach. It
//! lasts while he holds the key and looks at the same. Whoever lets go or looks away has to press the key anew.

#![forbid(unsafe_code)]

mod aim;
#[cfg(test)]
mod tests;

pub use aim::Eye;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::map::Position;
use mission::story::{Event, Happening};
use mission::{Map, Name, Seconds, Spot};

use super::run::{Happened, Run};

/// The match as the watch sees it at one moment.
pub struct Sight<'a> {
    pub at: Duration,
    /// The players who live, by their places in the match.
    pub players: BTreeMap<usize, Player>,
    /// Where the feet of the story's characters are who live in the match.
    pub characters: BTreeMap<Name, Position>,
    /// Whether nothing of the map stands between two places.
    pub is_clear: &'a dyn Fn(Position, Position) -> bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub feet: Position,
    pub eye: Eye,
    pub use_key: UseKey,
}

/// The use key, since the watch last looked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseKey {
    Up,
    /// It went down at this time and is up again.
    Tapped(Duration),
    /// It is down since this time.
    Held(Duration),
}

/// What the watch remembers of the players from one look to the next.
#[derive(Default)]
pub struct Watch {
    players: BTreeMap<usize, Seen>,
}

/// A player as he was last seen.
#[derive(Default)]
struct Seen {
    /// The areas that he was in.
    inside: BTreeSet<Name>,
    hand: Hand,
}

#[derive(Default)]
enum Hand {
    #[default]
    Free,
    /// The key that went down at this time does nothing any more.
    Spent { pressed: Duration },
    /// The key that went down at this time is held at the spot, and has been counted up to here.
    Uses {
        spot: Spot,
        pressed: Duration,
        counted: Duration,
    },
}

impl Watch {
    /// What has happened since the last look. A player who comes into the match, or lives again, comes into the areas
    /// where he stands.
    pub fn look(&mut self, sight: &Sight, run: &Run) -> Vec<Happened> {
        let map = &run.mission().map;
        let uses = awaited_uses(run);
        let mut happened = Vec::new();
        let mut players = BTreeMap::new();
        for (place, player) in &sight.players {
            let before = self.players.remove(place).unwrap_or_default();
            let inside = areas_at(map, player.feet);
            let entered = inside.difference(&before.inside).cloned();
            happened.extend(entered.map(|area| Happened {
                at: sight.at,
                what: Happening::Enter(area),
            }));
            let (hand, used) = before.hand.next(player, sight, &uses, map);
            happened.extend(used);
            players.insert(*place, Seen { inside, hand });
        }
        self.players = players;
        happened
    }
}

/// For so long somebody has to hold the use key at the spot for one of the present stage's rules.
struct Use<'a> {
    spot: &'a Spot,
    hold: Option<Seconds>,
}

/// Each once, however many rules wait for it.
fn awaited_uses(run: &Run) -> Vec<Use<'_>> {
    let rules = run.mission().stages[&run.state().stage].rules.iter();
    let happenings = rules.filter_map(|rule| match &rule.on {
        Event::Happening(happening) => Some(happening),
        Event::Entered | Event::Timer(_) | Event::NoProgress(_) | Event::When(_) => None,
    });
    let happenings: BTreeSet<_> = happenings.collect();
    let uses = happenings
        .into_iter()
        .filter_map(|happening| match happening {
            Happening::Use { spot, hold } => Some(Use { spot, hold: *hold }),
            Happening::Enter(_) | Happening::Seen(_) | Happening::Done(_) => None,
        });
    uses.collect()
}

fn areas_at(map: &Map, feet: Position) -> BTreeSet<Name> {
    let areas = map.areas.keys();
    let inside = areas.filter(|area| map.is_inside(area, feet));
    inside.cloned().collect()
}

impl Hand {
    /// The hand after this look, and what it has used since the last one.
    fn next(
        self,
        player: &Player,
        sight: &Sight,
        uses: &[Use],
        map: &Map,
    ) -> (Hand, Vec<Happened>) {
        let spots = uses.iter().map(|one| one.spot);
        let looks_at = player.eye.looks_at(spots, sight, map);
        let (pressed, held_at, counted) = match (player.use_key, self) {
            (UseKey::Up, _) => return (Hand::Free, Vec::new()),
            (UseKey::Tapped(at), _) => {
                let done = looks_at.map(|spot| done(uses, spot, at, None, Duration::ZERO));
                return (Hand::Free, done.unwrap_or_default());
            }
            (UseKey::Held(since), Hand::Spent { pressed }) if pressed == since => {
                return (Hand::Spent { pressed }, Vec::new());
            }
            (
                UseKey::Held(since),
                Hand::Uses {
                    spot,
                    pressed,
                    counted,
                },
            ) if pressed == since => (pressed, Some(spot), Some(counted)),
            (UseKey::Held(since), _) => (since, None, None),
        };
        match looks_at {
            Some(spot) if held_at.is_none_or(|held_at| held_at == *spot) => {
                let held = sight.at.saturating_sub(pressed);
                let done = done(uses, spot, pressed, counted, held);
                let hand = Hand::Uses {
                    spot: spot.clone(),
                    pressed,
                    counted: held,
                };
                (hand, done)
            }
            _ => (Hand::Spent { pressed }, Vec::new()),
        }
    }
}

/// The uses of this spot whose time has come since the last look: the key went down at `pressed` and was held for `held`
/// by now, and for `counted` by the last look (None: it was up).
fn done(
    uses: &[Use],
    spot: &Spot,
    pressed: Duration,
    counted: Option<Duration>,
    held: Duration,
) -> Vec<Happened> {
    let here = uses.iter().filter(|one| one.spot == spot);
    let done = here.filter_map(|one| {
        let takes = one.hold.map_or(Duration::ZERO, Seconds::duration);
        let is_new = counted.is_none_or(|counted| takes > counted);
        (is_new && takes <= held).then(|| Happened {
            at: pressed.saturating_add(takes),
            what: Happening::Use {
                spot: spot.clone(),
                hold: one.hold,
            },
        })
    });
    done.collect()
}
