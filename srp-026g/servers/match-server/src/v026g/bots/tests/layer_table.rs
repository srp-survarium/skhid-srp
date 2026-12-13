//! The layers of `bots/ARCHITECTURE.md` hold: no bot file names a module of a higher layer than its own, save the
//! back-edges known when this test came in ([`KNOWN`]), a list that only shrinks. A new upward name fails here with
//! the two modules; a known one that is gone fails too, so that its line goes.
//!
//! A module's layer is the number of the codemap heading its entry stands under (the `### ` headings after
//! `## Codemap`, from the low layers up: `name.rs` and `name/` are the module `name`, `mod.rs` the root). `tuning/` is
//! read by every layer, and the last heading's files (the logs, counters and test tools) sit beside the layers: names
//! of or by them are not checked.
//!
//! A file names a module of `bots/` by a `use` of it or of one of its items, or by a path from `bots/`: `super::`
//! as many times as the file and its inline modules are deep, or `crate::v026g::bots::`. An item that `mod.rs` imports
//! one a line (`use drive::drive_tick;`) is its module's; an item `mod.rs` defines is the root's. Test code inside a
//! production file counts too (the codemap's debts include `path.rs`'s `#[cfg(test)] impl Gap`); test files
//! (`tests/`, `tests.rs`, `*_tests.rs`) are not read.
//!
//! The parse is simple on purpose, as in `sorted.rs`: line by line, a comment and the insides of a string literal
//! are dropped, and an inline `mod name {` opens a level until its `}` at the same indent.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The back-edges when this test came in: (module, the higher module it names). Fix one by moving the item it names
/// down a layer (or the file up), then drop its line here.
const KNOWN: &[(&str, &str)] = &[
    ("anomalies", "artefact_know"),
    ("arc", "view"),
    ("body", "press_plan"),
    ("carrier_ahead", "search"),
    ("crossing", "features"),
    ("crossing", "mod"),
    ("crossing", "plays"),
    ("crossing", "stuck"),
    ("dead_links", "mod"),
    ("dead_links", "stuck"),
    ("facts", "breach"),
    ("facts", "concede"),
    ("facts", "know"),
    ("facts", "mod"),
    ("facts", "plays"),
    ("facts", "signals"),
    ("facts", "threat"),
    ("fairness", "plays"),
    ("foliage", "know"),
    ("grenade_threat", "features"),
    ("guns", "features"),
    ("jump_arc", "body"),
    ("know", "aimpoint"),
    ("know", "breach"),
    ("know", "plays"),
    ("know", "push"),
    ("know", "reflex"),
    ("know", "tdm_strike"),
    ("lane_ahead", "threat"),
    ("lane_draw", "features"),
    ("lane_draw", "mod"),
    ("lane_draw", "pincer"),
    ("lane_draw", "plays"),
    ("layers", "tactics"),
    ("live_grenades", "grenade_threat"),
    ("live_grenades", "mod"),
    ("live_grenades", "stock"),
    ("maps", "dead_links"),
    ("maps", "tactics"),
    ("objective", "know"),
    ("objective", "plays"),
    ("objective", "signals"),
    ("pace", "plays"),
    ("path", "plays"),
    ("plays", "drive"),
    ("plays", "features"),
    ("plays", "mod"),
    ("plays", "search"),
    ("plays", "signals"),
    ("plays", "team"),
    ("pockets", "live_grenades"),
    ("protection", "view"),
    ("reflex", "plays"),
    ("reflex", "signals"),
    ("route_filter", "stuck"),
    ("route_filter", "threat"),
    // Brought in by main's #3790 with merge-8: `route_filter` holds `trap_know::TrapLinks`, the links a
    // team's trap discs shut. The one line added since this test came in; S10c step 4 moves what it names
    // down to the ground layer and drops it.
    ("route_filter", "trap_know"),
    ("routes", "tactics"),
    ("sense", "aimpoint"),
    ("smoke", "aimpoint"),
    ("smoke", "know"),
    ("smoke", "sense"),
    ("stock", "features"),
    ("stuck", "drive"),
    ("switch_take", "plays"),
    ("tactics", "plays"),
    ("tactics", "team"),
    ("tactics", "threat"),
    ("tdm_strike", "team"),
    ("threat", "breach"),
    ("threat", "features"),
    ("threat", "team"),
    ("trap_know", "plays"),
    ("trap_know", "trap_react"),
    ("trap_know", "traps"),
    ("trap_react", "commander"),
    ("trap_react", "features"),
    ("trap_react", "mod"),
    ("trap_react", "signals"),
    ("trap_react", "think"),
    ("traps", "commander"),
    ("traps", "drive"),
    ("traps", "features"),
    ("traps", "mod"),
    ("traps", "plays"),
    ("traps", "search"),
    ("traps", "signals"),
    ("traps", "think"),
    ("unreachable", "drive"),
    ("unreachable", "mod"),
    ("unreachable", "plays"),
    ("unreachable", "search"),
    ("view", "signals"),
    ("zone_cost", "anomalies"),
    ("zone_cost", "hazards"),
];

