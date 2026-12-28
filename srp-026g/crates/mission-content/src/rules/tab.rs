//! Tab: its page stays on the dark ground behind it, and every name in it has its row.
//!
//! Letters are not counted here but measured, as the game does it: a name that needs two rows pushes down all
//! that stands below it. A length is in pixels of a screen 1080 high. The page grows with the screen, so what
//! fits on one fits on all.
//!
//! Every optional and every counted task has its row there, whatever its state: only finished tasks of the
//! mission's own are told in one row (the hud's `MissionTaskColumn`).

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::words::{TaskVerb, ThingKind};
use mission::{Name, Text};

use super::Breach;
use super::stages::{self, StageFile};
use super::tongue::Tongue;
use crate::files::{File, FileFault, Sources};
use crate::forms::StepKind;
use crate::game::GameData;
use crate::read::Given;
use crate::shown_text::{checked, forms, letters};

/// The column that all of a page stands in.
const WIDE: f64 = 392.0;
/// How far down the column a row may end on every screen: on a narrow one the corner minimap is under it.
const HIGH: f64 = 492.0;
/// Between two rows where they stand closest: the letters' own room keeps them apart.
const CLOSEST: f64 = -2.0;
/// The row of a note in the list of notes.
const NOTE_WIDE: f64 = 366.0;
/// The notes on the two pages of that list.
const NOTES: usize = 11;
/// The letters of a key's name, beside "You have".
const KEY: usize = 24;
/// The box before a task that is no present one.
const BOX_WIDE: f64 = 31.0;
/// What a field has beyond the letters in it, in width and in height.
const FIELD: f64 = 4.0;

const NAME: Letters = Letters {
    size: 28.0,
    line: 38.1,
};
const TEXT: Letters = Letters {
    size: 21.0,
    line: 28.6,
};
const ROW: Letters = Letters {
    size: 20.0,
    line: 27.2,
};

/// The panel's own words.
const OPTIONAL: &str = "optional";
const FIND_STASHES: &str = "Find the stashes";
const MORE_DONE: &str = "00 more done";

/// Something in Tab that has no room there.
#[derive(Clone, Debug, PartialEq)]
pub enum TabSlip {
    /// A key's name has so many letters.
    KeyName(usize),
    /// A note's name is so wide.
    NoteName(f64),
    /// The mission has so many notes.
    Notes(usize),
    /// A word that is wider than its column is not broken.
    WideWord(String),
    /// The page of the present task can become so high, with so many rows below its text.
    HighPage { high: f64, rows: usize },
}

/// Letters of one size.
struct Letters {
    size: f64,
    /// The height of one line of them.
    line: f64,
}

/// One of the tasks below the text of the present one.
struct Row {
    name: Text,
    /// The word at the right.
    side: Option<String>,
    /// A finished task of the mission's own, which can be told together with others.
    folds: bool,
}

/// A task that Tab lists: one with a short name.
struct Task {
    id: Name,
    order: i64,
    optional: bool,
    counted: bool,
    name: Text,
    texts: Vec<Text>,
}

pub(super) fn faults(sources: &Sources, game: &dyn GameData, tongue: &Tongue) -> Vec<FileFault> {
    let mut faults = of_things(sources, game, tongue);
    let tasks = tasks(sources, game, tongue);
    let stashes = sources.things_of(ThingKind::Stash).len();
    let parts = StageFile::all(sources);
    for stage in &parts {
        let Some(goal) = stage.line.block().at_most_once("goal") else {
            continue;
        };
        let id: Name = goal.one("id");
        // A goal without a short name has no page.
        let Some(present) = tasks.iter().find(|task| task.id == id) else {
            continue;
        };
        let earlier = stages::before(sources, &parts, stage.file);
        let shown = shown_beside(sources, &[earlier.as_slice(), &[stage.file]].concat());
        let rows = rows(&tasks, present, &shown, stashes);
        let pages = present.texts.iter();
        let highest = pages
            .map(|text| page(&present.name, text, &rows, game))
            .reduce(|one, other| Ok(one?.max(other?)));
        let slip = match highest {
            Some(Ok(high)) if high > HIGH => TabSlip::HighPage {
                high,
                rows: rows.len(),
            },
            Some(Err(word)) => TabSlip::WideWord(word),
            Some(Ok(_)) | None => continue,
        };
        let breach = tongue.breach(Breach::Tab(slip));
        faults.push(stage.file.fault(goal.node.line, breach));
    }
    faults
}

