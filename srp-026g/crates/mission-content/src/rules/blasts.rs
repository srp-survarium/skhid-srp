//! Blasts: whether they hurt anybody is always said.

use std::fmt;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::read::Given;

/// A blast that says neither how it hurts nor that it is harmless, or both, or the half of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnclearBlast;

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        let blasts = lines.filter(|line| line.step() == Some(StepKind::Blast));
        let unclear = blasts.filter(|blast| !is_clear(*blast));
        let slip = Breach::Blast(UnclearBlast);
        faults.extend(unclear.map(|blast| file.fault(blast.node.line, slip.clone())));
    }
    faults
}

pub(crate) fn is_clear(blast: Given) -> bool {
    let hurts = [blast.has("range"), blast.has("damage")];
    hurts == [!blast.flag("harmless"); 2]
}

impl fmt::Display for UnclearBlast {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a blast has range= and damage=, or it is harmless=#true: one of the two, for nothing is harmless by silence")
    }
}
