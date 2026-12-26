use std::time::Duration;

use mission::encounter::OrderWay;
use mission::condition::Condition;
use mission::story::{Deed, Happening, Step, Treats};
use mission::cast::People;
use mission::words::{Alert, Relation};
use mission::{DeadEnd, Played, Seconds, Speaker, Spot, Text, Who};

use super::super::meadow::{WAY_OUT, self, Bell, Meadow, Play, drawn, name};
use super::{End, Happened, Loss, NoStage, Plan, Round, Run, Task};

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
fn a_mission_begins_in_its_first_stage_or_not_at_all() {
    let win = "
    on enter=orchard {
        win
    }";
    let ring = "
    on enter=bank {
        goto rest
    }";
    let stages = &[("ring", ring), ("rest", win)];
    let bell = Bell {
        stages,
        ..Bell::default()
    };
    assert_eq!(Play::of(&bell).run.state().stage, name("ring"));
    let mut mission = bell.compiled();
    mission.head.stages.clear();
    let begun = Run::begin(drawn(mission), &Meadow::default());
    assert_eq!(begun.err(), Some(NoStage));
}

/// He dies as the players come to the bank, where they would win: what the story's rules say comes first.
#[test]
fn a_character_whom_the_mission_does_not_outlive_loses_it_in_its_own_words() {
    let ring = "
    on enter=bank {
        win
    }";
    let why = text("The baker is dead.");
    let begun = || {
        let bell = Bell {
            stages: &[("ring", ring)],
            ..Bell::default()
        };
        let mut mission = bell.compiled();
        let villagers = mission.cast.groups.get_mut(&name("villagers")).unwrap();
        let People::Character(baker) = &mut villagers.people[0] else {
            panic!("the baker is the first of them");
        };
        baker.needed = Some(DeadEnd::Fail(why.clone()));
        Play::begin(mission)
    };
    let mut play = begun();
    play.wait_until(1);
    assert_eq!(play.run.state().end, None);
    play.world.dead.push(name("baker"));
    play.wait_until(2);
    assert_eq!(play.run.state().end, Some(End::Lost(Loss::Told(why.clone()))));

    let mut play = begun();
    play.world.dead.push(name("baker"));
    play.enter(1, "bank");
    assert_eq!(play.run.state().end, Some(End::Won));
}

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
        what: Happening::Enter { area: name(area), who: Who::Humans },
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
        what: Happening::Enter { area: name("bank"), who: Who::Humans },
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
    assert_eq!(play.run.state().end, Some(End::Lost(Loss::Told(why))));
    assert_eq!(play.run.state().tasks[&name("ring_it")], Task::Done);
}

/// The villagers have four men to count on, and then three.
#[test]
fn a_group_does_the_tasks_that_are_open_once_the_story_has_begun_its_encounter() {
    let ring = "
    on enter=orchard {
        encounter defence
    }
    on enter=bank {
        win
    }";
    let mut play = Play::of(&Bell {
        stages: &[("ring", ring)],
        encounter: Some(("defence", meadow::PLANS)),
        ..Bell::default()
    });
    play.world.counted = 4;
    let open = |play: &Play| {
        let plans = play.run.plans(&play.world).into_iter();
        let of = |plan: Plan| (plan.group.to_string(), plan.tasks.into_iter().map(|task| task.name.to_string()).collect::<Vec<_>>());
        plans.map(of).collect::<Vec<_>>()
    };
    let does = |tasks: &[&str]| vec![("villagers".to_owned(), tasks.iter().map(|&task| task.to_owned()).collect::<Vec<_>>())];
    play.wait_until(1);
    assert_eq!(open(&play), []);
    play.enter(2, "orchard");
    assert_eq!(open(&play), does(&["posts"]));
    play.world.alert = Some(Alert::Fighting);
    assert_eq!(open(&play), does(&["out", "posts"]));
    play.world.counted = 3;
    assert_eq!(open(&play), does(&["in", "posts"]));
}

/// The villagers attack, until they count on fewer than four: then they do not for 20 s, and do again, for a death holds for good.
#[test]
fn a_group_that_is_broken_does_not_attack_for_so_long() {
    let ring = "
    on enter=orchard {
        encounter defence
    }
    on enter=bank {
        win
    }";
    let plan = "
    task posts prio=1 {
        man site=mill
    }
    task out prio=3 {
        attack area=bank
    }
    task after prio=2 {
        attack target=humans
    }
    broken when=\"counted(villagers) < 4\" for=20";
    let mut play = Play::of(&Bell { stages: &[("ring", ring)], encounter: Some(("defence", plan)), ..Bell::default() });
    let open = |play: &Play| play.run.plans(&play.world)[0].tasks.iter().map(|task| task.name.to_string()).collect::<Vec<_>>();
    play.world.counted = 4;
    play.enter(1, "orchard");
    assert_eq!(open(&play), ["out", "after", "posts"]);
    play.world.counted = 3;
    play.wait_until(10);
    assert_eq!(open(&play), ["posts"]);
    // It broke at the first round after the loss, just after the first second.
    play.wait_until(21);
    assert_eq!(open(&play), ["posts"]);
    play.wait_until(22);
    assert_eq!(open(&play), ["out", "after", "posts"]);
}

