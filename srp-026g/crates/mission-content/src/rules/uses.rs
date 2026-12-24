//! What players read beside the crosshair where the use key does something of the story's.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::words::ThingKind;
use mission::{Name, Spot};

use super::Breach;
use crate::files::{File, FileFault, Sources};
use crate::forms::EventKind;
use crate::read::Given;

/// A use of which players would not know what it is, or what it asks of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UseSlip {
    /// A man, a thing and a crate have words of their own, and a point has none.
    NoPrompt { point: Name },
    /// It asks for something that nobody finds and keeps.
    NotFound { thing: Name },
    /// What it asks for has no words to call it by.
    NoTitle { thing: Name },
    /// A remark says this. It listens to the use that a rule offers, and offers none itself.
    AtRemark(&'static str),
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep();
        for event in uses(&lines, "on") {
            let slips = [
                no_prompt(sources, file, event),
                of_what_it_needs(sources, event),
            ];
            let slips = slips.into_iter().flatten();
            faults.extend(slips.map(|slip| file.fault(event.node.line, Breach::Use(slip))));
        }
        for event in uses(&lines, "remark") {
            let own = ["prompt", "needs"].into_iter().filter(|key| event.has(key));
            let slips = own.map(|key| Breach::Use(UseSlip::AtRemark(key)));
            faults.extend(slips.map(|slip| file.fault(event.node.line, slip)));
        }
    }
    faults
}

/// The uses that the lines of this `word` wait for.
fn uses<'a>(lines: &[Given<'a>], word: &str) -> Vec<Given<'a>> {
    let waiting = lines.iter().filter(|line| line.word() == word);
    let events = waiting.map(|line| line.event());
    let uses = events.filter(|event| EventKind::of(event.word()) == Some(EventKind::Use));
    uses.collect()
}

fn no_prompt(sources: &Sources, file: &File, event: Given) -> Option<UseSlip> {
    let spot: Name = event.one("use");
    let spot = sources
        .seen_from(file)
        .read(event.kind("use"), spot.as_str());
    match spot.unwrap_or_else(|why| panic!("a name that was looked up: {why}")) {
        Spot::Point(point) if !event.has("prompt") => Some(UseSlip::NoPrompt { point }),
        Spot::Point(_) | Spot::Character(_) | Spot::Crate(_) | Spot::Thing(_) => None,
    }
}

fn of_what_it_needs(sources: &Sources, event: Given) -> Option<UseSlip> {
    let thing: Name = event.at_most_one("needs")?;
    let line = sources.thing(&thing);
    match line.one("kind") {
        ThingKind::Carried | ThingKind::Stash | ThingKind::Levers => {
            Some(UseSlip::NotFound { thing })
        }
        ThingKind::Document | ThingKind::Key => {
            (!line.has("title")).then_some(UseSlip::NoTitle { thing })
        }
    }
}

impl fmt::Display for UseSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UseSlip::NoPrompt { point } => write!(
                f,
                "a use of the point '{point}' needs prompt=, what players read there: prompt=\"Switch off the power\""
            ),
            UseSlip::NotFound { thing } => write!(
                f,
                "needs=: '{thing}' is neither a key nor a document, so nobody finds it and has it from then on"
            ),
            UseSlip::NoTitle { thing } => write!(
                f,
                "needs=: '{thing}' has no title=, and players without it read \"Needs: \" and its title"
            ),
            UseSlip::AtRemark(key) => write!(
                f,
                "{key}= at a remark: it only listens, and the rule that offers the use says it"
            ),
        }
    }
}
