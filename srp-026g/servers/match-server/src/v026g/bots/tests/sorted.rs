//! The `mod` lists of the files every feature adds a module to stay in alphabetical order, so that two PRs
//! that each add a module touch two lines apart and not the same one. `cargo fmt` would keep them
//! (rustfmt's `reorder_modules`), but the repo is not rustfmt-clean, so a fmt run over these files would itself
//! conflict with every open PR; this test says it instead, and names the line.
//!
//! A *list* is a run of `mod` lines (with their `#[cfg]`/`#[path]` attributes) with nothing else between them; a
//! blank line, a comment or another item starts a new list, as in rustfmt. Enums (`PlayKind`, `Input`) are
//! not sorted: their order is part of their meaning (`PlayKind` is a `BTreeMap` key, so its order decides
//! the order plays are visited in).

use std::path::Path;

/// The names of the `mod` lists of `source` that are not in order, each as `(first wrong name, line)`.
fn unsorted(source: &str) -> Vec<(String, usize)> {
    let mut wrong = Vec::new();
    let mut previous: Option<String> = None;
    for (n, line) in source.lines().enumerate() {
        let line = line.trim_end();
        let name = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub(super) "))
            .or_else(|| line.strip_prefix("pub(in ").and_then(|rest| rest.split_once(") ")).map(|(_, rest)| rest))
            .or_else(|| line.strip_prefix("pub "))
            .unwrap_or(line)
            .strip_prefix("mod ")
            .and_then(|rest| rest.strip_suffix(';'))
            .map(str::to_owned);
        match name {
            Some(name) => {
                if let Some(before) = &previous
                    && *before > name
                {
                    wrong.push((name.clone(), n + 1));
                }
                previous = Some(name);
            }
            // An attribute belongs to the `mod` after it: the list goes on.
            None if line.starts_with("#[") => {}
            None => previous = None,
        }
    }
    wrong
}

#[test]
fn the_lists_of_modules_are_in_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/v026g/bots");
    for file in [
        "body.rs",
        "commander.rs",
        "drive.rs",
        "drive/route_search.rs",
        "fixed/mod.rs",
        "know.rs",
        "maps.rs",
        "mod.rs",
        "motor.rs",
        "path.rs",
        "plays/collect.rs",
        "plays/mod.rs",
        "reflex.rs",
        "root/mod.rs",
        "smoke.rs",
        "stuck.rs",
        "tactics.rs",
        "tests/bench.rs",
        "tests/mod.rs",
        "tests/tallies/owner/mod.rs",
        "think.rs",
        "threat.rs",
        "traps.rs",
        "tuning/mod.rs",
        "view.rs",
    ] {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        let wrong = unsorted(&source);
        assert!(wrong.is_empty(), "{file}: `mod` out of alphabetical order at (name, line) {wrong:?}");
    }
}

/// The match-end counters (`counters::counters!`): the report's lines come in the rows' order.
#[test]
fn the_match_end_counters_are_in_order() {
    use super::super::counters::{REGISTRY, ROWS};
    let rows = ROWS.iter().enumerate().map(|(at, row)| (Some((*row).to_owned()), at + 1));
    let wrong = out_of_order(rows);
    assert!(wrong.is_empty(), "counters.rs: a counter out of alphabetical order at (name, row) {wrong:?}");
    let mut rows = ROWS.iter();
    assert!(REGISTRY.iter().all(|(name, _)| rows.any(|row| row == name)), "the report's lines are not in the rows' order");
}

#[test]
fn the_check_sees_a_module_out_of_place() {
    let source = "mod b;\n#[cfg(test)]\nmod c;\nmod a;\n\nmod z;\n// a comment starts a list\nmod y;\npub mod z;\nmod zz;\n";
    assert_eq!(unsorted(source), vec![("a".to_owned(), 4)]);
}

/// The names in a list that come before the name above them, each as `(name, line)`. `None` in `names` starts a new
/// list (a section of the list, after a comment).
fn out_of_order(names: impl IntoIterator<Item = (Option<String>, usize)>) -> Vec<(String, usize)> {
    let mut wrong = Vec::new();
    let mut previous: Option<String> = None;
    for (name, line) in names {
        match name {
            Some(name) => {
                if let Some(before) = &previous
                    && *before > name
                {
                    wrong.push((name.clone(), line));
                }
                previous = Some(name);
            }
            None => previous = None,
        }
    }
    wrong
}

