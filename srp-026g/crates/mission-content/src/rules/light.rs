//! The light of a mission's sky: a mission that changes it says which it begins with, begins so that the players can
//! see, and turns darker than moonlight only once the squad has night vision.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::words::OnOff;
use mission::Name;
use mission_rule::{MOONLIT_LEVEL, Sky, sky_level};

use super::Breach;
use super::stages::{Graph, StageFile, Ways, live_in};
use crate::darkness::{self, Change, Unseen};
use crate::files::{File, FileFault, Sources};
use crate::forms::StepKind;
use crate::shared;

/// The step that gives the squad night vision, with its state "on".
const NIGHT_VISION: &str = "night-vision";

/// What stands for the light that the mission begins with, among the steps that darken the sky.
const FROM_THE_START: usize = usize::MAX;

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
    let is_dark = |name: &Name| lights.get(name).and_then(shared::light_row).is_some_and(|row| sky_level(&Sky::of(row)) < MOONLIT_LEVEL);
    let head = sources.head();
    let mut faults = Vec::new();
    let begins_dark = head.light.as_ref().filter(|first| is_dark(first));
    if let Some(first) = begins_dark {
        let file = sources.head_file();
        let line = file.checked.lines().once("mission").block().at_most_once("light");
        let at = line.map_or(0, |line| line.node.line);
        faults.push(file.fault(at, Breach::Light(LightSlip::BeginsDark(first.clone()))));
    }
    let parts = StageFile::all(sources);
    let stages = stage_files(&parts);
    let places: BTreeMap<&str, usize> = stages.iter().enumerate().map(|(place, (id, _))| (id.as_str(), place)).collect();
    let ways: Graph = Ways::of(sources, &parts).all();
    let mut graph: Vec<darkness::Stage<usize>> = stages
        .iter()
        .map(|(id, _)| darkness::Stage {
            rules: Vec::new(),
            ways: ways.get(id).into_iter().flatten().filter_map(|to| places.get(to.as_str()).copied()).collect(),
        })
        .collect();
    // The steps that turn the sky darker than moonlight; what is asked of the ways names each by its place here.
    let mut darkenings: Vec<(&File, u32, Name)> = Vec::new();
    for file in sources.own_files() {
        let live = live_in(sources, &stages, file, &mut BTreeSet::new());
        // What one rule, or one sequence of a file, changes stands in the order of its steps.
        for top in file.checked.lines().every() {
            let mut changes = Vec::new();
            for line in std::iter::once(top).chain(top.inner().into_iter().flat_map(|block| block.deep())) {
                // one man's own goggles (`who`) give the players nothing to see by
                if line.word() == NIGHT_VISION && !line.has("who") {
                    changes.push(Change::NightVision(line.one::<OnOff>("state") == OnOff::On));
                } else if line.step() == Some(StepKind::Light) {
                    if head.light.is_none() {
                        faults.push(file.fault(line.node.line, Breach::Light(LightSlip::NoFirstLight)));
                        continue;
                    }
                    let light: Name = line.one("n");
                    let dark = is_dark(&light).then(|| {
                        darkenings.push((file, line.node.line, light));
                        darkenings.len() - 1
                    });
                    changes.push(Change::Sky(dark));
                }
            }
            if !changes.is_empty() {
                for stage in &live {
                    graph[places[stage.as_str()]].rules.push(changes.clone());
                }
            }
        }
    }
    let first = head.stages.first().and_then(|first| places.get(first.to_string().as_str()));
    let mut told = BTreeSet::new();
    for Unseen { stage, light } in first.into_iter().flat_map(|&first| darkness::unseen(&graph, first, begins_dark.map(|_| FROM_THE_START))) {
        // the darkness that the mission begins with is told above
        let Some((file, line, name)) = darkenings.get(light).filter(|_| told.insert(light)) else {
            continue;
        };
        let stage = Name::new(stages[stage].0.as_str()).expect("a stage of the mission is named");
        let slip = LightSlip::DarkWithoutNightVision { light: name.clone(), stage };
        faults.push(file.fault(*line, Breach::Light(slip)));
    }
    faults
}

/// Each stage of the mission by its name, with its file.
fn stage_files<'a>(parts: &[StageFile<'a>]) -> Vec<(String, &'a File)> {
    parts
        .iter()
        .filter(|part| part.line.word() == "stage")
        .map(|part| (part.line.one::<Name>("id").to_string(), part.file))
        .collect()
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
