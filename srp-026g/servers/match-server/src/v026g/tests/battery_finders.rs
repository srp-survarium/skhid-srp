//! A battery match whose games played one before (`docs/notes/battery-finders.md`): the first
//! world names that match's finders, the server forgets them (`Game::forget_earlier_finders`), and
//! who finds a battery and brings it home is paid for it, whichever game gave the world.

use super::client::INITIAL_MS;
use super::game::settle;
use super::*;
use survarium::v026g::match_msgs::snapshot::{VictoryItemStatus, event};

const NOBODY: u8 = VictoryItemStatus::NOBODY;
/// The finders of a game that was just started.
const FRESH: [u8; 10] = [NOBODY; 10];
/// The finders two games kept from their match before, as live first worlds had them.
const OLD: [u8; 10] = [2, 13, 0, 6, 11, 0, 6, 0, 13, 11];
const OLDER: [u8; 10] = [NOBODY, 1, 1, 3, 0, NOBODY, 4, 0, 1, 2];

/// What the match pays a place: batteries found, put in, and found and brought home alone (the
/// quest "Find and bring batteries").
fn paid(result: &MatchResult, place: usize) -> [u32; 3] {
    let statistics = result.players[place].statistics.as_ref().expect("statistics");
    [event::VICTORY_ITEM_FOUND, event::PUT_VICTORY_ITEM_IN_CONTAINER, event::SOLO_DELIVERY]
        .map(|event| statistics.total(event))
}

/// From 100 ms on, each at its tick: `brought` are found and brought home, in every game.
fn bring(bench: &mut Bench, brought: &[(usize, usize)]) {
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.brought.extend(brought.iter().zip(0..).map(|(&(battery, place), n)| (at + 50 * n, battery, place)));
    }
    bench.run(1_000);
}

/// Every battery is home: the match ends, and pays.
fn end(bench: &mut Bench) -> MatchResult {
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.points_from = Some((at, [10, 0]));
    }
    // The server's bots have no game here.
    let games = |bench: &Bench| bench.clients.iter().filter(|client| client.model.is_synced()).all(|client| client.closed);
    assert!(bench.until(12_000, games));
    bench.results.try_recv().expect("a result")
}

/// Nobody had another world than the others.
fn in_step(bench: &Bench) {
    for place in 0..bench.clients.len() {
        assert_eq!(bench.game().resyncs(place), 0, "player {place}");
    }
    bench.assert_no_faults();
}

#[test]
fn who_finds_a_battery_and_brings_it_home_is_paid_whatever_match_the_games_played_before() {
    // The first game gives the first world.
    for finders in [[FRESH, FRESH], [OLD, FRESH], [FRESH, OLD], [OLD, OLDER], [OLD, OLD]] {
        let mut bench = Bench::new(2, MAP_BATTERIES, Settings::default());
        for (client, finders) in bench.clients.iter_mut().zip(finders) {
            client.sim.battery_book.finders = finders.to_vec();
        }
        bench.join_all();
        settle(&mut bench);
        bench.run_long(130_000);
        // Batteries whose old finders are another place, nobody and the one who brings it.
        bring(&mut bench, &[(3, 0), (4, 1), (7, 0), (1, 1)]);
        in_step(&bench);
        let result = end(&mut bench);
        for place in 0..2 {
            assert_eq!(paid(&result, place), [2, 2, 2], "{finders:?}, player {place}");
        }
    }
}

#[test]
fn a_player_alone_against_bots_is_paid_for_the_batteries_of_the_second_match_too() {
    let mut bench = Bench::vs_bots(4, MAP_BATTERIES, Settings::default(), &[1, 2, 3]);
    bench.clients[0].sim.battery_book.finders = OLD.to_vec();
    bench.join(0);
    assert!(bench.until(3_000, |bench| bench.clients[0].entered().len() == 4));
    bench.run_long(130_000);
    bring(&mut bench, &[(3, 0), (4, 0), (2, 1)]);
    in_step(&bench);
    let result = end(&mut bench);
    assert!(result.kind.vs_bots());
    assert_eq!(paid(&result, 0), [2, 2, 2]);
    // The bot's own: nobody else is counted for it.
    assert_eq!(paid(&result, 1), [1, 1, 1]);
}

#[test]
fn a_late_joiner_with_old_finders_has_the_matchs_own() {
    let mut bench = Bench::growing(2, MAP_BATTERIES, Settings::default());
    bench.clients[0].sim.battery_book.finders = OLDER.to_vec();
    bench.join_all();
    settle(&mut bench);
    bench.run_long(130_000);
    bring(&mut bench, &[(3, 0)]);
    let place = late_join::reserve(&mut bench);
    bench.clients[place].sim.battery_book.finders = OLD.to_vec();
    bench.join(place);
    bench.run_long(5_000);
    // The one found so far, and nobody's else.
    let mut finders = FRESH;
    finders[3] = 0;
    assert_eq!(bench.clients[place].sim.battery_book.finders, finders);
    bring(&mut bench, &[(4, place), (5, 1)]);
    in_step(&bench);
    let result = end(&mut bench);
    for place in 0..3 {
        assert_eq!(paid(&result, place), [1, 1, 1], "player {place}");
    }
}

