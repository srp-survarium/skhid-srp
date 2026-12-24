//! The tool as an author runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use mission::Mission;

/// Every letter in the lines of the mission.
const LETTERS: &str = "# number\twidth\tletter
0020\t500\t
002e\t500\t.
0041\t1000\tA
0046\t1000\tF
0066\t500\tf
0069\t500\ti
0072\t900\tr
0073\t900\ts
0074\t900\tt
0065\t900\te
0070\t900\tp
";

/// The smallest mission that is played. It is about people and places that no real mission has.
const FILES: &[(&str, &str)] = &[
    (
        "names.tsv",
        "emblem\tloner\ndress\tloner\nproject\tvalley/day\n",
    ),
    ("letters.tsv", LETTERS),
    (
        "missions/shared/factions.kdl",
        "format 1\nfaction loners emblem=\"loner\" dress=\"loner\"\n",
    ),
    (
        "missions/shared/difficulty.kdl",
        "format 1\ndifficulty normal {\n    enemies skill=mid notice=1.0 startle=2 search=30 count=1.0\n    humans respawn=10\n}\n",
    ),
    (
        "missions/maps/meadow/points.kdl",
        "format 1\nmap \"meadow\"\npoint tree_1 x=0 y=0 z=0\nrespawn-group meadow_start {\n    tree_1\n}\nproject \"valley/day\"\n",
    ),
    (
        "missions/maps/meadow/areas.kdl",
        "format 1\nmap \"meadow\"\narea bridge_end circle at=tree_1 r=5\n",
    ),
    (
        "missions/first/cast.kdl",
        "format 1\nside locals with-players=#true\n",
    ),
    (
        "missions/first/mission.kdl",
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
    stages crossing
}
",
    ),
    (
        "missions/first/stages/crossing.kdl",
        "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n",
    ),
];

/// A new folder with the small mission, in which the first of a `change` stands in a file in place of the second.
fn missions(test: &str, change: Option<[&str; 3]>) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    for (path, text) in FILES {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    if let Some([path, old, new]) = change {
        let file = root.join(path);
        let text = fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches(old).count(), 1, "{old}");
        fs::write(file, text.replace(old, new)).unwrap();
    }
    root
}

/// What the tool says of the mission `name`, on its standard output or, when it refuses, on the other one.
fn check(root: &Path, name: &str) -> Result<String, String> {
    let ran = Command::new(env!("CARGO_BIN_EXE_srp-missions"))
        .arg("check")
        .arg(root.join("missions").join(name))
        .arg("--game-names")
        .arg(root.join("names.tsv"))
        .arg("--letters")
        .arg(root.join("letters.tsv"))
        .arg("--out")
        .arg(root.join("first.json"))
        .output()
        .unwrap();
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
    if ran.status.success() {
        assert_eq!(text(ran.stderr), "");
        Ok(text(ran.stdout))
    } else {
        assert_eq!(text(ran.stdout), "");
        Err(text(ran.stderr))
    }
}

#[test]
fn a_mission_with_nothing_wrong_is_written_as_it_loads() {
    let root = missions("right", None);
    let said = check(&root, "first").unwrap();
    let mission = Mission::load(&fs::read_to_string(root.join("first.json")).unwrap()).unwrap();
    assert_eq!(mission.head.title.written(), "First");
    let hash = &mission.sources;
    let told = format!("first version 1: nothing is wrong. The hash of its files is {hash}\n");
    assert_eq!(said, told);
}

#[test]
fn a_mission_with_faults_is_told_line_by_line_and_not_written() {
    let head = "missions/first/mission.kdl";
    let title = "title \"First\"";
    let root = missions(
        "faults",
        Some([head, title, "titel \"First\"\n    colour 3"]),
    );
    let told = check(&root, "first").unwrap_err();
    let places: Vec<_> = told.lines().map(|line| &line[..20]).collect();
    assert_eq!(
        places,
        ["first/mission.kdl:3:", "first/mission.kdl:4:"],
        "{told}"
    );
    assert!(!root.join("first.json").exists());
}