/// Each codemap subject's layer (1 = the lowest heading).
fn layers(doc: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let mut layer = 0;
    let codemap = doc.lines().skip_while(|line| line.trim_end() != "## Codemap").skip(1);
    for line in codemap.take_while(|line| !line.starts_with("## ")) {
        if line.starts_with("### ") {
            layer += 1;
        } else if let Some(rest) = line.strip_prefix("- `") {
            let subject = rest.split('`').next().unwrap_or("");
            let name = subject.strip_suffix(".rs").or_else(|| subject.strip_suffix('/')).unwrap_or(subject);
            out.insert(name.to_owned(), layer);
        }
    }
    out
}

/// The line without its comment and the insides of its string literals.
fn code_of(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        if line[i..].starts_with("//") {
            break;
        }
        if bytes[i] == b'"' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'"' {
                j += if bytes[j] == b'\\' { 2 } else { 1 };
            }
            out.push_str("\"\"");
            i = j + 1;
            continue;
        }
        let c = line[i..].chars().next().unwrap_or(' ');
        out.push(c);
        i += c.len_utf8();
    }
    out
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The identifier at the start of `s`.
fn ident(s: &str) -> &str {
    &s[..s.find(|c: char| !is_ident(c)).unwrap_or(s.len())]
}

/// `line` without a leading `pub`, `pub(crate)`, `pub(super)` or `pub(self)` and the space after it.
fn unvisible(line: &str) -> &str {
    ["pub(crate) ", "pub(super) ", "pub(self) ", "pub "].iter().find_map(|v| line.strip_prefix(v)).unwrap_or(line)
}

/// The indent of an inline `mod name {` line.
fn inline_mod(raw: &str) -> Option<usize> {
    let t = raw.trim_end();
    let indent = t.len() - t.trim_start().len();
    let name = unvisible(t.trim_start()).strip_prefix("mod ")?.strip_suffix(" {")?;
    (!name.is_empty() && name.chars().all(is_ident)).then_some(indent)
}

/// The top names of a `use` tree's rest: `{a, b::C, d as e}` gives a, b and d.
fn tree_names(rest: &str) -> Vec<String> {
    let rest = rest.trim();
    let parts: Vec<String> = match rest.strip_prefix('{') {
        None => vec![rest.to_owned()],
        Some(inner) => {
            let inner = &inner[..inner.rfind('}').unwrap_or(inner.len())];
            let (mut parts, mut cur, mut depth) = (Vec::new(), String::new(), 0);
            for c in inner.chars() {
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if c == ',' && depth == 0 {
                    parts.push(std::mem::take(&mut cur));
                } else {
                    cur.push(c);
                }
            }
            parts.push(cur);
            parts
        }
    };
    let first = |p: &str| p.split("::").next().unwrap_or("").split(" as ").next().unwrap_or("").trim().to_owned();
    parts.iter().map(|p| first(p.trim())).filter(|n| !n.is_empty()).collect()
}

/// The names at the level of `bots/` that a file's code names; `depth` is how many folders the file is below `bots/`
/// (a `mod.rs` counts as its folder).
fn bots_names(source: &str, depth: usize) -> BTreeSet<String> {
    const CRATE: &str = "crate::v026g::bots::";
    let mut names = BTreeSet::new();
    let mut open: Vec<usize> = Vec::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let raw = lines[i];
        let closes = |ind: usize| {
            raw.trim_end().strip_suffix('}').is_some_and(|s| s.len() == ind && s.bytes().all(|b| b == b' '))
        };
        while open.last().is_some_and(|&ind| closes(ind)) {
            open.pop();
        }
        if let Some(ind) = inline_mod(raw) {
            open.push(ind);
            i += 1;
            continue;
        }
        let code = code_of(raw);
        let supers = depth + open.len() + 1;
        if let Some(first) = unvisible(code.trim_start()).strip_prefix("use ") {
            let mut stmt = first.to_owned();
            while !stmt.trim_end().ends_with(';') && i + 1 < lines.len() {
                i += 1;
                stmt.push(' ');
                stmt.push_str(code_of(lines[i]).trim());
            }
            let stmt = stmt.split_whitespace().collect::<Vec<_>>().join(" ");
            let prefix = "super::".repeat(supers);
            if let Some(rest) = stmt.strip_prefix(prefix.as_str()).or_else(|| stmt.strip_prefix(CRATE)) {
                names.extend(tree_names(rest.trim_end_matches(';')));
            }
            i += 1;
            continue;
        }
        let mut at = 0;
        while let Some(found) = code[at..].find("super::") {
            let start = at + found;
            let before = code[..start].chars().next_back();
            let mut end = start;
            let mut k = 0;
            while code[end..].starts_with("super::") {
                end += "super::".len();
                k += 1;
            }
            if !before.is_some_and(|c| is_ident(c) || c == ':') && k == supers && !ident(&code[end..]).is_empty() {
                names.insert(ident(&code[end..]).to_owned());
            }
            at = end;
        }
        let mut at = 0;
        while let Some(found) = code[at..].find(CRATE) {
            let end = at + found + CRATE.len();
            if !ident(&code[end..]).is_empty() {
                names.insert(ident(&code[end..]).to_owned());
            }
            at = end;
        }
        i += 1;
    }
    names
}

