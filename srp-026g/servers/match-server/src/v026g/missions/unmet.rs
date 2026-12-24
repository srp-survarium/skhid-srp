//! What a mission asks of its match that this server has nobody for yet. Such a mission is refused as the server starts, by the
//! line that asks: its story would wait for ever for something that never comes, or go on by an answer that nobody gave.

#![forbid(unsafe_code)]

use std::fmt;

use mission::condition::{Condition, Quantity, Reading};
use mission::story::{Deed, Event, Happening, Rule, Step};
use mission::{Mission, Name};

/// Something that a rule of a mission asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmet {
    stage: Name,
    /// Where the rule begins in the file of its stage.
    line: u32,
    /// The language's word for it.
    word: &'static str,
}

/// The first thing that nobody here answers or does.
pub(super) fn first_unmet(mission: &Mission) -> Option<Unmet> {
    mission.stages.iter().find_map(|(name, stage)| {
        stage.rules.iter().find_map(|rule| {
            let word = in_rule(rule)?;
            Some(Unmet {
                stage: name.clone(),
                line: rule.line,
                word,
            })
        })
    })
}

fn in_rule(rule: &Rule) -> Option<&'static str> {
    let on = match &rule.on {
        Event::When(condition) => in_condition(condition),
        Event::Happening(happening) => in_happening(happening),
        Event::Entered | Event::Timer(_) | Event::NoProgress(_) => None,
    };
    on.or_else(|| rule.only_if.as_ref().and_then(in_condition))
        .or_else(|| rule.steps.iter().find_map(in_step))
}

fn in_happening(happening: &Happening) -> Option<&'static str> {
    match happening {
        Happening::Enter(_) | Happening::Use { .. } => None,
        Happening::Seen(_) => Some("seen"),
        Happening::Done(_) => Some("done"),
    }
}

fn in_condition(condition: &Condition) -> Option<&'static str> {
    match condition {
        Condition::All(parts) | Condition::Any(parts) => parts.iter().find_map(in_condition),
        Condition::Not(part) => in_condition(part),
        Condition::Numbers { left, is: _, right } => [left, right].into_iter().find_map(in_quantity),
        Condition::Alert { .. } => Some("alert"),
        Condition::Alarm { .. } => Some("was-alarmed"),
        Condition::Answered { .. } => Some("answer"),
        Condition::Relation { .. } | Condition::Drawn { .. } | Condition::Difficulty(_) => None,
    }
}

fn in_quantity(quantity: &Quantity) -> Option<&'static str> {
    let Quantity::Reading(reading) = quantity else {
        return None;
    };
    match reading {
        Reading::Alive(_)
        | Reading::Killed(_)
        | Reading::Left(_)
        | Reading::Humans
        | Reading::HumansIn(_)
        | Reading::FoesIn(_)
        | Reading::Health(_)
        | Reading::Near(..) => None,
        Reading::HumansStanding => Some("humans-standing"),
        Reading::HumansDown => Some("humans-down"),
        Reading::Carried(_) => Some("carried"),
        Reading::Waiting(_) => Some("waiting"),
        Reading::HeldBy { .. } => Some("held-by"),
        Reading::Delivered(_) => Some("delivered"),
        Reading::Found(_) => Some("found"),
        Reading::Armed(_) => Some("armed"),
        Reading::Open(_) => Some("open"),
        Reading::Asked(_) => Some("asked"),
        Reading::Radio(_) => Some("radio"),
        Reading::Lives(_) => Some("lives"),
        Reading::Thrown(_) => Some("thrown"),
    }
}

fn in_step(step: &Step) -> Option<&'static str> {
    let Step::Deed(deed) = step else {
        return None;
    };
    match deed {
        Deed::Hint(_) | Deed::Say { .. } | Deed::Bring { .. } => None,
        Deed::Talk(_) => Some("talk"),
        Deed::Order { .. } => Some("order"),
        Deed::Release(_) => Some("release"),
    }
}

impl fmt::Display for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Unmet { stage, line, word } = self;
        write!(f, "its stage '{stage}' asks for `{word}` at line {line}, and this server has nobody for it yet")
    }
}

#[cfg(test)]
mod tests {
    use super::super::meadow::{self, Bell};
    use super::*;

    /// What is said of a mission whose one stage has this rule before those that ring the bell and win.
    fn told(rule: &str) -> Option<String> {
        let ring = format!(
            "
    {rule}
    on use=tree prompt=\"Ring\" {{
        add rung 1
        hint \"Once more.\"
    }}
    on enter=bank if=\"rung == 2\" {{
        win
    }}"
        );
        let mission = Bell {
            head: "fact rung 0 min=0 max=9",
            stages: &[("ring", &ring)],
            ..Bell::default()
        };
        first_unmet(&mission.compiled()).map(|unmet| unmet.to_string())
    }

    #[test]
    fn what_the_match_has_somebody_for_is_taken() {
        assert_eq!(told(""), None);
        let counts = "on enter=orchard if=\"alive(villagers) > 0\" {\n        add rung 1\n    }";
        assert_eq!(told(counts), None);
    }

    #[test]
    fn what_nobody_answers_is_told_by_its_word_and_line() {
        for (on, word) in [
            ("seen=villagers", "seen"),
            ("enter=orchard if=\"alert(villagers) == calm\"", "alert"),
        ] {
            let why = format!(
                "its stage 'ring' asks for `{word}` at line 3, and this server has nobody for it yet"
            );
            assert_eq!(told(&format!("on {on} {{\n        add rung 1\n    }}")), Some(why));
        }
    }

    #[test]
    fn a_talk_that_nobody_leads_is_told() {
        let play = meadow::whole();
        let unmet = first_unmet(play.run.mission()).expect("it has a talk");
        assert_eq!((unmet.stage.as_str(), unmet.word), ("ask", "talk"));
    }
}
