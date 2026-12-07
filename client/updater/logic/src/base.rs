//! The base: the one `resources.db` a release's game mounts in the place of
//! the game's own db with a long row of patches over it
//! (`client/updater/README.md`, "The base").
//!
//! A release may name a base (`release/base.tsv`): one archive that holds
//! what the game's own `resources.db` and the patches up to a revision
//! show together, each file once ([`crate::compact`]). The players' ZIP
//! then brings `updater_skhid.base` beside the updater, which says what
//! the base is and what it is made of:
//!
//! ```text
//! skhid-base 1
//! revision 88
//! from 6285533906
//! {"sha256": "<64 hex>", "size": 17331619829, "urls": ["http://203.0.113.5/resources.db.base_88"]}
//! {"patch_12": {"sha256": "<64 hex>", "urls": ["http://203.0.113.5/resources.db.patch_12"]}, ...}
//! {"patch_12": {"sha256": "<64 hex>", "size": 86199749}, ...}
//! ```
//!
//! `revision`: the last patch revision whose files the base holds; the
//! patches the server lists go over it and have higher numbers. `from`:
//! the size of the game's own `resources.db`. Then the base's file as
//! `GET /game` gives the game's archive ([`crate::patches::parse_game`]),
//! the patches it is made of as `GET /patches` lists patches
//! ([`crate::patches::parse_list`]) and their sizes as `GET /patch-sizes`
//! gives them ([`crate::patches::parse_sizes`]), a line each.
//!
//! A player who has the game's own db is not sent the base: the updater
//! makes it of the files in the folder ([`Way::Compact`]), and takes it
//! only with the SHA-256 named here. A folder without the db (a new
//! player's) downloads it ([`Way::Download`]).
//!
//! Without the file there is no base: the game's own db with its patches,
//! as before (a local build).

use alloc::string::String;
use alloc::vec::Vec;

use crate::checked::{Identity, RECHECK_AFTER};
use crate::patches::{Download, List, ListError, Sizes, parse_game, parse_list, parse_sizes};
use crate::sha256::{from_hex, to_hex};

/// Beside the updater, a file of the players' ZIP.
pub const FILE: &str = "updater_skhid.base";
/// The longest file taken: three lists.
pub const MAX_FILE: usize = 3 * crate::patches::MAX_LIST;
const HEADER: &str = "skhid-base 1";

/// The base a release names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    /// The last patch revision whose files it holds.
    pub revision: u8,
    /// Its file: checksum, size and addresses.
    pub file: Download,
    /// What it is made of: the game's own db, told by its size, ...
    pub db_size: u64,
    /// ... and these patches over it, each with its size.
    pub patches: List,
    pub sizes: Sizes,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BaseError {
    /// Not the six lines above.
    Form,
    /// A revision that is no patch revision, or a size that is none.
    Number,
    /// One of the three lists, by its line (4 to 6).
    List(usize, ListError),
    /// A patch above the base's revision, or one without its size.
    Patch(u8),
}

impl Base {
    /// The base while it is made or downloaded, in the game folder:
    /// `.skhid-base.<sha256>.part`, a name the game does not mount. The
    /// SHA-256 ties its bytes to this one base.
    pub fn part_name(&self) -> String {
        let hex = to_hex(&self.file.sha256);
        alloc::format!("{PART_PREFIX}{}{PART_SUFFIX}", core::str::from_utf8(&hex).expect("hex"))
    }

    /// The bytes of the patches it is made of.
    pub fn patches_size(&self) -> u64 {
        self.patches.patches.iter().filter_map(|patch| self.sizes.of(patch)).sum()
    }
}

/// The parts of bases in the game folder ([`Base::part_name`]).
pub const PART_PATTERN: &str = ".skhid-base.*";
const PART_PREFIX: &str = ".skhid-base.";
const PART_SUFFIX: &str = ".part";

fn number(line: &str, word: &str) -> Result<u64, BaseError> {
    let digits = line
        .strip_prefix(word)
        .and_then(|rest| rest.strip_prefix(' '))
        .ok_or(BaseError::Form)?;
    if digits.is_empty() || digits.len() > 19 || digits.starts_with('0') || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(BaseError::Number);
    }
    digits.parse().map_err(|_| BaseError::Number)
}

/// Reads `updater_skhid.base`. Anything but the whole form is no base.
pub fn parse(bytes: &[u8]) -> Result<Base, BaseError> {
    if bytes.len() > MAX_FILE {
        return Err(BaseError::Form);
    }
    let text = core::str::from_utf8(bytes).map_err(|_| BaseError::Form)?;
    let lines: Vec<&str> = text
        .strip_suffix('\n')
        .ok_or(BaseError::Form)?
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let [header, revision, from, file, patches, sizes] = lines[..] else {
        return Err(BaseError::Form);
    };
    if header != HEADER {
        return Err(BaseError::Form);
    }
    let revision = u8::try_from(number(revision, "revision")?).map_err(|_| BaseError::Number)?;
    let base = Base {
        revision,
        db_size: number(from, "from")?,
        file: parse_game(file.as_bytes()).map_err(|error| BaseError::List(4, error))?,
        patches: parse_list(patches.as_bytes()).map_err(|error| BaseError::List(5, error))?,
        sizes: parse_sizes(sizes.as_bytes()).map_err(|error| BaseError::List(6, error))?,
    };
    match base
        .patches
        .patches
        .iter()
        .find(|patch| patch.number > revision || base.sizes.of(patch).is_none())
    {
        Some(patch) => Err(BaseError::Patch(patch.number)),
        None => Ok(base),
    }
}

