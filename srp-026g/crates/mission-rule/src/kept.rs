//! Where a player stood before a short scene that moved him from far off: the games are told it as the scene begins
//! ([`Command::Keep`](crate::Command::Keep)) and stand him there again when it ends
//! ([`Command::PutBack`](crate::Command::PutBack)).
//!
//! The server says the place, so that every game, one that loads the world in the middle of the scene too, has the same.
//! A command has no room for all of it: each of the four numbers is one command. A metre is told in steps of
//! [`STEP_M`], a heading in parts of the circle.

use core::f32::consts::TAU;

use crate::Place;
use crate::Places;
use crate::state::State;

/// The bits of one number.
pub(crate) const TOLD_BITS: u32 = 17;
/// The bits that say which of the four it is.
pub(crate) const ALONG_BITS: u32 = 2;
/// How fine a coordinate is told: three centimetres, far less than a body's width.
pub const STEP_M: f32 = 1.0 / 32.0;
/// The number of the coordinate 0: they reach two kilometres to both sides of it.
const ZERO: i32 = 1 << (TOLD_BITS - 1);
const LAST: i32 = (1 << TOLD_BITS) - 1;
const TURN_STEP_RAD: f32 = TAU / (1 << TOLD_BITS) as f32;

/// Which of the numbers of where a man stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    X,
    Y,
    Z,
    Heading,
}

impl Along {
    pub(crate) const ALL: [Along; 4] = [Along::X, Along::Y, Along::Z, Along::Heading];
}

/// One number of where the man at a place stood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stood {
    pub place: Place,
    pub(crate) along: Along,
    pub(crate) told: u32,
}

/// The numbers that are kept of one place, as they have come.
pub(crate) type Numbers = [Option<u32>; Along::ALL.len()];

/// The bytes of one number in a world: it and one, so that zeros are none.
const NUMBER: usize = 3;
pub(crate) const BYTES: usize = match_place::PLACES as usize * Along::ALL.len() * NUMBER;

fn nearest_whole(value: f32) -> i32 {
    (if value < 0.0 { value - 0.5 } else { value + 0.5 }) as i32
}

fn coordinate(metres: f32) -> u32 {
    (nearest_whole(metres / STEP_M).saturating_add(ZERO)).clamp(0, LAST) as u32
}

fn metres(told: u32) -> f32 {
    (told as i32 - ZERO) as f32 * STEP_M
}

impl Stood {
    /// What the games are told of the man at `place`, whose feet are at `feet` and who looks along `yaw`.
    pub fn at(place: Place, [x, y, z]: [f32; 3], yaw: f32) -> [Stood; 4] {
        let heading = nearest_whole(yaw / TURN_STEP_RAD).rem_euclid(LAST + 1) as u32;
        let numbers = [coordinate(x), coordinate(y), coordinate(z), heading];
        core::array::from_fn(|at| Stood { place, along: Along::ALL[at], told: numbers[at] })
    }

    /// Whether it tells the same number of the same man as `other`.
    pub(crate) fn is_of(self, other: Stood) -> bool {
        self.place == other.place && self.along == other.along
    }
}

impl State {
    pub(crate) fn keeps(&mut self, stood: Stood) {
        self.kept[usize::from(stood.place.get())][stood.along as usize] = Some(stood.told);
    }

    pub(crate) fn keeps_already(&self, stood: Stood) -> bool {
        self.kept[usize::from(stood.place.get())][stood.along as usize] == Some(stood.told)
    }

    /// Where the man at `place` stood, feet and heading, if all of it is kept.
    pub fn stood(&self, place: Place) -> Option<([f32; 3], f32)> {
        let [Some(x), Some(y), Some(z), Some(heading)] = self.kept[usize::from(place.get())] else {
            return None;
        };
        Some(([metres(x), metres(y), metres(z)], heading as f32 * TURN_STEP_RAD))
    }

    /// Nothing is kept of the man at `place`.
    pub(crate) fn forgets_where_he_stood(&mut self, place: Place) {
        self.kept[usize::from(place.get())] = Numbers::default();
    }

    /// Whether nothing is kept of any of `places`.
    pub(crate) fn keeps_none_of(&self, places: Places) -> bool {
        let none = |(at, numbers): (usize, &Numbers)| {
            !Place::of_index(at).is_some_and(|place| places.contains(place)) || *numbers == Numbers::default()
        };
        self.kept.iter().enumerate().all(none)
    }
}

pub(crate) fn encode(kept: &[Numbers; match_place::PLACES as usize], out: &mut [u8]) {
    for (out, number) in out.chunks_exact_mut(NUMBER).zip(kept.as_flattened()) {
        let [low, middle, high, _] = number.map_or(0, |number| number + 1).to_le_bytes();
        out.copy_from_slice(&[low, middle, high]);
    }
}

/// None for a number that no command tells.
pub(crate) fn decode(kept: &mut [Numbers; match_place::PLACES as usize], bytes: &[u8]) -> Option<()> {
    for (number, bytes) in kept.as_flattened_mut().iter_mut().zip(bytes.chunks_exact(NUMBER)) {
        let &[low, middle, high] = bytes else {
            return None;
        };
        let told = u32::from_le_bytes([low, middle, high, 0]).checked_sub(1);
        if told.is_some_and(|told| told > LAST as u32) {
            return None;
        }
        *number = told;
    }
    Some(())
}

#[cfg(test)]
mod tests;
