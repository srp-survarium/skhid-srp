//! `srp-missions check` as an author runs it.

mod small;

use std::fs;
use std::path::Path;

use mission::{Mission, Proof, Unloadable};

use small::{missions, ran, told};

fn check(root: &Path, name: &str) -> Result<String, String> {
    let out = root.join("first.json");
    told(root, name, "check", &[Path::new("--out"), &out])
}

#[test]
fn a_mission_with_nothing_wrong_is_written_as_it_loads() {
    let root = missions("right", None);
    let said = check(&root, "first").unwrap();
    let mission = Mission::load(&fs::read_to_string(root.join("first.json")).unwrap()).unwrap();
    assert_eq!(mission.head.title.written(), "First");
    let hash = &mission.sources;
    let told = format!(
        "first version 1: no fault found, and it can be won in every order of play. Not looked at: places, sight and \
         fights, nor what its tests ask, which nothing plays yet. The hash of its files is {hash}\n"
    );
    assert_eq!(said, told);
}

/// Only the players' server loads by [`Mission::load`]: a file made for a trial must never pass there.
#[test]
fn a_mission_compiled_for_a_trial_says_so_and_is_loaded_for_a_trial_alone() {
    let root = missions("trial", None);
    let out = root.join("first.json");
    let ended = ran(&root, "first", "check", &[Path::new("--trial"), Path::new("--out"), &out]);
    assert!(ended.status.success());
    assert_eq!(String::from_utf8_lossy(&ended.stderr), "warning: NOT PROVEN WINNABLE: for a trial only\n");
    let said = String::from_utf8_lossy(&ended.stdout);
    assert!(said.starts_with("first version 1: NOT PROVEN WINNABLE: for a trial only."), "{said}");
    let text = fs::read_to_string(&out).unwrap();
    assert_eq!(Mission::load(&text), Err(Unloadable::NotProven));
    let mission = Mission::load_as(&text, Proof::ForTrial).unwrap();
    // Without the mark it is not the text that was compiled.
    let unmarked = text.replacen("  \"not_proven_winnable\": true,\n", "", 1);
    assert_ne!(unmarked, text);
    assert_eq!(unmarked, mission.save());
}

/// What a release compiles: proven, without a mark.
#[test]
fn a_mission_compiled_without_the_switch_carries_no_mark() {
    let root = missions("unmarked", None);
    check(&root, "first").unwrap();
    let text = fs::read_to_string(root.join("first.json")).unwrap();
    assert!(!text.contains("not_proven_winnable") && Mission::load(&text).is_ok());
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

/// Puts `new` in the place of `old` in a `file` of the small mission.
fn change(root: &Path, file: &str, old: &str, new: &str) {
    let file = root.join("missions").join(file);
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches(old).count(), 1, "{old}");
    fs::write(file, text.replace(old, new)).unwrap();
}

#[test]
fn a_mission_that_can_be_shut_is_told_and_not_written() {
    let root = missions("shut", None);
    change(&root, "first/mission.kdl", "    humans 1 1\n", "    humans 1 1\n    fact lamp 1 min=0 max=1\n");
    let rules = "on enter=bridge_end if=\"lamp == 1\" {\n        win\n    }\n    on use=tree_1 prompt=\"A step.\" {\n        set lamp 0\n    }";
    change(&root, "first/stages/crossing.kdl", "on enter=bridge_end {\n        win\n    }", rules);
    let told = check(&root, "first").unwrap_err();
    assert!(told.starts_with("at level 'normal' with 1 player: the mission can no longer be won after this: "), "{told}");
    assert!(!root.join("first.json").exists());
}

#[test]
fn more_open_tasks_than_there_is_room_for_are_refused() {
    let root = missions("crowded", None);
    let tasks = 1..=5;
    let written = tasks.clone().map(|place| format!("objective task_{place} order={place} {{\n    goal \"A step.\"\n}}\n"));
    fs::write(root.join("missions/first/objectives.kdl"), format!("format 1\n{}", written.collect::<String>())).unwrap();
    let steps = |verb: &str| tasks.clone().map(|place| format!("        objective {verb} task_{place}\n")).collect::<String>();
    let rules = format!(
        "on entered {{\n{}    }}\n    on enter=bridge_end {{\n{}        win\n    }}",
        steps("show"),
        steps("done")
    );
    change(&root, "first/stages/crossing.kdl", "on enter=bridge_end {\n        win\n    }", &rules);
    let told = check(&root, "first").unwrap_err();
    let tasks = "'task_1', 'task_2', 'task_3', 'task_4', 'task_5'";
    assert_eq!(told, format!("at level 'normal' with 1 player: in stage 'crossing' more than 4 tasks can be open beside the goal: {tasks}\n"));
}
