//! The ground of a camp whose men stay home: nothing takes them off it, whatever they hear.
//!
//! It is reckoned from the camp itself: round the middle of its places, as far as the farthest of them and a little more.
//! An author gives no number.

#[cfg(test)]
mod tests;

use crate::Spot;

/// So far beyond its farthest place a man may still go for cover, metres.
const MARGIN_M: f32 = 6.0;

/// A circle round a camp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub middle: Spot,
    pub reach_m: f32,
}

impl Home {
    /// The home of a camp with these places, its posts and its covers. None: it has no place.
    pub fn of(places: &[Spot]) -> Option<Self> {
        let edges = |of: fn(&Spot) -> f32| {
            let low = places.iter().map(of).min_by(f32::total_cmp)?;
            let high = places.iter().map(of).max_by(f32::total_cmp)?;
            Some((low + high) / 2.0)
        };
        let middle = Spot::new(edges(|place| place.x)?, edges(|place| place.z)?);
        let farthest_m = places.iter().map(|place| place.metres_to(middle)).max_by(f32::total_cmp)?;
        Some(Self { middle, reach_m: farthest_m + MARGIN_M })
    }

    pub fn has(&self, at: Spot) -> bool {
        at.metres_to(self.middle) <= self.reach_m
    }
}
