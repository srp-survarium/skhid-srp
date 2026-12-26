use super::faults;
use crate::files::{Texts, read};
use crate::files::tests::{Game, files};

pub(super) const DIFFICULTIES: &str = "format 1
difficulty normal {
    enemies skill=mid notice=1.0 startle=2 search=30 count=1.0
    humans respawn=10
}
difficulty hard {
    enemies skill=high notice=0.8 startle=1.2 search=45 count=1.2
    humans respawn=20
}
";

const CAST: &str = "format 1
side hamlet with-players=#true
side guards
group watch side=guards {
    character porter name=villager look=villager profile=man
    characters 2 look=villager profile=man name=villager
    life {
        patrol route=round
    }
}
";

pub(super) const ROUTES: &str = "format 1
map \"meadow\"
route round {
    stop at=bridge
    stop at=tree_1
}
";

/// The head of the small mission with these lines from line 11 on, before the order of its stages.
pub(super) fn head(more: &str) -> String {
    format!(
        "format 1
mission first version=1 {{
    title \"First\"
    about \"A first step.\"
    map \"meadow\"
    humans 1 1
    time-limit 60
    restarts 0
    start at=meadow_start
    difficulties normal
{more}    stages crossing
}}
"
    )
}

/// What breaks a rule in the small mission with these `facts` in its head and these `rules` in its one stage,
/// from line 3 on. The stage has a way out besides.
fn broken(facts: &str, rules: &str) -> Vec<String> {
    broken_with(facts, rules, &[])
}

