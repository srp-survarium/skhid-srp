//! A mission match (`MatchKind::Mission`): its players and the server's places, the bodies of its people, on a mission's
//! map.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ::mission::cast::{Character, Group, Missing, People, RollCall, Routine, Start};
use ::mission::map::{Entry as MayEnter, Point, Position};
use ::mission::motions::{Act, Gesture, Pair, Pose};
use ::mission::shared::Bearing;
use ::mission::story::{Deed, Event, Fires, Gesturing, Happening, Led, Order, Pairing, Partners, PlayersPart, Rule, Stage, Step, Timing};
use ::mission::things::{Find, Found, Target, Trap, is_in_reach};
use ::mission::words::{Base, BodyPart, Formation, Gun, How};
use ::mission::{Arrival, Company, DeadEnd, Humans, Language, Metres, Mission, Name, Seconds, Span, Spot, Text, Whereabouts, Who};
use mapdata::motion::keys;
use mission_rule::{Comes, Command, Life, Place, Side, SoundRow, TrapRow, Value, Verdict, View};
use session::v026g::match_kind::{MatchKind, MissionLevel};
use srp_validate::panel::Line;
use survarium::v026g::maps::{self, MapId};
use survarium::v026g::lobby::Reason;
use survarium::v026g::match_msgs::{PlayerInput, ServerMessage, WireTime, id};
use survarium::v026g::match_msgs::motion::Tail;
use survarium::v026g::match_msgs::players::PlayerState;
use survarium::v026g::match_msgs::rules::state;
use survarium::v026g::match_msgs::static_info::{self, KIT_NOT_LOADED, OptionsBeyond};
use survarium::v026g::skills::RESPAWN_TIME;

use super::client::Client;
use super::driven::{map_with_a_storey_of, walking_map_file_of, walking_map_of, walled_map_of};
use super::{Bench, MAP_BATTERIES, MAP_TDM, seat_bots, session_of, setup, setup_vs_bots};
use crate::v026g::backfill::{self, Dropped};
use crate::v026g::bots::maps::{MapState, Maps};
use crate::v026g::drive::{half_value, key};
use crate::v026g::game::{BOTS_ALONE, Handover};
use mission_run::meadow::Bell;
use crate::v026g::missions::{APART, CalmHappens, Missions, row_at};
use crate::v026g::registry::{CreateError, JoinError, MatchPlayer};
use crate::v026g::scripted::HORIZON_MS;
use crate::v026g::{MatchEnd, MatchRegistry, MatchResult, MatchSetup, Settings, record, sur_convert, world_check};

mod actors;
mod ease;
mod pastimes;
mod seated_pair;
mod teleport;

/// The mission's map of the test data.
pub(in crate::v026g) fn missions_map() -> MapId {
    maps::missions().next().expect("the test data has one").id
}

fn name(word: &str) -> Name {
    Name::new(word).expect("a name")
}

/// A mission for so many players: first a man who has no body yet, then so many who stand at its `meeting`, which is the
/// bridge or a tree, as it is drawn for the match. In its story nothing happens, and it can do without anybody.
fn mission(humans: Humans, standing: usize) -> Mission {
    let mut mission = without_traps();
    mission.head.humans = humans;
    mission.head.time_limit = Seconds(600.0);
    mission = with_rules(mission, Vec::new());
    let villagers = mission.cast.groups.get_mut(&name("villagers"));
    let people = &mut villagers.expect("villagers").people;
    let [People::Character(baker), .., People::Character(weaver)] = &people[..] else { panic!("{people:?}") };
    let starts = Some(Start { at: name("meeting"), has_body: true, pose: None, gun: None });
    let baker = Character { needed: None, ..baker.clone() };
    let weaver = Character { starts, needed: None, ..weaver.clone() };
    *people = [vec![People::Character(baker)], vec![People::Character(weaver); standing]].concat();
    mission
}

/// The kept mission has a trap on the bridge, where most of these tests have somebody come in.
fn without_traps() -> Mission {
    let mut mission = ::mission::kept_mission();
    mission.traps.clear();
    mission
}

/// The mission with these rules as its whole story, and no goal: the kept mission's other stages go, and their waves' men
/// with them, and what its people remark on.
fn with_rules(mut mission: Mission, rules: Vec<Rule>) -> Mission {
    let first = name("crossing");
    mission.remarks.clear();
    mission.head.stages.retain(|stage| *stage == first);
    mission.stages.retain(|stage, _| *stage == first);
    let stage = mission.stages.get_mut(&first).expect("the stage it begins in");
    *stage = Stage { chapter: None, goal: None, corpses: None, rules };
    mission
}

/// The mission with men who all begin calm. Many of the kept mission's are on guard from the start.
fn with_calm_men(mut mission: Mission) -> Mission {
    for profile in mission.shared.profiles.values_mut() {
        profile.starts_wary = false;
    }
    mission
}

/// What the story does once this happens.
fn once(happening: Happening, steps: Vec<Step>) -> Rule {
    let on = Event::Happening(happening);
    Rule { line: 1, on, prompt: None, needs: None, motion: None, only_if: None, fires: Fires::Once, steps }
}

/// What the story does once a player comes to the bridge.
fn at_the_bridge(steps: Vec<Step>) -> Rule {
    once(Happening::Enter { area: name("bridge_end"), who: Who::Humans }, steps)
}

/// Who stand somewhere when [`the_mission`] begins.
const STANDING: usize = 5;

/// The mission of the tests that need no other.
fn the_mission() -> Mission {
    mission(Humans { least: 1, most: 3 }, STANDING)
}

/// [`roster_on`] the missions' map of the test data.
fn roster(mission: &Mission, humans: usize) -> MatchSetup {
    roster_on(missions_map(), mission, humans)
}

/// The roster of this mission on this map: `humans` players, and behind them its people.
pub(in crate::v026g) fn roster_on(map: MapId, mission: &Mission, humans: usize) -> MatchSetup {
    let men = mission.cast.men();
    // A man who has no body from the start has none of his own.
    let bodies = men.len().min(usize::from(mission_rule::PLACES) - humans);
    let mut setup = setup(humans + bodies, map);
    setup.kind = MatchKind::Mission { level: MissionLevel::default() };
    let (players, bodies) = setup.players.split_at_mut(humans);
    for player in players {
        player.profile.team = 0;
    }
    for (body, man) in bodies.iter_mut().zip(men) {
        body.profile.team = Side::new(man.side).expect("a side").team();
    }
    // Armed as the server's bots are: it plays them, and arms nobody with an empty gun.
    let bodies: Vec<usize> = (humans..setup.players.len()).collect();
    seat_bots(&mut setup, &bodies);
    setup
}

/// A registry of a server that has this mission on the missions' map of the test data.
fn registry(mission: Mission) -> MatchRegistry {
    registry_on(missions_map(), mission)
}

/// A registry of a server that has this mission on this map.
pub(in crate::v026g) fn registry_on(map: MapId, mission: Mission) -> MatchRegistry {
    MatchRegistry::new("127.0.0.1", 1236).with_missions(Missions::one(map, mission))
}

/// The missions' map as the server's bots have it: an open floor.
pub(in crate::v026g) fn open_floor() -> Arc<Maps> {
    static MAPS: OnceLock<Arc<Maps>> = OnceLock::new();
    let floor = || {
        let mut maps = walking_map_of(missions_map());
        Maps::remove_scratch(&mut maps); // nothing drops a static
        maps
    };
    MAPS.get_or_init(floor).clone()
}

/// [`open_floor`] with a high wall along its middle, from its southern edge to its centre: whoever is behind it is not seen.
pub(in crate::v026g) fn walled_floor() -> Arc<Maps> {
    let mut maps = super::driven::walled_map_of(missions_map());
    Maps::remove_scratch(&mut maps);
    maps
}

/// The match of this roster on a server that has this mission. Unless the settings name other maps: a match on the missions' map
/// has [`open_floor`], and one on another map a store with nothing in it. It must not ask the floor's store, which would drop the
/// floor, under the tests beside it, to make room.
fn bench_of(mission: Mission, setup: MatchSetup, settings: Settings) -> Bench {
    let own_maps = || if setup.played.map().id == missions_map() { open_floor() } else { Maps::new(None) };
    let settings = Settings { maps: settings.maps.clone().or_else(|| Some(own_maps())), ..settings };
    bench_on(registry(mission), setup, settings)
}

/// The match of this roster on this server.
pub(in crate::v026g) fn bench_on(registry: MatchRegistry, setup: MatchSetup, settings: Settings) -> Bench {
    let places = setup.players.iter().enumerate();
    let bodies: Vec<usize> = places.filter(|(_, player)| player.driven).map(|(place, _)| place).collect();
    Bench::with_registry(registry, setup, settings, &[], &bodies, true)
}

/// A match of so many players and [`the_mission`].
fn mission_bench(humans: usize) -> Bench {
    let mission = the_mission();
    let setup = roster(&mission, humans);
    bench_of(mission, setup, Settings::default())
}

fn plays(bench: &Bench) -> bool {
    bench.game().rule_state() == state::IN_PROCESS
}

/// Both players of the match and its people are in the game of place 0, and it plays.
fn two_play(bench: &Bench) -> bool {
    bench.clients[0].entered().len() == 2 + STANDING && plays(bench)
}

/// A mission's people may come later or never: nobody waits for them.
/// A walk with no route cannot be drawn, and the draw panics. Here nothing has judged the mission before the match.
#[test]
fn a_panic_as_a_mission_is_drawn_makes_no_match_and_leaves_the_server_making_others() {
    let mut mission = with_a_patrol(2);
    for group in mission.cast.groups.values_mut() {
        if let Some(Routine::Patrol(patrol)) = group.life.as_mut() {
            patrol.routes.clear();
        }
    }
    let registry = MatchRegistry::new("127.0.0.1", 1236).with_missions(Missions::unjudged(missions_map(), mission.clone()));
    let refused = registry.create(roster(&mission, 1)).map(|ticket| ticket.match_id);
    let Err(CreateError::Unplayable(why)) = refused else { panic!("{refused:?}") };
    assert!(why.contains("route"), "{why}");
    registry.create(setup(2, MAP_TDM)).expect("another match");
}

/// The names over the heads and in the kill list are the roster's that each game is told: a mission's man is called there
/// as that player's language has him.
#[test]
fn each_game_is_told_the_missions_people_by_the_names_of_its_players_language() {
    let mission = mission(Humans { least: 1, most: 2 }, 0);
    let mut setup = roster(&mission, 2);
    setup.players[0].language = Some(Language::Ukrainian);
    setup.players[1].language = Some(Language::Russian);
    setup.players[2].called =
        [(Language::Ukrainian, "Яструб".to_owned()), (Language::Russian, "Ястреб".to_owned())].into();
    let written = setup.players[2].profile.name.clone();
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.join(0);
    bench.join(1);
    let told = |place: usize| bench.clients[place].model.options.as_ref().expect("options").players[2].name.clone();
    assert_eq!([told(0), told(1)], ["Яструб", "Ястреб"]);
    assert_eq!(bench.registry.formed(bench.match_id).expect("the match").profiles[2].name, written, "the match's records keep the name as it is written");
}

#[test]
fn a_mission_for_one_begins_with_one_player() {
    let mission = mission(Humans { least: 1, most: 1 }, 0);
    let setup = roster(&mission, 1);
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.join(0);
    assert!(bench.until(3_000, plays));
    assert_eq!(bench.clients[0].entered(), [0]);
    bench.assert_no_faults();
}

/// The players of a mission, so many, have come and are in step, one after another, and the server's bots are not given their
/// map: as long as the server reads it.
fn come_while_the_map_is_read(humans: usize) -> Bench {
    let mut bench = mission_bench(humans);
    come_while_held(&mut bench);
    for place in 1..humans {
        bench.join(place);
    }
    bench
}

/// The first player of this match comes and is in step, and the server's bots are not given their map.
fn come_while_held(bench: &mut Bench) {
    bench.clients[0].connect();
    assert!(bench.until(1_000, |bench| bench.clients[0].model.options.is_some()));
    hand_the_map(bench, Handover::Held);
    bench.clients[0].ready();
    assert!(bench.until(30_000, |bench| bench.stages().starts_with('L') && bench.clients[0].model.is_synced()));
}

/// How often the game of place `told` was told that the player of place `player` entered.
fn entries(bench: &Bench, told: usize, player: u8) -> usize {
    let is_his = |message: &ServerMessage| matches!(message, ServerMessage::PlayerEntered { player: who, .. } if *who == player);
    bench.clients[told].got(|message| is_his(message).then_some(())).len()
}

fn hand_the_map(bench: &mut Bench, handover: Handover) {
    let id = bench.match_id;
    bench.server.games.get_mut(&id).expect("the match is running").set_bots_handover(handover);
}

/// Until the server has read the mission's map nobody is in its match, its player neither: the clock, the story and the people
/// begin together, when the map is there.
#[test]
fn nothing_of_a_mission_begins_before_its_map_is_read() {
    let mut bench = come_while_the_map_is_read(1);
    bench.clients[0].say_on_panel(0, "L uk");
    let is_told_its_time = |bench: &Bench| bench.clients[0].panel_lines().iter().any(|line| line.starts_with("N "));
    bench.run(20_000);
    assert_eq!(bench.clients[0].entered(), [] as [u8; 0]);
    assert_eq!(bench.game().rule_state(), state::WAITING_FOR_PLAYERS);
    assert!(!is_told_its_time(&bench), "the story runs: {:?}", bench.clients[0].panel_lines());
    hand_the_map(&mut bench, Handover::Now);
    assert!(bench.until(3_000, |bench| plays(bench) && bench.clients[0].entered().len() == 1 + STANDING));
    assert!(bench.until(2_000, is_told_its_time), "{:?}", bench.clients[0].panel_lines());
    bench.assert_no_faults();
}

/// However long the map takes to read, the mission waits for it, and then begins whole.
#[test]
fn a_mission_waits_for_its_map_however_long_the_read_takes() {
    let mut bench = come_while_the_map_is_read(1);
    bench.run(90_000);
    assert!(bench.results.try_recv().is_err(), "the match is over");
    assert_eq!(bench.clients[0].entered(), [] as [u8; 0]);
    hand_the_map(&mut bench, Handover::Now);
    assert!(bench.until(3_000, |bench| plays(bench) && bench.clients[0].entered().len() == 1 + STANDING));
    bench.assert_no_faults();
}

/// Those who wait for the map may all go: the match is over then, as any that only the server's bots are left in.
#[test]
fn a_mission_is_over_when_everybody_leaves_while_its_map_is_read() {
    let mut bench = come_while_the_map_is_read(2);
    bench.clients[0].leave();
    bench.clients[1].leave();
    let limit = BOTS_ALONE + Duration::from_secs(1);
    assert_eq!(result_within(&mut bench, limit.as_millis() as u64), (MatchEnd::Deserted, None));
}

/// A game that uploads nothing while it is held is not taken for one that stands still: it does not play yet.
#[test]
fn a_held_player_who_uploads_nothing_is_not_dropped_as_stalled() {
    let mut settings = Settings::default();
    settings.timing.pvb_stall = Duration::from_secs(5);
    let mission = the_mission();
    let setup = roster(&mission, 1);
    let mut bench = bench_of(mission, setup, settings);
    come_while_held(&mut bench);
    bench.clients[0].no_uploads = true;
    let asked = bench.clients[0].upload_requests;
    bench.run(20_000);
    assert!(bench.clients[0].upload_requests > asked, "nobody asked it for a world");
    assert!(bench.results.try_recv().is_err(), "the match is over");
    hand_the_map(&mut bench, Handover::Now);
    assert!(bench.until(3_000, plays));
}

/// A second player who comes while the first is held is held too, and when the map is there each is let in once.
#[test]
fn players_held_together_are_each_let_in_once() {
    let mut bench = come_while_the_map_is_read(2);
    bench.run(5_000);
    assert_eq!([0, 1].map(|told| bench.clients[told].entered()), [[] as [u8; 0]; 2]);
    hand_the_map(&mut bench, Handover::Now);
    assert!(bench.until(3_000, two_play), "{:?}", bench.clients[0].entered());
    bench.run(5_000);
    for told in [0, 1] {
        assert_eq!([0, 1].map(|player| entries(&bench, told, player)), [1, 1], "as told to place {told}");
    }
    bench.assert_no_faults();
}

/// A player who leaves, or whose link breaks, while he is held is not let in when the map is there; the other one is.
#[test]
fn a_player_who_goes_while_he_is_held_is_not_let_in() {
    for goes in [Client::leave, Client::drop_link] {
        let mut bench = come_while_the_map_is_read(2);
        goes(&mut bench.clients[1]);
        bench.run(5_000);
        hand_the_map(&mut bench, Handover::Now);
        let is_with_his_people = |bench: &Bench| plays(bench) && bench.clients[0].entered().len() == 1 + STANDING;
        assert!(bench.until(3_000, is_with_his_people), "{:?}", bench.clients[0].entered());
        bench.run(5_000);
        assert_eq!([0, 1].map(|player| entries(&bench, 0, player)), [1, 0]);
    }
}

/// Its games are told that it is a mission; it plays at once; the worlds with the mission's own state are taken.
#[test]
fn a_mission_plays_at_once() {
    let mut bench = mission_bench(2);
    // The page outside the match server counts its players, no body of its people.
    let players = |bench: &Bench| bench.registry.live_matches(bench.now()).iter().map(|live| live.players).collect::<Vec<_>>();
    assert_eq!(players(&bench), [[2, 0]]);
    bench.join(0);
    bench.join(1);
    let options = bench.clients[0].model.options.as_ref().expect("the static info");
    let OptionsBeyond::Mission(tables) = &options.kind else { panic!("{:?}", options.kind) };
    let people = the_mission().cast.men().len();
    assert_eq!(tables.bodies(), (2..).map_while(Place::new).take(people).collect());
    assert_eq!(options.start, static_info::Start::AtOnce);
    assert!(bench.until(3_000, two_play), "{:?}", bench.clients[0].entered());
    let world_in_play = |bench: &Bench| bench.game().observed().is_some_and(|(time, _)| time > 30_000);
    assert!(bench.until(120_000, world_in_play), "{:?}", bench.game().observed());
    assert_eq!([0, 1].map(|player| bench.game().uploads_refused(player)), [0, 0]);
    assert_eq!(players(&bench), [[2, 0]], "its people are in");
    bench.assert_no_faults();
}

/// The games reckon it by the mode's seconds and the kit of the dead. The mission's men come back by its story alone.
#[test]
fn the_games_let_a_dead_player_back_in_after_the_time_of_the_level() {
    let mission = the_mission();
    let level = mission.head.difficulties.first().expect("a level");
    let respawn = mission.shared.difficulties[level].respawn.0 as f32;
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    let options = bench.clients[0].model.options.as_ref().expect("the static info");
    let mode = options.map.map().respawn_time as f32;
    let modifiers = |place: usize| options.players[place].kits.iter().map(|kit| kit.modifiers[RESPAWN_TIME]);
    for place in [0, 1] {
        let times: Vec<f32> = modifiers(place).map(|modifier| mode * (1.0 + modifier)).collect();
        assert!(!times.is_empty() && times.iter().all(|time| (time - respawn).abs() < 0.001), "{times:?}, not {respawn} s");
    }
    assert!((2..options.players.len()).flat_map(modifiers).all(|modifier| modifier == 0.0));
}

/// The life of `body` in this player's game now.
fn life(bench: &Bench, player: usize, body: u8) -> Option<Life> {
    let body = Place::new(body).expect("a place");
    bench.clients[player].sim.mission_at(bench.clock()).life(body)
}

/// The row of the match's tables that a life at this point of the map names. The rows of the players' respawns come before
/// the map's points.
fn row_of_point(mission: &Mission, point: &str) -> Option<usize> {
    row_at(mission, &name(point)).map(|row| usize::from(row.get()))
}

