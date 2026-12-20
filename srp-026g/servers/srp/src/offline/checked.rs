//! What the players' updater knows of the game's archives without reading them: its records beside itself in
//! `game\binaries\x86\`, `updater_skhid.base.checked` (`resources.db`) and `updater_skhid.patches.checked` (the
//! patches). Each names a file's sha256 with what Windows said of the file when the updater hashed it, and when.
//!
//! [`Checked::sum`] trusts a row exactly when the updater would (`client/updater/logic/src/checked.rs`,
//! `Record::still`, and `base.rs`, `Checked::still`): the file's size, last-write time, volume and index are the row's,
//! and it was hashed less than a week ago and not after now. Anything else is no sum: the caller hashes the file.
//!
//! The formats and the rule are the updater's, read again here because its crate is no part of this workspace. Both
//! sides' tests read the same records, `client/updater/logic/tests/data/updater_skhid.*.checked`: change the two and
//! those files together.
//!
//! A local test setup can have no updater records at all. The host keeps its own full reads in
//! `offline/archive-reads.txt`, with exactly the same identity and expiry rules. It never writes
//! updater records or sends these local observations to the real server.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use resources_db::server::{Input, KnownSum, RESOURCES_DB, patch_number};

const HOST_HEADER: &str = "skhid-offline-reads 1";
const BASE_FILE: &str = "updater_skhid.base.checked";
const BASE_HEADER: &str = "skhid-base-checked 1 ";
const PATCHES_FILE: &str = "updater_skhid.patches.checked";
const PATCHES_HEADER: &str = "skhid-patches-checked 1";

/// One second in Windows time (100 ns since 1601, UTC).
const SECOND: u64 = 10_000_000;
/// 1970 in Windows time.
const UNIX_EPOCH_IN_WINDOWS_TIME: u64 = 11_644_473_600 * SECOND;
/// How long a hash stands (the updater's `RECHECK_AFTER`).
const WEEK: u64 = 7 * 24 * 3600 * SECOND;

/// What Windows says of a file (`GetFileInformationByHandle`): whether it is still the one that was hashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Identity {
    size: u64,
    /// The last-write time, Windows time.
    written: u64,
    /// The volume's serial number and the file's index on it.
    volume: u32,
    index: u64,
}

impl Identity {
    /// Of the file at `path` as it is now; none when it cannot be told.
    #[cfg(windows)]
    pub(super) fn of(path: &Path) -> Option<Self> {
        use std::os::windows::fs::MetadataExt;
        // The opened file's: the metadata of a path has no volume and no index.
        let file = fs::File::open(path).ok()?.metadata().ok()?;
        Some(Self {
            size: file.file_size(),
            written: file.last_write_time(),
            volume: file.volume_serial_number()?,
            index: file.file_index()?,
        })
    }

    /// The updater and its records are Windows': elsewhere every file is hashed.
    #[cfg(not(windows))]
    pub(super) fn of(_: &Path) -> Option<Self> {
        None
    }

    /// Whether these values can tell the file: a file system that gives no index or no time cannot.
    fn usable(&self) -> bool {
        self.index != 0 && self.written != 0
    }
}

/// A file as it was when it was hashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Row {
    sha256: [u8; 32],
    identity: Identity,
    /// When, Windows time.
    hashed: u64,
}

impl Row {
    /// `<sha256> <size> <written> <volume> <index> <hashed>`, one space apart, the numbers decimal.
    fn parse(words: &[&str]) -> Option<Self> {
        let &[sha256, size, written, volume, index, hashed] = words else {
            return None;
        };
        Some(Self {
            sha256: sha256_of(sha256)?,
            identity: Identity {
                size: decimal(size)?,
                written: decimal(written)?,
                volume: u32::try_from(decimal(volume)?).ok()?,
                index: decimal(index)?,
            },
            hashed: decimal(hashed)?,
        })
    }
}

/// The updater's records of one game folder, by the archive's file name.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Checked(HashMap<String, Row>);

impl Checked {
    /// The records beside the updater in `folder`. One that is missing or cannot be read whole has no row.
    pub(super) fn read(folder: &Path) -> Self {
        let text = |name: &str| fs::read_to_string(folder.join(name)).unwrap_or_default();
        Self::parse(&text(BASE_FILE), &text(PATCHES_FILE))
    }

    fn parse(base: &str, patches: &str) -> Self {
        let mut rows = patch_rows(patches).unwrap_or_default();
        if let Some(row) = base_row(base) {
            rows.insert(RESOURCES_DB.to_owned(), row);
        }
        Self(rows)
    }

    /// The sum of the archive called `name`, which is `identity` at the time `now` (Windows time); none when its row
    /// does not vouch for it.
    pub(super) fn sum(&self, name: &str, identity: &Identity, now: u64) -> Option<KnownSum> {
        let row = self.0.get(name)?;
        let still = identity.usable() && row.identity == *identity && row.hashed <= now && now - row.hashed < WEEK;
        still.then_some(KnownSum {
            size: identity.size,
            sha256: row.sha256,
        })
    }
}

