//! The lines that players read, as an author writes them:
//! `"One more jar to find.|{left:find_jars} more jars to find.{#polite}"`.
//!
//! Forms stand with a bar between them, one for a number of one and one for more. A bar that is shown has a
//! backslash before it, two in a file. Numbers stand in braces. At the end may stand a mark, which is never shown: two lines of
//! the same words with other marks are translated each by itself.

#[cfg(test)]
mod tests;

use std::sync::LazyLock;
use std::{fmt, mem};

use mission::Name;

use crate::lists::{Kind, Thing};

/// What stands for a number where letters are counted: it has two digits at the most.
const DIGITS: &str = "00";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownText {
    forms: Vec<Form>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Form {
    /// With [`DIGITS`] for every number.
    shown: String,
    numbers: Vec<Number>,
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

impl ShownText {
    pub fn read(written: &str) -> Result<ShownText, Garbled> {
        let forms = split_at_bars(without_mark(written)).into_iter();
        let forms: Vec<Form> = forms
            .map(|form| Form::read(&form))
            .collect::<Result<_, _>>()?;
        let text = ShownText { forms };
        text.fits_its_numbers()?;
        Ok(text)
    }

    /// One that has been checked before.
    pub fn checked(written: &str) -> ShownText {
        let text = ShownText::read(written);
        text.unwrap_or_else(|why| panic!("a checked text '{written}': {why}"))
    }

    /// Its forms as they are shown, with two digits for every number.
    pub fn forms(&self) -> impl Iterator<Item = &str> {
        self.forms.iter().map(|form| form.shown.as_str())
    }

    /// The form with the most letters.
    pub fn longest(&self) -> &str {
        let longest = self.forms().max_by_key(|form| form.chars().count());
        longest.unwrap_or_default()
    }

    /// How many letters its longest form has.
    pub fn letters(&self) -> usize {
        self.longest().chars().count()
    }

    pub fn numbers(&self) -> impl Iterator<Item = &Number> {
        self.forms.iter().flat_map(|form| &form.numbers)
    }

    fn fits_its_numbers(&self) -> Result<(), Garbled> {
        let has_one = self.numbers().next().is_some();
        let changes = self.numbers().any(Number::changes);
        match self.forms.as_slice() {
            [_] if !changes => Ok(()),
            _ if !has_one => Err(Garbled::FormsOfNoNumber),
            [_, _] if !changes => Ok(()),
            [one, more] => match more.numbers.as_slice() {
                [number] if one.numbers.iter().all(|other| other == number) => Ok(()),
                _ => Err(Garbled::NotOneNumber),
            },
            forms => Err(Garbled::NotTwoForms(forms.len())),
        }
    }
}

impl Form {
    fn read(written: &str) -> Result<Form, Garbled> {
        let mut form = Form::default();
        let mut rest = written;
        while let Some((before, behind)) = rest.split_once('{') {
            let (number, after) = behind.split_once('}').ok_or(Garbled::Braces)?;
            form.numbers
                .push(Number::read(number).ok_or(Garbled::Braces)?);
            form.shown.extend([before, DIGITS]);
            rest = after;
        }
        form.shown.push_str(rest);
        if form.shown.contains('}') {
            Err(Garbled::Braces)
        } else {
            Ok(form)
        }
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

    /// Its name, and what that has to be the name of.
    pub fn asks(&self) -> (&'static Kind, &Name) {
        let [people, now, left] = asked();
        match self {
            Number::People(name) => (people, name),
            Number::Now(name) => (now, name),
            Number::Left(name) => (left, name),
        }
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
