use std::time::Duration;

use mission::story::{Deed, Happening};
use mission::{Speaker, Spot, Text};

use super::super::meadow::{Bell, Play, name};
use super::{End, Happened, Task};

/// The lines of a head for these facts, each from 0 to 9.
fn facts(names: &[&str]) -> String {
    let lines = names
        .iter()
        .map(|name| format!("fact {name} 0 min=0 max=9\n"));
    lines.collect()
}

fn play(facts: &str, stages: &[(&str, &str)]) -> Play {
    Play::of(&Bell {
        head: facts,
        stages,
        ..Bell::default()
    })
}

fn text(written: &str) -> Text {
    Text::read(written).unwrap()
}

/// The bell's own task, for the stages that have it as their goal.
const TASK: &str = "objective ring_it order=1 {\n    goal \"Ring the bell.\"\n}";

#[test]
fn a_rule_fires_once_and_one_with_again_each_time_but_no_sooner() {
    let ring = "
    on enter=bank {
        add once 1
    }
    on enter=bank again=0 {
        add always 1
    }
    on enter=bank again=5 {
        add spaced 1
    }
    on enter=orchard if=\"once == 1 and always == 4 and spaced == 2\" {
        win
    }";
    let names = ["once", "always", "spaced"];
    let mut play = play(&facts(&names), &[("ring", ring)]);
    for second in [1, 2, 5] {
        play.enter(second, "bank");
    }
    assert_eq!(names.map(|fact| play.fact(fact)), [1, 3, 1]);
    play.enter(6, "bank");
    play.enter(7, "orchard");
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn a_rule_whose_condition_did_not_hold_has_not_fired() {
    let ring = "
    on enter=orchard {
        set rope 1
    }
    on enter=bank if=\"rope == 1\" {
        win
    }";
    let mut play = play(&facts(&["rope"]), &[("ring", ring)]);
    play.enter(1, "bank");
    play.enter(2, "orchard");
    assert_eq!(play.run.state().end, None);
    play.enter(3, "bank");
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn all_rules_of_an_event_fire_from_top_to_bottom_and_then_the_stage_changes() {
    let ring = "
    on enter=bank {
        add rung 1
        goto rest
        add rung 1
    }
    on enter=bank if=\"rung == 2\" {
        add rung 1
    }";
    let rest = "
    on enter=orchard if=\"rung == 3\" {
        win
    }";
    let mut play = play(&facts(&["rung"]), &[("ring", ring), ("rest", rest)]);
    play.enter(1, "bank");
    let told = "    0.0 stage ring
    1.0   rule ring:3
    1.0     rung = 1
    1.0     rung = 2
    1.0   rule ring:8
    1.0     rung = 3
    1.0 stage rest
";
    assert_eq!(play.timeline(), told);
}

#[test]
fn of_two_rules_that_lead_somewhere_the_last_one_counts() {
    let ring = "
    on enter=bank if=\"rung == 0\" {
        add rung 1
        goto left
    }
    on enter=bank if=\"rung == 1\" {
        goto right
    }";
    let ends = "
    on enter=orchard {
        win
    }";
    let stages = [("ring", ring), ("left", ends), ("right", ends)];
    let mut play = play(&facts(&["rung"]), &stages);
    play.enter(1, "bank");
    assert_eq!(play.run.state().stage, name("right"));
}

#[test]
fn what_came_in_a_round_is_taken_by_its_time_and_a_clock_before_a_happening() {
    let ring = "
    on entered {
        timer toll 1
    }
    on enter=bank {
        add rung 1
    }
    on enter=orchard again=0 {
        add rung 1
    }
    on timer=toll {
        add rung 1
    }
    on when=\"rung == 9\" {
        win
    }";
    let mut play = play(&facts(&["rung"]), &[("ring", ring)]);
    let enters = |millis: u64, area: &str| Happened {
        at: Duration::from_millis(millis),
        what: Happening::Enter(name(area)),
    };
    let happened = vec![
        enters(1000, "orchard"),
        enters(1000, "bank"),
        enters(900, "orchard"),
    ];
    play.round(Duration::from_secs(1), happened);
    let told = "    0.0 stage ring
    0.0   rule ring:3
    0.9   rule ring:9
    0.9     rung = 1
    1.0   rule ring:12
    1.0     rung = 2
    1.0   rule ring:6
    1.0     rung = 3
    1.0   rule ring:9
    1.0     rung = 4
";
    assert_eq!(play.timeline(), told);
}

#[test]
fn a_stage_that_begins_again_has_fresh_rules() {
    let use_of = |second, point: &str| Happened {
        at: Duration::from_secs(second),
        what: Happening::Use {
            spot: Spot::Point(name(point)),
            hold: None,
        },
    };
    let ring = "
    on use=bridge prompt=\"Ring\" {
        goto rest
    }";
    let rest = "
    on use=bridge prompt=\"Ring\" {
        goto ring
    }
    on use=tree prompt=\"Ring\" {
        win
    }";
    let mut play = play("", &[("ring", ring), ("rest", rest)]);
    let uses = [(1, "bridge"), (2, "bridge"), (3, "bridge"), (4, "tree")];
    let uses = uses.map(|(second, point)| use_of(second, point));
    play.round(Duration::from_secs(4), uses.to_vec());
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn stages_that_lead_to_each_other_for_ever_stop_until_the_next_round() {
    let ring = "
    on enter=bank {
        goto left
    }
    on enter=orchard {
        win
    }";
    let left = "
    on entered {
        goto right
    }";
    let right = "
    on entered {
        goto left
    }
    on enter=orchard {
        goto ring
    }";
    let mut play = play("", &[("ring", ring), ("left", left), ("right", right)]);
    play.enter(1, "bank");
    let told = play.timeline();
    let changes =
        told.matches("1.0 stage left\n").count() + told.matches("1.0 stage right\n").count();
    assert_eq!(changes, 8);
    assert!(told.ends_with("stage left does not begin: too many changes in one round\n"));
}

