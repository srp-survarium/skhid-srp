//! One rule and its steps: it takes no time, and every step of it can come.

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{File, FileFault, Layer, Part, Sources};
use crate::forms::{EventKind, StepKind};
use crate::read::{Given, Lines};

/// Steps that wait for something: they stand in a sequence.
const WAIT: [StepKind; 7] = [
    StepKind::Wait,
    StepKind::Until,
    StepKind::Go,
    StepKind::Ask,
    StepKind::Together,
    StepKind::Pair,
    StepKind::Act,
];

/// Steps that a rule takes once.
const ONCE: [StepKind; 6] = [
    StepKind::Wave,
    StepKind::Bring,
    StepKind::Show,
    StepKind::Play,
    StepKind::Checkpoint,
    StepKind::Kill,
];

/// A rule that says two things at once, or a step that cannot do what it says where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleSlip {
    NoSteps,
    /// It fires again on an event that comes once.
    AgainOn(&'static str),
    /// This step waits, outside a sequence.
    Waits(&'static str),
    /// So many lines are said at one moment.
    SaidAtOnce(usize),
    /// It fires again and holds this step.
    NotAgain(&'static str),
    /// A step behind this one, which ends the mission.
    AfterTheEnd(&'static str),
    ElseAlone,
    CheckpointPlace,
    /// The stage is left for itself as it begins.
    EntersItself,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let slips = slips(file).into_iter();
        faults.extend(slips.map(|(line, slip)| file.fault(line.node.line, Breach::Rule(slip))));
    }
    faults
}

fn slips(file: &File) -> Vec<(Given<'_>, RuleSlip)> {
    let lines = file.checked.lines();
    let all = lines.deep();
    let blocks = all.iter().filter_map(|line| line.inner());
    let blocks = std::iter::once(lines).chain(blocks);
    let mut slips: Vec<_> = blocks.flat_map(out_of_order).collect();
    for rule in rules(&all) {
        slips.extend(of_rule(rule).into_iter().map(|slip| (rule, slip)));
        slips.extend(of_steps(rule));
        slips.extend(back_to(file, rule));
    }
    let misplaced = misplaced_checkpoints(file, &all).into_iter();
    slips.extend(misplaced.map(|line| (line, RuleSlip::CheckpointPlace)));
    slips
}

fn rules<'a>(lines: &[Given<'a>]) -> impl Iterator<Item = Given<'a>> {
    lines.iter().copied().filter(|line| line.word() == "on")
}

/// Whether the steps of the `rule` are the first thing of its stage, chapter or track.
fn is_entry(rule: Given) -> bool {
    event(rule) == Some(EventKind::Entered)
}

fn misplaced_checkpoints<'a>(file: &File, lines: &[Given<'a>]) -> Vec<Given<'a>> {
    let begins_a_part = matches!(
        file.layer,
        Layer::Mission(Part::Stage { .. } | Part::Chapter(_))
    );
    let entries = rules(lines).filter(|rule| begins_a_part && is_entry(*rule));
    let first_steps = entries.filter_map(|rule| rule.block().every().next());
    let places: BTreeSet<u32> = first_steps.map(|step| step.node.line).collect();
    let checkpoints = lines
        .iter()
        .filter(|line| line.step() == Some(StepKind::Checkpoint));
    let misplaced = checkpoints.filter(|line| !places.contains(&line.node.line));
    misplaced.copied().collect()
}

/// What is wrong with a line of a block because of the one before it.
fn out_of_order(lines: Lines) -> Vec<(Given, RuleSlip)> {
    let mut slips = Vec::new();
    let mut before = None;
    for line in lines.every() {
        let step = line.step();
        match before {
            Some(end @ (StepKind::Win | StepKind::Fail)) => {
                let end = if end == StepKind::Win { "win" } else { "fail" };
                slips.push((line, RuleSlip::AfterTheEnd(end)));
            }
            before if step == Some(StepKind::Else) && before != Some(StepKind::If) => {
                slips.push((line, RuleSlip::ElseAlone));
            }
            _ => {}
        }
        before = step;
    }
    slips
}

