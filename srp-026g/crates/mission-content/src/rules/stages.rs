//! The stages of a mission: each has its place in the order and a way out.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;

use super::Breach;
use super::draws::Draws;
use crate::files::{File, FileFault, Layer, Part, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Lines, Mention};

/// A stage that the story cannot go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StageSlip {
    TwiceInOrder(Name),
    NotInOrder(Name),
    NoWayOut(Name),
    /// Each way out of it stands behind an "if" in a rule that fires once.
    WayOutMayClose(Name),
    /// A wave of a stage, or of a chapter, that can be entered a second time.
    WaveAgain {
        word: &'static str,
        name: Name,
    },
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

    /// Whether a rule of this, or of what is live beside it, leads on for certain: one that fires again tries anew, and
    /// one that fires once has to lead on whatever its `if`s say.
    fn surely_has_a_way_out(&self, all: &[StageFile]) -> bool {
        let beside = all
            .iter()
            .filter(|other| other.file.layer.lasts_beside(&self.file.layer));
        let mut lines = beside.flat_map(|part| part.line.block().deep());
        lines.any(|line| {
            line.word() == "on"
                && (line.has("again") && leads_somewhere(line) || leads_on(line.block()))
        })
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

fn leads_somewhere(rule: Given) -> bool {
    let mut steps = rule.block().deep().into_iter();
    steps.any(|step| matches!(step.step(), Some(StepKind::Goto | StepKind::Win)))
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

/// A stage that can be stuck: each way out of it stands behind an `if` in a rule that fires once. Not a fault, as the `if`
/// may always hold where the rule fires; to be proved by a search for the ways to win, which the tool does not make yet.
pub(super) fn warnings(sources: &Sources) -> Vec<FileFault> {
    let parts = StageFile::all(sources);
    let stages = parts.iter().filter(|part| part.line.word() == "stage");
    let stuck = stages.filter(|stage| {
        stage.has(&parts, &[StepKind::Goto, StepKind::Win]) && !stage.surely_has_a_way_out(&parts)
    });
    let warnings = stuck.map(|stage| {
        let slip = StageSlip::WayOutMayClose(stage.line.one("id"));
        stage.file.fault(stage.line.node.line, Breach::Stage(slip))
    });
    warnings.collect()
}

/// Whether these steps lead on whatever the conditions in them say.
fn leads_on(steps: Lines) -> bool {
    let lines: Vec<Given> = steps.every().collect();
    lines
        .iter()
        .enumerate()
        .any(|(place, line)| match line.step() {
            Some(StepKind::Goto | StepKind::Win) => true,
            Some(StepKind::If) => {
                let other = lines
                    .get(place + 1)
                    .filter(|next| next.step() == Some(StepKind::Else));
                other.is_some_and(|other| leads_on(line.block()) && leads_on(other.block()))
            }
            Some(StepKind::Else) => false,
            // Whichever answer is taken has to lead on.
            Some(StepKind::Ask) => line.inner().is_some_and(|answers| {
                let mut answers = answers.every().peekable();
                answers.peek().is_some()
                    && answers.all(|answer| answer.inner().is_some_and(leads_on))
            }),
            // The time may never be up.
            Some(StepKind::OnTimeout) => false,
            _ => line.inner().is_some_and(leads_on),
        })
}

/// A stage that is entered begins with all its rules anew, and so does a chapter, but the men of a wave are written into
/// the cast once: the second time it would send nobody.
fn waves_again(sources: &Sources, parts: &[StageFile]) -> Vec<FileFault> {
    let ways = Ways::of(sources, parts);
    let first = sources.head().stages.first().map(ToString::to_string);
    let mut faults = Vec::new();
    for part in parts {
        let name: Name = part.line.one("id");
        let again = match &part.file.layer {
            Layer::Mission(Part::Chapter(folder)) => ways.chapter_again(first.as_deref(), parts, folder),
            _ => ways.stage_again(first.as_deref(), name.as_str()),
        };
        if !again {
            continue;
        }
        let steps = part.line.block().deep().into_iter();
        let waves = steps.filter(|line| line.step() == Some(StepKind::Wave));
        faults.extend(waves.map(|wave| {
            let (word, name) = (part.line.word(), name.clone());
            let word = if word == "chapter" { "chapter" } else { "stage" };
            let slip = Breach::Stage(StageSlip::WaveAgain { word, name });
            part.file.fault(wave.node.line, slip)
        }));
    }
    faults
}

/// The files of the stages from which a way leads to a stage that this file is live in.
pub(super) fn before<'a>(sources: &Sources, parts: &[StageFile<'a>], file: &File) -> Vec<&'a File> {
    let ways = Ways::of(sources, parts).all();
    let stages = parts.iter().filter(|part| part.line.word() == "stage");
    let stages: Vec<(String, &'a File)> = stages
        .map(|part| (part.line.one::<Name>("id").to_string(), part.file))
        .collect();
    let beside = stages
        .iter()
        .filter(|(_, stage)| stage.layer.lasts_beside(&file.layer));
    let beside: Vec<&String> = beside.map(|(name, _)| name).collect();
    let earlier = stages
        .iter()
        .filter(|(from, _)| beside.iter().any(|to| leads_to(&ways, from, to)));
    earlier.map(|(_, file)| *file).collect()
}

