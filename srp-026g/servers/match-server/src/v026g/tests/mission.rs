//! A mission match (`MatchKind::Mission`): one to three players and the server's places, the bodies of its people, on a
//! mission's map.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ::mission::Humans;
use mission_rule::tables::{Character, Kit, Point};
use mission_rule::{Tables, Verdict};
use session::v026g::match_kind::MatchKind;
use srp_validate::MAX_PLAYERS;
use survarium::v026g::maps::{self, MapId};
use survarium::v026g::match_msgs::rules::state;
use survarium::v026g::match_msgs::static_info::{Kind, Start};

use super::{Bench, MAP_BATTERIES, MAP_TDM, session_of, setup, setup_vs_bots};
use crate::v026g::backfill::{self, Dropped};
use crate::v026g::missions::Missions;
use crate::v026g::registry::{CreateError, JoinError, MatchPlayer};
use crate::v026g::{MatchEnd, MatchRegistry, MatchSetup, Settings, record, world_check};

/// The mission's map of the test data.
fn missions_map() -> MapId {
    maps::missions().next().expect("the test data has one").id
}

/// A mission's roster: `humans` players on team 0, then the server's bodies up to twenty places, the first of them the
/// players' friend and the rest on team 1.
fn mission_setup(humans: usize) -> MatchSetup {
    let mut setup = setup(MAX_PLAYERS, missions_map());
    setup.kind = MatchKind::Mission;
    for (place, player) in setup.players.iter_mut().enumerate() {
        player.profile.team = u8::from(place > humans);
        if place >= humans {
            (player.driven, player.session_id, player.account_id) = (true, 0, 0);
        }
    }
    setup
}

fn tables() -> Tables {
    let gate = Point::at([12.0, 20.5, -40.0], 1.0).expect("a point");
    Tables::of(&[gate], &Kit::ALL.map(|kit| Character { kit })).expect("tables")
}

/// A registry of a server that has a mission for so many players on the missions' map of the test data.
fn registry(least: i64, most: i64) -> MatchRegistry {
    let missions = Missions::one(missions_map(), Humans { least, most }, tables());
    MatchRegistry::new("127.0.0.1", 1236).with_missions(missions)
}

fn mission_bench(humans: usize, settings: Settings) -> Bench {
    let bodies: Vec<usize> = (humans..MAX_PLAYERS).collect();
    Bench::with_registry(registry(1, 3), mission_setup(humans), settings, &[], &bodies, true)
}

/// Everybody is in the game of place 0 and the match plays.
fn playing(bench: &Bench) -> bool {
    bench.clients[0].entered().len() == MAX_PLAYERS && bench.game().rule_state() == state::IN_PROCESS
}

/// Its games are told that it is a mission, with the tables of the one on its map; it plays at once; its bodies enter and
/// do nothing, for no bot of the server plays them; the worlds with the mission's own state are taken.
#[test]
fn a_mission_plays_at_once_and_its_bodies_stand() {
    let mut bench = mission_bench(2, Settings::default());
    bench.join(0);
    bench.join(1);
    let options = bench.clients[0].model.options.as_ref().expect("the static info");
    assert_eq!((&options.kind, options.start), (&Kind::Mission(tables().into()), Start::AtOnce));
    assert!(bench.until(3_000, playing), "{:?}", bench.clients[0].entered());
    assert!(!bench.game().has_walkers(), "no fighting bot");

    let world_in_play = |bench: &Bench| bench.game().observed().is_some_and(|(time, _)| time > 30_000);
    assert!(bench.until(120_000, world_in_play), "{:?}", bench.game().observed());
    for body in 2..MAX_PLAYERS as u8 {
        assert_eq!(bench.clients[0].relays_of(body), [], "body {body}");
    }
    assert_eq!([0, 1].map(|player| bench.game().uploads_refused(player)), [0, 0]);
    bench.assert_no_faults();
}

/// A mission is its squad's: nobody joins it, though its roster could grow and has free seats once a player left.
#[test]
fn nobody_joins_a_mission() {
    let mut bench = mission_bench(2, Settings::default());
    bench.join(0);
    bench.join(1);
    assert!(bench.until(3_000, playing));
    let joiner = MatchPlayer {
        bot: false,
        driven: false,
        session_id: session_of(20),
        account_id: 120,
        profile: setup(1, MAP_TDM).players[0].profile.clone(),
    };
    assert_eq!(bench.registry.join_running(bench.match_id, joiner), Err(JoinError::Unavailable));
    assert_eq!(bench.registry.seat(session_of(20)), None);
}

/// A mission is made with as many players as it is for, on team 0, and the server's bodies at every other of the twenty
/// places, on a map that the server has a mission for; and no other match is made on that map.
#[test]
fn a_mission_needs_its_roster_and_a_map_that_has_one() {
    let made = |setup: MatchSetup| registry(2, 3).create_growing(setup).map(drop);
    let refused = Err(CreateError::MissionRoster { least: 2, most: 3 });
    for humans in [2, 3] {
        assert_eq!(made(mission_setup(humans)), Ok(()), "{humans} players");
    }
    for humans in [0, 1, 4] {
        assert_eq!(made(mission_setup(humans)), refused, "{humans} players");
    }
    let mut one_place_short = mission_setup(3);
    one_place_short.players.pop();
    let mut against_the_others = mission_setup(3);
    against_the_others.players[2].profile.team = 1;
    let mut test_bot = mission_setup(3);
    test_bot.players[2].bot = true;
    for setup in [one_place_short, against_the_others, test_bot] {
        assert_eq!(made(setup), refused);
    }
    for map in [MAP_BATTERIES, MAP_TDM] {
        let elsewhere = MatchSetup { played: setup(1, map).played, ..mission_setup(3) };
        assert_eq!(made(elsewhere), Err(CreateError::NoMission(map)));
    }
    assert!(matches!(made(setup(2, missions_map())), Err(CreateError::StaticInfo(_))));
    assert!(made(setup_vs_bots(2, missions_map())).is_err());
}

