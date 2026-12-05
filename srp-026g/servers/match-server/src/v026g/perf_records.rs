//! Matches' per-second performance records (client-report kind 7,
//! `srp_validate::perf_record`, client patch 286; `docs/notes/perf-readout.md`,
//! "Sent: the record"): the parts a game sends at its match's end assembled
//! into the whole record, refused whole on anything wrong, and stored as one
//! text file per match and account under `SRP_PERF_RECORD_DIR`
//! (default `<SRP_LOG_DIR>/perf-records`, none when the logs go nowhere):
//!
//! ```text
//! <dir>/<YYYY-MM-DD>/match<id>_account<n>.tsv
//! ```
//!
//! every name the server's own (its day, match id and account), never the
//! game's. A file is at most [`MAX_FILE`] bytes; an account stores at most
//! [`ACCOUNT_DAY_BYTES`] a day; the folder keeps the last
//! `SRP_PERF_RECORD_DAYS` days (default 30) and at most
//! `SRP_PERF_RECORD_MAX_MB` (default 1000) together, the oldest day going
//! first. Nothing goes to the database; each record stored or refused is one
//! line of `logs/perf.log`.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use srp_validate::perf_record::{Header, Judged, MAX_PARTS, MAX_SECONDS, Part, Row};

/// A stored file's bytes at most: its two head lines and a row of at most
/// 41 bytes a second (`2000\t65535\t60000\t100\t100\t100\t100\t65535\tO!\n`).
pub const MAX_FILE: usize = 1024 + MAX_SECONDS as usize * 41;
/// What one account stores in a day at most: some 70 matches of 15 minutes.
pub const ACCOUNT_DAY_BYTES: u64 = 2 << 20;
/// A record's seconds over the match's own time, at most: the game counts
/// from its own start, which may be a little ahead of the server's clock.
pub const SLACK_SECONDS: u64 = 60;

/// A game's record on its way in: its parts until all are there.
#[derive(Debug, Default)]
pub enum Assembly {
    /// No part yet.
    #[default]
    Idle,
    /// The parts heard so far, a slot for each of the record's.
    Collecting(Vec<Option<Part>>),
    /// Whole or refused: no more of this match's record is taken.
    Finished,
}

/// What a part made of the record.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Waiting,
    Whole(Record),
    Refused(&'static str),
    /// The record was finished already (a part after it, or a copy).
    Ignored,
}

/// A whole record, as the server stores it.
#[derive(Debug, PartialEq, Eq)]
pub struct Record {
    pub header: Header,
    pub rows: Vec<Row>,
}

impl Assembly {
    /// Part `part` of `parts` taken.
    pub fn take(&mut self, part: u8, parts: u8, body: Part) -> Step {
        if parts == 0 || parts > MAX_PARTS || part >= parts {
            *self = Assembly::Finished;
            return Step::Refused("a part outside the record");
        }
        let slots = match self {
            Assembly::Finished => return Step::Ignored,
            Assembly::Idle => {
                *self = Assembly::Collecting(vec![None; usize::from(parts)]);
                let Assembly::Collecting(slots) = self else { return Step::Ignored };
                slots
            }
            Assembly::Collecting(slots) => slots,
        };
        if slots.len() != usize::from(parts) {
            *self = Assembly::Finished;
            return Step::Refused("its parts disagree on their count");
        }
        let Some(slot) = slots.get_mut(usize::from(part)) else { return Step::Ignored };
        if slot.is_some() {
            return Step::Waiting;
        }
        *slot = Some(body);
        if slots.iter().any(Option::is_none) {
            return Step::Waiting;
        }
        let parts: Vec<Part> = slots.iter().flatten().copied().collect();
        *self = Assembly::Finished;
        let Some((header, seconds)) = parts.first().and_then(Part::head) else {
            return Step::Refused("no header in its first part");
        };
        let rows: Vec<Row> = parts.iter().flat_map(|part| part.rows().iter().copied()).collect();
        if rows.len() != usize::from(seconds) {
            return Step::Refused("its rows are not its seconds");
        }
        Step::Whole(Record { header, rows })
    }
}

