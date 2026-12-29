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

/// The game has the finders of the batteries found so far in this match, and nobody for the others.
fn has_the_matchs_finders(bench: &Bench, place: usize, found: &[(usize, usize)]) {
    let mut finders = FRESH;
    for &(battery, finder) in found {
        finders[battery] = finder as u8;
    }
    assert_eq!(bench.clients[place].sim.battery_book.finders, finders, "player {place}");
}

#[test]
fn a_game_resynced_in_the_match_keeps_who_found_what() {
    let mut bench = Bench::new(3, MAP_BATTERIES, Settings::default());
    for (client, finders) in bench.clients.iter_mut().zip([OLD, FRESH, OLDER]) {
        client.sim.battery_book.finders = finders.to_vec();
    }
    bench.join_all();
    settle(&mut bench);
    bench.run_long(130_000);
    bring(&mut bench, &[(3, 0), (5, 2)]);
    let from = bench.clients[2].clock();
    bench.clients[2].sim.salt_from = Some((from, 7));
    assert!(bench.until(10_000, |bench| bench.game().resyncs(2) == 1));
    assert!(bench.until(7_000, |bench| bench.clients[2].model.syncs == 2 && bench.stages() == "LLL"));
    has_the_matchs_finders(&bench, 2, &[(3, 0), (5, 2)]);
    bring(&mut bench, &[(4, 2), (6, 1)]);
    bench.run_long(10_000);
    assert_eq!([0, 1, 2].map(|place| bench.game().resyncs(place)), [0, 0, 1]);
    bench.assert_no_faults();
    let result = end(&mut bench);
    assert_eq!([0, 1, 2].map(|place| paid(&result, place)), [[1, 1, 1], [1, 1, 1], [2, 2, 2]]);
}

#[test]
fn a_player_back_after_a_lost_connection_gets_who_found_what() {
    let mut bench = Bench::new(3, MAP_BATTERIES, Settings::default());
    bench.clients[0].sim.battery_book.finders = OLD.to_vec();
    bench.join_all();
    settle(&mut bench);
    bench.run_long(130_000);
    bring(&mut bench, &[(3, 0), (5, 2)]);
    bench.clients[2].drop_link();
    bench.run(2_000);
    // Its game was started anew, or came from another match.
    for finders in [FRESH, OLDER] {
        let brought = bench.clients[0].sim.brought.clone();
        bench.restart(2);
        (bench.clients[2].sim.battery_book.finders, bench.clients[2].sim.brought) = (finders.to_vec(), brought);
        bench.clients[2].connect();
        assert!(bench.until(1_000, |bench| bench.clients[2].model.options.is_some()));
        bench.clients[2].ready();
        assert!(bench.until(10_000, |bench| bench.stages() == "LLL"));
        has_the_matchs_finders(&bench, 2, &[(3, 0), (5, 2)]);
        if finders == FRESH {
            bench.clients[2].drop_link();
            bench.run(2_000);
        }
    }
    bring(&mut bench, &[(4, 2), (6, 1)]);
    in_step(&bench);
    let result = end(&mut bench);
    assert_eq!([0, 1, 2].map(|place| paid(&result, place)), [[1, 1, 1], [1, 1, 1], [2, 2, 2]]);
}

#[test]
fn the_games_that_come_after_the_first_worlds_giver_left_have_the_matchs_finders() {
    // It leaves before anybody else is in: the next game starts from its world, cleaned, not from its own.
    let mut bench = Bench::growing(2, MAP_BATTERIES, Settings::default());
    for (client, finders) in bench.clients.iter_mut().zip([OLD, OLDER]) {
        client.sim.battery_book.finders = finders.to_vec();
    }
    bench.join(0);
    bench.clients[0].drop_link();
    bench.join(1);
    has_the_matchs_finders(&bench, 1, &[]);

    // It leaves a running match: the other game's worlds serve a newcomer.
    let mut bench = Bench::growing(2, MAP_BATTERIES, Settings::default());
    bench.clients[0].sim.battery_book.finders = OLD.to_vec();
    bench.join_all();
    settle(&mut bench);
    bench.run_long(130_000);
    bring(&mut bench, &[(3, 0), (5, 1)]);
    bench.clients[0].leave();
    bench.run(1_000);
    let place = late_join::reserve(&mut bench);
    bench.clients[place].sim.battery_book.finders = OLDER.to_vec();
    bench.clients[place].sim.brought = bench.clients[1].sim.brought.clone();
    bench.join(place);
    bench.run_long(5_000);
    has_the_matchs_finders(&bench, place, &[(3, 0), (5, 1)]);
    bring(&mut bench, &[(4, place), (6, 1)]);
    in_step(&bench);
    let result = end(&mut bench);
    assert_eq!([0, 1, place].map(|place| paid(&result, place)), [[1, 1, 1], [2, 2, 2], [1, 1, 1]]);
}

