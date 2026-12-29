//! A place is entered again only after its last leave was played
//! (`game/reentry.rs`).

use super::*;
use game::settle;
use survarium::v026g::match_msgs::snapshot;

/// Whether the player is in the match by the client's own simulation.
fn has(bench: &Bench, place: usize, player: usize) -> bool {
    bench.clients[place].sim.rule_at(bench.clock()).mask & (1 << player) != 0
}

/// The entries and leaves of the place, by the server.
fn changes(bench: &Bench, player: usize) -> Vec<bool> {
    let of = |(_, who, entered): &(u32, usize, bool)| (*who == player).then_some(*entered);
    bench.game().events().iter().filter_map(of).collect()
}

/// The player's game is lost, starts anew and loads at once.
fn return_at_once(bench: &mut Bench, player: usize) {
    bench.clients[player].drop_link();
    assert!(bench.until(500, |b| changes(b, player) == [true, false]));
    bench.restart(player);
    bench.clients[player].connect();
    assert!(bench.until(1_000, |b| b.clients[player].model.options.is_some()));
    bench.clients[player].ready();
}

fn all_have(bench: &Bench, player: usize) -> bool {
    (0..bench.clients.len()).all(|place| has(bench, place, player))
}

/// Back sooner than the others play its leave (it is sent 300 ms ahead, and shows in their reports
/// 500 ms after it): its entry waits for that, and every game takes it.
#[test]
fn a_player_back_before_its_leave_is_played_enters_after_it() {
    let mut bench = Bench::new(3, MAP_BATTERIES, Settings::default());
    bench.join_all();
    settle(&mut bench);
    return_at_once(&mut bench, 2);
    assert!(bench.until(300, |b| b.stages() == "LLh"), "{}", bench.stages());
    assert_eq!(changes(&bench, 2), [true, false]);
    assert!(bench.until(1_500, |b| changes(b, 2) == [true, false, true]));
    assert!(bench.until(10_000, |b| b.stages() == "LLL" && b.clients[2].model.is_synced()));
    bench.run_long(5_000);
    assert!(all_have(&bench, 2));
    assert_eq!([0, 1].map(|place| bench.game().resyncs(place)), [0, 0]);
    settle(&mut bench);
    bench.assert_no_faults();
}

/// A game that stands still for a moment and has not played the leave is waited for: it plays on and
/// takes the entry, with no resync.
#[test]
fn a_game_that_hangs_for_a_moment_is_waited_for() {
    let mut bench = Bench::new(3, MAP_BATTERIES, Settings::default());
    bench.join_all();
    settle(&mut bench);
    bench.clients[1].frozen_at = Some(bench.clients[1].clock());
    return_at_once(&mut bench, 2);
    bench.run(1_000);
    assert_eq!(bench.stages(), "LLh");
    bench.clients[1].frozen_at = None;
    assert!(bench.until(1_000, |b| changes(b, 2) == [true, false, true]));
    assert!(bench.until(10_000, |b| b.stages() == "LLL" && b.clients[2].model.is_synced()));
    bench.run_long(5_000);
    assert!(all_have(&bench, 2));
    assert_eq!([0, 1].map(|place| bench.game().resyncs(place)), [0, 0]);
    bench.assert_no_faults();
}

/// A game that does not go on is not waited for longer than 2 s: the player enters, and that game is
/// started again from a world that has the player.
#[test]
fn a_game_that_stands_still_starts_again_from_a_world_with_the_player() {
    let mut bench = Bench::new(3, MAP_BATTERIES, Settings::default());
    bench.join_all();
    settle(&mut bench);
    bench.clients[1].frozen_at = Some(bench.clients[1].clock());
    return_at_once(&mut bench, 2);
    bench.run(1_500);
    assert_eq!(bench.game().resyncs(1), 0);
    assert_eq!(changes(&bench, 2), [true, false]);
    assert!(bench.until(1_000, |b| changes(b, 2) == [true, false, true]));
    assert_eq!(bench.game().resyncs(1), 1);
    let entry = bench.game().events().last().unwrap().0;
    // Its window active again, it loads the others' world.
    bench.clients[1].frozen_at = None;
    assert!(bench.until(10_000, |b| {
        b.stages() == "LLL" && [1, 2].iter().all(|&place| b.clients[place].model.is_synced())
    }));
    let (_, world) = *bench.clients[1].snapshots().last().unwrap();
    assert!(world >= entry, "its world is of {world} ms, the entry at {entry} ms");
    bench.run_long(5_000);
    assert!(all_have(&bench, 2));
    assert_eq!(bench.game().resyncs(0), 0);
    bench.assert_no_faults();
}