/// The stages to which each stage has a way.
pub(super) type Graph = BTreeMap<String, BTreeSet<String>>;

/// The ways from stage to stage that lines give, and those that each needed man's death adds.
pub(super) struct Ways {
    by_lines: Graph,
    by_death: Vec<Graph>,
}

impl Ways {
    pub(super) fn of(sources: &Sources, parts: &[StageFile]) -> Ways {
        Ways {
            by_lines: ways_on(sources, parts),
            by_death: ways_of_deaths(sources, parts),
        }
    }

    pub(super) fn all(&self) -> Graph {
        self.without(self.by_death.len())
    }

    /// All ways but those of the death of the man at this place.
    fn without(&self, man: usize) -> Graph {
        let mut ways = self.by_lines.clone();
        let deaths = self.by_death.iter().enumerate();
        for (_, death) in deaths.filter(|(place, _)| *place != man) {
            for (from, to) in death {
                ways.entry(from.clone()).or_default().extend(to.clone());
            }
        }
        ways
    }

    /// Whether this stage can be entered a second time.
    fn stage_again(&self, first: Option<&str>, stage: &str) -> bool {
        self.again(first, &[stage], |ways| leads_to(ways, stage, stage))
    }

    /// Whether the chapter of this folder can be entered a second time: a way leads from one of its stages to a stage
    /// outside it, and from there back into it.
    fn chapter_again(&self, first: Option<&str>, parts: &[StageFile], folder: &str) -> bool {
        let stages = parts.iter().filter_map(|part| match &part.file.layer {
            Layer::Mission(Part::Stage { name, chapter }) => Some((name.as_str(), chapter.as_deref())),
            _ => None,
        });
        let (inside, outside): (Vec<_>, Vec<_>) = stages.partition(|(_, chapter)| *chapter == Some(folder));
        let inside: Vec<&str> = inside.into_iter().map(|(name, _)| name).collect();
        let comes_back = |ways: &Graph| {
            outside.iter().any(|(away, _)| {
                inside.iter().any(|from| leads_to(ways, from, away)) && inside.iter().any(|to| leads_to(ways, away, to))
            })
        };
        self.again(first, &inside, comes_back)
    }

    /// Whether `is_round` holds of the ways that the story can really take, to stages that are entered a second time. A
    /// man dies once: a stage that only his death leads to from the `first` one is not entered again by going round
    /// through it.
    fn again(&self, first: Option<&str>, entered: &[&str], is_round: impl Fn(&Graph) -> bool) -> bool {
        let reached_without = |man| {
            let ways = self.without(man);
            entered.iter().any(|&stage| first == Some(stage) || first.is_some_and(|first| leads_to(&ways, first, stage)))
        };
        is_round(&self.by_lines) || is_round(&self.all()) && (0..self.by_death.len()).all(reached_without)
    }
}

/// The ways that lines give. A track runs beside any stage, so it leads from every other one; an open talk or scene is
/// closed with its stage, so it leads on from the stages that open it.
fn ways_on(sources: &Sources, parts: &[StageFile]) -> Graph {
    let stages = parts.iter().filter(|part| part.line.word() == "stage");
    let stages: Vec<(String, &File)> = stages
        .map(|part| (part.line.one::<Name>("id").to_string(), part.file))
        .collect();
    let mut ways = Graph::new();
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
    ways
}

/// A death that the story answers with a stage leads there from every other stage in which the man is needed.
fn ways_of_deaths(sources: &Sources, parts: &[StageFile]) -> Vec<Graph> {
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
    let mut deaths = Vec::new();
    for line in needed {
        let Mention(to) = line.one("if-dead");
        if ["restart", "fail"].contains(&to.as_str()) {
            continue;
        }
        let through = line.at_most_one::<Mention>("through");
        let end = through.and_then(|through| last(&through.0));
        let until = end.map_or(order.len(), |last| last + 1);
        let from = order.iter().take(until).map(ToString::to_string);
        let from = from.filter(|from| *from != to);
        deaths.push(
            from.map(|from| (from, BTreeSet::from([to.clone()])))
                .collect(),
        );
    }
    deaths
}

/// The stages in which the lines of this file can be at work.
pub(super) fn live_in<'a>(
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

fn leads_to(ways: &Graph, from: &str, to: &str) -> bool {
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
            StageSlip::WaveAgain { word, name } => write!(
                f,
                "a wave in the {word} '{name}', which can be entered a second time: its men are in the mission once, so \
                 nobody would come then"
            ),
            StageSlip::WayOutMayClose(stage) => write!(
                f,
                "each way out of the stage '{stage}' stands behind an `if` in a rule that fires once: where it does not \
                 hold, the rule is spent and the stage has no way out (`if=` on the rule waits for the next time)"
            ),
            StageSlip::NoWayOut(stage) => {
                write!(f, "the stage '{stage}' has no way out: no goto and no win")
            }
        }
    }
}
