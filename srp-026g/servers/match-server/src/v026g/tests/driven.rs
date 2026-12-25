//! The server's own bots (`MatchPlayer::driven`, `SRP_SERVER_BOTS`): places
//! with no client, entered and played by the match server
//! (`game/driven.rs`).

use survarium::v026g::maps::MapId;
use survarium::v026g::match_msgs::rules::state;
use survarium::v026g::match_msgs::snapshot::Tdm;
use survarium::v026g::match_msgs::{PlayerInput, ServerMessage, TICK_MS};

use super::{Bench, MAP_TDM, seat_bots, session_of, setup, setup_vs_bots};
use crate::v026g::drive::key;
use crate::v026g::{MatchEnd, MatchRegistry, Settings};

/// What a script's inputs must be: on the grid, with no bit a bot never
/// sends.
fn assert_bot_inputs(inputs: &[PlayerInput]) {
    for input in inputs {
        assert_eq!(input.time.ms, None, "on the 50 ms grid: {input:?}");
        assert_eq!(input.actions & key::NEVER, 0, "{input:?}");
    }
}

#[test]
fn the_servers_bot_enters_once_a_real_client_plays_and_its_inputs_reach_it() {
    let mut bench = Bench::with_driven(2, MAP_TDM, Settings::default(), &[1]);

    // Nobody simulates: the bot's place waits, with no client and no clock.
    bench.run(2_000);
    assert_eq!(bench.stages(), "");

    // The real client starts the match; the bot enters after it, ahead of
    // its clock, and the client hears it.
    bench.join(0);
    assert!(bench.until(2_000, |bench| bench.clients[0].entered() == [0, 1]));
    assert_eq!(bench.stages(), "L-");

    // Its script starts 2 s after its entry: the first input walks.
    assert!(bench.until(4_000, |bench| !bench.clients[0].relays_of(1).is_empty()));
    let first = bench.clients[0].relays_of(1)[0];
    assert_eq!(first.actions, key::FORWARD);
    assert_eq!(first.rotation, [0; 4]);

    // A whole run of the script: every input reaches the client, none of
    // them late (it would be moved or dropped, a fault of the client's
    // world), and the bot is no witness: one client vouches for the world.
    bench.run_long(30_000);
    let relays = bench.clients[0].relays_of(1);
    assert!(relays.len() >= 15, "{} inputs", relays.len());
    assert_bot_inputs(&relays);
    assert!(relays.iter().any(|input| input.actions == key::FIRE));
    assert!(relays.iter().any(|input| input.rotation != [0; 4]));
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert_eq!(bench.game().trusted_by(), 1);
    assert_eq!(bench.game().resyncs(0), 0);
    assert_eq!(bench.clients[0].model.syncs, 1);
    let moved = bench.clients[0].got(|message| match message {
        ServerMessage::MoveInput { .. } | ServerMessage::DiscardInput { .. } => Some(()),
        _ => None,
    });
    assert!(moved.is_empty());

    // The bot's team (1) runs out of tickets: the end is the real
    // client's world, and the bot's row says what it is.
    let at = bench.clock() / TICK_MS * TICK_MS + 100;
    bench.clients[0].sim.tdm_from = Some((
        at,
        Tdm {
            tickets: [58, 0],
            alive_players_mask: 0b01,
            active_players_mask: 0b11,
        },
    ));
    assert!(bench.until(12_000, |bench| bench.clients[0].told_to_leave));
    let result = bench.results.try_recv().expect("a result");
    assert_eq!(result.end, MatchEnd::ModeRule);
    assert_eq!(result.winner, Some(0));
    let bot = &result.players[1];
    assert!(bot.driven && bot.entered && !bot.left);
    assert_eq!((bot.session_id, bot.account_id), (0, 0));
    assert!(!result.players[0].driven);
    bench.assert_no_faults();
}

#[test]
fn a_client_that_comes_later_gets_the_bots_entry_and_inputs_from_the_history() {
    let mut bench = Bench::with_driven(3, MAP_TDM, Settings::default(), &[2]);
    bench.join(0);
    bench.until(2_000, |bench| bench.clients[0].entered() == [0, 2]);
    assert_eq!(bench.clients[0].entered(), [0, 2], "{}", bench.stages());
    // The bot has walked for a while before the second player comes.
    bench.run_long(6_000);
    assert!(!bench.clients[0].relays_of(2).is_empty());

    bench.join(1);
    // The bot's entry is in the world it starts from; its own comes after.
    assert!(bench.until(2_000, |bench| bench.clients[1].entered() == [1]));
    assert_eq!(bench.clients[0].entered(), [0, 2, 1]);
    bench.run_long(20_000);
    // From its start on it gets what the first client gets.
    let first = bench.clients[0].relays_of(2);
    let second = bench.clients[1].relays_of(2);
    assert!(!second.is_empty());
    assert!(first.ends_with(&second[second.len().saturating_sub(5)..]));
    assert_bot_inputs(&second);
    assert_eq!(bench.game().trusted_by(), 2);
    assert_eq!((bench.game().resyncs(0), bench.game().resyncs(1)), (0, 0));
    bench.assert_no_faults();
}

#[test]
fn a_match_left_to_the_servers_bot_is_over() {
    let mut bench = Bench::with_driven(2, MAP_TDM, Settings::default(), &[1]);
    bench.join(0);
    assert!(bench.until(2_000, |bench| bench.clients[0].entered() == [0, 1]));
    bench.run(3_000);
    // As in a match of real players only: the last one gone, it is over.
    bench.clients[0].leave();
    assert!(bench.until(5_000, |bench| bench.results.try_recv().is_ok()));
    assert!(bench.until(10_000, |bench| bench.registry.match_count() == 0));
    bench.assert_no_faults();
}