#[test]
fn an_order_back_does_what_it_says_of_the_way_it_went() {
    let ring = "
    on enter=orchard {
        encounter defence
    }
    on enter=bank {
        win
    }";
    let told = |done: &str, way| {
        let plan = format!(
            "
    task posts prio=1 {{
        man site=mill
    }}
    retreat to=bank
    order-back {{
        {done} {{
            hint \"They go back.\"
        }}
    }}"
        );
        let mut play = Play::of(&Bell { stages: &[("ring", ring)], encounter: Some(("defence", &plan)), ..Bell::default() });
        play.enter(1, "orchard");
        let of_another = play.run.ordered_back(&name("nobody"), way, Duration::from_secs(2), &play.world);
        assert_eq!(of_another, Round::default());
        play.run.ordered_back(&name("villagers"), way, Duration::from_secs(2), &play.world) != Round::default()
    };
    let ways = [OrderWay::Radio, OrderWay::Shout];
    for (done, fires) in [("done", [true, true]), ("done by=radio", [true, false]), ("done by=shout", [false, true])] {
        assert_eq!(ways.map(|way| told(done, way)), fires, "{done}");
    }
}

#[test]
fn a_call_for_help_is_made_once_and_does_what_it_says() {
    let ring = "
    on enter=orchard {
        encounter defence
    }
    on enter=bank {
        win
    }";
    let plan = "
    task posts prio=1 {
        man site=mill
    }
    task caller prio=2 count=1 {
        call-help at=bridge seconds=6
        done {
            hint \"They have called.\"
        }
    }";
    let mut play = Play::of(&Bell { stages: &[("ring", ring)], encounter: Some(("defence", plan)), ..Bell::default() });
    let open = |play: &Play| play.run.plans(&play.world)[0].tasks.iter().map(|task| task.name.to_string()).collect::<Vec<_>>();
    play.enter(1, "orchard");
    assert_eq!(open(&play), ["caller", "posts"]);
    let call = |play: &mut Play| play.run.help_called(&name("villagers"), Duration::from_secs(2), &play.world);
    assert_ne!(call(&mut play), Round::default());
    assert_eq!(open(&play), ["posts"]);
    assert_eq!(call(&mut play), Round::default());
}

#[test]
fn a_radio_works_until_a_step_cuts_it() {
    let ring = "
    on enter=orchard again=0 if=\"radio(mill) == 1\" {
        add rung 1
    }
    on enter=bank {
        cut-radio mill
        cut-radio mill
    }
    on enter=bank if=\"rung == 2\" {
        win
    }";
    let mut play = play(&facts(&["rung"]), &[("ring", ring)]);
    play.enter(1, "orchard");
    play.enter(2, "bank");
    play.enter(3, "orchard");
    assert_eq!(play.fact("rung"), 1);
    assert_eq!(play.timeline().matches("the radio of mill is dead").count(), 1);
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
    let say = Deed::Say { speaker: Speaker::Character(name("baker")), line: text("Mind the rope."), gesture: None, shares: Vec::new(), low: false };
    let hint = Deed::Hint(text("It hangs at the bridge."));
    assert_eq!(play.round.deeds, [say, hint]);
}

#[test]
fn only_a_rule_that_fires_once_looks_back_and_not_with_from_now() {
    let ring = "
    on enter=bank {
        goto rest
    }";
    let rest = "
    on enter=bank if=\"looks_back == 1\" {
        add the_next_time 1
    }
    on enter=bank {
        add looks_back 1
    }
    on enter=bank from-now=#true {
        add from_now 1
    }
    on enter=bank again=0 {
        add again 1
    }
    on when=\"the_next_time == 1 and from_now == 1 and again == 2\" {
        win
    }";
    let names = ["looks_back", "the_next_time", "from_now", "again"];
    let mut play = play(&facts(&names), &[("ring", ring), ("rest", rest)]);
    play.enter(1, "bank");
    assert_eq!(names.map(|fact| play.fact(fact)), [1, 0, 0, 0]);
    play.enter(2, "bank");
    assert_eq!(names.map(|fact| play.fact(fact)), [1, 1, 1, 1]);
}

#[test]
fn a_condition_that_held_in_a_stage_counts_anew_in_the_next() {
    let ring = "
    on when=\"visits == 1 and rung == 1\" {
        goto rest
    }
    on when=\"visits == 2 and rung == 2\" {
        win
    }
    on entered {
        add visits 1
    }
    on enter=bank {
        add rung 1
    }";
    let rest = "
    on when=\"rung == 1\" {
        goto ring
    }";
    let names = ["visits", "rung"];
    let mut play = play(&facts(&names), &[("ring", ring), ("rest", rest)]);
    play.enter(1, "bank");
    play.wait_until(2);
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn a_condition_fires_its_rule_as_it_becomes_true_and_not_while_it_stays_so() {
    let ring = "
    on enter=bank again=0 {
        add lamps 1
    }
    on enter=orchard again=0 {
        add lamps -1
    }
    on when=\"lamps >= 1\" again=0 {
        add lit 1
    }
    on when=\"lamps == 0\" from-now=#true {
        add dark 1
    }
    on when=\"lit == 9 and dark == 1\" {
        win
    }";
    let mut play = play(&facts(&["lamps", "lit", "dark"]), &[("ring", ring)]);
    for (second, area, lit, dark) in [
        (1, "bank", 1, 0),
        (2, "bank", 1, 0),
        (3, "orchard", 1, 0),
        (4, "orchard", 1, 1),
        (5, "bank", 2, 1),
    ] {
        play.enter(second, area);
        let so_far = ["lit", "dark"].map(|fact| play.fact(fact));
        assert_eq!(so_far, [lit, dark], "at {second}");
    }
}

