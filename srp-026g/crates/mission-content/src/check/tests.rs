use super::check;
use crate::forms::Format;
use crate::kdl;

/// What the check says of the lines of a `block`.
fn said(block: &'static str, format: Format, lines: &str) -> Vec<String> {
    let nodes = kdl::read(lines).unwrap_or_else(|faults| panic!("{faults:?}"));
    let faults = check(nodes, block, format).err().unwrap_or_default();
    faults.iter().map(|fault| fault.in_file("a")).collect()
}

fn steps(lines: &str) -> Vec<String> {
    said("steps", Format::One, lines)
}

const NO_NAME: &str =
    "cannot be a name: a name is made of small letters, digits and _, and begins with a letter";

#[test]
fn a_value_of_every_kind_is_taken() {
    // The second label is as long as one may be.
    let lines = "\
on enter=mill_way who=baker if=\"alert(herd) == calm\" again=0 calm=#true {
    say radio \"All units.\" to=baker
    marker at=thing:sack label=\"The sack\"
    marker at=nearest-human label=\"Go round the barn!\"
    bring baker at=market_stall
    wave drovers count=4 per-player=0.5 from=\"ford_a ford_b\" timing=paced times=12 every=\"10 20.5\" {
        order {
            attack target=humans
        }
    }
    sound \"bell\" at=sails
    set bell_rung -1
    wave drovers count=1 from=\"ford_a\" every=\"10 10\"
}
on entered from-now=#true {
    do {
        wait 0.5
    }
}
";
    assert_eq!(said("stage", Format::One, lines), [""; 0]);
    let needed = "needed if-dead=restart through=herd\n";
    assert_eq!(said("character", Format::One, needed), [""; 0]);
    for counts in ["counts=jars_read", "counts=\"killed(herd)\""] {
        let task = format!(
            "objective jars order=1 count=3 {counts} {{\n    goal \"Find them.\"\n}}\nformat 1\n"
        );
        assert_eq!(said("objectives", Format::One, &task), [""; 0]);
    }
    let group = "respawn-group meadow {\n    tree_1\n    tree_2\n}\nmap \"valley\"\nproject \"valley/day\"\nformat 1\n";
    assert_eq!(said("points", Format::One, group), [""; 0]);
    // The game's data has names of its own kind, and a remark may be called like an event.
    let look = "look villager faction=guild role=rusher wears=\"Pack-01 mask.02\"\nformat 1\n";
    assert_eq!(said("looks", Format::One, look), [""; 0]);
    let remark = "remark shot baker enter=meadow {\n    line \"Bread!\"\n}\nformat 1\n";
    assert_eq!(said("remarks", Format::One, remark), [""; 0]);
}

#[test]
fn a_number_that_nothing_can_be_done_with_is_refused() {
    let under = |least: i64| format!("is under {least}, the least this may be");
    let over = |most: i64| format!("is over {most}, the most this may be");
    for (block, line, told) in [
        (
            "mission-file",
            "mission errand version=0 {\n}",
            format!("mission version=: 0 {}", under(1)),
        ),
        (
            "mission",
            "distances floor=-1",
            format!("distances floor=: -1 {}", under(0)),
        ),
        (
            "mission",
            "pay bonus=-1",
            format!("pay bonus=: -1 {}", under(0)),
        ),
        (
            "mission",
            "pay bonus=1000000",
            format!("pay bonus=: 1000000 {}", over(999_999)),
        ),
        (
            "test-file",
            "test quiet humans=0 {\n}",
            format!("test humans=: 0 {}", under(1)),
        ),
        (
            "test-file",
            "test quiet humans=4 {\n}",
            format!("test humans=: 4 {}", over(3)),
        ),
        (
            "hints",
            "fall player=0",
            format!("fall player=: 0 {}", under(1)),
        ),
        (
            "hints",
            "help player=4",
            format!("help player=: 4 {}", over(3)),
        ),
        (
            "test-acts",
            "disconnect player=4 for=5",
            format!("disconnect player=: 4 {}", over(3)),
        ),
        (
            "stage",
            "on stay=meadow for=0 {\n}",
            format!("on for=: 0 {}", under(1)),
        ),
        (
            "stage",
            "on no-progress=0 {\n}",
            format!("on no-progress=: 0 {}", under(1)),
        ),
    ] {
        let lines = format!("{line}\nformat 1\n");
        let said = said(block, Format::One, &lines);
        let told = format!("a:1: {told}");
        assert!(said.contains(&told), "{line}: {said:?}");
    }
}

