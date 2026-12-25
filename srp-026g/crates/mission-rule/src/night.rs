//! The squad's night vision as the server commands it: it has none, or it has it, put on for each player as it
//! reaches him or left for him to put on. The state keeps the latest; who has his goggles down is each game's own
//! (`night_vision::Goggles`).

use night_vision::Issue;

use crate::state::State;

/// As one number: the command's data and the world's byte.
pub(crate) const fn issue_bits(issue: Option<Issue>) -> u8 {
    match issue {
        None => 0,
        Some(Issue { put_on: false }) => 1,
        Some(Issue { put_on: true }) => 2,
    }
}

/// None for a number that says nothing.
pub(crate) const fn issue_of(bits: u8) -> Option<Option<Issue>> {
    match bits {
        0 => Some(None),
        1 => Some(Some(Issue { put_on: false })),
        2 => Some(Some(Issue { put_on: true })),
        _ => None,
    }
}

impl State {
    /// The night vision that the squad has; none: it has none.
    pub fn night_vision(&self) -> Option<Issue> {
        self.night_vision
    }
}

#[cfg(test)]
mod tests {
    use match_place::Place;

    use super::*;
    use crate::{Command, Layout, PointRow, Tables};

    #[test]
    fn what_is_given_reaches_every_game_and_its_world_keeps_it_until_the_run_begins_anew() {
        let tables = Tables::of(Default::default(), &[Default::default()], &[Default::default()], &[]).unwrap();
        let mut state = State::EMPTY;
        let send = |state: &mut State, at, command: Command| {
            for value in command.values() {
                state.step(&tables, at, Place::new(0).unwrap(), value);
            }
        };
        for issue in [Some(Issue { put_on: true }), Some(Issue { put_on: false }), None] {
            let command = Command::NightVision(issue);
            send(&mut state, 1_000, command);
            assert_eq!(state.night_vision(), issue);
            assert!(state.has(command));
            assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
        }
        send(&mut state, 2_000, Command::NightVision(Some(Issue { put_on: true })));
        send(&mut state, 3_000, Command::Restart { nth: 1, from: PointRow::FIRST });
        assert_eq!(state.night_vision(), None);
    }

    #[test]
    fn a_world_has_no_fourth_kind_of_it() {
        let mut bytes = State::EMPTY.encode();
        bytes[State::BYTES - 1] = 3;
        assert_eq!(State::decode(Layout::NOW, &bytes), None);
    }
}