/// The same with these files besides, or in place of others.
pub(super) fn broken_with(facts: &str, rules: &str, more: &[(&str, &str)]) -> Vec<String> {
    let sources = read(&texts_with(facts, rules, more), "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    faults(&sources, &Game)
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// The files of that mission.
pub(super) fn texts_with(facts: &str, rules: &str, more: &[(&str, &str)]) -> Texts {
    let mut texts = files();
    texts.remove("first/things.kdl");
    let way_out = "    on use=tree_1 prompt=\"Climb\" {\n        win\n    }";
    let stage = format!("format 1\nstage crossing {{\n{rules}\n{way_out}\n}}\n");
    for (path, text) in [
        ("shared/difficulty.kdl", DIFFICULTIES),
        ("maps/meadow/routes.kdl", ROUTES),
        ("first/mission.kdl", &head(facts)),
        ("first/cast.kdl", CAST),
        ("first/stages/crossing.kdl", &stage),
    ]
    .iter()
    .chain(more)
    {
        texts.insert((*path).to_owned(), (*text).to_owned());
    }
    texts
}

/// What the checker warns of in a mission with these files.
pub(super) fn warned_with(more: &[(&str, &str)]) -> Vec<String> {
    let mut texts = files();
    texts.remove("first/things.kdl");
    let stage = "format 1\nstage crossing {\n    on use=tree_1 prompt=\"Climb\" {\n        win\n    }\n}\n";
    let head = head("");
    let own = [
        ("shared/difficulty.kdl", DIFFICULTIES),
        ("maps/meadow/routes.kdl", ROUTES),
        ("first/mission.kdl", &*head),
        ("first/cast.kdl", CAST),
        ("first/stages/crossing.kdl", stage),
    ];
    for (path, text) in own.iter().chain(more) {
        texts.insert((*path).to_owned(), (*text).to_owned());
    }
    let sources = read(&texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    super::warnings(&sources).iter().map(ToString::to_string).collect()
}

/// What is told of a `condition`; None: it can go either way.
fn settled(condition: &str) -> Option<String> {
    let facts = "    fact lamp 0 min=0 max=1
    fact steps 0 min=0 max=1000
    variant way {
        option left {
        }
        option right {
        }
    }
";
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
        // The porter and two more: there is nobody else to be killed.
        ("killed(watch) >= 4", NEVER, ": killed(watch) is 0 to 3"),
        ("counted(watch) >= 4", NEVER, ": counted(watch) is 0 to 3"),
        ("counted(porter) == 2", NEVER, ": counted(porter) is 0 to 1"),
        ("left(guards) > 3", NEVER, ": left(guards) is 0 to 3"),
        // Nobody of the cast is on the players' side, and the match counts the player in it.
        ("alive(hamlet) > 1", NEVER, ": alive(hamlet) is 0 to 1"),
        ("alive(watch) < 0", NEVER, ": alive(watch) is 0 to 3"),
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
            ": alive(watch) is 0 to 3",
        ),
        (
            "near(bridge, porter) > 5 and near(bridge, porter) <= 5",
            NEVER,
            ": near(bridge, porter) is 0 or more",
        ),
        (
            "alive(watch) > 0 and alive(watch) < killed(watch) and killed(watch) < 2",
            NEVER,
            ": alive(watch) is 0 to 3; killed(watch) is 0 to 3",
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
            format!("{ask}\n    on use=porter if=\"lamp == 1\" {{\n        win\n    }}"),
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
fn a_letter_that_the_font_lacks_is_told() {
    let rules = "on entered {\nhint \"One jar \u{2192} the barn.|{n:watch} j\u{e4}rs.\"\n}";
    let told = "first/stages/crossing.kdl:4: the match screen's font has no '\u{e4}', '\u{2192}'";
    assert_eq!(broken("", rules), [told]);
    let looks = "format 1\nname villager \"Villag\u{e9}r\" faction=loners\nlook villager faction=loners role=camper wears=\"Pack-01\"\n";
    let told = "shared/looks.kdl:2: the match screen's font has no '\u{e9}'";
    assert_eq!(broken_with("", "", &[("shared/looks.kdl", looks)]), [told]);
}

#[test]
fn a_fact_that_players_read_is_asked() {
    let facts = "    fact lamps 0 min=0 max=3\n";
    let rules = "    on entered {\n        add lamps 1\n        hint \"One lamp.|{now:lamps} lamps.\"\n    }";
    assert_eq!(broken(facts, rules), [""; 0]);
}

#[test]
fn a_line_says_what_is_left_of_a_task_that_counts() {
    let rules = "goal light\non entered {\nhint \"One lamp.|{left:light} lamps.\"\n}";
    let told = |settings: &str| {
        let tasks =
            format!("format 1\nobjective light order=1{settings} {{\n    goal \"Light it\"\n}}\n");
        broken_with("", rules, &[("first/objectives.kdl", &tasks)])
    };
    assert_eq!(told(" count=2 counts=\"killed(watch)\""), [""; 0]);
    let nothing_left = "first/stages/crossing.kdl:5: {left:light}: the task 'light' does not count, so nothing of it is ever left";
    assert_eq!(told(""), [nothing_left]);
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
    let rules = format!("    goal light\n{rules}");
    assert_eq!(broken_with(facts, &rules, &files), [""; 0]);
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
    const PLACE: &str = "a checkpoint is the first step of the first 'on entered' of a stage or a chapter, which has no 'if', and stands nowhere else";
    const SAID: &str =
        "lines are said at one moment, for a rule takes no time: put them into do { }";
    const UNDER_IFS: &str = "lines, each under an 'if' of its own, can be said at one moment: write 'else' if only one of them can come, and put them into do { } if not";
    const BOTH_END: &str = "nothing may stand behind this 'if' and 'else': both end the mission";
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
            "enter=bridge_end again=5 from-now=#true",
            "hint \"Ring the bell.\"",
            vec![
                "3: from-now= beside again=: a rule that fires again never counts what was before"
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
            "enter=bridge_end",
            &format!(
                "if \"alive(watch) > 0\" {{\n{say}\n}}\nif \"alive(watch) == 0\" {{\n{say}\n}}"
            ),
            vec![format!("3: 2 {UNDER_IFS}")],
        ),
        (
            "enter=bridge_end",
            &format!(
                "if \"alive(watch) > 0\" {{\n{say}\n{say}\n}}\nif \"alive(watch) == 0\" {{\n{say}\n}}"
            ),
            vec![format!("3: 3 {SAID}")],
        ),
        (
            "enter=bridge_end",
            &format!("{say}\nif \"alive(watch) == 0\" {{\n{say}\n}}"),
            vec![format!("3: 2 {SAID}")],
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
            "if \"alive(watch) > 0\" {\nwin\n}\nelse {\nfail \"Too dark.\"\n}\nhint \"Ring the bell.\"",
            vec![format!("10: {BOTH_END}")],
        ),
        (
            "enter=bridge_end",
            "if \"alive(watch) > 0\" {\nif \"alive(watch) > 1\" {\nwin\n}\nelse {\nwin\n}\n}\nelse {\nwin\n}\nwin",
            vec![format!("15: {BOTH_END}")],
        ),
        (
            "enter=bridge_end",
            "if \"alive(watch) > 0\" {\nwin\n}\nelse {\n}\nhint \"Ring the bell.\"",
            vec![],
        ),
        (
            "enter=bridge_end",
            "if \"alive(watch) > 0\" {\n}\nelse {\nwin\n}\nhint \"Ring the bell.\"",
            vec![],
        ),
        (
            "enter=bridge_end",
            "do {\nwin\n}\nhint \"Ring the bell.\"",
            vec![],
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
fn a_target_that_no_fire_hurts_counts_no_damage() {
    let slip = "life= counts the damage of shots and blasts, and only work hurts this target: hurt-by=fire or hurt-by=both";
    for (values, is_right) in [
        ("life=300 hurt-by=fire model=drum", true),
        ("life=300 hurt-by=both model=drum", true),
        ("hurt-by=work", true),
        ("life=300 hurt-by=work", false),
        ("life=300", false),
    ] {
        let things =
            format!("format 1\ntarget drums at=\"bridge\" title=\"The drums\" lives=2 {values}\n");
        let rule = "on destroyed=drums {\nwin\n}";
        let told = (!is_right).then(|| format!("first/things.kdl:2: {slip}"));
        let files = [("first/things.kdl", &*things), ("shared/props.kdl", PROPS_WITH_A_BODY)];
        assert_eq!(
            broken_with("", rule, &files),
            Vec::from_iter(told),
            "{values}"
        );
    }
}

const PROPS_WITH_A_BODY: &str = "format 1\nprop drum target model=\"relay\"\nprop note find model=\"papers\"\n";

#[test]
fn a_thing_that_fire_hurts_is_shown_with_a_model_that_has_a_body() {
    let slip = "shots and blasts hurt this target, so the game shows it with a body: model= of a prop of the kind 'target'";
    for (values, is_right) in [
        ("life=300 hurt-by=fire model=drum", true),
        ("life=300 hurt-by=fire", false),
        ("life=300 hurt-by=both model=note", false),
        ("hurt-by=work", true),
    ] {
        let things = format!("format 1\ntarget drums at=\"bridge\" title=\"The drums\" lives=2 {values}\n");
        let files = [("first/things.kdl", &*things), ("shared/props.kdl", PROPS_WITH_A_BODY)];
        let told = broken_with("", "on destroyed=drums {\nwin\n}", &files);
        assert_eq!(told.iter().any(|fault| fault.ends_with(slip)), !is_right, "{values}: {told:?}");
    }
}

#[test]
fn work_is_not_ordered_at_a_thing_that_only_fire_hurts() {
    let slip = "work does not hurt this target, only shots and blasts do: hurt-by=both";
    let rule = "on enter=bridge_end {\norder watch {\nwreck target=drums seconds=4\n}\n}";
    for (values, is_right) in [("hurt-by=work", true), ("life=300 hurt-by=both", true), ("life=300 hurt-by=fire", false)] {
        let things = format!("format 1\ntarget drums at=\"bridge\" title=\"The drums\" lives=2 {values}\n");
        let files = [("first/things.kdl", &*things)];
        let told = broken_with("", rule, &files);
        assert_eq!(told.iter().any(|fault| fault.ends_with(slip)), !is_right, "{values}: {told:?}");
    }
}

#[test]
fn a_thing_that_fire_does_not_hurt_is_not_ordered_to_be_fired_at() {
    let slip = "shots and blasts do not hurt this target, only work does: seconds= on the order, or hurt-by=fire or hurt-by=both";
    let rule = "on enter=bridge_end {\norder watch {\nwreck target=drums\n}\n}";
    for (values, is_right) in [("life=300 hurt-by=fire", true), ("life=300 hurt-by=both", true), ("hurt-by=work", false)] {
        let things = format!("format 1\ntarget drums at=\"bridge\" title=\"The drums\" lives=2 {values}\n");
        let files = [("first/things.kdl", &*things)];
        let told = broken_with("", rule, &files);
        assert_eq!(told.iter().any(|fault| fault.ends_with(slip)), !is_right, "{values}: {told:?}");
    }
}

#[test]
fn a_blast_says_whether_it_hurts() {
    let slip = "a blast has range= and damage=, or it is harmless=#true: one of the two, for nothing is harmless by silence";
    for (values, is_clear) in [
        ("range=6 damage=80", true),
        ("range=6 damage=80 harmless=#false", true),
        ("harmless=#true", true),
        ("", false),
        ("harmless=#false", false),
        ("range=6", false),
        ("damage=80", false),
        ("range=6 damage=80 harmless=#true", false),
        ("range=6 harmless=#true", false),
    ] {
        let rule = format!("on entered {{\nblast at=bridge {values}\n}}");
        let told = (!is_clear).then(|| format!("first/stages/crossing.kdl:4: {slip}"));
        assert_eq!(broken("", &rule), Vec::from_iter(told), "{values}");
    }
}

#[test]
fn only_a_clock_that_can_stand_says_what_it_does_then() {
    let slip = |key| format!("{key}= without while=: a clock with no condition runs all the time");
    for (values, told) in [
        ("", vec![]),
        ("while=\"humans-in(bridge_end) >= 1\" paused=back", vec![]),
        (
            "while=\"humans-in(bridge_end) >= 1\" why=\"The oven is cold\"",
            vec![],
        ),
        ("paused=back", vec![slip("paused")]),
        (
            "why=\"The oven is cold\" paused=back",
            vec![slip("paused"), slip("why")],
        ),
    ] {
        let rule = format!("on entered {{\ntimer brew 5 {values}\n}}\non timer=brew {{\nwin\n}}");
        let told = told
            .iter()
            .map(|slip| format!("first/stages/crossing.kdl:4: {slip}"));
        assert_eq!(broken("", &rule), told.collect::<Vec<_>>(), "{values}");
    }
}

#[test]
fn every_line_of_a_clock_says_the_same_of_when_it_stands() {
    let slip = "first/stages/crossing.kdl:10: the clock 'brew' has another while= or why= at first/stages/crossing.kdl:4: \
                every line that starts a clock of one name says the same of it";
    let first = "while=\"humans-in(bridge_end) >= 1\" why=\"The oven is cold\"";
    for (second, told) in [
        (first, false),
        ("while=\"humans-in(bridge_end) == 1\" why=\"The oven is cold\"", true),
        ("while=\"humans-in(bridge_end) >= 1\"", true),
        ("", true),
    ] {
        let rule = format!(
            "on entered {{\ntimer brew 5 {first}\n}}\non timer=brew {{\nwin\n}}\n\
             on enter=bridge_end {{\ntimer brew 5 {second}\n}}"
        );
        let told = told.then(|| slip.to_owned());
        assert_eq!(broken("", &rule), Vec::from_iter(told), "{second}");
    }
}

#[test]
fn a_side_track_has_no_checkpoint() {
    let track = "format 1\ntrack side {\n    on entered {\n        checkpoint ford at=meadow_start\n    }\n}\n";
    let files = [("first/tracks/side.kdl", track)];
    let told = broken_with("", "on entered {\ntrack side on\n}", &files);
    let place = "a checkpoint is the first step of the first 'on entered' of a stage or a chapter, which has no 'if', and stands nowhere else";
    assert_eq!(told, [format!("first/tracks/side.kdl:4: {place}")]);
}

/// The stage `barn` with these lines, from line 3 on.
fn barn(lines: &str) -> String {
    format!("format 1\nstage barn {{\n{lines}\n}}\n")
}

#[test]
fn a_stage_has_its_place_in_the_order_and_a_way_out() {
    const TO_BARN: &str = "on enter=bridge_end {\ngoto barn\n}";
    const WIN: &str = "on enter=bridge_end {\nwin\n}";
    const NO_WAY: &str = "2: the stage 'barn' has no way out: no goto and no win";
    let of_barn = |told: &str| vec![format!("first/stages/barn.kdl:{told}")];
    let barn_in = |stages: &str, rules: &str, lines: &str| {
        let head = head("").replace("stages crossing", stages);
        let files = [
            ("first/mission.kdl", &*head),
            ("first/stages/barn.kdl", &barn(lines)),
        ];
        broken_with("", rules, &files)
    };
    let twice = head("").replace("stages crossing", "stages crossing crossing crossing");
    assert_eq!(
        broken_with("", "", &[("first/mission.kdl", &twice)]),
        ["first/mission.kdl:11: the stage 'crossing' stands twice in the order of the stages"]
    );
    assert_eq!(barn_in("stages crossing barn", TO_BARN, WIN), [""; 0]);
    assert_eq!(
        barn_in("stages crossing", TO_BARN, WIN),
        of_barn(
            "2: the stage 'barn' is missing in the order of the stages, in the head of the mission"
        )
    );
    assert_eq!(
        barn_in("stages crossing barn", "", WIN),
        of_barn("2: nothing uses the stage 'barn'")
    );
    let lost = "on enter=bridge_end {\nfail \"Too dark.\"\n}";
    assert_eq!(
        barn_in("stages crossing barn", TO_BARN, lost),
        of_barn(NO_WAY)
    );

    // The rules of its chapter are live in it.
    let head = head("").replace("stages crossing", "stages crossing barn");
    let in_a_chapter = |rules: &str| {
        let chapter = format!("format 1\nchapter mill {{\n{rules}\n}}\n");
        let files = [
            ("first/mission.kdl", &*head),
            ("first/stages/mill/barn.kdl", &barn(lost)),
            ("first/stages/mill/chapter.kdl", &chapter),
        ];
        broken_with("", TO_BARN, &files)
    };
    assert_eq!(in_a_chapter("on use=porter {\nwin\n}"), [""; 0]);
    let hint = "on use=porter {\nhint \"Ring the bell.\"\n}";
    assert_eq!(
        in_a_chapter(hint),
        [format!("first/stages/mill/barn.kdl:{NO_WAY}")]
    );
}

#[test]
fn no_wave_stands_in_a_stage_that_a_goto_leads_back_to() {
    const TO_BARN: &str = "on enter=bridge_end {\ngoto barn\n}";
    let cast = format!(
        "{CAST}group gang side=guards template=#true {{\n    mix look=villager profile=man name=villager share=1\n}}\n"
    );
    let head = head("").replace("stages crossing", "stages crossing barn");
    let told = |rules: &str, exit: &str, track: &str| {
        let barn = barn(&format!(
            "on entered {{\nwave gang count=1 from=\"bridge\" timing=now\n}}\non enter=bridge_end {{\n{exit}\n}}"
        ));
        let track = format!("format 1\ntrack side {{\n{track}\n}}\n");
        let mut files = vec![
            ("first/mission.kdl", &*head),
            ("first/cast.kdl", &*cast),
            ("first/stages/barn.kdl", &*barn),
        ];
        if rules.contains("track side on") {
            files.push(("first/tracks/side.kdl", &*track));
        }
        broken_with("", rules, &files)
    };
    let again = "first/stages/barn.kdl:4: a wave in the stage 'barn', which can be entered a second time: its men are in the mission once, so nobody would come then";
    assert_eq!(told(TO_BARN, "win", ""), [""; 0]);
    assert_eq!(told(TO_BARN, "goto crossing", ""), [again]);
    // What runs beside every stage leads back too.
    let back = "on shot=bridge_end {\ngoto barn\n}";
    let start = format!("{TO_BARN}\non entered {{\ntrack side on\n}}");
    assert_eq!(told(&start, "win", back), [""; 0]);
    let start = "on entered {\ntrack side on\n}";
    assert_eq!(told(start, "goto crossing", back), [again]);

    // A death that the story answers with a stage leads there, too.
    let porter = "    character porter name=villager look=villager profile=man";
    let needed = cast.replace(
        porter,
        &format!("{porter} {{\n        needed if-dead=barn\n    }}"),
    );
    let barn = barn(
        "on entered {\nwave gang count=1 from=\"bridge\" timing=now\n}\non enter=bridge_end {\ngoto crossing\n}",
    );
    let files = [
        ("first/mission.kdl", &*head),
        ("first/cast.kdl", &*needed),
        ("first/stages/barn.kdl", &*barn),
    ];
    // He dies once, so a stage that only his death leads to is entered once, also with a way back from it.
    assert_eq!(broken_with("", "", &files), [""; 0]);
    let to_barn = "on enter=bridge_end {\ngoto barn\n}";
    assert_eq!(broken_with("", to_barn, &files), [again]);
}

/// A chapter's rules are fresh only when the story comes into it anew, so a way between two of its own stages sends its
/// wave once, and a way out of it and back twice.
#[test]
fn a_wave_of_a_chapter_is_refused_only_if_the_story_can_come_back_into_it() {
    let cast = format!(
        "{CAST}group gang side=guards template=#true {{\n    mix look=villager profile=man name=villager share=1\n}}\n"
    );
    let head = head("").replace("stages crossing", "stages crossing barn loft");
    let chapter = "format 1\nchapter mill {\n    on entered {\n        wave gang count=1 from=\"bridge\" timing=now\n    }\n}\n";
    let told = |from_loft: &str| {
        let barn = barn("on enter=bridge_end {\ngoto loft\n}");
        let loft = format!("format 1\nstage loft {{\non enter=bridge_end {{\n{from_loft}\n}}\n}}\n");
        let files = [
            ("first/mission.kdl", &*head),
            ("first/cast.kdl", &*cast),
            ("first/stages/mill/chapter.kdl", chapter),
            ("first/stages/mill/barn.kdl", &*barn),
            ("first/stages/mill/loft.kdl", &*loft),
        ];
        broken_with("", "on enter=bridge_end {\ngoto barn\n}", &files)
    };
    let again = "first/stages/mill/chapter.kdl:4: a wave in the chapter 'mill', which can be entered a second time: its men are in the mission once, so nobody would come then";
    assert_eq!(told("win"), [""; 0]);
    assert_eq!(told("goto barn"), [""; 0]);
    assert_eq!(told("goto crossing"), [again]);
}

#[test]
fn a_talk_leads_on_from_the_stages_that_open_it() {
    let talk = "format 1\ntalk ask with=porter {\n    topic oven \"The oven?\" {\n        goto barn\n    }\n    leave \"Bye.\"\n}\n";
    let cast = format!(
        "{CAST}group gang side=guards template=#true {{\n    mix look=villager profile=man name=villager share=1\n}}\n"
    );
    let head = head("").replace("stages crossing", "stages crossing barn end");
    let told = |opened_in_the_end: bool| {
        let open = "on use=porter again=0 {\ntalk ask\n}";
        let (here, there) = if opened_in_the_end {
            ("on enter=bridge_end {\ngoto barn\n}", open)
        } else {
            (open, "")
        };
        let barn = barn(
            "on entered {\nwave gang count=1 from=\"bridge\" timing=now\n}\non enter=bridge_end {\ngoto end\n}",
        );
        let end = format!("format 1\nstage end {{\n{there}\non enter=glade {{\nwin\n}}\n}}\n");
        let areas = "format 1\nmap \"meadow\"\narea bridge_end circle at=bridge r=5\narea glade circle at=tree_1 r=5\n";
        let files = [
            ("first/mission.kdl", &*head),
            ("first/cast.kdl", &*cast),
            ("first/stages/barn.kdl", &*barn),
            ("first/stages/end.kdl", &*end),
            ("first/talks/ask.kdl", talk),
            ("maps/meadow/areas.kdl", areas),
        ];
        broken_with("", here, &files)
    };
    assert_eq!(told(false), [""; 0]);
    let again = "first/stages/barn.kdl:4: a wave in the stage 'barn', which can be entered a second time: its men are in the mission once, so nobody would come then";
    assert_eq!(told(true), [again]);

    // A scene that a step of the last stage plays by the name of what is drawn.
    let draw = "    variant way {
        option left {
            let midday noon
        }
        option right {
            let midday noon
        }
    }
    stages crossing barn end";
    let drawn = head.replace("    stages crossing barn end", draw);
    let scene = "format 1\nscene noon {\n    on-dead goto=barn\n}\n";
    let barn = barn(
        "on entered {\nwave gang count=1 from=\"bridge\" timing=now\n}\non enter=bridge_end {\ngoto end\n}",
    );
    let end = "format 1\nstage end {\non use=porter {\nplay midday\n}\non use=bridge prompt=\"Go\" {\nwin\n}\n}\n";
    let files = [
        ("first/mission.kdl", &*drawn),
        ("first/cast.kdl", &*cast),
        ("first/stages/barn.kdl", &*barn),
        ("first/stages/end.kdl", end),
        ("first/scenes/noon.kdl", scene),
    ];
    let to_barn = "on enter=bridge_end {\ngoto barn\n}";
    assert_eq!(broken_with("", to_barn, &files), [again]);
}

#[test]
fn a_task_that_is_shown_ends_and_one_that_ends_was_shown() {
    const SHOW: &str = "on entered {\nobjective show light\n}";
    const DONE: &str = "on enter=bridge_end {\nobjective done light\n}";
    const FAILED: &str = "on enter=bridge_end {\nobjective failed light\n}";
    let told = |settings: &str, rules: &str| {
        let tasks =
            format!("format 1\nobjective light order=1{settings} {{\n    goal \"Light it\"\n}}\n");
        broken_with("", rules, &[("first/objectives.kdl", &tasks)])
    };
    let never_ends = "the task 'light' is shown, and no step ever ticks or fails it: a win ticks the present goal alone";
    let never_shown = "the task 'light' is ticked or failed, and nothing ever shows it";
    let of_the_stage = |line, told| vec![format!("first/stages/crossing.kdl:{line}: {told}")];
    assert_eq!(told("", &format!("{SHOW}\n{DONE}")), [""; 0]);
    assert_eq!(told("", &format!("{SHOW}\n{FAILED}")), [""; 0]);
    assert_eq!(told("", SHOW), of_the_stage(4, never_ends));
    assert_eq!(told("", DONE), of_the_stage(4, never_shown));
    assert_eq!(told("", FAILED), of_the_stage(4, never_shown));
    // It counts, or a win ticks it.
    assert_eq!(told(" count=1 counts=\"killed(watch)\"", SHOW), [""; 0]);
    assert_eq!(told(" optional=#true at-win=done", SHOW), [""; 0]);
    // What a task says of its own count and end has to go together.
    let ends = format!("{SHOW}\n{DONE}");
    let in_the_list = |told: &str| vec![format!("first/objectives.kdl:2: the task 'light'{told}")];
    let half = ": count= and counts= stand together, the number and what is counted";
    assert_eq!(told(" count=1", &ends), in_the_list(half));
    assert_eq!(told(" counts=\"killed(watch)\"", &ends), in_the_list(half));
    let of_nothing = ": per-player= adds to count=, and the task counts nothing";
    assert_eq!(told(" per-player=1", &ends), in_the_list(of_nothing));
    let at_win = ": at-win= is for an optional task, and a win ticks the present goal anyway";
    assert_eq!(told(" at-win=done", &ends), in_the_list(at_win));
    let reason = "objective done light why=\"Out.\"";
    let unheard = "the task 'light': why= is shown of a failed task alone";
    assert_eq!(
        told("", &format!("{SHOW}\non enter=bridge_end {{\n{reason}\n}}")),
        of_the_stage(7, unheard)
    );
    let two = "format 1\nobjective light order=1 {\n    goal \"Light it\"\n    text \"a\"\n    text \"b\"\n}\n";
    let files = [("first/objectives.kdl", two)];
    assert_eq!(broken_with("", &ends, &files), in_the_list(" has two texts, and Tab shows one"));
    // Texts told apart by places cover the places of the task's thing, and no other.
    let paper = "format 1\nthing paper document at=\"tree_1 bridge\" title=\"A letter\" task=light {\n    page \"Yes.\"\n}\n";
    let told_of = |paper: &str, texts: &str| {
        let tasks = format!("format 1\nobjective light order=1 {{\n    goal \"Light it\"\n{texts}}}\n");
        broken_with("", &ends, &[("first/objectives.kdl", &tasks), ("first/things.kdl", paper)])
    };
    let [by_tree, by_bridge] = ["tree_1", "bridge"].map(|point| format!("    text \"Look.\" at={point}\n"));
    assert_eq!(told_of(paper, &format!("{by_tree}{by_bridge}")), [""; 0]);
    let untold = ": its thing can lie at 'bridge', and it has no text for that: text .. at=bridge";
    assert_eq!(told_of(paper, &by_tree), in_the_list(untold));
    assert_eq!(told_of(paper, &format!("{by_tree}    text \"Look.\"\n")), [""; 0], "the plain one stands for the other place");
    let elsewhere = ": no thing of this task can lie at 'bridge', so this text is never shown";
    let tree_alone = paper.replace("tree_1 bridge", "tree_1");
    assert_eq!(told_of(&tree_alone, &format!("{by_tree}{by_bridge}")), in_the_list(elsewhere));
    // The goal of a stage is shown with it, and ends when this stage wins.
    assert_eq!(told("", &format!("goal light\n{SHOW}")), [""; 0]);
    assert_eq!(told("", &format!("goal light\n{DONE}")), [""; 0]);
    let head = head("").replace("stages crossing", "stages crossing barn");
    let tasks = "format 1\nobjective light order=1 {\n    goal \"Light it\"\n}\n";
    let files = [
        ("first/mission.kdl", &*head),
        ("first/objectives.kdl", tasks),
        (
            "first/stages/barn.kdl",
            &barn("goal light\non enter=bridge_end {\ngoto crossing\n}"),
        ),
    ];
    let rules = format!("{SHOW}\non enter=bridge_end {{\ngoto barn\n}}");
    assert_eq!(broken_with("", &rules, &files), of_the_stage(4, never_ends));
}

#[test]
fn two_tasks_do_not_share_a_place() {
    let tasks = "format 1
objective light order=1 {
    goal \"Light the lamp\"
}
objective ring order=1 {
    goal \"Ring the bell\"
}
";
    let rules = "on entered {
objective show light
objective show ring
objective done light
objective done ring
}";
    assert_eq!(
        broken_with("", rules, &[("first/objectives.kdl", tasks)]),
        [
            "first/objectives.kdl:5: the tasks 'light' and 'ring' have the same order=, and Tab lists them by it"
        ]
    );
}

#[test]
fn rules_do_not_come_in_each_others_way() {
    let first = "first/stages/crossing.kdl:3";
    let twice = || format!("6: this rule stands twice (first at {first})");
    let both = || {
        format!(
            "6: this rule and the one at {first} come on one event, and both leave the stage: the last one wins. A fork is one rule with 'if' and 'else'"
        )
    };
    let speak = || {
        format!(
            "6: this rule and the one at {first} come on one event, and both say a line at once: players read the last one alone. Say both in one do {{ }}, or part the two with if="
        )
    };
    let clock = || {
        format!(
            "6: the clock 'brew' is started again and again at {first}, and this rule comes once: say again=0"
        )
    };
    let once = || {
        "3: this rule opens the talk 'buy' once, and a talk can be left: after that nothing opens it. Say again=0".to_owned()
    };
    let hint = "hint \"Ring the bell.\"";
    let (come, stop) = ("say porter \"Come.\"", "say porter \"Stay on the bridge.\"");
    for (one, other, told) in [
        (
            ("enter=bridge_end", hint),
            ("enter=bridge_end", hint),
            vec![twice()],
        ),
        (
            ("enter=bridge_end", hint),
            ("enter=bridge_end", "hint \"Noon.\""),
            vec![],
        ),
        (
            ("enter=bridge_end", "win"),
            ("enter=bridge_end", "goto crossing"),
            vec![both()],
        ),
        (
            ("enter=bridge_end", "fail \"Too late.\""),
            ("enter=bridge_end", "goto crossing"),
            vec![both()],
        ),
        (
            ("use=bridge prompt=\"Go in\"", "win"),
            ("use=bridge prompt=\"Go on\"", "goto crossing"),
            vec![both()],
        ),
        (
            ("enter=bridge_end", "win"),
            ("enter=bridge_end", hint),
            vec![],
        ),
        (
            ("enter=bridge_end", hint),
            ("enter=bridge_end", "win"),
            vec![],
        ),
        (
            ("enter=bridge_end", "win"),
            ("use=porter", "goto crossing"),
            vec![],
        ),
        (
            ("enter=bridge_end", "win"),
            ("enter=bridge_end who=porter", "goto crossing"),
            vec![],
        ),
        (
            ("enter=bridge_end if=\"alive(watch) > 1\"", "win"),
            ("enter=bridge_end if=\"alive(watch) <= 1\"", "goto crossing"),
            vec![],
        ),
        (
            ("enter=bridge_end if=\"alive(watch) > 1\"", "win"),
            ("enter=bridge_end if=\"alive(watch) <= 2\"", "goto crossing"),
            vec![both()],
        ),
        (
            ("enter=bridge_end if=\"alive(watch) > 1\"", "win"),
            ("enter=bridge_end", "goto crossing"),
            vec![both()],
        ),
        (
            ("enter=bridge_end", come),
            ("enter=bridge_end", stop),
            vec![speak()],
        ),
        (("enter=bridge_end", come), ("use=porter", stop), vec![]),
        (
            ("enter=bridge_end if=\"alive(watch) > 1\"", come),
            ("enter=bridge_end if=\"alive(watch) <= 1\"", stop),
            vec![],
        ),
        // Two seconds later.
        (
            ("enter=bridge_end", come),
            (
                "enter=bridge_end",
                "do {\nwait 2\nsay porter \"Stay on the bridge.\"\n}",
            ),
            vec![],
        ),
        (
            ("enter=bridge_end again=5", "timer brew 5"),
            ("timer=brew", hint),
            vec![clock()],
        ),
        (
            ("enter=bridge_end again=5", "timer brew 5"),
            ("timer=brew again=0", hint),
            vec![],
        ),
        (
            ("enter=bridge_end", "timer brew 5"),
            ("timer=brew", hint),
            vec![],
        ),
        // Another clock.
        (
            ("enter=bridge_end again=5", "timer ring 5"),
            ("timer=brew", "timer brew 5"),
            vec![],
        ),
        (("use=porter", "talk buy"), ("entered", hint), vec![once()]),
        (
            ("use=porter again=0", "talk buy"),
            ("entered", hint),
            vec![],
        ),
        (("enter=bridge_end", "talk buy"), ("entered", hint), vec![]),
    ] {
        let rule = |(on, step)| format!("on {on} {{\n{step}\n}}");
        let rules = format!("{}\n{}", rule(one), rule(other));
        let talk = (
            "first/talks/buy.kdl",
            "format 1\ntalk buy with=porter {\n    leave \"Goodbye.\"\n}\n",
        );
        let files = if rules.contains("talk buy") {
            vec![talk]
        } else {
            vec![]
        };
        let told: Vec<_> = told
            .iter()
            .map(|told| format!("first/stages/crossing.kdl:{told}"))
            .collect();
        assert_eq!(broken_with("", &rules, &files), told, "{rules}");
    }
}

#[test]
fn a_rule_of_a_chapter_meets_those_of_its_stages() {
    let head = head("").replace("stages crossing", "stages crossing barn");
    let win = "on enter=bridge_end {\nwin\n}";
    let chapter = |rules: &str| {
        let chapter = format!("format 1\nchapter mill {{\n{rules}\n}}\n");
        let files = [
            ("first/mission.kdl", &*head),
            (
                "first/stages/mill/barn.kdl",
                &barn("on enter=bridge_end {\ngoto crossing\n}"),
            ),
            ("first/stages/mill/chapter.kdl", &chapter),
        ];
        broken_with("", "on use=porter {\ngoto barn\n}", &files)
    };
    let told = "first/stages/mill/chapter.kdl:3: this rule and the one at first/stages/mill/barn.kdl:3 come on one event, and both leave the stage: the last one wins. A fork is one rule with 'if' and 'else'";
    assert_eq!(chapter(win), [told]);
    assert_eq!(chapter("on use=porter {\nwin\n}"), [""; 0]);
}

/// By the option that is drawn 'near' is the bridge's end or the glade, and 'far' the other one.
#[test]
fn two_names_for_one_place_are_one_event() {
    let head = "    variant way {
        option left {
            let near bridge_end
            let far glade
        }
        option right {
            let near glade
            let far bridge_end
        }
    }
";
    let areas = "format 1
map \"meadow\"
area bridge_end circle at=bridge r=5
area glade circle at=tree_1 r=5
";
    let told = |one: &str, other: &str| {
        let hint = |area: &str| format!("on enter={area} {{\nhint \"There.\"\n}}");
        let rules = format!(
            "on enter={one} {{\nwin\n}}\non enter={other} {{\ngoto crossing\n}}\n{}\n{}",
            hint("near"),
            hint("far"),
        );
        broken_with(head, &rules, &[("maps/meadow/areas.kdl", areas)])
    };
    let both = "first/stages/crossing.kdl:6: this rule and the one at first/stages/crossing.kdl:3 come on one event, and both leave the stage: the last one wins. A fork is one rule with 'if' and 'else'";
    assert_eq!(told("near", "bridge_end"), [both]);
    assert_eq!(told("near", "far"), [""; 0]);
}

#[test]
fn one_side_of_the_cast_is_the_players_own() {
    let told = |sides: &str| {
        let cast = format!("format 1\n{sides}\n");
        broken_with("", "", &[("first/cast.kdl", &cast)])
    };
    assert_eq!(told("side hamlet with-players=#true\nside guards"), [""; 0]);
    let none = "first/mission.kdl:2: no side of the cast is the players' own: one of them needs with-players=#true";
    assert_eq!(told("side hamlet\nside guards"), [none]);
    let two =
        "first/cast.kdl:3: the players have a side already, at line 2: only one can be their own";
    let sides = "side hamlet with-players=#true\nside guards with-players=#true";
    assert_eq!(told(sides), [two]);
}

#[test]
fn a_cast_has_no_more_sides_than_a_trap_can_spare() {
    let told = |others: usize| {
        let others = (1..=others).map(|side| format!("side guards_{side}\n"));
        let sides = format!(
            "side hamlet with-players=#true\n{}",
            others.collect::<String>()
        );
        broken_with("", "", &[("first/cast.kdl", &format!("format 1\n{sides}"))])
    };
    assert_eq!(told(7), [""; 0]);
    let slip = "first/cast.kdl:10: no room for the side 'guards_8': the cast has 10, and a mission has 8 at the most, the players' own among them";
    assert_eq!(told(9), [slip]);
}

#[test]
fn a_clock_of_another_stage_is_another_clock() {
    let head = head("").replace("stages crossing", "stages crossing barn");
    let own = "on entered {\ntimer brew 5\n}\non timer=brew {\nwin\n}";
    let files = [
        ("first/mission.kdl", &*head),
        ("first/stages/barn.kdl", &barn(own)),
    ];
    let again = "on use=porter again=5 {\ntimer brew 5\n}\non enter=bridge_end {\ngoto barn\n}";
    assert_eq!(broken_with("", again, &files), [""; 0]);
}

/// What is told of a talk with these two topics' conditions and this condition of its job; "" for none.
fn gated(price: &str, more: &str, job: &str) -> Vec<String> {
    let gate = |condition: &str| match condition {
        "" => String::new(),
        condition => format!(" if=\"{condition}\""),
    };
    let [price, more, job] = [price, more, job].map(gate);
    let talk = format!(
        "format 1
talk buy with=porter {{
    topic price \"What is it?\"{price} {{
    }}
    topic more \"And then?\"{more} {{
    }}
    job work \"And now?\"{job} {{
        brief {{
        }}
        start \"Go.\" {{
        }}
        back \"Wait.\"
    }}
    leave \"Goodbye.\"
}}
"
    );
    let rules = "on enter=bridge_end {\ntalk buy\n}";
    broken_with("", rules, &[("first/talks/buy.kdl", &talk)])
}

