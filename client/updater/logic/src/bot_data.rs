//! The bots' data of offline mode (`srp-026g/docs/notes/offline-mode.md`,
//! "The bots' data"): the files `srp_offline.exe` plays Player vs Bots
//! with, in `game\offline\mapdata\`, brought in line with the server's list
//! while the launcher stays open (`exe/src/bot_data.rs`), for a player who
//! pressed OFFLINE once ([`Wish`]). Optional: nothing of it keeps PLAY off.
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
/// The [`Wish`], beside the updater.
pub const WISH_FILE: &str = "updater_skhid.offline";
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

    /// The ledger: a map against bots can be played. A list is sorted, so a
    /// download has a map's file (`<project>.mapdata`) after the files every
    /// map needs and all the built ones.
    pub fn playable(&self) -> bool {
        self.entries.iter().any(|entry| entry.path.as_str().ends_with(".mapdata"))
    }

    /// The bytes of the files that `ledger` does not have as listed here.
    pub fn missing(&self, ledger: &Self) -> u64 {
        self.entries.iter().filter(|entry| !ledger.entries.contains(entry)).map(|entry| entry.size).sum()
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

/// Whether the player wants offline mode: nothing of its files is
/// downloaded, read or updated before OFFLINE was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// OFFLINE was never pressed. Files of an earlier version stay as they
    /// are, and are played with.
    Unasked,
    /// Pressed: the first download goes on until every file is in place.
    Wanted,
    /// In place: updated quietly from now on.
    Kept,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WishEvent {
    /// OFFLINE; `playable`: [`List::playable`] of the ledger.
    Pressed { playable: bool },
    /// Every listed file is in place.
    Whole,
}

impl Wish {
    /// [`WISH_FILE`]'s text; none, or another: never pressed.
    pub fn parse(text: &[u8]) -> Self {
        match text.trim_ascii() {
            b"wanted" => Self::Wanted,
            b"kept" => Self::Kept,
            _ => Self::Unasked,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Unasked => "unasked",
            Self::Wanted => "wanted",
            Self::Kept => "kept",
        }
    }

    pub fn on(self, event: WishEvent) -> Self {
        match (self, event) {
            (_, WishEvent::Whole) | (Self::Unasked | Self::Kept, WishEvent::Pressed { playable: true }) => Self::Kept,
            (Self::Wanted, WishEvent::Pressed { .. }) | (_, WishEvent::Pressed { playable: false }) => Self::Wanted,
        }
    }
}

/// What this run knows of the server's list and the download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Not asked yet.
    Nothing,
    /// No answer, or the download ended by a failure.
    Silent,
    /// The server has no bots' data.
    NotOffered,
    /// The list's size, for a player who has not asked.
    Listed { bytes: u64 },
    /// Of the listed bytes, how many are in place.
    Downloading { percent: u8 },
}

/// What the launcher's OFFLINE button is (message `0D`, launcher patch 19).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// "OFFLINE": starts offline mode.
    Play,
    /// "INSTALL OFFLINE", and the size once the list said it.
    Get(Option<u64>),
    /// "... OFFLINE": asked for, not downloading yet.
    Waiting,
    /// "42 % OFFLINE".
    Getting { percent: u8 },
}

/// `playable`: [`List::playable`] of the ledger.
pub fn button(wish: Wish, playable: bool, heard: Heard) -> Button {
    match (wish, heard) {
        (_, Heard::NotOffered) => Button::Play,
        (Wish::Unasked | Wish::Kept, _) | (Wish::Wanted, Heard::Silent) if playable => Button::Play,
        (Wish::Unasked, Heard::Listed { bytes }) => Button::Get(Some(bytes)),
        (Wish::Unasked, _) | (_, Heard::Silent) => Button::Get(None),
        (_, Heard::Downloading { percent }) => Button::Getting { percent },
        (_, Heard::Nothing | Heard::Listed { .. }) => Button::Waiting,
    }
}

/// `done` of `total` bytes, 100 only for all of them.
pub fn percent(done: u64, total: u64) -> u8 {
    (done * 100).checked_div(total).map_or(100, |percent| percent.min(100) as u8)
}

/// Gigabytes as the launcher writes a size of 1 GB or more: "5.7".
fn gigabytes(bytes: u64) -> String {
    alloc::format!("{}.{}", bytes >> 30, ((bytes & 0x3FFF_FFFF) / 0x666_6666).min(9))
}

/// OFFLINE pressed with no files and no server.
pub fn needs_server(language: u32) -> &'static str {
    match language {
        1 => "Офлайн-режим нужно один раз скачать, а сервер сейчас не отвечает. Скачивание начнётся само, когда лаунчер снова будет в сети.",
        2 => "Офлайн-режим треба один раз завантажити, а сервер зараз не відповідає. Завантаження почнеться саме, коли лаунчер знову буде в мережі.",
        3 => "Der Offline-Modus muss einmal heruntergeladen werden, aber der Server antwortet gerade nicht. Der Download startet von selbst, sobald der Launcher wieder online ist.",
        4 => "Tryb offline trzeba raz pobrać, a serwer teraz nie odpowiada. Pobieranie zacznie się samo, gdy launcher znów będzie online.",
        _ => "Offline mode has to be downloaded once, and the server does not answer now. The download starts by itself when the launcher is online again.",
    }
}

