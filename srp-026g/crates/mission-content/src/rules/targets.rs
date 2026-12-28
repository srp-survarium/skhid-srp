//! Targets: what takes a target's lives, and what a mission asks of it that does not fit that.

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;
use mission::words::PropKind;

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
    /// An order to fire at a target that only work hurts.
    FireInVain,
    /// Fire hurts it, and it has no model of the kind that has a body.
    NoBody,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let files = sources.own_files();
    for file in files.filter(|file| file.checked.block() == "things") {
        let targets = file.checked.lines().all("target");
        let idle = targets.filter(|target| target.has("life") && !is_hurt_by_fire(*target));
        faults.extend(idle.map(|target| file.fault(target.node.line, Breach::Target(TargetSlip::IdleLife))));
    }
    faults.extend(orders_in_vain(sources));
    faults.extend(no_body(sources));
    faults
}

fn no_body(sources: &Sources) -> Vec<FileFault> {
    let props = sources.files().iter().filter(|file| file.checked.block() == "props");
    let props = props.flat_map(|file| file.checked.lines().all("prop"));
    let bodies = props.filter(|prop| prop.one::<PropKind>("kind") == PropKind::Target);
    let bodies: BTreeSet<Name> = bodies.map(|prop| prop.one("id")).collect();
    let targets = sources.lines_of("things", "target");
    let bare = targets.filter(|(_, target)| {
        let model: Option<Name> = target.at_most_one("model");
        is_hurt_by_fire(*target) && !model.is_some_and(|model| bodies.contains(&model))
    });
    bare.map(|(file, target)| file.fault(target.node.line, Breach::Target(TargetSlip::NoBody))).collect()
}

/// Orders that cannot wreck their target: work at one that only fire hurts, and fire at one that only work hurts.
fn orders_in_vain(sources: &Sources) -> Vec<FileFault> {
    let targets = || sources.lines_of("things", "target");
    let fire_only = targets().filter(|(_, target)| target.at_most_one("hurt-by") == Some(HurtBy::Fire));
    let fire_only: BTreeSet<Name> = fire_only.map(|(_, target)| target.one("id")).collect();
    let work_only = targets().filter(|(_, target)| !is_hurt_by_fire(*target));
    let work_only: BTreeSet<Name> = work_only.map(|(_, target)| target.one("id")).collect();
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        for order in lines.filter(|line| line.word() == "order").filter_map(|line| line.inner()) {
            for wreck in order.every().filter(|line| line.word() == "wreck") {
                let (vain_for, slip) = if wreck.has("seconds") {
                    (&fire_only, TargetSlip::WorkInVain)
                } else {
                    (&work_only, TargetSlip::FireInVain)
                };
                if vain_for.contains(&wreck.one("target")) {
                    faults.push(file.fault(wreck.node.line, Breach::Target(slip)));
                }
            }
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
            TargetSlip::FireInVain => {
                "shots and blasts do not hurt this target, only work does: seconds= on the order, or hurt-by=fire or hurt-by=both"
            }
            TargetSlip::NoBody => {
                "shots and blasts hurt this target, so the game shows it with a body: model= of a prop of the kind 'target'"
            }
        })
    }
}
