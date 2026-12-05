//! The shared cache of built bot maps (`docs/notes/bot_map_cache.md`): built grids, sight trees and tactics by their names
//! (which carry their keys), the bench's files, and the grids' job memo segments by their bytes' digest, kept in tiers that a
//! build reads in order: this machine's folder first, then the shared store. A map is built once per real change, by whoever
//! needs it first; every other machine fetches it.
//!
//! - Nothing is ever overwritten: a tier stores a name only when it is free ([`Backend::put_new`]).
//! - Nothing leaves the cache unchecked: a file's bytes must match its claim (sha256 and size, `<path>.sha256`), a built
//!   file's header its name (kind, format version, key), a memo segment's frame its name (site, digest). The consumer's own
//!   read (the map store, the memo) then checks it as it checks a file it wrote.
//! - A tier that fails (a store out of reach, a refused file) is reported and passed over: a cache never fails a build.

#![forbid(unsafe_code)]

use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub mod gc;
pub mod local;
pub mod release;
pub mod s3;

/// A tier's answer to a store: the name was free and now holds the file, or it was taken (and is left as it was).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    Stored,
    Taken,
}

/// One object of a tier's listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub path: String,
    pub size: u64,
    /// When it was stored, or last used where the tier records uses (a local folder: a fetch touches the file); Unix seconds.
    pub modified: u64,
}

/// Where a tier keeps its objects: by path (`built/grid-<key>.bin`, `memo/<world>/<segment>`), whole files only.
pub trait Backend: Send + Sync {
    /// The tier for a log line (never a secret).
    fn describe(&self) -> String;
    /// Writes the object `path` to `dest`, whole: `Ok(false)` when there is none (and `dest` is not made).
    fn get(&self, path: &str, dest: &Path) -> Result<bool, String>;
    /// Stores `src` as `path` if the name is free.
    fn put_new(&self, path: &str, src: &Path) -> Result<Put, String>;
    /// The objects whose paths start with `prefix`.
    fn list(&self, prefix: &str) -> Result<Vec<Listed>, String>;
    /// Removes `path` (none there is no error). Only eviction ([`gc`]) calls it.
    fn delete(&self, path: &str) -> Result<(), String>;
    /// Records a use of `path` where the tier can (a local folder: its time); others do nothing.
    fn touch(&self, _path: &str) {}
}

/// Whose a tier is: this machine's own (always written: fetched files are copied into it, built ones stored), or shared with
/// other machines (written only with [`PUSH_ENV`] on: only trusted builders hold its write key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Own,
    Shared,
}

pub struct Tier {
    pub backend: Box<dyn Backend>,
    pub role: Role,
}

/// The tiers, in the order they are read: `dir:<folder>` (this machine's), `share:<folder>` (a shared folder),
/// `s3:<endpoint>/<bucket>` (an S3-compatible store), comma separated.
pub const CACHE_ENV: &str = "SRP_MAP_CACHE";
/// `on`: built files and memo segments are stored in the shared tiers too (a trusted builder's).
pub const PUSH_ENV: &str = "SRP_MAP_CACHE_PUSH";
/// The name claims and use lists give the machine (default: its host name).
pub const WRITER_ENV: &str = "SRP_MAP_CACHE_WRITER";

/// A fetch's outcome: from which tier (its index), or nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetched {
    Hit { tier: usize },
    Miss,
}

/// A store's outcome in one tier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stored {
    /// The file is there now, under a claim equal to its own.
    New,
    /// The claim and the file were there already, the same.
    Had,
    /// Another file is claimed under this name (two builds of one key that differ): nothing stored. The other's claim.
    Conflict(Claim),
    /// The tier failed.
    Failed(String),
}

/// What a memo sync moved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoSync {
    /// Segments the local memo folder held (checked).
    pub local: usize,
    /// Segments fetched into it, or stored in other tiers.
    pub moved: usize,
    /// Bytes moved.
    pub bytes: u64,
}

/// The claim beside a stored file (`<path>.sha256`): the sha256 of its bytes and their count, then `key=value` lines that say
/// how it was made (for people: equality is the bytes').
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub sha256: String,
    pub size: u64,
    pub notes: Vec<(String, String)>,
}

