//! First installation of the original game, before applying the Skhid ZIP.
//!
//! Its archive's addresses are the server's (`GET /game`: the release's,
//! then the mirrors srp is given), or, when the server cannot be reached or
//! offers none, the ones built into this updater at release time. They are
//! tried in their order (`client/updater/README.md`, "Mirrors"): any
//! failure moves on to the next, which goes on from the bytes already on
//! disk; the pinned size and SHA-256 decide.
use crate::{
    Session,
    http::{self, HttpError},
    install::Layout,
    log::log,
    text, torrent, win,
};
use alloc::{format, string::String, vec::Vec};
use updater_logic::{
    download::{self, Action, Decision, Event, Failure, Mirrors},
    game::{self, Pin},
    patches::{self as list, Address, Download},
    pipe::{ToLauncher, Work, step},
    problem::{Fault, Miss},
    route::SiteRoute,
    sha256::{from_hex, to_hex},
    url::Url,
};

/// The original files this folder needs: with a base named
/// (`crate::base`), all but the game's own `resources.db`, which the base
/// step brings.
fn files(layout: &Layout) -> &'static [(&'static str, Pin)] {
    game::files(crate::base::named(layout).ok().flatten().as_ref())
}

pub fn present(layout: &Layout) -> bool {
    let exe = "binaries/x86/survarium.exe";
    files(layout)
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| *name == exe || *name == "resources.db")
        .all(|name| win::file_size(&place(layout, name)).is_ok_and(|size| size > 0))
}

fn extractor_path(layout: &Layout) -> String {
    format!("{}\\{}", layout.exe_dir, game::EXTRACTOR_NAME)
}

/// The extractor beside the updater is the pinned file. It comes with the
/// Skhid archive; when it is not there or not that file, the Skhid files
/// are installed first, which brings it.
pub fn extractor_ready(layout: &Layout) -> bool {
    win::hash_file(&extractor_path(layout))
        .is_ok_and(|(size, hash)| game::EXTRACTOR.matches(size, hash))
}

/// Removes what an attempt that was cut short left in the game folder (the
/// PC switched off, the updater killed while the extractor ran): extraction
/// folders, each with up to 6.3 GB in it, and, once the game is there, the
/// 2.9 GB download. The caller holds the installation lock, so no other
/// updater is extracting here.
pub fn sweep(layout: &Layout) {
    for name in win::list_folders(&layout.game_dir, STAGE_PATTERN) {
        let stage = format!("{}\\{name}", layout.game_dir);
        clean_stage(&stage);
        if win::exists(&stage) {
            log!(
                "left over and not removed (in use, or it holds files that are not the game's): {stage}"
            );
        } else {
            log!("removed a left-over extraction folder: {stage}");
        }
    }
    let archive = archive_path(layout);
    if present(layout) && win::exists(&archive) && win::delete(&archive).is_ok() {
        log!("removed the left-over game download: {archive}");
    }
    if present(layout) {
        remove_parts(layout);
    }
    let output = output_path(layout);
    if win::exists(&output) {
        log!("what the extractor printed in an attempt that was cut short:");
        log_output(&output);
    }
}

/// The game files' torrent parts ([`PART`]).
fn remove_parts(layout: &Layout) {
    for (name, _) in game::FILES {
        let part = format!("{}{PART}", place(layout, name));
        if win::exists(&part) && win::delete(&part).is_ok() {
            log!("removed the left-over torrent download: {part}");
        }
    }
}

/// Where the extractor's messages go while it runs, beside the log.
fn output_path(layout: &Layout) -> String {
    format!("{}\\updater_skhid.7zr.txt", layout.exe_dir)
}

/// The extractor prints some twenty lines for the five files and its
/// progress, a few hundred bytes a percent; the end of more than this is
/// kept, where the errors are.
const OUTPUT_LIMIT: usize = 64 * 1024;

/// Enough of the end of what the extractor printed to hold its last
/// progress (`game::extracted_percent`).
const PROGRESS_LIMIT: usize = 1024;

/// Copies what the extractor printed into the log, line by line, and removes
/// its file. Without this the log has the extractor's exit number only, and
/// not which file it could not write or why.
fn log_output(path: &str) {
    match win::read_tail(path, OUTPUT_LIMIT) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            for line in game::output_lines(&text) {
                log!("7zr: {line}");
            }
        }
        Err(code) => log!(
            "what the extractor printed cannot be read: {}",
            win::error_text(code)
        ),
    }
    let _ = win::delete(path);
}

