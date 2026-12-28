//! The names that the mission's men go by. A life names one of them beside its kit and side, so the body that it is
//! lived in goes by it from the entry on, over its head and in the kill list.

/// The names that a match's table has room for.
pub const NAMES: usize = 64;

/// The bytes of a name at the most: a game keeps a place's name in 64 with its zero.
pub const NAME_BYTES: usize = 63;

/// A name of the table of names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NameRow(u8);

impl NameRow {
    pub const fn new(row: u8) -> Option<NameRow> {
        if (row as usize) < NAMES {
            Some(NameRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A name as the games write it: UTF-8 without a zero, 1 to [`NAME_BYTES`] bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ShownName {
    len: u8,
    /// Those past `len` are zero.
    bytes: [u8; NAME_BYTES],
}

impl ShownName {
    pub fn new(name: &str) -> Option<ShownName> {
        Self::of_bytes(name.as_bytes())
    }

    /// None for bytes that are no name.
    pub(crate) fn of_bytes(name: &[u8]) -> Option<ShownName> {
        core::str::from_utf8(name).ok()?;
        if name.is_empty() || name.contains(&0) {
            return None;
        }
        let mut bytes = [0; NAME_BYTES];
        bytes.get_mut(..name.len())?.copy_from_slice(name);
        Some(ShownName { len: name.len() as u8, bytes })
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }
}

/// No name: what a table holds past its last row.
impl Default for ShownName {
    fn default() -> ShownName {
        ShownName { len: 0, bytes: [0; NAME_BYTES] }
    }
}

impl core::fmt::Debug for ShownName {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::str::from_utf8(self.as_bytes()).unwrap_or_default().fmt(f)
    }
}
