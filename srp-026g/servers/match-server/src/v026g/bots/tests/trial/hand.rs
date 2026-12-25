//! What a test player does with the use key: he presses it when his panel offers him something, as long as it asks, and never else.

use std::collections::VecDeque;

use mission::words::PlayerWord;
use mission::{Mission, Name, Spot, Whereabouts};

use super::super::encode::Decision;
use super::acted::{Acted, vector};
use super::eyes::looks_at;
use super::player::Now;
use super::walk::{Chase, Walks, Way, floor_at};
use super::*;

/// No thing that he can use is farther from his feet on the plane, metres.
const REACH_M: f32 = 1.8;
/// He stands before a thing, so far from it at the least, metres: over his own feet he would not see it.
const BEFORE_M: f32 = 0.7;
/// He tries so many places round a thing, so far from each other, metres.
const TRIES: usize = 12;
const APART_M: f32 = 0.6;
/// So long he looks from one place before he tries the next, ms.
const LOOKS_MS: u32 = 1_000;
/// What his panel offers before he has looked so long is for what he looked at before, ms.
const PROMPT_MS: u32 = 300;
/// Longer than a use has to be held, ms.
const HOLDS_OVER_MS: u32 = 300;
/// So near he goes to whom he speaks to, metres.
const SPEAKS_M: f32 = 1.5;
/// So long he waits before him for the word to be offered, ms.
const LISTENS_MS: u32 = 10_000;

/// He uses a thing that stays where it is.
pub(super) struct Use {
    at: Vec3,
    /// It lies on the ground, and he knows by its pin.
    on_ground: bool,
    /// The places from which he has not tried it yet, the nearest first.
    from: VecDeque<NodeId>,
    way: Way,
    /// Since when he has looked at it from here, ms.
    looks: Option<u32>,
    /// Until when he holds the key, ms.
    holds: Option<u32>,
}

impl Use {
    /// `reached` are the ways from where he is.
    pub(super) fn begins(tick: u32, of: &Whereabouts, reached: &Walks, mission: &Mission, sees: &Acted) -> Result<Self, String> {
        let grid = &sees.game.world.grid;
        let (at, on_ground) = where_is(of, mission, sees);
        let is_near = |floor: &NodeId| {
            let floor = grid.position(*floor);
            (BEFORE_M..=REACH_M).contains(&floor.distance_xz(at)) && (-0.5..=REACH_M).contains(&(at.y - floor.y))
        };
        let mut near: Vec<NodeId> = reached.floors().filter(is_near).collect();
        near.sort_by_key(|&floor| reached.far(floor));
        let mut from: Vec<NodeId> = Vec::new();
        for floor in near {
            let is_new = from.iter().all(|other| grid.position(*other).distance_xz(grid.position(floor)) >= APART_M);
            if is_new && from.len() < TRIES {
                from.push(floor);
            }
        }
        let mut from = VecDeque::from(from);
        let first = from.pop_front().ok_or("nobody can stand near enough")?;
        let way = Way::along(tick, reached.way_to(first).expect("a floor that is reached"));
        Ok(Self { at, on_ground, from, way, looks: None, holds: None })
    }

    pub(super) fn goes_on(&mut self, tick: u32, player: Place, sees: &Acted) -> Now {
        let (grid, body) = (&sees.game.world.grid, &sees.game.bodies[player]);
        let turn = looks_at(body, self.at, self.on_ground);
        if let Some(until) = self.holds {
            return holds_until(until, tick, turn);
        }
        if let Some(decision) = self.way.goes_on(tick, grid, body) {
            return Now::Goes(decision);
        }
        let since = *self.looks.get_or_insert(tick);
        if let Some(offer) = sees.offered(player).filter(|_| tick >= since + PROMPT_MS) {
            eprintln!("{tick} ms: player {player} at {:?} is offered it and presses", body.feet);
            self.holds = Some(tick + offer.hold_ms + HOLDS_OVER_MS);
        } else if tick >= since + LOOKS_MS {
            eprintln!("{tick} ms: player {player} at {:?} is offered nothing", body.feet);
            let Some(next) = self.from.pop_front() else {
                return Now::Fails("he looks at it from everywhere, and his panel offers him nothing".into());
            };
            self.way = Way::over(tick, grid, floor_at(grid, body.feet), next, |_| true).expect("a way that was found");
            self.looks = None;
        }
        Now::Goes(Decision { keys: 0, turn })
    }
}

