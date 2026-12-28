use super::super::tests::{broken_with, head, warned_with};

const WAY: &str = "    variant way {
        option left {
            let whoever watch
        }
        option right {
            let whoever raiders
        }
    }
";

const CAST: &str = "format 1
side hamlet with-players=#true
side guards
group watch side=guards {
    character porter name=villager look=villager profile=man
    characters 8 look=villager profile=man name=villager
    life {
        patrol route=round
    }
}
group raiders side=guards {
    characters 8 look=villager profile=man name=villager
    life {
        patrol route=round
    }
}
group herd side=hamlet {
    character shepherd name=villager look=villager profile=man
    life {
        patrol route=round
    }
}
";

/// What is told of the watch's encounter with these lines, which stand from line 3 on, and of this step.
fn told(lines: &str, step: &str) -> Vec<String> {
    let encounter = format!("format 1\nencounter gate group=watch {{\n{lines}\n}}\n");
    let stage = format!(
        "format 1\nstage crossing {{\n    on entered {{\n        encounter gate\n{step}\n    }}\n    on use=tree_1 prompt=\"Climb\" {{\n        win\n    }}\n}}\n"
    );
    let files = [
        ("first/mission.kdl", head(WAY)),
        ("first/cast.kdl", CAST.to_owned()),
        ("first/encounters/gate.kdl", encounter),
        ("first/stages/crossing.kdl", stage),
    ];
    let files = files.each_ref().map(|(path, text)| (*path, text.as_str()));
    let told = broken_with("", "", &files).into_iter();
    told.filter(|told| !told.contains("nothing uses")).collect()
}

fn task(condition: &str) -> String {
    format!("    task hold prio=1 while=\"{condition}\" {{\n        hold area=bridge_end\n    }}")
}

/// `whoever` is the watch or the raiders, and all of them are the guards.
#[test]
fn a_group_plans_by_whom_it_counts_on_and_not_by_the_truth() {
    let own = |reading: &str, counted: &str| {
        let why =
            format!("for a mate may lie dead unseen: counted({counted}) is on how many they count");
        vec![format!(
            "first/encounters/gate.kdl:3: 'watch' cannot know {reading}, {why}"
        )]
    };
    for (reading, counted) in [
        ("alive(watch)", "watch"),
        ("left(watch)", "watch"),
        ("killed(watch)", "watch"),
        ("alive(whoever)", "whoever"),
        ("alive(raiders)", "raiders"),
        ("killed(porter)", "porter"),
        ("health(porter)", "porter"),
        ("alive(guards)", "watch"),
        ("foes-in(bridge_end)", "watch"),
    ] {
        assert_eq!(
            told(&task(&format!("{reading} >= 1")), ""),
            own(reading, counted)
        );
    }
    for reading in [
        "counted(watch)",
        "counted(porter)",
        "alive(hamlet)",
        "humans-in(bridge_end)",
    ] {
        let nothing = told(&task(&format!("{reading} >= 1")), "");
        assert_eq!(nothing, Vec::<String>::new(), "{reading}");
    }
    let broken = "    broken when=\"killed(porter) >= 1\" for=20\n    task hold prio=1 {\n        hold area=bridge_end\n    }";
    assert_eq!(told(broken, ""), own("killed(porter)", "porter"));
}

/// To the players a story tells what is so.
#[test]
fn a_rule_of_the_story_asks_who_is_dead() {
    let step = "    }\n    on when=\"killed(porter) >= 1\" {\n        hint \"The porter is dead.\"";
    assert_eq!(
        told(&task("counted(watch) >= 1"), step),
        Vec::<String>::new()
    );
}

#[test]
fn a_task_that_nobody_finishes_has_no_done() {
    let task = |order: &str| {
        format!(
            "    task one prio=1 count=1 {{\n        {order}\n        done {{\n            hint \"Hm.\"\n        }}\n    }}"
        )
    };
    let calls = task("call-help at=bridge seconds=6");
    assert_eq!(told(&calls, ""), Vec::<String>::new());
    let why =
        "nobody ever finishes this order, so its 'done' never comes: only a call for help ends";
    let holds = task("hold area=bridge_end");
    assert_eq!(
        told(&holds, ""),
        [format!("first/encounters/gate.kdl:5: {why}")]
    );
}

#[test]
fn one_man_calls_for_help() {
    let why = "one man calls for help while the others fight: his task has count=1";
    for (count, slip) in [
        ("count=1", vec![]),
        (
            "count=2",
            vec![format!("first/encounters/gate.kdl:3: {why}")],
        ),
        ("", vec![format!("first/encounters/gate.kdl:3: {why}")]),
    ] {
        let task = format!(
            "    task one prio=1 {count} {{\n        call-help at=bridge seconds=6\n    }}"
        );
        assert_eq!(told(&task, ""), slip, "{count}");
    }
}

#[test]
fn a_call_for_help_is_a_task() {
    let step = "        order watch {\n            call-help at=bridge seconds=6\n        }";
    let why = "a call for help stands in a task of an encounter: its 'done' says what comes of it";
    let own = format!("first/stages/crossing.kdl:5: {why}");
    assert_eq!(told(&task("counted(watch) >= 1"), step), [own]);
}

/// The camp has somewhere to go, and calls others of its own side, each once.
#[test]
fn an_order_back_has_a_haven_and_calls_others_of_its_side_once_each() {
    let hold = "    task hold prio=1 {\n        hold area=bridge_end\n    }";
    let of = |lines: &str| told(&format!("{hold}\n{lines}"), "");
    let at = |line: u32, why: &str| vec![format!("first/encounters/gate.kdl:{line}: {why}")];
    assert_eq!(of("    retreat to=bridge_end\n    order-back calls=\"raiders\""), Vec::<String>::new());
    let nowhere = "'order-back' goes where 'retreat' goes, and this encounter has no 'retreat' line";
    assert_eq!(of("    order-back calls=\"raiders\""), at(6, nowhere));
    let twice = "'calls' names 'raiders' once too often: the camp goes back by itself, and a group is called once";
    assert_eq!(of("    retreat to=bridge_end\n    order-back calls=\"raiders raiders\""), at(7, twice));
    let stranger = "'herd' is of another side: it takes no order back from this camp";
    assert_eq!(of("    retreat to=bridge_end\n    order-back calls=\"herd\""), at(7, stranger));
}

/// No radio stands at the way's end here, and eight dead and the porter are all of the watch.
#[test]
fn an_order_back_that_tells_nobody_or_leaves_nobody_is_warned_of() {
    let encounter = "format 1\nencounter gate group=watch {\n    task hold prio=1 {\n        hold area=bridge_end\n    }\n    retreat to=bridge_end\n    order-back after-dead=9\n}\n";
    let files = [
        ("first/mission.kdl", head(WAY)),
        ("first/cast.kdl", CAST.to_owned()),
        ("first/encounters/gate.kdl", encounter.to_owned()),
    ];
    let files = files.each_ref().map(|(path, text)| (*path, text.as_str()));
    let told = warned_with(&files);
    assert!(told.iter().any(|told| told.contains("nobody is told")), "{told:?}");
    assert!(told.iter().any(|told| told.contains("nobody of this camp is left")), "{told:?}");
}
