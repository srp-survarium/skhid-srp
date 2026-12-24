use std::collections::BTreeSet;

use crate::files::tests::{files, said, with};
use crate::lists::{Block, Holds, Kind, Thing, lists};

const HEAD: &str = "first/mission.kdl";
const CAST: &str = "first/cast.kdl";
const STAGE: &str = "first/stages/crossing.kdl";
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
            "enter=bridge_end",
            "enter=bridge_back",
            "first/stages/crossing.kdl:3: no area named 'bridge_back'",
        ),
        (
            HEAD,
            "stages crossing",
            "stages crossing herd",
            "first/mission.kdl:20: no stage named 'herd'",
        ),
        (
            STAGE,
            "        timer brew 30\n",
            "        cancel brow\n",
            "first/stages/crossing.kdl:5: no timer named 'brow'",
        ),
        (
            CAST,
            "look=villager",
            "look=villagers",
            "first/cast.kdl:4: no look named 'villagers'",
        ),
        (
            "shared/profiles.kdl",
            "base=man",
            "base=woman",
            "shared/profiles.kdl:4: no profile named 'woman'",
        ),
        (
            "maps/meadow/points.kdl",
            "    tree_1\n",
            "    tree_2\n",
            "maps/meadow/points.kdl:6: no point named 'tree_2'",
        ),
        (
            THINGS,
            "bridge tree_1",
            "bridge tree_2",
            "first/things.kdl:2: no point named 'tree_2'",
        ),
        (
            STAGE,
            "order villagers",
            "order villager",
            "first/stages/crossing.kdl:10: 'villager' is no character, no group, no side and not 'humans'",
        ),
        (
            STAGE,
            "say radio",
            "say raven",
            "first/stages/crossing.kdl:6: 'raven' is no character and not 'radio'",
        ),
        (
            STAGE,
            "at=nearest-human",
            "at=nowhere",
            "first/stages/crossing.kdl:7: 'nowhere' is no point, no character, no crate and not 'nearest-human'",
        ),
        (
            STAGE,
            "at=thing:sack",
            "at=thing:sacks",
            "first/stages/crossing.kdl:8: no thing named 'sacks'",
        ),
        (
            CAST,
            "if-dead=restart",
            "if-dead=nowhere",
            "first/cast.kdl:6: 'nowhere' is no stage and not 'restart' and not 'fail'",
        ),
        (
            HEAD,
            "let meeting bridge",
            "let meeting gates",
            "first/mission.kdl:14: 'gates' is no point, no area, no route, no site, no group, no scene, no camera",
        ),
    ]);
}

#[test]
fn a_seat_is_a_point_and_shares_no_name_with_one() {
    let mut texts = files();
    let seat =
        "format 1\nmap \"meadow\"\nseat bridge x=4 y=0 z=1 facing=180 height=0.42 kind=seat\n";
    texts.insert("maps/meadow/seats.kdl".to_owned(), seat.to_owned());
    let told = "maps/meadow/seats.kdl:3: the point 'bridge' is named twice (first at maps/meadow/points.kdl:4)";
    assert_eq!(said(&texts), [told]);
}

#[test]
fn faults_are_told_in_the_order_of_the_lines() {
    let mut texts = with(STAGE, "enter=bridge_end", "enter=bridge_back");
    let stage = texts.get_mut(STAGE).unwrap();
    *stage = stage.replace("say radio", "say raven");
    assert_eq!(
        said(&texts),
        [
            "first/stages/crossing.kdl:3: no area named 'bridge_back'",
            "first/stages/crossing.kdl:6: 'raven' is no character and not 'radio'",
        ]
    );
}

#[test]
fn a_condition_asks_for_names_too() {
    let rule = |condition: &str| {
        let on = format!("who=baker if=\"{condition}\" {{");
        said(&with(STAGE, "who=baker {", &on))
    };
    for good in [
        "killed(baker) == 0 and bell_rung == 1",
        "near(meeting, baker) > 5",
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
            "bell_rung = 1",
            "on if=: two values are compared with '==', not with '='",
        ),
    ] {
        assert_eq!(
            rule(condition),
            [format!("first/stages/crossing.kdl:3: {message}")]
        );
    }
}

#[test]
fn a_line_for_players_names_what_it_numbers() {
    let say = "say radio \"Go on.\"";
    let told = |line: &str| said(&with(STAGE, say, &format!("say radio \"{line}\"")));
    let now = |name: &str| told(&format!("One.|{{now:{name}}}"));
    let none = [""; 0];
    assert_eq!(told("{n:villagers} men"), none);
    for name in ["bell_rung", "villagers", "locals"] {
        assert_eq!(now(name), none, "{name}");
    }
    let at = "first/stages/crossing.kdl:6";
    assert_eq!(
        told("{n:locals} men"),
        [format!("{at}: no group named 'locals'")]
    );
    let nothing = format!("{at}: 'baker' is no fact, no group, no side, no target");
    assert_eq!(now("baker"), [nothing]);
    let no_task = format!("{at}: no objective named 'baker'");
    assert_eq!(told("One.|{left:baker}"), [no_task]);
}

