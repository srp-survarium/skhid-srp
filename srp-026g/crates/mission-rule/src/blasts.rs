//! A blast at a place of the map that the server sets off: it is seen and heard, and hurts as a grenade does or
//! nobody at all. The state keeps when each last went off, so every game shows it, and hurts by it, at the same time.

use core::num::NonZeroU16;

use crate::command::{BLASTS, BlastRow, PointRow};
use crate::sounds::{LATE_MS, Stroke};
use crate::state::State;
use crate::tables::Tables;

/// One of the mission's blasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Blast {
    /// Where it goes off.
    pub point: PointRow,
    pub harm: Harm,
}

/// What a blast does to what stands near it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Harm {
    /// It is only seen and heard.
    #[default]
    Harmless,
    /// It hurts as a grenade does: `damage` at its point, in the points of which a man has 100, less
    /// with the distance, nothing past `range_dm` decimetres, and nothing behind a wall.
    Hurts { range_dm: NonZeroU16, damage: NonZeroU16 },
}

impl Harm {
    /// The harm that reaches `range` metres with `damage` points at its point; none for a range under 5 cm or past
    /// what a table keeps, and for no damage.
    pub fn hurts(range: f64, damage: u16) -> Option<Harm> {
        // The nearest decimetre.
        let decimetres = range * 10.0 + 0.5;
        let range_dm = (decimetres >= 1.0 && decimetres < f64::from(u16::MAX) + 1.0).then_some(decimetres as u16)?;
        Some(Harm::Hurts { range_dm: NonZeroU16::new(range_dm)?, damage: NonZeroU16::new(damage)? })
    }
}

/// A man's whole pool of health in the points of damage by which missions count, for a blast and for a thing.
pub(crate) const MAN_POINTS: f32 = 100.0;

/// In metres above its point, from which a blast that hurts goes out: as high as a grenade lies, so that the floor
/// under it is no wall to it. A choice.
const LIES_AT: f32 = 0.1;

/// A blast that hurts and goes off now, as the game's splash takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    pub centre: [f32; 3],
    /// In metres.
    pub radius: f32,
    /// What it takes of a man's pool of health at its centre.
    pub damage: f32,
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

    /// The blasts that hurt and go off in the tick of the time `now`, in the order of their rows: each game hurts by
    /// them in that tick and in no other, so that a world that is loaded has their harm already or has it to come.
    pub fn splashes<'a>(&'a self, tables: &'a Tables, now: u32) -> impl Iterator<Item = Splash> + 'a {
        blasts().filter(move |&row| self.blast(row) == Some(now)).filter_map(|row| {
            let (point, harm) = tables.blast(row)?;
            let Harm::Hurts { range_dm, damage } = harm else { return None };
            let [x, y, z] = point.position();
            Some(Splash {
                centre: [x, y + LIES_AT, z],
                radius: f32::from(range_dm.get()) / 10.0,
                damage: f32::from(damage.get()) / MAN_POINTS,
            })
        })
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
    fn a_blast_that_hurts_splashes_in_the_tick_it_goes_off_and_a_harmless_one_never() {
        let at = Point::at([1.0, 2.0, 3.0], 0.0).unwrap();
        let tables = Tables::of(Default::default(), &[at], &[Character::default()], &[]).unwrap();
        let harm = Harm::hurts(12.34, 80).unwrap();
        let rows = [Blast::default(), Blast { point: Default::default(), harm }];
        let tables = tables.with_blasts(&rows).unwrap();
        let mut state = State::EMPTY;
        for row in blasts().take(rows.len()) {
            for value in Command::Blast(row).values() {
                state.step(&tables, 1_000, Place::new(0).unwrap(), value);
            }
        }
        let splash = Splash { centre: [1.0, 2.1, 3.0], radius: 12.3, damage: 0.8 };
        assert_eq!(state.splashes(&tables, 1_000).collect::<std::vec::Vec<_>>(), [splash]);
        for other in [999, 1_001, 1_050] {
            assert_eq!(state.splashes(&tables, other).next(), None, "{other}");
        }
        // A game that has loaded the world hurts in the same tick.
        let loaded = State::decode(Layout::NOW, &state.encode()).unwrap();
        assert!(loaded.splashes(&tables, 1_000).eq(state.splashes(&tables, 1_000)));
    }

    #[test]
    fn a_blast_splashes_once_whatever_the_tick() {
        let tables = Tables::of(Default::default(), &[Point::default()], &[Character::default()], &[]).unwrap();
        let harm = Harm::hurts(10.0, 100).unwrap();
        let tables = tables.with_blasts(&[Blast { point: Default::default(), harm }; 2]).unwrap();
        for tick in [20, 25, 50] {
            let mut state = State::EMPTY;
            let mut splashes = 0;
            for time in (0..3_000).step_by(tick) {
                if time == 1_000 {
                    set_off(&mut state, &tables, time);
                }
                splashes += state.splashes(&tables, time).count();
            }
            assert_eq!(splashes, 1, "ticks of {tick} ms");
        }
    }

    #[test]
    fn a_harm_that_no_table_keeps_is_none() {
        for (range, damage) in [(0.0, 10), (0.04, 10), (7000.0, 10), (f64::NAN, 10), (5.0, 0)] {
            assert_eq!(Harm::hurts(range, damage), None, "{range} {damage}");
        }
        assert_eq!(Harm::hurts(6553.5, 1), Harm::hurts(6553.54, 1));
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
