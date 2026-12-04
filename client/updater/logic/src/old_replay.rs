//! Which game plays a replay (`srp-026g/docs/notes/old-replays.md`): this
//! install's, or an older revision's, made of that revision's release ZIP
//! and the installed `resources.db` patches that revision's exe requires.
//!
//! A replay says which patch revisions recorded it: its version chunk's
//! first string, which every game's reader skips (`skhid revisions 82-83`,
//! `skhid no players`; empty in every file made before srp wrote it). A game
//! of revision R plays a recording when every game of it was of the last
//! change of what a match computes at or before R, or later, and none newer
//! than R (`simulation_changes.tsv`, the server's own rule, read here when
//! the updater is built). So a recording of `from`-`to` is played by this
//! install when it can, else by revision `to`'s game when that one can.

use alloc::string::String;
use alloc::vec::Vec;

use crate::sha256::from_hex;

/// Who recorded a replay, by its file's first bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recorded {
    Revisions { from: u8, to: u8 },
    NoPlayers,
    /// No mark: a file made before srp wrote one, or not srp's.
    Unknown,
}

/// The bytes of a file's start that hold its version chunk.
pub const HEAD: usize = 64;

impl Recorded {
    /// From the first [`HEAD`] bytes (or fewer) of a `.sur`: chunk 0, which
    /// srp writes first: `u32 0, u32 size`, the mark, a NUL, `0.26g0`.
    pub fn of_head(head: &[u8]) -> Self {
        let chunk = head
            .get(..4)
            .filter(|id| *id == [0, 0, 0, 0])
            .and_then(|_| head.get(4..8))
            .map(|size| u32::from_le_bytes([size[0], size[1], size[2], size[3]]) & 0x3FFF_FFFF)
            .and_then(|size| head.get(8..8 + size as usize));
        let Some(chunk) = chunk else { return Self::Unknown };
        let Some(end) = chunk.iter().position(|&b| b == 0) else { return Self::Unknown };
        let (words, rest) = (&chunk[..end], &chunk[end + 1..]);
        if !rest.starts_with(b"0.26g0\0") {
            return Self::Unknown;
        }
        if words == b"skhid no players" {
            return Self::NoPlayers;
        }
        let span = words.strip_prefix(b"skhid revisions ").and_then(|span| {
            let dash = span.iter().position(|&b| b == b'-')?;
            Some((number(&span[..dash])?, number(&span[dash + 1..])?))
        });
        match span {
            Some((from, to)) if from <= to => Self::Revisions { from, to },
            _ => Self::Unknown,
        }
    }
}

/// A revision as srp writes it: 1 to 255, decimal, no leading zero.
fn number(digits: &[u8]) -> Option<u8> {
    if digits.is_empty() || digits.len() > 3 || digits[0] == b'0' || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    u8::try_from(digits.iter().fold(0u32, |n, &d| n * 10 + u32::from(d - b'0'))).ok()
}

/// A released revision: its ZIP and the three files a replay runs with
/// ([`GAME_FILES`]), as `release/revisions.tsv` records them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub revision: u8,
    pub zip_sha256: [u8; 32],
    pub zip_size: u64,
    /// The sha256 of each of [`GAME_FILES`], in its order.
    pub files: [[u8; 32]; 3],
    /// Where its ZIP may be downloaded, in order.
    pub urls: Vec<String>,
}

/// `release/revisions.tsv`, built in.
const RELEASES: &str = include_str!("../../../../release/revisions.tsv");

/// The oldest revision whose replays are played, and why (`floor` row).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floor {
    pub revision: u8,
    pub why: String,
}

struct Table {
    releases: Vec<Release>,
    floor: Option<Floor>,
}

fn table(text: &str) -> Table {
    let mut table = Table { releases: Vec::new(), floor: None };
    for line in text.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let mut fields = line.split('\t');
        let first = fields.next().unwrap_or("");
        if first == "floor" {
            if let Some(revision) = fields.next().and_then(|n| n.parse().ok()) {
                table.floor = Some(Floor { revision, why: fields.next().unwrap_or("").into() });
            }
            continue;
        }
        let row = (|| {
            let revision = first.parse().ok()?;
            let zip_sha256 = from_hex(fields.next()?.as_bytes())?;
            let zip_size = fields.next()?.parse().ok()?;
            let files = [
                from_hex(fields.next()?.as_bytes())?,
                from_hex(fields.next()?.as_bytes())?,
                from_hex(fields.next()?.as_bytes())?,
            ];
            let urls = fields.filter(|url| !url.is_empty()).map(String::from).collect();
            Some(Release { revision, zip_sha256, zip_size, files, urls })
        })();
        table.releases.extend(row);
    }
    table
}

