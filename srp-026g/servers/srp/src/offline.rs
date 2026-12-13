//! `srp_offline` (`docs/notes/offline-mode.md`): srp's servers on the
//! player's own computer, against bots, in an offline profile, and the sync
//! of their bot matches' rewards with the real server.
//!
//! - The game's folder is two above the program's (`game\binaries\x86\`);
//!   the data are in `game\offline\` ([`Folders`]), the log in `game\logs\`.
//! - [`serve`]: 127.0.0.1 only ([`LOGIN_PORT`] and the next two; no voice,
//!   no web page), the offline key of the sign-in cipher, the server game
//!   data and the bots' map files made of the game folder's own
//!   `resources.db` and patches ([`prepare`]), until its standard input
//!   closes.
//! - [`sync`]: every local account's waiting records sent to the real server.
//!
//! One `srp_offline` at a time has the data: [`DataLock`].

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use login_server::offline_sync::{Offline, Profile, Real};
use login_server::sealed::ServerKey;
use session::SessionStore;
use session::v026g::offline::Journal;
use session::v026g::{GameAccounts, SqliteGameRepository};

use crate::v026g::{Options, Stack};

/// The login server's TCP port; the lobby's UDP port is the next, the match
/// server's the one after.
pub const LOGIN_PORT: u16 = 47234;
const LOBBY_PORT: u16 = LOGIN_PORT + 1;
const MATCH_PORT: u16 = LOGIN_PORT + 2;
const HOST: &str = "127.0.0.1";

/// The files of `srp_offline`.
#[derive(Clone, Debug)]
pub struct Folders {
    /// The game's folder: `resources.db` and its patches.
    pub game: PathBuf,
    /// `game\offline`: `srp.db`, the server's game data, the bots' maps.
    pub data: PathBuf,
}

impl Folders {
    /// Of the game in `game`.
    pub fn of_game(game: PathBuf) -> Self {
        Self {
            data: game.join("offline"),
            game,
        }
    }

    /// Of the game this program is in (`game\binaries\x86\srp_offline.exe`).
    pub fn of_program() -> io::Result<Self> {
        let program = std::env::current_exe()?;
        let game = program.ancestors().nth(3).ok_or_else(|| {
            io::Error::other(format!(
                "{}: not in a game's binaries\\x86",
                program.display()
            ))
        })?;
        Ok(Self::of_game(game.to_owned()))
    }

    fn db(&self) -> PathBuf {
        self.data.join(session::persist::DB_FILE)
    }

    fn game_data(&self) -> PathBuf {
        self.data.join("server-game-data.db")
    }

    fn mapdata(&self) -> PathBuf {
        self.data.join("mapdata")
    }

    /// What the game data and the maps were made of ([`prepare`]).
    fn made_of(&self) -> PathBuf {
        self.data.join("made-of.txt")
    }

    fn logs(&self) -> PathBuf {
        self.game.join("logs")
    }

    /// The settings srp's servers read from the environment that the
    /// profile sets: the bots' maps here, no world kept of a match.
    /// `srp_offline` sets them before anything else runs.
    pub fn environment(&self) -> Vec<(&'static str, OsString)> {
        vec![
            ("SRP_MAPDATA_DIR", self.mapdata().into_os_string()),
            (
                "SRP_MAPDATA_BUILT",
                self.mapdata().join("built").into_os_string(),
            ),
            ("SRP_SNAPSHOT_DIR", "off".into()),
            ("SRP_RECORD_DIR", "off".into()),
        ]
    }
}

/// The data's lock: one `srp_offline` at a time reads and writes `game\
/// offline` (a sync the launcher's PLAY started may run beside an offline
/// start). Held as long as it lives.
pub struct DataLock(#[expect(dead_code, reason = "held, not read")] File);

impl DataLock {
    fn file(folders: &Folders) -> io::Result<File> {
        fs::create_dir_all(&folders.data)?;
        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folders.data.join("srp_offline.lock"))
    }

    /// Waits for whoever holds it.
    pub fn wait(folders: &Folders) -> io::Result<Self> {
        let file = Self::file(folders)?;
        file.lock()?;
        Ok(Self(file))
    }

    /// `None` while another holds it.
    pub fn try_take(folders: &Folders) -> io::Result<Option<Self>> {
        let file = Self::file(folders)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self(file))),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(error)) => Err(error),
        }
    }
}

