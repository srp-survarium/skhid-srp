//! A row of the rooms' answers: one of our lines behind its head, and the
//! numbers with a meaning in it. `terms.rs` adds the rooms' own words.
use super::super::wire::Line;
use std::str::FromStr;
use ui_model::{Fault, Reply};

pub(super) struct Fields<'a>(Line<'a>);

/// The fields of `row` after its `head`, each taken by `take` and none left.
pub(super) fn read<T>(
    row: &str,
    head: &str,
    take: impl FnOnce(&mut Fields<'_>) -> Reply<T>,
) -> Reply<T> {
    let mut fields = Fields(Line::of(row.strip_prefix(head).ok_or(Fault::Argument)?));
    let taken = take(&mut fields)?;
    fields.0.end()?;
    Ok(taken)
}

impl<'a> Fields<'a> {
    pub fn text(&mut self) -> Reply<&'a str> {
        self.0.word()
    }

    /// A field a row may end without.
    pub fn more(&mut self) -> Option<&'a str> {
        self.0.more()
    }

    pub fn number<T: FromStr>(&mut self) -> Reply<T> {
        self.0.number()
    }

    pub fn flag(&mut self) -> Reply<bool> {
        match self.text()? {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(Fault::Argument),
        }
    }

    /// One of a closed set, by its number.
    pub fn one_of<T>(&mut self, of: impl FnOnce(u8) -> Option<T>) -> Reply<T> {
        of(self.number()?).ok_or(Fault::Argument)
    }

    /// A number that says what is known already: a row's place among its
    /// like, how many there are.
    pub fn known(&mut self, number: usize) -> Reply<()> {
        if self.number::<usize>()? == number {
            Ok(())
        } else {
            Err(Fault::Argument)
        }
    }

    /// A number no window shows.
    pub fn skip_number(&mut self) -> Reply<()> {
        self.number::<u32>().map(drop)
    }
}