fn never_shown(line: u32, question: &str, waits_for: &str) -> String {
    format!(
        "first/talks/buy.kdl:{line}: '{question}' is never in the list: its if= waits for '{waits_for}', which nobody can ask before it"
    )
}

#[test]
fn a_question_that_no_list_can_show_is_refused() {
    assert_eq!(gated("", "asked(price) == 1", "asked(more) == 1"), [""; 0]);
    assert_eq!(gated("", "asked(more) == 0", ""), [""; 0]);
    assert_eq!(gated("", "asked(more) == 1", ""), [never_shown(5, "more", "more")]);
    assert_eq!(
        gated("", "asked(price) == 1 and asked(more) > 0", ""),
        [never_shown(5, "more", "more")]
    );
    let never = "first/talks/buy.kdl:5: the condition \"asked(price) == 2\" can never hold: asked(price) is 0 to 1";
    assert_eq!(gated("", "asked(price) == 2", ""), [never]);
}

#[test]
fn a_job_waits_only_for_what_can_be_asked() {
    // Each of the two waits for the other, so neither comes, and the job behind them never does.
    assert_eq!(
        gated("asked(more) == 1", "asked(price) == 1", "asked(more) == 1"),
        [
            never_shown(3, "price", "more"),
            never_shown(5, "more", "price"),
            never_shown(7, "work", "more"),
        ]
    );
    // A job is taken on, never asked: nothing can wait for it.
    assert_eq!(gated("", "asked(work) == 1", ""), [never_shown(5, "more", "work")]);
}