#[test]
fn a_value_of_another_kind_is_refused_in_words() {
    for (line, message) in [
        (
            "switch lamp dim",
            "switch: 'dim' is none of on-off: on off".to_owned(),
        ),
        (
            "switch lamp \"on\"",
            "switch: \"on\" stands in quotes: a name or a number is never quoted, only a text is"
                .to_owned(),
        ),
        (
            "wave a count=0 from=\"b\"",
            "wave count=: 0 is under 1, the least this may be".to_owned(),
        ),
        (
            "wave a count=1 from=\"b\" times=13",
            "wave times=: 13 is over 12, the most this may be".to_owned(),
        ),
        (
            "wave a count=1 from=\"b C\"",
            format!("wave from=: 'C' {NO_NAME}"),
        ),
        (
            "wave a count=1 from=\" \"",
            "wave from=: there is no name between the quotes".to_owned(),
        ),
        (
            "wave a count=1 from=b",
            "wave from=: 'b' stands without quotes: it is written in quotes".to_owned(),
        ),
        (
            "wave a count=1 from=\"b\" every=\"20 10\"",
            "wave every=: \"20 10\" is no span: two numbers in quotes, the lower one first"
                .to_owned(),
        ),
        (
            "wave a count=1 from=\"b\" every=\"20\"",
            "wave every=: \"20\" is no span: two numbers in quotes, the lower one first".to_owned(),
        ),
        (
            "pastime fire cards keep=yes",
            "pastime keep=: 'yes' is neither #true nor #false".to_owned(),
        ),
        (
            "marker at=things:sack label=\"The sack\"",
            format!("marker at=: 'things:sack' {NO_NAME}"),
        ),
        ("goto 5", format!("goto: '5' {NO_NAME}")),
        (
            "fail \"Too dark, and the bridge is gone, and nobody is left.\"",
            "fail: 53 letters, and the screen holds 48".to_owned(),
        ),
        (
            "hint \"Left | right\"",
            "hint: a bar parts the forms of a line with a number, and this line has none (a bar that is shown is written \\\\|)"
                .to_owned(),
        ),
        (
            "if calm {\n}",
            "if: 'calm' stands without quotes: it is written in quotes".to_owned(),
        ),
    ] {
        assert_eq!(steps(line), [format!("a:1: {message}")], "{line}");
    }
}

#[test]
fn a_rule_names_one_event_with_that_events_values() {
    let rule = |head: &str| {
        said(
            "stage",
            Format::One,
            &format!("on {head} {{\n    win\n}}\n"),
        )
    };
    for head in [
        "enter=meadow",
        "stay=meadow for=5 who=baker",
        "entered",
        "when=\"bell_rung == 1\" again=5",
        "seen=herd",
    ] {
        assert_eq!(rule(head), [""; 0], "{head}");
    }
    let form = "(it is written: on EVENT [if=\"condition\"] [again=<seconds, 0 and up>] [calm=#true|#false] \
                [from-now=#true|#false] { ... })";
    for (head, message) in [
        (
            "calm=#true",
            format!("on names exactly one event, this one 0 {form}"),
        ),
        (
            "enter=meadow killed=tinker",
            format!("on names exactly one event, this one 2 {form}"),
        ),
        (
            "entered killed=tinker",
            format!("on names exactly one event, this one 2 {form}"),
        ),
        ("stay=meadow", format!("on needs for= {form}")),
        ("enter=meadow for=5", format!("on has no for= {form}")),
        ("enter=5", format!("on enter=: '5' {NO_NAME}")),
        ("entered meadow", format!("on has a value too many {form}")),
        (
            "enter=meadow when=\"bell_rung == 1\"",
            "'when=' is an event of its own (\"on when=...\"); a condition beside an event is if="
                .to_owned(),
        ),
    ] {
        assert_eq!(rule(head), [format!("a:1: {message}")], "{head}");
    }
}