/// OFFLINE pressed with `free` bytes too few on `folder`'s drive for
/// `missing` bytes and what the game itself needs; `None`: enough.
pub fn too_little_space(language: u32, folder: &str, missing: u64, free: u64) -> Option<String> {
    let need = missing + crate::disk::NEEDED;
    if free >= need {
        return None;
    }
    let (drive, need, files) = (crate::disk::drive(folder), gigabytes(need), gigabytes(missing));
    Some(match language {
        1 => alloc::format!("Офлайн-режиму нужно {need} ГБ свободного места на диске {drive}, из них {files} ГБ на его файлы."),
        2 => alloc::format!("Офлайн-режиму потрібно {need} ГБ вільного місця на диску {drive}, з них {files} ГБ на його файли."),
        3 => alloc::format!("Der Offline-Modus braucht {need} GB freien Speicherplatz auf Laufwerk {drive}, davon {files} GB für seine Dateien."),
        4 => alloc::format!("Tryb offline wymaga {need} GB wolnego miejsca na dysku {drive}, z czego {files} GB na jego pliki."),
        _ => alloc::format!("Offline mode needs {need} GB of free space on drive {drive}, {files} GB of it for its files."),
    })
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
    fn nothing_is_wanted_before_offline_is_pressed() {
        use Wish::{Kept, Unasked, Wanted};
        for text in ["", "yes", "unasked\r\n"] {
            assert_eq!(Wish::parse(text.as_bytes()), Unasked, "{text:?}");
        }
        for wish in [Unasked, Wanted, Kept] {
            assert_eq!(Wish::parse(alloc::format!("{}\r\n", wish.word()).as_bytes()), wish);
            assert_eq!(wish.on(WishEvent::Whole), Kept);
            assert_eq!(wish.on(WishEvent::Pressed { playable: false }), Wanted);
        }
        let pressed = WishEvent::Pressed { playable: true };
        assert_eq!([Unasked, Wanted, Kept].map(|wish| wish.on(pressed)), [Kept, Wanted, Kept]);
    }

    #[test]
    fn the_button() {
        use Heard::{Downloading, Listed, NotOffered, Nothing, Silent};
        use Wish::{Kept, Unasked, Wanted};
        let (listed, at) = (Listed { bytes: 9 }, Downloading { percent: 42 });
        for (wish, playable, heard, is) in [
            // Never pressed: what it gets, or an earlier version's files played.
            (Unasked, false, Nothing, Button::Get(None)),
            (Unasked, false, listed, Button::Get(Some(9))),
            (Unasked, false, Silent, Button::Get(None)),
            (Unasked, true, Nothing, Button::Play),
            // The first download: played before its end only without the server.
            (Wanted, false, Nothing, Button::Waiting),
            (Wanted, false, at, Button::Getting { percent: 42 }),
            (Wanted, true, at, Button::Getting { percent: 42 }),
            (Wanted, false, Silent, Button::Get(None)),
            (Wanted, true, Silent, Button::Play),
            // An update is quiet while a map can be played.
            (Kept, true, at, Button::Play),
            (Kept, true, Silent, Button::Play),
            (Kept, false, at, Button::Getting { percent: 42 }),
            (Unasked, false, NotOffered, Button::Play),
            (Wanted, false, NotOffered, Button::Play),
        ] {
            assert_eq!(button(wish, playable, heard), is, "{wish:?} {playable} {heard:?}");
        }
    }

    #[test]
    fn sizes_and_space() {
        assert_eq!([percent(0, 10), percent(999, 1000), percent(5, 5), percent(0, 0)], [0, 99, 100, 100]);
        // As the launcher writes them (0x1DA4B).
        assert_eq!([gigabytes(6_135_534_412), gigabytes((6 << 30) - 1)], ["5.7", "5.9"]);
        let (size, need) = (6_135_534_412, 6_135_534_412 + crate::disk::NEEDED);
        assert_eq!(too_little_space(0, "C:\\Skhid\\game", size, need), None);
        assert_eq!(
            too_little_space(0, "C:\\Skhid\\game", size, need - 1).as_deref(),
            Some("Offline mode needs 10.7 GB of free space on drive C:, 5.7 GB of it for its files.")
        );
        let list = parse_list(alloc::format!("built/g {SHA} 5\na.mapdata {SHA} 6\n").as_bytes()).unwrap();
        let mut ledger = List::default();
        assert_eq!((list.missing(&ledger), ledger.playable()), (11, false));
        ledger.put(&list.entries[0]);
        assert_eq!((list.missing(&ledger), ledger.playable()), (6, false));
        ledger.put(&list.entries[1]);
        assert_eq!((list.missing(&ledger), ledger.playable()), (0, true));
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
