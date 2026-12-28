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
        self.blame.hear(&Fire { sums: &self.sums, players: PLAYERS, friends: &friends, things: &[], restarts: 0 })
    }

    fn lives(&mut self, life: u32, health: f32) -> Vec<Strike> {
        self.look_at("scout", Stands::Lives { life, health }, false)
    }

    fn dies(&mut self) -> Vec<Strike> {
        self.look_at("scout", Stands::Dead, false)
    }
}

fn warned(by: usize, victim: &str) -> Strike {
    Strike { by, victim: Victim::Friend(name(victim)), is_out: false }
}

fn out(by: usize, victim: &str) -> Strike {
    Strike { by, victim: Victim::Friend(name(victim)), is_out: true }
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
    play.blame.hear(&Fire { sums: &play.sums, players: PLAYERS, friends: &[], things: &[], restarts: 0 });
    play.lives(1, 1.0);
    assert_eq!(play.dies(), []);
}

/// The set's whole life in points.
const LIFE: u16 = 200;

/// What a world shows of the set.
struct Set {
    points: [u16; 4],
    enemy_near: bool,
    restarts: u8,
}

const QUIET: Set = Set { points: [0; 4], enemy_near: false, restarts: 0 };

fn sees(blame: &mut Blame, set: &Set) {
    let things = [SquadThing { name: name("radio"), points: set.points, life: LIFE, enemy_near: set.enemy_near }];
    let fire = Fire { sums: &Friendly::default(), players: PLAYERS, friends: &[], things: &things, restarts: set.restarts };
    assert_eq!(blame.hear(&fire), [], "a thing is judged once it is destroyed");
}

fn destroyed(blame: &mut Blame) -> Vec<Strike> {
    blame.judge_things(|_| true)
}

fn warned_of_the_set(by: usize, is_out: bool) -> Strike {
    Strike { by, victim: Victim::Thing(name("radio")), is_out }
}

#[test]
fn whoever_did_half_of_a_things_life_in_quiet_has_a_strike_when_it_is_destroyed() {
    let mut blame = Blame::default();
    sees(&mut blame, &Set { points: [100, 99, 0, 0], ..QUIET });
    assert_eq!(blame.judge_things(|_| false), []);
    assert_eq!(destroyed(&mut blame), [warned_of_the_set(0, false)]);
    assert_eq!(destroyed(&mut blame), [], "once");
}

#[test]
fn nothing_done_to_a_thing_while_an_enemy_was_near_counts() {
    let mut blame = Blame::default();
    sees(&mut blame, &Set { points: [150, 0, 0, 0], enemy_near: true, ..QUIET });
    // Dealt since a look at which the enemy still stood there.
    sees(&mut blame, &Set { points: [300, 0, 0, 0], ..QUIET });
    sees(&mut blame, &Set { points: [399, 0, 0, 0], ..QUIET });
    assert_eq!(destroyed(&mut blame), []);
}

#[test]
fn a_restart_begins_a_things_points_at_nothing_and_keeps_the_strikes() {
    let mut blame = Blame::default();
    sees(&mut blame, &Set { points: [200, 60, 0, 0], ..QUIET });
    assert_eq!(destroyed(&mut blame), [warned_of_the_set(0, false)]);
    sees(&mut blame, &Set { points: [120, 60, 0, 0], restarts: 1, ..QUIET });
    // A late world of the run that is over, and one of a game that has computed its hits anew.
    sees(&mut blame, &Set { points: [200, 60, 0, 0], ..QUIET });
    sees(&mut blame, &Set { points: [20, 0, 0, 0], restarts: 1, ..QUIET });
    sees(&mut blame, &Set { points: [120, 60, 0, 0], restarts: 1, ..QUIET });
    assert_eq!(destroyed(&mut blame), [warned_of_the_set(0, true)]);
}

#[test]
fn a_friend_and_a_thing_count_together() {
    let mut play = Match::default();
    play.lives(1, 1.0);
    play.fire(0, 10_000, 0);
    assert_eq!(play.dies(), [warned(0, "scout")]);
    sees(&mut play.blame, &Set { points: [100, 0, 0, 0], ..QUIET });
    assert_eq!(destroyed(&mut play.blame), [warned_of_the_set(0, true)]);
}
