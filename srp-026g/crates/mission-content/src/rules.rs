//! What the lists allow in every single line, and is a slip in the mission as a whole.

mod facts;
mod rule;
#[cfg(test)]
mod tests;

pub use facts::FactMisuse;
pub use rule::RuleSlip;

use std::fmt;

use crate::condition::{Settled, Written};
use crate::files::{File, FileFault, Sources};
use crate::kdl::Value;
use crate::lists::Kind;

/// What breaks a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Breach {
    Settled(Settled),
    Fact(FactMisuse),
    Rule(RuleSlip),
}

/// Every breach in the mission's own files, in the order of the files and their lines.
pub(crate) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = facts::faults(sources);
    faults.extend(rule::faults(sources));
    for file in sources.own_files() {
        for (line, text, written) in conditions(file) {
            let settled = Settled::of(text, &written, sources.seen_from(file), sources.head());
            faults.extend(settled.map(|settled| file.fault(line, Breach::Settled(settled))));
        }
    }
    faults.sort_by(|one, other| (&one.file, one.fault.line).cmp(&(&other.file, other.fault.line)));
    faults
}

/// The conditions in a file, each with its line and as it is written.
fn conditions(file: &File) -> impl Iterator<Item = (u32, &str, Written)> {
    let values = file.checked.values.iter();
    values.filter_map(|held| match (held.kind, &held.value) {
        (Kind::Condition, Value::Text(text)) => {
            let written = Written::read(text);
            let written = written.unwrap_or_else(|why| panic!("a checked condition: {why}"));
            Some((held.line, text.as_str(), written))
        }
        _ => None,
    })
}

impl fmt::Display for Breach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Breach::Settled(settled) => settled.fmt(f),
            Breach::Fact(misuse) => misuse.fmt(f),
            Breach::Rule(slip) => slip.fmt(f),
        }
    }
}
