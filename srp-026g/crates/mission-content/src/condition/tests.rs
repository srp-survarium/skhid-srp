use mission::condition::{Comparison, Condition, Level, Quantity, Reading};
use mission::words::{Alarm, Alert, Relation};
use mission::{Company, Name, Spot, Whereabouts, Who};

use super::{Asked, Written, condition, counted};
use crate::files::{Layer, Part};
use crate::lists::{Kind, State, THING, Thing, Unit, lists};
use crate::names::{Names, Seen};

const NAMES: &[(&str, &str, Option<&str>)] = &[
    ("fact", "bell_rung", None),
    ("group", "herd", None),
    ("group", "flock", None),
    ("side", "millers", None),
    ("side", "locals", None),
    ("character", "baker", None),
    ("thing", "sack", None),
    ("point", "bridge", None),
    ("area", "bridge_end", None),
    ("variant", "weather", None),
    ("option", "rain", Some("weather")),
    ("option", "market", Some("stall_place")),
    ("question", "toll", None),
    ("answer", "pay", Some("toll")),
    ("answer", "wait", Some("price")),
    ("difficulty", "hard", None),
    ("objective", "find_jars", None),
];

const ASKER: Layer = Layer::Mission(Part::Other);

fn read(text: &str) -> Result<Condition, String> {
    let written = Written::read(text).map_err(|why| why.to_string())?;
    let names = Names::made_of(NAMES);
    let names = Seen::new(&names, &ASKER);
    condition(&written, names).map_err(|what| what.to_string())
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// `bell_rung == <number>`
fn job(number: f64) -> Condition {
    Condition::Numbers {
        left: Quantity::Fact(name("bell_rung")),
        is: Comparison::Equal,
        right: Quantity::Number(number),
    }
}

fn not(condition: Condition) -> Condition {
    Condition::Not(Box::new(condition))
}

#[test]
fn comparisons_are_joined_with_and_or_not_and_brackets() {
    let read = |text| read(text).unwrap();
    assert_eq!(read("bell_rung == 1"), job(1.0));
    assert_eq!(read(" ( bell_rung==1 ) "), job(1.0));
    assert_eq!(read("bell_rung==-1"), job(-1.0));
    assert_eq!(
        read("bell_rung == 1 and bell_rung == 2 and bell_rung == 3"),
        Condition::All(vec![job(1.0), job(2.0), job(3.0)])
    );
    assert_eq!(
        read("bell_rung == 1 or (bell_rung == 2 and not bell_rung == 3)"),
        Condition::Any(vec![
            job(1.0),
            Condition::All(vec![job(2.0), not(job(3.0))])
        ])
    );
    assert_eq!(
        read("not (bell_rung == 1 or bell_rung == 2)"),
        not(Condition::Any(vec![job(1.0), job(2.0)]))
    );
}

#[test]
fn a_slip_of_a_hand_is_told_for_what_it_is() {
    let value = |word: &str| format!("a value is wanted where '{word}' stands");
    let comparison = "a comparison is wanted: a value, one of == != < <= > >=, and a value";
    let mixed =
        "'and' and 'or' stand side by side: put brackets round the part that belongs together";
    let cases = [
        ("", "a value is missing at the end".to_owned()),
        ("alive(herd) >=", "a value is missing at the end".to_owned()),
        (
            "bell_rung == 1 and",
            "a value is missing at the end".to_owned(),
        ),
        ("== 1", value("==")),
        ("bell_rung == and", value("and")),
        ("bell_rung == not", value("not")),
        ("bell_rung == 1 and or bell_rung == 2", value("or")),
        ("()", value(")")),
        ("found(sack)", comparison.to_owned()),
        ("bell_rung => 1", comparison.to_owned()),
        ("bell_rung and bell_rung == 1", comparison.to_owned()),
        (
            "humans-down() = 2",
            "two values are compared with '==', not with '='".to_owned(),
        ),
        (
            "1 <= humans-down() <= 2",
            "a comparison has two sides: join two comparisons with 'and'".to_owned(),
        ),
        (
            "bell_rung == 1 or bell_rung == 2 and bell_rung == 3",
            mixed.to_owned(),
        ),
        ("(health(baker) < 50", "a bracket is not closed".to_owned()),
        ("health(baker < 50", "'<' may not stand here".to_owned()),
        ("health(", "a bracket is not closed".to_owned()),
        ("health(baker", "a bracket is not closed".to_owned()),
        (
            "(bell_rung == 1 bell_rung == 2)",
            "'bell_rung' may not stand here".to_owned(),
        ),
        ("bell_rung == 1)", "')' may not stand here".to_owned()),
        (
            "bell_rung == 1 && bell_rung == 2",
            "'&&' may not stand here".to_owned(),
        ),
        ("bell_rung == 007", "'007' may not stand here".to_owned()),
        ("wealth(baker) < 50", "no reading named 'wealth'".to_owned()),
        ("humans(herd) == 1", "humans() takes no name".to_owned()),
        ("health() < 50", "health() takes one name".to_owned()),
        (
            "near(baker) < 50",
            "near() takes 2 names, with a comma between them".to_owned(),
        ),
        (
            "near(baker bridge) < 50",
            "'bridge' may not stand here".to_owned(),
        ),
        (
            "near(baker, Bridge) < 50",
            "'Bridge' cannot be a name".to_owned(),
        ),
        (
            "health(nearest-human) < 50",
            "'nearest-human' cannot be a name".to_owned(),
        ),
    ];
    for (text, message) in cases {
        assert_eq!(read(text), Err(message), "{text}");
    }
}

#[test]
fn a_condition_goes_only_so_deep() {
    let too_deep =
        "more than 8 brackets and 'not' stand inside each other: say it more simply".to_owned();
    let brackets = |depth| format!("{}bell_rung == 1{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(read(&brackets(8)), Ok(job(1.0)));
    assert_eq!(read(&brackets(9)), Err(too_deep.clone()));
    assert!(read(&format!("{}bell_rung == 1", "not ".repeat(8))).is_ok());
    let nots = format!("{}bell_rung == 1", "not ".repeat(100_000));
    assert_eq!(read(&nots), Err(too_deep));
    // One behind the other is not one inside the other.
    let row = ["(bell_rung == 1)"; 20].join(" and ");
    assert_eq!(read(&row), Ok(Condition::All(vec![job(1.0); 20])));
}

#[test]
fn both_sides_are_of_one_kind() {
    let kinds = "these two cannot be compared: a number stands beside a number, anything else beside its own word";
    let order = "only numbers and levels of alertness have an order: use == or !=";
    let cases = [
        ("health(baker) < fifty", "'fifty' is no fact and no number"),
        ("killed(baker) == calm", "'calm' is no fact and no number"),
        ("jobtaken == one", "'jobtaken' is no fact and no reading"),
        (
            "alert(herd) >= angry",
            "'angry' is none of alert: calm wary suspicious looking searching fighting",
        ),
        (
            "was-alarmed(herd) < searching",
            "'searching' is none of alarm: calm wary fighting",
        ),
        (
            "relation(millers, locals) == friend",
            "'friend' is none of relation: hostile neutral allied",
        ),
        (
            "variant(weather) == market",
            "'market' is no option of the variant 'weather'",
        ),
        (
            "answer(toll) == wait",
            "'wait' is no answer of the question 'toll'",
        ),
        ("difficulty() == harder", "'harder' is no difficulty"),
        ("alert(herd) >= 3", kinds),
        ("alert(herd) >= was-alarmed(herd)", kinds),
        ("was-alarmed(herd) == bell_rung", kinds),
        ("difficulty() == 2", kinds),
        ("answer(toll) == answer(toll)", kinds),
        ("relation(millers, locals) >= neutral", order),
        ("variant(weather) < rain", order),
        ("answer(toll) > none", order),
        ("difficulty() >= hard", order),
        ("health(tinker) < 50", "no character named 'tinker'"),
        ("alive(baker) == 1", "'baker' is no group, no side"),
        ("sees(tinker, bridge_end) > 0", "no character named 'tinker'"),
        ("sees(herd, bridge_end) > 0", "no character named 'herd'"),
        ("sees(baker, bridge) > 0", "no area named 'bridge'"),
        ("sees(baker, cellar) > 0", "no area named 'cellar'"),
    ];
    for (text, message) in cases {
        assert_eq!(read(text), Err(message.to_owned()), "{text}");
    }
}

#[test]
fn a_word_is_read_as_the_reading_beside_it_gives_it() {
    let read = |text| read(text).unwrap();
    let group = name("herd");
    assert_eq!(
        read("alert(herd) >= suspicious"),
        Condition::Alert {
            group: group.clone(),
            is: Comparison::AtLeast,
            level: Level::Is(Alert::Suspicious)
        }
    );
    assert_eq!(
        read("alert(herd) > alert(flock)"),
        Condition::Alert {
            group: group.clone(),
            is: Comparison::More,
            level: Level::Of(name("flock"))
        }
    );
    assert_eq!(
        read("was-alarmed(herd) < fighting"),
        Condition::Alarm {
            group,
            is: Comparison::Less,
            level: Level::Is(Alarm::Fighting)
        }
    );
    assert_eq!(
        read("relation(millers, locals) == hostile"),
        Condition::Relation {
            sides: [name("millers"), name("locals")],
            is: Relation::Hostile
        }
    );
    assert_eq!(
        read("variant(weather) == rain"),
        Condition::Drawn {
            variant: name("weather"),
            option: name("rain")
        }
    );
    let answered = |answer| Condition::Answered {
        question: name("toll"),
        answer,
    };
    assert_eq!(read("answer(toll) == pay"), answered(Some(name("pay"))));
    assert_eq!(read("answer(toll) != none"), not(answered(None)));
    assert_eq!(
        read("difficulty() == hard"),
        Condition::Difficulty(name("hard"))
    );
}

#[test]
fn the_sides_may_stand_either_way_round() {
    for (one, other) in [
        ("fighting <= alert(herd)", "alert(herd) >= fighting"),
        ("fighting > alert(herd)", "alert(herd) < fighting"),
        ("fighting < alert(herd)", "alert(herd) > fighting"),
        ("fighting >= alert(herd)", "alert(herd) <= fighting"),
        ("rain != variant(weather)", "variant(weather) != rain"),
    ] {
        assert_eq!(read(one).unwrap(), read(other).unwrap());
    }
}

#[test]
fn a_reading_is_asked_about_a_man_a_group_a_side_or_a_place() {
    let left = |text: &str| match read(&format!("{text} == 1")) {
        Ok(Condition::Numbers {
            left: Quantity::Reading(reading),
            ..
        }) => reading,
        other => panic!("{text}: {other:?}"),
    };
    let company = || Company::Group(name("herd"));
    assert_eq!(
        left("killed(baker)"),
        Reading::Killed(Who::Character(name("baker")))
    );
    assert_eq!(
        left("killed(herd)"),
        Reading::Killed(Who::Company(company()))
    );
    assert_eq!(left("alive(herd)"), Reading::Alive(company()));
    assert_eq!(
        left("left(millers)"),
        Reading::Left(Company::Side(name("millers")))
    );
    assert_eq!(
        left("sees(baker, bridge_end)"),
        Reading::Sees {
            by: name("baker"),
            area: name("bridge_end")
        }
    );
    assert_eq!(
        left("held-by(sack, humans)"),
        Reading::HeldBy {
            thing: name("sack"),
            who: Who::Humans
        }
    );
    assert_eq!(
        left("near(thing:sack, nearest-human)"),
        Reading::Near(
            Whereabouts::At(Spot::Thing(name("sack"))),
            Whereabouts::NearestHuman
        )
    );
    assert_eq!(
        left("near(bridge, baker)"),
        Reading::Near(
            Whereabouts::At(Spot::Point(name("bridge"))),
            Whereabouts::At(Spot::Character(name("baker")))
        )
    );
}

#[test]
fn what_the_story_knows_itself_is_no_reading_of_the_match() {
    let left = |text: &str| match read(&format!("{text} == 1")) {
        Ok(Condition::Numbers { left, .. }) => left,
        other => panic!("{text}: {other:?}"),
    };
    assert_eq!(left("done(find_jars)"), Quantity::Done(name("find_jars")));
    assert_eq!(
        left("failed(find_jars)"),
        Quantity::Failed(name("find_jars"))
    );
    assert_eq!(left("restarts-used()"), Quantity::RestartsUsed);
}

#[test]
#[should_panic(expected = "is read as something else")]
fn a_bare_name_does_not_say_which_of_several_things_it_is_the_name_of() {
    let names = Names::made_of(NAMES);
    let _: Result<Name, _> = Seen::new(&names, &ASKER).read(&Kind::Who, "herd");
}

/// Everything a slot of this kind takes, with the things to be named for it.
fn samples(kind: &Kind) -> Vec<(String, Option<Thing>)> {
    let named = |thing: &Thing| (format!("a_{}", thing.0.replace('-', "_")), Some(*thing));
    let mut samples: Vec<_> = kind.things().iter().map(named).collect();
    samples.extend(kind.words().iter().map(|word| (word.to_string(), None)));
    if *kind == Kind::Place {
        let (name, thing) = named(&Thing("thing"));
        samples.push((format!("{THING}{name}"), thing));
    }
    samples
}

/// A reading that is new in the lists, or asks or gives something else than before, has to be answered here.
#[test]
fn every_reading_of_the_lists_is_read_with_everything_it_may_be_asked_about() {
    for (reading, form) in lists().readings() {
        assert_eq!(form.state, State::Built, "{reading}");
        let about: Vec<_> = form.of.iter().map(samples).collect();
        assert!(about.iter().all(|samples| !samples.is_empty()), "{reading}");
        for sample in 0..about.iter().map(Vec::len).max().unwrap_or(1) {
            let about: Vec<_> = about
                .iter()
                .map(|samples| samples[sample % samples.len()].clone())
                .collect();
            let mut names: Vec<(&str, String, Option<String>)> = about
                .iter()
                .filter_map(|(word, thing)| {
                    let bare = word.strip_prefix(THING).unwrap_or(word);
                    thing.map(|thing| (thing.0, bare.to_owned(), None))
                })
                .collect();
            let words: Vec<&str> = about.iter().map(|(word, _)| word.as_str()).collect();
            let gives = match &form.gives {
                Kind::Number(..) => "1".to_owned(),
                Kind::Word(list) => lists().words(list)[0].word.to_owned(),
                Kind::NameOf(things) => {
                    let outer = words.first().map(|word| word.to_string());
                    names.push((things[0].0, "given".to_owned(), outer));
                    "given".to_owned()
                }
                other => panic!("{reading} gives {other}"),
            };
            let names: Vec<_> = names
                .iter()
                .map(|(thing, name, outer)| (*thing, name.as_str(), outer.as_deref()))
                .collect();
            let names = Names::made_of(&names);
            let seen = Seen::new(&names, &ASKER);
            let asked = format!("{reading}({})", words.join(", "));
            let written = Written::read(&format!("{asked} == {gives}")).unwrap();
            let means = condition(&written, seen);
            assert!(means.is_ok(), "{asked}: {means:?}");
            let read = Asked::counted(&asked);
            let whole = matches!(form.gives, Kind::Number(Unit::Whole | Unit::Percent, _));
            assert_eq!(read.is_ok(), whole, "{asked}");
            if let Ok(read) = read {
                let quantity = match counted(&read, seen).unwrap() {
                    Quantity::Reading(reading) => format!("{reading:?}"),
                    of_the_story => format!("{of_the_story:?}"),
                };
                let called = quantity.split(|c: char| !c.is_alphanumeric()).next();
                assert_eq!(called, Some(format!("{:?}", read.kind).as_str()));
            }
        }
    }
}

#[test]
fn one_reading_is_counted_and_nothing_else() {
    let said = |text| {
        Asked::counted(text)
            .map(drop)
            .map_err(|why| why.to_string())
    };
    assert_eq!(said("killed(herd)"), Ok(()));
    let nothing_else =
        "in quotes stands one reading that gives a whole number or a per cent, and nothing else";
    for (text, message) in [
        ("bell_rung", nothing_else),
        ("5", nothing_else),
        ("alert(herd)", nothing_else),
        ("near(baker, bridge)", nothing_else),
        ("killed(herd) == 1", "'==' may not stand here"),
        ("killed(herd", "a bracket is not closed"),
    ] {
        assert_eq!(said(text), Err(message.to_owned()), "{text}");
    }
}