/// The release of revision `n`, when the table has it.
pub fn release(n: u8) -> Option<Release> {
    table(RELEASES).releases.into_iter().find(|release| release.revision == n)
}

/// The declared floor, when there is one.
pub fn floor() -> Option<Floor> {
    table(RELEASES).floor
}

/// `simulation_changes.tsv`, built in: the revisions that changed what a
/// match computes, and whether a `next` one (the release being made) follows.
const CHANGES: &str = include_str!("../../../../srp-026g/crates/session/src/v026g/simulation_changes.tsv");

struct Changes {
    numbered: Vec<u8>,
    next: bool,
}

fn changes(text: &str) -> Changes {
    let rows = text.lines().filter(|line| !line.is_empty() && !line.starts_with('#'));
    let mut changes = Changes { numbered: Vec::new(), next: false };
    for row in rows {
        match row.split('\t').next() {
            Some("next") => changes.next = true,
            Some(number) => changes.numbered.extend(number.parse::<u8>().ok()),
            None => {}
        }
    }
    changes
}

impl Changes {
    /// The oldest revision whose recordings a game of `revision` plays: the
    /// last change at or before it. `next` is the release's own revision: a
    /// game above the last numbered row (a release's build) counts it.
    fn oldest(&self, revision: u8) -> u8 {
        let last = self.numbered.iter().copied().filter(|&n| n <= revision).max().unwrap_or(0);
        let top = self.numbered.iter().copied().max().unwrap_or(0);
        if self.next && revision > top { revision } else { last }
    }

    fn plays(&self, revision: u8, from: u8, to: u8) -> bool {
        self.oldest(revision) <= from && to <= revision
    }
}

/// Which game plays a replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// This install's game.
    Installed,
    /// Revision `release.revision`'s game.
    Older(Release),
    Refused(Refusal),
}

/// Why no game plays it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No mark: made before replays said who recorded them.
    Unmarked,
    /// Recorded by a game newer than this install's.
    Newer { to: u8 },
    /// Its games' revisions compute matches differently: no one game plays
    /// it as it was.
    Mixed { from: u8, to: u8 },
    /// Recorded before the declared floor (`release/revisions.tsv`): a
    /// release chose not to play replays that old any more.
    BelowFloor { revision: u8, floor: u8 },
    /// The revision table has no row of the revision that would play it.
    NoRelease { revision: u8 },
    /// A patch that revision's exe requires is no longer installed (a
    /// compaction took it, with no floor declared for it).
    PatchGone { revision: u8, patch: u8 },
}

/// The game for a replay `recorded` by these games, this install's game
/// being of revision `installed`.
pub fn plan(recorded: Recorded, installed: u8) -> Plan {
    let table = table(RELEASES);
    plan_with(recorded, installed, &changes(CHANGES), &table.releases, table.floor.as_ref())
}

fn plan_with(recorded: Recorded, installed: u8, changes: &Changes, releases: &[Release], floor: Option<&Floor>) -> Plan {
    let (from, to) = match recorded {
        Recorded::NoPlayers => return Plan::Installed,
        Recorded::Unknown => return Plan::Refused(Refusal::Unmarked),
        Recorded::Revisions { from, to } => (from, to),
    };
    if let Some(floor) = floor.filter(|floor| from < floor.revision) {
        return Plan::Refused(Refusal::BelowFloor { revision: from, floor: floor.revision });
    }
    if changes.plays(installed, from, to) {
        return Plan::Installed;
    }
    if to > installed {
        return Plan::Refused(Refusal::Newer { to });
    }
    if !changes.plays(to, from, to) {
        return Plan::Refused(Refusal::Mixed { from, to });
    }
    match releases.iter().find(|release| release.revision == to) {
        Some(release) => Plan::Older(release.clone()),
        None => Plan::Refused(Refusal::NoRelease { revision: to }),
    }
}

