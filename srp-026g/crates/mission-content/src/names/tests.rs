use std::collections::BTreeSet;

use crate::files::tests::{said, with};
use crate::lists::{Block, Holds, Kind, Thing, lists};

const HEAD: &str = "first/mission.kdl";
const CAST: &str = "first/cast.kdl";
const STAGE: &str = "first/stages/approach.kdl";
const THINGS: &str = "first/things.kdl";

/// Each case: a file, what stands in it, what stands there instead, and what is said.
fn tell(cases: &[(&str, &str, &str, &str)]) {
    for (path, old, new, message) in cases {
        assert_eq!(said(&with(path, old, new)), [*message], "{new}");
    }
}

#[test]
fn a_name_that_nothing_gives_is_told_where_it_is_asked_for() {
    tell(&[
        (
            STAGE,
            "enter=gate_front",
            "enter=gate_back",
            "first/stages/approach.kdl:3: no area named 'gate_back'",
        ),
        (
            HEAD,
            "stages approach",
            "stages approach camp",
            "first/mission.kdl:20: no stage named 'camp'",
        ),
        (
            STAGE,
            "        timer slow 30\n",
            "        cancel slaw\n",
            "first/stages/approach.kdl:5: no timer named 'slaw'",
        ),
        (
            CAST,
            "look=scout",
            "look=scouts",
            "first/cast.kdl:4: no look named 'scouts'",
        ),
        (
            "shared/profiles.kdl",
            "base=man",
            "base=woman",
            "shared/profiles.kdl:4: no profile named 'woman'",
        ),
        (
            "maps/yard/points.kdl",
            "    start_1\n",
            "    start_2\n",
            "maps/yard/points.kdl:6: no point named 'start_2'",
        ),
        (
            THINGS,
            "gate start_1",
            "gate start_2",
            "first/things.kdl:2: no point named 'start_2'",
        ),
        (
            STAGE,
            "order scouts",
            "order scout",
            "first/stages/approach.kdl:10: 'scout' is no character, no group, no side and not 'humans'",
        ),
        (
            STAGE,
            "say radio",
            "say raven",
            "first/stages/approach.kdl:6: 'raven' is no character and not 'radio'",
        ),
        (
            STAGE,
            "at=nearest-human",
            "at=nowhere",
            "first/stages/approach.kdl:7: 'nowhere' is no point, no character, no crate and not 'nearest-human'",
        ),
        (
            STAGE,
            "at=thing:case",
            "at=thing:cases",
            "first/stages/approach.kdl:8: no thing named 'cases'",
        ),
        (
            CAST,
            "if-dead=restart",
            "if-dead=nowhere",
            "first/cast.kdl:6: 'nowhere' is no stage and not 'restart' and not 'fail'",
        ),
        (
            HEAD,
            "let meeting gate",
            "let meeting gates",
            "first/mission.kdl:14: 'gates' is no point, no area, no route, no site, no group, no scene, no camera",
        ),
    ]);
}

#[test]
fn faults_are_told_in_the_order_of_the_lines() {
    let mut texts = with(STAGE, "enter=gate_front", "enter=gate_back");
    let stage = texts.get_mut(STAGE).unwrap();
    *stage = stage.replace("say radio", "say raven");
    assert_eq!(
        said(&texts),
        [
            "first/stages/approach.kdl:3: no area named 'gate_back'",
            "first/stages/approach.kdl:6: 'raven' is no character and not 'radio'",
        ]
    );
}

#[test]
fn a_condition_asks_for_names_too() {
    let rule = |condition: &str| {
        let on = format!("who=hawk if=\"{condition}\" {{");
        said(&with(STAGE, "who=hawk {", &on))
    };
    for good in [
        "killed(hawk) == 0 and job_taken == 1",
        "near(meeting, hawk) > 5",
        "variant(way) == left",
        "answer(way_on) == stay",
        "answer(way_on) == none",
    ] {
        assert_eq!(rule(good), [""; 0], "{good}");
    }
    for (condition, message) in [
        (
            "killed(raven) == 1",
            "'raven' is no character, no group, no side and not 'humans'",
        ),
        (
            "near(meeting, raven) > 5",
            "'raven' is no point, no character, no crate and not 'nearest-human'",
        ),
        (
            "variant(way) == stay",
            "'stay' is no option of the variant 'way'",
        ),
        (
            "answer(way_on) == left",
            "'left' is no answer of the question 'way_on'",
        ),
        (
            "job_taken = 1",
            "on if=: two values are compared with '==', not with '='",
        ),
    ] {
        assert_eq!(
            rule(condition),
            [format!("first/stages/approach.kdl:3: {message}")]
        );
    }
}

