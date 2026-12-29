//! The maps the server's bots path on (`SRP_MAPDATA_DIR`,
//! `docs/notes/player_bots_mapdata.md` §6): one [`mapdata::World`] and its
//! [`TacticsBase`] per project, built from `<dir>/<project>.mapdata` (the
//! file `mapdata-dump` writes) on a thread of its own. A build takes
//! 18-47 s on a PC with today's grid rules (the owner's 14 matches' logs,
//! 2026-11-08; a read of its built files 1.4-2.4 s), and the one core of
//! the players' host is slower; the match loop is one thread, so a caller never waits: it
//! asks early ([`Maps::request`]) and looks again each tick
//! ([`Maps::get`]) until the map is [`MapState::Ready`].
//!
//! Every match on a map shares its world and its tactics (for the default
//! hazard margin; a match tuned with another builds its own tactics on the
//! shared world). Projects built from the same geometry (the weather
//! variants of most levels: 72 projects, 29 walk grids, 30 sight trees)
//! share one grid and one tree: they are found by the key of what they are
//! built from ([`mapdata::grid_key`], [`mapdata::sight_key`]), which builds
//! the same every time. The maps' meshes are dropped once the grid and the
//! tree are built: nothing reads them later.
//!
//! A grid or tree built is written to `<dir>/built/` (`SRP_MAPDATA_BUILT`)
//! by its key
//! (`mapdata::built`), and read from there the next time instead of built:
//! a tenth of the time, and no build peak. A file is checked index by index
//! and by its digest, so it answers as the build would; one that fails is
//! reported, built again and written over. The files are made by the
//! server itself, on the host, from the same `.mapdata` files.
//!
//! A world holds 63-149 MB (a build peaks near twice that) and the 0.26g
//! host has under 1 GB, so the store keeps only the last [`KEEP`] used
//! (`SRP_MAPDATA_KEEP`) and builds one map at a time. A match holds its
//! map by its `Arc`; one dropped from the store while a match still has
//! it is taken back without a new build. A file that is missing or fails
//! to load, a load that panics too, is reported once and stays absent until
//! the server restarts.
//!
//! At most [`AT_ONCE`] maps are in memory (`SRP_MAPDATA_AT_ONCE`; the host
//! has room for one: `player_bots_mapdata.md`, "On host-like limits"). A
//! match on a map in memory has it at once. One that needs another map
//! while the maps in memory are all held by matches (or loading) waits
//! ([`MapState::Waiting`]): its bots run the stage 0 script, as while a
//! map loads, and take the map when it is loaded. A map no match holds is
//! dropped to make room, and the memory it freed handed back.

mod build_map;
mod prebuilt;
mod relabel;

use std::collections::HashMap;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread::ThreadId;

use mapdata::grid::memo::{Memo, Mode};
use mapdata::{RayTree, WalkGrid, World};

use super::tactics::TacticsBase;
use super::tuning::{GridTuning, Tuning};
#[cfg(test)]
use crate::v026g::tests::scratch::ScratchDir;
use crate::v026g::server::panic_message;

use build_map::BuildFail;
pub use build_map::Made;
pub use build_map::Source;
use build_map::build;
use build_map::grid_key;
use build_map::log_removed_floors;
use build_map::read_map;
pub(super) use prebuilt::Prebuilt;
pub use prebuilt::ReuseCount;
pub use prebuilt::Reused;
#[cfg(test)]
use prebuilt::prebuild;
pub(super) use prebuilt::prebuild_at_once;
pub use prebuilt::reuse_built;
pub use relabel::FolderAt;
pub use relabel::Relabel;
#[cfg(test)]
use relabel::RelabelMap;
pub use relabel::Relabelled;
#[cfg(test)]
use relabel::relabel_built;
pub use relabel::relabel_checked;
pub use relabel::relabel_plan;

/// How many built maps the store keeps by default, beyond those running
/// matches hold. With 72 projects the next match is rarely on the last
/// map, and a rebuild costs 0.3-0.8 s off the match thread.
pub const KEEP: usize = 1;

/// How many maps may be in memory at once by default, held by matches,
/// loading or kept.
pub const AT_ONCE: usize = 1;

/// Lowers the map-loader thread's scheduling priority on Linux (nice 10) so reading
/// and decompressing 70–145 MB map files never starves live PvP or bot matches.
fn lower_loader_priority() {
    #[cfg(all(target_os = "linux", not(test)))]
    {
        // SAFETY: `gettid` and `setpriority` take plain integer arguments; on Linux
        // `PRIO_PROCESS` with a thread id adjusts that thread's nice value alone.
        let set = unsafe {
            let thread = libc::syscall(libc::SYS_gettid);
            libc::setpriority(libc::PRIO_PROCESS, thread as libc::id_t, 10)
        };
        if set != 0 {
            log::warn!(
                "Bot maps: loader thread priority not lowered: {}",
                std::io::Error::last_os_error()
            );
        }
    }
}

/// The folder under `SRP_MAPDATA_DIR` of the built grids and trees.
pub(crate) const BUILT_DIR: &str = "built";