/// The module each item of the root belongs to: `use m::..::Name;` lines of `mod.rs` for the modules of `layers`,
/// and the root's own items.
fn root_items(mod_rs: &str, layers: &BTreeMap<String, usize>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in mod_rs.lines() {
        let line = unvisible(line.trim_end());
        if let Some(path) = line.strip_prefix("use ").and_then(|rest| rest.strip_suffix(';'))
            && let Some((module, rest)) = path.split_once("::")
            && layers.contains_key(module)
            && !rest.contains('{')
        {
            let last = rest.rsplit("::").next().unwrap_or(rest);
            let name = last.rsplit(" as ").next().unwrap_or(last).trim();
            out.insert(name.to_owned(), module.to_owned());
        }
    }
    for line in mod_rs.lines() {
        let line = unvisible(line.trim_end());
        for kind in ["struct ", "enum ", "fn ", "const ", "static ", "type ", "trait ", "union "] {
            if let Some(rest) = line.strip_prefix(kind) {
                let name = ident(rest);
                if !name.is_empty() {
                    out.entry(name.to_owned()).or_insert_with(|| "mod".to_owned());
                }
            }
        }
    }
    out
}

/// The production `.rs` files under `dir` (not `tests/`, `tests.rs` or `*_tests.rs`), as paths from `bots/`.
fn sources(bots: &Path, rel: &str, out: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(bots.join(rel)).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let sub = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        if path.is_dir() {
            if sub != "tests" {
                sources(bots, &sub, out);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
            out.push(sub);
        }
    }
}

/// The upward names of `bots/` as (module, the higher module it names).
fn upward(bots: &Path) -> BTreeSet<(String, String)> {
    let layers = layers(&std::fs::read_to_string(bots.join("ARCHITECTURE.md")).unwrap());
    let beside = layers.values().copied().max().unwrap_or(0);
    let root = root_items(&std::fs::read_to_string(bots.join("mod.rs")).unwrap(), &layers);
    let mut files = Vec::new();
    sources(bots, "", &mut files);
    let mut out = BTreeSet::new();
    for rel in files {
        let first = rel.split('/').next().unwrap();
        let module = first.strip_suffix(".rs").unwrap_or(first);
        let Some(&from) = layers.get(module) else { continue };
        let depth = rel.matches('/').count() - usize::from(rel.ends_with("/mod.rs"));
        for name in bots_names(&std::fs::read_to_string(bots.join(&rel)).unwrap(), depth) {
            let target = if layers.contains_key(&name) { Some(name.clone()) } else { root.get(&name).cloned() };
            let Some(target) = target else { continue };
            let to = layers[&target];
            if target != module && target != "tuning" && from != beside && to != beside && to > from {
                out.insert((module.to_owned(), target));
            }
        }
    }
    out
}

#[test]
fn no_bot_file_names_a_higher_layer_than_the_known_back_edges() {
    let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/v026g/bots");
    let found = upward(&bots);
    let known: BTreeSet<(String, String)> = KNOWN.iter().map(|&(a, b)| (a.to_owned(), b.to_owned())).collect();
    let new: Vec<_> = found.difference(&known).collect();
    let gone: Vec<_> = known.difference(&found).collect();
    assert!(new.is_empty(), "new names of a higher layer (move the item down, or the file up): {new:?}");
    assert!(gone.is_empty(), "known back-edges that are gone: drop them from KNOWN: {gone:?}");
}

#[test]
fn the_parse_sees_uses_paths_and_inline_modules_and_no_comment_or_string() {
    let source = "use super::{reflex, view::Clock};\nuse super::tuning::Tuning;\n/// `super::doc_only`\n\
                  fn a() { super::plays::go(\"super::in_string\"); } // super::comment\n\
                  pub(crate) mod counts {\n    fn b() { super::super::team::x(); super::local(); }\n}\n\
                  fn c() { crate::v026g::bots::drive::tick(); }\n";
    let got: Vec<String> = bots_names(source, 0).into_iter().collect();
    assert_eq!(got, ["drive", "plays", "reflex", "team", "tuning", "view"]);
    // One folder down, `super::super::` is `bots/`.
    let got: Vec<String> =
        bots_names("use super::super::{Bot, think};\nfn d() { super::sibling(); }\n", 1).into_iter().collect();
    assert_eq!(got, ["Bot", "think"]);
}

#[test]
fn the_layers_are_the_codemap_headings() {
    let doc = "# x\n## Codemap\n### Low\n- `a.rs`: a.\n- `b/`: b.\n### High\n- `mod.rs`: root.\n## Layers\n- `c.rs`\n";
    let got = layers(doc);
    assert_eq!(got.get("a"), Some(&1));
    assert_eq!(got.get("b"), Some(&1));
    assert_eq!(got.get("mod"), Some(&2));
    assert_eq!(got.get("c"), None);
}