/// `win::staging_dir` makes `.skhid-extract-<ticks>-<n>`.
const STAGE_PATTERN: &str = ".skhid-extract-*";

fn archive_path(layout: &Layout) -> String {
    format!("{}\\.skhid-game.7z", layout.game_dir)
}

fn io_error(action: &str, code: win::Code) -> Option<String> {
    if code == windows_sys::Win32::Foundation::ERROR_CANCELLED {
        return None;
    }
    Some(format!("Cannot {action}: {}.", win::error_text(code)))
}

/// What the log calls the archive's download (`download::line`), as
/// Skhid-without-updater.bat does.
const LABEL: &str = "skhid-game";

/// The archive's addresses built into this updater at release time
/// (`SKHID_BUILTIN_GAME`, the `/game` of the release's list, which
/// `release/build-zip` passes to the build): those of the pinned archive.
fn built_in() -> Option<Download> {
    option_env!("SKHID_BUILTIN_GAME")
        .and_then(|text| list::parse_game(text.as_bytes()).ok())
        .filter(|offered| game::ARCHIVE.matches(offered.size, offered.sha256))
}

/// Where the archive is, in the order its addresses are tried: the
/// server's `GET /game` when it offers the pinned archive (a server that
/// answers always wins), else the addresses built in.
fn addresses(session: &mut Session, server: Option<&Url>, site: &SiteRoute) -> Result<Vec<Address>, Option<String>> {
    let mut why = String::from("the update server cannot be reached.");
    if let Some(server) = server {
        why = match http::get(site, server, "/game", 64 * 1024, &mut |_, _| session.pump()) {
            Ok(body) => match list::parse_game(&body) {
                Ok(offered) if game::ARCHIVE.matches(offered.size, offered.sha256) => {
                    log!(
                        "game: {} offers {} address(es) of the archive",
                        server.host,
                        offered.addresses.len()
                    );
                    return Ok(offered.addresses);
                }
                Ok(_) => format!(
                    "{} offers another archive than the one this updater installs.",
                    server.host
                ),
                Err(error) => format!("{}'s /game cannot be used ({error:?}).", server.host),
            },
            Err(HttpError::Stopped) => return Err(None),
            Err(error) => text::http(server, "/game", &error),
        };
        log!("game: {why}");
    }
    match built_in() {
        Some(offered) => {
            log!(
                "game: the {} address(es) built into this updater are used",
                offered.addresses.len()
            );
            Ok(offered.addresses)
        }
        None => Err(Some(text::game_no_address(&why))),
    }
}

fn check(
    path: &str,
    pin: Pin,
    session: &mut Session,
) -> Result<Option<win::LockedFile>, Option<String>> {
    let sha256 = from_hex(pin.sha256.as_bytes()).expect("a pin's SHA-256");
    check_whole(path, pin.size, &sha256, session)
}

/// The file at `path` opened and held when it has this size and SHA-256
/// (hashed now, the launcher shown "checking"); `None` when it is another
/// file or none.
pub fn check_whole(
    path: &str,
    size: u64,
    sha256: &[u8; 32],
    session: &mut Session,
) -> Result<Option<win::LockedFile>, Option<String>> {
    let wanted = size;
    match win::file_size(path) {
        Ok(size) if size != wanted => return Ok(None),
        Err(code) if win::is_missing(code) => return Ok(None),
        Err(code) => return Err(io_error("read the downloaded file size", code)),
        _ => {}
    }
    let file = match win::LockedFile::open(path) {
        Ok(file) => file,
        Err(code) if win::is_missing(code) => return Ok(None),
        Err(code) => return Err(io_error("open the downloaded file", code)),
    };
    session.begin(Work::CheckingFiles);
    let (size, hash) = file
        .verify(&mut |done| {
            session.progress(Work::CheckingFiles, done, wanted);
            !session.left()
        })
        .map_err(|code| io_error("verify the downloaded file", code))?;
    Ok((size == wanted && hash == *sha256).then_some(file))
}

/// A file downloaded whole from its addresses.
pub struct Wanted<'a> {
    /// What its lines of the log start with (`download::line`).
    pub label: &'a str,
    /// What a failure of every address names.
    pub name: &'a str,
    pub size: u64,
    pub sha256: [u8; 32],
    /// The player's words when no address gave it, of each one's failure.
    pub failed: fn(&str) -> String,
}