#[test]
fn a_story_that_stands_still_is_told_each_time_until_it_moves() {
    let walk = "
    on enter=bank {
        goto ring
    }";
    let ring = "
    goal ring_it
    on no-progress=120 again=120 {
        hint \"The bell hangs at the bridge.\"
    }
    on enter=orchard {
        objective done ring_it
    }
    on enter=bank from-now=#true {
        win
    }";
    let mut play = Play::of(&Bell {
        tasks: TASK,
        stages: &[("walk", walk), ("ring", ring)],
        ..Bell::default()
    });
    play.enter(10, "bank");
    play.wait_until(129);
    play.round(Duration::from_millis(130_090), Vec::new());
    play.wait_until(259);
    play.enter(260, "orchard");
    play.wait_until(381);
    let told = "    0.0 stage walk
   10.0   rule walk:3
   10.0 stage ring
   10.0     ring_it open
  130.0   rule ring:4
  250.0   rule ring:4
  260.0   rule ring:7
  260.0     ring_it done
  380.0   rule ring:4
";
    assert_eq!(play.timeline(), told);
    let hint = Deed::Hint(text("The bell hangs at the bridge."));
    assert_eq!(play.round.deeds, vec![hint; 3]);
}

#[test]
fn a_mission_is_lost_when_none_of_two_players_stands_and_not_when_one_player_is_down() {
    let ring = "
    goal ring_it
    on enter=bank {
        win
    }";
    for (squad, lost) in [((2, 1), false), ((1, 0), false), ((2, 0), true), ((3, 0), true)] {
        let mut play = Play::of(&Bell {
            tasks: TASK,
            stages: &[("ring", ring)],
            ..Bell::default()
        });
        play.world.squad = squad;
        play.wait_until(10);
        assert_eq!(play.run.state().end, lost.then_some(End::Lost(Loss::SquadDown)), "{squad:?}");
    }
}

#[test]
fn a_mission_is_lost_at_its_time_limit() {
    let ring = "
    goal ring_it
    on enter=bank {
        win
    }";
    let mut play = Play::of(&Bell {
        tasks: TASK,
        stages: &[("ring", ring)],
        ..Bell::default()
    });
    play.wait_until(599);
    assert_eq!(play.run.state().end, None);
    play.wait_until(600);
    assert_eq!(play.run.state().end, Some(End::Lost(Loss::TimeLimit)));
    assert_eq!(play.run.state().tasks[&name("ring_it")], Task::Failed);
}

#[test]
fn a_win_in_the_last_round_counts() {
    let ring = "
    on enter=bank {
        win
    }";
    let mut by_a_player = play("", &[("ring", ring)]);
    by_a_player.enter(600, "bank");
    assert_eq!(by_a_player.run.state().end, Some(End::Won));

    let ring = "
    on no-progress=600 {
        win
    }";
    let mut by_itself = play("", &[("ring", ring)]);
    by_itself.wait_until(600);
    assert_eq!(by_itself.run.state().end, Some(End::Won));
}

#[test]
fn a_stage_that_its_first_rules_leave_does_not_look_back() {
    let ring = "
    on enter=bank {
        add rung 1
        goto passed
    }";
    let passed = "
    on entered {
        goto rest
    }
    on when=\"rung == 1\" {
        add rung 1
    }";
    let rest = "
    on when=\"rung == 2\" {
        win
    }";
    let stages = [("ring", ring), ("passed", passed), ("rest", rest)];
    let mut play = play(&facts(&["rung"]), &stages);
    play.enter(1, "bank");
    assert_eq!(play.run.state().stage, name("rest"));
    assert_eq!(play.fact("rung"), 1);
}

#[test]
fn nothing_comes_by_itself_after_the_end() {
    let ring = "
    on enter=bank {
        add rung 1
        win
    }
    on when=\"rung == 1\" {
        hint \"It rang.\"
    }
    on no-progress=30 {
        hint \"It hangs at the bridge.\"
    }";
    let mut play = play(&facts(&["rung"]), &[("ring", ring)]);
    play.enter(1, "bank");
    play.wait_until(700);
    assert!(play.round.deeds.is_empty());
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn a_whole_mission_is_played_to_its_end() {
    let mut play = meadow::whole();
    play.wait_until(29);
    play.enter(30, "bank");
    let chat = Played::Talk(name("chat"));
    play.run.talk_ends(&name("chat"));
    play.happens(Duration::from_secs(41), Happening::Done(chat));
    let use_of_the_bell = Happening::Use {
        spot: Spot::Point(name("bridge")),
        hold: Some(Seconds(2.0)),
    };
    play.happens(Duration::from_secs(50), use_of_the_bell);
    let told = "    0.0 stage walk
    0.0     find_baker open
    0.0   rule walk:4
   25.0   rule walk:7
   30.0   rule walk:11
   30.0 stage ask
   30.0   rule ask:3
   30.0     find_baker done
   41.0   rule ask:10
   41.0 stage ring
   41.0     ring_it open
   41.0   rule ring:4, already so
   50.0   rule ring:7
   50.0     ring_it done
   50.0 won
";
    assert_eq!(play.timeline(), told);
    let baker = || Speaker::Character(name("baker"));
    let say = |speaker, line| Deed::Say { speaker, line: text(line), gesture: None, shares: Vec::new(), low: false };
    let deeds = [
        Deed::Hint(text("He waits at the bridge.")),
        say(baker(), "Over here!"),
        Deed::Talk(name("chat")),
        say(baker(), "Mind the rope."),
        say(Speaker::Radio, "Well rung."),
    ];
    assert_eq!(play.round.deeds, deeds);
}

/// Each "if" is asked as the story comes to it: what the one before it has changed counts.
#[test]
fn a_rule_takes_the_steps_of_the_side_that_holds() {
    let ring = "
    on entered {
        if \"rung == 0\" {
            add rung 1
        }
        else {
            add rung 4
        }
        if \"rung == 0\" {
            add rung 2
        }
        else {
            add rung 3
        }
        if \"rung == 0\" {
            set rung 9
        }
    }
    on enter=orchard {
        win
    }";
    let play = Play::of(&Bell { head: "fact rung 0 min=0 max=9", stages: &[("ring", ring)], ..Bell::default() });
    assert_eq!(play.fact("rung"), 4);
}