/// He says a word to a friend.
pub(super) struct Tell {
    friend: Name,
    word: PlayerWord,
    chase: Chase,
    /// Since when he has stood before him, ms.
    before: Option<u32>,
    /// Until when he holds the key, ms.
    holds: Option<u32>,
}

impl Tell {
    pub(super) fn to(friend: Name, word: PlayerWord) -> Self {
        Self { friend, word, chase: Chase::default(), before: None, holds: None }
    }

    pub(super) fn goes_on(&mut self, tick: u32, player: Place, mission: &Mission, sees: &Acted) -> Now {
        let body = &sees.game.bodies[player];
        let friend = &sees.game.bodies[sees.place_of(mission, &self.friend)];
        let turn = looks_at(body, Game::chest(friend), false);
        if let Some(until) = self.holds {
            return holds_until(until, tick, turn);
        }
        if friend.spawned > 0 && !friend.alive {
            return Now::Fails("he is dead".into());
        }
        if friend.side != body.side {
            return Now::Fails("he is a foe".into());
        }
        let is_before_him = (friend.feet - body.feet).length() <= SPEAKS_M && sees.game.world.sight.visible(Game::eye(body), Game::chest(friend));
        if !is_before_him {
            self.before = None;
            let goes = self.chase.goes_on(tick, &sees.game.world.grid, body, friend.feet);
            return goes.map_or_else(|| Now::Fails(format!("no way leads to him from {:?}", body.feet)), Now::Goes);
        }
        let since = *self.before.get_or_insert(tick);
        let is_his_word = |offered: &str| match self.word {
            PlayerWord::Wait => offered == "wait",
            // Who goes before the players is told to go on.
            PlayerWord::Follow => matches!(offered, "follow" | "lead"),
        };
        if let Some(offer) = sees.offered(player).filter(|offer| tick >= since + PROMPT_MS && is_his_word(offer.word)) {
            self.holds = Some(tick + offer.hold_ms + HOLDS_OVER_MS);
        } else if tick >= since + LISTENS_MS {
            return Now::Fails(format!("he stands before him, and his panel does not offer him to say {:?}", self.word));
        }
        Now::Goes(Decision { keys: 0, turn })
    }
}

fn holds_until(until: u32, tick: u32, turn: (f32, f32)) -> Now {
    if tick < until { Now::Goes(Decision { keys: key::USE, turn }) } else { Now::Done }
}

/// Where he looks for it, and whether it lies on the ground on purpose.
fn where_is(spot: &Whereabouts, mission: &Mission, sees: &Acted) -> (Vec3, bool) {
    let point = |name: &Name| {
        let point = &mission.map.points[name];
        (vector(point.position), point.on_ground)
    };
    match spot {
        Whereabouts::At(Spot::Point(name)) => point(name),
        Whereabouts::At(Spot::Crate(name)) => point(&mission.map.crates[name]),
        Whereabouts::At(Spot::Door(name)) => point(&mission.doors[name].at),
        Whereabouts::At(Spot::Character(name)) => (Game::chest(&sees.game.bodies[sees.place_of(mission, name)]), false),
        // Where the thing lay at the start: a test that uses one that has been carried off names the point.
        Whereabouts::At(Spot::Thing(name)) => {
            let at = mission.carried.get(name).map(|thing| &thing.at).or_else(|| mission.finds.get(name).map(|find| &find.at));
            point(&at.expect("a thing of the mission")[0])
        }
        Whereabouts::NearestHuman => panic!("no test player uses {spot:?}"),
    }
}