/// The keys and the notes, each in a row of its own.
fn of_things(sources: &Sources, game: &dyn GameData, tongue: &Tongue) -> Vec<FileFault> {
    let title = |thing: Given| thing.at_most_one("title").map(|title| tongue.say(title));
    let drawn = |thing: Given| {
        thing
            .at_most_one("title")
            .map(|title| tongue.widest(title, game))
    };
    let mut slips = Vec::new();
    for (file, key) in sources.things_of(ThingKind::Key) {
        let letters = title(key).map_or(0, |title| letters(&title));
        if letters > KEY {
            slips.push((file, key, TabSlip::KeyName(letters)));
        }
    }
    let notes = sources.things_of(ThingKind::Document);
    for (file, note) in &notes {
        let wide = drawn(*note).map_or(0.0, |title| ROW.widest(&title, game) + FIELD);
        if wide > NOTE_WIDE {
            slips.push((*file, *note, TabSlip::NoteName(wide)));
        }
    }
    if let Some((file, first_too_many)) = notes.get(NOTES) {
        slips.push((*file, *first_too_many, TabSlip::Notes(notes.len())));
    }
    let faults = slips.into_iter().map(|(file, thing, slip)| {
        let breach = tongue.breach(Breach::Tab(slip));
        file.fault(thing.node.line, breach)
    });
    faults.collect()
}

/// The tasks that a step shows beside one of these stages: what an earlier one has shown can still be open.
fn shown_beside(sources: &Sources, stages: &[&File]) -> BTreeSet<Name> {
    let beside = sources.own_files().filter(|file| {
        let is_beside = |stage: &&File| file.layer.lasts_beside(&stage.layer);
        stages.iter().any(is_beside)
    });
    let lines = beside.flat_map(|file| file.checked.lines().deep());
    let shows = lines.filter(|line| {
        line.step() == Some(StepKind::Objective) && line.one::<TaskVerb>("verb") == TaskVerb::Show
    });
    shows.map(|line| line.one("id")).collect()
}

/// The tasks with a short name.
fn tasks(sources: &Sources, game: &dyn GameData, tongue: &Tongue) -> Vec<Task> {
    let files = sources
        .own_files()
        .filter(|file| file.checked.block() == "objectives");
    let lines = files.flat_map(|file| file.checked.lines().all("objective"));
    let tasks = lines.filter_map(|line| {
        let shown = |line: Given| tongue.widest(line.one("t"), game);
        Some(Task {
            id: line.one("id"),
            order: line.one("order"),
            optional: line.flag("optional"),
            counted: line.has("count"),
            name: shown(line.block().at_most_once("short")?),
            texts: line.block().all("text").map(shown).collect(),
        })
    });
    tasks.collect()
}

/// The most rows that can stand below the `present` task, in the order that Tab has: those before it are done,
/// every optional one and the stashes are open, and so is a later one that is `shown` beside its stage.
fn rows(tasks: &[Task], present: &Task, shown: &BTreeSet<Name>, stashes: usize) -> Vec<Row> {
    let others = tasks.iter().filter(|task| {
        let is_listed = task.optional || task.order < present.order || shown.contains(&task.id);
        task.id != present.id && is_listed
    });
    let mut others: Vec<&Task> = others.collect();
    others.sort_by_key(|task| task.order);
    let others = others.into_iter().map(|task| Row {
        name: task.name.clone(),
        side: task.optional.then(|| OPTIONAL.to_owned()),
        folds: !task.optional && !task.counted && task.order < present.order,
    });
    let find_stashes = (stashes > 0).then(|| Row {
        name: checked(FIND_STASHES),
        side: Some(format!("0 / {stashes}")),
        folds: false,
    });
    others.chain(find_stashes).collect()
}