/// What the server knows of the match and the player a record is of.
pub struct Whose {
    pub account: u32,
    pub match_id: u32,
    /// The map's id (maps_dict).
    pub map: u16,
}

impl Record {
    /// The file's text: a head line, the columns' names, a row a second
    /// (the game's own file's columns, `perf_collect.rs`).
    pub fn text(&self, whose: &Whose, received: &str) -> String {
        let h = &self.header;
        let mut t = String::with_capacity(128 + self.rows.len() * 30);
        let word = |w: Option<&'static str>| w.unwrap_or("?");
        let s = h.settings;
        let _ = write!(
            t,
            "srp_perf_record 1\tmatch {:#x}\taccount {}\tmap {}\trevision {}\t{}\t{}\tpreset {}\taa {}\tao {}\t\
             shadows {}\ttextures {}\tgeometry {}\tdecorations {}\tseconds {}\treceived {received}\n\
             fps\tframe10\tworst\trender\tgame\tgpu\tpresent\tvram\tlimit\n",
            whose.match_id,
            whose.account,
            whose.map,
            h.revision,
            h.renderer.word(),
            h.resolution.map_or_else(|| "resolution ?".to_string(), |r| format!("{}x{}", r.width(), r.height())),
            h.preset.map_or_else(|| "?".to_string(), |p| p.get().to_string()),
            word(s.antialiasing.map(|v| v.word())),
            word(s.ambient_occlusion.map(|v| v.word())),
            word(s.shadows.map(|v| v.word())),
            word(s.textures.map(|v| v.word())),
            word(s.geometry.map(|v| v.word())),
            word(s.decorations.map(|v| v.word())),
            self.rows.len(),
        );
        for r in &self.rows {
            let _ = writeln!(
                t,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}{}",
                r.fps(),
                r.frame_tenths(),
                r.worst_ms(),
                r.render().get(),
                r.game().get(),
                r.gpu_wait().get(),
                r.in_present().get(),
                r.video_memory_mib().map_or(0, |m| m.get()),
                char::from(r.limit().letter()),
                if r.judged() == Judged::Drop { "!" } else { "" },
            );
        }
        t
    }

    pub fn drops(&self) -> usize {
        self.rows.iter().filter(|r| r.judged() == Judged::Drop).count()
    }
}

/// The folder of the records and what it holds: one for the server, shared
/// by its matches.
pub struct Store {
    dir: PathBuf,
    max_bytes: u64,
    days: u64,
    held: Mutex<Held>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Store({}, {} MB, {} days)", self.dir.display(), self.max_bytes >> 20, self.days)
    }
}

/// The same folder and limits.
impl PartialEq for Store {
    fn eq(&self, other: &Self) -> bool {
        (&self.dir, self.max_bytes, self.days) == (&other.dir, other.max_bytes, other.days)
    }
}
impl Eq for Store {}

/// The day folders' bytes (by name, which sorts by date), and today's
/// bytes by account.
#[derive(Default)]
struct Held {
    days: BTreeMap<String, u64>,
    today: String,
    accounts: HashMap<u32, u64>,
}

impl Held {
    fn total(&self) -> u64 {
        self.days.values().sum()
    }
}

/// Why a whole record was not stored.
#[derive(Debug, PartialEq, Eq)]
pub enum NotStored {
    AccountFull,
    FolderFull,
    TooLong,
    Exists,
    Io(String),
}

impl std::fmt::Display for NotStored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotStored::AccountFull => write!(f, "the account's {} MB of today are used", ACCOUNT_DAY_BYTES >> 20),
            NotStored::FolderFull => write!(f, "the folder is full"),
            NotStored::TooLong => write!(f, "longer than a file may be"),
            NotStored::Exists => write!(f, "stored already"),
            NotStored::Io(why) => write!(f, "{why}"),
        }
    }
}

