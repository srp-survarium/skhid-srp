//! No production code of `bots/` counts on a match having two teams by arithmetic: a side's opponent is not `1 - team`, nor is
//! a thing kept for a side found by its number (`team & 1`, `[usize::from(team)]`, `things[team]`). Where every player is alone
//! there are as many sides as bots, and such a line pairs strangers as allies or reads past its two entries. Whom a place plays
//! for is a `Side`; a side's state is found by its `SideSlot`, a count's column by its `Crew`; what only a team has takes a
//! `Team`, whose `other()` and `index()` a lone side cannot ask for.
//!
//! Not read: `tactics.rs` and `tactics/` (a "side" there is a map side, one of the map's two spawn groups), test files, and
//! what stands under `#[cfg(test)]`. The names are the sign: a word whose last part is `team` or `side`. A closure that takes its
//! own argument from one (`|s| 1 - s`) is refused under any name.

use std::path::Path;

use super::layer_table::{is_ident, sources};

/// A name, a number or one other character of a source, with its line.
type Word<'a> = (&'a str, usize);

/// The length of the string literal `source` begins with (its quotes and escapes in it).
fn string_len(source: &str) -> usize {
    let mut escaped = false;
    for (at, c) in source.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return at + 1,
            _ => {}
        }
    }
    source.len()
}

/// The length of the raw string literal `source` begins with, if it does.
fn raw_string_len(source: &str) -> Option<usize> {
    let hashes = source.strip_prefix('r')?.bytes().take_while(|&b| b == b'#').count();
    let inside = source[1 + hashes..].strip_prefix('"')?;
    let close = format!("\"{}", "#".repeat(hashes));
    Some(2 + hashes + inside.find(&close).map_or(inside.len(), |at| at + close.len()))
}

/// The length of the character literal `source` begins with; a lifetime's quote alone is 1.
fn quote_len(source: &str) -> usize {
    let mut inside = source.char_indices().skip(1);
    match inside.next() {
        Some((_, '\\')) => source.char_indices().skip(3).find(|&(_, c)| c == '\'').map_or(1, |(at, _)| at + 1),
        Some(_) => inside.next().filter(|&(_, c)| c == '\'').map_or(1, |(at, _)| at + 1),
        None => 1,
    }
}

/// The words of `source`, without its comments and its string and character literals.
fn words(source: &str) -> Vec<Word<'_>> {
    let (mut out, mut line, mut rest) = (Vec::new(), 1, source);
    while let Some(c) = rest.chars().next() {
        let len = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if let Some(len) = raw_string_len(rest) {
            len
        } else if c == '"' {
            string_len(rest)
        } else if c == '\'' {
            quote_len(rest)
        } else {
            let len = if is_ident(c) { rest.find(|c| !is_ident(c)).unwrap_or(rest.len()) } else { c.len_utf8() };
            if !c.is_whitespace() {
                out.push((&rest[..len], line));
            }
            len
        };
        line += rest[..len].matches('\n').count();
        rest = &rest[len..];
    }
    out
}

/// `words` without what stands under `#[cfg(test)]`: from the attribute to the item's `;` or `,` or the end of its braces.
fn production<'a>(words: &[Word<'a>]) -> Vec<Word<'a>> {
    const GATE: [&str; 7] = ["#", "[", "cfg", "(", "test", ")", "]"];
    let (mut out, mut at) = (Vec::new(), 0);
    while at < words.len() {
        if !GATE.iter().enumerate().all(|(k, gate)| words.get(at + k).is_some_and(|(word, _)| word == gate)) {
            out.push(words[at]);
            at += 1;
            continue;
        }
        at += GATE.len();
        let mut depth = 0;
        while let Some(&(word, _)) = words.get(at) {
            match word {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                _ => {}
            }
            // The last thing of a list: the bracket that ends the list is not its own.
            if depth < 0 {
                break;
            }
            at += 1;
            if depth == 0 && matches!(word, ";" | "," | "}") {
                break;
            }
        }
    }
    out
}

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
    let lined = production(&words(source));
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
        "self.sides.side(slot)",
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