/// The height of a page with its rows as close as they stand. An error is a word that is wider than its column.
fn page(name: &Text, text: &Text, rows: &[Row], game: &dyn GameData) -> Result<f64, String> {
    // Between the parts, and around the line above the rows.
    let head = NAME.high(name, WIDE, game)? + 1.0 + TEXT.high(text, WIDE, game)? + 10.0 + 9.0;
    let mut standing = Vec::new();
    let mut finished = Vec::new();
    for row in rows {
        let high = row.high(game)?;
        if row.folds {
            finished.push(high);
        } else {
            standing.push(high);
        }
    }
    if !finished.is_empty() {
        let all_in_one = Row {
            name: checked(MORE_DONE),
            side: None,
            folds: true,
        };
        let one = all_in_one.high(game)?;
        // A single short one is not higher by its own name.
        let apart = finished.iter().sum::<f64>() + CLOSEST * (finished.len() - 1) as f64;
        if one < apart {
            standing.push(one);
        } else {
            standing.extend(finished);
        }
    }
    let gaps = standing.len().saturating_sub(1) as f64;
    Ok(head + standing.iter().sum::<f64>() + CLOSEST * gaps)
}

impl Row {
    fn high(&self, game: &dyn GameData) -> Result<f64, String> {
        let side = self.side.as_deref();
        let side = side.map_or(0.0, |side| ROW.width(side, game) + FIELD + 10.0);
        ROW.high(&self.name, WIDE - BOX_WIDE - side, game)
    }
}

impl Letters {
    /// The width of the broadest form of a text, each in one line.
    fn widest(&self, text: &Text, game: &dyn GameData) -> f64 {
        let widths = forms(text).into_iter();
        let widths = widths.map(|form| self.width(&form, game));
        widths.fold(0.0, f64::max)
    }

    /// The width of a form in one line. A letter that the font lacks is told by itself.
    fn width(&self, text: &str, game: &dyn GameData) -> f64 {
        let widths = text.chars().filter_map(|letter| game.width(letter));
        f64::from(widths.sum::<u32>()) * self.size / 2048.0
    }

    /// The height of the highest form of a text in a column so `wide`.
    fn high(&self, text: &Text, wide: f64, game: &dyn GameData) -> Result<f64, String> {
        forms(text).iter().try_fold(0.0, |highest: f64, form| {
            Ok(highest.max(self.high_of(form, wide, game)?))
        })
    }

    /// The height of one form, broken at its spaces.
    fn high_of(&self, form: &str, wide: f64, game: &dyn GameData) -> Result<f64, String> {
        let room = wide - FIELD;
        let space = self.width(" ", game);
        let mut lines = 1.0;
        let mut filled = 0.0;
        for word in form.split(' ') {
            let own = self.width(word, game);
            if own > room {
                return Err(word.to_owned());
            }
            let with_it = if filled > 0.0 {
                filled + space + own
            } else {
                own
            };
            if with_it > room {
                lines += 1.0;
                filled = own;
            } else {
                filled = with_it;
            }
        }
        // From the second on each line stands closer by one, and a single line is lower by one, too: so the
        // game's own movie draws them.
        Ok(lines * self.line - f64::max(1.0, lines - 1.0) + FIELD)
    }
}

impl fmt::Display for TabSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TabSlip::KeyName(letters) => write!(
                f,
                "{letters} letters, and the screen holds {KEY} in the name of a key"
            ),
            TabSlip::NoteName(wide) => write!(
                f,
                "the name of this note is {wide:.0} wide, and its row in Tab holds {NOTE_WIDE}"
            ),
            TabSlip::Notes(notes) => write!(
                f,
                "the mission has {notes} notes, and Tab holds {NOTES} on its two pages"
            ),
            TabSlip::WideWord(word) => {
                write!(f, "the word '{word}' is wider than its column in Tab")
            }
            TabSlip::HighPage { high, rows } => write!(
                f,
                "Tab's page of this task becomes {high:.0} high, and it holds {HIGH}: shorten a name or a text of the task or of the {rows} below it, or have fewer optional and counted tasks, which all keep their rows"
            ),
        }
    }
}
