//! The bots' data of offline mode (`srp-026g/docs/notes/offline-mode.md`,
//! "The bots' data"): the files `srp_offline.exe` plays Player vs Bots
//! with, in `game\offline\mapdata\`, brought in line with the server's list
//! while the launcher stays open (`exe/src/bot_data.rs`). Optional: nothing
//! of it keeps PLAY off.
//!
//! `GET <site>/bot-data` is the list, one line a file:
//!
//! ```text
//! <path> <sha256> <size>\n
//! ```
//!
//! single spaces, the SHA-256 in lowercase hex, the size in decimal; a path
//! under `mapdata`, its parts `/`-separated of `[A-Za-z0-9._-]`, never `.` or
//! `..` ([`BotPath`]). `404`: the server offers none, nothing is done. The
//! file is `GET <site>/bot-data/<path>` (a `Range` resumes it).
//!
//! `mapdata\bot-data.txt` ([`LIST_FILE`]) is the ledger of the files in
//! place, in the list's form: a file's line is added once it landed checked,
//! and taken out before it is replaced or deleted. `srp_offline` reads it and
//! never writes a path it names; a file the list no longer has is one of the
//! ledger's ([`stale`]), so no other file of the folder is touched.
//!
//! A file is hashed only when it changed since the updater last saw it whole
//! (its size, last-write time and file ID, `checked::Identity`): the record
//! [`Record`], `updater_skhid.botdata` beside the updater.

use alloc::string::String;
use alloc::vec::Vec;

use crate::checked::Identity;
use crate::sha256::{from_hex, to_hex};

/// The longest list taken.
pub const MAX_LIST: usize = 1 << 20;
/// The most files a list may name.
pub const MAX_FILES: usize = 20_000;
/// The largest file.
pub const MAX_FILE: u64 = 4 << 30;
/// The ledger of the files in place: `mapdata\bot-data.txt`.
pub const LIST_FILE: &str = "bot-data.txt";
/// A download not yet whole: `<file>.skhid-new` beside its place.
pub const PARTIAL: &str = ".skhid-new";
const MAX_PATH: usize = 200;
const MAX_DEPTH: usize = 8;
const RECORD_HEADER: &str = "skhid-bot-data 1";
const RECORD_END: &str = "end";

/// A path under `mapdata`, `/`-separated, checked: safe to join to the
/// folder and to put in an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotPath(String);

