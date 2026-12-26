use std::collections::{BTreeMap, BTreeSet};

use mission::condition::{Comparison, Condition, Quantity, Reading};
use mission::story::{
    CarryTo, BlastHarm, Deed, Event, Fires, Gesturing, Goal, Happening, Led, Objective, Order, Pairing, Partners, PlayersPart, Regard, Rule, Stage, Step, Tally, Trail, Timing, Treats,
};
use mission::shared::Bearing;
use mission::words::{Enemies, Gun, How, HumanEvent, Relation, TaskVerb};
use mission::{
    Arrival, Company, Metres, Name, Percent, Played, Seconds, Speaker, Spot, Text, Whereabouts, Who,
};

use crate::definitions::Definitions;
use crate::files::tests::{compiled, files, said};
use crate::files::{Layer, Part, Texts};
use crate::lists::{Line, lists};
use crate::names::Seen;
use crate::read::asked;
use crate::reader::Reader;
use crate::rules::blasts::is_clear;
use crate::sample;

const ASKER: Layer = Layer::Mission(Part::Other);

pub(crate) const OBJECTIVES: &str = "format 1
objective find order=2 {
    goal \"Find the oven.\"
}
objective wait order=1 optional=#true at-win=done count=2 counts=\"killed(villagers)\" per-player=1 {
    short \"The dough\"
    goal \"Let it rise.\"
    text \"Wait until it has risen.\"
}
";
pub(crate) const STAGE: &str = "format 1
stage crossing {
    goal find marker=bridge
    on entered {
        objective show find
        timer brew 25.5
        hint \"More flour.\"
        bring villagers at=bridge
        bring baker
    }
    on enter=bridge_end if=\"bell_rung == 1\" again=0 {
        talk buy
        set bell_rung 1
        say baker \"Hot!\"
        order villagers {
            follow humans
        }
        order baker {
            stay at=meeting
        }
        release locals
    }
    on use=baker hold=2 {
        win
    }
    on use=bridge prompt=\"Go in\" {
        goto crossing
    }
    on seen=villagers {
        say radio \"The bell rings at noon.\"
        objective show wait
    }
    on timer=brew {
        hint \"Take it out.\"
        objective done wait
    }
    on when=\"bell_rung == 1\" {
        hint \"Noon.\"
    }
    on done=buy {
        objective done find
    }
    on no-progress=120 {
        hint \"The oven is behind the mill.\"
    }
    on use=tree_1 prompt=\"Climb\" from-now=#true {
        add bell_rung -1
        cancel brew
        fail \"Burnt.\"
    }
    on taken=sack who=baker {
        hint \"He has it.\"
    }
    on dropped=sack {
        order baker {
            carry thing=sack to=bridge
        }
    }
    on delivered=sack {
        hint \"It is there.\"
    }
}
";
const TALK: &str = "format 1
talk buy with=baker {
    leave \"Goodbye.\"
}
";

