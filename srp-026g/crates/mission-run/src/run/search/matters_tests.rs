//! What can never turn the story is no part of a search's places, and what can is, however far from the win it stands.

use mission::Mission;
use mission::story::Happening;
use mission::{Name, Spot};

use super::super::super::meadow::{Bell, PLANS, name};
use super::*;

const WIN_AT_THE_BRIDGE: &str = "\n    on enter=bank {\n        win\n    }";

fn only_way_of(mission: &Mission) -> Way {
    let mut report = search(mission);
    assert_eq!(report.ways.len(), 1, "{report:?}");
    let way = report.ways.remove(0);
    assert!(!way.cut_short);
    way
}

/// A mission of one stage with these facts, this scene and these rules before the way to its win.
fn way(facts: &str, scene: Option<(&str, &str)>, rules: &str) -> (Way, std::collections::BTreeSet<(Name, u32)>) {
    let stage = format!("{rules}{WIN_AT_THE_BRIDGE}");
    let bell = Bell { head: facts, scene, stages: &[("crossing", &stage)], ..Bell::default() };
    let mut report = search(&bell.compiled());
    let way = report.ways.remove(0);
    assert!(!way.cut_short);
    (way, report.unfired)
}

/// Each time another line, and after the last silence.
const LADDER: &str = "\n    on use=tree prompt=\"Ask\" again=1 {\n        if \"asked_so_often == 0\" {\n            hint \"Once.\"\n        }\n        else {\n            if \"asked_so_often == 1\" {\n                hint \"Twice.\"\n            }\n        }\n        add asked_so_often 1\n    }";

const COUNTER: &str = "fact asked_so_often 0 min=0 max=999";

#[test]
fn a_counter_that_only_chooses_a_line_does_not_multiply_the_states() {
    let (with, unfired) = way(COUNTER, None, LADDER);
    let (without, _) = way("", None, "");
    assert_eq!((with.states, with.shut), (without.states, None));
    assert!(unfired.is_empty(), "{unfired:?}");
}

/// The counter opens the way: it is counted as far as anybody asks, and no further.
#[test]
fn a_counter_that_opens_the_way_is_counted_to_the_highest_number_asked() {
    let ask = "\n    on use=tree prompt=\"Ask\" again=1 {\n        add asked_so_often 1\n    }\n    on use=bridge prompt=\"Ring\" if=\"asked_so_often >= 3\" {\n        win\n    }";
    let bell = Bell { head: COUNTER, stages: &[("crossing", ask)], ..Bell::default() };
    let way = only_way_of(&bell.compiled());
    assert_eq!(way.shut, None);
    // Nought to four, and won.
    assert!(way.states <= 6, "{way:?}");
}

/// The search has no places: whom somebody sees may be any number of men, so a rule on it can fire, and it is nothing
/// that a state has to keep.
#[test]
fn whom_a_character_sees_may_be_any_number_and_multiplies_no_state() {
    let count = |asks: &str| format!("\n    on use=tree prompt=\"Count\"{asks} {{\n        win\n    }}");
    let (without, _) = way("", None, &count(""));
    let looks = "\n    on when=\"sees(baker, bridge_end) > 0\" {\n        hint \"There.\"\n    }";
    let (with, unfired) = way("", None, &(looks.to_owned() + &count(" if=\"sees(baker, bridge_end) >= 3\"")));
    assert_eq!((with.states, with.shut), (without.states, None));
    assert!(unfired.is_empty(), "{unfired:?}");
}

#[test]
fn a_scene_that_only_shows_is_played_or_not_all_the_same() {
    let scene = Some(("brew", "\n    say baker \"Tea.\""));
    let rule = "\n    on use=tree prompt=\"Brew\" {\n        play brew\n    }";
    let (with, unfired) = way("", scene, rule);
    let (without, _) = way("", None, "");
    assert_eq!(with.states, without.states);
    assert!(unfired.is_empty(), "{unfired:?}");
}

