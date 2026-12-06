//! The shared cache of built bot maps (`docs/notes/bot_map_cache.md`): built grids and sight trees by their names (which carry
//! their keys), and releases' files by their bytes, kept in tiers that a build reads in order: this machine's folder first,
//! then the shared store (a folder on a host, over ssh). A map is built once per real change, by whoever needs it first; every
//! other machine fetches it. Tactics are never shared (their key holds no digest of their code), the memo stays on each PC.
//!
//! - Nothing is ever overwritten: a tier stores a name only when it is free ([`Backend::put_new`]).
//! - Nothing leaves the cache unchecked: a file's bytes must match its claim (sha256 and size, `<path>.sha256`), a built
//!   file's header its name (kind, format version, key), a release file's bytes the sha256 its name says. The consumer's own
//!   read (the map store) then checks it as it checks a file it wrote.
//! - A tier that fails (a store out of reach, a refused file) is reported and passed over: a cache never fails a build. An
//!   ssh host out of reach is not called again in the same run.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub mod gc;
pub mod local;
pub mod release;
pub mod s3;
pub mod ssh;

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

/// Where a tier keeps its objects: by path (`built/grid-<key>.bin`, `release/<sha256>.bin`), whole files only.
pub trait Backend: Send + Sync {
    /// The tier for a log line (never a secret).
    fn describe(&self) -> String;
    /// Writes the object `path` to `dest`, whole: `Ok(false)` when there is none (and `dest` is not made).
    fn get(&self, path: &str, dest: &Path) -> Result<bool, String>;
    /// Stores `src` as `path` if the name is free.
    fn put_new(&self, path: &str, src: &Path) -> Result<Put, String>;
    /// The objects whose paths start with `prefix`.
    fn list(&self, prefix: &str) -> Result<Vec<Listed>, String>;
    /// Removes `path` (none there is no error). Only eviction ([`gc`]) and a refused own copy call it.
    fn delete(&self, path: &str) -> Result<(), String>;
    /// Removes every path, in order ([`Self::delete`] each; a remote tier does it in one call).
    fn delete_all(&self, paths: &[String]) -> Result<(), String> {
        paths.iter().try_for_each(|p| self.delete(p))
    }
    /// Records a use of `paths` where the tier can (a folder: their times); others do nothing.
    fn touch(&self, _paths: &[String]) {}
}

/// Whose a tier is: this machine's own (always written: fetched files are copied into it, built ones stored), or shared with
/// other machines (written only with [`PUSH_ENV`] on: by trusted builders).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Own,
    Shared,
}

pub struct Tier {
    pub backend: Box<dyn Backend>,
    pub role: Role,
}

/// The tiers, in the order they are read, comma separated: `dir:<folder>` (this machine's), `ssh[:<host>:<folder>]` (a folder
/// on a host, over ssh; default [`ssh::DEFAULT_HOST`] and [`ssh::DEFAULT_ROOT`]), `share:<folder>` (a shared folder),
/// `s3:<endpoint>/<bucket>` (an S3-compatible store). `on` is the usual setting: [`DEFAULT_OWN`] under the home folder, then
/// the default ssh store.
pub const CACHE_ENV: &str = "SRP_MAP_CACHE";
/// `on` (or `1`): built files are stored in the shared tiers too (a trusted builder's); `off`, `0` or unset: they are only
/// read. Any other value is an error, which stops the run.
pub const PUSH_ENV: &str = "SRP_MAP_CACHE_PUSH";
/// `on` (or `1`), with [`PUSH_ENV`] on: grids built with the grid job memo taking unchecked results (`SRP_GRID_MEMO=use`, or
/// `verify=` below 1) are stored in the shared tiers too. Off by default: a wrong memo result would be a well-formed grid
/// under the right key, which no check of a reader catches; such grids stay in this machine's own tiers.
pub const PUSH_MEMO_ENV: &str = "SRP_MAP_CACHE_PUSH_MEMO";
/// This machine's folder `SRP_MAP_CACHE=on` names, under `$HOME`.
pub const DEFAULT_OWN: &str = ".cache/srp-map-cache";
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