fn texts() -> Texts {
    let mut texts = files();
    for (path, text) in [
        ("first/objectives.kdl", OBJECTIVES),
        ("first/stages/crossing.kdl", STAGE),
        ("first/talks/buy.kdl", TALK),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    texts
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn bell_rung() -> Condition {
    Condition::Numbers {
        left: Quantity::Fact(name("bell_rung")),
        is: Comparison::Equal,
        right: Quantity::Number(1.0),
    }
}

#[test]
fn an_objective_has_a_place_and_a_line() {
    let line = |text: &str| Text::read(text).unwrap();
    let plain = |order, goal: &str| Objective {
        order,
        goal: line(goal),
        short: None,
        text: None,
        text_at: Vec::new(),
        is_optional: false,
        is_ticked_at_win: false,
        count: None,
    };
    let wait = Objective {
        short: Some(line("The dough")),
        text: Some(line("Wait until it has risen.")),
        is_optional: true,
        is_ticked_at_win: true,
        count: Some(Tally {
            of: 2,
            per_player: Some(1.0),
            counts: Quantity::Reading(Reading::Killed(Who::Company(Company::Group(name("villagers"))))),
        }),
        ..plain(1, "Let it rise.")
    };
    let expected = [
        (name("find"), plain(2, "Find the oven.")),
        (name("wait"), wait),
    ];
    assert_eq!(compiled(&texts(), super::objectives), Ok(expected.into()));
}

#[test]
fn a_task_has_a_text_for_each_place_that_its_thing_can_lie_at() {
    let mut texts = texts();
    let file = texts.get_mut("first/objectives.kdl").unwrap();
    *file = file.replace("risen.\"", "risen.\" at=bridge");
    let objectives = compiled(&texts, super::objectives).unwrap();
    let wait = &objectives[&name("wait")];
    assert_eq!(wait.text, None);
    let told = Text::read("Wait until it has risen.").unwrap();
    assert_eq!(wait.text_at, [(name("bridge"), told)]);
}

#[test]
fn a_stage_has_a_goal_and_rules() {
    let on = |happening| Event::Happening(happening);
    let rule = |line, on, steps| Rule {
        line,
        on,
        prompt: None,
        needs: None,
        motion: None,
        only_if: None,
        fires: Fires::Once,
        steps,
    };
    let text = |text: &str| Text::read(text).unwrap();
    let baker = || Who::Character(name("baker"));
    let villagers = || Who::Company(Company::Group(name("villagers")));
    let entered = vec![
        Step::Objective {
            objective: name("find"),
            verb: TaskVerb::Show,
            why: None,
        },
        Step::Timer {
            clock: name("brew"),
            runs: Seconds(25.5),
        },
        Step::Deed(Deed::Hint(text("More flour."))),
        Step::Deed(Deed::Bring {
            who: villagers(),
            at: Some(Arrival::Point(name("bridge"))),
        }),
        Step::Deed(Deed::Bring {
            who: baker(),
            at: None,
        }),
    ];
    let enter = vec![
        Step::Deed(Deed::Talk(name("buy"))),
        Step::Set {
            fact: name("bell_rung"),
            value: 1,
        },
        Step::Deed(Deed::Say {
            speaker: Speaker::Character(name("baker")),
            line: text("Hot!"),
            gesture: None,
            shares: Vec::new(),
            low: false,
        }),
        Step::Deed(Deed::Order {
            who: villagers(),
            order: Order::Follow {
                who: Who::Humans,
                listens: true,
            },
        }),
        Step::Deed(Deed::Order {
            who: baker(),
            order: Order::Stay { at: name("meeting"), pose: None },
        }),
        Step::Deed(Deed::Release(Who::Company(Company::Side(name("locals"))))),
    ];
    let use_baker = Happening::Use {
        spot: Spot::Character(name("baker")),
        hold: Some(Seconds(2.0)),
    };
    let use_bridge = Happening::Use {
        spot: Spot::Point(name("bridge")),
        hold: None,
    };
    let use_tree = Happening::Use {
        spot: Spot::Point(name("tree_1")),
        hold: None,
    };
    let burnt = vec![
        Step::Add {
            fact: name("bell_rung"),
            by: -1,
        },
        Step::Cancel(name("brew")),
        Step::Fail(text("Burnt.")),
    ];
    let taken = Happening::Taken {
        thing: name("sack"),
        by: Some(baker()),
    };
    let delivered = Happening::Delivered {
        thing: name("sack"),
        by: None,
    };
    let carry = Step::Deed(Deed::Order {
        who: baker(),
        order: Order::Carry {
            thing: name("sack"),
            to: Some(CarryTo::Deliver(name("bridge"))),
            trail: None,
        },
    });
    let noon = Step::Deed(Deed::Say {
        speaker: Speaker::Radio,
        line: text("The bell rings at noon."),
        gesture: None,
        shares: Vec::new(),
        low: false,
    });
    let show_wait = Step::Objective {
        objective: name("wait"),
        verb: TaskVerb::Show,
        why: None,
    };
    let wait_done = Step::Objective {
        objective: name("wait"),
        verb: TaskVerb::Done,
        why: None,
    };
    let found = Step::Objective {
        objective: name("find"),
        verb: TaskVerb::Done,
        why: None,
    };
    let hint = |line| vec![Step::Deed(Deed::Hint(text(line)))];
    let crossing = Stage {
        chapter: None,
        corpses: None,
        goal: Some(Goal {
            objective: name("find"),
            marker: Some(Whereabouts::At(Spot::Point(name("bridge")))),
            timer: None,
        }),
        rules: vec![
            rule(4, Event::Entered, entered),
            Rule {
                line: 11,
                on: Event::Happening(Happening::Enter { area: name("bridge_end"), who: Who::Humans }),
                prompt: None,
                needs: None,
                motion: None,
                only_if: Some(bell_rung()),
                fires: Fires::Again(Seconds(0.0)),
                steps: enter,
            },
            rule(23, on(use_baker), vec![Step::Win]),
            Rule {
                prompt: Some(text("Go in")),
                ..rule(26, on(use_bridge), vec![Step::Goto(name("crossing"))])
            },
            rule(
                29,
                on(Happening::Seen(name("villagers"))),
                vec![noon, show_wait],
            ),
            rule(
                33,
                Event::Timer(name("brew")),
                vec![Step::Deed(Deed::Hint(text("Take it out."))), wait_done],
            ),
            rule(37, Event::When(bell_rung()), hint("Noon.")),
            rule(
                40,
                on(Happening::Done(Played::Talk(name("buy")))),
                vec![found],
            ),
            rule(
                43,
                Event::NoProgress(Seconds(120.0)),
                hint("The oven is behind the mill."),
            ),
            Rule {
                prompt: Some(text("Climb")),
                fires: Fires::OnceFromNow,
                ..rule(46, on(use_tree), burnt)
            },
            rule(51, on(taken), hint("He has it.")),
            rule(54, on(Happening::Dropped(name("sack"))), vec![carry]),
            rule(59, on(delivered), hint("It is there.")),
        ],
    };
    assert_eq!(
        compiled(&texts(), stages),
        Ok([(name("crossing"), crossing)].into())
    );
}

/// The form of the line `word` in a block of the lists.
fn form(block: &str, word: &str) -> &'static Line {
    let mut forms = lists().block(block).iter();
    forms.find(|form| form.word == word).unwrap()
}

/// Whether a form is compiled yet or not, the reader knows it with everything it can hold.
#[test]
fn every_step_event_and_order_is_compiled_or_told() {
    let names = sample::names();
    let mut reader = Reader::new(Seen::new(&names, &ASKER));
    let on = form("stage", "on");
    for event in lists().events() {
        let mut line = sample::full(on, sample::every("steps"));
        let event = sample::full(&event.line, vec![]);
        line.named.extend(event.named);
        if line.named.len() == on.named.len() {
            line.values.push(crate::kdl::Value::Word(event.word));
        }
        super::rule(
            &mut reader,
            sample::lines(&[line], "stage").any("on").next().unwrap(),
        );
    }
    // A step with lines of its own is read with each of them in it.
    for (word, block) in [("order", "order"), ("say", "line"), ("ask", "answers"), ("ready", "ready")] {
        for one in sample::every(block) {
            let line = sample::full(form("steps", word), vec![one]);
            super::steps(&mut reader, sample::lines(&[line], "steps"));
        }
    }
    // That a blast is harmless is read by the rules.
    let blast = [sample::full(form("steps", "blast"), vec![])];
    is_clear(sample::lines(&blast, "steps").any("blast").next().unwrap());
    // What a clock runs while is read apart from its step, from whole files.
    let mut timed = texts();
    let crossing = "format 1\nstage crossing {\non entered {\ntimer brew 25.5 while=\"bell_rung == 0\" why=\"Rung.\"\n}\n}\n";
    timed.insert("first/stages/crossing.kdl".to_owned(), crossing.to_owned());
    assert_eq!(compiled(&timed, super::clocks).map(|clocks| clocks.len()), Ok(1));
    assert_eq!(asked::missed("steps"), [""; 0]);
    let stage = asked::missed("stage");
    assert_eq!(stage, ["stage: goal", "stage: leash", "stage: corpses"]);
}

#[test]
fn everything_in_an_objective_and_a_stage_is_compiled_or_told() {
    compiled(&texts(), super::objectives).unwrap();
    assert_eq!(asked::missed("objectives"), ["objectives: format"]);
    let mut texts = texts();
    let barn = "format 1\nstage barn {\n    corpses fade=5\n}\n";
    texts.insert("first/stages/barn.kdl".to_owned(), barn.to_owned());
    compiled(&texts, stages).unwrap();
    let missed = asked::missed("stage-file");
    let of_the_stage = |missed: &&String| missed.starts_with("stage");
    let missed: Vec<_> = missed.iter().filter(of_the_stage).collect();
    assert_eq!(missed, ["stage-file: format"]);
}

#[test]
fn what_is_not_compiled_yet_is_told_with_its_line() {
    let not_yet = |form: &str| format!("'{form}' cannot be compiled yet: nothing plays it");
    for (old, new, told) in [
        (
            "        win\n",
            "        wave villagers count=2 from=\"bridge\" timing=now times=3 every=\"5 10\"\n",
            vec![(24, "wave times="), (24, "wave every=")],
        ),
        (
            "hold=2",
            "calm=#true hold=2 motion=mend",
            vec![(23, "on calm=")],
        ),
        (
            "brew 25.5",
            "brew 25.5 paused=back",
            vec![(6, "timer paused=")],
        ),
        (
            "        win\n",
            "        marker at=nearest-human label=\"Run\"\n        unmark at=nearest-human\n",
            vec![(24, "marker at=nearest-human"), (25, "unmark at=nearest-human")],
        ),
    ] {
        let mut texts = texts();
        let motions = "format 1\npose sit\nwork mend clip=\"sit_idle\" round=1 apart=1\n";
        texts.insert("shared/motions.kdl".to_owned(), motions.to_owned());
        let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
        assert_eq!(stage.matches(old).count(), 1, "{old}");
        *stage = stage.replace(old, new);
        let expected: Vec<String> = told
            .iter()
            .map(|(line, form)| format!("first/stages/crossing.kdl:{line}: {}", not_yet(form)))
            .collect();
        assert_eq!(compiled(&texts, stages), Err(expected), "{new}");
    }
}

#[test]
fn a_rule_waits_for_shots_blasts_looks_and_for_whoever_it_names() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    let body = stage.trim_end().strip_suffix('}').expect("a stage is one block");
    let rules = ["enter=bridge_end who=baker", "shot=bridge_end", "grenade=bridge_end", "look=baker", "look=bridge within=12 hold=2"];
    let added: String = rules.iter().map(|rule| format!("    on {rule} {{\n        win\n    }}\n")).collect();
    *stage = format!("{body}{added}}}\n");
    let stages = compiled(&texts, stages).unwrap();
    let written = &stages[&name("crossing")].rules;
    let added: Vec<&Event> = written[written.len() - rules.len()..].iter().map(|rule| &rule.on).collect();
    let enter = Happening::Enter { area: name("bridge_end"), who: Who::Character(name("baker")) };
    let look = |at, within, hold| Happening::Look { at, how: Regard::Eyes { within: Metres(within), hold: Seconds(hold) } };
    let expected = [
        enter,
        Happening::Shot(name("bridge_end")),
        Happening::Grenade(name("bridge_end")),
        look(Spot::Character(name("baker")), 40.0, 1.0),
        look(Spot::Point(name("bridge")), 12.0, 2.0),
    ];
    assert_eq!(added, expected.map(Event::Happening).iter().collect::<Vec<_>>());
}

