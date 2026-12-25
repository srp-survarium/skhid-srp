//! Rules, clocks and talks of a mission as they meet each other.

use std::fmt;

use mission::Name;

use super::draws::Draws;
use super::rule::is_said_at_once;
use super::{Breach, Men};
use crate::condition::{Settled, Written};
use crate::files::{File, FileFault, Layer, Part, Sources};
use crate::forms::{EventKind, StepKind};
use crate::kdl::{Node, Value};
use crate::read::Given;

/// What cannot come, or comes twice, because of something else in the mission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clash {
    /// The same rule stands at this place.
    WrittenTwice { first: String },
    /// This rule and the one at this place come on one event, and both leave the stage.
    BothLeave { other: String },
    /// This rule and the one at this place come on one event, and both say a line at once.
    BothSpeak { other: String },
    /// This rule and the one at this place are on one use, and each has other words for the players.
    OtherWords { other: String },
    /// The rule comes once, and one at this place starts its clock again and again.
    ClockStartsAgain { clock: Name, start: String },
    /// The rule opens the talk once, and a talk can be left.
    OpensOnce { talk: Name },
    /// No list ever shows the question: what its condition reads is never asked before it.
    NeverShown { question: Name, waits_for: Name },
    /// Asking takes the job out of the list and nothing brings it back.
    ShutByAsking { job: Name, question: Name },
}

#[derive(Clone, Copy)]
struct Rule<'a> {
    file: &'a File,
    line: Given<'a>,
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let rules = rules(sources);
    let draws = Draws(&sources.head().variants);
    let mut faults = Vec::new();
    for (place, rule) in rules.iter().enumerate() {
        let before = &rules[..place];
        let clashes = [
            before
                .iter()
                .find_map(|other| rule.with(other, sources, draws)),
            rule.clock_starts_again(&rules),
            rule.opens_once(),
        ];
        let clashes = clashes.into_iter().flatten();
        let line = rule.line.node.line;
        faults.extend(clashes.map(|clash| rule.file.fault(line, Breach::Clash(clash))));
    }
    faults.extend(lists(sources));
    faults
}

fn rules(sources: &Sources) -> Vec<Rule<'_>> {
    let files = sources.own_files();
    let rules = files.flat_map(|file| {
        let lines = file.checked.lines().deep().into_iter();
        let rules = lines.filter(|line| line.word() == "on");
        rules.map(move |line| Rule { file, line })
    });
    rules.collect()
}

fn words<'a>(named: &[&'a (String, Value)]) -> Vec<&'a str> {
    let words = named.iter().filter_map(|(_, value)| match value {
        Value::Word(word) => Some(word.as_str()),
        _ => None,
    });
    words.collect()
}