/// Returns a read lock only after hashing the bytes actually on disk. The lock
/// stays alive until the extractor exits, preventing replacement after checking.
///
/// The addresses are tried in their order, each once a run
/// (`download::Mirrors`); any failure moves on to the next, which goes on
/// from the bytes on disk (they are the same file at every address), and a
/// slow one with much to go has the others sampled and the fastest gone
/// on at. A download left by a run that stopped is gone on from the same
/// way. One line of the log a try, a failure and a decision of speed.
fn fetch(
    session: &mut Session,
    site: &SiteRoute,
    addresses: &[Address],
    path: &str,
    pin: Pin,
) -> Result<win::LockedFile, Option<String>> {
    let wanted = Wanted {
        label: LABEL,
        name: game::ARCHIVE_NAME,
        size: pin.size,
        sha256: from_hex(pin.sha256.as_bytes()).expect("a pin's SHA-256"),
        failed: text::game_download_failed,
    };
    fetch_whole(session, site, addresses, path, &wanted)
}

/// [`fetch`] of any file: the game's archive, and the base
/// (`crate::base`), which is downloaded the same way.
pub fn fetch_whole(
    session: &mut Session,
    site: &SiteRoute,
    addresses: &[Address],
    path: &str,
    wanted: &Wanted,
) -> Result<win::LockedFile, Option<String>> {
    let label = wanted.label;
    let size = wanted.size;
    if let Some(file) = check_whole(path, size, &wanted.sha256, session)? {
        log!("reusing verified download: {path}");
        return Ok(file);
    }
    let count = addresses.len();
    let mut mirrors = Mirrors::new(count, 1);
    let mut failed: Vec<(String, String)> = Vec::new();
    let mut misses: Vec<Miss> = Vec::new();
    session.begin(Work::Downloading);
    loop {
        if !session.pump() {
            return Err(None);
        }
        let at = mirrors.at();
        let address = &addresses[at];
        let host = address.url.host.as_str();
        // A whole file that is here failed its check: it is no part.
        let mut have = win::file_size(path).unwrap_or(0);
        if have >= size {
            let _ = win::delete(path);
            have = 0;
        }
        log!(
            "{}",
            download::line(
                label,
                "try",
                host,
                &format!(
                    "address {} of {count}, {}, from byte {have}",
                    at + 1,
                    address.text
                )
            )
        );
        session.work(Work::Downloading);
        session.restart_speed();
        mirrors.on(Event::Begin {
            ticks: win::ticks(),
            done: have,
        });
        let (result, received) = match get(session, site, &mut mirrors, addresses, path, have, wanted)? {
            Tried::Moved => continue,
            Tried::Answered(result, received) => (result, received),
        };
        let (why, miss, failure) = match result {
            Ok(()) => match win::file_size(path).unwrap_or(0) {
                got if got != size => (
                    format!("cut short at byte {got} of {size}"),
                    Miss::Answered(Fault::CutShort),
                    Failure::Network,
                ),
                _ => match check_whole(path, size, &wanted.sha256, session)? {
                    Some(file) => {
                        log!(
                            "{}",
                            download::line(
                                label,
                                "ok",
                                host,
                                &format!("{size} bytes, SHA-256 verified")
                            )
                        );
                        return Ok(file);
                    }
                    None => {
                        let _ = win::delete(path);
                        (
                            format!(
                                "wrong SHA-256 (not {})",
                                String::from_utf8_lossy(&to_hex(&wanted.sha256))
                            ),
                            Miss::Answered(Fault::Damaged),
                            Failure::Refused,
                        )
                    }
                },
            },
            Err(error) => (text::reason(&error), error.miss(), error.failure()),
        };
        log!(
            "{}",
            download::line(
                label,
                "failed",
                host,
                &format!("{why} ({received} bytes received)")
            )
        );
        failed.push((host.into(), why));
        misses.push(miss);
        match mirrors.on(Event::Failed {
            ticks: win::ticks(),
            failure,
        }) {
            Action::Go { to, decision, .. } => {
                if let Some(decision) = decision {
                    let from = win::file_size(path).unwrap_or(0);
                    log!("{}", decision_line(label, addresses, at, to, from, &decision));
                }
            }
            Action::Stay | Action::GiveUp => break,
        }
    }
    // Bytes got stay for the next start; no byte, no file.
    if win::file_size(path).is_ok_and(|size| size == 0) {
        let _ = win::delete(path);
    }
    session.failed(wanted.name, &misses);
    Err(Some((wanted.failed)(&download::failures(&failed))))
}