#[test]
fn a_use_of_a_crate_waits_for_whoever_sees_the_ammunition() {
    let mut texts = texts();
    let points = texts.get_mut("maps/meadow/points.kdl").unwrap();
    points.push_str("crate box at=bridge\n");
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    let used = "on use=baker hold=2 {";
    assert_eq!(stage.matches(used).count(), 1);
    *stage = stage.replace(used, "on use=box {");
    let told =
        "first/stages/crossing.kdl:23: 'on use=<crate>' cannot be compiled yet: nothing plays it";
    assert_eq!(compiled(&texts, stages), Err(vec![told.to_owned()]));
}

#[test]
fn a_wave_has_its_entries_its_times_and_its_order() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    let wave = "wave villagers count=3 per-player=0.5 from=\"bridge tree_1\" timing=now after=4 entry-wait=10 {\n            order {\n                stay at=bridge\n            }\n        }\n        wave villagers count=1 from=\"bridge\" timing=now";
    assert_eq!(stage.matches("        win\n").count(), 1);
    *stage = stage.replace("        win\n", &format!("        {wave}\n"));
    let stages = compiled(&texts, stages).unwrap();
    let waves: Vec<_> = stages[&name("crossing")]
        .rules
        .iter()
        .flat_map(|rule| &rule.steps)
        .filter(|step| matches!(step, Step::Deed(Deed::Wave { .. })))
        .collect();
    let came = |from: &[&str], after, entry_wait, order, count, per_player| {
        Step::Deed(Deed::Wave {
            wave: 0,
            group: name("villagers"),
            from: from.iter().map(|word| name(word)).collect(),
            after,
            entry_wait: Seconds(entry_wait),
            wait_at_most: Seconds(30.0),
            timing: Timing::Now,
            order,
            count,
            per_player,
        })
    };
    let first = came(
        &["bridge", "tree_1"],
        Some(Seconds(4.0)),
        10.0,
        Some(Order::Stay { at: name("bridge"), pose: None }),
        3,
        Some(0.5),
    );
    // Without `entry-wait=` it waits 20 s for an entry of its own.
    let second = came(&["bridge"], None, 20.0, None, 1, None);
    assert_eq!(waves, [&first, &second]);
}