impl Claim {
    pub fn of_file(path: &Path, notes: Vec<(String, String)>) -> Result<Self, String> {
        let (sha256, size) = sha256_file(path)?;
        Ok(Self { sha256, size, notes })
    }

    pub fn text(&self) -> String {
        let mut text = format!("{}  {}\n", self.sha256, self.size);
        for (key, value) in &self.notes {
            text.push_str(&format!("{key}={value}\n"));
        }
        text
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let first = lines.next().ok_or("an empty claim")?;
        let mut words = first.split_whitespace();
        let sha256 = words.next().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("no sha256")?;
        let size = words.next().and_then(|s| s.parse().ok()).ok_or("no size")?;
        let notes = lines
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
        Ok(Self { sha256: sha256.to_ascii_lowercase(), size, notes })
    }

    /// Whether two claims name the same bytes.
    pub fn same_bytes(&self, other: &Self) -> bool {
        self.sha256 == other.sha256 && self.size == other.size
    }
}

/// The sha256 of a file's bytes (lower-case hex) and their count.
pub fn sha256_file(path: &Path) -> Result<(String, u64), String> {
    use sha2::Digest;
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    let mut size = 0u64;
    loop {
        let n = file.read(&mut buffer).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        size += n as u64;
    }
    Ok((hex(&hasher.finalize()), size))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A path the tiers take: letters, digits, `.`, `_`, `-` and `/` between non-empty parts, none `.` or `..`. Every object
/// name the cache makes is one; a store needs no escaping and no path leaves its folder.
pub fn check_path(path: &str) -> Result<(), String> {
    let fine = !path.is_empty()
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
        && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b));
    if fine { Ok(()) } else { Err(format!("{path:?}: not a cache path")) }
}

/// What a cached object is, from its path: what its bytes must show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A built file (`built/` or `bench/`): its header's magic and key.
    Built { magic: &'static [u8; 8], key: u64 },
    /// A memo segment (`memo/<world>/<site>.c<digest>.seg`): its site and the first 32 hex digits of its bytes' sha256.
    Segment { world: String, site: String, digest: String },
    /// Anything else (a use list): no check of its bytes beyond its claim.
    Other,
}

impl Kind {
    pub fn of(path: &str) -> Result<Self, String> {
        check_path(path)?;
        let (folder, name) = path.split_once('/').ok_or_else(|| format!("{path}: no folder"))?;
        match folder {
            "built" | "bench" => {
                let stem = name.strip_suffix(".bin").ok_or_else(|| format!("{path}: not a .bin"))?;
                let magic = if stem.starts_with("grid-") || stem.starts_with("bench-grid-") {
                    mapdata::built::GRID_MAGIC
                } else if stem.starts_with("sight-") || stem.starts_with("bench-sight-") {
                    mapdata::built::SIGHT_MAGIC
                } else if stem.starts_with("tactics-") {
                    mapdata::built::TACTICS_MAGIC
                } else {
                    return Err(format!("{path}: not a grid, sight tree or tactics file"));
                };
                let key = stem
                    .rsplit('-')
                    .next()
                    .filter(|k| k.len() == 16)
                    .and_then(|k| u64::from_str_radix(k, 16).ok())
                    .ok_or_else(|| format!("{path}: no 16-digit key at the end of its name"))?;
                Ok(Kind::Built { magic, key })
            }
            "memo" => {
                let (world, name) = name.split_once('/').ok_or_else(|| format!("{path}: no world folder"))?;
                let (site, digest) = segment_name_parts(name).ok_or_else(|| format!("{path}: not <site>.c<digest>.seg"))?;
                Ok(Kind::Segment { world: world.to_owned(), site: site.to_owned(), digest: digest.to_owned() })
            }
            _ => Ok(Kind::Other),
        }
    }