fn event(rule: Given) -> Option<EventKind> {
    EventKind::of(rule.event().word())
}

/// What is wrong with the `rule` itself.
fn of_rule(rule: Given) -> Vec<RuleSlip> {
    let mut slips = Vec::new();
    if rule.block().every().next().is_none() {
        slips.push(RuleSlip::NoSteps);
    }
    if rule.has("again") && matches!(event(rule), Some(EventKind::Entered | EventKind::Left)) {
        slips.push(RuleSlip::AgainOn(rule.event().word()));
    }
    let said = said(rule.block());
    if said > 1 {
        slips.push(RuleSlip::SaidAtOnce(said));
    }
    slips
}

/// Which steps of the `rule` may not be in it.
fn of_steps(rule: Given) -> Vec<(Given, RuleSlip)> {
    let mut slips = Vec::new();
    for step in at_once(rule.block()) {
        if step.step().is_some_and(|kind| WAIT.contains(&kind)) {
            slips.push((step, RuleSlip::Waits(step.word())));
        }
    }
    if rule.has("again") {
        for step in rule.block().deep() {
            if step.step().is_some_and(|kind| ONCE.contains(&kind)) {
                slips.push((step, RuleSlip::NotAgain(step.word())));
            }
        }
    }
    slips
}

/// The steps that a rule takes at its own moment: all but those in a sequence.
fn at_once(steps: Lines) -> Vec<Given> {
    let mut taken = Vec::new();
    for step in steps.every() {
        taken.push(step);
        if let Some(StepKind::If | StepKind::Else) = step.step() {
            taken.extend(at_once(step.block()));
        }
    }
    taken
}

/// How many lines are said at one moment, at the most.
fn said(steps: Lines) -> usize {
    let mut count = 0;
    let mut steps = steps.every().peekable();
    while let Some(step) = steps.next() {
        count += match step.step() {
            Some(StepKind::Say) => 1,
            Some(StepKind::If) => {
                let other = steps.next_if(|next| next.step() == Some(StepKind::Else));
                said(step.block()).max(other.map_or(0, |other| said(other.block())))
            }
            _ => 0,
        };
    }
    count
}

/// The step that goes to the stage of the `rule` as this stage begins.
fn back_to<'a>(file: &File, rule: Given<'a>) -> Option<(Given<'a>, RuleSlip)> {
    let Layer::Mission(Part::Stage { name, .. }) = &file.layer else {
        return None;
    };
    let mut steps = is_entry(rule).then(|| rule.block().every())?;
    let back = steps.find(|step| {
        step.step() == Some(StepKind::Goto) && step.one::<Name>("to").as_str() == name
    });
    back.map(|step| (step, RuleSlip::EntersItself))
}

impl fmt::Display for RuleSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleSlip::NoSteps => f.write_str("a rule with nothing in it"),
            RuleSlip::AgainOn(event) => write!(
                f,
                "again= on '{event}': a stage begins once and ends once at each visit"
            ),
            RuleSlip::Waits(step) => write!(
                f,
                "'{step}' waits, and a rule takes no time: put the steps that take time into do {{ }}"
            ),
            RuleSlip::SaidAtOnce(lines) => write!(
                f,
                "{lines} lines are said at one moment, for a rule takes no time: put them into do {{ }}"
            ),
            RuleSlip::NotAgain(step) => {
                write!(f, "a rule that fires again may not hold '{step}'")
            }
            RuleSlip::AfterTheEnd(end) => {
                write!(f, "nothing may stand behind '{end}': the mission is over")
            }
            RuleSlip::ElseAlone => f.write_str("'else' stands right behind an 'if'"),
            RuleSlip::CheckpointPlace => f.write_str(
                "a checkpoint is the first step of a stage's or a chapter's 'on entered' and stands nowhere else",
            ),
            RuleSlip::EntersItself => {
                f.write_str("the stage goes to itself as it begins: it would begin without end")
            }
        }
    }
}
