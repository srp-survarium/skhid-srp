//! A step that asks whether the squad is ready, and the mission's time from then.

use std::time::Duration;

use super::super::meadow::{Bell, Play};

/// The squad is asked at the start; what follows the answer is counted. The mission has 600 s.
fn asks() -> Play {
    let walk = "
    on entered {
        do {
            ready t=\"Set out\" countdown=10 {
                row time
            }
            add rung 1
        }
    }
    on enter=bank {
        goto ring
    }";
    let ring = "
    on use=far_shed prompt=\"Leave\" if=\"rung == 1\" {
        win
    }";
    Play::of(&Bell {
        head: "fact rung 0 min=0 max=9",
        stages: &[("walk", walk), ("ring", ring)],
        ..Bell::default()
    })
}

fn set_out(play: &mut Play, second: u64) {
    let now = Duration::from_secs(second);
    play.run.set_out(now, &play.world);
}

#[test]
fn what_follows_waits_until_the_squad_sets_out_and_the_time_counts_from_then() {
    let mut play = asks();
    play.wait_until(100);
    assert!(play.run.asks_ready().is_some());
    assert_eq!(play.fact("rung"), 0);
    assert_eq!(play.run.state().mission_time(), Duration::ZERO);
    set_out(&mut play, 100);
    assert!(play.run.asks_ready().is_none());
    assert_eq!(play.fact("rung"), 1);
    play.wait_until(650);
    assert_eq!(play.run.state().mission_time(), Duration::from_secs(550));
    assert_eq!(play.run.state().end, None, "600 s have not passed since it set out");
    play.wait_until(701);
    assert!(play.run.state().end.is_some());
}

#[test]
fn a_stage_that_is_left_asks_no_more_and_the_time_counts() {
    let mut play = asks();
    play.enter(30, "bank");
    play.wait_until(40);
    assert!(play.run.asks_ready().is_none());
    assert!(play.run.state().has_set_out());
    assert_eq!(play.fact("rung"), 0);
}