/// A match of one player against the server's bots ("Player vs Bots") goes
/// on while its player uploads the worlds it is asked for; one that stops
/// uploading for `Timing::pvb_stall` ends it, as one everyone left, and
/// the result says it was a match against bots.
#[test]
fn a_match_against_bots_whose_player_stops_uploading_is_over() {
    let mut settings = Settings::default();
    settings.timing.pvb_stall = std::time::Duration::from_secs(12);
    let mut bench = Bench::vs_bots(4, MAP_TDM, settings, &[1, 2, 3]);
    bench.join(0);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().len() == 4));
    // Its uploads keep it going well past the stall time.
    bench.run_long(30_000);
    assert!(bench.results.try_recv().is_err());
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);

    // Its game stops answering: over within the stall time and a request.
    bench.clients[0].no_uploads = true;
    let mut result = None;
    for _ in 0..25 {
        bench.run_long(1_000);
        if let Ok(over) = bench.results.try_recv() {
            result = Some(over);
            break;
        }
    }
    let result = result.expect("the match is over");
    assert_eq!(result.end, MatchEnd::Deserted);
    assert!(result.kind.vs_bots());
    // Its player is still in it: only the end says it was not played to
    // its end (the rewards pay such a match nothing).
    assert!(result.players[0].entered && result.players[0].present_at_end);
    assert!(bench.until(10_000, |bench| bench.clients[0].told_to_leave));
}

/// A match against bots its player leaves is over at once, as one
/// everyone left (`MatchEnd::Deserted`), with its player gone: what the
/// rewards pay nothing for (`session::v026g::rewards::Reward::forfeited`).
#[test]
fn a_match_against_bots_its_player_leaves_is_over_at_once() {
    let mut bench = Bench::vs_bots(4, MAP_TDM, Settings::default(), &[1, 2, 3]);
    bench.join(0);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().len() == 4));
    bench.run_long(10_000);
    assert!(bench.results.try_recv().is_err());

    bench.clients[0].leave();
    let mut result = None;
    for _ in 0..20 {
        bench.run(250);
        if let Ok(over) = bench.results.try_recv() {
            result = Some(over);
            break;
        }
    }
    let result = result.expect("the match is over within 5 s");
    assert_eq!(result.end, MatchEnd::Deserted);
    assert!(result.kind.vs_bots());
    let player = &result.players[0];
    assert!(player.entered && player.left && !player.present_at_end);
    assert!(result.players[1..].iter().all(|bot| bot.driven));
}

/// A match against bots whose player is in and whose game is silent from
/// now on, run until the server sees it time out (`Timing::client_timeout`).
fn vs_bots_timed_out(settings: Settings) -> Bench {
    let mut bench = Bench::vs_bots(4, MAP_TDM, settings, &[1, 2, 3]);
    bench.join(0);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().len() == 4));
    bench.run_long(10_000);
    assert!(bench.results.try_recv().is_err());
    bench.clients[0].silent = true;
    assert!(
        bench.until(12_000, |bench| bench.game().holds_place_for_rejoin()),
        "{}",
        bench.stages()
    );
    bench
}

/// Live, 2026-12-05: a player on a relay timed out three times, and each
/// match against bots was over on the spot. Now the match goes on 30 s
/// (`SRP_PVB_REJOIN_S`) with his place held: no leave goes out for it, its
/// seat stays, and his game, started anew within the window, comes back to
/// that place, from the newest world (which has his player: no entry of its
/// own is sent to it), and plays on.
#[test]
fn a_match_against_bots_holds_the_place_of_its_player_who_timed_out_until_it_is_back() {
    let mut bench = vs_bots_timed_out(Settings::default());
    assert!(bench.game().holds_place_for_rejoin());
    let hold = bench.registry.rejoin_hold(bench.match_id, 0).expect("the registry has the hold");
    assert_eq!(hold.place, 0);
    assert!(bench.registry.seat(session_of(0)).is_some(), "its seat stays");

    // 20 s on, past the old "everyone left" and `BOTS_ALONE`: still going.
    bench.run_long(20_000);
    assert!(bench.results.try_recv().is_err());
    assert!(bench.game().holds_place_for_rejoin());
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);

    // Its game started anew comes back with its session: into its place.
    bench.restart(0);
    bench.join(0);
    assert!(!bench.game().holds_place_for_rejoin());
    assert_eq!(bench.registry.rejoin_hold(bench.match_id, 0), None);
    // Its player is in the world it started from: no entry of its own.
    assert!(bench.clients[0].entered().iter().all(|&place| place != 0));
    // It plays on: the bots' inputs reach it, and the match runs.
    let relays = bench.clients[0].relays_of(1).len();
    bench.run_long(15_000);
    assert!(bench.clients[0].relays_of(1).len() > relays);
    assert!(bench.results.try_recv().is_err());
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(!bench.game().holds_place_for_rejoin());
    bench.assert_no_faults();
}

/// Nobody back within the window: the place leaves at the tick it would
/// have left at when it timed out, and the match is over as before, as one
/// everyone left (`MatchEnd::Deserted`: the rewards pay nothing for it).
#[test]
fn a_match_against_bots_whose_player_timed_out_and_is_not_back_is_over_after_the_window() {
    let mut bench = vs_bots_timed_out(Settings::default());
    assert!(bench.game().holds_place_for_rejoin());
    let held_at = bench.ms;
    let clock_at_timeout = bench.clock();
    // Over within the window and a little, and not before it.
    let mut result = None;
    while bench.ms < held_at + 35_000 {
        bench.run_long(250);
        if let Ok(over) = bench.results.try_recv() {
            result = Some(over);
            break;
        }
    }
    let result = result.expect("the match is over");
    let after = bench.ms - held_at;
    assert!((29_000..=31_000).contains(&after), "over {after} ms after the timeout");
    assert_eq!(result.end, MatchEnd::Deserted);
    assert!(result.kind.vs_bots());
    let player = &result.players[0];
    assert!(player.entered && player.left && !player.present_at_end);
    // It left at the timeout's tick (a roster lead on): its time in the
    // match ends there, not at the end of the window.
    assert!(player.time_in_match_ms <= clock_at_timeout + 1_000, "{player:?}");
    assert!(bench.until(10_000, |bench| bench.registry.match_count() == 0));
}

