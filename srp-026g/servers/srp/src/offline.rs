//! `srp_offline` (`docs/notes/offline-mode.md`): srp's servers on the
//! player's own computer, against bots, in an offline profile, and the sync
//! of their bot matches' rewards with the real server.
//!
//! - The game's folder is two above the program's (`game\binaries\x86\`);
//!   the data are in `game\offline\` ([`Folders`]), the log in `game\logs\`.
//! - [`serve`]: 127.0.0.1 only ([`LOGIN_PORT`] and the next two; no voice,
//!   no web page), the offline key of the sign-in cipher, the server game
//!   data and the bots' map files made of the game folder's own
//!   `resources.db` and patches ([`prepare`]), games of their newest
//!   patch's revision and later let in, until its standard input closes.
//! - [`sync`]: every local account's waiting records sent to the real server.
//! - [`range`]: one shooting range match (`crate::range_host`) from the setup the real server made, while the game
//!   stays online: the server's game data alone ([`range_game_data`]), no lock, no account, no bots' maps.
//!
//! One `srp_offline` at a time has the data: [`DataLock`]; `range` reads the game data beside it ([`range_game_data`]).

#![forbid(unsafe_code)]

use std::collections::HashSet;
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

mod checked;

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

    /// What the game data alone was made of, when `range` made it ([`range_game_data`]): never [`Self::made_of`],
    /// which says the bots' maps are made too.
    fn game_data_made_of(&self) -> PathBuf {
        self.data.join("made-of-game-data.txt")
    }

    /// Held while `range` makes the game data ([`range_game_data_in_place`]).
    fn game_data_lock(&self) -> PathBuf {
        self.data.join("server-game-data.lock")
    }

    /// The updater's folder, where it keeps its records ([`checked`]).
    fn updater(&self) -> PathBuf {
        self.game.join("binaries").join("x86")
    }

    fn logs(&self) -> PathBuf {
        self.game.join("logs")
    }

    /// The match server's folders here: the bots' maps in `mapdata\` and their built files in
    /// `mapdata\built\`; no snapshot and no recording kept of a match.
    fn match_folders(&self) -> match_server::v026g::Folders {
        match_server::v026g::Folders {
            mapdata: Some(match_server::v026g::Mapdata {
                dir: self.mapdata(),
                built: Some(self.mapdata().join("built")),
            }),
            snapshots: None,
            record: None,
        }
    }
}

