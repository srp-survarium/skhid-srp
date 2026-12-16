//! The modes offered against the server's bots, wired everywhere a mode must be. The one list of them is
//! `session::v026g::pvb::MODES` (its rows give `pvb::MAPS` and the lobby's `bots_play`); a mode added there without
//! the rest fails here, by name, before a match is ever made of it:
//! - the bots play it: [`Mode::of_rules`] takes its rules, and [`Mode::ALL`] has it, so every per-mode table and every
//!   test that loops the bots' modes (the plays' `ByMode` numbers, the objective's shape) has its row;
//! - its eight days are its own and no other mode's (`pvb::MAPS` is read off the rows);
//! - the real-map bench runs it: `scripts/bot-bench/run-ab.sh` has the mode in both of its `case` blocks (a mode's
//!   cells are its maps' `day_<n>` files);
//! - the lobby's bot menu shows it as a kind of its own: the movie's `PVB_MODE_ROWS` is the number of modes,
//!   `pvbKind` keeps it apart (the batteries are the menu's default kind), and `pvbModeName` names it by the rooms'
//!   table when the game has no name of its own for it (`Modes.tsv` has its row).
//!
//! The lobby's `bots_play` is `pvb::bots_play`, so it cannot differ. It replaces the Research design's "extensibility
//! test (review A2)", whose source was not found.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use session::v026g::pvb::{MAPS, MODES, bots_play};
use survarium::v026g::maps::GameMode;

use super::super::objective::Mode;

/// The repository's `srp-026g` folder.
fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(tree().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The lobby's number of a mode (its configs' `mode.mode`; the four the bots play are their rules' numbers).
fn number(game: GameMode) -> u8 {
    game.rules().number()
}

#[test]
fn every_offered_mode_is_one_the_bots_play_and_every_one_they_play_is_offered_on_its_days() {
    let mut days = BTreeSet::new();
    for offered in MODES {
        let mode = Mode::of_rules(offered.mode.rules())
            .unwrap_or_else(|_| panic!("{:?} is offered and the bots do not play it (`Mode::of_rules`)", offered.mode));
        assert!(Mode::ALL.contains(&mode), "{mode:?} is offered and not in `Mode::ALL`: its per-mode tables are not checked");
        assert!(bots_play(offered.mode));
        for id in offered.days {
            assert!(days.insert(id), "{id:?} twice among the offered days");
        }
    }
    assert_eq!(days.len(), MAPS.len());
    assert!(MAPS.iter().all(|id| days.contains(id)));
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
        for offered in MODES {
            assert!(
                indexes.contains(&number(offered.mode)),
                "run-ab.sh's case block {n} has no cell for {:?} (mode {})",
                offered.mode,
                number(offered.mode)
            );
        }
    }
}

/// The `GameMode` constants the ActionScript `body` names (`GameMode.NAME`), as numbers by `GameMode.as`.
fn movie_modes(body: &str, constants: &str) -> BTreeSet<u8> {
    let value = |name: &str| -> u8 {
        let line = constants
            .lines()
            .find(|line| line.contains(&format!(" {name}:int = ")))
            .unwrap_or_else(|| panic!("GameMode.as has no {name}"));
        line.rsplit("= ").next().unwrap().trim_end_matches(';').trim().parse().unwrap()
    };
    body.split("GameMode.")
        .skip(1)
        .map(|rest| rest.chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect::<String>())
        .map(|name| value(&name))
        .collect()
}

/// The movie's function `name`: from its line to its closing brace (a method's, at the class's indent).
fn function<'a>(movie: &'a str, name: &str) -> &'a str {
    let start = movie.find(&format!("function {name}(")).unwrap_or_else(|| panic!("the movie has no {name}"));
    let rest = &movie[start..];
    let end = rest.find("\n      }\n").unwrap_or_else(|| panic!("{name} has no end"));
    &rest[..end]
}

#[test]
fn the_lobby_menu_shows_every_offered_mode_as_a_kind() {
    let movie = read("flash/lobby_menu/src/survarium/gsearch/MatchMakingSettings.as");
    let constants = read("flash/lobby_menu/src/survarium/constants/GameMode.as");
    let rows = movie.lines().find(|line| line.contains("PVB_MODE_ROWS:int = ")).expect("PVB_MODE_ROWS");
    let rows: usize = rows.rsplit("= ").next().unwrap().trim_end_matches(';').trim().parse().unwrap();
    assert_eq!(rows, MODES.len(), "the bot menu's mode rows (PVB_MODE_ROWS)");
    let kind = function(&movie, "pvbKind");
    let named = function(&movie, "pvbModeName");
    // The batteries are the menu's default kind and the game's own name for it; Team Deathmatch has its own name too.
    let default_kind = movie_modes(kind.rsplit(':').next().unwrap(), &constants);
    let kinds = movie_modes(kind, &constants);
    let srp_named = movie_modes(named.split("return RoomsText").next().unwrap(), &constants);
    let rooms = read("flash/lobby_menu/tables/survarium/rooms/Modes.tsv");
    for offered in MODES {
        let n = number(offered.mode);
        assert!(kinds.contains(&n), "pvbKind does not keep {:?} (mode {n}) apart", offered.mode);
        let own_name = default_kind.contains(&n) || offered.mode == GameMode::TeamDeathmatch;
        assert!(own_name || srp_named.contains(&n), "pvbModeName gives {:?} (mode {n}) no name", offered.mode);
        assert!(
            rooms.lines().any(|line| line.starts_with(&format!("MODES\t{n}\t"))),
            "Modes.tsv has no row for mode {n}"
        );
    }
}
