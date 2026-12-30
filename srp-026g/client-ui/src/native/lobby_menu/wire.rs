//! Reading the game's values. The parts' parsers take a call apart with
//! these, and nothing past a parser holds a `Value`.
//!
//! A member of a row is asked for by the name and the type the sender
//! writes: what it always writes is required, what it writes only
//! sometimes is an `Option`. Members nobody reads are not looked at, so a
//! patch may add one.
use crate::Value;
use std::collections::BTreeMap;
use std::num::{NonZeroU16, NonZeroU32};
use ui_model::{Fault, Reply};

/// A finite number. The game's floats arrive so.
pub(crate) fn number(value: &Value) -> Reply<f64> {
    match value {
        Value::Number(n) if n.is_finite() => Ok(*n),
        _ => Err(Fault::Argument),
    }
}

pub(crate) fn int(value: &Value) -> Reply<i32> {
    let n = number(value)?;
    let whole = n as i32;
    if f64::from(whole) == n {
        Ok(whole)
    } else {
        Err(Fault::Argument)
    }
}

pub(crate) fn uint(value: &Value) -> Reply<u32> {
    let n = number(value)?;
    let whole = n as u32;
    if f64::from(whole) == n {
        Ok(whole)
    } else {
        Err(Fault::Argument)
    }
}

/// A uint of a narrower type: a slot, a level, a percentage.
pub(crate) fn narrow<T: TryFrom<u32>>(value: &Value) -> Reply<T> {
    uint(value)?.try_into().map_err(|_| Fault::Argument)
}

/// The game writes 0 for none.
pub(crate) fn nonzero(value: &Value) -> Reply<Option<NonZeroU32>> {
    uint(value).map(NonZeroU32::new)
}

pub(crate) fn nonzero_word(value: &Value) -> Reply<Option<NonZeroU16>> {
    narrow(value).map(NonZeroU16::new)
}

pub(crate) fn flag(value: &Value) -> Reply<bool> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(Fault::Argument),
    }
}

/// A flag our patches send as a uint.
pub(crate) fn bit(value: &Value) -> Reply<bool> {
    match uint(value)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Fault::Argument),
    }
}

pub(crate) fn text(value: &Value) -> Reply<String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        _ => Err(Fault::Argument),
    }
}

/// A number the game passes on as its config's text: `0.05`.
pub(crate) fn decimal(value: &Value) -> Reply<f64> {
    let number: f64 = text(value)?.parse().map_err(|_| Fault::Argument)?;
    number.is_finite().then_some(number).ok_or(Fault::Argument)
}

/// The game writes an empty text for none.
pub(crate) fn some_text(value: &Value) -> Reply<Option<String>> {
    Ok(Some(text(value)?).filter(|text| !text.is_empty()))
}

pub(crate) fn list<T>(value: &Value, item: impl FnMut(&Value) -> Reply<T>) -> Reply<Vec<T>> {
    match value {
        Value::List(items) => items.iter().map(item).collect(),
        _ => Err(Fault::Argument),
    }
}

/// A list of rows, each an object.
pub(crate) fn rows<T>(
    value: &Value,
    mut row: impl FnMut(&Fields<'_>) -> Reply<T>,
) -> Reply<Vec<T>> {
    list(value, |item| row(&Fields::of(item)?))
}

/// The one argument of a call.
pub(crate) fn one(args: &[Value]) -> Reply<&Value> {
    match args {
        [value] => Ok(value),
        _ => Err(Fault::Argument),
    }
}

/// A call without arguments.
pub(crate) fn none<T>(args: &[Value], message: T) -> Reply<T> {
    if args.is_empty() {
        Ok(message)
    } else {
        Err(Fault::Argument)
    }
}

/// The type of an argument nobody reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Uint,
    Flag,
    Text,
    List,
}

impl Kind {
    pub fn are(kinds: &[Self], args: &[Value]) -> bool {
        let is = |(kind, value): (&Self, &Value)| match kind {
            Self::Uint => uint(value).is_ok(),
            Self::Flag => matches!(value, Value::Bool(_)),
            Self::Text => matches!(value, Value::String(_)),
            Self::List => matches!(value, Value::List(_)),
        };
        kinds.len() == args.len() && kinds.iter().zip(args).all(is)
    }
}

/// The members of one of the game's objects.
#[derive(Clone, Copy)]
pub(crate) struct Fields<'a>(&'a BTreeMap<String, Value>);

impl<'a> Fields<'a> {
    pub fn of(value: &'a Value) -> Reply<Self> {
        match value {
            Value::Object(fields) => Ok(Self(fields)),
            _ => Err(Fault::Argument),
        }
    }