/// How a map's load thread shares the processor with the server's other work.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Priority {
    /// Behind it ([`lower_loader_priority`]): matches go on beside the load.
    Lowered,
    /// Beside it: players wait for this map before their match begins.
    Normal,
}

/// Where one project's map stands.
#[derive(Clone)]
pub(crate) enum MapState {
    /// No world for this project: no directory set, no file, or the load
    /// failed. The reason is for the log.
    Absent(String),
    /// Being built; look again later.
    Loading,
    /// Not loaded while the maps in memory are held by other matches
    /// ([`AT_ONCE`]); look again later. The reason is for the log.
    Waiting(String),
    /// Its world and its tactics for the default hazard margin.
    Ready(Arc<TacticsBase>),
    /// A built file of it is not there (or refused) and the store builds nothing at load ([`AtLoad::Refuse`]): its bots run
    /// the stage 0 script. The reason names the file and its key, for the log's ERROR line.
    NotPrebuilt(Unbuilt),
}

/// [A197] Why a map's built file could not be read, on a store that builds nothing at load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unbuilt {
    /// No built folder (`SRP_MAPDATA_BUILT=off`) for this file.
    NoFolder { file: String },
    /// The file is not there (its name is its key): a release without it, a key that changed, or removed; `others` says
    /// what the folder holds of its kind.
    Missing { path: PathBuf, others: String },
    /// The file is there and was refused (a bad copy, another version or key inside).
    Refused { path: PathBuf, why: String },
}

impl fmt::Display for Unbuilt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFolder { file } => write!(f, "no built folder (SRP_MAPDATA_BUILT=off) for its {file}"),
            Self::Missing { path, others } => write!(f, "its built file {} is not there (the key it wants); {others}", path.display()),
            Self::Refused { path, why } => write!(f, "its built file {} was refused ({why})", path.display()),
        }
    }
}

impl Unbuilt {
    /// What a match that asked for the map knows of it, the lobby having found its files there before the Play
    /// (`lobby_server::v026g::pvb::MapFiles`): only facts.
    pub(crate) fn after_the_lobby(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "files removed after the lobby check",
            Self::Refused { .. } => "a built file the lobby found there was refused",
            Self::NoFolder { .. } => "no built folder",
        }
    }
}

/// [A197] What a store does when a map's built file is not there, or is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtLoad {
    /// Builds it here and writes it: the pre-build (`srp-build-maps`), tests, and a local server that asks for it
    /// (`SRP_BOT_MAPS_BUILD_AT_LOAD=on`).
    Build,
    /// Builds nothing: the map is [`MapState::NotPrebuilt`]. The server's default: a build on the live host's one core takes
    /// hours beside the human matches.
    Refuse,
}

impl AtLoad {
    /// The environment setting a server builds at load with.
    pub(crate) const ENV: &str = "SRP_BOT_MAPS_BUILD_AT_LOAD";

    /// From [`Self::ENV`]'s value: `on` builds; unset, empty or `off` refuses; anything else is an error.
    pub(crate) fn parse(value: Option<&str>) -> Result<Self, String> {
        match value.map(str::trim) {
            None | Some("") => Ok(Self::Refuse),
            Some(v) if v.eq_ignore_ascii_case("off") => Ok(Self::Refuse),
            Some(v) if v.eq_ignore_ascii_case("on") => Ok(Self::Build),
            Some(v) => Err(format!("{}={v}: on or off", Self::ENV)),
        }
    }
}

/// [incremental grids] The grid build's job memo of a pre-build (`srp-build-maps`, [`GridMemo::from_env`]): each memo site of
/// the build ([`mapdata::grid::memo`]) takes the results of its jobs whose keys a build before stored, and runs only the rest. The
/// segments are under `<dir>/<world>/`, a folder for each world's global inputs ([`World::memo_global`]: the walker triangles,
/// the map file, the body but its fastest walk cap), the bench's layout (`SRP_BENCH_GRID_MEMO`, `<cache>/memo/<world>/`), so
/// either's folder serves the other. The server's own store never has one: it builds nothing at load, and a test's or a local
/// server's build at load is a full build.
#[derive(Clone, Debug, PartialEq)]
pub struct GridMemo {
    /// Never [`Mode::Off`] ([`GridMemo::new`]).
    mode: Mode,
    dir: PathBuf,
}

impl GridMemo {
    /// The mode's setting ([`Mode::parse`]: `off`, `use`, `verify=<share 0..1>`, `write-only`).
    pub const MODE_ENV: &str = "SRP_GRID_MEMO";
    /// The memo's folder, kept from build to build.
    const DIR_ENV: &str = "SRP_GRID_MEMO_DIR";

    /// The memo in `dir`; none for [`Mode::Off`].
    fn new(mode: Mode, dir: PathBuf) -> Option<Self> {
        (mode != Mode::Off).then_some(Self { mode, dir })
    }

