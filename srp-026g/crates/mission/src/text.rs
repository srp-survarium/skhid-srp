//! The lines that players read, as an author writes them:
//! `"One more jar to find.|{left:find_jars} more jars to find.{#polite}"`.
//!
//! Forms stand with a bar between them, one for a number of one and one for more. A bar that is shown has a backslash
//! before it, two in a file. Numbers stand in braces. At the end may stand a mark, which is never shown: two lines of the
//! same words with other marks are translated each by itself.

#[cfg(test)]
mod tests;

use std::{fmt, mem};

use serde::{Deserialize, Serialize};

use crate::Name;
use crate::names::{Asks, NameKind};

/// A line for players. It is saved as it was written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Text {
    written: String,
    forms: Vec<Form>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Form {
    /// Each number behind the words that stand before it.
    numbers: Vec<(String, Number)>,
    /// The words behind the last number.
    rest: String,
}

/// A number that is filled in for the players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Number {
    /// `{n:watch}`: how many people the group has in this match.
    People(Name),
    /// `{now:jars}`: the value of a fact, the living of a group or a side, or the lives of a target, as the
    /// line is shown.
    Now(Name),
    /// `{left:find_jars}`: what a task that counts still lacks, as the line is shown.
    Left(Name),
}

/// Why a text is no line that can be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Garbled {
    /// A brace that is not closed, or something in braces that the language does not have.
    Braces,
    /// Forms, and no number to choose one by.
    FormsOfNoNumber,
    /// So many forms, where a number asks for one for one and one for more.
    NotTwoForms(usize),
    /// A line whose number can change, and the form for more says another one, too, or none.
    NotOneNumber,
}

impl Text {
    pub fn read(written: &str) -> Result<Text, Garbled> {
        let forms = split_at_bars(without_mark(written)).into_iter();
        let forms = forms.map(|form| Form::read(&form));
        let text = Text {
            written: written.to_owned(),
            forms: forms.collect::<Result<_, _>>()?,
        };
        text.fits_its_numbers()?;
        Ok(text)
    }

    /// As the author wrote it. Its translations are found by it.
    pub fn written(&self) -> &str {
        &self.written
    }

    /// Each of its forms as it is shown, with this in the place of a number.
    pub fn forms(&self, number: impl Fn(&Number) -> String) -> Vec<String> {
        self.forms.iter().map(|form| form.shown(&number)).collect()
    }

    pub fn numbers(&self) -> impl Iterator<Item = &Number> {
        let numbers = self.forms.iter().flat_map(|form| &form.numbers);
        numbers.map(|(_, number)| number)
    }

    fn fits_its_numbers(&self) -> Result<(), Garbled> {
        let has_one = self.numbers().next().is_some();
        let changes = self.numbers().any(Number::changes);
        match self.forms.as_slice() {
            [_] if !changes => Ok(()),
            _ if !has_one => Err(Garbled::FormsOfNoNumber),
            [_, _] if !changes => Ok(()),
            [one, more] => match more.numbers.as_slice() {
                [(_, number)] if one.numbers.iter().all(|(_, other)| other == number) => Ok(()),
                _ => Err(Garbled::NotOneNumber),
            },
            forms => Err(Garbled::NotTwoForms(forms.len())),
        }
    }
}

/// A line in another language, as its table writes it: one form, or for a line with a number the forms that the
/// language has, in the order of [`Language::form_of`](crate::Language::form_of).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Translated {
    written: String,
    forms: Vec<Form>,
}

impl Translated {
    /// How many forms the language asks for is the table's to check: the line itself does not say its language.
    pub fn read(written: &str) -> Result<Translated, Garbled> {
        let forms = split_at_bars(without_mark(written)).into_iter();
        let forms = forms.map(|form| Form::read(&form));
        Ok(Translated {
            written: written.to_owned(),
            forms: forms.collect::<Result<_, _>>()?,
        })
    }

    /// Each of its forms as it is shown, with this in the place of a number.
    pub fn forms(&self, number: impl Fn(&Number) -> String) -> Vec<String> {
        self.forms.iter().map(|form| form.shown(&number)).collect()
    }

    /// The numbers that each of its forms says.
    pub fn numbers(&self) -> impl Iterator<Item = impl Iterator<Item = &Number>> {
        let numbers = |form| Form::numbers(form);
        self.forms.iter().map(numbers)
    }
}

