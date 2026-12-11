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
//! to load is reported once and stays absent until the server restarts.
//!
//! At most [`AT_ONCE`] maps are in memory (`SRP_MAPDATA_AT_ONCE`; the host
//! has room for one: `player_bots_mapdata.md`, "On host-like limits"). A
//! match on a map in memory has it at once. One that needs another map
//! while the maps in memory are all held by matches (or loading) waits
//! ([`MapState::Waiting`]): its bots run the stage 0 script, as while a
//! map loads, and take the map when it is loaded. A map no match holds is
//! dropped to make room, and the memory it freed handed back.

use std::collections::HashMap;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Instant;

use mapdata::grid::memo::{Memo, Mode};
use mapdata::{MapData, RayTree, WalkGrid, World};

use super::tactics::TacticsBase;
use super::tuning::{GridTuning, Tuning};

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
pub const BUILT_DIR: &str = "built";

/// Where one project's map stands.
#[derive(Clone)]
pub enum MapState {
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
pub enum Unbuilt {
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
    pub fn after_the_lobby(&self) -> &'static str {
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
    pub const ENV: &str = "SRP_BOT_MAPS_BUILD_AT_LOAD";

    /// From [`Self::ENV`]'s value: `on` builds; unset, empty or `off` refuses; anything else is an error.
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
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
    pub const DIR_ENV: &str = "SRP_GRID_MEMO_DIR";

