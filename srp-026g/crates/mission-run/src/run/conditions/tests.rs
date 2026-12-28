use crate::doors::DoorNow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use mission::condition::{Comparison, Condition, Level, Quantity, Reading};
use mission::story::Happening;
use mission::words::{Alarm, Alert, Relation};
use mission::{Drawn, Name};

use super::super::super::meadow::{Bell, drawn, name};
use super::super::departure::Departure;
use super::super::{State, Task};
use super::{Asked, WaveMen, World};

/// A match with a wary camp, a calm mill and one player, who is on the bank.
struct Match;

impl World for Match {
    fn number(&self, reading: &Reading) -> f64 {
        match reading {
            Reading::HumansIn(area) if *area == name("bank") => 1.0,
            _ => 0.0,
        }
    }

    fn door(&self, _: &Name) -> DoorNow {
        DoorNow::default()
    }

    fn alert(&self, group: &Name) -> Alert {
        if *group == name("camp") {
            Alert::Wary
        } else {
            Alert::Calm
        }
    }

    fn alarm(&self, group: &Name) -> Alarm {
        if *group == name("camp") {
            Alarm::Fighting
        } else {
            Alarm::Calm
        }
    }

    fn relation(&self, _: &[Name; 2]) -> Relation {
        Relation::Neutral
    }

    fn holder(&self, _: &Name) -> Option<usize> {
        None
    }

    fn is_so(&self, _: &Happening) -> bool {
        false
    }

    fn wave(&self, _: u16) -> WaveMen {
        WaveMen::default()
    }
}

/// With three rings of the bell and one of two tasks done.
fn state() -> State {
    let tasks = [("ring_it", Task::Done), ("rest", Task::Open)];
    State {
        marks: Vec::new(),
        revealed: BTreeMap::new(),
        time: Duration::ZERO,
        departure: Departure::NotAsked,
        stage: name("ring"),
        tracks: Vec::new(),
        facts: BTreeMap::from([(name("rung"), 3)]),
        tasks: BTreeMap::from(tasks.map(|(task, is)| (name(task), is))),
        why_failed: BTreeMap::new(),
        lives: BTreeMap::new(),
        hurt: BTreeMap::new(),
        found: BTreeSet::new(),
        thrown: BTreeSet::new(),
        pulled: BTreeMap::new(),
        treats: BTreeMap::new(),
        relations: Default::default(),
        unlocked: BTreeSet::new(),
        end: None,
        cut_radios: BTreeSet::new(),
        effects_on: BTreeSet::new(),
        night_vision: Default::default(),
        goggled: Default::default(),
        pushed_up: Default::default(),
        wearing: Default::default(),
        encounters: BTreeMap::new(),
        shaken: BTreeMap::new(),
        called: BTreeSet::new(),
        sprung: BTreeSet::new(),
        spent: BTreeSet::new(),
        clocks: BTreeMap::new(),
        moved: Duration::ZERO,
        fired: BTreeMap::new(),
        held: BTreeSet::new(),
        asked: BTreeSet::new(),
        talked: BTreeSet::new(),
        answers: BTreeMap::from([(name("which_way"), name("left"))]),
        restarts_used: 0,
        pardon: Default::default(),
        fight_over: false,
        pressures: Default::default(),
        waiting: Vec::new(),
        goes_on: None,
        remarked: BTreeMap::new(),
        remarks_held: BTreeSet::new(),
        counted: BTreeMap::new(),
        sequences: Vec::new(),
        begun: BTreeSet::new(),
        over: BTreeSet::new(),
        parts: BTreeMap::new(),
    }
}

/// The option `left` of its variant is drawn.
fn mission() -> Arc<Drawn> {
    let head = "variant way {
        option left {
        }
        option right {
        }
    }";
    let ring = "
    on enter=bank if=\"variant(way) == left\" {
        win
    }";
    let bell = Bell {
        head,
        stages: &[("ring", ring)],
        ..Bell::default()
    };
    drawn(bell.compiled())
}

fn holds(condition: &Condition) -> bool {
    let asked = Asked {
        mission: &mission(),
        state: &state(),
        world: &Match,
    };
    asked.holds(condition)
}

fn numbers(left: Quantity, is: Comparison, right: f64) -> Condition {
    let right = Quantity::Number(right);
    Condition::Numbers { left, is, right }
}

#[test]
fn a_fact_is_held_against_a_number() {
    let rung = |is, number| holds(&numbers(Quantity::Fact(name("rung")), is, number));
    assert!(rung(Comparison::Equal, 3.0) && rung(Comparison::Less, 4.0));
    assert!(!rung(Comparison::More, 3.0));
}

#[test]
fn a_question_whether_something_is_so_gives_one_or_none() {
    for (quantity, number) in [
        (Quantity::Done(name("ring_it")), 1.0),
        (Quantity::Done(name("rest")), 0.0),
        (Quantity::Failed(name("ring_it")), 0.0),
        (Quantity::RestartsUsed, 0.0),
        (Quantity::Reading(Reading::HumansIn(name("bank"))), 1.0),
    ] {
        let told = format!("{quantity:?}");
        assert!(
            holds(&numbers(quantity, Comparison::Equal, number)),
            "{told}"
        );
    }
}

#[test]
fn a_level_is_held_against_a_word_or_another_group() {
    let alert = |is, level| {
        let group = name("camp");
        holds(&Condition::Alert { group, is, level })
    };
    assert!(alert(Comparison::Equal, Level::Is(Alert::Wary)));
    assert!(alert(Comparison::Less, Level::Is(Alert::Suspicious)));
    assert!(alert(Comparison::More, Level::Of(name("mill"))));
    let alarm = |is, level| {
        let group = name("mill");
        holds(&Condition::Alarm { group, is, level })
    };
    assert!(alarm(Comparison::Equal, Level::Is(Alarm::Calm)));
    assert!(alarm(Comparison::Less, Level::Of(name("camp"))));
}

#[test]
fn a_word_is_held_against_what_was_drawn_answered_or_chosen() {
    let relation = |is| {
        let sides = [name("camp"), name("mill")];
        Condition::Relation { sides, is }
    };
    let drawn = |option| Condition::Drawn {
        variant: name("way"),
        option: name(option),
    };
    let answered = |question, answer: Option<&str>| Condition::Answered {
        question: name(question),
        answer: answer.map(name),
    };
    for (condition, is_so) in [
        (relation(Relation::Neutral), true),
        (relation(Relation::Hostile), false),
        (drawn("left"), true),
        (drawn("right"), false),
        (answered("which_way", Some("left")), true),
        (answered("which_way", None), false),
        (answered("what_for", None), true),
        (Condition::Difficulty(name("normal")), true),
        (Condition::Difficulty(name("hard")), false),
    ] {
        assert_eq!(holds(&condition), is_so, "{condition:?}");
    }
}

#[test]
fn conditions_are_joined() {
    let yes = || Condition::Difficulty(name("normal"));
    let no = || Condition::Difficulty(name("hard"));
    for (condition, is_so) in [
        (Condition::All(vec![yes(), yes()]), true),
        (Condition::All(vec![yes(), no()]), false),
        (Condition::Any(vec![no(), yes()]), true),
        (Condition::Any(vec![no(), no()]), false),
        (Condition::Not(Box::new(no())), true),
        (Condition::Not(Box::new(yes())), false),
    ] {
        assert_eq!(holds(&condition), is_so, "{condition:?}");
    }
}
