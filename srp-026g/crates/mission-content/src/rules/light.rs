//! The light of a mission's sky: a mission that changes it says which it begins with, begins so that the players can
//! see, and turns darker than moonlight only once the squad has night vision.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;
use mission::shared::Light;
use mission_rule::{LightRow, MOONLIT_LEVEL, Sky, sky_level};

use super::Breach;
use super::stages::{Graph, StageFile, Ways, live_in};
use crate::files::{File, FileFault, Sources};
use crate::forms::StepKind;
use crate::read::Given;
use crate::shared;

/// The step that gives the squad night vision, with its state "on".
const NIGHT_VISION: &str = "night-vision";

/// A light that the players could not play in, or a change of it that nothing begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LightSlip {
    /// The step "light" in a mission whose head names none.
    NoFirstLight,
    /// The mission begins darker than moonlight, before anybody has night vision.
    BeginsDark(Name),
    /// A way through the stages reaches this darkness without night vision.
    DarkWithoutNightVision { light: Name, stage: Name },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let lights = shared::lights(&mut sources.definitions());
    // A light that is not told whole has its own fault, and nothing is said of it here.
    let is_dark = |name: &Name| lights.get(name).and_then(row).is_some_and(|row| sky_level(&Sky::of(row)) < MOONLIT_LEVEL);
    let head = sources.head();
    let mut faults = Vec::new();
    if let Some(first) = head.light.as_ref().filter(|first| is_dark(first)) {
        let file = sources.head_file();
        let line = file.checked.lines().once("mission").block().once("light");
        faults.push(file.fault(line.node.line, Breach::Light(LightSlip::BeginsDark(first.clone()))));
    }
    let parts = StageFile::all(sources);
    let stages: Vec<(String, &File)> = parts
        .iter()
        .filter(|part| part.line.word() == "stage")
        .map(|part| (part.line.one::<Name>("id").to_string(), part.file))
        .collect();
    let unseeing = reached_without_night_vision(sources, &parts, &stages);
    for file in sources.own_files() {
        // Night vision given earlier in the same rule, or sequence of a file, serves what follows it there.
        for top in file.checked.lines().every() {
            let mut has_night_vision = false;
            let lines = std::iter::once(top).chain(top.inner().into_iter().flat_map(|block| block.deep()));
            for line in lines {
                has_night_vision |= gives_night_vision(line);
                if line.step() != Some(StepKind::Light) {
                    continue;
                }
                let light: Name = line.one("n");
                let slip = if head.light.is_none() {
                    LightSlip::NoFirstLight
                } else if has_night_vision || !is_dark(&light) {
                    continue;
                } else {
                    let live = live_in(sources, &stages, file, &mut BTreeSet::new());
                    let Some(stage) = live.into_iter().find(|stage| unseeing.contains(*stage)) else {
                        continue;
                    };
                    let stage = Name::new(stage).expect("a stage of the mission is named");
                    LightSlip::DarkWithoutNightVision { light, stage }
                };
                faults.push(file.fault(line.node.line, Breach::Light(slip)));
            }
        }
    }
    faults
}

/// The knobs' row of a light; none for one with a value that is not a knob's.
fn row(light: &Light) -> Option<LightRow> {
    light.values().try_fold(LightRow::default(), |row, (name, value)| row.with(LightRow::knob(name)?, value as f32))
}

fn gives_night_vision(line: Given) -> bool {
    line.word() == NIGHT_VISION && line.one::<mission::words::OnOff>("state") == mission::words::OnOff::On
}

/// The stages that the story can reach, from the first one on, before any stage has given night vision: a stage that
/// gives it counts as giving it before the story leaves it.
fn reached_without_night_vision(sources: &Sources, parts: &[StageFile], stages: &[(String, &File)]) -> BTreeSet<String> {
    let mut givers: BTreeMap<&String, bool> = BTreeMap::new();
    for file in sources.own_files() {
        let gives = file.checked.lines().deep().into_iter().any(gives_night_vision);
        if gives {
            givers.extend(live_in(sources, stages, file, &mut BTreeSet::new()).into_iter().map(|stage| (stage, true)));
        }
    }
    let ways: Graph = Ways::of(sources, parts).all();
    let mut reached = BTreeSet::new();
    let mut ahead: Vec<String> = sources.head().stages.first().map(ToString::to_string).into_iter().collect();
    while let Some(stage) = ahead.pop() {
        if !reached.insert(stage.clone()) || givers.contains_key(&stage) {
            continue;
        }
        ahead.extend(ways.get(&stage).into_iter().flatten().cloned());
    }
    reached
}

impl fmt::Display for LightSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LightSlip::NoFirstLight => f.write_str(
                "the sky is changed, and the head of the mission names no light it begins with (\"light\")",
            ),
            LightSlip::BeginsDark(light) => write!(
                f,
                "the mission begins with the light '{light}', which is darker than moonlight: nobody has night vision yet"
            ),
            LightSlip::DarkWithoutNightVision { light, stage } => write!(
                f,
                "the light '{light}' is darker than moonlight, and the story can come here, in the stage '{stage}', \
                 before the squad has night vision (\"night-vision on\")"
            ),
        }
    }
}
