use std::sync::Arc;

use mission::bodies::Wardrobe;
use mission::shared::Prop;
use mission::things::Target;
use mission::words::PropKind;
use mission::{Drawn, Mission, Name, Text};
use mission_rule::{Command, Place, SceneryRow, State, Tables};

use super::ShownTargets;
use crate::v026g::missions::{Unfit, tables_of};

fn name(word: &str) -> Name {
    Name::new(word).expect("a name")
}

/// The kept mission with a set that fire hurts, shown with a model; the set is nobody's.
fn mission() -> Drawn {
    with_a_set(false)
}

fn with_a_set(is_the_squads: bool) -> Drawn {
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
        of: is_the_squads.then(|| mission.cast.players.clone()),
        task: None,
        under_attack: None,
    };
    mission.targets = [(name("radio"), target)].into_iter().collect();
    // The radio alone is shown: it has the first row.
    mission.carried.clear();
    let level = mission.head.difficulties.first().expect("a level").clone();
    mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
}

/// The tables of a match that plays this mission.
fn tables(mission: &Drawn) -> Result<Tables, Unfit> {
    let wardrobe = Wardrobe::deal(&mission.cast, 19).expect("a body for everybody");
    tables_of(mission, &wardrobe)
}

/// The targets of this mission as its match shows them.
fn targets_of(mission: &Drawn) -> ShownTargets {
    ShownTargets::of(mission, tables(mission).ok().map(Arc::new))
}

fn row() -> SceneryRow {
    SceneryRow::new(0).expect("a row")
}

#[test]
fn what_a_thing_has_taken_is_heard_once_and_an_older_runs_world_tells_nothing() {
    let mission = mission();
    let tables = tables(&mission).expect("tables");
    let mut shown = targets_of(&mission);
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
fn only_the_squads_own_things_are_shown_as_theirs() {
    let tables = tables(&mission()).expect("tables");
    let mut rule = State::EMPTY;
    rule.add_hit(&tables, row(), Place::new(0), 30);
    let theirs = targets_of(&mission());
    assert_eq!(theirs.squad_things(&rule).count(), 0, "a thing that is nobody's");
    let shown = targets_of(&with_a_set(true));
    let seen: Vec<_> = shown.squad_things(&rule).map(|thing| (thing.name.clone(), thing.life, thing.points)).collect();
    assert_eq!(seen, [(name("radio"), 200, [30, 0, 0, 0])]);
}

#[test]
fn a_destroyed_thing_is_turned_once() {
    let mut shown = targets_of(&mission());
    assert_eq!(shown.turns(|_| false), []);
    assert_eq!(shown.turns(|_| true), [Command::Turn { row: row(), turned: true }]);
    assert_eq!(shown.turns(|_| true), []);
}

#[test]
fn a_thing_that_has_an_owner_is_spared_by_its_side_while_it_stands() {
    let shown = targets_of(&with_a_set(true));
    let spared = shown.spared(|_| false);
    let sizes: Vec<(f32, f32)> = spared.iter().map(|thing| (thing.radius_m, thing.height_m)).collect();
    assert_eq!(sizes, [(0.3, 0.75)]);
    assert_eq!(shown.spared(|_| true), []);
    assert_eq!(targets_of(&mission()).spared(|_| false), []);
}

#[test]
fn the_bots_hear_of_the_players_hits_once_and_of_nobody_elses() {
    let mission = mission();
    let tables = tables(&mission).expect("tables");
    let mut shown = targets_of(&mission);
    let mut rule = State::EMPTY;
    rule.add_hit(&tables, row(), None, 12);
    shown.seen(&rule);
    assert_eq!(shown.take_struck(500), []);
    rule.add_hit(&tables, row(), Place::new(0), 30);
    shown.seen(&rule);
    shown.seen(&rule);
    let heard: Vec<u32> = shown.take_struck(900).iter().map(|strike| strike.time).collect();
    assert_eq!(heard, [900]);
}
