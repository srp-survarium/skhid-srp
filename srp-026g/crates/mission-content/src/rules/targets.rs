//! Targets: what one says of fire, while no fire hurts it.

use std::fmt;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::HurtBy;
use crate::read::Given;

/// `life=` at a target that is hurt by work alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleLife;

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let files = sources.own_files();
    for file in files.filter(|file| file.checked.block() == "things") {
        let targets = file.checked.lines().all("target");
        let idle = targets.filter(|target| target.has("life") && !is_hurt_by_fire(*target));
        faults.extend(idle.map(|target| file.fault(target.node.line, Breach::Target(IdleLife))));
    }
    faults
}

fn is_hurt_by_fire(target: Given) -> bool {
    match target.at_most_one("hurt-by") {
        Some(HurtBy::Fire | HurtBy::Both) => true,
        Some(HurtBy::Work) | None => false,
    }
}

impl fmt::Display for IdleLife {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("life= counts the damage of shots and blasts, and only work hurts this target: hurt-by=fire or hurt-by=both")
    }
}
