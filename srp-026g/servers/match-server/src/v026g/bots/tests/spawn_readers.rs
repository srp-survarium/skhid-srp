//! The map's list of spawn points has one reader in the bots' production code, `match_spawns.rs`: the list mixes the points of
//! teams with the solo points, and only the shape of the match says which are played. A raw read elsewhere (`map.spawns`)
//! fails here with its file and line: ask the match's `Tactics::spawns`.
//!
//! What counts as production code is `production_code.rs`'s: no comment, no literal, nothing under `#[cfg(test)]`. A chain
//! written over several lines is read as one.

use std::path::Path;

use super::layer_table::sources;
use super::production_code::production_words;

/// Files that read the list itself: (the file, why).
const READERS: &[(&str, &str)] = &[
    ("jump_test.rs", "the real client's jump test: it is given the map's `World` alone, and runs on the battery maps"),
    ("match_spawns.rs", "the reader"),
    ("tactics/base.rs", "a map's base is made once for the map, whatever plays on it"),
];

/// The lines of `source`'s production code that read a map's list of spawn points.
fn raw_reads(source: &str) -> Vec<usize> {
    let names_map = |word: &str| word.rsplit('_').next() == Some("map");
    production_words(source)
        .windows(3)
        .filter_map(|words| match words {
            &[(map, _), (".", _), ("spawns", line)] if names_map(map) => Some(line),
            _ => None,
        })
        .collect()
}

#[test]
fn only_match_spawns_reads_the_maps_list_of_spawn_points() {
    let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/v026g/bots");
    let mut files = Vec::new();
    sources(&bots, "", &mut files);
    let mut raw = Vec::new();
    for file in files {
        let reads = raw_reads(&std::fs::read_to_string(bots.join(&file)).unwrap());
        let reader = READERS.iter().any(|(name, _)| *name == file);
        assert!(!reader || !reads.is_empty(), "{file} reads the list no more: drop it from READERS");
        if !reader {
            raw.extend(reads.iter().map(|line| format!("{file}:{line}")));
        }
    }
    assert!(raw.is_empty(), "read the match's points (`Tactics::spawns`), not the map's list: {raw:?}");
}

#[test]
fn the_parse_sees_a_chain_over_lines_and_no_comment_string_or_test_code() {
    let source = "fn a() {\n    let x = world\n        .map\n        .spawns\n        .iter();\n}\n// map.spawns\n\
                  fn b() { say(\"map.spawns\"); tactics.spawns.points(); }\nfn c() { for s in &map.spawns {} }\n\
                  #[cfg(test)]\nmod tests {\n    fn d() {\n        map.spawns.len();\n    }\n}\nfn e() { t.world.map.spawns }\n\
                  mod kept {\n    fn f() { map.spawns }\n}\n#[cfg(test)]\nfn g() { map.spawns }\n";
    assert_eq!(raw_reads(source), [4, 9, 16, 18]);
}