/// How `sync` ended: its exit code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Synced {
    /// Nothing waits, or what waited was answered for (0).
    Done = 0,
    /// The real server could not be reached, or none was given (1).
    Unreachable = 1,
    /// Anything else, logged (2).
    Failed = 2,
}

/// `srp_offline sync`: every local account's waiting records to `real`.
/// Skipped while another `srp_offline` has the data (it syncs itself).
pub fn sync(folders: &Folders, real: Option<&Real>) -> Synced {
    let Some(real) = real else {
        log::info!("srp_offline sync: no real server given; nothing sent");
        return Synced::Unreachable;
    };
    let _lock = match DataLock::try_take(folders) {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            log::info!("srp_offline sync: another srp_offline has the data; skipped");
            return Synced::Done;
        }
        Err(error) => {
            log::error!("srp_offline sync: {}: {error}", folders.data.display());
            return Synced::Failed;
        }
    };
    if !folders.db().is_file() {
        log::info!("srp_offline sync: no offline account yet");
        return Synced::Done;
    }
    let journal = match Journal::open(&folders.db()) {
        Ok(journal) => journal,
        Err(error) => {
            log::error!("srp_offline sync: the journal: {error}");
            return Synced::Failed;
        }
    };
    match real.send_journal(&journal) {
        Ok(sent) => {
            log::info!(
                "srp_offline sync: {} account(s) answered for, {} failed",
                sent.answered,
                sent.failed
            );
            if sent.failed == 0 {
                Synced::Done
            } else {
                Synced::Failed
            }
        }
        Err(login_server::offline_sync::SyncError::Unreachable(error)) => {
            log::info!(
                "srp_offline sync: the real server {} cannot be reached: {error}",
                real.address
            );
            Synced::Unreachable
        }
        Err(error) => {
            log::warn!("srp_offline sync: {error}");
            Synced::Failed
        }
    }
}

/// `srp_offline serve`: the servers, until the standard input closes; then
/// everything is written and it returns. An error stops it before.
pub fn serve(folders: &Folders, real: Option<Real>) -> Result<(), String> {
    let _lock =
        DataLock::wait(folders).map_err(|error| format!("{}: {error}", folders.data.display()))?;
    let data = prepare(folders)?;
    crate::v026g::check_game_data(0, data)?;
    fn at(what: &str) -> impl Fn(session::persist::PersistError) -> String + use<'_> {
        move |error| format!("{what}: {error}")
    }
    let store = Arc::new(
        SessionStore::with_repository(
            session::DEFAULT_GATHER_WINDOW,
            Box::new(session::persist::open_in(&folders.data).map_err(at("the accounts"))?),
        )
        .map_err(at("the accounts"))?,
    );
    store.spawn_saver();
    let accounts = Arc::new(
        GameAccounts::with_repository(Box::new(
            SqliteGameRepository::open_in(&folders.data)
                .map_err(at("the 0.26g accounts"))?
                .without_history(),
        ))
        .map_err(at("the 0.26g accounts"))?,
    );
    store.restore_026g_names(&accounts);
    accounts.spawn_saver();
    let journal = Arc::new(Journal::open(&folders.db()).map_err(at("the journal"))?);

    let mut options = Options::from_env();
    options.login_bind = format!("{HOST}:{LOGIN_PORT}");
    options.login_public_host = HOST.to_owned();
    options.lobby.bind = format!("{HOST}:{LOBBY_PORT}");
    options.lobby.public_host = HOST.to_owned();
    options.match_bind = format!("{HOST}:{MATCH_PORT}");
    options.match_public_host = HOST.to_owned();
    options.sign_in_key = Ok(ServerKey::from_bytes(sign_in_cipher::OFFLINE_SECRET));
    options.bots = Vec::new();
    options.replays = None;
    options.voice = false;
    options.relays = Ok(udp_transport::relay::Relays::default());
    options.profile = Arc::new(Profile::Offline(Offline { journal, real }));
    log::info!("srp_offline: {:?}", options.profile);
    let stack = Stack::start(store.clone(), accounts.clone(), options).map_err(|error| {
        format!("the servers (is another srp_offline running, or a port of {LOGIN_PORT} to {MATCH_PORT} taken?): {error}")
    })?;
    log::info!(
        "srp_offline: ready: login TCP {}, lobby UDP {}, match UDP {}; it stops when its standard input closes",
        stack.login_addr,
        stack.lobby_addr,
        stack.match_addr
    );
    log::logger().flush();
    // The updater holds it open while the game runs.
    let closed = io::copy(&mut io::stdin().lock(), &mut io::sink());
    log::info!("srp_offline: standard input closed ({closed:?}); stopping, saving the accounts");
    stack.stop();
    accounts.flush();
    store.flush();
    log::info!("srp_offline: stopped");
    log::logger().flush();
    Ok(())
}