/// The settings of `SETTINGS` in `tests/settings.rs` by name, a comment starting a new section; an entry is
/// `s("NAME", ..)` on one line, or `s(` with `"NAME",` on the next.
fn settings_names(source: &str) -> Vec<(Option<String>, usize)> {
    let lines: Vec<&str> = source.lines().collect();
    let start = lines.iter().position(|l| l.starts_with("pub(crate) const SETTINGS")).expect("SETTINGS");
    let mut names = Vec::new();
    for (n, line) in lines.iter().enumerate().skip(start + 1) {
        let line = line.trim();
        if line == "];" {
            break;
        }
        let quoted = if let Some(rest) = line.strip_prefix("s(\"") {
            Some(rest)
        } else if line == "s(" {
            lines.get(n + 1).and_then(|next| next.trim().strip_prefix('"'))
        } else {
            None
        };
        if let Some(rest) = quoted {
            names.push((rest.split('"').next().map(str::to_owned), n + 1));
        } else if line.starts_with("//") {
            names.push((None, n + 1));
        }
    }
    names
}

/// The topics of the route tally's `topics()` by name: `Box::new(name::Type::..)` or `name()`.
fn topic_names(source: &str) -> Vec<(Option<String>, usize)> {
    let lines: Vec<&str> = source.lines().collect();
    let start = lines.iter().position(|l| l.starts_with("fn topics(")).expect("fn topics");
    let mut names = Vec::new();
    for (n, line) in lines.iter().enumerate().skip(start + 1) {
        let line = line.trim();
        if line == "]" || line == "}" {
            break;
        }
        let name = match line.strip_prefix("Box::new(") {
            Some(rest) => rest.split("::").next(),
            None => line.split('(').next(),
        };
        if let Some(name) = name.filter(|name| !name.is_empty() && *name != "vec![") {
            names.push((Some(name.to_owned()), n + 1));
        }
    }
    names
}

/// The bench's settings (`tests/settings.rs`) and the route tally's topics are kept in order of their names (within each
/// commented section of the settings), so that two PRs that each add one touch two lines apart, not the list's tail.
#[test]
fn the_settings_and_the_route_topics_are_in_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/v026g/bots/tests");
    let settings = std::fs::read_to_string(root.join("settings.rs")).unwrap();
    let names = settings_names(&settings);
    assert!(names.iter().filter(|(name, _)| name.is_some()).count() > 100, "the SETTINGS parse found too few entries");
    let wrong = out_of_order(names);
    assert!(wrong.is_empty(), "tests/settings.rs: a setting out of alphabetical order in its section at (name, line) {wrong:?}");
    let route = std::fs::read_to_string(root.join("tallies/route/mod.rs")).unwrap();
    let names = topic_names(&route);
    assert!(names.len() > 50, "the topics() parse found too few entries");
    let wrong = out_of_order(names);
    assert!(wrong.is_empty(), "tests/tallies/route/mod.rs: a topic out of alphabetical order at (name, line) {wrong:?}");
}

#[test]
fn the_list_checks_see_an_entry_out_of_place() {
    let settings = "pub(crate) const SETTINGS: &[Setting] = &[\n    // A.\n    s(\"SRP_B\", \"\", \"\"),\n    s(\"SRP_C\", \"\", \"\"),\n    // B.\n    s(\"SRP_A\", \"\", \"\"),\n    s(\n        \"SRP_D\",\n        \"\",\n        \"\",\n    ),\n    s(\"SRP_C\", \"\", \"\"),\n];\n";
    assert_eq!(out_of_order(settings_names(settings)), vec![("SRP_C".to_owned(), 12)]);
    let topics = "fn topics(bodies: usize) -> Vec<Box<dyn RouteTopic>> {\n    vec![\n        asks(),\n        Box::new(walking::Walking::new(bodies)),\n        blind_stops(),\n    ]\n}\n";
    assert_eq!(out_of_order(topic_names(topics)), vec![("blind_stops".to_owned(), 5)]);
}
