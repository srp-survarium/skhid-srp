use std::collections::BTreeMap;

use mission::condition::{Comparison, Condition, Level, Quantity, Reading};
use mission::encounter::{Broken, Encounter, Nerve, OrderBack, OrderWay, Refuge, Retreat, Task};
use mission::story::{Order, Step};
use mission::words::Alert;
use mission::{Member, Name, Seconds, Who};

use crate::files::Texts;
use crate::files::tests::{compiled, files};
use crate::read::asked;

/// The priorities are not in the order of the lines, and two tasks have the same.
pub(crate) const ENCOUNTERS: &str = "format 1
encounter defence group=villagers {
    task posts prio=1 {
        man site=mill
    }
    task yard prio=3 while=\"alert(villagers) >= fighting and counted(villagers) >= 2\" {
        hold area=bridge_end
    }
    task out prio=3 count=2 {
        attack area=bridge_end
    }
    task caller prio=5 count=1 while=\"radio(mill) == 1\" {
        call-help at=bridge seconds=6
        done {
            set bell_rung 1
        }
    }
    retreat to=bridge_end nerve=quick
    broken when=\"counted(baker) == 0\" for=20
}
";

fn texts(encounters: &str) -> Texts {
    let mut texts = files();
    let site =
        "site mill center=bridge {\n    post door guard prio=40 at=bridge\n    radio at=bridge\n}";
    let sites = format!("format 1\nmap \"meadow\"\n{site}\n");
    texts.insert("maps/meadow/sites.kdl".to_owned(), sites);
    texts.insert(
        "first/encounters/defence.kdl".to_owned(),
        encounters.to_owned(),
    );
    texts
}