/// A decision of speed, as a line of the log: `skhid-game  speed  <host>: ...`.
fn decision_line(
    label: &str,
    addresses: &[Address],
    at: usize,
    to: usize,
    from: u64,
    decision: &Decision,
) -> String {
    let host = |index: usize| addresses[index].url.host.clone();
    download::line(label, "speed", &host(at), &decision.line(to, from, &host))
}

/// How a try ended.
enum Tried {
    /// What the address answered, and the bytes received of it.
    Answered(Result<(), HttpError>, u64),
    /// Left for a faster address (`mirrors.at()`), its bytes kept.
    Moved,
}

/// One try of the address in use: its bytes into `path` from byte `from`
/// on, or from 0 when it gives the whole file again. `Err` for a failure
/// here (the disk), not of the address, and when told to stop (the bytes
/// stay for the next run).
fn get(
    session: &mut Session,
    site: &SiteRoute,
    mirrors: &mut Mirrors,
    addresses: &[Address],
    path: &str,
    from: u64,
    wanted: &Wanted,
) -> Result<Tried, Option<String>> {
    let (size, label) = (wanted.size, wanted.label);
    let at = mirrors.at();
    let address = &addresses[at];
    let file = win::File::download(path, from)
        .map_err(|code| io_error("save the download", code))?;
    let mut moved = false;
    let saved = http::get_file_into(
        &file,
        site,
        &address.url,
        from,
        size,
        &mut |to| log!("{label}: {} redirects to {to}", address.text),
        &mut |done, _| {
            if !session.progress(Work::Downloading, done, size) {
                return false;
            }
            let event = Event::Progress {
                ticks: win::ticks(),
                done,
                size: Some(size),
            };
            match mirrors.on(event) {
                Action::Go { to, decision, .. } => {
                    if let Some(decision) = decision {
                        log!("{}", decision_line(label, addresses, at, to, done, &decision));
                    }
                    // The whole file here already: nothing to move for.
                    moved = to != at && done < size;
                    !moved
                }
                Action::Stay | Action::GiveUp => true,
            }
        },
    );
    drop(file);
    match saved {
        Err(http::DiskError::Write(code)) => Err(io_error("save the download", code)),
        Err(http::DiskError::Flush(code)) => Err(io_error("flush the download to disk", code)),
        Ok(_) if moved => Ok(Tried::Moved),
        Ok(saved) if saved.result == Err(HttpError::Stopped) => Err(None),
        Ok(saved) => Ok(Tried::Answered(saved.result, saved.received)),
    }
}

fn extracted(stage: &str, name: &str) -> String {
    format!("{stage}\\Survarium\\game\\{}", name.replace('/', "\\"))
}

fn clean_stage(stage: &str) {
    for (name, _) in game::FILES {
        let _ = win::delete(&extracted(stage, name));
    }
    for dir in [
        "resources\\sources\\splash_screens",
        "resources\\sources",
        "resources\\ssl",
        "resources",
        "binaries\\x86",
        "binaries",
        "",
    ] {
        win::remove_dir(&format!("{stage}\\Survarium\\game\\{dir}"));
    }
    win::remove_dir(&format!("{stage}\\Survarium"));
    win::remove_dir(stage);
}

/// Beside a game file fetched by torrent. Kept when HTTPS takes over, so the
/// next start resumes from its checked pieces.
const PART: &str = ".skhid-torrent";

fn place(layout: &Layout, name: &str) -> String {
    format!("{}\\{}", layout.game_dir, name.replace('/', "\\"))
}