/// The time now, Windows time; 0 (before every hash: none stands) for a clock before 1970.
pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| u64::try_from(since.as_nanos() / 100).ok())
        .map_or(0, |since| UNIX_EPOCH_IN_WINDOWS_TIME.saturating_add(since))
}

/// `resources.db`'s record, one line. Anything but a whole record is none.
fn base_row(text: &str) -> Option<Row> {
    let row = text.trim_end_matches(['\r', '\n']).strip_prefix(BASE_HEADER)?;
    Row::parse(&row.split(' ').collect::<Vec<_>>())
}

/// The patches' record: its first line, `file <name> <row>` a patch, `end`. Anything but a whole record is none.
fn patch_rows(text: &str) -> Option<HashMap<String, Row>> {
    file_rows(text, PATCHES_HEADER)
}

fn file_rows(text: &str, header: &str) -> Option<HashMap<String, Row>> {
    let mut lines = text.lines();
    if lines.next()? != header {
        return None;
    }
    let mut rows = HashMap::new();
    while let Some(line) = lines.next() {
        if line == "end" {
            return (header != HOST_HEADER || lines.next().is_none()).then_some(rows);
        }
        let words: Vec<&str> = line.split(' ').collect();
        let ["file", name, row @ ..] = &words[..] else {
            return None;
        };
        if header != HOST_HEADER || *name != RESOURCES_DB {
            patch_number(name)?;
        }
        if rows.insert((*name).to_owned(), Row::parse(row)?).is_some() {
            return None;
        }
    }
    None
}

/// One build's sources. An updater record always takes priority. A sum found in either
/// record keeps the time it was actually computed, however many patches are added later.
pub(super) fn sums(
    folders: &super::Folders,
    files: impl Iterator<Item = impl AsRef<Path>>,
) -> Result<BTreeMap<String, KnownSum>, String> {
    let record = folders.data.join("archive-reads.txt");
    let updater = Checked::read(&folders.updater());
    let previous = fs::read_to_string(&record).unwrap_or_default();
    let local = Checked(file_rows(&previous, HOST_HEADER).unwrap_or_default());
    let now = now();
    let mut full = BTreeMap::new();
    let mut sums = BTreeMap::new();
    for file in files {
        let path = file.as_ref();
        let Some(identity) = Identity::of(path).filter(Identity::usable) else {
            // The ordinary builder reads an archive whose identity cannot be established.
            continue;
        };
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else { continue };
        let sum = if let Some(sum) = updater.sum(name, &identity, now) {
            sum
        } else {
            let row = local.read_or_hash(name, identity, now, || {
                log::info!("srp_offline: reading {name} in full");
                let input = Input::of(path).map_err(|error| error.to_string())?;
                if input.size != identity.size || Identity::of(path) != Some(identity) {
                    return Err(format!("{name} changed while it was being read"));
                }
                sha256_of(&input.sha256).ok_or_else(|| format!("{name}: invalid archive sum"))
            })?;
            let sum = KnownSum { size: identity.size, sha256: row.sha256 };
            full.insert(name.to_owned(), row);
            sum
        };
        sums.insert(name.to_owned(), sum);
    }
    if !full.is_empty() {
        let text = host_text(&full);
        if text != previous && let Err(error) = super::write_whole_alone(&record, text.as_bytes()) {
            log::warn!("srp_offline: could not keep the archive reads: {error}");
        }
    }
    Ok(sums)
}

impl Checked {
    fn read_or_hash(
        &self, name: &str, identity: Identity, hashed: u64,
        read: impl FnOnce() -> Result<[u8; 32], String>,
    ) -> Result<Row, String> {
        if let Some(row) = self.0.get(name) && self.sum(name, &identity, hashed).is_some() {
            return Ok(*row);
        }
        Ok(Row { sha256: read()?, identity, hashed })
    }
}

fn host_text(rows: &BTreeMap<String, Row>) -> String {
    use std::fmt::Write as _;
    let mut text = format!("{HOST_HEADER}\n");
    for (name, row) in rows {
        let Identity { size, written, volume, index } = row.identity;
        let sum = resources_db::checked::hex(&row.sha256);
        let _ = writeln!(text, "file {name} {sum} {size} {written} {volume} {index} {}", row.hashed);
    }
    text.push_str("end\n");
    text
}

fn decimal(text: &str) -> Option<u64> {
    (!text.is_empty() && text.bytes().all(|c| c.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// 64 lower-case hex digits.
fn sha256_of(text: &str) -> Option<[u8; 32]> {
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    if text.len() != 64 {
        return None;
    }
    let mut sha256 = [0; 32];
    for (byte, pair) in sha256.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        *byte = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(sha256)
}

#[cfg(test)]
mod tests;
