use super::{Layer, Part, Sources, Texts, read};
use crate::GameData;
use crate::definitions::Definitions;
use crate::lists::{Holds, lists};

/// The game's data of these tests.
pub(crate) struct Game;

impl GameData for Game {
    fn has(&self, kind: &str, name: &str) -> bool {
        let known = [
            ("emblem", "loner"),
            ("dress", "loner"),
            ("clip", "sit_idle"),
            ("piece", "Pack-01"),
            ("gun", "carbine"),
            ("sound", "crow"),
            ("voice", "loner"),
            ("model", "bottle"),
            ("model", "relay"),
            ("model", "papers"),
            ("clip", "sit_down"),
            ("project", "valley/day"),
            ("take", "calm"),
        ];
        known.contains(&(kind, name))
    }

    /// Every letter is half as wide as it is high, but for the broad ones.
    fn width(&self, letter: char) -> Option<u32> {
        match letter {
            ' '..='~' => Some(if "MW".contains(letter) { 2048 } else { 1024 }),
            _ => None,
        }
    }
}

/// The smallest mission that has something of everything the names are about.
///
/// Every mission in the tests of this crate is about people and places that no real mission has.
const FILES: &[(&str, &str)] = &[
    (
        "shared/factions.kdl",
        "format 1\nfaction loners emblem=\"loner\" dress=\"loner\"\n",
    ),
    (
        "shared/looks.kdl",
        "format 1\nname villager \"Villager\" faction=loners\nlook villager faction=loners role=camper wears=\"Pack-01\"\n",
    ),
    (
        "shared/profiles.kdl",
        "format 1\nprofile man {\n}\nprofile guide base=man {\n}\n",
    ),
    (
        "shared/difficulty.kdl",
        "format 1\ndifficulty normal {\n    enemies skill=mid notice=1.0 startle=2 search=30 count=1.0\n    humans respawn=10\n}\n",
    ),
    (
        "shared/motions.kdl",
        "format 1\npose sit clip=\"sit_idle\"\n",
    ),
    (
        "maps/meadow/points.kdl",
        "format 1\nmap \"meadow\"\npoint tree_1 x=0 y=0 z=0\npoint bridge x=5 y=0 z=0\nrespawn-group meadow_start {\n    tree_1\n}\nproject \"valley/day\"\n",
    ),
    (
        "maps/meadow/areas.kdl",
        "format 1\nmap \"meadow\"\narea bridge_end circle at=bridge r=5\n",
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
    map \"meadow\"
    humans 1 1
    time-limit 60
    restarts 0
    start at=meadow_start
    difficulties normal
    fact bell_rung 0 min=0 max=1
    variant way {
        option left {
            let meeting bridge
        }
        option right {
            let meeting tree_1
        }
    }
    stages crossing
}
",
    ),
    (
        "first/cast.kdl",
        "format 1
side locals with-players=#true
group villagers side=locals {
    character baker name=villager look=villager profile=guide {
        starts at=meeting pose=sit
        needed if-dead=restart why=\"The baker is dead.\"
    }
}
",
    ),
    (
        "first/things.kdl",
        "format 1\nthing sack carried at=\"bridge tree_1\" carriers=\"humans baker\"\n",
    ),
    (
        "first/stages/crossing.kdl",
        "format 1
stage crossing {
    on enter=bridge_end who=baker {
        timer brew 20
        timer brew 30
        say radio \"Go on.\"
        marker at=nearest-human label=\"You\"
        marker at=thing:sack label=\"The sack\"
        sound \"crow\" at=bridge
        order villagers {
            attack target=humans
        }
        ask way_on baker \"Which way?\" vote=#true no-result=stay {
            answer stay \"Stay\" {
                set bell_rung 1
            }
        }
    }
}
",
    ),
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

