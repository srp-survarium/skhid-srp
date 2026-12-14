//! The maps built ahead of a release (`srp-build-maps`): every map made by one store and read back by a second, the grids a
//! previous build's folder already has, and several maps built at a time.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

use super::super::tactics::TacticsBase;
use super::{Made, MapState, Maps, MemoRun, Source};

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
pub(super) fn prebuild(store: impl Fn() -> Arc<Maps>, projects: &[String], limit: std::time::Duration) -> Result<Vec<Prebuilt>, String> {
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
pub(crate) fn prebuild_at_once(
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
pub(super) fn groups_by_shared_name(names: &[[String; 3]]) -> Vec<Vec<usize>> {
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
