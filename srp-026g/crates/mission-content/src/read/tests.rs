use mission::Text;

use super::asked;
use crate::forms::StepKind;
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
    let _: Text = goal.one("t");
    block.pass(&["text"]).for_each(drop);
    assert_eq!(missed(), ["objective: short"]);
}

#[test]
fn only_a_line_of_the_steps_is_a_step() {
    let step = |block| {
        let line = sample::every(block);
        let line = line.into_iter().find(|line| line.word == "relation");
        let line = [line.unwrap()];
        sample::lines(&line, block).every().next().unwrap().step()
    };
    assert_eq!(step("steps"), Some(StepKind::Relation));
    assert_eq!(step("cast"), None);
}
