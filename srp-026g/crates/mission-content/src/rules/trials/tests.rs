use crate::rules::tests::{broken_with, head};

/// What is told of one test of the small mission with this in its head line and these lines in it.
fn of_a_test(line: &str, lines: &str) -> Vec<String> {
    let test = format!("format 1\ntest run humans=1{line} {{\n{lines}\n    expect within=60\n}}\n");
    let cast = "format 1
side hamlet with-players=#true
side guards
group watch side=guards {
    character sentry name=villager look=villager profile=man {
        starts at=bridge
    }
    life {
        site mill
    }
}
group friends side=hamlet {
    character cook name=villager look=villager profile=man {
        starts at=bridge
    }
}
";
    let sites = "format 1\nmap \"meadow\"\nsite mill center=bridge {\n    post door guard prio=1 at=bridge\n}\n";
    let files = [
        ("first/cast.kdl", cast),
        ("maps/meadow/sites.kdl", sites),
        ("first/tests/run.kdl", &*test),
    ];
    let variants = "    variant way {\n        option left {\n        }\n        option right {\n        }\n    }\n    \
                    variant time {\n        option day {\n        }\n        option night {\n        }\n    }\n";
    let asks = "    on enter=bridge_end if=\"variant(way) == left and variant(time) == day\" {\n        win\n    }";
    broken_with(variants, asks, &files)
}

#[test]
fn a_test_draws_and_says_what_the_mission_can() {
    let told = |line: &str, lines: &str| of_a_test(line, lines);
    let at = |line: u32, what: &str| vec![format!("first/tests/run.kdl:{line}: {what}")];
    assert_eq!(
        told(
            " difficulty=normal",
            "    draw way right\n    at crossing {\n        tell cook wait\n    }"
        ),
        [""; 0]
    );
    assert_eq!(
        told(" difficulty=hard", ""),
        at(
            2,
            "a test at 'hard', a difficulty that the mission does not offer"
        )
    );
    assert_eq!(
        told("", "    draw way day"),
        at(3, "the variant 'way' has no option 'day'")
    );
    let twice = "    draw way right\n    draw way left";
    assert_eq!(
        told("", twice),
        at(4, "the test draws the variant 'way' twice")
    );
    let foe = "    at crossing {\n        tell sentry follow\n    }";
    assert_eq!(
        told("", foe),
        at(
            4,
            "'sentry' fights the players: a player's word is for a friend"
        )
    );
}

#[test]
fn a_test_has_things_where_they_may_be_and_players_that_its_run_has() {
    let things = "format 1\nthing sack carried at=\"bridge tree_1\" carriers=\"humans\"\nthing chest stash at=\"bridge\"\n";
    // For two, so that one player can fall and the other help.
    let for_two = head("").replace("humans 1 1", "humans 1 2");
    let told = |humans: u32, lines: &str| {
        let test = format!("format 1\ntest run humans={humans} {{\n{lines}\n    expect within=60\n}}\n");
        let files = [("first/mission.kdl", &*for_two), ("first/things.kdl", things), ("first/tests/run.kdl", &*test)];
        broken_with("", "", &files)
    };
    let at = |line: u32, what: &str| vec![format!("first/tests/run.kdl:{line}: {what}")];
    let good = "    lies sack tree_1\n    at crossing {\n        search chest\n        fall player=2\n        help player=2\n    }";
    assert_eq!(told(2, good), [""; 0]);
    assert_eq!(
        told(2, "    lies chest tree_1"),
        at(3, "the thing 'chest' has no place 'tree_1'")
    );
    assert_eq!(
        told(2, "    lies sack bridge\n    lies sack tree_1"),
        at(4, "the test says twice where the thing 'sack' lies")
    );
    assert_eq!(
        told(2, "    at crossing {\n        search sack\n    }"),
        at(4, "'sack' is no stash: it is not searched")
    );
    assert_eq!(
        told(2, "    do {\n        disconnect player=3 for=10\n    }"),
        at(4, "player 3 in a test with humans=2")
    );
    assert_eq!(
        told(1, "    at crossing {\n        fall player=1\n    }"),
        at(4, "a player is helped up by another, and this test has one player")
    );
}
