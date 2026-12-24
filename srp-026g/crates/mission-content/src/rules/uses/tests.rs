use crate::rules::tests::broken_with;

/// What is told of the event `on` line 3 of the stage, in a mission with these `things`.
fn told(event: &str, things: &str) -> Vec<String> {
    let rule = format!("on {event} {{\nhint \"The oven is hot.\"\n}}");
    let things = format!("format 1\n{things}\n");
    broken_with("", &rule, &[("first/things.kdl", &things)])
}

#[test]
fn a_use_of_a_point_says_what_it_does() {
    let slip = "first/stages/crossing.kdl:3: a use of the point 'bridge' needs prompt=, what players read there: prompt=\"Switch off the power\"";
    assert_eq!(told("use=bridge", ""), [slip]);
    assert_eq!(told("use=bridge prompt=\"Ring the bell\"", ""), [""; 0]);
    // The panel has a word of its own for these.
    assert_eq!(told("use=porter", ""), [""; 0]);
    let sack = "thing sack stash at=\"bridge\"";
    assert_eq!(told("use=sack", sack), [""; 0]);
}

#[test]
fn a_use_needs_something_that_is_found_and_has_a_title() {
    let at_bridge = "use=bridge prompt=\"Ring the bell\" needs=rope";
    let start = "first/stages/crossing.kdl:3: needs=: 'rope'";
    let not_found = format!(
        "{start} is neither a key nor a document, so nobody finds it and has it from then on"
    );
    let no_title =
        format!("{start} has no title=, and players without it read \"Needs: \" and its title");
    for (rope, slip) in [
        ("rope key at=\"tree_1\" title=\"A rope\"", None),
        ("rope document at=\"tree_1\" title=\"A rope\"", None),
        ("rope key at=\"tree_1\"", Some(&no_title)),
        ("rope document at=\"tree_1\"", Some(&no_title)),
        ("rope stash at=\"tree_1\"", Some(&not_found)),
        (
            "rope levers at=\"tree_1\" title=\"A rope\"",
            Some(&not_found),
        ),
        (
            "rope carried at=\"tree_1\" title=\"A rope\"",
            Some(&not_found),
        ),
    ] {
        let told = told(at_bridge, &format!("thing {rope}"));
        assert_eq!(told, Vec::from_iter(slip.cloned()), "{rope}");
    }
}
