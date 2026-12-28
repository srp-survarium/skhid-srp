//! Clocks that run only while something holds, and what is said of them meanwhile.

use std::collections::BTreeMap;
use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::kdl::Value;

/// The named values that say when a clock stands, and what is read then: they are the clock's own, not one line's.
const OF_THE_CLOCK: [&str; 2] = ["while", "why"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClockSlip {
    /// This named value says what a clock does or shows while it does not run, and the clock always runs.
    AlwaysRuns(&'static str),
    /// Another line starts a clock of this name with another `while=` or `why=`.
    SaysOtherwise { clock: Name, file: String, line: u32 },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    // By clock, its first line: where it stands, and what it says of the clock.
    let mut first: BTreeMap<Name, (&str, u32, [Option<&Value>; 2])> = BTreeMap::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        for line in lines.filter(|line| line.step() == Some(StepKind::Timer)) {
            let at = line.node.line;
            if !line.has("while") {
                let idle = ["paused", "why"].into_iter().filter(|key| line.has(key));
                let slips = idle.map(|key| Breach::Clock(ClockSlip::AlwaysRuns(key)));
                faults.extend(slips.map(|slip| file.fault(at, slip)));
            }
            let says = OF_THE_CLOCK.map(|key| {
                let named = line.node.named.iter().find(|(name, _)| name == key);
                named.map(|(_, value)| value)
            });
            let clock: Name = line.one("id");
            match first.get(&clock) {
                None => {
                    first.insert(clock, (&file.path, at, says));
                }
                Some(&(of, told_at, told)) if told != says => {
                    let slip = ClockSlip::SaysOtherwise { clock, file: of.to_owned(), line: told_at };
                    faults.push(file.fault(at, Breach::Clock(slip)));
                }
                Some(_) => {}
            }
        }
    }
    faults
}

impl fmt::Display for ClockSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClockSlip::AlwaysRuns(key) => write!(f, "{key}= without while=: a clock with no condition runs all the time"),
            ClockSlip::SaysOtherwise { clock, file, line } => write!(
                f,
                "the clock '{clock}' has another while= or why= at {file}:{line}: every line that starts a clock of \
                 one name says the same of it"
            ),
        }
    }
}
