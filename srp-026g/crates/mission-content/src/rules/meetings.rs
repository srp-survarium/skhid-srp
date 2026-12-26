//! The talks that a player begins by walking in. By default each waits for a free line to its speaker (`story::meeting`);
//! one that does not is told of, for its author to see to.

use std::fmt;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::{EventKind, StepKind};

/// A talk that begins as a player walks in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeetingSlip {
    /// It may open through a wall.
    Unseen,
}

pub(super) fn warnings(sources: &Sources) -> Vec<FileFault> {
    let mut warnings = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep();
        for rule in lines.into_iter().filter(|line| line.word() == "on") {
            let event = rule.event();
            let is_off = EventKind::of(event.word()) == Some(EventKind::Enter) && event.at_most_one("in-sight") == Some(false);
            if is_off && rule.block().deep().into_iter().any(|line| line.step() == Some(StepKind::Talk)) {
                warnings.push(file.fault(rule.node.line, Breach::Meeting(MeetingSlip::Unseen)));
            }
        }
    }
    warnings
}

impl fmt::Display for MeetingSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeetingSlip::Unseen => {
                f.write_str("in-sight=#false: the talk opens as a player comes in, although a wall may stand between him and the speaker")
            }
        }
    }
}