#[test]
fn asking_never_takes_the_job_out_of_the_list_for_good() {
    let shut = "first/talks/buy.kdl:7: once 'more' is asked the job 'work' is out of the list for good, and the talk has no way on: a job's if= waits for questions, it does not end with them";
    assert_eq!(gated("", "", "asked(more) == 0"), [shut]);
    assert_eq!(gated("", "", "asked(more) == 0 or asked(price) == 1"), [""; 0]);
    assert_eq!(gated("", "asked(price) == 0", ""), [""; 0]);
}

#[test]
fn what_a_mission_gives_a_name_to_it_uses() {
    let variant = "    variant way {
        option left {
            let mark bridge
        }
        option right {
            let mark tree_1
        }
    }
";
    let hint = "hint \"Ring the bell.\"";
    let file = |path, text| Some((path, text));
    for (facts, more, step, told) in [
        (variant, None, "marker at=mark label=\"Here\"", None),
        (
            variant,
            None,
            hint,
            Some("first/mission.kdl:13: nothing uses the alias 'mark'"),
        ),
        (
            "    variant way {\n        option left {\n        }\n    }\n",
            None,
            hint,
            Some("first/mission.kdl:11: nothing uses the variant 'way'"),
        ),
        (
            "",
            file(
                "first/talks/buy.kdl",
                "format 1\ntalk buy with=porter {\n    leave \"Goodbye.\"\n}\n",
            ),
            hint,
            Some("first/talks/buy.kdl:2: nothing uses the talk 'buy'"),
        ),
        (
            "",
            file("first/scenes/noon.kdl", "format 1\nscene noon {\n}\n"),
            hint,
            Some("first/scenes/noon.kdl:2: nothing uses the scene 'noon'"),
        ),
        (
            "",
            file("first/scenes/noon.kdl", "format 1\nscene noon {\n}\n"),
            "play noon",
            None,
        ),
        (
            "",
            file("first/tracks/side.kdl", "format 1\ntrack side {\n}\n"),
            hint,
            Some("first/tracks/side.kdl:2: nothing uses the track 'side'"),
        ),
        (
            "",
            file(
                "first/objectives.kdl",
                "format 1\nobjective light order=1 {\n    goal \"Light it\"\n}\n",
            ),
            hint,
            Some("first/objectives.kdl:2: nothing uses the objective 'light'"),
        ),
    ] {
        let rules = format!("on enter=bridge_end {{\n{step}\n}}");
        let more: Vec<_> = more.into_iter().collect();
        let told: Vec<_> = told.into_iter().collect();
        assert_eq!(broken_with(facts, &rules, &more), told, "{step} {more:?}");
    }
    // A condition uses what it asks about, a test does not.
    let talk = (
        "first/talks/buy.kdl",
        "format 1\ntalk buy with=porter {\n    leave \"Goodbye.\"\n}\n",
    );
    let trial = "format 1\ntest run humans=1 {\n    expect holds=\"variant(way) == left\"\n}\n";
    let variant = "    variant way {\n        option left {\n        }\n        option right {\n        }\n    }\n";
    let asks = "on enter=bridge_end if=\"variant(way) == left\" {\ntalk buy\n}";
    assert_eq!(broken_with(variant, asks, &[talk]), [""; 0]);
    assert_eq!(
        broken_with(variant, "", &[("first/tests/run.kdl", trial)]),
        ["first/mission.kdl:11: nothing uses the variant 'way'"]
    );
}

