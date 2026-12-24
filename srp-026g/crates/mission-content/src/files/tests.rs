use super::{Layer, Part, Texts, read};
use crate::GameNames;
use crate::lists::{Holds, lists};

/// The game's data of these tests.
pub(crate) struct Game;

impl GameNames for Game {
    fn has(&self, kind: &str, name: &str) -> bool {
        let known = [
            ("emblem", "loner"),
            ("dress", "loner"),
            ("clip", "sit_idle"),
            ("piece", "Pack-01"),
            ("sound", "crow"),
        ];
        known.contains(&(kind, name))
    }
}

/// The smallest mission that has something of everything the names are about.
const FILES: &[(&str, &str)] = &[
    (
        "shared/factions.kdl",
        "format 1\nfaction loners emblem=\"loner\" dress=\"loner\"\n",
    ),
    (
        "shared/looks.kdl",
        "format 1\nname scout \"Scout\" faction=loners\nlook scout faction=loners role=camper wears=\"Pack-01\"\n",
    ),
    (
        "shared/profiles.kdl",
        "format 1\nprofile man {\n}\nprofile guide base=man {\n}\n",
    ),
    (
        "shared/difficulty.kdl",
        "format 1\ndifficulty normal {\n    enemies skill=mid notice=1.0 count=1.0\n    humans respawn=10\n}\n",
    ),
    (
        "shared/motions.kdl",
        "format 1\npose sit clip=\"sit_idle\"\n",
    ),
    (
        "maps/yard/points.kdl",
        "format 1\nmap \"yard\"\npoint start_1 x=0 y=0 z=0\npoint gate x=5 y=0 z=0\nrespawn-group yard_start {\n    start_1\n}\n",
    ),
    (
        "maps/yard/areas.kdl",
        "format 1\nmap \"yard\"\narea gate_front circle at=gate r=5\n",
    ),
    (
        "maps/other/points.kdl",
        "a file of another map; it is not read",
    ),
    (
        "first/mission.kdl",
        "format 1
mission first version=1 {
    title \"First\"
    about \"A first step.\"
    map \"yard\"
    humans 1 1
    time-limit 60
    restarts 0
    start at=yard_start
    difficulties normal
    fact job_taken 0 min=0 max=1
    variant way {
        option left {
            let meeting gate
        }
        option right {
            let meeting start_1
        }
    }
    stages approach
}
",
    ),
    (
        "first/cast.kdl",
        "format 1
side friends with-players=#true
group scouts side=friends {
    character hawk name=scout look=scout profile=guide {
        starts at=meeting pose=sit
        needed if-dead=restart
    }
}
",
    ),
    (
        "first/things.kdl",
        "format 1\nthing case carried at=\"gate start_1\" carriers=\"humans hawk\"\n",
    ),
    (
        "first/stages/approach.kdl",
        "format 1
stage approach {
    on enter=gate_front who=hawk {
        timer slow 20
        timer slow 30
        say radio \"Go on.\"
        marker at=nearest-human label=\"You\"
        marker at=thing:case label=\"The case\"
        sound \"crow\" at=gate
        order scouts {
            attack target=humans
        }
        ask way_on hawk \"Which way?\" vote=#true no-result=stay {
            answer stay \"Stay\" {
                set job_taken 1
            }
        }
    }
}
",
    ),
    ("first/text/uk.tsv", "a table: it is not read here"),
    (
        "first_steps/mission.kdl",
        "a file of another mission; it is not read",
    ),
];

/// The files with `old` replaced by `new` in one of them.
pub(crate) fn with(path: &str, old: &str, new: &str) -> Texts {
    let mut texts: Texts = FILES
        .iter()
        .map(|(path, text)| (path.to_string(), text.to_string()))
        .collect();
    let text = texts.get_mut(path).unwrap();
    assert_eq!(text.matches(old).count(), 1, "{path}: {old}");
    *text = text.replace(old, new);
    texts
}

pub(crate) fn said(texts: &Texts) -> Vec<String> {
    let faults = read(texts, "first", &Game).err().unwrap_or_default();
    faults.iter().map(ToString::to_string).collect()
}

fn files() -> Texts {
    with("first/mission.kdl", "format 1", "format 1")
}

#[test]
fn a_mission_is_read_with_its_map_and_the_shared_files() {
    assert_eq!(said(&files()), [""; 0]);
    let mission = read(&files(), "first", &Game).unwrap();
    assert_eq!(
        (mission.name.as_str(), mission.map.as_str()),
        ("first", "yard")
    );
}

#[test]
fn all_files_go_through_a_stop_before_any_goes_on() {
    let mut texts = with("shared/looks.kdl", "role=camper", "role=farmer");
    texts.insert(
        "first/stages/camp.kdl".to_owned(),
        "format 1\nstage camp; {\n}\n".to_owned(),
    );
    texts.insert("first/notes.kdl".to_owned(), "format 1\n".to_owned());
    let first = [
        "first/notes.kdl:1: no kind of file has this path",
        "first/stages/camp.kdl:2: one node a line: ';' is no part of the language",
    ];
    assert_eq!(said(&texts), first);
    texts.remove("first/stages/camp.kdl");
    texts.remove("first/notes.kdl");
    assert_eq!(
        said(&texts),
        ["shared/looks.kdl:3: look role=: 'farmer' is none of role: rusher support camper flanker"]
    );
}

