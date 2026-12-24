//! Artifact Hunt's numbers: how far behind is fully behind, and how many of a side go about the one artefact.

use super::{Check, Deserialize, Positive, Serialize, check};

/// How many bots of a side may do each job of a mode with one item, now (`ObjectiveMap::jobs`). The others fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Jobs {
    /// Go and take it, while it lies.
    pub(crate) take: u8,
    /// Go for its carrier: with ours, or against theirs. One number for both, so that a carrier has as many mates about him as the other
    /// side sends against him.
    pub(crate) for_carrier: u8,
}

/// [`Jobs`] by the living bots of the side, from one to eight; a larger side goes by the last row. How many bots go is what a match's
/// balance is set by, never how well one that goes does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct JobsTable([Jobs; 8]);

impl JobsTable {
    /// The row of a side with `living` bots alive; no job for nobody.
    pub(crate) fn of(&self, living: usize) -> Jobs {
        match living.checked_sub(1) {
            Some(row) => self.0[row.min(self.0.len() - 1)],
            None => Jobs { take: 0, for_carrier: 0 },
        }
    }
}

impl Default for JobsTable {
    /// People mostly send one man for it (at the take no mate is within 25 m in 46 of 82 cases of the recorded matches). For a carrier
    /// half of the living go, rounded up; the other half fights where it is, which is mostly where the carrier's mates are. No bench has
    /// set them yet.
    fn default() -> Self {
        Self([(1, 1), (1, 1), (1, 2), (2, 2), (2, 3), (2, 3), (2, 4), (2, 4)].map(|(take, for_carrier)| Jobs { take, for_carrier }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HuntTuning {
    /// A side this share of the rounds that win behind is fully behind ([`crate::v026g::bots::signals::BEHIND_FULL`]): three tenths, as ten
    /// batteries, a hundred of Research's points and their three and thirty: of five rounds, one and a half, so that one lost round is two
    /// thirds of it. A design value, not a measured one: a side that presses harder after one round may die before the artefact is there.
    /// `None`: a gap in rounds moves nobody.
    pub(crate) gap_full_share: Option<Positive>,
    pub(crate) jobs: JobsTable,
}

impl Default for HuntTuning {
    fn default() -> Self {
        Self { gap_full_share: Some(Positive::of(0.3)), jobs: JobsTable::default() }
    }
}

impl Check for HuntTuning {
    /// A side with a bot alive sends somebody, and never more than it has.
    fn check(&self) -> Result<(), String> {
        let sends = |(row, jobs): (usize, &Jobs)| [jobs.take, jobs.for_carrier].iter().all(|&n| (1..=row + 1).contains(&usize::from(n)));
        check(self.jobs.0.iter().enumerate().all(sends), "hunt.jobs (each from 1 to the row's living bots)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_of_the_living_go_for_a_carrier_and_one_or_two_for_the_artefact() {
        let table = JobsTable::default();
        for living in 1..=8 {
            let Jobs { take, for_carrier } = table.of(living);
            assert_eq!(usize::from(for_carrier), living.div_ceil(2), "{living} alive");
            assert_eq!(take, if living < 4 { 1 } else { 2 }, "{living} alive");
        }
        assert_eq!(table.of(0), Jobs { take: 0, for_carrier: 0 });
        assert_eq!(table.of(11), table.of(8), "a side larger than the table goes by its last row");
    }

    #[test]
    fn a_row_that_sends_nobody_or_more_than_live_is_refused() {
        let with = |row: usize, jobs| {
            let mut tuning = HuntTuning::default();
            tuning.jobs.0[row] = jobs;
            tuning.check().is_ok()
        };
        assert!(HuntTuning::default().check().is_ok() && with(1, Jobs { take: 2, for_carrier: 2 }));
        assert!(!with(4, Jobs { take: 0, for_carrier: 2 }) && !with(4, Jobs { take: 2, for_carrier: 0 }));
        assert!(!with(0, Jobs { take: 1, for_carrier: 2 }));
    }
}
