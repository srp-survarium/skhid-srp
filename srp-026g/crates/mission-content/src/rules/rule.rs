//! One rule and its steps: it takes no time, and every step of it can come.

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{File, FileFault, Layer, Part, Sources};
use crate::forms::{EventKind, StepKind};
use crate::read::{Given, Lines};

/// Steps that wait for something: they stand in a sequence.
const WAIT: [StepKind; 6] = [
    StepKind::Wait,
    StepKind::Until,
    StepKind::Go,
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
    /// A rule that fires again counts from now on by itself.
    AgainFromNow,
    /// This step waits, outside a sequence.
    Waits(&'static str),
    /// So many lines are said at one moment.
    SaidAtOnce(usize),
    /// So many lines, each under an `if` of its own, can be said at one moment.
    SaidUnderIfs(usize),
    /// It fires again and holds this step.
    NotAgain(&'static str),
    /// A step behind something that ends the mission.
    AfterTheEnd(MissionEnd),
    /// A step that leads somewhere behind one that may have been taken on the same way through the rule.
    SecondEnd,
    ElseAlone,
    CheckpointPlace,
    /// A `ready` outside a `do` of a stage, a chapter or a track.
    ReadyPlace,
    /// The mission asks a second time whether the squad is ready; the first time is at this line of `file`.
    ReadyTwice { file: String, first: u32 },
    /// The stage is left for itself as it begins.
    EntersItself,
}

/// What ends the mission in a block of steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionEnd {
    /// `win` or `fail`
    Step(&'static str),
    /// An `if` and its `else`, for both end it.
    BothWays,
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
        second_ends(rule.block(), false, &mut slips);
    }
    // Of a step behind a "win" or a "fail" one thing is told.
    let behind: BTreeSet<u32> = slips
        .iter()
        .filter(|(_, slip)| matches!(slip, RuleSlip::AfterTheEnd(_)))
        .map(|(line, _)| line.node.line)
        .collect();
    slips.retain(|(line, slip)| *slip != RuleSlip::SecondEnd || !behind.contains(&line.node.line));
    let asked = asked_at_once(lines).into_iter();
    slips.extend(asked.map(|line| (line, RuleSlip::Waits(line.word()))));
    let misplaced = misplaced_checkpoints(file, &all).into_iter();
    slips.extend(misplaced.map(|line| (line, RuleSlip::CheckpointPlace)));
    slips
}

/// The choices that stand outside a sequence. Only a sequence waits for one: in a talk too, where other steps may wait.
fn asked_at_once(lines: Lines) -> Vec<Given> {
    let mut asked = Vec::new();
    for line in lines.every() {
        // A short scene's shots and captions run as a sequence does.
        let is_sequence = line.step() == Some(StepKind::Do) || matches!(line.word(), "scene" | "shot" | "captions-only");
        if line.step() == Some(StepKind::Ask) {
            asked.push(line);
        }
        if let Some(inner) = line.inner().filter(|_| !is_sequence) {
            asked.extend(asked_at_once(inner));
        }
    }
    asked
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
    // A restart begins the stage again, so nothing of the stage may run before the checkpoint, and nothing may keep
    // the steps behind it from running a second time.
    let first_entry = rules(lines).find(|rule| is_entry(*rule));
    let always_taken = first_entry.filter(|rule| begins_a_part && !rule.has("if"));
    let first_step = always_taken.and_then(|rule| rule.block().every().next());
    let place = first_step.map(|step| step.node.line);
    let checkpoints = lines
        .iter()
        .filter(|line| line.step() == Some(StepKind::Checkpoint));
    let misplaced = checkpoints.filter(|line| Some(line.node.line) != place);
    misplaced.copied().collect()
}

/// What is wrong with a line of a block because of the lines before it.
fn out_of_order(lines: Lines) -> Vec<(Given, RuleSlip)> {
    let lines: Vec<Given> = lines.every().collect();
    let over = end(&lines).and_then(|(place, end)| {
        let behind = lines.get(place + 1)?;
        Some((*behind, RuleSlip::AfterTheEnd(end)))
    });
    let alone = lines.iter().enumerate().filter(|(place, line)| {
        line.step() == Some(StepKind::Else) && if_before(&lines, *place).is_none()
    });
    let alone = alone.map(|(_, line)| (*line, RuleSlip::ElseAlone));
    alone.chain(over).collect()
}

/// Whether a `goto`, `win` or `fail` may have been taken behind these steps, if one may have before them: `ended`. Each
/// one that stands where one may have been is told: on one way through a rule there is at most one. An `if` and its `else`
/// are two ways.
fn second_ends<'a>(
    steps: Lines<'a>,
    mut ended: bool,
    slips: &mut Vec<(Given<'a>, RuleSlip)>,
) -> bool {
    let lines: Vec<Given> = steps.every().collect();
    let mut place = 0;
    while let Some(line) = lines.get(place) {
        match line.step() {
            Some(StepKind::Goto | StepKind::Win | StepKind::Fail) => {
                if ended {
                    slips.push((*line, RuleSlip::SecondEnd));
                }
                ended = true;
            }
            Some(StepKind::If) => {
                let other = lines
                    .get(place + 1)
                    .filter(|next| next.step() == Some(StepKind::Else));
                let then = second_ends(line.block(), ended, slips);
                let otherwise =
                    other.map_or(ended, |other| second_ends(other.block(), ended, slips));
                ended = then || otherwise;
                place += usize::from(other.is_some());
            }
            // One answer of the question is taken: each is a way of its own.
            Some(StepKind::Ask) => {
                let answers = line.inner().into_iter().flat_map(Lines::every);
                let before = ended;
                for answer in answers.filter_map(Given::inner) {
                    ended |= ends_on_beside(answer, before, slips);
                }
            }
            // Done only if the time is up: a way of its own beside the steps that follow.
            Some(StepKind::OnTimeout) => {
                ended |= line
                    .inner()
                    .is_some_and(|inner| ends_on_beside(inner, ended, slips));
            }
            _ => {
                ended = line
                    .inner()
                    .map_or(ended, |inner| second_ends(inner, ended, slips))
            }
        }
        place += 1;
    }
    ended
}

/// The second ends in a block that stands beside the steps that follow it. Whether it goes on to them with an end of
/// its own: a `goto` may, while after `win` or `fail` the mission is over and nothing follows.
fn ends_on_beside<'a>(
    steps: Lines<'a>,
    ended: bool,
    slips: &mut Vec<(Given<'a>, RuleSlip)>,
) -> bool {
    second_ends(steps, ended, slips);
    let mut steps = steps.deep().into_iter();
    steps.any(|step| step.step() == Some(StepKind::Goto))
}

/// The `if` right before this place.
fn if_before<'l, 'a>(steps: &'l [Given<'a>], place: usize) -> Option<&'l Given<'a>> {
    let before = steps.get(place.checked_sub(1)?)?;
    (before.step() == Some(StepKind::If)).then_some(before)
}

