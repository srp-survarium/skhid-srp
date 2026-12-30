//! The files found whole, kept so that the folder's gigabytes are not hashed
//! again at every start, nor at every release (`client/updater/README.md`,
//! "BitTorrent"). A file is known by its `pieces root`, not by the torrent
//! it was checked in: the next revision's torrent holds most files with the
//! roots they had, and trusts them as they were checked. Only a file whose
//! identity is still the one checked is trusted; a file is still checked
//! against its pin before it is installed, whatever this says.
//!
//! `game\torrent\checked`:
//!
//! ```text
//! skhid-torrent-checked 2
//! file <pieces root> <size> <written> <volume> <index> <path>
//! end
//! ```
//!
//! The path is last, so it may hold spaces; one line a path at most.
//! Anything but a whole record is none: everything is checked. So is the
//! record of before (`1`, a file known by its torrent's info hash).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::checked::Identity;
use crate::sha256::{from_hex, to_hex};
use crate::torrent::Root;

const HEADER: &str = "skhid-torrent-checked 2";
const END: &str = "end";
/// More lines than any folder has: a record past it is no record.
const MAX_FILES: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    pub root: Root,
    pub identity: Identity,
    pub path: String,
}

/// A file to share, by the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Found whole with this identity, the file's still: not hashed again.
    Trusted(Identity),
    /// Every piece is hashed before it is shared.
    Unchecked,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    pub files: Vec<Shared>,
}

impl Record {
    /// The file at `path`, `identity` now, for a torrent that has `root`
    /// there, whichever torrent it was checked in. `None`: an empty file
    /// has no root, a file that cannot be opened no identity.
    pub fn standing(&self, root: Option<&Root>, path: &str, identity: Option<&Identity>) -> Standing {
        let (Some(root), Some(identity)) = (root, identity.filter(|identity| identity.usable())) else {
            return Standing::Unchecked;
        };
        let checked = |file: &&Shared| file.root == *root && file.path.eq_ignore_ascii_case(path) && file.identity == *identity;
        match self.files.iter().find(checked) {
            Some(file) => Standing::Trusted(file.identity),
            None => Standing::Unchecked,
        }
    }

    /// A file just hashed for `root`. `whole`: its identity, when every
    /// piece passed and it did not change meanwhile; it is no other
    /// root's file then. Not whole, it is only not this root's.
    pub fn checked(&mut self, root: &Root, path: &str, whole: Option<Identity>) {
        self.files.retain(|file| !file.path.eq_ignore_ascii_case(path) || (whole.is_none() && file.root != *root));
        if let Some(identity) = whole.filter(Identity::usable) {
            self.files.push(Shared { root: *root, identity, path: path.into() });
        }
    }
}

pub fn write_record(record: &Record) -> Vec<u8> {
    let mut out = format!("{HEADER}\r\n");
    for file in &record.files {
        let id = &file.identity;
        out.push_str(&format!(
            "file {} {} {} {} {} {}\r\n",
            String::from_utf8_lossy(&to_hex(&file.root.0)),
            id.size,
            id.written,
            id.volume,
            id.index,
            file.path
        ));
    }
    out.push_str(END);
    out.push_str("\r\n");
    out.into_bytes()
}

