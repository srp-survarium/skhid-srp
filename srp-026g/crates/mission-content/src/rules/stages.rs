//! The stages of a mission: each has its place in the order and a way out.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;

use super::Breach;
use super::draws::Draws;
use crate::files::{File, FileFault, Layer, Part, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Mention};

/// A stage that the story cannot go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StageSlip {
    TwiceInOrder(Name),
    NotInOrder(Name),
    NoWayOut(Name),
    WaveAgain(Name),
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
    faults.extend(waves_again(sources, &parts));
    faults
}

/// A stage that is entered begins with all its rules anew, but the men of a wave are written into the cast once: the
/// second time it would send nobody.
fn waves_again(sources: &Sources, parts: &[StageFile]) -> Vec<FileFault> {
    let ways = ways_on(sources, parts);
    let mut faults = Vec::new();
    for stage in parts.iter().filter(|part| part.line.word() == "stage") {
        let name: Name = stage.line.one("id");
        if !leads_to(&ways, name.as_str(), name.as_str()) {
            continue;
        }
        let steps = stage.line.block().deep().into_iter();
        let waves = steps.filter(|line| line.step() == Some(StepKind::Wave));
        faults.extend(waves.map(|wave| {
            let slip = Breach::Stage(StageSlip::WaveAgain(name.clone()));
            stage.file.fault(wave.node.line, slip)
        }));
    }
    faults
}

/// The stages to which each stage has a way. A track runs beside any stage, so it leads from every other one; an open
/// talk or scene is closed with its stage, so it leads on from the stages that open it.
fn ways_on(sources: &Sources, parts: &[StageFile]) -> BTreeMap<String, BTreeSet<String>> {
    let stages = parts.iter().filter(|part| part.line.word() == "stage");
    let stages: Vec<(String, &File)> = stages
        .map(|part| (part.line.one::<Name>("id").to_string(), part.file))
        .collect();
    let mut ways: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep();
        let targets = lines.into_iter().filter_map(|line| {
            if line.step() == Some(StepKind::Goto) {
                Some(line.one::<Name>("to").to_string())
            } else if line.word() == "on-dead" {
                line.at_most_one::<Mention>("goto").map(|to| to.0)
            } else {
                None
            }
        });
        let targets: Vec<String> = targets.collect();
        let live_in = live_in(sources, &stages, file, &mut BTreeSet::new());
        let by_all = opening(file).is_none()
            && matches!(file.layer, Layer::Mission(Part::Head(_) | Part::Other));
        for to in targets {
            for from in live_in.iter().filter(|from| !by_all || ***from != to) {
                let from = ways.entry((*from).clone()).or_default();
                from.insert(to.clone());
            }
        }
    }
    for (from, to) in ways_of_deaths(sources, parts) {
        ways.entry(from).or_default().insert(to);
    }
    ways
}

/// A death that the story answers with a stage leads there from every other stage in which the man is needed.
fn ways_of_deaths(sources: &Sources, parts: &[StageFile]) -> Vec<(String, String)> {
    let order = &sources.head().stages;
    // The place in the order of the last stage of this name, or of a chapter of this name.
    let last = |through: &str| {
        let is_of = |stage: &StageFile| {
            let Layer::Mission(Part::Stage { name, chapter }) = &stage.file.layer else {
                return false;
            };
            name == through || chapter.as_deref() == Some(through)
        };
        let places = parts.iter().filter(|part| is_of(part)).filter_map(|part| {
            let name: Name = part.line.one("id");
            order.iter().position(|own| *own == name)
        });
        places.max()
    };
    let people = sources
        .groups()
        .flat_map(|(_, group)| group.block().all("character"));
    let needed = people.filter_map(|line| line.block().at_most_once("needed"));
    let mut ways = Vec::new();
    for line in needed {
        let Mention(to) = line.one("if-dead");
        if ["restart", "fail"].contains(&to.as_str()) {
            continue;
        }
        let through = line.at_most_one::<Mention>("through");
        let end = through.and_then(|through| last(&through.0));
        let until = end.map_or(order.len(), |last| last + 1);
        let from = order.iter().take(until).map(ToString::to_string);
        ways.extend(
            from.filter(|from| *from != to)
                .map(|from| (from, to.clone())),
        );
    }
    ways
}

/// The stages in which the lines of this file can be at work.
fn live_in<'a>(
    sources: &Sources,
    stages: &'a [(String, &File)],
    file: &File,
    seen: &mut BTreeSet<String>,
) -> BTreeSet<&'a String> {
    let Some((step, slot, id)) = opening(file) else {
        let beside = stages
            .iter()
            .filter(|(_, stage)| stage.layer.lasts_beside(&file.layer));
        return beside.map(|(name, _)| name).collect();
    };
    let mut live = BTreeSet::new();
    let draws = Draws(&sources.head().variants);
    // Two talks may open each other.
    if !seen.insert(id.clone()) {
        return live;
    }
    for opener in sources.own_files() {
        let mut lines = opener.checked.lines().deep().into_iter();
        let opens = lines.any(|line| {
            let is_it = |Mention(named): Mention| draws.names(&named).contains(id.as_str());
            line.step() == Some(step) && is_it(line.one(slot))
        });
        if opens {
            live.extend(live_in(sources, stages, opener, seen));
        }
    }
    live
}

/// For the file of a talk or a scene: the step that opens it, the step's slot that names it, and its name.
fn opening(file: &File) -> Option<(StepKind, &'static str, String)> {
    let (step, slot) = match file.checked.block() {
        "talk-file" => (StepKind::Talk, "t"),
        "scene-file" => (StepKind::Play, "s"),
        _ => return None,
    };
    let mut lines = file.checked.lines().every();
    let line = lines.find(|line| matches!(line.word(), "talk" | "scene" | "cutscene"))?;
    let step = if line.word() == "cutscene" {
        (StepKind::Show, "c")
    } else {
        (step, slot)
    };
    Some((step.0, step.1, line.one::<Name>("id").to_string()))
}

fn leads_to(ways: &BTreeMap<String, BTreeSet<String>>, from: &str, to: &str) -> bool {
    let mut seen = BTreeSet::new();
    let mut ahead = vec![from];
    while let Some(stage) = ahead.pop() {
        for next in ways.get(stage).into_iter().flatten() {
            if next == to {
                return true;
            }
            if seen.insert(next) {
                ahead.push(next);
            }
        }
    }
    false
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
            StageSlip::WaveAgain(stage) => write!(
                f,
                "a wave in the stage '{stage}', to which a goto leads back: its men are in the mission once, so the \
                 second time nobody would come"
            ),
            StageSlip::NoWayOut(stage) => {
                write!(f, "the stage '{stage}' has no way out: no goto and no win")
            }
        }
    }
}