#[test]
fn only_a_prop_in_the_hand_is_left_lying() {
    let slip = "shared/props.kdl:2: lies= is the model that is left lying of a prop in the hand, and only a prop of the kind 'hand' is ever there";
    for (kind, slips) in [
        ("hand", vec![]),
        ("carried", vec![slip]),
        ("find", vec![slip]),
    ] {
        let props = format!("format 1\nprop bottle {kind} model=\"bottle\" lies=\"bottle\"\n");
        assert_eq!(
            broken_with("", "", &[("shared/props.kdl", &props)]),
            slips,
            "{kind}"
        );
    }
}

#[test]
fn a_death_that_loses_the_mission_has_its_line() {
    let told = |needed: &str| {
        let person = "character porter name=villager look=villager profile=man";
        let cast = CAST.replace(person, &format!("{person} {{\nneeded {needed}\n}}"));
        broken_with("", "", &[("first/cast.kdl", &cast)])
    };
    let why = "why=\"The porter is dead.\"";
    let none = "first/cast.kdl:6: this death can lose the mission, so it needs why=, the line that players read then";
    for word in ["restart", "fail"] {
        assert_eq!(told(&format!("if-dead={word}")), [none], "{word}");
        assert_eq!(told(&format!("if-dead={word} {why}")), [""; 0], "{word}");
    }
    let idle = "first/cast.kdl:6: why= is what players read when the mission is lost, and after this death it goes on in a stage";
    assert_eq!(told("if-dead=crossing"), [""; 0]);
    assert_eq!(told(&format!("if-dead=crossing {why}")), [idle]);
}