/// Where the mission is over in a block of steps, whichever way its `if`s go, and by what.
fn end(steps: &[Given]) -> Option<(usize, MissionEnd)> {
    let ends = |step: &Given| end(&step.block().every().collect::<Vec<_>>()).is_some();
    steps.iter().enumerate().find_map(|(place, step)| {
        let by = match step.step()? {
            StepKind::Win | StepKind::Fail => MissionEnd::Step(step.word()),
            StepKind::Else if ends(step) && if_before(steps, place).is_some_and(ends) => {
                MissionEnd::BothWays
            }
            _ => return None,
        };
        Some((place, by))
    })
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
    if rule.has("again") && rule.has("from-now") {
        slips.push(RuleSlip::AgainFromNow);
    }
    let said = said(rule.block());
    if said.with_one_if > 1 {
        slips.push(RuleSlip::SaidAtOnce(said.with_every_if));
    } else if said.with_every_if > 1 {
        slips.push(RuleSlip::SaidUnderIfs(said.with_every_if));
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
#[derive(Default)]
struct Said {
    /// If all conditions side by side can hold together.
    with_every_if: usize,
    /// If only one of the conditions side by side holds.
    with_one_if: usize,
}

impl Said {
    /// Of two blocks of which one is taken.
    fn or(self, other: Said) -> Said {
        Said {
            with_every_if: self.with_every_if.max(other.with_every_if),
            with_one_if: self.with_one_if.max(other.with_one_if),
        }
    }
}

/// Whether a line is said at the moment of these steps.
pub(super) fn is_said_at_once(steps: Lines) -> bool {
    said(steps).with_every_if > 0
}

fn said(steps: Lines) -> Said {
    let mut plain = 0;
    let mut under_ifs = Said::default();
    let mut steps = steps.every().peekable();
    while let Some(step) = steps.next() {
        match step.step() {
            Some(StepKind::Say) => plain += 1,
            Some(StepKind::If) => {
                let other = steps.next_if(|next| next.step() == Some(StepKind::Else));
                let other = other.map_or_else(Said::default, |other| said(other.block()));
                let this = said(step.block()).or(other);
                under_ifs.with_every_if += this.with_every_if;
                under_ifs.with_one_if = under_ifs.with_one_if.max(this.with_one_if);
            }
            _ => {}
        }
    }
    Said {
        with_every_if: plain + under_ifs.with_every_if,
        with_one_if: plain + under_ifs.with_one_if,
    }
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
            RuleSlip::AgainFromNow => f.write_str(
                "from-now= beside again=: a rule that fires again never counts what was before",
            ),
            RuleSlip::Waits(step) => write!(
                f,
                "'{step}' waits, and a rule takes no time: put the steps that take time into do {{ }}"
            ),
            RuleSlip::SaidAtOnce(lines) => write!(
                f,
                "{lines} lines are said at one moment, for a rule takes no time: put them into do {{ }}"
            ),
            RuleSlip::SaidUnderIfs(lines) => write!(
                f,
                "{lines} lines, each under an 'if' of its own, can be said at one moment: write 'else' if only one of them can come, and put them into do {{ }} if not"
            ),
            RuleSlip::NotAgain(step) => {
                write!(f, "a rule that fires again may not hold '{step}'")
            }
            RuleSlip::AfterTheEnd(MissionEnd::Step(end)) => {
                write!(f, "nothing may stand behind '{end}': the mission is over")
            }
            RuleSlip::AfterTheEnd(MissionEnd::BothWays) => f.write_str(
                "nothing may stand behind this 'if' and 'else': both end the mission",
            ),
            RuleSlip::SecondEnd => f.write_str(
                "a second goto, win or fail on one way through this rule: the first may already have been taken (one in an \
                 `if` and one in its `else` are two ways)",
            ),
            RuleSlip::ElseAlone => f.write_str("'else' stands right behind an 'if'"),
            RuleSlip::ReadyPlace => f.write_str(
                "the squad is asked whether it is ready in a do { } of a stage, a chapter or a track, and nowhere else",
            ),
            RuleSlip::ReadyTwice { file, first } => write!(
                f,
                "a mission asks once whether the squad is ready: its time counts from then (first at {file}:{first})"
            ),
            RuleSlip::CheckpointPlace => f.write_str(
                "a checkpoint is the first step of the first 'on entered' of a stage or a chapter, which has no 'if', \
                 and stands nowhere else",
            ),
            RuleSlip::EntersItself => {
                f.write_str("the stage goes to itself as it begins: it would begin without end")
            }
        }
    }
}
