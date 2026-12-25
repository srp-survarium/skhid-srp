//! Clocks that run only while something holds.

use super::super::meadow::{Bell, Play};

/// The oil is in at the start, is lost at the bank and found again in the orchard. The clock of the brew runs while it
/// is in.
fn brew(start: &str) -> Play {
    let stage = format!(
        "
    on entered {{
        {start}
        timer brew 10 while=\"oil == 1\" why=\"The oil is out\"
    }}
    on enter=bank {{
        set oil 0
    }}
    on enter=orchard {{
        set oil 1
    }}
    on timer=brew {{
        add rung 1
    }}
    on use=far_shed prompt=\"Leave\" if=\"rung == 9\" {{
        win
    }}"
    );
    Play::of(&Bell {
        head: "fact oil 1 min=0 max=1\nfact rung 0 min=0 max=9",
        stages: &[("brew", &stage)],
        ..Bell::default()
    })
}

#[test]
fn a_clock_stands_while_what_it_runs_while_does_not_hold_and_goes_on_with_what_it_had_left() {
    let mut play = brew("");
    play.enter(3, "bank");
    play.wait_until(20);
    assert_eq!(play.fact("rung"), 0, "it stands with 7 s left");
    play.enter(25, "orchard");
    play.wait_until(31);
    assert_eq!(play.fact("rung"), 0);
    play.wait_until(32);
    assert_eq!(play.fact("rung"), 1);
}

#[test]
fn a_clock_that_is_started_while_it_cannot_run_waits_with_all_its_time() {
    let mut play = brew("set oil 0");
    play.wait_until(30);
    assert_eq!(play.fact("rung"), 0);
    play.enter(31, "orchard");
    play.wait_until(40);
    assert_eq!(play.fact("rung"), 0);
    play.wait_until(41);
    assert_eq!(play.fact("rung"), 1);
}
