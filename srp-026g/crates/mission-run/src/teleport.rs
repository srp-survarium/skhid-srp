//! When a teleport's people are moved, and whether there is room for them ([`mission::story::Deed::Teleport`]). Times are the
//! match's, in milliseconds; places are the match's.
//!
//! - Nobody is moved in a player's sight by accident: under a short scene's black they wait until it is whole, and a player
//!   who has his own picture has it go black first, unless the author turned that off.
//! - Nobody is put into another: whoever's point somebody stands at, waits until it is free. People moved at one moment do not
//!   stand in each other's way. One who has waited long for his point is put at the nearest free place beside it, so that
//!   somebody who stays there does not hold the story's man back for good.
//! - The dead, and whoever has left, are not moved.

use std::collections::BTreeMap;

use mission_rule::{ASIDES, Aside, FADE_MS};

/// The black is whole, and every game has it: the fade, and a little over it.
pub const WHOLE_BLACK_MS: u32 = FADE_MS + 100;
/// So long after a man was due he waits for his own point, and no longer.
pub const WAITS_FOR_THE_POINT_MS: u32 = 4_000;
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

/// A move that is done now: on the point, or beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved<P> {
    pub place: usize,
    pub to: P,
    pub aside: Aside,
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
    /// place with nobody alive. `feet`: where a point is. `beside`: where the place so far beside it is, None if a body
    /// cannot stand there.
    pub fn due(
        &mut self,
        now: u32,
        living: &[Option<Feet>],
        feet: impl Fn(P) -> Feet,
        beside: impl Fn(P, Aside) -> Option<Feet>,
    ) -> Vec<Moved<P>> {
        let stands = |place: usize| living.get(place).copied().flatten();
        self.0.retain(|&place, _| stands(place).is_some());
        // Whether a body that is none of `goes` is at `to`.
        let is_taken = |to: Feet, goes: &[usize]| {
            let others = (0..living.len()).filter(|place| !goes.contains(place));
            others.filter_map(stands).any(|body| in_each_other(body, to))
        };
        let due: Vec<(usize, Waiting<P>)> =
            self.0.iter().filter(|(_, waiting)| waiting.due <= now).map(|(&place, &waiting)| (place, waiting)).collect();
        let mut on_point: Vec<usize> = due.iter().map(|&(place, _)| place).collect();
        // Whoever stays behind keeps his spot, which another of them may want: until nothing changes.
        loop {
            let before = on_point.len();
            let goes = on_point.clone();
            on_point.retain(|place| {
                let to = feet(self.0[place].to);
                stands(*place).is_some_and(|own| in_each_other(own, to)) || !is_taken(to, &goes)
            });
            if on_point.len() == before {
                break;
            }
        }
        let mut moved: Vec<Moved<P>> =
            on_point.iter().map(|&place| Moved { place, to: self.0[&place].to, aside: Aside::ON }).collect();
        let mut taken_now: Vec<Feet> = moved.iter().map(|one| feet(one.to)).collect();
        for (place, waiting) in due {
            let is_late = now.saturating_sub(waiting.due) >= WAITS_FOR_THE_POINT_MS;
            if on_point.contains(&place) || !is_late {
                continue;
            }
            let goes: Vec<usize> = moved.iter().map(|one| one.place).chain([place]).collect();
            let free = (1..=ASIDES).filter_map(Aside::new).find_map(|aside| {
                let at = beside(waiting.to, aside)?;
                let is_free = !is_taken(at, &goes) && !taken_now.iter().any(|&other| in_each_other(other, at));
                is_free.then_some((aside, at))
            });
            if let Some((aside, at)) = free {
                taken_now.push(at);
                moved.push(Moved { place, to: waiting.to, aside });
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