/// What `part` reads out of the small mission in these files, or what is said of them.
pub(crate) fn compiled<T>(
    texts: &Texts,
    part: impl Fn(&mut Definitions) -> T,
) -> Result<T, Vec<String>> {
    let sources = read(texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    let mut definitions = sources.definitions();
    let part = part(&mut definitions);
    let faults = definitions.finish().err().unwrap_or_default();
    if faults.is_empty() {
        Ok(part)
    } else {
        Err(faults.iter().map(ToString::to_string).collect())
    }
}

pub(crate) fn files() -> Texts {
    with("first/mission.kdl", "format 1", "format 1")
}

#[test]
fn a_mission_is_read_with_its_map_and_the_shared_files() {
    assert_eq!(said(&files()), [""; 0]);
    let mission = read(&files(), "first", &Game);
    let head = mission.as_ref().map(Sources::head).unwrap();
    assert_eq!((head.name.as_str(), head.map.as_str()), ("first", "meadow"));
}

#[test]
fn all_files_go_through_a_stop_before_any_goes_on() {
    let mut texts = with("shared/looks.kdl", "role=camper", "role=farmer");
    texts.insert(
        "first/stages/herd.kdl".to_owned(),
        "format 1\nstage herd; {\n}\n".to_owned(),
    );
    texts.insert("first/notes.kdl".to_owned(), "format 1\n".to_owned());
    let first = [
        "first/notes.kdl:1: no kind of file has this path",
        "first/stages/herd.kdl:2: one node a line: ';' is no part of the language",
    ];
    assert_eq!(said(&texts), first);
    texts.remove("first/stages/herd.kdl");
    texts.remove("first/notes.kdl");
    assert_eq!(
        said(&texts),
        ["shared/looks.kdl:3: look role=: 'farmer' is none of role: rusher support camper flanker"]
    );
}

#[test]
fn a_table_goes_through_the_same_stops_as_a_file_of_lines() {
    let said_of = |row: &str| {
        let mut texts = files();
        let head = "event\twho\tvoice\tline\tcaption\tcooldown\tgroup";
        texts.insert("shared/barks.tsv".to_owned(), format!("{head}\n{row}\n"));
        said(&texts)
    };
    for (row, slip) in [
        ("chat\tloners\tcalm\t\tnone\t20\tx", None),
        ("chat\tfriend\t\tGo on.\tnone\t0", None),
        (
            "chat\tloners",
            Some("the cell 'caption' is empty, and every row has one"),
        ),
        (
            "chat\tloners\t\tGo on, {n:one.\tnone\t20",
            Some(
                "row line=: a brace that is not closed, or something in braces that the language does not have: it has {n:group}, {now:name}, {left:task} and, at the end of the line, a mark {#word}",
            ),
        ),
        (
            "chat\tloners\tcalm\t\tshown\t20",
            Some(
                "row caption=: 'shown' is none of caption-kind: alarm grenade noticed searching calmed holding falling-back attacking calling-help none",
            ),
        ),
        (
            "chat\tloners\tcalm\t\tnone\t-1",
            Some("row cooldown=: -1 is under 0, the least this may be"),
        ),
        (
            "chat\tloners\tcalm\t\tnone\tlong",
            Some("row cooldown=: 'long' is no number"),
        ),
        (
            "chat\tloners\tcalm\t\tnone\t20\tyes",
            Some("row group=: 'yes' is neither an x nor left empty"),
        ),
        (
            "chat\tmillers\tcalm\t\tnone\t20",
            Some("'millers' is no faction and not 'friend'"),
        ),
        (
            "chat\tloners\tloud\t\tnone\t20",
            Some("the game's data has no take named 'loud'"),
        ),
    ] {
        let told = slip.map(|slip| format!("shared/barks.tsv:2: {slip}"));
        assert_eq!(said_of(row), Vec::from_iter(told), "{row}");
    }
}

#[test]
fn a_fault_in_the_maps_files_is_told_too() {
    let texts = with(
        "maps/meadow/points.kdl",
        "point bridge x=5",
        "point bridge x: 5",
    );
    let colon = "'x:' with a colon: a line is a word and its values, 'restarts 2'; a named value is 'key=value'";
    assert_eq!(said(&texts), [format!("maps/meadow/points.kdl:4: {colon}")]);
    let texts = with("maps/meadow/points.kdl", "point bridge x=5", "point bridge");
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
    let texts = with("first/mission.kdl", "map \"meadow\"", "map \"yards\"");
    assert_eq!(
        said(&texts),
        ["first/mission.kdl:5: no map named 'yards': there is no folder maps/yards"]
    );
}

#[test]
fn the_hash_of_a_mission_goes_with_the_files_it_is_read_from() {
    let hash = |texts: &Texts| read(texts, "first", &Game).unwrap().hash().clone();
    let before = hash(&files());
    for (path, is_read) in [
        ("shared/looks.kdl", true),
        ("maps/meadow/areas.kdl", true),
        ("first/cast.kdl", true),
        ("maps/other/points.kdl", false),
    ] {
        let mut texts = files();
        texts.get_mut(path).unwrap().push_str("// The end.\n");
        assert_eq!(hash(&texts) != before, is_read, "{path}");
    }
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
    for path in ["shared/looks.kdl", "maps/meadow/areas.kdl"] {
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
                "first/stages/crossing.kdl",
                "stage crossing",
                "stage arrive",
            ),
            "first/stages/crossing.kdl:2: the stage is called 'arrive' here and 'crossing' by the path of this file",
        ),
        (
            chapter("held"),
            "first/stages/hold/chapter.kdl:2: the chapter is called 'held' here and 'hold' by the path of this file",
        ),
        (
            with("maps/meadow/areas.kdl", "map \"meadow\"", "map \"Meadow\""),
            "maps/meadow/areas.kdl:2: the map is called 'Meadow' here and 'meadow' by the path of this file",
        ),
    ] {
        assert_eq!(said(&texts), [message]);
    }
}