/// The checker refuses a second end; a mission that had one all the same ends by the first.
#[test]
fn a_rule_is_led_by_its_first_end() {
    let ring = "
    on entered {
        win
    }";
    let mut mission = Bell { stages: &[("ring", ring)], ..Bell::default() }.compiled();
    let rule = &mut mission.stages.get_mut(&name("ring")).unwrap().rules[0];
    rule.steps.push(Step::Goto(name("ring")));
    let play = Play::begin(mission);
    assert_eq!(play.run.state().end, Some(End::Won));
}

/// A rule that fires once with "if=" waits for a time when it holds; one whose "if" stands inside is spent all the same.
#[test]
fn an_if_inside_a_rule_that_fires_once_spends_it() {
    let ring = "
    on enter=orchard if=\"rung == 5\" {
        add rung 1
    }
    on enter=orchard {
        if \"rung == 5\" {
            add rung 2
        }
    }
    on enter=bank {
        set rung 5
    }
    on use=tree prompt=\"Ring\" {
        win
    }";
    let mut play = Play::of(&Bell { head: "fact rung 0 min=0 max=9", stages: &[("ring", ring)], ..Bell::default() });
    for (second, area) in [(1, "orchard"), (2, "bank"), (3, "orchard")] {
        play.happens(Duration::from_secs(second), Happening::Enter { area: name(area), who: Who::Humans });
    }
    assert_eq!(play.fact("rung"), 6);
}

/// A thing with two lives that the players mend: a wreck takes one and the last destroys it, for good; a mending gives one
/// back, never more than it had, and the key offers it only while a life is missing.
#[test]
fn a_targets_lives_go_and_come_back_and_the_last_destroys_it_for_good() {
    let ring = "
    on damaged=bell again=0 if=\"lives(bell) >= 1\" {
        add hits 1
    }
    on mended=bell again=0 {
        add mends 1
    }
    on destroyed=bell {
        add gone 1
    }
    on enter=bank if=\"hits == 9 and mends == 9 and gone == 9\" {
        win
    }";
    let bell = Bell {
        head: &facts(&["hits", "mends", "gone"]),
        things: "target bell at=\"tree\" title=\"The bell\" lives=2 mend=5",
        stages: &[("ring", ring)],
        ..Bell::default()
    };
    let mut play = Play::of(&bell);
    let left = |play: &Play| play.run.state().lives[&name("bell")];
    let mendable = |play: &Play| play.run.uses(play.run.state().time, &play.world).iter().any(|one| matches!(one.does, super::UseDoes::Mends(_)));
    let at = Duration::from_secs;
    assert_eq!((left(&play), mendable(&play)), (2, false), "whole");
    // Nothing is mended while it is whole.
    play.happens(at(1), Happening::Mended(name("bell")));
    assert_eq!((left(&play), play.fact("mends")), (2, 0));
    play.happens(at(2), Happening::Damaged(name("bell")));
    assert_eq!((left(&play), play.fact("hits"), mendable(&play)), (1, 1, true));
    play.happens(at(3), Happening::Mended(name("bell")));
    assert_eq!((left(&play), play.fact("mends"), mendable(&play)), (2, 1, false));
    for second in [4, 5, 6] {
        play.happens(at(second), Happening::Damaged(name("bell")));
    }
    // The second of them destroyed it: the third takes nothing, and nobody mends it.
    assert_eq!((left(&play), play.fact("hits"), play.fact("gone"), mendable(&play)), (0, 2, 1, false));
    play.happens(at(7), Happening::Mended(name("bell")));
    assert_eq!((left(&play), play.fact("mends"), play.fact("gone")), (0, 1, 1));
}

/// Fire takes a life for each equal share of the points, however they come; what is short of one stays, also through a
/// mending, and a checkpoint keeps it.
#[test]
fn the_points_of_fire_take_a_life_for_each_full_share_and_the_rest_stays() {
    let ring = "
    on destroyed=bell {
        win
    }";
    let bell = Bell {
        things: "target bell at=\"tree\" title=\"The bell\" lives=3 hurt-by=both life=900 mend=5 model=drum",
        stages: &[("ring", ring)],
        ..Bell::default()
    };
    let mut play = Play::of(&bell);
    let bell = name("bell");
    let left = |play: &Play| play.run.state().lives[&name("bell")];
    assert_eq!(play.run.take_fire(&bell, 299), 0);
    assert_eq!(play.run.take_fire(&bell, 1), 1);
    play.happens(Duration::from_secs(1), Happening::Damaged(bell.clone()));
    assert_eq!(left(&play), 2);
    assert_eq!(play.run.take_fire(&bell, 200), 0);
    let kept = play.run.state().as_kept(Duration::from_secs(2), None);
    play.happens(Duration::from_secs(3), Happening::Mended(bell.clone()));
    assert_eq!(left(&play), 3);
    assert_eq!(play.run.take_fire(&bell, 100), 1, "what was short of a life stayed through the mending");
    // Back to the checkpoint: the 200 points are there again, and no more.
    play.run.put_back(kept);
    assert_eq!(play.run.take_fire(&bell, 99), 0);
    assert_eq!(play.run.take_fire(&bell, 1), 1);
    assert_eq!(play.run.take_fire(&bell, 5_000), 2, "never more lives than are left");
}