/// What `game\resources.db` is, as the step found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Db {
    /// No such file.
    Missing,
    /// The base: by the record of its hash, or hashed now.
    Base,
    /// Another file, of this size.
    Other(u64),
}

/// How the base gets into its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// It is there.
    InPlace,
    /// The folder has the game's own db: the patches the base is made of
    /// are completed, and the base is made of them here.
    Compact,
    /// It is downloaded: there is nothing to make it of, or more of that
    /// would have to be downloaded than the base itself.
    Download,
}

/// `missing`: the bytes of the patches the base is made of that the folder
/// has not (their sizes).
pub fn way(db: Db, base: &Base, missing: u64) -> Way {
    match db {
        Db::Base => Way::InPlace,
        Db::Other(size) if size == base.db_size && missing < base.file.size => Way::Compact,
        Db::Other(_) | Db::Missing => Way::Download,
    }
}

/// The record of the base's last hash, `updater_skhid.base.checked` beside
/// the updater: the quick check of [`crate::checked`], for the one file.
///
/// ```text
/// skhid-base-checked 1 <sha256> <size> <written> <volume> <index> <hashed>
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    pub sha256: [u8; 32],
    pub identity: Identity,
    /// When it was hashed (100 ns since 1601).
    pub hashed: u64,
}

pub const CHECKED_FILE: &str = "updater_skhid.base.checked";
const CHECKED_HEADER: &str = "skhid-base-checked 1";

impl Checked {
    /// Whether the file counts as the base `sha256` without a read: it is
    /// `identity` as when it was hashed, with that SHA-256 then, less than
    /// a week ago.
    pub fn still(&self, sha256: &[u8; 32], identity: &Identity, now: u64) -> bool {
        identity.usable()
            && self.identity == *identity
            && self.sha256 == *sha256
            && self.hashed <= now
            && now - self.hashed < RECHECK_AFTER
    }

    pub fn write(&self) -> Vec<u8> {
        let id = &self.identity;
        alloc::format!(
            "{CHECKED_HEADER} {} {} {} {} {} {}\r\n",
            String::from_utf8_lossy(&to_hex(&self.sha256)),
            id.size,
            id.written,
            id.volume,
            id.index,
            self.hashed
        )
        .into_bytes()
    }

