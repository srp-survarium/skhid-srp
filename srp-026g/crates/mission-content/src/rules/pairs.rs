//! What two men hand each other in a `pair` step is a prop that is held in one hand: the clips of a pair move one hand
//! round it.

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;
use mission::words::PropKind;

use super::Breach;
use crate::files::{FileFault, Sources};

/// `thing=` of a `pair` step that names a prop of another kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotInTheHand;

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let held = in_the_hand(sources);
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        let pairs = lines.filter(|line| line.word() == "pair");
        let other = pairs.filter(|pair| pair.at_most_one::<Name>("thing").is_some_and(|thing| !held.contains(&thing)));
        faults.extend(other.map(|pair| file.fault(pair.node.line, Breach::Pair(NotInTheHand))));
    }
    faults
}

/// The props that are held in one hand.
fn in_the_hand(sources: &Sources) -> BTreeSet<Name> {
    let files = sources.files().iter().filter(|file| file.checked.block() == "props");
    let props = files.flat_map(|file| file.checked.lines().all("prop"));
    let held = props.filter(|prop| prop.one::<PropKind>("kind") == PropKind::Hand);
    held.map(|prop| prop.one("id")).collect()
}

impl fmt::Display for NotInTheHand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("what two hand each other is a small thing: a prop of the kind 'hand'")
    }
}
