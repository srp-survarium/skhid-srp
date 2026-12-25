//! Props: a model of a thing that is left lying, for a prop that nobody ever has in his hand.

use std::fmt;

use mission::words::PropKind;

use super::Breach;
use crate::files::{FileFault, Sources};

/// `lies=` at a prop that is carried in both hands, or that lies to be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleLies;

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let files = sources.files().iter();
    for file in files.filter(|file| file.checked.block() == "props") {
        let props = file.checked.lines().all("prop");
        let idle = props.filter(|prop| match prop.one("kind") {
            PropKind::Hand => false,
            PropKind::Carried | PropKind::Find | PropKind::Target => prop.has("lies"),
        });
        faults.extend(idle.map(|prop| file.fault(prop.node.line, Breach::Prop(IdleLies))));
    }
    faults
}

impl fmt::Display for IdleLies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "lies= is the model that is left lying of a prop in the hand, and only a prop of the kind 'hand' is ever there",
        )
    }
}
