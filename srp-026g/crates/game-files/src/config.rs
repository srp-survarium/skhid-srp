// SPDX-License-Identifier: GPL-3.0-or-later
//! The game's binary config, read in place.
//!
//! A value is 24 bytes: data `u64`, the offset of its name `u64`, the name's CRC `u32`, type `u16`, count `u16`. A
//! number lies in the data itself. Text, vectors and tables lie elsewhere in the file and the data is their offset; a
//! table is `count` values one after another. The root is the value at 0.
//!
//! No key leaves this crate. A parser of a format takes [`Fields`], which keeps account of the keys asked for: one
//! that is in the file and that nobody asked for or named as unused is an error.

use std::borrow::Cow;

use encoding_rs::WINDOWS_1251;

use crate::Path;
use crate::fault::{Fault, ParseError, Parsed};

/// Text of a file: borrowed where it is ASCII, converted from windows-1251 where not.
pub type Text<'bytes> = Cow<'bytes, str>;

const VALUE: usize = 24;

#[derive(Clone, Debug)]
pub(crate) enum Value<'bytes> {
    Flag(bool),
    Whole(i32),
    Number(f32),
    Text(Text<'bytes>),
    Two([f32; 2]),
    Three([f32; 3]),
    Four([f32; 4]),
    /// Each entry has a name.
    Named(Table<'bytes>),
    /// Its entries' names mean nothing.
    Listed(Table<'bytes>),
}

impl<'bytes> Value<'bytes> {
    pub(crate) fn named(self) -> Result<Table<'bytes>, Fault> {
        match self {
            Self::Named(table) => Ok(table),
            other => Err(other.not("a table")),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Flag(_) => "a flag",
            Self::Whole(_) => "a whole number",
            Self::Number(_) => "a number",
            Self::Text(_) => "text",
            Self::Two(_) => "a pair",
            Self::Three(_) => "a triple",
            Self::Four(_) => "a quadruple",
            Self::Named(_) => "a table",
            Self::Listed(_) => "a list",
        }
    }

    fn not(&self, wanted: &'static str) -> Fault {
        Fault::WrongType {
            found: self.kind(),
            wanted,
        }
    }
}

/// A table of a file. Its `start + count * 24` is at most the file's length.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Table<'bytes> {
    file: &'bytes [u8],
    start: usize,
    count: usize,
}

fn slice(file: &[u8], offset: u64, length: usize) -> Result<&[u8], Fault> {
    usize::try_from(offset)
        .ok()
        .and_then(|start| file.get(start..start.checked_add(length)?))
        .ok_or(Fault::PastEnd { offset, length })
}

fn floats<const N: usize>(file: &[u8], offset: u64) -> Result<[f32; N], Fault> {
    let (words, _) = slice(file, offset, 4 * N)?.as_chunks::<4>();
    let mut out = [0.0; N];
    for (out, word) in out.iter_mut().zip(words) {
        *out = finite(f32::from_le_bytes(*word))?;
    }
    Ok(out)
}

fn finite(number: f32) -> Result<f32, Fault> {
    if number.is_finite() {
        Ok(number)
    } else {
        Err(Fault::NotFinite(number))
    }
}

/// The fields of one value's 24 bytes.
struct Raw {
    data: u64,
    name: u64,
    kind: u16,
    count: u16,
}

impl Raw {
    fn read(file: &[u8], offset: u64) -> Result<Self, Fault> {
        let raw = slice(file, offset, VALUE)?;
        let long = |at: usize| u64::from_le_bytes(std::array::from_fn(|i| raw[at + i]));
        Ok(Self {
            data: long(0),
            name: long(8),
            kind: u16::from_le_bytes([raw[20], raw[21]]),
            count: u16::from_le_bytes([raw[22], raw[23]]),
        })
    }

