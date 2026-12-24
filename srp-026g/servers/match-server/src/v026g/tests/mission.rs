//! A mission match (`MatchKind::Mission`): its players and the server's places, the bodies of its people, on a mission's
//! map.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ::mission::Humans;
use mission_rule::tables::{Character, Kit, Point};
use mission_rule::{Tables, Verdict};
use session::v026g::match_kind::MatchKind;
use srp_validate::panel::Line;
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

/// The roster of the kept mission, which [`registry`] has: `humans` players, and behind them its people.
fn mission_setup(humans: usize) -> MatchSetup {
    let mission = mission_content::kept_mission();
    let men = mission.cast.men();
    let mut setup = setup(humans + men.len(), missions_map());
    setup.kind = MatchKind::Mission;
    let (players, bodies) = setup.players.split_at_mut(humans);
    for player in players {
        player.profile.team = 0;
    }
    for (body, man) in bodies.iter_mut().zip(men) {
        (body.driven, body.session_id, body.account_id) = (true, 0, 0);
        body.profile.team = u8::from(!man.with_players);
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
    let setup = mission_setup(humans);
    let bodies: Vec<usize> = (humans..setup.players.len()).collect();
    Bench::with_registry(registry(1, 3), setup, settings, &[], &bodies, true)
}

/// Everybody is in the game of place 0 and the match plays.
fn playing(bench: &Bench) -> bool {
    bench.clients[0].entered().len() == bench.clients.len() && bench.game().rule_state() == state::IN_PROCESS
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
    for body in 2..bench.clients.len() as u8 {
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

/// A mission is made with as many players as it is for, on team 0, and behind them each of its people on his side, on a map
/// that the server has a mission for; and no other match is made on that map.
#[test]
fn a_mission_needs_its_roster_and_a_map_that_has_one() {
    let made = |setup: MatchSetup| registry(2, 3).create_growing(setup).map(drop);
    let people = mission_setup(0).players.len();
    let refused = Err(CreateError::MissionRoster { humans: Humans { least: 2, most: 3 }, people });
    for humans in [2, 3] {
        assert_eq!(made(mission_setup(humans)), Ok(()), "{humans} players");
    }
    for humans in [0, 1, 4] {
        assert_eq!(made(mission_setup(humans)), refused, "{humans} players");
    }
    let wrong: [(&str, fn(&mut Vec<MatchPlayer>)); 6] = [
        ("one man too few", |players| drop(players.pop())),
        ("one man too many", |players| players.push(players[3].clone())),
        ("a man on the other side", |players| players[3].profile.team ^= 1),
        ("a man before a player", |players| players.swap(2, 3)),
        ("a player against the others", |players| players[2].profile.team = 1),
        ("a test bot for a player", |players| players[2].bot = true),
    ];
    for (what, change) in wrong {
        let mut setup = mission_setup(3);
        change(&mut setup.players);
        assert_eq!(made(setup), refused, "{what}");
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
    let mut bench = mission_bench(2, Settings::default());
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
    let mut bench = mission_bench(2, Settings::default());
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
    let mut bench = mission_bench(2, Settings::default());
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
    let mut bench = mission_bench(2, Settings::default());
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
    told(&mut bench, 0, &["G 1 - -|now".to_owned()]);
    bench.run(1_000);
    assert_eq!(bench.clients[0].panel_lines(), ["M|", "H 1|on its way", "G 1 - -|now"]);
    assert_eq!(bench.game().heard_of_panel(0).unwrap(), ["L uk", "L uk"]);
}

/// A game may say what it likes on its panel, as often as it likes: ten lines a second are heard.
#[test]
fn a_flood_of_lines_is_cut() {
    let mut bench = mission_bench(2, Settings::default());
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
