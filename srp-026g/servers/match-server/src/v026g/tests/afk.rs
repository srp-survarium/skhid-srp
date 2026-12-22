//! Anti-AFK (`docs/notes/anti-afk.md`): a player without input for three
//! minutes of play is removed from the match, as a player who leaves.

use survarium::v026g::match_msgs::players::PlayerState;
use survarium::v026g::match_msgs::rules::state;

use super::{Bench, MAP_BATTERIES, session_of, setup};
use crate::v026g::afk::Setting;
use crate::v026g::{IdleRemoved, Settings};
use session::v026g::match_kind::MatchKind;

/// Six players, all alive in every world; `bots` places are test bots'.
fn bench_of(settings: Settings, kind: MatchKind, bots: &[usize]) -> Bench {
    bench_with_count(6, settings, kind, bots)
}

fn bench_with_count(count: usize, settings: Settings, kind: MatchKind, bots: &[usize]) -> Bench {
    let mut setup = setup(count, MAP_BATTERIES);
    setup.kind = kind;
    let mut bench = Bench::with_setup(setup, settings, bots, &[], false);
    alive(&mut bench, vec![true; count]);
    bench.join_all();
    bench
}

/// Every simulating client's worlds have the players alive or dead.
fn alive(bench: &mut Bench, alive: impl AsRef<[bool]>) {
    let alive: Vec<(bool, Vec<u32>)> =
        alive.as_ref().iter().enumerate().map(|(place, &alive)| (alive, bench.untouched_items(place))).collect();
    for client in &mut bench.clients {
        client.sim.player_states = alive
            .iter()
            .cloned()
            .map(|(alive, items)| {
                Some(PlayerState {
                    current_index: 0,
                    target_index: 0,
                    pickup: weapon_pickup::Record::EMPTY,
                    items,
                    alive,
                    has_to_die: false,
                    look_pitch: 0.0,
                    rotation_y: 0.0,
                    actions_mask: 0,
                    effects: 0,
                })
            })
            .collect();
    }
}

/// Time passes until play begins (the countdown done): the bench's ms then.
fn until_play(bench: &mut Bench) -> u64 {
    assert!(bench.until(40_000, |bench| bench.game().rule_state()
        == state::IN_PROCESS));
    bench.ms
}

/// `ms` pass with the players at `active` turning their view and pressing
/// keys every two seconds ([RL2] a move key, LEFT, going down and up: FIRE
/// alone is no input against bots).
fn play(bench: &mut Bench, ms: u64, active: &[usize]) {
    let end = bench.ms + ms;
    let mut keys = 0x1;
    while bench.ms < end {
        for &place in active {
            bench.clients[place].input(0, keys);
        }
        keys ^= 0x4;
        bench.run_long(2_000.min(end - bench.ms));
    }
}

/// The player at `place` was removed: its game told it left (0xEA with
/// its own index), the others that it left, and its seat freed.
fn removed(bench: &Bench, place: usize) -> bool {
    bench.clients[place].told_to_leave
        && bench
            .clients
            .iter()
            .enumerate()
            .filter(|(other, client)| *other != place && !client.closed)
            .all(|(_, client)| client.left().contains(&(place as u8)))
        && bench.registry.seat(session_of(place)).is_none()
}

