//! A staged talk (`staged`): one that is held inside a short scene. It has only topics and `done`, its topics may
//! have a shot each, and only a shot of a short scene opens it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{File, FileFault, Sources};
use crate::read::{Given, Lines};
use crate::forms::StepKind;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StagedSlip {
    /// A staged talk without `done`, or another talk without `leave`.
    NoWayOut { is_staged: bool },
    /// A line that a talk of the other kind alone may have.
    NotIn { word: &'static str, is_staged: bool },
    Repeat,
    ShotAndSteps,
    /// `through`, `players-from` or `players-to` on a topic's shot.
    PlainShotOnly,
    /// A `talk` of a staged talk anywhere but in the run of a shot of a short scene.
    OutsideAShot { talk: Name },
    NeverOpened { talk: Name },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let mut staged: BTreeMap<Name, (&File, u32)> = BTreeMap::new();
    for file in of_block(sources, "talk-file") {
        for talk in file.checked.lines().any("talk") {
            let is_staged = talk.block().at_most_once("staged").is_some();
            if is_staged {
                staged.insert(talk.one("id"), (file, talk.node.line));
            }
            let told = of_talk(talk, is_staged).into_iter();
            faults.extend(told.map(|(line, slip)| file.fault(line, Breach::Staged(slip))));
        }
    }
    let mut opened = BTreeSet::new();
    for file in sources.files().iter() {
        let mut in_shots = BTreeSet::new();
        if file.checked.block() == "scene-file" {
            let cutscenes = file.checked.lines().any("cutscene");
            for shot in cutscenes.flat_map(|cutscene| cutscene.block().all("shot")) {
                in_the_run(shot.block(), &mut in_shots);
            }
        }
        for line in file.checked.lines().deep() {
            if line.step() != Some(StepKind::Talk) {
                continue;
            }
            let talk: Name = line.one("t");
            if !staged.contains_key(&talk) {
                continue;
            }
            if in_shots.contains(&line.node.line) {
                opened.insert(talk);
            } else {
                faults.push(file.fault(line.node.line, Breach::Staged(StagedSlip::OutsideAShot { talk })));
            }
        }
    }
    let lost = staged.into_iter().filter(|(talk, _)| !opened.contains(talk));
    faults.extend(lost.map(|(talk, (file, line))| file.fault(line, Breach::Staged(StagedSlip::NeverOpened { talk }))));
    faults
}

/// The lines of the steps of a shot that come one after another, those of its `if`s among them: only there can the
/// scene wait for a talk. A step `at` a second or at a share of a line runs beside them.
fn in_the_run(steps: Lines, found: &mut BTreeSet<u32>) {
    for line in steps.every() {
        found.insert(line.node.line);
        if matches!(line.step(), Some(StepKind::If | StepKind::Else)) {
            in_the_run(line.block(), found);
        }
    }
}

fn of_block<'a>(sources: &'a Sources, block: &'static str) -> impl Iterator<Item = &'a File> {
    sources.files().iter().filter(move |file| file.checked.block() == block)
}

/// The slips in the lines of one talk, each with its line.
fn of_talk(talk: Given, is_staged: bool) -> Vec<(u32, StagedSlip)> {
    const OF_THE_WORLD: [&str; 7] = ["greet", "job", "leave", "on-fight", "on-away", "on-dead", "cleanup"];
    let mut slips = Vec::new();
    let way_out = if is_staged { "done" } else { "leave" };
    let lines: Vec<Given> = talk.block().every().collect();
    if !lines.iter().any(|line| line.word() == way_out) {
        slips.push((talk.node.line, StagedSlip::NoWayOut { is_staged }));
    }
    for line in lines {
        let word = line.word();
        let is_of_the_other = if is_staged { OF_THE_WORLD.contains(&word) } else { word == "done" };
        if is_of_the_other {
            slips.push((line.node.line, StagedSlip::NotIn { word, is_staged }));
        }
        if word != "topic" {
            continue;
        }
        let shot = line.block().at_most_once("shot");
        if is_staged && line.flag("repeat") {
            slips.push((line.node.line, StagedSlip::Repeat));
        }
        let Some(shot) = shot else {
            continue;
        };
        if !is_staged {
            slips.push((shot.node.line, StagedSlip::NotIn { word: "shot", is_staged }));
        }
        if line.block().without(&["shot"]).next().is_some() {
            slips.push((line.node.line, StagedSlip::ShotAndSteps));
        }
        if ["through", "players-from", "players-to"].into_iter().any(|key| shot.has(key)) {
            slips.push((shot.node.line, StagedSlip::PlainShotOnly));
        }
    }
    slips
}

impl fmt::Display for StagedSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StagedSlip::NoWayOut { is_staged: true } => f.write_str("a staged talk needs 'done', the answer of a player who has no more to ask"),
            StagedSlip::NoWayOut { is_staged: false } => f.write_str("a talk needs 'leave'"),
            StagedSlip::NotIn { word, is_staged: true } => write!(f, "a staged talk has no '{word}': it is held inside a short scene"),
            StagedSlip::NotIn { word, is_staged: false } => write!(f, "'{word}' belongs to a staged talk: this one does not say 'staged'"),
            StagedSlip::Repeat => f.write_str("a question of a staged talk is asked once: take 'repeat' away"),
            StagedSlip::ShotAndSteps => f.write_str("a topic with a 'shot' has all its lines and steps inside the shot"),
            StagedSlip::PlainShotOnly => f.write_str("a topic's shot takes no 'through', 'players-from' or 'players-to'"),
            StagedSlip::OutsideAShot { talk } => write!(f, "'{talk}' is staged: only a 'talk' in a shot of a cutscene opens it, and not beside the shot's run ('at', 'at-share')"),
            StagedSlip::NeverOpened { talk } => write!(f, "'{talk}' is staged, and no shot of a cutscene opens it"),
        }
    }
}
