//! The use key at a friend who holds his part of a pair out for a player.

use mission::story::PlayersPart;

use super::super::super::run::UseDoes;
use super::*;

/// The baker waits for a player, who does this part.
fn waits_for_a_player(part: PlayersPart) -> Watched {
    let mut watched = Watched::new();
    watched.waiting.insert(Spot::Character(name("baker")), part);
    watched
}

/// Who has pressed for the baker's pair by this look.
fn joined(watched: &mut Watched, players: &[(usize, Player)]) -> Option<usize> {
    let seen = watched.with_sight(1000, players, |watch, play, sight| watch.look(sight, &play.run, &play.world));
    seen.joined.get(&name("baker")).copied()
}

fn presses(x: f64, down: u64) -> Player {
    Player { presses: since(down).to_vec(), ..player(x, at(10.0, 1.2)) }
}

#[test]
fn the_key_at_a_friend_who_waits_offers_the_players_part_and_nothing_else() {
    for part in [PlayersPart::Takes, PlayersPart::Gives] {
        let mut watched = waits_for_a_player(part);
        watched.word = Some(FriendWord::Wait);
        let offered = watched.with_sight(1000, &[(0, player(9.0, at(10.0, 1.2)))], |_, play, sight| {
            let offers = offered(sight, &play.run, &play.world).into_values();
            offers.map(|offer| matches!(offer, Offer::Use(one) if one.does == UseDoes::Joins(part))).collect::<Vec<_>>()
        });
        assert_eq!(offered, [true], "{part:?}");
    }
}

#[test]
fn a_player_who_presses_within_reach_of_a_friend_who_waits_is_the_one() {
    let mut watched = waits_for_a_player(PlayersPart::Takes);
    assert_eq!(joined(&mut watched, &[(0, presses(9.0, 900))]), Some(0));
}

#[test]
fn a_press_too_far_from_him_does_nothing() {
    let mut watched = waits_for_a_player(PlayersPart::Takes);
    assert_eq!(joined(&mut watched, &[(0, presses(6.0, 900))]), None);
}

#[test]
fn of_two_who_press_between_two_looks_the_earlier_one_is_the_one() {
    let mut watched = waits_for_a_player(PlayersPart::Takes);
    assert_eq!(joined(&mut watched, &[(0, presses(9.0, 950)), (1, presses(9.0, 900))]), Some(1));
    let mut watched = waits_for_a_player(PlayersPart::Takes);
    assert_eq!(joined(&mut watched, &[(1, presses(9.0, 900)), (0, presses(9.0, 900))]), Some(0));
}
