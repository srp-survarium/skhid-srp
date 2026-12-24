//! The words of a line as a player reads them.

#[cfg(test)]
mod tests;

use mission::condition::Reading;
use mission::text::Number;
use mission::{Company, Name, Text, Who};

use super::Moment;

/// Hundredths of a second that a reader takes for a word.
const READING_A_WORD: usize = 35;
/// Words stay for so many seconds at the least and at the most.
const SHORTEST: usize = 2;
const LONGEST: usize = 7;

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
        // No task of a compiled mission counts, so none lacks anything.
        Number::Left(_) => 0,
    }
}

fn people_in(group: &Name, moment: Moment) -> i64 {
    let group = Who::Company(Company::Group(group.clone()));
    moment.run.mission().cast.of(&group).len() as i64
}

/// The value of a fact, or how many of a group or a side live.
fn now(counted: &Name, moment: Moment) -> i64 {
    if let Some(value) = moment.run.state().facts.get(counted) {
        return *value;
    }
    let company = if moment.run.mission().cast.groups.contains_key(counted) {
        Company::Group
    } else {
        Company::Side
    };
    let living = Reading::Alive(company(counted.clone()));
    moment.world.number(&living) as i64
}

/// How many seconds these words stay.
pub(super) fn reading_time(words: &str) -> u64 {
    let read = (words.split_whitespace().count() * READING_A_WORD).div_ceil(100);
    read.clamp(SHORTEST, LONGEST) as u64
}
