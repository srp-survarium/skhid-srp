//! The map's list of spawn points has one reader in the bots' production code, `match_spawns.rs`: the list mixes the points of
//! teams with the solo points, and only the shape of the match says which are played. A raw read elsewhere (`map.spawns`)
//! fails here with its file and line: ask the match's `Tactics::spawns`.
//!
//! The parse is `layer_table.rs`'s: comments and the insides of string literals are dropped, test files are not read, nor are
//! inline test modules. A chain written over several lines is read as one.

use std::path::Path;

use super::layer_table::{code_of, inline_mod, sources};

/// Files that read the list itself: (the file, why).
const READERS: &[(&str, &str)] = &[
    ("jump_test.rs", "the real client's jump test: it is given the map's `World` alone, and runs on the battery maps"),
    ("match_spawns.rs", "the reader"),
    ("tactics/base.rs", "a map's base is made once for the map, whatever plays on it"),
];

/// The lines of `source` that read a map's list of spawn points.
fn raw_reads(source: &str) -> Vec<usize> {
    // The code with no space in it, and the line each character of it stands on.
    let (mut code, mut line_of) = (String::new(), Vec::new());
    let mut module: Option<usize> = None;
    let mut gated = false;
    for (n, raw) in source.lines().enumerate() {
        if let Some(indent) = module {
            if raw.trim_end() == format!("{}}}", " ".repeat(indent)) {
                module = None;
            }
            continue;
        }
        if gated && let Some(indent) = inline_mod(raw) {
            module = Some(indent);
            continue;
        }
        gated = raw.trim() == "#[cfg(test)]";
        for c in code_of(raw).chars().filter(|c| !c.is_whitespace()) {
            code.push(c);
            line_of.extend(std::iter::repeat_n(n + 1, c.len_utf8()));
        }
    }
    code.match_indices("map.spawns").map(|(at, name)| line_of[at + name.len() - 1]).collect()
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
fn the_parse_sees_a_chain_over_lines_and_no_comment_string_or_test_module() {
    let source = "fn a() {\n    let x = world\n        .map\n        .spawns\n        .iter();\n}\n// map.spawns\n\
                  fn b() { say(\"map.spawns\"); tactics.spawns.points(); }\nfn c() { for s in &map.spawns {} }\n\
                  #[cfg(test)]\nmod tests {\n    fn d() {\n        map.spawns.len();\n    }\n}\nfn e() { t.world.map.spawns }\n\
                  mod kept {\n    fn f() { map.spawns }\n}\n";
    assert_eq!(raw_reads(source), [4, 9, 16, 18]);
}
