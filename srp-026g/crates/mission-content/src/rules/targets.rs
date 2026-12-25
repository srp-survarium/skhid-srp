//! Targets: what takes a target's lives, and what a mission asks of it that does not fit that.

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::HurtBy;
use crate::read::Given;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetSlip {
    /// `life=` at a target that is hurt by work alone.
    IdleLife,
    /// An order to work at a target that only fire hurts.
    WorkInVain,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let files = sources.own_files();
    for file in files.filter(|file| file.checked.block() == "things") {
        let targets = file.checked.lines().all("target");
        let idle = targets.filter(|target| target.has("life") && !is_hurt_by_fire(*target));
        faults.extend(idle.map(|target| file.fault(target.node.line, Breach::Target(TargetSlip::IdleLife))));
    }
    faults.extend(work_in_vain(sources));
    faults
}

fn work_in_vain(sources: &Sources) -> Vec<FileFault> {
    let targets = sources.lines_of("things", "target");
    let fire_only = targets.filter(|(_, target)| target.at_most_one("hurt-by") == Some(HurtBy::Fire));
    let fire_only: BTreeSet<Name> = fire_only.map(|(_, target)| target.one("id")).collect();
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        for order in lines.filter(|line| line.word() == "order").filter_map(|line| line.inner()) {
            let works = order.every().filter(|line| line.word() == "wreck");
            let vain = works.filter(|work| fire_only.contains(&work.one("target")));
            faults.extend(vain.map(|work| file.fault(work.node.line, Breach::Target(TargetSlip::WorkInVain))));
        }
    }
    faults
}

fn is_hurt_by_fire(target: Given) -> bool {
    match target.at_most_one("hurt-by") {
        Some(HurtBy::Fire | HurtBy::Both) => true,
        Some(HurtBy::Work) | None => false,
    }
}

impl fmt::Display for TargetSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TargetSlip::IdleLife => {
                "life= counts the damage of shots and blasts, and only work hurts this target: hurt-by=fire or hurt-by=both"
            }
            TargetSlip::WorkInVain => "work does not hurt this target, only shots and blasts do: hurt-by=both",
        })
    }
}
