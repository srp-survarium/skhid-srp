//! A blast at a place of the map that the server sets off: it is seen and heard, and hurts nobody. The state
//! keeps when each last went off, so every game shows it at the same time.

use crate::command::{BLASTS, BlastRow, PointRow};
use crate::sounds::{LATE_MS, Stroke};
use crate::state::State;
use crate::tables::Tables;

/// One of the mission's blasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Blast {
    /// Where it goes off.
    pub point: PointRow,
}

impl State {
    /// When `blast` last went off, if the server has set it off.
    pub fn blast(&self, blast: BlastRow) -> Option<u32> {
        self.blasts[usize::from(blast.get())]
    }

    /// The going off of `blast` that a game shows about `now`, once: a blast is a stroke of one. A game that
    /// comes in later than [`LATE_MS`] after it sees nothing of it.
    pub fn blast_to_show(&self, tables: &Tables, blast: BlastRow, now: u32) -> Option<Stroke> {
        tables.blast(blast)?;
        let begun = self.blast(blast)?;
        (now.checked_sub(begun)? < LATE_MS).then_some(Stroke { begun, number: 0 })
    }
}

/// Each blast of a mission.
pub fn blasts() -> impl Iterator<Item = BlastRow> {
    (0..BLASTS).filter_map(BlastRow::new)
}

#[cfg(test)]
mod tests {
    use match_place::Place;

    use super::*;
    use crate::tables::{Character, Point};
    use crate::{Command, Layout};

    const ROW: BlastRow = BlastRow::new(1).unwrap();

    fn set_off(state: &mut State, tables: &Tables, at: u32) {
        for value in Command::Blast(ROW).values() {
            state.step(tables, at, Place::new(0).unwrap(), value);
        }
    }

    #[test]
    fn a_blast_is_shown_at_the_time_it_goes_off_and_as_often_as_it_does() {
        let tables = Tables::of(Default::default(), &[Point::default()], &[Character::default()], &[]).unwrap();
        let tables = tables.with_blasts(&[Blast::default(); 2]).unwrap();
        let mut state = State::EMPTY;
        assert_eq!(state.blast_to_show(&tables, ROW, 1_000), None);
        for at in [1_000, 9_000] {
            set_off(&mut state, &tables, at);
            let shown = Some(Stroke { begun: at, number: 0 });
            assert_eq!(state.blast_to_show(&tables, ROW, at), shown);
            assert_eq!(state.blast_to_show(&tables, ROW, at + LATE_MS - 1), shown);
            assert_eq!(state.blast_to_show(&tables, ROW, at + LATE_MS), None);
        }
        assert!(state.has(Command::Blast(ROW)));
        assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
    }
}