/// The path the cache keeps the built file `name` (as the server's built folder names it) under: a grid by its name (its key
/// holds its builder's source digest, `SRC_GRID`); a sight tree by its name and `sight_src`, the 16-digit name of the
/// source digest of the sight builder that made it (`SRC_SIGHT`: its key holds only `SIGHT_ALGO`, which an edit of the
/// builder may leave as it was). So a new sight builder never meets an old builder's file under its name: it fetches its
/// own, or builds and stores it.
pub fn built_path(name: &str, sight_src: &str) -> Result<String, String> {
    let path = match name.strip_prefix("sight-").and_then(|n| n.strip_suffix(".bin")) {
        Some(key) => format!("built/sight-{key}-{sight_src}.bin"),
        None => format!("built/{name}"),
    };
    Kind::of(&path)?;
    Ok(path)
}

/// What a cached object is, from its path: what its bytes must show. The only paths a tier takes: anything else (a tactics
/// file, a memo segment, a folder of its own) is refused before it is stored or read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A built grid or sight tree (`built/grid-<key>.bin`, `built/sight-<key>-<sight_src>.bin`, [`built_path`]): its header's
    /// magic and key.
    Built { magic: &'static [u8; 8], key: u64 },
    /// A release's file by its bytes (`release/<sha256>.bin`, [`release`]): any built file, tactics too.
    Release { sha256: String },
    /// A release's list (`release/lists/<stamp>-<16 hex of its sha256>.tsv`, [`release`]): its `mapdata/built/` rows.
    ReleaseList { sha16: String },
    /// A use list (`uses/<date>/<name>.tsv`): no check of its bytes beyond its claim.
    Uses,
}

impl Kind {
    pub fn of(path: &str) -> Result<Self, String> {
        check_path(path)?;
        let (folder, name) = path.split_once('/').ok_or_else(|| format!("{path}: no folder"))?;
        match folder {
            "built" => {
                let stem = name.strip_suffix(".bin").ok_or_else(|| format!("{path}: not a .bin"))?;
                let (magic, key) = if let Some(key) = stem.strip_prefix("grid-") {
                    (mapdata::built::GRID_MAGIC, key)
                } else if let Some(rest) = stem.strip_prefix("sight-") {
                    let (key, src) = rest.split_once('-').ok_or_else(|| format!("{path}: not sight-<key>-<sight_src>.bin"))?;
                    if !is_hex(src, 16) {
                        return Err(format!("{path}: no 16-digit sight_src after its key"));
                    }
                    (mapdata::built::SIGHT_MAGIC, key)
                } else {
                    return Err(format!("{path}: not a grid or sight tree (tactics are not shared)"));
                };
                let key = Some(key)
                    .filter(|k| is_hex(k, 16))
                    .and_then(|k| u64::from_str_radix(k, 16).ok())
                    .ok_or_else(|| format!("{path}: no 16-digit key after its kind"))?;
                Ok(Kind::Built { magic, key })
            }
            "release" => {
                if let Some(list) = name.strip_prefix("lists/") {
                    let sha16 = list
                        .strip_suffix(".tsv")
                        .and_then(|stem| stem.rsplit_once('-'))
                        .map(|(_, sha16)| sha16)
                        .filter(|s| is_hex(s, 16))
                        .ok_or_else(|| format!("{path}: not release/lists/<stamp>-<16 hex>.tsv"))?;
                    return Ok(Kind::ReleaseList { sha16: sha16.to_owned() });
                }
                let sha256 = name.strip_suffix(".bin").filter(|s| is_hex(s, 64)).ok_or_else(|| format!("{path}: not release/<sha256>.bin"))?;
                Ok(Kind::Release { sha256: sha256.to_owned() })
            }
            "uses" if name.ends_with(".tsv") => Ok(Kind::Uses),
            _ => Err(format!("{path}: not a path the cache keeps (built/, release/, uses/)")),
        }
    }