/// Recorded battery matches (`SRP_BATTERY_RECORDINGS`: `.srprec` files or folders of them, `:`-joined), played on a server of
/// before the step, with `SRP_GAME_DATA` the game data of their maps.
mod recorded {
    use super::super::super::record::{self, ACCEPTED_WORLD, AcceptedWorld, OUT};
    use super::super::super::sur_convert::{OptionsParts, mask_len};
    use super::super::super::world_check::{self, Recording, Upload};
    use super::*;
    use std::collections::{BTreeMap, HashSet};
    use std::path::{Path, PathBuf};
    use survarium::v026g::maps::{self, MapMode};
    use survarium::v026g::match_msgs::ServerMessage;
    use survarium::v026g::match_msgs::client_model::decode_server;
    use survarium::v026g::match_msgs::snapshot::{self, Statistics};
    use udp_transport::table::{Direction, Table};
    use udp_transport::wire;

    fn paths() -> Vec<PathBuf> {
        let listed = std::env::var("SRP_BATTERY_RECORDINGS").expect("SRP_BATTERY_RECORDINGS");
        let mut paths: Vec<PathBuf> = Vec::new();
        for entry in listed.split(':').filter(|entry| !entry.is_empty()).map(PathBuf::from) {
            if entry.is_dir() {
                let files = std::fs::read_dir(&entry).unwrap().filter_map(|file| Some(file.ok()?.path()));
                paths.extend(files.filter(|path| path.extension().is_some_and(|end| end == "srprec")));
            } else {
                paths.push(entry);
            }
        }
        paths.sort();
        paths
    }

    fn statistics(recording: &Recording, map: &MapMode, upload: &Upload) -> Statistics {
        let batteries = map.victory_items_count as usize;
        let world = snapshot::decode(upload.time, &upload.body, recording.places(), map.mode.rules(), batteries);
        let read = world.and_then(|world| world.statistics).expect("a world's statistics");
        assert_eq!(read.victory_items.len(), batteries);
        read
    }

    fn finders(read: &Statistics) -> Vec<u8> {
        read.victory_items.iter().map(|battery| battery.first_finder).collect()
    }

    fn named(finders: &[u8]) -> usize {
        finders.iter().filter(|&&finder| finder != NOBODY).count()
    }

    /// The worlds the recorded server took as the match's.
    fn taken(path: &Path) -> HashSet<AcceptedWorld> {
        let mut taken = HashSet::new();
        record::read_each(path, |record| {
            if record.kind == ACCEPTED_WORLD {
                taken.extend(AcceptedWorld::parse(record.bytes));
            }
        })
        .expect("a recording");
        taken
    }

