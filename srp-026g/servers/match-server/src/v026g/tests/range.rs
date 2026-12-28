//! A shooting range match (`MatchKind::ShootingRange`): one player and eight of the server's places, its targets
//! (`range_targets.rs`), on the stations of the 0.69d range.

use session::v026g::match_kind::{BotsFrom, MatchKind};
use survarium::v026g::match_msgs::motion::Tail;
use survarium::v026g::match_msgs::players::PlayerState;
use survarium::v026g::match_msgs::rules::state;
use survarium::v026g::match_msgs::static_info::Start;
use survarium::v026g::shooting_range::{Stations, fixtures};

use super::{Bench, MAP_TDM, session_of, setup};
use crate::v026g::drive::key;
use crate::v026g::registry::{CreateError, GivenMatchId, JoinError, MatchPlayer, RangeError, Seat, start_of};
use crate::v026g::{MatchEnd, MatchRegistry, MatchSetup, Settings};

/// The donor's stations, for every range of a test registry (the test data has no range map).
fn stations() -> &'static Stations {
    Box::leak(Box::new(fixtures::donor_stations()))
}

/// A range's roster: the player at place 0 on team 0, the targets at 1 to 8 on team 1.
fn range_setup() -> MatchSetup {
    let mut setup = setup(9, MAP_TDM);
    setup.kind = MatchKind::ShootingRange;
    for (place, player) in setup.players.iter_mut().enumerate() {
        player.profile.team = u8::from(place > 0);
        if place > 0 {
            (player.driven, player.session_id, player.account_id) = (true, 0, 0);
        }
    }
    setup
}

/// A range match whose player's worlds show the eight targets alive at the donor's spawn points.
fn range_bench() -> Bench {
    let registry = MatchRegistry::new("127.0.0.1", 1236).with_range_stations(stations());
    let targets: Vec<usize> = (1..9).collect();
    let mut bench = Bench::with_registry(registry, range_setup(), Settings::default(), &[], &targets, false);
    let sim = &mut bench.clients[0].sim;
    for (place, (spawn, _)) in (1..9).zip(fixtures::SPAWNS) {
        sim.player_states[place] = Some(PlayerState {
            current_index: 0,
            target_index: 0,
            pickup: weapon_pickup::Record::EMPTY,
            items: vec![1], // the fixture profile has one item
            alive: true,
            has_to_die: false,
            look_pitch: 0.0,
            rotation_y: 0.5,
            actions_mask: 0,
            effects: 0,
        });
        sim.player_tails[place] = Some(Tail {
            time_ms: 0,
            speed: 0.0,
            health: 1.0,
            inserted_time_ms: 100,
            // The capsule's centre, in the physics' frame (z mirrored).
            physics_position: Some([spawn[0], spawn[1] + 0.9, -spawn[2]]),
            crouching: false,
            sprinting: false,
            recent_hits: Vec::new(),
            leg_damage_ends: [None, None],
            leg_last_hits: [0; 2],
        });
    }
    bench
}

/// A range of one player and eight targets plays at once; the targets enter with the player and play their stations:
/// no input of theirs has a bit outside `FORWARD | CROUCH`; nobody else is let in; the player's leave ends it.
#[test]
fn a_shooting_range_plays_at_once_its_targets_only_stand_crouch_and_walk_and_it_ends_with_its_player() {
    let mut bench = range_bench();
    bench.join(0);
    let options = bench.clients[0].model.options.as_ref().expect("the static info");
    assert_eq!(options.start, Start::AtOnce, "no countdown, whatever its roster");
    // The targets enter once the player simulates: no map to wait for.
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().len() == 9), "{:?}", bench.clients[0].entered());
    assert!(bench.until(1_000, |bench| bench.game().rule_state() == state::IN_PROCESS));
    assert!(!bench.game().has_walkers(), "no fighting bot");

    // A while of play: the posts hold their stance (two crouch), the loops' walkers walk (their bodies here stay where
    // they are: they stop once the worlds show it).
    bench.run_long(30_000);
    let mut walked = 0;
    let mut crouched = 0;
    for place in 1..9u8 {
        let relays = bench.clients[0].relays_of(place);
        for input in &relays {
            assert_eq!(input.actions & !(key::FORWARD | key::CROUCH), 0, "target {place}: {input:?}");
            assert_eq!(input.time.ms, None, "on the 50 ms grid: {input:?}");
            assert_eq!(&input.rotation[2..], &[0, 0], "no pitch: {input:?}");
        }
        walked += usize::from(relays.iter().any(|input| input.actions == key::FORWARD));
        crouched += usize::from(relays.iter().any(|input| input.actions == key::CROUCH));
    }
    assert_eq!((walked, crouched), (2, 2), "two walkers, two crouched posts");
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(bench.results.try_recv().is_err());

    // Nobody can join it: not a late joiner, not a squad.
    let joiner = MatchPlayer {
        bot: false,
        driven: false,
        session_id: session_of(20),
        account_id: 120,
        profile: setup(1, MAP_TDM).players[0].profile.clone(),
        language: None,
        called: Default::default(),
    };
    assert_eq!(bench.registry.join_running(bench.match_id, joiner.clone()), Err(JoinError::Unavailable));
    assert_eq!(bench.registry.join_running_group(bench.match_id, vec![joiner]), Err(JoinError::Unavailable));
    assert_eq!(bench.registry.seat(session_of(20)), None);

    // The player leaves: it is over.
    bench.clients[0].leave();
    let mut result = None;
    for _ in 0..40 {
        bench.run(250);
        if let Ok(over) = bench.results.try_recv() {
            result = Some(over);
            break;
        }
    }
    let result = result.expect("over within 10 s of its player's leave");
    assert_eq!(result.end, MatchEnd::Deserted);
    assert_eq!(result.kind, MatchKind::ShootingRange);
    assert!(result.players[1..].iter().all(|target| target.driven));
    assert!(bench.until(10_000, |bench| bench.registry.match_count() == 0));
    bench.assert_no_faults();
}