impl Rule<'_> {
    fn place(&self) -> String {
        format!("{}:{}", self.file.path, self.line.node.line)
    }

    /// What is wrong between this rule and an `other` one that stands before it.
    fn with(&self, other: &Rule, sources: &Sources, draws: Draws) -> Option<Clash> {
        if self.file.path == other.file.path && same(self.line.node, other.line.node) {
            return Some(Clash::WrittenTwice {
                first: other.place(),
            });
        }
        let clash = if self.comes_with(other, draws) && self.leaves() && other.leaves() {
            Clash::BothLeave {
                other: other.place(),
            }
        } else if self.comes_with(other, draws) && self.speaks() && other.speaks() {
            Clash::BothSpeak {
                other: other.place(),
            }
        } else if self.offers_with(other, draws) && self.offer() != other.offer() {
            Clash::OtherWords {
                other: other.place(),
            }
        } else {
            return None;
        };
        let meet = self.is_live_with(other) && !self.shuts_out(other, sources);
        meet.then_some(clash)
    }

    /// Whether players use one thing for both, however long they have to hold the key for the one and the other.
    fn offers_with(&self, other: &Rule, draws: Draws) -> bool {
        let spot = |rule: &Rule| {
            let event = rule.line.event();
            let is_use = EventKind::of(event.word()) == Some(EventKind::Use);
            is_use.then(|| event.one::<Name>("use"))
        };
        let spots = spot(self).zip(spot(other));
        spots.is_some_and(|(own, others)| draws.can_be_same(&[own.as_str()], &[others.as_str()]))
    }

    /// What players read where they use it.
    fn offer(&self) -> [Option<&Value>; 2] {
        ["prompt", "needs"].map(|key| {
            let mut named = self.line.node.named.iter();
            let said = named.find(|(own, _)| own == key);
            said.map(|(_, value)| value)
        })
    }

    /// Whether both belong to one stage, by itself or through its chapter.
    fn is_live_with(&self, other: &Rule) -> bool {
        let of_a_stage = |rule: &Rule| {
            let layer = &rule.file.layer;
            matches!(layer, Layer::Mission(Part::Stage { .. } | Part::Chapter(_)))
        };
        self.file.path == other.file.path
            || of_a_stage(self)
                && of_a_stage(other)
                && self.file.layer.lasts_beside(&other.file.layer)
    }

    /// Whether one event can call both, by one name or by two that stand for one thing.
    fn comes_with(&self, other: &Rule, draws: Draws) -> bool {
        let ((event, own), (others_event, others)) = (self.event(), other.event());
        let alike =
            |((key, value), (others_key, others)): (&&(String, Value), &&(String, Value))| {
                let names = matches!((value, others), (Value::Word(_), Value::Word(_)));
                key == others_key && (value == others || names)
            };
        event == others_event
            && own.len() == others.len()
            && own.iter().zip(&others).all(alike)
            && draws.can_be_same(&words(&own), &words(&others))
    }

    /// The event with everything that parts it from another one: not what players read there, nor what they have
    /// to find before.
    fn event(&self) -> (&'static str, Vec<&(String, Value)>) {
        let named = self.line.node.named.iter();
        let parts = |key: &str| !self.line.is_own(key) && !matches!(key, "prompt" | "needs");
        let mut named: Vec<_> = named.filter(|(key, _)| parts(key)).collect();
        named.sort_by_key(|(key, _)| key);
        (self.line.event().word(), named)
    }

    fn comes_once_on(&self, event: EventKind) -> bool {
        EventKind::of(self.line.event().word()) == Some(event) && !self.line.has("again")
    }

    fn holds(&self, step: StepKind) -> bool {
        let steps = self.line.block().deep();
        steps.iter().any(|line| line.step() == Some(step))
    }

    fn leaves(&self) -> bool {
        let mut ends = [StepKind::Goto, StepKind::Win, StepKind::Fail].into_iter();
        ends.any(|step| self.holds(step))
    }

    fn speaks(&self) -> bool {
        is_said_at_once(self.line.block())
    }

    /// Whether the conditions of the two can never hold together.
    fn shuts_out(&self, other: &Rule, sources: &Sources) -> bool {
        let conditions = [self, other].map(|rule| rule.line.at_most_one::<Written>("if"));
        let [Some(own), Some(others)] = conditions else {
            return false;
        };
        never(Written::All(vec![own, others]), sources, self.file)
    }

    fn clock_starts_again(&self, rules: &[Rule]) -> Option<Clash> {
        if !self.comes_once_on(EventKind::Timer) {
            return None;
        }
        let clock: Name = self.line.event().one("timer");
        let starts = |rule: &&Rule| {
            let steps = rule.line.block().deep().into_iter();
            let mut timers = steps.filter(|line| line.step() == Some(StepKind::Timer));
            rule.line.has("again")
                && rule.file.layer.lasts_beside(&self.file.layer)
                && timers.any(|line| line.one::<Name>("id") == clock)
        };
        let start = rules.iter().find(starts)?.place();
        Some(Clash::ClockStartsAgain { clock, start })
    }

    fn opens_once(&self) -> Option<Clash> {
        if !self.comes_once_on(EventKind::Use) {
            return None;
        }
        let mut steps = self.line.block().deep().into_iter();
        let talk = steps.find(|line| line.step() == Some(StepKind::Talk))?;
        Some(Clash::OpensOnce {
            talk: talk.one("t"),
        })
    }
}

/// Whether two nodes say the same, wherever they stand.
fn same(one: &Node, other: &Node) -> bool {
    let blocks = match (&one.block, &other.block) {
        (Some(one), Some(other)) => {
            one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same(one, other))
        }
        (one, other) => one.is_none() && other.is_none(),
    };
    blocks && one.word == other.word && one.values == other.values && one.named == other.named
}

fn never(written: Written, sources: &Sources, file: &File) -> bool {
    let (seen, head) = (sources.seen_from(file), sources.head());
    let settled = Settled::of("", &written, seen, head, &Men::default());
    settled.is_some_and(|settled| settled.never())
}

/// A topic or a job of a talk, with the line it stands on.
struct Listed<'a> {
    file: &'a File,
    line: Given<'a>,
    name: Name,
    open: Option<Written>,
}

/// What no list of a talk ever shows, and jobs that asking takes out of it again: either way the players have no way
/// on.
fn lists(sources: &Sources) -> Vec<FileFault> {
    let files = sources.own_files();
    let listed = files.flat_map(|file| {
        let lines = file.checked.lines().deep().into_iter();
        let listed = lines.filter(|line| matches!(line.word(), "topic" | "job"));
        listed.map(move |line| Listed {
            file,
            line,
            name: line.one("id"),
            open: line.at_most_one("if"),
        })
    });
    let listed: Vec<Listed> = listed.collect();
    let shown = shown(&listed, sources);
    // Only a topic is asked: a job is taken on, and `asked` never counts it.
    let askable: Vec<&Name> = listed
        .iter()
        .zip(&shown)
        .filter(|(one, is_shown)| **is_shown && one.line.word() == "topic")
        .map(|(one, _)| &one.name)
        .collect();
    let faults = listed.iter().zip(&shown).filter_map(|(one, is_shown)| {
        let clash = if !is_shown {
            one.never_shown(&listed, &askable, sources)
        } else {
            one.shut_by_asking(&askable, sources)
        };
        clash.map(|clash| one.file.fault(one.line.node.line, Breach::Clash(clash)))
    });
    faults.collect()
}

