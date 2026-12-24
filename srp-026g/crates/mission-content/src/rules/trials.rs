//! The tests of a mission: each is for a match that the mission takes.

use std::fmt;

use super::Breach;
use crate::files::{FileFault, Sources};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrialSlip {
    /// A run of so many players could never be made.
    Players { humans: i64, least: i64, most: i64 },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let taken = sources.head().humans;
    let (least, most) = (taken.least, taken.most);
    let tests = sources.lines_of("test-file", "test");
    let slips = tests.filter_map(|(file, test)| {
        let humans: i64 = test.one("humans");
        let slip = TrialSlip::Players {
            humans,
            least,
            most,
        };
        let fault = || file.fault(test.node.line, Breach::Trial(slip));
        (!(least..=most).contains(&humans)).then(fault)
    });
    slips.collect()
}

impl fmt::Display for TrialSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let TrialSlip::Players {
            humans,
            least,
            most,
        } = self;
        write!(
            f,
            "a test with humans={humans}, and the mission takes {least} to {most} players"
        )
    }
}