    fn table<'bytes>(&self, file: &'bytes [u8]) -> Result<Table<'bytes>, Fault> {
        let count = usize::from(self.count);
        let fits = usize::try_from(self.data)
            .ok()
            .filter(|&start| slice(file, start as u64, count * VALUE).is_ok());
        // An empty table's offset is of nothing, and may be past the end.
        let start = match (count, fits) {
            (0, _) => 0,
            (_, Some(start)) => start,
            (_, None) => {
                return Err(Fault::PastEnd {
                    offset: self.data,
                    length: count * VALUE,
                });
            }
        };
        Ok(Table { file, start, count })
    }

    fn value<'bytes>(&self, file: &'bytes [u8]) -> Result<Value<'bytes>, Fault> {
        // A number is the data's low half, as the game reads it.
        let low = self.data as u32;
        Ok(match self.kind {
            0 => Value::Flag(self.data != 0),
            1 => Value::Whole(low as i32),
            2 => Value::Number(finite(f32::from_bits(low))?),
            3 => Value::Named(self.table(file)?),
            4 => Value::Listed(self.table(file)?),
            5 => {
                // The count takes in the closing NUL.
                let length = usize::from(self.count).saturating_sub(1);
                Value::Text(text(slice(file, self.data, length)?))
            }
            6 => Value::Two(floats(file, self.data)?),
            7 => Value::Three(floats(file, self.data)?),
            8 => Value::Four(floats(file, self.data)?),
            other => return Err(Fault::UnknownType(other)),
        })
    }
}

pub(crate) fn text(bytes: &[u8]) -> Text<'_> {
    WINDOWS_1251.decode_without_bom_handling(bytes).0
}

impl<'bytes> Table<'bytes> {
    /// The entry's 24 bytes and its name.
    fn entry(&self, index: usize) -> Result<(Text<'bytes>, Raw), Fault> {
        let raw = Raw::read(self.file, (self.start + index * VALUE) as u64)?;
        let from = slice(self.file, raw.name, 0).and_then(|_| {
            let tail = &self.file[raw.name as usize..];
            tail.iter()
                .position(|&byte| byte == 0)
                .map(|end| &tail[..end])
                .ok_or(Fault::PastEnd {
                    offset: raw.name,
                    length: tail.len() + 1,
                })
        })?;
        Ok((text(from), raw))
    }

    /// Its entries with their names, in the file's order.
    pub(crate) fn entries(
        self,
    ) -> impl Iterator<Item = Result<(Text<'bytes>, Value<'bytes>), Fault>> {
        (0..self.count).map(move |index| {
            let (name, raw) = self.entry(index)?;
            Ok((name, raw.value(self.file)?))
        })
    }

    /// Its values in the file's order, their names not looked at.
    fn values(self) -> impl Iterator<Item = Result<Value<'bytes>, Fault>> {
        (0..self.count).map(move |index| {
            Raw::read(self.file, (self.start + index * VALUE) as u64)?.value(self.file)
        })
    }
}

/// The value a config is.
pub(crate) fn root(file: &[u8]) -> Result<Value<'_>, Fault> {
    Raw::read(file, 0)?.value(file)
}

/// Parses a config whose root is a table with names.
pub(crate) fn parse<'bytes, T>(
    path: &Path,
    file: &'bytes [u8],
    inside: impl FnOnce(&mut Fields<'bytes>) -> Parsed<T>,
) -> Result<T, ParseError> {
    match root(file) {
        Ok(Value::Named(table)) => Fields::all_of(table, inside),
        Ok(other) => Err(other.not("a table").into()),
        Err(fault) => Err(fault.into()),
    }
    .map_err(|wrong| wrong.of(path))
}

/// A table with names, and which of them were asked for.
pub(crate) struct Fields<'bytes> {
    entries: Vec<Field<'bytes>>,
    file: &'bytes [u8],
}

struct Field<'bytes> {
    name: Text<'bytes>,
    raw: Raw,
    known: bool,
}

impl<'bytes> Fields<'bytes> {
    /// `inside`'s value of `table`, if it knew every key of it.
    pub(crate) fn all_of<T>(
        table: Table<'bytes>,
        inside: impl FnOnce(&mut Self) -> Parsed<T>,
    ) -> Parsed<T> {
        let entries = (0..table.count)
            .map(|index| {
                let (name, raw) = table.entry(index)?;
                Ok(Field {
                    name,
                    raw,
                    known: false,
                })
            })
            .collect::<Result<_, Fault>>()?;
        let mut fields = Self {
            entries,
            file: table.file,
        };
        let value = inside(&mut fields)?;
        match fields.entries.iter().find(|field| !field.known) {
            Some(unknown) => Err(Fault::UnknownKey(unknown.name.to_string()).into()),
            None => Ok(value),
        }
    }

    /// Names keys that this crate knows of and has no field for.
    pub(crate) fn unused(&mut self, keys: &[&str]) {
        for field in &mut self.entries {
            field.known |= keys.contains(&field.name.as_ref());
        }
    }