/// A room with bots and two players: the first times out while the second
/// plays (it leaves, as before, and keeps its seat), then the second times
/// out, the last one in, and its place is held. The first comes back to its
/// seat within the window: the hold ends there, and the place held leaves
/// at the current tick, not at its timeout's, which the game coming in
/// would read as another tick (a tick byte reaches only 6.35 s, match.md
/// section 1.3) and so keep that player's body to the end of the match.
#[test]
fn a_match_against_bots_ends_its_hold_when_another_player_comes_back() {
    let mut bench = Bench::vs_bots(4, MAP_TDM, Settings::default(), &[2, 3]);
    bench.join(0);
    bench.join(1);
    assert!(bench.until(3_000, |bench| bench.clients[1].entered().len() == 4));
    bench.run_long(10_000);

    // The first times out with the second in: it leaves, no place held.
    bench.clients[0].silent = true;
    assert!(
        bench.until(12_000, |bench| matches!(bench.stages().as_bytes().first(), Some(b'g' | b'-'))),
        "{}",
        bench.stages()
    );
    assert!(!bench.game().holds_place_for_rejoin());
    assert!(bench.registry.seat(session_of(0)).is_some(), "its seat stays");
    bench.run_long(5_000);

    // The second, the last one in, times out: its place is held.
    bench.clients[1].silent = true;
    assert!(
        bench.until(12_000, |bench| bench.game().holds_place_for_rejoin()),
        "{}",
        bench.stages()
    );
    bench.run_long(15_000);
    assert!(bench.results.try_recv().is_err());

    // The first is back to its seat: the hold ends, and the place held
    // leaves its world at the current tick.
    bench.restart(0);
    bench.join(0);
    assert!(!bench.game().holds_place_for_rejoin());
    assert_eq!(bench.registry.rejoin_hold(bench.match_id, 0), None);
    let left = |bench: &Bench| {
        bench.clients[0].got(|message| match message {
            ServerMessage::PlayerLeft { tick, player: 1 } => Some(*tick),
            _ => None,
        })
    };
    assert!(bench.until(3_000, |bench| !left(bench).is_empty()));
    let clock = bench.clock();
    let at = survarium::v026g::match_msgs::tick_time(left(&bench)[0], clock).expect("a time");
    assert!(
        at + 3_000 >= clock && at <= clock + 3_000,
        "the leave at {at} ms, the clock at {clock} ms"
    );

    // The match plays on with its player.
    bench.run_long(10_000);
    assert!(bench.results.try_recv().is_err());
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
}

/// A player who leaves by its own word (0xE0) gives its place up: the match
/// against bots is over at once, with no place held, as before.
#[test]
fn a_match_against_bots_its_player_leaves_by_its_own_word_holds_no_place() {
    let mut bench = Bench::vs_bots(4, MAP_TDM, Settings::default(), &[1, 2, 3]);
    bench.join(0);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().len() == 4));
    bench.run_long(10_000);
    bench.clients[0].leave();
    assert!(bench.until(2_000, |bench| bench.results.try_recv().is_ok()));
    assert_eq!(bench.registry.rejoin_hold(bench.match_id, 0), None);
    assert_eq!(bench.registry.seat(session_of(0)), None);
    assert!(bench.until(10_000, |bench| bench.registry.match_count() == 0));
}

/// While the server's bots play on their map, its player is asked for a world
/// every `Timing::pvb_world` (`SRP_PVB_WORLD_MS`): 2 s unless set (1 s while a
/// bot waits to see its body), more often when a client-test play sets it lower.
/// Without a map the bots run the stage 0 script and the match's own refresh holds.
#[test]
fn the_servers_bots_ask_for_worlds_as_often_as_set() {
    let uploads_in_20_s = |pvb_world_ms: u64| {
        let mut settings = Settings {
            maps: Some(walking_map()),
            ..Settings::default()
        };
        settings.timing.pvb_world = std::time::Duration::from_millis(pvb_world_ms);
        let mut bench = Bench::with_driven(2, MAP_TDM, settings, &[1]);
        bench.join(0);
        bench.run_long(5_000);
        let before = bench.clients[0].uploads;
        bench.run_long(20_000);
        bench.clients[0].uploads - before
    };
    let default = uploads_in_20_s(u64::from(crate::v026g::DEFAULT_PVB_WORLD_MS));
    let dense = uploads_in_20_s(500);
    // Every 2 s (or 1 s while a bot waits for its body): 10 to 20 in 20 s; every 0.5 s: about 40.
    assert!((8..=21).contains(&default), "{default} uploads at the default");
    assert!(dense >= 30 && dense > default + 15, "{dense} uploads at 500 ms against {default} at the default");
}

#[test]
fn a_match_only_the_servers_bots_are_in_is_never_started_and_is_given_up() {
    // No client ever comes: the match is never run, and given up as one
    // nobody came to.
    let mut bench = Bench::with_driven(2, MAP_TDM, Settings::default(), &[0, 1]);
    assert!(bench.until(150_000, |bench| bench.results.try_recv().is_ok()));
    assert_eq!(bench.stages(), "");
    assert_eq!(bench.registry.match_count(), 0);
}

#[test]
fn the_servers_bots_have_no_seats_and_share_session_zero() {
    let registry = MatchRegistry::new("127.0.0.1", 1236);
    let mut setup = setup_vs_bots(4, MAP_TDM);
    for place in [2, 3] {
        let player = &mut setup.players[place];
        (player.driven, player.session_id, player.account_id) = (true, 0, 0);
    }
    registry
        .create(setup)
        .expect("two bots of session 0 are no clash");
    assert!(registry.seat(0).is_none());
    // Nor can a bot be put into a match being played.
    let mut late = super::setup(1, MAP_TDM).players.remove(0);
    late.driven = true;
    assert!(registry.join_running(1, late).is_err());
}