/// A range is made only on a map with stations and with its roster, one player and the server's targets; no other
/// kind's start changes, and a range starts at once whatever its places.
#[test]
fn a_shooting_range_needs_stations_and_its_roster() {
    // The test data's maps have no stations.
    let plain = MatchRegistry::new("127.0.0.1", 1236);
    assert_eq!(plain.create(range_setup()), Err(CreateError::Range(RangeError::NoStations)));
    let registry = MatchRegistry::new("127.0.0.1", 1236).with_range_stations(stations());
    // Two players, or a target on the player's team, or a test bot: refused.
    let mut two = range_setup();
    two.players[1] = setup(2, MAP_TDM).players[1].clone();
    two.players[1].profile.team = 1;
    assert_eq!(registry.create(two), Err(CreateError::Range(RangeError::Roster)));
    let mut ally = range_setup();
    ally.players[3].profile.team = 0;
    assert_eq!(registry.create(ally), Err(CreateError::Range(RangeError::Roster)));
    let mut bot = range_setup();
    bot.players[0].bot = true;
    assert_eq!(registry.create(bot), Err(CreateError::Range(RangeError::Roster)));
    assert!(registry.create(range_setup()).is_ok());
    // The start: a range at once; the others as before, by their roster.
    for places in [1, 2, 9, 20] {
        assert_eq!(start_of(MatchKind::ShootingRange, places), Start::AtOnce);
        for kind in [MatchKind::Normal, MatchKind::PrivateRoom, MatchKind::WithBots(BotsFrom::Play)] {
            assert_eq!(start_of(kind, places), Start::of_roster(places), "{kind:?}");
        }
    }
}

/// A range's local host makes its match under the id its setup names (the one the lobby's `82` told the game): that id
/// seats the player; it is refused while a match has it; 0 and a static info's id are no such id; the ids the registry
/// picks itself never take it.
#[test]
fn a_match_is_made_under_a_given_id_once() {
    assert_eq!(GivenMatchId::new(0), None);
    assert_eq!(GivenMatchId::new(0x8000_1234), None);
    let given = GivenMatchId::new(0x1234_5678).expect("an id");
    let registry = MatchRegistry::new("127.0.0.1", 1236).with_range_stations(stations());
    let ticket = registry.create_growing_as(given, range_setup()).expect("made");
    assert_eq!(ticket.match_id, 0x1234_5678);
    assert_eq!(registry.seat(session_of(0)), Some(Seat { match_id: 0x1234_5678, place: 0 }));
    let formed = registry.formed(0x1234_5678).expect("formed");
    assert!(formed.growing_roster, "the range's pool is the growing roster's");
    assert_eq!(formed.places.len(), 9);
    // Another player's range under the same id: refused, nothing seated.
    let mut other = range_setup();
    other.players[0].session_id = session_of(30);
    assert_eq!(registry.create_growing_as(given, other.clone()), Err(CreateError::IdInUse(0x1234_5678)));
    assert_eq!(registry.seat(session_of(30)), None);
    // The registry's own ids go on beside it.
    let own = registry.create_growing(other).expect("made under an id of its own");
    assert_ne!(own.match_id, 0x1234_5678);
    assert_eq!(registry.match_count(), 2);
}
