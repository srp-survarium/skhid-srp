use crate::rules::tests::broken_with;

const CAST: &str = "format 1
side hamlet with-players=#true
side guards
group watch side=guards {
    character porter name=villager look=villager profile=man
    life {
        patrol route=round
    }
}
group bakers side=hamlet {
    character miller name=villager look=villager profile=man
    character baker name=villager look=villager profile=man
    life {
        patrol route=round
    }
}
";

/// What is told of the step on line 4 of the stage, in a rule on this `event`. The thing may be carried by these
/// people.
fn told(event: &str, step: &str, carriers: &str) -> Vec<String> {
    let rule = format!("on {event} {{\n{step}\n}}");
    let things = format!("format 1\nthing sack carried at=\"bridge\" carriers=\"{carriers}\"\n");
    let files = [("first/cast.kdl", CAST), ("first/things.kdl", &things)];
    let told = broken_with("", &rule, &files);
    let start = "first/stages/crossing.kdl:4: ";
    let slips = told
        .iter()
        .map(|told| told.strip_prefix(start).unwrap_or(told));
    slips.map(str::to_owned).collect()
}

#[test]
fn only_a_friend_has_a_profile_that_enemies_treat_so() {
    let profiles = "format 1
profile man {
}
profile shadow {
    fight unnoticed=#true
}
profile pupil base=shadow {
    fight keep-behind=#true
}
profile guide base=shadow {
}
profile ward {
    fight chosen-last=#true
}
";
    let told = |side: &str, person: &str| {
        let cast = format!(
            "format 1
side hamlet with-players=#true
side guards
group watch side={side} {{
    {person} look=villager name=villager
    life {{
        patrol route=round
    }}
}}
"
        );
        let files = [("shared/profiles.kdl", profiles), ("first/cast.kdl", &cast)];
        broken_with("", "", &files)
    };
    let unnoticed = |profile: &str| {
        let told = "only a friend of the players may be one";
        vec![format!(
            "first/cast.kdl:5: calm enemies do not notice a '{profile}': {told}"
        )]
    };
    assert_eq!(told("guards", "characters 2 profile=man"), [""; 0]);
    assert_eq!(
        told("guards", "characters 2 profile=shadow"),
        unnoticed("shadow")
    );
    assert_eq!(
        told("guards", "character porter profile=shadow"),
        unnoticed("shadow")
    );
    assert_eq!(told("hamlet", "characters 2 profile=shadow"), [""; 0]);
    // A base's line counts, unless the profile writes it itself.
    assert_eq!(
        told("guards", "characters 2 profile=guide"),
        unnoticed("guide")
    );
    assert_eq!(told("guards", "characters 2 profile=pupil"), [""; 0]);
    let last =
        "first/cast.kdl:5: enemies pick a 'ward' last: only a friend of the players may be one";
    assert_eq!(told("guards", "characters 2 profile=ward"), [last]);
    assert_eq!(told("hamlet", "characters 2 profile=ward"), [""; 0]);
}

/// Such a profile is told as it is compiled, and the men who have it are not.
#[test]
fn a_profile_that_is_refused_by_itself_says_nothing_of_its_men() {
    for profiles in [
        "profile man {\nalertness starts=fighting\n}",
        "profile man base=man {\n}",
        "profile man base=guard {\n}\nprofile guard base=man {\n}",
    ] {
        let profiles = format!("format 1\n{profiles}\n");
        let files = [
            ("shared/profiles.kdl", &*profiles),
            ("first/cast.kdl", CAST),
        ];
        assert_eq!(broken_with("", "", &files), [""; 0], "{profiles}");
    }
}

#[test]
fn a_friend_is_treated_in_one_way_or_the_other() {
    for (step, slip) in [
        ("treat baker unnoticed=#false", None),
        ("treat baker chosen-last=#true unnoticed=#true", None),
        (
            "treat baker",
            Some("'treat' changes nothing: it needs unnoticed= or chosen-last="),
        ),
        (
            "treat porter unnoticed=#false",
            Some(
                "'porter' is no friend of the players, and enemies treat nobody else in a way of their own",
            ),
        ),
    ] {
        assert_eq!(
            told("entered", step, "humans"),
            Vec::from_iter(slip),
            "{step}"
        );
    }
}

#[test]
fn whoever_takes_a_thing_is_treated_as_a_player() {
    let slip = "chosen-last=#true as 'baker' takes 'sack': whoever carries a thing is noticed and aimed at as a player is (say who=humans if a player takes it)";
    let on = "treat baker unnoticed=#false chosen-last=#true";
    for (event, carriers, told_of) in [
        ("taken=sack", "humans baker", Some(slip)),
        ("taken=sack", "bakers", Some(slip)),
        ("taken=sack", "hamlet", Some(slip)),
        ("taken=sack", "humans miller", None),
        ("taken=sack who=baker", "humans baker", Some(slip)),
        ("taken=sack who=humans", "humans baker", None),
        ("taken=sack who=miller", "miller baker", None),
        ("dropped=sack", "humans baker", None),
    ] {
        assert_eq!(
            told(event, on, carriers),
            Vec::from_iter(told_of),
            "{event} {carriers}"
        );
    }
    let off = "treat baker unnoticed=#false chosen-last=#false";
    assert_eq!(told("taken=sack", off, "baker"), [""; 0]);
}
