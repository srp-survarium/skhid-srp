//! A replay recorded by an older revision, played by that revision's game
//! (`srp-026g/docs/notes/old-replays.md`, `updater_logic::old_replay`).
//!
//! One place per revision: `<game>\revisions\<n>\`, a game folder of its
//! own. Its `binaries\x86` holds revision n's exe, crash reporter and voice
//! DLL, each used only with the sha256 `release/revisions.tsv` records for it,
//! however they came there: kept by the update that replaced revision n
//! ([`keep_outgoing`]), taken out of its release ZIP put in that folder by
//! hand, or out of the ZIP downloaded from its addresses when they are not
//! there. Beside them, at each replay: the install's renderer DLLs, and
//! `resources.db`, `resources\` and exactly the `resources.db.patch_<n>` that
//! exe requires, hard links to the installed files (checked in place by
//! `ready` before). The older game shares the player's Documents: what it
//! would change there is put back (`Fence`).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use updater_logic::old_replay::{self, GAME_FILES, Refusal, Release};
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

/// The name of a release ZIP put in a revision's folder by hand.
const ZIP_NAME: &str = "Survarium-0.26g-srp-files.zip";

/// An older revision's game folder, ready.
pub struct OldGame {
    pub revision: u8,
    /// Its `binaries\x86`.
    pub exe_dir: String,
    pub exe: String,
}

fn root(layout: &Layout, n: u8) -> String {
    format!("{}\\{}\\{n}", layout.game_dir, old_replay::FOLDER)
}

/// Whether revision n's three files are in its folder with their sha256.
fn files_in_place(exe_dir: &str, release: &Release) -> bool {
    GAME_FILES.iter().zip(&release.files).all(|((_, name), sha256)| {
        win::hash_file(&format!("{exe_dir}\\{name}")).is_ok_and(|(_, hash)| hash == *sha256)
    })
}

/// Revision n's release ZIP: one put in its folder by hand, else downloaded
/// from its addresses; checked against the table.
fn release_zip(root: &str, release: &Release) -> Result<Vec<u8>, Problem> {
    let n = release.revision;
    let checked = |data: &[u8]| data.len() as u64 == release.zip_size && sha256::digest(data) == release.zip_sha256;
    let by_hand = format!("{root}\\{ZIP_NAME}");
    if let Ok(data) = win::read_file(&by_hand, MAX_ZIP) {
        if checked(&data) {
            log!("replay: revision {n}'s ZIP found in its folder");
            return Ok(data);
        }
        log!("replay: {by_hand} is not revision {n}'s release ZIP (size {}): not used", data.len());
    }
    for text in &release.urls {
        let Some(url) = updater_logic::url::patch(text) else {
            log!("replay: revision {n}'s ZIP address {text} is not one the updater takes");
            continue;
        };
        let mut data = Vec::new();
        let got = crate::http::get_file(&url, 0, release.zip_size, &mut |_| {}, &mut |at, chunk| {
            data.truncate(at as usize);
            data.extend_from_slice(chunk);
            Ok(())
        }, &mut |_, _| true);
        match got {
            Ok(()) if checked(&data) => {
                log!("replay: revision {n}'s ZIP downloaded from {}", url.host);
                return Ok(data);
            }
            Ok(()) => log!("replay: revision {n}'s ZIP from {} is not the recorded one", url.host),
            Err(error) => log!("replay: revision {n}'s ZIP from {}: {error:?}", url.host),
        }
    }
    Err(Problem::OldGameMissing(n))
}