impl Form {
    fn shown(&self, number: &impl Fn(&Number) -> String) -> String {
        let numbers = self.numbers.iter();
        let filled = numbers.map(|(before, own)| format!("{before}{}", number(own)));
        filled.collect::<String>() + &self.rest
    }

    fn numbers(&self) -> impl Iterator<Item = &Number> {
        self.numbers.iter().map(|(_, number)| number)
    }

    fn read(written: &str) -> Result<Form, Garbled> {
        let mut numbers = Vec::new();
        let mut rest = written;
        while let Some((before, behind)) = rest.split_once('{') {
            let (number, after) = behind.split_once('}').ok_or(Garbled::Braces)?;
            let number = Number::read(number).ok_or(Garbled::Braces)?;
            numbers.push((before.to_owned(), number));
            rest = after;
        }
        let words = numbers.iter().map(|(before, _)| before.as_str());
        if words.chain([rest]).any(|words| words.contains('}')) {
            return Err(Garbled::Braces);
        }
        let rest = rest.to_owned();
        Ok(Form { numbers, rest })
    }
}

impl Number {
    fn read(written: &str) -> Option<Number> {
        let (what, name) = written.split_once(':')?;
        let name = Name::new(name)?;
        match what {
            "n" => Some(Number::People(name)),
            "now" => Some(Number::Now(name)),
            "left" => Some(Number::Left(name)),
            _ => None,
        }
    }

    /// Whether it can be another one each time the line is shown.
    fn changes(&self) -> bool {
        match self {
            Number::People(_) => false,
            Number::Now(_) | Number::Left(_) => true,
        }
    }
}

/// Without the mark at its end, `{#polite}`.
fn without_mark(written: &str) -> &str {
    let marked = written.strip_suffix('}');
    match marked.and_then(|marked| marked.rsplit_once("{#")) {
        Some((line, mark)) if Name::new(mark).is_some() => line,
        _ => written,
    }
}

fn split_at_bars(line: &str) -> Vec<String> {
    let mut forms = Vec::new();
    let mut form = String::new();
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '|' => forms.push(mem::take(&mut form)),
            '\\' if letters.next_if_eq(&'|').is_some() => form.push('|'),
            letter => form.push(letter),
        }
    }
    forms.push(form);
    forms
}

impl From<Text> for String {
    fn from(text: Text) -> String {
        text.written
    }
}

impl TryFrom<String> for Text {
    type Error = Garbled;

    fn try_from(written: String) -> Result<Text, Garbled> {
        Text::read(&written)
    }
}

impl From<Translated> for String {
    fn from(line: Translated) -> String {
        line.written
    }
}

impl TryFrom<String> for Translated {
    type Error = Garbled;

    fn try_from(written: String) -> Result<Translated, Garbled> {
        Translated::read(&written)
    }
}

impl Asks for Text {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Text { written: _, forms } = self;
        asks_of(forms, each);
    }
}

impl Asks for Translated {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Translated { written: _, forms } = self;
        asks_of(forms, each);
    }
}

fn asks_of(forms: &mut [Form], each: &mut dyn FnMut(NameKind, &mut Name)) {
    for (_, number) in forms.iter_mut().flat_map(|form| &mut form.numbers) {
        match number {
            Number::People(group) => each(NameKind::Group, group),
            Number::Now(counted) => each(NameKind::Counted, counted),
            Number::Left(task) => each(NameKind::Objective, task),
        }
    }
}

impl fmt::Display for Garbled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Garbled::Braces => f.write_str(
                "a brace that is not closed, or something in braces that the language does not have: it has {n:group}, {now:name}, {left:task} and, at the end of the line, a mark {#word}",
            ),
            Garbled::FormsOfNoNumber => f.write_str(
                "a bar parts the forms of a line with a number, and this line has none (a bar that is shown is written \\\\|)",
            ),
            Garbled::NotTwoForms(forms) => write!(
                f,
                "a line with a number has two English forms, for one and for more, with a bar between them: this one has {forms}"
            ),
            Garbled::NotOneNumber => f.write_str(
                "the form for more says the number that can change, once, and no other: a second one would need forms of its own",
            ),
        }
    }
}
