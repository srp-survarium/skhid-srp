use std::collections::BTreeSet;

use mission::{Name, Text};

use super::{Row, TEXT, Task, page, rows};
use crate::files::tests::Game;
use crate::rules::tests::{broken_with, head};

fn text(written: &str) -> Text {
    Text::read(written).unwrap()
}

fn near(high: f64, expected: f64) {
    assert!((high - expected).abs() < 1e-9, "{high} is not {expected}");
}

#[test]
fn a_text_is_broken_at_its_spaces() {
    // A letter of the tests' game is half as wide as it is high.
    let high = |written: &str| TEXT.high(&text(written), 109.0, &Game);
    for (written, expected) in [
        ("aaaaaaaaaa", 31.6),
        ("aaaa aaaaa", 31.6),
        ("aaaaa aaaaa", 60.2),
        ("aaaaa aaaaa aaaa", 60.2),
        ("aaaaa aaaaa aaaaa", 87.8),
        // The first form has fewer letters than the second, and broader ones.
        ("MMMMM MMMMM MMMMM|{now:jars} aaaaaaa aaaaaaa aa", 87.8),
    ] {
        near(high(written).unwrap(), expected);
    }
    let word = "aaaaaaaaaaa";
    assert_eq!(high(&format!("aaa {word} aaa")), Err(word.to_owned()));
}

#[test]
fn finished_tasks_without_room_stand_in_one_row() {
    let row = |name: &str, side: Option<&str>, done: bool| Row {
        name: text(name),
        side: side.map(str::to_owned),
        done,
    };
    let height = |rows: &[Row]| page(&text("Go"), &text("Go"), rows, &Game).unwrap();
    let alone = height(&[]);
    near(alone, 41.1 + 1.0 + 31.6 + 10.0 + 9.0);
    let done = |count: usize| {
        (0..count)
            .map(|_| row("Go", None, true))
            .collect::<Vec<_>>()
    };
    let rows = |rows: f64| alone + rows * 34.2;
    near(height(&done(11)), rows(11.0));
    near(height(&done(12)), rows(11.0));
    near(height(&done(40)), rows(11.0));
    // The last one stands by itself, also if it needs two rows and only a short one would have room.
    let long = "a".repeat(17) + " " + &"a".repeat(18);
    let mut with_a_long_one: Vec<Row> = (0..8).map(|_| row("Go", None, false)).collect();
    with_a_long_one.push(row(&long, None, true));
    near(height(&with_a_long_one), rows(8.0) + 61.4);
    // The latest comes first: with a short one before it, it goes into the one row, too.
    with_a_long_one.insert(8, row("Go", None, true));
    near(height(&with_a_long_one), rows(9.0));
    // Open ones all stand there.
    let open: Vec<Row> = (0..12).map(|_| row("Go", None, false)).collect();
    near(height(&open), rows(12.0));
    // The word at the right takes room from the name: 33 letters stand in one row without it.
    let name = "a".repeat(16) + " " + &"a".repeat(16);
    near(height(&[row(&name, None, false)]), rows(1.0));
    near(
        height(&[row(&name, Some("0 / 3"), false)]),
        rows(1.0) + 27.2,
    );
}

#[test]
fn tasks_before_the_present_one_are_done_and_optional_ones_open() {
    let task = |id: &str, order: i64, optional: bool| Task {
        id: Name::new(id).unwrap(),
        order,
        optional,
        name: text(id),
        texts: Vec::new(),
    };
    let tasks = [
        task("later", 5, false),
        task("oil", 4, true),
        task("light", 3, false),
        task("bell", 2, false),
        task("gate", 1, false),
    ];
    let listed = |present: usize, shown_too: &[&str], stashes: usize| {
        let shown_too = shown_too.iter().map(|id| Name::new(id).unwrap());
        let shown_too: BTreeSet<Name> = shown_too.collect();
        let rows = rows(&tasks, &tasks[present], &shown_too, stashes).into_iter();
        rows.map(|row| (row.name, row.side.unwrap_or_default(), row.done))
            .collect::<Vec<_>>()
    };
    let shown = |present: usize, stashes: usize| listed(present, &[], stashes);
    let row = |name: &str, side: &str, done: bool| (text(name), side.to_owned(), done);
    let mut expected = vec![
        row("gate", "", true),
        row("bell", "", true),
        row("oil", "optional", false),
    ];
    assert_eq!(shown(2, 0), expected);
    expected.push(row("Find the stashes", "0 / 3", false));
    assert_eq!(shown(2, 3), expected);
    let before_an_optional_one = [
        row("gate", "", true),
        row("bell", "", true),
        row("light", "", true),
    ];
    assert_eq!(shown(1, 0), before_an_optional_one);
    // A later task that a step shows beside the stage is open, below what is done.
    let with_a_later_one = [
        row("gate", "", true),
        row("bell", "", true),
        row("oil", "optional", false),
    ];
    let later = row("later", "", false);
    let expected = [&with_a_later_one[..], &[later]].concat();
    assert_eq!(listed(2, &["later"], 0), expected);
}

/// What is told of the small mission with these tasks and things. Its stage has the goal `light`, and shows
/// these optional tasks besides.
fn told(tasks: &str, optional: &[&str], things: &str) -> Vec<String> {
    let show = optional
        .iter()
        .map(|task| format!("objective show {task}\n"));
    let show: String = show.collect();
    let rules = if optional.is_empty() {
        "goal light".to_owned()
    } else {
        format!("goal light\non entered {{\n{show}}}")
    };
    let extra = optional.iter().zip(3..).map(|(name, order)| {
        let settings = format!("order={order} optional=#true at-win=done");
        task(name, &settings, "Find some more oil for them", "Oil.")
    });
    let tasks = format!("format 1\n{tasks}{}", extra.collect::<String>());
    let things = format!("format 1\n{things}");
    let files = [
        ("first/objectives.kdl", &*tasks),
        ("first/things.kdl", &*things),
    ];
    broken_with("", &rules, &files)
}

