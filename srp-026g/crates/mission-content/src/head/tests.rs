use mission::{Alias, Choice, Distances, Fact, Head, Humans, Metres, Name, Seconds, Text, Variant};

use crate::check::check;
use crate::read::asked;
use crate::{Fault, format, kdl};

const HEAD: &str = r#"format 1
// A sack of flour is gone. Somebody has to find it.
mission errand version=2 {
    title "The Errand"
    about "The baker has lost it. Bring it to the mill."
    map "valley"
    humans 1 3
    time-limit 1020
    restarts 2
    start at=meadow_start
    difficulties easy normal
    distances near=60 floor=3
    pay bonus=40000

    fact bell_rung 0 min=0 max=1

    variant stall_place {
        option market {
            let stall market_stall
        }
        option barn weight=2 {
            let stall barn
        }
    }

    stages crossing herd
    tracks jars
}
"#;

fn read(text: &str) -> Result<Head, Vec<Fault>> {
    let nodes = kdl::read(text)?;
    let (_, format) = format::read(&nodes).map_err(|fault| vec![fault])?;
    super::read(check(nodes, "mission-file", format)?.lines())
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// The messages for `HEAD` with `old` replaced by `new`.
fn said(old: &str, new: &str) -> Vec<String> {
    assert_eq!(HEAD.matches(old).count(), 1, "{old}");
    let faults = read(&HEAD.replace(old, new)).expect_err(new);
    faults
        .iter()
        .map(|fault| fault.in_file("mission.kdl"))
        .collect()
}

#[test]
fn a_head_reads_into_its_values() {
    let choice = |word, weight, names| Choice {
        name: name(word),
        weight,
        aliases: vec![Alias {
            name: name("stall"),
            names: name(names),
        }],
    };
    let expected = Head {
        light: None,
        name: name("errand"),
        version: 2,
        title: Text::read("The Errand").unwrap(),
        about: Text::read("The baker has lost it. Bring it to the mill.").unwrap(),
        map: "valley".to_owned(),
        humans: Humans { least: 1, most: 3 },
        time_limit: Seconds(1020.0),
        restarts: 2,
        left_behind: None,
        start: name("meadow_start"),
        difficulties: vec![name("easy"), name("normal")],
        distances: Some(Distances {
            near: Some(Metres(60.0)),
            far: None,
            floor: Some(3),
        }),
        facts: vec![Fact {
            name: name("bell_rung"),
            start: 0,
            min: 0,
            max: 1,
        }],
        variants: vec![Variant {
            name: name("stall_place"),
            options: vec![
                choice("market", None, "market_stall"),
                choice("barn", Some(2), "barn"),
            ],
        }],
        stages: vec![name("crossing"), name("herd")],
        tracks: vec![name("jars")],
        bonus: Some(40000),
        outcomes: Vec::new(),
    };
    assert_eq!(read(HEAD), Ok(expected));
}

#[test]
fn a_head_asks_for_everything_the_lists_have_for_it() {
    // With the line that `HEAD` leaves out: added here, it moves no line number of the other tests.
    let with_all = HEAD.replace("    pay bonus=40000\n", "    pay bonus=40000\n    left-behind 30\n");
    assert_eq!(read(&with_all).unwrap().left_behind, Some(Metres(30.0)));
    read(HEAD).unwrap();
    // A light is what a mission may name; the head above is without one.
    let lit = read(&HEAD.replace("    humans 1 3\n", "    humans 1 3\n    light moonlit\n")).unwrap();
    assert_eq!(lit.light.as_ref().map(ToString::to_string).as_deref(), Some("moonlit"));
    // The format is read before the lines are; outcome conditions are parsed later in compile via Reader.
    assert_eq!(asked::missed("mission-file"), ["mission-file: format", "mission: outcome"]);
}

#[test]
fn what_a_head_may_leave_out_it_may_leave_out() {
    let short = HEAD
        .replace("    distances near=60 floor=3\n    pay bonus=40000\n", "")
        .replace("    tracks jars\n", "")
        .replace("    fact bell_rung 0 min=0 max=1\n", "");
    let mission = read(&short).unwrap();
    assert_eq!((mission.distances, mission.bonus), (None, None));
    assert_eq!((mission.tracks, mission.facts), (vec![], vec![]));
}

#[test]
fn the_least_a_number_may_be_is_allowed() {
    let least = HEAD
        .replace("restarts 2", "restarts 0")
        .replace("time-limit 1020", "time-limit 1")
        .replace("near=60", "near=0")
        .replace("weight=2", "weight=1");
    let mission = read(&least).unwrap();
    assert_eq!((mission.restarts, mission.time_limit), (0, Seconds(1.0)));
}

#[test]
fn a_file_begins_with_a_format_that_a_reader_knows() {
    assert!(read(&HEAD.replace("format 1", "format proposed")).is_ok());
    for missing in [
        "",
        "version 1",
        "format",
        "format 1 2",
        "format 1 kind=2",
        "format 1 {\n}",
    ] {
        assert_eq!(
            said("format 1", missing),
            ["mission.kdl:1: a file begins with its format: 'format 1'"],
            "{missing}"
        );
    }
    assert_eq!(
        read("").unwrap_err()[0].in_file("a.kdl"),
        "a.kdl:1: a file begins with its format: 'format 1'"
    );
    let unknown = ["mission.kdl:1: no reader knows the format '7' (known: 1 proposed)"];
    assert_eq!(said("format 1", "format 7"), unknown);
}

#[test]
fn a_line_that_is_not_of_the_lists_is_refused_with_its_place() {
    for (old, new, message) in [
        (
            "    restarts 2",
            "    restart 2",
            "9: 'restart' may not stand in a block 'mission'",
        ),
        (
            "        option market {",
            "        fact market {",
            "18: 'fact' may not stand in a block 'variant'",
        ),
        (
            "    restarts 2\n",
            "",
            "3: the block 'mission' needs a line 'restarts'",
        ),
        (
            "    restarts 2",
            "    restarts 2\n    restarts 3",
            "10: 'restarts' stands twice (first at line 9)",
        ),
        (
            "humans 1 3",
            "humans 3",
            "7: humans needs more values (it is written: humans <whole number> <whole number>)",
        ),
        (
            "start at=meadow_start",
            "start meadow_start",
            "10: start has a value too many (it is written: start at=<respawn-group>)",
        ),
        (
            "start at=meadow_start",
            "start",
            "10: start needs at= (it is written: start at=<respawn-group>)",
        ),
        (
            "near=60",
            "nearest=60",
            "12: distances has no nearest= (it is written: \
             distances [near=<metres, 0 and up>] [far=<metres, 0 and up>] [floor=<whole number, 0 and up>])",
        ),
        (
            "tracks jars",
            "tracks jars {\n    }",
            "27: tracks has no block (it is written: tracks <track> ...)",
        ),
        (
            "tracks jars",
            "tracks",
            "27: tracks needs more values (it is written: tracks <track> ...)",
        ),
    ] {
        assert_eq!(said(old, new), [format!("mission.kdl:{message}")], "{new}");
    }
    // The faults come in the order of their lines, whatever finds them.
    let two = read(
        &HEAD
            .replace("    restarts 2\n", "")
            .replace("weight=2", "weight=0"),
    )
    .unwrap_err();
    assert_eq!(
        two.iter().map(|fault| fault.line).collect::<Vec<_>>(),
        [3, 20]
    );
    let empty = read("format 1\nmission errand version=1\n").unwrap_err();
    let message = "a.kdl:2: mission needs a block (it is written: mission NAME version=<whole number, 1 and up> { ... })";
    assert_eq!(
        empty
            .iter()
            .map(|fault| fault.in_file("a.kdl"))
            .collect::<Vec<_>>(),
        [message]
    );
}

#[test]
fn a_value_that_is_not_of_its_kind_is_refused() {
    let in_quotes = "stands in quotes: a name or a number is never quoted, only a text is";
    let no_name =
        "cannot be a name: a name is made of small letters, digits and _, and begins with a letter";
    for (old, new, message) in [
        (
            "at=meadow_start",
            "at=\"meadow_start\"",
            format!("10: start at=: \"meadow_start\" {in_quotes}").as_str(),
        ),
        (
            "restarts 2",
            "restarts \"2\"",
            format!("9: restarts: \"2\" {in_quotes}").as_str(),
        ),
        (
            "at=meadow_start",
            "at=yard-start",
            format!("10: start at=: 'yard-start' {no_name}").as_str(),
        ),
        (
            "mission errand",
            "mission 5",
            format!("3: mission: '5' {no_name}").as_str(),
        ),
        (
            "map \"valley\"",
            "map valley",
            "6: map: 'valley' stands without quotes: it is written in quotes",
        ),
        (
            "title \"The Errand\"",
            "title errand",
            "4: title: 'errand' stands without quotes: it is written in quotes",
        ),
        (
            "restarts 2",
            "restarts two",
            "9: restarts: 'two' is no whole number",
        ),
        (
            "restarts 2",
            "restarts 2.5",
            "9: restarts: '2.5' is no whole number",
        ),
        (
            "time-limit 1020",
            "time-limit long",
            "8: time-limit: 'long' is no number",
        ),
        (
            "time-limit 1020",
            "time-limit 0.5",
            "8: time-limit: 0.5 is under 1, the least this may be",
        ),
        (
            "near=60",
            "near=-1",
            "12: distances near=: -1 is under 0, the least this may be",
        ),
        (
            "weight=2",
            "weight=0",
            "21: option weight=: 0 is under 1, the least this may be",
        ),
    ] {
        assert_eq!(said(old, new), [format!("mission.kdl:{message}")], "{new}");
    }
}

#[test]
fn a_mission_asks_for_no_more_restarts_than_a_match_counts() {
    assert_eq!(said("restarts 2", "restarts 256"), ["mission.kdl:9: restarts 256: none to 255"]);
}

#[test]
fn a_mission_has_one_to_three_players_and_facts_inside_their_ranges() {
    for (least, most) in [(0, 3), (3, 1), (1, 4)] {
        let message =
            format!("mission.kdl:7: humans {least} {most}: one to three players, the least first");
        assert_eq!(
            said("humans 1 3", &format!("humans {least} {most}")),
            [message]
        );
    }
    let two = "fact bell_rung 5 min=0 max=1\n    fact called 0 min=1 max=0";
    assert_eq!(
        said("fact bell_rung 0 min=0 max=1", two),
        [
            "mission.kdl:15: the fact 'bell_rung' starts at 5, outside its range 0 to 1",
            "mission.kdl:16: the fact 'called': its least (1) is above its most (0)",
        ]
    );
}

#[test]
fn an_alias_stands_for_one_thing_whatever_is_drawn() {
    let twice = |line, first| {
        format!(
            "mission.kdl:{line}: the alias 'stall' is given twice (first at line {first}): once in each option of one variant"
        )
    };
    let barn = "let stall barn";
    assert_eq!(
        said(&format!("            {barn}\n"), ""),
        [
            "mission.kdl:21: the option 'barn' does not give the alias 'stall', and another option of its variant does"
        ]
    );
    assert_eq!(
        said(barn, &format!("{barn}\n            let stall market_stall")),
        [twice(23, 22)]
    );
    let variant = format!(
        "variant weather {{\n        option rain {{\n            {barn}\n        }}\n    }}\n    stages crossing herd"
    );
    assert_eq!(said("stages crossing herd", &variant), [twice(28, 19)]);
}
