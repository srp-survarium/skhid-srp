//! The people without whom the story does not go on: what players read when a death loses the mission.

use std::fmt;

use super::Breach;
use crate::files::{File, FileFault, Sources};
use crate::names::IfDead;
use crate::read::{Given, Mention};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeededSlip {
    /// This death can lose the mission, and no line says why it is lost.
    NoReason,
    /// The story goes on in a stage, and a line says why the mission is lost.
    ReasonOfNothing,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for (file, group) in sources.groups() {
        let characters = group.block().all("character");
        for needed in characters.filter_map(|line| line.block().at_most_once("needed")) {
            let slip = match (if_dead(sources, file, needed), needed.has("why")) {
                (IfDead::Restart | IfDead::Fail, false) => NeededSlip::NoReason,
                (IfDead::Stage(_), true) => NeededSlip::ReasonOfNothing,
                (IfDead::Restart | IfDead::Fail, true) | (IfDead::Stage(_), false) => continue,
            };
            faults.push(file.fault(needed.node.line, Breach::Needed(slip)));
        }
    }
    faults
}

fn if_dead(sources: &Sources, file: &File, needed: Given) -> IfDead {
    let Mention(word) = needed.one("if-dead");
    let names = sources.seen_from(file);
    let if_dead = names.read(needed.kind("if-dead"), &word);
    if_dead.unwrap_or_else(|why| panic!("a name that was looked up: {why}"))
}

impl fmt::Display for NeededSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NeededSlip::NoReason => {
                "this death can lose the mission, so it needs why=, the line that players read then"
            }
            NeededSlip::ReasonOfNothing => {
                "why= is what players read when the mission is lost, and after this death it goes on in a stage"
            }
        })
    }
}
