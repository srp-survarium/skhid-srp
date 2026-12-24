use super::super::super::meadow::{Bell, name};
use mission::Spot;

use super::*;

fn found(bell: &Bell) -> Report {
    search(&bell.compiled())
}

fn shut(report: &Report) -> Option<&Shut> {
    let [way] = &report.ways[..] else { panic!("{report:?}") };
    assert!(!way.cut_short);
    way.shut.as_ref()
}

const WIN_AT_THE_BRIDGE: &str = "\n    on enter=bank {\n        win\n    }";

#[test]
fn a_mission_that_the_world_can_finish_is_not_shut() {
    let report = found(&Bell { stages: &[("crossing", WIN_AT_THE_BRIDGE)], ..Bell::default() });
    assert_eq!(shut(&report), None);
    assert!(report.unfired.is_empty(), "{:?}", report.unfired);
    assert_eq!(report.ways[0].stages, BTreeSet::from([name("crossing")]));
}

/// A fact that is never set to what the win asks: no way leads to it.
#[test]
fn a_mission_without_a_way_to_a_win_is_told() {
    let stage = "\n    on enter=bank if=\"lamp == 1\" {\n        win\n    }\n    on enter=orchard {\n        set lamp 0\n    }";
    let report = found(&Bell { head: "fact lamp 0 min=0 max=1", stages: &[("crossing", stage)], ..Bell::default() });
    assert_eq!(shut(&report), Some(&Shut::NoWin));
    assert_eq!(report.unfired, BTreeSet::from([(name("crossing"), 3)]));
}

/// Who puts the lamp out loses the way for good: nothing lights it again.
#[test]
fn a_place_from_which_no_win_can_be_reached_is_told_with_the_way_there() {
    let stage = "\n    on enter=bank if=\"lamp == 1\" {\n        win\n    }\n    on use=tree prompt=\"Blow it out\" {\n        set lamp 0\n    }";
    let report = found(&Bell { head: "fact lamp 1 min=0 max=1", stages: &[("crossing", stage)], ..Bell::default() });
    let way = vec![Move::Comes(Happening::Use { spot: Spot::Point(name("tree")), hold: None })];
    assert_eq!(shut(&report), Some(&Shut::DeadEnd(way)));
}

/// The condition asks who is in an area: it may be so and may not, so both ways of the story are played.
#[test]
fn what_a_condition_asks_of_the_match_may_be_so_or_not() {
    let stage = "\n    on enter=orchard if=\"humans-in(bank) == 1\" {\n        goto far\n    }";
    let far = "\n    on entered {\n        win\n    }";
    let report = found(&Bell { stages: &[("crossing", stage), ("far", far)], ..Bell::default() });
    assert_eq!(shut(&report), None);
    assert_eq!(report.ways[0].stages, BTreeSet::from([name("crossing"), name("far")]));
}

/// A clock runs out only once it has been started, and time that stands still wakes its rule.
#[test]
fn clocks_and_standstills_move_the_story_on() {
    let stage = "\n    on enter=orchard {\n        timer brew 5\n    }\n    on timer=brew {\n        goto far\n    }";
    let far = "\n    on no-progress=20 {\n        win\n    }";
    let report = found(&Bell { stages: &[("crossing", stage), ("far", far)], ..Bell::default() });
    assert_eq!(shut(&report), None);
    assert!(report.unfired.is_empty(), "{:?}", report.unfired);
}

/// The win is behind a question of a talk: the search asks it, and a talk that is cut can be opened again.
#[test]
fn a_talks_answers_are_picked() {
    let stage = "\n    on entered {\n        talk bell\n    }\n    on use=bridge prompt=\"Call\" again=1 {\n        talk bell\n    }\n    on done=bell if=\"asked(way) == 1\" {\n        win\n    }";
    let talk = "\n    topic way \"The way?\" {\n        say baker \"Over there.\"\n    }\n    leave \"Bye.\"";
    let bell = Bell { stages: &[("crossing", stage)], talk: Some(("bell", talk)), ..Bell::default() };
    let report = found(&bell);
    assert_eq!(shut(&report), None);
    assert!(report.unfired.is_empty(), "{:?}", report.unfired);
}

/// An option that is drawn can shut what another leaves open: each draw is searched by itself.
#[test]
fn every_way_to_draw_a_mission_is_searched() {
    let stage = "\n    on enter=bank if=\"variant(side) == north\" {\n        win\n    }";
    let head = "variant side {\n        option north {\n        }\n        option south {\n        }\n    }";
    let report = found(&Bell { head, stages: &[("crossing", stage)], ..Bell::default() });
    let shut: Vec<_> = report.ways.iter().map(|way| (way.options[&name("side")].clone(), way.shut.is_some())).collect();
    assert_eq!(shut, [(name("north"), false), (name("south"), true)]);
}
