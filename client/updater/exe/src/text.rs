//! Every sentence the updater shows a player. Each says what went wrong
//! and, where there is one, what to do about it. English only (but the
//! boxes of `updater_logic::problem`: game files an antivirus removed, a
//! download that failed, no connection, a server this network blocks; and
//! the box of a file held, `updater_logic::file_error`); the
//! launcher's own states and its progress bar are in the launcher's
//! language. A message goes to the launcher as at most 255 ASCII characters,
//! so the sentences are short and name files by their last parts.

use alloc::format;
use alloc::string::String;

use updater_logic::network;
use updater_logic::problem::{Fault, Miss};
use updater_logic::url::Url;
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL, ERROR_LOCK_VIOLATION,
    ERROR_SHARING_VIOLATION, ERROR_WRITE_PROTECT,
};

use crate::http::HttpError;
use crate::install::InstallError;
use crate::win::{self, Code};

/// The title of the updater's own message boxes.
pub const TITLE: &str = "Skhid";

/// The last two parts of a path: enough to know the file, short enough for
/// the launcher's line.
fn short(path: &str) -> &str {
    let mut cut = path.len();
    for _ in 0..2 {
        match path[..cut].rfind(['\\', '/']) {
            Some(at) => cut = at,
            None => return path,
        }
    }
    &path[cut + 1..]
}

fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1 << 20)
}

pub fn usage() -> String {
    "The Skhid updater is started by launcher_skhid.exe. To update by hand, every patch file \
     hashed again, start it as: updater_skhid.exe check (to see whether the game's files are \
     updated: updater_skhid.exe ready). To watch a local replay: \
     updater_skhid.exe open-replay \"C:\\path\\match.sur\"."
        .into()
}

pub fn wrong_folder(path: &str) -> String {
    format!(
        "The updater must be in the game's folder game\\binaries\\x86, beside survarium.exe. \
         It is here:\n{path}"
    )
}

pub fn bad_address(address: &str, source: &str) -> String {
    format!(
        "The update server address \"{address}\" ({source}) is not valid. It must be \
         https://host. Delete updater_skhid.url to use the default server."
    )
}

pub fn newer_format(server: &Url) -> String {
    format!(
        "{} offers the client files in a newer form than this updater reads. Download the \
         current files from the server's page and copy them over the game.",
        server.host
    )
}

pub fn archive_too_large(server: &Url) -> String {
    format!(
        "{} offers client files larger than this updater takes. Tell the server's operator.",
        server.host
    )
}

pub fn not_the_server(server: &Url, detail: &str) -> String {
    format!(
        "The answer from {} is not the update server's ({detail}). A proxy or a Wi-Fi sign-in \
         page may stand in between. Try again later.",
        server.host
    )
}

pub fn nothing_offered(server: &Url) -> String {
    format!(
        "{} offers no client files now. Try again later.",
        server.host
    )
}

pub fn busy(server: &Url) -> String {
    format!(
        "{} is busy with other downloads. Try again in a minute.",
        server.host
    )
}

pub fn checksum_mismatch(server: &Url) -> String {
    format!(
        "The files downloaded from {} are damaged (the checksum is wrong). Nothing was \
         installed. Try again.",
        server.host
    )
}

pub fn bad_archive(detail: &str) -> String {
    format!(
        "The downloaded archive cannot be used ({detail}). Nothing was installed. Tell the server's operator."
    )
}

/// The server could not be asked, but the installed files are whole.
pub fn offline(reason: &str) -> String {
    format!("No update check: {reason} The installed files are complete, so you can play.")
}

/// The server could not be asked, and nothing was ever installed by this
/// updater (the files were copied by hand).
pub fn offline_unchecked(reason: &str) -> String {
    format!("No update check: {reason} The files could not be checked; you can try to play.")
}

/// The server could not be asked, and a file it installed is gone or changed.
pub fn offline_damaged(reason: &str, name: &str) -> String {
    format!(
        "{} is missing or damaged and cannot be repaired now: {reason}",
        short(name)
    )
}

/// The server could not be asked, and a file it installed cannot be read
/// (Windows' error code).
pub fn offline_unreadable(reason: &str, name: &str, code: Code) -> String {
    format!(
        "{} cannot be read ({}, error {code}) and cannot be repaired now: {reason}",
        short(name),
        win::error_text(code)
    )
}

pub fn restart_failed(reason: &str) -> String {
    format!(
        "The launcher was updated but could not be started again ({reason}). Start \
         launcher_skhid.exe yourself."
    )
}

pub fn repairing(name: &str) -> String {
    format!("repairing {name}")
}

