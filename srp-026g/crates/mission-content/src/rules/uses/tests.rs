use crate::files::tests::with;
use crate::rules::tests::broken_with;

/// What is told of the event `on` line 3 of the stage, in a mission with these `things`.
fn told(event: &str, things: &str) -> Vec<String> {
    let rule = format!("on {event} {{\nhint \"The oven is hot.\"\n}}");
    let things = format!("format 1\n{things}\n");
    // A place where no rule of the stage waits for the use key, for a second lever.
    let points = with("maps/meadow/points.kdl", "bridge x=5 y=0 z=0", "bridge x=5 y=0 z=0\npoint ford x=9 y=0 z=0");
    let points = points["maps/meadow/points.kdl"].as_str();
    broken_with("", &rule, &[("first/things.kdl", &things), ("maps/meadow/points.kdl", points)])
}

#[test]
fn a_use_of_a_point_says_what_it_does() {
    let slip = "first/stages/crossing.kdl:3: a use of the point 'bridge' needs prompt=, the few words that players read there";
    assert_eq!(told("use=bridge", ""), [slip]);
    assert_eq!(told("use=bridge prompt=\"Ring the bell\"", ""), [""; 0]);
    // The panel has a word of its own for these.
    assert_eq!(told("use=porter", ""), [""; 0]);
    let sack = "thing sack carried at=\"bridge\" carriers=\"humans\"";
    let slip = "first/stages/crossing.kdl:3: a use of 'sack' needs the few words that players read there: its title=, or prompt= here";
    assert_eq!(told("use=sack", sack), [slip]);
    assert_eq!(told("use=sack prompt=\"Call him\"", sack), [""; 0]);
    assert_eq!(told("use=sack", &format!("{sack} title=\"A sack\"")), [""; 0]);
}

#[test]
fn what_is_found_is_taken_by_its_own_prompt() {
    let slip = "first/stages/crossing.kdl:3: use=sack: it is taken by its own prompt; a rule waits for it with on found=sack";
    let sack = "thing sack stash at=\"bridge\"";
    assert_eq!(told("use=sack", sack), [slip]);
    assert_eq!(told("found=sack", sack), [""; 0]);
    let key = "thing sack key at=\"bridge\" title=\"The sack\"";
    assert_eq!(told("use=sack", key), [slip]);
}

#[test]
fn a_pin_leads_to_what_lies_on_the_ground() {
    let told = |ground: &str, pin: &str| {
        let points = with("maps/meadow/points.kdl", "bridge x=5 y=0 z=0", &format!("bridge x=5 y=0 z=0{ground}"));
        let points = points["maps/meadow/points.kdl"].as_str();
        let rule = format!("{pin}on use=bridge prompt=\"Open the hatch\" {{\nhint \"It is dark.\"\n}}");
        let task = "format 1\nobjective cross order=1 {\n    goal \"Find the way across.\"\n}\n";
        let files = [("maps/meadow/points.kdl", points), ("first/objectives.kdl", task)];
        let files = if pin.contains("goal") { &files[..] } else { &files[..1] };
        broken_with("", &rule, files)
    };
    let slip = "first/stages/crossing.kdl:3: 'bridge' lies on the ground, where nobody looks: the goal of this stage, or a step of it, has to set marker=bridge";
    assert_eq!(told("", ""), [""; 0]);
    assert_eq!(told(" on-ground=#true", ""), [slip]);
    assert_eq!(told(" on-ground=#true", "goal cross marker=bridge\n"), [""; 0]);
    let step = "on enter=bridge_end {\nmarker at=bridge label=\"Hatch\"\n}\n";
    assert_eq!(told(" on-ground=#true", step), [""; 0]);
}

#[test]
fn a_remark_offers_no_use_of_its_own() {
    let remark = |values: &str| {
        format!("format 1\nremark hot porter use=bridge {values} {{\n    line \"Hot!\"\n}}\n")
    };
    let told = |values| {
        let things = "format 1\nthing rope key at=\"tree_1\" title=\"A rope\"\n";
        let files = [
            ("first/remarks.kdl", &*remark(values)),
            ("first/things.kdl", things),
        ];
        let rule = "on use=bridge prompt=\"Ring the bell\" needs=rope {\nhint \"Noon.\"\n}";
        broken_with("", rule, &files)
    };
    assert_eq!(told(""), [""; 0]);
    let slip = |key| {
        format!(
            "first/remarks.kdl:2: {key}= at a remark: it only listens, and the rule that offers the use says it"
        )
    };
    assert_eq!(told("prompt=\"Ring the bell\""), [slip("prompt")]);
    assert_eq!(told("needs=rope"), [slip("needs")]);
}

