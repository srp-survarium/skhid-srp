use super::faults;
use crate::files::read;
use crate::files::tests::{Game, files};

const DIFFICULTIES: &str = "format 1
difficulty normal {
    enemies skill=mid notice=1.0 count=1.0
    humans respawn=10
}
difficulty hard {
    enemies skill=high notice=0.8 count=1.2
    humans respawn=20
}
";

const CAST: &str = "format 1
side hamlet with-players=#true
side guards
group watch side=guards {
    character porter name=villager look=villager profile=man
    characters 2 look=villager profile=man name=villager
}
";

const FACT: &str = "    fact bell_rung 0 min=0 max=1\n";

/// What breaks a rule in the small mission with these `facts` in its head and these `rules` in its one stage.
fn broken(facts: &str, rules: &str) -> Vec<String> {
    broken_with(facts, rules, &[])
}

/// The same with these files besides.
fn broken_with(facts: &str, rules: &str, more: &[(&str, &str)]) -> Vec<String> {
    let mut texts = files();
    texts.remove("first/things.kdl");
    let head = texts.get_mut("first/mission.kdl").unwrap();
    assert!(head.contains(FACT));
    *head = head.replace(FACT, facts);
    let stage = format!("format 1\nstage crossing {{\n{rules}\n}}\n");
    for (path, text) in [
        ("shared/difficulty.kdl", DIFFICULTIES),
        ("first/cast.kdl", CAST),
        ("first/stages/crossing.kdl", &stage),
    ]
    .iter()
    .chain(more)
    {
        texts.insert((*path).to_owned(), (*text).to_owned());
    }
    let sources = read(&texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    faults(&sources).iter().map(ToString::to_string).collect()
}

/// What is told of a `condition`; None: it can go either way.
fn settled(condition: &str) -> Option<String> {
    let facts = "    fact lamp 0 min=0 max=1\n    fact steps 0 min=0 max=1000\n";
    let rules = format!(
        "    on when=\"{condition}\" {{
        win
    }}
    on entered {{
        do {{
            ask toll porter \"Do you pay?\" vote=#false no-result=stay {{
                answer pay \"Yes, gladly.\" {{
                }}
                answer stay \"No, thanks.\" {{
                }}
            }}
        }}
    }}"
    );
    let start = format!("first/stages/crossing.kdl:3: the condition \"{condition}\" ");
    let told = broken(facts, &rules);
    let mut told = told.iter().filter_map(|told| told.strip_prefix(&start));
    told.next().map(str::to_owned)
}

#[test]
fn a_condition_that_is_decided_before_the_match_is_told() {
    const ALWAYS: &str = "always holds, so it says nothing";
    const NEVER: &str = "can never hold";
    for (condition, comes_out, values) in [
        ("lamp == 2", NEVER, ": lamp is 0 to 1"),
        ("2 > lamp", ALWAYS, ": lamp is 0 to 1"),
        ("lamp == 1 and lamp == 0", NEVER, ": lamp is 0 to 1"),
        ("lamp == 1 or lamp != 1", ALWAYS, ": lamp is 0 to 1"),
        ("not (lamp <= 1)", NEVER, ": lamp is 0 to 1"),
        ("steps > 1000", NEVER, ": steps is 0 to 1000"),
        ("steps >= 0", ALWAYS, ": steps is 0 to 1000"),
        (
            "lamp == 1 and humans() < 1",
            NEVER,
            ": lamp is 0 to 1; humans() is 1",
        ),
        (
            "humans-in(bridge_end) == 2",
            NEVER,
            ": humans-in(bridge_end) is 0 to 1",
        ),
        ("restarts-used() == 1", NEVER, ": restarts-used() is 0"),
        ("killed(porter) == 2", NEVER, ": killed(porter) is 0 to 1"),
        ("alive(watch) < 0", NEVER, ": alive(watch) is 0 or more"),
        (
            "health(porter) <= 100",
            ALWAYS,
            ": health(porter) is 0 to 100",
        ),
        (
            "was-alarmed(watch) >= calm",
            ALWAYS,
            ": was-alarmed(watch) is one of calm, wary, fighting",
        ),
        ("difficulty() == hard", NEVER, ": difficulty() is normal"),
        (
            "variant(way) != left and variant(way) != right",
            NEVER,
            ": variant(way) is one of left, right",
        ),
        (
            "answer(toll) == pay and answer(toll) == none",
            NEVER,
            ": answer(toll) is one of pay, stay, none",
        ),
        ("1 == 1", ALWAYS, ""),
        (
            "lamp <= humans()",
            ALWAYS,
            ": lamp is 0 to 1; humans() is 1",
        ),
        (
            "alive(watch) > 1 and alive(watch) <= 1",
            NEVER,
            ": alive(watch) is 0 or more",
        ),
        (
            "near(bridge, porter) > 5 and near(bridge, porter) <= 5",
            NEVER,
            ": near(bridge, porter) is 0 or more",
        ),
        (
            "alive(watch) > 0 and alive(watch) < killed(watch) and killed(watch) < 2",
            NEVER,
            ": alive(watch) is 0 or more; killed(watch) is 0 or more",
        ),
    ] {
        let expected = format!("{comes_out}{values}");
        assert_eq!(settled(condition), Some(expected), "{condition}");
    }
}