    /// Takes `key` with the one value that it has in every file of the game.
    pub(crate) fn always(
        &mut self,
        key: &str,
        its: impl FnOnce(&Value<'bytes>) -> bool,
    ) -> Parsed<()> {
        self.need(key, |value| {
            if its(&value) {
                Ok(())
            } else {
                Err(Fault::NeverSeen.into())
            }
        })
    }

    /// Leaves the whole table unread: it is of a kind this crate knows by name only.
    pub(crate) fn unread(&mut self) {
        for field in &mut self.entries {
            field.known = true;
        }
    }

    /// Whether the table has `key`. It still has to be read or named as unused.
    pub(crate) fn has(&self, key: &str) -> bool {
        self.entries.iter().any(|field| field.name == key)
    }

    /// The value of `key`, read by `read`; `None` where the table has none.
    fn find<T>(
        &mut self,
        key: &str,
        read: impl FnOnce(Value<'bytes>) -> Parsed<T>,
    ) -> Parsed<Option<T>> {
        let file = self.file;
        // The first of two with one name, as the game's search finds it. The other stays unknown.
        let Some(field) = self.entries.iter_mut().find(|field| field.name == key) else {
            return Ok(None);
        };
        field.known = true;
        (field.raw.value(file).map_err(Into::into).and_then(read))
            .map(Some)
            .map_err(|wrong| wrong.under(key))
    }

    fn need<T>(&mut self, key: &str, read: impl FnOnce(Value<'bytes>) -> Parsed<T>) -> Parsed<T> {
        self.find(key, read)?
            .ok_or_else(|| crate::fault::Wrong::from(Fault::Missing).under(key))
    }

    pub(crate) fn flag(&mut self, key: &str) -> Parsed<bool> {
        self.need(key, flag)
    }

    pub(crate) fn flag_if_there(&mut self, key: &str) -> Parsed<Option<bool>> {
        self.find(key, flag)
    }

    pub(crate) fn whole(&mut self, key: &str) -> Parsed<i32> {
        self.need(key, whole)
    }

    pub(crate) fn whole_if_there(&mut self, key: &str) -> Parsed<Option<i32>> {
        self.find(key, whole)
    }

    pub(crate) fn number(&mut self, key: &str) -> Parsed<f32> {
        self.need(key, number)
    }

    /// `None` where the table does not have the key.
    pub(crate) fn number_if_there(&mut self, key: &str) -> Parsed<Option<f32>> {
        self.find(key, number)
    }

    pub(crate) fn two(&mut self, key: &str) -> Parsed<[f32; 2]> {
        self.need(key, |value| match value {
            Value::Two(two) => Ok(two),
            other => Err(other.not("a pair").into()),
        })
    }

    pub(crate) fn three(&mut self, key: &str) -> Parsed<[f32; 3]> {
        self.need(key, three)
    }

    pub(crate) fn three_if_there(&mut self, key: &str) -> Parsed<Option<[f32; 3]>> {
        self.find(key, three)
    }

    pub(crate) fn four(&mut self, key: &str) -> Parsed<[f32; 4]> {
        self.need(key, four)
    }

    pub(crate) fn four_if_there(&mut self, key: &str) -> Parsed<Option<[f32; 4]>> {
        self.find(key, four)
    }

    pub(crate) fn text(&mut self, key: &str) -> Parsed<Text<'bytes>> {
        self.need(key, texted)
    }

    pub(crate) fn text_if_there(&mut self, key: &str) -> Parsed<Option<Text<'bytes>>> {
        self.find(key, texted)
    }

    /// The table `key`, all of whose keys `inside` has to know.
    pub(crate) fn table<T>(
        &mut self,
        key: &str,
        inside: impl FnOnce(&mut Self) -> Parsed<T>,
    ) -> Parsed<T> {
        self.need(key, |value| Self::all_of(value.named()?, inside))
    }

    pub(crate) fn table_if_there<T>(
        &mut self,
        key: &str,
        inside: impl FnOnce(&mut Self) -> Parsed<T>,
    ) -> Parsed<Option<T>> {
        self.find(key, |value| Self::all_of(value.named()?, inside))
    }

    /// The table `key`, whose names are the data's own: each entry's name and value, by `inside`.
    pub(crate) fn map<T>(
        &mut self,
        key: &str,
        mut inside: impl FnMut(Text<'bytes>, Value<'bytes>) -> Parsed<T>,
    ) -> Parsed<Vec<T>> {
        self.need(key, |value| {
            value
                .named()?
                .entries()
                .map(|entry| {
                    let (name, value) = entry?;
                    inside(name.clone(), value).map_err(|wrong| wrong.under(&name))
                })
                .collect()
        })
    }

    pub(crate) fn map_if_there<T>(
        &mut self,
        key: &str,
        inside: impl FnMut(Text<'bytes>, Value<'bytes>) -> Parsed<T>,
    ) -> Parsed<Vec<T>> {
        if self.has(key) {
            self.map(key, inside)
        } else {
            Ok(Vec::new())
        }
    }

    /// The tables listed under `key`, all of whose keys `inside` has to know.
    pub(crate) fn tables<T>(
        &mut self,
        key: &str,
        mut inside: impl FnMut(&mut Self) -> Parsed<T>,
    ) -> Parsed<Vec<T>> {
        self.list(key, |value| Self::all_of(value.named()?, &mut inside))
    }

    pub(crate) fn tables_if_there<T>(
        &mut self,
        key: &str,
        inside: impl FnMut(&mut Self) -> Parsed<T>,
    ) -> Parsed<Vec<T>> {
        if self.has(key) {
            self.tables(key, inside)
        } else {
            Ok(Vec::new())
        }
    }

    pub(crate) fn texts(&mut self, key: &str) -> Parsed<Vec<Text<'bytes>>> {
        self.list(key, texted)
    }

