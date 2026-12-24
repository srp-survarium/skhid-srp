//! What the lists allow in every single line, and is a slip in the mission as a whole.

mod calm;
mod facts;
mod rule;
mod stages;
mod tasks;
#[cfg(test)]
mod tests;
mod together;
mod unused;

pub use calm::CalmSlip;
pub use facts::FactMisuse;
pub use rule::{MissionEnd, RuleSlip};
pub use stages::StageSlip;
pub use tasks::TaskSlip;
pub use together::Clash;

use std::fmt;

use crate::condition::{Settled, Written};
use crate::files::{File, FileFault, Sources};
use crate::kdl::Value;
use crate::lists::{Kind, Thing};
use crate::shown_text::ShownText;

/// What breaks a rule.
#[derive(Clone, Debug, PartialEq)]
pub enum Breach {
    Settled(Settled),
    Fact(FactMisuse),
    Rule(RuleSlip),
    Stage(StageSlip),
    Task(TaskSlip),
    Clash(Clash),
    Calm(CalmSlip),
    /// Something that is only there to be named, and that nothing names.
    Unused {
        thing: Thing,
        name: String,
    },
}

/// Every breach in the mission and on its map, in the order of the files and their lines.
pub(crate) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = facts::faults(sources);
    faults.extend(rule::faults(sources));
    faults.extend(stages::faults(sources));
    faults.extend(tasks::faults(sources));
    faults.extend(together::faults(sources));
    faults.extend(calm::faults(sources));
    faults.extend(unused::faults(sources));
    for file in sources.own_files() {
        for (line, text, written) in conditions(file) {
            let settled = Settled::of(text, &written, sources.seen_from(file), sources.head());
            faults.extend(settled.map(|settled| file.fault(line, Breach::Settled(settled))));
        }
    }
    faults.sort_by(|one, other| (&one.file, one.fault.line).cmp(&(&other.file, other.fault.line)));
    faults
}

/// The lines in a file that players read, each with its place in it.
fn shown_texts(file: &File) -> impl Iterator<Item = (u32, ShownText)> {
    let values = file.checked.values.iter();
    values.filter_map(|held| match (held.kind, &held.value) {
        (Kind::Text { .. }, Value::Text(text)) => Some((held.line, ShownText::checked(text))),
        _ => None,
    })
}

/// The conditions in a file, each with its line and as it is written.
fn conditions(file: &File) -> impl Iterator<Item = (u32, &str, Written)> {
    let values = file.checked.values.iter();
    values.filter_map(|held| match (held.kind, &held.value) {
        (Kind::Condition, Value::Text(text)) => {
            Some((held.line, text.as_str(), Written::checked(text)))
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
            Breach::Stage(slip) => slip.fmt(f),
            Breach::Task(slip) => slip.fmt(f),
            Breach::Clash(clash) => clash.fmt(f),
            Breach::Calm(slip) => slip.fmt(f),
            Breach::Unused {
                thing: Thing(thing),
                name,
            } => write!(f, "nothing uses the {thing} '{name}'"),
        }
    }
}