    /// From [`Self::MODE_ENV`] and [`Self::DIR_ENV`]: none when the mode is unset, empty or `off`; a mode other than off needs
    /// the folder.
    pub fn from_env() -> Result<Option<Self>, String> {
        let mode = Mode::parse(&std::env::var(Self::MODE_ENV).unwrap_or_default())?;
        if mode == Mode::Off {
            return Ok(None);
        }
        let dir = std::env::var_os(Self::DIR_ENV)
            .filter(|dir| !dir.is_empty())
            .ok_or_else(|| format!("{}={mode:?} needs {}, the memo's folder", Self::MODE_ENV, Self::DIR_ENV))?;
        Ok(Self::new(mode, dir.into()))
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The memo of the world whose global inputs are `global`.
    fn memo(&self, global: u128) -> Memo {
        Memo::new(self.mode, self.folder(global), global)
    }

    fn folder(&self, global: u128) -> PathBuf {
        self.dir.join(mapdata::source::short(global))
    }
}

/// [incremental grids] What a map's grid build took from its memo ([`GridMemo`], [`Maps::memo_run`]).
#[derive(Clone, Debug, PartialEq)]
pub struct MemoRun {
    /// The world's folder of the memo.
    pub folder: PathBuf,
    /// The jobs of every memo site, those taken from the memo, those run (and stored), and the hits run again and found equal.
    pub items: usize,
    pub hits: usize,
    pub misses: usize,
    pub verified: usize,
    /// Stored results that did not read back: run as misses (a key that misses an input?).
    pub errors: usize,
    /// Its table, one line a site ([`Memo::table`]).
    pub table: String,
}

impl MemoRun {
    fn of(memo: &Memo, folder: PathBuf) -> Self {
        let sum = |f: fn(&mapdata::grid::memo::SiteStats) -> usize| memo.stats.iter().map(f).sum();
        Self {
            folder,
            items: sum(|s| s.items),
            hits: sum(|s| s.hits),
            misses: sum(|s| s.misses),
            verified: sum(|s| s.verified),
            errors: sum(|s| s.errors),
            table: memo.table(),
        }
    }
}

impl fmt::Debug for MapState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent(reason) => f.debug_tuple("Absent").field(reason).finish(),
            Self::Loading => f.write_str("Loading"),
            Self::Waiting(reason) => f.debug_tuple("Waiting").field(reason).finish(),
            Self::Ready(base) => write!(f, "Ready({})", base.world.map.project),
            Self::NotPrebuilt(reason) => f.debug_tuple("NotPrebuilt").field(reason).finish(),
        }
    }
}

/// Where each build thread is: a match whose players wait for its map says so in its log, and a test of a build that does not
/// finish names the step it is in.
mod stage {
    #[cfg(test)]
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::thread::ThreadId;
    use std::time::{Duration, Instant};

    type Where = HashMap<ThreadId, (&'static str, &'static str, Instant)>;
    static NOW: Mutex<Option<Where>> = Mutex::new(None);
    #[cfg(test)]
    thread_local! {
        /// The step this build thread panics at.
        static PANIC_AT: Cell<Option<&'static str>> = const { Cell::new(None) };
    }

    #[cfg(test)]
    pub(super) fn panic_at(step: Option<&'static str>) {
        PANIC_AT.set(step);
    }

    fn put(step: Option<&'static str>, detail: &'static str) {
        let mut now = NOW.lock().unwrap_or_else(|p| p.into_inner());
        let id = std::thread::current().id();
        let step = step.unwrap_or_else(|| now.as_ref().and_then(|w| w.get(&id)).map_or("", |s| s.0));
        now.get_or_insert_with(HashMap::new).insert(id, (step, detail, Instant::now()));
    }

    /// The build thread begins `step`.
    pub(super) fn set(step: &'static str) {
        put(Some(step), "");
        #[cfg(test)]
        assert_ne!(PANIC_AT.get(), Some(step), "a test's panic");
    }

    /// The build thread has ended.
    pub(super) fn done() {
        if let Some(now) = NOW.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            now.remove(&std::thread::current().id());
        }
    }

    /// It is in `detail` of its step (reading, building or writing a built file).
    pub(super) fn detail(detail: &'static str) {
        put(None, detail);
    }

    /// The step a thread was last in, the detail and how long ago it began it.
    pub(super) fn of(id: ThreadId) -> Option<(&'static str, &'static str, Duration)> {
        let now = NOW.lock().unwrap_or_else(|p| p.into_inner());
        now.as_ref()?.get(&id).map(|(step, detail, since)| (*step, *detail, since.elapsed()))
    }
}

/// What a store's grids are made with, from the server's tuning (`SRP_BOT_TUNING`, read once at its start), which every match of
/// the server runs on: a grid is the map's, shared by every match on it.
#[derive(Clone)]
pub(crate) struct GridRules {
    /// The grids' body.
    tuning: GridTuning,
    /// Whether the grids get their table of wall clearances ([`Tuning::needs_wall_clearance`]).
    wall_clearance: bool,
    /// The support their table of open sides is made for, if they get one ([`Tuning::needs_open_sides`]).
    open_sides: Option<f32>,
}

impl GridRules {
    pub(crate) fn of(tuning: &Tuning) -> Self {
        Self { tuning: tuning.grid.clone(), wall_clearance: tuning.needs_wall_clearance(), open_sides: tuning.needs_open_sides() }
    }
}