/// It counts, and it is played once: without the memory of that it would count to the win.
#[test]
fn a_scene_that_counts_is_remembered_as_played() {
    let scene = Some(("brew", "\n    add cups 1"));
    let rules = "\n    on use=tree prompt=\"Brew\" {\n        play brew\n    }\n    on enter=orchard {\n        play brew\n    }\n    on use=bridge prompt=\"Ring\" if=\"cups == 2\" {\n        win\n    }";
    let bell = Bell { head: "fact cups 0 min=0 max=9", scene, stages: &[("crossing", rules)], ..Bell::default() };
    assert_eq!(only_way_of(&bell.compiled()).shut, Some(Shut::NoWin));
}

#[test]
fn a_scene_whose_end_is_waited_for_is_remembered() {
    let scene = Some(("brew", "\n    say baker \"Tea.\""));
    let rules = "\n    on use=tree prompt=\"Brew\" {\n        play brew\n    }\n    on done=brew {\n        goto far\n    }";
    let far = "\n    on entered {\n        win\n    }";
    let bell = Bell { scene, stages: &[("crossing", rules), ("far", far)], ..Bell::default() };
    assert_eq!(only_way_of(&bell.compiled()).shut, None);
}

/// The first fact turns only a step that sets the second, and the second turns the win: both are kept, and the lamp that is
/// put out before the cord is pulled shuts the way.
#[test]
fn a_fact_that_turns_only_another_fact_is_kept() {
    let rules = "\n    on use=tree prompt=\"Blow it out\" {\n        set lamp 0\n    }\n    on use=far_shed prompt=\"Pull\" {\n        if \"lamp == 1\" {\n            set bell 1\n        }\n    }\n    on use=bridge prompt=\"Ring\" if=\"bell == 1\" {\n        win\n    }";
    let head = "fact lamp 1 min=0 max=1\n    fact bell 0 min=0 max=1";
    let bell = Bell { head, stages: &[("crossing", rules)], ..Bell::default() };
    let way = only_way_of(&bell.compiled());
    let blown = vec![Move::Comes(Happening::Use { spot: Spot::Point(name("tree")), hold: None })];
    assert_eq!(way.shut, Some(Shut::DeadEnd(blown)));
}

/// Nothing in the first stage reads the lamp: the second does.
#[test]
fn a_fact_that_only_a_later_stage_reads_is_kept() {
    let first = "\n    on use=tree prompt=\"Blow it out\" {\n        set lamp 0\n    }\n    on enter=orchard {\n        goto far\n    }";
    let far = "\n    on use=bridge prompt=\"Ring\" if=\"lamp == 1\" {\n        win\n    }";
    let bell = Bell { head: "fact lamp 1 min=0 max=1", stages: &[("crossing", first), ("far", far)], ..Bell::default() };
    assert!(matches!(only_way_of(&bell.compiled()).shut, Some(Shut::DeadEnd(_))));
}

/// What was read in the first stage is read no more in the second.
#[test]
fn a_fact_that_no_later_stage_reads_is_forgotten_there() {
    let far = "\n    on use=far_shed prompt=\"Look\" {\n        hint \"Nothing.\"\n    }\n    on enter=bank {\n        win\n    }";
    let states = |first: &str| {
        let first = format!("{first}\n    on enter=orchard {{\n        goto far\n    }}");
        let bell = Bell { head: "fact lamp 1 min=0 max=1", stages: &[("crossing", &first), ("far", far)], ..Bell::default() };
        only_way_of(&bell.compiled()).states
    };
    let read = "\n    on use=tree prompt=\"Blow it out\" {\n        set lamp 0\n    }\n    on use=bridge prompt=\"Feel\" if=\"lamp == 0\" again=1 {\n        add lamp 1\n    }";
    // The first stage twice, with the lamp and without, the second once, and won.
    assert_eq!(states(read), 4);
}