    /// Whether `file` holds what the path says (beyond its claim): a built file's header, a segment's frame and digest.
    pub fn check(&self, file: &Path) -> Result<(), String> {
        match self {
            Kind::Built { magic, key } => check_built_header(file, magic, *key),
            Kind::Segment { site, digest, .. } => {
                let found = check_segment(file)?;
                if found != *site {
                    return Err(format!("a segment of site {found}, named {site}"));
                }
                let (sha, _) = sha256_file(file)?;
                if sha[..32] != **digest {
                    return Err(format!("bytes of digest {}, named {digest}", &sha[..32]));
                }
                Ok(())
            }
            Kind::Other => Ok(()),
        }
    }
}

/// `<site>.c<32 hex>.seg` -> (site, digest).
fn segment_name_parts(name: &str) -> Option<(&str, &str)> {
    let stem = name.strip_suffix(".seg")?;
    let (site, digest) = stem.rsplit_once(".c")?;
    (!site.is_empty() && digest.len() == 32 && digest.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
        .then_some((site, digest))
}

/// The cache's name of a memo segment: its site and the first 32 hex digits of its bytes' sha256. The memo reads every
/// `<site>.*.seg` of its folder, so a segment fetched under this name is read as one it wrote.
pub fn segment_name(site: &str, sha256: &str) -> String {
    format!("{site}.c{}.seg", &sha256[..32])
}

/// A built file's header (`mapdata::built`): the magic, the format version, the key.
pub fn check_built_header(file: &Path, magic: &[u8; 8], key: u64) -> Result<(), String> {
    let mut header = [0u8; 28];
    std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut header)).map_err(|e| format!("{}: {e}", file.display()))?;
    if &header[..8] != magic {
        return Err("another kind of file than its name says".into());
    }
    let version = u32::from_le_bytes(header[8..12].try_into().expect("4 bytes"));
    if version != mapdata::built::VERSION {
        return Err(format!("format version {version}, not {}", mapdata::built::VERSION));
    }
    let stored = u64::from_le_bytes(header[12..20].try_into().expect("8 bytes"));
    if stored != key {
        return Err(format!("built for key {stored:016x}, named {key:016x}"));
    }
    Ok(())
}

/// A memo segment's frame, as the memo reads it (`mapdata::grid::memo`): the magic, the version, every record, the end mark,
/// the count and the digest of the records. Its site.
pub fn check_segment(file: &Path) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        let piece = bytes.get(at..at + n).ok_or("the segment ends early")?;
        at += n;
        Ok(piece)
    };
    let u32_of = |b: &[u8]| u32::from_le_bytes(b.try_into().expect("4 bytes"));
    if take(8)? != b"SRPMEMO\0" {
        return Err("not a memo segment".into());
    }
    let version = u32_of(take(4)?);
    if version != mapdata::grid::memo::VERSION {
        return Err(format!("segment version {version}, not {}", mapdata::grid::memo::VERSION));
    }
    let len = u32_of(take(4)?) as usize;
    let site = String::from_utf8(take(len)?.to_vec()).map_err(|_| "a site name that is no text")?;
    take(4)?; // the result's tag: the memo's to check.
    let mut digest = mapdata::digest::Digest128::default();
    let mut count = 0u64;
    loop {
        match take(1)? {
            [1] => {}
            [0] => break,
            _ => return Err("no record or end mark where one is".into()),
        }
        let key = u128::from_le_bytes(take(16)?.try_into().expect("16 bytes"));
        let n = u32_of(take(4)?) as usize;
        digest.u128(key);
        digest.str(take(n)?);
        count += 1;
    }
    if take(4)? != b"END\0" {
        return Err("no end mark".into());
    }
    let stored_count = u64::from_le_bytes(take(8)?.try_into().expect("8 bytes"));
    let stored = u128::from_le_bytes(take(16)?.try_into().expect("16 bytes"));
    if stored_count != count || stored != digest.finish() {
        return Err("its end does not check".into());
    }
    if at != bytes.len() {
        return Err("bytes after its end".into());
    }
    Ok(site)
}

/// A file name of its own beside `near` (`<dir>/.<what>-<pid>-<nanos>-<name>`), for a whole file renamed in later.
fn own_name(dir: &Path, what: &str, name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let name = name.rsplit('/').next().unwrap_or(name);
    dir.join(format!(".{what}-{}-{nanos:x}-{name}", std::process::id()))
}