/// The store of built maps, shared by every match of the server.
pub struct Maps {
    dir: Option<PathBuf>,
    /// Where built grids, trees and tactics are kept; `None`: built at
    /// each load.
    built: Option<PathBuf>,
    keep: usize,
    /// What its grids are made with.
    rules: GridRules,
    /// At most this many maps in memory ([`AT_ONCE`]).
    at_once: usize,
    /// What it does when a built file is not there ([`AtLoad`]).
    at_load: AtLoad,
    /// [incremental grids] The grid build's job memo: a pre-build's ([`Maps::configured_with_memo`]); none for the server.
    grid_memo: Option<GridMemo>,
    cache: Arc<Mutex<Cache>>,
    /// Held by the build under way: one at a time, for memory and the one
    /// core of the host.
    builds: Arc<Mutex<()>>,
    /// The build threads, to say in a test what one that does not finish is doing.
    #[cfg(test)]
    builders: Mutex<HashMap<String, std::thread::JoinHandle<()>>>,
    /// The step the next load panics at ([`Self::panic_in_the_next_load`]).
    #[cfg(test)]
    panic_at: Mutex<Option<&'static str>>,
    /// The folder a test wrote this store's maps into: it goes with the store.
    #[cfg(test)]
    scratch: Option<ScratchDir>,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<String, Entry>,
    /// By project: the thread of the latest load of it.
    readers: HashMap<String, ThreadId>,
    /// Counts uses, for the least recently used.
    clock: u64,
    /// Every grid and tree built, by the key of what it is built from,
    /// while something holds it.
    grids: HashMap<u64, Weak<WalkGrid>>,
    sights: HashMap<u64, Weak<RayTree>>,
    /// By project: how the build that made its map made it (a map taken back from the dropped is that build's).
    made: HashMap<String, Made>,
    /// [NV3] The links dead in earlier matches on each map, by the key of its tactics (`TacticsBase::key`: its map file, grid
    /// and marking), kept for the server's life however often the map's base is dropped and made again: every base made for
    /// the key gets the same list (`TacticsBase::keep_dead_links`). At most one a map, of `dead_links::MAP_DEAD_LINKS_MAX`
    /// entries.
    dead_links: HashMap<u64, super::dead_links::MapList>,
    /// By project: what its grid's build took from the job memo, when it built the grid with one ([`GridMemo`]).
    memo: HashMap<String, MemoRun>,
}

enum Entry {
    /// Since the use of the store ([`Cache::clock`]) that began it: this load and no later one of the map ([`LoadingEntry`]).
    Loading { since: u64 },
    Ready {
        base: Arc<TacticsBase>,
        used: u64,
    },
    /// Dropped from the store; a match may still hold it (its tactics, or
    /// only its world when it built tactics of its own).
    Dropped(Weak<TacticsBase>, Weak<World>),
    Failed(String),
    /// [`MapState::NotPrebuilt`].
    NotPrebuilt(Unbuilt),
}

impl Maps {
    /// A store loading from `dir`; `None`: every project is absent. Its grids are the code defaults': for tests; the
    /// server's store is [`Maps::configured`] with the loaded tuning's.
    #[cfg(test)]
    pub(crate) fn new(dir: Option<PathBuf>) -> Arc<Self> {
        let built = dir.as_ref().map(|dir| dir.join(BUILT_DIR));
        Self::configured(dir, KEEP, AT_ONCE, built, GridTuning::default())
    }

    /// As [`Maps::new`], keeping `keep` maps (at least one), with no bound
    /// on the maps in memory at once.
    #[cfg(test)]
    fn with_keep(dir: Option<PathBuf>, keep: usize) -> Arc<Self> {
        let built = dir.as_ref().map(|dir| dir.join(BUILT_DIR));
        Self::configured(dir, keep, usize::MAX, built, GridTuning::default())
    }

    /// As [`Maps::with_keep`], at most `at_once` maps in memory (at least
    /// one), the built files in `built` (none: built at each load), the grids made as `grid` says.
    #[cfg(test)]
    pub(super) fn configured(
        dir: Option<PathBuf>,
        keep: usize,
        at_once: usize,
        built: Option<PathBuf>,
        grid: GridTuning,
    ) -> Arc<Self> {
        let rules = GridRules { tuning: grid, wall_clearance: false, open_sides: None };
        Self::configured_for(dir, keep, at_once, built, rules, AtLoad::Build)
    }

    /// [`Maps::configured`], with the grids' tables `rules` asks for (the server derives them from its tuning: [`GridRules::of`]),
    /// and doing `at_load` when a built file is not there.
    #[cfg(test)]
    pub(super) fn configured_for(
        dir: Option<PathBuf>,
        keep: usize,
        at_once: usize,
        built: Option<PathBuf>,
        rules: GridRules,
        at_load: AtLoad,
    ) -> Arc<Self> {
        Self::configured_with_memo(dir, keep, at_once, built, rules, at_load, None)
    }

