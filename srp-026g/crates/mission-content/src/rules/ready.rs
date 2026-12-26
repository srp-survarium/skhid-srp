//! Where a mission asks whether the squad is ready: once, and where the story waits for the answer.

use super::{Breach, RuleSlip};
use crate::files::{File, FileFault, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Lines};

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let mut first: Option<(String, u32)> = None;
    for file in sources.own_files() {
        let is_of_the_story = matches!(file.checked.block(), "stage-file" | "chapter-file" | "track-file");
        for (line, is_waited_for) in asked(file.checked.lines(), false) {
            let mut fault = |slip| faults.push(file.fault(line.node.line, Breach::Rule(slip)));
            if !(is_of_the_story && is_waited_for) {
                fault(RuleSlip::ReadyPlace);
            }
            match &first {
                Some((file, first)) => fault(RuleSlip::ReadyTwice { file: file.clone(), first: *first }),
                None => first = Some((file.path.clone(), line.node.line)),
            }
        }
    }
    faults
}

/// Every `ready` of these lines, and whether it stands in a sequence.
fn asked(lines: Lines, in_sequence: bool) -> Vec<(Given, bool)> {
    let mut found = Vec::new();
    for line in lines.every() {
        if line.step() == Some(StepKind::Ready) {
            found.push((line, in_sequence));
        }
        if let Some(inner) = line.inner() {
            found.extend(asked(inner, in_sequence || line.step() == Some(StepKind::Do)));
        }
    }
    found
}