/// After the first sentence of a server that could not be reached
/// (`updater_logic::network`), for the launcher's line and the log: the box
/// (`updater_logic::problem`, `updater_logic::diagnosis`) tells which.
const UNREACHED: &str = "It may be restarting or offline, or a firewall or this network may block it.";

pub fn http(server: &Url, path: &str, error: &HttpError) -> String {
    let host = &server.host;
    if let Miss::Unreached(failure) = error.miss() {
        return format!("{} {UNREACHED}", network::english(failure, host));
    }
    match error {
        HttpError::Network(step, code) => match error.miss() {
            Miss::Answered(Fault::Insecure) => format!(
                "No secure connection to {host} (error {code}). Check this PC's date and time, \
                 and that no program intercepts HTTPS."
            ),
            Miss::Answered(Fault::CutShort) => format!(
                "The download from {host} broke off (error {code}: {}). Try again.",
                win::error_text(*code)
            ),
            _ => format!("Network error {code} ({step}) while asking {host}. Try again later."),
        },
        HttpError::Status(status) => {
            format!("{host} answered {path} with error {status}. Try again later.")
        }
        HttpError::TooLarge => format!("The answer of {host} to {path} is too large."),
        HttpError::Cut { got, expected } => {
            format!("The download from {host} broke off ({got} of {expected} bytes). Try again.")
        }
        HttpError::Stopped => "Stopped.".into(),
        HttpError::Html(Some(title), _) => {
            format!("{host} answered {path} with a web page, not the file (\"{title}\").")
        }
        HttpError::Html(None, _) => format!(
            "{host} answered {path} with a web page, not the file (a sign-in or virus-scan page)."
        ),
        HttpError::Redirects => format!(
            "{host} redirected {path} more than {} times.",
            updater_logic::url::MAX_REDIRECTS
        ),
        HttpError::BadRedirect(location) => {
            format!("{host} redirected {path} to an address the updater does not take: {location}")
        }
        HttpError::BadRange => {
            format!("{host} answered {path} with another part of the file than was asked for.")
        }
        HttpError::PastEnd(size) => format!(
            "{host} has no byte of the file past those downloaded before{}: they are deleted. Try again.",
            size.map_or_else(String::new, |size| format!(" (it says the file is {size} bytes)"))
        ),
    }
}

/// Why one address of a file did not give it, in a few words, for the log
/// and the list of every address's failure: which timeout, the host not
/// found or not reached, the status, a web page and its title, cut short.
pub fn reason(error: &HttpError) -> String {
    match error {
        HttpError::Network(step, code) => match (*step, *code) {
            ("send" | "connect", network::ERROR_WINHTTP_TIMEOUT) => {
                "connect timeout (no connection within 10 s)".into()
            }
            ("receive" | "status", network::ERROR_WINHTTP_TIMEOUT) => {
                "receive timeout (no answer within 30 s)".into()
            }
            (_, network::ERROR_WINHTTP_TIMEOUT) => {
                "receive timeout (nothing received for 30 s)".into()
            }
            (_, network::ERROR_WINHTTP_NAME_NOT_RESOLVED) => "host not found (DNS)".into(),
            (_, network::ERROR_WINHTTP_CANNOT_CONNECT) => {
                "unreachable (connection refused or no route)".into()
            }
            (_, network::ERROR_WINHTTP_CONNECTION_ERROR) => "connection reset".into(),
            (step, code) => format!("network error {code} ({step}: {})", win::error_text(code)),
        },
        HttpError::Status(status) => format!("HTTP {status}"),
        HttpError::TooLarge => "larger than the file".into(),
        HttpError::Cut { got, expected } => format!("cut short at byte {got} of {expected}"),
        HttpError::Stopped => "stopped".into(),
        HttpError::Html(Some(title), _) => format!("web page \"{title}\", not the file"),
        HttpError::Html(None, _) => "web page, not the file".into(),
        HttpError::Redirects => {
            format!("more than {} redirects", updater_logic::url::MAX_REDIRECTS)
        }
        HttpError::BadRedirect(location) => {
            format!("redirect to an address the updater does not take: {location}")
        }
        HttpError::BadRange => "answered another part of the file than was asked for".into(),
        HttpError::PastEnd(Some(size)) => format!("no byte past those kept (HTTP 416, the file is {size} bytes)"),
        HttpError::PastEnd(None) => "no byte past those kept (HTTP 416)".into(),
    }
}

/// None of the game archive's addresses gave it: each one's host and why
/// (the start of it fits the launcher's line, [`reported`]).
pub fn game_download_failed(failures: &str) -> String {
    format!(
        "Game download failed: {failures}. Start the launcher again: it goes on from where it \
         stopped."
    )
}