#[test]
fn a_shared_file_knows_nothing_of_the_mission() {
    let texts = with("shared/looks.kdl", "\"Villager\"", "\"{n:villagers} men\"");
    assert_eq!(
        said(&texts),
        ["shared/looks.kdl:2: no group named 'villagers'"]
    );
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
        ("bell_rung", None),
        ("\"killed(villagers)\"", None),
        ("job_done", Some("no fact named 'job_done'")),
        (
            "\"killed(villager)\"",
            Some("'villager' is no character, no group, no side and not 'humans'"),
        ),
        (
            "\"bell_rung\"",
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
            "thing sack carried at=\"bridge tree_1\"",
            "thing sack document at=\"bridge\"\nthing sack carried at=\"bridge tree_1\"",
            "first/things.kdl:3: the thing 'sack' is named twice (first at first/things.kdl:2)",
        ),
        (
            HEAD,
            "option right {",
            "option left {",
            "first/mission.kdl:16: the option 'left' is named twice (first at first/mission.kdl:13)",
        ),
        (
            "maps/meadow/points.kdl",
            "point bridge",
            "point tree_1",
            "maps/meadow/points.kdl:4: the point 'tree_1' is named twice (first at maps/meadow/points.kdl:3)",
        ),
    ]);
    // Two kinds that no value takes both of may share a name: a pose is called 'sit', too.
    assert_eq!(
        said(&with(THINGS, "thing sack", "thing sit")),
        ["first/stages/crossing.kdl:8: no thing named 'sack'"]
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
            "character baker",
            "character radio",
            &reserved("first/cast.kdl:4", "radio", "character"),
        ),
        (
            CAST,
            "group villagers",
            "group humans",
            &reserved("first/cast.kdl:3", "humans", "group"),
        ),
        (
            CAST,
            "side locals",
            "side humans",
            &reserved("first/cast.kdl:2", "humans", "side"),
        ),
        (
            STAGE,
            "answer stay",
            "answer none",
            &reserved("first/stages/crossing.kdl:14", "none", "answer"),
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
        tell(&[(HEAD, "fact bell_rung", &format!("fact {name}"), &word(name))]);
    }
    tell(&[
        (
            HEAD,
            "fact bell_rung",
            "fact villagers",
            &format!(
                "first/mission.kdl:11: the fact 'villagers' is named like the group at first/cast.kdl:3: {either}"
            ),
        ),
        (
            HEAD,
            "fact bell_rung",
            "fact left_way 0 min=0 max=1\n    fact right",
            &format!(
                "first/mission.kdl:12: the fact 'right' is named like the option at first/mission.kdl:17: {either}"
            ),
        ),
        (
            HEAD,
            "fact bell_rung",
            "fact stay",
            &format!(
                "first/mission.kdl:11: the fact 'stay' is named like the answer at first/stages/crossing.kdl:14: {either}"
            ),
        ),
        (
            CAST,
            "side locals with-players=#true",
            "side villagers with-players=#true",
            &format!(
                "first/cast.kdl:3: the group 'villagers' is named like the side at first/cast.kdl:2: {either}"
            ),
        ),
        (
            CAST,
            "character baker",
            "character villagers",
            &format!(
                "first/cast.kdl:4: the character 'villagers' is named like the group at first/cast.kdl:3: {either}"
            ),
        ),
        (
            CAST,
            "character baker",
            "character tree_1",
            &format!(
                "first/cast.kdl:4: the character 'tree_1' is named like the point at maps/meadow/points.kdl:3: {either}"
            ),
        ),
        (
            "maps/meadow/areas.kdl",
            "area bridge_end",
            "area bridge",
            &format!(
                "maps/meadow/points.kdl:4: the point 'bridge' is named like the area at maps/meadow/areas.kdl:3: {either}"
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
    let mut texts = with(HEAD, "let meeting bridge", "let baker bridge");
    let head = texts.get_mut(HEAD).unwrap();
    *head = head.replace("let meeting", "let baker");
    let message = "the alias 'baker' is named like the character at first/cast.kdl:4: a file could mean either";
    assert_eq!(said(&texts), [format!("first/mission.kdl:14: {message}")]);
}

#[test]
fn only_a_mission_sees_its_aliases() {
    let area = (
        "maps/meadow/areas.kdl",
        "at=bridge",
        "at=meeting",
        "maps/meadow/areas.kdl:3: no point named 'meeting'",
    );
    tell(&[area]);
}

#[test]
fn an_alias_stands_for_a_thing_of_the_kind_that_is_asked_for() {
    let mut texts = with(HEAD, "let meeting bridge", "let meeting bridge_end");
    let head = texts.get_mut(HEAD).unwrap();
    *head = head.replace("let meeting tree_1", "let meeting bridge_end");
    assert_eq!(
        said(&texts),
        ["first/cast.kdl:5: 'meeting' stands for the area 'bridge_end', and that is no point"]
    );
}

#[test]
fn an_alias_is_of_one_kind_in_all_options() {
    tell(&[(
        HEAD,
        "let meeting tree_1",
        "let meeting bridge_end",
        "first/mission.kdl:17: 'meeting' stands for the area 'bridge_end' here and for the point 'bridge' in another option: an alias is of one kind, whatever is drawn",
    )]);
}

#[test]
fn a_name_of_the_games_data_is_one_it_has() {
    tell(&[
        (
            STAGE,
            "sound \"crow\"",
            "sound \"raven\"",
            "first/stages/crossing.kdl:9: the game's data has no sound named 'raven'",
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
    let mut texts = with(HEAD, "stages crossing", "stages crossing early dawn");
    for (path, opening) in [
        ("stages/rest", "stage rest"),
        ("stages/night/chapter", "chapter night"),
        ("stages/night/early", "stage early"),
        ("stages/night/dawn", "stage dawn"),
        ("tracks/jars", "track jars"),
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
        (&["stages/rest"], "tracks/jars"),
        (&["tracks/jars"], "stages/rest"),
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
        "let meeting bridge",
        "let meeting bridge\n            let post meeting",
    );
    let head = texts.get_mut(HEAD).unwrap();
    *head = head.replace(
        "let meeting tree_1",
        "let meeting tree_1\n            let post bridge",
    );
    let message =
        "'meeting' is no point, no area, no route, no site, no group, no scene, no camera";
    assert_eq!(said(&texts), [format!("first/mission.kdl:15: {message}")]);
}