/// Of a group whom the story names none, only how many are dead tells; one whom it names is told apart from the others.
#[test]
fn the_dead_of_men_who_are_alike_are_counted() {
    let states = |named: &str| {
        let rules = format!("\n    on entered {{\n        encounter plan\n    }}\n    on enter=orchard if=\"killed(villagers) >= 4\" {{\n        win\n    }}{named}{WIN_AT_THE_BRIDGE}");
        let bell = Bell { encounter: Some(("plan", PLANS)), stages: &[("crossing", &rules)], ..Bell::default() };
        only_way_of(&bell.compiled()).states
    };
    // None to four of them, and won.
    assert_eq!(states(""), 6);
    let miller = "\n    on enter=shed if=\"killed(miller) == 1\" {\n        hint \"Poor miller.\"\n    }";
    // None to three of the other three, with the miller and without, and won.
    assert!(states(miller) <= 10);
}

/// Each of the two facts is set only where the other is, so neither ever is: the rule that would say so cannot fire. All
/// three are still told of, though none of their facts turns anything.
#[test]
fn a_rule_that_only_speaks_and_cannot_fire_is_told() {
    let rules = "\n    on use=tree prompt=\"Ask\" if=\"lamp == 1\" {\n        hint \"Lit.\"\n    }\n    on use=bridge prompt=\"Strike\" if=\"bell == 1\" {\n        set lamp 1\n    }\n    on use=far_shed prompt=\"Pull\" if=\"lamp == 1\" {\n        set bell 1\n    }";
    let (way, unfired) = way("fact lamp 0 min=0 max=1\n    fact bell 0 min=0 max=1", None, rules);
    assert_eq!(way.shut, None);
    assert_eq!(unfired.len(), 3, "{unfired:?}");
}

/// A condition that takes "none" and "one" alike does not make them one answer: with none the mission would be lost, and
/// no way would be left.
#[test]
fn a_squad_that_a_condition_counts_is_not_taken_to_be_down() {
    let rules = "\n    on use=tree prompt=\"Ask\" if=\"humans-standing() <= 1\" {\n        goto far\n    }";
    let far = "\n    on entered {\n        win\n    }";
    let bell = Bell { humans: Some((2, 2)), stages: &[("crossing", rules), ("far", far)], ..Bell::default() };
    assert_eq!(only_way_of(&bell.compiled()).shut, None);
}

#[test]
fn a_search_that_stops_names_what_multiplies_its_states() {
    let places = |fact: i64, other: i64| {
        let mut facts = std::collections::BTreeMap::new();
        facts.insert(name("lamp"), fact);
        facts.insert(name("bell"), other);
        play::Place::Going(play::Going::with_facts(name("crossing"), facts))
    };
    let all = [places(0, 0), places(1, 0), places(2, 0), places(0, 1), places(1, 1), places(2, 1)];
    let busiest = busiest::of(all.iter());
    let told: Vec<(&str, f64)> = busiest.iter().map(|one| (one.what.as_str(), one.times)).collect();
    assert_eq!(told, [("fact 'lamp'", 3.0), ("fact 'bell'", 2.0)]);
}

/// Every way below is shut by something that the search treats briefly: it is found all the same.
fn is_shut(bell: &Bell) -> bool {
    only_way_of(&bell.compiled()).shut.is_some()
}

/// Nobody stands: an answer of its own where a condition tells it from the others.
#[test]
fn a_way_that_closes_only_when_nobody_stands_is_found_shut() {
    let rules = "\n    on when=\"humans-standing() == 0\" {\n        set lamp 0\n    }\n    on use=bridge prompt=\"Ring\" if=\"lamp == 1\" {\n        win\n    }";
    let bell = Bell { head: "fact lamp 1 min=0 max=1", humans: Some((1, 1)), stages: &[("crossing", rules)], ..Bell::default() };
    assert!(is_shut(&bell));
}

