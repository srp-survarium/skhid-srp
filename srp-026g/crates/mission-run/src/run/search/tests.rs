use mission::cast::{People, Start};
use mission::story::Happening;
use mission::{DeadEnd, Spot, Text};

use super::super::super::meadow::{Bell, name};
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

/// The mission as the tests compile it, but with its one character changed.
fn with_baker(bell: &Bell, change: impl FnOnce(&mut mission::cast::Character)) -> Mission {
    let mut mission = bell.compiled();
    let villagers = mission.cast.groups.get_mut(&name("villagers")).unwrap();
    let People::Character(baker) = &mut villagers.people[0] else {
        panic!("the baker is the first of them");
    };
    change(baker);
    mission
}

pub(super) fn needed(bell: &Bell) -> Mission {
    let why = Text::read("The baker is dead.").unwrap();
    with_baker(bell, |baker| baker.needed = Some(DeadEnd::Fail(why)))
}

/// The win is behind a question of a talk: the search asks it, and a talk that is cut can be opened again.
const ASK_THE_BAKER: &str = "\n    on entered {\n        talk bell\n    }\n    on use=bridge prompt=\"Call\" again=1 {\n        talk bell\n    }\n    on done=bell if=\"asked(way) == 1\" {\n        win\n    }";
const THE_WAY: &str = "\n    topic way \"The way?\" {\n        say baker \"Over there.\"\n    }\n    leave \"Bye.\"";

fn asking() -> Bell<'static> {
    Bell { stages: &[("crossing", ASK_THE_BAKER)], talk: Some(("bell", THE_WAY)), ..Bell::default() }
}

#[test]
fn a_talks_answers_are_picked() {
    let report = search(&needed(&asking()));
    assert_eq!(shut(&report), None);
    assert!(report.unfired.is_empty(), "{:?}", report.unfired);
}

/// The same talk, and nothing says what the baker's death does: who lets him die has shut the others out.
#[test]
fn a_man_whose_death_shuts_the_mission_is_told() {
    let report = found(&asking());
    assert_eq!(shut(&report), Some(&Shut::DeadEnd(vec![Move::Dies(name("baker"))])));
}

/// The dead stay dead: a condition that needs him alive after the story has seen him dead is never met.
#[test]
fn who_is_dead_stays_dead() {
    let crossing = "\n    on when=\"killed(baker) == 1\" {\n        goto far\n    }";
    let far = "\n    on enter=bank if=\"alive(villagers) == 1\" {\n        win\n    }";
    let report = found(&Bell { stages: &[("crossing", crossing), ("far", far)], ..Bell::default() });
    assert_eq!(shut(&report), Some(&Shut::NoWin));
    assert_eq!(report.unfired, BTreeSet::from([(name("far"), 3)]));
}

/// A talk with a man who has no body is cut as it opens; once he is brought it is held.
#[test]
fn a_man_who_is_not_brought_yet_cannot_talk() {
    let waiting = |bell: &Bell| with_baker(bell, |baker| baker.starts = Some(Start { at: name("bridge"), has_body: false, pose: None, gun: None }));
    let stage = "\n    on entered {\n        talk bell\n    }\n    on use=bridge prompt=\"Call\" again=1 {\n        talk bell\n    }\n    on done=bell {\n        win\n    }";
    let never = Bell { stages: &[("crossing", stage)], talk: Some(("bell", THE_WAY)), ..Bell::default() };
    assert_eq!(shut(&search(&waiting(&never))), Some(&Shut::NoWin));
    let stage = "\n    on use=tree prompt=\"Call him\" {\n        bring baker at=bridge\n    }\n    on use=bridge prompt=\"Call\" again=1 {\n        talk bell\n    }\n    on done=bell {\n        win\n    }";
    let brought = Bell { stages: &[("crossing", stage)], talk: Some(("bell", THE_WAY)), ..Bell::default() };
    let mut mission = waiting(&brought);
    let villagers = mission.cast.groups.get_mut(&name("villagers")).unwrap();
    let People::Character(baker) = &mut villagers.people[0] else {
        panic!("the baker is the first of them");
    };
    baker.needed = Some(DeadEnd::Fail(Text::read("The baker is dead.").unwrap()));
    assert_eq!(shut(&search(&mission)), None);
}

/// A mission for one to three is searched with one, two and three players.
#[test]
fn every_number_of_players_is_tried() {
    let stage = "\n    on enter=bank if=\"humans() != 2\" {\n        win\n    }";
    let report = found(&Bell { stages: &[("crossing", stage)], humans: Some((1, 3)), ..Bell::default() });
    let found: Vec<_> = report.ways.iter().map(|way| (way.players, way.shut.is_some())).collect();
    assert_eq!(found, [(1, false), (2, true), (3, false)]);
}

/// A mission whose one stage shows this many tasks beside its goal.
fn showing(tasks: usize) -> Report {
    let named: Vec<_> = (1..=tasks).map(|place| format!("errand_{place}")).collect();
    let written = named.iter().enumerate();
    let written: String = written
        .map(|(place, task)| format!("objective {task} order={} {{\n    goal \"Run.\"\n}}\n", place + 1))
        .collect();
    let steps = |verb: &str| -> String { named.iter().map(|task| format!("        objective {verb} {task}\n")).collect() };
    let (shown, ticked) = (steps("show"), steps("done"));
    let stage = format!(
        "\n    on entered {{\n{shown}    }}\n    on use=tree prompt=\"Report\" {{\n{ticked}    }}\n    on enter=bank {{\n        win\n    }}"
    );
    found(&Bell { tasks: &written, stages: &[("crossing", &stage)], ..Bell::default() })
}

#[test]
fn more_open_tasks_than_tab_has_room_for_are_told() {
    assert_eq!(showing(MOST_SIDE_TASKS).ways[0].crowded, None);
    let crowded = showing(MOST_SIDE_TASKS + 1).ways.remove(0).crowded;
    assert_eq!(crowded.map(|crowd| (crowd.stage, crowd.tasks.len())), Some((name("crossing"), MOST_SIDE_TASKS + 1)));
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

/// The win asks for a bell that is whole, and nobody can mend it: once it is damaged there is no way to it.
#[test]
fn a_target_may_be_damaged_at_any_moment() {
    let stage = "\n    on enter=bank if=\"lives(bell) == 2\" {\n        win\n    }";
    let things = "target bell at=\"tree\" title=\"The bell\" lives=2";
    let report = found(&Bell { things, stages: &[("crossing", stage)], ..Bell::default() });
    let way = vec![Move::Comes(Happening::Damaged(name("bell")))];
    assert_eq!(shut(&report), Some(&Shut::DeadEnd(way)));
}

#[test]
fn a_door_command_changes_the_story_as_soon_as_a_rule_reads_a_door() {
    let things = "door hut at=bridge";
    let open = "\n    on enter=bank {\n        open hut\n    }";
    let waits = "\n    on opened=hut who=humans {\n        win\n    }";
    let asks = "\n    on when=\"open(hut) == 1\" {\n        win\n    }";
    for (rest, read) in [(WIN_AT_THE_BRIDGE, false), (waits, true), (asks, true)] {
        let stage = format!("{open}{rest}");
        let mission = Bell { things, stages: &[("crossing", &stage)], ..Bell::default() }.compiled();
        assert_eq!(reads::reads_doors(&mission), read, "{rest}");
        let steps = &mission.stages[&name("crossing")].rules[0].steps;
        assert_eq!(matters::changes_the_story(steps, &matters::Matters::of(&mission)), read, "{rest}");
    }
}
