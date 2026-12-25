//! The words of a line as a player reads them.

#[cfg(test)]
mod tests;

use std::time::Duration;

use mission::condition::Reading;
use mission::text::Number;
use mission::{Company, Counted, Language, Name, Text, Who};

use super::Moment;

/// Hundredths of a second that a reader takes for a word.
const READING_A_WORD: usize = 35;
/// Words stay for so many seconds at the least and at the most.
const SHORTEST: usize = 2;
const LONGEST: usize = 7;

/// The line as a player of this language reads it: in his own where somebody has translated it, or else in English. Of a
/// line with a number he reads the form that his language has for it, by the first number of the English line.
pub fn filled_in(text: &Text, language: Option<Language>, moment: Moment) -> String {
    let translations = &moment.run.mission().translations;
    let own = language.and_then(|language| {
        let said = translations.get(&language)?.get(text.written())?;
        let number = text.numbers().next().map(|number| value(number, moment));
        let form = number.map_or(0, |number| language.form_of(number));
        said.forms(|number| value(number, moment).to_string())
            .into_iter()
            .nth(form)
    });
    own.unwrap_or_else(|| filled(text, moment))
}

/// The line with its numbers as they are at this moment, in the form for one or for more by the first of them.
pub(super) fn filled(text: &Text, moment: Moment) -> String {
    let is_one = text.numbers().next().map(|number| value(number, moment)) == Some(1);
    let mut forms = text.forms(|number| value(number, moment).to_string());
    match forms.len() {
        2 if is_one => forms.swap_remove(0),
        _ => forms.pop().unwrap_or_default(),
    }
}

fn value(number: &Number, moment: Moment) -> i64 {
    match number {
        Number::People(group) => people_in(group, moment),
        Number::Now(counted) => now(counted, moment),
        Number::Left(task) => left(task, moment),
    }
}

/// How many the counted task still lacks.
fn left(task: &Name, moment: Moment) -> i64 {
    let count = moment.run.mission().objectives[task].count.as_ref();
    let tally = count.unwrap_or_else(|| panic!("the task '{task}' does not count"));
    (tally.of - moment.run.count_of(tally, moment.world)).max(0)
}

fn people_in(group: &Name, moment: Moment) -> i64 {
    let group = Who::Company(Company::Group(group.clone()));
    moment.run.mission().cast.of(&group).len() as i64
}

/// The value of a fact, or how many of a group or a side live.
fn now(counted: &Name, moment: Moment) -> i64 {
    match moment.run.mission().counted(counted) {
        Some(Counted::Fact) => moment.run.state().facts[counted],
        Some(Counted::Living(company)) => moment.world.number(&Reading::Alive(company)) as i64,
        Some(Counted::Lives) => i64::from(moment.run.state().lives[counted]),
        None => {
            // A mission that names what it does not count does not load.
            log::error!("A mission's words ask for '{counted}', which it does not count: they read 0");
            0
        }
    }
}

/// How long these words take to read, with no floor and no ceiling.
pub fn time_to_read(words: &str) -> Duration {
    let centiseconds = words.split_whitespace().count() * READING_A_WORD;
    Duration::from_millis(centiseconds as u64 * 10)
}

/// How many seconds these words stay.
pub fn reading_time(words: &str) -> u64 {
    let read = (words.split_whitespace().count() * READING_A_WORD).div_ceil(100);
    read.clamp(SHORTEST, LONGEST) as u64
}
