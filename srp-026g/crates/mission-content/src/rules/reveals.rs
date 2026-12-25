//! A circle has a width, and nothing else has one: the thing's own, or the one that the step that reveals it says.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::words::{RevealHow, ShownHow};
use mission::{Metres, Name};

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevealSlip {
    /// A circle, and no width for it.
    NoWidth { thing: Name },
    /// A width, and no circle.
    NoCircle,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for (file, line) in sources.things() {
        let is_area = line.at_most_one::<ShownHow>("shown") == Some(ShownHow::Area);
        let slip = match (is_area, line.has("within")) {
            (true, false) => RevealSlip::NoWidth { thing: line.one("id") },
            (false, true) => RevealSlip::NoCircle,
            _ => continue,
        };
        faults.push(file.fault(line.node.line, Breach::Reveal(slip)));
    }
    for file in sources.own_files() {
        let reveals = file.checked.lines().deep().into_iter();
        let reveals = reveals.filter(|line| line.step() == Some(StepKind::Reveal));
        for line in reveals {
            let thing: Name = line.one("t");
            let is_said = line.at_most_one::<Metres>("within").is_some();
            let slip = match line.one::<RevealHow>("how") {
                RevealHow::Area if !is_said && !sources.thing(&thing).has("within") => RevealSlip::NoWidth { thing },
                RevealHow::Exact if is_said => RevealSlip::NoCircle,
                RevealHow::Area | RevealHow::Exact => continue,
            };
            faults.push(file.fault(line.node.line, Breach::Reveal(slip)));
        }
    }
    faults
}

impl fmt::Display for RevealSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RevealSlip::NoWidth { thing } => write!(
                f,
                "how wide is the circle of '{thing}'? It needs within=, the metres from the circle's middle to its edge"
            ),
            RevealSlip::NoCircle => {
                f.write_str("within= is the width of a circle, and here there is none. Take it out, or make it an area")
            }
        }
    }
}
