//! A man is set down elsewhere with the life he has ([`Command::Teleport`](crate::Command::Teleport)). His body is moved by each
//! game alone, at the command's tick; the rule keeps only whose picture is black for it.

use crate::Place;
use crate::command::PointRow;
use crate::held::{FADE_MS, View};
use crate::places::Places;
use crate::state::State;

/// How long a player's own picture stays black once it is ordered: the fade to black, and a moment in which he is moved. Then it
/// fades back as a scene's does.
pub const BLACKOUT_MS: u32 = FADE_MS + 500;

/// The places beside a point, for when somebody stays on it: eight round it, and eight round those.
pub const ASIDES: u8 = 16;
/// How far the nearer eight are from the point, metres; the farther are twice as far.
const RING_M: f32 = 0.9;
/// The sine and cosine of an eighth of a circle.
const HALF_TURN: f32 = core::f32::consts::FRAC_1_SQRT_2;
const ROUND: [[f32; 2]; 8] = [
    [0.0, 1.0],
    [HALF_TURN, HALF_TURN],
    [1.0, 0.0],
    [HALF_TURN, -HALF_TURN],
    [0.0, -1.0],
    [-HALF_TURN, -HALF_TURN],
    [-1.0, 0.0],
    [-HALF_TURN, HALF_TURN],
];

/// Where a man stands by a point: on it, or at one of the [`ASIDES`] places beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Aside(u8);

impl Aside {
    pub(crate) const BITS: u32 = 5;
    /// On the point itself.
    pub const ON: Aside = Aside(0);

    /// None for a number that no place has.
    pub const fn new(number: u8) -> Option<Aside> {
        if number <= ASIDES { Some(Aside(number)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    /// The place beside `point`, level with it: x, y and z.
    pub fn of(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let Some(nth) = self.0.checked_sub(1) else { return [x, y, z] };
        let [right, ahead] = ROUND[usize::from(nth % 8)];
        let far = RING_M * f32::from(nth / 8 + 1);
        [x + right * far, y, z + ahead * far]
    }
}

/// Where a teleported man comes to stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landing {
    /// The row of the table of points, whose way he looks.
    pub point: PointRow,
    pub aside: Aside,
}

impl Landing {
    pub const fn on(point: PointRow) -> Landing {
        Landing { point, aside: Aside::ON }
    }
}

/// Whose own pictures have gone black, and since when the latest of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Blackout {
    pub(crate) who: Places,
    pub(crate) since: u32,
}

impl Blackout {
    pub(crate) const BYTES: usize = Places::BYTES + 4;
    pub(crate) const NONE: Blackout = Blackout { who: Places::NONE, since: 0 };

    pub(crate) fn encode(self) -> [u8; Self::BYTES] {
        let [a, b, c] = self.who.encode();
        let [d, e, f, g] = self.since.to_le_bytes();
        [a, b, c, d, e, f, g]
    }

    pub(crate) fn decode([a, b, c, d, e, f, g]: [u8; Self::BYTES]) -> Option<Blackout> {
        let who = Places::decode([a, b, c])?;
        Some(Blackout { who, since: u32::from_le_bytes([d, e, f, g]) })
    }
}

impl State {
    /// The picture of the player at `place` goes black now. Whoever's is black already stays so from now too.
    pub(crate) fn black_out(&mut self, place: Place, now: u32) {
        let runs = now.saturating_sub(self.blackout.since) < BLACKOUT_MS;
        let mut who = if runs { self.blackout.who } else { Places::NONE };
        who.put(place);
        self.blackout = Blackout { who, since: now };
    }

    /// What tied the man at `place` to where he was is over: the way that eased him onto a place there, and the help that
    /// he gave or got. A pull breaks off as when a blow hits the helper.
    pub(crate) fn leaves_where_he_was(&mut self, place: Place) {
        self.eases[usize::from(place.get())] = None;
        self.squad.parts(place);
    }

    /// What the player at `own` sees and since when: the scene that holds everybody, or else the black of his own teleport.
    /// None: his own picture.
    pub fn seen(&self, own: Option<Place>, now: u32) -> Option<(View, u32)> {
        self.view().or_else(|| Some((View::BLACK, self.blacked_out(own?, now)?)))
    }

    /// Since when the picture of the player at `place` is black, if it is so at `now`.
    pub fn blacked_out(&self, place: Place, now: u32) -> Option<u32> {
        let Blackout { who, since } = self.blackout;
        (who.contains(place) && now.saturating_sub(since) < BLACKOUT_MS).then_some(since)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(number: u8) -> Place {
        Place::new(number).unwrap()
    }

    #[test]
    fn a_blacked_out_player_has_a_black_picture_for_a_time_at_any_tick_length() {
        for step in [20, 25, 50] {
            let mut state = State::EMPTY;
            state.black_out(place(2), 1000);
            let black: Vec<u32> = (1000..4000).step_by(step).filter(|&now| state.blacked_out(place(2), now).is_some()).collect();
            assert_eq!(black.first(), Some(&1000));
            assert!(*black.last().unwrap() >= 1000 + FADE_MS, "whole before it ends");
            assert!(*black.last().unwrap() < 1000 + BLACKOUT_MS);
            assert_eq!(state.blacked_out(place(1), 1000), None);
        }
    }

    #[test]
    fn a_second_one_keeps_the_first_black_and_a_later_one_does_not() {
        let mut state = State::EMPTY;
        state.black_out(place(0), 1000);
        state.black_out(place(1), 1100);
        assert_eq!(state.blacked_out(place(0), 1100), Some(1100));
        state.black_out(place(2), 9000);
        assert_eq!(state.blacked_out(place(0), 9000), None);
    }

    #[test]
    fn the_places_beside_a_point_are_level_with_it_and_apart_from_it_and_from_each_other() {
        let point = [10.0, 3.0, -5.0];
        assert_eq!(Aside::ON.of(point), point);
        let places: std::vec::Vec<[f32; 3]> = (0..=ASIDES).map(|number| Aside::new(number).unwrap().of(point)).collect();
        for (at, one) in places.iter().enumerate() {
            assert_eq!(one[1], 3.0);
            for other in &places[at + 1..] {
                assert!((one[0] - other[0]).hypot(one[2] - other[2]) > 0.65, "{one:?} and {other:?}");
            }
        }
        assert_eq!(Aside::new(ASIDES + 1), None);
    }
}