    /// The first world each place was sent, of the match's start.
    fn sent(path: &Path, recording: &Recording) -> BTreeMap<u8, Vec<u8>> {
        let mut parts: BTreeMap<u8, OptionsParts> = BTreeMap::new();
        let mut sent: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        let places = recording.places() as u8;
        let masks = mask_len(recording.growing_roster, places);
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
                if let Ok(ServerMessage::Snapshot { time: INITIAL_MS, body, .. }) = decode_server(0xE8, &whole, places) {
                    sent.entry(record.place).or_insert(body);
                }
            }
        })
        .expect("a recording");
        sent
    }

    /// The match's start on this server: the recorded players' places, and each game that gave a first world gives it
    /// again, in the same order. What each was then sent. `None` when the server's draws for the match (its keeper's
    /// artefact, Faction Wars' kits: a world's objects) did not come out as the recorded ones.
    fn started(recording: &Recording, firsts: &[&Upload]) -> Option<Vec<Vec<u8>>> {
        let options = recording.options.as_ref().expect("the match's options");
        let places = recording.initial_players.unwrap_or(options.players.len());
        let mut setup = setup(places, options.map.map().id);
        for (player, recorded) in setup.players.iter_mut().zip(&options.players) {
            player.profile = recorded.clone();
        }
        let kits = |profiles: &[MatchProfile]| -> Vec<_> {
            let slots = |kit: &MatchKit| (kit.slots, kit.modifiers);
            profiles.iter().map(|each| (each.items.clone(), each.kits.iter().map(slots).collect::<Vec<_>>())).collect()
        };
        let recorded = kits(&options.players[..places]);
        let mut bench = (0..400)
            .map(|_| Bench::with_setup(setup.clone(), Settings::default(), &[], &[], recording.growing_roster))
            .find(|bench| kits(&bench.registry.formed(bench.match_id).expect("the match").profiles) == recorded)?;
        let mut worlds = Vec::new();
        let mut came = HashSet::new();
        for first in firsts.iter().filter(|first| usize::from(first.place) < places && came.insert(first.place)) {
            let place = usize::from(first.place);
            bench.clients[place].initial_world = Some(first.body.clone());
            bench.join(place);
            worlds.extend(bench.clients[place].taken.iter().find_map(|message| match message {
                ServerMessage::Snapshot { body, .. } => Some(body.clone()),
                _ => None,
            }));
        }
        Some(worlds)
    }

    /// - The games of a match all began with the finders of one first world, the one the server took, the game that gave
    ///   it too; and no old finder came from anywhere else: in every world of the match the batteries with a finder are
    ///   that world's and the ones counted as found since.
    /// - The same start on this server: every game is sent that world with its finders forgotten and nothing else changed.
    #[test]
    #[ignore = "needs SRP_BATTERY_RECORDINGS (recorded battery matches) and SRP_GAME_DATA; run alone"]
    fn old_finders_come_with_the_first_world_alone_and_the_server_forgets_them() {
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
        // The game keeps ten records (the reset's loop, 0x3348A7).
        let with_batteries = || maps::playable().filter(|map| map.mode.rules().has_batteries());
        assert!(with_batteries().all(|map| map.victory_items_count == 10));
        let mut counts: BTreeMap<String, usize> = BTreeMap::from([("maps with ten batteries".to_owned(), with_batteries().count())]);
        for path in paths() {
            let name = path.display();
            let recording = world_check::read_recording(&path).expect("a recording");
            let mut count = |what: &str, n: usize| *counts.entry(what.to_owned()).or_default() += n;
            let Some(map) = recording.options.as_ref().map(|options| options.map.map()) else {
                count("recordings with no roster", 1);
                continue;
            };
            if !map.mode.rules().has_batteries() {
                continue;
            }
            let taken = taken(&path);
            let is_taken = |upload: &&Upload| taken.contains(&AcceptedWorld::of(upload.time, &upload.body));
            let firsts: Vec<&Upload> = recording.uploads.iter().filter(|upload| upload.time == INITIAL_MS).collect();
            let Some(&first) = firsts.iter().find(|upload| is_taken(upload)) else {
                count("matches whose first world is not known", 1);
                continue;
            };
            let old = finders(&statistics(&recording, map, first));
            let kind = if named(&old) > 0 { "with old finders" } else { "clean" };
            count(&format!("matches {kind}"), 1);
            if named(&old) > 0 && firsts.iter().any(|other| named(&finders(&statistics(&recording, map, other))) == 0) {
                count("matches with old finders where another game's own first world was clean", 1);
            }
            let sent = sent(&path, &recording);
            assert!(sent.values().all(|body| *body == first.body), "{name}: one first world for all");
            count("matches whose giver was sent its own world back", usize::from(sent.contains_key(&first.place)));

            // Every eighth world and the last, for the time it takes.
            for (n, upload) in recording.uploads.iter().enumerate() {
                if (n % 8 != 0 && n + 1 != recording.uploads.len()) || !is_taken(&upload) {
                    continue;
                }
                let read = statistics(&recording, map, upload);
                let now = finders(&read);
                let kept = std::iter::zip(&old, &now).all(|(old, now)| *old == NOBODY || old == now);
                assert!(kept, "{name}: {old:?}, at {} ms {now:?}", upload.time);
                let found: u32 = read.players.iter().map(|player| player.total(event::VICTORY_ITEM_FOUND)).sum();
                assert_eq!(named(&now), named(&old) + found as usize, "{name}: at {} ms", upload.time);
                count("later worlds with these finders and the found ones", 1);
            }

            if firsts.iter().any(|first| recording.check(&first.body, INITIAL_MS).is_err()) {
                count("starts today's game data does not take", 1);
                continue;
            }
            println!("{name}: {kind}, {} first worlds", firsts.len());
            let Some(handed_out) = started(&recording, &firsts) else {
                count("starts whose draws did not come again", 1);
                continue;
            };
            assert!(!handed_out.is_empty(), "{name}: nobody started");
            for body in &handed_out {
                let upload = Upload { body: body.clone(), ..first.clone() };
                assert_eq!(named(&finders(&statistics(&recording, map, &upload))), 0, "{name}");
                recording.check(body, INITIAL_MS).unwrap_or_else(|why| panic!("{name}: {why:?}"));
                let changed = std::iter::zip(&first.body, body).filter(|(a, b)| a != b).count();
                assert_eq!((body.len(), changed), (first.body.len(), named(&old)), "{name}");
            }
            count(&format!("starts on this server, {kind}"), 1);
            count("games started from a world with no finder", handed_out.len());
        }
        println!("{counts:#?}");
    }
}
