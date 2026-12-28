//! What a checker asks of a line that players read: how long it is, and what its numbers count.

#[cfg(test)]
mod tests;

use std::sync::LazyLock;

use mission::text::Number;
use mission::{Name, Text};

use crate::lists::{Kind, Thing};

/// What stands for a number where letters are counted: it has two digits at the most.
pub(crate) const DIGITS: &str = "00";

/// A text that has been checked before.
pub fn checked(written: &str) -> Text {
    let text = Text::read(written);
    text.unwrap_or_else(|why| panic!("a checked text '{written}': {why}"))
}

/// The forms of a text as they are shown, with two digits for every number.
pub fn forms(text: &Text) -> Vec<String> {
    text.forms(|_| DIGITS.to_owned())
}

/// How many letters the form with the most of them has.
pub fn letters(text: &Text) -> usize {
    let forms = forms(text).into_iter();
    forms.map(|form| form.chars().count()).max().unwrap_or(0)
}

/// The name of a number, and what that has to be the name of.
pub fn asks(number: &Number) -> (&'static Kind, &Name) {
    let [people, now, left] = asked();
    match number {
        Number::People(name) => (people, name),
        Number::Now(name) => (now, name),
        Number::Left(name) => (left, name),
    }
}

/// What the names in braces are the names of: of `n`, `now` and `left`.
pub fn asked() -> &'static [Kind; 3] {
    static ASKED: LazyLock<[Kind; 3]> = LazyLock::new(|| {
        [
            Kind::NameOf(vec![Thing("group")]),
            Kind::NameOf(vec![
                Thing("fact"),
                Thing("group"),
                Thing("side"),
                Thing("target"),
            ]),
            Kind::NameOf(vec![Thing("objective")]),
        ]
    });
    &ASKED
}