/// Revision n's three files, out of its ZIP, into its folder.
fn fill(root: &str, exe_dir: &str, release: &Release) -> Result<(), Problem> {
    let n = release.revision;
    let data = release_zip(root, release)?;
    let entries = zip::entries(&data).map_err(|_| Problem::OldGameDamaged(n))?;
    let folder = |code| Problem::OldGameFolder(win::error_text(code));
    win::create_folders(exe_dir).map_err(folder)?;
    win::compress_folder(&format!("{root}\\.."));
    for ((inside, name), sha256) in GAME_FILES.iter().zip(&release.files) {
        let entry = entries.iter().find(|entry| entry.name == *inside).ok_or(Problem::OldGameDamaged(n))?;
        let bytes = entry.read().map_err(|_| Problem::OldGameDamaged(n))?;
        if sha256::digest(&bytes) != *sha256 {
            return Err(Problem::OldGameDamaged(n));
        }
        win::write_file(&format!("{exe_dir}\\{name}"), &bytes).map_err(folder)?;
    }
    let _ = win::delete(&format!("{root}\\{ZIP_NAME}"));
    log!("replay: revision {n}'s game files taken out of its ZIP into {exe_dir}");
    Ok(())
}

/// Revision `release.revision`'s game folder: its three files found in it or
/// brought there, the installed files it needs linked beside them.
pub fn prepare(layout: &Layout, release: &Release) -> Result<OldGame, Problem> {
    let n = release.revision;
    let root = root(layout, n);
    let exe_dir = format!("{root}\\binaries\\x86");
    if files_in_place(&exe_dir, release) {
        log!("replay: revision {n}'s game files are in {exe_dir}");
    } else {
        fill(&root, &exe_dir, release)?;
    }
    let exe = format!("{exe_dir}\\{}", GAME_FILES[0].1);
    let exe_bytes = win::read_file(&exe, MAX_ZIP).map_err(|code| Problem::Disk(win::error_text(code)))?;
    let required = old_replay::required_patches(&exe_bytes).ok_or(Problem::OldGameDamaged(n))?;
    // Every patch it requires installed, before anything is linked: else a
    // compaction took one (no floor declared for it).
    if let Some(&patch) = required
        .iter()
        .find(|patch| !win::exists(&format!("{}\\resources.db.patch_{patch}", layout.game_dir)))
    {
        log!("replay: revision {n}'s exe requires resources.db.patch_{patch}, which is not installed");
        return Err(Problem::Old(Refusal::PatchGone { revision: n, patch }));
    }
    let folder = |code| Problem::OldGameFolder(win::error_text(code));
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
    Ok(OldGame { revision: n, exe_dir, exe })
}

/// Called when an update is about to replace the installed game: keeps the
/// outgoing revision's three files in its folder, so that its replays play
/// with no download. Only files with the table's sha256 are kept (a local
/// build has none); best effort: an update never fails for it.
pub fn keep_outgoing(layout: &Layout, revision: u8) {
    let Some(release) = old_replay::release(revision) else {
        log!("revision {revision}'s game files are not kept for its replays: release/revisions.tsv has no row of it");
        return;
    };
    let root = root(layout, revision);
    let exe_dir = format!("{root}\\binaries\\x86");
    if files_in_place(&exe_dir, &release) {
        return;
    }
    let mut files = Vec::new();
    for ((_, name), sha256) in GAME_FILES.iter().zip(&release.files) {
        match win::read_file(&format!("{}\\{name}", layout.exe_dir), MAX_ZIP) {
            Ok(bytes) if sha256::digest(&bytes) == *sha256 => files.push((*name, bytes)),
            _ => {
                log!("revision {revision}'s game files are not kept for its replays: {name} is not its released one");
                return;
            }
        }
    }
    if let Err(code) = win::create_folders(&exe_dir) {
        log!("revision {revision}'s game files are not kept for its replays: {}", win::error_text(code));
        return;
    }
    win::compress_folder(&format!("{root}\\.."));
    for (name, bytes) in &files {
        if let Err(code) = win::write_file(&format!("{exe_dir}\\{name}"), bytes) {
            log!("revision {revision}'s {name} is not kept for its replays: {}", win::error_text(code));
            return;
        }
    }
    log!("revision {revision}'s game files kept in {exe_dir}, for its replays");
    prune(layout, revision);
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
    let floor = old_replay::floor().map(|floor| floor.revision);
    for n in old_replay::to_delete(&existing, current, floor) {
        log!("replay: revision {n}'s game folder deleted (the newest {} are kept, none below the floor {floor:?})", old_replay::KEEP);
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