/// Each of its people enters where the mission has him, in his first kit. The man whom the story brings has no body yet.
#[test]
fn a_missions_people_begin_at_their_points() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    assert!(bench.until(3_000, two_play), "{:?}", bench.clients[0].entered());
    bench.run(5_000);
    let mut entered = bench.clients[0].entered();
    entered.sort_unstable();
    let standing = 3..3 + STANDING as u8;
    assert_eq!(entered, [0, 1].into_iter().chain(standing.clone()).collect::<Vec<u8>>());
    let with_the_players = 2 + STANDING as u8;
    assert_eq!(bench.game().live_now(bench.now()).players, [with_the_players, 0], "as the lobby is told");

    let client = &bench.clients[0];
    let options = client.model.options.as_ref().expect("the static info");
    let OptionsBeyond::Mission(tables) = &options.kind else { panic!("{:?}", options.kind) };
    let points = ::mission::kept_mission().map.points;
    let meeting = ["bridge", "tree_1"].map(|point| points[&name(point)].position);
    let first = life(&bench, 0, 3).expect("a life");
    let (point, character) = tables.rows(first).expect("rows of the match's tables");
    let [x, y, z] = point.position().map(f64::from);
    let is_there = |at: &Position| [at.x - x, at.y - y, at.z - z].iter().all(|away| away.abs() < 0.02);
    assert!(meeting.iter().any(is_there), "{:?}", point.position());
    assert_eq!(character.kit.get(), 0);
    for body in standing {
        assert_eq!(life(&bench, 0, body), Some(first), "body {body}");
    }
    bench.assert_no_faults();
}

/// Each place of a mission's trap has one from the first seconds on, in the match's tables and in the world of its games.
#[test]
fn a_missions_traps_lie_from_its_start() {
    let mut mission = the_mission();
    let players = mission.cast.players.clone();
    let trap = Trap { at: ["tree_1", "bridge"].map(name).into(), spares: [players].into(), told: Default::default() };
    mission.traps = [(name("snares"), trap)].into();
    let points = mission.map.points.clone();
    let setup = roster(&mission, 1);
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.join(0);
    assert!(bench.until(3_000, plays));
    bench.run(5_000);

    let client = &bench.clients[0];
    let OptionsBeyond::Mission(tables) = &client.model.options.as_ref().expect("the static info").kind else { panic!("no mission") };
    let rule = client.sim.mission_at(bench.clock());
    for (row, at) in [(0, "tree_1"), (1, "bridge")] {
        let row = TrapRow::new(row).expect("a row");
        let (point, spares) = tables.trap(row).expect("a row of the table");
        assert!((points[&name(at)].position.x - f64::from(point.position()[0])).abs() < 0.02, "{at}");
        assert!(spares.contains(Side::PLAYERS), "{at}");
        assert!(rule.laid(row), "{at}");
    }
    let next = TrapRow::new(2).expect("a row");
    assert!(tables.trap(next).is_none() && !rule.laid(next));
    bench.assert_no_faults();
}

/// All the traps a match can have go on one body's lane, two values each: who begins the match is not to wait for them.
#[test]
fn a_missions_traps_do_not_hold_up_its_first_man() {
    let mut mission = the_mission();
    // The first man of all, on whose lane the traps go, stands there as the match begins.
    mission.cast.groups.get_mut(&name("villagers")).expect("villagers").people.rotate_left(1);
    let trap = Trap { at: vec![name("tree_1"); 24], spares: mission.cast.sides.iter().cloned().collect(), told: Default::default() };
    mission.traps = [(name("snares"), trap)].into();
    let setup = roster(&mission, 1);
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.join(0);
    assert!(bench.until(3_000, |bench: &Bench| bench.clients[0].entered().len() == 1 + STANDING));

    let bodies = bench.clients[0].sim.entries().filter(|&(_, place)| place >= 1);
    let mut times: Vec<u32> = bodies.map(|(at, _)| at).collect();
    assert_eq!(times.len(), STANDING);
    times.dedup();
    assert_eq!(times.len(), 1, "one comes later than the rest: {times:?}");
}

/// Time passes in a match whose places from `first_body` on are bodies. A game that has a body in its match without a
/// life ends. So after every step a game that has been told to let one in knows the whole of its life by then.
fn run_with_lives(bench: &mut Bench, first_body: u8, ms: u64) {
    for _ in 0..ms.div_ceil(5) {
        bench.step(5);
        for (player, client) in bench.clients.iter().enumerate() {
            for (at, body) in client.sim.entries().filter(|&(_, place)| place >= first_body) {
                let life = client.sim.mission_at(at).life(Place::new(body).expect("a place"));
                assert!(life.is_some(), "body {body} enters the game of player {player} at {at} ms");
            }
        }
    }
}

/// From now on the game of place 0 shows this place's body standing here, or dead.
fn show(bench: &mut Bench, place: usize, stands: Option<[f32; 3]>) {
    show_in(bench, 0, place, stands);
}

/// [`show`] of one who stands and looks along `yaw`.
fn show_looking(bench: &mut Bench, place: usize, stands: [f32; 3], yaw: f32) {
    show(bench, place, Some(stands));
    bench.clients[0].sim.player_states[place].as_mut().expect("shown").rotation_y = yaw;
}

/// The same in the game of place `game`: two games that play have to show the same, or neither is believed.
fn show_in(bench: &mut Bench, game: usize, place: usize, stands: Option<[f32; 3]>) {
    let items = bench.untouched_items(place);
    let sim = &mut bench.clients[game].sim;
    sim.player_states[place] = Some(PlayerState {
        current_index: 0,
        target_index: 0,
        pickup: weapon_pickup::Record::EMPTY,
        items,
        alive: stands.is_some(),
        has_to_die: false,
        look_pitch: 0.0,
        rotation_y: 0.0,
        actions_mask: 0,
        effects: 0,
    });
    // A dead player's game still writes when this life came in: without that the server has never seen it live.
    sim.player_tails[place] = Some(Tail {
        time_ms: 0,
        speed: 0.0,
        health: 1.0,
        inserted_time_ms: 100,
        // The capsule's centre, in the physics' frame (z mirrored).
        physics_position: stands.map(|[x, y, z]| [x, y + 0.9, -z]),
        crouching: false,
        sprinting: false,
        recent_hits: Vec::new(),
        leg_damage_ends: [None, None],
        leg_last_hits: [0; 2],
    });
}

/// A mission with a patrol of so many that begins at the bridge. In a match of one player the baker, whom the story
/// brings, is at place 1, then come its men.
fn with_a_patrol(men: i64) -> Mission {
    let kept = ::mission::kept_mission();
    let [_, People::Unnamed { person, .. }, _] = &kept.cast.groups[&name("villagers")].people[..] else {
        panic!("{:?}", kept.cast)
    };
    with_a_patrol_of(vec![People::Unnamed { count: men, per_player: None, person: person.clone() }])
}

/// [`with_a_patrol`] of these men. They walk in single file, so that each after the first comes after the start.
fn with_a_patrol_of(men: Vec<People>) -> Mission {
    let mut mission = mission(Humans { least: 1, most: 3 }, 0);
    let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
    let Some(Routine::Patrol(patrol)) = &mut villagers.life else {
        panic!("the villagers walk a patrol");
    };
    patrol.formation = Some(Formation::Single);
    villagers.people.extend(men);
    mission
}

/// The match of one player and this mission. The server has the sight data of this map.
fn patrol_bench(mission: Mission, maps: Arc<Maps>) -> Bench {
    let setup = roster(&mission, 1);
    patrol_bench_of(mission, setup, maps)
}

/// [`patrol_bench`] with this roster; its first player is in.
fn patrol_bench_of(mission: Mission, setup: MatchSetup, maps: Arc<Maps>) -> Bench {
    patrol_bench_on(registry(mission), setup, maps)
}

/// [`patrol_bench_of`] on this server.
fn patrol_bench_on(server: MatchRegistry, setup: MatchSetup, maps: Arc<Maps>) -> Bench {
    let mut bench = bench_on(server, setup, Settings { maps: Some(maps), ..Settings::default() });
    bench.join(0);
    // The bots' tactics are built on a thread of their own, in real time, and nobody comes in before them.
    let started = Instant::now();
    while !bench.game().bots_have_map() {
        assert!(started.elapsed().as_secs() < 20, "no tactics");
        std::thread::sleep(Duration::from_millis(2));
        bench.step(5);
    }
    bench
}

/// The first man of the patrol, at place 2, is in, and has gone on from the bridge by its gap.
fn let_the_first_go_on(bench: &mut Bench) {
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&2) && plays(bench)));
    let [x, y, z] = bridge();
    show(bench, 2, Some([x - 4.5, y, z]));
}

fn bridge() -> [f32; 3] {
    let at = ::mission::kept_mission().map.points[&name("bridge")].position;
    [at.x, at.y, at.z].map(|metres| metres as f32)
}

/// With the map the server's bots play a mission's people: a man whose own line has him at a point stands there, and walks back
/// when his body is found somewhere else. The player is dead, so that he has nobody to look for.
#[test]
fn a_man_of_a_mission_keeps_to_his_place() {
    let kept = ::mission::kept_mission();
    let People::Character(baker) = &kept.cast.groups[&name("villagers")].people[0] else { panic!("{:?}", kept.cast) };
    let starts = Some(Start { at: name("bridge"), has_body: true, pose: None, gun: None });
    let guard = People::Character(Character { name: name("guard"), starts, needed: None, ..baker.clone() });
    let mut bench = patrol_bench(with_a_patrol_of(vec![guard]), open_floor());
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&2) && plays(bench)));
    show(&mut bench, 0, None);
    let bridge = kept.map.points[&name("bridge")].position;
    let away = |metres: f64| Position { x: bridge.x - metres, ..bridge };
    assert!(stands_when_shown_at(&mut bench, 2, away(0.0)));
    assert!(sets_off_when_shown_at(&mut bench, 2, away(8.0)));
    bench.assert_no_faults();
}

/// The guard's post is upstairs. Right under it he is as near to it across the ground as at it, and goes up all the same.
#[test]
fn a_man_whose_post_is_upstairs_does_not_stand_under_it() {
    let upstairs = Position { x: 0.0, y: 3.0, z: 0.0 };
    let (mut mission, first) = with_two_at_the_lodge();
    mission.map.points.get_mut(&name("bridge")).expect("a bridge").position = upstairs;
    let mut bench = patrol_bench(mission, map_with_a_storey_of(missions_map()));
    let place = u8::try_from(first + 1).expect("a place");
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&place) && plays(bench)));
    show(&mut bench, 0, None);
    assert!(stands_when_shown_at(&mut bench, place, upstairs));
    assert!(sets_off_when_shown_at(&mut bench, place, Position { y: 0.0, ..upstairs }));
    bench.assert_no_faults();
}

/// Two men begin at the bridge. The second gets a spot beside it, another one if there is a trap on it that does not spare him.
#[test]
fn a_man_gets_no_spot_on_a_trap_that_does_not_spare_him() {
    let kept = ::mission::kept_mission();
    let bridge = kept.map.points[&name("bridge")].position;
    let own_side = kept.cast.groups[&name("villagers")].side.clone();
    let spot_with = |trap: Option<(Position, Option<Name>)>| {
        let People::Character(baker) = &kept.cast.groups[&name("villagers")].people[0] else { panic!("{:?}", kept.cast) };
        let guard = |own: &str| {
            let starts = Some(Start { at: name("bridge"), has_body: true, pose: None, gun: None });
            People::Character(Character { name: name(own), starts, needed: None, ..baker.clone() })
        };
        let mut mission = with_a_patrol_of(vec![guard("first"), guard("second")]);
        if let Some((at, spares)) = trap {
            mission.map.points.insert(name("snare"), Point { position: at, yaw: None, entry: None, seat: None, on_ground: false });
            mission.traps = [(name("snares"), Trap { at: vec![name("snare")], spares: spares.into_iter().collect(), told: Default::default() })].into();
        }
        let mut bench = patrol_bench(mission, open_floor());
        assert!(bench.until(3_000, |bench| [2, 3].iter().all(|place| bench.clients[0].entered().contains(place)) && plays(bench)));
        bench.game().post_of(2).expect("his spot")
    };
    let spot = spot_with(None);
    assert!(spot.distance(bridge) >= APART);
    assert_eq!(spot_with(Some((spot, Some(own_side)))), spot);
    let other = spot_with(Some((spot, None)));
    assert!(!is_in_reach(spot, other) && other.distance(bridge) >= APART, "{other:?} after {spot:?}");
}

/// Whether the man at this place stands where the game of player 0 shows his body: once he has had 5 s to come to rest, he presses no
/// key to walk for as long again.
fn stands_when_shown_at(bench: &mut Bench, place: u8, at: Position) -> bool {
    show_at(bench, place, at);
    bench.run(5_000);
    let before = bench.clients[0].relays_of(place).len();
    bench.run(5_000);
    !walks_since(bench, place, before)
}

/// Whether he sets off from there within 10 s. The game shows his body where it was all the while, so he soon takes himself for stuck and
/// may stand again: he has set off all the same.
fn sets_off_when_shown_at(bench: &mut Bench, place: u8, at: Position) -> bool {
    show_at(bench, place, at);
    let before = bench.clients[0].relays_of(place).len();
    bench.until(10_000, |bench| walks_since(bench, place, before))
}

fn show_at(bench: &mut Bench, place: u8, at: Position) {
    show(bench, place.into(), Some([at.x, at.y, at.z].map(|metres| metres as f32)));
}

/// Whether the body at this place has pressed a key to walk since so many of its inputs.
fn walks_since(bench: &Bench, place: u8, before: usize) -> bool {
    let inputs = bench.clients[0].relays_of(place).split_off(before);
    let legs = keys::FORWARD | keys::BACK | keys::LEFT | keys::RIGHT;
    inputs.iter().any(|input| input.actions & legs != 0)
}

/// The log lies 15 m past the wall's end, where the player sees it; the wall hides the map's two entries from him. The story
/// brings the baker to the log when the player comes to the bridge, from where he sees everything.
#[test]
fn a_man_whom_a_player_would_see_come_comes_in_elsewhere_and_walks_to_his_place() {
    let brings = Deed::Bring { who: Who::Character(name("baker")), at: Some(Arrival::Point(name("log"))) };
    let mut mission = with_rules(with_a_patrol(1), vec![at_the_bridge(vec![Step::Deed(brings)])]);
    let log = &mut mission.map.points.get_mut(&name("log")).expect("a log").position;
    *log = Position { x: 5.0, y: 0.0, z: 15.0 };
    let (log, room) = (*log, mission.map.points[&name("room")].position);
    let row_of_the_log = row_of_point(&mission, "log");
    let mut bench = patrol_bench(mission, walled_map_of(missions_map()));
    let baker = 1;
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&2) && plays(bench)));
    show(&mut bench, 0, Some(bridge()));
    bench.run(5_000);
    assert!(!bench.clients[0].entered().contains(&baker));
    show(&mut bench, 0, Some([-21.0, 0.0, -20.0]));
    assert!(bench.until(10_000, |bench| bench.clients[0].entered().contains(&baker)));
    // The game hears of his entry before the ticks at which his life and he himself begin.
    assert!(bench.until(1_000, |bench| life(bench, 0, baker).is_some()));
    let came_in_at = life(&bench, 0, baker).expect("his life").point;
    assert_ne!(Some(usize::from(came_in_at.get())), row_of_the_log);
    // At his place first: a body that is shown still while he walks is reckoned ahead of where it is, and he never comes to stand.
    assert!(stands_when_shown_at(&mut bench, baker, log));
    assert!(sets_off_when_shown_at(&mut bench, baker, room));
    bench.assert_no_faults();
}

/// What the game of player 0 has of the body at this place: whether he goes calmly, and how many commands came on his lane.
fn calm_and_commands(bench: &Bench, body: u8) -> (bool, u8) {
    let rule = bench.clients[0].sim.mission_at(bench.clock());
    let place = Place::new(body).expect("a place");
    (rule.calm(place).is_some(), rule.commands_done(place))
}

/// A man of the hostile side who is not posted on guard goes calmly until he notices a player, and the games are told each once. The player is dead before
/// the man comes in: he would stand before his eyes, and the server hears only by the next world that he is dead.
#[test]
fn the_games_are_told_who_goes_calmly_and_who_no_more() {
    let man = 2;
    let mut mission = with_calm_men(with_a_patrol(1));
    mission.cast.groups.get_mut(&name("villagers")).expect("villagers").side = name("millers");
    let mut bench = patrol_bench(mission, open_floor());
    show(&mut bench, 0, None);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&man) && plays(bench)));
    let bridge = ::mission::kept_mission().map.points[&name("bridge")].position;
    let stands = |x: f32, z: f32| Some([bridge.x as f32 + x, bridge.y as f32, bridge.z as f32 + z]);
    show(&mut bench, usize::from(man), stands(0.0, 0.0));
    bench.run(5_000);
    assert_eq!(calm_and_commands(&bench, man), (true, 2), "his life and his calm were commanded");

    // Wherever he looks, the player comes to stand there.
    let round = [(4.0, 0.0), (0.0, 4.0), (-4.0, 0.0), (0.0, -4.0)];
    let is_noticed = round.into_iter().any(|(x, z)| {
        show(&mut bench, 0, stands(x, z));
        bench.until(5_000, |bench| !calm_and_commands(bench, man).0)
    });
    assert!(is_noticed);
    assert_eq!(calm_and_commands(&bench, man).1, 3);
    bench.assert_no_faults();
}

#[test]
fn a_calm_man_is_told_to_make_a_gesture_that_the_mission_has_and_no_other() {
    let man = 2;
    let mut mission = with_calm_men(with_a_patrol(1));
    mission.cast.groups.get_mut(&name("villagers")).expect("villagers").side = name("millers");
    let halt = Gesture { clip: Some("man_free_gesture_stand_halt".to_owned()), length: Seconds(2.8), body: BodyPart::Arms };
    mission.shared.motions.gestures.insert(name("halt"), halt);
    let mut bench = patrol_bench(mission, open_floor());
    show(&mut bench, 0, None);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&man) && plays(bench)));
    let bridge = ::mission::kept_mission().map.points[&name("bridge")].position;
    show(&mut bench, usize::from(man), Some([bridge.x as f32, bridge.y as f32, bridge.z as f32]));
    bench.run(5_000);
    let told = |bench: &Bench| bench.clients[0].sim.mission_at(bench.clock()).told(Place::new(man).expect("a place")).is_some();
    for (gesture, shows) in [("wave_at_nobody", false), ("halt", true)] {
        let now = bench.now();
        let game = bench.server.games.get_mut(&bench.match_id).expect("the match is running");
        game.make_gesture(usize::from(man), gesture, now);
        bench.run(1_000);
        assert_eq!(told(&bench), shows, "{gesture}");
    }
    bench.assert_no_faults();
}

/// The weaver, calm, stays at the bridge of a match of one player who is dead. He has a gesture, `halt`, a pose, `lean`,
/// and an act, `lean_on`, that leads into it.
struct CalmWeaver {
    bench: Bench,
    place: u8,
    /// His number in the mission's cast.
    man: usize,
}

impl CalmWeaver {
    fn at_the_bridge() -> Self {
        Self::at_the_bridge_in(|mission| mission)
    }

    /// The same in the mission as `edit` leaves it.
    fn at_the_bridge_in(edit: impl FnOnce(Mission) -> Mission) -> Self {
        Self::on(registry, edit)
    }

    /// [`Self::at_the_bridge_in`] in the match whose id follows from `last_id`: the bots' draws are seeded by the id, so
    /// that a run that fails does so again.
    fn in_the_match(last_id: u32, edit: impl FnOnce(Mission) -> Mission) -> Self {
        Self::on(|mission| registry(mission).with_last_id(last_id), edit)
    }