    /// The memo in `dir`; none for [`Mode::Off`].
    pub fn new(mode: Mode, dir: PathBuf) -> Option<Self> {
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
    /// Jobs that queried their world out of their window: not stored, so run (as misses) by every build.
    pub escaped: usize,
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
            escaped: sum(|s| s.escaped),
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

/// Where a build thread is, for the tests: a build that does not finish names the step it is in (a no-op
/// outside the tests).
#[cfg(test)]
mod stage {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::thread::ThreadId;
    use std::time::{Duration, Instant};

    type Where = HashMap<ThreadId, (&'static str, &'static str, Instant)>;
    static NOW: Mutex<Option<Where>> = Mutex::new(None);

    fn put(step: Option<&'static str>, detail: &'static str) {
        let mut now = NOW.lock().unwrap_or_else(|p| p.into_inner());
        let id = std::thread::current().id();
        let step = step.unwrap_or_else(|| now.as_ref().and_then(|w| w.get(&id)).map_or("", |s| s.0));
        now.get_or_insert_with(HashMap::new).insert(id, (step, detail, Instant::now()));
    }

    /// The build thread begins `step`.
    pub fn set(step: &'static str) {
        put(Some(step), "");
    }

    /// It is in `detail` of its step (reading, building or writing a built file).
    pub fn detail(detail: &'static str) {
        put(None, detail);
    }

    /// The step a thread was last in, the detail and how long ago it began it.
    pub fn of(id: ThreadId) -> Option<(&'static str, &'static str, Duration)> {
        let now = NOW.lock().unwrap_or_else(|p| p.into_inner());
        now.as_ref()?.get(&id).map(|(step, detail, since)| (*step, *detail, since.elapsed()))
    }
}

#[cfg(not(test))]
mod stage {
    #[inline(always)]
    pub fn set(_step: &'static str) {}

    #[inline(always)]
    pub fn detail(_detail: &'static str) {}
}

/// The store of built maps, shared by every match of the server.
pub struct Maps {
    dir: Option<PathBuf>,
    /// Where built grids, trees and tactics are kept; `None`: built at
    /// each load.
    built: Option<PathBuf>,
    keep: usize,
    /// The grids' body and off-mesh links: the server's tuning (`SRP_BOT_TUNING`, read once at its start), which
    /// every match of the server runs on. A grid is the map's, shared by every match on it.
    grid: GridTuning,
    /// Whether the grids get their table of wall clearances ([`Tuning::needs_wall_clearance`] of the server's tuning).
    wall_clearance: bool,
    /// The support their table of open sides is made for, if they get one ([`Tuning::needs_open_sides`] of the server's tuning).
    open_sides: Option<f32>,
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
}

#[derive(Default)]
struct Cache {
    entries: HashMap<String, Entry>,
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
    Loading,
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
    pub fn new(dir: Option<PathBuf>) -> Arc<Self> {
        let built = dir.as_ref().map(|dir| dir.join(BUILT_DIR));
        Self::configured(dir, KEEP, AT_ONCE, built, GridTuning::default())
    }

    /// As [`Maps::new`], keeping `keep` maps (at least one), with no bound
    /// on the maps in memory at once.
    #[cfg(test)]
    pub fn with_keep(dir: Option<PathBuf>, keep: usize) -> Arc<Self> {
        let built = dir.as_ref().map(|dir| dir.join(BUILT_DIR));
        Self::configured(dir, keep, usize::MAX, built, GridTuning::default())
    }

    /// As [`Maps::with_keep`], at most `at_once` maps in memory (at least
    /// one), the built files in `built` (none: built at each load), the grids made as `grid` says.
    pub fn configured(
        dir: Option<PathBuf>,
        keep: usize,
        at_once: usize,
        built: Option<PathBuf>,
        grid: GridTuning,
    ) -> Arc<Self> {
        Self::configured_for(dir, keep, at_once, built, grid, false, None, AtLoad::Build)
    }

    /// [`Maps::configured`], with the grids' table of wall clearances when `wall_clearance` and their table of open sides for the
    /// support `open_sides` (the server derives both from its tuning: [`Tuning::needs_wall_clearance`], [`Tuning::needs_open_sides`]),
    /// and doing `at_load` when a built file is not there.
    #[allow(clippy::too_many_arguments)]
    pub fn configured_for(
        dir: Option<PathBuf>,
        keep: usize,
        at_once: usize,
        built: Option<PathBuf>,
        grid: GridTuning,
        wall_clearance: bool,
        open_sides: Option<f32>,
        at_load: AtLoad,
    ) -> Arc<Self> {
        Self::configured_with_memo(dir, keep, at_once, built, grid, wall_clearance, open_sides, at_load, None)
    }

    /// [`Maps::configured_for`] whose grid builds take their jobs from `grid_memo` where it has them ([`GridMemo`]): the
    /// pre-build's store (`srp-build-maps`). Its grids are the full build's, byte for byte (`mapdata::grid::memo`).
    #[allow(clippy::too_many_arguments)]
    pub fn configured_with_memo(
        dir: Option<PathBuf>,
        keep: usize,
        at_once: usize,
        built: Option<PathBuf>,
        grid: GridTuning,
        wall_clearance: bool,
        open_sides: Option<f32>,
        at_load: AtLoad,
        grid_memo: Option<GridMemo>,
    ) -> Arc<Self> {
        Arc::new(Self {
            dir,
            built,
            at_load,
            grid_memo,
            grid,
            wall_clearance,
            open_sides,
            keep: keep.max(1),
            at_once: at_once.max(1),
            cache: Arc::default(),
            builds: Arc::default(),
            #[cfg(test)]
            builders: Mutex::default(),
        })
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// The names of the files `project`'s grid, sight tree and tactics are read from in the built folder
    /// ([`mapdata::built`]), by the keys this store's build computes ([`build`]), with nothing built: what a pre-built folder
    /// must hold for the store to read the map instead of building it (`srp-build-maps --files`, `release/release.sh`).
    pub fn built_file_names(&self, project: &str) -> Result<[String; 3], String> {
        let dir = self.dir.as_ref().ok_or("no mapdata folder")?;
        let (map, map_file) = read_map(&dir.join(mapdata::format::file_name(project)))?;
        let grid_key = grid_key(&map, &map.walker_triangles(), map_file, &self.grid);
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
    pub fn built_file_names_algo2(&self, project: &str, src_grid: u128) -> Result<[String; 3], String> {
        let dir = self.dir.as_ref().ok_or("no mapdata folder")?;
        let (map, map_file) = read_map(&dir.join(mapdata::format::file_name(project)))?;
        let (body, links) = (self.grid.body(), self.grid.off_mesh_links());
        let grid_key = World::map_grid_key_algo2(&map, &map.walker_triangles(), map_file, mapdata::CELL, body, links, src_grid);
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
    pub fn read_built_grid_sight(&self, project: &str, built: &Path) -> Result<[u64; 2], String> {
        let dir = self.dir.as_ref().ok_or("no mapdata folder")?;
        let (map, map_file) = read_map(&dir.join(mapdata::format::file_name(project)))?;
        let grid_key = grid_key(&map, &map.walker_triangles(), map_file, &self.grid);
        let sight_key = map.bullet_mesh().key();
        let grid_path = built.join(mapdata::built::grid_file_name(grid_key));
        let grid = WalkGrid::read(&grid_path, grid_key, self.grid.body()).map_err(|why| format!("{}: {why}", grid_path.display()))?;
        let sight_path = built.join(mapdata::built::sight_file_name(sight_key));
        let sight = RayTree::read(&sight_path, sight_key).map_err(|why| format!("{}: {why}", sight_path.display()))?;
        Ok([grid.digest(), sight.digest()])
    }

    /// How `project`'s map was made by the build that made it, once one has.
    pub fn made(&self, project: &str) -> Option<Made> {
        lock(&self.cache).made.get(project).copied()
    }

    /// What the build of `project`'s grid took from the job memo, once one built it with the memo ([`GridMemo`]).
    pub fn memo_run(&self, project: &str) -> Option<MemoRun> {
        lock(&self.cache).memo.get(project).cloned()
    }

    /// The hazard marking the shared tactics are built for: the tuning's
    /// default. A match tuned otherwise builds its own.
    pub fn marking() -> super::hazards::Marking {
        super::hazards::Marking::of(&Tuning::default().hazard)
    }

    /// [maps in parallel] The bytes of `project`'s map file (0 with none): how long its build takes beside the others'
    /// ([`prebuild_at_once`] starts the largest first).
    pub fn map_file_bytes(&self, project: &str) -> u64 {
        let path = self.dir.as_ref().map(|dir| dir.join(mapdata::format::file_name(project)));
        path.and_then(|path| path.metadata().ok()).map_or(0, |file| file.len())
    }

    /// Starts building `project`'s map (`level_01/day_4`) unless it is
    /// built, being built or known to be absent.
    pub fn request(&self, project: &str) {
        self.get(project);
    }

    /// Where `project`'s map stands; starts building it as
    /// [`Maps::request`] does. Never blocks on a build.
    pub fn get(&self, project: &str) -> MapState {
        let Some(dir) = &self.dir else {
            return MapState::Absent("SRP_MAPDATA_DIR is not set".into());
        };
        let mut cache = lock(&self.cache);
        cache.clock += 1;
        let clock = cache.clock;
        let revived = match cache.entries.get_mut(project) {
            Some(Entry::Loading) => return MapState::Loading,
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
        cache.entries.insert(project.to_owned(), Entry::Loading);
        drop(cache);
        self.spawn_build(project, path);
        MapState::Loading
    }

    fn spawn_build(&self, project: &str, path: PathBuf) {
        let (cache, builds) = (self.cache.clone(), self.builds.clone());
        let (keep, name) = (self.keep, project.to_owned());
        let (built, grid, wall_clearance, open_sides, at_load, grid_memo) =
            (self.built.clone(), self.grid.clone(), self.wall_clearance, self.open_sides, self.at_load, self.grid_memo.clone());
        let spawned = std::thread::Builder::new()
            .name(format!("map {project}"))
            .spawn(move || {
                lower_loader_priority();
                let result = {
                    let _turn = builds.lock().unwrap_or_else(|p| p.into_inner());
                    build(&path, built.as_deref(), at_load, &cache, &grid, wall_clearance, open_sides, grid_memo.as_ref())
                };
                stage::set("putting the map in the store");
                let mut cache = lock(&cache);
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
                    Err(BuildFail::NotPrebuilt(reason)) => {
                        log::error!("{}", not_prebuilt_line(&name, &reason));
                        cache.entries.insert(name, Entry::NotPrebuilt(reason));
                    }
                }
                // Return temporary loader buffers and any evicted map's pages to the OS
                // before exposing `Ready` so the build thread finishes cleanly.
                mapdata::trim_freed_memory();
            });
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
                Entry::Loading => true,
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

/// Where a grid, tree or tactics came from: for the log, and for the pre-build's check ([`prebuild`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Another project of the same geometry has it.
    Shared,
    /// Read from its built file.
    Read,
    /// Built now (and written, if the directory takes it).
    Built,
}

/// How a map was made, for the log.
struct Built {
    seconds: f32,
    grid: Source,
    sight: Source,
    tactics: Source,
    /// The tactics' share of `seconds`, the map's walker walls among them (`TacticsBase`): built here once a map, not in a
    /// match tick.
    tactics_s: f32,
    /// The grid's key ([`grid_key`]), the name of its pre-built file.
    grid_key: u64,
    /// What its grid's build took from the job memo, when it built the grid with one.
    memo: Option<MemoRun>,
}

/// How a map's grid, sight tree and tactics were made by the build that made it ([`Maps::made`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Made {
    pub grid: Source,
    pub sight: Source,
    pub tactics: Source,
}

impl Made {
    /// Whether nothing of it was built: every part read from its file or shared with another project of the geometry.
    pub fn none_built(self) -> bool {
        [self.grid, self.sight, self.tactics].iter().all(|&source| source != Source::Built)
    }
}

impl Built {
    fn made(&self) -> Made {
        Made { grid: self.grid, sight: self.sight, tactics: self.tactics }
    }

    fn how(&self) -> String {
        let word = |source: Source| match source {
            Source::Shared => "shared",
            Source::Read => "read",
            Source::Built => "built",
        };
        format!(
            "grid {} (key {:016x}), sight tree {}, tactics {} in {:.2} s with the walker walls",
            word(self.grid),
            self.grid_key,
            word(self.sight),
            word(self.tactics),
            self.tactics_s
        )
    }
}

/// Why a map's build gave no map.
#[derive(Debug)]
enum BuildFail {
    /// The map file or the build failed.
    Failed(String),
    /// A built file is not there (or refused) and the store builds nothing at load ([`AtLoad::Refuse`]).
    NotPrebuilt(Unbuilt),
}

impl From<String> for BuildFail {
    fn from(reason: String) -> Self {
        Self::Failed(reason)
    }
}

/// [A197] The ERROR line of a map whose built file is not there on a store that builds nothing at load: once when found,
/// and once by each match that asks for the map (`game/driven.rs`).
pub fn not_prebuilt_line(project: &str, reason: &Unbuilt) -> String {
    format!(
        "Bot map {project}: not pre-built: {reason}; nothing is built at load ({} is off): its bots run the stage 0 script",
        AtLoad::ENV
    )
}

/// What `built` holds of the kind of `file_name` (`grid-`, `sight-`, `tactics-` and a key): the names say only the key,
/// not the map, so the count.
fn others_of_kind(built: &Path, file_name: &str) -> String {
    let kind = file_name.split_once('-').map_or(file_name, |(kind, _)| kind);
    match std::fs::read_dir(built) {
        Ok(entries) => {
            let n = entries.filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().starts_with(&format!("{kind}-"))).count();
            format!("{} holds {n} {kind} file(s), each of another key (the names carry the key only)", built.display())
        }
        Err(e) => format!("{}: {e}", built.display()),
    }
}

/// The structure of `key` from its file in `built` if that reads back, else, with `at_load` [`AtLoad::Build`], made by
/// `build` and written there for the next time; with [`AtLoad::Refuse`], the reason it is not there.
fn read_or_build<T>(
    built: Option<&Path>,
    at_load: AtLoad,
    file_name: String,
    read: impl FnOnce(&Path) -> Result<T, mapdata::Error>,
    build: impl FnOnce() -> T,
    write: impl FnOnce(&T, &Path) -> Result<(), mapdata::Error>,
) -> Result<(T, Source), Unbuilt> {
    let Some(built) = built else {
        if at_load == AtLoad::Refuse {
            return Err(Unbuilt::NoFolder { file: file_name });
        }
        log::warn!("Bot map file {file_name}: no built folder (SRP_MAPDATA_BUILT=off): built here now ({}=on), and at each load", AtLoad::ENV);
        stage::detail("building (no built files)");
        return Ok((build(), Source::Built));
    };
    let path = built.join(&file_name);
    if path.is_file() {
        stage::detail("reading the built file");
        match read(&path) {
            Ok(value) => return Ok((value, Source::Read)),
            Err(why) if at_load == AtLoad::Refuse => return Err(Unbuilt::Refused { path, why: why.to_string() }),
            Err(why) => log::warn!("Bot map file refused ({why}); built again"),
        }
    } else if at_load == AtLoad::Refuse {
        // The file's name is its key: a release without the file, or a key that changed since the pre-build.
        return Err(Unbuilt::Missing { others: others_of_kind(built, &file_name), path });
    } else {
        log::warn!("Bot map file {} is not there: built here now ({}=on)", path.display(), AtLoad::ENV);
    }
    stage::detail("building");
    let value = build();
    stage::detail("writing the built file");
    let written = std::fs::create_dir_all(built)
        .map_err(|e| mapdata::Error(format!("{}: {e}", built.display())))
        .and_then(|()| write(&value, &path));
    if let Err(why) = written {
        log::warn!("Bot map file not written ({why}); built at each load");
    }
    Ok((value, Source::Built))
}

/// A map file read: the map, and the digest of its bytes (the tactics' key has it).
fn read_map(path: &Path) -> Result<(MapData, u64), String> {
    stage::set("reading the map file");
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    stage::set("parsing the map file");
    let mut map_file = mapdata::digest::Digest::new();
    map_file.bytes(&bytes);
    let map_file = map_file.finish();
    let map = MapData::from_bytes(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok((map, map_file))
}

/// The key of `map`'s walk grid as `grid_tuning` builds it (`walker`: the map's walker triangles): [`World::map_grid_key`], the
/// key of the build's own call ([`World::map_grid`]). The one definition the build ([`build`]) and the pre-built files' names
/// ([`Maps::built_file_names`]) share. Before, it held the walker triangles but not the game's shapes the rim jumps fly on, nor
/// the spawns: a grid built for other objects or spawns on the same walker triangles was read back (a pre-built file) or shared
/// (another project). [grid-key-inputs] `_map_file`, the digest of the whole file's bytes ([`read_map`]), is the tactics' key's
/// only: the grid's holds what the grid reads of the file (`MapData::grid_inputs_digest`).
fn grid_key(map: &MapData, walker: &[mapdata::Triangle], _map_file: u64, grid_tuning: &GridTuning) -> u64 {
    World::map_grid_key(map, walker, mapdata::CELL, grid_tuning.body(), grid_tuning.off_mesh_links())
}

/// Reads one map, takes or builds its grid and tree, and builds its
/// tactics for the default margin.
/// [A389] The players' positions file (`positions.tsv` of the routes corpus: `project x y z visits ...`), when set: every
/// spot of the map the build lost is logged with its rule ([`log_removed_floors`]). A log's only: no decision reads it.
pub const PLAYER_SPOTS_ENV: &str = "SRP_BOT_PLAYER_SPOTS";

/// [A389] One line per map built: the floors each grid rule took and the gap links it made, and with [`PLAYER_SPOTS_ENV`] set
/// each player's spot the build lost (a floor `held_floors` took covers it, within 0.35 m across and 0.3 m in height, and no
/// kept floor does). `walk_face_stands` takes no floor and `gap_flights` none either (they make and price links). Logs only.
fn log_removed_floors(name: &str, grid: &mapdata::WalkGrid) {
    let taken = grid.held_taken();
    let off = grid.off_links();
    let flown = off.iter().filter(|l| l.share.flown().is_some()).count();
    log::info!(
        "Bot map {name} grid rules: held_floors took {} floors; walk_face_stands took 0; gap links {} ({flown} flown by the client's jump, {} not)",
        taken.len(),
        off.len(),
        off.len() - flown
    );
    let Ok(path) = std::env::var(PLAYER_SPOTS_ENV) else { return };
    let Ok(text) = std::fs::read_to_string(&path) else {
        log::warn!("Bot map {name}: {PLAYER_SPOTS_ENV} {path} unreadable");
        return;
    };
    let project = name.replace('/', "_");
    let kept = |p: mapdata::Vec3| grid.locate_within(p, 0.35, 0.3).is_some_and(|n| (grid.position(n).y - p.y).abs() <= 0.3);
    let mut lost = 0usize;
    for row in text.lines().skip(1) {
        let f: Vec<&str> = row.split('\t').collect();
        if f.len() < 5 || f[0].replace('/', "_") != project {
            continue;
        }
        let (Ok(x), Ok(y), Ok(z)) = (f[1].parse::<f32>(), f[2].parse::<f32>(), f[3].parse::<f32>()) else { continue };
        let p = mapdata::Vec3::new(x, y, z);
        if let Some(q) = grid.held_taken_near(p, 0.35, 0.3)
            && !kept(p)
        {
            lost += 1;
            log::info!(
                "Bot map {name}: player spot {} ({} visits) lost: held_floors took the floor at {}",
                super::nav_log::at(p),
                f[4],
                super::nav_log::at(q)
            );
        }
    }
    log::info!("Bot map {name}: {lost} player spots lost to the grid rules");
}

#[allow(clippy::too_many_arguments)]
fn build(
    path: &Path,
    built: Option<&Path>,
    at_load: AtLoad,
    cache: &Mutex<Cache>,
    grid_tuning: &GridTuning,
    wall_clearance: bool,
    open_sides: Option<f32>,
    grid_memo: Option<&GridMemo>,
) -> Result<(TacticsBase, Built), BuildFail> {
    let started = Instant::now();
    let (mut map, map_file) = read_map(path)?;
    let built = catch_unwind(AssertUnwindSafe(|| {
        stage::set("the grid key");
        let (cell, body) = (mapdata::CELL, grid_tuning.body());
        let walker = map.walker_triangles();
        // With the gap links when the server's tuning has them (`GridTuning::gap_links`).
        let links = grid_tuning.off_mesh_links();
        let grid_key = grid_key(&map, &walker, map_file, grid_tuning);
        stage::set("the grid");
        let mut memo_run = None;
        let shared = lock(cache).grids.get(&grid_key).and_then(Weak::upgrade);
        let (grid, grid_source) = match shared {
            Some(grid) => (grid, Source::Shared),
            None => {
                let (grid, source) = read_or_build(
                    built,
                    at_load,
                    mapdata::built::grid_file_name(grid_key),
                    |path| WalkGrid::read(path, grid_key, body),
                    // [A364 C2 rows 11/12] The rim jumps fly on the game's shapes (a format 6 map), built for the grid only: by the
                    // one entry the bench's worlds build their grids by too.
                    || {
                        let started = Instant::now();
                        let ties_before = mapdata::controller::sweep_ties();
                        let cull_before = mapdata::controller::sweep_cull();
                        let top_before = mapdata::controller::top_check_start();
                        let stands_before = mapdata::grid::give_back_stands();
                        // [incremental grids] With a pre-build's job memo, the build takes the jobs whose keys it has; the grid is
                        // the full build's ([`GridMemo`]).
                        let (grid, stats) = match grid_memo {
                            None => World::map_grid_with_stats(&map, &walker, cell, body, links),
                            Some(grid_memo) => {
                                let global = World::memo_global(&map, &walker, map_file, cell, body, links);
                                let mut memo = grid_memo.memo(global);
                                let (grid, stats) = World::map_grid_memo(&map, &walker, cell, body, links, &mut memo);
                                memo_run = Some(MemoRun::of(&memo, grid_memo.folder(global)));
                                (grid, stats)
                            }
                        };
                        // A grid its own file's read would refuse (the off-mesh links' rule): an error, naming the link; written, it
                        // would be built again at every start.
                        if let Some(problem) = grid.off_links_problem() {
                            log::error!("Bot map {} grid breaks the off-mesh links' rule: {problem}", path.display());
                        }
                        // [S3] The same for the line tops' rule.
                        if let Some(problem) = grid.line_tops_problem() {
                            log::error!("Bot map {} grid breaks the line tops' rule: {problem}", path.display());
                        }
                        // [L36] The sweeps' ties at their closest fraction during this build (the process's counters' growth: a
                        // build that runs beside another counts its ties too). A log's only.
                        let ties = mapdata::controller::sweep_ties();
                        log::info!(
                            "Bot map {} sweep ties: {} sweeps tied; one mesh {}, one object's parts {} (in the port's order {}), across objects {}, faces {}",
                            path.display(),
                            ties.sweeps - ties_before.sweeps,
                            ties.one_mesh - ties_before.one_mesh,
                            ties.same_object_parts - ties_before.same_object_parts,
                            ties.same_object_unordered - ties_before.same_object_unordered,
                            ties.across_objects - ties_before.across_objects,
                            ties.faces - ties_before.faces
                        );
                        // [L36] Where the sweeps' compound-child cull parted from the old world-box test during this build (the
                        // process's counters' growth, as the ties). A log's only.
                        let cull = mapdata::controller::sweep_cull();
                        log::info!(
                            "Bot map {} sweep child cull: {} children skipped that the world box offered, {} offered that it did not; {} sweeps' ends not rebuilt to their bits",
                            path.display(),
                            cull.skipped - cull_before.skipped,
                            cull.added - cull_before.added,
                            cull.end_rebuilt_differs - cull_before.end_rebuilt_differs
                        );
                        // [L36] Where the move test's top check, with the main start, answered otherwise than with each shape's
                        // own start during this build (the counters' growth). A log's only.
                        let top = mapdata::controller::top_check_start();
                        log::info!(
                            "Bot map {} top check start: {} fraction-0 contacts and {} wall rays answered otherwise than with the shape's own start",
                            path.display(),
                            top.fraction_zero - top_before.fraction_zero,
                            top.wall_ray - top_before.wall_ray
                        );
                        // A log's only: what each pass of the build did (a grid read from the cache has no such line). The wall
                        // give-back's stand tests are the process's counters' growth, as the ties.
                        let stands = mapdata::grid::give_back_stands();
                        log::info!(
                            "Bot map {} grid built: {} floors; wall give-back {} (stand tests {}, stood {} of them on the ring {}, jammed {}), rest floors {}, held floors (a jam at the centre is held) {:?}, drops walked {:?} re-aimed {} (one link a pair: {:?}), gaps {:?}",
                            path.display(),
                            grid.len(),
                            stats.wall_given_back,
                            stands.tests - stands_before.tests,
                            stands.stood - stands_before.stood,
                            stands.stood_on_ring - stands_before.stood_on_ring,
                            stands.jammed - stands_before.jammed,
                            stats.rest_floors,
                            stats.held,
                            stats.drops_walked,
                            stats.drops_reaimed,
                            stats.drops_reaim_pairs,
                            stats.gaps
                        );
                        // [D2] At debug, each Drop link a walk overshot past the harmless fall that no way within it took down,
                        // kept at the walk's deep landing (its count is in the drops walked above).
                        if log::log_enabled!(log::Level::Debug) {
                            for (from, to) in &stats.drops_past_harmless_cut {
                                log::debug!(
                                    "Bot map {} drop past the harmless fall, kept at its depth: ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2})",
                                    path.display(),
                                    from.x,
                                    from.y,
                                    from.z,
                                    to.x,
                                    to.y,
                                    to.z
                                );
                            }
                            // [deep walk-offs] And each deep landing kept beside a way within the harmless fall.
                            for (from, to) in &stats.drops_past_harmless_also {
                                log::debug!(
                                    "Bot map {} drop past the harmless fall, kept beside a way within it: ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2})",
                                    path.display(),
                                    from.x,
                                    from.y,
                                    from.z,
                                    to.x,
                                    to.y,
                                    to.z
                                );
                            }
                        }
                        // [give-back ids] A log's only: per link table the passes before the wall give-back made (the walk check's
                        // marked and crouched walks, the risers' presses, the lips, the drops' landing speeds), its entries, how many
                        // the give-back moved to new ids, and how many name no link after it (the final grid drops those).
                        let t = stats.give_back_tables;
                        let ids = |t: mapdata::grid::TableIds| format!("{}/{}/{}", t.entries, t.moved, t.not_links);
                        log::info!(
                            "Bot map {} link tables after the wall give-back (entries/moved/naming no link): marked {}, crouched {}, risers {}, lips {}, landing speeds {}",
                            path.display(),
                            ids(t.marked),
                            ids(t.crouched),
                            ids(t.risers),
                            ids(t.lips),
                            ids(t.drop_speeds)
                        );
                        // [tie-safe] A log's only: the settled plays by kind: played / of them met a tie turning on the order of
                        // its contacts and played again in another order / of those answered otherwise there (the answer that
                        // claims less was taken). The map builder has no logger: there the line goes to its standard error, as
                        // the memo's lines do.
                        let ties: Vec<String> = stats.ties.iter().map(|(site, plays, again, decided)| format!("{site} {plays}/{again}/{decided}")).collect();
                        let line = format!(
                            "Bot map {} ties settled (played/played again/decided): {}; walked links both orders walk on other lines (marked): {}",
                            path.display(),
                            if ties.is_empty() { "none".to_owned() } else { ties.join(", ") },
                            stats.controlled.checks_unsure_line
                        );
                        if log::log_enabled!(log::Level::Info) {
                            log::info!("{line}");
                        } else {
                            eprintln!("{line}");
                        }
                        // [item 2] Each held floor's drop a steep landing closes for a full pool: its take-off, the point the
                        // walk aimed at and its landing (what re-walks it from data), and its landings' speeds, all of them and
                        // on walkable ground alone. A log's only.
                        for closed in &stats.steep_closed {
                            let v = |l: mapdata::grid::held_floors::Landings| match l.also {
                                Some(also) => format!("{:.3} and {also:.3}", l.most),
                                None => format!("{:.3}", l.most),
                            };
                            let p = |p: mapdata::Vec3| format!("({:.3}, {:.3}, {:.3})", p.x, p.y, p.z);
                            log::info!(
                                "Bot map {} drop from {} closed by a steep landing: walked at {}, lands at {}; landings {} m/s, on walkable ground {} m/s",
                                path.display(),
                                p(closed.from),
                                p(closed.aim),
                                p(closed.to),
                                v(closed.landed.all),
                                v(closed.landed.walkable)
                            );
                        }
                        // [R83] The aimed presses' line (debug): made, tried, flights, and the grid's build time.
                        let rim = stats.rim;
                        log::info!(
                            "Bot map {} grid built in {:.1} s: aimed presses made {} of {} near misses tried, {} aimed flights of {} rim flights; \
                             jumps the carry rule took away flown: {} made of {}; held sprints made {} of {} tried, {} held flights; share-0 aimed presses {}, held sweeps over them {}, replaced {}",
                            path.display(),
                            started.elapsed().as_secs_f32(),
                            rim.aimed_made,
                            rim.aimed_tried,
                            rim.aimed_flights,
                            rim.flights,
                            stats.carry_flown.walked + stats.carry_flown.sprinted + stats.carry_flown.slowed + stats.carry_flown.climbed,
                            stats.carry_flown.tried,
                            rim.held_made,
                            rim.held_tried,
                            rim.held_flights,
                            rim.aimed_share0,
                            rim.held_over_share0,
                            rim.held_replaced
                        );
                        // [row 6] The walk check's counts (on the game's shapes): walks checked, failed and taken away, failed and
                        // kept as a floor's only way (marked), walked crouched; and the marked walks in the grid.
                        let walked = &stats.controlled;
                        log::info!(
                            "Bot map {} walk check: {} checked, {} failed and cut, {} failed and kept (marked {}), {} crouched, {} no way round",
                            path.display(),
                            walked.checks,
                            walked.checks_dropped,
                            walked.checks_kept,
                            grid.walk_marked_count(),
                            walked.checks_crouched,
                            walked.checks_no_way_round
                        );
                        // [crouch arrival] The crouch-only risers walked again: kept as they were (a crouched body climbs them in the
                        // walk's own ticks), jumped (a press lands on the top) or marked; the low crouched walks untouched.
                        let crouch = stats.crouch_arrive;
                        log::info!(
                            "Bot map {} crouched risers walked again: {} of {} climbed, {} jumped, {} marked; {} low crouched walks left as they are",
                            path.display(),
                            crouch.kept,
                            crouch.walked,
                            crouch.pressed,
                            crouch.marked,
                            crouch.low
                        );
                        // [bridge spare ticks] The walked bridges: tried, kept (added new), too narrow, the later bridges' tried and
                        // added, and of every kept one those a line of which arrived only in the spare ticks.
                        log::info!(
                            "Bot map {} bridges: {} tried, {} walked ({} new), {} narrow, later {} tried {} added, {} walked by the spare ticks",
                            path.display(),
                            walked.bridges_tried,
                            walked.bridges_walked,
                            walked.bridges_added,
                            walked.bridges_narrow,
                            walked.bridges_later_tried,
                            walked.bridges_later,
                            walked.bridges_by_spare
                        );
                        // [given-back walks] The wall give-back's walks walked after it: checked, failed and cut, failed and kept as a
                        // floor's only way (marked), failed and kept for no walking way round (marked).
                        log::info!(
                            "Bot map {} given-back walks: {} checked, {} failed and cut, {} failed and kept, {} no way round",
                            path.display(),
                            walked.given_back_checks,
                            walked.given_back_dropped,
                            walked.given_back_kept,
                            walked.given_back_no_way_round
                        );
                        // [incremental grids] Where the build's time went: per pass and per `parallel` call (`mapdata::grid::timing`).
                        let fin = stats.off_finalized;
                        if fin.reordered > 0 || fin.self_loops > 0 || fin.duplicates > 0 || fin.in_cap_trimmed > 0 {
                            log::info!(
                                "Bot map {} off-links finalized: reordered {} self_loops {} duplicates {} in_cap_trimmed {}",
                                path.display(),
                                fin.reordered,
                                fin.self_loops,
                                fin.duplicates,
                                fin.in_cap_trimmed
                            );
                        }
                        for line in stats.timing.table().lines() {
                            log::info!("Bot map {} build time: {line}", path.display());
                        }
                        // [item 10] Each held sprint built (`Takeoff::SprintHeld`: the forward key held on after the landing).
                        for l in grid.off_links().iter().filter(|l| matches!(l.press, mapdata::grid::gap::Takeoff::SprintHeld(_))) {
                            let (from, to) = (grid.position(l.from), grid.position(l.to));
                            log::debug!(
                                "Bot map {} held sprint built: ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}), press {:?}, aim {:?}, share {:?}",
                                path.display(),
                                from.x,
                                from.y,
                                from.z,
                                to.x,
                                to.y,
                                to.z,
                                l.press,
                                l.aim,
                                l.share
                            );
                        }
                        grid
                    },
                    |grid, path| grid.write(path, grid_key),
                )?;
                // [A346] The tables the tuning in force needs ([`Tuning::needs_wall_clearance`], [`Tuning::needs_open_sides`]) and
                // the client's walker, in neither the cached file nor the key: by the one step every world uses
                // ([`mapdata::GridExtras::apply`]; the bench's and the tests' worlds through `World::build_with_extras`).
                let grid = mapdata::GridExtras { wall_clearance, open_sides, pull_hold: None, pull_walk: true, walker_shapes: true }
                    .apply(grid, &walker, &map);
                let grid = Arc::new(grid);
                lock(cache).grids.insert(grid_key, Arc::downgrade(&grid));
                (grid, source)
            }
        };
        drop(walker);
        stage::set("the sight tree key");
        let bullet = map.bullet_mesh();
        let sight_key = bullet.key();
        stage::set("the sight tree");
        let shared = lock(cache).sights.get(&sight_key).and_then(Weak::upgrade);
        let (sight, sight_source) = match shared {
            Some(sight) => (sight, Source::Shared),
            None => {
                let (sight, source) = read_or_build(
                    built,
                    at_load,
                    mapdata::built::sight_file_name(sight_key),
                    |path| RayTree::read(path, sight_key),
                    || bullet.build_tree(),
                    |sight, path| sight.write(path, sight_key),
                )?;
                let sight = Arc::new(sight);
                lock(cache).sights.insert(sight_key, Arc::downgrade(&sight));
                (sight, source)
            }
        };
        drop(bullet);
        // The meshes are not read once the grid and the tree are built.
        map.libraries = Vec::new();
        map.placements = Vec::new();
        stage::set("assembling the world");
        let world = Arc::new(World::assemble(map, grid, sight));
        stage::set("the tactics");
        let marking = Maps::marking();
        let key = TacticsBase::key(map_file, grid_key, marking);
        let tactics_started = Instant::now();
        let (mut base, tactics_source) = read_or_build(
            built,
            at_load,
            mapdata::built::tactics_file_name(key),
            |path| TacticsBase::read(path, key, world.clone(), marking),
            || TacticsBase::build(world.clone(), marking),
            |base, path| base.write(path, key),
        )?;
        // [NV3] The map's list of dead links outlives its base: the store's own for this key.
        base.keep_dead_links(lock(cache).dead_links.entry(key).or_default().clone());
        Ok::<_, Unbuilt>((base, grid_source, sight_source, tactics_source, tactics_started.elapsed().as_secs_f32(), grid_key, memo_run))
    }))
    .map_err(|_| format!("{}: the build panicked", path.display()))?
    .map_err(BuildFail::NotPrebuilt)?;
    let (base, grid, sight, tactics, tactics_s, grid_key, memo) = built;
    Ok((
        base,
        Built {
            seconds: started.elapsed().as_secs_f32(),
            grid,
            sight,
            tactics,
            tactics_s,
            grid_key,
            memo,
        },
    ))
}

/// One map of a pre-build ([`prebuild`]): how the first store made it and in how long, and its digests (grid, sight tree,
/// tactics), which a second store read back the same.
#[derive(Clone, Debug)]
pub struct Prebuilt {
    pub project: String,
    pub made: Made,
    pub seconds: f32,
    pub digests: [u64; 3],
    /// What its grid's build took from the job memo, with a store that has one ([`GridMemo`]).
    pub memo: Option<MemoRun>,
}

/// `project`'s map from `maps`, waiting up to `limit` for its build.
fn ready(maps: &Maps, project: &str, limit: std::time::Duration) -> Result<Arc<TacticsBase>, String> {
    let started = Instant::now();
    loop {
        match maps.get(project) {
            MapState::Ready(base) => return Ok(base),
            MapState::Absent(why) => return Err(format!("{project}: {why}")),
            MapState::NotPrebuilt(why) => return Err(format!("{project}: {why}")),
            MapState::Loading | MapState::Waiting(_) if started.elapsed() < limit => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            other => return Err(format!("{project}: {other:?} after {:?}, over the limit of {limit:?}", started.elapsed())),
        }
    }
}

/// The bots' maps of `projects` built ahead of a release (A197): a store from `store` (the server's own,
/// [`crate::v026g::bot_maps`], so the files have the keys the server computes) makes each map, one at a time, and writes
/// its grid, sight tree and tactics to its built folder; then a second store from `store` (a restart) loads each again and
/// must read every part (or share it) with the same digests. Err names the first project a restart would build again, or
/// read otherwise: a key the server would not find fails here, not in the first live match on the map.
pub fn prebuild(store: impl Fn() -> Arc<Maps>, projects: &[String], limit: std::time::Duration) -> Result<Vec<Prebuilt>, String> {
    let digests = |base: &TacticsBase| [base.world.grid.digest(), base.world.sight.digest(), base.digest()];
    let first = store();
    let mut done = Vec::with_capacity(projects.len());
    for project in projects {
        let started = Instant::now();
        let base = ready(&first, project, limit)?;
        let made = first.made(project).ok_or_else(|| format!("{project}: ready with no build"))?;
        let memo = first.memo_run(project);
        done.push(Prebuilt { project: project.clone(), made, seconds: started.elapsed().as_secs_f32(), digests: digests(&base), memo });
    }
    drop(first);
    let second = store();
    for map in &done {
        let base = ready(&second, &map.project, limit)?;
        let made = second.made(&map.project).ok_or_else(|| format!("{}: ready with no build", map.project))?;
        if !made.none_built() {
            return Err(format!("{}: a restart built it again ({made:?}): its files are not where the server looks", map.project));
        }
        if digests(&base) != map.digests {
            return Err(format!("{}: read back otherwise than built ({:?} vs {:?})", map.project, digests(&base), map.digests));
        }
    }
    Ok(done)
}

/// [grid-key-inputs] The files a pre-build takes from the previous build's folder ([`reuse_built`]): the grid names it put in
/// the new folder, and the grid names asked for that the previous folder lacks (the ones the pre-build builds).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reused {
    pub taken: std::collections::BTreeSet<String>,
    pub missing: Vec<String>,
}

/// [grid-key-inputs] Puts into `into` (the pre-build's new folder) each grid file of `names` (the keys' file names of the
/// offered maps, [`Maps::built_file_names`]) that `from` (the previous build's folder) holds: a hard link, else a copy. A grid's
/// name is its key, which holds the grid rules' `*_ALGO` numbers (a builder change bumps one: the `bot-map-keys` check fails
/// one that moves `mapdata::source::SRC_GRID` alone), the body and what the grid reads of the map, so a name both builds ask
/// for is the file this build would make; the pre-build reads it like the server, checks it
/// index by index and by its digest, and builds a file that fails again: written by a rename ([`mapdata::built`]), so the
/// previous folder's file is never written over. A name no offered map asks for is not taken: it stays in `from` alone.
/// Sight trees and tactics are never taken: their keys hold no digest of their own code, only `SIGHT_ALGO` and `TACTICS_ALGO`,
/// so a file under an unmoved name could be an older code's; they build in seconds a map.
pub fn reuse_built(from: &Path, into: &Path, names: &[String]) -> Result<Reused, String> {
    let mut reused = Reused::default();
    for name in names {
        if !name.starts_with("grid-") || reused.taken.contains(name) || reused.missing.contains(name) {
            continue;
        }
        let (source, target) = (from.join(name), into.join(name));
        if !source.is_file() {
            reused.missing.push(name.clone());
            continue;
        }
        if std::fs::hard_link(&source, &target).is_err() {
            std::fs::copy(&source, &target).map_err(|e| format!("{} -> {}: {e}", source.display(), target.display()))?;
        }
        reused.taken.insert(name.clone());
    }
    Ok(reused)
}

/// [grid-key-inputs] What a pre-build ([`prebuild`]) did with each file name of its maps (`names`: each project's
/// [`Maps::built_file_names`]), given what [`reuse_built`] took: read back as the previous build left it, built (missing, or a
/// sight tree or tactics, never taken), or taken but refused by the read (damaged: its bytes do not give its stored digest) and so
/// built again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReuseCount {
    pub read: usize,
    pub built: usize,
    pub refused: Vec<String>,
}

impl ReuseCount {
    pub fn of(done: &[Prebuilt], names: &HashMap<String, [String; 3]>, reused: &Reused) -> Self {
        // A name's part, by the project that made it first; a part another project of the geometry shares counts once.
        let mut built_names = std::collections::BTreeSet::new();
        let mut read_names = std::collections::BTreeSet::new();
        for map in done {
            let Some(files) = names.get(&map.project) else { continue };
            for (source, name) in [map.made.grid, map.made.sight, map.made.tactics].into_iter().zip(files) {
                match source {
                    Source::Built => built_names.insert(name.clone()),
                    Source::Read => read_names.insert(name.clone()),
                    Source::Shared => false,
                };
            }
        }
        let refused: Vec<String> = built_names.iter().filter(|n| reused.taken.contains(*n)).cloned().collect();
        Self { read: read_names.difference(&built_names).count(), built: built_names.len() - refused.len(), refused }
    }
}

/// [map keys] The key a built file's name carries (`grid-<key>.bin`, [`mapdata::built`]) and its kind's magic.
fn key_of_name(name: &str) -> Result<(u64, &'static [u8; 8]), String> {
    let (kind, rest) = name.split_once('-').ok_or_else(|| format!("{name}: not a built file's name"))?;
    let magic = match kind {
        "grid" => mapdata::built::GRID_MAGIC,
        "sight" => mapdata::built::SIGHT_MAGIC,
        "tactics" => mapdata::built::TACTICS_MAGIC,
        _ => return Err(format!("{name}: not a built file's name")),
    };
    let hex = rest.strip_suffix(".bin").filter(|hex| hex.len() == 16).ok_or_else(|| format!("{name}: not a built file's name"))?;
    let key = u64::from_str_radix(hex, 16).map_err(|e| format!("{name}: {e}"))?;
    Ok((key, magic))
}

/// [map keys] What [`relabel_built`] did with one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relabel {
    /// The new name is the old one: linked (else copied) as it is.
    Same,
    /// Written under the new name with the new key in its header, every other byte as it was.
    Relabelled,
    /// Another project of this run wrote it already (a shared grid or tree).
    Done,
}

/// [map keys] One map's built files `old` (names, as an earlier build's `srp-build-maps --files` gave them) in `from`, put in
/// `into` under `new` (this build's names): a file whose name did not move is linked (else copied); one whose key moved is
/// written with the new key in its header ([`mapdata::built::relabel`]: the same bytes but the key's 8), through a temporary
/// file and a rename. For a change that moved a key without changing what the build makes (the builder's source digest left
/// the keys, `MAP_GRID_KEY_ALGO` 3): no rebuild. The caller reads every file back as the server does
/// ([`Maps::read_built_grid_sight`]).
pub fn relabel_built<const N: usize>(from: &Path, old: &[String; N], into: &Path, new: &[String; N]) -> Result<[Relabel; N], String> {
    let mut done = [Relabel::Same; N];
    for (i, (old, new)) in old.iter().zip(new).enumerate() {
        let (source, target) = (from.join(old), into.join(new));
        if target.exists() {
            done[i] = Relabel::Done;
            continue;
        }
        let (old_key, magic) = key_of_name(old)?;
        let (new_key, new_magic) = key_of_name(new)?;
        if magic != new_magic {
            return Err(format!("{old} -> {new}: another kind of file"));
        }
        if old == new {
            if std::fs::hard_link(&source, &target).is_err() {
                std::fs::copy(&source, &target).map_err(|e| format!("{} -> {}: {e}", source.display(), target.display()))?;
            }
            continue;
        }
        let mut bytes = std::fs::read(&source).map_err(|e| format!("{}: {e}", source.display()))?;
        mapdata::built::relabel(&mut bytes, magic, old_key, new_key).map_err(|why| format!("{}: {why}", source.display()))?;
        let temporary = target.with_extension("tmp");
        std::fs::write(&temporary, &bytes)
            .and_then(|()| std::fs::rename(&temporary, &target))
            .map_err(|e| format!("{}: {e}", target.display()))?;
        done[i] = Relabel::Relabelled;
    }
    Ok(done)
}

/// [map keys] One map of a relabel ([`relabel_checked`]): its grid's and sight tree's old names (an earlier binary's
/// `--files`) and new ones. The tactics are not relabelled: nothing shows their code is the same, and they build in seconds.
#[derive(Clone, Debug)]
pub struct RelabelMap {
    pub project: String,
    /// The grid's and the sight tree's names.
    pub old: [String; 2],
    pub new: [String; 2],
}

/// [map keys] The relabel's plan for `projects`: each map's old grid and sight tree names from `listing` (the earlier
/// build's `--files`) and its new ones from `store` (this build's [`Maps::built_file_names`]).
///
/// A relabel is valid only when the grid builder's source did not change: refused unless `src_grid` (the earlier build's
/// `mapdata::source::SRC_GRID`) is this binary's. A builder change with no `*_ALGO` bump leaves every name check below
/// passing while the grids differ (the crouch arrival commits after 026g-rev86 changed grids with none), and a header key
/// and a digest show only that a file is whole, not which code built it. Then each map's old names must be the ones this
/// build's inputs give at [`World::map_grid_key_algo2`] (026g-rev86's formula) with that digest
/// ([`Maps::built_file_names_algo2`]): so the files were built from this build's map files, tuning, data and `*_ALGO`
/// numbers; a listing row of another map, another tuning, a bumped `*_ALGO` or a switched body rule is refused before a file
/// is read. A listing by a build of `main` between #3260 and #3295 (`MAP_GRID_KEY_ALGO` 2 with the grid's own inputs in
/// place of the whole map file) is refused: its `SRC_GRID` is not this binary's, and for a body on the game's shapes its
/// names are not this formula's. The sight names are compared too, and equal the new ones (both are the bullet mesh's key).
pub fn relabel_plan(
    store: &Maps,
    listing: &std::collections::BTreeMap<String, [String; 3]>,
    projects: &[String],
    src_grid: u128,
) -> Result<Vec<RelabelMap>, String> {
    let this = mapdata::source::SRC_GRID;
    if src_grid != this {
        return Err(format!(
            "the old build's SRC_GRID {src_grid:032x} is not this binary's {this:032x}: the grid builder's source changed since, \
             so its grids may not be the ones this code builds; nothing relabelled (a relabel is valid only when the builder's \
             source did not change: build the maps instead)"
        ));
    }
    let mut plan = Vec::with_capacity(projects.len());
    for project in projects {
        let old = listing.get(project).ok_or_else(|| format!("{project}: not in the old listing"))?;
        let [grid, sight, _] = store.built_file_names(project).map_err(|why| format!("{project}: {why}"))?;
        let then = store.built_file_names_algo2(project, src_grid).map_err(|why| format!("{project}: {why}"))?;
        if old[..2] != then[..2] {
            return Err(format!(
                "{project}: the old names {} {} are not the ones this build's inputs give with SRC_GRID {src_grid:032x} ({} {}): \
                 another map, tuning or data, an *_ALGO bump or a body rule switched: nothing relabelled",
                old[0], old[1], then[0], then[1]
            ));
        }
        plan.push(RelabelMap { project: project.clone(), old: [old[0].clone(), old[1].clone()], new: [grid, sight] });
    }
    Ok(plan)
}

/// [map keys] What is at a path a build or a relabel makes its folder at: nothing, an empty folder or a folder with
/// files. Anything else (a file, a link to a file or to nothing, a folder that cannot be read) is refused, so it is
/// never taken for an empty folder or for nothing: [`FolderAt::of`] for a folder written through (a build's), and
/// [`FolderAt::of_own`], which refuses every link, for a folder moved into place by a rename (a relabel's built dir
/// and staging folder: rename(2) moves or replaces the link itself, never what it points at).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderAt {
    Absent,
    Empty,
    NotEmpty,
}

impl FolderAt {
    /// What is at `path`, a link followed to a folder: Err when it is not a folder, a link to nothing (creating the
    /// folder would fail there, after the whole build) or cannot be read.
    pub fn of(path: &Path) -> Result<Self, String> {
        // `link/` would follow the link: the path as written, without a trailing slash.
        let path: &Path = &path.components().collect::<PathBuf>();
        if std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink()) && !path.exists() {
            return Err(format!("{} is a link to nothing: nothing written", path.display()));
        }
        Self::of_target(path)
    }

    /// What is at `path` itself: Err when it is a link (to a folder, a file or nothing), not a folder, or cannot be
    /// read.
    pub fn of_own(path: &Path) -> Result<Self, String> {
        let path: &Path = &path.components().collect::<PathBuf>();
        match std::fs::symlink_metadata(path) {
            Ok(meta) if meta.is_symlink() => Err(format!(
                "{} is a link: a relabel puts its own folder there by a rename; nothing written",
                path.display()
            )),
            _ => Self::of_target(path),
        }
    }

    fn of_target(path: &Path) -> Result<Self, String> {
        match std::fs::metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::Absent),
            Err(e) => Err(format!("{}: {e}", path.display())),
            Ok(meta) if !meta.is_dir() => Err(format!("{} is not a folder: nothing written", path.display())),
            Ok(_) => {
                let mut entries = std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(if entries.next().is_none() { Self::Empty } else { Self::NotEmpty })
            }
        }
    }
}

/// [map keys] What [`relabel_checked`] did with one map: its grid's and sight tree's outcomes and digests as read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relabelled {
    pub files: [Relabel; 2],
    pub digests: [u64; 2],
}

