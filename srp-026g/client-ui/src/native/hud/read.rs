//! Readers of the game's values. A call with a value of another kind is
//! refused here, once, and nothing behind the parsers checks again.
#![forbid(unsafe_code)]
use crate::Value;
use std::collections::BTreeMap;
use ui_model::{Fault, Reply};

/// The arguments, when there are as many as the call has.
pub(super) fn exactly<const N: usize>(args: &[Value]) -> Reply<&[Value; N]> {
    args.try_into().map_err(|_| Fault::Argument)
}

pub(super) fn number(value: &Value) -> Reply<f64> {
    match value {
        Value::Number(n) if n.is_finite() => Ok(*n),
        _ => Err(Fault::Argument),
    }
}

fn whole(value: &Value, least: f64, most: f64) -> Reply<f64> {
    let n = number(value)?;
    if n.fract() == 0. && (least..=most).contains(&n) {
        Ok(n)
    } else {
        Err(Fault::Argument)
    }
}

pub(super) fn uint(value: &Value) -> Reply<u32> {
    at_most(value, u32::MAX)
}

pub(super) fn at_most(value: &Value, most: u32) -> Reply<u32> {
    whole(value, 0., most.into()).map(|n| n as u32)
}

pub(super) fn int(value: &Value) -> Reply<i32> {
    whole(value, i32::MIN.into(), i32::MAX.into()).map(|n| n as i32)
}

pub(super) fn byte(value: &Value) -> Reply<u8> {
    whole(value, 0., u8::MAX.into()).map(|n| n as u8)
}

pub(super) fn flag(value: &Value) -> Reply<bool> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(Fault::Argument),
    }
}

/// A flag our patches send as a number.
pub(super) fn bit(value: &Value) -> Reply<bool> {
    match uint(value)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Fault::Argument),
    }
}

/// A flag the game always sends as `false`: nothing is written for `true`.
pub(super) fn always_false(value: &Value) -> Reply<()> {
    match value {
        Value::Bool(false) => Ok(()),
        _ => Err(Fault::Argument),
    }
}

pub(super) fn text(value: &Value) -> Reply<String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        _ => Err(Fault::Argument),
    }
}

pub(super) fn list<T>(value: &Value, item: impl Fn(&Value) -> Reply<T>) -> Reply<Vec<T>> {
    match value {
        Value::List(items) => items.iter().map(item).collect(),
        _ => Err(Fault::Argument),
    }
}

/// An object of named fields.
#[derive(Clone, Copy)]
pub(super) struct Row<'a>(&'a BTreeMap<String, Value>);

impl<'a> Row<'a> {
    pub fn of(value: &'a Value) -> Reply<Self> {
        match value {
            Value::Object(fields) => Ok(Self(fields)),
            _ => Err(Fault::Argument),
        }
    }

    pub fn get(self, name: &str) -> Reply<&'a Value> {
        self.find(name).ok_or(Fault::Argument)
    }

    /// A field some of the senders leave out.
    pub fn find(self, name: &str) -> Option<&'a Value> {
        self.0.get(name)
    }
}

#[cfg(test)]
pub(super) mod testing {
    //! Values as the game sends them, for the parsers' tests.
    use super::*;

    pub fn numbers(values: &[f64]) -> Vec<Value> {
        values.iter().map(|&n| Value::Number(n)).collect()
    }

    pub fn row(fields: &[(&str, Value)]) -> Value {
        Value::Object(
            fields
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect(),
        )
    }

    /// The row with one field changed or, with `None`, left out.
    pub fn with(row: &Value, name: &str, value: Option<Value>) -> Value {
        let Value::Object(mut fields) = row.clone() else {
            panic!("not a row");
        };
        match value {
            Some(value) => fields.insert(name.to_owned(), value),
            None => fields.remove(name),
        };
        Value::Object(fields)
    }

    /// Each of these argument lists is refused as the sender's fault.
    pub fn refused<T: std::fmt::Debug>(
        parse: impl Fn(&str, &[Value]) -> Reply<T>,
        name: &str,
        calls: &[Vec<Value>],
    ) {
        for args in calls {
            let answer = parse(name, args);
            assert!(
                matches!(answer, Err(Fault::Argument)),
                "{name} {args:?}: {answer:?}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_number_keeps_its_range_and_a_fraction_is_none() {
        let n = Value::Number;
        assert_eq!(uint(&n(4_294_967_295.)), Ok(u32::MAX));
        assert_eq!(int(&n(-2_147_483_648.)), Ok(i32::MIN));
        assert_eq!(byte(&n(255.)), Ok(255));
        for refused in [n(-1.), n(0.5), n(4_294_967_296.), n(f64::NAN), true.into()] {
            assert_eq!(uint(&refused), Err(Fault::Argument), "{refused:?}");
        }
        assert_eq!(int(&n(2_147_483_648.)), Err(Fault::Argument));
        assert_eq!(byte(&n(256.)), Err(Fault::Argument));
        assert_eq!(at_most(&n(31.), 31), Ok(31));
        assert_eq!(at_most(&n(32.), 31), Err(Fault::Argument));
        assert_eq!(number(&n(f64::INFINITY)), Err(Fault::Argument));
        assert_eq!(bit(&n(2.)), Err(Fault::Argument));
        assert_eq!(bit(&true.into()), Err(Fault::Argument));
        assert_eq!(flag(&n(1.)), Err(Fault::Argument));
        assert_eq!(always_false(&true.into()), Err(Fault::Argument));
        assert_eq!(text(&Value::Null), Err(Fault::Argument));
    }
}
