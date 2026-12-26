use std::collections::BTreeMap;
use std::time::Duration;

use mission::map::Position;
use mission::script::Bark;
use mission::things::Target;
use mission::words::Text;

use super::super::super::meadow::{Bell, Play, name, with_a_foe};
use super::super::enemy::Does;
use super::super::line::Deed;
use super::super::standing::{Calls, Shown, breaking};
use super::{Moment, Nobody, moment};

/// A mission with a foe and a thing to guard that its author has words for.
fn guarded() -> Play {
    let bell = Bell {
        stages: &[("waits", "\n    on enter=bank {\n        win\n    }")],
        ..Bell::default()
    };
    let mut mission = with_a_foe(bell.compiled());
    let at = mission.map.points.keys().next().expect("a point").clone();
    let set = Target {
        at,
        title: Text::read("The set").expect("a line"),
        lives: 1,
        by_work: false,
        fire_life: Some(200),
        model: None,
        mend: None,
        work: None,
        of: None,
        task: None,
        under_attack: Some(Text::read("is breaking the set!").expect("a line")),
    };
    mission.targets = [(name("set"), set)].into_iter().collect();
    Play::begin(mission)
}

#[test]
fn a_man_who_breaks_a_guarded_thing_stands_on_the_line_until_he_stops() {
    let play = guarded();
    let offered = BTreeMap::new();
    let work = [(name("set"), Duration::from_secs(10))];
    let workers = [(name("set"), 0)];
    let at_it = Moment { at_work: &work, workers: &workers, ..moment(&play, &Nobody, &offered) };
    let mut shown = Shown::nothing(Deed::Breaking);
    let line = breaking(3, None, &mut shown, at_it).expect("told as he begins");
    assert!(line.starts_with("E breaking ") && line.ends_with("|is breaking the set!"), "{line}");
    assert_eq!(breaking(3, None, &mut shown, at_it), None, "it stands, and is not told again");
    let after = moment(&play, &Nobody, &offered);
    assert_eq!(breaking(3, None, &mut shown, after), Some("E breaking -|".to_owned()));
}

#[test]
fn a_call_stands_for_those_who_were_told_of_it_while_it_goes_on() {
    let play = guarded();
    let offered = BTreeMap::new();
    let at = Position { x: 1.0, y: 0.0, z: 2.0 };
    let does = Does { man: 0, what: Bark::CallsHelp, at, caused_by: None, within: None };
    let calling = [0];
    let goes_on = Moment { calling: &calling, ..moment(&play, &Nobody, &offered) };
    let mut calls = Calls::default();
    calls.begin(&does, [3].into_iter());
    let mut told = Shown::nothing(Deed::Calling);
    let line = calls.line(3, None, &mut told, goes_on).expect("he was told");
    assert!(line.starts_with("E calling 100,0,200 -|"), "{line}");
    assert_eq!(calls.line(4, None, &mut Shown::nothing(Deed::Calling), goes_on), None, "he was not");
    let over = moment(&play, &Nobody, &offered);
    calls.ends(over);
    assert_eq!(calls.line(3, None, &mut told, over), Some("E calling -|".to_owned()));
}