/// [map keys] `maps`' grids and sight trees in `from` put in `into` under their new names ([`relabel_built`]), nothing
/// written there unless every file reads back: each map is relabelled into `<into>.relabel-staging` (new, or empty), `store`
/// (this build's, for the keys) reads each map's grid and sight tree from it ([`Maps::read_built_grid_sight`]: each file by
/// its key and its own digest, index by index), and only then does the staging folder become `into` (new, or empty: one
/// rename). A file whose header holds another key than its old name says, or whose bytes do not give its own stored digest
/// (a damaged file), stops the run with `into` as it was and the staging folder left for a look. Each map's outcome and
/// digests. The tactics are left to the build that takes the grids (`SRP_BUILD_MAPS_REUSE`).
pub fn relabel_checked(maps: &[RelabelMap], from: &Path, into: &Path, store: &Maps) -> Result<Vec<Relabelled>, String> {
    // `built/` and `built` are one folder: its staging folder is its sibling, never a folder inside it.
    let into: PathBuf = into.components().collect();
    if into.file_name().is_none() {
        return Err(format!("{}: not a folder a relabel can write", into.display()));
    }
    let staging = PathBuf::from(format!("{}.relabel-staging", into.display()));
    // Both checked before a file is written: a file or a link at either path would fail (or be replaced) only at the
    // rename, after every file was copied and read back.
    let (into_is, staging_is) = (FolderAt::of_own(&into)?, FolderAt::of_own(&staging)?);
    if into_is == FolderAt::NotEmpty {
        return Err(format!("{} is not empty: every file there must be this run's", into.display()));
    }
    if staging_is == FolderAt::NotEmpty {
        return Err(format!(
            "{} is not empty: a relabel stopped there before it put anything in {} (it moves the staging folder there in \
             one rename, last). Its files are copies or links of the old folder's, which is as it was: look, then remove it",
            staging.display(),
            into.display()
        ));
    }
    std::fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    let mut done = Vec::with_capacity(maps.len());
    for map in maps {
        done.push(relabel_built(from, &map.old, &staging, &map.new).map_err(|why| format!("{}: {why}", map.project))?);
    }
    let mut digests = Vec::with_capacity(maps.len());
    for map in maps {
        digests.push(store.read_built_grid_sight(&map.project, &staging).map_err(|why| {
            format!("{}: {why}: nothing put in {}; the relabelled files are in {} for a look", map.project, into.display(), staging.display())
        })?);
    }
    // `into` is empty or absent (checked above): the staging folder takes its place in one rename (rename(2) replaces an
    // empty folder in the same step), so `into` is never half filled and no moment has neither folder.
    std::fs::rename(&staging, &into).map_err(|e| format!("{} -> {}: {e}", staging.display(), into.display()))?;
    Ok(done.into_iter().zip(digests).map(|(files, digests)| Relabelled { files, digests }).collect())
}

