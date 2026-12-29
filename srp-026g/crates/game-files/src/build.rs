// SPDX-License-Identifier: GPL-3.0-or-later
//! Configs for tests, written by the crate that packs the game's content.

pub(crate) use binary_config_parser::ConfigValue::{self, Boolean as B, Float as F, Integer as I};

pub(crate) fn table(entries: &[(&str, ConfigValue)]) -> ConfigValue {
    let owned = |(name, value): &(&str, ConfigValue)| ((*name).to_owned(), value.clone());
    ConfigValue::Named(entries.iter().map(owned).collect())
}

pub(crate) fn list(values: &[ConfigValue]) -> ConfigValue {
    ConfigValue::Indexed(values.to_vec())
}

pub(crate) fn t(text: &str) -> ConfigValue {
    ConfigValue::String(text.to_owned())
}

pub(crate) fn bytes(value: &ConfigValue) -> Vec<u8> {
    value.to_bytes().expect("a small table")
}

pub(crate) fn path() -> crate::Path {
    crate::Path::new("a/file").expect("a path")
}

/// `value` with `key` of the table at `to` (names from the top) set to `new`, or taken away.
pub(crate) fn with(value: &ConfigValue, to: &[&str], new: Option<ConfigValue>) -> ConfigValue {
    let ConfigValue::Named(entries) = value else {
        panic!("{to:?} leads into no table");
    };
    let (key, deeper) = to.split_first().expect("a key");
    let mut entries = entries.clone();
    let old = entries.iter().position(|(name, _)| name == key);
    match (old, deeper, new) {
        (Some(old), [], Some(new)) => entries[old].1 = new,
        (None, [], Some(new)) => entries.push(((*key).to_owned(), new)),
        (Some(old), [], None) => drop(entries.remove(old)),
        (Some(old), _, new) => entries[old].1 = with(&entries[old].1, deeper, new),
        (None, ..) => panic!("no {key}"),
    }
    ConfigValue::Named(entries)
}