#[test]
fn no_fire_takes_a_life_of_what_only_work_hurts() {
    let ring = "
    on destroyed=bell {
        win
    }";
    let bell = Bell {
        things: "target bell at=\"tree\" title=\"The bell\" lives=2",
        stages: &[("ring", ring)],
        ..Bell::default()
    };
    assert_eq!(Play::of(&bell).run.take_fire(&name("bell"), 60_000), 0);
}

/// A mission of these stages with this many restarts, played by two players who both stand.
fn restartable(restarts: i64, facts: &str, stages: &[(&str, &str)]) -> Play {
    let bell = Bell {
        head: facts,
        stages,
        ..Bell::default()
    };
    let mut mission = bell.compiled();
    mission.head.restarts = restarts;
    let mut play = Play::begin(mission);
    play.world.squad = (2, 2);
    play
}

#[test]
fn a_step_switches_fires_and_smokes_and_a_restart_switches_them_back() {
    let ring = "
    on entered {
        checkpoint ford at=meadow_start
    }
    on enter=bank {
        switch blaze off
        switch flare on
    }
    on enter=orchard {
        win
    }";
    let things = "effect blaze fire at=bridge on=#true\neffect flare smoke at=bridge";
    let bell = Bell { things, stages: &[("ring", ring)], ..Bell::default() };
    let mut mission = bell.compiled();
    mission.head.restarts = 1;
    let mut play = Play::begin(mission);
    play.world.squad = (2, 2);
    let are_on = |play: &Play| play.run.effects().map(|(_, _, on)| on).collect::<Vec<_>>();
    assert_eq!(are_on(&play), [true, false], "as their lines say");
    let kept = play.round.checkpoint.take().expect("the stage's checkpoint").kept;

    play.enter(2, "bank");
    assert_eq!(are_on(&play), [false, true]);

    play.run.put_back(kept);
    assert_eq!(are_on(&play), [true, false]);
}

#[test]
fn a_restart_goes_back_to_the_stage_as_it_began_and_the_last_one_loses_the_mission() {
    let ring = "
    on entered {
        checkpoint ford at=meadow_start
        add a 1
    }
    on enter=bank {
        add b 1
    }
    on enter=orchard if=\"a < 9 and b < 9\" {
        win
    }";
    let mut play = restartable(1, &facts(&["a", "b"]), &[("ring", ring)]);
    let kept = play.round.checkpoint.take().expect("the stage's checkpoint").kept;
    assert_eq!((kept.facts[&name("a")], play.fact("a")), (0, 1), "what stands behind it is not in what it keeps");

    play.enter(2, "bank");
    play.world.squad = (2, 0);
    play.wait_until(3);
    assert_eq!((play.round.restart.take(), &play.run.state().end), (Some(Loss::SquadDown), &None));

    play.run.put_back(kept.clone());
    play.world.inside.clear();
    let again = play.run.resume(&play.world);
    assert_eq!((play.fact("a"), play.fact("b"), play.run.state().restarts_used), (1, 0, 1));
    assert_eq!(again.checkpoint.expect("met again").kept, kept, "two restarts in a row would be equal");

    play.wait_until(5);
    assert_eq!((play.round.restart.take(), play.run.state().end.clone()), (None, Some(End::Lost(Loss::SquadDown))));
}

#[test]
fn the_missions_start_is_a_checkpoint_and_a_talks_stage_keeps_its_place_among_the_deeds() {
    let ring = "
    on enter=bank {
        hint \"Go.\"
        goto deep
    }";
    let deep = "
    on entered {
        checkpoint ford at=meadow_start
        hint \"Deep.\"
    }
    on enter=orchard {
        win
    }";
    let mut play = restartable(1, "", &[("ring", ring), ("deep", deep)]);
    let start = play.round.checkpoint.take().expect("the start");
    assert_eq!((start.deeds_before, start.kept.time, start.group), (0, Duration::ZERO, name("meadow_start")));

    play.enter(2, "bank");
    let mark = play.round.checkpoint.take().expect("the next stage's");
    let after: Vec<_> = play.round.deeds[mark.deeds_before..].iter().collect();
    assert_eq!((mark.deeds_before, after), (1, vec![&Deed::Hint(text("Deep."))]));
    assert_eq!((mark.kept.stage, mark.kept.time), (name("deep"), Duration::from_secs(2)));
}

#[test]
fn a_needed_characters_death_goes_back_while_a_restart_is_left() {
    let ring = "
    on enter=bank {
        win
    }";
    let why = text("The baker is dead.");
    for (restarts, goes_back) in [(1, true), (0, false)] {
        let bell = Bell {
            stages: &[("ring", ring)],
            ..Bell::default()
        };
        let mut mission = bell.compiled();
        mission.head.restarts = restarts;
        let villagers = mission.cast.groups.get_mut(&name("villagers")).unwrap();
        let People::Character(baker) = &mut villagers.people[0] else {
            panic!("the baker is the first of them");
        };
        baker.needed = Some(DeadEnd::Restart(why.clone()));
        let mut play = Play::begin(mission);
        play.world.dead.push(name("baker"));
        play.wait_until(1);
        let lost = Loss::Told(why.clone());
        assert_eq!(play.round.restart, goes_back.then(|| lost.clone()));
        assert_eq!(play.run.state().end, (!goes_back).then_some(End::Lost(lost)));
    }
}

