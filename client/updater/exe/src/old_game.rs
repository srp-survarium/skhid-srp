//! A replay recorded by an older revision, played by that revision's game
//! (`srp-026g/docs/notes/old-replays.md`, `updater_logic::old_replay`).
//!
//! `<game>\revisions\<n>\` is made a game folder of its own: `binaries\x86`
//! with revision n's exe, crash reporter and voice DLL out of its release ZIP
//! (`<game>\revisions\rev<n>.zip`, checked against the revision table before
//! a byte of it is used), the install's renderer DLLs, and `resources.db`,
//! `resources\` and exactly the `resources.db.patch_<n>` that exe requires,
//! each a hard link to the installed file (checked in place by `ready`
//! before). The older game shares the player's Documents: what it would
//! change there is put back (`Fence`).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use updater_logic::old_replay::{self, GAME_FILES, Release};
use updater_logic::replay::Problem;
use updater_logic::sha256;
use updater_logic::zip;

use crate::install::Layout;
use crate::log::log;
use crate::win;

/// The renderer DLLs a game folder may have beside the exe (DXVK's under
/// Wine); not bound to a revision.
const RENDERER: [&str; 2] = ["d3d11.dll", "dxgi.dll"];

/// The largest release ZIP taken.
const MAX_ZIP: usize = 64 << 20;

/// An older revision's game folder, ready.
pub struct OldGame {
    pub revision: u8,
    /// Its `binaries\x86`.
    pub exe_dir: String,
    pub exe: String,
}

/// Revision `release.revision`'s game folder, made from its ZIP and the
/// installed files.
pub fn prepare(layout: &Layout, release: Release) -> Result<OldGame, Problem> {
    let n = release.revision;
    let revisions = format!("{}\\{}", layout.game_dir, old_replay::FOLDER);
    let zip_path = format!("{revisions}\\rev{n}.zip");
    let data = match win::read_file(&zip_path, MAX_ZIP) {
        Ok(data) => data,
        Err(code) if win::is_missing(code) => return Err(Problem::OldGameMissing(n)),
        Err(code) => return Err(Problem::Disk(win::error_text(code))),
    };
    if data.len() as u64 != release.size || sha256::digest(&data) != release.sha256 {
        log!("replay: {zip_path} is not revision {n}'s release ZIP (size {})", data.len());
        return Err(Problem::OldGameDamaged(n));
    }
    let root = format!("{revisions}\\{n}");
    let exe_dir = format!("{root}\\binaries\\x86");
    let folder = |code| Problem::OldGameFolder(win::error_text(code));
    win::create_folders(&exe_dir).map_err(folder)?;
    let entries = zip::entries(&data).map_err(|_| Problem::OldGameDamaged(n))?;
    let mut exe_bytes = Vec::new();
    for (inside, name) in GAME_FILES {
        let entry = entries.iter().find(|entry| entry.name == inside).ok_or(Problem::OldGameDamaged(n))?;
        let bytes = entry.read().map_err(|_| Problem::OldGameDamaged(n))?;
        win::write_file(&format!("{exe_dir}\\{name}"), &bytes).map_err(folder)?;
        if name == old_replay::GAME_FILES[0].1 {
            exe_bytes = bytes;
        }
    }
    let required = old_replay::required_patches(&exe_bytes).ok_or(Problem::OldGameDamaged(n))?;
    for dll in RENDERER {
        let installed = format!("{}\\{dll}", layout.exe_dir);
        let here = format!("{exe_dir}\\{dll}");
        if win::exists(&installed) {
            link_again(&here, &installed).map_err(folder)?;
        } else {
            win::delete_any(&here).map_err(folder)?;
        }
    }
    // Exactly the patches the exe requires: it mounts every one it finds.
    let mut names = alloc::vec![String::from("resources.db")];
    names.extend(required.iter().map(|n| format!("resources.db.patch_{n}")));
    for name in win::list(&root, "resources.db*").into_iter().filter(|name| !names.contains(name)) {
        win::delete_any(&format!("{root}\\{name}")).map_err(folder)?;
    }
    for name in &names {
        link_again(&format!("{root}\\{name}"), &format!("{}\\{name}", layout.game_dir)).map_err(folder)?;
    }
    link_tree(&format!("{}\\resources", layout.game_dir), &format!("{root}\\resources")).map_err(folder)?;
    log!(
        "replay: revision {n}'s game made in {root}: its exe, its {} patches linked ({}..{})",
        required.len(),
        required.first().copied().unwrap_or(0),
        required.last().copied().unwrap_or(0)
    );
    let exe = format!("{exe_dir}\\{}", old_replay::GAME_FILES[0].1);
    Ok(OldGame { revision: n, exe_dir, exe })
}