#[test]
fn a_name_that_the_games_data_lacks_is_told() {
    let root = missions(
        "names",
        Some(["names.tsv", "emblem\tloner", "emblem\tlonely"]),
    );
    let told = check(&root, "first").unwrap_err();
    assert!(told.starts_with("shared/factions.kdl:2: "), "{told}");
}

#[test]
fn a_letter_that_the_font_lacks_is_told() {
    let root = missions("letters", Some(["letters.tsv", "0070\t", "0071\t"]));
    let told = "first/mission.kdl:4: the match screen's font has no 'p'\n";
    assert_eq!(check(&root, "first"), Err(told.to_owned()));
}

#[test]
fn a_line_that_gives_no_letter_is_told() {
    for (test, line) in [
        ("no_number", "p\t900\tp"),
        ("no_width", "0070\twide\tp"),
        ("no_tab", "0070"),
    ] {
        let root = missions(test, Some(["letters.tsv", "0070\t900\tp", line]));
        let told = check(&root, "first").unwrap_err();
        let place = format!(
            "{}:12: this is no letter",
            root.join("letters.tsv").display()
        );
        assert!(told.starts_with(&place), "{told}");
    }
}

#[test]
fn a_list_of_the_games_data_that_is_not_there_is_told_with_its_path() {
    for list in ["names.tsv", "letters.tsv"] {
        let root = missions("no_list", None);
        fs::remove_file(root.join(list)).unwrap();
        let told = check(&root, "first").unwrap_err();
        let place = format!("{}: ", root.join(list).display());
        assert!(told.starts_with(&place), "{told}");
    }
}

#[test]
fn a_file_without_a_place_is_told_by_its_path_whatever_is_in_it() {
    let no_text = [0xff, 0xfe, 0x00];
    let root = missions("left", None);
    fs::write(root.join("missions/first/cast.kdl~"), "format 1\n").unwrap();
    fs::write(root.join("missions/first/.mission.kdl.swp"), no_text).unwrap();
    fs::write(root.join("missions/first/Thumbs.db"), no_text).unwrap();
    fs::write(root.join("missions/first/old.kdl"), no_text).unwrap();
    let told = check(&root, "first").unwrap_err();
    let of = |path: &str| format!("first/{path}:1: no kind of file has this path");
    let places = [".mission.kdl.swp", "Thumbs.db", "cast.kdl~", "old.kdl"];
    assert_eq!(told.lines().collect::<Vec<_>>(), places.map(of));
}

#[test]
fn a_file_with_a_place_that_is_no_text_is_told_with_its_path() {
    let root = missions("no_text", None);
    let cast = root.join("missions").join("first").join("cast.kdl");
    fs::write(&cast, [0xff, 0xfe, 0x00]).unwrap();
    let told = check(&root, "first").unwrap_err();
    assert!(told.starts_with(&format!("{}: ", cast.display())), "{told}");
}

#[test]
fn a_folder_that_is_not_there_is_told_with_its_path() {
    let root = missions("nowhere", None);
    let told = check(&root, "third").unwrap_err();
    let path = root.join("missions").join("third");
    assert!(told.starts_with(&format!("{}: ", path.display())), "{told}");
    let told = check(&root, "first/..").unwrap_err();
    let no_name = "' does not end with the name of a mission's folder\n";
    assert!(told.ends_with(no_name), "{told}");
}

#[test]
fn a_number_with_more_digits_than_a_mission_keeps_is_told_with_its_line() {
    let points = "missions/maps/meadow/points.kdl";
    let root = missions("digits", Some([points, "x=0", "x=22.407781715034765"]));
    let told = "maps/meadow/points.kdl:3: '22.407781715034765': a number has 15 digits at the most, those behind the point among them\n";
    assert_eq!(check(&root, "first"), Err(told.to_owned()));
    assert!(!root.join("first.json").exists());
}
