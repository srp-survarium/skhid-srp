//! The version in force as a world carries it: in a lab match only, after
//! the respawn rule's bytes (the place the Freeze Tag rule saves at), so a
//! replayed tick, a resync and a late joiner use the values of its tick.
//!
//! ```text
//! u8 'L' (this record's first and only form)  u32 version
//! ```

use crate::Version;

pub const LEN: usize = 5;
const FORM: u8 = b'L';

pub fn bytes(version: Version) -> [u8; LEN] {
    let [a, b, c, d] = version.get().to_le_bytes();
    [FORM, a, b, c, d]
}

pub fn read(bytes: &[u8; LEN]) -> Option<Version> {
    let [form, a, b, c, d] = *bytes;
    (form == FORM).then(|| Version::new(u32::from_le_bytes([a, b, c, d])))
}

/// The record that ends `bytes`: where it starts, and the version.
pub fn read_back(bytes: &[u8]) -> Option<(usize, Version)> {
    let at = bytes.len().checked_sub(LEN)?;
    let record: &[u8; LEN] = bytes.get(at..)?.try_into().ok()?;
    Some((at, read(record)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_reads_back_from_the_end() {
        let version = Version::new(0x0102_0304);
        let mut rule = vec![9, 9, 9];
        rule.extend(bytes(version));
        assert_eq!(read_back(&rule), Some((3, version)));
        assert_eq!(read_back(&rule[1..]), Some((2, version)));
        assert_eq!(read_back(&rule[..rule.len() - 1]), None);
        assert_eq!(read_back(&bytes(Version::GAME_DATA)), Some((0, Version::GAME_DATA)));
        assert_eq!(read(&[0, 1, 0, 0, 0]), None);
    }
}