/// [maps in parallel] [`prebuild`] with up to `at_once` maps built at a time (1: [`prebuild`] itself, one store for every map).
///
/// Each map is built by a store of its own (`store` again: the same keys, the same built folder), so no build waits for
/// another's turn; projects that share a built file (one geometry: the same grid or sight tree) stay one group on one store,
/// built one after another, so the second shares or reads the file and two builds never write one name. The groups start
/// largest map file first (the longest builds, so the pre-build does not end on one long build alone), `at_once` at a time; a
/// group's store, and its map, is dropped when its group is done. Then the read-back as [`prebuild`]'s, a new store a group, the
/// same way. The answer is in `projects`' order; on a failure no further group starts, and the first failed project in that order
/// is the Err.
///
/// What is built does not change: a map's files are a function of its map file, the game data and the tuning, whatever runs
/// beside its build. The builds' job threads share the process's budget when the caller has set one
/// ([`mapdata::grid::budget`]); without one each build runs its jobs on the machine's threads as if alone.
pub fn prebuild_at_once(
    store: impl Fn() -> Arc<Maps>,
    projects: &[String],
    limit: std::time::Duration,
    at_once: usize,
) -> Result<Vec<Prebuilt>, String> {
    if at_once <= 1 || projects.len() <= 1 {
        return prebuild(store, projects, limit);
    }
    let digests = |base: &TacticsBase| [base.world.grid.digest(), base.world.sight.digest(), base.digest()];
    // The groups: projects joined by a shared file name, each group's projects in `projects`' order, the largest group first.
    let probe = store();
    let mut names = Vec::with_capacity(projects.len());
    for project in projects {
        names.push(probe.built_file_names(project).map_err(|why| format!("{project}: {why}"))?);
    }
    let bytes: Vec<u64> = projects.iter().map(|project| probe.map_file_bytes(project)).collect();
    drop(probe);
    let mut groups = groups_by_shared_name(&names);
    groups.sort_by_key(|group| (std::cmp::Reverse(group.iter().map(|&i| bytes[i]).sum::<u64>()), group[0]));
    let built = each_group(&store, &groups, projects.len(), at_once, |maps, at| {
        let project = &projects[at];
        let started = Instant::now();
        let base = ready(maps, project, limit)?;
        let made = maps.made(project).ok_or_else(|| format!("{project}: ready with no build"))?;
        let memo = maps.memo_run(project);
        Ok(Prebuilt { project: project.clone(), made, seconds: started.elapsed().as_secs_f32(), digests: digests(&base), memo })
    })?;
    each_group(&store, &groups, projects.len(), at_once, |maps, at| {
        let map = &built[at];
        let base = ready(maps, &map.project, limit)?;
        let made = maps.made(&map.project).ok_or_else(|| format!("{}: ready with no build", map.project))?;
        if !made.none_built() {
            return Err(format!("{}: a restart built it again ({made:?}): its files are not where the server looks", map.project));
        }
        if digests(&base) != map.digests {
            return Err(format!("{}: read back otherwise than built ({:?} vs {:?})", map.project, digests(&base), map.digests));
        }
        Ok(())
    })?;
    Ok(built)
}