#[test]
fn a_template_group_has_a_mix_and_nobody_of_its_own() {
    let group = |settings: &str, people: &str| {
        let cast = format!(
            "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
    characters 1 look=villager profile=man name=villager
    life {{
        patrol route=round
    }}
}}
group raiders side=guards{settings} {{
{people}
}}
"
        );
        broken_with("", "", &[("first/cast.kdl", &cast)])
    };
    let mix = "    mix look=villager profile=man name=villager share=1";
    let men = "    characters 2 look=villager profile=man name=villager";
    let life = "    life {\n        patrol route=round\n    }";
    assert_eq!(group(" template=#true", mix), [""; 0]);
    let slip = |told: &str| vec![format!("first/cast.kdl:10: {told}")];
    let people =
        "the template group 'raiders' has nobody of its own: waves make its people, from its mix";
    assert_eq!(
        group(" template=#true", &format!("{mix}\n{men}")),
        slip(people)
    );
    let no_template =
        "mix is the people of a template group, and 'raiders' is none: it needs template=#true";
    assert_eq!(
        group("", &format!("{men}\n{life}\n{mix}")),
        slip(no_template)
    );
    let cast = format!(
        "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
{men}
    life {{
        patrol route=round
    }}
}}
"
    );
    let rule = "on entered {\nwave watch count=1 from=\"bridge\" timing=now\n}";
    let none = "first/stages/crossing.kdl:4: a wave brings new people of a template group with a mix, and 'watch' has none";
    assert_eq!(broken_with("", rule, &[("first/cast.kdl", &cast)]), [none]);
}

#[test]
fn a_wave_names_its_group_itself() {
    let template = |name: &str| {
        format!(
            "group {name} side=guards template=#true {{
    mix look=villager profile=man name=villager share=1
}}
"
        )
    };
    let cast = format!(
        "format 1
side hamlet with-players=#true
side guards
{}{}",
        template("raiders"),
        template("hunters")
    );
    let head = "    variant way {
        option left {
            let herd raiders
        }
        option right {
            let herd hunters
        }
    }
";
    let told = |group: &str| {
        let rule = format!("on entered {{\nwave {group} count=1 from=\"bridge\" timing=now\n}}");
        broken_with(head, &rule, &[("first/cast.kdl", &cast)])
    };
    // Named itself, the wave says nothing: the alias of this head is then what nothing uses.
    assert_eq!(
        told("raiders"),
        ["first/mission.kdl:13: nothing uses the alias 'herd'"]
    );
    let slip = "first/stages/crossing.kdl:4: a wave names its group itself: 'herd' is an alias, and how many men a match has stands before anything is drawn";
    assert_eq!(told("herd"), [slip]);
}

#[test]
fn a_wave_is_not_in_a_part_of_a_talk_that_is_said_again() {
    let cast = "format 1
side hamlet with-players=#true
side guards
group raiders side=guards template=#true {
    mix look=villager profile=man name=villager share=1
}
group watch side=hamlet {
    character porter name=villager look=villager profile=man {
        starts at=bridge
    }
}
";
    let wave = "wave raiders count=1 from=\"bridge\" timing=now";
    let told = |part: &str| {
        let talk = format!(
            "format 1
talk buy with=porter {{
    {part}
}}
"
        );
        let files = [("first/cast.kdl", cast), ("first/talks/buy.kdl", &talk)];
        broken_with("", "on use=porter {\ntalk buy\n}", &files)
    };
    let slip = "this part of a talk can be said again, and a wave comes once: its men are in the cast once";
    let parting = "leave \"Bye.\"";
    for again in [
        format!("greet {{\n{wave}\n}}\n    {parting}"),
        format!("leave \"Bye.\" {{\n{wave}\n}}"),
        format!("topic who \"Who?\" repeat=#true {{\n{wave}\n}}\n    {parting}"),
        format!("cleanup {{\n{wave}\n}}\n    {parting}"),
    ] {
        let faults = told(&again);
        assert!(
            faults.iter().any(|fault| fault.ends_with(slip)),
            "{again}: {faults:?}"
        );
    }
    let once = format!("topic who \"Who?\" {{\n{wave}\n}}\n    {parting}");
    assert!(!told(&once).iter().any(|fault| fault.ends_with(slip)));
}