pub fn parse_record(data: &[u8]) -> Option<Record> {
    let text = core::str::from_utf8(data).ok()?;
    let mut lines = text.lines();
    if lines.next()? != HEADER {
        return None;
    }
    let mut record = Record::default();
    for line in lines {
        if line == END {
            return Some(record);
        }
        let mut words = line.splitn(7, ' ');
        if words.next()? != "file" || record.files.len() >= MAX_FILES {
            return None;
        }
        let root = Root(from_hex(words.next()?.as_bytes())?);
        let identity = Identity {
            size: words.next()?.parse().ok()?,
            written: words.next()?.parse().ok()?,
            volume: words.next()?.parse().ok()?,
            index: words.next()?.parse().ok()?,
        };
        let path = words.next().filter(|path| !path.is_empty())?;
        record.files.push(Shared { root, identity, path: path.into() });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const DB: &str = "C:\\Game\\game\\resources.db";
    const PATCH: &str = "C:\\Game\\game\\resources.db.patch_12";

    fn identity(size: u64) -> Identity {
        Identity { size, written: 5, volume: 6, index: 7 }
    }

    fn standing(record: &Record, root: Root, path: &str, identity: Identity) -> Standing {
        record.standing(Some(&root), path, Some(&identity))
    }

    /// 2026-12-30: revision 118's torrent trusted none of the 65 files
    /// revision 117's had checked, and 26 GB were hashed again.
    #[test]
    fn the_next_revisions_torrent_trusts_a_file_it_holds_unchanged() {
        let (db, old_patch, new_patch) = (Root([1; 32]), Root([2; 32]), Root([3; 32]));
        // Revision 117's check.
        let mut record = Record::default();
        record.checked(&db, DB, Some(identity(10)));
        record.checked(&old_patch, PATCH, Some(identity(4)));
        let record = parse_record(&write_record(&record)).unwrap();
        // Revision 118's torrent: the same db, asked by its root alone.
        assert_eq!(standing(&record, db, "c:\\game\\game\\resources.db", identity(10)), Standing::Trusted(identity(10)));
        // A file it holds with other bytes, in a place not written since.
        assert_eq!(standing(&record, new_patch, PATCH, identity(4)), Standing::Unchecked);
        // A file that changed on disk since its check.
        assert_eq!(standing(&record, db, DB, identity(11)), Standing::Unchecked);
        assert_eq!(standing(&record, db, DB, Identity { written: 6, ..identity(10) }), Standing::Unchecked);
        // A file never checked; an empty record.
        assert_eq!(standing(&record, db, "C:\\Game\\other", identity(10)), Standing::Unchecked);
        assert_eq!(standing(&Record::default(), db, DB, identity(10)), Standing::Unchecked);
    }

    #[test]
    fn a_file_that_cannot_be_told_is_never_trusted() {
        let root = Root([1; 32]);
        let unusable = Identity { index: 0, ..identity(3) };
        let mut record = Record::default();
        record.checked(&root, DB, Some(unusable));
        assert!(record.files.is_empty());
        assert_eq!(standing(&record, root, DB, unusable), Standing::Unchecked);
        record.checked(&root, DB, Some(identity(3)));
        // An empty file has no root; a file not opened no identity.
        assert_eq!(record.standing(None, DB, Some(&identity(3))), Standing::Unchecked);
        assert_eq!(record.standing(Some(&root), DB, None), Standing::Unchecked);
    }

    #[test]
    fn a_check_changes_its_own_file_only() {
        let (db, patch, other) = (Root([1; 32]), Root([2; 32]), Root([3; 32]));
        let mut record = Record::default();
        record.checked(&db, DB, Some(identity(10)));
        record.checked(&patch, PATCH, Some(identity(4)));
        // Not whole now: it goes, the db stays.
        record.checked(&patch, PATCH, None);
        assert_eq!(standing(&record, db, DB, identity(10)), Standing::Trusted(identity(10)));
        assert_eq!(standing(&record, patch, PATCH, identity(4)), Standing::Unchecked);
        // Not another torrent's file of that place (the bootstrap's older
        // updater): what it is stays known.
        record.checked(&other, DB, None);
        assert_eq!(standing(&record, db, DB, identity(10)), Standing::Trusted(identity(10)));
        // Whole as another root's: one line a path.
        record.checked(&other, DB, Some(identity(12)));
        assert_eq!(standing(&record, db, DB, identity(10)), Standing::Unchecked);
        assert_eq!(record.files.len(), 1);
    }

    #[test]
    fn a_record_cut_short_or_of_before_is_none() {
        let mut record = Record::default();
        record.checked(&Root([1; 32]), "C:\\a b", Some(identity(1)));
        let data = write_record(&record);
        assert_eq!(parse_record(&data), Some(record));
        assert!(parse_record(&data[..data.len() - 5]).is_none());
        // Its files were known by their torrent's info hash.
        assert!(parse_record(b"skhid-torrent-checked 1\r\nend\r\n").is_none());
        assert_eq!(parse_record(b"skhid-torrent-checked 2\r\nend\r\n"), Some(Record::default()));
    }
}