    /// [`Self::at_the_bridge_in`] on the server that `server` makes of the mission.
    fn on(server: impl FnOnce(Mission) -> MatchRegistry, edit: impl FnOnce(Mission) -> Mission) -> Self {
        let mut mission = with_calm_men(mission(Humans { least: 1, most: 1 }, 1));
        let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
        (villagers.side, villagers.life) = (name("millers"), None);
        let halt = Gesture { clip: Some("man_free_gesture_stand_halt".to_owned()), length: Seconds(1.0), body: BodyPart::Arms };
        mission.shared.motions.gestures.insert(name("halt"), halt);
        let lean = Pose {
            clip: Some("srp_talk_long".to_owned()),
            base: Base::Stand,
            stands_for: None,
            on: None,
            gun: None,
            height: None,
            room: None,
            into: None,
            out: None,
            alarm: None,
        };
        mission.shared.motions.poses.insert(name("lean"), lean);
        let lean_on = Act { clip: Some("srp_nod".to_owned()), length: Some(Seconds(1.0)), mark: None, from: None, to: Some(name("lean")), gun: None };
        mission.shared.motions.acts.insert(name("lean_on"), lean_on);
        let mission = edit(mission);
        let weaver = mission.cast.man(&name("weaver"));
        // The one player is at place 0, and the men come behind.
        let place = 1 + u8::try_from(weaver).expect("a place");
        let setup = roster(&mission, 1);
        let mut bench = patrol_bench_on(server(mission), setup, open_floor());
        show(&mut bench, 0, None);
        assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&place) && plays(bench)));
        let stays = Order::Stay { at: name("bridge"), pose: None };
        bench.server.games.get_mut(&bench.match_id).expect("the match is running").order(&[weaver], Some(&stays));
        show(&mut bench, place.into(), Some(bridge()));
        bench.run(5_000);
        Self { bench, place, man: weaver }
    }

    /// Has the story do this now.
    fn tells(&mut self, does: impl FnOnce(&mut crate::v026g::game::Game, usize, Instant)) {
        let now = self.bench.now();
        does(self.bench.server.games.get_mut(&self.bench.match_id).expect("the match is running"), self.man, now);
    }

    /// Where he looks and where the player's eyes are from his, radians up.
    fn pitch_and_eye_line(&mut self) -> (f32, f32) {
        let (place, now) = (usize::from(self.place), self.bench.now());
        let game = self.bench.server.games.get_mut(&self.bench.match_id).expect("the match is running");
        game.pitch_of_place(place, 0, now).expect("their bodies")
    }

    /// The row of the motion that he was told last.
    fn told(&self) -> Option<u8> {
        let mission = self.bench.clients[0].sim.mission_at(self.bench.clock());
        mission.told(Place::new(self.place).expect("a place")).map(|row| row.get())
    }
}

/// The rows of the list of [`CalmWeaver`]'s mission: its poses, then its gestures, then its acts.
const LEANS: u8 = 0;
const HALTS: u8 = 1;
const LEANS_ON: u8 = 2;

#[test]
fn a_man_acts_as_the_story_tells_and_then_holds_the_pose_the_act_leads_to() {
    let mut weaver = CalmWeaver::at_the_bridge();
    assert_eq!(weaver.told(), None);
    weaver.tells(|game, man, now| game.has_him_act(man, &name("lean_on"), now));
    weaver.bench.run(500);
    assert_eq!(weaver.told(), Some(LEANS_ON));
    weaver.bench.run(5_000);
    assert_eq!(weaver.told(), Some(LEANS));
    weaver.bench.assert_no_faults();
}

#[test]
fn a_man_turns_to_what_he_points_at_and_then_makes_the_gesture() {
    let mut weaver = CalmWeaver::at_the_bridge();
    let at = Some(Whereabouts::At(Spot::Point(name("room"))));
    let points = Gesturing { gesture: name("halt"), at };
    weaver.tells(|game, man, now| game.has_him_make(man, &points, now));
    weaver.bench.run(3_000);
    assert_eq!(weaver.told(), Some(HALTS));
    weaver.bench.assert_no_faults();
}

/// A gesture of the whole body takes the pose's place for its length: the man is told it once, plays it whole, and is
/// told his pose again once.
#[test]
fn a_gesture_of_a_man_in_a_pose_plays_whole_and_the_pose_comes_back_after_it() {
    let mut weaver = CalmWeaver::at_the_bridge_in(|mut mission| {
        let halt = mission.shared.motions.gestures.get_mut(&name("halt")).expect("halt");
        halt.body = BodyPart::Whole;
        halt.length = Seconds(2.0);
        mission
    });
    let posed = Order::Stay { at: name("bridge"), pose: Some(name("lean")) };
    let man = weaver.man;
    weaver.tells(|game, _, _| game.order(&[man], Some(&posed)));
    weaver.bench.run(5_000);
    assert_eq!(weaver.told(), Some(LEANS));
    weaver.tells(|game, man, now| game.has_him_make(man, &Gesturing { gesture: name("halt"), at: None }, now));
    assert!(weaver.bench.until(1_000, |bench| motion_of(bench, weaver.place) == Some(HALTS)));
    let begun = weaver.bench.clock();
    assert!(weaver.bench.until(5_000, |bench| motion_of(bench, weaver.place) != Some(HALTS)));
    let played = weaver.bench.clock() - begun;
    assert!(played >= 2_000, "cut after {played} ms");
    assert_eq!(weaver.told(), Some(LEANS));
    weaver.bench.assert_no_faults();
}

/// Who is told to face a man looks at that man's eyes, near and far, up and down.
#[test]
fn a_man_who_is_told_to_face_a_man_looks_at_his_eyes() {
    let [x, y, z] = bridge();
    for match_id in [1, 3] {
        for (away, higher) in [(1.0, 0.0), (2.0, 0.0), (5.0, 0.0), (2.0, 0.5), (2.0, -0.5)] {
            let mut weaver = CalmWeaver::in_the_match(match_id, |mut mission| {
                for profile in mission.shared.profiles.values_mut() {
                    profile.notice = Some(100.0);
                }
                mission
            });
            show(&mut weaver.bench, 0, Some([x + away, y + higher, z]));
            weaver.bench.run(2_000);
            // His game turns him by the turns that are sent from here on.
            let mut turned = weaver.bench.clients[0].relays_of(weaver.place).len();
            weaver.tells(|game, man, _| game.has_him_face(man, &Whereabouts::NearestHuman));
            runs_turning(&mut weaver.bench, weaver.place, &mut turned, 3_000);
            let (pitch, line) = weaver.pitch_and_eye_line();
            assert!(
                (pitch - line).to_degrees().abs() < 1.0,
                "match {match_id}, {away} m, {higher} up: looks {} for {}",
                pitch.to_degrees(),
                line.to_degrees()
            );
            weaver.bench.assert_no_faults();
        }
    }
}

/// The match goes on for `ms`, and the client of place 0 turns the man at `place` by each pitch turn that it is sent,
/// from the `turned`th on. A world that a client uploads is its event horizon's, [`HORIZON_MS`] back: it holds the turns
/// up to that tick and none that are later, for the server adds those to the world itself.
fn runs_turning(bench: &mut Bench, place: u8, turned: &mut usize, ms: u64) {
    for _ in 0..ms / 5 {
        let next = bench.clock() + 5;
        let client = &mut bench.clients[0];
        for input in client.relays_of(place).into_iter().skip(*turned) {
            if input.time.resolve(next).expect("a tick near the clock") + HORIZON_MS > next {
                break;
            }
            let turn = half_value(u16::from_le_bytes([input.rotation[2], input.rotation[3]]));
            let state = client.sim.player_states[usize::from(place)].as_mut().expect("the man is in");
            state.look_pitch = (state.look_pitch + turn).clamp(-1.0, 1.0);
            *turned += 1;
        }
        bench.step(5);
    }
}

/// The layer that bends a man's trunk is made for arms on a gun: with his gun hidden he looks level at whoever it is.
#[test]
fn a_man_whose_gun_is_hidden_looks_level_whatever_he_faces() {
    let [x, y, z] = bridge();
    for (away, higher) in [(1.0, 0.0), (2.0, 0.5), (2.0, -0.5)] {
        let mut weaver = CalmWeaver::at_the_bridge();
        let hidden = Bearing { pose: name("lean"), gun: Some(Gun::Hidden), holding: None };
        weaver.tells(|game, man, _| game.has_him_pose(man, &hidden));
        weaver.bench.run(3_000);
        let mut weaver = faces_the_player(weaver, [x + away, y + higher, z]);
        for _ in 0..40 {
            let (pitch, _) = weaver.pitch_and_eye_line();
            assert_eq!(pitch, 0.0, "{away} m, {higher} up, at {}", weaver.bench.clock());
            weaver.bench.run(25);
        }
    }
}

/// The player stands there and the man is told to face him.
fn faces_the_player(mut weaver: CalmWeaver, at: [f32; 3]) -> CalmWeaver {
    show(&mut weaver.bench, 0, Some(at));
    weaver.bench.run(2_000);
    weaver.tells(|game, man, _| game.has_him_face(man, &Whereabouts::NearestHuman));
    weaver.bench.run(3_000);
    weaver
}

/// The row of the motion that the man at `place` was told last.
fn motion_of(bench: &Bench, place: u8) -> Option<u8> {
    let mission = bench.clients[0].sim.mission_at(bench.clock());
    mission.told(Place::new(place).expect("a place")).map(|row| row.get())
}

/// The story has him take a pose with no gun to be seen, and a while later gives him his gun again: every game is told to
/// put it out of the picture, and then to show it.
#[test]
fn a_gun_hidden_for_a_pose_is_out_of_the_picture_and_back_after_it() {
    let poses = |gun| {
        let bearing = Bearing { pose: name("lean"), gun: Some(gun), holding: None };
        Step::Deed(Deed::Pose { who: name("weaver"), bearing })
    };
    // Long enough after the stage begins for the man to be at his place.
    let steps = vec![Step::Sequence(vec![Step::Wait(Seconds(20.0)), poses(Gun::Hidden), Step::Wait(Seconds(5.0)), poses(Gun::Down)])];
    let from_the_start = Rule { on: Event::Entered, ..at_the_bridge(steps) };
    let mut weaver = CalmWeaver::at_the_bridge_in(|mission| with_rules(mission, vec![from_the_start]));
    let is_stowed = |bench: &Bench, place: u8| bench.clients[0].sim.mission_at(bench.clock()).stowed(Place::new(place).expect("a place"));
    let place = weaver.place;
    assert!(!is_stowed(&weaver.bench, place));
    assert!(weaver.bench.until(25_000, |bench| is_stowed(bench, place)), "out of the picture for the pose");
    weaver.bench.run(2_000);
    let plays_it = weaver.bench.clients[0].sim.motion_at(weaver.bench.clock(), Place::new(place).expect("a place")).is_some();
    assert!(is_stowed(&weaver.bench, place) && plays_it, "as long as he holds it");
    assert!(weaver.bench.until(10_000, |bench| !is_stowed(bench, place)), "back after it");
    weaver.bench.assert_no_faults();
}

/// The games are told nothing more of a man who is dead, and one who was to point as he died makes no gesture.
#[test]
fn a_dead_man_makes_nothing_of_what_the_story_tells_him() {
    let mut weaver = CalmWeaver::at_the_bridge();
    // The only player is dead, so he has nobody to turn to and waits out his time for it: the server hears of his own
    // death from the game's next world, well before that time is over.
    let points = Gesturing { gesture: name("halt"), at: Some(Whereabouts::NearestHuman) };
    weaver.tells(|game, man, now| game.has_him_make(man, &points, now));
    show(&mut weaver.bench, weaver.place.into(), None);
    weaver.bench.run(5_000);
    let commands = calm_and_commands(&weaver.bench, weaver.place).1;
    weaver.tells(|game, man, now| game.has_him_act(man, &name("lean_on"), now));
    weaver.tells(|game, man, now| game.has_him_make(man, &Gesturing { gesture: name("halt"), at: None }, now));
    weaver.tells(|game, man, _| game.has_him_face(man, &Whereabouts::NearestHuman));
    weaver.bench.run(3_000);
    assert_eq!(calm_and_commands(&weaver.bench, weaver.place).1, commands);
    assert_ne!(weaver.told(), Some(HALTS));
    weaver.bench.assert_no_faults();
}

/// A man in trouble is calm no more, and makes no gesture that the story has waiting for him.
#[test]
fn a_man_who_notices_a_player_drops_what_the_story_told_him_to_do() {
    let mut weaver = CalmWeaver::at_the_bridge();
    let [x, y, z] = bridge();
    let round = [(4.0, 0.0), (0.0, 4.0), (-4.0, 0.0), (0.0, -4.0)];
    let is_noticed = round.into_iter().any(|(east, north)| {
        show(&mut weaver.bench, 0, Some([x + east, y, z + north]));
        let place = weaver.place;
        weaver.bench.until(5_000, |bench| !calm_and_commands(bench, place).0)
    });
    assert!(is_noticed);
    weaver.tells(|game, man, now| game.has_him_make(man, &Gesturing { gesture: name("halt"), at: None }, now));
    weaver.tells(|game, man, now| game.has_him_act(man, &name("lean_on"), now));
    weaver.bench.run(1_000);
    assert_ne!(weaver.told(), Some(HALTS));
    assert_ne!(weaver.told(), Some(LEANS_ON));
    weaver.bench.assert_no_faults();
}

#[test]
fn a_man_is_shown_at_the_small_act_of_his_pastime_only_while_he_is_calm() {
    let mut weaver = CalmWeaver::at_the_bridge();
    let man = usize::from(weaver.place) - 1;
    let acts = |game: &mut crate::v026g::game::Game, _, now| {
        game.shows_calm_life(vec![CalmHappens::Acts { man, act: name("lean_on") }], now);
    };
    weaver.tells(acts);
    weaver.bench.run(500);
    assert_eq!(weaver.told(), Some(LEANS_ON));
    weaver.bench.run(5_000);
    let [x, y, z] = bridge();
    let round = [(4.0, 0.0), (0.0, 4.0), (-4.0, 0.0), (0.0, -4.0)];
    let is_noticed = round.into_iter().any(|(east, north)| {
        show(&mut weaver.bench, 0, Some([x + east, y, z + north]));
        let place = weaver.place;
        weaver.bench.until(5_000, |bench| !calm_and_commands(bench, place).0)
    });
    assert!(is_noticed);
    weaver.tells(acts);
    weaver.bench.run(1_000);
    assert_ne!(weaver.told(), Some(LEANS_ON));
    weaver.bench.assert_no_faults();
}

/// The one of the patrol goes between the bridge and the log, which are too near each other to walk. On guard he goes round by the room.
#[test]
fn a_patrol_on_guard_walks_its_other_route() {
    for starts_wary in [false, true] {
        let mut mission = with_a_patrol(1);
        mission.cast.groups.get_mut(&name("villagers")).expect("villagers").side = name("millers");
        for profile in mission.shared.profiles.values_mut() {
            profile.starts_wary = starts_wary;
        }
        mission.map.points.get_mut(&name("room")).expect("a room").position = Position { x: -7.0, y: 0.0, z: 0.0 };
        let mut bench = patrol_bench(mission, open_floor());
        show(&mut bench, 0, None);
        assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&2) && plays(bench)));
        show(&mut bench, 2, Some(bridge()));
        bench.run(5_000);
        let before = bench.clients[0].relays_of(2).len();
        assert_eq!(bench.until(25_000, |bench| walks_since(bench, 2, before)), starts_wary);
        bench.assert_no_faults();
    }
}

/// The herdsman at the bridge asks the man of the patrol, who is 30 m away, every 10 s. When that one is dead he hears no answer.
#[test]
fn a_camp_whose_radio_gets_no_answer_is_calm_no_more() {
    let mut mission = with_calm_men(with_a_patrol(1));
    let groups = &mut mission.cast.groups;
    let walker = groups[&name("villagers")].people.iter().find(|people| matches!(people, People::Unnamed { .. })).cloned();
    groups.get_mut(&name("villagers")).expect("villagers").side = name("millers");
    let herd = groups.get_mut(&name("herd")).expect("a herd");
    (herd.people, herd.life) = (vec![walker.expect("a man without a name")], Some(Routine::Site(name("lodge"))));
    // The post inside, which could be drawn for him, has nobody to be seen.
    for post in &mut mission.map.sites.get_mut(&name("lodge")).expect("a lodge").posts {
        post.always = post.name.as_str() == "door";
    }
    let every = Span { low: 10.0, high: 10.0 };
    mission.cast.roll_calls = vec![RollCall { caller: name("herd"), at: name("bridge"), asks: vec![name("villagers")], every }];
    let men = mission.cast.men();
    let place_of = |group: &str| {
        let man = men.iter().position(|man| man.group.as_str() == group && man.character.is_none()).expect("a man");
        u8::try_from(man + 1).expect("a place")
    };
    let [herdsman, other] = ["herd", "villagers"].map(place_of);

    let mut bench = patrol_bench(mission, open_floor());
    show(&mut bench, 0, None);
    let are_in = |bench: &Bench| [herdsman, other].iter().all(|place| bench.clients[0].entered().contains(place));
    assert!(bench.until(3_000, |bench| are_in(bench) && plays(bench)));
    let [x, y, z] = bridge();
    show(&mut bench, usize::from(herdsman), Some([x, y, z]));
    show(&mut bench, usize::from(other), Some([x - 30.0, y, z]));
    bench.run(25_000);
    assert!(calm_and_commands(&bench, herdsman).0, "he has asked twice and was answered");
    show(&mut bench, usize::from(other), None);
    assert!(bench.until(20_000, |bench| !calm_and_commands(bench, herdsman).0));
    bench.assert_no_faults();
}

/// Two men live at the lodge: one guards its door at the bridge, the other sits at the fire, in every match. The number of the first among
/// the mission's people.
fn with_two_at_the_lodge() -> (Mission, usize) {
    let mut mission = with_calm_men(with_a_patrol(1));
    let villagers = &mission.cast.groups[&name("villagers")].people;
    let two = villagers.iter().find_map(|people| match people {
        People::Unnamed { person, .. } => Some(People::Unnamed { count: 2, per_player: None, person: person.clone() }),
        People::Character(_) | People::Wave { .. } => None,
    });
    let herd = mission.cast.groups.get_mut(&name("herd")).expect("a herd");
    herd.people = vec![two.expect("a man without a name")];
    herd.life = Some(Routine::Site(name("lodge")));
    for post in &mut mission.map.sites.get_mut(&name("lodge")).expect("a lodge").posts {
        post.always = ["door", "fire"].contains(&post.name.as_str());
    }
    let first = mission.cast.men().iter().position(|man| man.group.as_str() == "herd").expect("a herdsman");
    (mission, first)
}

/// Where the door and the fire of [`with_a_relieved_door`] are, east and north: both east of [`walled_map_of`]'s wall.
const DOOR: (f64, f64) = (3.0, -6.0);
const FIRE: (f64, f64) = (3.0, -18.0);

/// The lodge of [`with_two_at_the_lodge`] without the patrol and with nobody who sits together, which would make the two mates by itself:
/// soon after the start the man at the door is relieved by the man from the fire. The number of the door's man among the mission's people.
fn with_a_relieved_door() -> (Mission, usize) {
    let (mut mission, first) = with_two_at_the_lodge();
    mission.cast.groups.get_mut(&name("villagers")).expect("villagers").people.truncate(1);
    for (point, (east, north)) in [("bridge", DOOR), ("log", FIRE)] {
        mission.map.points.get_mut(&name(point)).expect("a point").position = Position { x: east, y: 0.0, z: north };
    }
    let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
    lodge.gatherings.clear();
    lodge.reliefs[0].every = Span { low: 35.0, high: 35.0 };
    (mission, first - 1)
}

fn is_posted_at(bench: &Bench, man: usize, (east, north): (f64, f64)) -> bool {
    bench.game().post_of(man).is_some_and(|spot| (spot.x - east).hypot(spot.z - north) < 2.5)
}

