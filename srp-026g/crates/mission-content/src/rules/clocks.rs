//! Clocks that run only while something holds, and what is said of them meanwhile.

use std::fmt;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;

/// This named value says what a clock does or shows while it does not run, and the clock always runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlwaysRuns(&'static str);

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        let clocks = lines.filter(|line| line.step() == Some(StepKind::Timer));
        for clock in clocks.filter(|clock| !clock.has("while")) {
            let idle = ["paused", "why"].into_iter().filter(|key| clock.has(key));
            let slips = idle.map(|key| Breach::Clock(AlwaysRuns(key)));
            faults.extend(slips.map(|slip| file.fault(clock.node.line, slip)));
        }
    }
    faults
}

impl fmt::Display for AlwaysRuns {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}= without while=: a clock with no condition runs all the time",
            self.0
        )
    }
}