impl Store {
    /// The store of `dir`, what it holds read once (its day folders).
    pub fn open(dir: PathBuf, max_bytes: u64, days: u64) -> Store {
        let mut held = Held::default();
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let Some(name) = entry.file_name().to_str().filter(|name| is_day(name)).map(str::to_string) else {
                    continue;
                };
                held.days.insert(name, folder_bytes(&entry.path()));
            }
        }
        Store { dir, max_bytes, days: days.max(1), held: Mutex::new(held) }
    }

    /// Stores `text` as the record of `account` in `match_id` at `now`:
    /// the days past the kept ones go first, then the oldest day while the
    /// folder is over its limit (never today's).
    pub fn save(&self, now: SystemTime, match_id: u32, account: u32, text: &str) -> Result<PathBuf, NotStored> {
        let bytes = text.len() as u64;
        if text.len() > MAX_FILE {
            return Err(NotStored::TooLong);
        }
        let day_number = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
        let today = day_name(day_number);
        let oldest_kept = day_name(day_number.saturating_sub(self.days - 1));
        let mut held = self.held.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.today != today {
            held.today = today.clone();
            held.accounts.clear();
        }
        let used = held.accounts.get(&account).copied().unwrap_or(0);
        if used + bytes > ACCOUNT_DAY_BYTES {
            return Err(NotStored::AccountFull);
        }
        let expired: Vec<String> = held.days.range(..oldest_kept).map(|(name, _)| name.clone()).collect();
        for name in expired {
            self.remove_day(&mut held, &name);
        }
        while held.total() + bytes > self.max_bytes {
            match held.days.keys().next().cloned() {
                Some(oldest) if oldest < today => self.remove_day(&mut held, &oldest),
                _ => return Err(NotStored::FolderFull),
            }
        }
        let folder = self.dir.join(&today);
        let path = folder.join(format!("match{match_id:08x}_account{account}.tsv"));
        let written = fs::create_dir_all(&folder)
            .and_then(|()| fs::OpenOptions::new().write(true).create_new(true).open(&path))
            .and_then(|mut file| file.write_all(text.as_bytes()));
        match written {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(NotStored::Exists),
            Err(e) => {
                let _ = fs::remove_file(&path);
                return Err(NotStored::Io(e.to_string()));
            }
        }
        *held.days.entry(today).or_insert(0) += bytes;
        *held.accounts.entry(account).or_insert(0) += bytes;
        Ok(path)
    }

    fn remove_day(&self, held: &mut Held, name: &str) {
        let path = self.dir.join(name);
        match fs::remove_dir_all(&path) {
            Ok(()) => log::info!(target: super::client_report::PERF, "perf records: {} deleted (the oldest day)", path.display()),
            Err(e) => log::warn!(target: super::client_report::PERF, "perf records: {} not deleted: {e}", path.display()),
        }
        held.days.remove(name);
    }
}

/// `YYYY-MM-DD`, ten characters, digits and dashes: a day folder of ours.
fn is_day(name: &str) -> bool {
    name.len() == 10
        && name.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() })
}

fn folder_bytes(path: &Path) -> u64 {
    fs::read_dir(path).map_or(0, |files| {
        files.flatten().filter_map(|file| file.metadata().ok()).filter(fs::Metadata::is_file).map(|m| m.len()).sum()
    })
}