/// The match of [`with_a_relieved_door`] as the man from the fire has set out, the player dead. With it the number of the door's man among
/// the mission's people, the two men's places, and where the man from the fire is to stand beside the other. `missing`: the group's line.
fn the_fires_man_sets_out(missing: Option<Missing>) -> (Bench, usize, [u8; 2], Position) {
    let (mut mission, first) = with_a_relieved_door();
    mission.cast.groups.get_mut(&name("villagers")).expect("villagers").missing = missing;
    let mut bench = patrol_bench(mission, walled_map_of(missions_map()));
    let places = [first + 1, first + 2].map(|place| u8::try_from(place).expect("a place"));
    assert!(bench.until(3_000, |bench| places.iter().all(|place| bench.clients[0].entered().contains(place)) && plays(bench)));
    show(&mut bench, 0, None);
    bench.run(3_000);
    let [at_door, at_fire] = [first, first + 1].map(|man| bench.game().post_of(man).expect("a post"));
    show_at(&mut bench, places[0], at_door);
    show_at(&mut bench, places[1], at_fire);
    assert!(bench.until(60_000, |bench| bench.game().post_of(first + 1) != Some(at_fire)), "nobody sets out to the door");
    let beside = bench.game().post_of(first + 1).expect("a spot beside him");
    (bench, first, places, beside)
}

/// The man from the fire comes to the door, they stand together, and the two have changed posts. Nobody takes it for trouble.
#[test]
fn the_door_is_relieved_by_the_man_from_the_fire() {
    let (mut bench, first, [_, fire], beside) = the_fires_man_sets_out(None);
    show_at(&mut bench, fire, beside);
    let have_changed = |bench: &Bench| is_posted_at(bench, first + 1, DOOR) && is_posted_at(bench, first, FIRE);
    assert!(bench.until(20_000, have_changed), "the post does not change hands");
    assert!(calm_and_commands(&bench, fire).0);
    bench.assert_no_faults();
}

/// The door's man is killed behind the wall before the other is there, and nobody sees or hears it: the other comes all the same and
/// gets no answer from him, and the group stands on guard. The post does not change hands.
#[test]
fn who_comes_to_relieve_a_dead_man_misses_him_and_takes_no_post_from_him() {
    use survarium::v026g::match_msgs::snapshot::KillsDeaths;
    let (mut bench, first, [door, fire], beside) = the_fires_man_sets_out(None);
    // Across the wall from the door, and farther from the other than a cry carries.
    show(&mut bench, door.into(), Some([-3.0, 0.0, -6.0]));
    bench.run(1_000);
    show(&mut bench, door.into(), None);
    // Who has died is what the world's statistics count.
    let mut records = vec![KillsDeaths { kills: 0, deaths: 0, online: true }; usize::from(fire) + 1];
    records[usize::from(door)].deaths = 1;
    bench.clients[0].sim.kd_from = Some((bench.clock(), records));
    bench.run(1_000);
    assert!(calm_and_commands(&bench, fire).0, "he knows it before he is there");
    show_at(&mut bench, fire, beside);
    assert!(bench.until(20_000, |bench| !calm_and_commands(bench, fire).0), "the group does not learn of it");
    bench.run(10_000);
    assert!(is_posted_at(&bench, first, DOOR));
    bench.assert_no_faults();
}

/// The man from the fire is killed behind the wall on his way, and nobody sees or hears it. The door's man waits as long as his group's
/// `missing` line says, misses the other, and the group stands on guard.
#[test]
fn who_does_not_come_to_relieve_a_man_is_missed_by_him() {
    use survarium::v026g::match_msgs::snapshot::KillsDeaths;
    let missing = Missing { after: Span { low: 25.0, high: 25.0 }, send: 1 };
    let (mut bench, first, [door, fire], _) = the_fires_man_sets_out(Some(missing));
    show(&mut bench, fire.into(), Some([-3.0, 0.0, -18.0]));
    bench.run(1_000);
    show(&mut bench, fire.into(), None);
    let mut records = vec![KillsDeaths { kills: 0, deaths: 0, online: true }; usize::from(fire) + 1];
    records[usize::from(fire)].deaths = 1;
    bench.clients[0].sim.kd_from = Some((bench.clock(), records));
    bench.run(1_000);
    assert!(calm_and_commands(&bench, door).0, "he knows it before the time is over");
    assert!(bench.until(30_000, |bench| !calm_and_commands(bench, door).0), "nobody misses him");
    assert!(is_posted_at(&bench, first, DOOR));
    bench.assert_no_faults();
}

/// The player stands on every side of the man at the bridge by turns, so near that the man feels him whatever way he looks: a calm
/// man looks about, and farther off one side or another can be behind his back all the while.
fn is_seen_from_the_bridge(bench: &mut Bench, man: usize) {
    /// In metres, within the reach at which a man notices who stands at his back.
    const NEAR: f32 = 1.5;
    let [x, y, z] = bridge();
    show(bench, man, Some([x, y, z]));
    for (east, north) in [(NEAR, 0.0), (0.0, NEAR), (-NEAR, 0.0), (0.0, -NEAR)] {
        show(bench, 0, Some([x + east, y, z + north]));
        bench.run(5_000);
    }
}

/// The fire is left on guard: who sat there walks the lodge's round. They see the player for a while, and then he is dead.
#[test]
fn after_an_alarm_a_sites_men_have_other_posts() {
    let (mission, first) = with_two_at_the_lodge();
    let mut bench = patrol_bench(mission, open_floor());
    let place = u8::try_from(first + 1).expect("a place");
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&place) && plays(bench)));
    show(&mut bench, 0, None);
    bench.run(3_000);
    assert!(bench.game().post_of(first + 1).is_some(), "he sits at the fire");

    is_seen_from_the_bridge(&mut bench, usize::from(place));
    assert!(bench.game().post_of(first + 1).is_some(), "nobody takes another post in the fight");
    show(&mut bench, 0, None);
    assert!(bench.until(90_000, |bench| bench.game().post_of(first + 1).is_none()), "he goes no round");
    assert!(bench.game().post_of(first).is_some(), "the door is guarded as ever");
    bench.assert_no_faults();
}

/// One man guards the lodge's door at the bridge, and the other sleeps inside. The lodge's one entry is behind the wall. He is not in the
/// match while the lodge is calm, comes out there once the guard sees the player, and when all is over stands beside him at the door:
/// guards stand in pairs, and the door's own spot is the first man's.
#[test]
fn a_man_who_sleeps_inside_comes_out_behind_the_wall_when_his_group_fights() {
    const BEHIND_THE_WALL: Position = Position { x: -8.0, y: 0.0, z: -20.0 };
    let (mut mission, first) = with_two_at_the_lodge();
    let door = mission.map.points[&name("bridge")].position;
    let room = mission.map.points.get_mut(&name("room")).expect("a room");
    (room.position, room.entry) = (BEHIND_THE_WALL, Some(MayEnter { min_distance: Some(Metres(10.0)) }));
    let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
    lodge.posts.iter_mut().for_each(|post| post.always = ["door", "bed"].contains(&post.name.as_str()));
    lodge.entries = vec![name("room")];
    lodge.when_wary.as_mut().expect("what changes on guard").man.clear();
    let row_of_the_room = row_of_point(&mission, "room");
    let mut bench = patrol_bench(mission, walled_map_of(missions_map()));
    let [guard, sleeper] = [first + 1, first + 2].map(|place| u8::try_from(place).expect("a place"));
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&guard) && plays(bench)));
    show(&mut bench, 0, None);
    show_at(&mut bench, guard, door);
    bench.run(10_000);
    assert!(!bench.clients[0].entered().contains(&sleeper), "nothing has happened");

    is_seen_from_the_bridge(&mut bench, guard.into());
    // Gone, the player sees nobody come.
    show(&mut bench, 0, None);
    assert!(bench.until(10_000, |bench| bench.clients[0].entered().contains(&sleeper)), "nobody calls him out");
    assert!(bench.until(1_000, |bench| life(bench, 0, sleeper).is_some()));
    assert_eq!(life(&bench, 0, sleeper).map(|life| usize::from(life.point.get())), row_of_the_room);

    show_at(&mut bench, sleeper, BEHIND_THE_WALL);
    // A spot beside a post is on the nearest ring round its point, 3 m from it.
    let is_beside = |spot: Position| (APART..=3.5).contains(&(spot.x - door.x).hypot(spot.z - door.z));
    let stands_by_the_door = |bench: &Bench| bench.game().post_of(first + 1).is_some_and(is_beside);
    assert!(bench.until(90_000, stands_by_the_door), "he has no post on guard");
    assert!(is_posted_at(&bench, first, (door.x, door.z)), "the door is the first man's");
    bench.assert_no_faults();
}

/// The lodge's bell hangs at the bridge, where the man stands who sees the player. Once that one is dead he looks for him, and rings.
#[test]
fn the_games_hear_the_bell_that_a_man_rings() {
    let (mission, first) = with_two_at_the_lodge();
    let mut bench = patrol_bench(mission, open_floor());
    let place = u8::try_from(first + 1).expect("a place");
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&place) && plays(bench)));
    let bell = SoundRow::new(0).expect("a row");
    let rings = |bench: &Bench| bench.clients[0].sim.mission_at(bench.clock()).sound(bell).is_some();
    show(&mut bench, 0, None);
    bench.run(3_000);
    assert!(!rings(&bench));
    is_seen_from_the_bridge(&mut bench, usize::from(place));
    show(&mut bench, 0, None);
    assert!(bench.until(30_000, rings));
    bench.assert_no_faults();
}

/// The first man of a patrol has gone on from the bridge by its gap. The second does not come while the player sees the
/// open ground there; he comes when the player is dead.
#[test]
fn a_man_who_comes_after_the_start_is_not_seen_to_come() {
    let mut bench = patrol_bench(with_a_patrol(2), open_floor());
    let (baker, second) = (1, 3);
    let_the_first_go_on(&mut bench);
    show(&mut bench, 0, Some([-25.0, 0.0, 0.0]));
    bench.run(10_000);
    assert!(!bench.clients[0].entered().contains(&second));

    show(&mut bench, 0, None);
    run_with_lives(&mut bench, 1, 10_000);
    assert!(bench.clients[0].entered().contains(&second));
    assert!(!bench.clients[0].entered().contains(&baker));
    bench.assert_no_faults();
}

/// The wall hides both of the map's entries from a player who stands behind it. From near its end he could be past it by
/// the time at which somebody who comes in now stands there.
#[test]
fn a_man_does_not_come_in_where_a_player_could_see_him_by_then() {
    for (from_the_end, comes) in [(20.0, true), (4.0, false)] {
        let mut bench = patrol_bench(with_a_patrol(2), walled_map_of(missions_map()));
        let_the_first_go_on(&mut bench);
        show(&mut bench, 0, Some([-21.0, 0.0, -from_the_end]));
        bench.run(5_000);
        assert_eq!(bench.clients[0].entered().contains(&3), comes, "{from_the_end} m from the wall's end");
        bench.assert_no_faults();
    }
}

/// From the datagram on that has a message with this id about this place, the line carries nothing to the only game for so
/// long.
fn lose_from(bench: &mut Bench, id: u8, place: u8, silence_ms: u64) {
    let is_silent = Arc::new(AtomicBool::new(false));
    let line = is_silent.clone();
    bench.clients[0].lose = Some(Box::new(move |datagram| {
        let tells = datagram.windows(3).any(|bytes| bytes[0] == id && bytes[2] == place);
        line.fetch_or(tells, Ordering::Relaxed) || tells
    }));
    assert!(bench.until(10_000, |_| is_silent.load(Ordering::Relaxed)), "no message {id:#x} about place {place}");
    bench.run(silence_ms);
    bench.clients[0].lose = None;
}

/// The bench of a patrol whose second man, at the place given with it, got lost on the way to the only game. The first has
/// gone on, and the player is dead. The story needs both men or none. The mission lasts longer than a lost man looks for an entry.
fn with_a_lost_man(is_needed: bool) -> (Bench, u8) {
    let mut mission = if is_needed {
        let kept = ::mission::kept_mission();
        let People::Character(baker) = &kept.cast.groups[&name("villagers")].people[0] else { panic!("{:?}", kept.cast) };
        let needed = People::Character(Character { starts: None, ..baker.clone() });
        with_a_patrol_of(vec![needed; 2])
    } else {
        with_a_patrol(2)
    };
    mission.head.time_limit = Seconds(300.0);
    let mut bench = patrol_bench(mission, open_floor());
    let second = 3;
    let_the_first_go_on(&mut bench);
    show(&mut bench, 0, None);
    lose_from(&mut bench, id::PLAYER_ENTERED, second, 1_500);
    assert!(!bench.clients[0].entered().contains(&second));
    (bench, second)
}

/// No other game is there to put the only one right. The match's world shows that the man is not in it.
#[test]
fn a_man_who_got_lost_on_the_way_to_the_only_game_comes_again() {
    let (mut bench, lost) = with_a_lost_man(false);
    run_with_lives(&mut bench, 1, 5_000);
    assert!(bench.clients[0].entered().contains(&lost));
    bench.assert_no_faults();
}

/// The line is silent from his life on. The values of the life and the entry go no more once the game could not take them at
/// their ticks: a copy that came later would be a new value for the game, and the old life could come after the new one. So the
/// game is told of one life alone, the new one, and on another lane, where no old value can come between its own.
#[test]
fn a_man_whose_life_is_lost_is_told_of_a_new_one_alone_and_comes_in_once() {
    let mut bench = patrol_bench(with_a_patrol(2), open_floor());
    let second = 3;
    let_the_first_go_on(&mut bench);
    show(&mut bench, 0, None);
    lose_from(&mut bench, id::PROFILE_INPUT_RELAY, second, 2_000);
    run_with_lives(&mut bench, 1, 5_000);
    let game = &bench.clients[0];
    let life = life(&bench, 0, second).expect("his life");
    let spawn = Command::Spawn { place: Place::new(second).expect("a place"), life, comes: Comes::New };
    let spawn: Vec<u8> = spawn.values().map(Value::byte).collect();
    // A message comes again until it is acknowledged: each is of a tick of its own.
    let values = game.got(|message| match *message {
        ServerMessage::ProfileInputRelay { tick, player, value } => Some((player, tick, value)),
        _ => None,
    });
    let mut lanes: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    let mut had = BTreeSet::new();
    for (lane, tick, value) in values {
        if had.insert((lane, tick)) {
            lanes.entry(lane).or_default().push(value);
        }
    }
    let lives_on = |values: &Vec<u8>| values.windows(spawn.len()).filter(|&values| values == spawn).count();
    let lives: Vec<(u8, usize)> = lanes.iter().map(|(&lane, values)| (lane, lives_on(values))).filter(|&(_, lives)| lives > 0).collect();
    assert!(matches!(lives[..], [(lane, 1)] if lane != second), "his lives by their lanes: {lives:?}, all: {lanes:?}");
    let entries = game.got(|message| match *message {
        ServerMessage::PlayerEntered { tick, player } if player == second => Some(tick),
        _ => None,
    });
    assert_eq!(BTreeSet::from_iter(entries).len(), 1);
    bench.assert_no_faults();
}

/// His entry comes to the only game and his life does not: nobody comes in there. The match's world shows it, and he is given
/// a new life and a new entry.
#[test]
fn a_man_who_was_let_in_without_his_life_comes_again() {
    let mut bench = patrol_bench(with_a_patrol(2), walking_map_of(missions_map()));
    let second = 3;
    let is_in = |bench: &Bench| bench.clients[0].sim.rule_at(bench.clock()).mask >> second & 1 == 1;
    let_the_first_go_on(&mut bench);
    show(&mut bench, 0, None);
    bench.clients[0].lose = Some(Box::new(move |datagram| {
        datagram.windows(3).any(|bytes| bytes[0] == id::PROFILE_INPUT_RELAY && bytes[2] == second)
    }));
    let was_told = |bench: &Bench| bench.clients[0].entered().contains(&second);
    assert!(bench.until(10_000, was_told));
    bench.run(500);
    assert!(!is_in(&bench));
    bench.clients[0].lose = None;
    assert!(bench.until(10_000, is_in));
    bench.assert_no_faults();
}

/// The player stands in sight of every entry for longer than a lost man looks for one.
#[test]
fn a_lost_man_whom_a_player_would_always_see_come_does_not_come() {
    let (mut bench, lost) = with_a_lost_man(false);
    show(&mut bench, 0, Some([-25.0, 0.0, 0.0]));
    bench.run_long(65_000);
    show(&mut bench, 0, None);
    bench.run(5_000);
    assert!(!bench.clients[0].entered().contains(&lost));
    bench.assert_no_faults();
}

/// From where the player stands he sees every entry, but not the tree, which is lower than the floor and is no entry. He is so
/// far from it that he could not run near it while the man comes in.
#[test]
fn a_lost_man_whom_the_story_needs_takes_any_point_in_the_end() {
    let (mut bench, lost) = with_a_lost_man(true);
    show(&mut bench, 0, Some([-28.0, 0.0, -28.0]));
    bench.run_long(55_000);
    assert!(!bench.clients[0].entered().contains(&lost));
    bench.run_long(10_000);
    assert!(bench.clients[0].entered().contains(&lost));
    bench.assert_no_faults();
}

/// The second man's entry got lost, and whatever the world has at his place is not alive. The third waits for him: he
/// comes when the second has come again and is dead.
#[test]
fn a_man_who_never_got_into_the_match_is_not_dead() {
    let mut bench = patrol_bench(with_a_patrol(3), open_floor());
    let (second, third) = (3, 4);
    let_the_first_go_on(&mut bench);
    show(&mut bench, 0, None);
    lose_from(&mut bench, id::PLAYER_ENTERED, second, 1_500);
    show(&mut bench, usize::from(second), None);
    bench.run(10_000);
    let entered = bench.clients[0].entered();
    let came = |man| entered.iter().position(|&place| place == man);
    assert!(came(second).is_some() && came(second) < came(third), "{entered:?}");
    bench.assert_no_faults();
}

/// The second player's game loads while the first plays: whoever was in before is in the world that it begins with, and
/// it hears of the others while it loads. In the end both games have the same people, and each man his life.
#[test]
fn no_body_enters_before_its_life() {
    let mut bench = mission_bench(2);
    bench.clients[0].connect();
    bench.clients[1].connect();
    run_with_lives(&mut bench, 2, 500);
    bench.clients[0].ready();
    run_with_lives(&mut bench, 2, 1_000);
    bench.clients[1].ready();
    run_with_lives(&mut bench, 2, 5_000);
    let men = 3..3 + STANDING as u8;
    let everybody = [0, 1].into_iter().chain(men.clone()).fold(0u32, |places, place| places | 1 << place);
    for player in [0, 1] {
        assert_eq!(bench.clients[player].sim.rule_at(bench.clock()).mask, everybody, "player {player}");
        for man in men.clone() {
            assert!(life(&bench, player, man).is_some(), "body {man} in the game of player {player}");
        }
    }
    let entries = bench.game().events();
    assert_eq!(entries.len(), 2 + STANDING, "everybody was let in once: {entries:?}");
    bench.assert_no_faults();
}

/// The profile of this place has a second kit alone, in which no life of a mission begins.
fn without_first_kit(setup: &mut MatchSetup, place: usize) {
    let kits = &mut setup.players[place].profile.kits;
    kits.truncate(1);
    kits.push(kits[0].clone());
    kits[0].state = KIT_NOT_LOADED;
}

/// One of its people has no kit that a life could begin in: his body stays out, and the mission plays on without him.
#[test]
fn a_body_whose_life_is_refused_stays_out() {
    let mission = the_mission();
    let mut setup = roster(&mission, 1);
    without_first_kit(&mut setup, 3);
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.clients[0].connect();
    run_with_lives(&mut bench, 1, 500);
    bench.clients[0].ready();
    run_with_lives(&mut bench, 1, 5_000);
    assert!(plays(&bench));
    let mut entered = bench.clients[0].entered();
    entered.sort_unstable();
    assert_eq!(entered, [0, 2, 4, 5, 6]);
    bench.assert_no_faults();
}

/// The first man of a patrol has no kit that a life could begin in. The second comes all the same.
#[test]
fn nobody_waits_for_a_man_whose_life_is_refused() {
    let mission = with_a_patrol(2);
    let mut setup = roster(&mission, 1);
    without_first_kit(&mut setup, 2);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    show(&mut bench, 0, None);
    run_with_lives(&mut bench, 1, 10_000);
    assert_eq!(bench.clients[0].entered(), [0, 3]);
    bench.assert_no_faults();
}

