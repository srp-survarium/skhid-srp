//! What a player looks at: within the reach of the use key, or from afar.

use mission::hand::{NEAR_M, REACH_M, clear_to};
use mission::map::Position;
use mission::{Metres, Mission, Name, Spot};
use mission_rule::{in_reach, looks_past};

use super::Sight;

/// The parts of a man, by their heights over his feet: together he is looked at from his shins to his head. With [`NEAR_M`]
/// round each they leave no gap between them; whether any bit of him can be seen is another question
/// ([`super::super::unseen`]).
const PARTS: [f64; 4] = [0.4, 0.8, 1.2, 1.6];

/// So far off the middle of his view what a player looks at from afar may be, for each metre that it is away: eight degrees,
/// about the middle quarter of the screen.
const LOOKS_SPREAD: f64 = 0.14;
/// The same of a leaf of a door: its heights over the floor, and how far along it from the hinge, as a share of the half
/// that is out to its middle. With [`NEAR_M`] round each they cover the leaf about its handle.
const LEAF_HEIGHTS: [f64; 3] = [0.6, 1.0, 1.4];
const LEAF_ALONG: [f64; 3] = [0.5, 1.0, 1.5];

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
        mission: &Mission,
    ) -> Option<&'a Spot> {
        let places = spots.flat_map(|spot| {
            let places = places_of(spot, sight, mission).into_iter();
            places.map(move |place| (self.passes(place.at), place.clear_to, spot))
        });
        let near = places.filter(|(distance, clear_to, _)| {
            *distance <= NEAR_M && (sight.is_clear)(self.at, *clear_to)
        });
        let nearest = near.min_by(|(one, ..), (other, ..)| one.total_cmp(other));
        nearest.map(|(_, _, spot)| spot)
    }

    /// Whether he looks at the spot from within so far, with nothing between.
    pub(super) fn sees(&self, spot: &Spot, within: Metres, sight: &Sight, mission: &Mission) -> bool {
        places_of(spot, sight, mission).into_iter().any(|place| {
            let to = less(place.at, self.at);
            let along = dot(to, self.ahead);
            let past = less(to, times(self.ahead, along));
            let is_in_view = along > 0.0 && dot(past, past).sqrt() <= (along * LOOKS_SPREAD).max(NEAR_M);
            is_in_view && self.at.distance(place.at) <= within.0 && (sight.is_clear)(self.at, place.clear_to)
        })
    }

    /// Whether nothing stands between the eye and the spot, wherever he looks.
    pub(super) fn has_line_to(&self, spot: &Spot, sight: &Sight, mission: &Mission) -> bool {
        places_of(spot, sight, mission).into_iter().any(|place| (sight.is_clear)(self.at, place.clear_to))
    }

    /// Whether the player whose eye this is and whose feet are here is at the mate who lies with his feet there, near enough to
    /// help him up.
    pub(super) fn is_at_a_mate(&self, feet: Position, mate: Position, sight: &Sight) -> bool {
        let looks_at = looks_past(numbers(self.at), numbers(self.ahead), numbers(mate)).is_some();
        in_reach(numbers(feet), numbers(mate)) && looks_at && (sight.is_clear)(self.at, over(mate, PARTS[0]))
    }

    /// How near the view passes the place on its way, in metres.
    fn passes(&self, place: Position) -> f64 {
        let to = less(place, self.at);
        let along = dot(to, self.ahead).clamp(0.0, REACH_M);
        let past = less(to, times(self.ahead, along));
        dot(past, past).sqrt()
    }
}

/// Something to look at.
struct Place {
    at: Position,
    /// Nothing may stand between the eye and here.
    clear_to: Position,
}

/// Where the spot is. A character who has no body is nowhere.
fn places_of(spot: &Spot, sight: &Sight, mission: &Mission) -> Vec<Place> {
    let lies_at = |point: &Name| {
        let at = mission.map.points[point].position;
        vec![Place { at, clear_to: clear_to(at) }]
    };
    match spot {
        Spot::Point(name) => lies_at(name),
        Spot::Character(name) => {
            let feet = sight.characters.get(name);
            let part = |feet: Position, height| {
                let at = over(feet, height);
                Place { at, clear_to: at }
            };
            let parts = feet.map(|feet| PARTS.map(|height| part(*feet, height)));
            parts.into_iter().flatten().collect()
        }
        Spot::Door(name) => leaves_of(name, sight, mission),
        // At an ammo crate the use key is the game's own: it fills up ammunition.
        Spot::Crate(_) => Vec::new(),
        Spot::Thing(name) => match mission.finds.get(name) {
            Some(find) => lies_at(find.place()),
            // A carried thing; one that somebody carries is nothing to look at: it is he.
            None => {
                let lies = sight.things.get(name).and_then(|thing| thing.lies());
                lies.map(|at| Place { at, clear_to: clear_to(at) }).into_iter().collect()
            }
        },
    }
}

/// The places on a door's leaves where they stand now; none for a door whose leaf the map has not.
fn leaves_of(name: &Name, sight: &Sight, mission: &Mission) -> Vec<Place> {
    let Some(doorway) = mission.doors[name].doorway(&mission.map) else {
        return Vec::new();
    };
    let open = sight.doors.get(name).is_some_and(|now| now.open);
    let places = doorway.leaves().flat_map(|leaf| {
        let leaf = &mission.map.leaves[leaf];
        let middle = less(leaf.middle(open), leaf.hinge);
        LEAF_ALONG.into_iter().flat_map(move |along| {
            LEAF_HEIGHTS.map(|height| {
                let at = over(plus(leaf.hinge, times(middle, along)), height);
                Place { at, clear_to: at }
            })
        })
    });
    places.collect()
}

/// As the rule of the match has a place.
fn numbers(place: Position) -> [f32; 3] {
    [place.x, place.y, place.z].map(|metres| metres as f32)
}

fn over(place: Position, metres: f64) -> Position {
    let y = place.y + metres;
    Position { y, ..place }
}

fn plus(one: Position, other: Position) -> Position {
    Position {
        x: one.x + other.x,
        y: one.y + other.y,
        z: one.z + other.z,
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
