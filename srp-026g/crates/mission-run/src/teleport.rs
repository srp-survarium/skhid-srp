//! When a teleport's people are moved, and whether there is room for them ([`mission::story::Deed::Teleport`]). Times are the
//! match's, in milliseconds; places are the match's.
//!
//! - Nobody is moved in a player's sight by accident: under a short scene's black they wait until it is whole, and a player
//!   who has his own picture has it go black first, unless the author turned that off.
//! - Nobody is put into another: whoever's point somebody stands at, waits until it is free. People moved at one moment do not
//!   stand in each other's way.
//! - The dead, and whoever has left, are not moved.

use std::collections::BTreeMap;

use mission_rule::FADE_MS;

/// The black is whole, and every game has it: the fade, and a little over it.
pub const WHOLE_BLACK_MS: u32 = FADE_MS + 100;
/// Two bodies nearer than this on the ground, at about one height, are in each other.
const ROOM_M: f64 = 0.8;
const ONE_HEIGHT_M: f64 = 1.8;

/// What the players see when the step is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// Each his own picture.
    Own,
    /// A short scene's camera: what it shows is the author's to answer for.
    Camera,
    /// Black since this time.
    Black { since: u32 },
}

/// One who is to stand elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move<P> {
    pub place: usize,
    pub to: P,
}

#[derive(Clone, Copy, Debug)]
struct Waiting<P> {
    due: u32,
    to: P,
}

/// The moves that are not done yet.
#[derive(Clone, Debug)]
pub struct Teleports<P>(BTreeMap<usize, Waiting<P>>);

impl<P> Default for Teleports<P> {
    fn default() -> Self {
        Teleports(BTreeMap::new())
    }
}

/// Where a point or a body is: east, up and north, in metres.
pub type Feet = [f64; 3];

fn in_each_other(one: Feet, other: Feet) -> bool {
    (one[0] - other[0]).hypot(one[2] - other[2]) < ROOM_M && (one[1] - other[1]).abs() < ONE_HEIGHT_M
}

impl<P: Copy> Teleports<P> {
    /// These are to be moved, seen as `sight` says at `now`. `players`: which of the places are players'. `black`: the
    /// author wants a player's own picture black for it. Gives the players whose picture has to go black now. A man's later
    /// move takes the place of his earlier one.
    pub fn order(&mut self, moves: &[Move<P>], players: &[usize], black: bool, sight: Sight, now: u32) -> Vec<usize> {
        let blacked: Vec<usize> = match sight {
            Sight::Own if black => moves.iter().map(|one| one.place).filter(|place| players.contains(place)).collect(),
            Sight::Own | Sight::Camera | Sight::Black { .. } => Vec::new(),
        };
        // They move together, so that a squad does not come apart.
        let due = match sight {
            Sight::Black { since } => since.saturating_add(WHOLE_BLACK_MS).max(now),
            Sight::Own if !blacked.is_empty() => now.saturating_add(WHOLE_BLACK_MS),
            Sight::Own | Sight::Camera => now,
        };
        self.0.extend(moves.iter().map(|one| (one.place, Waiting { due, to: one.to })));
        blacked
    }

    /// Those who are moved at `now`; they wait no more. `living`: where the living body at each place stands, None for a
    /// place with nobody alive. `feet`: where a point is.
    pub fn due(&mut self, now: u32, living: &[Option<Feet>], feet: impl Fn(P) -> Feet) -> Vec<Move<P>> {
        let stands = |place: usize| living.get(place).copied().flatten();
        self.0.retain(|&place, _| stands(place).is_some());
        let mut moved: Vec<Move<P>> = self
            .0
            .iter()
            .filter(|(_, waiting)| waiting.due <= now)
            .map(|(&place, waiting)| Move { place, to: waiting.to })
            .collect();
        // Whoever stays behind keeps his spot, which another of them may want: until nothing changes.
        loop {
            let goes: Vec<usize> = moved.iter().map(|one| one.place).collect();
            let taken = |to: Feet| {
                let others = (0..living.len()).filter(|place| !goes.contains(place));
                others.filter_map(stands).any(|body| in_each_other(body, to))
            };
            let before = moved.len();
            moved.retain(|one| {
                let is_his = stands(one.place).is_some_and(|own| in_each_other(own, feet(one.to)));
                is_his || !taken(feet(one.to))
            });
            if moved.len() == before {
                break;
            }
        }
        for one in &moved {
            self.0.remove(&one.place);
        }
        moved
    }

    /// Nothing waits any more: the run begins anew.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests;
