//! A camp that goes back for good: whom it takes with it, and the site that does not walk out for a noise.

use std::sync::Arc;

use camp_tactics::retreat::Nerve;
use mission::Name;

use super::*;
use super::super::super::think::alert::{Haven, Radio, Terms};
use crate::v026g::game::{CALLING_REFRESH, world_period};

const HAVEN: [f32; 2] = [4.0, 8.0];
/// Within a shout of the guard.
const NEAR_BY: [f32; 2] = [40.0, 4.0];
const RADIO: [f32; 2] = [24.0, 14.0];
/// The man of the mission who gives the order at the other end.
const MASTER: usize = 7;

/// The group of [`FAR`], who is of the men's side.
fn pair() -> Scope {
    Scope::of_group(Party::numbered(1), 2)
}

fn name(word: &str) -> Name {
    Name::new(word).expect("a name")
}

fn radio() -> Radio {
    Radio { at: at(RADIO), ends: ["camp_radio", "haven_radio"].map(name) }
}

/// The guard's camp goes back after its first dead and takes the pair; the pair stands at `pair_at`, and the guard's mate
/// has been shot dead. Both have the same haven.
fn a_camp_that_has_lost_a_man(pair_at: [f32; 2], radio: Option<Radio>) -> Match {
    a_camp_at_steps_of(25, pair_at, radio)
}

fn a_camp_at_steps_of(step_ms: u32, pair_at: [f32; 2], radio: Option<Radio>) -> Match {
    let mut game = Setup { late: Some(FAR), apart: Some(FAR), ..Setup::with_player_at(HIDDEN) }.begins();
    game.step_ms = step_ms;
    game.enters(FAR, pair_at);
    let haven = Haven { ground: Arc::new(Ground::round(at(HAVEN), 6.0)), nerve: Nerve::Steady, boss: None };
    let terms = Terms { after_dead: 1, report: Duration::from_secs(3), radio, calls: vec![pair()], given_by: Some(MASTER), haven };
    game.bots.has_order_back(GUARD, Some(terms));
    game.bots.hears_of_radios(|_| true, |_| true);
    game.until(2_000);
    game.kills(MATE, STANDS[MATE], Shot::Loud);
    game
}

fn goes_back(game: &Match, scope: Scope) -> bool {
    game.bots.sides.of(scope).features.alert.as_ref().expect("a watch").falls_back_to().is_some()
}

/// So long a group takes at most to set off once it is told, and so long the match to hear of a death.
const SOON_MS: u32 = 2_000;

#[test]
fn a_camp_with_no_radio_goes_back_shouting_and_only_who_hears_it_goes_with_it() {
    for (pair_at, hears) in [(NEAR_BY, true), (STANDS[FAR], false)] {
        let mut game = a_camp_that_has_lost_a_man(pair_at, None);
        game.until(game.clock + 40_000);
        assert_eq!((goes_back(&game, group()), goes_back(&game, pair())), (true, hears), "the pair at {pair_at:?}");
        let left_m = game.game.bodies[GUARD].feet.distance_xz(at(HAVEN));
        assert!(left_m < 8.0, "the guard is {left_m} m short of the haven");
        assert_eq!(game.bots.take_heard_shouts().contains(&(group(), pair())), hears, "the pair at {pair_at:?}");
        // Told by shout, whether or not anybody heard, and once.
        assert_eq!(game.bots.take_orders_back(), [(group(), false)], "the pair at {pair_at:?}");
    }
}

#[test]
fn a_camp_that_tells_over_the_radio_takes_the_pair_that_hears_nothing_of_it() {
    let mut game = a_camp_that_has_lost_a_man(STANDS[FAR], Some(radio()));
    let mut spoke = false;
    while !goes_back(&game, group()) {
        game.step(GUARD);
        spoke |= game.game.bodies[GUARD].feet.distance_xz(at(RADIO)) < 3.0;
        assert!(game.clock < 60_000, "the camp does not go back");
    }
    game.step(GUARD);
    assert!(spoke, "nobody was at the radio");
    assert_eq!(game.bots.take_orders_back(), [(group(), true)]);
    game.until(game.clock + SOON_MS);
    assert!(goes_back(&game, pair()));
}

