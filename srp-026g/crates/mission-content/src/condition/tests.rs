use mission::condition::{Comparison, Condition, Level, Quantity};
use mission::words::{Alarm, Alert, Relation};
use mission::{Company, Name, Place, Who};

use super::{Asked, Written, condition, counted};
use crate::files::{Layer, Part};
use crate::lists::{Kind, State, THING, Thing, Unit, lists};
use crate::names::{Names, Seen};

const NAMES: &[(&str, &str, Option<&str>)] = &[
    ("fact", "job_taken", None),
    ("group", "camp", None),
    ("group", "post", None),
    ("side", "bandits", None),
    ("side", "friends", None),
    ("character", "hawk", None),
    ("thing", "case", None),
    ("point", "gate", None),
    ("variant", "surprise", None),
    ("option", "ambush", Some("surprise")),
    ("option", "shelter", Some("hawk_place")),
    ("question", "medicine", None),
    ("answer", "use", Some("medicine")),
    ("answer", "keep", Some("ledger")),
    ("difficulty", "hard", None),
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

/// `job_taken == <number>`
fn job(number: f64) -> Condition {
    Condition::Numbers {
        left: Quantity::Fact(name("job_taken")),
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
    assert_eq!(read("job_taken == 1"), job(1.0));
    assert_eq!(read(" ( job_taken==1 ) "), job(1.0));
    assert_eq!(read("job_taken==-1"), job(-1.0));
    assert_eq!(
        read("job_taken == 1 and job_taken == 2 and job_taken == 3"),
        Condition::All(vec![job(1.0), job(2.0), job(3.0)])
    );
    assert_eq!(
        read("job_taken == 1 or (job_taken == 2 and not job_taken == 3)"),
        Condition::Any(vec![
            job(1.0),
            Condition::All(vec![job(2.0), not(job(3.0))])
        ])
    );
    assert_eq!(
        read("not (job_taken == 1 or job_taken == 2)"),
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
        ("alive(camp) >=", "a value is missing at the end".to_owned()),
        (
            "job_taken == 1 and",
            "a value is missing at the end".to_owned(),
        ),
        ("== 1", value("==")),
        ("job_taken == and", value("and")),
        ("job_taken == not", value("not")),
        ("job_taken == 1 and or job_taken == 2", value("or")),
        ("()", value(")")),
        ("found(case)", comparison.to_owned()),
        ("job_taken => 1", comparison.to_owned()),
        ("job_taken and job_taken == 1", comparison.to_owned()),
        (
            "humans-down() = 2",
            "two values are compared with '==', not with '='".to_owned(),
        ),
        (
            "1 <= humans-down() <= 2",
            "a comparison has two sides: join two comparisons with 'and'".to_owned(),
        ),
        (
            "job_taken == 1 or job_taken == 2 and job_taken == 3",
            mixed.to_owned(),
        ),
        ("(health(hawk) < 50", "a bracket is not closed".to_owned()),
        ("health(hawk < 50", "'<' may not stand here".to_owned()),
        ("health(", "a bracket is not closed".to_owned()),
        ("health(hawk", "a bracket is not closed".to_owned()),
        (
            "(job_taken == 1 job_taken == 2)",
            "'job_taken' may not stand here".to_owned(),
        ),
        ("job_taken == 1)", "')' may not stand here".to_owned()),
        (
            "job_taken == 1 && job_taken == 2",
            "'&&' may not stand here".to_owned(),
        ),
        ("job_taken == 007", "'007' may not stand here".to_owned()),
        ("wealth(hawk) < 50", "no reading named 'wealth'".to_owned()),
        ("humans(camp) == 1", "humans() takes no name".to_owned()),
        ("health() < 50", "health() takes one name".to_owned()),
        (
            "near(hawk) < 50",
            "near() takes 2 names, with a comma between them".to_owned(),
        ),
        (
            "near(hawk gate) < 50",
            "'gate' may not stand here".to_owned(),
        ),
        (
            "near(hawk, Gate) < 50",
            "'Gate' cannot be a name".to_owned(),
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
    let brackets = |depth| format!("{}job_taken == 1{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(read(&brackets(8)), Ok(job(1.0)));
    assert_eq!(read(&brackets(9)), Err(too_deep.clone()));
    assert!(read(&format!("{}job_taken == 1", "not ".repeat(8))).is_ok());
    let nots = format!("{}job_taken == 1", "not ".repeat(100_000));
    assert_eq!(read(&nots), Err(too_deep));
    // One behind the other is not one inside the other.
    let row = ["(job_taken == 1)"; 20].join(" and ");
    assert_eq!(read(&row), Ok(Condition::All(vec![job(1.0); 20])));
}

#[test]
fn both_sides_are_of_one_kind() {
    let kinds = "these two cannot be compared: a number stands beside a number, anything else beside its own word";
    let order = "only numbers and levels of alertness have an order: use == or !=";
    let cases = [
        ("health(hawk) < fifty", "'fifty' is no fact and no number"),
        ("killed(hawk) == calm", "'calm' is no fact and no number"),
        ("jobtaken == one", "'jobtaken' is no fact and no reading"),
        (
            "alert(camp) >= angry",
            "'angry' is none of alert: calm wary suspicious looking searching fighting",
        ),
        (
            "was-alarmed(camp) < searching",
            "'searching' is none of alarm: calm wary fighting",
        ),
        (
            "relation(bandits, friends) == friend",
            "'friend' is none of relation: hostile neutral allied",
        ),
        (
            "variant(surprise) == shelter",
            "'shelter' is no option of the variant 'surprise'",
        ),
        (
            "answer(medicine) == keep",
            "'keep' is no answer of the question 'medicine'",
        ),
        ("difficulty() == harder", "'harder' is no difficulty"),
        ("alert(camp) >= 3", kinds),
        ("alert(camp) >= was-alarmed(camp)", kinds),
        ("was-alarmed(camp) == job_taken", kinds),
        ("difficulty() == 2", kinds),
        ("answer(medicine) == answer(medicine)", kinds),
        ("relation(bandits, friends) >= neutral", order),
        ("variant(surprise) < ambush", order),
        ("answer(medicine) > none", order),
        ("difficulty() >= hard", order),
        ("health(scar) < 50", "no character named 'scar'"),
        ("alive(hawk) == 1", "'hawk' is no group, no side"),
    ];
    for (text, message) in cases {
        assert_eq!(read(text), Err(message.to_owned()), "{text}");
    }
}

#[test]
fn a_word_is_read_as_the_reading_beside_it_gives_it() {
    let read = |text| read(text).unwrap();
    let group = name("camp");
    assert_eq!(
        read("alert(camp) >= suspicious"),
        Condition::Alert {
            group: group.clone(),
            is: Comparison::AtLeast,
            level: Level::Is(Alert::Suspicious)
        }
    );
    assert_eq!(
        read("alert(camp) > alert(post)"),
        Condition::Alert {
            group: group.clone(),
            is: Comparison::More,
            level: Level::Of(name("post"))
        }
    );
    assert_eq!(
        read("was-alarmed(camp) < fighting"),
        Condition::Alarm {
            group,
            is: Comparison::Less,
            level: Level::Is(Alarm::Fighting)
        }
    );
    assert_eq!(
        read("relation(bandits, friends) == hostile"),
        Condition::Relation {
            sides: [name("bandits"), name("friends")],
            is: Relation::Hostile
        }
    );
    assert_eq!(
        read("variant(surprise) == ambush"),
        Condition::Drawn {
            variant: name("surprise"),
            option: name("ambush")
        }
    );
    let answered = |answer| Condition::Answered {
        question: name("medicine"),
        answer,
    };
    assert_eq!(read("answer(medicine) == use"), answered(Some(name("use"))));
    assert_eq!(read("answer(medicine) != none"), not(answered(None)));
    assert_eq!(
        read("difficulty() == hard"),
        Condition::Difficulty(name("hard"))
    );
}

#[test]
fn the_sides_may_stand_either_way_round() {
    for (one, other) in [
        ("fighting <= alert(camp)", "alert(camp) >= fighting"),
        ("fighting > alert(camp)", "alert(camp) < fighting"),
        ("fighting < alert(camp)", "alert(camp) > fighting"),
        ("fighting >= alert(camp)", "alert(camp) <= fighting"),
        ("ambush != variant(surprise)", "variant(surprise) != ambush"),
    ] {
        assert_eq!(read(one).unwrap(), read(other).unwrap());
    }
}

#[test]
fn a_reading_is_asked_about_a_man_a_group_a_side_or_a_place() {
    let left = |text: &str| match read(&format!("{text} == 1")) {
        Ok(Condition::Numbers { left, .. }) => left,
        other => panic!("{text}: {other:?}"),
    };
    let company = || Company::Group(name("camp"));
    assert_eq!(
        left("killed(hawk)"),
        Quantity::Killed(Who::Character(name("hawk")))
    );
    assert_eq!(
        left("killed(camp)"),
        Quantity::Killed(Who::Company(company()))
    );
    assert_eq!(left("alive(camp)"), Quantity::Alive(company()));
    assert_eq!(
        left("left(bandits)"),
        Quantity::Left(Company::Side(name("bandits")))
    );
    assert_eq!(
        left("held-by(case, humans)"),
        Quantity::HeldBy {
            thing: name("case"),
            who: Who::Humans
        }
    );
    assert_eq!(
        left("near(thing:case, nearest-human)"),
        Quantity::Near(Place::Thing(name("case")), Place::NearestHuman)
    );
    assert_eq!(
        left("near(gate, hawk)"),
        Quantity::Near(Place::Point(name("gate")), Place::Character(name("hawk")))
    );
}

#[test]
#[should_panic(expected = "is read as something else")]
fn a_bare_name_does_not_say_which_of_several_things_it_is_the_name_of() {
    let names = Names::made_of(NAMES);
    let _: Result<Name, _> = Seen::new(&names, &ASKER).read(&Kind::Who, "camp");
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
                let quantity = format!("{:?}", counted(&read, seen).unwrap());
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
    assert_eq!(said("killed(camp)"), Ok(()));
    let nothing_else =
        "in quotes stands one reading that gives a whole number or a per cent, and nothing else";
    for (text, message) in [
        ("job_taken", nothing_else),
        ("5", nothing_else),
        ("alert(camp)", nothing_else),
        ("near(hawk, gate)", nothing_else),
        ("killed(camp) == 1", "'==' may not stand here"),
        ("killed(camp", "a bracket is not closed"),
    ] {
        assert_eq!(said(text), Err(message.to_owned()), "{text}");
    }
}
