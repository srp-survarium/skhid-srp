use crate::files::tests::{Game, files};
use crate::files::{Texts, read};
use crate::{FileFault, compile};

/// The small mission without what cannot be compiled yet.
fn texts() -> Texts {
    let mut texts = files();
    texts.remove("first/things.kdl");
    let stage = "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
    texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
    let cast = texts.get_mut("first/cast.kdl").unwrap();
    *cast = cast.replace(" pose=sit", "");
    texts
}

fn compiled(texts: &Texts) -> Result<mission::Mission, Vec<String>> {
    let sources = read(texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    let told = |faults: Vec<FileFault>| faults.iter().map(ToString::to_string).collect();
    compile(&sources).map_err(told)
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
fn a_file_of_a_kind_that_nothing_plays_yet_is_told_line_by_line() {
    for (path, lines, told) in [
        (
            "things",
            "thing sack document at=\"bridge\"\ndoor way at=bridge",
            vec!["thing", "door"],
        ),
        (
            "remarks",
            "remark well baker entered {\n    line \"Hm.\"\n}",
            vec!["remark"],
        ),
        (
            "stages/night/chapter",
            "chapter night {\n}",
            vec!["chapter"],
        ),
        ("tracks/jars", "track jars {\n}", vec!["track"]),
        ("scenes/talk", "scene talk {\n}", vec!["scene"]),
        (
            "encounters/herd",
            "ambush brook group=villagers {\n    kill area=bridge_end\n    spring near=5\n    post at=bridge face=bridge\n    tell remark=well\n}",
            vec!["ambush"],
        ),
    ] {
        let mut texts = texts();
        texts.insert(format!("first/{path}.kdl"), format!("format 1\n{lines}\n"));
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
