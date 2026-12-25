use super::super::tests::{broken_with, head};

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

/// `whoever` is the watch with one of the two options.
#[test]
fn a_group_plans_by_whom_it_counts_on_and_not_by_the_truth() {
    let own = |reading: &str| {
        let why =
            "for a man of theirs may lie dead unseen: counted(watch) is how many they count on";
        vec![format!(
            "first/encounters/gate.kdl:3: 'watch' cannot know {reading}, {why}"
        )]
    };
    for reading in [
        "alive(watch)",
        "left(watch)",
        "killed(watch)",
        "alive(whoever)",
    ] {
        assert_eq!(told(&task(&format!("{reading} > 4")), ""), own(reading));
    }
    for reading in ["counted(watch)", "alive(raiders)", "killed(porter)"] {
        let nothing = told(&task(&format!("{reading} >= 1")), "");
        assert_eq!(nothing, Vec::<String>::new(), "{reading}");
    }
    let broken = "    broken while=\"alive(watch) < 4\" for=20\n    task hold prio=1 {\n        hold area=bridge_end\n    }";
    assert_eq!(told(broken, ""), own("alive(watch)"));
}

#[test]
fn a_task_that_nobody_finishes_has_no_done() {
    let task = |order: &str| {
        format!(
            "    task one prio=1 {{\n        {order}\n        done {{\n            hint \"Hm.\"\n        }}\n    }}"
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
fn a_call_for_help_is_a_task() {
    let step = "        order watch {\n            call-help at=bridge seconds=6\n        }";
    let why = "a call for help stands in a task of an encounter: its 'done' says what comes of it";
    let own = format!("first/stages/crossing.kdl:5: {why}");
    assert_eq!(told(&task("counted(watch) >= 1"), step), [own]);
}