/// The bots' pocket stacks are made with the store of the bots' tuning (`kit.pocket_store`): the lobby builds the default and a
/// registry on the old store has its bots' kits made again with the stack's count in storage; a human's profile is not touched.
#[test]
fn a_registry_makes_the_bots_kits_with_the_store_of_the_bot_tuning() {
    use crate::v026g::bots::pockets::ProfilePockets;
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, PocketStore, RusherKits, bot_profile};
    let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
    for (store, stored) in [(PocketStore::PerMatch, None), (PocketStore::PerLife, Some(100))] {
        let registry = MatchRegistry::new("127.0.0.1", 1236)
            .with_bot_pockets(survarium::v026g::loadouts::BotPocketKit::stored(store));
        let mut setup = setup_vs_bots(4, MAP_TDM);
        let human = setup.players[0].profile.clone();
        let team = setup.players[2].profile.team;
        for place in [2, 3] {
            let player = &mut setup.players[place];
            (player.driven, player.session_id, player.account_id) = (true, 0, 0);
            player.profile = bot_profile(place, team, BotRole::ALL[0], equipment);
        }
        let ticket = registry.create(setup).expect("a match with two bots");
        let formed = registry.formed(ticket.match_id).expect("it is formed");
        // As it came but for the match's Keeper draw, which every profile gets (main's patch 109).
        let mut human = human.clone();
        survarium::v026g::keeper::give(&mut human, formed.keeper);
        assert_eq!(formed.profiles[0], human, "a human's profile is as it came");
        for place in [2, 3] {
            let pockets = ProfilePockets::of_profile(&formed.profiles[place], true).expect("a bot has kits");
            for pocket in pockets.kits()[0].iter().flatten() {
                assert_eq!(pocket.stored, Some(stored.unwrap_or_else(|| u32::from(pocket.units))), "{store:?} {pocket:?}");
            }
            assert_eq!(formed.profiles[place].name, bot_profile(place, team, BotRole::ALL[0], equipment).name);
        }
    }
}

/// A 60 x 60 m floor for the map of [`MAP_TDM`] with two stations to walk
/// to, written where `SRP_MAPDATA_DIR` would point: a store that has not
/// loaded it yet, and its project.
fn walking_map_file() -> (std::sync::Arc<crate::v026g::bots::maps::Maps>, &'static str) {
    walking_map_file_of(MAP_TDM, Vec::new())
}

