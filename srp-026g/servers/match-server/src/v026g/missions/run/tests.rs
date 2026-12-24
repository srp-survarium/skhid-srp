use super::super::meadow::{Bell, drawn, name};
use super::{Run, Task};

#[test]
fn a_mission_starts_with_its_facts_as_written_and_no_task_shown() {
    let ring = "
    goal ring_it
    on enter=bank {
        add rung 1
    }
    on when=\"rung == 4\" {
        win
    }";
    let bell = Bell {
        head: "fact rung 2 min=0 max=4",
        tasks: "objective ring_it order=1 {\n    goal \"Ring the bell.\"\n}",
        stages: &[("ring", ring)],
    };
    let run = Run::begin(drawn(bell.compiled()), name("normal")).unwrap();
    let state = run.state();
    assert_eq!(state.stage, name("ring"));
    assert_eq!(state.facts[&name("rung")], 2);
    assert_eq!(state.tasks[&name("ring_it")], Task::Hidden);
}
