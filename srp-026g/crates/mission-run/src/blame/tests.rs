use mission_rule::{Friendly, Pain};

use super::super::meadow::name;
use super::*;

/// The players are at places 0 and 1, the friend's body at place 2.
const PLAYERS: [Option<usize>; 4] = [Some(0), Some(1), None, None];
const BODY: usize = 2;

#[derive(Default)]
struct Match {
    blame: Blame,
    sums: Friendly,
}

impl Match {
    fn fire(&mut self, player: usize, struck: u16, burst: u16) {
        let sum = &mut self.sums[BODY][player];
        *sum = Pain { struck: sum.struck.wrapping_add(struck), burst: sum.burst.wrapping_add(burst) };
    }

    fn look_at(&mut self, who: &str, stands: Stands, enemy_near: bool) -> Vec<Strike> {
        let friends = [NeededFriend { name: name(who), place: BODY, stands, enemy_near }];
        self.blame.hear(&Fire { sums: &self.sums, players: PLAYERS, friends: &friends })
    }

    fn lives(&mut self, life: u32, health: f32) -> Vec<Strike> {
        self.look_at("scout", Stands::Lives { life, health }, false)
    }

    fn dies(&mut self) -> Vec<Strike> {
        self.look_at("scout", Stands::Dead, false)
    }
}

fn warned(by: usize, victim: &str) -> Strike {
    Strike { by, victim: name(victim), is_out: false }
}

fn out(by: usize, victim: &str) -> Strike {
    Strike { by, victim: name(victim), is_out: true }
}

#[test]
fn the_first_kill_is_an_accident_and_the_second_puts_out() {
    let mut play = Match::default();
    play.lives(1, 1.0);
    play.fire(0, 10_000, 0);
    assert_eq!(play.dies(), [warned(0, "scout")]);
    // Dead still: no second strike for the same death.
    assert_eq!(play.dies(), []);
    play.lives(2, 1.0);
    play.fire(0, 10_000, 0);
    assert_eq!(play.dies(), [out(0, "scout")]);
}

#[test]
fn two_friends_count_together_and_two_players_apart() {
    let mut play = Match::default();
    play.lives(1, 1.0);
    play.fire(0, 10_000, 0);
    play.dies();
    play.lives(2, 1.0);
    play.fire(1, 10_000, 0);
    assert_eq!(play.dies(), [warned(1, "scout")]);
    play.look_at("baker", Stands::Lives { life: 1, health: 1.0 }, false);
    play.fire(0, 10_000, 0);
    assert_eq!(play.look_at("baker", Stands::Dead, false), [out(0, "baker")]);
}

#[test]
fn whoever_took_less_than_half_is_not_blamed_and_whoever_took_half_is_though_another_killed() {
    let mut play = Match::default();
    play.lives(1, 1.0);
    play.fire(0, 6_000, 0);
    play.lives(1, 0.4);
    play.fire(1, 1_000, 0);
    assert_eq!(play.dies(), [warned(0, "scout")]);
    play.lives(2, 1.0);
    play.fire(0, 4_900, 0);
    assert_eq!(play.dies(), []);
}

#[test]
fn what_he_healed_adds_to_what_it_takes_to_be_half() {
    let mut play = Match::default();
    play.lives(1, 1.0);
    play.fire(0, 6_000, 0);
    play.lives(1, 0.4);
    // All of it has healed: it took two pools to kill him.
    play.lives(1, 1.0);
    assert_eq!(play.dies(), []);
}

#[test]
fn a_grenade_in_a_fight_is_no_strike_and_one_in_a_quiet_place_is() {
    let mut play = Match::default();
    play.lives(1, 1.0);
    play.look_at("scout", Stands::Lives { life: 1, health: 1.0 }, true);
    play.fire(0, 0, 10_000);
    assert_eq!(play.look_at("scout", Stands::Dead, true), []);
    play.lives(2, 1.0);
    play.fire(0, 0, 10_000);
    assert_eq!(play.dies(), [warned(0, "scout")]);
}

#[test]
fn a_bullet_counts_in_a_fight_too() {
    let mut play = Match::default();
    play.look_at("scout", Stands::Lives { life: 1, health: 1.0 }, true);
    play.fire(0, 10_000, 0);
    assert_eq!(play.look_at("scout", Stands::Dead, true), [warned(0, "scout")]);
}

#[test]
fn fire_from_before_a_body_was_a_friends_is_not_his() {
    let mut play = Match::default();
    play.fire(0, 10_000, 0);
    play.blame.hear(&Fire { sums: &play.sums, players: PLAYERS, friends: &[] });
    play.lives(1, 1.0);
    assert_eq!(play.dies(), []);
}