/// The day counted from 1970-01-01 as `YYYY-MM-DD` (UTC; Howard Hinnant's
/// `civil_from_days`).
pub fn day_name(days: u64) -> String {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_shifted + 2) / 5 + 1;
    let month = if month_shifted < 10 { month_shifted + 3 } else { month_shifted - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// `SRP_PERF_RECORD_DIR` (`value`): empty or `off` for none; unset for
/// `perf-records` in the logs' folder (`SRP_LOG_DIR`, `logs`: the live
/// host's is in its data volume), none when the logs go nowhere.
pub fn parse_dir(value: Option<&str>, log_dir: Option<&str>) -> Option<PathBuf> {
    let off = |value: &str| value.is_empty() || value.eq_ignore_ascii_case("off");
    match value.map(str::trim) {
        Some(value) if off(value) => None,
        Some(value) => Some(value.into()),
        None => match log_dir.map_or("logs", str::trim) {
            logs if off(logs) => None,
            logs => Some(Path::new(logs).join("perf-records")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use srp_validate::perf_record::{Limit, Record as Sent, Values};
    use srp_validate::perf_report::{Preset, Renderer, Resolution, Settings};
    use srp_validate::report::{Body, Carrier, Report};
    use std::time::Duration;

    fn header() -> Header {
        Header {
            revision: 85,
            renderer: Renderer::DirectX11,
            resolution: Resolution::new(1920, 1080),
            preset: Preset::new(2),
            settings: Settings::default(),
        }
    }

    fn rows(seconds: u32) -> Vec<Row> {
        (0..seconds)
            .map(|n| {
                Row::clamped(Values {
                    fps: 140,
                    frame_tenths: 71,
                    worst_ms: if n == 5 { 85 } else { 12 },
                    render: 40,
                    game: 60,
                    gpu_wait: 30,
                    in_present: 2,
                    video_memory_mib: Some(2900),
                    limit: Limit::Gpu,
                    judged: if n == 5 { Judged::Drop } else { Judged::Steady },
                })
            })
            .collect()
    }

    /// The parts of a record of `seconds`, as the server parses them.
    fn parts(seconds: u32) -> Vec<(u8, u8, Part)> {
        let rows = rows(seconds);
        let report = Report::PerfRecord(Sent::new(header(), &rows).unwrap());
        (0..report.parts())
            .map(|n| {
                let (bytes, len) = report.part(1, n).unwrap();
                let carrier = Carrier::parse(&bytes[..len]).unwrap();
                let Body::PerfRecord(part) = carrier.body else { panic!() };
                (carrier.part, carrier.parts, part)
            })
            .collect()
    }

    #[test]
    fn parts_in_any_order_make_the_whole_record_once() {
        let mut parts = parts(100);
        parts.rotate_left(1);
        let mut assembly = Assembly::default();
        let (a, b, c) = (parts[0], parts[1], parts[2]);
        assert_eq!(assembly.take(a.0, a.1, a.2), Step::Waiting);
        assert_eq!(assembly.take(a.0, a.1, a.2), Step::Waiting);
        assert_eq!(assembly.take(b.0, b.1, b.2), Step::Waiting);
        let Step::Whole(record) = assembly.take(c.0, c.1, c.2) else { panic!() };
        assert_eq!((record.header, record.rows.len(), record.drops()), (header(), 100, 1));
        assert_eq!(record.rows, rows(100));
        assert_eq!(assembly.take(a.0, a.1, a.2), Step::Ignored);
    }

    #[test]
    fn parts_that_disagree_refuse_the_record() {
        let long = parts(100);
        let short = parts(40);
        let mut assembly = Assembly::default();
        assert_eq!(assembly.take(long[1].0, long[1].1, long[1].2), Step::Waiting);
        assert_eq!(assembly.take(short[1].0, short[1].1, short[1].2), Step::Refused("its parts disagree on their count"));
        assert_eq!(assembly.take(long[0].0, long[0].1, long[0].2), Step::Ignored);
        // a header whose seconds are not the rows': part 0 of 40 seconds with the last part of 69
        let other = parts(69);
        let mut mixed = Assembly::default();
        assert_eq!(mixed.take(0, 2, short[0].2), Step::Waiting);
        assert_eq!(mixed.take(1, 2, other[1].2), Step::Refused("its rows are not its seconds"));
    }

    #[test]
    fn the_text_is_the_games_columns() {
        let mut assembly = Assembly::default();
        let mut step = Step::Waiting;
        for (part, count, body) in parts(6) {
            step = assembly.take(part, count, body);
        }
        let Step::Whole(record) = step else { panic!() };
        let whose = Whose { account: 7, match_id: 0x1234, map: 39 };
        let text = record.text(&whose, "2026-12-05T10:00:00Z");
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("srp_perf_record 1\tmatch 0x1234\taccount 7\tmap 39\trevision 85\tdx11\t1920x1080\tpreset 2\taa ?"), "{}", lines[0]);
        assert!(lines[0].ends_with("\tseconds 6\treceived 2026-12-05T10:00:00Z"));
        assert_eq!(lines[1], "fps\tframe10\tworst\trender\tgame\tgpu\tpresent\tvram\tlimit");
        assert_eq!(lines[2], "140\t71\t12\t40\t60\t30\t2\t2900\tG");
        assert_eq!(lines[7], "140\t71\t85\t40\t60\t30\t2\t2900\tG!");
        assert_eq!(lines.len(), 8);
    }

    #[test]
    fn the_store_keeps_its_limits() {
        let dir = std::env::temp_dir().join(format!("perf-records-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let day = |n: u64| UNIX_EPOCH + Duration::from_secs(n * 86_400 + 3600);
        // an old day folder of ours and a folder that is not ours
        fs::create_dir_all(dir.join(day_name(20_000))).unwrap();
        fs::write(dir.join(day_name(20_000)).join("old.tsv"), vec![b'x'; 1000]).unwrap();
        fs::create_dir_all(dir.join("other")).unwrap();
        let store = Store::open(dir.clone(), 3000, 30);
        let text = "y".repeat(1000);
        // within 30 days the old one stays, then the folder's limit takes it
        let first = store.save(day(20_010), 1, 7, &text).unwrap();
        assert!(first.starts_with(dir.join(day_name(20_010))), "{}", first.display());
        assert_eq!(first.file_name().unwrap(), "match00000001_account7.tsv");
        assert_eq!(store.save(day(20_010), 1, 7, &text), Err(NotStored::Exists));
        store.save(day(20_010), 2, 7, &text).unwrap();
        assert!(dir.join(day_name(20_000)).exists());
        store.save(day(20_010), 3, 8, &text).unwrap();
        assert!(!dir.join(day_name(20_000)).exists());
        // today's never goes for the limit
        assert_eq!(store.save(day(20_010), 4, 9, &text), Err(NotStored::FolderFull));
        // a day past the 30 kept goes
        let later = store.save(day(20_045), 5, 9, &text).unwrap();
        assert!(later.exists() && !dir.join(day_name(20_010)).exists());
        assert!(dir.join("other").exists());
        // an account's day
        let big = Store::open(dir.clone(), u64::MAX, 30);
        let chunk = "z".repeat(MAX_FILE);
        let mut n = 100;
        while big.save(day(20_046), n, 11, &chunk).is_ok() {
            n += 1;
        }
        assert_eq!(big.save(day(20_046), n, 11, &chunk), Err(NotStored::AccountFull));
        assert_eq!(u64::from(n - 100), ACCOUNT_DAY_BYTES / MAX_FILE as u64);
        assert_eq!(big.save(day(20_046), 1, 12, &"z".repeat(MAX_FILE + 1)), Err(NotStored::TooLong));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn day_names_are_dates() {
        assert_eq!(day_name(0), "1970-01-01");
        assert_eq!(day_name(20_427), "2025-12-05");
        assert!(is_day("2026-12-05") && !is_day("2026-12-5") && !is_day("../etc/xx") && !is_day("2026_12_05"));
    }

    #[test]
    fn the_folder_follows_the_logs_unless_named() {
        assert_eq!(parse_dir(None, None), Some(PathBuf::from("logs/perf-records")));
        assert_eq!(parse_dir(None, Some("/srv/srp/data/logs")), Some(PathBuf::from("/srv/srp/data/logs/perf-records")));
        assert_eq!(parse_dir(None, Some("off")), None);
        assert_eq!(parse_dir(Some("/x"), Some("off")), Some(PathBuf::from("/x")));
        assert_eq!(parse_dir(Some(" off "), None), None);
    }
}