    /// Anything but a whole record is none.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let text = core::str::from_utf8(bytes).ok()?;
        let mut words = text.trim_end_matches(['\r', '\n']).strip_prefix(CHECKED_HEADER)?.split(' ');
        let decimal = |word: Option<&str>| {
            let word = word?;
            (!word.is_empty() && word.len() <= 20 && word.bytes().all(|c| c.is_ascii_digit()))
                .then(|| word.parse::<u64>().ok())
                .flatten()
        };
        if words.next() != Some("") {
            return None;
        }
        let checked = Self {
            sha256: from_hex(words.next()?.as_bytes())?,
            identity: Identity {
                size: decimal(words.next())?,
                written: decimal(words.next())?,
                volume: u32::try_from(decimal(words.next())?).ok()?,
                index: decimal(words.next())?,
            },
            hashed: decimal(words.next())?,
        };
        words.next().is_none().then_some(checked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checked::SECOND;

    const SHA: &str = "2b771e4b2040707434bb17aa27b1965aacba2ca355eb38634f504b61d6c8fab3";
    const OTHER: &str = "60a69dcc6b661d09c3143fb74d6806f6f1ba6d465af3c29bfa669a58ce9a404c";

    fn file(patches: &str, sizes: &str) -> String {
        alloc::format!(
            "skhid-base 1\nrevision 88\nfrom 6285533906\n\
             {{\"sha256\": \"{SHA}\", \"size\": 17331619829, \"urls\": [\"http://203.0.113.5/resources.db.base_88\"]}}\n\
             {patches}\n{sizes}\n"
        )
    }

    fn good() -> String {
        file(
            &alloc::format!(
                "{{\"patch_12\": {{\"sha256\": \"{SHA}\", \"urls\": [\"http://203.0.113.5/p12\"]}}, \
                 \"patch_88\": {{\"sha256\": \"{OTHER}\", \"urls\": [\"http://203.0.113.5/p88\", \"https://mirror.example/p88\"]}}}}"
            ),
            &alloc::format!(
                "{{\"patch_12\": {{\"sha256\": \"{SHA}\", \"size\": 86199749}}, \
                 \"patch_88\": {{\"sha256\": \"{OTHER}\", \"size\": 1570000000}}}}"
            ),
        )
    }

    #[test]
    fn the_file_names_the_base_and_what_it_is_made_of() {
        let base = parse(good().as_bytes()).unwrap();
        assert_eq!(base.revision, 88);
        assert_eq!(base.db_size, 6_285_533_906);
        assert_eq!(base.file.size, 17_331_619_829);
        assert_eq!(base.file.sha256, from_hex(SHA.as_bytes()).unwrap());
        assert_eq!(base.file.addresses.len(), 1);
        let numbers: Vec<u8> = base.patches.patches.iter().map(|patch| patch.number).collect();
        assert_eq!(numbers, [12, 88]);
        assert_eq!(base.patches.patches[1].addresses.len(), 2);
        assert_eq!(base.patches_size(), 86_199_749 + 1_570_000_000);
        assert_eq!(base.part_name(), alloc::format!(".skhid-base.{SHA}.part"));
        // Windows line ends read the same.
        assert_eq!(parse(good().replace('\n', "\r\n").as_bytes()).unwrap(), base);
    }

    #[test]
    fn anything_else_is_no_base() {
        let good = good();
        assert_eq!(parse(b""), Err(BaseError::Form));
        assert_eq!(parse(good.trim_end().as_bytes()), Err(BaseError::Form));
        assert_eq!(parse(alloc::format!("{good}more\n").as_bytes()), Err(BaseError::Form));
        assert_eq!(parse(good.replace("skhid-base 1", "skhid-base 2").as_bytes()), Err(BaseError::Form));
        for (from, to) in [
            ("revision 88", "revision 0"),
            ("revision 88", "revision 256"),
            ("revision 88", "revision 088"),
            ("from 6285533906", "from 0"),
            ("from 6285533906", "from -1"),
        ] {
            assert_eq!(parse(good.replace(from, to).as_bytes()), Err(BaseError::Number), "{to}");
        }
        assert_eq!(parse(good.replace("from ", "of ").as_bytes()), Err(BaseError::Form));
        // A patch above the base's revision, and one without its size.
        assert_eq!(parse(good.replace("revision 88", "revision 87").as_bytes()), Err(BaseError::Patch(88)));
        let unsized_patch =
            good.replace(&alloc::format!(", \"patch_88\": {{\"sha256\": \"{OTHER}\", \"size\": 1570000000}}"), "");
        assert_eq!(parse(unsized_patch.as_bytes()), Err(BaseError::Patch(88)));
        // Each list is read by its own strict reader.
        assert!(matches!(parse(good.replace("\"urls\": [\"http://203.0.113.5/resources.db.base_88\"]", "\"urls\": []").as_bytes()), Err(BaseError::List(4, _))));
        assert!(matches!(parse(good.replace("\"patch_12\": {\"sha256\"", "\"patch_0\": {\"sha256\"").as_bytes()), Err(BaseError::List(5, _))));
    }

    #[test]
    fn the_way_follows_what_the_db_is() {
        let base = parse(good().as_bytes()).unwrap();
        assert_eq!(way(Db::Base, &base, 0), Way::InPlace);
        // A player of the release before, and one who skipped a release.
        assert_eq!(way(Db::Other(6_285_533_906), &base, 0), Way::Compact);
        assert_eq!(way(Db::Other(6_285_533_906), &base, 1_570_000_000), Way::Compact);
        // The game's own db and none of the patches: more to download than the base.
        assert_eq!(way(Db::Other(6_285_533_906), &base, 23_000_000_000), Way::Download);
        assert_eq!(way(Db::Other(17_331_619_829), &base, 0), Way::Download);
        assert_eq!(way(Db::Other(1), &base, 0), Way::Download);
        assert_eq!(way(Db::Missing, &base, 0), Way::Download);
    }

    #[test]
    fn the_record_of_its_hash_stands_a_week() {
        const NOW: u64 = 134_050_000_000_000_000;
        const DAY: u64 = 24 * 3600 * SECOND;
        let sha256 = from_hex(SHA.as_bytes()).unwrap();
        let identity = Identity {
            size: 17_331_619_829,
            written: NOW - 3 * DAY,
            volume: 0x1234_abcd,
            index: 77,
        };
        let checked = Checked {
            sha256,
            identity,
            hashed: NOW - DAY,
        };
        assert_eq!(Checked::parse(&checked.write()), Some(checked));
        assert!(checked.still(&sha256, &identity, NOW));
        assert!(!checked.still(&from_hex(OTHER.as_bytes()).unwrap(), &identity, NOW));
        assert!(!checked.still(&sha256, &Identity { written: NOW, ..identity }, NOW));
        assert!(!checked.still(&sha256, &Identity { index: 0, ..identity }, NOW));
        assert!(!checked.still(&sha256, &identity, NOW + 7 * DAY));
        assert!(!checked.still(&sha256, &identity, NOW - 2 * DAY));
        for damaged in [&b""[..], b"skhid-base-checked 1\r\n", b"skhid-base-checked 2 x 1 2 3 4 5\r\n"] {
            assert_eq!(Checked::parse(damaged), None);
        }
        let mut more = checked.write();
        more.truncate(more.len() - 2);
        more.extend_from_slice(b" 9\r\n");
        assert_eq!(Checked::parse(&more), None);
    }
}