#[test]
fn the_restart_for_a_death_that_put_a_player_out_is_given_and_not_counted_once() {
    let ring = "
    on enter=bank {
        win
    }";
    let why = text("The baker is dead.");
    let mut mission = Bell { stages: &[("ring", ring)], ..Bell::default() }.compiled();
    mission.head.restarts = 0;
    let villagers = mission.cast.groups.get_mut(&name("villagers")).unwrap();
    let People::Character(baker) = &mut villagers.people[0] else {
        panic!("the baker is the first of them");
    };
    baker.needed = Some(DeadEnd::Restart(why.clone()));
    let mut play = Play::begin(mission);
    let kept = play.round.checkpoint.take().expect("the start").kept;
    let lost = Loss::Told(why);
    play.run.pardon(name("baker"));
    play.world.dead.push(name("baker"));
    play.wait_until(1);
    assert_eq!((play.round.restart.take(), &play.run.state().end), (Some(lost.clone()), &None));

    play.run.put_back(kept);
    assert_eq!(play.run.state().restarts_used, 0);
    play.run.pardon(name("baker"));
    play.world.dead.push(name("baker"));
    play.wait_until(2);
    assert_eq!(play.run.state().end, Some(End::Lost(lost)));
}

#[test]
fn the_restart_that_is_left_is_still_there_after_the_one_for_a_player_who_was_put_out() {
    let ring = "
    on enter=bank {
        win
    }";
    let why = text("The baker is dead.");
    let mut mission = Bell { stages: &[("ring", ring)], ..Bell::default() }.compiled();
    mission.head.restarts = 1;
    let villagers = mission.cast.groups.get_mut(&name("villagers")).unwrap();
    let People::Character(baker) = &mut villagers.people[0] else {
        panic!("the baker is the first of them");
    };
    baker.needed = Some(DeadEnd::Restart(why.clone()));
    let mut play = Play::begin(mission);
    play.world.squad = (2, 2);
    let kept = play.round.checkpoint.take().expect("the start").kept;
    let lost = Loss::Told(why);
    play.run.pardon(name("baker"));
    play.world.dead.push(name("baker"));
    play.wait_until(1);
    play.run.put_back(kept.clone());
    assert_eq!(play.run.state().restarts_used, 0);

    play.round.restart = None;
    play.wait_until(1);
    assert_eq!((play.round.restart.take(), &play.run.state().end), (Some(lost), &None));
    play.run.put_back(kept);
    assert_eq!(play.run.state().restarts_used, 1);
}

#[test]
fn nothing_begins_again_after_the_time_limit() {
    let ring = "
    on enter=bank {
        win
    }";
    let mut play = restartable(1, "", &[("ring", ring)]);
    play.world.squad = (2, 0);
    play.happens(Duration::from_secs(600), Happening::Enter { area: name("orchard"), who: Who::Humans });
    assert_eq!((play.round.restart, &play.run.state().end), (None, &Some(End::Lost(Loss::TimeLimit))));
}

/// Those that ask whose hands and those that do not stand in one order: each sees what the rules above it have done.
#[test]
fn a_thing_that_is_taken_calls_the_rules_from_top_to_bottom() {
    let ring = "
    on taken=box if=\"second == 0\" {
        add first 1
    }
    on taken=box who=humans if=\"first == 1\" {
        add second 1
    }
    on taken=box who=baker {
        add third 1
    }
    on dropped=box if=\"second == 1 and third == 0\" {
        win
    }";
    let mut play = Play::of(&Bell {
        head: &facts(&["first", "second", "third"]),
        things: "thing box carried at=\"tree\" carriers=\"humans baker\"",
        stages: &[("ring", ring)],
        ..Bell::default()
    });
    play.world.carrier = Some(mission::Who::Humans);
    play.happens(Duration::from_secs(1), Happening::Taken { thing: name("box"), by: None });
    assert_eq!(["first", "second", "third"].map(|fact| play.fact(fact)), [1, 1, 0]);
    play.world.carrier = None;
    play.happens(Duration::from_secs(2), Happening::Dropped(name("box")));
    assert_eq!(play.run.state().end, Some(End::Won));
}

/// A mission with two stashes, both at the bridge.
fn two_stashes(head: &str, stages: &[(&str, &str)]) -> Play {
    let things = "thing box stash at=\"bridge\"\nthing sack stash at=\"bridge\"";
    Play::of(&Bell { head, things, stages, ..Bell::default() })
}

fn search(play: &mut Play, second: u64, stash: &str) {
    let spot = Spot::Thing(name(stash));
    play.happens(Duration::from_secs(second), Happening::Use { spot, hold: Some(Seconds(3.0)) });
}

#[test]
fn a_stash_is_found_once_and_the_story_hears_of_it() {
    let ring = "
    on found=box again=0 {
        add rung 1
    }
    on when=\"stashes() == 2 and found(sack) == 1 and rung == 1\" {
        win
    }";
    let mut play = two_stashes(&facts(&["rung"]), &[("ring", ring)]);
    search(&mut play, 1, "box");
    search(&mut play, 2, "box");
    assert_eq!(play.fact("rung"), 1, "searched a second time it is not found anew");
    let [sack, chest] = ["box", "sack"].map(name);
    assert_eq!(play.run.stashes().collect::<Vec<_>>(), [(&sack, true), (&chest, false)]);
    assert_eq!(play.run.state().end, None);
    search(&mut play, 3, "sack");
    assert_eq!(play.run.state().end, Some(End::Won));
}

/// What gives its items at the end is what is found when the mission is won.
#[test]
fn a_restart_takes_back_the_stashes_found_since_the_checkpoint() {
    let walk = "
    on enter=bank {
        goto ring
    }";
    let ring = "
    on entered {
        checkpoint ford at=meadow_start
    }
    on enter=orchard {
        win
    }";
    let mut play = two_stashes("", &[("walk", walk), ("ring", ring)]);
    search(&mut play, 1, "box");
    play.enter(2, "bank");
    let kept = play.round.checkpoint.take().expect("the checkpoint").kept;
    search(&mut play, 3, "sack");
    play.run.put_back(kept);
    let [sack, chest] = ["box", "sack"].map(name);
    assert_eq!(play.run.stashes().collect::<Vec<_>>(), [(&sack, true), (&chest, false)]);
}