/// Of the counts that a condition takes alike the largest is tried, and it still closes the way.
#[test]
fn a_way_that_closes_when_one_is_down_is_found_shut() {
    let rules = "\n    on when=\"humans-standing() <= 1\" {\n        set lamp 0\n    }\n    on use=bridge prompt=\"Ring\" if=\"lamp == 1\" {\n        win\n    }";
    let bell = Bell { head: "fact lamp 1 min=0 max=1", humans: Some((2, 2)), stages: &[("crossing", rules)], ..Bell::default() };
    assert!(is_shut(&bell));
}

/// A side track that speaks stays with the story, so what it does besides is searched with it.
#[test]
fn a_way_that_a_talking_side_track_closes_is_found_shut() {
    let talk = "\n    on use=tree prompt=\"Ask\" {\n        hint \"Tea.\"\n        set lamp 0\n    }";
    let rules = "\n    on use=bridge prompt=\"Ring\" if=\"lamp == 1\" {\n        win\n    }";
    let head = "fact lamp 1 min=0 max=1\n    tracks idle";
    let bell = Bell { head, tracks: &[("idle", talk)], stages: &[("crossing", rules)], ..Bell::default() };
    assert!(is_shut(&bell));
}

/// Counted past the highest number asked, a counter is the same: the way that it closed stays closed.
#[test]
fn a_way_that_a_counter_closes_is_found_shut() {
    let rules = "\n    on use=tree prompt=\"Ask\" again=1 {\n        add asked_so_often 1\n    }\n    on use=bridge prompt=\"Ring\" if=\"asked_so_often <= 3\" {\n        win\n    }";
    let bell = Bell { head: COUNTER, stages: &[("crossing", rules)], ..Bell::default() };
    assert!(is_shut(&bell));
}

/// Men who are alike are counted, not forgotten: once all have died the way that needed one of them is closed.
#[test]
fn a_way_that_needs_one_of_men_who_are_alike_is_found_shut() {
    let rules = "\n    on entered {\n        encounter plan\n    }\n    on use=bridge prompt=\"Ring\" if=\"alive(villagers) >= 1\" {\n        win\n    }";
    let bell = Bell { encounter: Some(("plan", PLANS)), stages: &[("crossing", rules)], ..Bell::default() };
    assert!(is_shut(&bell));
}

/// What a remark has said only chooses its next line: the search has neither.
#[test]
fn a_remark_that_says_each_line_once_adds_no_states() {
    let rules = "\n    on use=tree prompt=\"Ask\" again=1 {\n        hint \"Tea.\"\n    }";
    let states = |remarks: &str| {
        let stage = format!("{rules}{WIN_AT_THE_BRIDGE}");
        let bell = Bell { remarks, stages: &[("crossing", &stage)], ..Bell::default() };
        only_way_of(&bell.compiled()).states
    };
    let once = "remark ford baker enter=bank again=5 each-once=#true {\n    line \"Deep.\"\n    line \"Careful.\"\n}";
    assert_eq!(states(once), states(""));
}

/// The villagers' plan, in which one of them runs to the bridge and calls.
const CALLS: (&str, &str) = ("plan", "\n    task hold prio=1 {\n        hold area=bank\n    }\n    task caller prio=5 count=1 while=\"alert(villagers) >= fighting and called == 0\" {\n        call-help at=bridge seconds=6\n        done {\n            set called 1\n        }\n    }");

/// The call may come and may not: both ways are searched, so a way that it closes is found, and what waits for it fires.
#[test]
fn a_fight_plans_call_for_help_may_come_and_may_not() {
    let rules = "\n    on entered {\n        encounter plan\n    }\n    on when=\"called == 1\" {\n        set lamp 0\n    }\n    on use=bridge prompt=\"Ring\" if=\"lamp == 1\" {\n        win\n    }";
    let head = "fact lamp 1 min=0 max=1\n    fact called 0 min=0 max=1";
    let bell = Bell { head, encounter: Some(CALLS), stages: &[("crossing", rules)], ..Bell::default() };
    let mut report = search(&bell.compiled());
    assert!(report.unfired.is_empty(), "{:?}", report.unfired);
    assert!(matches!(report.ways.remove(0).shut, Some(Shut::DeadEnd(_))));
}