/// Nothing but its rule's verdict ends a mission. It has no score: team points in a world, more than any other mode's
/// could be, are no reason to doubt the world and make no winner.
#[test]
fn a_mission_ends_by_its_verdict_alone() {
    let mut bench = mission_bench(1, Settings::default());
    bench.join(0);
    assert!(bench.until(3_000, playing));
    let soon = |bench: &Bench| bench.clock() / 50 * 50 + 100;
    bench.clients[0].sim.points_from = Some((soon(&bench), [900, 0]));
    let ended = |bench: &mut Bench| bench.until(60_000, |bench| bench.registry.match_count() == 0);
    assert!(!ended(&mut bench));
    bench.clients[0].sim.verdict_from = Some((soon(&bench), Verdict::Won));
    assert!(ended(&mut bench));
    let result = bench.results.try_recv().expect("over");
    assert_eq!((result.end, result.winner), (MatchEnd::ModeRule, None));
}

/// The match's own time ends no mission: past it the verdict still does. One that never has a verdict is stopped when its
/// map's time is over once more.
#[test]
fn a_mission_plays_past_the_matchs_time() {
    let match_ms = u64::from(mission_setup(1).played.map().match_time) * 1_000;
    let past_the_time = || {
        let mut bench = mission_bench(1, Settings::default());
        bench.join(0);
        assert!(bench.until(3_000, playing));
        bench.run_long(match_ms + 10_000);
        assert_eq!(bench.registry.match_count(), 1, "the match's time ended it");
        bench
    };
    let ended = |bench: &mut Bench| bench.until(30_000, |bench| bench.registry.match_count() == 0);
    let end = |bench: &Bench| bench.results.try_recv().expect("over").end;

    let mut won = past_the_time();
    won.clients[0].sim.verdict_from = Some((won.clock() / 50 * 50 + 100, Verdict::Won));
    assert!(ended(&mut won));
    assert_eq!(end(&won), MatchEnd::ModeRule);

    let mut without_a_verdict = past_the_time();
    without_a_verdict.run_long(match_ms - 20_000);
    assert_eq!(without_a_verdict.registry.match_count(), 1);
    assert!(ended(&mut without_a_verdict));
    assert_eq!(end(&without_a_verdict), MatchEnd::TimeLimit);
}

/// The match's own time ends no mission: past it the verdict still does. One that never has a verdict is stopped when its
/// map's time is over once more.
#[test]
fn a_mission_plays_past_the_matchs_time() {
    let match_ms = u64::from(setup(1, MAP_TDM).played.map().match_time) * 1_000;
    let past_the_time = || {
        let mut bench = mission_bench(1, Settings::default());
        bench.join(0);
        assert!(bench.until(3_000, playing));
        bench.run_long(match_ms + 10_000);
        assert_eq!(bench.registry.match_count(), 1, "the match's time ended it");
        bench
    };
    let ended = |bench: &mut Bench| bench.until(30_000, |bench| bench.registry.match_count() == 0);
    let end = |bench: &Bench| bench.results.try_recv().expect("over").end;

    let mut won = past_the_time();
    won.clients[0].sim.verdict_from = Some((won.clock() / 50 * 50 + 100, Verdict::Won));
    assert!(ended(&mut won));
    assert_eq!(end(&won), MatchEnd::ModeRule);

    let mut without_a_verdict = past_the_time();
    without_a_verdict.run_long(match_ms - 20_000);
    assert_eq!(without_a_verdict.registry.match_count(), 1);
    assert!(ended(&mut without_a_verdict));
    assert_eq!(end(&without_a_verdict), MatchEnd::TimeLimit);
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
    let driven: Vec<usize> = (1..setup.players.len()).collect();
    let mut bench = Bench::with_registry(registry(1, 3), setup, settings, &[], &driven, true);
    bench.join(0);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().len() == driven.len() + 1));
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
    let mission = recorded(mission_setup(1), &root.join("mission"));
    assert_eq!(backfill::recorded_play(&mission), Err(Dropped::Mission));
    assert_eq!(backfill::extract(&mission).dropped, Some(Dropped::Mission));

    let against_bots = recorded(setup_vs_bots(2, MAP_TDM), &root.join("bots"));
    assert!(backfill::recorded_play(&against_bots).is_ok());
    std::fs::remove_dir_all(root).expect("the recordings are deleted");
}

/// The check of recorded worlds knows a mission by its recorded options, and takes its worlds as the match server did.
#[test]
fn the_worlds_of_a_recorded_mission_pass_the_check_of_recorded_worlds() {
    let root = recordings("worlds");
    let recording = world_check::read_recording(&recorded(mission_setup(1), &root)).expect("it reads");
    assert!(!recording.uploads.is_empty());
    for upload in &recording.uploads {
        assert!(recording.check(&upload.body, upload.time).is_ok(), "the world at {} ms", upload.time);
    }
    std::fs::remove_dir_all(root).expect("the recording is deleted");
}