/// The data's lock: one `srp_offline` at a time reads and writes `game\
/// offline` (a sync the launcher's PLAY started may run beside an offline
/// start). Held as long as it lives.
pub struct DataLock(#[expect(dead_code, reason = "held, not read")] File);

impl DataLock {
    fn file(folders: &Folders) -> io::Result<File> {
        lock_file(folders, &folders.data.join("srp_offline.lock"))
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

/// The lock file at `path` in `folders`' data, made if it is not there; not locked yet.
fn lock_file(folders: &Folders, path: &Path) -> io::Result<File> {
    fs::create_dir_all(&folders.data)?;
    File::options().create(true).truncate(false).write(true).open(path)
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
    // The one game that signs in is this folder's, whose files the data is
    // made of: it has the newest patch.
    let min_patch_revision = lobby_server::v026g::newest_patch_revision(data);
    crate::v026g::check_game_data(min_patch_revision, data)?;
    fn at(what: &str) -> impl Fn(session::persist::PersistError) -> String + use<'_> {
        move |error| format!("{what}: {error}")
    }
    let store = Arc::new(
        SessionStore::with_repository(
            session::DEFAULT_GATHER_WINDOW,
            Box::new(session::persist::open_offline_in(&folders.data).map_err(at("the accounts"))?),
        )
        .map_err(at("the accounts"))?,
    );
    store.spawn_saver();
    let accounts = Arc::new(
        GameAccounts::with_repository(Box::new(
            SqliteGameRepository::open_offline_in(&folders.data)
                .map_err(at("the 0.26g accounts"))?,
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
    options.lobby.min_patch_revision = min_patch_revision;
    options.match_bind = format!("{HOST}:{MATCH_PORT}");
    options.match_public_host = HOST.to_owned();
    options.sign_in_key = Ok(ServerKey::from_bytes(sign_in_cipher::OFFLINE_SECRET));
    options.bots = Vec::new();
    options.replays = None;
    options.voice = false;
    options.relays = Ok(udp_transport::relay::Relays::default());
    options.match_folders = folders.match_folders();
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
    // The updater's sign that its child is up: the one line this program writes to its standard output.
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "ready")
        .and_then(|()| stdout.flush())
        .map_err(|error| format!("standard output: {error}"))?;
    drop(stdout);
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
    use resources_db::server::archives_in;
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
        write_whole(&folders.game_data(), &built_game_data(folders, &db, &patches)?)?;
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

/// The server's game data made of `db` and `patches`, the archives of `folders`' game: its bytes. It names the sha256 of
/// each archive: the updater's where its record vouches for the file as it is now ([`checked`]), else the file is read
/// whole to hash it (21 GB in all, which a slow disk takes minutes for). The bytes are the same either way.
fn built_game_data(folders: &Folders, db: &Path, patches: &[PathBuf]) -> Result<Vec<u8>, String> {
    let records = checked::Checked::read(&folders.updater());
    let now = checked::now();
    game_data_of(db, patches, &|path| {
        let name = path.file_name()?.to_str()?;
        let sum = checked::Identity::of(path).and_then(|file| records.sum(name, &file, now));
        if sum.is_none() {
            log::info!("srp_offline: {name}: no record of the updater's vouches for it; read whole to hash it");
        }
        sum
    })
}

/// [`built_game_data`] with the archives' sums `known` gives.
fn game_data_of(
    db: &Path,
    patches: &[PathBuf],
    known: &resources_db::server::KnownSums<'_>,
) -> Result<Vec<u8>, String> {
    use resources_db::server::{PatchFile, build_knowing, url_in};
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
    let built = build_knowing(db, &patches, None, known).map_err(|error| error.to_string())?;
    Ok(built.bytes)
}

/// `srp_offline range`'s game data: as [`prepare`] makes and reads it, without the bots' maps and without the
/// [`DataLock`], which a running `serve` holds for as long as it runs.
pub fn range_game_data(
    folders: &Folders,
) -> Result<&'static survarium::v026g::game_data::GameData, String> {
    range_game_data_in_place(folders)?;
    survarium::v026g::game_data::init_from(&folders.game_data()).map_err(|error| error.to_string())
}

/// Makes the game data unless it is in place: `made-of.txt` ([`prepare`]'s) or `made-of-game-data.txt` (this
/// function's) names the game folder's files as they are now.
///
/// Safe beside a `serve` or another `range` that makes it at the same moment: each writes the data whole through a
/// file of its own and moves it into place, then its own record, so a reader finds the old data or a new one, never
/// half of one, and two builders of the same files write the same bytes. It never writes `made-of.txt`: a `serve`
/// after it still makes its bots' maps (and the game data again, once).
///
/// One `range` at a time makes it ([`Folders::game_data_lock`]): the updater leaves a host that is late to finish its
/// work alone, and the host of the next try waits for that one's data instead of starting from nothing beside it.
fn range_game_data_in_place(folders: &Folders) -> Result<(), String> {
    use resources_db::server::archives_in;
    let (db, patches) = archives_in(&folders.game).map_err(|error| error.to_string())?;
    let made_of = made_of(std::iter::once(&db).chain(&patches))
        .map_err(|error| format!("{}: {error}", folders.game.display()))?;
    let names_now = |record: PathBuf| fs::read_to_string(record).is_ok_and(|kept| kept == made_of);
    let in_place = || {
        folders.game_data().is_file()
            && (names_now(folders.made_of()) || names_now(folders.game_data_made_of()))
    };
    if in_place() {
        return Ok(());
    }
    let lock = lock_file(folders, &folders.game_data_lock()).and_then(|file| file.lock().map(|()| file));
    if let Err(error) = &lock {
        // Only the waiting is lost.
        log::warn!("srp_offline range: {}: {error}", folders.game_data_lock().display());
    }
    if in_place() {
        log::info!("srp_offline range: another range made the server's game data");
        return Ok(());
    }
    log::info!(
        "srp_offline range: making the server's game data of {} and {} patch(es)",
        db.display(),
        patches.len()
    );
    write_whole_alone(&folders.game_data(), &built_game_data(folders, &db, &patches)?)?;
    write_whole_alone(&folders.game_data_made_of(), made_of.as_bytes())?;
    log::info!("srp_offline range: the game data is made");
    Ok(())
}

/// `srp_offline range`: the setup at `setup` read and deleted, the game data ([`range_game_data`]), and its one match
/// hosted (`crate::range_host`): `ready <port>\n` to `ready`, and nothing else, then back when the match is over.
pub fn range(
    folders: &Folders,
    setup: &Path,
    ready: impl Write,
) -> Result<match_server::v026g::MatchEnd, crate::range_host::Failed> {
    use crate::range_host::{Failed, Host, NO_GAME};
    use session::v026g::range_setup::RangeSetup;
    let bytes = fs::read(setup).map_err(|error| Failed::Start(format!("{}: {error}", setup.display())))?;
    // Read once: it names the player's match session.
    if let Err(error) = fs::remove_file(setup) {
        log::warn!("srp_offline range: {} is not deleted: {error}", setup.display());
    }
    let setup =
        RangeSetup::decode(&bytes).map_err(|error| Failed::Start(format!("the setup: {error}")))?;
    let data = range_game_data(folders).map_err(Failed::Start)?;
    // The one game that connects is this folder's, whose files the data is made of: it has the newest patch.
    let revision = lobby_server::v026g::newest_patch_revision(data);
    let host = Host::bind(&setup).map_err(Failed::Start)?;
    host.serve(ready, revision, NO_GAME)
}

/// The bots' maps' files (`mapdata-dump`'s) of the maps played against bots whose file the updater's ledger
/// ([`LEDGER`]) lacks: a path the ledger names is the updater's, never written or deleted here.
fn dump_maps(folders: &Folders, db: &Path, patches: &[PathBuf]) -> Result<(), String> {
    let ledger_path = folders.mapdata().join(LEDGER);
    let ledger = match fs::read_to_string(&ledger_path) {
        Ok(ledger) => ledger,
        // Nothing downloaded yet.
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("{}: {error}", ledger_path.display())),
    };
    let projects = to_make(&ledger);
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

/// In `game\offline\mapdata\`: the updater's ledger of the bots' data files in place, `<path> <sha256> <size>` a line,
/// kept as each file lands, a line removed before its file is replaced (`docs/notes/offline-mode.md`, "The bots'
/// data").
pub const LEDGER: &str = "bot-data.txt";

/// The projects of the maps played against bots whose map file `ledger` ([`LEDGER`]) does not name.
fn to_make(ledger: &str) -> Vec<&'static str> {
    let placed: HashSet<&str> = ledger
        .lines()
        .filter_map(|line| line.split(' ').next())
        .collect();
    session::v026g::pvb::bot_projects()
        .into_iter()
        .filter(|project| !placed.contains(mapdata::format::file_name(project).as_str()))
        .collect()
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

/// [`write_whole`] through a file of this process's own (`<name>.<process id>.part`): never half a file, and never one
/// another process writes at the same moment.
fn write_whole_alone(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let at = |error: io::Error| format!("{}: {error}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(at)?;
    }
    let part = path.with_extension(format!("{}.part", std::process::id()));
    let written = fs::write(&part, bytes).and_then(|()| fs::rename(&part, path));
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written.map_err(at)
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::*;

    /// A game's folder of its own with a `resources.db` and a patch, removed after.
    struct Game(Folders);

    impl Game {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("srp-offline-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            let game = Self(Folders::of_game(path));
            game.archive("resources.db", "stock");
            game.archive("resources.db.patch_97", "patched");
            game
        }

        fn archive(&self, name: &str, item: &str) {
            let files = BTreeMap::from([("gameplay/items/item.options".to_owned(), item.as_bytes().to_vec())]);
            fs::write(self.0.game.join(name), resources_db::write::write(&files).unwrap()).unwrap();
        }

        fn data(&self) -> Vec<u8> {
            fs::read(self.0.game_data()).unwrap()
        }
    }

    impl Drop for Game {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.game);
        }
    }

    #[test]
    fn a_range_makes_the_game_data_once_and_again_when_an_archive_changed() {
        let game = Game::new("range-data");
        range_game_data_in_place(&game.0).unwrap();
        let made = game.data();
        let (db, patches) = resources_db::server::archives_in(&game.0.game).unwrap();
        assert_eq!(patches.len(), 1);
        assert_eq!(made, game_data_of(&db, &patches, &|_| None).unwrap());
        // In place: not made again.
        fs::write(game.0.game_data(), b"kept").unwrap();
        range_game_data_in_place(&game.0).unwrap();
        assert_eq!(game.data(), b"kept");
        game.archive("resources.db.patch_97", "patched again");
        range_game_data_in_place(&game.0).unwrap();
        assert_ne!(game.data(), made);
        assert!(!game.0.made_of().exists(), "serve's record is serve's");
    }

    /// The host of a second try waits for the first one's work and takes it.
    #[test]
    fn a_range_waits_for_the_one_that_makes_the_game_data_and_takes_it() {
        let game = Game::new("range-waits");
        let folders = &game.0;
        let first = lock_file(folders, &folders.game_data_lock()).unwrap();
        first.lock().unwrap();
        thread::scope(|scope| {
            let (done, over) = mpsc::channel();
            scope.spawn(move || done.send(range_game_data_in_place(folders)));
            assert!(over.recv_timeout(Duration::from_millis(300)).is_err(), "it waits");
            let (db, patches) = resources_db::server::archives_in(&folders.game).unwrap();
            write_whole_alone(&folders.game_data(), b"the first one's").unwrap();
            let files = made_of(std::iter::once(&db).chain(&patches)).unwrap();
            write_whole_alone(&folders.game_data_made_of(), files.as_bytes()).unwrap();
            drop(first);
            assert_eq!(over.recv_timeout(Duration::from_secs(20)), Ok(Ok(())));
        });
        assert_eq!(game.data(), b"the first one's");
    }

    /// The map files the updater's ledger names are its own: only the others are made.
    #[test]
    fn only_the_map_files_the_ledger_lacks_are_made() {
        let all = to_make("");
        let stock: Vec<_> = all.iter().filter(|project| project.starts_with("level_")).collect();
        // The stock test dictionary supplies Batteries, timed batteries and Team Deathmatch.
        for level in 1..=8 {
            for mode in [2, 3, 4] {
                let day = format!("level_{level:02}/day_{mode}");
                assert!(stock.iter().any(|&&project| project == day), "missing {day}");
            }
        }
        assert!(stock.iter().all(|project| project.contains("/day_")));
        let ledger = format!(
            "built/grid-0123456789abcdef.bin {} 10\n{} {} 9\n",
            "ab".repeat(32),
            mapdata::format::file_name(all[0]),
            "cd".repeat(32)
        );
        assert_eq!(to_make(&ledger), all[1..]);
    }
}