/// [`walking_map_file`] for this map, with these on the floor.
pub(super) fn walking_map_file_of(
    map: MapId,
    more: Vec<mapdata::Library>,
) -> (std::sync::Arc<crate::v026g::bots::maps::Maps>, &'static str) {
    use mapdata::{Library, MapData, Placement, Vec3, WalkerBehaviour};

    let project = survarium::v026g::maps::map_mode(map).unwrap().project;
    let floor = Library {
        name: "floor".into(),
        vertices: vec![
            Vec3::new(-30.0, 0.0, -30.0),
            Vec3::new(30.0, 0.0, -30.0),
            Vec3::new(30.0, 0.0, 30.0),
            Vec3::new(-30.0, 0.0, 30.0),
        ],
        faces: vec![
            mapdata::library::Face::unknown([0, 2, 1], WalkerBehaviour::Walk),
            mapdata::library::Face::unknown([0, 3, 2], WalkerBehaviour::Walk),
        ],
        primitives: 0,
    };
    let map = MapData {
        project: project.into(),
        levelmap_min: Vec3::new(-30.0, 0.0, -30.0),
        levelmap_max: Vec3::new(30.0, 1.0, 30.0),
        stations: vec![mapdata::project::Station::at(Vec3::new(20.0, 0.0, 20.0)), mapdata::project::Station::at(Vec3::new(20.0, 0.0, -20.0))],
        placements: (0..=more.len())
            .map(|library| Placement {
                library: library as u32,
                position: Vec3::ZERO,
                rotation: Vec3::ZERO,
                cgroup: 10,
                cmask: 20,
            })
            .collect(),
        libraries: [vec![floor], more].concat(),
        ..MapData::default()
    };
    // A folder of its own for each call: the tests that call this run in parallel threads of one process,
    // and one must not read the file while the other writes it.
    static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("srp-walking-map-{}-{call}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    map.write(&dir.join(mapdata::format::file_name(project)))
        .unwrap();
    (crate::v026g::bots::maps::Maps::new(Some(dir)), project)
}

/// [`walking_map_file`]'s store with its walk grid built.
pub(super) fn walking_map() -> std::sync::Arc<crate::v026g::bots::maps::Maps> {
    walking_map_of(MAP_TDM)
}

/// [`walking_map`] for this map.
pub(super) fn walking_map_of(map: MapId) -> std::sync::Arc<crate::v026g::bots::maps::Maps> {
    built(walking_map_file_of(map, Vec::new()))
}

/// [`walking_map_of`] with a wall 4 m high along the middle, from its southern edge to its centre.
pub(super) fn walled_map_of(map: MapId) -> std::sync::Arc<crate::v026g::bots::maps::Maps> {
    use mapdata::{Library, Vec3, WalkerBehaviour, library::Face};

    let corner = |y, z| Vec3::new(0.0, y, z);
    let wall = Library {
        name: "wall".into(),
        vertices: vec![corner(0.0, -30.0), corner(0.0, 0.0), corner(4.0, 0.0), corner(4.0, -30.0)],
        faces: [[0, 1, 2], [0, 2, 3], [0, 2, 1], [0, 3, 2]]
            .map(|face| Face::unknown(face, WalkerBehaviour::Walk))
            .into(),
        primitives: 0,
    };
    built(walking_map_file_of(map, vec![wall]))
}

/// [`walking_map_of`] with a floor 3 m over the ground in the middle, 10 m wide, and a ramp up to it from the south.
pub(super) fn map_with_a_storey_of(map: MapId) -> std::sync::Arc<crate::v026g::bots::maps::Maps> {
    use mapdata::{Library, Vec3, WalkerBehaviour, library::Face};

    let across = |y, z| [Vec3::new(-5.0, y, z), Vec3::new(5.0, y, z)];
    let storey = Library {
        name: "storey".into(),
        vertices: [across(0.0, -15.0), across(3.0, -5.0), across(3.0, 5.0)].concat(),
        faces: [[0, 2, 1], [1, 2, 3], [2, 4, 3], [3, 4, 5], [0, 1, 2], [1, 3, 2], [2, 3, 4], [3, 5, 4]]
            .map(|face| Face::unknown(face, WalkerBehaviour::Walk))
            .into(),
        primitives: 0,
    };
    built(walking_map_file_of(map, vec![storey]))
}

fn built(
    (maps, project): (std::sync::Arc<crate::v026g::bots::maps::Maps>, &'static str),
) -> std::sync::Arc<crate::v026g::bots::maps::Maps> {
    use crate::v026g::bots::maps::MapState;

    // The build is over when the store says so: ready, or absent with its reason. Its length is the machine's
    // load (a fixed 20 s timed out on a loaded host while the build was still going); the bound only stops a hang.
    let started = std::time::Instant::now();
    loop {
        match maps.get(project) {
            MapState::Ready(_) => break,
            MapState::Absent(reason) => panic!("the walking map was not built: {reason}"),
            MapState::NotPrebuilt(reason) => panic!("the walking map was not built: {reason}"),
            MapState::Loading | MapState::Waiting(_) => {
                assert!(started.elapsed().as_secs() < 600, "the walking map's build hangs: {:?}", maps.get(project));
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
    maps
}

#[test]
fn with_the_map_the_servers_bot_sees_its_body_in_the_worlds_and_walks_smoothly() {
    use survarium::v026g::match_msgs::motion::Tail;
    use survarium::v026g::match_msgs::players::PlayerState;

    let settings = Settings {
        maps: Some(walking_map()),
        ..Settings::default()
    };
    // The bot's draws are seeded by the match id: a fixed one plays the same each run.
    let mut bench = Bench::with_driven_from_id(2, MAP_TDM, settings, &[1], 0x5EED_0001);
    // The real client's worlds have the bot's body standing at (-20, 0, 0)
    // (the physics frame mirrors z), facing +z.
    let items = bench.untouched_items(1);
    let sim = &mut bench.clients[0].sim;
    sim.player_states[1] = Some(PlayerState {
        current_index: 0,
        target_index: 0,
        pickup: weapon_pickup::Record::EMPTY,
        items,
        alive: true,
        has_to_die: false,
        look_pitch: 0.0,
        rotation_y: 0.0,
        actions_mask: 0,
        effects: 0,
    });
    sim.player_tails[1] = Some(Tail {
        time_ms: 0,
        speed: 0.0,
        health: 1.0,
        inserted_time_ms: 100,
        physics_position: Some([-20.0, 0.9, 0.0]),
        crouching: false,
        sprinting: false,
        recent_hits: Vec::new(),
        leg_damage_ends: [None, None],
        leg_last_hits: [0; 2],
    });
    bench.join(0);
    assert!(bench.until(2_000, |bench| bench.clients[0].entered() == [0, 1]));
    // The bots' tactics are built on a thread of their own, in real time.
    let started = std::time::Instant::now();
    while !bench.game().bots_have_map() {
        assert!(started.elapsed().as_secs() < 20, "no tactics");
        std::thread::sleep(std::time::Duration::from_millis(2));
        bench.step(5);
    }

    // Once a world shows its body and play has begun (after the 20 s
    // countdown) it heads for a station: forward, and turns that ease in,
    // none more than its turning speed allows (its own cap, raised by its
    // skill: A416d).
    assert!(bench.until(30_000, |bench| {
        bench.clients[0]
            .relays_of(1)
            .iter()
            .any(|input| input.actions & key::FORWARD != 0)
    }));
    bench.run_long(3_000);
    let relays = bench.clients[0].relays_of(1);
    assert_bot_inputs(&relays);
    let yaw = |input: &PlayerInput| {
        crate::v026g::drive::half_value(u16::from_le_bytes([input.rotation[0], input.rotation[1]]))
    };
    assert!(
        relays.iter().filter(|input| yaw(input) != 0.0).count() >= 3,
        "{relays:?}"
    );
    let cap = bench.game().driven_turn_cap(1).expect("the bot's motor");
    assert!(
        relays
            .iter()
            .all(|input| yaw(input).abs() <= cap * 0.05 + 1e-3),
        "a turn over its cap of {cap} rad/s: {relays:?}"
    );

    // The worlds keep showing the body where it stood: it is stuck, and
    // steps back to get out.
    assert!(bench.until(20_000, |bench| {
        bench.clients[0]
            .relays_of(1)
            .iter()
            .any(|input| input.actions & key::BACK != 0)
    }));
    // While it walks the client is asked for a world every 2 s (5 s
    // without bots).
    let asked = |bench: &Bench| {
        bench.clients[0]
            .got(|message| match message {
                ServerMessage::UploadRequest(_) => Some(()),
                _ => None,
            })
            .len()
    };
    let before = asked(&bench);
    bench.run_long(10_000);
    let during = asked(&bench) - before;
    assert!((4..=7).contains(&during), "{during} requests in 10 s");
    assert_eq!(bench.game().resyncs(0), 0);
    bench.assert_no_faults();
}

/// [entry clock] The bots enter after their map hold, in the poll that hands them their map, which takes 1 s more (as a
/// big map's `tactics_ready` on the server's one thread): their entries are stamped from the clock after that poll's work,
/// so they reach the client in sync ahead of its clock, as a human's entry does.
#[test]
fn the_bots_entries_after_a_slow_map_handover_are_stamped_after_it() {
    let settings = Settings {
        maps: Some(walking_map()),
        ..Settings::default()
    };
    // One human of 6 places is under the countdown's 4 (6 x 0.8): the countdown and the bots wait for their map.
    let mut bench = Bench::with_driven(6, MAP_TDM, settings, &[1, 2, 3, 4, 5]);
    let id = bench.match_id;
    let handover = |bench: &mut Bench, handover| {
        bench
            .server
            .games
            .get_mut(&id)
            .expect("the match is running")
            .set_bots_handover(handover);
    };
    // The match is made at the client's connect: its bots' map is held from then on.
    bench.clients[0].connect();
    assert!(bench.until(1_000, |bench| bench.clients[0].model.options.is_some()));
    handover(&mut bench, crate::v026g::game::Handover::Held);
    bench.clients[0].ready();
    assert!(bench.until(30_000, |bench| bench.stages().starts_with('L') && bench.clients[0].model.is_synced()));
    assert!(bench.until(2_000, |bench| bench.clients[0].entered() == [0]));
    bench.run(200);
    assert_eq!(bench.clients[0].entered(), [0], "the bots wait for their map");
    assert_eq!(bench.stages(), "L-----");

    // The bots' tactics are built on a thread of their own, in real time; the poll that hands them over takes 1 s.
    let slow = std::time::Duration::from_millis(1_000);
    handover(&mut bench, crate::v026g::game::Handover::Slow(slow));
    let started = std::time::Instant::now();
    let mut before = bench.clock();
    while !bench.game().bots_have_map() {
        assert!(started.elapsed().as_secs() < 20, "no tactics");
        std::thread::sleep(std::time::Duration::from_millis(2));
        before = bench.clock();
        bench.step(5);
    }
    let entries: Vec<u32> = bench
        .game()
        .events()
        .iter()
        .filter(|(_, who, entered)| *who != 0 && *entered)
        .map(|(at, _, _)| *at)
        .collect();
    assert_eq!(entries.len(), 5, "{:?}", bench.game().events());
    // From the poll's own time (`before` + 5 ms), the 1 s it took, and the lead.
    let after = before + 5 + slow.as_millis() as u32;
    assert!(entries.iter().all(|&at| at >= after), "{entries:?}, the poll's work ended at {after} ms");
    assert!(bench.until(2_000, |bench| bench.clients[0].entered().len() == 6));
    bench.assert_no_faults();
}

/// A room's match with bots, 5 v 5 with one player, on `maps`; he has it from the server and is not in it yet.
fn a_rooms_match(maps: std::sync::Arc<crate::v026g::bots::maps::Maps>) -> Bench {
    use session::matchmaking_policy::{BotFill, TeamFill};

    let mut setup = setup(10, MAP_TDM);
    setup.room_minimum = Some(1);
    setup.kind = session::v026g::match_kind::MatchKind::WithBots(
        session::v026g::match_kind::BotsFrom::Standing,
    );
    setup.bot_fill = Some(BotFill::Teams(TeamFill { a_side: 5 }));
    let settings = Settings {
        maps: Some(maps),
        ..Settings::default()
    };
    let driven = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    seat_bots(&mut setup, &driven);
    let mut bench = Bench::with_setup(setup, settings, &[], &driven, true);
    bench.clients[0].connect();
    assert!(bench.until(1_000, |b| b.clients[0].model.options.is_some()));
    bench
}

/// A map whose load panics leaves nobody alone in a room's match, which waits for its bots' map with no time limit: they come
/// in as on a map without a file, and play the simple script.
#[test]
fn a_rooms_match_has_its_bots_when_their_maps_load_panics() {
    use crate::v026g::bots::maps::MapState;

    let (maps, project) = walking_map_file();
    maps.panic_in_the_next_load("reading the map file");
    let started = std::time::Instant::now();
    while !matches!(maps.get(project), MapState::Absent(_)) {
        assert!(started.elapsed().as_secs() < 60, "it stays {:?}", maps.get(project));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let mut bench = a_rooms_match(maps);
    bench.clients[0].ready();
    assert!(bench.until(30_000, |b| b.clients[0].entered() == [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]));
    assert!(!bench.game().bots_have_map());
    assert_eq!(bench.game().rule_state(), state::COUNTDOWN);
    bench.assert_no_faults();
}

/// The first native solo Play on Cologne took 100 s to load the bot map
/// on a debug server. Neither the room nor the PvB timeout may start it early.
#[test]
fn a_rooms_match_waits_for_the_bot_map_before_spawning() {
    use crate::v026g::game::Handover;

    let mut bench = a_rooms_match(walking_map());
    let id = bench.match_id;
    bench
        .server
        .games
        .get_mut(&id)
        .unwrap()
        .set_bots_handover(Handover::Held);
    bench.clients[0].ready();
    assert!(bench.until(30_000, |b| b.clients[0].entered() == [0]));
    bench.run_long(100_000);
    assert_eq!(bench.clients[0].entered(), [0]);
    assert_eq!(bench.game().rule_state(), state::WAITING_FOR_PLAYERS);
    assert_eq!(bench.game().live_now(bench.now()).players, [5, 5]);
    bench
        .server
        .games
        .get_mut(&id)
        .unwrap()
        .set_bots_handover(Handover::Now);
    assert!(bench.until(3_000, |b| b.clients[0].entered()
        == [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]));
    assert!(bench.game().bots_have_map());
    assert_eq!(bench.game().rule_state(), state::COUNTDOWN);
    bench.assert_no_faults();
}

/// The game-level intake (`Game::observe_stock`) on bytes a live client wrote:
/// the roster place 2 is a real player's profile, and the worlds the client
/// uploads hold that player's state as recorded in a match of 20 places
/// (`bots/stock.rs` `live_kit`): a medkit and bandages, two of each in the
/// slots. The server's bot at that place counts them, with the key of the
/// kit's own slot order, though its standard kit knew no bandages.
#[test]
fn the_servers_bot_counts_the_drugs_a_live_clients_world_shows() {
    use crate::v026g::bots::stock::{Drug, live_kit::live_kit};
    use survarium::v026g::match_msgs::players::PlayerState;
    use survarium::v026g::match_msgs::static_info::MatchProfile;

    let live = live_kit();
    let mut setup = setup_vs_bots(3, MAP_TDM);
    let team = setup.players[2].profile.team;
    setup.players[2].profile = MatchProfile {
        team,
        ..live.profile.clone()
    };
    let settings = Settings {
        maps: Some(walking_map()),
        ..Settings::default()
    };
    let mut bench = Bench::with_setup(setup, settings, &[], &[2], false);
    let head = PlayerState::read(&live.state, live.profile.items.len()).expect("a state");
    for client in &mut bench.clients {
        client.sim.player_states = vec![None, None, Some(head.clone())];
        client.sim.player_raw = vec![None, None, Some(live.state.clone())];
    }
    bench.join(0);
    assert!(bench.until(2_000, |bench| bench.clients[0].entered() == [0, 2]));
    // Its standard kit knew two medkits and no bandages: the bandages and the
    // store are the world's.
    let standard = |bench: &Bench| {
        let pantry = bench.game().driven_pantry(2).expect("the bot");
        (pantry.in_hand(Drug::Medkit), pantry.in_hand(Drug::Bandages))
    };
    assert!(
        bench.until(30_000, |bench| standard(bench) == (2, 2)),
        "{:?}",
        standard(&bench)
    );
    let pantry = bench.game().driven_pantry(2).expect("the bot");
    assert_eq!(
        (pantry.total(Drug::Medkit), pantry.total(Drug::Bandages)),
        (22, 20),
        "the slots and the store"
    );
    assert_eq!(pantry.first(Drug::Bandages).map(|held| held.quick), Some(1));
    assert_eq!(pantry.first(Drug::Medkit).map(|held| held.quick), Some(0));
}

/// Two real clients and the server's bot (place 2) on a map the bots have
/// built tactics for, in the simulation: so the match has its bots' view.
/// `one_way`: the clients' one-way delays.
fn mapped_bench(one_way: Vec<u64>) -> Bench {
    let settings = Settings {
        maps: Some(walking_map()),
        ..Settings::default()
    };
    let mut bench = Bench::with_driven(3, MAP_TDM, settings, &[2]);
    bench.one_way = one_way;
    bench.join(0);
    bench.join(1);
    let started = std::time::Instant::now();
    while !bench.game().bots_have_map() {
        assert!(started.elapsed().as_secs() < 20, "no tactics");
        std::thread::sleep(std::time::Duration::from_millis(2));
        bench.step(5);
    }
    bench.run_long(8_000);
    bench
}

/// How late a player's inputs come, as the bots have it, is what the server
/// measures at the intake (`Game::input`: the match clock less the input's
/// tick), not the age of the last world: a player whose inputs come 110 ms
/// late is in the ping band 150 and over (lateness about 0.45 of the ping:
/// 68 ms and over), one whose inputs come on time is not, with the same old
/// world behind both.
#[test]
fn a_players_lateness_and_ping_band_come_from_the_intake_not_the_worlds_age() {
    let mut bench = mapped_bench(vec![]);
    let walk = |bench: &mut Bench, ahead: i32, inputs: usize| {
        for _ in 0..inputs {
            bench.clients[0].input(ahead, key::FORWARD);
            bench.run(50);
        }
        let clock = bench.clock();
        bench.game().driven_bots().unwrap().player_view(0, clock).unwrap()
    };
    let (late, _, band) = walk(&mut bench, -110, 60);
    assert!((110..170).contains(&late.late_ms), "{}", late.late_ms);
    assert_eq!(band, 3);
    let (prompt, _, band) = walk(&mut bench, 0, 120);
    assert!(prompt.late_ms < 60, "{}", prompt.late_ms);
    assert!(band < 3, "band {band}");
    // The last world is no younger for either.
    assert!(prompt.seen_at < bench.clock());
    bench.assert_no_faults();
}

/// An input later than the relay's reach (425 ms less the largest round
/// trip of the other players) is discarded at the intake before the bots
/// hear of it: their view of the player is as it was, its lateness
/// unmoved; one that is late but inside the reach is taken.
#[test]
fn an_input_later_than_the_relays_reach_never_reaches_the_bots() {
    // The other human: 150 ms each way, a 300 ms round trip, so the reach
    // of player 0 is 125 ms: a later input than that and the horizon
    // (250 ms) is dropped.
    let mut bench = mapped_bench(vec![0, 150, 0]);
    for _ in 0..40 {
        bench.clients[0].input(-10, key::FORWARD);
        bench.run(50);
    }
    let seen = |bench: &Bench| {
        let clock = bench.clock();
        let (body, last, _) = bench.game().driven_bots().unwrap().player_view(0, clock).unwrap();
        (body.late_ms, last)
    };
    let (late, last) = seen(&bench);
    assert!(late < 80 && last.is_some(), "{late} {last:?}");
    // 300 ms late: past the horizon and the reach.
    bench.clients[0].input(-300, key::BACK);
    bench.run(300);
    assert_eq!(seen(&bench), (late, last), "discarded: the bots never heard it");
    // 200 ms late: inside the horizon, taken (moved or relayed).
    let taken = bench.clients[0].input(-200, key::FORWARD);
    bench.run(300);
    let (later, last_now) = seen(&bench);
    assert!(later > late, "{later} against {late}");
    assert!(last_now.is_some_and(|tick| Some(tick) > last), "{last_now:?} {taken:?}");
    bench.assert_no_faults();
}

#[test]
fn a_solo_humans_bot_match_keeps_accepted_actions_for_replay() {
    use crate::v026g::{record, sur_convert};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let dir = std::env::temp_dir().join(format!(
        "srp-solo-pve-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let settings = Settings {
        record: Some(record::RecordSettings {
            dir: dir.clone(),
            min_players: 6,
            max_bytes: 1 << 20,
            replays: None,
        }),
        ..Settings::default()
    };
    let mut bench = Bench::vs_bots(2, MAP_TDM, settings, &[1]);
    bench.join(0);
    assert!(bench.until(2_000, |bench| bench.clients[0].entered() == [0, 1]));
    bench.run(4_000);
    let accepted = bench.clients[0].input(100, 0x8000_0021);
    bench.run(300);
    bench.clients[0].profile_input(1);
    bench.clients[0].input(3_000, 0x1234); // Refused: too far in the future.
    bench.run(300);
    bench.assert_no_faults();
    drop(bench);
    let mut path = None;
    for _ in 0..200 {
        path = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.extension().is_some_and(|e| e == "srprec")
                    && record::read(p).is_ok_and(|r| {
                        r.last().is_some_and(|r| {
                            r.kind == record::NOTE && r.bytes.starts_with(b"{\"dropped\"")
                        })
                    })
            });
        if path.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let path = path.expect("solo PvE recording was kept and closed");
    let records = record::read(&path).unwrap();
    let human: Vec<_> = records
        .iter()
        .filter(|r| r.kind == record::ACCEPTED_INPUT)
        .collect();
    assert_eq!(human.len(), 1, "only the accepted input is saved");
    assert_eq!(human[0].place, 0);
    assert_eq!(&human[0].bytes[4..8], &accepted.rotation);
    assert_eq!(&human[0].bytes[8..], &accepted.actions.to_le_bytes());
    assert!(
        records
            .iter()
            .any(|r| r.kind == record::ACCEPTED_PROFILE && r.place == 0)
    );
    let notes = record::read_notes(&path).unwrap();
    let (file, report) =
        sur_convert::convert_file(&path, &notes, b"config", sur_convert::Settings::default())
            .unwrap();
    assert!(report.inputs > 1, "human and bot inputs are present");
    // The key frames are the worlds the server took, each one recorded.
    let taken: Vec<record::AcceptedWorld> = records
        .iter()
        .filter(|r| r.kind == record::ACCEPTED_WORLD)
        .map(|r| record::AcceptedWorld::parse(&r.bytes).unwrap())
        .collect();
    assert!(!taken.is_empty(), "the initial world at least");
    assert_eq!(report.worlds_from, sur_convert::WorldsSource::Accepted);
    assert!(
        report
            .key_frames
            .iter()
            .all(|time| taken.iter().any(|world| world.time == *time)),
        "key frames {:?}, worlds taken {taken:?}",
        report.key_frames
    );
    let chunks = crate::v026g::sur::chunks(&file).unwrap();
    let events = crate::v026g::sur::read_body(
        &survarium::v026g::lzma2::unpack(chunks[2].1, 1 << 20).unwrap(),
    )
    .unwrap();
    assert!(events.iter().any(|r| {
        r.event
            .inputs
            .iter()
            .any(|(place, input)| *place == 0 && input.actions == 0x21)
    }));
    std::fs::remove_dir_all(dir).unwrap();
}

/// A player stands 10 m before the server's bot. How far it looks past him goes by its own reckoning of the two bodies: the worlds
/// keep its body where it stood, whatever it presses. Its aim is wide at first and settles, so not every shot has to be at him.
#[test]
fn the_servers_bot_raises_its_sights_and_shoots_at_an_enemy_before_it() {
    use survarium::v026g::match_msgs::motion::Tail;
    use survarium::v026g::match_msgs::players::PlayerState;

    const AWAY_M: f32 = 10.0;
    /// Half a man's width.
    const HALF_M: f32 = 0.3;
    const AIMED_FIRE: u32 = key::AIM | key::FIRE;
    let settings = Settings { maps: Some(walking_map()), ..Settings::default() };
    let mut bench = Bench::with_driven_from_id(2, MAP_TDM, settings, &[1], 0x5EED_0001);
    for (place, z) in [(1, 0.0), (0, AWAY_M)] {
        let items = bench.untouched_items(place);
        let sim = &mut bench.clients[0].sim;
        sim.player_states[place] = Some(PlayerState {
            current_index: 0,
            target_index: 0,
            pickup: weapon_pickup::Record::EMPTY,
            items,
            alive: true,
            has_to_die: false,
            look_pitch: 0.0,
            rotation_y: 0.0,
            actions_mask: 0,
            effects: 0,
        });
        sim.player_tails[place] = Some(Tail {
            time_ms: 0,
            speed: 0.0,
            health: 1.0,
            inserted_time_ms: 100,
            // The physics' frame mirrors z.
            physics_position: Some([0.0, 0.9, -z]),
            crouching: false,
            sprinting: false,
            recent_hits: Vec::new(),
            leg_damage_ends: [None; 2],
            leg_last_hits: [0; 2],
        });
    }
    bench.join(0);
    let fires = |input: &PlayerInput| input.actions & key::FIRE != 0;
    let first_shot = |bench: &Bench| bench.clients[0].relays_of(1).into_iter().find(fires);
    assert!(bench.until(40_000, |bench| first_shot(bench).is_some()), "it never fires");
    let first = first_shot(&bench).expect("a shot");
    assert!(first.actions & key::AIM != 0, "it fires from the hip: {first:?}");
    let shoots_at_him = |bench: &Bench| {
        let bots = bench.game().driven_bots().expect("the server's bots");
        let body = |place| bots.player_view(place, bench.clock()).expect("a body").0;
        let (bot, enemy) = (body(1), body(0));
        let to = enemy.feet - bot.feet;
        let past_m = ((-to.x).atan2(to.z) - bot.yaw) * to.x.hypot(to.z);
        bot.keys & AIMED_FIRE == AIMED_FIRE && past_m.abs() < HALF_M
    };
    assert!(bench.until(3_000, shoots_at_him), "it shoots past him for 3 s");
}
