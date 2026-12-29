//! A row of the server's: fields with `;` between them.
use std::str::{FromStr, Split};
use ui_model::{Fault, Reply};

pub(super) struct Fields<'a>(Split<'a, char>);

/// The fields of `row` after its `head`, each taken by `take` and none left.
pub(super) fn read<T>(
    row: &str,
    head: &str,
    take: impl FnOnce(&mut Fields<'_>) -> Reply<T>,
) -> Reply<T> {
    let mut fields = Fields(row.strip_prefix(head).ok_or(Fault::Argument)?.split(';'));
    let taken = take(&mut fields)?;
    match fields.0.next() {
        None => Ok(taken),
        Some(_) => Err(Fault::Argument),
    }
}

/// A number as the server writes one: digits alone.
pub(super) fn number<T: FromStr>(text: &str) -> Reply<T> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Fault::Argument);
    }
    text.parse().map_err(|_| Fault::Argument)
}

impl<'a> Fields<'a> {
    pub fn text(&mut self) -> Reply<&'a str> {
        self.0.next().ok_or(Fault::Argument)
    }

    /// A field a row may end without.
    pub fn more(&mut self) -> Option<&'a str> {
        self.0.next()
    }

    pub fn number<T: FromStr>(&mut self) -> Reply<T> {
        number(self.text()?)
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

    /// The place of a row among its like: the server counts them from 0.
    pub fn counted(&mut self, place: usize) -> Reply<()> {
        if self.number::<usize>()? == place {
            Ok(())
        } else {
            Err(Fault::Argument)
        }
    }

    /// A field of a request older servers answered, or a rule no window
    /// shows.
    pub fn skip_number(&mut self) -> Reply<()> {
        self.number::<u32>().map(drop)
    }
}