    /// [`Maps::configured_for`] whose grid builds take their jobs from `grid_memo` where it has them ([`GridMemo`]): the
    /// pre-build's store (`srp-build-maps`). Its grids are the full build's, byte for byte (`mapdata::grid::memo`).
    pub(crate) fn configured_with_memo(
        dir: Option<PathBuf>,
        keep: usize,
        at_once: usize,
        built: Option<PathBuf>,
        rules: GridRules,
        at_load: AtLoad,
        grid_memo: Option<GridMemo>,
    ) -> Arc<Self> {
        Arc::new(Self {
            dir,
            built,
            at_load,
            grid_memo,
            rules,
            keep: keep.max(1),
            at_once: at_once.max(1),
            cache: Arc::default(),
            builds: Arc::default(),
            #[cfg(test)]
            builders: Mutex::default(),
            #[cfg(test)]
            panic_at: Mutex::default(),
            #[cfg(test)]
            scratch: None,
        })
    }

    /// As [`Maps::new`] over the maps written into `scratch`, which the store then owns.
    #[cfg(test)]
    pub(in crate::v026g) fn in_scratch(scratch: ScratchDir) -> Arc<Self> {
        let mut maps = Self::new(Some(scratch.path().to_path_buf()));
        Arc::get_mut(&mut maps).expect("a new store has one holder").scratch = Some(scratch);
        maps
    }

    /// Removes the folder of [`Self::in_scratch`] now: for a store that no test ever drops, whose map is loaded (a loaded
    /// map is not read again). Only its first holder can.
    #[cfg(test)]
    pub(in crate::v026g) fn remove_scratch(store: &mut Arc<Self>) {
        Arc::get_mut(store).expect("nobody else holds the store yet").scratch = None;
    }

    /// The next map this store loads panics as it begins `step` ([`stage::set`]).
    #[cfg(test)]
    pub(in crate::v026g) fn panic_in_the_next_load(&self, step: &'static str) {
        *self.panic_at.lock().unwrap_or_else(|p| p.into_inner()) = Some(step);
    }

    pub(crate) fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// The names of the files `project`'s grid, sight tree and tactics are read from in the built folder
    /// ([`mapdata::built`]), by the keys this store's build computes ([`build`]), with nothing built: what a pre-built folder
    /// must hold for the store to read the map instead of building it (`srp-build-maps --files`, `release/build-server`).
    pub fn built_file_names(&self, project: &str) -> Result<[String; 3], String> {
        let dir = self.dir.as_ref().ok_or("no mapdata folder")?;
        let (map, map_file) = read_map(&dir.join(mapdata::format::file_name(project)))?;
        let grid_key = grid_key(&map, &map.walker_triangles(), map_file, &self.rules.tuning);
        let sight_key = map.bullet_mesh().key();
        let tactics_key = TacticsBase::key(map_file, grid_key, Self::marking());
        Ok([
            mapdata::built::grid_file_name(grid_key),
            mapdata::built::sight_file_name(sight_key),
            mapdata::built::tactics_file_name(tactics_key),
        ])
    }

    /// [map keys] The names [`Self::built_file_names`] gave before the builder's source left the grid key: 026g-rev86's
    /// formula ([`World::map_grid_key_algo2`] with `src_grid`, the source digest of the build that made the files), for this
    /// store's inputs, tuning and rules. Only for [`relabel_plan`], which takes `src_grid` only when it is this binary's.
    fn built_file_names_algo2(&self, project: &str, src_grid: u128) -> Result<[String; 3], String> {
        let dir = self.dir.as_ref().ok_or("no mapdata folder")?;
        let (map, map_file) = read_map(&dir.join(mapdata::format::file_name(project)))?;
        let body = self.rules.tuning.body();
        let grid_key = World::map_grid_key_algo2(&map, &map.walker_triangles(), map_file, mapdata::CELL, body, src_grid);
        let sight_key = map.bullet_mesh().key();
        let tactics_key = TacticsBase::key(map_file, grid_key, Self::marking());
        Ok([
            mapdata::built::grid_file_name(grid_key),
            mapdata::built::sight_file_name(sight_key),
            mapdata::built::tactics_file_name(tactics_key),
        ])
    }

    /// [map keys] `project`'s grid and sight tree read from `built` as the server reads them (by the keys this store
    /// computes, each file checked by its key and its own digest, index by index), nothing built: their digests. The tactics
    /// are not read: a relabel leaves them to the build ([`relabel_checked`]).
    fn read_built_grid_sight(&self, project: &str, built: &Path) -> Result<[u64; 2], String> {
        let dir = self.dir.as_ref().ok_or("no mapdata folder")?;
        let (map, map_file) = read_map(&dir.join(mapdata::format::file_name(project)))?;
        let grid_key = grid_key(&map, &map.walker_triangles(), map_file, &self.rules.tuning);
        let sight_key = map.bullet_mesh().key();
        let grid_path = built.join(mapdata::built::grid_file_name(grid_key));
        let grid = WalkGrid::read(&grid_path, grid_key, self.rules.tuning.body()).map_err(|why| format!("{}: {why}", grid_path.display()))?;
        let sight_path = built.join(mapdata::built::sight_file_name(sight_key));
        let sight = RayTree::read(&sight_path, sight_key).map_err(|why| format!("{}: {why}", sight_path.display()))?;
        Ok([grid.digest(), sight.digest()])
    }