#[test]
fn a_radio_is_cut_by_the_name_of_its_site() {
    let mut texts = texts();
    let site =
        "site mill center=bridge {\n    post door guard prio=40 at=bridge\n    radio at=bridge\n}";
    texts.insert(
        "maps/meadow/sites.kdl".to_owned(),
        format!("format 1\nmap \"meadow\"\n{site}\n"),
    );
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("        win\n", "        cut-radio mill\n");
    let stages = compiled(&texts, stages).unwrap();
    let rules = stages.values().flat_map(|stage| &stage.rules);
    let cut = rules.filter(|rule| rule.steps == [Step::CutRadio(name("mill"))]);
    assert_eq!(cut.count(), 1);
}

#[test]
fn a_sound_of_the_game_is_played_at_a_point() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("        win\n", "        sound \"crow\" at=bridge\n");
    let stages = compiled(&texts, stages).unwrap();
    let rules = stages.values().flat_map(|stage| &stage.rules);
    let heard = Step::Deed(Deed::Sound {
        name: name("crow"),
        at: name("bridge"),
    });
    assert_eq!(rules.filter(|rule| rule.steps == [heard.clone()]).count(), 1);
}

#[test]
fn a_sound_that_goes_on_is_ended_at_its_point() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("        win\n", "        sound-off \"crow\" at=bridge\n");
    let stages = compiled(&texts, stages).unwrap();
    let rules = stages.values().flat_map(|stage| &stage.rules);
    let off = Step::Deed(Deed::SoundOff {
        name: name("crow"),
        at: name("bridge"),
    });
    assert_eq!(rules.filter(|rule| rule.steps == [off.clone()]).count(), 1);
}

#[test]
fn a_harmless_blast_goes_off_at_a_point() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("        win\n", "        blast at=bridge harmless=#true\n");
    let stages = compiled(&texts, stages).unwrap();
    let rules = stages.values().flat_map(|stage| &stage.rules);
    let goes_off = Step::Deed(Deed::Blast { at: name("bridge"), harm: BlastHarm::Harmless });
    assert_eq!(rules.filter(|rule| rule.steps == [goes_off.clone()]).count(), 1);
}

