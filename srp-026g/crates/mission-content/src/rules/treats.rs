//! How enemies treat a friend of the players, as far as a step changes it.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::{EventKind, StepKind};
use crate::read::{Given, Mention};

/// The two settings that a friend has, and nobody else.
const SETTINGS: [&str; 2] = ["unnoticed", "chosen-last"];

/// A step that changes nothing, or what cannot be changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreatSlip {
    NoSetting,
    /// He is on no side that is the players' own.
    NoFriend {
        character: Name,
    },
    /// It turns this on as he takes this thing, and whoever carries one has neither.
    AsHeTakes {
        character: Name,
        setting: &'static str,
        thing: Name,
    },
}

/// Everything that names a character in a list of people: his own name, his group's and his side's.
struct Friend([Name; 3]);

impl Friend {
    /// None: he is no friend of the players.
    fn of(sources: &Sources, character: &Name) -> Option<Friend> {
        let casts = sources.own_files();
        let mut casts = casts.filter(|file| file.checked.block() == "cast");
        casts.find_map(|file| {
            let cast = file.checked.lines();
            let group = cast.all("group").find(|group| {
                let mut people = group.block().all("character");
                people.any(|line| line.one::<Name>("id") == *character)
            })?;
            let side: Name = group.one("side");
            let mut friendly = cast.all("side").filter(|side| side.flag("with-players"));
            friendly
                .any(|own| own.one::<Name>("id") == side)
                .then(|| Friend([character.clone(), group.one("id"), side]))
        })
    }

    fn is_among(&self, people: &[Mention]) -> bool {
        let Friend(names) = self;
        let mut people = people.iter();
        people.any(|Mention(who)| names.iter().any(|name| name.as_str() == who))
    }
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep();
        for step in treats(&lines) {
            let slip = slip(sources, step);
            faults.extend(slip.map(|slip| file.fault(step.node.line, Breach::Treat(slip))));
        }
        for rule in lines.iter().filter(|line| line.word() == "on") {
            for step in treats(&rule.block().deep()) {
                let slip = as_he_takes(sources, rule.event(), step);
                faults.extend(slip.map(|slip| file.fault(step.node.line, Breach::Treat(slip))));
            }
        }
    }
    faults
}

fn treats<'a>(lines: &[Given<'a>]) -> Vec<Given<'a>> {
    let steps = lines.iter().copied();
    let treats = steps.filter(|line| line.step() == Some(StepKind::Treat));
    treats.collect()
}

fn slip(sources: &Sources, step: Given) -> Option<TreatSlip> {
    let character: Name = step.one("c");
    if Friend::of(sources, &character).is_none() {
        return Some(TreatSlip::NoFriend { character });
    }
    let has_one = SETTINGS.iter().any(|setting| step.has(setting));
    (!has_one).then_some(TreatSlip::NoSetting)
}

/// The `step` of a rule on this `event`, if that is the taking of a thing by the same man.
fn as_he_takes(sources: &Sources, event: Given, step: Given) -> Option<TreatSlip> {
    if EventKind::of(event.word()) != Some(EventKind::Taken) {
        return None;
    }
    let setting = SETTINGS.into_iter().find(|setting| step.flag(setting))?;
    let character: Name = step.one("c");
    let friend = Friend::of(sources, &character)?;
    let thing: Name = event.one("taken");
    let takers = match event.at_most_one::<Mention>("who") {
        Some(who) => vec![who],
        None => carriers(sources, &thing),
    };
    friend.is_among(&takers).then_some(TreatSlip::AsHeTakes {
        character,
        setting,
        thing,
    })
}

/// Who may carry this `thing`.
fn carriers(sources: &Sources, thing: &Name) -> Vec<Mention> {
    let files = sources.own_files();
    let files = files.filter(|file| file.checked.block() == "things");
    let mut things = files.flat_map(|file| file.checked.lines().all("thing"));
    let line = things.find(|line| line.one::<Name>("id") == *thing);
    line.and_then(|line| line.at_most_one("carriers"))
        .unwrap_or_default()
}

impl fmt::Display for TreatSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TreatSlip::NoSetting => {
                f.write_str("'treat' changes nothing: it needs unnoticed= or chosen-last=")
            }
            TreatSlip::NoFriend { character } => write!(
                f,
                "'{character}' is no friend of the players, and enemies treat nobody else in a way of their own"
            ),
            TreatSlip::AsHeTakes {
                character,
                setting,
                thing,
            } => write!(
                f,
                "{setting}=#true as '{character}' takes '{thing}': whoever carries a thing is noticed and aimed at as a player is"
            ),
        }
    }
}