    /// How `project`'s map was made by the build that made it, once one has.
    fn made(&self, project: &str) -> Option<Made> {
        lock(&self.cache).made.get(project).copied()
    }

    /// What the build of `project`'s grid took from the job memo, once one built it with the memo ([`GridMemo`]).
    fn memo_run(&self, project: &str) -> Option<MemoRun> {
        lock(&self.cache).memo.get(project).cloned()
    }

    /// The hazard marking the shared tactics are built for: the tuning's
    /// default. A match tuned otherwise builds its own.
    pub fn marking() -> super::hazards::Marking {
        super::hazards::Marking::of(&Tuning::default().hazard)
    }

    /// [maps in parallel] The bytes of `project`'s map file (0 with none): how long its build takes beside the others'
    /// ([`prebuild_at_once`] starts the largest first).
    fn map_file_bytes(&self, project: &str) -> u64 {
        let path = self.dir.as_ref().map(|dir| dir.join(mapdata::format::file_name(project)));
        path.and_then(|path| path.metadata().ok()).map_or(0, |file| file.len())
    }

    /// Starts building `project`'s map (`level_01/day_4`) unless it is
    /// built, being built or known to be absent.
    pub(crate) fn request(&self, project: &str) {
        self.get(project);
    }

    /// What the load of `project`'s map that is under way is doing, and for how long. None: no load of it runs.
    pub(crate) fn reading(&self, project: &str) -> Option<String> {
        let thread = *lock(&self.cache).readers.get(project)?;
        let (step, detail, for_so_long) = stage::of(thread)?;
        let detail = if detail.is_empty() { String::new() } else { format!(" ({detail})") };
        Some(format!("{step}{detail}, {:.0} s so far", for_so_long.as_secs_f32()))
    }

    /// Where `project`'s map stands; starts building it as
    /// [`Maps::request`] does. Never blocks on a build.
    pub(crate) fn get(&self, project: &str) -> MapState {
        self.get_at(project, Priority::Lowered)
    }

    /// [`Maps::get`] for a map that players wait to play on: a load that starts now is not put behind the server's other work.
    pub(crate) fn get_awaited(&self, project: &str) -> MapState {
        self.get_at(project, Priority::Normal)
    }

    fn get_at(&self, project: &str, priority: Priority) -> MapState {
        let Some(dir) = &self.dir else {
            return MapState::Absent("SRP_MAPDATA_DIR is not set".into());
        };
        let mut cache = lock(&self.cache);
        cache.clock += 1;
        let clock = cache.clock;
        let revived = match cache.entries.get_mut(project) {
            Some(Entry::Loading { .. }) => return MapState::Loading,
            Some(Entry::Failed(reason)) => return MapState::Absent(reason.clone()),
            // Not kept: files put in since are read at the next ask (the lobby checks them live too).
            Some(Entry::NotPrebuilt(reason)) => {
                let reason = reason.clone();
                cache.entries.remove(project);
                return MapState::NotPrebuilt(reason);
            }
            Some(Entry::Ready { base, used }) => {
                *used = clock;
                return MapState::Ready(base.clone());
            }
            Some(Entry::Dropped(base, _)) => base.upgrade(),
            None => None,
        };
        if let Some(base) = revived {
            cache.insert_ready(project, base.clone(), self.keep);
            return MapState::Ready(base);
        }
        // A new map in memory: only with room for it.
        let held = cache.held_except(project);
        if held.len() >= self.at_once {
            return MapState::Waiting(format!(
                "{} in use; at most {} bots' map{} at once",
                held.join(", "),
                self.at_once,
                if self.at_once == 1 { "" } else { "s" }
            ));
        }
        if cache.drop_idle(project, self.at_once - held.len() - 1) {
            // What the dropped maps freed back to the system before the
            // next is read.
            mapdata::trim_freed_memory();
        }
        let path = dir.join(mapdata::format::file_name(project));
        if !path.is_file() {
            let reason = format!("no map file {}", path.display());
            log::warn!("Bot map {project}: {reason}; bots on it keep their script");
            cache
                .entries
                .insert(project.to_owned(), Entry::Failed(reason.clone()));
            return MapState::Absent(reason);
        }
        cache.entries.insert(project.to_owned(), Entry::Loading { since: clock });
        drop(cache);
        self.spawn_build(project, path, clock, priority);
        MapState::Loading
    }

