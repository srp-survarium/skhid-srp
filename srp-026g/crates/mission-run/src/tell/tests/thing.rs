//! The small line under the clock about a thing with lives, and its count on Tab's page.

use super::*;

const TASK: &str = "objective mind order=1 optional=#true {
    short \"Keep it\"
    goal \"Mind it.\"
}";

const THING: &str = "target bell at=\"tree\" title=\"The bell\" lives=2 task=mind";

fn shown(stage: &str) -> Show {
    let mut show = Show::of(Play::of(&Bell {
        tasks: TASK,
        things: THING,
        stages: &[("ring", stage)],
        ..Bell::default()
    }));
    show.wait_until(1);
    show.hears(3, "L en");
    show
}

/// The lines of the small line and of Tab's rows since this was last asked.
fn told(show: &mut Show) -> Vec<String> {
    let lines = show.lines();
    let lines = lines.lines().filter_map(|line| line.get(6..));
    lines.filter(|line| line.starts_with("L ") || line.starts_with("K ")).map(str::to_owned).collect()
}

fn work(show: &mut Show, second: u32, seconds_left: u64) {
    show.at_work = vec![(name("bell"), Duration::from_secs(seconds_left))];
    show.wait_until(second);
}

fn loses(show: &mut Show, second: u64) {
    show.at_work.clear();
    show.after(|play| play.happens(Duration::from_secs(second), Happening::Damaged(name("bell"))));
}

#[test]
fn a_thing_has_its_line_only_while_something_is_wrong_and_its_count_on_tab_all_the_time() {
    let mut show = shown(
        "
    on enter=bank {
        objective show mind
    }
    on destroyed=bell {
        objective failed mind
    }
    on enter=orchard {
        win
    }",
    );
    show.after(|play| play.enter(2, "bank"));
    assert_eq!(told(&mut show), ["K 0 0 1 2 2|Keep it|"], "whole and left alone: no line");
    work(&mut show, 3, 4);
    work(&mut show, 4, 3);
    assert_eq!(told(&mut show), ["L w|The bell loses a part in 4 s", "L w|The bell loses a part in 3 s"]);
    loses(&mut show, 5);
    assert_eq!(told(&mut show), ["L c|The bell: 1 / 2", "K 0 0 1 1 2|Keep it|"]);
    show.hears(3, "L en");
    assert_eq!(told(&mut show), ["L c|The bell: 1 / 2", "K 0 0 1 1 2|Keep it|"], "a panel that says its language again is told both");
    loses(&mut show, 6);
    assert_eq!(told(&mut show), ["L -|", "K 0 2 1 0 0|Keep it|"], "a destroyed thing has neither a line nor a count");
}

#[test]
fn the_present_goals_thing_has_its_count_all_the_time_until_the_mission_ends() {
    let mut show = shown(
        "
    goal mind
    on enter=orchard {
        win
    }",
    );
    assert_eq!(told(&mut show)[0], "L c|The bell: 2 / 2");
    work(&mut show, 2, 4);
    show.after(|play| play.enter(3, "orchard"));
    let told = told(&mut show);
    assert!(told.iter().any(|line| line == "L -|"), "the end takes the line away: {told:?}");
}

/// The rows of pins beside the goal's that were told since this was last asked.
fn pins(show: &mut Show) -> Vec<String> {
    let lines = show.lines();
    let rows = lines.lines().filter_map(|line| line.split_once(" I "));
    rows.map(|(_, row)| row.to_owned()).collect()
}

#[test]
fn a_kept_thing_has_a_pin_that_stands_out_while_a_man_works_at_it() {
    let mut show = shown(
        "
    on enter=bank {
        objective show mind
    }
    on destroyed=bell {
        objective failed mind
    }
    on enter=orchard {
        win
    }",
    );
    show.after(|play| play.enter(2, "bank"));
    let calm = pins(&mut show).pop().expect("the pin comes with the task");
    assert!(calm.ends_with('|') && !calm.starts_with(['!', '-']), "{calm}");
    work(&mut show, 3, 4);
    assert_eq!(pins(&mut show), [format!("!{calm}")]);
    show.at_work.clear();
    show.wait_until(4);
    assert_eq!(pins(&mut show), [calm], "stopped, it is as before");
    loses(&mut show, 5);
    loses(&mut show, 6);
    assert_eq!(pins(&mut show), ["-|"], "a destroyed thing has no pin");
}