#[test]
fn a_blast_that_hurts_is_compiled_with_its_range_and_damage() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("        win\n", "        blast at=bridge range=7.5 damage=130\n");
    let stages = compiled(&texts, stages).unwrap();
    let rules = stages.values().flat_map(|stage| &stage.rules);
    let harm = BlastHarm::Hurts { range: Metres(7.5), damage: 130 };
    let goes_off = Step::Deed(Deed::Blast { at: name("bridge"), harm });
    assert_eq!(rules.filter(|rule| rule.steps == [goes_off.clone()]).count(), 1);
}

#[test]
fn an_order_is_one_line() {
    for (order, count) in [
        ("", 0),
        (
            "                follow humans\n                stay at=bridge\n",
            2,
        ),
    ] {
        let mut texts = texts();
        let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
        *stage = stage.replace("            follow humans\n", order);
        let message =
            format!("first/stages/crossing.kdl:15: an order is one line, this one has {count}");
        assert_eq!(compiled(&texts, stages), Err(vec![message]));
    }
}

/// The lists say of each event whether it lasts, for whoever writes a mission.
#[test]
fn an_event_lasts_as_the_lists_say() {
    let written = |event: &Event| match event {
        Event::Entered => "entered",
        Event::Timer(_) => "timer",
        Event::When(_) => "when",
        Event::NoProgress(_) => "no-progress",
        Event::Happening(Happening::Enter { .. }) => "enter",
        Event::Happening(Happening::Shot(_)) => "shot",
        Event::Happening(Happening::Grenade(_)) => "grenade",
        Event::Happening(Happening::Look { .. }) => "look",
        Event::Happening(Happening::Use { .. }) => "use",
        Event::Happening(Happening::Seen(_)) => "seen",
        Event::Happening(Happening::Missing(_)) => "missing",
        Event::Happening(Happening::BodyFound(_)) => "body-found",
        Event::Happening(Happening::Done(_)) => "done",
        Event::Happening(Happening::Arrived { .. }) => "arrived",
        Event::Happening(Happening::Human(_)) => "human",
        Event::Happening(Happening::Damaged(_)) => "damaged",
        Event::Happening(Happening::Mended(_)) => "mended",
        Event::Happening(Happening::Destroyed(_)) => "destroyed",
        Event::Happening(Happening::Killed(_)) => "killed",
        Event::Happening(Happening::Tripped(_)) => "tripped",
        Event::Happening(Happening::Taken { .. }) => "taken",
        Event::Happening(Happening::Dropped(_)) => "dropped",
        Event::Happening(Happening::Delivered { .. }) => "delivered",
        Event::Happening(Happening::Found(_)) => "found",
        Event::Happening(Happening::Sprung(_)) => "sprung",
        Event::Happening(Happening::Spent(_)) => "spent",
        Event::Happening(Happening::Thrown(_)) => "thrown",
        Event::Happening(Happening::Pulled { .. }) => unreachable!("no rule waits for a pull"),
        Event::Happening(Happening::Opened { .. }) => "opened",
        Event::Happening(Happening::Shouted { .. }) => "shout",
        Event::Happening(Happening::Loses(_)) => "loses",
        Event::Happening(Happening::Does { .. }) => "does",
    };
    let schema = include_str!("../../schema.txt").lines();
    let rows = schema.map(|row| row.split('|').map(str::trim).collect::<Vec<_>>());
    let rows = rows.filter(|row| row[0] == "event");
    let lasts: BTreeMap<_, _> = rows.map(|row| (row[2], row[row.len() - 1])).collect();
    let mut texts = texts();
    texts.insert("first/things.kdl".to_owned(), "format 1\nthing box stash at=\"bridge\"\nthing sack carried at=\"bridge\" carriers=\"humans\"\n".to_owned());
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    let body = stage.trim_end().strip_suffix('}').expect("a stage is one block");
    *stage = format!("{body}    on found=box {{\n        win\n    }}\n}}\n");
    let stages = compiled(&texts, stages).unwrap();
    let rules = stages.values().flat_map(|stage| &stage.rules);
    let mut seen = BTreeSet::new();
    for Rule { on, .. } in rules {
        let word = written(on);
        assert_eq!(on.lasts(), lasts[word] == "lasting", "{word}");
        seen.insert(word);
    }
    assert_eq!(seen.len(), 12, "{seen:?}");
    // The small mission has no target, trap, ambush, pressure or levers, and waits for no shot, blast or look.
    let look = Happening::Look { at: Spot::Point(name("bridge")), how: Regard::Eyes { within: Metres(40.0), hold: Seconds(1.0) } };
    let looked = Event::Happening(look);
    assert_eq!(looked.lasts(), lasts["look"] == "lasting");
    let of_a_name = [Happening::Damaged, Happening::Mended, Happening::Destroyed, Happening::Tripped, Happening::Shot, Happening::Grenade,
        Happening::Sprung, Happening::Thrown, Happening::Spent, Happening::Loses];
    for happening in of_a_name {
        let on = Event::Happening(happening(name("relay")));
        let word = written(&on);
        assert_eq!(on.lasts(), lasts[word] == "lasting", "{word}");
    }
}

