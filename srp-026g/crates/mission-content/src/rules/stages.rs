//! The stages of a mission: each has its place in the order and a way out.

use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{File, FileFault, Layer, Part, Sources};
use crate::forms::StepKind;
use crate::read::Given;

/// A stage that the story cannot go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StageSlip {
    TwiceInOrder(Name),
    NotInOrder(Name),
    NoWayOut(Name),
}

/// A stage, or what the stages of a chapter share.
pub(super) struct StageFile<'a> {
    pub file: &'a File,
    /// The line that names it.
    pub line: Given<'a>,
    pub goal: Option<Name>,
}

impl<'a> StageFile<'a> {
    pub fn all(sources: &'a Sources) -> Vec<StageFile<'a>> {
        let files = sources.own_files().filter_map(|file| {
            let word = match file.layer {
                Layer::Mission(Part::Stage { .. }) => "stage",
                Layer::Mission(Part::Chapter(_)) => "chapter",
                _ => return None,
            };
            let line = file.checked.lines().once(word);
            let goal = line.block().at_most_once("goal");
            Some(StageFile {
                file,
                line,
                goal: goal.map(|line| line.one("id")),
            })
        });
        files.collect()
    }

    /// Whether this holds one of these steps, or what is live beside it does.
    pub fn has(&self, all: &[StageFile], steps: &[StepKind]) -> bool {
        let beside = all
            .iter()
            .filter(|other| other.file.layer.lasts_beside(&self.file.layer));
        let mut lines = beside.flat_map(|part| part.line.block().deep());
        lines.any(|line| line.step().is_some_and(|step| steps.contains(&step)))
    }
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let order = &sources.head().stages;
    let parts = StageFile::all(sources);
    let mut faults = twice_in_order(sources);
    for stage in parts.iter().filter(|part| part.line.word() == "stage") {
        let name: Name = stage.line.one("id");
        let mut tell = |slip| {
            let line = stage.line.node.line;
            faults.push(stage.file.fault(line, Breach::Stage(slip)));
        };
        if !order.contains(&name) {
            tell(StageSlip::NotInOrder(name.clone()));
        }
        if !stage.has(&parts, &[StepKind::Goto, StepKind::Win]) {
            tell(StageSlip::NoWayOut(name));
        }
    }
    faults
}

fn twice_in_order(sources: &Sources) -> Vec<FileFault> {
    let head = sources.head_file();
    let line = head.checked.lines().once("mission").block().once("stages");
    let order = &sources.head().stages;
    let again = order.iter().enumerate().filter(|(place, stage)| {
        let before = &order[..*place];
        before.iter().filter(|other| other == stage).count() == 1
    });
    let slips = again.map(|(_, stage)| StageSlip::TwiceInOrder(stage.clone()));
    slips
        .map(|slip| head.fault(line.node.line, Breach::Stage(slip)))
        .collect()
}

impl fmt::Display for StageSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StageSlip::TwiceInOrder(stage) => {
                write!(
                    f,
                    "the stage '{stage}' stands twice in the order of the stages"
                )
            }
            StageSlip::NotInOrder(stage) => write!(
                f,
                "the stage '{stage}' is missing in the order of the stages, in the head of the mission"
            ),
            StageSlip::NoWayOut(stage) => {
                write!(f, "the stage '{stage}' has no way out: no goto and no win")
            }
        }
    }
}