/// Only the server commands: what a player's own game sends in a command's values reaches nobody.
#[test]
fn a_players_game_cannot_command() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    assert!(bench.until(3_000, two_play));
    bench.run(1_000);
    let life = life(&bench, 0, 3).expect("a life");
    let place = Place::new(1).expect("a place");
    for value in (Command::Spawn { place, life, comes: Comes::New }).values() {
        bench.clients[1].profile_input(value.byte());
        bench.run(100);
    }
    let from_him = bench.clients[0].got(|message| match *message {
        ServerMessage::ProfileInputRelay { player: 1, value, .. } => Some(value),
        _ => None,
    });
    assert!(from_him.is_empty(), "{from_him:?}");
}

/// It is over with its last player, though most of its bodies have never come.
#[test]
fn a_mission_is_over_as_soon_as_its_players_have_left() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    assert!(bench.until(3_000, two_play));
    bench.clients[1].leave();
    bench.run(5_000);
    assert_eq!(bench.registry.match_count(), 1, "one still plays");
    bench.clients[0].leave();
    assert!(bench.until(1_000, |bench| bench.registry.match_count() == 0));
    assert_eq!(bench.results.try_recv().expect("over").end, MatchEnd::Deserted);
}

/// A player whose game is lost has his place kept, and the mission goes on without him: the story brings a man meanwhile.
/// The game he comes back with has that man and every life as the other's has, and hears how the mission ends.
#[test]
fn a_player_comes_back_to_the_mission_as_it_is_by_then() {
    let brings = Deed::Bring { who: Who::Character(name("baker")), at: Some(Arrival::Point(name("log"))) };
    let mut mission = with_rules(the_mission(), vec![at_the_bridge(vec![Step::Deed(brings)])]);
    mission.head.time_limit = Seconds(60.0);
    let setup = roster(&mission, 2);
    let mut bench = patrol_bench_of(mission, setup, walled_map_of(missions_map()));
    bench.join(1);
    assert!(bench.until(3_000, two_play));
    let baker = 2;
    assert_eq!(life(&bench, 0, baker), None);
    bench.clients[1].drop_link();
    bench.run(1_000);

    show(&mut bench, 0, Some(bridge()));
    bench.run(5_000);
    // Where he sees nobody come.
    show(&mut bench, 0, Some([-21.0, 0.0, -20.0]));
    assert!(bench.until(10_000, |bench| bench.clients[0].entered().contains(&baker)));
    bench.restart(1);
    bench.join(1);
    assert!(bench.until(10_000, |bench| bench.clients[1].model.is_synced()), "{}", bench.stages());
    run_with_lives(&mut bench, baker, 2_000);
    for place in 0..3 + STANDING as u8 {
        assert_eq!(life(&bench, 1, place), life(&bench, 0, place), "place {place}");
        assert_eq!(life(&bench, 1, place).is_some(), place >= baker, "place {place}");
    }

    let lost = |bench: &Bench| {
        [0, 1].map(|player: usize| bench.clients[player].sim.mission_at(bench.clock()).verdict()) == [Some(Verdict::Lost); 2]
    };
    assert!(bench.until(60_000, lost));
    bench.assert_no_faults();
}

/// A mission is its squad's: nobody joins it, though its roster could grow and has free seats once a player left.
#[test]
fn nobody_joins_a_mission() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    assert!(bench.until(3_000, two_play));
    let joiner = MatchPlayer {
        bot: false,
        driven: false,
        session_id: session_of(20),
        account_id: 120,
        profile: setup(1, MAP_TDM).players[0].profile.clone(),
        language: None,
        called: Default::default(),
    };
    assert_eq!(bench.registry.join_running(bench.match_id, joiner), Err(JoinError::Unavailable));
    assert_eq!(bench.registry.seat(session_of(20)), None);
}

/// A mission is made with as many players as it is for, on team 0, and behind them each of its people in the team of his
/// side, on a map that the server has a mission for; and no other match is made on that map.
#[test]
fn a_mission_needs_its_roster_and_a_map_that_has_one() {
    let mut mission = mission(Humans { least: 2, most: 3 }, STANDING);
    let stranger = mission.cast.groups[&name("villagers")].people[..1].to_vec();
    mission.cast.sides.insert(name("strangers"));
    mission.cast.groups.insert(name("wanderers"), Group { side: name("strangers"), people: stranger, mix: Vec::new(), life: None, missing: None, helps: Vec::new(), returns: Vec::new(), night_vision: false, stays_home: None });
    let made = |setup: MatchSetup| registry(mission.clone()).create_growing(setup).map(drop);
    let people = mission.cast.men().len();
    let refused = Err(CreateError::MissionRoster { humans: Humans { least: 2, most: 3 }, bodies: people });
    for humans in [2, 3] {
        assert_eq!(made(roster(&mission, humans)), Ok(()), "{humans} players");
    }
    for humans in [0, 1, 4] {
        assert_eq!(made(roster(&mission, humans)), refused, "{humans} players");
    }
    type Change = fn(&mut Vec<MatchPlayer>);
    let wrong: [(&str, Change); 7] = [
        ("one man too few", |players| drop(players.pop())),
        ("one man too many", |players| players.push(players[3].clone())),
        ("a man on the other side", |players| players[3].profile.team ^= 1),
        ("a man of the third side on the second", |players| players.last_mut().expect("him").profile.team = 1),
        ("a man before a player", |players| players.swap(2, 3)),
        ("a player against the others", |players| players[2].profile.team = 1),
        ("a test bot for a player", |players| players[2].bot = true),
    ];
    for (what, change) in wrong {
        let mut setup = roster(&mission, 3);
        change(&mut setup.players);
        assert_eq!(made(setup), refused, "{what}");
    }
    for map in [MAP_BATTERIES, MAP_TDM] {
        let elsewhere = MatchSetup { played: setup(1, map).played, ..roster(&mission, 3) };
        assert_eq!(made(elsewhere), Err(CreateError::NoMission(map)));
    }
    assert!(matches!(made(setup(2, missions_map())), Err(CreateError::StaticInfo(_))));
    assert!(made(setup_vs_bots(2, missions_map())).is_err());
}

/// Its patrol has one man more for each player after the first.
#[test]
fn a_mission_has_the_men_of_a_match_of_its_size() {
    let mut mission = with_a_patrol(2);
    let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
    let Some(People::Unnamed { per_player, .. }) = villagers.people.last_mut() else {
        panic!("the patrol is not the last of them");
    };
    *per_player = Some(1.0);
    let made = |setup: MatchSetup| registry(mission.clone()).create_growing(setup).map(drop);
    let for_match = |players: u8| mission.clone().for_match(&name("normal"), players).expect("the level");
    for players in [1, 2, 3] {
        assert_eq!(made(roster(&for_match(players), players.into())), Ok(()), "{players} players");
    }
    let people = for_match(2).cast.men().len();
    let refused = Err(CreateError::MissionRoster { humans: mission.head.humans, bodies: people });
    assert_eq!(made(roster(&mission, 2)), refused, "the men of one player");
}

/// The step that sends the kept mission's wave of four, without an order.
fn the_wave(from: &[Name]) -> Step {
    Step::Deed(Deed::Wave {
        wave: 0,
        group: name("raiders"),
        from: from.to_vec(),
        after: None,
        entry_wait: Seconds(20.0),
        wait_at_most: Seconds(30.0),
        timing: Timing::Now,
        order: None,
        count: 4,
        per_player: None,
    })
}

/// The kept mission has a wave: its men have their places in the match from the start, and they come when the player has been
/// at the bridge and stands behind the wall, where he sees none of the map's entries.
#[test]
fn a_waves_men_have_places_and_come_once_the_story_sends_them() {
    let wave = the_wave(&[name("bridge"), name("tree_1")]);
    let mission = with_rules(without_traps(), vec![at_the_bridge(vec![wave])]);
    let of_match = mission.clone().for_match(&name("normal"), 1).expect("the level");
    let men = of_match.cast.men().into_iter().zip(1..);
    let of_the_wave: Vec<u8> = men.filter(|(man, _)| man.wave.is_some()).map(|(_, place)| place).collect();
    assert!(!of_the_wave.is_empty());
    let mut bench = patrol_bench_of(mission, roster(&of_match, 1), walled_map_of(missions_map()));
    show(&mut bench, 0, Some([-21.0, 0.0, -20.0]));
    bench.run(5_000);
    assert!(!of_the_wave.iter().any(|place| bench.clients[0].entered().contains(place)));

    show(&mut bench, 0, Some(bridge()));
    bench.run(5_000);
    show(&mut bench, 0, Some([-21.0, 0.0, -20.0]));
    let is_somebody_in = |bench: &Bench| of_the_wave.iter().any(|place| bench.clients[0].entered().contains(place));
    assert!(bench.until(30_000, is_somebody_in), "{:?}", bench.clients[0].entered());
    bench.assert_no_faults();
}

/// The match of these players who play at the bridge, the game of `silent` of whom says nothing from now on, until its place is held.
fn bench_with_a_dead_line(players: usize, silent: usize) -> Bench {
    let setup = roster(&the_mission(), players);
    let mut bench = bench_of(the_mission(), setup, Settings::default());
    (0..players).for_each(|player| bench.join(player));
    assert!(bench.until(3_000, plays));
    bench.run_long(5_000);
    bench.clients[silent].silent = true;
    assert!(bench.until(12_000, |bench| bench.game().holds_place_for_rejoin()), "{}", bench.stages());
    bench
}

/// The clock of a mission stands from when its only player's line is found dead until his game, started anew, plays: he misses nothing
/// of it, and it does not end by its limit meanwhile.
#[test]
fn a_mission_stands_still_until_its_only_player_is_back() {
    let mut bench = bench_with_a_dead_line(1, 0);
    let stands_at = bench.clock();
    bench.run_long(90_000);
    assert!(bench.clock() <= stands_at + 50, "{} ms after {stands_at} ms", bench.clock());
    assert!(bench.results.try_recv().is_err(), "it is not over");

    bench.restart(0);
    bench.join(0);
    assert!(!bench.game().holds_place_for_rejoin());
    let back_at = bench.clock();
    assert!(back_at < stands_at + 3_000, "{back_at} ms after {stands_at} ms");
    bench.run_long(10_000);
    assert!((9_800..10_300).contains(&(bench.clock() - back_at)));
    assert!(bench.results.try_recv().is_err(), "it goes on");
    bench.assert_no_faults();
}

/// It stands still for no longer than its place is held. Then it is over as one that everybody left.
#[test]
fn a_mission_whose_player_does_not_come_back_is_over_when_his_place_is_given_up() {
    let mut bench = bench_with_a_dead_line(1, 0);
    let held_at = bench.ms;
    let result = loop {
        bench.run_long(250);
        if let Ok(result) = bench.results.try_recv() {
            break result;
        }
        assert!(bench.ms < held_at + 185_000, "it goes on");
    };
    assert!((179_000..182_000).contains(&(bench.ms - held_at)), "after {} ms", bench.ms - held_at);
    assert_eq!(result.end, MatchEnd::Deserted);
}

/// With a mate in it a mission goes on. The place of the one who is away is held for longer than a match of bots holds one, and he
/// comes back to it.
#[test]
fn a_mission_goes_on_while_a_mate_is_there_and_holds_the_other_ones_place() {
    let mut bench = bench_with_a_dead_line(2, 1);
    let held_at = bench.clock();
    bench.run_long(60_000);
    assert!(bench.clock() >= held_at + 59_000, "it goes on");
    let left = bench.clients[0].got(|message| matches!(message, ServerMessage::PlayerLeft { player: 1, .. }).then_some(()));
    assert!(left.is_empty(), "his body stays");
    bench.restart(1);
    bench.join(1);
    assert!(!bench.game().holds_place_for_rejoin());
    bench.run_long(5_000);
    assert!(bench.results.try_recv().is_err(), "it goes on");
    bench.assert_no_faults();
}

/// The time a mission may stand still is for the whole of it: who is away twice has what the first time left.
#[test]
fn nobody_wins_time_by_a_dead_line_again_and_again() {
    let mut bench = bench_with_a_dead_line(1, 0);
    bench.run_long(120_000);
    bench.restart(0);
    bench.join(0);
    bench.run_long(5_000);
    bench.clients[0].silent = true;
    assert!(bench.until(12_000, |bench| bench.game().holds_place_for_rejoin()), "{}", bench.stages());
    bench.run_long(50_000);
    assert!(bench.results.try_recv().is_err(), "it still waits");
    bench.run_long(15_000);
    assert_eq!(bench.results.try_recv().expect("it is over").end, MatchEnd::Deserted);
}

/// Who is away as his mate wins was in the mission to its end.
#[test]
fn a_player_whose_line_is_dead_at_the_verdict_has_its_end() {
    let mut mission = with_rules(the_mission(), vec![at_the_bridge(vec![Step::Win])]);
    mission.head.humans = Humans { least: 1, most: 3 };
    let setup = roster(&mission, 2);
    let mut bench = bench_of(mission, setup, Settings::default());
    (0..2).for_each(|player| bench.join(player));
    assert!(bench.until(3_000, plays));
    bench.run_long(2_000);
    bench.clients[1].silent = true;
    assert!(bench.until(12_000, |bench| bench.game().holds_place_for_rejoin()), "{}", bench.stages());
    show(&mut bench, 0, Some(bridge()));
    let result = ended_within(&mut bench, 20_000);
    assert_eq!((result.end, result.winner), (MatchEnd::ModeRule, Some(0)));
    assert!(result.players[1].present_at_end, "he was in it");
}

/// The kept mission's wave comes from the bridge alone as the story begins. Each man goes off the entry to a spot of his own, so
/// that the next one can come in.
#[test]
fn a_waves_men_come_in_one_after_the_other_at_one_entry() {
    let comes = Rule { on: Event::Entered, ..at_the_bridge(vec![the_wave(&[name("bridge")])]) };
    let mut mission = with_rules(without_traps(), vec![comes]);
    mission.cast.groups.get_mut(&name("villagers")).expect("villagers").people.truncate(1);
    let entry = mission.map.points[&name("bridge")].position;
    let setup = roster(&mission.clone().for_match(&mission.head.difficulties[0], 1).expect("its level"), 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    assert!(bench.until(3_000, plays));
    show(&mut bench, 0, None);
    let mut stand = vec![entry];
    for place in 2..=5 {
        assert!(bench.until(5_000, |bench| bench.clients[0].entered().contains(&place)), "place {place}");
        let spot = bench.game().post_of(usize::from(place) - 1).expect("his post");
        assert!(stand.iter().all(|&other| spot.distance(other) > 2.0), "{spot:?} of {stand:?}");
        show(&mut bench, place.into(), Some([spot.x, spot.y, spot.z].map(|metres| metres as f32)));
        stand.push(spot);
    }
    bench.assert_no_faults();
}

/// So many raiders of the wave of this number.
fn sends(wave: u16, count: i64) -> Step {
    let Step::Deed(Deed::Wave { group, from, after, entry_wait, wait_at_most, timing, order, per_player, .. }) = the_wave(&[name("bridge")])
    else {
        unreachable!("a wave");
    };
    Step::Deed(Deed::Wave { wave, group, from, after, entry_wait, wait_at_most, timing, order, count, per_player })
}

/// The story has the weaver go at the players as one of them comes to the bridge: his group is told where that player stands, once.
#[test]
fn a_group_that_goes_at_somebody_is_told_once_where_they_are() {
    let who = Who::Character(name("weaver"));
    let order = Order::AttackThem { target: Who::Humans, area: None };
    let goes = Step::Deed(Deed::Order { who, order });
    let mut mission = with_rules(mission(Humans { least: 1, most: 1 }, 1), vec![at_the_bridge(vec![goes])]);
    mission.head.variants[0].options.truncate(1);
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    let (group, far) = (name("villagers"), [-20.0, 0.0, 20.0]);
    let told = |bench: &Bench| bench.game().told_where(&name("villagers"), &Who::Humans);
    show(&mut bench, 0, Some(far));
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&2) && plays(bench)));
    // The games show the weaver too: a man whom none shows is not on his feet to the server, and is told nothing.
    show(&mut bench, 2, Some([3.0, 0.0, 0.0]));
    assert_eq!(bench.game().told_where(&group, &Who::Humans), None);

    show(&mut bench, 0, Some(bridge()));
    assert!(bench.until(5_000, |bench| told(bench).is_some()));
    let first = told(&bench).expect("where the player stands");
    let [x, _, z] = bridge();
    assert!((first.x - x).hypot(first.z - z) < 1.0, "{first:?}");
    show(&mut bench, 0, Some(far));
    bench.run(3_000);
    assert_eq!(told(&bench), Some(first), "he has moved");
    show(&mut bench, 0, None);
    bench.run(3_000);
    assert_eq!(told(&bench), Some(first), "he is dead");
    bench.assert_no_faults();
}

/// The weaver is picked last by his profile. While an order of the story names him, he is not.
#[test]
fn whom_an_order_names_is_not_picked_last() {
    let weaver = || Who::Character(name("weaver"));
    let raiders = || Who::Company(Company::Group(name("raiders")));
    let Step::Deed(Deed::Wave { wave, group, from, after, entry_wait, wait_at_most, count, per_player, timing, .. }) =
        the_wave(&[name("bridge"), name("tree_1")])
    else {
        unreachable!("a wave");
    };
    let order = Some(Order::AttackThem { target: weaver(), area: None });
    let sent = Step::Deed(Deed::Wave { wave, group, from, after, entry_wait, wait_at_most, order, count, per_player, timing });
    let uses = Happening::Use { spot: Spot::Character(name("weaver")), hold: None };
    let released = once(uses, vec![Step::Deed(Deed::Release(raiders()))]);
    let mut mission = with_rules(mission(Humans { least: 1, most: 1 }, 1), vec![at_the_bridge(vec![sent]), released]);
    mission.head.variants[0].options.truncate(1);
    mission.cast.groups.get_mut(&name("raiders")).expect("raiders").people.truncate(1);
    let his = mission.cast.groups[&name("villagers")].people.iter().find_map(|people| match people {
        People::Character(him) => Some(him.person.profile.clone()),
        People::Unnamed { .. } | People::Wave { .. } => None,
    });
    mission.shared.profiles.get_mut(&his.expect("the weaver")).expect("his profile").fight.chosen_last = true;
    // The wave's men have their places from the start, so the roster is that of the mission as its match has it.
    let setup = roster(&mission.clone().for_match(&mission.head.difficulties[0], 1).expect("its level"), 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    let (weaver_at, far) = (2, [-20.0, 0.0, 20.0]);
    show(&mut bench, 0, Some(far));
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&weaver_at) && plays(bench)));
    assert!(bench.game().is_chosen_last(usize::from(weaver_at)));

    let [x, y, z] = bridge();
    // The player looks at him as the key goes down, so he has to stand before the player.
    show(&mut bench, weaver_at.into(), Some([x, y, z]));
    show(&mut bench, 0, Some([x, y, z - 1.4]));
    assert!(bench.until(5_000, |bench| !bench.game().is_chosen_last(usize::from(weaver_at))));
    uses_what_he_looks_at(&mut bench.clients[0]);
    assert!(bench.until(5_000, |bench| bench.game().is_chosen_last(usize::from(weaver_at))));
    bench.assert_no_faults();
}

/// The place of the match's last body.
const LAST_BODY: usize = 19;

/// In a match of one player, a mission whose story sends two waves of one raider each as it begins. Of the match's 19 bodies 18
/// belong to men whom the story never brings, so the second raider waits for the body of the first, at [`LAST_BODY`].
fn with_one_body_for_two() -> Mission {
    let mut mission = with_rules(without_traps(), vec![Rule { on: Event::Entered, ..at_the_bridge(vec![sends(0, 1), sends(1, 1)]) }]);
    mission.head.humans = Humans { least: 1, most: 1 };
    let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
    let weaver = match villagers.people.iter().find(|p| matches!(p, People::Character(c) if c.name.as_str() == "weaver")).cloned() {
        Some(People::Character(c)) => c,
        _ => panic!("weaver"),
    };
    let occupied = Character {
        starts: Some(Start { at: name("pit"), has_body: true, pose: None, gun: None }),
        needed: None,
        ..weaver
    };
    villagers.people = vec![People::Character(occupied); 18];
    let raiders = mission.cast.groups.get_mut(&name("raiders")).expect("raiders");
    raiders.people.clear();
    mission
}