/// Which of them some list shows: those whose condition can hold while nothing is asked but what was shown before.
fn shown(listed: &[Listed], sources: &Sources) -> Vec<bool> {
    let mut shown = vec![false; listed.len()];
    loop {
        let asked: Vec<&Name> = listed
            .iter()
            .zip(&shown)
            .filter(|(one, is_shown)| **is_shown && one.line.word() == "topic")
            .map(|(one, _)| &one.name)
            .collect();
        let more = listed.iter().enumerate().find(|(place, one)| {
            !shown[*place] && one.can_hold(one.waits_for(listed, &asked), 0, sources)
        });
        let Some((place, _)) = more else {
            return shown;
        };
        shown[place] = true;
    }
}

impl<'a> Listed<'a> {
    fn reads(&self, question: &Name) -> bool {
        let asked = format!("asked({question})");
        let readings = self.open.iter().flat_map(Written::readings);
        readings.into_iter().any(|one| one.to_string() == asked)
    }

    /// The questions its condition reads that are not among the `asked` ones.
    fn waits_for<'b>(&self, listed: &'b [Listed], asked: &[&Name]) -> Vec<&'b Name> {
        let names = listed.iter().map(|one| &one.name);
        names
            .filter(|name| self.reads(name) && !asked.contains(name))
            .collect()
    }

    /// Whether its condition can hold with each of these questions asked so often.
    fn can_hold(&self, questions: Vec<&Name>, times: u32, sources: &Sources) -> bool {
        let Some(open) = self.line.at_most_one::<Written>("if") else {
            return true;
        };
        let told = questions
            .iter()
            .map(|name| Written::checked(&format!("asked({name}) == {times}")));
        !never(Written::All([open].into_iter().chain(told).collect()), sources, self.file)
    }

    /// Why no list ever shows it. A condition that can never hold at all is told where conditions are.
    fn never_shown(&self, listed: &[Listed], askable: &[&Name], sources: &Sources) -> Option<Clash> {
        if !self.can_hold(Vec::new(), 0, sources) {
            return None;
        }
        let waits_for = *self.waits_for(listed, askable).first()?;
        Some(Clash::NeverShown {
            question: self.name.clone(),
            waits_for: waits_for.clone(),
        })
    }

    /// A job is the way on of its talk: asking may bring it into the list and never takes it out for good.
    fn shut_by_asking(&self, askable: &[&Name], sources: &Sources) -> Option<Clash> {
        if self.line.word() != "job" {
            return None;
        }
        let read: Vec<&Name> = askable.iter().copied().filter(|name| self.reads(name)).collect();
        let question = (*read.first()?).clone();
        let shut = !self.can_hold(read, 1, sources);
        shut.then(|| Clash::ShutByAsking {
            job: self.name.clone(),
            question,
        })
    }
}

impl fmt::Display for Clash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Clash::WrittenTwice { first } => write!(f, "this rule stands twice (first at {first})"),
            Clash::BothLeave { other } => write!(
                f,
                "this rule and the one at {other} come on one event, and both leave the stage: the last one wins. A fork is one rule with 'if' and 'else'"
            ),
            Clash::BothSpeak { other } => write!(
                f,
                "this rule and the one at {other} come on one event, and both say a line at once: players read the last one alone. Say both in one do {{ }}, or part the two with if="
            ),
            Clash::OtherWords { other } => write!(
                f,
                "this rule and the one at {other} are on one use and have other words for it, and players read one line there: say the same in both, or part the two with if="
            ),
            Clash::ClockStartsAgain { clock, start } => write!(
                f,
                "the clock '{clock}' is started again and again at {start}, and this rule comes once: say again=0"
            ),
            Clash::OpensOnce { talk } => write!(
                f,
                "this rule opens the talk '{talk}' once, and a talk can be left: after that nothing opens it. Say again=0"
            ),
            Clash::NeverShown { question, waits_for } => write!(
                f,
                "'{question}' is never in the list: its if= waits for '{waits_for}', which nobody can ask before it"
            ),
            Clash::ShutByAsking { job, question } => write!(
                f,
                "once '{question}' is asked the job '{job}' is out of the list for good, and the talk has no way on: a job's if= waits for questions, it does not end with them"
            ),
        }
    }
}
