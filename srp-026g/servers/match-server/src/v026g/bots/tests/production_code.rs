//! The words of a source's production code, for the tests that refuse a form of code in `bots/`: its names, numbers and signs in
//! order, each with its line, so that a chain written over several lines reads as one. Comments and string and character literals
//! are dropped, and what stands under `#[cfg(test)]`: a module, a function, a field, a `use`. The files of tests are left out by
//! who walks the folder (`layer_table::sources`).

use super::layer_table::is_ident;

/// A name, a number or one other character of a source, with its line.
pub(super) type Word<'a> = (&'a str, usize);

/// The words of `source`'s production code.
pub(super) fn production_words(source: &str) -> Vec<Word<'_>> {
    production(&words(source))
}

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