#[test]
fn a_file_of_format_1_uses_built_forms_only() {
    let traps = "Traps that are laid during the match, when the story arms them";
    let together = "A rule that needs every player who stands, together (by=all)";
    let orders = "The orders to lead, to flee and to search; a follower at a player's side; a man who clears \
                  the way as he goes";
    for (block, line, form, later) in [
        ("steps", "arm brook_trap", "the line 'arm'", traps),
        ("stage", "on enter=meadow by=all {\n}", "'on by='", together),
        (
            "order",
            "walk route=brook enemies=clear",
            "'clear' of enemies",
            orders,
        ),
    ] {
        let message = format!(
            "a:1: {form} is proposed: a file of format 1 may not use it (built later: {later})"
        );
        assert_eq!(said(block, Format::One, line), [message], "{line}");
        assert_eq!(said(block, Format::Proposed, line), [""; 0], "{line}");
    }
}

/// The bots take these times and no others: a man is back at his post soon, and searches for longer than he is startled.
#[test]
fn a_level_says_two_times_that_the_bots_can_keep() {
    let level = |startle, search| {
        let enemies = format!(
            "enemies skill=mid notice=1.0 startle={startle} search={search} count=1.0\nhumans respawn=10\n"
        );
        said("difficulty", Format::One, &enemies).len()
    };
    for (startle, search) in [("0.1", "8"), ("2", "30"), ("7.9", "52")] {
        assert_eq!(level(startle, search), 0, "{startle} {search}");
    }
    for (startle, search) in [("0", "30"), ("8", "30"), ("2", "7.9"), ("2", "52.1")] {
        assert_eq!(level(startle, search), 1, "{startle} {search}");
    }
}

#[test]
fn a_target_that_fire_hurts_is_a_built_form() {
    let target = |hurt_by| {
        format!(
            "target drums at=\"brook\" title=\"The drums\" lives=2 hurt-by={hurt_by} life=300 model=drum wrecked=\"drum_burnt\"\nformat 1\n"
        )
    };
    for hurt_by in ["work", "fire", "both"] {
        assert_eq!(
            said("things", Format::One, &target(hurt_by)),
            [""; 0],
            "{hurt_by}"
        );
    }
}

#[test]
fn a_block_of_names_holds_names_and_nothing_else() {
    let group = |line: &str| {
        said(
            "points",
            Format::One,
            &format!(
                "map \"a\"\nproject \"a/b\"\nformat 1\nrespawn-group meadow {{\n    {line}\n}}\n"
            ),
        )
    };
    for line in ["tree_1 5", "tree-1", "tree_1 x=5", "tree_1 {\n}"] {
        assert_eq!(
            group(line),
            ["a:5: each line of this block is one name and nothing else"],
            "{line}"
        );
    }
}

#[test]
fn a_line_stands_as_often_as_the_lists_say() {
    let lacks = |line: u32, block: &str, word: &str| {
        format!("a:{line}: the block '{block}' needs a line '{word}'")
    };
    assert_eq!(
        said(
            "steps",
            Format::One,
            "ask q baker \"Which?\" vote=#true no-result=a {\n}"
        ),
        [lacks(1, "answers", "answer")]
    );
    let two = "ask q baker \"Which?\" vote=#true no-result=a {\n    answer a \"A\" {\n    }\n    answer b \"B\" {\n    }\n}";
    assert_eq!(steps(two), [""; 0]);
    let wave = "wave a count=1 from=\"b\" {\n    order {\n        hold area=c\n    }\n    order {\n        hold area=d\n    }\n}";
    assert_eq!(steps(wave), ["a:5: 'order' stands twice (first at line 2)"]);
}

#[test]
fn several_words_in_one_text_are_each_a_word_of_their_list() {
    let look = |parts: &str| {
        let look = format!("look guard faction=mill role=camper without=\"{parts}\"\n");
        said("looks", Format::One, &format!("format 1\n{look}"))
    };
    assert_eq!(look("helmet back gloves"), [""; 0]);
    assert_eq!(look("helmet hat").len(), 1);
    assert_eq!(look("").len(), 1);
}

#[test]
fn a_key_that_is_gone_is_told_with_what_to_write() {
    let gone = |line: u32, word: &str| {
        format!("a:{line}: {word} closed= is gone: a question that cannot be asked yet is not shown. Take closed=\"...\" out: if= alone says when it appears")
    };
    let talk = "topic what \"What is in it?\" if=\"asked(who) == 1\" closed=\"Ask first.\" {\n}\njob work \"And now?\" closed=\"No.\" {\n    brief {\n    }\n    start \"Go.\" {\n    }\n    back \"Wait.\"\n}\nleave \"Goodbye.\" {\n}\n";
    assert_eq!(said("talk", Format::One, talk), [gone(1, "topic"), gone(3, "job")]);
}
