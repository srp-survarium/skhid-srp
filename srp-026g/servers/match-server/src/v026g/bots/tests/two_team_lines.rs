//! No production code of `bots/` counts on a match having two teams by arithmetic: a side's opponent is not `1 - team`, nor is
//! a thing kept for a side found by its number (`team & 1`, `[usize::from(team)]`, `things[team]`). Where every player is alone
//! there are as many sides as bots, and such a line pairs strangers as allies or reads past its two entries. Whom a place plays
//! for is a `Side`; a side's state is found by its `SideSlot`, a count's column by its `Crew`; what only a team has takes a
//! `Team`, whose `other()` and `index()` a lone side cannot ask for.
//!
//! Not read: `tactics.rs` and `tactics/` (a "side" there is a map side, one of the map's two spawn groups), and what
//! `production_code.rs` leaves out. The names are the sign: a word whose last part is `team` or `side`. A closure that takes its
//! own argument from one (`|s| 1 - s`) is refused under any name.

use std::path::Path;

use super::layer_table::{is_ident, sources};
use super::production_code::production_words;

/// Whether `word` names a team or a side: `team`, `own_side`.
fn names_side(word: &str) -> bool {
    word.rsplit('_').next().is_some_and(|last| matches!(last, "team" | "side"))
}

/// Whether the words from `at` on are a side's name, as `team`, `bot.side` or `usize::from(team)`, and the first word after it.
fn side_at(words: &[&str], mut at: usize) -> Option<usize> {
    if words[at..].starts_with(&["usize", ":", ":", "from", "("]) {
        at += 5;
    }
    while words.get(at + 1) == Some(&".") && words.get(at + 2).is_some_and(|next| next.starts_with(|c: char| c.is_ascii_lowercase())) {
        at += 2;
    }
    words.get(at).is_some_and(|word| names_side(word)).then_some(at + 1)
}

/// Whether `1 - x` begins at `at` as the body of a closure over `x`: `|s| 1 - s`, `|&s| 1 - s`.
fn is_less_its_argument(words: &[&str], at: usize) -> bool {
    let Some(head) = words[..at].strip_suffix(&["|"]) else {
        return false;
    };
    let arguments = head.iter().rposition(|&word| word == "|").map_or(&[][..], |open| &head[open + 1..]);
    words.get(at + 1) == Some(&"-") && words.get(at + 2).is_some_and(|name| arguments.contains(name))
}

/// The lines of `source`'s production code that count on two teams, each with what it does.
fn two_team_lines(source: &str) -> Vec<(usize, &'static str)> {
    let lined = production_words(source);
    let words: Vec<&str> = lined.iter().map(|&(word, _)| word).collect();
    let is = |at: usize, want: &str| words.get(at) == Some(&want);
    let mut out = Vec::new();
    for (at, &word) in words.iter().enumerate() {
        let before = at.checked_sub(1).map_or("", |before| words[before]);
        // `x[..]`, not an array made of the side: a name or a closed bracket stands before it.
        let indexes = word == "["
            && (matches!(before, "]" | ")") || before.starts_with(is_ident))
            && !matches!(before, "in" | "return" | "mut" | "else" | "match" | "if" | "break");
        let what = if names_side(word) && (is(at + 1, "&") || is(at + 1, "^")) && is(at + 2, "1") {
            "a team's parity"
        } else if word == "1"
            && (before != "." && is(at + 1, "-") && side_at(&words, at + 2).is_some() || is_less_its_argument(&words, at))
        {
            "the other team as one less the number"
        } else if indexes && side_at(&words, at + 1).is_some_and(|next| is(next, "]") || is(next, ")") || is(next, "as")) {
            "a side's number as an index"
        } else {
            continue;
        };
        out.push((lined[at].1, what));
    }
    out
}

#[test]
fn no_production_code_counts_on_two_teams() {
    let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/v026g/bots");
    let mut files = Vec::new();
    sources(&bots, "", &mut files);
    files.retain(|file| file != "tactics.rs" && !file.starts_with("tactics/"));
    assert!(files.len() > 200, "{} files", files.len());
    let found: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(bots.join(file)).unwrap();
            two_team_lines(&source).into_iter().map(move |(line, what)| format!("{file}:{line}: {what}"))
        })
        .collect();
    assert!(found.is_empty(), "these lines count on a match of two teams (see the head of `tests/two_team_lines.rs`):\n{}", found.join("\n"));
}

#[test]
fn the_check_finds_each_form() {
    let found = |line: &str| two_team_lines(line).into_iter().map(|(_, what)| what).collect::<Vec<_>>();
    for line in ["counts[usize::from(bot.side & 1)] += 1;", "let other = !team & 1;", "let other = own_team ^ 1;"] {
        assert_eq!(found(line), ["a team's parity"], "{line}");
    }
    for line in [
        "let other = 1 - team;",
        "self.teams[1 - bot.team].tell(at);",
        "let theirs = points[1 - usize::from(team)];",
        "let theirs = map_side.map(|s| 1 - s);",
        "let theirs = ours.map(|&x: &u8| 1 - x);",
    ] {
        assert_eq!(found(line), ["the other team as one less the number"], "{line}");
    }
    for line in ["points[team]", "self.held[usize::from(me.team)]", "by[k][team as usize]", "sums(x)[side]"] {
        assert_eq!(found(line), ["a side's number as an index"], "{line}");
    }
}

#[test]
fn the_check_leaves_other_code_alone() {
    for line in [
        "self.sides.state(slot)",
        "points[team.index()]",
        "for side in [side] {}",
        "let both = [team, other];",
        "spawns[inside]",
        "x_side && 1 > 0",
        "pair.1 - side",
        "shares.map(|t| 1.0 - t)",
        "pairs.map(|w| w.1 - w.0)",
        "near || 1 - far > 0",
        "// was 1 - team",
        "log(\"1 - team, points[team]\", 'x', r#\"[\"team\"] & 1\"#);",
        "fn of<'a>(team: &'a Team) {}",
        "#[cfg(test)]\nfn f() { points[team] }",
        "struct S {\n    #[cfg(test)]\n    by: [u32; 2],\n}",
        "#[cfg(test)]\nlet other = [1 - team, 0];",
    ] {
        assert_eq!(two_team_lines(line), [], "{line}");
    }
    let after = "#[cfg(test)]\nuse a::{b, c};\n#[cfg(test)]\nmod tests {\n    fn f() { points[team] }\n}\nfn g() {\n    points[team]\n}\n";
    assert_eq!(two_team_lines(after), [(8, "a side's number as an index")]);
}