/// Over recordings of a server of before the step (`SRP_BATTERY_RECORDINGS`: `.srprec` files or folders of them, `:`-joined;
/// `SRP_GAME_DATA` the game data with their maps): every first world a game gave reads, is one the games may load with its
/// finders forgotten, and names none then; and the game that gave the world its match started from was sent that world too.
#[test]
#[ignore = "needs SRP_BATTERY_RECORDINGS (recorded battery matches) and SRP_GAME_DATA; run alone"]
fn the_first_worlds_of_recorded_matches_are_handed_out_with_nothing_found() {
    use super::super::record::{self, OUT};
    use super::super::sur_convert::{OptionsParts, mask_len};
    use super::super::world_check;
    use std::collections::BTreeMap;
    use survarium::v026g::match_msgs::ServerMessage;
    use survarium::v026g::match_msgs::client_model::decode_server;
    use survarium::v026g::match_msgs::snapshot;
    use udp_transport::table::{Direction, Table};
    use udp_transport::wire;

    survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
    let listed = std::env::var("SRP_BATTERY_RECORDINGS").expect("SRP_BATTERY_RECORDINGS");
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    for entry in listed.split(':').filter(|entry| !entry.is_empty()).map(std::path::PathBuf::from) {
        if entry.is_dir() {
            let files = std::fs::read_dir(&entry).unwrap().filter_map(|file| Some(file.ok()?.path()));
            paths.extend(files.filter(|path| path.extension().is_some_and(|end| end == "srprec")));
        } else {
            paths.push(entry);
        }
    }
    paths.sort();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut count = |what: &str| *counts.entry(what.to_owned()).or_default() += 1;
    for path in &paths {
        let recording = world_check::read_recording(path).expect("a recording");
        let Some(map) = recording.options.as_ref().map(|options| options.map.map()) else {
            count("recordings with no roster");
            continue;
        };
        if !map.mode.rules().has_batteries() {
            continue;
        }
        count("matches");
        let batteries = map.victory_items_count as usize;
        for upload in recording.uploads.iter().filter(|upload| upload.time == INITIAL_MS) {
            let read = |body: &[u8]| {
                snapshot::decode(INITIAL_MS, body, recording.places(), map.mode.rules(), batteries).map(|world| {
                    assert_eq!(world.statistics.as_ref().map(|read| read.victory_items.len()), Some(batteries));
                    (world.batteries_found(), world.with_nothing_found())
                })
            };
            let (found, forgotten) = read(&upload.body).unwrap_or_else(|| panic!("{}: a first world", path.display()));
            if recording.check(&upload.body, upload.time).is_err() {
                count("first worlds this server's data refuses");
                continue;
            }
            match forgotten {
                None => {
                    assert_eq!(found, 0);
                    count("first worlds with no finder");
                }
                Some(body) => {
                    assert!((1..=batteries).contains(&found));
                    recording.check(&body, upload.time).unwrap_or_else(|why| panic!("{}: {why:?}", path.display()));
                    assert_eq!(read(&body), Some((0, None)));
                    count("first worlds with old finders, forgotten");
                }
            }
        }
        // What each place was sent as its first world.
        let mut parts: BTreeMap<u8, OptionsParts> = BTreeMap::new();
        let mut sent: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        let masks = mask_len(recording.growing_roster, recording.places() as u8);
        record::read_each(path, |record| {
            if record.kind != OUT || sent.contains_key(&record.place) {
                return;
            }
            let Ok(datagram) = wire::parse(Table::Match, Direction::ToClient, record.bytes, masks) else {
                return;
            };
            for message in datagram.messages.iter().filter(|message| message.id == 0xE8) {
                let Some(whole) = parts.entry(record.place).or_default().push(message) else {
                    continue;
                };
                if let Ok(ServerMessage::Snapshot { time: INITIAL_MS, body, .. }) =
                    decode_server(0xE8, &whole, recording.places() as u8)
                {
                    sent.entry(record.place).or_insert(body);
                }
            }
        })
        .expect("a recording");
        let Some(first) = sent.values().next() else {
            count("matches whose first world was not read as sent");
            continue;
        };
        assert!(sent.values().all(|body| body == first), "{}: one first world for all", path.display());
        let givers = recording.uploads.iter().filter(|upload| upload.time == INITIAL_MS && upload.body == *first);
        if givers.map(|upload| upload.place).any(|place| sent.contains_key(&place)) {
            count("matches whose giver was sent its own world");
        }
    }
    println!("{counts:#?}");
}
