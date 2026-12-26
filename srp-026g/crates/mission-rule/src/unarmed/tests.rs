use super::*;
use crate::squad::Stance;
use crate::{CLIPS, Command};

fn place(at: u8) -> Place {
    Place::new(at).unwrap()
}

fn stow(state: &mut State, at: u8, stowed: bool) {
    state.stowed[usize::from(at)] = stowed;
    assert!(state.has(Command::Stow { place: place(at), stowed }));
}

#[test]
fn the_list_has_the_clip_that_an_unarmed_man_stands_with() {
    let rest = rest_clip().expect("the row is in scripts/motions/clips.tsv");
    assert!(rest.get() < CLIPS / 2, "a standing man's");
}

#[test]
fn a_man_or_a_player_is_unarmed_while_his_gun_is_away_and_a_fallen_one_is_not() {
    // a player's place and a body's
    for at in [0, 19] {
        let mut state = State::EMPTY;
        assert!(!state.unarmed(place(at)));
        stow(&mut state, at, true);
        assert!(state.unarmed(place(at)));
        stow(&mut state, at, false);
        assert!(!state.unarmed(place(at)));
    }
    let mut state = State::EMPTY;
    stow(&mut state, 0, true);
    state.squad.stances[0] = Stance::Down { since: 100, help: None };
    assert!(!state.unarmed(place(0)), "he keeps lying");
}