#[test]
fn a_test_is_for_a_match_that_the_mission_takes() {
    let trial = |humans: i64| {
        let test = format!("format 1\ntest run humans={humans} {{\n    expect result=won\n}}\n");
        broken_with("", "", &[("first/tests/run.kdl", &test)])
    };
    assert_eq!(trial(1), [""; 0]);
    let told = "first/tests/run.kdl:2: a test with humans=2, and the mission takes 1 to 1 players";
    assert_eq!(trial(2), [told]);
}

#[test]
fn what_the_screen_holds_is_asked_of_every_language() {
    let talk = |label: &str| {
        format!(
            "on entered {{\ndo {{\nask toll porter \"Who pays?\" vote=#true no-result=pay {{\nanswer pay \"{label}\" {{\n}}\nanswer stay \"No.\" {{\n}}\n}}\n}}\n}}"
        )
    };
    let long = "e".repeat(41);
    let table = format!("english\tstate\ttext\tnote\nI pay.\tmachine\t{long}\n");
    let files = [("first/text/de.tsv", &*table)];
    let told = broken_with("", &talk("I pay."), &files);
    let slip = "first/stages/crossing.kdl:6: in the lines of de: 41 letters, and the screen holds 40 in an answer that is voted on";
    assert_eq!(told, [slip]);
    // What is too long in English is told once.
    let told = broken_with("", &talk(&long), &[]);
    let slip = "first/stages/crossing.kdl:6: 41 letters, and the screen holds 40 in an answer that is voted on";
    assert_eq!(told, [slip]);
}

/// On one way through a rule there is at most one goto, win or fail.
#[test]
fn a_second_end_on_the_same_way_is_refused() {
    let rule = |steps: &str| broken("", &format!("    on enter=bridge_end {{\n{steps}\n    }}"));
    let way = "if \"foes-in(bridge_end) > 0\" {\n win\n }";
    let second = "a second goto, win or fail on one way through this rule: the first may already have been taken (one in an \
                  `if` and one in its `else` are two ways)";
    assert_eq!(
        rule(&format!("{way}\n win")),
        [format!("first/stages/crossing.kdl:7: {second}")]
    );
    assert_eq!(rule(&format!("{way}\n else {{\n win\n }}")), [""; 0]);
    assert_eq!(rule(&format!("{way}\n hint \"On.\"")), [""; 0]);

    // Only one answer is taken.
    let answers = |one: &str, other: &str| ask(&format!("{one}\n"), &format!("{other}\n"));
    assert_eq!(rule(&answers("win", "fail \"No.\"")), [""; 0]);
    let after = rule(&answers("win", "fail \"No.\"").replace("do {", "do {\nwin"));
    let behind = "first/stages/crossing.kdl:6: nothing may stand behind 'win': the mission is over"
        .to_owned();
    let [pay, stay] = [8, 11].map(|line| format!("first/stages/crossing.kdl:{line}: {second}"));
    assert_eq!(after, [behind, pay, stay]);
    // After a timeout that ends the mission nothing follows; one that goes on elsewhere leaves the steps behind it.
    let waits = |late: &str| {
        format!(
            "do {{\nuntil \"foes-in(bridge_end) == 0\" timeout=5 {{\non-timeout {{\n{late}\n}}\n}}\nwin\n}}"
        )
    };
    assert_eq!(rule(&waits("fail \"Too slow.\"")), [""; 0]);
    assert_eq!(
        rule(&waits("goto crossing")),
        [format!("first/stages/crossing.kdl:10: {second}")]
    );
}

/// A sequence that asks, with what each of the two answers does.
fn ask(pay: &str, stay: &str) -> String {
    format!(
        "do {{\nask toll porter \"Do you pay?\" vote=#false no-result=stay {{\nanswer pay \"Yes.\" {{\n{pay}}}\nanswer stay \"No.\" {{\n{stay}}}\n}}\n}}"
    )
}

/// What the checker warns of in a mission with this stage "barn" behind the stage "crossing".
fn warned(barn: &str) -> Vec<String> {
    warned_in_barn("", barn, &[])
}

/// The same with these lines in the mission's head, and these files besides.
pub(super) fn warned_in_barn(facts: &str, barn: &str, more: &[(&str, &str)]) -> Vec<String> {
    let mut texts = files();
    texts.remove("first/things.kdl");
    let head = head(facts).replace("stages crossing", "stages crossing barn");
    let crossing = "format 1\nstage crossing {\non enter=bridge_end {\ngoto barn\n}\n}\n";
    for (path, text) in [
        ("shared/difficulty.kdl", DIFFICULTIES),
        ("maps/meadow/routes.kdl", ROUTES),
        ("first/mission.kdl", &*head),
        ("first/cast.kdl", CAST),
        ("first/stages/crossing.kdl", crossing),
        ("first/stages/barn.kdl", barn),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    for (path, text) in more {
        texts.insert((*path).to_owned(), (*text).to_owned());
    }
    let sources = read(&texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    super::warnings(&sources)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_stage_whose_way_out_may_close_is_warned_of() {
    let barn = |lines: &str| warned(&format!("format 1\nstage barn {{\n{lines}\n}}\n"));
    let once = "on enter=bridge_end {\nif \"humans() == 1\" {\ngoto crossing\n}\n}";
    let again = "on enter=bridge_end again=0 {\nif \"humans() == 1\" {\ngoto crossing\n}\n}";
    let both = "on enter=bridge_end {\nif \"humans() == 1\" {\ngoto crossing\n}\nelse {\ngoto crossing\n}\n}";
    let told = barn(once);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].starts_with(
            "first/stages/barn.kdl:2: each way out of the stage 'barn' stands behind an `if`"
        ),
        "{told:?}"
    );
    assert_eq!([barn(again), barn(both)], [[""; 0]; 2]);

    // One answer of two, or a time that is up, is no sure way out.
    let entered = |steps: String| format!("on enter=bridge_end {{\n{steps}\n}}");
    let one = entered(ask("goto crossing\n", ""));
    let each = entered(ask("goto crossing\n", "goto crossing\n"));
    let late = entered("do {\nuntil \"foes-in(bridge_end) == 0\" timeout=5 {\non-timeout {\ngoto crossing\n}\n}\n}".to_owned());
    assert_eq!(
        [barn(&one).len(), barn(&each).len(), barn(&late).len()],
        [1, 0, 1]
    );
}

#[test]
fn a_checkpoint_stands_in_the_first_entry_of_its_stage_which_is_always_taken() {
    let place = "a checkpoint is the first step of the first 'on entered' of a stage or a chapter, which has no 'if', and stands nowhere else";
    let checkpoint = "checkpoint ford at=meadow_start";
    let conditional = format!("on entered if=\"alive(watch) > 0\" {{\n{checkpoint}\n}}");
    assert_eq!(slips(&conditional), [format!("4: {place}")]);
    let second = format!("on entered {{\nhint \"Ring the bell.\"\n}}\non entered {{\n{checkpoint}\n}}");
    assert_eq!(slips(&second), [format!("7: {place}")]);
}

#[test]
fn a_choice_in_a_talk_stands_in_a_sequence() {
    let ask = "ask toll porter \"Do you pay?\" vote=#true no-result=stay {
            answer pay \"Yes, gladly.\" {
            }
            answer stay \"No, thanks.\" {
            }
        }";
    let talk = |steps: &str| format!("format 1\ntalk toll_talk with=porter {{\n    topic oven \"The oven?\" {{\n        {steps}\n    }}\n    leave \"Bye.\"\n}}\n");
    let told = |steps: &str| {
        let way_out = "    on enter=bridge_end {\n        win\n    }";
        let told = broken_with("", way_out, &[("first/talks/toll_talk.kdl", &talk(steps))]);
        told.into_iter().filter(|told| told.contains("waits")).collect::<Vec<_>>()
    };
    let waits = "first/talks/toll_talk.kdl:4: 'ask' waits, and a rule takes no time: put the steps that take time into do { }";
    assert_eq!(told(ask), [waits]);
    assert_eq!(told(&format!("do {{\n        {ask}\n        }}")), Vec::<String>::new());
}

