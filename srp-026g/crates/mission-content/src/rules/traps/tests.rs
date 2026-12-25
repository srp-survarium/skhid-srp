use crate::files::tests::files;
use crate::rules::tests::{ROUTES, broken_with};

/// What is told of these lines of things, from line 2 on, in a mission with the sides `hamlet` and `guards`.
fn told(traps: &str) -> Vec<String> {
    told_in("", traps)
}

/// The points of the small mission, whose ground their author has looked at.
fn looked_at() -> String {
    files()["maps/meadow/points.kdl"].replace(" y=0 z=0\n", " y=0 z=0 on-ground=#true\n")
}

/// A pin on the point where the stage's way out is: once its ground is told of, nobody looks at it without one.
const PINNED: &str = "    on entered {\n        marker at=tree_1 label=\"Out\"\n    }";

/// The same with these lines in the head of the mission. The map has the points `p0` to `p29` besides.
fn told_in(head: &str, traps: &str) -> Vec<String> {
    let things = format!("format 1\n{traps}\n");
    let mut points = looked_at();
    points.extend((0..30).map(|number| format!("point p{number} x={number} y=0 z=9 on-ground=#true\n")));
    let more = [
        ("maps/meadow/points.kdl", &*points),
        ("first/things.kdl", &*things),
    ];
    let told = broken_with(head, PINNED, &more);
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
        let told = told(&format!("trap brook at=\"p1\" {whom}"));
        assert_eq!(told, Vec::from_iter(slip), "{whom}");
    }
}

#[test]
fn a_cast_without_a_side_is_told_and_not_its_traps() {
    let files = [
        ("first/things.kdl", "format 1\ntrap brook at=\"bridge\"\n"),
        ("first/cast.kdl", "format 1\n"),
        ("maps/meadow/points.kdl", &looked_at()),
    ];
    let told = broken_with("", PINNED, &files);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].contains("no side of the cast is the players' own"),
        "{told:?}"
    );
}

#[test]
fn a_mission_has_no_more_places_for_traps_than_the_game_holds() {
    let trap = |name: &str, places: std::ops::Range<usize>| {
        let places: Vec<String> = places.map(|number| format!("p{number}")).collect();
        format!("trap {name} at=\"{}\"\n", places.join(" "))
    };
    let full = trap("brook", 0..20) + &trap("path", 20..24);
    assert_eq!(told(&full), [""; 0]);
    // The line that has one too many is told, and none behind it.
    let more = full + &trap("gate", 24..26) + &trap("yard", 26..27);
    let slip =
        "4: the traps have 26 places with this line, and the game holds 24 of them in a match";
    assert_eq!(told(&more), [slip]);
}

#[test]
fn no_two_traps_lie_at_one_point() {
    let on_it = |line: usize, trap: &str, point: &str| {
        format!(
            "{line}: a trap lies at '{point}' already, or can in a way the options are drawn: '{trap}' would lie on it"
        )
    };
    let twice = "trap brook at=\"p3 p3\"";
    assert_eq!(told(twice), [on_it(2, "brook", "p3")]);
    let two = "trap brook at=\"p3\"\ntrap gate at=\"p4 p3\"";
    assert_eq!(told(two), [on_it(3, "gate", "p3")]);
    // An alias can stand for the point where the other one lies.
    let head = "    variant path {
        option low {
            let way p0
        }
        option high {
            let way p1
        }
    }
";
    let by_alias = "trap brook at=\"p1\"\ntrap gate at=\"way\"";
    assert_eq!(told_in(head, by_alias), [on_it(3, "gate", "way")]);
    assert_eq!(
        told_in(head, "trap brook at=\"p2\"\ntrap gate at=\"way\""),
        [""; 0]
    );
}