/// The missing original files the torrent has as build 2777 has them (its
/// `bugtrap.dll` and certificate are Skhid's, from the overlay), each
/// checked by its pin before it is put in place. `Ok(None)`: HTTPS instead.
fn by_torrent(session: &mut Session, layout: &Layout) -> Result<Option<bool>, Option<String>> {
    let Some(offered) = torrent::offered(session, layout) else {
        return Ok(None);
    };
    let wanted: Vec<(&str, Pin, usize)> = files(layout)
        .iter()
        .filter(|(name, _)| !win::exists(&place(layout, name)))
        .filter_map(|&(name, pin)| {
            let index = torrent::file_index(&offered.torrent, &format!("game/{name}"))?;
            (offered.torrent.files[index].size == pin.size).then_some((name, pin, index))
        })
        .collect();
    if wanted.is_empty() {
        return Ok(None);
    }
    // What the parts of an earlier start hold is on the disk already.
    let needed = wanted
        .iter()
        .map(|(name, pin, _)| {
            let part = win::file_size(&format!("{}{PART}", place(layout, name))).unwrap_or(0);
            pin.size.saturating_sub(part)
        })
        .sum::<u64>()
        + (256 << 20);
    if win::free_space(&layout.game_dir).is_none_or(|free| free < needed) {
        log!("game: by torrent: {needed} bytes of free space needed: HTTPS");
        return Ok(None);
    }
    let mut files = Vec::new();
    for (name, _, index) in &wanted {
        let part = format!("{}{PART}", place(layout, name));
        win::create_folders(win::split_path(&part).0)
            .map_err(|code| io_error("create the game's folders", code))?;
        files.push((*index, part));
    }
    log!("game: {} original file(s) by torrent", wanted.len());
    match torrent::fetch(session, &offered, &files) {
        torrent::Fetched::Done => {}
        torrent::Fetched::Stopped => return Err(None),
        torrent::Fetched::Not(why) => {
            log!("game: by torrent: {why}: HTTPS");
            return Ok(None);
        }
    }
    for ((name, pin, _), (_, part)) in wanted.iter().zip(&files) {
        if check(part, *pin, session)?.is_none() {
            log!("game: by torrent: {name} is not build 2777's (its pin): HTTPS");
            let _ = win::delete(part);
            return Ok(None);
        }
    }
    let mut added: Vec<String> = Vec::new();
    for ((name, _, _), (_, part)) in wanted.iter().zip(&files) {
        let target = place(layout, name);
        if let Err(code) = win::rename(part, &target, false) {
            for path in added.iter().rev() {
                let _ = win::delete(path);
            }
            return Err(io_error("install the original game files", code));
        }
        added.push(target);
    }
    log!("installed original game by torrent: {} files added", added.len());
    Ok(Some(present(layout)).filter(|&present| present))
}