#[test]
fn a_clock_that_is_started_anew_runs_out_once() {
    let ring = "
    on entered {
        cancel toll
        timer toll 3
        timer toll 4
        timer stopped 5
        timer over 12
        cancel stopped
    }
    on timer=toll again=0 {
        add rung 1
    }
    on timer=stopped {
        fail \"A stopped clock rang.\"
    }
    on timer=over if=\"rung == 1\" {
        win
    }";
    let mut play = play(&facts(&["rung"]), &[("ring", ring)]);
    play.wait_until(12);
    let told = "    0.0 stage ring
    0.0   rule ring:3
    4.0   rule ring:11
    4.0     rung = 1
   12.0   rule ring:17
   12.0 won
";
    assert_eq!(play.timeline(), told);
    assert_eq!(play.run.state().time, Duration::from_secs(12));
}

#[test]
fn a_clock_that_was_started_anew_just_before_it_would_run_out_goes_on() {
    let ring = "
    on entered {
        timer toll 1
    }
    on enter=bank {
        timer toll 5
    }
    on timer=toll {
        win
    }";
    let mut play = play("", &[("ring", ring)]);
    let enters = Happened {
        at: Duration::from_millis(950),
        what: Happening::Enter(name("bank")),
    };
    play.round(Duration::from_secs(1), vec![enters]);
    play.wait_until(5);
    assert_eq!(play.run.state().end, None);
    play.wait_until(6);
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn a_clock_ends_with_its_stage() {
    let ring = "
    on entered {
        timer toll 5
    }
    on timer=toll {
        fail \"Too late.\"
    }
    on enter=bank {
        goto rest
    }";
    let rest = "
    on enter=orchard {
        timer toll 5
    }
    on timer=toll {
        win
    }";
    let mut play = play("", &[("ring", ring), ("rest", rest)]);
    play.enter(1, "bank");
    play.wait_until(9);
    assert_eq!(play.run.state().end, None);
    play.enter(10, "orchard");
    play.wait_until(15);
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn a_fact_stays_in_its_range() {
    let ring = "
    on enter=bank again=0 {
        add rung 2
    }
    on enter=orchard {
        add rung -3
    }
    on when=\"rung == 1\" {
        win
    }";
    let mut play = play("fact rung 0 min=0 max=3", &[("ring", ring)]);
    for (second, area, rung) in [
        (1, "bank", 2),
        (2, "orchard", 0),
        (3, "bank", 2),
        (4, "bank", 3),
    ] {
        play.enter(second, area);
        assert_eq!(play.fact("rung"), rung, "at {second}");
    }
}

#[test]
fn the_end_ticks_the_task_of_the_present_goal() {
    let ring = "
    goal ring_it
    on enter=bank {
        win
    }
    on enter=orchard {
        fail \"The bell fell.\"
    }
    on entered {
        timer toll 30
    }
    on timer=toll {
        hint \"It hangs at the bridge.\"
    }";
    let told = |task: &str, end: &str| format!("    1.0     ring_it {task}\n    1.0 {end}\n");
    for (area, end) in [
        ("bank", told("done", "won")),
        ("orchard", told("failed", "lost: The bell fell.")),
    ] {
        let mut play = Play::of(&Bell {
            tasks: TASK,
            stages: &[("ring", ring)],
            ..Bell::default()
        });
        play.enter(1, area);
        assert!(play.timeline().ends_with(&end), "{}", play.timeline());
        play.enter(2, "bank");
        play.wait_until(40);
        assert!(play.round.deeds.is_empty());
        assert!(play.timeline().ends_with(&end), "{}", play.timeline());
    }
}

#[test]
fn a_task_that_was_done_is_not_lost_with_the_mission() {
    let ring = "
    goal ring_it
    on enter=bank if=\"done(ring_it) == 1\" {
        win
    }
    on enter=bank {
        objective done ring_it
    }
    on enter=orchard {
        fail \"The bell fell.\"
    }";
    let mut play = Play::of(&Bell {
        tasks: TASK,
        stages: &[("ring", ring)],
        ..Bell::default()
    });
    assert_eq!(play.run.state().tasks[&name("ring_it")], Task::Open);
    play.enter(1, "bank");
    let why = Text::read("The bell fell.").unwrap();
    assert_eq!(play.run.state().end, None);
    play.enter(2, "orchard");
    assert_eq!(play.run.state().end, Some(End::Lost(why)));
    assert_eq!(play.run.state().tasks[&name("ring_it")], Task::Done);
}

#[test]
fn what_others_are_to_do_comes_in_the_order_of_the_steps() {
    let ring = "
    on enter=bank {
        say baker \"Mind the rope.\"
        hint \"It hangs at the bridge.\"
        win
    }";
    let mut play = play("", &[("ring", ring)]);
    play.enter(1, "bank");
    let say = Deed::Say {
        speaker: Speaker::Character(name("baker")),
        line: text("Mind the rope."),
    };
    let hint = Deed::Hint(text("It hangs at the bridge."));
    assert_eq!(play.round.deeds, [say, hint]);
}