#[test]
fn the_man_who_tells_of_the_order_back_calls_until_he_has_spoken_or_is_stopped() {
    for is_stopped in [false, true] {
        let mut game = a_camp_that_has_lost_a_man(STANDS[FAR], Some(radio()));
        while game.bots.callers().is_empty() {
            game.step(GUARD);
            assert!(game.clock < 60_000, "nobody sets out to the radio");
        }
        assert_eq!(game.bots.callers(), [GUARD]);
        let said = game.bots.take_done().into_iter().filter(|did| did.what == Bark::CallsHelp);
        assert_eq!(said.map(|did| did.by).collect::<Vec<_>>(), [GUARD]);
        if is_stopped {
            game.game.kill(GUARD, PLAYER, standin::Kill::Enemy, game.game.tick);
            // The match learns of a death from a world: with that world the line ends.
            let killed = game.clock;
            while game.bots.tracker.is_alive(GUARD) {
                assert_eq!(game.bots.callers(), [GUARD]);
                game.step(MATE);
                assert!(game.clock < killed + SOON_MS, "no world tells of his death");
            }
            assert!(game.bots.callers().is_empty(), "he still calls");
        } else {
            while !goes_back(&game, group()) {
                game.step(GUARD);
                assert!(game.clock < 60_000, "the camp does not go back");
            }
            assert!(game.bots.callers().is_empty(), "he still calls");
        }
    }
}

#[test]
fn while_a_man_calls_the_match_asks_for_its_worlds_soon() {
    let mut game = a_camp_that_has_lost_a_man(STANDS[FAR], Some(radio()));
    let period = |game: &Match| world_period(&game.bots, Duration::from_secs(2), Duration::from_secs(2));
    assert!(period(&game) > CALLING_REFRESH);
    while game.bots.callers().is_empty() {
        game.step(GUARD);
        assert!(game.clock < 60_000, "nobody sets out to the radio");
    }
    assert_eq!(period(&game), CALLING_REFRESH);
}

#[test]
fn a_camp_that_has_gone_back_is_still_gone_after_a_restart() {
    let mut game = a_camp_that_has_lost_a_man(NEAR_BY, None);
    game.until(game.clock + 15_000);
    assert!(goes_back(&game, group()) && goes_back(&game, pair()));
    let kept = game.bots.groups_kept(game.clock);
    game.bots.begin_anew(&kept, game.clock);
    game.until(game.clock + SOON_MS);
    assert!(goes_back(&game, group()) && goes_back(&game, pair()));
}

#[test]
fn a_site_that_keeps_to_its_ground_does_not_walk_out_for_a_shot_from_off_it() {
    let walks_m = |keeps_in: bool| {
        // Without the third man: he is on the player's side of the wall, would see him and call the others there.
        let mut game = Setup { late: Some(FAR), ..Setup::with_player_at(HIDDEN) }.begins();
        if keeps_in {
            game.bots.leaves_outside_noises(group(), Arc::new(Ground::round(at(STANDS[GUARD]), 15.0)));
        }
        game.until(2_000);
        game.player_fires(240.0);
        let [guard, _] = game.goes_m([GUARD, MATE], 20_000);
        (guard, game.level(GUARD))
    };
    let (walked, _) = walks_m(false);
    let (kept, level) = walks_m(true);
    assert!(walked > 8.0, "without it he went {walked} m");
    assert!(kept < 3.0, "with it he went {kept} m");
    assert_eq!(level, Alert::Wary);
}

