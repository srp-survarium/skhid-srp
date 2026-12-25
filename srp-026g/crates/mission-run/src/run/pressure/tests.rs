use mission::story::{Deed, Timing};

use super::super::super::meadow::{Bell, Play};
use super::super::WaveMen;

/// A story whose first stage starts a pressure that keeps two men in the fight for as long as nothing has been rung.
fn pressed() -> Play {
    let first = "
    goal ring_it
    on entered {
        pressure press villagers keep=2 from=\"bridge\" while=\"rung == 0\" at-most=5 every=\"3 3\"
    }
    on enter=bank {
        set rung 1
    }
    on enter=orchard {
        goto second
    }
    on spent=press {
        set rung 1
    }";
    let second = "
    goal ring_it
    on enter=shed {
        win
    }";
    let mut play = Play::of(&Bell {
        head: "fact rung 0 min=0 max=1",
        tasks: "objective ring_it order=1 {\n    goal \"Ring the bell.\"\n}",
        stages: &[("first", first), ("second", second)],
        ..Bell::default()
    });
    // The match holds its men once it has done what the story's first round had it do.
    play.world.waves.insert(0, WaveMen { fighting: 0, held: 5 });
    play
}

#[test]
fn a_pressure_lets_one_man_come_at_a_time_while_one_is_missing() {
    let mut play = pressed();
    let sent = |deed: &Deed| matches!(deed, Deed::Wave { timing: Timing::Pressure(_), count: 5, .. });
    assert!(play.round.deeds.iter().any(sent), "{:?}", play.round.deeds);
    play.wait_until(2);
    assert_eq!(play.round.pressed, [0]);
    play.wait_until(4);
    assert_eq!(play.round.pressed, [0, 0], "not sooner than three seconds after the last");
    play.world.waves.insert(0, WaveMen { fighting: 2, held: 3 });
    play.wait_until(12);
    assert_eq!(play.round.pressed, [0, 0], "as many fight as it keeps");
    assert_eq!(play.round.called_off, Vec::<u16>::new());
}

#[test]
fn a_pressure_ends_when_its_condition_no_longer_holds() {
    let mut play = pressed();
    play.wait_until(2);
    play.enter(3, "bank");
    play.wait_until(12);
    assert_eq!(play.round.called_off, [0]);
    assert_eq!(play.round.pressed, [0]);
}

#[test]
fn a_pressure_ends_with_the_stage_that_started_it() {
    let mut play = pressed();
    play.wait_until(2);
    play.enter(3, "orchard");
    play.wait_until(12);
    assert_eq!(play.round.called_off, [0]);
    assert_eq!(play.round.pressed, [0]);
}

/// `on spent=` is told once, when the last man of the pressure has come, and not when it is called off before.
#[test]
fn a_pressure_whose_men_have_all_come_is_spent() {
    let mut play = pressed();
    play.wait_until(2);
    assert_eq!(play.fact("rung"), 0, "men are still to come");
    play.world.waves.insert(0, WaveMen { fighting: 2, held: 0 });
    play.wait_until(3);
    assert_eq!(play.fact("rung"), 1);
    let mut called_off = pressed();
    called_off.enter(3, "orchard");
    called_off.world.waves.insert(0, WaveMen { fighting: 0, held: 0 });
    called_off.wait_until(12);
    assert_eq!(called_off.fact("rung"), 0);
}