#[test]
fn a_task_counts_a_fact_or_a_reading() {
    let task = |counts: &str| {
        let mut texts = with(STAGE, "format 1", "format 1");
        let objective = format!(
            "format 1\nobjective go order=1 count=1 counts={counts} {{\n    short \"Go\"\n    goal \"Go.\"\n    text \"Go on.\"\n}}\n"
        );
        texts.insert("first/objectives.kdl".to_owned(), objective);
        said(&texts)
    };
    for (counts, message) in [
        ("job_taken", None),
        ("\"killed(scouts)\"", None),
        ("job_done", Some("no fact named 'job_done'")),
        (
            "\"killed(scout)\"",
            Some("'scout' is no character, no group, no side and not 'humans'"),
        ),
        (
            "\"job_taken\"",
            Some(
                "objective counts=: in quotes stands one reading that gives a whole number or a per cent, and nothing else",
            ),
        ),
    ] {
        let told = message.map(|message| format!("first/objectives.kdl:2: {message}"));
        assert_eq!(task(counts), Vec::from_iter(told), "{counts}");
    }
}

#[test]
fn a_name_is_given_once_for_its_kind() {
    tell(&[
        (
            THINGS,
            "thing case carried at=\"gate start_1\"",
            "thing case document at=\"gate\"\nthing case carried at=\"gate start_1\"",
            "first/things.kdl:3: the thing 'case' is named twice (first at first/things.kdl:2)",
        ),
        (
            HEAD,
            "option right {",
            "option left {",
            "first/mission.kdl:16: the option 'left' is named twice (first at first/mission.kdl:13)",
        ),
        (
            "maps/yard/points.kdl",
            "point gate",
            "point start_1",
            "maps/yard/points.kdl:4: the point 'start_1' is named twice (first at maps/yard/points.kdl:3)",
        ),
    ]);
    // Two kinds that no value takes both of may share a name: a pose is called 'sit', too.
    assert_eq!(
        said(&with(THINGS, "thing case", "thing sit")),
        ["first/stages/approach.kdl:8: no thing named 'case'"]
    );
}

#[test]
fn a_name_is_not_a_word_with_a_meaning_of_its_own() {
    let reserved = |place: &str, name: &str, thing: &str| {
        format!(
            "{place}: '{name}' has a meaning of its own in the language and cannot be the name of a {thing}"
        )
    };
    tell(&[
        (
            CAST,
            "character hawk",
            "character radio",
            &reserved("first/cast.kdl:4", "radio", "character"),
        ),
        (
            CAST,
            "group scouts",
            "group humans",
            &reserved("first/cast.kdl:3", "humans", "group"),
        ),
        (
            CAST,
            "side friends",
            "side humans",
            &reserved("first/cast.kdl:2", "humans", "side"),
        ),
        (
            STAGE,
            "answer stay",
            "answer none",
            &reserved("first/stages/approach.kdl:14", "none", "answer"),
        ),
        (
            "shared/factions.kdl",
            "faction loners",
            "faction friend",
            &reserved("shared/factions.kdl:2", "friend", "faction"),
        ),
    ]);
    let mut texts = with(STAGE, "format 1", "format 1");
    texts.insert(
        "first/stages/restart.kdl".to_owned(),
        "format 1\nstage restart {\n}\n".to_owned(),
    );
    assert_eq!(
        said(&texts),
        [reserved("first/stages/restart.kdl:2", "restart", "stage")]
    );
}

