use crate::rules::tests::broken_with;

/// What is told of these lines of things, from line 2 on, in a mission with the sides `hamlet` and `guards`.
fn told(traps: &str) -> Vec<String> {
    let things = format!("format 1\n{traps}\n");
    let told = broken_with("", "", &[("first/things.kdl", &things)]);
    let slips = told
        .iter()
        .map(|told| told.strip_prefix("first/things.kdl:").unwrap_or(told));
    slips.map(str::to_owned).collect()
}

#[test]
fn a_trap_catches_somebody() {
    let nobody = "2: the trap 'brook' spares every side of the cast, so it catches nobody";
    for (whom, slip) in [
        ("", None),
        ("of=guards", None),
        ("spares=\"guards\"", None),
        ("spares=\"guards hamlet\"", Some(nobody)),
        ("of=hamlet spares=\"guards\"", None),
        ("of=hamlet spares=\"hamlet guards\"", Some(nobody)),
    ] {
        let told = told(&format!("trap brook at=\"bridge\" {whom}"));
        assert_eq!(told, Vec::from_iter(slip), "{whom}");
    }
}

#[test]
fn a_cast_without_a_side_is_told_and_not_its_traps() {
    let files = [
        ("first/things.kdl", "format 1\ntrap brook at=\"bridge\"\n"),
        ("first/cast.kdl", "format 1\n"),
    ];
    let told = broken_with("", "", &files);
    assert_eq!(told.len(), 1);
    assert!(
        told[0].contains("no side of the cast is the players' own"),
        "{told:?}"
    );
}

#[test]
fn a_mission_has_no_more_places_for_traps_than_the_game_holds() {
    let trap = |name: &str, places: usize| {
        let places = ["bridge"].repeat(places).join(" ");
        format!("trap {name} at=\"{places}\"\n")
    };
    let full = trap("brook", 20) + &trap("path", 4);
    assert_eq!(told(&full), [""; 0]);
    // The line that has one too many is told, and none behind it.
    let more = full + &trap("gate", 2) + &trap("yard", 1);
    let slip =
        "4: the traps have 26 places with this line, and the game holds 24 of them in a match";
    assert_eq!(told(&more), [slip]);
}