#[test]
fn a_trap_does_not_lie_where_somebody_comes_in_whom_it_does_not_spare() {
    // The players begin at `tree_1`, at the origin; the guards of the cast walk from `bridge`, at x=5, and `near` is
    // half a metre from there, `above` over it on a floor of its own.
    let points = "point near x=5.5 y=0.2 z=0 on-ground=#true\npoint above x=5 y=2 z=0\n";
    let told = |trap: &str| {
        let mut all = files()["maps/meadow/points.kdl"].clone();
        all.push_str(points);
        let things = format!("format 1\n{trap}\n");
        let more = [
            ("maps/meadow/points.kdl", &*all),
            ("first/things.kdl", &*things),
        ];
        broken_with("", "", &more)
    };
    let comes = |point: &str, side: &str, at: &str| {
        vec![format!(
            "first/things.kdl:2: 'brook' lies at '{point}', within 0.6 m of '{at}', where somebody of the side '{side}' comes in: it would go off under them"
        )]
    };
    assert_eq!(
        told("trap brook at=\"near\" of=hamlet"),
        comes("near", "guards", "bridge")
    );
    assert_eq!(
        told("trap brook at=\"tree_1\""),
        comes("tree_1", "hamlet", "tree_1")
    );
    assert_eq!(told("trap brook at=\"near\" of=guards"), [""; 0]);
    assert_eq!(told("trap brook at=\"above\" of=hamlet"), [""; 0]);
}

#[test]
fn a_man_with_a_start_of_his_own_comes_in_there_and_not_at_his_patrol() {
    let cast = |starts: &str| {
        format!(
            "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
    character porter name=villager look=villager profile=man{starts}
    life {{
        patrol route=round
    }}
}}
"
        )
    };
    // The patrol of the cast begins at `bridge`, at x=5.
    let told = |starts: &str| {
        let points = files()["maps/meadow/points.kdl"].clone()
            + "point near x=5.5 y=0 z=0 on-ground=#true\npoint p9 x=9 y=0 z=9\n";
        let cast = cast(starts);
        let things = "format 1\ntrap brook at=\"near\" of=hamlet\n";
        let more = [
            ("maps/meadow/points.kdl", &*points),
            ("first/cast.kdl", &*cast),
            ("first/things.kdl", things),
        ];
        broken_with("", "", &more).len()
    };
    assert_eq!(told(""), 1);
    assert_eq!(told(" {\n        starts at=p9\n    }"), 0);
}

/// Which of its routes a patrol walks is drawn, so it can begin at the first stop of each.
#[test]
fn a_patrol_comes_in_wherever_one_of_its_routes_begins() {
    let points = files()["maps/meadow/points.kdl"].clone()
        + "point near x=5.5 y=0 z=0 on-ground=#true\npoint p9 x=9 y=0 z=9\n";
    let routes = ROUTES.to_owned() + "route far {\n    stop at=p9\n    stop at=tree_1\n}\n";
    for (walked, told) in [("round", 1), ("far", 0), ("far round", 1), ("round far", 1)] {
        let cast = format!(
            "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
    character porter name=villager look=villager profile=man
    life {{
        patrol route=\"{walked}\"
    }}
}}
"
        );
        let more = [
            ("maps/meadow/points.kdl", &*points),
            ("maps/meadow/routes.kdl", &*routes),
            ("first/cast.kdl", &*cast),
            (
                "first/things.kdl",
                "format 1\ntrap brook at=\"near\" of=hamlet\n",
            ),
        ];
        assert_eq!(broken_with("", "", &more).len(), told, "{walked}");
    }
}

#[test]
fn a_trap_lies_only_where_its_author_has_looked_at_the_ground() {
    let points = files()["maps/meadow/points.kdl"].clone() + "point well x=30 y=0 z=30\n";
    let more = [("maps/meadow/points.kdl", &*points), ("first/things.kdl", "format 1\ntrap brook at=\"well\"\n")];
    let told = broken_with("", "", &more);
    let unchecked = "first/things.kdl:2: 'brook' lies at 'well', and a player must be able to see it";
    assert!(told.len() == 1 && told[0].starts_with(unchecked), "{told:?}");
}
