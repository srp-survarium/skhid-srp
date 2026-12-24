use super::{Node, Number, Value, read};

/// What the reader says of a text, a line for each fault.
fn said(text: &str) -> Vec<String> {
    let faults = read(text).expect_err(text);
    faults.iter().map(|fault| fault.in_file("a.kdl")).collect()
}

fn word(word: &str) -> Value {
    Value::Word(word.to_owned())
}

fn whole(number: i64) -> Value {
    Value::Number(Number::Whole(number))
}

#[test]
fn a_line_reads_to_its_word_its_values_and_its_named_values() {
    let nodes = read(concat!(
        // Some editors begin a file with this mark.
        "\u{FEFF}// What the squad finds.\n",
        "\n",
        "stash box 3 -2 0.5 lies=\"ford_a \\\"uphill\\\" \\\\\" at = thing:sack open=#true shut=#false// here\n",
        "\tvariant weather {\n",
        "    option ambush// the first\n",
        "    option fog weight=2 {\n",
        "        let who tinker\n",
        "    }\n",
        "}\n",
    ));
    let line = |line, name: &str, values, named: Vec<(&str, Value)>, block| Node {
        line,
        word: name.to_owned(),
        values,
        named: named
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
        block,
    };
    let named = vec![
        ("lies", Value::Text("ford_a \"uphill\" \\".to_owned())),
        ("at", word("thing:sack")),
        ("open", Value::Bool(true)),
        ("shut", Value::Bool(false)),
    ];
    let values = vec![
        word("box"),
        whole(3),
        whole(-2),
        Value::Number(Number::Decimal(0.5)),
    ];
    let alias = line(7, "let", vec![word("who"), word("tinker")], vec![], None);
    let options = vec![
        line(5, "option", vec![word("ambush")], vec![], None),
        line(
            6,
            "option",
            vec![word("fog")],
            vec![("weight", whole(2))],
            Some(vec![alias]),
        ),
    ];
    let expected = vec![
        line(3, "stash", values, named, None),
        line(4, "variant", vec![word("weather")], vec![], Some(options)),
    ];
    assert_eq!(nodes, Ok(expected));
}

#[test]
fn a_number_may_have_as_many_digits_as_a_mission_keeps() {
    for (written, number) in [
        ("123456789012345", Number::Whole(123_456_789_012_345)),
        ("-12.3456789012345", Number::Decimal(-12.345_678_901_234_5)),
    ] {
        let nodes = read(&format!("wait {written}\n")).unwrap();
        assert_eq!(nodes[0].values, [Value::Number(number)], "{written}");
    }
}

#[test]
fn a_slash_dash_switches_its_node_off_with_its_block() {
    let nodes =
        read("/- map \"old\"\n/-variant a {\n    option b {\n    }\n}\nmap \"new\"\n").unwrap();
    assert_eq!(nodes.iter().map(|node| node.line).collect::<Vec<_>>(), [6]);
    // What is switched off is still KDL.
    assert_eq!(
        said("/- map 'old'\n"),
        ["a.kdl:1: a text stands in plain double quotes: \"...\"; this line has '"]
    );
}