/// Whether the man at this place came in (true) or left (false), each time.
fn comings(bench: &Bench, place: usize) -> Vec<bool> {
    let events = bench.game().events().iter();
    events.filter(|(_, who, _)| *who == place).map(|&(_, _, entered)| entered).collect()
}

/// The man of the second wave comes once that of the first is dead, in his place, for the match has nobody else's to give.
#[test]
fn a_man_for_whom_no_body_is_left_comes_in_the_place_of_one_who_is_dead() {
    let mission = with_one_body_for_two();
    let of_match = mission.clone().for_match(&name("normal"), 1).expect("its level");
    assert_eq!((of_match.cast.men().len(), of_match.wardrobe().expect("a body for everybody").bodies().len()), (20, 19));
    let setup = roster(&of_match, 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    let place = LAST_BODY;
    assert!(bench.until(3_000, plays));
    show(&mut bench, 0, None);
    assert!(bench.until(10_000, |bench| comings(bench, place) == [true]), "{:?}", bench.game().events());
    show(&mut bench, place, Some([3.0, 0.0, 0.0]));
    bench.run(5_000);
    assert_eq!(comings(&bench, place), [true], "he lives");
    show(&mut bench, place, None);
    assert!(bench.until(20_000, |bench| comings(bench, place) == [true, false, true]), "{:?}", comings(&bench, place));
    show(&mut bench, place, Some([3.0, 0.0, 0.0]));
    bench.run(3_000);
    let walks = bench.clients[0].relays_of(place as u8).len();
    bench.run(3_000);
    assert!(bench.clients[0].relays_of(place as u8).len() > walks, "the next man's bot plays him");
    bench.assert_no_faults();
}

/// The stage lets the dead fade, so the dead raider's body goes to the one who waits although the player stands beside him.
#[test]
fn where_the_story_lets_the_dead_fade_a_body_goes_before_a_players_eyes() {
    let mut mission = with_one_body_for_two();
    mission.stages.get_mut(&name("crossing")).expect("the stage it begins in").corpses = Some(Seconds(8.0));
    let of_match = mission.clone().for_match(&name("normal"), 1).expect("its level");
    let mut bench = patrol_bench_of(mission, roster(&of_match, 1), open_floor());
    let place = LAST_BODY;
    assert!(bench.until(3_000, plays));
    // Dead until the man is in: on the open floor a player who stands would see him come.
    show(&mut bench, 0, None);
    assert!(bench.until(10_000, |bench| comings(bench, place) == [true]), "{:?}", bench.game().events());
    show(&mut bench, place, Some([3.0, 0.0, 0.0]));
    show(&mut bench, 0, Some([3.0, 0.0, 2.0]));
    bench.run(3_000);
    show(&mut bench, place, None);
    bench.run(6_000);
    assert_eq!(comings(&bench, place), [true], "not yet the time");
    assert!(bench.until(10_000, |bench| comings(bench, place).starts_with(&[true, false])), "{:?}", comings(&bench, place));
    bench.assert_no_faults();
}

/// The story sends a wave's men out while the player stands beside one of them: they are none of the mission's people any
/// more, and his body stays until the player has him out of sight. It never comes back.
#[test]
fn a_man_whom_the_story_sends_out_leaves_only_once_no_player_sees_him() {
    let comes = Rule { on: Event::Entered, ..at_the_bridge(vec![the_wave(&[name("bridge")])]) };
    let out = at_the_bridge(vec![Step::Deed(Deed::Dismiss(name("raiders")))]);
    let mission = with_rules(without_traps(), vec![comes, out]);
    let of_match = mission.clone().for_match(&name("normal"), 1).expect("the level");
    let mut men = of_match.cast.men().into_iter().zip(1_u8..);
    let place = men.find(|(man, _)| man.wave.is_some()).expect("a man of the wave").1;
    let hidden = [-21.0, 0.0, -20.0];
    let mut bench = patrol_bench_of(mission, roster(&of_match, 1), walled_map_of(missions_map()));
    let comings = |bench: &Bench| -> Vec<bool> {
        let events = bench.game().events().iter();
        events.filter(|(_, who, _)| *who == usize::from(place)).map(|&(_, _, entered)| entered).collect()
    };
    assert!(bench.until(3_000, plays));
    show(&mut bench, 0, Some(hidden));
    assert!(bench.until(30_000, |bench| comings(bench) == [true]), "{:?}", bench.game().events());

    show(&mut bench, place.into(), Some(bridge()));
    show(&mut bench, 0, Some(bridge()));
    bench.run(10_000);
    assert_eq!(comings(&bench), [true], "the player stands beside him");
    show(&mut bench, 0, Some(hidden));
    assert!(bench.until(10_000, |bench| comings(bench) == [true, false]), "{:?}", comings(&bench));
    bench.run(10_000);
    assert_eq!(comings(&bench), [true, false]);
    bench.assert_no_faults();
}

/// The story ends the fight while the player stands beside a man of the wave: he is told to walk to the entry by which he
/// came, his body stays while the player sees him, and it goes once the player has him out of sight.
#[test]
fn an_enemy_who_is_left_after_the_fight_walks_away_and_leaves_only_unseen() {
    let comes = Rule { on: Event::Entered, ..at_the_bridge(vec![the_wave(&[name("bridge")])]) };
    let end = at_the_bridge(vec![Step::Deed(Deed::EndFight)]);
    let mission = with_rules(without_traps(), vec![comes, end]);
    let entry = mission.map.points[&name("bridge")].position;
    let of_match = mission.clone().for_match(&name("normal"), 1).expect("the level");
    let mut men = of_match.cast.men().into_iter().zip(1_u8..);
    let place = men.find(|(man, _)| man.wave.is_some()).expect("a man of the wave").1;
    let hidden = [-21.0, 0.0, -20.0];
    let mut bench = patrol_bench_of(mission, roster(&of_match, 1), walled_map_of(missions_map()));
    let comings = |bench: &Bench| -> Vec<bool> {
        let events = bench.game().events().iter();
        events.filter(|(_, who, _)| *who == usize::from(place)).map(|&(_, _, entered)| entered).collect()
    };
    assert!(bench.until(3_000, plays));
    show(&mut bench, 0, Some(hidden));
    assert!(bench.until(30_000, |bench| comings(bench) == [true]), "{:?}", bench.game().events());

    show(&mut bench, place.into(), Some(bridge()));
    show(&mut bench, 0, Some(bridge()));
    bench.run(10_000);
    assert_eq!(comings(&bench), [true], "the player stands beside him");
    let goal = bench.game().post_of(usize::from(place) - 1).expect("where he walks to");
    assert!(goal.distance(entry) < 5.0, "{goal:?} is by the entry {entry:?}");
    show(&mut bench, 0, Some(hidden));
    assert!(bench.until(10_000, |bench| comings(bench) == [true, false]), "{:?}", comings(&bench));
    bench.assert_no_faults();
}

/// The match of one player and [`the_mission`] with these rules, in which he stands at the bridge.
fn bench_at_the_bridge(rules: Vec<Rule>) -> Bench {
    bench_of_one_at_the_bridge(with_rules(the_mission(), rules))
}

/// The one player of this mission's match stands at the bridge.
fn bench_of_one_at_the_bridge(mission: Mission) -> Bench {
    let setup = roster(&mission, 1);
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.join(0);
    assert!(bench.until(3_000, plays));
    show(&mut bench, 0, Some(bridge()));
    bench
}

/// How the mission has ended for the game of place 0.
fn verdict(bench: &Bench) -> Option<Verdict> {
    bench.clients[0].sim.mission_at(bench.clock()).verdict()
}

/// How the match ends, and the winner in its result, which comes within so long.
fn result_within(bench: &mut Bench, limit_ms: u64) -> (MatchEnd, Option<u8>) {
    let result = ended_within(bench, limit_ms);
    (result.end, result.winner)
}

/// The match's result, which comes within so long.
fn ended_within(bench: &mut Bench, limit_ms: u64) -> MatchResult {
    let latest = bench.ms + limit_ms;
    loop {
        if let Ok(result) = bench.results.try_recv() {
            return result;
        }
        assert!(bench.ms < latest, "the match goes on");
        bench.step(5);
    }
}

/// The game of place 0 comes to a match that may be over as soon as it is in.
fn come(bench: &mut Bench) {
    bench.clients[0].connect();
    assert!(bench.until(1_000, |bench| bench.clients[0].model.options.is_some()));
    bench.clients[0].ready();
}

/// The players read the verdict before the match ends. None of its worlds is believed from the start on: it has more kills than anybody can make.
#[test]
fn the_storys_end_ends_the_match_with_its_verdict() {
    let burnt = Step::Fail(Text::read("Burnt.").expect("a line"));
    for (end, told, winner) in [(Step::Win, Verdict::Won, 0), (burnt, Verdict::Lost, 1)] {
        let mut bench = bench_at_the_bridge(vec![at_the_bridge(vec![end])]);
        bench.clients[0].sim.kills_from = Some((bench.clock() / 50 * 50 + 100, 900));
        assert!(bench.until(5_000, |bench| verdict(bench) == Some(told)), "{told:?}");
        let shown_at = bench.ms;
        assert_eq!(result_within(&mut bench, 9_000), (MatchEnd::ModeRule, Some(winner)));
        let shown_for = bench.ms - shown_at;
        assert!((6_900..7_300).contains(&shown_for), "{shown_for} ms");
    }
}

/// The games stop all harm and the time of whoever lies by this; the mission goes on.
#[test]
fn the_storys_end_of_the_fight_reaches_the_games() {
    let mut bench = bench_at_the_bridge(vec![at_the_bridge(vec![Step::Deed(Deed::EndFight)])]);
    assert!(bench.until(5_000, |bench| bench.clients[0].sim.mission_at(bench.clock()).fight_over()));
    assert_eq!(verdict(&bench), None);
    bench.assert_no_faults();
}

#[test]
fn the_storys_end_of_the_fight_calls_off_whoever_is_to_wreck_something() {
    let drum = name("drum");
    let villagers = Who::Company(Company::Group(name("villagers")));
    let order = Order::Wreck { target: drum.clone(), seconds: Some(Seconds(6.0)) };
    let sent = Step::Deed(Deed::Order { who: villagers, order: order.clone() });
    let title = Text::read("The drum").expect("a line");
    let (mend, work, of, task, model) = Default::default();
    let target = Target { at: name("meeting"), title, lives: 1, by_work: true, fire_life: None, model, mend, work, of, task, under_attack: None };
    for (steps, left) in [(vec![sent.clone()], Some(order)), (vec![sent, Step::Deed(Deed::EndFight)], None)] {
        let mut mission = with_rules(the_mission(), vec![at_the_bridge(steps)]);
        mission.targets.insert(drum.clone(), target.clone());
        let weaver = mission.cast.of(&Who::Character(name("weaver")))[0];
        let ends = left.is_none();
        let mut bench = bench_of_one_at_the_bridge(mission);
        let has_fired = |bench: &Bench| match ends {
            true => bench.clients[0].sim.mission_at(bench.clock()).fight_over(),
            false => bench.game().order_of(weaver).is_some(),
        };
        assert!(bench.until(5_000, has_fired));
        assert_eq!(bench.game().order_of(weaver), left);
        bench.assert_no_faults();
    }
}

/// The line to the only game carries nothing when the end is told. The game has it all the same before the match is over.
#[test]
fn an_end_that_comes_late_is_still_shown_in_time() {
    let mut bench = bench_at_the_bridge(vec![at_the_bridge(vec![Step::Win])]);
    let first_body = 1;
    lose_from(&mut bench, id::PROFILE_INPUT_RELAY, first_body, 1_000);
    assert_eq!(verdict(&bench), None);
    assert!(bench.until(2_500, |bench| verdict(bench) == Some(Verdict::Won)));
    assert!(bench.results.try_recv().is_err(), "the match goes on when the game has the verdict");
    // The result comes the end delay after the time the end is stamped with, which is when a game has it at the
    // soonest: the limit stands clear of the delay, and only stops a match that never ends.
    assert_eq!(result_within(&mut bench, 9_000), (MatchEnd::ModeRule, Some(0)));
}

/// Who is there at the verdict was there for it: the only player leaves while "Victory" stands, and the match is still
/// the won one, which pays them, not one that everybody deserted.
#[test]
fn a_player_who_leaves_while_the_verdict_stands_was_there_for_it() {
    let mut bench = bench_at_the_bridge(vec![at_the_bridge(vec![Step::Win])]);
    assert!(bench.until(5_000, |bench| verdict(bench) == Some(Verdict::Won)));
    bench.clients[0].leave();
    let latest = bench.ms + 20_000;
    let result = loop {
        if let Ok(result) = bench.results.try_recv() {
            break result;
        }
        assert!(bench.ms < latest, "the match goes on");
        bench.step(5);
    };
    assert_eq!((result.end, result.winner), (MatchEnd::ModeRule, Some(0)));
    let player = &result.players[0];
    assert_eq!((player.present_at_end, player.left), (true, false));
}

/// The result says how many stashes the squad had found by the verdict: what gives each player there his items.
#[test]
fn a_matchs_result_counts_the_stashes_found_by_its_verdict() {
    let found = once(Happening::Found(name("box")), vec![Step::Win]);
    let mut one = with_rules(mission(Humans { least: 1, most: 1 }, 1), vec![found]);
    one.head.variants[0].options.truncate(1);
    let [x, y, z] = bridge();
    // At his eyes, straight before him; the second stash is left alone.
    let lies = one.map.points.get_mut(&name("room")).expect("a room");
    lies.position = Position { x: x.into(), y: f64::from(y) + 1.5, z: z.into() };
    for (stash, point) in [("box", "room"), ("parcel", "well")] {
        one.finds.insert(name(stash), Find { at: vec![name(point)], seconds: Seconds(3.0), what: Found::Stash { model: None } });
    }
    let mut bench = bench_of_one_at_the_bridge(one);
    show(&mut bench, 0, Some([x, y, z - 1.4]));
    bench.clients[0].say_on_panel(0, "L uk");
    let prompt = |bench: &Bench| bench.clients[0].panel_lines().into_iter().rfind(|line| line.starts_with("U ") && !line.starts_with("U - "));
    assert!(bench.until(5_000, |bench| prompt(bench).is_some()), "no key for what he looks at");
    uses_what_he_looks_at(&mut bench.clients[0]);
    assert!(bench.until(5_000, |bench| verdict(bench) == Some(Verdict::Won)));
    assert_eq!(ended_within(&mut bench, 20_000).stashes_found, 1);
    bench.assert_no_faults();
}

/// The use key goes down. His eyes stay on what [`show`] has him look at: [`Client::input`] would turn them away.
fn uses_what_he_looks_at(player: &mut Client) {
    let time = WireTime::tick(player.clock());
    player.send_input(PlayerInput { time, rotation: [0; 4], actions: key::USE });
}

/// The player stands before the weaver, the only man after the baker, and looks at him: within the key's reach, and not so near that the
/// weaver steps aside for him.
#[test]
fn a_player_uses_what_the_story_waits_for_and_his_panel_says_so() {
    let talks = Happening::Use { spot: Spot::Character(name("weaver")), hold: None };
    let mut one_weaver = mission(Humans { least: 1, most: 1 }, 1);
    one_weaver.head.variants[0].options.truncate(1);
    let mut bench = bench_of_one_at_the_bridge(with_rules(one_weaver, vec![once(talks, vec![Step::Win])]));
    let weaver = 2;
    let [x, y, z] = bridge();
    show(&mut bench, weaver, Some([x, y, z]));
    show(&mut bench, 0, Some([x, y, z - 1.4]));
    bench.clients[0].say_on_panel(0, "L uk");
    bench.run(5_000);
    let lines = bench.clients[0].panel_lines();
    assert!(lines.iter().any(|line| line.starts_with("N ")), "his time: {lines:?}");
    assert_eq!(lines.last().map(String::as_str), Some("U talk -|Villager"), "{lines:?}");
    assert_eq!(verdict(&bench), None);
    uses_what_he_looks_at(&mut bench.clients[0]);
    assert!(bench.until(1_000, |bench| verdict(bench) == Some(Verdict::Won)));
    bench.assert_no_faults();
}

/// The weaver stands at the bridge. When the player comes there the story has him go with the players, until one of them uses him: then he
/// goes back to his own life. Two matches, for the server reckons a man who has set off away from where the game shows his body, and then the
/// player's key hits nobody.
#[test]
fn a_man_goes_with_the_players_as_long_as_the_story_orders_it() {
    for lets_him_go in [false, true] {
        let who = || Who::Character(name("weaver"));
        let goes_with_them = Step::Deed(Deed::Order { who: who(), order: Order::Follow { who: Who::Humans, listens: true } });
        let uses = Happening::Use { spot: Spot::Character(name("weaver")), hold: None };
        let goes_back = once(uses, vec![Step::Deed(Deed::Release(who()))]);
        let mut mission = with_rules(mission(Humans { least: 1, most: 1 }, 1), vec![at_the_bridge(vec![goes_with_them]), goes_back]);
        mission.head.variants[0].options.truncate(1);
        let setup = roster(&mission, 1);
        let mut bench = patrol_bench_of(mission, setup, open_floor());
        let (weaver, far) = (2, [-20.0, 0.0, 20.0]);
        let [x, y, z] = bridge().map(f64::from);
        let at_his_post = Position { x, y, z };
        show(&mut bench, 0, Some(far));
        assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&weaver) && plays(bench)));
        assert!(stands_when_shown_at(&mut bench, weaver, at_his_post));

        // Before him, looking at him, and not so near that he steps aside.
        let [x, y, z] = bridge();
        show(&mut bench, 0, Some([x, y, z - 1.4]));
        bench.run(5_000);
        if lets_him_go {
            uses_what_he_looks_at(&mut bench.clients[0]);
            bench.run(1_000);
        }
        show(&mut bench, 0, Some(far));
        if lets_him_go {
            assert!(stands_when_shown_at(&mut bench, weaver, at_his_post));
        } else {
            assert!(sets_off_when_shown_at(&mut bench, weaver, at_his_post));
        }
        bench.assert_no_faults();
    }
}

/// From the bridge to the room, once the player comes to the bridge.
#[test]
fn a_man_goes_a_route_before_the_players_and_the_story_hears_that_he_has_come() {
    let who = || Who::Character(name("weaver"));
    let led = Some(Led { who: Who::Humans, wait_beyond: None, how: Some(How::Cover), enemies: None, listens: true });
    let leads = Step::Deed(Deed::Order { who: who(), order: Order::Walk { route: name("ring"), led } });
    let arrives = Happening::Arrived { who: name("weaver"), at: name("room") };
    let mut mission = with_rules(mission(Humans { least: 1, most: 1 }, 1), vec![at_the_bridge(vec![leads]), once(arrives, vec![Step::Win])]);
    mission.head.variants[0].options.truncate(1);
    let bridge_at = mission.map.points[&name("bridge")].position;
    let room = Position { z: bridge_at.z + 20.0, ..bridge_at };
    mission.map.points.get_mut(&name("room")).expect("a room").position = room;
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    let weaver = 2;
    show(&mut bench, 0, Some([-20.0, 0.0, 20.0]));
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&weaver) && plays(bench)));
    assert!(stands_when_shown_at(&mut bench, weaver, bridge_at));

    let [x, y, z] = bridge();
    show(&mut bench, 0, Some([x, y, z - 2.0]));
    assert!(sets_off_when_shown_at(&mut bench, weaver, bridge_at));
    assert_eq!(verdict(&bench), None);
    show(&mut bench, weaver.into(), Some([room.x, room.y, room.z].map(|metres| metres as f32)));
    assert!(bench.until(5_000, |bench| verdict(bench) == Some(Verdict::Won)));
    bench.assert_no_faults();
}

