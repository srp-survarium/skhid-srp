//! A camp that stays home: what it hears does not take it off its ground, and a fight on that ground is fought as ever.

use std::sync::Arc;

use super::*;

/// The middle of the home of the guard and his mate, and how far it reaches.
const MIDDLE: [f32; 2] = [32.0, 12.0];
const REACH_M: f32 = 10.0;
/// A man may stand this far out as he stops.
const SLACK_M: f32 = 1.0;
/// 53 m from the guard.
const GUN: [f32; 2] = [81.0, 10.0];

/// The guard and his mate, who stay home or not.
fn camp(player: [f32; 2], stays_home: bool, step_ms: u32) -> Match {
    let mut game = Setup { late: Some(FAR), ..Setup::with_player_at(player) }.begins();
    game.step_ms = step_ms;
    if stays_home {
        game.bots.stays_home(group(), Arc::new(Ground::round(at(MIDDLE), REACH_M)));
    }
    game
}

/// Over a minute in which the player fires every five seconds: how far from the middle of home a man of the camp got.
fn goes_from_home_m(stays_home: bool, step_ms: u32) -> (f32, [Alert; 2]) {
    let mut game = camp(GUN, stays_home, step_ms);
    game.until(2_000);
    let mut farthest_m = 0.0_f32;
    for _ in 0..12 {
        game.player_fires(240.0);
        let until = game.clock + 5_000;
        while game.clock < until {
            game.step(GUARD);
            for man in [GUARD, MATE] {
                farthest_m = farthest_m.max(game.game.bodies[man].feet.distance_xz(at(MIDDLE)));
            }
        }
    }
    (farthest_m, [GUARD, MATE].map(|man| game.level(man)))
}

#[test]
fn a_loud_gun_far_off_takes_nobody_off_his_home() {
    for step_ms in [25, 20] {
        let (without_m, _) = goes_from_home_m(false, step_ms);
        let (kept_m, levels) = goes_from_home_m(true, step_ms);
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
