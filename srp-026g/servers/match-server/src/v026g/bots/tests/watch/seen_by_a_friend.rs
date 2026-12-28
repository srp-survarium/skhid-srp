//! Whom a friend of the players sees of a mission's men ([`Bots::sees`]), which a story reads as `sees(character, area)`:
//! by his own senses, as they are for a man who neither searches nor fights.

use mapdata::Triangle;

use super::super::super::night::Night;
use super::*;
use crate::v026g::bots::body::tests::wall_x;

/// The friend stands behind the guard, who looks the other way, and 9 m from him. The man beyond the field's own wall
/// is one of the guard's group too.
const FRIEND: Place = MATE;
/// Between the friend and the guard.
const WALL_X: f32 = 32.0;
/// The sky when the moon is gone: a bare eye makes out a man who stands within 6 m.
const DARK: f32 = 0.012;
/// So long anybody has had to be noticed in the open.
const LOOKED_MS: u32 = 8_000;

/// The friend looks at the guard, and holds his fire unless the players fight.
fn friend_and_guard(solids: Vec<Triangle>, step_ms: u32) -> Match {
    let mut game = Setup { friend: Some(FRIEND), solids, ..Setup::with_player_at(HIDDEN) }.begins();
    game.step_ms = step_ms;
    game.bots.set_kind(FRIEND, FIRES_WITH_PLAYERS);
    let post = Post { at: at(STANDS[FRIEND]), looks: vec![at(STANDS[GUARD])], pace: None, pose: None, seat: None };
    game.bots.give_duty(FRIEND, Some(Duty::Post(post)));
    game
}

impl Match {
    fn friend_sees(&self, him: Place) -> bool {
        self.bots.sees(FRIEND, him, self.bots.view(&Clock::running(self.clock, 600.0, 900.0)).clock)
    }
}

#[test]
fn a_friend_sees_a_calm_man_once_he_has_noticed_him_and_goes_on_seeing_him() {
    for step_ms in [25, 20] {
        let mut game = friend_and_guard(Vec::new(), step_ms);
        game.step(GUARD);
        assert!(!game.friend_sees(GUARD), "{step_ms} ms: at the first look he is not noticed yet");
        while !game.friend_sees(GUARD) {
            game.step(GUARD);
            assert!(game.clock < LOOKED_MS, "{step_ms} ms: he does not see him");
        }
        assert_eq!(game.level(GUARD), Alert::Calm, "{step_ms} ms");
        let noticed = game.clock;
        while game.clock < noticed + 3_000 {
            game.step(GUARD);
            assert!(game.friend_sees(GUARD), "{step_ms} ms: lost at {} ms", game.clock);
        }
        assert!(!game.friend_sees(FAR), "{step_ms} ms: the field's wall is between them");
    }
}

#[test]
fn a_friend_does_not_see_through_a_wall() {
    let mut game = friend_and_guard(wall_x(WALL_X, 0.0, 25.0).to_vec(), 25);
    while game.clock < LOOKED_MS {
        game.step(GUARD);
        assert!(!game.friend_sees(GUARD), "at {} ms", game.clock);
    }
}

#[test]
fn a_friend_sees_in_the_dark_only_through_night_vision() {
    for (night_glass, sees) in [(&[][..], false), (&[FRIEND][..], true)] {
        let mut game = friend_and_guard(Vec::new(), 25);
        game.bots.tracker.set_night(Some(Night::under(DARK, night_glass)));
        game.until(LOOKED_MS);
        assert_eq!(game.friend_sees(GUARD), sees, "night vision: {night_glass:?}");
    }
}

/// Neither a dead man is seen, nor does a dead friend see.
#[test]
fn the_dead_see_nobody_and_are_not_seen() {
    for dies in [GUARD, FRIEND] {
        let mut game = friend_and_guard(Vec::new(), 25);
        game.until(LOOKED_MS);
        assert!(game.friend_sees(GUARD));
        game.game.kill(dies, PLAYER, standin::Kill::Enemy, game.game.tick);
        game.until(game.clock + 2_000);
        assert!(!game.friend_sees(GUARD), "place {dies} is dead");
    }
}