    /// Whether `file` holds what the path says (beyond its claim): a built file's header, a release file's bytes, a list's rows.
    pub fn check(&self, file: &Path) -> Result<(), String> {
        match self {
            Kind::Built { magic, key } => check_built_header(file, magic, *key),
            Kind::Release { sha256 } => {
                let (found, _) = sha256_file(file)?;
                if found != *sha256 { Err(format!("bytes of sha256 {found}, named {sha256}")) } else { Ok(()) }
            }
            Kind::ReleaseList { sha16 } => {
                let (found, _) = sha256_file(file)?;
                if found[..16] != **sha16 {
                    return Err(format!("a list of sha256 {found}, named {sha16}"));
                }
                let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
                if release::release_files(&text)?.is_empty() {
                    return Err("a release list with no mapdata/built/ rows".into());
                }
                Ok(())
            }
            Kind::Uses => Ok(()),
        }
    }
}

/// `text` is `digits` lower-case hex digits.
fn is_hex(text: &str, digits: usize) -> bool {
    text.len() == digits && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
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

/// `yyyymmddThhmmssZ` of Unix seconds (UTC): names that sort by time.
pub fn stamp_of(seconds: u64) -> String {
    let (y, m, d) = civil_from_days((seconds / 86_400) as i64);
    let s = seconds % 86_400;
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", s / 3600, s / 60 % 60, s % 60)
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

/// What this machine writes to the shared tiers ([`PUSH_ENV`], [`PUSH_MEMO_ENV`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    /// Nothing: the shared tiers are read only.
    Off,
    /// What it built without unchecked memo results ([`MapCache::store`]); the rest stays in its own tiers
    /// ([`MapCache::store_own`]).
    Checked,
    /// Everything it built, grids from unchecked memo results too.
    WithMemo,
}

impl From<bool> for Push {
    /// `true`: [`Push::Checked`], the usual writer.
    fn from(push: bool) -> Self {
        if push { Push::Checked } else { Push::Off }
    }
}

/// `on`/`1`, `off`/`0`, or unset/empty (off) for the setting `name`; anything else is an error.
fn switch(name: &str, value: Option<&str>) -> Result<bool, String> {
    match value.map(str::trim) {
        None | Some("" | "off" | "0") => Ok(false),
        Some("on" | "1") => Ok(true),
        Some(other) => Err(format!("{name}={other}: on (1) or off (0)")),
    }
}

/// The tiers of a build, read in order, and what it fetched and stored (its use list).
pub struct MapCache {
    tiers: Vec<Tier>,
    push: Push,
    writer: String,
    uses: Mutex<BTreeSet<String>>,
}

impl MapCache {
    /// `push`: what is written to the shared tiers ([`Push`]; `true` is [`Push::Checked`]).
    pub fn new(tiers: Vec<Tier>, push: impl Into<Push>, writer: &str) -> Self {
        let writer: String =
            writer.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        let writer = if writer.is_empty() { "unknown".to_owned() } else { writer };
        Self { tiers, push: push.into(), writer, uses: Mutex::default() }
    }

    /// The cache [`CACHE_ENV`] describes, read through `var` (the process's environment, or the bench's settings); none when it
    /// is unset or empty.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, String> {
        let Some(spec) = var(CACHE_ENV).filter(|s| !s.trim().is_empty()) else { return Ok(None) };
        let spec = if spec.trim() == "on" {
            let home = var("HOME").filter(|h| !h.is_empty()).ok_or_else(|| format!("{CACHE_ENV}=on: no HOME for {DEFAULT_OWN}"))?;
            format!("dir:{}/{DEFAULT_OWN},ssh", home.trim_end_matches('/'))
        } else {
            spec
        };
        let mut tiers = Vec::new();
        for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let tier = if let Some(dir) = part.strip_prefix("dir:") {
                Tier { backend: Box::new(local::Dir::new(dir.into())), role: Role::Own }
            } else if part == "ssh" || part.starts_with("ssh:") {
                Tier { backend: Box::new(ssh::Ssh::from_vars(part.strip_prefix("ssh:").unwrap_or(""), &var)?), role: Role::Shared }
            } else if let Some(dir) = part.strip_prefix("share:") {
                Tier { backend: Box::new(local::Dir::new(dir.into())), role: Role::Shared }
            } else if let Some(url) = part.strip_prefix("s3:") {
                Tier { backend: Box::new(s3::S3::from_vars(url, &var)?), role: Role::Shared }
            } else {
                return Err(format!(
                    "{CACHE_ENV}: {part:?} is not on, dir:<folder>, ssh[:<host>:<folder>], share:<folder> or s3:<endpoint>/<bucket>"
                ));
            };
            tiers.push(tier);
        }
        let push = match (switch(PUSH_ENV, var(PUSH_ENV).as_deref())?, switch(PUSH_MEMO_ENV, var(PUSH_MEMO_ENV).as_deref())?) {
            (false, false) => Push::Off,
            (true, false) => Push::Checked,
            (true, true) => Push::WithMemo,
            (false, true) => return Err(format!("{PUSH_MEMO_ENV}=on without {PUSH_ENV}=on: nothing is uploaded")),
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

    /// What this machine writes to the shared tiers.
    pub fn push(&self) -> Push {
        self.push
    }

    /// Whether this machine writes `tier` (with [`Self::store`]).
    fn writes(&self, tier: &Tier) -> bool {
        tier.role == Role::Own || self.push != Push::Off
    }

    fn used(&self, path: &str) {
        self.uses.lock().unwrap_or_else(|p| p.into_inner()).insert(path.to_owned());
    }

    /// The claimed file `path` ([`built_path`], `release/<sha256>.bin`) from the first tier that has it whole and checked,
    /// written to `dest` (a name of its own beside it, renamed in) and copied into the earlier tiers this machine writes.
    pub fn fetch(&self, path: &str, dest: &Path) -> Result<Fetched, String> {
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
                    tier.backend.touch(&[path.to_owned(), format!("{path}.sha256")]);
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
        self.store_to(path, src, notes, |tier| self.writes(tier))
    }

    /// [`Self::store`] in this machine's own tiers only: a file that must not leave it (a grid from unchecked memo results
    /// without [`Push::WithMemo`]).
    pub fn store_own(&self, path: &str, src: &Path, notes: &[(&str, &str)]) -> Result<Vec<Stored>, String> {
        self.store_to(path, src, notes, |tier| tier.role == Role::Own)
    }

    fn store_to(&self, path: &str, src: &Path, notes: &[(&str, &str)], to: impl Fn(&Tier) -> bool) -> Result<Vec<Stored>, String> {
        Kind::of(path)?.check(src).map_err(|why| format!("{path}: {} is not stored: {why}", src.display()))?;
        let claim = self.claim(src, notes)?;
        let outcomes: Vec<Stored> = self.tiers.iter().filter(|t| to(t)).map(|t| self.store_in(t, path, src, &claim)).collect();
        for (tier, outcome) in self.tiers.iter().filter(|t| to(t)).zip(&outcomes) {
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

    /// The claim of `src` this machine stores: its bytes, the writer, the time and `notes`.
    fn claim(&self, src: &Path, notes: &[(&str, &str)]) -> Result<Claim, String> {
        let mut all = vec![("writer".to_owned(), self.writer.clone()), ("time".to_owned(), now_s().to_string())];
        all.extend(notes.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())));
        Claim::of_file(src, all)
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