/// Round between the bridge and the room, once the player comes to the bridge, and on whether or not anybody is near.
#[test]
fn a_man_whom_nobody_leads_walks_the_route_of_his_order_round() {
    let who = Who::Character(name("weaver"));
    let walks = Step::Deed(Deed::Order { who, order: Order::Walk { route: name("ring"), led: None } });
    let mut mission = with_rules(mission(Humans { least: 1, most: 1 }, 1), vec![at_the_bridge(vec![walks])]);
    mission.head.variants[0].options.truncate(1);
    let bridge_at = mission.map.points[&name("bridge")].position;
    let room = Position { z: bridge_at.z + 20.0, ..bridge_at };
    mission.map.points.get_mut(&name("room")).expect("a room").position = room;
    // He goes on from each stop at once: how long a man of his kind stays at one is not what this is about.
    for profile in mission.shared.profiles.values_mut() {
        profile.calm.stop = None;
    }
    let setup = roster(&mission, 1);
    let mut bench = patrol_bench_of(mission, setup, open_floor());
    let weaver = 2;
    show(&mut bench, 0, Some([-20.0, 0.0, 20.0]));
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&weaver) && plays(bench)));
    assert!(stands_when_shown_at(&mut bench, weaver, bridge_at));

    let [x, y, z] = bridge();
    show(&mut bench, 0, Some([x, y, z - 2.0]));
    assert!(bench.until(5_000, |bench| bench.game().order_of(1).is_some()), "the weaver has no order");
    show(&mut bench, 0, Some([-20.0, 0.0, 20.0]));
    assert!(sets_off_when_shown_at(&mut bench, weaver, bridge_at), "with no player near");
    assert!(sets_off_when_shown_at(&mut bench, weaver, room), "and back from the far stop");
    bench.assert_no_faults();
}

/// Two of one group on one route would stand in one spot at every stop if each went by himself.
#[test]
fn men_of_a_group_who_are_told_to_walk_one_route_go_behind_one_another() {
    let who = Who::Company(Company::Group(name("villagers")));
    let walks = Step::Deed(Deed::Order { who, order: Order::Walk { route: name("ring"), led: None } });
    let mission = with_rules(with_a_patrol(2), vec![at_the_bridge(vec![walks])]);
    let mut bench = patrol_bench(mission, open_floor());
    show(&mut bench, 0, None);
    let_the_first_go_on(&mut bench);
    assert!(bench.until(10_000, |bench| [2, 3].iter().all(|place| bench.clients[0].entered().contains(place)) && plays(bench)));
    assert_eq!([bench.game().file_of(2), bench.game().file_of(3)], [None, None], "they have no order yet");

    show(&mut bench, 0, Some(bridge()));
    assert!(bench.until(5_000, |bench| bench.game().file_of(3) == Some(2)));
    assert_eq!(bench.game().file_of(2), None, "the first goes before");
    bench.assert_no_faults();
}

/// The pose of the row is one that the game has a clip for: a recording's clip serves as one that is held.
#[test]
fn a_man_who_stays_in_a_pose_plays_it_while_he_is_calm_and_until_he_is_told_otherwise() {
    let man = 2;
    let mut mission = with_calm_men(with_a_patrol(1));
    mission.cast.groups.get_mut(&name("villagers")).expect("villagers").side = name("millers");
    let lean = Pose {
        clip: Some("srp_talk_long".to_owned()),
        base: Base::Stand,
        stands_for: None,
        on: None,
        gun: None,
        height: None,
        room: None,
        into: None,
        out: None,
        alarm: None,
    };
    mission.shared.motions.poses.insert(name("lean"), lean);
    let villagers = mission.cast.of(&Who::Company(Company::Group(name("villagers"))));
    let mut bench = patrol_bench(mission, open_floor());
    show(&mut bench, 0, None);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&man) && plays(bench)));
    let at = bridge();
    show(&mut bench, usize::from(man), Some(at));
    bench.run(5_000);
    let plays_it = |bench: &Bench| bench.clients[0].sim.motion_at(bench.clock(), Place::new(man).expect("a place")).is_some();
    assert!(!plays_it(&bench), "he has been told of no pose");

    let order_to_stay = |bench: &mut Bench, pose: Option<Name>| {
        let stays = Order::Stay { at: name("bridge"), pose };
        bench.server.games.get_mut(&bench.match_id).expect("the match is running").order(&villagers, Some(&stays));
    };
    for (pose, holds) in [(Some(name("lean")), true), (None, false), (Some(name("lean")), true)] {
        order_to_stay(&mut bench, pose.clone());
        assert!(bench.until(10_000, |bench| plays_it(bench) == holds), "{pose:?}");
    }

    // A trouble: wherever he looks, the player comes to stand there.
    let [x, y, z] = at;
    let round = [(4.0, 0.0), (0.0, 4.0), (-4.0, 0.0), (0.0, -4.0)];
    let is_noticed = round.into_iter().any(|(east, north)| {
        show(&mut bench, 0, Some([x + east, y, z + north]));
        bench.until(5_000, |bench| !calm_and_commands(bench, man).0)
    });
    assert!(is_noticed && !plays_it(&bench));
    bench.assert_no_faults();
}

/// Where the weaver, who goes with the players, stands before the only one of them, who looks at him.
struct WithAFriend {
    bench: Bench,
    weaver: u8,
    /// Whether the game shows him crouched, as one who has been told to wait.
    crouched: bool,
}

impl WithAFriend {
    fn at_the_bridge() -> Self {
        let who = Who::Character(name("weaver"));
        let goes_with_them = Step::Deed(Deed::Order { who, order: Order::Follow { who: Who::Humans, listens: true } });
        let mut mission = with_rules(mission(Humans { least: 1, most: 1 }, 1), vec![at_the_bridge(vec![goes_with_them])]);
        mission.head.variants[0].options.truncate(1);
        let setup = roster(&mission, 1);
        let mut with_him = Self { bench: patrol_bench_of(mission, setup, open_floor()), weaver: 2, crouched: false };
        let Self { bench, weaver, .. } = &mut with_him;
        let [x, y, z] = bridge();
        show(bench, 0, Some([x, y, z - 1.4]));
        assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(weaver) && plays(bench)));
        with_him.come_together();
        with_him.bench.clients[0].say_on_panel(0, "L en");
        with_him.bench.run(5_000);
        with_him
    }

    fn come_together(&mut self) {
        let [x, y, z] = bridge();
        show(&mut self.bench, self.weaver.into(), Some([x, y, z]));
        if let Some(body) = &mut self.bench.clients[0].sim.player_tails[usize::from(self.weaver)] {
            body.crouching = self.crouched;
        }
        show(&mut self.bench, 0, Some([x, y, z - 1.4]));
    }

    /// The last line of this kind on the player's panel.
    fn line(&self, kind: &str) -> String {
        let lines = self.bench.clients[0].panel_lines();
        lines.into_iter().rfind(|line| line.starts_with(kind)).unwrap_or_default()
    }

    /// The player comes to him, reads this prompt, presses the key and goes far away.
    fn tells_him(&mut self, prompt: &str) {
        self.come_together();
        self.bench.run(3_000);
        assert_eq!(self.line("U "), prompt);
        uses_what_he_looks_at(&mut self.bench.clients[0]);
        self.bench.run(500);
        let time = WireTime::tick(self.bench.clients[0].clock());
        self.bench.clients[0].send_input(PlayerInput { time, rotation: [0; 4], actions: 0 });
        self.bench.run(1_000);
        show(&mut self.bench, 0, Some([-20.0, 0.0, 20.0]));
    }

    fn stands(&mut self) -> bool {
        let [x, y, z] = bridge().map(f64::from);
        stands_when_shown_at(&mut self.bench, self.weaver, Position { x, y, z })
    }

    fn sets_off(&mut self) -> bool {
        let [x, y, z] = bridge().map(f64::from);
        sets_off_when_shown_at(&mut self.bench, self.weaver, Position { x, y, z })
    }
}

/// The player tells him to wait, goes away, comes back and tells him to come along.
#[test]
fn a_man_who_goes_with_the_players_waits_when_a_player_tells_him_to_and_comes_when_he_is_told() {
    let mut with_him = WithAFriend::at_the_bridge();
    with_him.tells_him("U wait -|Villager");
    assert!(with_him.stands());
    // The use key reaches him crouched.
    with_him.crouched = true;
    with_him.tells_him("U follow -|Villager");
    assert!(with_him.sets_off());
    with_him.bench.assert_no_faults();
}

#[test]
fn a_friend_who_waits_is_called_from_afar() {
    let mut with_him = WithAFriend::at_the_bridge();
    with_him.tells_him("U wait -|Villager");
    with_him.crouched = true;
    with_him.come_together();
    show(&mut with_him.bench, 0, Some([-20.0, 0.0, 20.0]));
    with_him.bench.run(2_000);
    let weaver = with_him.weaver;
    let waits = with_him.line("W ");
    assert!(waits.starts_with(&format!("W waits {weaver} you call|")), "{waits}");
    with_him.bench.clients[0].say_on_panel(1, &format!("C {weaver}"));
    with_him.bench.run(1_000);
    let comes = with_him.line("W ");
    assert!(comes.starts_with(&format!("W comes {weaver} you -|")), "{comes}");
    assert!(with_him.sets_off());
    with_him.bench.assert_no_faults();
}

/// The first man of a patrol leaves his mate at the bridge and goes with the player. Until then the mate waits for him to go on. The
/// patrol's other stop, the log, lies far enough from the bridge to be walked to.
#[test]
fn a_mans_mate_walks_on_alone_when_the_story_orders_him_away() {
    let kept = ::mission::kept_mission();
    let [_, People::Unnamed { person, .. }, People::Character(weaver)] = &kept.cast.groups[&name("villagers")].people[..] else {
        panic!("{:?}", kept.cast)
    };
    let first = Character { starts: None, needed: None, ..weaver.clone() };
    let mate = People::Unnamed { count: 1, per_player: None, person: person.clone() };
    let goes = Deed::Order { who: Who::Character(first.name.clone()), order: Order::Follow { who: Who::Humans, listens: true } };
    let patrol = with_calm_men(with_a_patrol_of(vec![People::Character(first), mate]));
    let mut mission = with_rules(patrol, vec![at_the_bridge(vec![Step::Deed(goes)])]);
    mission.map.points.get_mut(&name("log")).expect("a log").position = Position { x: 5.0, y: 0.0, z: 15.0 };
    let mut bench = patrol_bench(mission, open_floor());
    let (first, mate, far) = (2, 3, [-20.0, 0.0, 20.0]);
    let_the_first_go_on(&mut bench);
    show(&mut bench, 0, None);
    run_with_lives(&mut bench, 1, 10_000);
    assert!(bench.clients[0].entered().contains(&mate));

    show(&mut bench, first, Some(bridge()));
    show(&mut bench, 0, Some(bridge()));
    bench.run(2_000);
    show(&mut bench, 0, Some(far));
    show(&mut bench, first, Some(far));
    show(&mut bench, mate.into(), Some(bridge()));
    // He stands at the bridge for 12 s at the most. Once he walks, his body does not: he soon takes himself for stuck, and stands again.
    let before = bench.clients[0].relays_of(mate).len();
    assert!(bench.until(15_000, |bench| walks_since(bench, mate, before)));
    bench.assert_no_faults();
}

/// Team points in a world, more than any other mode's could be, are no reason to doubt the world, end no mission and make
/// no winner.
#[test]
fn a_mission_has_no_score() {
    let mut bench = mission_bench(1);
    bench.join(0);
    assert!(bench.until(3_000, plays));
    bench.clients[0].sim.points_from = Some((bench.clock() / 50 * 50 + 100, [900, 0]));
    bench.run(30_000);
    assert!(bench.results.try_recv().is_err());
    bench.clients[0].leave();
    assert_eq!(result_within(&mut bench, 1_000), (MatchEnd::Deserted, None));
}

/// The match of one player who plays a mission with this time limit.
fn timed(time_limit: u32) -> Bench {
    let mut mission = the_mission();
    mission.head.time_limit = Seconds(f64::from(time_limit));
    let setup = roster(&mission, 1);
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.join(0);
    assert!(bench.until(3_000, plays));
    bench
}

/// The time of the map's match ends no mission. Its bots know of no end.
#[test]
fn a_mission_plays_past_the_matchs_time() {
    let match_time = setup(1, missions_map()).played.map().match_time;
    let mut bench = timed(match_time + 60);
    bench.run_long(u64::from(match_time + 10) * 1_000);
    assert!(bench.results.try_recv().is_err(), "the match's time ended it");
    let time = bench.game().bots_clock(bench.clock()).time;
    assert!(time.end.is_none() && time.played_s > match_time as f32, "{time:?}");
}

#[test]
fn a_mission_whose_time_is_up_is_lost() {
    let mut bench = timed(20);
    bench.run(20_000);
    assert!(bench.results.try_recv().is_err(), "the games show it for a while");
    assert_eq!(result_within(&mut bench, 8_000), (MatchEnd::ModeRule, Some(1)));
}

/// Nobody killed him: he has no kit that a life could begin in, and his mission cannot do without him.
#[test]
fn a_mission_without_a_man_whom_it_needs_is_over_and_nobody_has_won_it() {
    let mut mission = the_mission();
    let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
    let Some(People::Character(weaver)) = villagers.people.last_mut() else { panic!("the weaver is the last") };
    weaver.needed = Some(DeadEnd::Fail(Text::read("The weaver is dead.").expect("a line")));
    let mut setup = roster(&mission, 1);
    let last = setup.players.len() - 1;
    without_first_kit(&mut setup, last);
    let mut bench = bench_of(mission, setup, Settings::default());
    come(&mut bench);
    assert_eq!(result_within(&mut bench, 5_000), (MatchEnd::Deserted, None));
}

/// A mission whose map the server cannot read, for want of a folder or of its file in it, or because the read dies, is not made:
/// nobody waits for what never comes, and nobody is in it.
#[test]
fn a_mission_whose_map_the_server_cannot_read_is_not_made() {
    let (dies, project) = walking_map_file_of(missions_map(), Vec::new());
    dies.panic_in_the_next_load("reading the map file");
    for maps in [Maps::new(None), walking_map_of(MAP_TDM), dies] {
        let mission = the_mission();
        let setup = roster(&mission, 1);
        let mut bench = bench_of(mission, setup, Settings { maps: Some(maps.clone()), ..Settings::default() });
        // A read that dies does so on a thread of its own, in real time.
        let started = Instant::now();
        while matches!(maps.get(project), MapState::Loading) {
            assert!(started.elapsed().as_secs() < 20, "the read goes on");
            std::thread::sleep(Duration::from_millis(2));
        }
        come(&mut bench);
        assert_eq!(result_within(&mut bench, 10_000), (MatchEnd::NotMade, None));
        assert_eq!(bench.clients[0].entered(), [] as [u8; 0]);
    }
}

/// A match of a mission with the lines its panels are told.
fn told(bench: &mut Bench, player: usize, lines: &[String]) {
    let game = bench.server.games.get_mut(&bench.match_id).expect("the match is running");
    for line in lines {
        game.tell_panel(player, Line::new(line).expect("a line"));
    }
}

/// The panel of each player is told that this is a mission, then its own lines, in order and each once, though the
/// link loses every third datagram and a line takes more than one.
#[test]
fn a_panel_is_told_its_lines_in_order_over_a_link_that_loses() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    let mut count = 0;
    bench.clients[0].lose = Some(Box::new(move |_| {
        count += 1;
        count % 3 == 0
    }));
    let mut expected = vec!["M|".to_owned()];
    // Fewer lines in all than may wait for a panel.
    for burst in 0..4 {
        let line = |line: usize| format!("H {burst} {line}|{}", "ї".repeat(line * 80));
        let lines: Vec<String> = (0..12).map(line).collect();
        told(&mut bench, 0, &lines);
        bench.run(40);
        expected.extend(lines);
    }
    assert!(bench.until(20_000, |bench| bench.clients[0].panel_lines().len() >= expected.len()));
    bench.run(2_000);
    assert_eq!(bench.clients[0].panel_lines(), expected);
    assert_eq!(bench.clients[1].panel_lines(), ["M|"]);
    bench.assert_no_faults();
}

/// A game that comes back has an empty panel: it is told anew that this is a mission, and nothing of what was told
/// before or while it was away.
#[test]
fn a_game_that_comes_back_begins_with_an_empty_panel() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    told(&mut bench, 0, &["G 1 - -|before".to_owned()]);
    bench.run(500);
    assert_eq!(bench.clients[0].panel_lines(), ["M|", "G 1 - -|before"]);
    bench.clients[0].say_on_panel(0, "L uk");
    bench.run(500);
    assert_eq!(bench.game().heard_of_panel(0).unwrap(), ["L uk"]);

    bench.restart(0);
    bench.clients[0].connect();
    assert!(bench.until(1_000, |bench| bench.clients[0].model.options.is_some()));
    told(&mut bench, 0, &["G 2 - -|away".to_owned()]);
    bench.join(0);
    bench.run(500);
    assert_eq!(bench.clients[0].panel_lines(), ["M|"]);
    assert_eq!(bench.game().heard_of_panel(0).unwrap(), [""; 0]);
    bench.assert_no_faults();
}

/// What the old game of a player said reaches nobody once the player is back with another: neither a line still in the
/// air nor one the old game sends again.
#[test]
fn a_line_of_a_game_that_is_gone_is_not_taken_by_the_one_after_it() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    bench.clients[0].say_on_panel(0, "L uk");
    bench.run(500);
    bench.clients[0].say_on_panel(1, "P 1 2");
    let late = bench.clients[0].poll(bench.ms);
    assert!(!late.is_empty());
    let old = bench.addrs[0];

    bench.restart(0);
    bench.join(0);
    for datagram in &late {
        bench.server.receive(old, datagram, bench.now());
    }
    bench.run(500);
    assert_eq!(bench.game().heard_of_panel(0).unwrap(), [""; 0]);
    bench.clients[0].say_on_panel(0, "L uk");
    bench.run(500);
    assert_eq!(bench.game().heard_of_panel(0).unwrap(), ["L uk"]);
}

/// A game that takes nothing for a while does not pile up lines: what waits is dropped, and once the game takes
/// messages again the mission hears its panel's answer anew and tells it all it should show.
#[test]
fn a_panel_far_behind_is_told_anew_instead_of_every_line_it_missed() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    bench.clients[0].say_on_panel(0, "L uk");
    bench.run(500);

    let stopped = Arc::new(AtomicBool::new(true));
    let line = stopped.clone();
    bench.clients[0].lose = Some(Box::new(move |_| line.load(Ordering::Relaxed)));
    told(&mut bench, 0, &["H 1|on its way".to_owned()]);
    for number in 0..100 {
        bench.run(5);
        told(&mut bench, 0, &[format!("H 1|{number}")]);
    }
    stopped.store(false, Ordering::Relaxed);
    assert!(bench.until(5_000, |bench| bench.game().heard_of_panel(0).unwrap() == ["L uk", "L uk"]));
    // The story tells the panel what it shows.
    bench.run(500);
    told(&mut bench, 0, &["G 1 - -|now".to_owned()]);
    bench.run(1_000);
    let lines = bench.clients[0].panel_lines();
    let told: Vec<&str> = lines.iter().map(String::as_str).filter(|line| line.starts_with("H ")).collect();
    assert_eq!(told, ["H 1|on its way"]);
    assert_eq!(lines.iter().filter(|line| line.starts_with("N ")).count(), 2, "its time, at each answer: {lines:?}");
    assert_eq!(lines.last().map(String::as_str), Some("G 1 - -|now"));
    assert_eq!(bench.game().heard_of_panel(0).unwrap(), ["L uk", "L uk"]);
}