/// The text a released exe has right before the bitmap of the
/// `resources.db.patch_<n>` it requires (exe patch 49), once.
const MOUNT_UNREADABLE: &[u8] = b"Cannot open resources.db.patch_%u (error %u). Please run the Skhid launcher again.\0";

/// The `n` of every `resources.db.patch_<n>` an exe requires, which are the
/// ones it is to find in its folder: none other may be there, since it
/// mounts every `patch_1` to `patch_255` it finds. `None` for an exe without
/// the bitmap.
pub fn required_patches(exe: &[u8]) -> Option<Vec<u8>> {
    let at = exe.windows(MOUNT_UNREADABLE.len()).position(|w| w == MOUNT_UNREADABLE)?;
    let rest = &exe[at + MOUNT_UNREADABLE.len()..];
    if rest.windows(MOUNT_UNREADABLE.len()).any(|w| w == MOUNT_UNREADABLE) {
        return None;
    }
    let bitmap = rest.get(..32)?;
    Some((1..=255u8).filter(|&n| bitmap[usize::from(n) / 8] >> (n % 8) & 1 == 1).collect())
}

/// The files of a release ZIP a replay runs with, by their name in the ZIP,
/// and the name each is given in the revision's `binaries\x86`.
pub const GAME_FILES: [(&str, &str); 3] = [
    ("game/binaries/x86/survarium_skhid.exe", "survarium_skhid.exe"),
    ("game/binaries/x86/bugtrap.dll", "bugtrap.dll"),
    ("game/binaries/x86/skhid_voice.dll", "skhid_voice.dll"),
];

/// The folder of the game folders of older revisions, in the game folder.
pub const FOLDER: &str = "revisions";

/// How many revisions' folders are kept (17 MB each before the file
/// system's compression); older ones are deleted, and a replay of one of them
/// is played after its ZIP is downloaded again.
pub const KEEP: usize = 30;