/// Installs only missing original files. Every extraction and check finishes
/// before promotion; failed promotions undo only files added by this attempt.
///
/// `server`: the update server, when it answered this run (HTTPS, as with
/// torrent off); else the torrent first, then the archive's addresses built
/// into this updater. `site`: the run's route to the update server.
pub fn ensure(
    session: &mut Session,
    layout: &Layout,
    server: Option<&Url>,
    site: &SiteRoute,
) -> Result<bool, Option<String>> {
    if present(layout) {
        return Ok(false);
    }
    if server.is_none()
        && let Some(added) = by_torrent(session, layout)?
    {
        return Ok(added);
    }
    log!("original game files missing; downloading the pinned 0.26g archive");
    // The extractor first: without it 2.9 GB would be downloaded for nothing.
    // It is a file of the Skhid archive and is never downloaded on its own;
    // it stays locked from this check until it has run.
    let extractor_path = extractor_path(layout);
    let Some(extractor) = check(&extractor_path, game::EXTRACTOR, session)? else {
        return Err(Some(format!(
            "The original game cannot be unpacked: {} beside the updater is missing or is not the file this updater runs (7-Zip's 7zr.exe, {} bytes, SHA-256 {}). It comes with the Skhid archive: unpack that archive again. Nothing was downloaded or run.",
            game::EXTRACTOR_NAME,
            game::EXTRACTOR.size,
            game::EXTRACTOR.sha256
        )));
    };
    let archive_path = archive_path(layout);
    // Archive + unpacked files + room for the Skhid overlay; an archive that
    // is here already (kept after an extraction that failed) needs no room
    // again. This works on a 32-bit updater too: file sizes and progress are
    // u64 throughout.
    let downloaded = win::file_size(&archive_path).is_ok_and(|size| size == game::ARCHIVE.size);
    let files = files(layout);
    let unpacked = files.iter().map(|(_, pin)| pin.size).sum::<u64>();
    let needed = if downloaded { 0 } else { game::ARCHIVE.size } + unpacked + (256 << 20);
    let free_space = || {
        win::free_space(&layout.game_dir)
            .ok_or_else(|| Some(String::from("Cannot check free disk space for the game installation.")))
    };
    let mut free = free_space()?;
    if free < needed {
        // Kept torrent parts give way to the archive.
        remove_parts(layout);
        free = free_space()?;
    }
    if free < needed {
        return Err(Some(format!(
            "The game installation needs {needed} bytes of free space; this disk has {free}."
        )));
    }
    let addresses = addresses(session, server, site)?;
    let archive = fetch(session, site, &addresses, &archive_path, game::ARCHIVE)?;
    let stage = win::staging_dir(&layout.game_dir)
        .map_err(|code| io_error("create an extraction folder", code))?;
    let result = (|| {
        session.begin(Work::Installing);
        session.send(ToLauncher::InstallInfo {
            step: step::EXTRACT,
            text: "Survarium 0.26g",
        });
        // -bsp1: its progress goes to the output, read meanwhile for the
        // launcher's bar. -sccUTF-8: what it prints is UTF-8, so a folder
        // name in any alphabet reads right in the log.
        let mut command = format!(
            "\"{extractor_path}\" x \"{archive_path}\" -o\"{stage}\" -y -bsp1 -bb0 -sccUTF-8"
        );
        for (name, _) in files {
            command.push_str(&format!(" \"Survarium/game/{name}\""));
        }
        let output_path = output_path(layout);
        let code = win::run_wait(
            &extractor_path,
            &command,
            &layout.game_dir,
            &output_path,
            &mut || {
                if let Some(percent) = win::read_tail(&output_path, PROGRESS_LIMIT)
                    .ok()
                    .and_then(|tail| game::extracted_percent(&tail))
                {
                    let _ = session.progress(Work::Installing, unpacked * u64::from(percent) / 100, unpacked);
                }
                session.pump()
            },
        );
        log_output(&output_path);
        let code = code.map_err(|code| io_error("extract the original game", code))?;
        log!("the extractor ended with exit {code}");
        if code != 0 {
            return Err(Some(format!(
                "The game extractor failed (exit {code}). Nothing was installed. What it \
                 printed is in game\\logs\\updater_skhid.<date>.log."
            )));
        }
        for (name, expected) in files {
            if win::file_size(&extracted(&stage, name)).ok() != Some(expected.size) {
                return Err(Some(format!(
                    "The extracted game file {name} is missing or has the wrong size. Nothing was installed."
                )));
            }
        }
        // Do not silently accept an empty file or a directory in a required
        // destination, and do not overwrite a user's conflicting path.
        for (name, _) in files {
            let target = format!("{}\\{}", layout.game_dir, name.replace('/', "\\"));
            if win::exists(&target) && !win::file_size(&target).is_ok_and(|size| size > 0) {
                return Err(Some(format!(
                    "Cannot install {name}: its destination is empty, unreadable or a directory. Move it aside and retry."
                )));
            }
        }
        let original = check(
            &extracted(&stage, "binaries/x86/survarium.exe"),
            game::ORIGINAL_EXE,
            session,
        )?;
        if original.is_none() {
            return Err(Some("The extracted survarium.exe failed its pinned SHA-256 check. Nothing was installed.".into()));
        }
        drop(original);
        if !session.pump() {
            return Err(None);
        }
        let mut added: Vec<String> = Vec::new();
        for (name, _) in files {
            let target = format!("{}\\{}", layout.game_dir, name.replace('/', "\\"));
            // Preserve existing files, including the Skhid certificate and DLL.
            if win::exists(&target) {
                continue;
            }
            let result = win::create_folders(win::split_path(&target).0)
                .and_then(|()| win::rename(&extracted(&stage, name), &target, false));
            if let Err(code) = result {
                for path in added.iter().rev() {
                    let _ = win::delete(path);
                }
                return Err(io_error("install the original game files", code));
            }
            added.push(target);
        }
        log!("installed original game: {} files added", added.len());
        Ok(true)
    })();
    clean_stage(&stage);
    drop(extractor);
    drop(archive);
    // Retain the verified download on extraction failure for a retry; it is
    // always rehashed next time. (A download that failed stays too: the
    // next try goes on from its bytes.) Successful installs need no archive cache.
    // The extractor is a file of the Skhid archive and stays.
    if result.is_ok() {
        let _ = win::delete(&archive_path);
        remove_parts(layout);
    }
    result
}
