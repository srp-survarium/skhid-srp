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
    /// The question is dark until it has been asked.
    AsksItself { question: Name },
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
    for file in sources.own_files() {
        for line in file.checked.lines().deep() {
            let clash = asks_itself(sources, file, line);
            faults.extend(clash.map(|clash| file.fault(line.node.line, Breach::Clash(clash))));
        }
    }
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

/// A question that is open only once it was asked itself.
fn asks_itself(sources: &Sources, file: &File, line: Given) -> Option<Clash> {
    if !matches!(line.word(), "topic" | "job") {
        return None;
    }
    let question: Name = line.one("id");
    let open: Written = line.at_most_one("if")?;
    let unasked = Written::checked(&format!("asked({question}) == 0"));
    let asks = open
        .readings()
        .iter()
        .any(|asked| asked.to_string() == format!("asked({question})"));
    let closed = asks && never(Written::All(vec![open, unasked]), sources, file);
    closed.then_some(Clash::AsksItself { question })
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
            Clash::AsksItself { question } => write!(
                f,
                "the question '{question}' is open only once it was asked itself: it stays closed for ever"
            ),
        }
    }
}