#[test]
fn a_condition_that_can_go_either_way_is_let_through() {
    for condition in [
        "lamp == 1",
        "not lamp == 1",
        "steps == 1000",
        "steps < 1000",
        "steps <= 0",
        "lamp < steps",
        "humans-in(bridge_end) == 1",
        "killed(watch) == 2",
        "alive(watch) > 0",
        "health(porter) < 0.5",
        "near(bridge, porter) < 5",
        "near(bridge, porter) > 5 and near(bridge, porter) < 5.5",
        "alive(watch) > 1 and alive(watch) < 3",
        "alive(watch) > 0 and alive(watch) < killed(watch) and killed(watch) < 3",
        "alert(watch) > suspicious",
        "relation(hamlet, guards) != hostile",
        "variant(way) == left",
        "answer(toll) == none",
        "(lamp == 1 and steps > 1000) or lamp == 0",
    ] {
        assert_eq!(settled(condition), None, "{condition}");
    }
}

#[test]
fn a_fact_is_set_in_its_range_and_asked() {
    let set = "    on entered {\n        set lamp 1\n    }\n";
    let ask = "    on enter=bridge_end if=\"lamp == 1\" {\n        win\n    }";
    let head = |told: &str| vec![format!("first/mission.kdl:11: {told}")];
    let stage = |line: u32, told: &str| {
        let fault = format!("first/stages/crossing.kdl:{line}: {told}");
        vec![fault]
    };
    let fact = "    fact lamp 0 min=0 max=1\n";
    for (rules, told) in [
        (format!("{set}{ask}"), vec![]),
        (set.to_owned(), head("nothing ever asks the fact 'lamp'")),
        (
            // The first place that asks is told.
            format!("{ask}\n{ask}"),
            head(
                "no step ever sets the fact 'lamp', which is asked at first/stages/crossing.kdl:3: it stays 0",
            ),
        ),
        (
            format!("{}{ask}", set.replace("lamp 1", "lamp 2")),
            stage(4, "'lamp' cannot become 2: its range is 0 to 1"),
        ),
        (
            format!("{}{ask}", set.replace("lamp 1", "lamp -1")),
            stage(4, "'lamp' cannot become -1: its range is 0 to 1"),
        ),
        (
            format!("{}{ask}", set.replace("set lamp 1", "add lamp -1")),
            vec![],
        ),
        (
            format!("{}{ask}", set.replace("set lamp 1", "add lamp 2")),
            stage(4, "'lamp' cannot change by 2: its range is 0 to 1"),
        ),
        (
            format!("{}{ask}", set.replace("set lamp 1", "add lamp 0")),
            stage(4, "'lamp' cannot change by 0: its range is 0 to 1"),
        ),
        // Deep in the blocks of a rule, too.
        (
            format!(
                "{}{ask}",
                set.replace(
                    "set lamp 1",
                    "if \"lamp == 0\" {\n            set lamp 2\n        }"
                )
            ),
            stage(5, "'lamp' cannot become 2: its range is 0 to 1"),
        ),
    ] {
        assert_eq!(broken(fact, &rules), told, "{rules}");
    }
}

#[test]
fn a_fact_that_a_task_counts_is_asked() {
    let facts = "    fact lamps 0 min=0 max=3\n";
    let rules = "    on entered {\n        add lamps 1\n    }";
    let told = "first/mission.kdl:11: nothing ever asks the fact 'lamps'";
    assert_eq!(broken(facts, rules), [told]);
    let tasks = "format 1
objective light order=1 count=3 counts=lamps {
    goal \"Light the lamps\"
}
";
    let files = [("first/objectives.kdl", tasks)];
    assert_eq!(broken_with(facts, rules, &files), [""; 0]);
    let told = "first/mission.kdl:11: no step ever sets the fact 'lamps', which is asked at first/objectives.kdl:2: it stays 0";
    let rules = rules.replace("add lamps 1", "hint \"Light the lamps\"");
    assert_eq!(broken_with(facts, &rules, &files), [told]);
}