/// A whole talk in a match of two: a question, the brief, back to the questions and the start, while the other player walks
/// away. The talk goes on for the one who stays. The start is the squad's to vote on, so it waits for the mate, until the
/// room's owner starts without him; then the story hears of its end.
#[test]
fn a_talk_is_held_to_its_start_while_a_mate_walks_away() {
    let talk = "
    on-away distance=8 stop-after=1 call=\"Come back.\"
    greet {
        say baker \"Ring it for me.\"
    }
    topic who \"Who are you?\" {
        say baker \"The baker.\"
    }
    job take \"I will ring it.\" {
        brief {
            say baker \"Mind the rope.\"
            row where \"The old tower\"
        }
        start \"Start\" {
            say baker \"Off you go.\"
        }
        back \"Back\"
    }
    leave \"Not now.\"";
    let stage = "
    on entered {
        timer greet 10
    }
    on timer=greet {
        talk chat
    }
    on done=chat {
        win
    }";
    let bell = Bell { stages: &[("talking", stage)], talk: Some(("chat", talk)), ..Bell::default() };
    let mut mission = bell.compiled();
    mission.head.humans = Humans { least: 1, most: 2 };
    let bridge = mission.map.points[&name("bridge")].position;
    let stands = |east: f32| Some([bridge.x as f32 + east, bridge.y as f32, bridge.z as f32]);
    let setup = roster(&mission, 2);
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.join(0);
    bench.join(1);
    let baker = 2;
    assert!(bench.until(5_000, |bench| bench.clients[0].entered().contains(&baker) && plays(bench)));
    bench.clients[0].say_on_panel(0, "L en");
    bench.clients[1].say_on_panel(0, "L en");
    bench.run(500);
    let shown_to_both = |bench: &mut Bench, place: usize, at: Option<[f32; 3]>| {
        for game in 0..2 {
            show_in(bench, game, place, at);
        }
    };
    shown_to_both(&mut bench, 0, stands(-1.0));
    shown_to_both(&mut bench, 1, stands(1.0));
    shown_to_both(&mut bench, usize::from(baker), stands(0.0));
    let has = |bench: &Bench, player: usize, line: &str| bench.clients[player].panel_lines().iter().any(|one| one.ends_with(line));
    // The talk is opened once the baker and the players have been shown: a speaker whom no game shows is heard by nobody.
    let heard = bench.until(15_000, |bench| has(bench, 0, "|Ring it for me.") && has(bench, 1, "|Ring it for me."));
    assert!(heard, "{:#?}\n{:#?}", bench.clients[0].panel_lines(), bench.clients[1].panel_lines());
    let mut number = 0;
    let mut picks = |bench: &mut Bench, line: &str| {
        number += 1;
        bench.clients[0].say_on_panel(number, line);
        bench.run(500);
    };
    picks(&mut bench, "P 1 1");
    assert!(has(&bench, 0, "|The baker."), "{:?}", bench.clients[0].panel_lines());

    // The mate walks off; whoever stays holds the talk, so it is not cut.
    shown_to_both(&mut bench, 1, stands(30.0));
    bench.run(3_000);
    // The job, back to the questions, and the job again.
    picks(&mut bench, "P 1 2");
    assert!(has(&bench, 0, "|Mind the rope.") && has(&bench, 0, "|Start"), "{:?}", bench.clients[0].panel_lines());
    picks(&mut bench, "P 1 2");
    picks(&mut bench, "P 1 2");
    assert_eq!(verdict(&bench), None);
    assert!(!has(&bench, 0, "T -|") && !has(&bench, 0, "|Come back."), "{:?}", bench.clients[0].panel_lines());
    picks(&mut bench, "P 1 1");
    assert!(!has(&bench, 0, "|Off you go."), "{:?}", bench.clients[0].panel_lines());
    // After a minute the owner has the answer under the brief's two, which starts the vote without whoever is away.
    bench.run(60_000);
    picks(&mut bench, "P 1 3");
    bench.run(1_500);
    assert!(has(&bench, 0, "|Off you go."), "{:?}", bench.clients[0].panel_lines());
    assert!(bench.until(10_000, |bench| verdict(bench) == Some(Verdict::Won)));
    assert!(has(&bench, 0, "T -|") && has(&bench, 1, "T -|"));
    // Both are there at the verdict, and each is kept a report of the mission for his results.
    let result = ended_within(&mut bench, 20_000);
    for player in &result.players[..2] {
        let page = player.mission_page.as_ref().expect("a panel that spoke");
        assert!(page.message(result.match_id, player.session_id).is_some());
        assert_eq!(page.facts().lost, Reason::Nothing);
    }
    bench.assert_no_faults();
}

/// A player's report is kept as he leaves, and only if his mission panel spoke.
#[test]
fn a_player_who_goes_is_kept_a_report_only_if_his_panel_spoke() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    assert!(bench.until(15_000, two_play));
    bench.clients[0].say_on_panel(0, "L en");
    bench.run(500);
    bench.clients[0].leave();
    bench.clients[1].leave();
    bench.run(1_500);
    let result = bench.results.try_recv().expect("over");
    let player = &result.players[0];
    let page = player.mission_page.as_ref().expect("a panel that spoke");
    assert!(page.message(result.match_id, player.session_id).is_some());
    assert_eq!(result.players[1].mission_page, None);
    bench.assert_no_faults();
}

/// A game may say what it likes on its panel, as often as it likes: ten lines a second are heard.
#[test]
fn a_flood_of_lines_is_cut() {
    let mut bench = mission_bench(2);
    bench.join(0);
    bench.join(1);
    for number in 0..200 {
        bench.clients[0].say_on_panel(number, "P 1 2");
    }
    bench.run(900);
    assert_eq!(bench.game().heard_of_panel(0).unwrap().len(), 10);
}

/// A match that is no mission has no panel: its games are told nothing, and what one says is dropped.
#[test]
fn a_match_that_is_no_mission_has_no_panel() {
    let mut bench = Bench::new(2, MAP_TDM, Settings::default());
    bench.join_all();
    told(&mut bench, 0, &["M|".to_owned()]);
    bench.clients[0].say_on_panel(0, "L uk");
    bench.run(1_000);
    assert_eq!(bench.clients[0].panel_lines(), [""; 0]);
    assert_eq!(bench.game().heard_of_panel(0), None);
    bench.assert_no_faults();
}

/// An empty folder of this test process for `name`'s recordings.
fn recordings(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("srp-mission-{name}-{}", std::process::id()))
}

/// The recording of the match of `setup` that its one player played for a moment and left, kept in `dir`.
fn recorded(setup: MatchSetup, dir: &Path) -> PathBuf {
    let settings = Settings {
        record: Some(record::RecordSettings {
            dir: dir.to_owned(),
            min_players: 6,
            max_bytes: 1 << 20,
            replays: None,
        }),
        ..Settings::default()
    };
    let mut bench = bench_of(the_mission(), setup, settings);
    bench.join(0);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().len() > 1), "nobody of the server's entered");
    bench.run(1_000);
    bench.clients[0].leave();
    assert!(bench.until(10_000, |bench| bench.registry.match_count() == 0));
    assert_eq!(bench.results.try_recv().expect("over").end, MatchEnd::Deserted);
    drop(bench);
    let closed = |path: &PathBuf| {
        let last_note = |records: Vec<record::Record>| records.last().is_some_and(|last| last.bytes.starts_with(b"{\"dropped\""));
        path.extension().is_some_and(|extension| extension == "srprec") && record::read(path).is_ok_and(last_note)
    };
    for _ in 0..200 {
        let files = std::fs::read_dir(dir).expect("the recordings' folder").flatten();
        if let Some(path) = files.map(|file| file.path()).find(closed) {
            return path;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("no recording in {}", dir.display());
}

/// A mission is recorded with one player in it, as a match against the server's bots, and its recording says what it is:
/// neither the history made anew nor the plays against bots take it for a match of Team Deathmatch.
#[test]
fn a_recorded_mission_is_no_match_of_its_modes_history() {
    let root = recordings("history");
    let mission = recorded(roster(&the_mission(), 1), &root.join("mission"));
    assert_eq!(backfill::recorded_play(&mission), Err(Dropped::Mission));
    assert_eq!(backfill::extract(&mission).dropped, Some(Dropped::Mission));

    let mut against_a_bot = setup_vs_bots(2, MAP_TDM);
    seat_bots(&mut against_a_bot, &[1]);
    let against_bots = recorded(against_a_bot, &root.join("bots"));
    assert!(backfill::recorded_play(&against_bots).is_ok());
    std::fs::remove_dir_all(root).expect("the recordings are deleted");
}

/// The check of recorded worlds knows a mission by its recorded options, and takes its worlds as the match server did.
#[test]
fn the_worlds_of_a_recorded_mission_pass_the_check_of_recorded_worlds() {
    let root = recordings("worlds");
    let recording = world_check::read_recording(&recorded(roster(&the_mission(), 1), &root)).expect("it reads");
    assert!(!recording.uploads.is_empty());
    for upload in &recording.uploads {
        assert!(recording.check(&upload.body, upload.time).is_ok(), "the world at {} ms", upload.time);
    }
    std::fs::remove_dir_all(root).expect("the recording is deleted");
}

/// A mission's recording gives its replay. The 0xE4 of a match has the mission's tables in the state layout of the
/// server's build, so a build of another layout cannot read them, and says that, not that there is no 0xE4.
#[test]
fn a_recorded_mission_gives_its_replay_and_names_a_layout_it_cannot_read() {
    let root = recordings("replay");
    let path = recorded(roster(&the_mission(), 1), &root);
    let notes = record::read_notes(&path).expect("notes");
    let (_, report) = sur_convert::convert_file(&path, &notes, b"config", sur_convert::Settings::default())
        .expect("the replay of a mission");
    assert!(report.roster > 1 && !report.key_frames.is_empty());

    // The same recording as a build of the layout before would have written it: the tables' first bytes, which the
    // stored chunks of 0xE4 carry as they are.
    let now = mission_rule::Layout::NOW.number();
    let head = [mission_rule::tables::TAG, 4, now];
    let mut records = record::read(&path).expect("records");
    let mut changed = 0;
    for record in records.iter_mut().filter(|record| record.kind == record::OUT) {
        while let Some(at) = record.bytes.windows(head.len()).position(|bytes| bytes == head) {
            record.bytes[at + 2] = now - 1;
            changed += 1;
        }
    }
    assert!(changed > 0, "no tables among the datagrams");
    let error = sur_convert::convert(&records, b"config", sur_convert::Settings::default()).expect_err("unread");
    assert!(
        matches!(
            error,
            sur_convert::ConvertError::UnreadOptions(static_info::StaticInfoError::MissionLayout { written })
                if written == now - 1
        ),
        "{error}"
    );
    std::fs::remove_dir_all(root).expect("the recording is deleted");
}

/// The player's fire takes all the health of the man at `body` and more, and both games show him dead.
fn kills_his_own(bench: &mut Bench, body: u8) {
    for game in 0..2 {
        bench.clients[game].sim.hurts_own(body, 0, 2.0);
        show_in(bench, game, usize::from(body), None);
    }
    bench.run(3_000);
}

/// Two friends whom the story needs and can do without for a while (no judge lets such a mission be offered yet, which
/// keeps a restart out of this test): the first death by a player's fire is an accident to him, with the second he is
/// out of the match, his seat given up, and at the match's end he was not in it, so that he is not paid.
#[test]
fn a_player_who_kills_a_needed_friend_twice_is_out_and_cannot_come_back() {
    let mut mission = mission(Humans { least: 2, most: 2 }, 1);
    let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
    for person in &mut villagers.people {
        let People::Character(character) = person else { panic!("{person:?}") };
        character.starts = Some(Start { at: name("meeting"), has_body: true, pose: None, gun: None });
        character.needed = Some(DeadEnd::Stage(name("crossing")));
    }
    let friends = ["baker", "weaver"].map(|friend| 2 + u8::try_from(mission.cast.man(&name(friend))).expect("a place"));
    let setup = roster(&mission, 2);
    let registry = MatchRegistry::new("127.0.0.1", 1236).with_missions(Missions::unjudged(missions_map(), mission));
    let bodies: Vec<usize> = (2..setup.players.len()).collect();
    let settings = Settings { maps: Some(open_floor()), ..Settings::default() };
    let mut bench = Bench::with_registry(registry, setup, settings, &[], &bodies, true);
    bench.join(0);
    bench.join(1);
    assert!(bench.until(15_000, |bench| {
        plays(bench) && friends.iter().all(|body| bench.clients[0].entered().contains(body))
    }));
    for game in 0..2 {
        for body in friends {
            show_in(&mut bench, game, usize::from(body), Some(bridge()));
        }
    }
    bench.run(3_000);

    kills_his_own(&mut bench, friends[0]);
    assert!(!bench.clients[0].told_to_leave, "the first is an accident");
    kills_his_own(&mut bench, friends[1]);
    assert!(bench.until(5_000, |bench| bench.clients[0].told_to_leave));
    assert!(!bench.clients[1].told_to_leave);
    assert!(bench.registry.seat(session_of(0)).is_none(), "no seat to come back to");

    bench.clients[1].leave();
    let result = ended_within(&mut bench, 60_000);
    let his = &result.players[0];
    assert!(his.left && !his.present_at_end, "{his:?}");
}

/// The whole squad is down and the mission has a restart left: the games begin the run anew behind the black, the
/// mission's people leave and come in again, and the players are let go with a life more to pay their supplies by.
#[test]
fn a_squad_that_is_down_goes_back_and_everybody_comes_in_again() {
    let mut mission = the_mission();
    mission.head.restarts = 1;
    let setup = roster(&mission, 2);
    let mut bench = bench_of(mission, setup, Settings::default());
    bench.join(0);
    bench.join(1);
    assert!(bench.until(3_000, two_play), "{:?}", bench.clients[0].entered());
    let squad = |bench: &mut Bench, stands: Option<[f32; 3]>| {
        for (game, player) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            show_in(bench, game, player, stands);
        }
    };
    squad(&mut bench, Some(bridge()));
    bench.run(5_000);
    let in_match = |bench: &Bench| bench.clients[0].sim.rule_at(bench.clock()).mask;
    let before = in_match(&bench);
    let restarts = |bench: &Bench| bench.clients[0].sim.mission_at(bench.clock()).restarts();
    let view = |bench: &Bench| bench.clients[0].sim.mission_at(bench.clock()).view().map(|(view, _)| view);

    squad(&mut bench, None);
    assert!(bench.until(40_000, |bench| restarts(bench) == 1));
    assert_eq!(view(&bench), Some(View::BLACK));
    squad(&mut bench, Some(bridge()));
    assert!(bench.until(40_000, |bench| view(bench).is_none()));
    bench.run(10_000);
    assert_eq!(in_match(&bench), before, "everybody is in again");
    assert_eq!(restarts(&bench), 1);
    assert_eq!(bench.game().lives_by_restarts(), 1);
    bench.assert_no_faults();
}

/// The weaver waits at the bridge to hand the only player the map, for so many seconds; once that is over the mission is won.
/// Gives the mission a pair that the games have clips for, the hand-over of the map. The kept mission's own pairs have
/// none, and a server refuses a mission that asks for such a one.
fn lays_the_hand_over(mission: &mut Mission) {
    let pair = Pair {
        clips: ["srp_give_flat".to_owned(), "srp_take_flat".to_owned()],
        length: Seconds(7.8),
        mark: Seconds(3.8),
        apart: Metres(0.57),
        aside: Metres(0.15),
        usual: true,
        wait_mark: Some(Seconds(0.4)),
    };
    mission.shared.motions.pairs = BTreeMap::from([(name("hand_over"), pair)]);
}

struct HandOver {
    bench: Bench,
    weaver: u8,
}

/// The slots, in the list of the game's clips, of the four by which the man who gives waits.
const REACHES: u8 = 11;
const HOLDS_OUT: u8 = 12;
const HANDS_OVER: u8 = 13;
const PUTS_AWAY: u8 = 14;

impl HandOver {
    fn offered(seconds: f64) -> Self {
        Self::offered_beside(seconds, Vec::new())
    }

    /// [`Self::offered`], in a story that does `besides` while he waits.
    fn offered_beside(seconds: f64, besides: Vec<Step>) -> Self {
        let who = Partners::Player { man: name("weaver"), player: PlayersPart::Takes };
        let pairing = Pairing { partners: who, motion: None, thing: None, within: Seconds(seconds) };
        let mut steps = vec![Step::Sequence(vec![Step::Deed(Deed::Pair(pairing)), Step::Win])];
        steps.extend(besides);
        let story = vec![at_the_bridge(steps)];
        let mut mission = with_calm_men(with_rules(mission(Humans { least: 1, most: 1 }, 1), story));
        mission.head.variants[0].options.truncate(1);
        // of the players' own side, as a friend of theirs is
        mission.cast.groups.get_mut(&name("villagers")).expect("villagers").life = None;
        lays_the_hand_over(&mut mission);
        let man = mission.cast.man(&name("weaver"));
        let weaver = 1 + u8::try_from(man).expect("a place");
        let setup = roster(&mission, 1);
        let mut bench = patrol_bench_of(mission, setup, open_floor());
        show(&mut bench, 0, Some([-20.0, 0.0, 20.0]));
        assert!(bench.until(3_000, |bench| bench.clients[0].entered().contains(&weaver) && plays(bench)));
        let stays = Order::Stay { at: name("bridge"), pose: None };
        bench.server.games.get_mut(&bench.match_id).expect("the match is running").order(&[man], Some(&stays));
        show(&mut bench, weaver.into(), Some(bridge()));
        bench.run(5_000);
        bench.clients[0].say_on_panel(0, "L en");
        let [x, y, z] = bridge();
        show(&mut bench, 0, Some([x, y, z - 1.4]));
        Self { bench, weaver }
    }

    /// Waits for him to play this clip, with the map in his hand or without it. None: no clip.
    fn until_he_plays(&mut self, limit_ms: u64, wanted: Option<(u8, bool)>) {
        let weaver = Place::new(self.weaver).expect("a place");
        let plays_it = |bench: &Bench| {
            let playing = bench.clients[0].sim.motion_at(bench.clock(), weaver);
            playing.map(|playing| (playing.clip.get(), playing.thing.is_some())) == wanted
        };
        assert!(self.bench.until(limit_ms, plays_it), "{wanted:?}");
    }

    fn prompt(&self) -> Option<String> {
        self.bench.clients[0].panel_lines().into_iter().rfind(|line| line.starts_with("U "))
    }

    /// Reaches out, the map coming out of his pocket on the way, and holds it out.
    fn until_he_holds_it_out(&mut self) {
        self.until_he_plays(3_000, Some((REACHES, false)));
        self.until_he_plays(4_000, Some((REACHES, true)));
        self.until_he_plays(3_000, Some((HOLDS_OUT, true)));
        assert_eq!(self.prompt().as_deref(), Some("U take -|Villager"));
    }
}

#[test]
fn a_man_holds_the_map_out_and_hands_it_over_from_there_to_the_player_who_presses() {
    let mut hand_over = HandOver::offered(30.0);
    hand_over.until_he_holds_it_out();
    uses_what_he_looks_at(&mut hand_over.bench.clients[0]);
    hand_over.until_he_plays(3_000, Some((HANDS_OVER, true)));
    assert_eq!(verdict(&hand_over.bench), None, "the thing has not changed hands");
    hand_over.until_he_plays(1_000, Some((HANDS_OVER, false)));
    assert!(hand_over.bench.until(1_000, |bench| verdict(bench) == Some(Verdict::Won)));
    hand_over.bench.assert_no_faults();
}

#[test]
fn a_man_at_whom_nobody_presses_puts_the_map_away_when_the_time_is_over() {
    let mut hand_over = HandOver::offered(8.0);
    hand_over.until_he_holds_it_out();
    hand_over.until_he_plays(6_000, Some((PUTS_AWAY, true)));
    assert!(hand_over.bench.until(1_000, |bench| verdict(bench) == Some(Verdict::Won)));
    hand_over.until_he_plays(3_000, Some((PUTS_AWAY, false)));
    hand_over.until_he_plays(5_000, None);
    hand_over.bench.assert_no_faults();
}