#[test]
fn a_teleport_outside_a_scenes_black_is_warned_of() {
    let told = warned("format 1\nstage barn {\non enter=bridge_end {\nteleport porter at=\"bridge\"\ngoto crossing\n}\n}\n");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("vanish or appear"), "{told:?}");
}

const READY: &str = "ready t=\"Set out\" countdown=10 {\n row where \"Over the bridge.\"\n row time\n }";

/// The squad is asked once, and where the story waits for its answer.
#[test]
fn the_squad_is_asked_whether_it_is_ready_in_a_sequence_and_once() {
    let in_sequence = |more: &str| format!("    on entered {{\n do {{\n {READY}\n {more}\n }}\n }}");
    assert_eq!(broken("", &in_sequence("")), Vec::<String>::new());
    let twice = broken("", &in_sequence(READY));
    assert_eq!(twice.len(), 1, "{twice:?}");
    assert!(twice[0].contains("ready"), "{twice:?}");
    let in_rule = broken("", &format!("    on entered {{\n {READY}\n }}"));
    assert_eq!(in_rule.len(), 1, "{in_rule:?}");
    assert!(in_rule[0].contains("ready"), "{in_rule:?}");
}

#[test]
fn a_scene_shown_as_a_stage_begins_whose_part_nobody_can_ever_hold_is_warned_of() {
    let told = |life: &str| {
        let mut texts = files();
        texts.remove("first/things.kdl");
        let sites = "format 1\nmap \"meadow\"\nsite mill center=bridge {\n    post door guard always=#true prio=40 at=bridge\n}\n";
        let scene = "format 1\ncutscene toll most=10 {\n    actors porter\n    role keeper holder-of=door if-nobody=skip\n    shot close=keeper for=3\n}\n";
        let stage = "format 1\nstage crossing {\n    on entered {\n        show toll\n    }\n    on use=tree_1 prompt=\"Climb\" {\n        win\n    }\n}\n";
        let cast = CAST.replace("patrol route=round", life);
        for (path, text) in [
            ("shared/difficulty.kdl", DIFFICULTIES),
            ("maps/meadow/routes.kdl", ROUTES),
            ("maps/meadow/sites.kdl", sites),
            ("first/mission.kdl", &*head("")),
            ("first/cast.kdl", &*cast),
            ("first/scenes/toll.kdl", scene),
            ("first/stages/crossing.kdl", stage),
        ] {
            texts.insert(path.to_owned(), text.to_owned());
        }
        let sources = read(&texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
        super::warnings(&sources).iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    let nobody = told("patrol route=round");
    assert_eq!(nobody.len(), 1, "{nobody:?}");
    assert!(nobody[0].contains("'keeper'") && nobody[0].contains("'door'"), "{nobody:?}");
    assert_eq!(told("site mill"), Vec::<String>::new());
}

#[test]
fn a_part_whose_post_a_match_may_draw_empty_is_told_and_is_an_error_if_the_story_hangs_on_the_scene() {
    let told = |always: &str, after: &str| {
        let mut texts = files();
        texts.remove("first/things.kdl");
        let sites = format!("format 1\nmap \"meadow\"\nsite mill center=bridge {{\n    post door guard {always} prio=40 at=bridge\n}}\n");
        let scene = "format 1\ncutscene toll most=10 {\n    actors porter\n    role keeper holder-of=door if-nobody=skip\n    shot close=keeper for=3\n}\n";
        let stage = format!("format 1\nstage crossing {{\n    on done=toll {{\n        {after}\n    }}\n    on use=tree_1 prompt=\"Climb\" {{\n        show toll\n        win\n    }}\n}}\n");
        let cast = CAST.replace("patrol route=round", "site mill");
        for (path, text) in [
            ("shared/difficulty.kdl", DIFFICULTIES),
            ("maps/meadow/routes.kdl", ROUTES),
            ("maps/meadow/sites.kdl", &*sites),
            ("first/mission.kdl", &*head("")),
            ("first/cast.kdl", &*cast),
            ("first/scenes/toll.kdl", scene),
            ("first/stages/crossing.kdl", &*stage),
        ] {
            texts.insert(path.to_owned(), text.to_owned());
        }
        let sources = read(&texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
        let strings = |faults: Vec<crate::files::FileFault>| faults.iter().map(ToString::to_string).collect::<Vec<_>>();
        let parts = |faults: Vec<crate::files::FileFault>| strings(faults).into_iter().filter(|one| one.contains("'keeper'")).collect::<Vec<_>>();
        (parts(super::warnings(&sources)), parts(super::faults(&sources, &Game)))
    };
    let tidy = "say porter \"Done.\"";
    assert_eq!(told("always=#true", tidy), (Vec::new(), Vec::new()));
    assert_eq!(told("always=#true", "win"), (Vec::new(), Vec::new()));
    let (warnings, faults) = told("weight=2", tidy);
    assert_eq!((warnings.len(), faults.len()), (1, 0), "{warnings:?} {faults:?}");
    assert!(warnings[0].contains("'toll'") && warnings[0].contains("'door'"), "{warnings:?}");
    assert!(warnings[0].contains("first/scenes/toll.kdl") && warnings[0].contains('4'), "{warnings:?}");
    let (warnings, faults) = told("weight=2", "win");
    assert_eq!((warnings.len(), faults.len()), (0, 1), "{warnings:?} {faults:?}");
    assert!(faults[0].contains("on done=toll"), "{faults:?}");
}

#[test]
fn a_part_that_may_be_missing_is_named_only_after_asking_whether_it_is_there() {
    let told = |shots: &str| {
        let mut texts = files();
        texts.remove("first/things.kdl");
        let sites = "format 1\nmap \"meadow\"\nsite mill center=bridge {\n    post door guard always=#true prio=40 at=bridge\n    post stove guard prio=39 at=bridge\n    post third guard prio=38 at=bridge\n}\n";
        let scene = format!("format 1\ncutscene toll most=10 {{\n    actors porter\n    role keeper holder-of=door if-nobody=skip\n    role helper holder-of=stove if-nobody=without\n    {shots}\n}}\n");
        let stage = "format 1\nstage crossing {\n    on use=tree_1 prompt=\"Climb\" {\n        show toll\n        win\n    }\n}\n";
        let cast = CAST.replace("patrol route=round", "site mill");
        for (path, text) in [
            ("shared/difficulty.kdl", DIFFICULTIES),
            ("maps/meadow/routes.kdl", ROUTES),
            ("maps/meadow/sites.kdl", sites),
            ("first/mission.kdl", &*head("")),
            ("first/cast.kdl", &*cast),
            ("first/scenes/toll.kdl", &*scene),
            ("first/stages/crossing.kdl", stage),
        ] {
            texts.insert(path.to_owned(), text.to_owned());
        }
        match read(&texts, "first", &Game) {
            Ok(sources) => match crate::compile(&sources, &Game) {
                Ok(_) => Vec::new(),
                Err(faults) => faults.iter().map(ToString::to_string).collect(),
            },
            Err(faults) => faults.iter().map(ToString::to_string).collect(),
        }
    };
    for asked in [
        "shot close=helper there=helper for=3",
        "shot close=keeper missing=helper for=3",
        // Of the two forms one is shown: 5 s and the holds around it are within the scene's 10 s, 10 s would not be.
        "shot close=helper there=helper for=5\n    shot close=keeper missing=helper for=5",
        "shot close=keeper for=3 {\n        if \"there(helper) == 1\" {\n            face helper at=bridge\n        }\n    }",
        "shot close=keeper for=3 {\n        if \"there(helper) == 0\" {\n            say keeper \"Alone.\"\n        }\n        else {\n            say helper \"Both.\"\n        }\n    }",
    ] {
        assert_eq!(told(asked), Vec::<String>::new(), "{asked}");
    }
    for unasked in [
        "shot close=helper for=3",
        "shot close=keeper missing=helper for=3 {\n        say helper \"Me?\"\n    }",
        "shot close=keeper for=3 {\n        say helper \"Me?\"\n    }",
        "shot close=keeper for=3 {\n        if \"there(helper) == 0\" {\n            face helper at=bridge\n        }\n    }",
    ] {
        let told = told(unasked);
        assert!(told.iter().any(|one| one.contains("the part 'helper' may be missing")), "{unasked}: {told:?}");
    }
}
