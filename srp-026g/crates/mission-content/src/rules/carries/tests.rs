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
group relief side=guards template=#true {
    mix profile=man look=villager name=villager share=1
}
group bakers side=hamlet {
    character miller name=villager look=villager profile=man
    character baker name=villager look=villager profile=man
    life {
        patrol route=round
    }
}
";

const STAGE: &str = "first/stages/crossing.kdl:";
const THINGS: &str = "first/things.kdl:";

/// What is told of the mission with this rule in its stage from line 3 on and with these things.
fn told(rule: &str, things: &str) -> Vec<String> {
    let things = format!("format 1\n{things}\n");
    broken_with(
        "",
        rule,
        &[("first/cast.kdl", CAST), ("first/things.kdl", &things)],
    )
}

/// The same of this step on line 4 and a thing with these carriers. The alias `hands` is the bakers or the watch.
fn step(step: &str, carriers: &str) -> Vec<String> {
    let variant = "    variant way {
        option left {
            let hands bakers
        }
        option right {
            let hands watch
        }
    }
";
    let is_drawn = step.contains("hands") || carriers.contains("hands");
    let things = format!("format 1\nthing sack carried at=\"bridge\" carriers=\"{carriers}\"\n");
    broken_with(
        if is_drawn { variant } else { "" },
        &format!("on entered {{\n{step}\n}}"),
        &[("first/cast.kdl", CAST), ("first/things.kdl", &things)],
    )
}

#[test]
fn whoever_is_told_to_carry_a_thing_is_one_of_its_carriers() {
    let order = |who: &str| format!("order {who} {{\ncarry thing=sack\n}}");
    for (who, carriers, may) in [
        ("baker", "baker", true),
        ("baker", "miller", false),
        ("baker", "humans", false),
        // By his group and by his side.
        ("baker", "bakers", true),
        ("baker", "humans hamlet", true),
        ("baker", "guards", false),
        // One of a group is enough: he takes it, and his mates go with him.
        ("bakers", "baker", true),
        ("bakers", "porter", false),
        // Whatever is drawn.
        ("hands", "baker", false),
        ("hands", "baker watch", true),
        ("baker", "hands", false),
    ] {
        let slip = format!(
            "{STAGE}5: '{who}' may not carry 'sack': its carriers= names neither him nor his group nor his side"
        );
        let expected = if may { vec![] } else { vec![slip] };
        assert_eq!(step(&order(who), carriers), expected, "{who}: {carriers}");
    }
}

#[test]
fn those_who_come_in_a_wave_are_told_too() {
    let wave = "wave relief count=1 from=\"bridge\" timing=now {\norder {\ncarry thing=sack\n}\n}";
    assert_eq!(step(wave, "relief"), [""; 0]);
    let slip = format!(
        "{STAGE}6: 'relief' may not carry 'sack': its carriers= names neither him nor his group nor his side"
    );
    assert_eq!(step(wave, "watch"), [slip]);
}

#[test]
fn only_a_thing_that_is_carried_is_taken_dropped_and_delivered() {
    let never = format!("{STAGE}5: nobody ever carries 'sack': it is not of the kind 'carried'");
    let at_rule = never.replace(":5:", ":3:");
    let carried = "thing sack carried at=\"bridge\" carriers=\"baker\"";
    let key = "thing sack key at=\"bridge\" title=\"A sack\"";
    for (rule, slip) in [
        ("on taken=sack {\nhint \"Noon.\"\n}", &at_rule),
        ("on dropped=sack {\nhint \"Noon.\"\n}", &at_rule),
        ("on delivered=sack {\nhint \"Noon.\"\n}", &at_rule),
        (
            "on when=\"carried(sack) == 1\" {\nhint \"Noon.\"\n}",
            &at_rule,
        ),
        (
            "on when=\"held-by(sack, humans) == 1\" {\nhint \"Noon.\"\n}",
            &at_rule,
        ),
        (
            "on when=\"delivered(sack) == 1\" {\nhint \"Noon.\"\n}",
            &at_rule,
        ),
        (
            "on entered {\norder baker {\ncarry thing=sack\n}\n}",
            &never,
        ),
        (
            "on entered {\norder watch {\nhunt carrier-of=sack\n}\n}",
            &never,
        ),
    ] {
        assert_eq!(told(rule, carried), [""; 0], "{rule}");
        assert_eq!(told(rule, key), [slip.as_str()], "{rule}");
    }
}

#[test]
fn a_mission_has_one_thing_that_is_carried_and_somebody_who_may() {
    let rule = "on dropped=sack {\nhint \"Noon.\"\n}";
    let sack = "thing sack carried at=\"bridge\" carriers=\"baker\"";
    let drum = "thing drum carried at=\"tree_1\" carriers=\"humans\"";
    let second =
        format!("{THINGS}3: a mission has one thing that is carried, and 'sack' is one already");
    assert_eq!(told(rule, &format!("{sack}\n{drum}")), [second]);
    let nobody = format!(
        "{THINGS}2: nobody may carry 'sack': it needs carriers=, the people who can take it"
    );
    assert_eq!(told(rule, "thing sack carried at=\"bridge\""), [nobody]);
}

#[test]
fn a_way_in_a_players_steps_has_a_fallback_into_the_area_where_the_thing_lies() {
    let routes = "format 1
map \"meadow\"
route round {
    stop at=bridge
    stop at=tree_1
}
route in {
    stop at=tree_1
    stop at=bridge
}
route out {
    stop at=bridge
    stop at=tree_1
}
";
    // The bridge is in the yard, the tree is outside it.
    let areas = "format 1\nmap \"meadow\"\narea bridge_end circle at=bridge r=5\narea yard circle at=bridge r=2\n";
    let told = |lies_at: &str, fallback: &str| {
        let things = format!("format 1\nthing sack carried at=\"{lies_at}\" carriers=\"baker\"\n");
        let order = format!("on entered {{\norder baker {{\ncarry thing=sack trail=yard fallback={fallback}\n}}\n}}");
        let more = [
            ("first/cast.kdl", CAST),
            ("first/things.kdl", things.as_str()),
            ("maps/meadow/routes.kdl", routes),
            ("maps/meadow/areas.kdl", areas),
        ];
        broken_with("", &order, &more)
    };
    assert_eq!(told("bridge", "in"), [""; 0]);
    let no_way_in = "fallback= 'out' has to lead from outside the area 'yard' to inside it";
    assert_eq!(told("bridge", "out"), [format!("{STAGE}5: {no_way_in}")]);
    let outside = "'sack' can lie outside the area 'yard', where the players' steps to it are kept";
    assert_eq!(told("bridge tree_1", "in"), [format!("{STAGE}5: {outside}")]);
}
