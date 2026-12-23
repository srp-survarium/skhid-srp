//! A game that loads while a player is away learns the kit chosen last (`game/kit_choices.rs`).

use super::*;
use game::settle;
use survarium::v026g::match_msgs::{ServerMessage, TICK_MS, tick_byte};

/// The kit choices of `player` the client was sent: the tick's byte and the kit.
fn choices(client: &Client, player: u8) -> Vec<(u8, u8)> {
    client.got(|message| match message {
        ServerMessage::ProfileInputRelay { tick, player: of, value } if *of == player => {
            Some((*tick, *value))
        }
        _ => None,
    })
}

/// A match of players with three kits each.
fn three_kits(players: usize) -> Bench {
    let mut setup = setup(players, MAP_BATTERIES);
    for player in &mut setup.players {
        let kit = player.profile.kits[0].clone();
        player.profile.kits = vec![kit; 3];
    }
    Bench::with_setup(setup, Settings::default(), &[], &[], false)
}

/// Places 0 and 1 play, 1 chose the kits given and its game is gone; then 2 loads the match.
fn joined_after(chosen: &[u8]) -> Bench {
    let mut bench = three_kits(3);
    bench.join(0);
    bench.join(1);
    settle(&mut bench);
    for &kit in chosen {
        bench.clients[1].profile_input(kit);
        bench.run(300);
    }
    bench.clients[1].drop_link();
    assert!(bench.until(500, |b| b.clients[0].left() == [1]));
    bench.run(2_000);
    bench.join(2);
    bench
}

/// The newest choice alone, for the tick after its world: ahead of the world, which its game stands
/// still for.
#[test]
fn a_game_that_loads_gets_the_last_kit_of_a_player_who_is_away() {
    let bench = joined_after(&[1, 2]);
    let (_, world) = bench.clients[2].snapshots()[0];
    assert_eq!(choices(&bench.clients[2], 1), [(tick_byte(world + TICK_MS), 2)]);
    let first = |of: fn(&ServerMessage) -> bool| {
        bench.clients[2].taken.iter().position(of).expect("both came")
    };
    assert!(
        first(|m| matches!(m, ServerMessage::ProfileInputRelay { .. }))
            < first(|m| matches!(m, ServerMessage::Snapshot { .. }))
    );
    // The game that was there has the choices as they were made, and no more.
    assert_eq!(choices(&bench.clients[0], 1).iter().map(|(_, kit)| *kit).collect::<Vec<_>>(), [1, 2]);
    bench.assert_no_faults();
}

/// No choice, or none of a kit: every game has the place's lowest kit, and nothing is sent. A
/// profile input that is no kit choice does not hide the choice before it.
#[test]
fn only_a_choice_of_a_kit_is_told() {
    assert!(choices(&joined_after(&[]).clients[2], 1).is_empty());
    let switch = technical_skills::dead_mans_switch::INPUT;
    assert!(choices(&joined_after(&[switch]).clients[2], 1).is_empty());
    let bench = joined_after(&[1, switch]);
    assert_eq!(choices(&bench.clients[2], 1).iter().map(|(_, kit)| *kit).collect::<Vec<_>>(), [1]);
}

/// A player in the match is in the world with the next kit: nothing is sent.
#[test]
fn a_player_in_the_match_needs_no_word() {
    let mut bench = three_kits(3);
    bench.join(0);
    bench.join(1);
    settle(&mut bench);
    bench.clients[1].profile_input(2);
    bench.run(3_000);
    bench.join(2);
    assert!(choices(&bench.clients[2], 1).is_empty());
    bench.assert_no_faults();
}

/// Back in the match, the kit is in the next world: a game that loads after that gets nothing.
#[test]
fn a_player_who_came_back_needs_no_word() {
    let mut bench = three_kits(4);
    bench.join(0);
    bench.join(1);
    settle(&mut bench);
    bench.clients[1].profile_input(2);
    bench.run(300);
    bench.clients[1].drop_link();
    assert!(bench.until(500, |b| b.clients[0].left() == [1]));
    bench.run(2_000);
    bench.join(2);
    assert_eq!(choices(&bench.clients[2], 1).len(), 1);
    bench.restart(1);
    bench.join(1);
    bench.run(3_000);
    bench.join(3);
    assert!(choices(&bench.clients[3], 1).is_empty());
    bench.assert_no_faults();
}