/// What the villagers are ordered by this line, on a map with the route `round`.
fn order(line: &str) -> Result<Vec<Order>, Vec<String>> {
    let mut texts = texts();
    let routes =
        "format 1\nmap \"meadow\"\nroute round {\n    stop at=bridge\n    stop at=tree_1\n}\n";
    texts.insert("maps/meadow/routes.kdl".to_owned(), routes.to_owned());
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    assert_eq!(stage.matches("            follow humans\n").count(), 1);
    *stage = stage.replace(
        "            follow humans\n",
        &format!("            {line}\n"),
    );
    let stages = compiled(&texts, stages)?;
    let steps = stages[&name("crossing")]
        .rules
        .iter()
        .flat_map(|rule| &rule.steps);
    let given = steps.filter_map(|step| match step {
        Step::Deed(Deed::Order { who, order })
            if *who == Who::Company(Company::Group(name("villagers"))) =>
        {
            Some(order.clone())
        }
        _ => None,
    });
    Ok(given.collect())
}

#[test]
fn whoever_carries_a_thing_goes_to_it_by_himself_or_in_the_steps_of_a_player() {
    let carry = |trail| {
        vec![Order::Carry {
            thing: name("sack"),
            to: None,
            trail,
        }]
    };
    assert_eq!(order("carry thing=sack"), Ok(carry(None)));
    let trail = Trail {
        area: name("bridge_end"),
        fallback: name("round"),
    };
    let both = "carry thing=sack trail=bridge_end fallback=round";
    assert_eq!(order(both), Ok(carry(Some(trail))));
    for half in ["trail=bridge_end", "fallback=round"] {
        let told = order(&format!("carry thing=sack {half}")).unwrap_err();
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(
            told[0].contains("trail= and fallback= stand together"),
            "{}",
            told[0]
        );
    }
}

#[test]
fn a_thing_is_carried_to_a_point_to_be_delivered_or_set_down_and_not_both() {
    let carry = |to| vec![Order::Carry { thing: name("sack"), to: Some(to), trail: None }];
    assert_eq!(order("carry thing=sack to=bridge"), Ok(carry(CarryTo::Deliver(name("bridge")))));
    assert_eq!(order("carry thing=sack put-down=bridge"), Ok(carry(CarryTo::PutDown(name("bridge")))));
    let told = order("carry thing=sack to=bridge put-down=bridge").unwrap_err();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("to= and put-down= do not stand together"), "{}", told[0]);
}

#[test]
fn a_walk_takes_somebody_along_or_nobody_and_a_follower_listens_unless_told() {
    let follow = |listens| {
        vec![Order::Follow {
            who: Who::Humans,
            listens,
        }]
    };
    assert_eq!(order("follow humans"), Ok(follow(true)));
    assert_eq!(order("follow humans listens=#false"), Ok(follow(false)));
    let walk = |led| {
        vec![Order::Walk {
            route: name("round"),
            led,
        }]
    };
    assert_eq!(order("walk route=round"), Ok(walk(None)));
    let led = Led {
        who: Who::Humans,
        wait_beyond: Some(Metres(12.0)),
        how: Some(How::Quiet),
        enemies: None,
        listens: true,
    };
    assert_eq!(
        order("walk route=round with=humans wait-beyond=12 how=quiet"),
        Ok(walk(Some(led.clone())))
    );
    let led = Led { enemies: Some(Enemies::Avoid), ..led };
    assert_eq!(
        order("walk route=round with=humans wait-beyond=12 how=quiet enemies=avoid"),
        Ok(walk(Some(led)))
    );
    for word in ["wait-beyond=12", "how=cover", "enemies=avoid", "listens=#false"] {
        let told = order(&format!("walk route=round {word}")).unwrap_err();
        let key = word.split_once('=').unwrap().0;
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].ends_with("it needs with="), "{key}: {}", told[0]);
        assert!(told[0].contains(key), "{}", told[0]);
    }
}

#[test]
fn who_stays_somewhere_may_be_told_how_to_hold_himself_by_a_pose_of_the_motions() {
    let stays = |pose| {
        vec![Order::Stay {
            at: name("bridge"),
            pose,
        }]
    };
    assert_eq!(order("stay at=bridge"), Ok(stays(None)));
    assert_eq!(order("stay at=bridge pose=sit"), Ok(stays(Some(name("sit")))));
    // A name that nothing has is told as the files are read, before anything is compiled.
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("follow humans", "stay at=bridge pose=headstand");
    let told = said(&texts);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("headstand"), "{}", told[0]);
}