/// [maps in parallel] The indices of `names` (each project's built file names) in groups: two projects with a file name in
/// common are in one group, and so are projects joined through a third. Each group's indices rise; the groups are in the order
/// of their first index.
fn groups_by_shared_name(names: &[[String; 3]]) -> Vec<Vec<usize>> {
    let mut group_of: Vec<usize> = (0..names.len()).collect();
    let mut first_with: HashMap<&str, usize> = HashMap::new();
    for (at, files) in names.iter().enumerate() {
        for file in files {
            let other = *first_with.entry(file.as_str()).or_insert(at);
            // Joined: every project of the later group moves to the earlier one.
            let (keep, moved) = (group_of[at].min(group_of[other]), group_of[at].max(group_of[other]));
            if keep != moved {
                for group in group_of.iter_mut().filter(|group| **group == moved) {
                    *group = keep;
                }
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for first in 0..names.len() {
        let members: Vec<usize> = (0..names.len()).filter(|&at| group_of[at] == first).collect();
        if !members.is_empty() {
            groups.push(members);
        }
    }
    groups
}

/// [maps in parallel] `job` for every project of every group (`groups`: indices under `count`), each group on a store of its
/// own from `store` and on one thread, its projects in order; `at_once` groups at a time, in `groups`' order. The answers by
/// project index. After a failure no further project starts: the builds that run end, every later project is left, and the
/// Err is the failed project's of the lowest index. A panic in a group's thread stops the others the same way and is the
/// caller's panic.
fn each_group<T: Send>(
    store: &impl Fn() -> Arc<Maps>,
    groups: &[Vec<usize>],
    count: usize,
    at_once: usize,
    job: impl Fn(&Maps, usize) -> Result<T, String> + Sync,
) -> Result<Vec<T>, String> {
    // A store a group, made here (the caller's thread); each is taken by the thread that runs its group and dropped with it.
    let stores: Vec<Mutex<Option<Arc<Maps>>>> = groups.iter().map(|_| Mutex::new(Some(store()))).collect();
    let answers: Mutex<Vec<Option<Result<T, String>>>> = Mutex::new((0..count).map(|_| None).collect());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::atomic::AtomicBool::new(false);
    /// Sets `failed` when its thread ends by a panic: the other threads start nothing more, and the panic is the scope's.
    struct StopAtPanic<'a>(&'a std::sync::atomic::AtomicBool);
    impl Drop for StopAtPanic<'_> {
        fn drop(&mut self) {
            if std::thread::panicking() {
                self.0.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }
    std::thread::scope(|scope| {
        for _ in 0..at_once.min(groups.len()) {
            scope.spawn(|| {
                let _stop = StopAtPanic(&failed);
                loop {
                    let group = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if group >= groups.len() || failed.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let Some(maps) = stores[group].lock().unwrap_or_else(|p| p.into_inner()).take() else { continue };
                    for &at in &groups[group] {
                        if failed.load(std::sync::atomic::Ordering::Relaxed) {
                            break;
                        }
                        let answer = job(&maps, at);
                        let stop = answer.is_err();
                        answers.lock().unwrap_or_else(|p| p.into_inner())[at] = Some(answer);
                        if stop {
                            failed.store(true, std::sync::atomic::Ordering::Relaxed);
                            break;
                        }
                    }
                }
            });
        }
    });
    let answers = answers.into_inner().unwrap_or_else(|p| p.into_inner());
    let mut out = Vec::with_capacity(count);
    let mut left = None;
    for (at, answer) in answers.into_iter().enumerate() {
        match answer {
            Some(Ok(value)) => out.push(value),
            Some(Err(why)) => return Err(why),
            None => left = left.or(Some(at)),
        }
    }
    match left {
        None => Ok(out),
        Some(at) => Err(format!("project {at} of {count} was not reached and no project failed")),
    }
}

/// Bytes a built world holds: the grid, the sight tree and what is left of
/// the map's meshes (the objectives are a few kB).
pub fn world_bytes(world: &World) -> usize {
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
pub(crate) mod tests {
    use std::time::Duration;

    use mapdata::{Library, Placement, Spawn, Vec3, WalkerBehaviour};

    use super::*;

    /// A 20 × 20 m floor that walkers and bullets both meet, with a spawn
    /// for each team.
    pub(crate) fn tiny_map(project: &str) -> MapData {
        let floor = Library {
            name: "floor".into(),
            vertices: vec![
                Vec3::new(-10.0, 0.0, -10.0),
                Vec3::new(10.0, 0.0, -10.0),
                Vec3::new(10.0, 0.0, 10.0),
                Vec3::new(-10.0, 0.0, 10.0),
            ],
            faces: vec![
                mapdata::library::Face::unknown([0, 2, 1], WalkerBehaviour::Walk),
                mapdata::library::Face::unknown([0, 3, 2], WalkerBehaviour::Walk),
            ],
            primitives: 0,
        };
        let spawn = |team: i32, x: f32| Spawn {
            position: Vec3::new(x, 0.0, 0.0),
            rotation: Vec3::ZERO,
            team,
            priority: 0,
            point_id: team,
            layer: "default".into(),
        };
        MapData {
            project: project.into(),
            levelmap_min: Vec3::new(-10.0, 0.0, -10.0),
            levelmap_max: Vec3::new(10.0, 1.0, 10.0),
            spawns: vec![spawn(0, -5.0), spawn(1, 5.0)],
            libraries: vec![floor],
            placements: vec![Placement {
                library: 0,
                position: Vec3::ZERO,
                rotation: Vec3::ZERO,
                cgroup: 10,
                cmask: 20,
            }],
            ..MapData::default()
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("srp-maps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// What the build thread of `project` is doing, for a build that does not finish in time: whether it ended
    /// (and with what panic), else the step it is in and for how long.
    fn build_report(maps: &Maps, project: &str) -> String {
        let mut builders = maps.builders.lock().unwrap_or_else(|p| p.into_inner());
        let Some(handle) = builders.remove(project) else {
            return "no build thread was started for it".to_owned();
        };
        let id = handle.thread().id();
        let at = stage::of(id).map_or_else(
            || "no step recorded".to_owned(),
            |(step, detail, since)| format!("step \"{step}\" {detail} for {since:?}"),
        );
        if handle.is_finished() {
            return match handle.join() {
                Ok(()) => format!("the build thread ended without a result in the store ({at})"),
                Err(payload) => {
                    let why = payload
                        .downcast_ref::<&str>()
                        .map(|s| (*s).to_owned())
                        .or_else(|| payload.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "a payload that is no text".to_owned());
                    format!("the build thread panicked: {why} ({at})")
                }
            };
        }
        let report = format!("the build thread is still running: {at}");
        builders.insert(project.to_owned(), handle);
        report
    }

    fn wait_ready(maps: &Maps, project: &str, limit: Duration) -> Arc<TacticsBase> {
        let started = Instant::now();
        loop {
            match maps.get(project) {
                MapState::Ready(base) => return base,
                MapState::Loading if started.elapsed() < limit => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                other => panic!(
                    "{project}: {other:?} after {:?}; {}",
                    started.elapsed(),
                    build_report(maps, project)
                ),
            }
        }
    }

    /// The diagnosis of a build that does not finish names its thread and step.
    #[test]
    fn a_build_that_does_not_finish_in_time_is_reported_with_its_step() {
        let dir = temp_dir("report");
        let project = "tiny/day_4";
        tiny_map(project)
            .write(&dir.join(mapdata::format::file_name(project)))
            .unwrap();
        let maps = Maps::new(Some(dir.clone()));
        // Holding the build turn keeps the thread from starting its work: it waits, with no step yet.
        let turn = maps.builds.lock().unwrap();
        assert!(matches!(maps.get(project), MapState::Loading));
        std::thread::sleep(Duration::from_millis(50));
        let report = build_report(&maps, project);
        assert!(report.contains("still running"), "{report}");
        drop(turn);
        let _ = wait_ready(&maps, project, Duration::from_secs(10));
        // In the store: the thread ended cleanly, and its last step is on record.
        let report = build_report(&maps, project);
        assert!(report.contains("ended without a result"), "{report}");
        assert!(report.contains("putting the map in the store"), "{report}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn no_directory_means_no_map() {
        let maps = Maps::new(None);
        maps.request("level_01/day_4");
        assert!(matches!(maps.get("level_01/day_4"), MapState::Absent(_)));
    }

    #[test]
    fn a_missing_file_is_absent_with_its_name() {
        let dir = temp_dir("missing");
        let maps = Maps::new(Some(dir.clone()));
        let MapState::Absent(reason) = maps.get("level_09/day_4") else {
            panic!("a missing file must be absent");
        };
        assert!(reason.contains("level_09_day_4.mapdata"), "{reason}");
        // Remembered: still absent, nothing started.
        assert!(matches!(maps.get("level_09/day_4"), MapState::Absent(_)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_file_is_absent() {
        let dir = temp_dir("damaged");
        std::fs::write(dir.join("broken_day_4.mapdata"), b"SRPMAPD\0nonsense").unwrap();
        let maps = Maps::new(Some(dir.clone()));
        let started = Instant::now();
        let reason = loop {
            match maps.get("broken/day_4") {
                MapState::Absent(reason) => break reason,
                MapState::Loading if started.elapsed() < Duration::from_secs(10) => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                other => panic!("{other:?}"),
            }
        };
        assert!(reason.contains("broken_day_4.mapdata"), "{reason}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_map_loads_in_the_background_and_is_shared() {
        let dir = temp_dir("tiny");
        let project = "tiny/day_4";
        tiny_map(project)
            .write(&dir.join(mapdata::format::file_name(project)))
            .unwrap();
        let maps = Maps::new(Some(dir.clone()));
        maps.request(project);
        // The build is on its own thread: the first look finds it loading
        // or (on a fast machine, rarely) done.
        assert!(matches!(
            maps.get(project),
            MapState::Loading | MapState::Ready(_)
        ));
        let base = wait_ready(&maps, project, Duration::from_secs(10));
        let world = base.world.clone();
        assert_eq!(world.map.project, project);
        assert_eq!(base.marking(), Maps::marking());
        // The meshes went once the grid and the tree were built.
        assert!(world.map.libraries.is_empty() && world.map.placements.is_empty());
        let a = world.grid.locate(Vec3::new(-5.0, 0.0, 0.0), 1.0).unwrap();
        let b = world.grid.locate(Vec3::new(5.0, 0.0, 0.0), 1.0).unwrap();
        assert!(world.grid.path(a, b).is_some());
        let MapState::Ready(again) = maps.get(project) else {
            panic!("a built world stays ready");
        };
        assert!(Arc::ptr_eq(&base, &again));
        assert!(format!("{maps:?}").contains(project));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_built_grid_and_tree_are_written_and_read_by_the_next_store() {
        let dir = temp_dir("built");
        let project = "tiny/day_4";
        tiny_map(project)
            .write(&dir.join(mapdata::format::file_name(project)))
            .unwrap();
        let wait = Duration::from_secs(10);
        let first = wait_ready(&Maps::new(Some(dir.clone())), project, wait);
        let files: Vec<String> = std::fs::read_dir(dir.join(BUILT_DIR))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(files.len(), 3, "{files:?}");
        assert!(files.iter().any(|name| name.starts_with("grid-")));
        assert!(files.iter().any(|name| name.starts_with("sight-")));
        assert!(files.iter().any(|name| name.starts_with("tactics-")));
        // The names a release checks for (`srp-build-maps --files`) are the files the build wrote, nothing built.
        let mut named = Maps::new(Some(dir.clone())).built_file_names(project).unwrap().to_vec();
        let mut written = files.clone();
        named.sort();
        written.sort();
        assert_eq!(named, written);
        // A new store (a restart) reads them: the same grid and tree.
        let second = wait_ready(&Maps::new(Some(dir.clone())), project, wait);
        assert!(!Arc::ptr_eq(&first.world.grid, &second.world.grid));
        assert_eq!(first.world.grid.digest(), second.world.grid.digest());
        assert_eq!(first.world.sight.digest(), second.world.sight.digest());
        assert_eq!(first.digest(), second.digest());
        // A damaged file is built again and written over.
        for name in &files {
            let path = dir.join(BUILT_DIR).join(name);
            let mut bytes = std::fs::read(&path).unwrap();
            let middle = bytes.len() / 2;
            bytes[middle] ^= 0x55;
            std::fs::write(&path, bytes).unwrap();
        }
        let third = wait_ready(&Maps::new(Some(dir.clone())), project, wait);
        assert_eq!(first.digest(), third.digest());
        for name in &files {
            let path = dir.join(BUILT_DIR).join(name);
            let key = u64::from_str_radix(&name[name.len() - 20..name.len() - 4], 16).unwrap();
            let fine = if name.starts_with("grid-") {
                WalkGrid::read(&path, key, GridTuning::default().body()).is_ok()
            } else if name.starts_with("sight-") {
                RayTree::read(&path, key).is_ok()
            } else {
                TacticsBase::read(&path, key, third.world.clone(), Maps::marking()).is_ok()
            };
            assert!(fine, "{name} written over");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [maps in parallel] Projects are grouped by a shared built file, also through a third project.
    #[test]
    fn projects_that_share_a_built_file_are_one_group() {
        let names = |rows: &[[&str; 3]]| rows.iter().map(|row| row.map(str::to_owned)).collect::<Vec<_>>();
        let apart = names(&[["g1", "s1", "t1"], ["g2", "s2", "t2"], ["g3", "s3", "t3"]]);
        assert_eq!(groups_by_shared_name(&apart), vec![vec![0], vec![1], vec![2]]);
        // 0 and 2 share a sight tree; 1 and 3 a grid; 4 joins 3 by its sight tree, so 1, 3 and 4 are one group.
        let shared = names(&[["g1", "s1", "t1"], ["g2", "s2", "t2"], ["g3", "s1", "t3"], ["g2", "s4", "t4"], ["g5", "s4", "t5"], ["g6", "s6", "t6"]]);
        assert_eq!(groups_by_shared_name(&shared), vec![vec![0, 2], vec![1, 3, 4], vec![5]]);
        // A later project joins two groups made before it.
        let joined = names(&[["g1", "s1", "t1"], ["g2", "s2", "t2"], ["g1", "s2", "t3"]]);
        assert_eq!(groups_by_shared_name(&joined), vec![vec![0, 1, 2]]);
    }

    /// [maps in parallel] Maps pre-built three at a time are the maps pre-built one at a time: the same files, byte for byte,
    /// the same digests, in the projects' order; two projects of one geometry (one grid and sight tree) are built on one store,
    /// the second sharing them; and a project with no map file fails the pre-build by its name.
    #[test]
    fn maps_prebuilt_at_once_are_the_maps_prebuilt_one_by_one() {
        let dir = temp_dir("prebuilt-at-once");
        let projects: Vec<String> = ["tiny_a/day_4", "tiny_b/day_4", "tiny_c/day_4", "tiny_a/day_2", "tiny_d/day_4"].map(str::to_owned).to_vec();
        for project in &projects {
            // Each level its own geometry (a floor of its own size); tiny_a's two weathers the same.
            let mut map = tiny_map(project);
            let grow = match project.split('/').next().unwrap() {
                "tiny_a" => 0.0,
                "tiny_b" => 1.0,
                "tiny_c" => 2.0,
                _ => 3.0,
            };
            for library in &mut map.libraries {
                for v in &mut library.vertices {
                    v.x *= 1.0 + 0.125 * grow;
                }
            }
            map.write(&dir.join(mapdata::format::file_name(project))).unwrap();
        }
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let files = |built: &Path| {
            let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(built)
                .unwrap()
                .map(|entry| entry.unwrap())
                .map(|entry| (entry.file_name().into_string().unwrap(), std::fs::read(entry.path()).unwrap()))
                .collect();
            files.sort();
            files
        };
        let (one, three) = (dir.join("built-one"), dir.join("built-three"));
        let store_one = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(one.clone()), &tuning, AtLoad::Build);
        let store_three = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(three.clone()), &tuning, AtLoad::Build);
        let by_one = prebuild(store_one, &projects, Duration::from_secs(120)).unwrap();
        let at_once = prebuild_at_once(store_three, &projects, Duration::from_secs(120), 3).unwrap();
        assert_eq!(by_one.len(), projects.len());
        for (a, b) in by_one.iter().zip(&at_once) {
            assert_eq!((&a.project, a.digests), (&b.project, b.digests));
        }
        let (files_one, files_three) = (files(&one), files(&three));
        assert!(files_one.len() >= 3 * 4, "{} files", files_one.len());
        assert_eq!(files_one.iter().map(|(name, _)| name).collect::<Vec<_>>(), files_three.iter().map(|(name, _)| name).collect::<Vec<_>>());
        assert!(files_one == files_three, "the files differ");
        // A project with no map file: the pre-build fails by its name.
        let missing: Vec<String> = projects.iter().cloned().chain(["none/day_4".to_owned()]).collect();
        let four = dir.join("built-missing");
        let store_missing = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(four.clone()), &tuning, AtLoad::Build);
        let why = prebuild_at_once(store_missing, &missing, Duration::from_secs(120), 3).unwrap_err();
        assert!(why.contains("none/day_4"), "{why}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A197: the maps built ahead of a release (`srp-build-maps`: [`prebuild`] through [`crate::v026g::bot_maps`]) are what
    /// the server's own store (`parse_mapdata_dir`, as the server makes it from its settings) reads at load, grid, sight
    /// tree and tactics alike, with the same digests: their keys are the server's.
    #[test]
    fn a_prebuilt_map_is_read_by_the_servers_store() {
        let dir = temp_dir("prebuilt");
        let built = dir.join("built");
        let project = "tiny/day_4";
        tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(built.clone()), &tuning, AtLoad::Build);
        let done = prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap();
        assert_eq!(done.len(), 1);
        assert!(done[0].made.grid == Source::Built && done[0].made.sight == Source::Built && done[0].made.tactics == Source::Built);
        let server = crate::v026g::parse_mapdata_dir(
            dir.to_str(),
            KEEP as u32,
            AT_ONCE as u32,
            built.to_str(),
            &tuning,
            AtLoad::Refuse,
        )
        .unwrap();
        let base = wait_ready(&server, project, Duration::from_secs(10));
        assert_eq!(server.made(project), Some(Made { grid: Source::Read, sight: Source::Read, tactics: Source::Read }));
        assert_eq!([base.world.grid.digest(), base.world.sight.digest(), base.digest()], done[0].digests);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A pre-build a restart would not read back fails the run (here: a store that keeps no files), naming the map.
    #[test]
    fn a_prebuild_whose_files_a_restart_does_not_find_fails() {
        let dir = temp_dir("prebuilt-none");
        let project = "tiny/day_4";
        tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let store = || Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, None, GridTuning::default());
        let why = prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap_err();
        assert!(why.starts_with("tiny/day_4: a restart built it again"), "{why}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [incremental grids] A 12 × 8 m map of a floor and a 1.30 m top beside it, over a wall: rim jumps for the grid's memo
    /// sites to fly. Both spawns on the floor.
    fn step_map(project: &str) -> MapData {
        use mapdata::library::Face;
        let top = 1.30;
        let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let vertices = vec![
            // The floor, x -6..1.
            v(-6.0, 0.0, -4.0),
            v(1.0, 0.0, -4.0),
            v(1.0, 0.0, 4.0),
            v(-6.0, 0.0, 4.0),
            // The top, x 1..6.
            v(1.0, top, -4.0),
            v(6.0, top, -4.0),
            v(6.0, top, 4.0),
            v(1.0, top, 4.0),
        ];
        let faces = vec![
            Face::unknown([0, 2, 1], WalkerBehaviour::Walk),
            Face::unknown([0, 3, 2], WalkerBehaviour::Walk),
            Face::unknown([4, 6, 5], WalkerBehaviour::Walk),
            Face::unknown([4, 7, 6], WalkerBehaviour::Walk),
            // The wall at x 1, facing the floor.
            Face::unknown([1, 2, 7], WalkerBehaviour::BySlope),
            Face::unknown([1, 7, 4], WalkerBehaviour::BySlope),
        ];
        let mut map = tiny_map(project);
        (map.levelmap_min, map.levelmap_max) = (Vec3::new(-6.0, 0.0, -4.0), Vec3::new(6.0, 3.0, 4.0));
        map.libraries = vec![Library { name: "step".into(), vertices, faces, primitives: 0 }];
        for (spawn, x) in map.spawns.iter_mut().zip([-5.0, -3.0]) {
            spawn.position = Vec3::new(x, 0.0, 0.0);
        }
        map
    }

    /// [incremental grids] A pre-build through the grid's job memo ([`GridMemo`], `srp-build-maps` with `SRP_GRID_MEMO`) writes
    /// the full build's files, byte for byte: a memo filled by one pre-build (`write-only`: every job runs and is stored) and
    /// taken whole by the next (`use`: every job a hit), each beside a pre-build with no memo, on the server's tuning.
    #[test]
    fn a_prebuild_through_the_grid_memo_writes_the_full_builds_files() {
        let dir = temp_dir("prebuilt-memo");
        let project = "step/day_4";
        step_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let memo_dir = dir.join("memo");
        let prebuilt = |name: &str, grid_memo: Option<GridMemo>| {
            let built = dir.join(name);
            let store = || {
                crate::v026g::bot_maps_with_memo(
                    dir.clone(),
                    KEEP,
                    AT_ONCE,
                    Some(built.clone()),
                    &tuning,
                    AtLoad::Build,
                    grid_memo.clone(),
                )
            };
            let done = prebuild(store, &[project.to_owned()], Duration::from_secs(600)).unwrap().remove(0);
            let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&built)
                .unwrap()
                .map(|e| {
                    let e = e.unwrap();
                    (e.file_name().into_string().unwrap(), std::fs::read(e.path()).unwrap())
                })
                .collect();
            files.sort();
            (done, files)
        };
        let (full, full_files) = prebuilt("built-off", None);
        assert!(full.memo.is_none(), "no memo, no memo counts");
        assert_eq!(full_files.len(), 3, "grid, sight tree, tactics");
        let same = |files: &[(String, Vec<u8>)], what: &str| {
            assert_eq!(files.len(), full_files.len(), "{what}");
            for ((name, bytes), (full_name, full_bytes)) in files.iter().zip(&full_files) {
                assert_eq!(name, full_name, "{what}: the same keys");
                assert!(bytes == full_bytes, "{what}: {name} is not the full build's");
            }
        };
        let (written, written_files) = prebuilt("built-write-only", GridMemo::new(Mode::WriteOnly, memo_dir.clone()));
        let w = written.memo.clone().expect("the memo's counts");
        assert!(w.items > 0 && w.hits == 0 && w.misses == w.items && w.errors == 0, "write-only: {w:?}");
        assert!(w.table.contains("rim.line"), "the rim sites ran: {}", w.table);
        assert_eq!(written.digests, full.digests, "write-only");
        same(&written_files, "write-only");
        let (used, used_files) = prebuilt("built-use", GridMemo::new(Mode::Use, memo_dir.clone()));
        let u = used.memo.clone().expect("the memo's counts");
        // Every job a hit but the escaped ones, which no build stores (marked by write-only, run again here).
        assert!(
            u.items == w.items && u.misses == u.escaped && u.hits + u.misses == u.items && u.errors == 0,
            "use: every job a hit but the escaped: {u:?}"
        );
        assert_eq!(u.folder, w.folder, "the world's folder");
        assert_eq!(used.digests, full.digests, "use");
        same(&used_files, "use");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [A197] The keys carry the tuning's grid: a server tuned otherwise than the pre-build does not find its grid. It builds
    /// nothing at load (the server's default): the map is not pre-built, its ERROR line names the file it wanted, and the
    /// match's bots run the stage 0 script (`game/driven.rs`). Asked to (`SRP_BOT_MAPS_BUILD_AT_LOAD=on`), it builds it.
    #[test]
    fn a_server_tuned_otherwise_builds_nothing_and_its_bots_run_the_script() {
        let dir = temp_dir("prebuilt-other");
        let built = dir.join("built");
        let project = "tiny/day_4";
        tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(built.clone()), &tuning, AtLoad::Build);
        prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap();
        let other = crate::v026g::bots::tuning::Tuning {
            grid: GridTuning { client_numbers: false, gap_links: false, ..GridTuning::default() },
            ..Default::default()
        };
        let server =
            crate::v026g::parse_mapdata_dir(dir.to_str(), KEEP as u32, AT_ONCE as u32, built.to_str(), &other, AtLoad::Refuse).unwrap();
        let started = Instant::now();
        let reason = loop {
            match server.get(project) {
                MapState::NotPrebuilt(reason) => break reason,
                MapState::Loading if started.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(5)),
                other => panic!("{other:?}"),
            }
        };
        let [wanted, _, _] = server.built_file_names(project).unwrap();
        assert!(matches!(reason, Unbuilt::Missing { .. }) && reason.to_string().contains(&wanted), "{reason}");
        assert_eq!(reason.after_the_lobby(), "files removed after the lobby check");
        let line = not_prebuilt_line(project, &reason);
        assert!(line.contains("stage 0 script") && line.contains(AtLoad::ENV) && line.contains(&wanted), "{line}");
        assert_eq!(server.made(project), None, "nothing built");
        // Not kept: the next ask reads again (files put in since are found), and is told so again.
        let started = Instant::now();
        loop {
            match server.get(project) {
                MapState::NotPrebuilt(_) => break,
                MapState::Loading if started.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(5)),
                other => panic!("asked again: {other:?}"),
            }
        }
        let local =
            crate::v026g::parse_mapdata_dir(dir.to_str(), KEEP as u32, AT_ONCE as u32, built.to_str(), &other, AtLoad::Build).unwrap();
        wait_ready(&local, project, Duration::from_secs(10));
        assert_eq!(local.made(project).map(|made| made.grid), Some(Source::Built));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn projects_of_one_geometry_share_their_grid_and_tree() {
        let dir = temp_dir("shared");
        let write = |project: &str, map: MapData| {
            map.write(&dir.join(mapdata::format::file_name(project)))
                .unwrap();
        };
        write("tiny/day_4", tiny_map("tiny/day_4"));
        write("tiny/rain_4", tiny_map("tiny/rain_4"));
        // Another floor height: another grid and tree.
        let mut raised = tiny_map("tiny/evening_4");
        raised.placements[0].position = Vec3::new(0.0, 0.5, 0.0);
        write("tiny/evening_4", raised);
        let maps = Maps::with_keep(Some(dir.clone()), 3);
        let wait = Duration::from_secs(10);
        let day = wait_ready(&maps, "tiny/day_4", wait);
        let rain = wait_ready(&maps, "tiny/rain_4", wait);
        let evening = wait_ready(&maps, "tiny/evening_4", wait);
        assert!(
            !Arc::ptr_eq(&day, &rain),
            "each project has its own tactics"
        );
        assert_eq!(rain.world.map.project, "tiny/rain_4");
        assert!(Arc::ptr_eq(&day.world.grid, &rain.world.grid));
        assert!(Arc::ptr_eq(&day.world.sight, &rain.world.sight));
        assert!(!Arc::ptr_eq(&day.world.grid, &evening.world.grid));
        assert!(!Arc::ptr_eq(&day.world.sight, &evening.world.sight));
        // A shared grid is the grid the project builds on its own.
        let defaults = crate::v026g::bots::tuning::Tuning::default();
        let alone = World::build_with_links(
            tiny_map("tiny/rain_4"),
            mapdata::CELL,
            defaults.grid_body(),
            defaults.off_mesh_links(),
        );
        assert_eq!(rain.world.grid.digest(), alone.grid.digest());
        assert_eq!(rain.world.sight.digest(), alone.sight.digest());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A tuning file's `grid` keys reach the server's grids (A137): the maps are built as the loaded tuning says, not
    /// as the code's defaults.
    #[test]
    fn the_grids_are_built_as_the_servers_tuning_says() {
        let dir = temp_dir("tuned-grid");
        tiny_map("tiny/day_4").write(&dir.join(mapdata::format::file_name("tiny/day_4"))).unwrap();
        let grid_tuning = GridTuning { client_numbers: false, gap_links: false, ..GridTuning::default() };
        assert_ne!(grid_tuning, GridTuning::default());
        let wait = Duration::from_secs(10);
        let tuned = wait_ready(
            &Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, None, grid_tuning.clone()),
            "tiny/day_4",
            wait,
        );
        let alone = World::build_with_links(
            tiny_map("tiny/day_4"),
            mapdata::CELL,
            grid_tuning.body(),
            grid_tuning.off_mesh_links(),
        );
        assert_eq!(tuned.world.grid.digest(), alone.grid.digest());
        let default = wait_ready(&Maps::configured(Some(dir.clone()), KEEP, AT_ONCE, None, GridTuning::default()), "tiny/day_4", wait);
        assert_ne!(tuned.world.grid.digest(), default.world.grid.digest(), "the body is in the grid");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [A346] A world built as the bench and the tests build theirs (`World::build_with`, from the tuning's grid body, links and
    /// tables) is the server's: the same grid digest and the same derived tables (`mapdata::GridExtras`), built here or read back
    /// from the store's built file, with the tables off and on. The bench was blind twice to a table only the store added.
    #[test]
    fn a_bench_world_is_the_map_stores_world() {
        let dir = temp_dir("bench-world");
        let built = temp_dir("bench-world-built");
        tiny_map("tiny/day_4").write(&dir.join(mapdata::format::file_name("tiny/day_4"))).unwrap();
        let wait = Duration::from_secs(10);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let (wall_clearance, open_sides) = (tuning.needs_wall_clearance(), tuning.needs_open_sides());
        let bench =
            World::build_with_extras(tiny_map("tiny/day_4"), mapdata::CELL, tuning.grid_body(), tuning.off_mesh_links(), tuning.grid_extras());
        // Built by the store, then read back from its built file by a second store.
        for _ in 0..2 {
            let store = Maps::configured_for(
                Some(dir.clone()),
                KEEP,
                AT_ONCE,
                Some(built.clone()),
                tuning.grid.clone(),
                wall_clearance,
                open_sides,
                AtLoad::Build,
            );
            let served = wait_ready(&store, "tiny/day_4", wait);
            assert_eq!(served.world.grid.digest(), bench.grid.digest());
            assert_eq!(mapdata::GridExtras::held_by(&served.world.grid), mapdata::GridExtras::held_by(&bench.grid));
        }
        let (clearances, sides, walker, hold, pull_walk) = mapdata::GridExtras::held_by(&bench.grid);
        assert_eq!((clearances, sides), (wall_clearance, open_sides.is_some()));
        assert!(hold.is_none());
        assert!(pull_walk);
        assert!(walker > 0, "the client's walker is always kept");
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(built);
    }

    /// [A346] [`a_bench_world_is_the_map_stores_world`] on real maps: `SRP_MAPDATA_DIR` (the map files), `SRP_A346_PROJECTS`
    /// (comma-separated projects), the tuning `SRP_BENCH_TUNING` (JSON over the defaults, `{}` if unset). Prints each map's
    /// digests and tables both ways.
    #[test]
    #[ignore = "real maps; minutes a map"]
    fn bench_worlds_are_the_stores_on_real_maps() {
        let dir = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
        let projects = std::env::var("SRP_A346_PROJECTS").expect("SRP_A346_PROJECTS");
        let tuning: crate::v026g::bots::tuning::Tuning =
            serde_json::from_str(&std::env::var("SRP_BENCH_TUNING").unwrap_or_else(|_| "{}".into())).expect("SRP_BENCH_TUNING");
        let (wall_clearance, open_sides) = (tuning.needs_wall_clearance(), tuning.needs_open_sides());
        for project in projects.split(',').filter(|p| !p.is_empty()) {
            let path = dir.join(mapdata::format::file_name(project));
            let map = MapData::from_bytes(&std::fs::read(&path).expect("map file")).expect("map");
            let bench = World::build_with_extras(map, mapdata::CELL, tuning.grid_body(), tuning.off_mesh_links(), tuning.grid_extras());
            let store = Maps::configured_for(Some(dir.clone()), KEEP, AT_ONCE, None, tuning.grid.clone(), wall_clearance, open_sides, AtLoad::Build);
            let served = wait_ready(&store, project, Duration::from_secs(1800));
            let (a, b) = (bench.grid.digest(), served.world.grid.digest());
            let (ta, tb) = (mapdata::GridExtras::held_by(&bench.grid), mapdata::GridExtras::held_by(&served.world.grid));
            println!("A346 {project}: bench {a:?} {ta:?} store {b:?} {tb:?} {}", if a == b && ta == tb { "EQUAL" } else { "DIFFER" });
            assert_eq!((a, ta), (b, tb), "{project}");
        }
    }

    #[test]
    fn the_least_recently_used_world_is_dropped_but_kept_while_held() {
        let dir = temp_dir("lru");
        let projects = ["a/day_4", "b/day_4", "c/day_4"];
        for project in projects {
            tiny_map(project)
                .write(&dir.join(mapdata::format::file_name(project)))
                .unwrap();
        }
        let maps = Maps::with_keep(Some(dir.clone()), 2);
        let wait = Duration::from_secs(10);
        let a = wait_ready(&maps, "a/day_4", wait);
        let b = wait_ready(&maps, "b/day_4", wait);
        drop(b);
        // a used again after b: b is the oldest when c comes.
        wait_ready(&maps, "a/day_4", wait);
        wait_ready(&maps, "c/day_4", wait);
        let cache = lock(&maps.cache);
        assert!(matches!(cache.entries["a/day_4"], Entry::Ready { .. }));
        assert!(matches!(cache.entries["c/day_4"], Entry::Ready { .. }));
        let Entry::Dropped(b, _) = &cache.entries["b/day_4"] else {
            panic!("b must be dropped");
        };
        assert!(b.upgrade().is_none(), "nothing holds b");
        drop(cache);
        // a dropped while held comes back without a build.
        wait_ready(&maps, "b/day_4", wait);
        let cache = lock(&maps.cache);
        let Entry::Dropped(dropped, _) = &cache.entries["a/day_4"] else {
            panic!("a must be dropped now");
        };
        assert!(Arc::ptr_eq(&dropped.upgrade().unwrap(), &a));
        drop(cache);
        let MapState::Ready(back) = maps.get("a/day_4") else {
            panic!("a is held, so it is ready at once");
        };
        assert!(Arc::ptr_eq(&back, &a));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One map in memory at a time: a match on another map waits while
    /// one holds the first (its tactics or only its world), and the map
    /// no match holds any more is dropped to make room; a match on the map
    /// in memory has it at once.
    #[test]
    fn one_map_at_a_time_waits_for_room_and_drops_the_idle_one() {
        let dir = temp_dir("at-once");
        for project in ["a/day_4", "b/day_4", "c/day_4"] {
            tiny_map(project)
                .write(&dir.join(mapdata::format::file_name(project)))
                .unwrap();
        }
        let maps = Maps::configured(Some(dir.clone()), 1, 1, None, GridTuning::default());
        let wait = Duration::from_secs(10);
        let a = wait_ready(&maps, "a/day_4", wait);
        // A match holds a: b waits, and so does it again.
        for _ in 0..2 {
            let MapState::Waiting(why) = maps.get("b/day_4") else {
                panic!("b must wait while a is held");
            };
            assert!(why.contains("a/day_4"), "{why}");
        }
        // Another match on a has it at once.
        let MapState::Ready(again) = maps.get("a/day_4") else {
            panic!("a is in memory");
        };
        assert!(Arc::ptr_eq(&again, &a));
        drop(again);
        // Held by its world only (tactics of a match's own margin): still
        // held.
        let world = a.world.clone();
        drop(a);
        assert!(matches!(maps.get("b/day_4"), MapState::Waiting(_)));
        drop(world);
        // a is free: dropped for b, and nothing holds it.
        let b = wait_ready(&maps, "b/day_4", wait);
        {
            let cache = lock(&maps.cache);
            let Entry::Dropped(a, world) = &cache.entries["a/day_4"] else {
                panic!("a must be dropped for b");
            };
            assert!(a.upgrade().is_none() && world.upgrade().is_none());
        }
        // b is kept after its match: c drops it, it is not waited for.
        drop(b);
        wait_ready(&maps, "c/day_4", wait);
        let cache = lock(&maps.cache);
        assert!(matches!(cache.entries["b/day_4"], Entry::Dropped(..)));
        assert!(matches!(cache.entries["c/day_4"], Entry::Ready { .. }));
        drop(cache);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [NV3] The map's list of dead links outlives its base, as live runs it (one map in memory): a match on map a learns a jump
    /// dead, map b's match drops a's base, and the next match on a, on a base made again, takes the jump from the store's list
    /// and shuts it at its first failure. Map b's list is its own.
    #[test]
    fn the_dead_links_outlive_the_maps_base() {
        use super::super::dead_links::{DeadLinks, FailedKind, FailedLink};
        use super::super::tactics::Tactics;
        use super::super::tuning::DeadLinksTuning;
        let dir = temp_dir("dead-links");
        for project in ["a/day_4", "b/day_4"] {
            tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        }
        let maps = Maps::configured(Some(dir.clone()), 1, 1, None, GridTuning::default());
        let wait = Duration::from_secs(10);
        let tuning = DeadLinksTuning::default();
        let jump = FailedLink { kind: FailedKind::Jump, take_off: Vec3::new(1.0, 0.0, 1.0), landing: Vec3::new(2.0, 1.0, 1.0) };
        let first_base = wait_ready(&maps, "a/day_4", wait);
        let gone = Arc::downgrade(&first_base);
        let mut first = DeadLinks::default();
        assert_eq!(first.attach_map(Tactics::of(first_base).dead_links_known(), "map a".into()), 0);
        first.learn(1_000, 1, &[jump], &tuning);
        assert_eq!(first.learn(2_000, 2, &[jump], &tuning).len(), 1);
        drop(first);
        let b = wait_ready(&maps, "b/day_4", wait);
        assert!(gone.upgrade().is_none(), "a's base is dropped for b");
        let mut on_b = DeadLinks::default();
        assert_eq!(on_b.attach_map(Tactics::of(b.clone()).dead_links_known(), "map b".into()), 0, "b's list is its own");
        drop((on_b, b));
        let again = wait_ready(&maps, "a/day_4", wait);
        let mut second = DeadLinks::default();
        assert_eq!(second.attach_map(Tactics::of(again).dead_links_known(), "map a".into()), 1, "a base made again has a's list");
        assert_eq!(second.learn(3_000, 3, &[jump], &tuning).len(), 1, "its first failure here shuts it");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// "Player vs Bots" (`SRP_PVB=on`): as many maps in memory as matches
    /// against bots may run (`SRP_PVB_MAX_MATCHES`, 5): five matches on five
    /// maps each have theirs at once, a sixth map waits, and gets in once a
    /// match lets its map go.
    #[test]
    fn five_matches_against_bots_hold_five_maps_at_once() {
        let dir = temp_dir("pvb-five");
        let projects = [
            "a/day_4", "b/day_4", "c/day_4", "d/day_4", "e/day_4", "f/day_4",
        ];
        for project in projects {
            tiny_map(project)
                .write(&dir.join(mapdata::format::file_name(project)))
                .unwrap();
        }
        let at_once = session::v026g::pvb::maps_at_once(AT_ONCE, true, 5);
        assert_eq!(at_once, 5);
        let maps = Maps::configured(Some(dir.clone()), KEEP, at_once, None, GridTuning::default());
        let wait = Duration::from_secs(10);
        let mut held: Vec<Arc<TacticsBase>> = projects[..5]
            .iter()
            .map(|project| wait_ready(&maps, project, wait))
            .collect();
        // All five still there, each its own.
        for (project, base) in projects.iter().zip(&held) {
            let MapState::Ready(again) = maps.get(project) else {
                panic!("{project} is in memory");
            };
            assert!(Arc::ptr_eq(&again, base));
        }
        let MapState::Waiting(why) = maps.get("f/day_4") else {
            panic!("a sixth map waits while five are held");
        };
        assert!(why.contains("at most 5"), "{why}");
        // One match is over: the sixth gets its map.
        held.remove(0);
        wait_ready(&maps, "f/day_4", wait);
        drop(held);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The memory of the bots' maps of "Player vs Bots" held at once, as
    /// matches on as many maps hold them (the owner's 2 GB host; all eight
    /// levels, of which five at most at once with `SRP_PVB_MAX_MATCHES` 5):
    /// `SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release
    /// pvb_maps_held_at_once -- --ignored --nocapture` (the built files of
    /// `<dir>/built` are read, as the server reads them). Each map's world
    /// and tactics as counted, and on Linux the process's resident memory.
    #[test]
    #[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
    fn pvb_maps_held_at_once() {
        let Some(dir) = real_dir() else { return };
        let built = Some(dir.join(BUILT_DIR));
        let mb = |bytes: usize| bytes as f64 / f64::from(1 << 20);
        let resident = || {
            let status = std::fs::read_to_string("/proc/self/status").ok()?;
            let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
            let kb: f64 = line.split_whitespace().nth(1)?.parse().ok()?;
            Some(kb / 1024.0)
        };
        let show = |value: Option<f64>| value.map_or("-".to_owned(), |mb| format!("{mb:.0} MB"));
        // The battery day of each level: what the lobby offers (its TDM
        // days are the same projects).
        let mut projects: Vec<&str> = [61, 67, 73, 79, 85, 91, 97, 103].map(survarium::v026g::maps::MapId::new)
            .iter()
            .filter_map(|&id| survarium::v026g::maps::map_mode(id))
            .map(|map| map.project)
            .collect();
        projects.dedup();
        let maps = Maps::configured(
            Some(dir),
            KEEP,
            session::v026g::pvb::maps_at_once(AT_ONCE, true, projects.len()),
            built,
            GridTuning::default(),
        );
        let before = resident();
        eprintln!("before any map: {}", show(before));
        let mut held = Vec::new();
        let mut counted = 0;
        for project in &projects {
            let base = wait_ready(&maps, project, Duration::from_secs(300));
            mapdata::trim_freed_memory();
            let bytes = world_bytes(&base.world) + base.memory_bytes();
            counted += bytes;
            held.push(base);
            eprintln!(
                "{project}: {:.0} MB counted (world and tactics); held {}: {:.0} MB counted, \
                 resident {}",
                mb(bytes),
                held.len(),
                mb(counted),
                show(resident())
            );
        }
        if let (Some(before), Some(after)) = (before, resident()) {
            eprintln!(
                "{} maps held: {:.0} MB resident more, {:.0} MB a map",
                held.len(),
                after - before,
                (after - before) / held.len() as f64
            );
        }
        assert_eq!(held.len(), projects.len());
    }

    /// The directory of real maps, if the environment names one.
    fn real_dir() -> Option<PathBuf> {
        let dir = crate::v026g::bots::tests::real_maps::dir();
        if dir.is_none() {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        }
        dir
    }

    /// How long [`a_real_map_loads`] waits for its map, seconds: a full live grid build (see the test).
    const REAL_MAP_BUILD_LIMIT_S: u64 = 3600;

    /// One real map, only with `SRP_MAPDATA_DIR=<dir of mapdata-dump files>`.
    #[test]
    fn a_real_map_loads() {
        let Some(dir) = real_dir() else { return };
        // [A364 C2 rows 11/12] With the rim jumps off: their flights are the pre-build's (the grids ship built, the 2f package), a
        // map's live build with them is many minutes; the rim pass has its own tests (`mapdata::grid::rim`).
        // The store builds the grid here: no prebuilt grid of this body is read (a `built` folder of the shipped grids holds the
        // rim jumps' body, under another key, and none tracks the builder in use), so the wait covers the full build. Measured at
        // 1140 s and 1181 s on 2026-11-21 (two clean runs, both passing but for the old 300 s limit); 3600 s keeps a margin
        // of about 3x for a loaded machine.
        let built = dir.join(BUILT_DIR);
        let maps = Maps::configured(Some(dir), KEEP, AT_ONCE, Some(built), GridTuning { rim_jumps: false, ..GridTuning::default() });
        let world = wait_ready(&maps, "level_01/day_4", Duration::from_secs(REAL_MAP_BUILD_LIMIT_S))
            .world
            .clone();
        assert_eq!(world.map.project, "level_01/day_4");
        for spawn in &world.map.spawns {
            assert!(world.grid.locate(spawn.position, 1.0).is_some());
        }
    }

    /// Every real map through two stores, only with `SRP_MAPDATA_DIR` and
    /// `SRP_BUILT_DIR` (an empty folder): the first builds and writes the
    /// grids, trees and tactics, the second (a restart) reads them; each
    /// map's digests are the same both ways, and the second never builds.
    #[test]
    #[ignore = "a measurement; needs SRP_MAPDATA_DIR and SRP_BUILT_DIR"]
    fn real_maps_read_back_through_the_store() {
        let (Some(dir), Some(built)) = (
            real_dir(),
            std::env::var_os("SRP_BUILT_DIR").map(PathBuf::from),
        ) else {
            return;
        };
        let mut projects: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| {
                let name = entry.unwrap().file_name().into_string().unwrap();
                let stem = name.strip_suffix(".mapdata")?;
                let (level, weather) = stem.split_at(stem.find('_').unwrap() + 3);
                Some(format!("{level}/{}", &weather[1..]))
            })
            .collect();
        projects.sort();
        let wait = Duration::from_secs(300);
        let digests = |maps: &Maps, project: &str| {
            let base = wait_ready(maps, project, wait);
            (
                base.world.grid.digest(),
                base.world.sight.digest(),
                base.digest(),
            )
        };
        let first = Maps::configured(Some(dir.clone()), 1, AT_ONCE, Some(built.clone()), GridTuning::default());
        let started = Instant::now();
        let written: Vec<_> = projects.iter().map(|p| digests(&first, p)).collect();
        let build_s = started.elapsed().as_secs_f32();
        let second = Maps::configured(Some(dir.clone()), 1, AT_ONCE, Some(built.clone()), GridTuning::default());
        let started = Instant::now();
        for (project, written) in projects.iter().zip(&written) {
            assert_eq!(&digests(&second, project), written, "{project}");
        }
        let read_s = started.elapsed().as_secs_f32();
        let on_disk: u64 = std::fs::read_dir(&built)
            .unwrap()
            .map(|entry| entry.unwrap().metadata().unwrap().len())
            .sum();
        eprintln!(
            "{} projects: built and written in {build_s:.1} s, read in {read_s:.1} s; {} files, {} MB",
            projects.len(),
            std::fs::read_dir(&built).unwrap().count(),
            on_disk >> 20
        );
    }

    /// Build time and memory of a few real maps (the numbers in the notes):
    /// `SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_map_sizes
    /// -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
    fn real_map_sizes() {
        let Some(dir) = real_dir() else { return };
        let maps = Maps::with_keep(Some(dir), 1);
        for project in [
            "level_01/day_4",
            "level_02/day_4",
            "level_03/day_4",
            "level_04/day_4",
            "level_05/day_4",
            "level_06/day_4",
            "level_07/day_4",
            "level_08/day_4",
        ] {
            let started = Instant::now();
            let base = wait_ready(&maps, project, Duration::from_secs(300));
            let world = &base.world;
            let spawns = world.map.spawns.len();
            let located = world
                .map
                .spawns
                .iter()
                .filter(|s| world.grid.locate(s.position, 1.0).is_some())
                .count();
            eprintln!(
                "{project}: ready in {:.2} s; grid {} MB, tree {} MB, world {} MB, tactics {} MB; \
                 {located}/{spawns} spawns on a floor",
                started.elapsed().as_secs_f32(),
                world.grid.memory_bytes() >> 20,
                world.sight.memory_bytes() >> 20,
                world_bytes(world) >> 20,
                base.memory_bytes() >> 20,
            );
            assert_eq!(located, spawns);
        }
    }

    /// [grid-key-inputs] A pre-build from the previous build's folder ([`reuse_built`]) reads the grid whose name it asks for,
    /// builds a missing one, builds a refused (damaged) one again without touching the previous folder's copy, builds the sight
    /// tree and the tactics every time, and takes no file no map asks for; every file reads back with the first build's
    /// digests.
    #[test]
    fn a_prebuild_reuses_present_files_builds_missing_ones_and_refuses_a_stale_one() {
        let dir = temp_dir("prebuilt-reuse");
        let project = "tiny/day_4";
        tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let prebuild_into = |built: &Path| {
            let built = built.to_path_buf();
            let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(built.clone()), &tuning, AtLoad::Build);
            prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap()
        };
        let first = dir.join("built-1");
        let done = prebuild_into(&first);
        let store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
        let files = store.built_file_names(project).unwrap();
        let names: HashMap<String, [String; 3]> = [(project.to_owned(), files.clone())].into();
        let [grid, sight, tactics] = files.clone();
        std::fs::write(first.join("grid-0000000000000000.bin"), b"an old key's file").unwrap();
        let reuse = |from: &Path, name: &str| {
            let into = dir.join(name);
            std::fs::create_dir_all(&into).unwrap();
            let reused = reuse_built(from, &into, &files).unwrap();
            let again = prebuild_into(&into);
            assert_eq!(again[0].digests, done[0].digests, "{name}: read back as the first build");
            let mut there: Vec<String> =
                std::fs::read_dir(&into).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            there.sort();
            let mut wanted = files.to_vec();
            wanted.sort();
            assert_eq!(there, wanted, "{name}: the asked names only");
            let count = ReuseCount::of(&again, &names, &reused);
            (reused, again[0].made, count)
        };

        // Every file there: the grid read; the sight tree and the tactics built (never taken).
        let (reused, made, count) = reuse(&first, "built-2");
        assert_eq!(reused.taken.iter().collect::<Vec<_>>(), vec![&grid]);
        assert!(reused.missing.is_empty());
        assert_eq!(made, Made { grid: Source::Read, sight: Source::Built, tactics: Source::Built });
        assert_eq!(count, ReuseCount { read: 1, built: 2, refused: vec![] });

        // The grid missing (the sight tree and the tactics there): all built.
        let partial = dir.join("built-partial");
        std::fs::create_dir_all(&partial).unwrap();
        for name in [&sight, &tactics] {
            std::fs::copy(first.join(name), partial.join(name)).unwrap();
        }
        let (reused, made, count) = reuse(&partial, "built-3");
        assert_eq!(reused.missing, vec![grid.clone()]);
        assert!(reused.taken.is_empty());
        assert_eq!(made, Made { grid: Source::Built, sight: Source::Built, tactics: Source::Built });
        assert_eq!(count, ReuseCount { read: 0, built: 3, refused: vec![] });

        // A stale grid (a byte of its body changed): refused, built again; the previous folder's copy stays as it was.
        let stale = dir.join("built-stale");
        std::fs::create_dir_all(&stale).unwrap();
        for name in &files {
            std::fs::copy(first.join(name), stale.join(name)).unwrap();
        }
        let mut bytes = std::fs::read(stale.join(&grid)).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 0x5a;
        std::fs::write(stale.join(&grid), &bytes).unwrap();
        let (reused, made, count) = reuse(&stale, "built-4");
        assert_eq!(reused.taken.len(), 1);
        assert_eq!(made.grid, Source::Built, "the stale grid is refused and built again");
        assert_eq!(count, ReuseCount { read: 0, built: 2, refused: vec![grid.clone()] });
        assert_eq!(std::fs::read(stale.join(&grid)).unwrap(), bytes, "the previous folder's file is not written over");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [map keys] A map's built files relabelled to other keys are the same bytes but the 8-byte key; relabelled back to the
    /// keys this build computes, a server store that builds nothing reads every part with the first build's digests; a file
    /// whose header holds another key than its old name says is refused.
    #[test]
    fn relabelled_files_differ_only_in_the_key_and_read_back() {
        let dir = temp_dir("relabel");
        let project = "tiny/day_4";
        tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let first = dir.join("built-1");
        let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(first.clone()), &tuning, AtLoad::Build);
        let done = prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap();
        let names = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse).built_file_names(project).unwrap();
        // Other keys, as an earlier build's names would be.
        let other: [String; 3] = names.clone().map(|name| {
            let (key, _) = key_of_name(&name).unwrap();
            let kind = name.split_once('-').unwrap().0;
            format!("{kind}-{:016x}.bin", key ^ 0x5a5a_0000_0000_a5a5)
        });
        let old = dir.join("built-old");
        std::fs::create_dir_all(&old).unwrap();
        assert_eq!(relabel_built(&first, &names, &old, &other).unwrap(), [Relabel::Relabelled; 3]);
        for (name, moved) in names.iter().zip(&other) {
            let (a, b) = (std::fs::read(first.join(name)).unwrap(), std::fs::read(old.join(moved)).unwrap());
            assert_eq!(a.len(), b.len(), "{name}");
            let key = mapdata::built::KEY_AT..mapdata::built::KEY_AT + 8;
            let differ: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
            assert!(!differ.is_empty() && differ.iter().all(|i| key.contains(i)), "{name}: bytes {differ:?} differ");
            assert_eq!(b[key].to_vec(), key_of_name(moved).unwrap().0.to_le_bytes().to_vec());
        }
        // Back to this build's names, checked (`relabel_checked`, the grid and the sight tree): read back by their keys, the
        // first build's digests, into a folder that exists and is empty (the staging folder takes its place); the tactics are
        // left to the build.
        let keys = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
        let back = RelabelMap {
            project: project.to_owned(),
            old: [other[0].clone(), other[1].clone()],
            new: [names[0].clone(), names[1].clone()],
        };
        let new = dir.join("built-new");
        std::fs::create_dir_all(&new).unwrap();
        let checked = relabel_checked(std::slice::from_ref(&back), &old, &new, &keys).unwrap();
        let grid_sight = [done[0].digests[0], done[0].digests[1]];
        assert_eq!(checked, vec![Relabelled { files: [Relabel::Relabelled; 2], digests: grid_sight }]);
        assert!(!dir.join("built-new.relabel-staging").exists(), "the staging folder is removed");
        assert_eq!(keys.read_built_grid_sight(project, &new).unwrap(), grid_sight);
        for name in &names[..2] {
            assert_eq!(std::fs::read(first.join(name)).unwrap(), std::fs::read(new.join(name)).unwrap(), "{name}: the same bytes");
        }
        assert!(!new.join(&names[2]).exists(), "the tactics are not relabelled");
        // A name that does not move is linked as it is; a header of another key than the old name says is refused.
        let same = dir.join("built-same");
        std::fs::create_dir_all(&same).unwrap();
        assert_eq!(relabel_built(&first, &names, &same, &names).unwrap(), [Relabel::Same; 3]);
        let wrong = dir.join("built-wrong");
        std::fs::create_dir_all(&wrong).unwrap();
        let liar = [other[0].clone(), names[1].clone(), names[2].clone()];
        std::fs::copy(first.join(&names[0]), first.join(&other[0])).unwrap();
        let why = relabel_built(&first, &liar, &wrong, &names).unwrap_err();
        assert!(why.contains("built for key"), "{why}");
        assert!(!wrong.join(&names[0]).exists());
        // A file whose header is right but whose body is damaged (a byte of its body changed: its digest check fails): the
        // checked relabel puts nothing in the folder.
        let damaged = dir.join("built-damaged-old");
        std::fs::create_dir_all(&damaged).unwrap();
        for moved in &other {
            std::fs::copy(old.join(moved), damaged.join(moved)).unwrap();
        }
        let mut bytes = std::fs::read(damaged.join(&other[0])).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 0x5a;
        std::fs::write(damaged.join(&other[0]), &bytes).unwrap();
        let out = dir.join("built-damaged-new");
        let why = relabel_checked(std::slice::from_ref(&back), &damaged, &out, &keys).unwrap_err();
        assert!(why.contains("nothing put in"), "{why}");
        assert_eq!(FolderAt::of(&out), Ok(FolderAt::Absent), "nothing put in {}", out.display());
        let kept = dir.join("built-damaged-new.relabel-staging");
        assert_eq!(FolderAt::of(&kept), Ok(FolderAt::NotEmpty), "the staging folder is kept for a look");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [map keys] `relabel_checked` refuses before it writes a file: a non-empty built dir (no staging folder made), a
    /// staging folder a stopped run left (its message says what it holds), and a built dir or a staging path that is a
    /// file (not taken for an empty folder: the run would copy everything and fail, or replace the file, only at the
    /// rename).
    #[test]
    fn relabel_checked_refuses_before_writing() {
        let dir = temp_dir("relabel-refuse");
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let keys = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
        let from = dir.join("built-old");
        std::fs::create_dir_all(&from).unwrap();
        let name = |kind: &str| format!("{kind}-{:016x}.bin", 1);
        let names = [name("grid"), name("sight")];
        let map = RelabelMap { project: "tiny/day_4".to_owned(), old: names.clone(), new: names };
        let relabel = |into: &Path| relabel_checked(std::slice::from_ref(&map), &from, into, &keys).unwrap_err();
        // A built dir with a file in it: refused, no staging folder made.
        let full = dir.join("full");
        std::fs::create_dir_all(&full).unwrap();
        std::fs::write(full.join("other.bin"), b"x").unwrap();
        let why = relabel(&full);
        assert!(why.contains("is not empty: every file there must be this run's"), "{why}");
        assert_eq!(FolderAt::of(&dir.join("full.relabel-staging")), Ok(FolderAt::Absent), "no staging folder made");
        // A staging folder a stopped run left: refused, kept as it is, the message saying what it holds.
        let left = dir.join("left");
        std::fs::create_dir_all(dir.join("left.relabel-staging")).unwrap();
        std::fs::write(dir.join("left.relabel-staging").join(name("grid")), b"x").unwrap();
        let why = relabel(&left);
        assert!(why.contains("a relabel stopped there before it put anything in"), "{why}");
        assert!(why.contains("copies or links of the old folder's") && why.contains("look, then remove it"), "{why}");
        assert_eq!(std::fs::read(dir.join("left.relabel-staging").join(name("grid"))).unwrap(), b"x");
        assert_eq!(FolderAt::of(&left), Ok(FolderAt::Absent));
        // A built dir that is a file: refused, the file as it was, no staging folder made.
        let file = dir.join("file");
        std::fs::write(&file, b"x").unwrap();
        let why = relabel(&file);
        assert!(why.contains("is not a folder"), "{why}");
        assert_eq!(std::fs::read(&file).unwrap(), b"x");
        assert_eq!(FolderAt::of(&dir.join("file.relabel-staging")), Ok(FolderAt::Absent));
        // A staging path that is a file: refused, nothing made.
        std::fs::write(dir.join("staged.relabel-staging"), b"x").unwrap();
        let why = relabel(&dir.join("staged"));
        assert!(why.contains("is not a folder"), "{why}");
        assert_eq!(FolderAt::of(&dir.join("staged")), Ok(FolderAt::Absent));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [map keys] A link at a relabel's built dir or staging path is refused before a file is written: rename(2) would
    /// move or replace the link, not fill what it points at (a link to an empty folder, a link to nothing, with a
    /// trailing slash too). A build writes through a link to a folder, but a link to nothing is refused (creating the
    /// folder would fail there, after the whole build).
    #[cfg(unix)]
    #[test]
    fn links_are_refused_where_a_rename_or_a_create_would_fail() {
        use std::os::unix::fs::symlink;
        let dir = temp_dir("relabel-links");
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let keys = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
        let from = dir.join("built-old");
        std::fs::create_dir_all(&from).unwrap();
        let names = [format!("grid-{:016x}.bin", 1), format!("sight-{:016x}.bin", 1)];
        let map = RelabelMap { project: "tiny/day_4".to_owned(), old: names.clone(), new: names };
        let relabel = |into: &Path| relabel_checked(std::slice::from_ref(&map), &from, into, &keys).unwrap_err();
        let empty = dir.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let to_empty = dir.join("to-empty");
        symlink(&empty, &to_empty).unwrap();
        let dangling = dir.join("dangling");
        symlink(dir.join("nothing"), &dangling).unwrap();
        for into in [to_empty.clone(), dangling.clone(), dir.join("to-empty/"), dir.join("dangling/")] {
            let why = relabel(&into);
            assert!(why.contains("is a link"), "{}: {why}", into.display());
        }
        assert_eq!(FolderAt::of_own(&empty), Ok(FolderAt::Empty), "the link's folder is as it was");
        assert_eq!(FolderAt::of(&dir.join("to-empty.relabel-staging")), Ok(FolderAt::Absent), "no staging folder made");
        assert_eq!(FolderAt::of(&dir.join("dangling.relabel-staging")), Ok(FolderAt::Absent));
        assert_eq!(FolderAt::of(&dir.join("nothing")), Ok(FolderAt::Absent));
        // A link at the staging path: refused, nothing made at the built dir.
        symlink(&empty, dir.join("staged.relabel-staging")).unwrap();
        assert!(relabel(&dir.join("staged")).contains("is a link"));
        assert_eq!(FolderAt::of(&dir.join("staged")), Ok(FolderAt::Absent));
        assert_eq!(FolderAt::of_own(&empty), Ok(FolderAt::Empty));
        // A build's check: a link to a folder is that folder; a link to nothing is refused.
        assert_eq!(FolderAt::of(&to_empty), Ok(FolderAt::Empty));
        for path in [dangling.clone(), dir.join("dangling/")] {
            let why = FolderAt::of(&path).unwrap_err();
            assert!(why.contains("is a link to nothing"), "{}: {why}", path.display());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// [map keys] The change-over's plan (`relabel_plan`) takes a map's old names only when the earlier build's `SRC_GRID`
    /// is this binary's and the names are the ones this build's inputs gave with it at `MAP_GRID_KEY_ALGO` 2: a folder named
    /// so relabels its grid and sight tree and reads them back with the first build's digests (into `built/`, absent, with a
    /// trailing slash: one rename, the staging folder its sibling); another `SRC_GRID` (a builder changed since), another
    /// tuning (a grid switch flipped: what a bumped `*_ALGO` or a switched body rule does to the key) or a listing row of other
    /// names is refused before any file is read.
    #[test]
    fn relabel_plan_takes_only_this_sources_names() {
        let dir = temp_dir("relabel-plan");
        let project = "tiny/day_4";
        tiny_map(project).write(&dir.join(mapdata::format::file_name(project))).unwrap();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let first = dir.join("built-1");
        let store = || crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(first.clone()), &tuning, AtLoad::Build);
        let done = prebuild(store, &[project.to_owned()], Duration::from_secs(10)).unwrap();
        let names_store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &tuning, AtLoad::Refuse);
        let names = names_store.built_file_names(project).unwrap();
        // The earlier build's folder: this build's files under the names this source digest gave at MAP_GRID_KEY_ALGO 2.
        let src_grid = mapdata::source::SRC_GRID;
        let then = names_store.built_file_names_algo2(project, src_grid).unwrap();
        assert_ne!(then[0], names[0], "the grid's name moves");
        assert_eq!(then[1], names[1], "the sight tree's name stays");
        let old = dir.join("built-old");
        std::fs::create_dir_all(&old).unwrap();
        relabel_built(&first, &names, &old, &then).unwrap();
        let listing = std::collections::BTreeMap::from([(project.to_owned(), then.clone())]);
        let projects = [project.to_owned()];
        let plan = relabel_plan(&names_store, &listing, &projects, src_grid).unwrap();
        let new = dir.join("built");
        let checked = relabel_checked(&plan, &old, Path::new(&format!("{}/", new.display())), &names_store).unwrap();
        assert_eq!(checked[0].files, [Relabel::Relabelled, Relabel::Same]);
        assert_eq!(checked[0].digests, [done[0].digests[0], done[0].digests[1]], "read back with the first build's digests");
        assert!(!dir.join("built.relabel-staging").exists() && !new.join(".relabel-staging").exists());
        for name in &names[..2] {
            assert_eq!(std::fs::read(first.join(name)).unwrap(), std::fs::read(new.join(name)).unwrap(), "{name}");
        }
        assert!(!new.join(&names[2]).exists(), "the tactics are left to the build");
        // Another SRC_GRID (the grid builder's source changed since the old build): refused, whatever the names.
        let why = relabel_plan(&names_store, &listing, &projects, src_grid ^ 1).unwrap_err();
        assert!(why.contains("is not this binary's"), "{why}");
        let them = names_store.built_file_names_algo2(project, src_grid ^ 1).unwrap();
        let theirs = std::collections::BTreeMap::from([(project.to_owned(), them)]);
        let why = relabel_plan(&names_store, &theirs, &projects, src_grid ^ 1).unwrap_err();
        assert!(why.contains("is not this binary's"), "names that match that SRC_GRID are refused too: {why}");
        // Another tuning (a grid switch flipped): refused.
        let mut other = tuning.clone();
        other.grid.gap_links = !other.grid.gap_links;
        let other_store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, None, &other, AtLoad::Refuse);
        assert_ne!(other_store.built_file_names_algo2(project, src_grid).unwrap()[0], then[0], "the switch is in the key");
        let why = relabel_plan(&other_store, &listing, &projects, src_grid).unwrap_err();
        assert!(why.contains("not the ones this build's inputs give"), "{why}");
        // A row of other names (another map's, a wrong row): refused; a map the listing lacks: refused.
        let wrong = std::collections::BTreeMap::from([(project.to_owned(), [names[0].clone(), then[1].clone(), then[2].clone()])]);
        assert!(relabel_plan(&names_store, &wrong, &projects, src_grid).is_err());
        assert!(relabel_plan(&names_store, &std::collections::BTreeMap::new(), &projects, src_grid).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