#[test]
fn a_fault_in_the_maps_files_is_told_too() {
    let texts = with("maps/yard/points.kdl", "point gate x=5", "point gate x: 5");
    let colon = "'x:' with a colon: a line is a word and its values, 'restarts 2'; a named value is 'key=value'";
    assert_eq!(said(&texts), [format!("maps/yard/points.kdl:4: {colon}")]);
    let texts = with("maps/yard/points.kdl", "point gate x=5", "point gate");
    assert_eq!(said(&texts).len(), 1);
}

#[test]
fn a_mission_has_a_head_and_a_map_that_is_there() {
    let mut texts = files();
    texts.remove("first/mission.kdl");
    assert_eq!(
        said(&texts),
        ["first/mission.kdl:1: a mission has its head in this file"]
    );
    let texts = with("first/mission.kdl", "map \"yard\"", "map \"yards\"");
    assert_eq!(
        said(&texts),
        ["first/mission.kdl:5: no map named 'yards': there is no folder maps/yards"]
    );
}

#[test]
fn the_files_of_a_mission_have_one_format() {
    let texts = with(
        "first/cast.kdl",
        "format 1",
        "// Who is there.\nformat proposed",
    );
    assert_eq!(
        said(&texts),
        ["first/cast.kdl:2: the files of a mission have one format, that of its mission.kdl"]
    );
    for path in ["shared/looks.kdl", "maps/yard/areas.kdl"] {
        let texts = with(path, "format 1", "format proposed");
        assert_eq!(
            said(&texts),
            [format!(
                "{path}:1: shared files and map files are read by the release: 'format 1'"
            )]
        );
    }
}

#[test]
fn a_mission_in_the_proposed_format_reads_the_release_s_shared_files() {
    let own: Vec<String> = files()
        .into_keys()
        .filter(|path| path.starts_with("first/") && path.ends_with(".kdl"))
        .collect();
    let proposed = |texts: &mut Texts, path: &str| {
        let text = texts.get_mut(path).unwrap();
        *text = text.replacen("format 1", "format proposed", 1);
    };
    let mut texts = files();
    for path in &own {
        proposed(&mut texts, path);
    }
    assert_eq!(said(&texts), [""; 0]);
    proposed(&mut texts, "shared/looks.kdl");
    assert_eq!(
        said(&texts),
        ["shared/looks.kdl:1: shared files and map files are read by the release: 'format 1'"]
    );
}

/// A new kind of file in the lists has to be answered here.
#[test]
fn a_path_says_what_the_lists_say_of_it() {
    let name = || "a_name".to_owned();
    for file in lists().files() {
        let expected = match file.holds {
            _ if file.path.starts_with("shared/") => Layer::Shared,
            _ if file.path.starts_with("maps/") => Layer::Map(name()),
            Holds::Lines("mission-file") => Layer::Mission(Part::Head(name())),
            Holds::Lines("stage-file") => Layer::Mission(Part::Stage {
                name: name(),
                chapter: (file.path.split('/').count() == 4).then(name),
            }),
            Holds::Lines("chapter-file") => Layer::Mission(Part::Chapter(name())),
            Holds::Lines(_) | Holds::Table(_) => Layer::Mission(Part::Other),
        };
        let path = file.path.replace('*', "a_name");
        assert_eq!(Layer::of(&path), expected, "{path}");
    }
}

#[test]
fn a_file_is_named_like_its_path() {
    let chapter = |name: &str| {
        let mut texts = files();
        let chapter = format!("format 1\nchapter {name} {{\n}}\n");
        texts.insert("first/stages/hold/chapter.kdl".to_owned(), chapter);
        texts
    };
    assert_eq!(said(&chapter("hold")), [""; 0]);
    for (texts, message) in [
        (
            with("first/mission.kdl", "mission first", "mission second"),
            "first/mission.kdl:2: the mission is called 'second' here and 'first' by the path of this file",
        ),
        (
            with(
                "first/stages/approach.kdl",
                "stage approach",
                "stage arrive",
            ),
            "first/stages/approach.kdl:2: the stage is called 'arrive' here and 'approach' by the path of this file",
        ),
        (
            chapter("held"),
            "first/stages/hold/chapter.kdl:2: the chapter is called 'held' here and 'hold' by the path of this file",
        ),
        (
            with("maps/yard/areas.kdl", "map \"yard\"", "map \"Yard\""),
            "maps/yard/areas.kdl:2: the map is called 'Yard' here and 'yard' by the path of this file",
        ),
    ] {
        assert_eq!(said(&texts), [message]);
    }
}
