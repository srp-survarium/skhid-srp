//! What a player looks at within the reach of the use key.

use mission::map::Position;
use mission::{Map, Name, Spot};

use super::Sight;

/// The game's own use key reaches so far along the view, in metres.
const REACH: f64 = 1.8;
/// The view has to pass a point, or a part of a man, within so many metres.
const NEAR: f64 = 0.4;
/// The parts of a man, by their heights over his feet: together he is looked at from his shins to his head.
const PARTS: [f64; 4] = [0.4, 0.8, 1.2, 1.6];

#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Position,
    /// Where he looks: a vector one metre long.
    pub ahead: Position,
}

impl Eye {
    /// Of these spots the one that the view passes nearest, if it passes one near enough with nothing between.
    pub(super) fn looks_at<'a>(
        &self,
        spots: impl Iterator<Item = &'a Spot>,
        sight: &Sight,
        map: &Map,
    ) -> Option<&'a Spot> {
        let places = spots.flat_map(|spot| {
            let places = places_of(spot, sight, map).into_iter();
            places.map(move |place| (self.passes(place), place, spot))
        });
        let near = places.filter(|(distance, place, _)| {
            *distance <= NEAR && (sight.is_clear)(self.at, self.short_of(*place))
        });
        let nearest = near.min_by(|(one, ..), (other, ..)| one.total_cmp(other));
        nearest.map(|(_, _, spot)| spot)
    }

    /// On the line from the eye to the place, `NEAR` before it.
    fn short_of(&self, place: Position) -> Position {
        let back = less(self.at, place);
        let share = (NEAR / dot(back, back).sqrt()).min(1.0);
        less(place, times(back, -share))
    }

    /// How near the view passes the place on its way, in metres.
    fn passes(&self, place: Position) -> f64 {
        let to = less(place, self.at);
        let along = dot(to, self.ahead).clamp(0.0, REACH);
        let past = less(to, times(self.ahead, along));
        dot(past, past).sqrt()
    }
}

/// Where the spot is. A character who has no body is nowhere.
fn places_of(spot: &Spot, sight: &Sight, map: &Map) -> Vec<Position> {
    let point = |name: &Name| vec![map.points[name].position];
    match spot {
        Spot::Point(name) => point(name),
        Spot::Crate(name) => point(&map.crates[name]),
        Spot::Character(name) => {
            let feet = sight.characters.get(name);
            let parts = feet.map(|feet| {
                PARTS.map(|height| Position {
                    y: feet.y + height,
                    ..*feet
                })
            });
            parts.into_iter().flatten().collect()
        }
        // No compiled mission has a thing yet.
        Spot::Thing(_) => Vec::new(),
    }
}

fn less(one: Position, other: Position) -> Position {
    Position {
        x: one.x - other.x,
        y: one.y - other.y,
        z: one.z - other.z,
    }
}

fn times(one: Position, number: f64) -> Position {
    Position {
        x: one.x * number,
        y: one.y * number,
        z: one.z * number,
    }
}

fn dot(one: Position, other: Position) -> f64 {
    one.x * other.x + one.y * other.y + one.z * other.z
}