impl BotPath {
    pub fn parse(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split('/').collect();
        let fine = !text.is_empty()
            && text.len() <= MAX_PATH
            && parts.len() <= MAX_DEPTH
            && parts.iter().all(|part| part_is_safe(part))
            && !text.eq_ignore_ascii_case(LIST_FILE)
            && !ends_with_ignore_case(text, PARTIAL);
        fine.then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// With `\` between its parts.
    pub fn windows(&self) -> String {
        self.0.replace('/', "\\")
    }

    /// The same file on Windows, whose names ignore case.
    pub fn same(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

fn ends_with_ignore_case(text: &str, end: &str) -> bool {
    text.len() >= end.len() && text[text.len() - end.len()..].eq_ignore_ascii_case(end)
}

/// A part Windows keeps as it is: not `.`/`..`, no `.` at its end (dropped),
/// no device name (`NUL`, `COM1`, `nul.txt` ...).
fn part_is_safe(part: &str) -> bool {
    const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
    let stem = part.split('.').next().unwrap_or("");
    let device = DEVICES.iter().any(|device| stem.eq_ignore_ascii_case(device))
        || (stem.len() == 4
            && (stem[..3].eq_ignore_ascii_case("COM") || stem[..3].eq_ignore_ascii_case("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    !part.is_empty()
        && part != "."
        && part != ".."
        && !part.ends_with('.')
        && !device
        && part.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: BotPath,
    pub sha256: [u8; 32],
    pub size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    pub entries: Vec<Entry>,
}

impl List {
    pub fn total(&self) -> u64 {
        self.entries.iter().map(|entry| entry.size).sum()
    }

    fn has(&self, path: &BotPath) -> bool {
        self.entries.iter().any(|entry| entry.path.same(path))
    }

    /// The ledger: `entry` in place. `false`: its line was there already.
    pub fn put(&mut self, entry: &Entry) -> bool {
        if self.entries.contains(entry) {
            return false;
        }
        self.remove(&entry.path);
        self.entries.push(entry.clone());
        true
    }

    /// The ledger: the file at `path` is no longer in place. `false`: it
    /// had no line.
    pub fn remove(&mut self, path: &BotPath) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| !entry.path.same(path));
        self.entries.len() != before
    }
}

/// A list's (the ledger's) lines, as [`parse_list`] reads them.
pub fn write_list(list: &List) -> Vec<u8> {
    let mut text = String::new();
    for entry in &list.entries {
        text.push_str(&alloc::format!(
            "{} {} {}\n",
            entry.path.as_str(),
            core::str::from_utf8(&to_hex(&entry.sha256)).unwrap_or_default(),
            entry.size
        ));
    }
    text.into_bytes()
}

#[derive(Debug, PartialEq, Eq)]
pub enum ListError {
    TooLong,
    /// The line (from 1) is not `<path> <sha256> <size>`, or names a path
    /// twice, or the list has too many.
    Line(usize),
}

pub fn parse_list(bytes: &[u8]) -> Result<List, ListError> {
    if bytes.len() > MAX_LIST {
        return Err(ListError::TooLong);
    }
    let text = core::str::from_utf8(bytes).map_err(|_| ListError::Line(1))?;
    let mut entries: Vec<Entry> = Vec::new();
    let lines = text.strip_suffix('\n').unwrap_or(text);
    if lines.is_empty() {
        return Ok(List { entries });
    }
    for (number, line) in lines.split('\n').enumerate() {
        let bad = ListError::Line(number + 1);
        let mut parts = line.split(' ');
        let (Some(path), Some(sha), Some(size), None) = (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(bad);
        };
        let path = BotPath::parse(path).ok_or(ListError::Line(number + 1))?;
        let size = parse_size(size).filter(|&size| size <= MAX_FILE).ok_or(ListError::Line(number + 1))?;
        let sha256 = (sha.len() == 64 && sha.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
            .then(|| from_hex(sha.as_bytes()))
            .flatten()
            .ok_or(ListError::Line(number + 1))?;
        if entries.len() == MAX_FILES || entries.iter().any(|entry| entry.path.same(&path)) {
            return Err(bad);
        }
        entries.push(Entry { path, sha256, size });
    }
    Ok(List { entries })
}

fn parse_size(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit()) && (text == "0" || !text.starts_with('0'));
    digits.then(|| text.parse().ok()).flatten()
}

/// A file the updater put in place, as it was then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub path: BotPath,
    pub sha256: [u8; 32],
    pub identity: Identity,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub seen: Vec<Seen>,
}

impl Record {
    fn get(&self, path: &BotPath) -> Option<&Seen> {
        self.seen.iter().find(|seen| seen.path.same(path))
    }

    pub fn set(&mut self, path: &BotPath, sha256: [u8; 32], identity: Identity) {
        self.remove(path);
        self.seen.push(Seen { path: path.clone(), sha256, identity });
    }

    pub fn remove(&mut self, path: &BotPath) {
        self.seen.retain(|seen| !seen.path.same(path));
    }
}

/// `updater_skhid.botdata`; a record that cannot be read is none (every
/// file there is hashed; none is deleted as stale).
pub fn parse_record(bytes: &[u8]) -> Record {
    let Ok(text) = core::str::from_utf8(bytes) else {
        return Record::default();
    };
    let mut lines = text.lines();
    if lines.next() != Some(RECORD_HEADER) {
        return Record::default();
    }
    let mut record = Record::default();
    for line in lines {
        if line == RECORD_END {
            return record;
        }
        let parts: Vec<&str> = line.split(' ').collect();
        let seen = match parts.as_slice() {
            ["file", path, sha, size, written, volume, index] => (|| {
                Some(Seen {
                    path: BotPath::parse(path)?,
                    sha256: from_hex(sha.as_bytes())?,
                    identity: Identity {
                        size: size.parse().ok()?,
                        written: written.parse().ok()?,
                        volume: volume.parse().ok()?,
                        index: index.parse().ok()?,
                    },
                })
            })(),
            _ => None,
        };
        match seen {
            Some(seen) => record.seen.push(seen),
            None => return Record::default(),
        }
    }
    Record::default()
}

pub fn write_record(record: &Record) -> Vec<u8> {
    let mut text = String::from(RECORD_HEADER);
    text.push('\n');
    for seen in &record.seen {
        let Identity { size, written, volume, index } = seen.identity;
        text.push_str(&alloc::format!(
            "file {} {} {size} {written} {volume} {index}\n",
            seen.path.as_str(),
            core::str::from_utf8(&to_hex(&seen.sha256)).unwrap_or_default()
        ));
    }
    text.push_str(RECORD_END);
    text.push('\n');
    text.into_bytes()
}

/// What is done with a listed file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The file the updater put there, unchanged, of the list's SHA-256.
    Keep,
    /// There, but changed or of another SHA-256 than the record's: read it.
    Hash,
    /// Not there: download it.
    Fetch,
}

/// `found`: what Windows says of the file at its place, `None` when it is
/// not there.
pub fn look(entry: &Entry, found: Option<Identity>, record: &Record) -> Look {
    match (found, record.get(&entry.path)) {
        (None, _) => Look::Fetch,
        (Some(found), Some(seen))
            if found == seen.identity && found.size == entry.size && seen.sha256 == entry.sha256 =>
        {
            Look::Keep
        }
        (Some(_), _) => Look::Hash,
    }
}

/// Whether a file read whole is the listed one.
pub fn is_listed(entry: &Entry, size: u64, sha256: &[u8; 32]) -> bool {
    size == entry.size && *sha256 == entry.sha256
}

/// The files in place (the ledger's) that the list no longer has.
pub fn stale(list: &List, ledger: &List) -> Vec<BotPath> {
    ledger
        .entries
        .iter()
        .filter(|entry| !list.has(&entry.path))
        .map(|entry| entry.path.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn identity(size: u64, written: u64) -> Identity {
        Identity { size, written, volume: 7, index: 9 }
    }

    #[test]
    fn paths() {
        for good in ["a.mapdata", "built/rudnya_grid.bin", "bot-routes/a_b-1.json", "x/y/z/w.v"] {
            assert_eq!(BotPath::parse(good).map(|p| p.windows()), Some(good.replace('/', "\\")), "{good}");
        }
        for bad in [
            "", "/a", "a/", "a//b", ".", "..", "a/../b", "./a", "a\\b", "C:a", "a b", "a.", "nul", "NUL.txt",
            "com1.json", "lpt9", "bot-data.txt", "BOT-DATA.TXT", "a.skhid-new", "%2e%2e", "a/b/c/d/e/f/g/h/i",
        ] {
            assert_eq!(BotPath::parse(bad), None, "{bad:?}");
        }
        assert!(BotPath::parse("con1").is_some() && BotPath::parse("a/bot-data.txt").is_some());
        assert!(BotPath::parse(&"a".repeat(201)).is_none());
    }

    #[test]
    fn lists() {
        let text = alloc::format!("a.mapdata {SHA} 12\nbuilt/g.bin {SHA} 0\n");
        let list = parse_list(text.as_bytes()).unwrap();
        assert_eq!(list.entries.len(), 2);
        assert_eq!((list.entries[0].path.as_str(), list.entries[0].size), ("a.mapdata", 12));
        assert_eq!(list.total(), 12);
        assert_eq!(parse_list(b""), Ok(List { entries: Vec::new() }));
        assert_eq!(parse_list(alloc::format!("a {SHA} 1").as_bytes()).map(|l| l.entries.len()), Ok(1));
        for (bad, line) in [
            (alloc::format!("a {SHA} 1\nA {SHA} 2\n"), 2),
            (alloc::format!("a {SHA}  1\n"), 1),
            (alloc::format!("a {} 1\n", SHA.to_uppercase()), 1),
            (alloc::format!("a {SHA} 01\n"), 1),
            (alloc::format!("a {SHA} -1\n"), 1),
            (alloc::format!("a {SHA} 1 x\n"), 1),
            (alloc::format!("../a {SHA} 1\n"), 1),
            (alloc::format!("a {SHA} 1\r\n"), 1),
            (alloc::format!("a {SHA} 1\n\n"), 2),
            (alloc::format!("a {SHA} 99999999999\n"), 1),
        ] {
            assert_eq!(parse_list(bad.as_bytes()), Err(ListError::Line(line)), "{bad:?}");
        }
    }

    #[test]
    fn the_record_and_what_is_done() {
        let list = parse_list(alloc::format!("a {SHA} 5\nb {SHA} 6\n").as_bytes()).unwrap();
        let (a, b) = (&list.entries[0], &list.entries[1]);
        let mut record = Record::default();
        record.set(&a.path, a.sha256, identity(5, 100));
        record.set(&BotPath::parse("old/c").unwrap(), a.sha256, identity(1, 1));
        let record = parse_record(&write_record(&record));
        assert_eq!(record.seen.len(), 2);
        assert_eq!(look(a, Some(identity(5, 100)), &record), Look::Keep);
        assert_eq!(look(a, Some(identity(5, 101)), &record), Look::Hash);
        assert_eq!(look(a, None, &record), Look::Fetch);
        assert_eq!(look(b, Some(identity(6, 1)), &record), Look::Hash);
        let mut other = list.clone();
        other.entries[0].sha256[0] ^= 1;
        assert_eq!(look(&other.entries[0], Some(identity(5, 100)), &record), Look::Hash);
        assert!(is_listed(a, 5, &a.sha256) && !is_listed(a, 4, &a.sha256));
        assert_eq!(parse_record(b"skhid-bot-data 1\nfile a x 1 2 3 4\nend\n"), Record::default());
        assert_eq!(parse_record(b"skhid-bot-data 1\n"), Record::default());
    }

    #[test]
    fn the_ledger() {
        let list = parse_list(alloc::format!("a {SHA} 5\nb {SHA} 6\n").as_bytes()).unwrap();
        let mut ledger = parse_list(alloc::format!("old/c {SHA} 1\nA {SHA} 4\n").as_bytes()).unwrap();
        assert_eq!(stale(&list, &ledger), [BotPath::parse("old/c").unwrap()]);
        assert!(ledger.remove(&BotPath::parse("old/c").unwrap()));
        assert!(!ledger.remove(&BotPath::parse("old/c").unwrap()));
        // A line of another SHA-256 or size is replaced, the same one kept.
        assert!(ledger.put(&list.entries[0]) && !ledger.put(&list.entries[0]));
        assert!(ledger.put(&list.entries[1]));
        assert_eq!(parse_list(&write_list(&ledger)), Ok(list.clone()));
        assert_eq!(write_list(&List { entries: Vec::new() }), b"");
    }
}
