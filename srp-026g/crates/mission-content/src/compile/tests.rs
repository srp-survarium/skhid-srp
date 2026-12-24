use std::collections::BTreeMap;

use mission::cast::People;
use mission::{Kind, Mission, Name, NotDrawn, Text, Unloadable};

use crate::files::tests::{Game, files};
use crate::files::{Texts, read};
use crate::{FileFault, cast, compile, map, shared, story, talk, trial};

/// The small mission without what cannot be compiled yet.
fn texts() -> Texts {
    let mut texts = files();
    texts.remove("first/things.kdl");
    let stage = "format 1
stage crossing {
    on entered {
        set bell_rung 1
    }
    on enter=bridge_end if=\"bell_rung == 1\" {
        win
    }
}
";
    texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
    let cast = texts.get_mut("first/cast.kdl").unwrap();
    *cast = cast.replace(" pose=sit", "");
    texts
}

fn compiled(texts: &Texts) -> Result<Mission, Vec<String>> {
    let sources = read(texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    let told = |faults: Vec<FileFault>| faults.iter().map(ToString::to_string).collect();
    compile(&sources, &Game).map_err(told)
}

#[test]
fn a_mission_is_compiled_whole() {
    let mission = compiled(&texts()).unwrap();
    assert_eq!(mission.head.name.as_str(), "first");
    let counts = [
        mission.shared.looks.len(),
        mission.map.points.len(),
        mission.cast.groups.len(),
        mission.objectives.len(),
        mission.stages.len(),
        mission.talks.len(),
        mission.trials.len(),
    ];
    assert_eq!(counts, [1, 2, 1, 0, 1, 0, 0]);
}

#[test]
fn a_mission_that_breaks_a_rule_is_not_compiled() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace(
        "set bell_rung 1",
        "checkpoint bridge at=meadow_start\n        set bell_rung 2",
    );
    let told = "first/stages/crossing.kdl:5: 'bell_rung' cannot become 2: its range is 0 to 1";
    assert_eq!(compiled(&texts), Err(vec![told.to_owned()]));
}

#[test]
fn a_file_of_a_kind_that_nothing_plays_yet_is_told_line_by_line() {
    for (path, lines, use_of_it, told) in [
        (
            "things",
            "thing sack document at=\"bridge\"\ndoor way at=bridge",
            None,
            vec!["thing", "door"],
        ),
        (
            "remarks",
            "remark well baker entered {\n    line \"Hm.\"\n}",
            None,
            vec!["remark"],
        ),
        (
            "stages/night/chapter",
            "chapter night {\n}",
            None,
            vec!["chapter"],
        ),
        (
            "tracks/jars",
            "track jars {\n}",
            Some("track jars on"),
            vec!["track"],
        ),
        (
            "scenes/talk",
            "scene talk {\n}",
            Some("play talk"),
            vec!["scene"],
        ),
        (
            "encounters/herd",
            "ambush brook group=villagers {\n    kill area=bridge_end\n    spring near=5\n    post at=bridge face=bridge\n    tell remark=well\n}",
            Some("spring brook"),
            vec!["ambush"],
        ),
    ] {
        let mut texts = texts();
        texts.insert(format!("first/{path}.kdl"), format!("format 1\n{lines}\n"));
        if let Some(step) = use_of_it {
            let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
            *stage = stage.replace(
                "set bell_rung 1",
                &format!("set bell_rung 1\n        {step}"),
            );
        }
        if path == "encounters/herd" {
            let remark = "format 1\nremark well baker entered {\n    line \"Hm.\"\n}\n";
            texts.insert("first/remarks.kdl".to_owned(), remark.to_owned());
        }
        let own = format!("first/{path}.kdl:");
        let faults = compiled(&texts).unwrap_err();
        let faults: Vec<_> = faults
            .iter()
            .filter_map(|fault| fault.strip_prefix(&own))
            .collect();
        let expected = (2..).zip(told);
        let expected: Vec<_> = expected
            .map(|(line, form)| {
                format!("{line}: '{form}' cannot be compiled yet: nothing plays it")
            })
            .collect();
        assert_eq!(faults, expected, "{path}");
    }
}