pub fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `yyyy-mm-dd` of Unix seconds (UTC).
pub fn date_of(seconds: u64) -> String {
    let (y, m, d) = civil_from_days((seconds / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 -> (year, month, day): Howard Hinnant's `civil_from_days`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// (year, month, day) -> days since 1970-01-01.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The tiers of a build, read in order, and what it fetched and stored (its use list).
pub struct MapCache {
    tiers: Vec<Tier>,
    push: bool,
    writer: String,
    uses: Mutex<BTreeSet<String>>,
}

impl MapCache {
    /// `push`: whether the shared tiers are written ([`PUSH_ENV`]).
    pub fn new(tiers: Vec<Tier>, push: bool, writer: &str) -> Self {
        let writer: String =
            writer.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        let writer = if writer.is_empty() { "unknown".to_owned() } else { writer };
        Self { tiers, push, writer, uses: Mutex::default() }
    }

    /// The cache [`CACHE_ENV`] describes, read through `var` (the process's environment, or the bench's settings); none when it
    /// is unset or empty.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, String> {
        let Some(spec) = var(CACHE_ENV).filter(|s| !s.trim().is_empty()) else { return Ok(None) };
        let mut tiers = Vec::new();
        for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let tier = if let Some(dir) = part.strip_prefix("dir:") {
                Tier { backend: Box::new(local::Dir::new(dir.into())), role: Role::Own }
            } else if let Some(dir) = part.strip_prefix("share:") {
                Tier { backend: Box::new(local::Dir::new(dir.into())), role: Role::Shared }
            } else if let Some(url) = part.strip_prefix("s3:") {
                Tier { backend: Box::new(s3::S3::from_vars(url, &var)?), role: Role::Shared }
            } else {
                return Err(format!("{CACHE_ENV}: {part:?} is not dir:<folder>, share:<folder> or s3:<endpoint>/<bucket>"));
            };
            tiers.push(tier);
        }
        let push = match var(PUSH_ENV).as_deref().map(str::trim) {
            None | Some("" | "off") => false,
            Some("on") => true,
            Some(other) => return Err(format!("{PUSH_ENV}={other}: on or off")),
        };
        let writer = var(WRITER_ENV).filter(|w| !w.is_empty()).unwrap_or_else(host_name);
        Ok(Some(Self::new(tiers, push, &writer)))
    }

    /// [`Self::from_vars`] of the process's environment.
    pub fn from_env() -> Result<Option<Self>, String> {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// The tiers and whether the shared ones are written, for the log.
    pub fn describe(&self) -> String {
        let tiers: Vec<String> = self
            .tiers
            .iter()
            .map(|t| format!("{} ({})", t.backend.describe(), if self.writes(t) { "read, write" } else { "read" }))
            .collect();
        format!("map cache: {} (writer {})", tiers.join(", then "), self.writer)
    }

    pub fn tiers(&self) -> &[Tier] {
        &self.tiers
    }

    fn writes(&self, tier: &Tier) -> bool {
        tier.role == Role::Own || self.push
    }

    fn used(&self, path: &str) {
        self.uses.lock().unwrap_or_else(|p| p.into_inner()).insert(path.to_owned());
    }

    /// The claimed file `path` (`built/<name>`, `bench/<name>`) from the first tier that has it whole and checked, written to
    /// `dest` (a name of its own beside it, renamed in) and copied into the earlier tiers this machine writes.
    pub fn fetch(&self, path: &str, dest: &Path) -> Result<Fetched, String> {
        self.fetch_with(path, dest, &[])
    }

    /// [`Self::fetch`], taking only a file whose claim has every note of `require` (`sight_src=<digest>`: made by this
    /// binary's sight builder). A claim without them is another build's file under this name: passed over, kept.
    pub fn fetch_with(&self, path: &str, dest: &Path, require: &[(&str, &str)]) -> Result<Fetched, String> {
        /// Why a tier gave no file: its copy is bad (its bytes are not its claim's, or not what the name says), or the tier
        /// or this machine failed (out of reach, a copy cut short, a store's write under way).
        enum NoFile {
            Bad(String),
            Failed(String),
        }
        let kind = Kind::of(path)?;
        let dir = dest.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for (index, tier) in self.tiers.iter().enumerate() {
            let claim_file = own_name(dir, "claim", path);
            let part = own_name(dir, "fetch", path);
            let found = (|| -> Result<Option<Claim>, NoFile> {
                if !tier.backend.get(&format!("{path}.sha256"), &claim_file).map_err(NoFile::Failed)? {
                    return Ok(None);
                }
                let text = std::fs::read_to_string(&claim_file).map_err(|e| NoFile::Failed(e.to_string()))?;
                let claim = Claim::parse(&text).map_err(NoFile::Bad)?;
                if let Some((key, value)) = require.iter().find(|(k, v)| !claim.notes.iter().any(|(ck, cv)| ck == k && cv == v)) {
                    eprintln!(
                        "map cache: {path} in {} passed over: made with another {key} than this build's {value}",
                        tier.backend.describe()
                    );
                    return Ok(None);
                }
                // A store writes the claim first: a claim whose file is not there yet is a write under way.
                if !tier.backend.get(path, &part).map_err(NoFile::Failed)? {
                    return Err(NoFile::Failed("claimed, but the file is not there (yet)".into()));
                }
                let (sha256, size) = sha256_file(&part).map_err(NoFile::Failed)?;
                if sha256 != claim.sha256 || size != claim.size {
                    return Err(NoFile::Bad(format!("bytes {sha256} ({size}), claimed {} ({})", claim.sha256, claim.size)));
                }
                kind.check(&part).map_err(NoFile::Bad)?;
                Ok(Some(claim))
            })();
            let _ = std::fs::remove_file(&claim_file);
            let found = match found {
                Ok(found) => Ok(found),
                Err(NoFile::Failed(why)) => Err(why),
                Err(NoFile::Bad(why)) => {
                    // This machine's own copy is only a copy: a bad one is dropped, so the next tier's fills its place.
                    if tier.role == Role::Own {
                        self.forget_in(tier, path);
                    }
                    Err(why)
                }
            };
            match found {
                Ok(Some(claim)) => {
                    tier.backend.touch(path);
                    tier.backend.touch(&format!("{path}.sha256"));
                    for earlier in self.tiers[..index].iter().filter(|t| self.writes(t)) {
                        if let Stored::Conflict(_) | Stored::Failed(_) = self.store_in(earlier, path, &part, &claim) {
                            eprintln!("map cache: {path} not copied into {}", earlier.backend.describe());
                        }
                    }
                    std::fs::rename(&part, dest).map_err(|e| {
                        let _ = std::fs::remove_file(&part);
                        format!("{}: {e}", dest.display())
                    })?;
                    self.used(path);
                    return Ok(Fetched::Hit { tier: index });
                }
                Ok(None) => {}
                Err(why) => eprintln!("map cache: {path} in {} refused: {why}", tier.backend.describe()),
            }
            let _ = std::fs::remove_file(&part);
        }
        Ok(Fetched::Miss)
    }

    /// Drops `path` (and its claim) from this machine's own tiers: a fetched file its consumer refused (its structure, its
    /// digest), which would otherwise be fetched from there and refused again at every run. Shared tiers keep theirs.
    pub fn forget_own(&self, path: &str) {
        for tier in self.tiers.iter().filter(|t| t.role == Role::Own) {
            self.forget_in(tier, path);
        }
    }

    fn forget_in(&self, tier: &Tier, path: &str) {
        eprintln!("map cache: {path} dropped from {}", tier.backend.describe());
        for p in [path.to_owned(), format!("{path}.sha256")] {
            if let Err(why) = tier.backend.delete(&p) {
                eprintln!("map cache: {p} not dropped from {}: {why}", tier.backend.describe());
            }
        }
    }

    /// Stores the file `src` as `path` in every tier this machine writes, under a claim of its bytes with `notes` (how it was
    /// made). The file must be what its path says ([`Kind::check`]). Each tier's outcome.
    pub fn store(&self, path: &str, src: &Path, notes: &[(&str, &str)]) -> Result<Vec<Stored>, String> {
        Kind::of(path)?.check(src).map_err(|why| format!("{path}: {} is not stored: {why}", src.display()))?;
        let mut all = vec![("writer".to_owned(), self.writer.clone()), ("time".to_owned(), now_s().to_string())];
        all.extend(notes.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())));
        let claim = Claim::of_file(src, all)?;
        let outcomes: Vec<Stored> =
            self.tiers.iter().filter(|t| self.writes(t)).map(|t| self.store_in(t, path, src, &claim)).collect();
        for (tier, outcome) in self.tiers.iter().filter(|t| self.writes(t)).zip(&outcomes) {
            match outcome {
                Stored::Conflict(other) => eprintln!(
                    "map cache: CONFLICT {path} in {}: claimed as {} ({} bytes) by {}, this build's is {} ({} bytes): two builds of \
                     one key differ (a key that misses an input, or a build that is not deterministic); not stored",
                    tier.backend.describe(),
                    other.sha256,
                    other.size,
                    other.notes.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "),
                    claim.sha256,
                    claim.size
                ),
                Stored::Failed(why) => eprintln!("map cache: {path} not stored in {}: {why}", tier.backend.describe()),
                Stored::New | Stored::Had => {}
            }
        }
        self.used(path);
        Ok(outcomes)
    }

    /// The claim first (a name a second writer of other bytes finds taken), then the file.
    fn store_in(&self, tier: &Tier, path: &str, src: &Path, claim: &Claim) -> Stored {
        let dir = std::env::temp_dir();
        let claim_file = own_name(&dir, "claim", path);
        let result = (|| -> Result<Stored, String> {
            std::fs::write(&claim_file, claim.text()).map_err(|e| format!("{}: {e}", claim_file.display()))?;
            let claim_path = format!("{path}.sha256");
            if tier.backend.put_new(&claim_path, &claim_file)? == Put::Taken {
                if !tier.backend.get(&claim_path, &claim_file)? {
                    return Err("its claim is taken but cannot be read".into());
                }
                let theirs = Claim::parse(&std::fs::read_to_string(&claim_file).map_err(|e| e.to_string())?)?;
                if !theirs.same_bytes(claim) {
                    return Ok(Stored::Conflict(theirs));
                }
            }
            Ok(match tier.backend.put_new(path, src)? {
                Put::Stored => Stored::New,
                Put::Taken => Stored::Had,
            })
        })();
        let _ = std::fs::remove_file(&claim_file);
        result.unwrap_or_else(Stored::Failed)
    }

    /// Into the memo folder `dir` of the world `world` (`short(World::memo_global)`), every segment of `memo/<world>/` it does
    /// not hold, checked (frame and digest), from every tier, copied into the earlier tiers this machine writes.
    pub fn pull_memo(&self, world: &str, dir: &Path) -> Result<MemoSync, String> {
        check_path(world)?;
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut have = local_segments(dir)?;
        let mut sync = MemoSync { local: have.len(), ..MemoSync::default() };
        let prefix = format!("memo/{world}/");
        for (index, tier) in self.tiers.iter().enumerate() {
            let listed = match tier.backend.list(&prefix) {
                Ok(listed) => listed,
                Err(why) => {
                    eprintln!("map cache: {prefix} not listed in {}: {why}", tier.backend.describe());
                    continue;
                }
            };
            for object in listed {
                // A segment of this world's folder, not of a folder below it or of another prefix.
                let Some(name) = object.path.strip_prefix(&prefix).filter(|n| !n.contains('/')).map(str::to_owned) else {
                    continue;
                };
                if have.contains_key(&name) || segment_name_parts(&name).is_none() {
                    continue;
                }
                let part = own_name(dir, "fetch", &name);
                let fetched = (|| -> Result<bool, String> {
                    if !tier.backend.get(&object.path, &part)? {
                        return Ok(false);
                    }
                    Kind::of(&object.path)?.check(&part)?;
                    Ok(true)
                })();
                match fetched {
                    Ok(true) => {
                        for earlier in self.tiers[..index].iter().filter(|t| self.writes(t)) {
                            if let Err(why) = earlier.backend.put_new(&object.path, &part) {
                                eprintln!("map cache: {} not copied into {}: {why}", object.path, earlier.backend.describe());
                            }
                        }
                        let target = dir.join(&name);
                        match std::fs::rename(&part, &target) {
                            Ok(()) => {
                                sync.moved += 1;
                                sync.bytes += object.size;
                                have.insert(name, target);
                            }
                            Err(e) => eprintln!("map cache: {}: {e}", target.display()),
                        }
                    }
                    Ok(false) => {}
                    Err(why) => eprintln!("map cache: {} in {} refused: {why}", object.path, tier.backend.describe()),
                }
                let _ = std::fs::remove_file(&part);
            }
        }
        self.used(&prefix);
        Ok(sync)
    }

    /// Every segment of the memo folder `dir` (world `world`) that a tier this machine writes lacks, stored there under its
    /// digest's name ([`segment_name`]). The folder is left as it is.
    pub fn push_memo(&self, world: &str, dir: &Path) -> Result<MemoSync, String> {
        check_path(world)?;
        let have = local_segments(dir)?;
        let mut sync = MemoSync { local: have.len(), ..MemoSync::default() };
        let prefix = format!("memo/{world}/");
        for tier in self.tiers.iter().filter(|t| self.writes(t)) {
            let there: BTreeSet<String> = match tier.backend.list(&prefix) {
                Ok(listed) => listed.into_iter().filter_map(|l| l.path.strip_prefix(&prefix).map(str::to_owned)).collect(),
                Err(why) => {
                    eprintln!("map cache: {prefix} not listed in {}: {why}", tier.backend.describe());
                    continue;
                }
            };
            for (name, file) in have.iter().filter(|(name, _)| !there.contains(*name)) {
                match tier.backend.put_new(&format!("{prefix}{name}"), file) {
                    Ok(Put::Stored) => {
                        sync.moved += 1;
                        sync.bytes += std::fs::metadata(file).map_or(0, |m| m.len());
                    }
                    Ok(Put::Taken) => {}
                    Err(why) => eprintln!("map cache: {prefix}{name} not stored in {}: {why}", tier.backend.describe()),
                }
            }
        }
        self.used(&prefix);
        Ok(sync)
    }

    /// Stores what this run fetched and stored (`uses/<date>/<writer>-<stamp>.tsv`, a path a line) in every tier this machine
    /// writes, for eviction by last use ([`gc`]), and starts a new list. Nothing to say: nothing stored.
    pub fn record_uses(&self) -> Result<(), String> {
        let uses = std::mem::take(&mut *self.uses.lock().unwrap_or_else(|p| p.into_inner()));
        if uses.is_empty() {
            return Ok(());
        }
        let now = now_s();
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let path = format!("uses/{}/{}-{nanos:x}-{}.tsv", date_of(now), self.writer, std::process::id());
        let file = own_name(&std::env::temp_dir(), "uses", &path);
        let text: String = uses.iter().map(|u| format!("{u}\n")).collect();
        std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
        for tier in self.tiers.iter().filter(|t| self.writes(t)) {
            if let Err(why) = tier.backend.put_new(&path, &file) {
                eprintln!("map cache: {path} not stored in {}: {why}", tier.backend.describe());
            }
        }
        let _ = std::fs::remove_file(&file);
        Ok(())
    }
}

/// The checked segments of a memo folder, by their cache names ([`segment_name`]): a segment the memo wrote
/// (`<site>.<stamp>.seg`) and one fetched are both there by their bytes. One that does not check is left out.
pub fn local_segments(dir: &Path) -> Result<HashMap<String, PathBuf>, String> {
    let mut out = HashMap::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.ends_with(".seg") && !name.starts_with('.')
        })
        .map(|e| e.path())
        .collect();
    files.sort();
    for file in files {
        let checked = check_segment(&file).and_then(|site| Ok((site, sha256_file(&file)?.0)));
        match checked {
            Ok((site, sha256)) => {
                out.entry(segment_name(&site, &sha256)).or_insert(file);
            }
            Err(why) => eprintln!("map cache: {} left out: {why}", file.display()),
        }
    }
    Ok(out)
}

fn host_name() -> String {
    std::env::var("HOSTNAME")
        .ok()
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|h| h.trim().to_owned())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

#[cfg(test)]
mod tests;