/// `to` made of hard links to every file under `from`.
fn link_tree(from: &str, to: &str) -> Result<(), win::Code> {
    win::create_folders(to)?;
    for name in win::list(from, "*") {
        link_again(&format!("{to}\\{name}"), &format!("{from}\\{name}"))?;
    }
    for name in win::list_folders(from, "*").into_iter().filter(|name| name != "." && name != "..") {
        link_tree(&format!("{from}\\{name}"), &format!("{to}\\{name}"))?;
    }
    Ok(())
}

/// Everything under `path`, and `path`.
fn delete_tree(path: &str) {
    for name in win::list(path, "*") {
        let _ = win::delete_any(&format!("{path}\\{name}"));
    }
    for name in win::list_folders(path, "*").into_iter().filter(|name| name != "." && name != "..") {
        delete_tree(&format!("{path}\\{name}"));
    }
    win::remove_dir(path);
}

/// Deletes the revision folders past the newest kept ones, never `current`.
pub fn prune(layout: &Layout, current: u8) {
    let revisions = format!("{}\\{}", layout.game_dir, old_replay::FOLDER);
    let existing: Vec<u8> = win::list_folders(&revisions, "*").iter().filter_map(|name| name.parse().ok()).collect();
    for n in old_replay::to_delete(&existing, current) {
        log!("replay: revision {n}'s game folder deleted (the newest {} are kept)", old_replay::KEEP);
        delete_tree(&format!("{revisions}\\{n}"));
    }
}

/// What an older game would change of the player's own: `user.cfg`, which
/// it writes back with its own settings, and the baked textures, which it
/// deletes whole when they were baked from other game data (exe patch 70).
/// Put before it starts, lifted when it ends; a fence left by an updater that
/// did not see the end is lifted at the next replay.
pub struct Fence {
    folder: String,
    user_cfg: Option<Vec<u8>>,
}

const BAKED: &str = "streamed_textures";
const BAKED_KEPT: &str = "streamed_textures.skhid-kept";

impl Fence {
    /// The game's folder in the player's Documents.
    fn folder() -> Option<String> {
        win::documents().map(|documents| format!("{documents}\\survarium"))
    }

    /// A fence a crashed run left: the kept textures back in place.
    pub fn recover() {
        let Some(folder) = Self::folder() else { return };
        let kept = format!("{folder}\\{BAKED_KEPT}");
        if win::is_folder(&kept) {
            let baked = format!("{folder}\\{BAKED}");
            delete_tree(&baked);
            match win::rename(&kept, &baked, false) {
                Ok(()) => log!("replay: the baked textures an older game's run had set aside are back"),
                Err(code) => log!("replay: the baked textures set aside cannot be put back: {}", win::error_text(code)),
            }
        }
    }

    pub fn put() -> Option<Self> {
        let folder = Self::folder()?;
        let user_cfg = win::read_file(&format!("{folder}\\user.cfg"), 1 << 20).ok();
        let baked = format!("{folder}\\{BAKED}");
        if win::is_folder(&baked)
            && let Err(code) = win::rename(&baked, &format!("{folder}\\{BAKED_KEPT}"), false)
        {
            log!("replay: the baked textures cannot be set aside ({}): the older game is not started", win::error_text(code));
            return None;
        }
        Some(Self { folder, user_cfg })
    }

    pub fn lift(self) {
        if let Some(bytes) = &self.user_cfg {
            let path = format!("{}\\user.cfg", self.folder);
            if win::read_file(&path, 1 << 20).ok().as_ref() != Some(bytes) {
                match win::write_file(&path, bytes) {
                    Ok(()) => log!("replay: user.cfg put back as it was before the older game"),
                    Err(code) => log!("replay: user.cfg cannot be put back: {}", win::error_text(code)),
                }
            }
        }
        Self::recover();
    }
}

/// `here` a hard link to `existing`: kept when it is one already (the same
/// file ID), else whatever is there replaced (a read-only file too: the
/// installed files may be read-only, and a link shares their attributes).
fn link_again(here: &str, existing: &str) -> Result<(), win::Code> {
    if let (Ok(a), Ok(b)) = (win::identity(here), win::identity(existing))
        && (a.volume, a.index) == (b.volume, b.index)
    {
        return Ok(());
    }
    win::delete_any(here)?;
    win::hard_link(here, existing)
}