fn task(name: &str, settings: &str, short: &str, text: &str) -> String {
    format!("objective {name} {settings} {{\nshort \"{short}\"\ngoal \"Go\"\ntext \"{text}\"\n}}\n")
}

#[test]
fn the_page_of_a_goal_stays_on_its_ground() {
    let light = |text: &str| task("light", "order=2", "Light the lamps", text);
    let long = "Fill it. ".repeat(33);
    let long = light(long.trim_end());
    let too_high = |high: u32, rows: usize| {
        vec![format!(
            "first/stages/crossing.kdl:3: Tab's page of this task becomes {high} high, and its dark ground 488: shorten a name or a text of the task or of the {rows} below it"
        )]
    };
    // 314.5 with the text alone, and 61.4 for each task below it.
    assert_eq!(told(&long, &["one", "two"], ""), [""; 0]);
    assert_eq!(told(&long, &["one", "two", "three"], ""), too_high(499, 3));
    assert_eq!(
        told(&light("Fill it."), &["one", "two", "three"], ""),
        [""; 0]
    );
    // The highest of its texts counts. A text for a place is one of the place where the task's thing lies.
    let paper = "thing paper document at=\"bridge\" title=\"A letter\" task=light {\npage \"Yes.\"\n}\n";
    let two_texts = long.replace("\ntext", "\ntext \"Fill it.\" at=bridge\ntext");
    assert_eq!(
        told(&two_texts, &["one", "two", "three"], paper),
        too_high(499, 3)
    );
    // The stashes have a row, too.
    let stash = "thing box stash at=\"bridge\"\n";
    assert_eq!(told(&long, &["one", "two"], stash), [""; 0]);
    assert_eq!(
        told(&long, &["one", "two", "three"], stash),
        too_high(533, 4)
    );
    let word = "x".repeat(28);
    let wide = told(&task("light", "order=2", &word, "Fill it."), &[], "");
    assert_eq!(
        wide,
        [format!(
            "first/stages/crossing.kdl:3: the word '{word}' is wider than its column in Tab"
        )]
    );
}

#[test]
fn a_key_and_a_note_have_a_row_for_their_names() {
    let light = task("light", "order=2", "Light the lamps", "Fill it.");
    let thing = |kind: &str, title: &str| {
        let thing = format!("thing sheet {kind} at=\"bridge\" title=\"{title}\"\n");
        told(&light, &[], &thing)
    };
    let of_things = |told: &str| vec![format!("first/things.kdl:2: {told}")];
    assert_eq!(thing("key", &"x".repeat(24)), [""; 0]);
    assert_eq!(
        thing("key", &"x".repeat(25)),
        of_things("25 letters, and the screen holds 24 in the name of a key")
    );
    assert_eq!(thing("document", &"x".repeat(28)), [""; 0]);
    // A broad letter is as wide as two.
    assert_eq!(
        thing("document", &"M".repeat(19)),
        of_things("the name of this note is 384 wide, and its row in Tab holds 366")
    );
    let two_forms = format!("{}|{{n:watch}} {}", "M".repeat(19), "x".repeat(22));
    assert_eq!(
        thing("document", &two_forms),
        thing("document", &"M".repeat(19))
    );
}

#[test]
fn tab_holds_eleven_notes() {
    let light = task("light", "order=2", "Light the lamps", "Fill it.");
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];
    let notes = |count: usize| {
        let notes = names.iter().take(count);
        let notes = notes.map(|name| format!("thing note_{name} document at=\"bridge\"\n"));
        told(&light, &[], &notes.collect::<String>())
    };
    assert_eq!(notes(11), [""; 0]);
    assert_eq!(
        notes(12),
        ["first/things.kdl:13: the mission has 12 notes, and Tab holds 11 on its two pages"]
    );
}

#[test]
fn a_task_that_an_earlier_stage_has_shown_can_still_be_open() {
    let long = "Fill it. ".repeat(33);
    let later: Vec<String> = (3..9).map(|order| format!("more{order}")).collect();
    let mut tasks = format!(
        "format 1\n{}",
        task("light", "order=2", "Light the lamps", long.trim_end())
    );
    for (name, order) in later.iter().zip(3..) {
        let settings = format!("order={order} optional=#true at-win=done");
        tasks.push_str(&task(name, &settings, "Find some more oil", "Oil."));
    }
    let show: String = later
        .iter()
        .map(|name| format!("objective show {name}\n"))
        .collect();
    let rules = format!("on entered {{\n{show}}}\non enter=bridge_end {{\ngoto barn\n}}");
    let head = head("").replace("stages crossing", "stages crossing barn");
    let barn = "format 1\nstage barn {\n    goal light\n    on enter=bridge_end {\n        win\n    }\n}\n";
    let files = [
        ("first/objectives.kdl", &*tasks),
        ("first/mission.kdl", &*head),
        ("first/stages/barn.kdl", barn),
    ];
    let too_high = "first/stages/barn.kdl:3: Tab's page of this task becomes 520 high, and its dark ground 488: shorten a name or a text of the task or of the 6 below it";
    assert_eq!(broken_with("", &rules, &files), [too_high]);
}