    /// A member the sender writes only sometimes.
    pub fn optional<T>(
        &self,
        name: &str,
        read: impl FnOnce(&'a Value) -> Reply<T>,
    ) -> Reply<Option<T>> {
        self.0.get(name).map(read).transpose()
    }

    pub fn read<T>(&self, name: &str, read: impl FnOnce(&'a Value) -> Reply<T>) -> Reply<T> {
        read(self.0.get(name).ok_or(Fault::Argument)?)
    }

    pub fn uint(&self, name: &str) -> Reply<u32> {
        self.read(name, uint)
    }

    pub fn number(&self, name: &str) -> Reply<f64> {
        self.read(name, number)
    }

    pub fn flag(&self, name: &str) -> Reply<bool> {
        self.read(name, flag)
    }

    pub fn text(&self, name: &str) -> Reply<String> {
        self.read(name, text)
    }

    pub fn rows<T>(&self, name: &str, row: impl FnMut(&Fields<'_>) -> Reply<T>) -> Reply<Vec<T>> {
        self.read(name, |value| rows(value, row))
    }
}

/// A number as our server writes one: digits alone.
pub(crate) fn digits<T: std::str::FromStr>(text: &str) -> Reply<T> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Fault::Argument);
    }
    text.parse().map_err(|_| Fault::Argument)
}

/// The fields of one of our lines, split at `;`.
pub(crate) struct Line<'a>(std::str::Split<'a, char>);

impl<'a> Line<'a> {
    pub fn of(text: &'a str) -> Self {
        Self(text.split(';'))
    }

    /// The line past the version it must start with.
    pub fn after(text: &'a str, version: &str) -> Reply<Self> {
        let mut line = Self::of(text);
        if line.word()? == version {
            Ok(line)
        } else {
            Err(Fault::Argument)
        }
    }

    pub fn word(&mut self) -> Reply<&'a str> {
        self.0.next().ok_or(Fault::Argument)
    }

    /// A field that may be left out at the end.
    pub fn more(&mut self) -> Option<&'a str> {
        self.0.next()
    }

    pub fn number<T: std::str::FromStr>(&mut self) -> Reply<T> {
        digits(self.word()?)
    }

    /// No field is left. Our server and movie are of one release, so a
    /// longer line is not a newer one but a wrong one.
    pub fn end(mut self) -> Reply<()> {
        match self.0.next() {
            None => Ok(()),
            Some(_) => Err(Fault::Argument),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A row as the game builds it, from its members.
    pub(crate) fn object<const N: usize>(members: [(&str, Value); N]) -> Value {
        Value::Object(members.map(|(name, value)| (name.to_owned(), value)).into())
    }

    /// The same row with one member changed, or taken out with `None`.
    pub(crate) fn with(row: &Value, name: &str, value: Option<Value>) -> Value {
        let Value::Object(fields) = row else {
            panic!("no row")
        };
        let mut fields = fields.clone();
        match value {
            Some(value) => fields.insert(name.to_owned(), value),
            None => fields.remove(name),
        };
        Value::Object(fields)
    }

    /// Every member of `row` is needed: without any one the call is refused.
    pub(crate) fn needs_every_member<T>(row: &Value, parse: impl Fn(&Value) -> Reply<T>) {
        let Value::Object(fields) = row else {
            panic!("no row")
        };
        assert!(parse(row).is_ok(), "the whole row");
        for name in fields.keys() {
            assert_eq!(
                parse(&with(row, name, None)).err(),
                Some(Fault::Argument),
                "without {name}"
            );
        }
    }

    #[test]
    fn a_number_is_taken_only_as_the_type_the_sender_writes() {
        let n = |n: f64| Value::Number(n);
        assert_eq!(uint(&n(4_294_967_295.)), Ok(u32::MAX));
        assert_eq!(int(&n(-2_147_483_648.)), Ok(i32::MIN));
        for bad in [-1., 0.5, 4_294_967_296., f64::NAN, f64::INFINITY] {
            assert_eq!(uint(&n(bad)), Err(Fault::Argument), "{bad}");
        }
        for bad in [0.5, 2_147_483_648., f64::NAN] {
            assert_eq!(int(&n(bad)), Err(Fault::Argument), "{bad}");
        }
        assert_eq!(number(&n(f64::NAN)), Err(Fault::Argument));
        assert_eq!(uint(&"1".into()), Err(Fault::Argument));
        assert_eq!(uint(&true.into()), Err(Fault::Argument));
        assert_eq!(flag(&n(1.)), Err(Fault::Argument));
        assert_eq!(bit(&n(2.)), Err(Fault::Argument));
        assert_eq!(narrow::<u8>(&n(256.)), Err(Fault::Argument));
        assert_eq!(nonzero(&n(0.)), Ok(None));
        assert_eq!(some_text(&"".into()), Ok(None));
        assert_eq!(decimal(&"-0.05".into()), Ok(-0.05));
        for bad in ["", "5%", "inf"] {
            assert_eq!(decimal(&bad.into()), Err(Fault::Argument), "{bad}");
        }
    }

    #[test]
    fn a_line_is_read_to_its_end() {
        let read = |text| {
            let mut line = Line::after(text, "K1")?;
            let n: u8 = line.number()?;
            line.end()?;
            Ok::<_, Fault>(n)
        };
        assert_eq!(read("K1;7"), Ok(7));
        for bad in [
            "K2;7", "K1", "K1;", "K1;-1", "K1;+1", "K1;256", "K1;7;0", "",
        ] {
            assert_eq!(read(bad), Err(Fault::Argument), "{bad}");
        }
    }
}
