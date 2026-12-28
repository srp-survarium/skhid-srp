//! A place of a match: the number by which every game and the server know one of its players.
#![no_std]
#![forbid(unsafe_code)]

/// A match's places (core's buffer holds 20).
pub const PLACES: u8 = 20;

/// A place of the match, 0..19.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place(u8);

impl Place {
    pub const fn new(place: u8) -> Option<Place> {
        if place < PLACES {
            Some(Place(place))
        } else {
            None
        }
    }

    /// The place of whoever stands at this index of the match's list.
    pub fn of_index(index: usize) -> Option<Place> {
        Place::new(u8::try_from(index).ok()?)
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}