/// Each slip a hand is known to make, and the rest of KDL 2, with the words an author reads.
#[test]
fn every_slip_has_a_message_of_its_own() {
    for (line, message) in [
        (
            "restarts: 2",
            "'restarts:' with a colon: a line is a word and its values, 'restarts 2'; a named value is 'key=value'",
        ),
        (
            "speed:5",
            "'speed:' with a colon: a line is a word and its values, 'restarts 2'; a named value is 'key=value'",
        ),
        (
            "start at: meadow",
            "'at:' with a colon: a line is a word and its values, 'restarts 2'; a named value is 'key=value'",
        ),
        (
            "restarts = 2",
            "'restarts' begins the line and takes no '=': a line is a word and its values, 'restarts 2'",
        ),
        (
            "difficulties easy, hard",
            "values are parted by spaces, not by commas, and a number has a point: 0.5",
        ),
        (
            "say baker \"One\", 2",
            "values are parted by spaces, not by commas, and a number has a point: 0.5",
        ),
        (
            "wait 0,5",
            "values are parted by spaces, not by commas, and a number has a point: 0.5",
        ),
        (
            "title 'The Errand'",
            "a text stands in plain double quotes: \"...\"; this line has '",
        ),
        (
            "title “The Errand”",
            "a text stands in plain double quotes: \"...\"; this line has “",
        ),
        (
            "title \"The Errand",
            "a text's quote is not closed: a text stands on one line",
        ),
        (
            "title \"The Errand\\",
            "a text's quote is not closed: a text stands on one line",
        ),
        (
            "title \"\"\"The",
            "a text over several lines is no part of the language: \"...\" on one line",
        ),
        (
            "title #\"The Errand\"#",
            "a raw text is no part of the language: \"...\", with \\\" and \\\\ inside",
        ),
        (
            "title \"One\\nTwo\"",
            "'\\n' in a text: only \\\" and \\\\ are written with a backslash",
        ),
        (
            "hint \"He said \"no\" twice\"",
            "the text \"He said \" ends here and more follows: a quote inside a text is written \\\"",
        ),
        ("title\"The Errand\"", "a space is missing after 'title'"),
        ("armed#true", "a space is missing after 'armed'"),
        ("open #true#false", "a space is missing after '#true'"),
        (
            "{",
            "a block's '{' stands at the end of its node's line, not on a line of its own",
        ),
        (
            "on enter=meadow { goto herd }",
            "one node a line: a block's '{' ends its node's line, and what it holds begins on the next",
        ),
        ("} else {", "a block closes with a '}' on a line of its own"),
        (
            "goto herd }",
            "a block closes with a '}' on a line of its own",
        ),
        (
            "title \"One\"; about \"Two\"",
            "one node a line: ';' is no part of the language",
        ),
        (
            "title \\",
            "a line is not carried on with '\\': a node stands on one line",
        ),
        (
            "/* later */",
            "'/* */' is no part of the language: a comment begins with '//'",
        ),
        (
            "# later",
            "a '#' begins only #true and #false; a comment begins with '//'",
        ),
        (
            "restarts (u8)2",
            "a type note '(...)' is no part of the language; a condition stands in double quotes",
        ),
        ("restarts 0x19", "'0x19': a number is written in tens: 25"),
        ("pay bonus=40_000", "'40_000': a number has no '_': 1000"),
        (
            "wait 10s",
            "'10s' is no number and no name: a number has no unit, a name begins with a letter",
        ),
        (
            "timer 1st_look 25",
            "'1st_look' is no number and no name: a number has no unit, a name begins with a letter",
        ),
        ("wait .5", "'.5': a number is written plainly: 25, -3, 0.5"),
        ("wait 5.", "'5.': a number is written plainly: 25, -3, 0.5"),
        (
            "restarts +2",
            "'+2': a number is written plainly: 25, -3, 0.5",
        ),
        (
            "restarts 007",
            "'007': a number is written plainly: 25, -3, 0.5",
        ),
        (
            "restarts 1234567890123456",
            "'1234567890123456': a number has 15 digits at the most, those behind the point among them",
        ),
        (
            "wait -22.40778171503476",
            "'-22.40778171503476': a number has 15 digits at the most, those behind the point among them",
        ),
        (
            "side with-players=true",
            "'true': yes and no are written #true and #false",
        ),
        (
            "side with-players=False",
            "'False': yes and no are written #true and #false",
        ),
        ("restarts #null", "'#null' is no value of the language"),
        ("time-limit #inf", "'#inf' is no value of the language"),
        ("time-limit nan", "'nan' is no value of the language"),
        (
            "timer First_Look 25",
            "'First_Look' has a capital: outside a text all letters are small",
        ),
        ("timer _look 25", "'_look' does not begin with a letter"),
        (
            "goto m\u{0435}et",
            "outside a text only plain Latin letters and spaces stand: this line has '\u{0435}' (U+0435), \
             which may look like one and is not",
        ),
        (
            "restarts\u{A0}2",
            "outside a text only plain Latin letters and spaces stand: this line has the character U+00A0",
        ),
        ("goto herd?", "'?' has no meaning outside a text"),
        ("goto )", "')' has no meaning outside a text"),
        (
            "if alert(camp) == calm {",
            "a condition stands in double quotes: if \"alert(camp) == calm\"",
        ),
        (
            "if bell_rung == 1 {",
            "a condition stands in double quotes: if \"alert(camp) == calm\"",
        ),
        (
            "if bell_rung >= 1 {",
            "a condition stands in double quotes: if \"alert(camp) == calm\"",
        ),
        ("start at=", "'at=' has no value"),
        (
            "start \"at\"=meadow",
            "a '=' stands between a key and its value: key=value",
        ),
        ("start at=meadow at=ford", "'at=' stands twice"),
        ("25 restarts", "a line begins with its word"),
        (
            "/-",
            "'/-' switches a whole node off: it stands before the node's word, on the same line",
        ),
        (
            "humans 1 /-3",
            "'/-' switches a whole node off: it stands before the node's word, on the same line",
        ),
    ] {
        assert_eq!(
            said(&format!("format 1\n{line}\n")),
            [format!("a.kdl:2: {message}")],
            "{line}"
        );
    }
}