/// The server's game data and the bots' map files, made of the game folder's
/// own `resources.db` and its patches when there are none yet or those
/// files changed since (their names, sizes and times, [`Folders::made_of`]),
/// and the game data read as this process's.
pub fn prepare(
    folders: &Folders,
) -> Result<&'static survarium::v026g::game_data::GameData, String> {
    use resources_db::server::{PatchFile, archives_in, build, url_in};
    let (db, patches) = archives_in(&folders.game).map_err(|error| error.to_string())?;
    let made_of = made_of(std::iter::once(&db).chain(&patches))
        .map_err(|error| format!("{}: {error}", folders.game.display()))?;
    let fresh = fs::read_to_string(folders.made_of()).is_ok_and(|kept| kept == made_of)
        && folders.game_data().is_file();
    if !fresh {
        log::info!(
            "srp_offline: making the server's game data of {} and {} patch(es) (minutes)",
            db.display(),
            patches.len()
        );
        let _ = fs::remove_file(folders.made_of());
        // The data names the URLs the players' updater takes a patch from;
        // the offline server offers none.
        let patches: Vec<PatchFile> = patches
            .iter()
            .map(|path| PatchFile {
                path: path.clone(),
                urls: vec![url_in(
                    "http://127.0.0.1/offline",
                    &path.file_name().unwrap_or_default().to_string_lossy(),
                )],
            })
            .collect();
        let built = build(&db, &patches, None).map_err(|error| error.to_string())?;
        write_whole(&folders.game_data(), &built.bytes)?;
    }
    let data = survarium::v026g::game_data::init_from(&folders.game_data())
        .map_err(|error| error.to_string())?;
    if !fresh {
        dump_maps(folders, &db, &patches)?;
        write_whole(&folders.made_of(), made_of.as_bytes())?;
        log::info!("srp_offline: the game data and the bots' maps are made");
    }
    Ok(data)
}

/// The bots' maps' files (`mapdata-dump`'s) of every map played against bots, but those the updater downloaded from
/// the real server ([`BOT_DATA_LIST`]) whose SHA-256 and size are the listed ones: the built files downloaded with
/// them are keyed by those bytes, which the game folder's own files may not give again.
fn dump_maps(folders: &Folders, db: &Path, patches: &[PathBuf]) -> Result<(), String> {
    let mut projects: Vec<&str> = session::v026g::pvb::MAPS
        .iter()
        .filter_map(|&map| survarium::v026g::maps::map_mode(map))
        .map(|map| map.project)
        .collect();
    projects.sort_unstable();
    projects.dedup();
    let listed = downloaded(folders);
    projects.retain(|project| {
        let name = mapdata::format::file_name(project);
        let kept = listed.get(&name).is_some_and(|wanted| {
            sha256_of(&folders.mapdata().join(&name)).is_ok_and(|got| got == *wanted)
        });
        if kept {
            log::info!("srp_offline: {project}'s map file is the real server's (downloaded); kept");
        }
        !kept
    });
    if projects.is_empty() {
        return Ok(());
    }
    let layers: Vec<PathBuf> = std::iter::once(db.to_owned())
        .chain(patches.iter().cloned())
        .collect();
    let mut resources =
        mapdata::Resources::open_layers(&layers).map_err(|error| error.to_string())?;
    let materials = mapdata::Materials::load(&mut resources).map_err(|error| error.to_string())?;
    fs::create_dir_all(folders.mapdata())
        .map_err(|error| format!("{}: {error}", folders.mapdata().display()))?;
    for project in projects {
        let map = mapdata::MapData::load(&mut resources, &materials, project)
            .map_err(|error| format!("{project}: {error}"))?;
        let path = folders.mapdata().join(mapdata::format::file_name(project));
        map.write(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        log::info!("srp_offline: {project}'s map file made");
    }
    Ok(())
}

/// In `game\offline\mapdata\`: the list of the bots' data files the updater downloaded there, the real server's
/// `GET /bot-data` as it answered (`docs/notes/offline-mode.md`, "The bots' data").
pub const BOT_DATA_LIST: &str = "bot-data.txt";

/// The listed files ([`BOT_DATA_LIST`]) by their path, with their SHA-256 and size; none without the list. A line that
/// is not `<path> <64 lowercase hex> <size>` is skipped.
fn downloaded(folders: &Folders) -> HashMap<String, (String, u64)> {
    let Ok(list) = fs::read_to_string(folders.mapdata().join(BOT_DATA_LIST)) else {
        return HashMap::new();
    };
    list.lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            let (path, sha256, size) = (words.next()?, words.next()?, words.next()?.parse().ok()?);
            let hex = sha256.len() == 64
                && sha256.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
            (hex && words.next().is_none()).then(|| (path.to_owned(), (sha256.to_owned(), size)))
        })
        .collect()
}