#[test]
fn a_stash_found_in_an_earlier_stage_counts_in_a_later_one() {
    let walk = "
    on enter=bank {
        goto ring
    }";
    let ring = "
    on found=box {
        win
    }";
    let mut play = two_stashes("", &[("walk", walk), ("ring", ring)]);
    search(&mut play, 1, "box");
    assert_eq!(play.run.state().end, None);
    play.enter(2, "bank");
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn a_stash_offers_itself_until_it_is_found_whatever_the_stage() {
    let ring = "
    on enter=orchard {
        win
    }";
    let mut play = two_stashes("", &[("ring", ring)]);
    let offered = |play: &Play| {
        let uses = play.run.uses(Duration::ZERO, &play.world);
        uses.iter().map(|one| (one.spot.clone(), one.hold)).collect::<Vec<_>>()
    };
    let [first, second] = ["box", "sack"].map(|stash| (Spot::Thing(name(stash)), Some(Seconds(3.0))));
    assert_eq!(offered(&play), [first, second.clone()]);
    search(&mut play, 1, "box");
    assert_eq!(offered(&play), [second]);
}

/// A key and a document at the bridge, beside one stash.
const FOUND_THINGS: &str = "thing box stash at=\"bridge\"
thing latch key at=\"bridge\" title=\"A latch key\"
thing letter document at=\"bridge\" title=\"A letter\" {
    page \"Come at dawn.\"
}";

#[test]
fn a_document_and_a_key_are_found_as_a_stash_is_and_no_stash_is_counted_for_them() {
    let ring = "
    on found=letter {
        add rung 1
    }
    on when=\"found(latch) == 1 and stashes() == 0 and rung == 1\" {
        win
    }";
    let head = facts(&["rung"]);
    let mut play = Play::of(&Bell { head: &head, things: FOUND_THINGS, stages: &[("ring", ring)], ..Bell::default() });
    search(&mut play, 1, "letter");
    search(&mut play, 2, "letter");
    assert_eq!(play.fact("rung"), 1, "taken a second time it is not found anew");
    assert_eq!(play.run.state().end, None);
    search(&mut play, 3, "latch");
    assert_eq!(play.run.state().end, Some(End::Won));
    assert_eq!(play.run.stashes().count(), 1, "neither is a stash");
    let found: Vec<_> = play.run.finds().filter(|&(_, _, is_found)| is_found).map(|(thing, ..)| thing).collect();
    assert_eq!(found, [&name("latch"), &name("letter")]);
}

#[test]
fn a_use_that_needs_a_key_is_offered_as_lacking_it_and_does_not_happen_until_it_is_found() {
    let ring = "
    on use=bridge prompt=\"Open the hatch\" needs=latch {
        win
    }";
    let mut play = Play::of(&Bell { things: FOUND_THINGS, stages: &[("ring", ring)], ..Bell::default() });
    let spot = Spot::Point(name("bridge"));
    let lacks = |play: &Play| {
        let uses = play.run.uses(Duration::ZERO, &play.world);
        let of_it = uses.iter().find(|one| one.spot == &spot).expect("offered");
        of_it.lacks.cloned()
    };
    assert_eq!(lacks(&play), Some(name("latch")));
    play.happens(Duration::from_secs(1), Happening::Use { spot: spot.clone(), hold: None });
    assert_eq!(play.run.state().end, None);
    search(&mut play, 2, "latch");
    assert_eq!(lacks(&play), None);
    play.happens(Duration::from_secs(3), Happening::Use { spot: spot.clone(), hold: None });
    assert_eq!(play.run.state().end, Some(End::Won));
}

/// Men who lie in wait beside the bank, and a remark at the shed that warns of them.
fn with_an_ambush(stages: &[(&str, &str)]) -> Play {
    Play::of(&Bell {
        stages,
        remarks: "remark quiet baker enter=shed again=5 {\n    line \"Too quiet.\"\n}",
        ambush: "ambush den group=villagers {\n    post at=bridge face=tree\n    kill area=bank\n    spring near=4\n    tell remark=quiet\n}",
        ..Bell::default()
    })
}

#[test]
fn a_step_springs_an_ambush_and_the_story_hears_of_it_once_for_good() {
    let first = "
    on enter=orchard {
        spring den
    }
    on sprung=den {
        hint \"Ambush!\"
        goto later
    }";
    // What has been sprung stays so: a stage that begins afterwards counts it.
    let later = "
    on sprung=den {
        win
    }";
    let mut play = with_an_ambush(&[("first", first), ("later", later)]);
    play.enter(1, "orchard");
    assert_eq!(play.round.deeds, [Deed::Spring(name("den"))]);
    play.happens(Duration::from_secs(2), Happening::Sprung(name("den")));
    assert_eq!(play.round.deeds, [Deed::Spring(name("den")), Deed::Hint(text("Ambush!"))]);
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn an_ambush_that_is_sprung_again_says_nothing_more() {
    let first = "
    on sprung=den again=1 {
        hint \"Ambush!\"
    }
    on enter=orchard {
        spring den
    }
    on enter=shed {
        win
    }";
    let mut play = with_an_ambush(&[("first", first)]);
    let sprung = |play: &mut Play, second| {
        play.happens(Duration::from_secs(second), Happening::Sprung(name("den")));
        play.round.deeds.len()
    };
    assert_eq!([sprung(&mut play, 1), sprung(&mut play, 5)], [1, 1], "the round keeps what it was told, and no more");
}

/// A mission with two levers that stay held for six seconds, and a rule on their being thrown.
fn two_levers() -> Play {
    let things = "thing power levers at=\"bridge tree\" seconds=1 together=6 title=\"Power switch\"";
    let ring = "
    on thrown=power {
        add rung 1
    }
    on when=\"thrown(power) == 1 and rung == 1\" {
        win
    }";
    let head = facts(&["rung"]);
    Play::of(&Bell { head: &head, things, stages: &[("ring", ring)], ..Bell::default() })
}