    /// The names of the list `key`, if there is one. Some files have them as the keys of a table instead, and the game
    /// takes either (0x124CE3..0x124CFA).
    pub(crate) fn names_if_there(&mut self, key: &str) -> Parsed<Vec<Text<'bytes>>> {
        let names = self.find(key, |value| match value {
            Value::Listed(table) => each(table, texted),
            Value::Named(table) => (0..table.count)
                .map(|index| Ok(table.entry(index)?.0))
                .collect(),
            other => Err(other.not("a list").into()),
        })?;
        Ok(names.unwrap_or_default())
    }

    fn list<T>(
        &mut self,
        key: &str,
        inside: impl FnMut(Value<'bytes>) -> Parsed<T>,
    ) -> Parsed<Vec<T>> {
        self.need(key, |value| match value {
            Value::Listed(table) => each(table, inside),
            // The exporter writes an empty list as an empty table.
            Value::Named(table) if table.count == 0 => Ok(Vec::new()),
            other => Err(other.not("a list").into()),
        })
    }
}

fn each<'bytes, T>(
    table: Table<'bytes>,
    mut inside: impl FnMut(Value<'bytes>) -> Parsed<T>,
) -> Parsed<Vec<T>> {
    table
        .values()
        .enumerate()
        .map(|(index, value)| {
            (value.map_err(Into::into).and_then(&mut inside)).map_err(|wrong| wrong.at(index))
        })
        .collect()
}

/// The table a value is, all of whose keys `inside` has to know.
pub(crate) fn within<'bytes, T>(
    value: Value<'bytes>,
    inside: impl FnOnce(&mut Fields<'bytes>) -> Parsed<T>,
) -> Parsed<T> {
    Fields::all_of(value.named()?, inside)
}

fn flag(value: Value<'_>) -> Parsed<bool> {
    match value {
        Value::Flag(flag) => Ok(flag),
        other => Err(other.not("a flag").into()),
    }
}

fn whole(value: Value<'_>) -> Parsed<i32> {
    match value {
        Value::Whole(whole) => Ok(whole),
        other => Err(other.not("a whole number").into()),
    }
}

/// A number is stored as either kind, for one key in different files too. The game takes both (0x1DF77F..0x1DF78B).
fn number(value: Value<'_>) -> Parsed<f32> {
    match value {
        Value::Number(number) => Ok(number),
        Value::Whole(whole) => Ok(whole as f32),
        other => Err(other.not("a number").into()),
    }
}

fn three(value: Value<'_>) -> Parsed<[f32; 3]> {
    match value {
        Value::Three(three) => Ok(three),
        other => Err(other.not("a triple").into()),
    }
}

fn four(value: Value<'_>) -> Parsed<[f32; 4]> {
    match value {
        Value::Four(four) => Ok(four),
        other => Err(other.not("a quadruple").into()),
    }
}