/// Where to send the log, worded as the crash reporter's
/// (`client/bugtrap/src/crash_text.rs`): said after every failure the
/// player ends on ([`reported`]).
pub const SEND_LOG: &str = "Send the newest game\\logs\\updater_skhid.<date>.log to #bugreports in \
                            Discord (tag: install): discord.gg/QUmJg3gBhg";

/// The longest line the launcher shows (`updater_logic::pipe`).
const LINE: usize = 255;

/// A failure the run ends on, with [`SEND_LOG`] after it: the reason cut
/// to leave it room in the launcher's line (the log has the whole of it).
pub fn reported(message: &str) -> String {
    let room = LINE - SEND_LOG.len() - 1;
    let shown: String = if message.chars().count() > room {
        let mut cut: String = message.chars().take(room - 3).collect();
        cut.push_str("...");
        cut
    } else {
        message.into()
    };
    format!("{shown} {SEND_LOG}")
}

/// The game is missing and no address of its archive is known: the server
/// offers none (`reason`) and this updater has none built in.
pub fn game_no_address(reason: &str) -> String {
    format!(
        "The original game is not installed, and no address of its archive is known: {reason} \
         Nothing was downloaded."
    )
}

/// What to do about a file error, by its Windows code.
fn advice(code: Code) -> &'static str {
    match code {
        ERROR_ACCESS_DENIED | ERROR_WRITE_PROTECT => {
            " Move the game out of Program Files or start the launcher as administrator; \
             an antivirus can block it too."
        }
        ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION => {
            " Another program holds the file: close the game and try again."
        }
        ERROR_DISK_FULL | ERROR_HANDLE_DISK_FULL => " The disk is full.",
        _ => "",
    }
}

pub fn install(error: &InstallError) -> String {
    match error {
        InstallError::Folder { path, code } => format!(
            "Cannot make the folder {}: {} (error {code}).{}",
            short(path),
            win::error_text(*code),
            advice(*code)
        ),
        InstallError::DiskFull { path, needed, free } => format!(
            "Not enough free disk space for the update in {}: {} MB needed, {} MB free.",
            short(path),
            megabytes(*needed),
            megabytes(*free)
        ),
        InstallError::Write { path, code } => format!(
            "Cannot write {}: {} (error {code}).{}",
            short(path),
            win::error_text(*code),
            advice(*code)
        ),
        InstallError::ReadBack { path } => format!(
            "{} did not read back as it was written. An antivirus may have changed it, or the \
             disk is failing. Nothing was installed.",
            short(path)
        ),
        InstallError::Removed { path, code } => format!(
            "{} was gone right after it was written ({}, error {code}): an antivirus took it.",
            short(path),
            win::error_text(*code)
        ),
        InstallError::Replace { path, code } => format!(
            "Cannot replace {}: {} (error {code}). Nothing was changed.{}",
            short(path),
            win::error_text(*code),
            advice(*code)
        ),
        InstallError::Stopped => "Stopped.".into(),
    }
}

/// Said after each reason that PLAY stays off for.
const PLAY_OFF: &str = " PLAY stays off until this is done.";

pub fn disk_full(folder: &str, needed: u64, free: u64) -> String {
    format!(
        "Not enough free disk space to update the game's files in {}: {} MB needed, {} MB free. \
         Free some space, then start the launcher again.{PLAY_OFF}",
        folder,
        megabytes(needed),
        megabytes(free)
    )
}

/// The patch step (game\resources.db.patch_<n>, the server's list) could
/// not finish. PLAY stays off.
pub fn patches_game_running() -> String {
    format!(
        "The game is running, so Skhid could not update the game's patches \
         (game\\resources.db.patch_*). Close the game, then start the launcher \
         again.{PLAY_OFF}"
    )
}

/// A patch file another program than the game holds (the game is told by
/// resources.db): an antivirus that scans it, most often.
pub fn patches_held(name: &str) -> String {
    format!(
        "Another program holds game\\{name}, so Skhid could not update the game's patches. \
         An antivirus may be scanning it: wait a minute, then start the launcher again.{PLAY_OFF}"
    )
}

/// A patch file the programs Windows names hold: a torrent program that
/// shares the folder, an antivirus that scans it.
pub fn patches_open_in(name: &str, programs: &str) -> String {
    format!(
        "game\\{name} is open in {programs}, so Skhid could not update the game's patches. \
         Close it, or wait for it to finish, then start the launcher again.{PLAY_OFF}"
    )
}

pub fn patches_failed() -> String {
    format!(
        "Skhid could not finish updating the game's patches (game\\resources.db.patch_*); \
         the reason is in the newest game\\logs\\updater_skhid.<date>.log. Start the \
         launcher again, or send that file to the server's operator.{PLAY_OFF}"
    )
}