/// A restart empties what the men of a group have called out and missed. Nobody keeps a place in those lists: the next
/// think of each reads them anew, whether he was in a fight, on his way to the radio or falling back.
#[test]
fn a_restart_leaves_no_man_with_a_place_in_the_lists_of_the_run_that_ended() {
    let restarts = |game: &mut Match| {
        let kept = game.bots.groups_kept(game.clock);
        game.bots.begin_anew(&kept, game.clock);
        game.until(game.clock + SOON_MS);
    };

    let mut fights = Match::with_player_at(IN_SIGHT);
    while fights.step(GUARD) & key::FIRE == 0 {
        assert!(fights.clock < 12_000, "he does not fire");
    }
    restarts(&mut fights);

    let mut calls = a_camp_that_has_lost_a_man(STANDS[FAR], Some(radio()));
    while calls.bots.callers().is_empty() {
        calls.step(GUARD);
        assert!(calls.clock < 60_000, "nobody sets out to the radio");
    }
    restarts(&mut calls);

    let mut falls_back = a_camp_that_has_lost_a_man(NEAR_BY, None);
    falls_back.until(falls_back.clock + 15_000);
    assert!(goes_back(&falls_back, group()) && goes_back(&falls_back, pair()));
    restarts(&mut falls_back);
    assert!(goes_back(&falls_back, group()) && goes_back(&falls_back, pair()));
}

/// Who gives the order dies before the report, or while it is spoken: nobody answers it, and the shout is what is left. A
/// restart in between changes nothing.
#[test]
fn with_who_gives_the_order_dead_the_report_tells_nobody() {
    for step_ms in [25, 20] {
        for dies_as_it_is_spoken in [false, true] {
            let mut game = a_camp_at_steps_of(step_ms, STANDS[FAR], Some(radio()));
            if !dies_as_it_is_spoken {
                game.bots.hears_of_radios(|_| true, |man| man != MASTER);
                let kept = game.bots.groups_kept(game.clock);
                game.bots.begin_anew(&kept, game.clock);
            }
            while !goes_back(&game, group()) {
                game.step(GUARD);
                if game.game.bodies[GUARD].feet.distance_xz(at(RADIO)) < 3.0 {
                    game.bots.hears_of_radios(|_| true, |man| man != MASTER);
                }
                assert!(game.clock < 60_000, "{step_ms} ms: the camp does not go back");
            }
            game.step(GUARD);
            assert_eq!(game.bots.take_orders_back(), [(group(), false)], "{step_ms} ms");
            assert!(!goes_back(&game, pair()), "{step_ms} ms: nobody told the pair");
        }
    }
}

/// The pair has been ordered back once already: the camp's report, and a restart before it, start no second order.
#[test]
fn a_pair_that_has_gone_back_is_not_ordered_back_again() {
    for step_ms in [25, 20] {
        let mut game = a_camp_at_steps_of(step_ms, STANDS[FAR], Some(radio()));
        let haven = Haven { ground: Arc::new(Ground::round(at(HAVEN), 6.0)), nerve: Nerve::Steady, boss: None };
        let slot = game.bots.sides.slot_of(pair());
        game.bots.sides.state_mut(slot).features.alert.as_mut().expect("a watch").is_called_back(haven, at(HIDDEN));
        let kept = game.bots.groups_kept(game.clock);
        game.bots.begin_anew(&kept, game.clock);
        game.until(game.clock + 40_000);
        assert!(goes_back(&game, group()) && goes_back(&game, pair()), "{step_ms} ms");
        assert_eq!(game.bots.take_orders_back(), [], "{step_ms} ms");
    }
}

#[test]
fn when_nobody_calls_any_more_the_worlds_are_asked_for_as_before() {
    let mut game = a_camp_that_has_lost_a_man(STANDS[FAR], Some(radio()));
    let period = |game: &Match| world_period(&game.bots, Duration::from_secs(2), Duration::from_secs(2));
    while game.bots.callers().is_empty() {
        game.step(GUARD);
        assert!(game.clock < 60_000, "nobody sets out to the radio");
    }
    while !goes_back(&game, group()) {
        game.step(GUARD);
        assert!(game.clock < 90_000, "the camp does not go back");
    }
    assert!(game.bots.callers().is_empty());
    assert!(period(&game) > CALLING_REFRESH);
}
