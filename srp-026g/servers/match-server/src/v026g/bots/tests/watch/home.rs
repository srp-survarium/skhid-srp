//! A camp that stays home: what it hears does not take it off its ground, its own fight takes its plan's tasks so far
//! beyond, and a mate of its own who is missing is looked for no farther than that.

use std::sync::Arc;

use camp_tactics::Spot;
use camp_tactics::home::Home;

use super::*;
use super::super::super::think::alert::{Awaited, Stays};

/// The middle of the home of the guard and his mate, how far it reaches, and how far beyond a sortie goes.
const MIDDLE: [f32; 2] = [32.0, 12.0];
const REACH_M: f32 = 10.0;
const SORTIE_M: f32 = 25.0;
/// A man may stand this far out as he stops.
const SLACK_M: f32 = 1.0;
/// 49 m from the middle of home: farther than a sortie goes.
const GUN: [f32; 2] = [81.0, 10.0];
/// 30 m from there.
const NEAR_GUN: [f32; 2] = [60.0, 24.0];
/// Ground beyond home and within a sortie.
const BEYOND: [f32; 2] = [54.0, 8.0];

/// The guard and his mate, who stay home or not.
fn camp(player: [f32; 2], stays_home: bool, step_ms: u32) -> Match {
    let mut game = Setup { late: Some(FAR), ..Setup::with_player_at(player) }.begins();
    game.step_ms = step_ms;
    if stays_home {
        // A circle round one place is as wide as the margin that the crate adds to it: the reach is said here.
        let home = Home::of(&[Spot::new(MIDDLE[0], MIDDLE[1])], SORTIE_M).expect("a camp");
        game.bots.stays_home(group(), Arc::new(Stays::new(Home { reach_m: REACH_M, ..home }, 0.0)));
    }
    game
}

/// The farthest from the middle of home that one of the two gets in so many ms, while the player fires every five seconds
/// if he does.
fn goes_m(game: &mut Match, ms: u32, fires: bool) -> f32 {
    let (until, mut farthest_m, mut fire_at) = (game.clock + ms, 0.0_f32, game.clock);
    while game.clock < until {
        if fires && game.clock >= fire_at {
            game.player_fires(240.0);
            fire_at += 5_000;
        }
        game.step(GUARD);
        for man in [GUARD, MATE] {
            farthest_m = farthest_m.max(game.game.bodies[man].feet.distance_xz(at(MIDDLE)));
        }
    }
    farthest_m
}

fn home_again(game: &Match) -> bool {
    [GUARD, MATE].iter().all(|&man| game.game.bodies[man].feet.distance_xz(at(MIDDLE)) <= REACH_M + SLACK_M)
}

#[test]
fn a_loud_gun_far_off_takes_nobody_off_his_home() {
    for step_ms in [25, 20] {
        let goes = |stays_home| {
            let mut game = camp(GUN, stays_home, step_ms);
            game.until(2_000);
            let farthest_m = goes_m(&mut game, 60_000, true);
            (farthest_m, [GUARD, MATE].map(|man| game.level(man)))
        };
        let (without_m, _) = goes(false);
        let (kept_m, levels) = goes(true);
        assert!(without_m > REACH_M + SLACK_M, "{step_ms} ms: with no home they got {without_m} m from it");
        assert!(kept_m <= REACH_M + SLACK_M, "{step_ms} ms: they got {kept_m} m from home");
        assert!(levels.iter().all(|&level| level >= Alert::Wary), "{step_ms} ms: {levels:?}");
    }
}

#[test]
fn a_camp_that_stays_home_fights_who_comes_as_every_camp_does() {
    for step_ms in [25, 20] {
        let first_shot = |stays_home| {
            let mut game = camp(IN_SIGHT, stays_home, step_ms);
            while game.step(GUARD) & key::FIRE == 0 {
                assert!(game.clock < 12_000, "{step_ms} ms: he does not fire");
            }
            game.clock
        };
        assert_eq!(first_shot(true), first_shot(false), "{step_ms} ms");
    }
}

/// The plan has them attack ground beyond home: they stay while nothing is theirs, go in their own fight, and come back.
#[test]
fn its_own_fight_takes_a_camps_attack_beyond_home_and_it_comes_back() {
    for step_ms in [25, 20] {
        let mut game = camp(NEAR_GUN, true, step_ms);
        let attack = Task { does: Does::Attacks(Arc::new(Ground::round(at(BEYOND), 4.0))), most: None };
        game.bots.plans(MATE, vec![attack]);
        let calm_m = goes_m(&mut game, 15_000, false);
        assert!(calm_m <= REACH_M + SLACK_M, "{step_ms} ms: with no fight they got {calm_m} m from home");
        let fought_m = goes_m(&mut game, 30_000, true);
        assert!(fought_m > REACH_M + 5.0, "{step_ms} ms: in their fight they got only {fought_m} m from home");
        assert!(fought_m <= REACH_M + SORTIE_M + SLACK_M, "{step_ms} ms: they got {fought_m} m from home");
        goes_m(&mut game, 120_000, false);
        assert!(home_again(&game), "{step_ms} ms: they have not come back");
    }
}

/// The guard waits for a man who does not come, and his mate is sent: to a place within a sortie, or to the edge of it.
#[test]
fn a_missing_mate_is_looked_for_as_far_as_a_sortie_goes() {
    for step_ms in [25, 20] {
        for (lies, beyond_a_sortie) in [(BEYOND, false), (GUN, true)] {
            let mut game = camp(HIDDEN, true, step_ms);
            game.until(2_000);
            let now = Time::of_clock(game.clock);
            let missed = Awaited { mate: FAR, by: GUARD, at: at(lies), send: 1 };
            game.bots.sides.of_mut(group()).features.alert.as_mut().expect("a watch").misses(FAR, missed, now);
            let farthest_m = goes_m(&mut game, 60_000, false);
            assert!(farthest_m > REACH_M + 5.0, "{step_ms} ms, {lies:?}: nobody went farther than {farthest_m} m");
            assert!(farthest_m <= REACH_M + SORTIE_M + SLACK_M, "{step_ms} ms, {lies:?}: they got {farthest_m} m from home");
            assert!(!beyond_a_sortie || farthest_m > REACH_M + SORTIE_M - 5.0, "{step_ms} ms: he stopped {farthest_m} m out");
            goes_m(&mut game, 120_000, false);
            assert!(home_again(&game), "{step_ms} ms, {lies:?}: he has not come back");
        }
    }
}