#[test]
fn a_name_that_could_mean_two_things_is_refused() {
    let word = |name: &str| {
        format!(
            "first/mission.kdl:11: the fact '{name}' is named like a word that conditions compare: \"... == {name}\" would mean the fact"
        )
    };
    let either = "a file could mean either";
    for name in ["calm", "hostile", "killed", "none"] {
        tell(&[(HEAD, "fact job_taken", &format!("fact {name}"), &word(name))]);
    }
    tell(&[
        (
            HEAD,
            "fact job_taken",
            "fact left_way 0 min=0 max=1\n    fact right",
            &format!(
                "first/mission.kdl:12: the fact 'right' is named like the option at first/mission.kdl:17: {either}"
            ),
        ),
        (
            HEAD,
            "fact job_taken",
            "fact stay",
            &format!(
                "first/mission.kdl:11: the fact 'stay' is named like the answer at first/stages/approach.kdl:14: {either}"
            ),
        ),
        (
            CAST,
            "side friends with-players=#true",
            "side scouts with-players=#true",
            &format!(
                "first/cast.kdl:3: the group 'scouts' is named like the side at first/cast.kdl:2: {either}"
            ),
        ),
        (
            CAST,
            "character hawk",
            "character scouts",
            &format!(
                "first/cast.kdl:4: the character 'scouts' is named like the group at first/cast.kdl:3: {either}"
            ),
        ),
        (
            CAST,
            "character hawk",
            "character start_1",
            &format!(
                "first/cast.kdl:4: the character 'start_1' is named like the point at maps/yard/points.kdl:3: {either}"
            ),
        ),
        (
            "maps/yard/areas.kdl",
            "area gate_front",
            "area gate",
            &format!(
                "maps/yard/points.kdl:4: the point 'gate' is named like the area at maps/yard/areas.kdl:3: {either}"
            ),
        ),
    ]);
}

/// What the files whose path begins so give names to, and what they ask for by name.
fn kinds(path: &str) -> (BTreeSet<Thing>, BTreeSet<Thing>) {
    let files = lists()
        .files()
        .iter()
        .filter(|file| file.path.starts_with(path));
    let lines = |holds| {
        if let Holds::Lines(block) = holds {
            Some(block)
        } else {
            None
        }
    };
    let mut blocks: Vec<&str> = files.filter_map(|file| lines(file.holds)).collect();
    let (mut seen, mut given, mut asked) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    while let Some(block) = blocks.pop() {
        if !seen.insert(block) {
            continue;
        }
        for line in lists().block(block) {
            for slot in line.values.iter().chain(&line.named) {
                match &slot.kind {
                    Kind::New(thing) => drop(given.insert(*thing)),
                    kind => asked.extend(kind.things()),
                }
            }
            match &line.block {
                Block::May(inner) | Block::Must(inner) => blocks.push(inner),
                Block::Names(kind) => asked.extend(kind.things()),
                Block::None => {}
            }
        }
    }
    (given, asked)
}

/// Why no name hides another and none is out of sight: a change of the lists that lets it happen needs a rule.
#[test]
fn a_kind_is_named_in_one_place_and_not_asked_for_in_a_wider_one() {
    let (shared, asked_by_shared) = kinds("shared/");
    let (map, asked_by_map) = kinds("maps/");
    let (mission, _) = kinds("*/");
    assert!(shared.is_disjoint(&map) && shared.is_disjoint(&mission) && map.is_disjoint(&mission));
    assert_eq!(
        asked_by_shared.difference(&shared).collect::<Vec<_>>(),
        [&Thing(""); 0]
    );
    assert_eq!(
        asked_by_map
            .difference(&(&map | &shared))
            .collect::<Vec<_>>(),
        [&Thing(""); 0]
    );
}

#[test]
fn an_alias_is_not_called_like_a_thing() {
    let mut texts = with(HEAD, "let meeting gate", "let hawk gate");
    let head = texts.get_mut(HEAD).unwrap();
    *head = head.replace("let meeting", "let hawk");
    let message = "the alias 'hawk' is named like the character at first/cast.kdl:4: a file could mean either";
    assert_eq!(said(&texts), [format!("first/mission.kdl:14: {message}")]);
}

#[test]
fn only_a_mission_sees_its_aliases() {
    let area = (
        "maps/yard/areas.kdl",
        "at=gate",
        "at=meeting",
        "maps/yard/areas.kdl:3: no point named 'meeting'",
    );
    tell(&[area]);
}

#[test]
fn an_alias_stands_for_a_thing_of_the_kind_that_is_asked_for() {
    let mut texts = with(HEAD, "let meeting gate", "let meeting gate_front");
    let head = texts.get_mut(HEAD).unwrap();
    *head = head.replace("let meeting start_1", "let meeting gate_front");
    assert_eq!(
        said(&texts),
        ["first/cast.kdl:5: 'meeting' stands for the area 'gate_front', and that is no point"]
    );
}

