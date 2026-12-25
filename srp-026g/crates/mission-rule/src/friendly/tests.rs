use crate::tables::{Character, Point, Tables};
use crate::*;

fn place(n: u8) -> Place {
    Place::new(n).unwrap()
}

/// The second place is a body; the others are players'.
fn tables() -> Tables {
    let points = [Point::at([1.0, 0.0, 0.0], 0.0).unwrap()];
    let bodies = [place(1)].into_iter().collect();
    Tables::of(bodies, &points, &[Character::default()], &[]).unwrap()
}

#[test]
fn each_players_fire_on_a_body_is_summed_apart_by_what_struck_and_what_burst() {
    let (tables, mut state) = (tables(), State::default());
    state.hurt_own(&tables, place(1), place(0), 0.25, false);
    state.hurt_own(&tables, place(1), place(2), 0.5, true);
    state.hurt_own(&tables, place(1), place(2), 0.000_01, false);
    assert_eq!(
        state.own_pain(place(1), 0),
        Pain {
            struck: 2_500,
            burst: 0
        }
    );
    assert_eq!(
        state.own_pain(place(1), 1),
        Pain {
            struck: 1,
            burst: 5_000
        }
    );
}

#[test]
fn a_hit_on_a_player_or_by_a_body_is_not_counted() {
    let (tables, mut state) = (tables(), State::default());
    state.hurt_own(&tables, place(0), place(2), 0.5, false);
    state.hurt_own(&tables, place(1), place(1), 0.5, false);
    assert_eq!(state, State::default());
}

#[test]
fn a_sum_goes_round_and_is_kept_in_the_world() {
    let (tables, mut state) = (tables(), State::default());
    for _ in 0..7 {
        state.hurt_own(&tables, place(1), place(0), 1.0, false);
    }
    assert_eq!(state.own_pain(place(1), 0).struck, 70_000_u32 as u16);
    assert_eq!(State::decode(&state.encode(), Layout::NOW), Some(state));
}

#[test]
fn a_restart_keeps_the_sums() {
    let (tables, mut state) = (tables(), State::default());
    state.hurt_own(&tables, place(1), place(0), 0.5, false);
    state.restart(1, PointRow::FIRST).unwrap();
    assert_eq!(state.own_pain(place(1), 0).struck, 5_000);
}