pub fn patches_unreachable(reason: &str) -> String {
    format!("The list of the game's patches could not be fetched. {reason}{PLAY_OFF}")
}

pub fn patches_not_offered(server: &Url) -> String {
    format!(
        "{} offers no list of the game's patches. Tell the server's operator.{PLAY_OFF}",
        server.host
    )
}

pub fn patches_bad_list(server: &Url, detail: &str) -> String {
    format!(
        "The list of the game's patches from {} cannot be used ({detail}). Tell the server's \
         operator.{PLAY_OFF}",
        server.host
    )
}

pub fn patches_download(name: &str, reason: &str) -> String {
    format!("game\\{name} could not be downloaded. {reason}{PLAY_OFF}")
}

/// None of a patch's `count` addresses gave its file; `first`: what the
/// first one's failure was.
pub fn patches_no_address(name: &str, count: usize, first: &str) -> String {
    format!(
        "game\\{name} could not be downloaded from any of its {count} addresses (each is in \
         updater_skhid.<date>.log). The first: {first}{PLAY_OFF}"
    )
}

pub fn patches_wrong(server: &Url, name: &str) -> String {
    format!(
        "{} sent game\\{name} with another checksum than its list says. Tell the server's \
         operator.{PLAY_OFF}",
        server.host
    )
}

/// The server could not be asked (`reason`, the overlay's words) and the
/// patches were never checked in place, or are not any more.
pub fn patches_offline(reason: &str) -> String {
    format!("The game's patches could not be checked: {reason}{PLAY_OFF}")
}

/// `updater_skhid.exe ready` found the patches not checked in place.
pub fn patches_not_ready() -> String {
    "Skhid has not finished updating the game's files (game\\resources.db.patch_*), so the \
     game is not started. Start Skhid.bat (the launcher): it finishes the update, or says \
     what is in the way. Details: the newest game\\logs\\updater_skhid.<date>.log."
        .into()
}

/// The base step (game\\resources.db made one file, `crate::base`) could
/// not finish. PLAY stays off.
pub fn base_failed() -> String {
    format!(
        "Skhid could not finish preparing the game's resources (game\\resources.db); the reason \
         is in the newest game\\logs\\updater_skhid.<date>.log. Start the launcher again, or send \
         that file to the server's operator.{PLAY_OFF}"
    )
}

pub fn base_game_running() -> String {
    format!(
        "The game is running, so Skhid could not replace the game's resources \
         (game\\resources.db). Close the game, then start the launcher again.{PLAY_OFF}"
    )
}

/// `updater_skhid.base` beside the updater is not the file the Skhid
/// archive brings.
pub fn base_unreadable() -> String {
    format!(
        "updater_skhid.base beside the updater cannot be used. It comes with the Skhid archive: \
         unpack that archive again.{PLAY_OFF}"
    )
}

/// None of the base's addresses gave it: each one's host and why.
pub fn base_download_failed(failures: &str) -> String {
    format!(
        "The game's resources (game\\resources.db) could not be downloaded: {failures}. Start \
         the launcher again: it goes on from where it stopped."
    )
}

/// The server lets in only games of revision `need` and up, and the game
/// exe the update installed says `have`: the server's update is not offered
/// yet (it is being put in place). The launcher stays open and looks again.
pub fn behind(have: u8, need: u8) -> String {
    format!(
        "The server lets in game revision {need} and up; this game is revision {have}, and \
         the update to it is not offered yet (the server is being updated). Click OK: the \
         launcher keeps looking and starts anew with the update.{PLAY_OFF}"
    )
}

/// The site was not asked or not reached (`reason`), and the newest release
/// the DHT named, signed by the release, is `need`; the game exe says
/// `have`, and the update to it could not be had from peers.
pub fn behind_signed(have: u8, need: u8, reason: &str) -> String {
    format!(
        "Game revision {need} is out; this game is revision {have}, and the update to it \
         could not be downloaded: no peer gave it, and {reason} Click OK: the launcher keeps \
         looking and starts anew with the update.{PLAY_OFF}"
    )
}

/// The site had not answered when the DHT named revision `revision`, signed
/// by the release: the update was checked without it.
pub fn signed_first(server: &Url, revision: u64) -> String {
    format!(
        "{} was not waited for: the DHT named revision {revision}, signed by the release, first.",
        server.host
    )
}

/// `check` by hand replaced this updater, and the new one could not be run
/// to finish the update.
pub fn replaced_not_run(reason: &str) -> String {
    format!(
        "updater_skhid.exe was updated, but the new one could not be started to finish the \
         update ({reason}). Start it again."
    )
}