fn texted(value: Value<'_>) -> Parsed<Text<'_>> {
    match value {
        Value::Text(text) => Ok(text),
        other => Err(other.not("text").into()),
    }
}

#[cfg(test)]
#[path = "../examples/check-archive/archives.rs"]
mod archives;

#[cfg(test)]
mod tests {
    use binary_config_parser::ConfigValue;

    use super::{Value, archives, parse, root};
    use crate::Fault;
    use crate::build::{I, bytes, path, table};

    #[test]
    fn a_key_that_nobody_knows_is_an_error_with_its_place() {
        let file = bytes(&table(&[(
            "inner",
            table(&[("known", I(1)), ("new", I(2))]),
        )]));
        let inner = |unused: &[&str]| {
            parse(&path(), &file, |fields| {
                fields.table("inner", |fields| {
                    fields.unused(unused);
                    fields.whole("known")
                })
            })
        };
        assert_eq!(inner(&["new"]), Ok(1));
        let error = inner(&[]).expect_err("`new` is neither read nor named");
        assert_eq!(
            (error.at.as_str(), error.fault),
            ("inner", Fault::UnknownKey("new".into()))
        );
    }

    /// `GAME=<folder with resources.db> cargo test --release -p game-files -- --ignored`
    #[test]
    #[ignore = "reads every config of a game folder"]
    fn every_config_has_the_tree_that_the_server_reads() {
        let game = std::env::var_os("GAME").expect("GAME names a game folder");
        let mut files = archives::open(game.as_ref()).expect("archives");
        let paths: Vec<_> = (files.files_under(""))
            .filter(|(path, ..)| !path.ends_with(".dds") && !path.ends_with("/converted_model"))
            .map(|(path, ..)| path.to_owned())
            .collect();
        let (mut configs, mut values) = (0, 0);
        for path in paths {
            let file = files.read(&path).expect(&path).expect(&path);
            // A file that is no config is one that the other reader refuses, or that has no table at its root.
            let theirs = match ConfigValue::parse(&file) {
                Ok(theirs @ (ConfigValue::Named(_) | ConfigValue::Indexed(_))) => theirs,
                _ => continue,
            };
            let ours = root(&file).unwrap_or_else(|fault| panic!("{path}: {fault}"));
            values += same(ours, &theirs).unwrap_or_else(|why| panic!("{path}: {why}"));
            configs += 1;
        }
        println!("{configs} configs, {values} values");
        assert!(configs > 0);
    }

    /// How many values the two have, all alike.
    fn same(ours: Value<'_>, theirs: &ConfigValue) -> Result<usize, String> {
        let alike = match (&ours, theirs) {
            (Value::Flag(a), ConfigValue::Boolean(b)) => a == b,
            (Value::Whole(a), ConfigValue::Integer(b)) => a == b,
            (Value::Number(a), ConfigValue::Float(b)) => a.to_bits() == b.to_bits(),
            (Value::Text(a), ConfigValue::String(b)) => a == b,
            (Value::Two(a), ConfigValue::Float2(b)) => a.map(f32::to_bits) == b.map(f32::to_bits),
            (Value::Three(a), ConfigValue::Float3(b)) => a.map(f32::to_bits) == b.map(f32::to_bits),
            (Value::Four(a), ConfigValue::Float4(b)) => a.map(f32::to_bits) == b.map(f32::to_bits),
            (Value::Named(a), ConfigValue::Named(b)) => {
                let ours: Vec<_> = (a.entries())
                    .map(|entry| Ok(entry.map_err(|fault| fault.to_string())?.0))
                    .collect::<Result<_, String>>()?;
                let theirs: Vec<_> = b.iter().map(|(name, _)| name.as_str()).collect();
                if ours != theirs {
                    return Err(format!("keys {ours:?}, not {theirs:?}"));
                }
                return all(a.values(), b.iter().map(|(_, value)| value));
            }
            (Value::Listed(a), ConfigValue::Indexed(b)) if a.count == b.len() => {
                return all(a.values(), b.iter());
            }
            _ => false,
        };
        if alike {
            Ok(1)
        } else {
            Err(format!("{ours:?}, not {theirs:?}"))
        }
    }

    fn all<'a>(
        ours: impl Iterator<Item = Result<Value<'a>, Fault>>,
        theirs: impl Iterator<Item = &'a ConfigValue>,
    ) -> Result<usize, String> {
        let mut values = 1;
        for (ours, theirs) in ours.zip(theirs) {
            values += same(ours.map_err(|fault| fault.to_string())?, theirs)?;
        }
        Ok(values)
    }
}