/// The player at this place takes hold of the lever at this point, while so many players stand.
fn pull(play: &mut Play, second: u64, by: usize, at: &str, standing: usize) {
    let what = Happening::Pulled { levers: name("power"), at: name(at), by, standing };
    play.happens(Duration::from_secs(second), what);
}

#[test]
fn two_players_throw_two_levers_by_holding_them_at_once() {
    let mut play = two_levers();
    pull(&mut play, 1, 0, "bridge", 2);
    pull(&mut play, 2, 1, "bridge", 2);
    assert_eq!(play.fact("rung"), 0, "two players at one lever hold one");
    pull(&mut play, 8, 0, "tree", 2);
    assert_eq!(play.fact("rung"), 0, "the other was let go six seconds after it was taken");
    pull(&mut play, 9, 1, "bridge", 2);
    assert_eq!(play.run.state().end, Some(End::Won));
}

#[test]
fn a_player_holds_one_lever_so_one_of_two_cannot_throw_them() {
    let mut play = two_levers();
    pull(&mut play, 1, 0, "bridge", 2);
    pull(&mut play, 2, 0, "tree", 2);
    assert_eq!(play.fact("rung"), 0);
}

#[test]
fn a_player_who_stands_alone_throws_them_with_one_and_they_stay_thrown() {
    let mut play = two_levers();
    let offered = |play: &Play| play.run.uses(Duration::ZERO, &play.world).len();
    assert_eq!(offered(&play), 2);
    pull(&mut play, 1, 0, "tree", 1);
    assert_eq!(play.run.state().end, Some(End::Won));
    pull(&mut play, 2, 0, "tree", 1);
    assert_eq!(play.fact("rung"), 1, "thrown for good");
    assert_eq!(offered(&play), 0);
}

/// A later step changes only what it says, and a checkpoint keeps what was said.
#[test]
fn what_treat_steps_say_adds_up() {
    let ring = "
    on enter=bank {
        treat baker unnoticed=#true chosen-last=#true
    }
    on enter=orchard {
        treat baker chosen-last=#false
    }";
    let ring = format!("{ring}{WAY_OUT}");
    let mut play = Play::of(&Bell { stages: &[("ring", &ring)], ..Bell::default() });
    play.enter(1, "bank");
    play.enter(2, "orchard");
    let told = Treats { unnoticed: Some(true), chosen_last: Some(false) };
    assert_eq!(play.run.treats()[&name("baker")], told);
    assert_eq!(play.run.state().as_kept(Duration::ZERO, None).treats[&name("baker")], told);
}

#[test]
fn a_relation_step_holds_at_once_either_way_round_and_a_checkpoint_keeps_it() {
    let mut play = Play::of(&Bell { stages: &[("ring", WAY_OUT)], ..Bell::default() });
    let [locals, guests] = ["locals", "guests"].map(name);
    assert_eq!(play.run.relation(&locals, &guests), Relation::Hostile);
    let steps = [Step::Relation { sides: [locals.clone(), guests.clone()], to: Relation::Allied }];
    let Play { run, world, .. } = &mut play;
    run.take(&steps, Duration::from_secs(1), world);
    assert_eq!(run.relation(&guests, &locals), Relation::Allied);
    let asked = Condition::Relation { sides: [guests, locals], is: Relation::Allied };
    assert!(run.holds(&asked, world), "the match does not show it yet");
    assert_eq!(run.state().as_kept(Duration::ZERO, None).relations.len(), 1);
}

#[test]
fn one_player_alone_goes_back_only_where_the_mission_has_restarts() {
    for (restarts, goes_back) in [(1, true), (0, false)] {
        let mut play = restartable(restarts, "", &[("ring", "\n    on enter=bank {\n        win\n    }")]);
        play.world.squad = (1, 0);
        play.wait_until(1);
        assert_eq!(play.round.restart, goes_back.then_some(Loss::SquadDown), "{restarts}");
        assert_eq!(play.run.state().end, None);
    }
}

#[test]
fn a_checkpoint_keeps_a_mans_goggles_and_a_restart_from_before_them_takes_them_off() {
    let ring = "
    on entered {
        checkpoint ford at=meadow_start
    }
    on enter=bank {
        night-vision on who=baker put-on=#true
    }
    on enter=orchard {
        win
    }";
    let bell = Bell { stages: &[("ring", ring)], ..Bell::default() };
    let mut mission = bell.compiled();
    mission.head.restarts = 2;
    let mut play = Play::begin(mission);
    play.world.squad = (2, 2);
    let baker = play.run.mission.cast.man(&name("baker"));
    let before = play.round.checkpoint.take().expect("the stage's checkpoint").kept;
    assert!(!play.run.has_night_vision(baker));

    play.enter(2, "bank");
    assert!(play.run.has_night_vision(baker));
    let after = play.run.state().as_kept(Duration::from_secs(3), None);

    play.run.put_back(before);
    assert!(!play.run.has_night_vision(baker), "kept before the step");
    play.run.put_back(after);
    assert!(play.run.has_night_vision(baker), "kept with it");
}