#[test]
fn what_becomes_of_a_player_is_an_event_of_its_own_for_each_word() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    let rules = ["down", "helped", "died"].map(|word| format!("    }}\n    on human={word} {{\n        win\n"));
    *stage = stage.replace("        win\n", &format!("        win\n{}", rules.concat()));
    let stages = compiled(&texts, stages).unwrap();
    let rules = &stages[&name("crossing")].rules;
    for what in [HumanEvent::Down, HumanEvent::Helped, HumanEvent::Died] {
        let on = Event::Happening(Happening::Human(what));
        let rule = rules.iter().find(|rule| rule.on == on).expect("the rule on it");
        assert!(!rule.on.lasts(), "{what:?}");
    }
}

#[test]
fn a_character_who_arrives_at_a_point_is_something_that_lasts() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace(
        "        win\n",
        "        win\n    }\n    on arrived=baker at=bridge {\n        win\n",
    );
    let stages = compiled(&texts, stages).unwrap();
    let rules = &stages[&name("crossing")].rules;
    let arrived = Event::Happening(Happening::Arrived {
        who: name("baker"),
        at: name("bridge"),
    });
    let rule = rules
        .iter()
        .find(|rule| rule.on == arrived)
        .expect("the rule on it");
    assert!(rule.on.lasts());
}

/// The stages of a mission that has no chapter.
fn stages(definitions: &mut Definitions) -> BTreeMap<Name, Stage> {
    super::stages(definitions, &BTreeMap::new())
}

#[test]
fn a_wave_is_paced_unless_it_says_now() {
    let timings = [("", Timing::Paced), (" timing=paced", Timing::Paced), (" timing=now", Timing::Now)];
    for (written, expected) in timings {
        let mut texts = texts();
        let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
        let wave = format!("        wave villagers count=2 from=\"bridge\"{written}\n");
        *stage = stage.replace("        win\n", &wave);
        let stages = compiled(&texts, stages).unwrap();
        let mut steps = stages[&name("crossing")].rules.iter().flat_map(|rule| &rule.steps);
        let is_it = |step: &Step| matches!(step, Step::Deed(Deed::Wave { timing, .. }) if *timing == expected);
        assert!(steps.any(is_it), "{written:?}");
    }
}

/// The steps of the stage with these in the place of the baker's line, in a mission whose men have motions and a fire.
fn body_steps(lines: &str) -> Result<Vec<Deed>, Vec<String>> {
    let mut texts = texts();
    for (path, text) in [
        ("shared/motions.kdl", "format 1\ngesture nod length=1\npose sit clip=\"sit_idle\"\nact bow clip=\"sit_down\" length=4\n"),
        ("shared/props.kdl", "format 1\nprop cup hand model=\"bottle\"\n"),
        ("shared/pastimes.kdl", "format 1\npastime talk men=\"2 4\" lasts=\"40 120\" {\n}\n"),
        (
            "maps/meadow/sites.kdl",
            "format 1\nmap \"meadow\"\nsite camp center=bridge {\n    post fire sit prio=10 at=bridge behind=0.75\n    gather fire posts=\"fire\" kinds=\"talk\"\n}\n",
        ),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    let said = "        say baker \"Hot!\"\n";
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    assert_eq!(stage.matches(said).count(), 1);
    *stage = stage.replace(said, lines);
    let stages = compiled(&texts, stages)?;
    let steps = &stages[&name("crossing")].rules[1].steps;
    let deeds = steps.iter().filter_map(|step| match step {
        Step::Deed(deed) => Some(deed.clone()),
        _ => None,
    });
    // Behind the talk that the rule opens and before its orders.
    Ok(deeds.skip(1).take_while(|deed| !matches!(deed, Deed::Order { .. })).collect())
}

#[test]
fn what_a_man_does_with_his_body_is_compiled() {
    let lines = "        face baker at=nearest-human
        gesture baker nod
        act baker bow
        pastime fire talk keep=#true
        pastime-free fire
        say baker \"Hot!\" gesture=nod at=bridge {
            at-share 50 {
                face baker at=bridge
            }
        }
";
    let baker = || name("baker");
    let at_bridge = || Whereabouts::At(Spot::Point(name("bridge")));
    let got = body_steps(lines).unwrap();
    assert_eq!(
        got[..5],
        [
            Deed::Face { who: baker(), at: Whereabouts::NearestHuman },
            Deed::Gesture { who: baker(), gesture: Gesturing { gesture: name("nod"), at: None } },
            Deed::Act { who: baker(), act: name("bow") },
            Deed::Pastime { gathering: name("fire"), pastime: name("talk"), kept: true },
            Deed::PastimeFree(name("fire")),
        ]
    );
    let Deed::Say { gesture, shares, .. } = &got[5] else {
        panic!("{got:?}");
    };
    assert_eq!(*gesture, Some(Gesturing { gesture: name("nod"), at: Some(at_bridge()) }));
    let [share] = &shares[..] else { panic!("{shares:?}") };
    assert_eq!(share.percent, Percent(50.0));
    assert_eq!(share.steps, [Step::Deed(Deed::Face { who: baker(), at: at_bridge() })]);
}