/// A game that stands still goes on naming the tick it stopped at, one byte: 8 s later that reads as
/// a tick past the leave. It has played nothing.
#[test]
fn a_game_that_repeats_its_tick_has_not_played_the_leave() {
    let mut bench = Bench::new(3, MAP_BATTERIES, Settings::default());
    bench.join_all();
    settle(&mut bench);
    let stopped = bench.clients[1].horizon().expect("a world");
    bench.clients[1].frozen_at = Some(stopped);
    let crc = snapshot::crc(&bench.clients[1].sim.world(stopped));
    let stands_still = |bench: &mut Bench, ms: u64| {
        for _ in 0..ms / 100 {
            bench.clients[1].report(stopped, crc);
            bench.run(100);
        }
    };
    bench.clients[2].drop_link();
    stands_still(&mut bench, 8_000);
    assert_eq!((changes(&bench, 2), bench.game().resyncs(1)), (vec![true, false], 0));
    bench.restart(2);
    bench.clients[2].connect();
    stands_still(&mut bench, 300);
    bench.clients[2].ready();
    stands_still(&mut bench, 1_500);
    assert_eq!(bench.stages(), "LLh");
    stands_still(&mut bench, 1_000);
    assert_eq!(changes(&bench, 2), [true, false, true]);
    assert_eq!(bench.game().resyncs(1), 1);
    bench.clients[1].frozen_at = None;
    assert!(bench.until(10_000, |b| b.stages() == "LLL" && b.clients[2].model.is_synced()));
    bench.run_long(5_000);
    assert!(all_have(&bench, 2));
    bench.assert_no_faults();
}

/// The only other game stands still: nobody could give it a world, and the player could start from
/// no other than its. It is waited for, and takes the entry when it goes on.
#[test]
fn the_only_other_game_is_waited_for_as_long_as_it_stands_still() {
    let mut bench = Bench::new(2, MAP_BATTERIES, Settings::default());
    bench.join_all();
    settle(&mut bench);
    bench.clients[0].frozen_at = Some(bench.clients[0].clock());
    return_at_once(&mut bench, 1);
    bench.run_long(5_000);
    assert_eq!(bench.stages(), "Lh");
    assert_eq!(bench.game().resyncs(0), 0);
    bench.clients[0].frozen_at = None;
    assert!(bench.until(1_000, |b| changes(b, 1) == [true, false, true]));
    assert!(bench.until(10_000, |b| b.stages() == "LL" && b.clients[1].model.is_synced()));
    bench.run_long(5_000);
    assert!(all_have(&bench, 1));
    bench.assert_no_faults();
}

/// A player leaves a room's match before its countdown, and that place itself must stand in for the
/// clients' number: not before the games have played the leave, for they would drop the entry and
/// go on waiting for players.
#[test]
fn a_place_left_just_now_stands_in_after_its_leave_is_played() {
    let mut bench = Bench::room(&[0, 0, 0, 1, 1], MAP_BATTERIES, Settings::default(), 2);
    for place in [3, 4, 1, 2] {
        bench.join(place);
        if place == 4 {
            bench.clients[4].leave();
            bench.run(1_000);
        }
    }
    bench.clients[1].leave();
    let stands_in = |b: &Bench| changes(b, 1).len() == 3;
    assert!(bench.until(2_500, stands_in), "{:?}", bench.game().events());
    bench.run(1_000);
    for place in [2, 3] {
        let rule = bench.clients[place].sim.rule_at(bench.clock());
        assert_eq!(rule.state, survarium::v026g::match_msgs::rules::state::COUNTDOWN, "player {place}");
    }
    bench.assert_no_faults();
}