#[test]
fn one_use_has_one_line_for_the_players() {
    let told = |one: &str, other: &str| {
        let rules = [(one, "Noon."), (other, "The oven is hot.")];
        let rules = rules.map(|(event, hint)| format!("on {event} {{\nhint \"{hint}\"\n}}"));
        let things = "format 1\nthing rope key at=\"tree_1\" title=\"A rope\"\n";
        broken_with("", &rules.join("\n"), &[("first/things.kdl", things)])
    };
    let slip = "first/stages/crossing.kdl:6: this rule and the one at first/stages/crossing.kdl:3 are on one use and have other words for it, and players read one line there: say the same in both, or part the two with if=";
    let ring = "use=bridge prompt=\"Ring the bell\"";
    for (other, is_told) in [
        ("use=bridge prompt=\"Ring the bell\" hold=2 again=0", false),
        ("use=bridge prompt=\"Ring again\"", true),
        ("use=bridge prompt=\"Ring again\" hold=2", true),
        ("use=bridge prompt=\"Ring the bell\" needs=rope", true),
        ("use=porter prompt=\"Wake him\"", false),
        ("enter=bridge_end", false),
    ] {
        let expected = is_told.then_some(slip);
        assert_eq!(told(ring, other), Vec::from_iter(expected), "{other}");
    }
    let alive = |condition| format!("{ring} if=\"alive(watch) {condition}\"");
    let again = "use=bridge prompt=\"Ring again\" if=\"alive(watch) <= 1\"";
    assert_eq!(told(&alive("> 1"), again), [""; 0]);
    assert_eq!(told(&alive(">= 1"), again), [slip]);
}

#[test]
fn a_use_needs_something_that_is_found_and_kept() {
    let at_bridge = "use=bridge prompt=\"Ring the bell\" needs=rope";
    let start = "first/stages/crossing.kdl:3: needs=: 'rope'";
    let not_found = format!(
        "{start} is neither a key nor a document, so nobody finds it and has it from then on"
    );
    for (rope, slip) in [
        ("rope key at=\"tree_1\" title=\"A rope\"", None),
        ("rope document at=\"tree_1\" title=\"A rope\"", None),
        ("rope stash at=\"tree_1\"", Some(&not_found)),
        (
            "rope levers at=\"ford\" title=\"A rope\"",
            Some(&not_found),
        ),
        (
            "rope carried at=\"tree_1\" title=\"A rope\" carriers=\"humans\"",
            Some(&not_found),
        ),
    ] {
        let told = told(at_bridge, &format!("thing {rope}"));
        assert_eq!(told, Vec::from_iter(slip.cloned()), "{rope}");
    }
}

#[test]
fn a_crate_takes_no_words_and_no_hold_of_the_missions() {
    let points = "format 1
map \"meadow\"
point tree_1 x=0 y=0 z=0
point bridge x=5 y=0 z=0
crate box at=bridge
respawn-group meadow_start {
    tree_1
}
project \"valley/day\"
";
    let motions = "format 1\npose sit\nwork mend clip=\"sit_idle\" round=1 apart=1\n";
    let told = |values: &str| {
        let rule = format!("on use=box {values} {{\nhint \"Noon.\"\n}}");
        let files = [
            ("maps/meadow/points.kdl", points),
            ("shared/motions.kdl", motions),
            (
                "first/things.kdl",
                "format 1\nthing rope key at=\"tree_1\" title=\"A rope\"\n",
            ),
        ];
        broken_with("", &rule, &files)
    };
    assert_eq!(told(""), [""; 0]);
    let slip = |key| {
        vec![format!(
            "first/stages/crossing.kdl:3: {key}= at a crate: the use key there is the game's own resupply, and a rule only watches it"
        )]
    };
    for (value, key) in [
        ("prompt=\"Fill up\"", "prompt"),
        ("hold=3", "hold"),
        ("motion=mend", "motion"),
        ("needs=rope", "needs"),
    ] {
        assert_eq!(told(value), slip(key), "{key}");
    }
}

#[test]
fn a_rule_cannot_ask_for_the_use_key_at_a_lever() {
    let slip = "first/stages/crossing.kdl:3: use=bridge: a lever stands there, and the use key takes hold of it; a rule waits for the levers with on thrown=";
    let levers = "thing power levers at=\"bridge ford\" together=6 title=\"Switch\"";
    assert_eq!(told("use=bridge prompt=\"Ring the bell\"", levers), [slip]);
    assert_eq!(told("thrown=power", levers), [""; 0]);
}