    fn spawn_build(&self, project: &str, path: PathBuf, since: u64, priority: Priority) {
        let (cache, builds) = (self.cache.clone(), self.builds.clone());
        let (keep, name) = (self.keep, project.to_owned());
        let (built, rules, at_load, grid_memo) = (self.built.clone(), self.rules.clone(), self.at_load, self.grid_memo.clone());
        let entry = LoadingEntry { cache: self.cache.clone(), name: project.to_owned(), since };
        #[cfg(test)]
        let panic_at = self.panic_at.lock().unwrap_or_else(|p| p.into_inner()).take();
        #[cfg(feature = "client-test")]
        let kept_waiting = test_wait(std::env::var("SRP_CLIENT_TEST_MAP_WAIT_S").ok().as_deref());
        let load = move || {
            #[cfg(test)]
            stage::panic_at(panic_at);
            // TEST ONLY, and before the read takes its turn: nobody else waits for it.
            #[cfg(feature = "client-test")]
            if let Some(wait) = kept_waiting {
                log::warn!("CLIENT_TEST: bot map {name} is read {} s late (SRP_CLIENT_TEST_MAP_WAIT_S)", wait.as_secs());
                stage::set("kept waiting by a test server's setting");
                std::thread::sleep(wait);
            }
            if priority == Priority::Lowered {
                lower_loader_priority();
            }
            let result = {
                stage::set("waiting for its turn to be read");
                let _turn = builds.lock().unwrap_or_else(|p| p.into_inner());
                build(&path, built.as_deref(), at_load, &cache, &rules, grid_memo.as_ref())
            };
            stage::set("putting the map in the store");
            let mut cache = lock(&cache);
            stage::set("the map's entry in the store");
            match result {
                Ok((base, built)) => {
                    log::info!(
                        "Bot map {name} ready in {:.2} s ({}), {} MB with its tactics",
                        built.seconds,
                        built.how(),
                        (world_bytes(&base.world) + base.memory_bytes()) >> 20
                    );
                    log_removed_floors(&name, &base.world.grid);
                    // [R83] Its rim jumps aimed off the line (debug; read or built).
                    let aimed = base.world.grid.off_links().iter().filter(|l| !l.aim.is_straight()).count();
                    log::info!("Bot map {name} grid: {aimed} rim jumps pressed aimed off the line");
                    // [S7] Its crouched walks and, of them, the crouched climbs (debug).
                    let grid = &base.world.grid;
                    log::info!(
                        "Bot map {name} grid: {} crouched walk links, {} of them crouched climbs (rising over {} m)",
                        grid.walk_crouched_count(),
                        grid.crouch_climb_count(),
                        mapdata::grid::controlled::CUT_RISE_M
                    );
                    cache.made.insert(name.clone(), built.made());
                    if let Some(run) = built.memo {
                        cache.memo.insert(name.clone(), run);
                    }
                    cache.insert_ready(&name, Arc::new(base), keep);
                }
                Err(BuildFail::Failed(reason)) => {
                    log::warn!("Bot map {name}: {reason}; bots on it keep their script");
                    cache.entries.insert(name, Entry::Failed(reason));
                }
                Err(BuildFail::Panicked(reason)) => {
                    log::error!("Bot map {name}: {reason}; bots on it keep their script");
                    cache.entries.insert(name, Entry::Failed(reason));
                }
                Err(BuildFail::NotPrebuilt(reason)) => {
                    log::error!("{}", not_prebuilt_line(&name, &reason));
                    cache.entries.insert(name, Entry::NotPrebuilt(reason));
                }
            }
            stage::set("handing back the memory");
            // Return temporary loader buffers and any evicted map's pages to the OS
            // before exposing `Ready` so the build thread finishes cleanly.
            mapdata::trim_freed_memory();
        };
        let spawned = std::thread::Builder::new().name(format!("map {project}")).spawn(move || {
            entry.filled_by(load);
            stage::done();
        });
        if let Ok(handle) = &spawned {
            lock(&self.cache).readers.insert(project.to_owned(), handle.thread().id());
        }
        #[cfg(test)]
        let spawned = spawned.map(|handle| {
            self.builders
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(project.to_owned(), handle);
        });
        if let Err(error) = spawned {
            let reason = format!("can't start its build: {error}");
            log::warn!("Bot map {project}: {reason}");
            lock(&self.cache)
                .entries
                .insert(project.to_owned(), Entry::Failed(reason));
        }
    }
}

/// The [`Entry::Loading`] a load's thread fills. The whole of that thread is [`Self::filled_by`], so its entry does not say
/// "loading" once the thread has ended, however it did: a match whose bots wait for their map would wait for good.
struct LoadingEntry {
    cache: Arc<Mutex<Cache>>,
    name: String,
    since: u64,
}

impl LoadingEntry {
    /// Runs `load`, which puts the map or why there is none in the store. If it panics instead, the map is absent with the
    /// panic's text. By then every lock `load` held is free, and what it has put in the store stays.
    fn filled_by(self, load: impl FnOnce()) {
        let Err(panic) = catch_unwind(AssertUnwindSafe(load)) else {
            return;
        };
        let reason = format!("its load panicked: {}", panic_message(&*panic));
        log::error!("Bot map {}: {reason}; bots on it keep their script", self.name);
        let mut cache = lock(&self.cache);
        if let Some(entry) = cache.entries.get_mut(&self.name)
            && matches!(entry, Entry::Loading { since } if *since == self.since)
        {
            *entry = Entry::Failed(reason);
        }
    }
}

