use super::asked;
use crate::sample;

/// The tests that nothing is left out stand on this one.
#[test]
fn a_line_or_a_value_that_nobody_asks_for_is_told() {
    let nodes = sample::every("objective");
    let block = sample::lines(&nodes, "objective");
    let missed = || asked::missed("objective");
    assert_eq!(
        missed(),
        ["objective: short", "objective: goal", "objective: text"]
    );
    let goal = block.once("goal");
    assert_eq!(
        missed(),
        ["objective: short", "objective: goal t", "objective: text"]
    );
    let _: String = goal.one("t");
    block.pass(&["text"]).for_each(drop);
    assert_eq!(missed(), ["objective: short"]);
}
