//! A camp whose men stay home, and how far something takes them off it.
//!
//! Home is reckoned from the camp itself: round the middle of its places, as far as the farthest of them and a little more.
//! What others do, a far noise and a call take nobody off it. Its own fight takes its plan's tasks farther out, by as much
//! as its author says, and so far a man also looks for a missing mate.

#[cfg(test)]
mod tests;

use crate::Spot;

/// So far beyond its farthest place a man may still go for cover, metres.
const MARGIN_M: f32 = 6.0;
/// So long after the last shot or sight of an enemy the camp's fight is over, in milliseconds.
const LOST_AFTER_MS: u32 = 20_000;

/// A circle round a camp, and a wider one round that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub middle: Spot,
    pub reach_m: f32,
    /// So far beyond its edge a man goes out when he may.
    pub sortie_m: f32,
}

/// How far out a man may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// No farther than home reaches.
    Stays,
    /// As far beyond its edge as the author lets the camp go.
    Sortie,
}

impl Home {
    /// The home of a camp with these places, its posts and its covers. None: it has no place.
    pub fn of(places: &[Spot], sortie_m: f32) -> Option<Self> {
        let edges = |of: fn(&Spot) -> f32| {
            let low = places.iter().map(of).min_by(f32::total_cmp)?;
            let high = places.iter().map(of).max_by(f32::total_cmp)?;
            Some((low + high) / 2.0)
        };
        let middle = Spot::new(edges(|place| place.x)?, edges(|place| place.z)?);
        let farthest_m = places.iter().map(|place| place.metres_to(middle)).max_by(f32::total_cmp)?;
        Some(Self { middle, reach_m: farthest_m + MARGIN_M, sortie_m })
    }

    /// How far from the middle a man may be.
    pub fn out_to_m(&self, out: Out) -> f32 {
        match out {
            Out::Stays => self.reach_m,
            Out::Sortie => self.reach_m + self.sortie_m,
        }
    }

    pub fn has(&self, at: Spot, out: Out) -> bool {
        at.metres_to(self.middle) <= self.out_to_m(out)
    }

    /// Where a man goes who would go to `at`: there, or as far that way as he may.
    pub fn toward(&self, at: Spot, out: Out) -> Spot {
        let (away_m, most_m) = (at.metres_to(self.middle), self.out_to_m(out));
        if away_m <= most_m {
            return at;
        }
        let part = most_m / away_m;
        Spot::new(self.middle.x + (at.x - self.middle.x) * part, self.middle.z + (at.z - self.middle.z) * part)
    }
}

/// Whether the camp has a fight of its own: somebody of it sees an enemy, or shots land in it or come from near by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnFight {
    last_ms: Option<u32>,
}

impl OwnFight {
    /// There is a sight or a shot of it at `now_ms`.
    pub fn goes_on(&mut self, now_ms: u32) {
        self.last_ms = Some(now_ms);
    }

    /// Whether it still goes on at `now_ms`.
    pub fn is_on(&self, now_ms: u32) -> bool {
        self.last_ms.is_some_and(|last_ms| now_ms.saturating_sub(last_ms) < LOST_AFTER_MS)
    }
}