/// What is told of a stage with this one rule, without the path of its file. The rule begins in line 3.
fn slips(rule: &str) -> Vec<String> {
    let told = broken("", rule).into_iter();
    let told = told.map(|told| {
        let own = told.strip_prefix("first/stages/crossing.kdl:");
        own.unwrap_or_else(|| panic!("{told}")).to_owned()
    });
    told.collect()
}

#[test]
fn a_rule_takes_no_time_and_every_step_of_it_can_come() {
    const PLACE: &str = "a checkpoint is the first step of a stage's or a chapter's 'on entered' and stands nowhere else";
    const SAID: &str =
        "lines are said at one moment, for a rule takes no time: put them into do { }";
    const WAITS: &str = "waits, and a rule takes no time: put the steps that take time into do { }";
    let say = "say porter \"Yes, gladly.\"";
    for (event, steps, told) in [
        ("enter=bridge_end", "win", vec![]),
        (
            "enter=bridge_end",
            "",
            vec!["3: a rule with nothing in it".to_owned()],
        ),
        (
            "enter=bridge_end again=5",
            "hint \"Ring the bell.\"",
            vec![],
        ),
        (
            "entered again=5",
            "hint \"Ring the bell.\"",
            vec![
                "3: again= on 'entered': a stage begins once and ends once at each visit"
                    .to_owned(),
            ],
        ),
        (
            "enter=bridge_end",
            "wait 5\nwin",
            vec![format!("4: 'wait' {WAITS}")],
        ),
        (
            "enter=bridge_end",
            "if \"alive(watch) > 0\" {\nwait 5\n}",
            vec![format!("5: 'wait' {WAITS}")],
        ),
        ("enter=bridge_end", "do {\nwait 5\n}", vec![]),
        ("enter=bridge_end", say, vec![]),
        (
            "enter=bridge_end",
            &format!("{say}\n{say}"),
            vec![format!("3: 2 {SAID}")],
        ),
        (
            "enter=bridge_end",
            &format!("do {{\n{say}\n{say}\n}}"),
            vec![],
        ),
        (
            "enter=bridge_end",
            &format!("if \"alive(watch) > 0\" {{\n{say}\n}}\nelse {{\n{say}\n}}"),
            vec![],
        ),
        (
            "enter=bridge_end",
            &format!("{say}\nif \"alive(watch) > 0\" {{\n}}\nelse {{\n{say}\n{say}\n}}"),
            vec![format!("3: 3 {SAID}")],
        ),
        (
            "enter=bridge_end again=5",
            "do {\nbring porter at=bridge\n}",
            vec!["5: a rule that fires again may not hold 'bring'".to_owned()],
        ),
        ("enter=bridge_end", "bring porter at=bridge", vec![]),
        (
            "enter=bridge_end",
            "win\nhint \"Ring the bell.\"\nhint \"Ring the bell.\"",
            vec!["5: nothing may stand behind 'win': the mission is over".to_owned()],
        ),
        (
            "enter=bridge_end",
            "do {\nfail \"Too dark.\"\nwin\n}",
            vec!["6: nothing may stand behind 'fail': the mission is over".to_owned()],
        ),
        (
            "enter=bridge_end",
            "if \"alive(watch) > 0\" {\n}\nhint \"Ring the bell.\"\nelse {\n}",
            vec!["7: 'else' stands right behind an 'if'".to_owned()],
        ),
        (
            "entered",
            "checkpoint ford at=meadow_start\nhint \"Ring the bell.\"",
            vec![],
        ),
        (
            "entered",
            "hint \"Ring the bell.\"\ncheckpoint ford at=meadow_start",
            vec![format!("5: {PLACE}")],
        ),
        (
            "enter=bridge_end",
            "checkpoint ford at=meadow_start",
            vec![format!("4: {PLACE}")],
        ),
        (
            "entered",
            "goto crossing",
            vec!["4: the stage goes to itself as it begins: it would begin without end".to_owned()],
        ),
        ("enter=bridge_end", "goto crossing", vec![]),
    ] {
        let rule = format!("on {event} {{\n{steps}\n}}");
        let rule = rule.replace("{\n\n}", "{\n}");
        assert_eq!(slips(&rule), told, "{rule}");
    }
}

#[test]
fn a_side_track_has_no_checkpoint() {
    let track = "format 1\ntrack side {\n    on entered {\n        checkpoint ford at=meadow_start\n    }\n}\n";
    let files = [("first/tracks/side.kdl", track)];
    let told = broken_with("", "on enter=bridge_end {\nwin\n}", &files);
    let place = "a checkpoint is the first step of a stage's or a chapter's 'on entered' and stands nowhere else";
    assert_eq!(told, [format!("first/tracks/side.kdl:4: {place}")]);
}
