//! `bots/ARCHITECTURE.md` stays honest: its codemap has one entry for every file directly in `bots/` and for every
//! subfolder, and names no file of `bots/` that is not there, so a move or a delete that forgets the doc fails here.
//!
//! The parse is simple on purpose. The codemap is the lines after the `## Codemap` heading up to the next `## `
//! heading. In it, an entry is a line that starts with "- `"; its first backticked span is its subject: `name.rs` for a
//! file of `bots/`, `name/` for a subfolder. Every other backticked span of an entry that is a bare file name
//! (`[a-z0-9_]+.rs`) must be a file of `bots/` too. A file of a subfolder is written with its folder (`plays/mod.rs`)
//! and is not checked. Lines outside the codemap are not read.

use std::collections::BTreeMap;
use std::path::Path;

/// The lines of the codemap: after the `## Codemap` heading, up to the next level-2 heading.
fn codemap(doc: &str) -> Vec<&str> {
    doc.lines()
        .skip_while(|line| line.trim_end() != "## Codemap")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .collect()
}

/// The backticked spans of a line, in order.
fn spans(line: &str) -> Vec<&str> {
    line.split('`').skip(1).step_by(2).collect()
}

/// Whether `span` is a bare file name: `[a-z0-9_]+.rs`.
fn is_file_name(span: &str) -> bool {
    span.strip_suffix(".rs").is_some_and(|stem| {
        !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}

/// What the codemap names: each entry's subject with the number of entries it has, and the bare file names the
/// entries mention besides their subjects.
struct Named<'a> {
    subjects: BTreeMap<&'a str, usize>,
    mentioned: Vec<&'a str>,
}

fn named(doc: &str) -> Named<'_> {
    let mut subjects = BTreeMap::new();
    let mut mentioned = Vec::new();
    for line in codemap(doc) {
        if !line.starts_with("- `") {
            continue;
        }
        let spans = spans(line);
        let Some((subject, rest)) = spans.split_first() else {
            continue;
        };
        *subjects.entry(*subject).or_insert(0) += 1;
        mentioned.extend(rest.iter().copied().filter(|span| is_file_name(span)));
    }
    Named { subjects, mentioned }
}

/// What is wrong with the codemap against the `files` (`name.rs`) and `folders` (`name/`) of `bots/`, one line each.
fn wrong(named: &Named<'_>, files: &[String], folders: &[String]) -> Vec<String> {
    let mut wrong = Vec::new();
    for name in files.iter().chain(folders) {
        match named.subjects.get(name.as_str()) {
            None => wrong.push(format!("`{name}` has no entry in the codemap")),
            Some(1) => {}
            Some(n) => wrong.push(format!("`{name}` has {n} entries in the codemap (one only)")),
        }
    }
    for subject in named.subjects.keys() {
        if !files.iter().chain(folders).any(|name| name.as_str() == *subject) {
            wrong.push(format!("the entry `{subject}` names no file or folder of bots/"));
        }
    }
    for name in &named.mentioned {
        if !files.iter().any(|file| file.as_str() == *name) {
            wrong.push(format!("an entry names `{name}`, which is not a file of bots/"));
        }
    }
    wrong
}

#[test]
fn every_bot_file_is_in_the_codemap() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/v026g/bots");
    let doc = std::fs::read_to_string(root.join("ARCHITECTURE.md")).unwrap();
    let named = named(&doc);
    assert!(!named.subjects.is_empty(), "bots/ARCHITECTURE.md: no entries under `## Codemap`");
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if entry.file_type().unwrap().is_dir() {
            folders.push(format!("{name}/"));
        } else if name.ends_with(".rs") {
            files.push(name);
        }
    }
    files.sort();
    folders.sort();
    let problems = wrong(&named, &files, &folders);
    assert!(problems.is_empty(), "bots/ARCHITECTURE.md's codemap is out of date:\n{}", problems.join("\n"));
}

#[test]
fn the_check_reads_the_codemap_only() {
    let doc = "# Title\n- `outside.rs`: not read\n## Codemap\n### Layer\n- `a.rs`: uses `b.rs` and `x/c.rs`\n\
               - `a.rs`: again\n- `gone.rs`: removed\n- `x/`: a folder\ntext `d.rs`\n## Next\n- `after.rs`: not read\n";
    let map = named(doc);
    assert_eq!(map.subjects.iter().map(|(k, n)| (*k, *n)).collect::<Vec<_>>(), vec![("a.rs", 2), ("gone.rs", 1), ("x/", 1)]);
    assert_eq!(map.mentioned, vec!["b.rs"]);
    let files = ["a.rs".to_owned(), "e.rs".to_owned()];
    let folders = ["x/".to_owned(), "y/".to_owned()];
    assert_eq!(
        wrong(&map, &files, &folders),
        vec![
            "`a.rs` has 2 entries in the codemap (one only)",
            "`e.rs` has no entry in the codemap",
            "`y/` has no entry in the codemap",
            "the entry `gone.rs` names no file or folder of bots/",
            "an entry names `b.rs`, which is not a file of bots/",
        ]
    );
}