/// A mission with everything that can be compiled, out of the files that the readers' own tests read.
fn full_texts() -> Texts {
    let mut texts = files();
    texts.remove("first/things.kdl");
    // A site and a group do not share a name, and an answer needs a question that nobody can ask yet.
    let cast = cast::tests::CAST.replace("meadow_herd", "barn");
    // What asks for a name in few places asks for one here.
    let weaver = "        starts at=bridge\n    }";
    let cast = cast.replace(
        weaver,
        &format!("        needed if-dead=crossing\n{weaver}"),
    );
    let talk = talk::tests::TALK.replace("hint \"The shop is closed.\"", "release villagers");
    let sites = map::tests::SITES.replace("site herd", "site lodge");
    let trials = trial::tests::TRIALS.replace("        answer stay\n", "");
    for (path, text) in [
        ("shared/factions.kdl", shared::tests::FACTIONS),
        ("shared/props.kdl", shared::tests::PROPS),
        ("shared/looks.kdl", shared::tests::LOOKS),
        ("shared/profiles.kdl", shared::tests::PROFILES),
        ("shared/difficulty.kdl", shared::tests::DIFFICULTIES),
        ("shared/pastimes.kdl", shared::tests::PASTIMES),
        ("shared/motions.kdl", shared::tests::MOTIONS),
        ("maps/meadow/points.kdl", map::tests::POINTS),
        ("maps/meadow/cameras.kdl", map::tests::CAMERAS),
        ("maps/meadow/seats.kdl", map::tests::SEATS),
        ("maps/meadow/areas.kdl", map::tests::AREAS),
        ("maps/meadow/routes.kdl", map::tests::ROUTES),
        ("maps/meadow/sites.kdl", &sites),
        ("first/cast.kdl", &cast),
        ("first/objectives.kdl", story::tests::OBJECTIVES),
        ("first/stages/crossing.kdl", story::tests::STAGE),
        ("first/talks/buy.kdl", &talk),
        ("first/tests/run.kdl", &trials),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    texts
}

/// The kept file changes with what a mission is compiled into. `SRP_WRITE_GOLDEN=<that file>` writes it anew.
#[test]
fn a_compiled_mission_is_saved_as_the_kept_file_and_loads_as_it_was() {
    const KEPT: &str = include_str!("first.json");
    let kept = Mission::load(KEPT);
    assert!(
        matches!(kept, Ok(_) | Err(Unloadable::OtherForm(_))),
        "a mission is saved in another way than before: raise FORM in the crate `mission`, then write the kept file anew ({kept:?})"
    );
    let mission = compiled(&full_texts()).unwrap();
    let saved = mission.save();
    if let Some(path) = std::env::var_os("SRP_WRITE_GOLDEN") {
        std::fs::write(path, &saved).unwrap();
    }
    assert_eq!(saved, KEPT, "write the kept file anew if this is meant");
    assert_eq!(Mission::load(&saved), Ok(mission));
}

#[test]
fn a_text_that_is_no_mission_of_this_form_is_refused() {
    let saved = compiled(&full_texts()).unwrap().save();
    let said = |old: &str, new: &str| {
        assert!(saved.contains(old), "{old}");
        let loaded = Mission::load(&saved.replacen(old, new, 1));
        loaded.map_err(|why| why.to_string()).unwrap_err()
    };
    assert_eq!(
        said("\"form\": 4", "\"form\": 3"),
        "the mission was compiled in form 3, and this build loads form 4: compile it again"
    );
    for (old, new, why) in [
        ("\"form\": 4", "\"from\": 3", "missing field `form`"),
        ("\"camper\"", "\"farmer\"", "'farmer' is none of role"),
        ("\"meadow_start\"", "\"Meadow\"", "'Meadow' is no name"),
        (
            "\"version\": 1",
            "\"version\": 1.5",
            "invalid type: floating point `1.5`, expected i64",
        ),
    ] {
        let told = said(old, new);
        let start = format!("this is no compiled mission: {why}");
        assert!(told.starts_with(&start), "{told}");
    }
    let unlike = "this is not as this build saves a mission, it was damaged or changed, or another build saved it: compile it again";
    let distances = "      \"distances\": null,\n";
    assert_eq!(said(distances, ""), unlike);
    let strange = format!("{distances}      \"weather\": \"rain\",\n");
    assert_eq!(said(distances, &strange), unlike);
    assert_eq!(said("\"time_limit\": 60.0", "\"time_limit\": 61.0"), unlike);
    assert_eq!(said("\"hash\": \"", "\"hash\": \"0"), unlike);
}

#[test]
fn a_mission_that_is_cut_off_is_refused_wherever_it_ends() {
    let saved = compiled(&full_texts()).unwrap().save();
    let whole = saved.trim_end();
    for end in (0..whole.len()).step_by(101) {
        let loaded = Mission::load(&whole[..end]);
        assert!(matches!(loaded, Err(Unloadable::Unread(_))), "{end}");
    }
}

#[test]
fn a_mission_that_lacks_what_it_names_is_not_loaded() {
    let mut mission = compiled(&full_texts()).unwrap();
    mission.map.routes.clear();
    let why = Mission::load(&mission.save()).unwrap_err();
    let told = "the mission asks for the Route 'loop', which it does not have";
    assert_eq!(why.to_string(), told);
}

#[test]
fn a_line_that_counts_what_the_mission_lacks_is_not_loaded() {
    let whole = compiled(&full_texts()).unwrap();
    let with = |line: &str| {
        let mut mission = whole.clone();
        mission.head.about = Text::read(line).unwrap();
        Mission::load(&mission.save()).map(drop)
    };
    for line in [
        "{n:villagers} men",
        "One.|{now:bell_rung}.",
        "One.|{now:locals}.",
        "One.|{left:find}.",
    ] {
        assert_eq!(with(line), Ok(()), "{line}");
    }
    for (line, kind) in [
        ("{n:locals} men", Kind::Group),
        ("One.|{now:find}.", Kind::Counted),
        ("One.|{left:villagers}.", Kind::Objective),
    ] {
        let why = with(line).unwrap_err();
        assert!(
            matches!(why, Unloadable::Unknown { kind: own, .. } if own == kind),
            "{line}"
        );
    }
}

#[test]
fn an_alias_becomes_what_the_drawn_option_names() {
    let name = |word: &str| Name::new(word).unwrap();
    let mission = compiled(&texts()).unwrap();
    let mission = Mission::load(&mission.save()).unwrap();
    for (option, point) in [("left", "bridge"), ("right", "tree_1")] {
        let drawn = BTreeMap::from([(name("way"), name(option))]);
        let mission = mission.clone().drawn(&drawn).unwrap();
        let [People::Character(baker)] = &mission.cast.groups[&name("villagers")].people[..] else {
            panic!("{:?}", mission.cast);
        };
        assert_eq!(baker.starts.as_ref().unwrap().at, name(point));
        assert!(!mission.save().contains("\"meeting\""), "{option}");
    }
    let none = BTreeMap::new();
    assert_eq!(mission.drawn(&none), Err(NotDrawn(name("way"))));
}
