use crate::rules::tests::broken_with;

const HEAD: &str = "english\tstate\ttext\tnote\n";

/// What is told of the table at `path`, with these rows from line 2 on, in a mission with two hints.
fn told(path: &str, rows: &str) -> Vec<String> {
    let rule = "on entered {\nhint \"The oven is hot.\"\n}\non seen=watch {\nhint \"{n:watch} at the mill.\"\n}";
    let table = format!("{HEAD}{rows}\n");
    let told = broken_with("", rule, &[(path, &table)]);
    let start = format!("{path}:");
    let told = told
        .iter()
        .map(|told| told.strip_prefix(&start).unwrap_or(told));
    told.map(str::to_owned).collect()
}

#[test]
fn a_row_says_a_line_of_its_own_files_in_letters_that_can_be_drawn() {
    let own = "first/text/de.tsv";
    let none = "no line that players read has these English words, letter for letter";
    for (rows, slips) in [
        ("The oven is hot.\treviewed\tHeiss.\nFirst\tnew", vec![]),
        ("The oven is hot\tnew", vec![format!("2: {none}")]),
        // A shared line.
        ("Villager\tmachine\tBauer", vec![format!("2: {none}")]),
        (
            "First\tnew\nFirst\tmachine\tErste",
            vec!["3: this English line has a row already (line 2)".to_owned()],
        ),
        (
            "First\tchanged",
            vec!["2: the cell 'text' is empty: a line that is not translated yet is 'new'".to_owned()],
        ),
        (
            "First\tmachine\tErste|Zweite",
            vec!["2: a bar parts the forms of a line with a number, and this line has none (a bar that is shown is written \\\\|)".to_owned()],
        ),
        (
            "First\tmachine\t{n:watch} Erste",
            vec!["2: the text says a number, and the English line has none".to_owned()],
        ),
        (
            "First\tmachine\tErst\u{e4}",
            vec!["2: the match screen's font has no '\u{e4}'".to_owned()],
        ),
        ("{n:watch} at the mill.\tmachine\t{n:watch} da|{n:watch} dort", vec![]),
        // Where the first form is of 1 alone it may spell the number.
        ("{n:watch} at the mill.\tmachine\tEiner da|{n:watch} dort", vec![]),
        (
            "{n:watch} at the mill.\tmachine\t{n:watch} da",
            vec!["2: a line with a number has 2 forms in de, with a bar between them: this one has 1".to_owned()],
        ),
        (
            "{n:watch} at the mill.\tmachine\t{n:watch} da|viele dort",
            vec!["2: in de every form says the number, but the first may spell it".to_owned()],
        ),
        ("{n:watch} at the mill.\tmachine\t|{n:watch} dort", vec!["2: a form has no word in it".to_owned()]),
        (
            "{n:watch} at the mill.\tmachine\t{n:watch} da|{now:watch} dort",
            vec!["2: a form says a number that the English line does not".to_owned()],
        ),
    ] {
        assert_eq!(told(own, rows), slips, "{rows}");
    }
    let shared = "shared/text/de.tsv";
    assert_eq!(told(shared, "Villager\tmachine\tBauer"), [""; 0]);
    assert_eq!(told(shared, "First\tnew"), [format!("2: {none}")]);
}

/// In Ukrainian the first form is read of 21 too.
#[test]
fn a_language_whose_first_form_is_of_many_numbers_says_the_number_in_every_form() {
    let row = |forms| format!("{{n:watch}} at the mill.\tmachine\t{forms}");
    let path = "first/text/uk.tsv";
    assert_eq!(
        told(
            path,
            &row("{n:watch} a|{n:watch} b|{n:watch} c|{n:watch} d")
        ),
        [""; 0]
    );
    let slip = "2: in uk every form says the number: the first one is read of 21 too";
    assert_eq!(
        told(path, &row("a|{n:watch} b|{n:watch} c|{n:watch} d")),
        [slip]
    );
}

#[test]
fn a_translation_has_room_in_the_narrowest_place_of_its_line() {
    let rows = |letters| format!("First\tmachine\t{}", "e".repeat(letters));
    assert_eq!(told("first/text/de.tsv", &rows(28)), [""; 0]);
    let slip = "2: 29 letters, and the screen holds 28";
    assert_eq!(told("first/text/de.tsv", &rows(29)), [slip]);
}

#[test]
fn a_table_is_called_like_a_language_of_the_game() {
    for name in ["ua", "de.old"] {
        let slip = format!(
            "1: a table is called like the game calls its language, and '{name}' is none of be hr cs fi de hu pl pt ru sr uk"
        );
        let path = format!("first/text/{name}.tsv");
        assert_eq!(told(&path, "First\tnew"), [slip]);
    }
}

#[test]
fn a_translation_fits_every_place_of_its_line_in_whichever_table_it_stands() {
    // "Villager" is a shared name, which has 20 letters; here the mission says it too, in a place with 60.
    let rule = "on entered {\nhint \"Villager\"\n}";
    let row = |letters: usize| format!("{HEAD}Villager\tmachine\t{}\n", "e".repeat(letters));
    let told = |rule: &str, tables: &[(&str, &str)]| broken_with("", rule, tables);
    let over = |path: &str| vec![format!("{path}:2: 21 letters, and the screen holds 20")];
    let (own, shared) = ("first/text/de.tsv", "shared/text/de.tsv");
    assert_eq!(told(rule, &[(own, &row(20))]), [""; 0]);
    // The mission's own row is shown over the head too.
    assert_eq!(told(rule, &[(own, &row(21))]), over(own));
    assert_eq!(told(rule, &[(shared, &row(21))]), over(shared));
}

#[test]
fn a_shared_translation_too_long_for_a_place_of_the_mission_is_told_there() {
    // A shared line that is spoken has 76 letters of room; the mission says the same words on a door, which has 24.
    let barks = "event\twho\tvoice\tline\tcaption\tcooldown\tgroup\nchat\tfriend\t\tThe way out\tnone\t20\n";
    let things = "format 1\ndoor hatch at=bridge title=\"The way out\"\n";
    let row = |letters: usize| format!("{HEAD}The way out\tmachine\t{}\n", "e".repeat(letters));
    let told = |tables: &[(&str, &str)]| {
        let mut files = vec![("shared/barks.tsv", barks), ("first/things.kdl", things)];
        files.extend(tables);
        broken_with("", "", &files)
    };
    let (own, shared) = ("first/text/de.tsv", "shared/text/de.tsv");
    let too_long = "first/things.kdl:2: its words in the shared table of de are 25 letters, and this place holds 24: the mission's table needs a row of its own";
    assert_eq!(told(&[(shared, &row(24))]), [""; 0]);
    assert_eq!(told(&[(shared, &row(25))]), [too_long]);
    assert_eq!(told(&[(shared, &row(25)), (own, &row(24))]), [""; 0]);
}