#[test]
fn lines_that_end_as_windows_ends_them_are_told_once() {
    let told = |line: u32| {
        vec![format!(
            "a.kdl:{line}: the lines end as Windows ends them, with CR LF: a mission's files have LF alone, for with the other the same lines have another hash. Set the editor, or git, to LF"
        )]
    };
    assert_eq!(said("format 1\r\nmap \"meadow\"\r\n"), told(1));
    assert_eq!(said("format 1\nmap \"meadow\"\r\n\r\n"), told(2));
}

#[test]
fn a_block_that_does_not_close_is_named_by_its_node() {
    assert_eq!(
        said("mission a {\n    variant b {\n}\n"),
        ["a.kdl:1: the block of this 'mission' is not closed"]
    );
    assert_eq!(
        said("map \"a\"\n}\n"),
        ["a.kdl:2: a '}' with no block open"]
    );
}

#[test]
fn blocks_stand_only_so_deep_in_each_other() {
    let blocks = |depth| format!("{}{}", "if {\n".repeat(depth), "}\n".repeat(depth));
    assert!(read(&blocks(16)).is_ok());
    let too_deep = "a.kdl:17: more than 16 blocks stand inside each other";
    assert_eq!(said(&blocks(17)), [too_deep]);
    assert_eq!(said(&blocks(100_000)), [too_deep]);
    // One behind the other is not one inside the other.
    assert!(read(&"if {\n}\n".repeat(20)).is_ok());
}

#[test]
fn a_file_tells_all_its_slips_and_none_twice() {
    // The slip in line 1 is the one that should have opened the block: the '}' is no fault of its own.
    let slips = said("mission a; {\n    restarts: 2\n    map \"a\"\n    humans 1, 3\n}\n");
    let lines: Vec<&str> = slips
        .iter()
        .map(|slip| slip.split(": ").next().unwrap())
        .collect();
    assert_eq!(lines, ["a.kdl:1", "a.kdl:2", "a.kdl:4"]);
    // What is not closed on its line may go on over the next ones.
    for opened in ["about \"Two", "about \"\"\"Two", "about #\"Two", "/* Two"] {
        assert_eq!(
            said(&format!("{opened}\nlines.\nhumans 1, 3\n")).len(),
            1,
            "{opened}"
        );
    }
}