#[test]
fn an_alias_is_of_one_kind_in_all_options() {
    tell(&[(
        HEAD,
        "let meeting start_1",
        "let meeting gate_front",
        "first/mission.kdl:17: 'meeting' stands for the area 'gate_front' here and for the point 'gate' in another option: an alias is of one kind, whatever is drawn",
    )]);
}

#[test]
fn a_name_of_the_games_data_is_one_it_has() {
    tell(&[
        (
            STAGE,
            "sound \"crow\"",
            "sound \"raven\"",
            "first/stages/approach.kdl:9: the game's data has no sound named 'raven'",
        ),
        (
            "shared/looks.kdl",
            "Pack-01",
            "Pack-01 Pack-02",
            "shared/looks.kdl:3: the game's data has no piece named 'Pack-02'",
        ),
        (
            "shared/motions.kdl",
            "sit_idle",
            "sit_idel",
            "shared/motions.kdl:2: the game's data has no clip named 'sit_idel'",
        ),
    ]);
}

/// The mission with a chapter of two stages and a track besides its one stage; `line` stands in `asker` and
/// speaks of the clock 'late', which `starters` start.
fn clock(starters: &[&str], asker: &str, line: &str) -> Vec<String> {
    let mut texts = with(HEAD, "stages approach", "stages approach early dawn");
    for (path, opening) in [
        ("stages/rest", "stage rest"),
        ("stages/night/chapter", "chapter night"),
        ("stages/night/early", "stage early"),
        ("stages/night/dawn", "stage dawn"),
        ("tracks/papers", "track papers"),
    ] {
        let starts = starters
            .contains(&path)
            .then_some("    on entered {\n        timer late 5\n    }\n");
        let asks = (path == asker).then(|| format!("    {line}\n"));
        let text = format!(
            "format 1\n{opening} {{\n{}{}}}\n",
            starts.unwrap_or_default(),
            asks.unwrap_or_default()
        );
        texts.insert(format!("first/{path}.kdl"), text);
    }
    texts.insert(
        "first/objectives.kdl".to_owned(),
        "format 1\nobjective wait order=1 {\n    goal \"Wait.\"\n}\n".to_owned(),
    );
    said(&texts)
}

#[test]
fn a_clock_ends_with_the_stage_or_the_chapter_that_starts_it() {
    let rule = "on timer=late {\n        win\n    }";
    let cancel = "on left {\n        cancel late\n    }";
    let goal = "goal wait timer=late";
    for (starters, asker) in [
        (&["stages/rest"][..], "stages/rest"),
        (&["stages/rest", "stages/night/dawn"], "stages/rest"),
        (&["stages/rest", "stages/night/dawn"], "stages/night/dawn"),
        (&["stages/night/chapter"], "stages/night/dawn"),
        (&["stages/night/dawn"], "stages/night/chapter"),
        (&["stages/rest"], "tracks/papers"),
        (&["tracks/papers"], "stages/rest"),
    ] {
        for line in [rule, cancel, goal] {
            assert_eq!(
                clock(starters, asker, line),
                [""; 0],
                "{starters:?} {asker}"
            );
        }
    }
    for (starter, asker) in [
        ("stages/rest", "stages/night/dawn"),
        ("stages/night/early", "stages/night/dawn"),
        ("stages/night/chapter", "stages/rest"),
        ("stages/rest", "stages/night/chapter"),
    ] {
        for (line, at) in [(rule, 3), (cancel, 4), (goal, 3)] {
            assert_eq!(
                clock(&[starter], asker, line),
                [format!(
                    "first/{asker}.kdl:{at}: the clock 'late' never runs here: it ends with the stage or chapter that starts it, at first/{starter}.kdl:4"
                )]
            );
        }
    }
}

#[test]
fn an_alias_does_not_stand_for_an_alias() {
    let mut texts = with(
        HEAD,
        "let meeting gate",
        "let meeting gate\n            let post meeting",
    );
    let head = texts.get_mut(HEAD).unwrap();
    *head = head.replace(
        "let meeting start_1",
        "let meeting start_1\n            let post gate",
    );
    let message =
        "'meeting' is no point, no area, no route, no site, no group, no scene, no camera";
    assert_eq!(said(&texts), [format!("first/mission.kdl:15: {message}")]);
}