/// The SHA-256 (lowercase hex) and the size of the file at `path`.
fn sha256_of(path: &Path) -> io::Result<(String, u64)> {
    use sha2::Digest;
    let mut file = File::open(path)?;
    let (mut hash, mut size, mut buffer) = (sha2::Sha256::new(), 0_u64, vec![0_u8; 1 << 20]);
    loop {
        match io::Read::read(&mut file, &mut buffer)? {
            0 => break,
            read => {
                hash.update(&buffer[..read]);
                size += read as u64;
            }
        }
    }
    let sha256 = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    Ok((sha256, size))
}

/// A line a file: its name, size and modification time.
fn made_of<'a>(files: impl Iterator<Item = &'a PathBuf>) -> io::Result<String> {
    let mut lines = String::new();
    for file in files {
        let metadata = fs::metadata(file)?;
        let modified = metadata
            .modified()?
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        lines += &format!(
            "{}\t{}\t{modified}\n",
            file.file_name().unwrap_or_default().to_string_lossy(),
            metadata.len()
        );
    }
    Ok(lines)
}

/// `bytes` at `path`, through a file beside it: never half a file.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let at = |error: io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(at)?;
    }
    let part = path.with_extension("part");
    fs::write(&part, bytes).map_err(at)?;
    fs::rename(&part, path).map_err(at)
}

/// The log of this run: `game\logs\srp_offline.<UTC start>.log`, every line
/// of every server; the newest [`LOGS_KEPT`] runs' files are kept.
pub fn start_log(folders: &Folders) -> io::Result<()> {
    let logs = folders.logs();
    fs::create_dir_all(&logs)?;
    let mut old: Vec<PathBuf> = fs::read_dir(&logs)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(LOG_PREFIX) && name.ends_with(".log"))
        })
        .collect();
    old.sort();
    for path in old.iter().rev().skip(LOGS_KEPT - 1) {
        let _ = fs::remove_file(path);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let path = logs.join(format!("{LOG_PREFIX}{}.log", utc_stamp(now)));
    let file = File::options().create(true).append(true).open(path)?;
    log::set_max_level(log::LevelFilter::Info);
    log::set_boxed_logger(Box::new(RunLog(Mutex::new(io::LineWriter::new(file)))))
        .map_err(io::Error::other)
}

const LOG_PREFIX: &str = "srp_offline.";
/// As many as the updater keeps of its own (`run_log::KEEP_RUNS`).
const LOGS_KEPT: usize = 100;

struct RunLog(Mutex<io::LineWriter<File>>);

impl log::Log for RunLog {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let mut file = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = writeln!(
            file,
            "{} {:5} {}: {}",
            utc_stamp(now.as_secs()),
            record.level(),
            record.target(),
            record.args()
        );
    }

    fn flush(&self) {
        let _ = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .flush();
    }
}

/// `YYYYMMDD-HHMMSS` of Unix seconds, UTC.
fn utc_stamp(seconds: u64) -> String {
    let (days, of_day) = (seconds / 86_400, seconds % 86_400);
    // Howard Hinnant's days-to-civil.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}
