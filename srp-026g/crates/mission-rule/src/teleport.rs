//! A man is set down elsewhere with the life he has ([`Command::Teleport`](crate::Command::Teleport)). His body is moved by each
//! game alone, at the command's tick; the rule keeps only whose picture is black for it.

use crate::Place;
use crate::held::{FADE_MS, View};
use crate::places::Places;
use crate::state::State;

/// How long a player's own picture stays black once it is ordered: the fade to black, and a moment in which he is moved. Then it
/// fades back as a scene's does.
pub const BLACKOUT_MS: u32 = FADE_MS + 500;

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
            let mut state = State::default();
            state.now = 1000;
            state.black_out(place(2));
            let black: Vec<u32> = (1000..4000).step_by(step).filter(|&now| state.blacked_out(place(2), now).is_some()).collect();
            assert_eq!(black.first(), Some(&1000));
            assert!(*black.last().unwrap() >= 1000 + FADE_MS, "whole before it ends");
            assert!(*black.last().unwrap() < 1000 + BLACKOUT_MS);
            assert_eq!(state.blacked_out(place(1), 1000), None);
        }
    }

    #[test]
    fn a_second_one_keeps_the_first_black_and_a_later_one_does_not() {
        let mut state = State::default();
        state.black_out(place(0), 1000);
        state.black_out(place(1), 1100);
        assert_eq!(state.blacked_out(place(0), 1100), Some(1100));
        state.black_out(place(2), 9000);
        assert_eq!(state.blacked_out(place(0), 9000), None);
    }
}