#[test]
fn one_of_a_pair_may_be_a_player_who_takes_or_gives_but_not_both() {
    let step = |who: &str| format!("        pair {who} timeout=6\n");
    let paired = |player| Deed::Pair(Pairing {
        partners: Partners::Player { man: name("baker"), player },
        motion: None,
        thing: None,
        within: Seconds(6.0),
    });
    let got = body_steps(&(step("baker humans") + &step("humans baker"))).unwrap();
    assert_eq!(got[..2], [paired(PlayersPart::Takes), paired(PlayersPart::Gives)]);
    let told = body_steps(&step("humans humans")).unwrap_err();
    assert!(told[0].ends_with("one of a pair may be a player, not both"), "{told:?}");
}

#[test]
fn a_pose_step_says_how_a_man_holds_himself_where_his_gun_is_and_what_he_holds() {
    let lines = "        pose baker sit
        pose baker sit gun=hidden holding=cup
";
    let pose = |gun, holding| Deed::Pose {
        who: name("baker"),
        bearing: Bearing { pose: name("sit"), gun, holding },
    };
    let got = body_steps(lines).unwrap();
    assert_eq!(got[..2], [pose(None, None), pose(Some(Gun::Hidden), Some(name("cup")))]);
}

#[test]
fn a_line_points_only_with_an_arm() {
    let told = body_steps("        say baker \"Hot!\" at=bridge\n").unwrap_err();
    assert!(told[0].contains("needs gesture="), "{told:?}");
}

#[test]
fn a_treat_step_says_how_enemies_treat_a_friend() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("        win\n", "        treat baker unnoticed=#false\n");
    let stages = compiled(&texts, stages).unwrap();
    let step = Step::Treat { who: name("baker"), treats: Treats { unnoticed: Some(false), chosen_last: None } };
    let rules = stages.values().flat_map(|stage| &stage.rules);
    assert_eq!(rules.filter(|rule| rule.steps.contains(&step)).count(), 1);
}

#[test]
fn a_relation_step_changes_how_two_sides_stand() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("        win\n", "        relation guards locals neutral\n");
    let cast = texts.get_mut("first/cast.kdl").unwrap();
    *cast = cast.replace("side locals with-players=#true\n", "side locals with-players=#true\nside guards\n");
    let stages = compiled(&texts, stages).unwrap();
    let step = Step::Relation { sides: [name("guards"), name("locals")], to: Relation::Neutral };
    let rules = stages.values().flat_map(|stage| &stage.rules);
    assert_eq!(rules.filter(|rule| rule.steps.contains(&step)).count(), 1);
}

#[test]
fn a_teleport_names_its_people_its_points_and_whether_a_players_picture_goes_black() {
    let lines = "        teleport baker at=\"bridge\"
        teleport villagers at=\"bridge meeting\" black=#false
";
    let got = body_steps(lines).unwrap();
    assert_eq!(
        got[..2],
        [
            Deed::Teleport { who: Who::Character(name("baker")), at: vec![name("bridge")], black: true },
            Deed::Teleport {
                who: Who::Company(Company::Group(name("villagers"))),
                at: vec![name("bridge"), name("meeting")],
                black: false,
            },
        ]
    );
}

#[test]
fn a_line_of_the_radio_may_name_who_speaks_and_a_man_who_is_near_may_speak_low() {
    let got = body_steps("        say baker \"Hush.\" low=#true\n        say radio \"Here.\" as=villager\n").unwrap();
    assert!(matches!(&got[0], Deed::Say { low: true, .. }), "{got:?}");
    assert!(matches!(&got[1], Deed::Say { speaker: Speaker::Station(station), low: false, .. } if station.as_str() == "villager"), "{got:?}");
    for (line, told) in [("say baker \"Hm.\" as=villager", "as="), ("say radio \"Hm.\" low=#true", "low=")] {
        let faults = body_steps(&format!("        {line}\n")).expect_err(line);
        assert!(faults.iter().any(|fault| fault.contains(told)), "{line}: {faults:?}");
    }
}

#[test]
fn a_rule_waits_for_a_character_whom_a_player_hurts_or_aims_at() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    let body = stage.trim_end().strip_suffix('}').expect("a stage is one block");
    let rules = ["hurt=baker", "aimed=baker within=12 hold=2"];
    let added: String = rules.iter().map(|rule| format!("    on {rule} {{\n        win\n    }}\n")).collect();
    *stage = format!("{body}{added}}}\n");
    let stages = compiled(&texts, stages).unwrap();
    let written = &stages[&name("crossing")].rules;
    let added: Vec<&Event> = written[written.len() - rules.len()..].iter().map(|rule| &rule.on).collect();
    let baker = |how| Event::Happening(Happening::Look { at: Spot::Character(name("baker")), how });
    let expected = [baker(Regard::Harm), baker(Regard::Sights { within: Metres(12.0), hold: Seconds(2.0) })];
    assert_eq!(added, expected.iter().collect::<Vec<_>>());
}
