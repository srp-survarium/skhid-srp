//! [map keys] Built files put under new names when only their keys moved: the plan, the checks and the rename.

use std::path::Path;
use std::path::PathBuf;

use super::Maps;

/// [map keys] The key a built file's name carries (`grid-<key>.bin`, [`mapdata::built`]) and its kind's magic.
pub(super) fn key_of_name(name: &str) -> Result<(u64, &'static [u8; 8]), String> {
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
pub(super) fn relabel_built<const N: usize>(from: &Path, old: &[String; N], into: &Path, new: &[String; N]) -> Result<[Relabel; N], String> {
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
