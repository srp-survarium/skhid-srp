//! What is offered against the server's bots, wired everywhere it must be. The one list is
//! `session::v026g::pvb::BOT_PLAYS` (with `bot-projects.tsv` it gives `pvb::MAPS`); a row added there without the rest
//! fails here, by name, before a match is ever made of it:
//! - the bots play its mode: [`Mode::of_rules`] takes its rules, and [`Mode::ALL`] has it, so every per-mode table and
//!   every test that loops the bots' modes (the plays' `ByMode` numbers, the objective's shape) has its row (Blackout and
//!   Faction Wars play as batteries, a free-for-all's twists as the free-for-all);
//! - every offered map is of an offered mode (`pvb::MAPS`);
//! - the real-map bench has a cell of it: `scripts/bot-bench/run-ab.sh` knows its map index, and a free-for-all's
//!   version by a word of its own;
//! - the lobby can name it: the movie lists whatever number the server's rows have, by its row of the rooms' table
//!   (`Modes.tsv`).
//!
//! It replaces the Research design's "extensibility test (review A2)", whose source was not found.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use session::v026g::pvb::{BOT_PLAYS, MAPS, What};
use survarium::v026g::maps::{self, GameMode};
use survarium::v026g::twist::{LobbyMode, Twist, Version};

use super::super::objective::Mode;

/// The repository's `srp-026g` folder.
fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(tree().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// What is offered somewhere.
fn offered() -> impl Iterator<Item = What> {
    BOT_PLAYS.iter().map(|play| play.what)
}

/// The mode of the maps `what` is played on.
fn mode_of(what: What) -> GameMode {
    match what {
        What::Team(mode) => mode,
        What::Lone(version) => version.mode(),
    }
}

#[test]
fn every_offered_mode_is_one_the_bots_play_and_every_offered_map_is_of_one() {
    let modes: Vec<GameMode> = offered().map(mode_of).collect();
    for game in &modes {
        let mode = Mode::of_rules(game.rules())
            .unwrap_or_else(|_| panic!("{game:?} is offered and the bots do not play it (`Mode::of_rules`)"));
        assert!(Mode::ALL.contains(&mode), "{mode:?} is offered and not in `Mode::ALL`: its per-mode tables are not checked");
    }
    let mut once = BTreeSet::new();
    for &id in MAPS.iter() {
        assert!(once.insert(id), "{id:?} twice among the offered maps");
        let map = maps::map_mode(id).expect("an offered map is in the data");
        assert!(modes.contains(&map.mode), "{id:?}: mode {:?}", map.mode);
    }
}

/// `run-ab.sh`'s cells: the map index of each of its mode words, and the words of the modes where every player is alone.
struct BenchCells<'a> {
    indexes: BTreeSet<u8>,
    lone_words: Vec<&'a str>,
}

impl<'a> BenchCells<'a> {
    fn read(script: &'a str) -> Self {
        let from = script.find("case $mode in\n").expect("run-ab.sh: `case $mode in`");
        let mut open = 0;
        let mut indexes = BTreeSet::new();
        for line in script[from..].lines().map(str::trim) {
            open += i32::from(line.starts_with("case "));
            open -= i32::from(line == "esac");
            if open == 0 {
                break;
            }
            if let Some((_, index)) = line.split_once(" idx=") {
                let index: String = index.chars().take_while(char::is_ascii_digit).collect();
                indexes.insert(index.parse().unwrap_or_else(|_| panic!("run-ab.sh: `{line}`")));
            }
        }
        let words = script.lines().find_map(|line| line.strip_prefix("LONE_MODES=")).expect("run-ab.sh: `LONE_MODES`");
        Self { indexes, lone_words: words.trim_matches('"').split(' ').collect() }
    }
}

/// The bench's word of a version.
fn bench_word(version: Version) -> &'static str {
    match version {
        Version::Plain => "ffa",
        Version::Twist(Twist::Racket) => "racket",
        Version::Twist(Twist::Cowboy) => "cowboy",
        Version::Twist(Twist::Roulette) => "roulette",
        Version::Twist(Twist::Pistols) => "pistols",
        Version::CatchTheBattery => "catch",
        Version::ArmsRace => "race",
    }
}

#[test]
fn the_bench_has_a_cell_of_everything_offered() {
    let script = read("scripts/bot-bench/run-ab.sh");
    let cells = BenchCells::read(&script);
    for what in offered() {
        // Blackout's and Faction Wars' cells are the batteries': a match's rules name its map's file.
        let index = mode_of(what).rules().number();
        assert!(cells.indexes.contains(&index), "{what:?} is offered and run-ab.sh has no cell of map index {index}");
        if let What::Lone(version) = what {
            let word = bench_word(version);
            assert!(cells.lone_words.contains(&word), "{what:?} is offered and run-ab.sh has no mode word `{word}`");
        }
    }
}

/// The lobby numbers `what` is listed, voted and played under.
fn numbers(what: What) -> Vec<u8> {
    match what {
        What::Team(mode) => vec![mode.lobby_number()],
        What::Lone(version) => {
            let of_version = |mode: &LobbyMode| mode.pick().is_some_and(|pick| pick.version() == version);
            LobbyMode::ALL.into_iter().filter(of_version).map(LobbyMode::number).collect()
        }
    }
}

/// The movie names a mode by its row of the rooms' table and drops a number that has none (`pvbRowsOf`), so one without a
/// row would be offered by the server and shown nowhere.
#[test]
fn the_lobby_can_name_everything_offered() {
    let rooms = read("flash/lobby_menu/tables/survarium/rooms/Modes.tsv");
    for what in offered() {
        let numbers = numbers(what);
        assert!(!numbers.is_empty(), "{what:?} has no lobby number");
        for n in numbers {
            assert!(
                rooms.lines().any(|line| line.starts_with(&format!("MODES\t{n}\t"))),
                "{what:?} is offered and Modes.tsv has no row for {n}"
            );
        }
    }
}
