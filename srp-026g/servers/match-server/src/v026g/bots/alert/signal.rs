//! A thing that one man of a group runs to and works for all of them ([`Signal`]): the bell of its site, which he rings once the group
//! is raised, or the radio over which its plan has him call for help. A player who sees him run can still stop him.

use mapdata::Vec3;

use super::super::view::Place;
use super::Where;

/// For the bell one man runs, and one more if he does not come to ring it.
pub(crate) const BELL_RUNS: u8 = 2;
/// For help three men run in one alarm, one after the other.
pub(crate) const HELP_RUNS: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Signal {
    at: Vec3,
    is: Ringing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ringing {
    /// Nobody has worked it, and so many men may yet run for it.
    Still { runs: u8 },
    /// This man runs for it, and after him so many may.
    Awaits { runner: Place, runs: u8 },
    /// It has been worked, for an enemy there.
    Rung(Where),
}

impl Signal {
    pub(crate) fn at(at: Vec3, runs: u8) -> Self {
        Self { at, is: Ringing::Still { runs } }
    }

    /// As a checkpoint keeps it: whether it has rung and how many may still run for it. Whoever was on his way had not
    /// rung it, and his run is given back.
    pub(crate) fn as_kept(self) -> Self {
        let is = match self.is {
            Ringing::Awaits { runner: _, runs } => Ringing::Still { runs: runs.saturating_add(1) },
            is @ (Ringing::Still { .. } | Ringing::Rung(_)) => is,
        };
        Self { is, ..self }
    }

    pub(crate) fn hangs_at(self) -> Vec3 {
        self.at
    }

    pub(crate) fn runner(self) -> Option<Place> {
        match self.is {
            Ringing::Awaits { runner, .. } => Some(runner),
            Ringing::Still { .. } | Ringing::Rung(_) => None,
        }
    }

    /// For whom it has rung.
    pub(crate) fn has_rung(self) -> Option<Where> {
        match self.is {
            Ringing::Rung(at) => Some(at),
            Ringing::Still { .. } | Ringing::Awaits { .. } => None,
        }
    }

    pub(crate) fn needs_a_runner(self) -> bool {
        matches!(self.is, Ringing::Still { runs: 1.. })
    }

    /// `man` runs for it, if nobody does and one still may.
    pub(crate) fn is_run_for_by(&mut self, man: Place) {
        if let Ringing::Still { runs: runs @ 1.. } = self.is {
            self.is = Ringing::Awaits { runner: man, runs: runs - 1 };
        }
    }

    /// The man who ran for it does not come.
    pub(crate) fn is_not_reached(&mut self) {
        if let Ringing::Awaits { runs, .. } = self.is {
            self.is = Ringing::Still { runs };
        }
    }

    /// The alarm that it was to be rung for is over.
    pub(crate) fn is_needed_no_more(&mut self) {
        if self.has_rung().is_none() {
            self.is = Ringing::Still { runs: 0 };
        }
    }

    /// It rings for an enemy at `at`: once in a run.
    pub(crate) fn rings(&mut self, at: Where) {
        if self.has_rung().is_none() {
            self.is = Ringing::Rung(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::place;
    use super::*;

    #[test]
    fn a_second_man_runs_for_the_first_and_then_nobody() {
        let mut bell = Signal::at(Vec3::ZERO, BELL_RUNS);
        for man in [4, 7] {
            assert!(bell.needs_a_runner());
            bell.is_run_for_by(man);
            assert_eq!((bell.runner(), bell.needs_a_runner()), (Some(man), false));
            bell.is_not_reached();
        }
        assert!(!bell.needs_a_runner());
        bell.is_run_for_by(5);
        assert_eq!(bell.runner(), None);
    }

    #[test]
    fn it_rings_once_and_not_for_an_alarm_that_is_over() {
        let mut bell = Signal::at(Vec3::ZERO, BELL_RUNS);
        bell.is_run_for_by(4);
        for at in [place(1.0), place(2.0)] {
            bell.rings(at);
            assert_eq!((bell.has_rung(), bell.runner()), (Some(place(1.0)), None));
        }
        bell.is_needed_no_more();
        assert_eq!(bell.has_rung(), Some(place(1.0)));
        let mut other = Signal::at(Vec3::ZERO, BELL_RUNS);
        other.is_needed_no_more();
        assert!(!other.needs_a_runner());
    }
}