/// The story begins no plan that calls: what waits for a call is told as never fired.
#[test]
fn a_rule_that_waits_for_a_call_that_no_plan_makes_is_told() {
    let rules = "\n    on when=\"called == 1\" {\n        hint \"Help comes.\"\n    }\n    on use=tree prompt=\"Shout\" if=\"called == 2\" {\n        set called 1\n    }";
    let (way, unfired) = way("fact called 0 min=0 max=2", None, &format!("{rules}\n    on use=far_shed prompt=\"Ask\" if=\"called == 1\" {{\n        set called 2\n    }}"));
    assert_eq!(way.shut, None);
    assert_eq!(unfired.len(), 3, "{unfired:?}");
}

/// The baker's box, which lies at the far shed.
const BOX: &str = "thing box carried at=\"far_shed\" carriers=\"baker\"";

/// Two stages: in the first the baker is told this as it begins, and the players go on when they like; in the second he is to
/// bring the box to the bridge, and a rule of this head waits for its delivery and wins.
fn brought_twice(first: &str, waits: &str) -> crate::run::Report {
    let crossing = format!("\n    on entered {{\n{first}\n    }}\n    on use=tree prompt=\"On\" {{\n        goto hold\n    }}");
    let hold = format!("\n    on entered {{\n        order baker {{\n            carry thing=box to=bridge\n        }}\n    }}\n    {waits} {{\n        win\n    }}");
    search(&Bell { things: BOX, stages: &[("crossing", &crossing), ("hold", &hold)], ..Bell::default() }.compiled())
}

const EARLY: &str = "        order baker {\n            carry thing=box to=tree\n        }";

/// A match gives a carried thing once, at whatever point it was put down first: a rule that waits for each delivery from the
/// moment it is there never sees one.
#[test]
fn a_thing_that_was_given_early_is_never_delivered_again() {
    let report = brought_twice(EARLY, "on delivered=box again=5");
    assert!(matches!(report.ways[0].shut, Some(Shut::DeadEnd(_))), "{:?}", report.ways[0].shut);
}

/// A delivery lasts: a rule that fires once looks back at it as its stage begins.
#[test]
fn a_stage_that_begins_looks_back_at_what_was_given_before_it() {
    let report = brought_twice(EARLY, "on delivered=box");
    assert_eq!(report.ways[0].shut, None);
    // Won, but not as meant: the second stage's rule is told.
    let early: Vec<_> = report.early.iter().map(|early| (early.stage.to_string(), early.thing.to_string())).collect();
    assert_eq!(early, [("hold".to_owned(), "box".to_owned())]);
}

/// He only takes it up first: nothing is given until the second order.
#[test]
fn a_thing_that_was_only_taken_up_early_is_delivered_later() {
    let report = brought_twice("        order baker {\n            carry thing=box\n        }", "on delivered=box again=5");
    assert_eq!(report.ways[0].shut, None);
    assert!(report.unfired.is_empty(), "{:?}", report.unfired);
    assert!(report.early.is_empty(), "{:?}", report.early);
}

/// The order that takes the place of the first one stops it: nothing is given on the way.
#[test]
fn an_order_that_is_taken_back_gives_nothing() {
    let first = format!("{EARLY}\n        release baker");
    let report = brought_twice(&first, "on delivered=box again=5");
    assert!(report.unfired.is_empty(), "{:?}", report.unfired);
}

/// Nobody is told to bring it and it names no place where a player would: what waits for its delivery never fires.
#[test]
fn a_thing_that_nobody_can_deliver_is_told() {
    let rules = format!("\n    on delivered=box {{\n        hint \"Here.\"\n    }}{WIN_AT_THE_BRIDGE}");
    let report = search(&Bell { things: BOX, stages: &[("crossing", &rules)], ..Bell::default() }.compiled());
    assert_eq!((&report.ways[0].shut, report.unfired.len()), (&None, 1), "{:?}", report.unfired);
}
