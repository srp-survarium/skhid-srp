use crate::rules::tests::broken_with;

const STAGE: &str = "first/stages/crossing.kdl:";
const THINGS: &str = "first/things.kdl:";

/// What is told of the mission with this rule in its stage from line 3 on and with these things.
fn told(rule: &str, things: &str) -> Vec<String> {
    let things = format!("format 1\n{things}\n");
    broken_with("", rule, &[("first/things.kdl", &things)])
}

fn reveal(step: &str) -> Vec<String> {
    let rule = format!("    on entered {{\n        {step}\n    }}");
    told(&rule, "thing chest stash at=\"bridge\"")
}

#[test]
fn a_circle_has_a_width() {
    let slip = "how wide is the circle of 'chest'? It needs within=, the metres from the circle's middle to its edge";
    assert_eq!(reveal("reveal chest area within=15"), [""; 0]);
    assert_eq!(reveal("reveal chest exact"), [""; 0]);
    assert_eq!(reveal("reveal chest area"), [format!("{STAGE}4: {slip}")]);
}

#[test]
fn a_width_is_of_a_circle() {
    let slip = "within= is the width of a circle, and here there is none. Take it out, or make it an area";
    assert_eq!(reveal("reveal chest exact within=15"), [format!("{STAGE}4: {slip}")]);
    let thing = "thing sack carried at=\"bridge\" carriers=\"humans\" shown=exact within=15";
    assert_eq!(told("", thing), [format!("{THINGS}2: {slip}")]);
}