#[test]
fn a_player_without_input_for_three_minutes_of_play_is_removed() {
    let mut bench = bench_of(Settings::default(), MatchKind::Normal, &[]);
    // The countdown does not count: 20 s and more passed since the join.
    let play_at = until_play(&mut bench);
    play(&mut bench, 175_000, &[1, 2, 3, 4, 5]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
    play(&mut bench, 15_000, &[1, 2, 3, 4, 5]);
    assert!(removed(&bench, 0), "{}", bench.stages());
    assert!(bench.ms - play_at <= 190_000);
    // srp is told once, with its character's name: the chat says so.
    let told: Vec<IdleRemoved> = bench.idle_removed.try_iter().collect();
    assert_eq!(
        told,
        [IdleRemoved {
            match_id: bench.match_id,
            account_id: 100,
            name: "player0".to_owned(),
            vs_bots: false,
        }]
    );
    // The others play on, the match with them.
    assert!(!bench.clients[1].told_to_leave && !bench.clients[2].told_to_leave);
    play(&mut bench, 200_000, &[1, 2, 3, 4, 5]);
    assert!(!bench.clients[1].told_to_leave && !bench.clients[2].told_to_leave);
    assert!(
        bench.idle_removed.try_recv().is_err(),
        "one removal, told once"
    );
    assert!(bench.results.try_recv().is_err());
    bench.assert_no_faults();
}

#[test]
fn an_input_starts_the_three_minutes_again() {
    let mut bench = bench_of(Settings::default(), MatchKind::Normal, &[]);
    until_play(&mut bench);
    play(&mut bench, 120_000, &[1, 2, 3, 4, 5]);
    // One turn of the view.
    play(&mut bench, 2_000, &[0, 1, 2, 3, 4, 5]);
    play(&mut bench, 170_000, &[1, 2, 3, 4, 5]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
    play(&mut bench, 20_000, &[1, 2, 3, 4, 5]);
    assert!(removed(&bench, 0));
}

#[test]
fn time_dead_does_not_count() {
    let mut bench = bench_of(Settings::default(), MatchKind::Normal, &[]);
    until_play(&mut bench);
    // Player 0 is dead in every world from here on, and never respawns.
    alive(&mut bench, [false, true, true, true, true, true]);
    play(&mut bench, 400_000, &[1, 2, 3, 4, 5]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
}

#[test]
fn time_its_game_is_not_heard_does_not_count() {
    let mut bench = bench_of(Settings::default(), MatchKind::Normal, &[]);
    let play_at = until_play(&mut bench);
    play(&mut bench, 100_000, &[1, 2, 3, 4, 5]);
    // Its game shows no running simulation for two minutes (no hash
    // report, no world): a hitch, a resync, a PC that froze. The others
    // vouch for the worlds all the while.
    bench.clients[0].no_hashes = true;
    bench.clients[0].no_uploads = true;
    play(&mut bench, 120_000, &[1, 2, 3, 4, 5]);
    bench.clients[0].no_hashes = false;
    bench.clients[0].no_uploads = false;
    // 100 s counted before: three minutes are reached 80 s on, not at once.
    play(&mut bench, 60_000, &[1, 2, 3, 4, 5]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
    play(&mut bench, 40_000, &[1, 2, 3, 4, 5]);
    assert!(removed(&bench, 0));
    assert!(bench.ms - play_at >= 300_000);
}

#[test]
fn a_private_rooms_match_removes_nobody() {
    let mut bench = bench_of(Settings::default(), MatchKind::PrivateRoom, &[]);
    until_play(&mut bench);
    play(&mut bench, 400_000, &[]);
    assert!(bench.clients.iter().all(|client| !client.told_to_leave));
    assert!(bench.idle_removed.try_recv().is_err());
}

#[test]
fn the_setting_off_removes_nobody() {
    let settings = Settings {
        anti_afk: Setting::Off,
        ..Settings::default()
    };
    let mut bench = bench_of(settings, MatchKind::Normal, &[]);
    until_play(&mut bench);
    play(&mut bench, 400_000, &[]);
    assert!(bench.clients.iter().all(|client| !client.told_to_leave));
    assert!(bench.idle_removed.try_recv().is_err());
}

#[test]
fn a_bot_is_never_removed() {
    // Place 2 is a test bot's: it never gives an input.
    let mut bench = bench_of(Settings::default(), MatchKind::Normal, &[2]);
    until_play(&mut bench);
    play(&mut bench, 400_000, &[0, 1, 3, 4, 5]);
    assert!(bench.clients.iter().all(|client| !client.told_to_leave));
    assert!(bench.idle_removed.try_recv().is_err());
    assert!(bench.registry.seat(session_of(2)).is_some());
}

#[test]
fn pvb_solo_and_bot_room_remove_afk_at_130s_even_with_one_human() {
    use session::v026g::match_kind::{BotsFrom, Entry};

    for kind in [
        MatchKind::WithBots(BotsFrom::Play),
        MatchKind::WithBots(BotsFrom::Room(Entry::Pin)),
    ] {
        let mut s = setup(4, MAP_BATTERIES);
        s.kind = kind;
        let mut bench = Bench::with_setup(s, Settings::default(), &[], &[1, 2, 3], true);
        alive(&mut bench, [true; 4]);
        bench.join(0);
        until_play(&mut bench);
        // Not removed before 130 s.
        play(&mut bench, 120_000, &[]);
        assert!(!bench.clients[0].told_to_leave);
        assert!(bench.idle_removed.try_recv().is_err());
        // Removed once 130 s elapse, even with only 1 human (bypasses PvP's humans <= 4 pause).
        play(&mut bench, 20_000, &[]);
        assert!(bench.clients[0].told_to_leave);
        assert!(bench.registry.seat(session_of(0)).is_none());
        let told: Vec<IdleRemoved> = bench.idle_removed.try_iter().collect();
        assert_eq!(
            told,
            [IdleRemoved {
                match_id: bench.match_id,
                account_id: 100,
                name: "player0".to_owned(),
                vs_bots: true,
            }]
        );
    }
}

#[test]
fn pvb_zero_activity_removes_at_300s_even_with_input_unless_active() {
    // Sends periodic inputs so input anti-AFK (130 s) never trips,
    // but has zero kills/deaths/assists/batteries/score -> kicked at 300 s.
    let mut bench = Bench::vs_bots(4, MAP_BATTERIES, Settings::default(), &[1, 2, 3]);
    alive(&mut bench, [true; 4]);
    bench.join(0);
    until_play(&mut bench);
    play(&mut bench, 290_000, &[0]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
    play(&mut bench, 20_000, &[0]);
    assert!(bench.clients[0].told_to_leave);
    let told: Vec<IdleRemoved> = bench.idle_removed.try_iter().collect();
    assert_eq!(told.len(), 1);
    assert!(told[0].vs_bots);
}

/// A PvB match whose player 0 plays (inputs every 2 s) and has `events` (tick from the play's start, event, count).
fn pvb_with_events(events: &[(u64, usize, u16)]) -> Bench {
    let mut bench = Bench::vs_bots(4, MAP_BATTERIES, Settings::default(), &[1, 2, 3]);
    alive(&mut bench, [true; 4]);
    bench.join(0);
    let play_at = until_play(&mut bench);
    for &(at, event, count) in events {
        bench.clients[0].sim.events_from.push(((play_at + at) as u32, 0, event, count));
    }
    bench
}

/// [RL2] A kill at 100 s starts the zero-activity window again: the player stays past 300 s, but the kill is no latch:
/// 300 s after it with no new deed, he is removed.
#[test]
fn pvb_zero_activity_a_kill_is_no_latch() {
    use survarium::v026g::match_msgs::snapshot::event;
    let mut bench = pvb_with_events(&[(100_000, event::KILL, 1)]);
    play(&mut bench, 330_000, &[0]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
    play(&mut bench, 90_000, &[0]);
    assert!(bench.clients[0].told_to_leave);
    assert_eq!(bench.idle_removed.try_iter().count(), 1);
}

/// [RL2] A death is no deed: dying at 100 s (in the statistics; the worlds keep him alive) does not keep the player past
/// 300 s of alive play with no deed.
#[test]
fn pvb_zero_activity_a_death_is_no_deed() {
    use survarium::v026g::match_msgs::snapshot::event;
    let mut bench = pvb_with_events(&[(100_000, event::DEATH, 1)]);
    play(&mut bench, 290_000, &[0]);
    assert!(!bench.clients[0].told_to_leave);
    play(&mut bench, 20_000, &[0]);
    assert!(bench.clients[0].told_to_leave);
    assert_eq!(bench.idle_removed.try_iter().count(), 1);
}

/// [RL2] Hits dealt are a deed: a hit every 100 s keeps a player who never kills.
#[test]
fn pvb_zero_activity_hits_dealt_are_deeds() {
    use survarium::v026g::match_msgs::snapshot::event;
    let hits: Vec<(u64, usize, u16)> = (1..=5u16).map(|k| (u64::from(k) * 100_000, event::BULLET_HIT, k)).collect();
    let mut bench = pvb_with_events(&hits);
    play(&mut bench, 600_000, &[0]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
}

#[test]
fn pvb_with_both_settings_off_removes_nobody() {
    let settings = Settings {
        pvb_anti_afk: Setting::Off,
        pvb_zero_activity: Setting::Off,
        ..Settings::default()
    };
    let mut bench = Bench::vs_bots(6, MAP_BATTERIES, settings, &[5]);
    alive(&mut bench, [true; 6]);
    for place in 0..5 {
        bench.join(place);
    }
    until_play(&mut bench);
    play(&mut bench, 400_000, &[]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
    assert!(bench.registry.seat(session_of(0)).is_some());
    assert!(bench.results.try_recv().is_err());
}

#[test]
fn a_player_who_leaves_is_no_idle_removal() {
    let mut bench = bench_of(Settings::default(), MatchKind::Normal, &[]);
    until_play(&mut bench);
    play(&mut bench, 30_000, &[0, 1, 2, 3, 4, 5]);
    // By its own word (0xE0): it leaves, nobody is told it was idle.
    bench.clients[0].leave();
    play(&mut bench, 30_000, &[1, 2, 3, 4, 5]);
    assert!(bench.registry.seat(session_of(0)).is_none());
    assert!(bench.idle_removed.try_recv().is_err());
}

#[test]
fn four_or_fewer_humans_are_exempt_even_with_a_test_bot() {
    for (count, bots) in [(2, &[][..]), (4, &[][..]), (5, &[4][..])] {
        let mut bench = bench_with_count(count, Settings::default(), MatchKind::Normal, bots);
        until_play(&mut bench);
        play(&mut bench, 400_000, &[]);
        assert!(bench.clients.iter().all(|client| !client.told_to_leave));
        assert!(bench.idle_removed.try_recv().is_err());
        bench.assert_no_faults();
    }
}

#[test]
fn simultaneous_afk_kicks_stop_at_four_remaining_humans() {
    let mut bench = bench_of(Settings::default(), MatchKind::Normal, &[]);
    until_play(&mut bench);
    play(&mut bench, 400_000, &[]);
    assert_eq!(bench.idle_removed.try_iter().count(), 2);
    assert_eq!(
        bench
            .clients
            .iter()
            .filter(|client| client.told_to_leave)
            .count(),
        2
    );
    bench.assert_no_faults();
}

#[test]
fn a_departure_pauses_enforcement_when_only_four_remain() {
    let mut bench = bench_with_count(5, Settings::default(), MatchKind::Normal, &[]);
    until_play(&mut bench);
    play(&mut bench, 100_000, &[1, 2, 3, 4]);
    bench.clients[4].leave();
    play(&mut bench, 300_000, &[1, 2, 3]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
    bench.assert_no_faults();
}

#[test]
fn a_fifth_human_enables_enforcement_without_counting_the_exempt_time() {
    let mut bench = Bench::growing(4, MAP_BATTERIES, Settings::default());
    alive(&mut bench, [true; 4]);
    bench.join_all();
    until_play(&mut bench);
    play(&mut bench, 250_000, &[1, 2, 3]);
    assert!(bench.idle_removed.try_recv().is_err());
    let fifth = super::late_join::reserve(&mut bench);
    bench.join(fifth);
    alive(&mut bench, [true; 5]);
    play(&mut bench, 160_000, &[1, 2, 3, 4]);
    assert!(!bench.clients[0].told_to_leave);
    assert!(bench.idle_removed.try_recv().is_err());
    play(&mut bench, 40_000, &[1, 2, 3, 4]);
    assert!(removed(&bench, 0));
    assert_eq!(bench.idle_removed.try_iter().count(), 1);
    bench.assert_no_faults();
}
