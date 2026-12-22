//! The modes offered against the server's bots, wired everywhere a mode must be. The one list of them is
//! `session::v026g::pvb::bots_play` (with `bot-projects.tsv` it gives `pvb::MAPS`, and the lobby's `bots_play` is it);
//! a mode added there without the rest fails here, by name, before a match is ever made of it:
//! - the bots play it: [`Mode::of_rules`] takes its rules, and [`Mode::ALL`] has it, so every per-mode table and every
//!   test that loops the bots' modes (the plays' `ByMode` numbers, the objective's shape) has its row (Blackout and
//!   Faction Wars play as batteries);
//! - every offered map is of an offered mode (`pvb::MAPS`);
//! - the real-map bench runs it: `scripts/bot-bench/run-ab.sh` has its bot mode in both of its `case` blocks (a mode's
//!   cells are its maps' `day_<n>` files);
//! - the lobby's bot menu can name it: the movie lists whatever mode the server's rows have, by its row of the rooms'
//!   table (`Modes.tsv`).
//!
//! The lobby's `bots_play` is `pvb::bots_play`, so it cannot differ. It replaces the Research design's "extensibility
//! test (review A2)", whose source was not found.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use session::v026g::pvb::{MAPS, bots_play};
use survarium::v026g::maps::{self, GameMode};

use super::super::objective::Mode;

/// The repository's `srp-026g` folder.
fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(tree().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The bench's number of a mode: its rules' (Blackout and Faction Wars are batteries there).
fn number(game: GameMode) -> u8 {
    game.rules().number()
}

/// The modes offered against the server's bots ([`bots_play`]).
fn offered() -> impl Iterator<Item = GameMode> {
    GameMode::ALL.into_iter().filter(|&game| bots_play(game))
}

#[test]
fn every_offered_mode_is_one_the_bots_play_and_every_offered_map_is_of_one() {
    for game in offered() {
        let mode = Mode::of_rules(game.rules())
            .unwrap_or_else(|_| panic!("{game:?} is offered and the bots do not play it (`Mode::of_rules`)"));
        assert!(Mode::ALL.contains(&mode), "{mode:?} is offered and not in `Mode::ALL`: its per-mode tables are not checked");
    }
    let mut once = BTreeSet::new();
    for &id in MAPS.iter() {
        assert!(once.insert(id), "{id:?} twice among the offered maps");
        let map = maps::map_mode(id).expect("an offered map is in the data");
        assert!(bots_play(map.mode), "{id:?}: mode {:?}", map.mode);
    }
    // A mode the bots cannot play is never offered.
    for game in GameMode::ALL {
        if bots_play(game) {
            assert!(Mode::of_rules(game.rules()).is_ok(), "{game:?}");
        }
    }
}

/// `run-ab.sh`'s cells: in each `case $mode in` block, the map index of each named mode and of the default (`*)`).
fn bench_cases(script: &str) -> Vec<BTreeSet<u8>> {
    let mut blocks = Vec::new();
    let mut lines = script.lines();
    while let Some(line) = lines.next() {
        if !line.trim().starts_with("case $mode in") {
            continue;
        }
        let mut indexes = BTreeSet::new();
        for line in lines.by_ref() {
            let line = line.trim();
            if line == "esac" {
                break;
            }
            if let Some((_, index)) = line.split_once("idx=") {
                let index: String = index.chars().take_while(char::is_ascii_digit).collect();
                indexes.insert(index.parse().unwrap_or_else(|_| panic!("run-ab.sh: `{line}`")));
            }
        }
        blocks.push(indexes);
    }
    blocks
}

#[test]
fn the_bench_runs_every_offered_mode() {
    let blocks = bench_cases(&read("scripts/bot-bench/run-ab.sh"));
    assert_eq!(blocks.len(), 2, "run-ab.sh has two `case $mode in` blocks (the cells and the workers)");
    for (n, indexes) in blocks.iter().enumerate() {
        for game in offered() {
            assert!(
                indexes.contains(&number(game)),
                "run-ab.sh's case block {n} has no cell for {game:?} (mode {})",
                number(game)
            );
        }
    }
}

/// The movie names a mode by its row of the rooms' table and drops a number that has none (`pvbRowsOf`), so a mode
/// without a row would be offered by the server and shown nowhere. The free-for-all's versions are held to the table by
/// `survarium::v026g::twist`'s test.
#[test]
fn the_lobby_menu_can_name_every_offered_mode() {
    let rooms = read("flash/lobby_menu/tables/survarium/rooms/Modes.tsv");
    for game in offered() {
        let n = game.lobby_number();
        assert!(
            rooms.lines().any(|line| line.starts_with(&format!("MODES\t{n}\t"))),
            "{game:?} is offered and Modes.tsv has no row for mode {n}"
        );
    }
}
