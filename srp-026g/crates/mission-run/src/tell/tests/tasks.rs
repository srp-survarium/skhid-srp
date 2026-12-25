//! The tasks on Tab's page and on the results screen.

use survarium::v026g::lobby::{Reason, TaskState};

use super::*;

const TASKS: &str = "objective bake order=1 count=1 counts=\"killed(baker)\" {
    short \"Bakers\"
    goal \"Bake.\"
    text \"{left:bake} baker to go.|{left:bake} bakers to go.\"
}
objective save order=2 optional=#true at-win=done {
    short \"The salt\"
    goal \"Save it.\"
}
objective mind order=3 optional=#true {
    short \"The rope\"
    goal \"Mind it.\"
}
objective quiet order=4 optional=#true at-win=done {
    goal \"Say nothing.\"
}";

const RING: &str = "
    on enter=bank {
        objective show bake
        objective show save
        objective show mind
        objective show quiet
    }
    on enter=orchard {
        objective failed mind why=\"The rope broke.\"
    }
    on enter=orchard again=0 if=\"killed(baker) == 1\" {
        win
    }";

/// The rows that were told since this was last asked.
fn rows(show: &mut Show) -> Vec<String> {
    let lines = show.lines();
    let rows = lines.lines().filter_map(|line| line.split_once(" K "));
    rows.map(|(_, row)| row.to_owned()).collect()
}

/// The baker is asked and lives, and `bank` has just shown every task.
fn shown() -> Show {
    let mut show = Show::of(Play::of(&Bell {
        tasks: TASKS,
        stages: &[("ring", RING)],
        ..Bell::default()
    }));
    show.wait_until(1);
    show.hears(3, "L en");
    show.lines();
    show.after(|play| play.enter(3, "bank"));
    show
}

#[test]
fn a_task_with_a_short_name_has_a_row_which_is_told_as_it_changes() {
    let mut show = shown();
    let all = ["0 0 0 0 1|Bakers|1 baker to go.", "3 0 1 0 0|The salt|", "1 0 1 0 0|The rope|"];
    assert_eq!(rows(&mut show), all);
    show.after(|play| play.enter(4, "orchard"));
    assert_eq!(rows(&mut show), ["1 2 1 0 0|The rope|"]);
    // The count is reached, which ticks its task.
    show.play.world.dead.push(name("baker"));
    show.wait_until(5);
    assert_eq!(rows(&mut show), ["0 1 0 1 1|Bakers|0 bakers to go."]);
    // A win ticks the optional task that is still open and says so.
    show.after(|play| play.enter(6, "orchard"));
    assert_eq!(rows(&mut show), ["3 1 1 0 0|The salt|"]);
    show.hears(3, "L en");
    assert_eq!(rows(&mut show).len(), 3, "a panel that says its language again is told every row");
}

#[test]
fn the_results_have_the_listed_tasks_with_their_count_and_why_one_failed() {
    let mut show = shown();
    show.after(|play| play.enter(4, "orchard"));
    let tasks = &show.teller.facts(3).unwrap().tasks;
    let titles: Vec<_> = tasks.iter().map(|task| task.title.as_str()).collect();
    assert_eq!(titles, ["Bakers", "The salt", "The rope"]);
    assert_eq!(tasks[0].counted.map(|(done, of)| (done, of.get())), Some((0, 1)));
    assert_eq!((tasks[0].optional, tasks[1].optional), (false, true));
    assert_eq!(tasks[2].state, TaskState::Failed);
    assert_eq!(tasks[2].why, Reason::Told("The rope broke.".to_owned()));
}
