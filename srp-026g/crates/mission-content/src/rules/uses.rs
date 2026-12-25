//! What players read beside the crosshair where the use key does something of the story's.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::words::ThingKind;
use mission::{Name, Spot};

use super::{Breach, tab};
use crate::files::{File, FileFault, Sources};
use crate::forms::EventKind;
use crate::reach::{points, stands_for};
use crate::names::words;
use crate::read::{Given, Held};

/// A use of which players would not know what it is, or what it asks of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UseSlip {
    /// A man, a thing and a crate have words of their own, and a point has none.
    NoPrompt { point: Name },
    /// Nor has a thing that is carried without a title, by which players know it.
    NoWords { thing: Name },
    /// It lies on the bare ground, and no pin leads there.
    NoPin { point: Name },
    /// It asks for something that nobody finds and keeps.
    NotFound { thing: Name },
    /// What it asks for has no words to call it by.
    NoTitle { thing: Name },
    /// A remark says this. It listens to the use that a rule offers, and offers none itself.
    AtRemark(&'static str),
    /// A rule on a crate says this. The use key there is the game's, and the rule only watches it.
    AtCrate(&'static str),
    /// A stash is searched by its own prompt, and a rule waits for what comes of it.
    AtStash { thing: Name },
    /// The use key at a lever takes hold of it, and no rule can ask for it there.
    AtLever { point: Name },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep();
        for event in uses(&lines, "on") {
            let slips = match spot(sources, file, event) {
                Spot::Crate(_) => at_crate(event),
                Spot::Thing(thing) if is_stash(sources, &thing) => vec![UseSlip::AtStash { thing }],
                Spot::Point(point) if has_a_lever(sources, &point) => vec![UseSlip::AtLever { point }],
                spot => [
                    no_prompt(sources, &spot, event),
                    no_pin(sources, file, event),
                    of_what_it_needs(sources, event),
                ]
                .into_iter()
                .flatten()
                .collect(),
            };
            let line = event.node.line;
            let slips = slips.into_iter();
            faults.extend(slips.map(|slip| file.fault(line, Breach::Use(slip))));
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

/// What the use is at.
fn spot(sources: &Sources, file: &File, event: Given) -> Spot {
    let word: Name = event.one("use");
    let spot = sources
        .seen_from(file)
        .read(event.kind("use"), word.as_str());
    spot.unwrap_or_else(|why| panic!("a name that was looked up: {why}"))
}

fn is_stash(sources: &Sources, thing: &Name) -> bool {
    sources.thing(thing).one::<ThingKind>("kind") == ThingKind::Stash
}

/// The use key at a crate is the game's resupply: it takes no words and no hold of the mission's.
fn at_crate(event: Given) -> Vec<UseSlip> {
    let own = ["prompt", "hold", "motion", "needs"].into_iter();
    let own = own.filter(|key| event.has(key));
    own.map(UseSlip::AtCrate).collect()
}

fn no_prompt(sources: &Sources, spot: &Spot, event: Given) -> Option<UseSlip> {
    if event.has("prompt") {
        return None;
    }
    match spot {
        Spot::Point(point) => Some(UseSlip::NoPrompt {
            point: point.clone(),
        }),
        Spot::Thing(thing) => {
            let line = sources.thing(thing);
            let is_carried = line.one::<ThingKind>("kind") == ThingKind::Carried;
            (is_carried && !line.has("title")).then(|| UseSlip::NoWords {
                thing: thing.clone(),
            })
        }
        Spot::Character(_) | Spot::Crate(_) => None,
    }
}

/// Nobody looks at the bare ground without a pin there: the goal's, or one that a step sets.
fn no_pin(sources: &Sources, file: &File, event: Given) -> Option<UseSlip> {
    let point: Name = event.one("use");
    let of_it = stands_for(sources.head(), point.clone());
    let is_on_ground = |line: Given| line.word() == "point" && line.flag("on-ground");
    let mut on_ground = points(sources).filter(|(_, line)| is_on_ground(*line));
    if !on_ground.any(|(_, line)| of_it.contains(&line.one("id"))) {
        return None;
    }
    let mut pins = file.checked.values.iter().filter(|held| {
        matches!(
            (held.word, held.key),
            ("goal", Some("marker")) | ("marker", Some("at"))
        )
    });
    let is_of_it = |held: &Held| {
        let mut named = words(held.kind, &held.value).into_iter();
        named.any(|(_, word)| word == point.as_str())
    };
    let has_pin = pins.any(is_of_it);
    (!has_pin).then_some(UseSlip::NoPin { point })
}

fn has_a_lever(sources: &Sources, point: &Name) -> bool {
    tab::things(sources, ThingKind::Levers).iter().any(|(_, line)| line.one::<Vec<Name>>("at").contains(point))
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
                "a use of the point '{point}' needs prompt=, the few words that players read there"
            ),
            UseSlip::NoWords { thing } => write!(
                f,
                "a use of '{thing}' needs the few words that players read there: its title=, or prompt= here"
            ),
            UseSlip::NoPin { point } => write!(
                f,
                "'{point}' lies on the ground, where nobody looks: the goal of this stage, or a step of it, has to set marker={point}"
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
            UseSlip::AtStash { thing } => write!(
                f,
                "use={thing}: a stash is searched by its own prompt; a rule waits for it with on found={thing}"
            ),
            UseSlip::AtLever { point } => write!(
                f,
                "use={point}: a lever stands there, and the use key takes hold of it; a rule waits for the levers with on thrown="
            ),
            UseSlip::AtCrate(key) => write!(
                f,
                "{key}= at a crate: the use key there is the game's own resupply, and a rule only watches it"
            ),
        }
    }
}
