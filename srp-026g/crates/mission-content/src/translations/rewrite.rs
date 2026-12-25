//! The tables of translations as they are written anew for whoever translates: a row for each line that players read, in the
//! order of the files. A row that stands is kept to the byte. An English line that was edited gets the old translation of the
//! line that has gone from beside it, marked to be looked at again.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use crate::files::{File, Layer, Sources, Texts};
use crate::kdl::Value;
use crate::lists::Kind;
use crate::read::Held;

const HEAD: &str = "english\tstate\ttext\tnote";

/// A table as it is to be written.
#[derive(Debug, PartialEq, Eq)]
pub struct Rewritten {
    pub path: String,
    pub text: String,
    /// Rows without a line any more, which the table loses with what they held.
    pub dropped: Vec<String>,
}

/// A line that players read, with what its translator should know.
struct Line<'a> {
    english: &'a str,
    note: String,
}

/// Every table of `sources`, whose files were read from `texts`, as it is to be written.
pub fn rewritten(sources: &Sources, texts: &Texts) -> Vec<Rewritten> {
    let is_shared = |file: &&File| file.layer == Layer::Shared;
    let shared = lines(sources.files().iter().filter(is_shared));
    let own = lines(sources.files().iter().filter(|file| !is_shared(file)));
    let tables = sources.files().iter().filter(|file| file.checked.block() == "text");
    tables
        .map(|file| {
            // A mission's row may also say a shared line its own way.
            let (lines, also): (_, &[Line]) = if is_shared(&file) { (&shared, &[]) } else { (&own, &shared) };
            table(&file.path, &texts[&file.path], lines, also)
        })
        .collect()
}

/// The lines in these `files`, each once, where it stands first.
fn lines<'a>(files: impl Iterator<Item = &'a File>) -> Vec<Line<'a>> {
    let mut seen = BTreeSet::new();
    let mut lines = Vec::new();
    for file in files.filter(|file| file.checked.block() != "text") {
        for held in &file.checked.values {
            let (Kind::Text { most }, Value::Text(english)) = (held.kind, &held.value) else {
                continue;
            };
            if seen.insert(english.as_str()) {
                lines.push(Line { english, note: note(file, held, *most) });
            }
        }
    }
    lines
}

/// Who speaks, to whom, what kind of line it is and how many letters its place holds.
fn note(file: &File, held: &Held, most: Option<usize>) -> String {
    let speaker = file.checked.values.iter().find(|other| other.line == held.line && *other.kind == Kind::Actor);
    let speaker = match speaker.map(|speaker| &speaker.value) {
        // In a talk the one who asked is answered.
        Some(Value::Word(who)) if file.checked.block() == "talk-file" => format!("{who} to one player; "),
        Some(Value::Word(who)) => format!("{who} to the squad; "),
        _ => String::new(),
    };
    let kind = match held.key {
        Some(key) if key != "t" => format!("{} {key}", held.word),
        _ => held.word.to_owned(),
    };
    let most = most.map_or_else(String::new, |most| format!("; at most {most} letters"));
    format!("{speaker}{kind}{most}")
}

fn english_of(row: &str) -> &str {
    row.split('\t').next().unwrap_or_default()
}

/// The table of `lines` made of the table that stands as `old`.
fn table(path: &str, old: &str, lines: &[Line], also: &[Line]) -> Rewritten {
    let rows: Vec<&str> = old.lines().skip(1).collect();
    let at: BTreeMap<&str, usize> = rows.iter().enumerate().map(|(at, row)| (english_of(row), at)).collect();
    let said: BTreeSet<&str> = lines.iter().map(|line| line.english).collect();
    let elsewhere: BTreeSet<&str> = also.iter().map(|line| line.english).filter(|english| !said.contains(english)).collect();
    let is_lost = |row: &str| !said.contains(english_of(row)) && !elsewhere.contains(english_of(row));
    let mut carried = BTreeSet::new();
    let mut text = format!("{HEAD}\n");
    let mut after = 0;
    for (number, line) in lines.iter().enumerate() {
        if let Some(&stands) = at.get(line.english) {
            text.push_str(rows[stands]);
            after = stands + 1;
        } else {
            let before = lines[number + 1..].iter().find_map(|later| at.get(later.english).copied());
            let gap = after..before.filter(|&before| before >= after).unwrap_or(rows.len());
            let gone = gap.filter(|at| !carried.contains(at) && is_lost(rows[*at]));
            let old = gone.filter_map(|at| Some((at, translation(rows[at], line.english)?))).next();
            match old {
                Some((at, old)) => {
                    carried.insert(at);
                    text.push_str(&format!("{}\tchanged\t{old}\t{}", line.english, line.note));
                }
                None => text.push_str(&format!("{}\tnew\t\t{}", line.english, line.note)),
            }
        }
        text.push('\n');
    }
    // What the mission says its own way of a shared line stands behind its own lines.
    for row in rows.iter().filter(|row| elsewhere.contains(english_of(row))) {
        text.push_str(row);
        text.push('\n');
    }
    let dropped = rows.iter().enumerate().filter(|&(at, row)| is_lost(row) && !carried.contains(&at));
    let dropped = dropped.map(|(_, row)| (*row).to_owned()).collect();
    Rewritten { path: path.to_owned(), text, dropped }
}

/// The translation that this `row` holds and that can stand for the line `english`: every number that it says is one of the
/// line's.
fn translation<'a>(row: &'a str, english: &str) -> Option<&'a str> {
    let mut cells = row.split('\t').skip(1);
    let (state, text) = (cells.next()?, cells.next()?);
    let mut numbers = text.split('{').skip(1).filter_map(|rest| rest.split_once('}'));
    let fits = numbers.all(|(number, _)| english.contains(&format!("{{{number}}}")));
    (state != "new" && !text.is_empty() && fits).then_some(text)
}
