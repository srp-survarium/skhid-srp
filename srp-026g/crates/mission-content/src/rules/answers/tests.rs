use crate::rules::tests::broken_with;

/// What is told of a question with this vote and these answers, by its lines from the question on.
fn question(vote: bool, labels: &[&str]) -> Vec<String> {
    let answers = labels
        .iter()
        .zip(["one", "two", "three", "four", "five", "six", "seven"]);
    let answers: String = answers
        .map(|(label, name)| format!("answer {name} \"{label}\" {{\n}}\n"))
        .collect();
    let rules = format!(
        "on entered {{\ndo {{\nask toll porter \"Do you pay?\" vote=#{vote} no-result=one {{\n{answers}}}\n}}\n}}"
    );
    let told = broken_with("", &rules, &[]).into_iter();
    let told = told.map(|told| {
        let own = told.strip_prefix("first/stages/crossing.kdl:");
        own.unwrap_or_else(|| panic!("{told}")).to_owned()
    });
    told.collect()
}

#[test]
fn a_question_has_two_to_six_answers() {
    assert_eq!(question(false, &["Yes."; 2]), [""; 0]);
    assert_eq!(question(false, &["Yes."; 6]), [""; 0]);
    let told = |answers| {
        vec![format!(
            "5: a question has 2 to 6 answers, and this one has {answers}"
        )]
    };
    assert_eq!(question(false, &["Yes."]), told(1));
    assert_eq!(question(false, &["Yes."; 7]), told(7));
}

#[test]
fn an_answer_that_is_voted_on_leaves_room_for_the_votes() {
    let forty = "x".repeat(40);
    let more = "x".repeat(41);
    assert_eq!(question(true, &["Yes.", &forty]), [""; 0]);
    assert_eq!(question(false, &["Yes.", &more]), [""; 0]);
    let told = "8: 41 letters, and the screen holds 40 in an answer that is voted on";
    assert_eq!(question(true, &["Yes.", &more]), [told]);
}

/// What is told of a talk with these lines, its way out besides. They begin in line 3.
fn talk(lines: &str) -> Vec<String> {
    talk_in("", lines)
}

/// The same with these lines in the mission's head.
fn talk_in(head: &str, lines: &str) -> Vec<String> {
    let talk = format!("format 1\ntalk ferry with=porter {{\n{lines}leave \"Farewell.\"\n}}\n");
    let rules = "on entered {\ntalk ferry\n}";
    broken_with(head, rules, &[("first/talks/ferry.kdl", &talk)])
}

#[test]
fn a_talk_shows_six_lines_to_pick() {
    let topics = |count: usize| {
        let names = ["one", "two", "three", "four", "five", "six"].into_iter();
        let topics = names.take(count);
        topics
            .map(|name| format!("topic {name} \"Why?\" {{\n}}\n"))
            .collect::<String>()
    };
    let job = "job work \"And now?\" {\nbrief {\n}\nstart \"Go.\" {\n}\nback \"Wait.\"\n}\n";
    assert_eq!(talk(&topics(5)), [""; 0]);
    assert_eq!(talk(&(topics(4) + job)), [""; 0]);
    let told = "first/talks/ferry.kdl:2: a talk shows 6 lines to pick at the most, and this one has 7 with its way out";
    assert_eq!(talk(&topics(6)), [told]);
    assert_eq!(talk(&(topics(5) + job)), [told]);
}

#[test]
fn a_closed_answer_stands_in_one_row_with_its_reason() {
    let thirty = "x".repeat(30);
    let topic = |closed: &str| {
        talk(&format!(
            "topic pay \"{thirty}\" if=\"alive(watch) > 0\" closed=\"{closed}\" {{\n}}\n"
        ))
    };
    assert_eq!(topic(&thirty), [""; 0]);
    let told = "first/talks/ferry.kdl:3: a closed answer and the word beside it stand in one row: 61 letters together, and the screen holds 60";
    assert_eq!(topic(&format!("{thirty}x")), [told]);
}

/// What is told of a brief with these rows in a mission with these lines in its head. They begin in line 5.
fn brief(head: &str, rows: &str) -> Vec<String> {
    let job = format!(
        "job work \"And now?\" {{\nbrief {{\n{rows}}}\nstart \"Go.\" {{\n}}\nback \"Wait.\"\n}}\n"
    );
    talk_in(head, &job)
}

#[test]
fn a_word_stands_once_in_a_brief() {
    let rows = "row where \"the bridge\"\nrow who \"{n:watch} men\"\nrow time\nrow pay\n";
    let pays = "    pay bonus=500\n";
    assert_eq!(brief(pays, rows), [""; 0]);
    let more = format!("{rows}row who \"a dog\"\nrow time \"all day\"\n");
    let told = [(9, 6), (10, 7)].map(|(line, first)| {
        format!("first/talks/ferry.kdl:{line}: the brief has a row with this word already (line {first})")
    });
    assert_eq!(brief(pays, &more), told);
}

#[test]
fn a_mission_that_pays_nothing_has_no_row_about_it() {
    let told = "first/talks/ferry.kdl:5: the mission pays nothing more than its match: its file has no 'pay'";
    assert_eq!(brief("", "row pay\n"), [told]);
    assert_eq!(brief("", "row pay \"a good deal\"\n"), [told]);
    assert_eq!(brief("", "row time\n"), [""; 0]);
}