/// Of the revisions with a folder, those to delete: every one below the
/// `floor`, and past the `KEEP` newest (`current`, the one playing, stays).
pub fn to_delete(existing: &[u8], current: u8, floor: Option<u8>) -> Vec<u8> {
    let below = |n: u8| floor.is_some_and(|floor| n < floor);
    let mut sorted: Vec<u8> = existing.iter().copied().filter(|&n| n != current && !below(n)).collect();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let mut gone: Vec<u8> = sorted.into_iter().skip(KEEP - 1).collect();
    gone.extend(existing.iter().copied().filter(|&n| below(n)));
    gone
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn head(words: &[u8]) -> Vec<u8> {
        let mut chunk = words.to_vec();
        chunk.push(0);
        chunk.extend(b"0.26g0\0\x08\0\0\0");
        let mut file = vec![0, 0, 0, 0];
        file.extend((chunk.len() as u32).to_le_bytes());
        file.extend(chunk);
        file.extend(b"\x01\0\0\0more");
        file
    }

    #[test]
    fn the_mark_is_read() {
        assert_eq!(Recorded::of_head(&head(b"skhid revisions 82-83")), Recorded::Revisions { from: 82, to: 83 });
        assert_eq!(Recorded::of_head(&head(b"skhid no players")), Recorded::NoPlayers);
        for other in [&b""[..], b"skhid revisions 83-82", b"skhid revisions 082-83", b"x"] {
            assert_eq!(Recorded::of_head(&head(other)), Recorded::Unknown);
        }
        assert_eq!(Recorded::of_head(b"\x01\0\0\0"), Recorded::Unknown);
        assert_eq!(Recorded::of_head(&head(b"skhid revisions 82-83")[..20]), Recorded::Unknown);
    }

    fn release(revision: u8) -> Release {
        Release { revision, zip_sha256: [revision; 32], zip_size: 1, files: [[revision; 32]; 3], urls: Vec::new() }
    }

    #[test]
    fn the_game_that_plays_it() {
        let changes = Changes { numbered: vec![80, 81, 83, 84], next: false };
        let releases = [release(81), release(82), release(83)];
        let plan = |from, to, installed| plan_with(Recorded::Revisions { from, to }, installed, &changes, &releases, None);
        assert_eq!(plan(84, 84, 84), Plan::Installed);
        // The owner's rev82 replay, the game at 84: rev82's game, which plays 81 to 82.
        assert_eq!(plan(82, 82, 84), Plan::Older(release(82)));
        assert_eq!(plan(81, 82, 84), Plan::Older(release(82)));
        assert_eq!(plan(83, 83, 84), Plan::Older(release(83)));
        // 82 to 83 crosses 83's change: no one game.
        assert_eq!(plan(82, 83, 84), Plan::Refused(Refusal::Mixed { from: 82, to: 83 }));
        assert_eq!(plan(85, 85, 84), Plan::Refused(Refusal::Newer { to: 85 }));
        assert_eq!(plan(80, 80, 84), Plan::Refused(Refusal::NoRelease { revision: 80 }));
        assert_eq!(plan_with(Recorded::Unknown, 84, &changes, &releases, None), Plan::Refused(Refusal::Unmarked));
        assert_eq!(plan_with(Recorded::NoPlayers, 84, &changes, &releases, None), Plan::Installed);
        // A pending change: the release's own build (85) counts it, a test build (84) does not.
        let pending = Changes { numbered: vec![83, 84], next: true };
        let recorded = Recorded::Revisions { from: 84, to: 84 };
        assert_eq!(plan_with(recorded, 85, &pending, &releases, None), Plan::Refused(Refusal::NoRelease { revision: 84 }));
        assert_eq!(plan_with(recorded, 84, &pending, &releases, None), Plan::Installed);
    }

    #[test]
    fn a_floor_refuses_what_is_below_it() {
        let changes = Changes { numbered: vec![80, 81, 83, 84], next: false };
        let releases = [release(81), release(82), release(83)];
        let floor = Floor { revision: 83, why: "the patches compacted".into() };
        let plan = |from, to| plan_with(Recorded::Revisions { from, to }, 84, &changes, &releases, Some(&floor));
        // Just below the floor: refused, even with its release in the table.
        assert_eq!(plan(82, 82), Plan::Refused(Refusal::BelowFloor { revision: 82, floor: 83 }));
        assert_eq!(plan(82, 83), Plan::Refused(Refusal::BelowFloor { revision: 82, floor: 83 }));
        // At the floor: played, by its own game.
        assert_eq!(plan(83, 83), Plan::Older(release(83)));
        assert_eq!(plan(84, 84), Plan::Installed);
        let rows = table("floor\t83\tthe patches compacted\n");
        assert_eq!(rows.floor, Some(floor.clone()));
    }

    #[test]
    fn the_built_in_tables_read() {
        let all = table(RELEASES);
        assert!(all.releases.len() >= 13 && all.releases.windows(2).all(|w| w[0].revision < w[1].revision));
        let rev82 = super::release(82).unwrap();
        assert_eq!(rev82.zip_size, 19_736_797);
        assert_eq!(rev82.zip_sha256[..4], [0xa6, 0x72, 0x30, 0x90]);
        assert_eq!(rev82.files[0][..4], [0x11, 0x2f, 0x71, 0xa1]);
        assert_eq!(super::release(71), None);
        let changes = changes(CHANGES);
        assert!(changes.numbered.windows(2).all(|w| w[0] < w[1]) && changes.numbered.contains(&83));
    }

    #[test]
    fn the_patches_an_exe_requires() {
        let mut exe = b"MZ....".to_vec();
        exe.extend(MOUNT_UNREADABLE);
        let mut bitmap = [0u8; 32];
        for n in [12u8, 14, 82] {
            bitmap[usize::from(n) / 8] |= 1 << (n % 8);
        }
        exe.extend(bitmap);
        exe.extend(b"rest");
        assert_eq!(required_patches(&exe), Some(vec![12, 14, 82]));
        let mut twice = exe.clone();
        twice.extend(MOUNT_UNREADABLE);
        assert_eq!(required_patches(&twice), None);
        assert_eq!(required_patches(b"no bitmap"), None);
    }

    #[test]
    fn the_newest_folders_are_kept() {
        let existing: Vec<u8> = (1..=40).collect();
        let gone = to_delete(&existing, 5, None);
        assert_eq!(gone.len(), 40 - KEEP);
        assert!(!gone.contains(&5) && !gone.contains(&40) && gone.contains(&1));
        assert_eq!(to_delete(&[82], 82, None), Vec::<u8>::new());
        // Below a floor every folder goes, the newest too.
        assert_eq!(to_delete(&[80, 81, 82, 83], 83, Some(82)), vec![80, 81]);
    }
}
