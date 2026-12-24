use crate::rules::tests::broken_with;

const CAST: &str = "format 1
side hamlet with-players=#true
side guards
group watch side=guards {
    character porter name=villager look=villager profile=man
}
group bakers side=hamlet {
    character miller name=villager look=villager profile=man
    character baker name=villager look=villager profile=man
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
    let slip = "chosen-last=#true as 'baker' takes 'sack': whoever carries a thing is noticed and aimed at as a player is";
    let on = "treat baker unnoticed=#false chosen-last=#true";
    for (event, carriers, told_of) in [
        ("taken=sack", "humans baker", Some(slip)),
        ("taken=sack", "bakers", Some(slip)),
        ("taken=sack", "hamlet", Some(slip)),
        ("taken=sack", "humans miller", None),
        ("taken=sack who=baker", "humans baker", Some(slip)),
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
