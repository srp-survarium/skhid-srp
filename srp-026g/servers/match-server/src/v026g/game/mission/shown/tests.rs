use mission::shared::Prop;
use mission::things::Target;
use mission::words::PropKind;
use mission::{Drawn, Mission, Name, Text};
use mission_rule::{Command, Place, SceneryRow, State};

use super::ShownTargets;
use crate::v026g::missions::tables_of;

fn name(word: &str) -> Name {
    Name::new(word).expect("a name")
}

/// The kept mission with a set that fire hurts, shown with a model.
fn mission() -> Drawn {
    let mut mission: Mission = mission::kept_mission();
    mission.shared.props.insert(name("set"), Prop { kind: PropKind::Target, model: "radio".to_owned(), lies: None });
    let at = mission.map.points.keys().next().expect("a point").clone();
    let target = Target {
        at,
        title: Text::read("The set").expect("a line"),
        lives: 1,
        by_work: false,
        fire_life: Some(200),
        model: Some(name("set")),
        mend: None,
        work: None,
        of: None,
        task: None,
    };
    mission.targets = [(name("radio"), target)].into_iter().collect();
    let level = mission.head.difficulties.first().expect("a level").clone();
    mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
}

fn row() -> SceneryRow {
    SceneryRow::new(0).expect("a row")
}

#[test]
fn what_a_thing_has_taken_is_heard_once_and_an_older_runs_world_tells_nothing() {
    let mission = mission();
    let tables = tables_of(&mission).expect("tables");
    let mut shown = ShownTargets::of(&mission);
    let mut rule = State::EMPTY;
    rule.add_hit(&tables, row(), Place::new(0), 30);
    rule.add_hit(&tables, row(), None, 12);
    shown.seen(&rule);
    assert_eq!(shown.take(), [(name("radio"), 42)]);
    shown.seen(&rule);
    assert_eq!(shown.take(), [], "nothing more has reached it");
    rule.add_hit(&tables, row(), Place::new(0), 8);
    shown.seen(&rule);
    assert_eq!(shown.take(), [(name("radio"), 8)]);
    // A game that has computed those hits anew shows less for a moment, and then as much again.
    shown.seen(&State::EMPTY);
    shown.seen(&rule);
    assert_eq!(shown.take(), []);
    let mut anew = State::EMPTY;
    for value in (Command::Restart { nth: 1, from: mission_rule::PointRow::new(0).expect("a row") }).values() {
        anew.step(&tables, 0, Place::new(0).expect("a place"), value);
    }
    anew.add_hit(&tables, row(), None, 5);
    shown.seen(&anew);
    shown.seen(&rule);
    assert_eq!(shown.take(), [(name("radio"), 5)]);
}

#[test]
fn a_destroyed_thing_is_turned_once() {
    let mut shown = ShownTargets::of(&mission());
    assert_eq!(shown.turns(|_| false), []);
    assert_eq!(shown.turns(|_| true), [Command::Turn { row: row(), turned: true }]);
    assert_eq!(shown.turns(|_| true), []);
}