impl Cache {
    /// Puts `base` in as the latest used, and drops the least recently
    /// used ready maps over `keep`.
    fn insert_ready(&mut self, project: &str, base: Arc<TacticsBase>, keep: usize) {
        self.clock += 1;
        let used = self.clock;
        self.entries
            .insert(project.to_owned(), Entry::Ready { base, used });
        loop {
            let ready = self.entries.iter().filter_map(|(name, entry)| match entry {
                Entry::Ready { used, .. } => Some((*used, name)),
                _ => None,
            });
            if ready.clone().count() <= keep {
                break;
            }
            let Some((_, oldest)) = ready.min() else {
                break;
            };
            let oldest = oldest.clone();
            if let Some(Entry::Ready { base, .. }) = self.entries.remove(&oldest) {
                log::info!("Bot map {oldest} dropped from the store (kept {keep})");
                let world = Arc::downgrade(&base.world);
                self.entries
                    .insert(oldest, Entry::Dropped(Arc::downgrade(&base), world));
            }
        }
        self.forget_freed();
    }

    /// Keys of grids and trees nothing holds any more.
    fn forget_freed(&mut self) {
        self.grids.retain(|_, grid| grid.strong_count() > 0);
        self.sights.retain(|_, sight| sight.strong_count() > 0);
    }

    /// The maps other than `project` in memory that the store cannot drop:
    /// loading, or held by a match.
    fn held_except(&self, project: &str) -> Vec<String> {
        let mut held: Vec<String> = self
            .entries
            .iter()
            .filter(|(name, _)| name.as_str() != project)
            .filter(|(_, entry)| match entry {
                Entry::Loading { .. } => true,
                Entry::Ready { base, .. } => {
                    Arc::strong_count(base) > 1 || Arc::strong_count(&base.world) > 1
                }
                Entry::Dropped(base, world) => base.strong_count() > 0 || world.strong_count() > 0,
                Entry::Failed(_) | Entry::NotPrebuilt(_) => false,
            })
            .map(|(name, _)| name.clone())
            .collect();
        held.sort_unstable();
        held
    }

    /// Drops the ready maps other than `project` that no match holds, the
    /// least recently used first, till `room` of them are left; whether
    /// any was dropped.
    fn drop_idle(&mut self, project: &str, room: usize) -> bool {
        let mut idle: Vec<(u64, String)> = self
            .entries
            .iter()
            .filter_map(|(name, entry)| match entry {
                Entry::Ready { base, used }
                    if name.as_str() != project
                        && Arc::strong_count(base) == 1
                        && Arc::strong_count(&base.world) == 1 =>
                {
                    Some((*used, name.clone()))
                }
                _ => None,
            })
            .collect();
        idle.sort_unstable();
        let over = idle.len().saturating_sub(room);
        for (_, name) in idle.into_iter().take(over) {
            if let Some(Entry::Ready { base, .. }) = self.entries.remove(&name) {
                log::info!("Bot map {name} dropped from the store to make room for {project}");
                let world = Arc::downgrade(&base.world);
                self.entries
                    .insert(name, Entry::Dropped(Arc::downgrade(&base), world));
            }
        }
        self.forget_freed();
        over > 0
    }
}

/// TEST ONLY: how long every map read is kept waiting, so that a real game shows what it does with a map that comes late or, past
/// a mission's cap, too late (`SRP_CLIENT_TEST_MAP_WAIT_S`, whole seconds; unset or no number: not at all). A release build has
/// no such setting.
#[cfg(feature = "client-test")]
fn test_wait(setting: Option<&str>) -> Option<std::time::Duration> {
    setting?.trim().parse().ok().filter(|&seconds| seconds > 0).map(std::time::Duration::from_secs)
}

/// [A197] The ERROR line of a map whose built file is not there on a store that builds nothing at load: once when found,
/// and once by each match that asks for the map (`game/driven.rs`).
pub(crate) fn not_prebuilt_line(project: &str, reason: &Unbuilt) -> String {
    format!(
        "Bot map {project}: not pre-built: {reason}; nothing is built at load ({} is off): its bots run the stage 0 script",
        AtLoad::ENV
    )
}

/// Bytes a built world holds: the grid, the sight tree and what is left of
/// the map's meshes (the objectives are a few kB).
fn world_bytes(world: &World) -> usize {
    let meshes: usize = world
        .map
        .libraries
        .iter()
        .map(|library| {
            library.name.len()
                + library.vertices.len() * size_of::<mapdata::Vec3>()
                + library.faces.len() * size_of::<mapdata::library::Face>()
        })
        .sum();
    world.grid.memory_bytes()
        + world.sight.memory_bytes()
        + meshes
        + world.map.placements.len() * size_of::<mapdata::Placement>()
}

fn lock(cache: &Mutex<Cache>) -> MutexGuard<'_, Cache> {
    cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl fmt::Debug for Maps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cache = lock(&self.cache);
        let mut ready: Vec<&str> = cache
            .entries
            .iter()
            .filter(|(_, entry)| matches!(entry, Entry::Ready { .. }))
            .map(|(name, _)| name.as_str())
            .collect();
        ready.sort_unstable();
        f.debug_struct("Maps")
            .field("dir", &self.dir)
            .field("built", &self.built)
            .field("keep", &self.keep)
            .field("at_once", &self.at_once)
            .field("ready", &ready)
            .finish()
    }
}

/// One store equals only itself (`Settings` compares its fields).
impl PartialEq for Maps {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Maps {}

#[cfg(test)]
pub(super) mod tests;