fn read(encounters: &str) -> Result<BTreeMap<Name, Encounter>, Vec<String>> {
    compiled(&texts(encounters), super::read)
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn number(reading: Reading, is: Comparison, number: f64) -> Condition {
    Condition::Numbers {
        left: Quantity::Reading(reading),
        is,
        right: Quantity::Number(number),
    }
}

#[test]
fn tasks_stand_in_the_order_in_which_they_are_filled() {
    let task = |word, count, only_while, order, done| Task {
        name: name(word),
        count,
        only_while,
        order,
        done,
    };
    let fights = Condition::Alert {
        group: name("villagers"),
        is: Comparison::AtLeast,
        level: Level::Is(Alert::Fighting),
    };
    let many = number(
        Reading::Counted(Member::Group(name("villagers"))),
        Comparison::AtLeast,
        2.0,
    );
    let has_radio = number(Reading::Radio(name("mill")), Comparison::Equal, 1.0);
    let calls = Order::CallHelp {
        at: name("bridge"),
        seconds: Seconds(6.0),
    };
    let rings = Step::Set {
        fact: name("bell_rung"),
        value: 1,
    };
    let area = || name("bridge_end");
    let defence = Encounter {
        group: name("villagers"),
        tasks: vec![
            task("caller", Some(1), Some(has_radio), calls, vec![rings]),
            task(
                "yard",
                None,
                Some(Condition::All(vec![fights, many])),
                Order::Hold(area()),
                vec![],
            ),
            task("out", Some(2), None, Order::Attack(area()), vec![]),
            task("posts", None, None, Order::Man(name("mill")), vec![]),
        ],
        retreat: Some(Retreat { to: Refuge::Area(name("bridge_end")), nerve: Nerve::Quick }),
        order_back: None,
        broken: Some(Broken {
            when: number(
                Reading::Counted(Member::Character(name("baker"))),
                Comparison::Equal,
                0.0,
            ),
            lasts: Seconds(20.0),
        }),
    };
    assert_eq!(read(ENCOUNTERS), Ok([(name("defence"), defence)].into()));
    // A haven is an area or a site, never both; left out, the nerve is steady.
    let by_site = read(&ENCOUNTERS.replace("retreat to=bridge_end nerve=quick", "retreat site=mill")).expect("a haven at a site");
    let steady = Retreat { to: Refuge::Site(name("mill")), nerve: Nerve::Steady };
    assert_eq!(by_site[&name("defence")].retreat, Some(steady));
    for wrong in ["retreat", "retreat to=bridge_end site=mill"] {
        assert!(read(&ENCOUNTERS.replace("retreat to=bridge_end nerve=quick", wrong)).is_err(), "{wrong}");
    }
    let ordered_back = "retreat site=mill\n    order-back after-dead=2 calls=\"villagers\" report=8 {\n        done by=radio {\n            set bell_rung 1\n        }\n    }";
    assert!(read(&ENCOUNTERS.replace("retreat to=bridge_end nerve=quick", ordered_back)).is_ok());
    // An ambush stands in the same files and has a reader of its own.
    let ambush = "ambush den group=villagers {\n    post at=bridge face=tree_1\n    kill area=bridge_end\n    spring near=4\n    then to=bridge\n    tell\n}\n";
    let with_ambush = texts(&[ENCOUNTERS, ambush].concat());
    let ambushes = compiled(&with_ambush, crate::ambush::read);
    assert_eq!(ambushes.map(|ambushes| ambushes.len()), Ok(1));
    // The steps have a test of their own, and so have the orders, which are the other lines of a task.
    let missed = asked::missed("encounters").into_iter();
    let is_order = |missed: &String| missed.starts_with("task: ");
    let missed: Vec<_> = missed
        .filter(|missed| !missed.starts_with("steps:") && !is_order(missed))
        .collect();
    assert_eq!(missed, ["encounters: format"]);
}

#[test]
fn an_order_back_from_a_camp_at_a_site_is_looked_at_for_its_radios() {
    let ordered_back = "retreat site=mill\n    order-back after-dead=1";
    let mut texts = texts(&ENCOUNTERS.replace("retreat to=bridge_end nerve=quick", ordered_back));
    let cast = texts.get_mut("first/cast.kdl").expect("the cast");
    *cast = cast.replace("group villagers side=locals {", "group villagers side=locals {\n    life {\n        site mill\n    }");
    let warned = |texts: &Texts| {
        let sources = crate::files::read(texts, "first", &crate::files::tests::Game).unwrap_or_else(|faults| panic!("{faults:?}"));
        let told = crate::warnings(&sources);
        told.iter().any(|warning| warning.to_string().contains("radio"))
    };
    assert!(!warned(&texts), "a radio at both ends");
    let sites = texts.get_mut("maps/meadow/sites.kdl").expect("the sites");
    *sites = sites.replace("\n    radio at=bridge", "");
    assert!(warned(&texts), "no radio anywhere");
}

#[test]
fn an_attack_goes_at_whom_it_names_with_or_without_an_area() {
    let order = |line: &str| {
        let written = read(&ENCOUNTERS.replace("attack area=bridge_end", line)).expect("an order");
        written[&name("defence")].tasks[2].order.clone()
    };
    let at = |target, area: Option<&str>| Order::AttackThem {
        target,
        area: area.map(name),
    };
    assert_eq!(order("attack target=humans"), at(Who::Humans, None));
    assert_eq!(
        order("attack target=baker area=bridge_end"),
        at(Who::Character(name("baker")), Some("bridge_end"))
    );
}

#[test]
fn an_order_that_nothing_plays_is_refused_by_its_name() {
    let refused = |old: &str, new: &str| {
        assert_eq!(ENCOUNTERS.matches(old).count(), 1, "{old}");
        read(&ENCOUNTERS.replace(old, new)).unwrap_err()
    };
    for (order, told) in [
        (
            "look-for-missing",
            "'look-for-missing' cannot be compiled yet: nothing plays it",
        ),
        ("attack", "an attack goes somewhere: area= or target="),
        (
            "attack area=bridge_end\n        hold area=bridge_end",
            "an order is one line, this one has 2",
        ),
    ] {
        let line = if order.contains('\n') { 9 } else { 10 };
        let told = format!("first/encounters/defence.kdl:{line}: {told}");
        assert_eq!(refused("attack area=bridge_end", order), [told], "{order}");
    }
}

/// Left out, three dead send the camp away and the report takes six seconds.
#[test]
fn an_order_back_takes_its_numbers_from_the_line_or_the_usual_ones() {
    let with = |line: &str| {
        let text = ENCOUNTERS.replace("retreat to=bridge_end nerve=quick", &format!("retreat site=mill\n    {line}"));
        read(&text).expect("an order back")[&name("defence")].order_back.clone()
    };
    let usual = OrderBack { after_dead: 3, calls: Vec::new(), report: Seconds(6.0), done: Vec::new(), done_by: None };
    assert_eq!(with("order-back"), Some(usual));
    let told = OrderBack { after_dead: 2, calls: vec![name("villagers")], report: Seconds(8.0), done: Vec::new(), done_by: None };
    assert_eq!(with("order-back after-dead=2 calls=\"villagers\" report=8"), Some(told));
    let told_to_the_story = with("order-back {\n        done {\n            set bell_rung 1\n        }\n    }").expect("an order back");
    assert_eq!(told_to_the_story.done, [Step::Set { fact: name("bell_rung"), value: 1 }]);
    assert_eq!(told_to_the_story.done_by, None);
    for (word, way) in [("radio", OrderWay::Radio), ("shout", OrderWay::Shout)] {
        let order = with(&format!("order-back {{\n        done by={word} {{\n            set bell_rung 1\n        }}\n    }}")).expect("an order back");
        assert_eq!(order.done_by, Some(way), "{word}");
    }
}
