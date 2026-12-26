//! The base step: before the patch step, `game\resources.db` is made the
//! base the folder's ZIP names (`updater_skhid.base`, `updater_logic::base`;
//! `client/updater/README.md`, "The base"). Without that file there is no
//! such step: the game's own db with its patches, as before.
//!
//! - The db is the base already (by the record of its hash, else hashed):
//!   nothing to do. Every start after the first.
//! - The folder has the game's own db: the patches the base is made of
//!   are completed as the patch step completes a list (a missing or
//!   damaged one is downloaded, none is deleted), and the base is made of
//!   them here (`updater_logic::compact`). Nothing large is downloaded by
//!   a player who has the release before.
//! - Else (a new folder, a db that is neither, files that do not make this
//!   base): the base is downloaded from its addresses, as the game's
//!   archive is (`game::fetch_whole`: mirrors, a part gone on from).
//!
//! - Too little room on the game's drive for the way it takes
//!   (`base::room`): the player is asked ([`Run::way_with_room`]). Free
//!   the space and try again (looked at again), or, when deleting the old
//!   resources makes room for the download, continue: `resources.db` and
//!   every patch are deleted, and the base is downloaded. Nothing is
//!   deleted without that choice. The game then has no resources until the
//!   download is done; a download broken off goes on at the next start
//!   (the db is missing: the base is downloaded, from the part's bytes).
//!
//! Either way the bytes go to `game\.skhid-base.<sha256>.part`, are
//! flushed, read back and hashed, and only a file with the base's SHA-256
//! is renamed over `resources.db` (one rename: the db is the old file or
//! the new one, never half of either). Until then the old db and every
//! patch are untouched, so a run that is stopped, fails or loses power
//! starts again from the same files. The patches the base replaced are
//! deleted by the patch step that follows, as any patch file the server's
//! list has not: lowest number first, so what is left of them over the
//! base at any moment still shows the base's files.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use updater_logic::base::{self, Base, Checked, Db, Disk, Lacks, Room, Way, way};
use updater_logic::compact::{self, Error, Read, Write};
use updater_logic::file_error::Stop;
use updater_logic::patches::FILE_PREFIX;
use updater_logic::pipe::{ToLauncher, state, step};
use updater_logic::route::SiteRoute;
use updater_logic::sha256::to_hex;
use windows_sys::Win32::Foundation::{
    ERROR_CANCELLED, ERROR_HANDLE_EOF, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION,
};

use crate::{RoomAnswer, Session};
use crate::game::{self, Wanted};
use crate::install::Layout;
use crate::log::log;
use crate::patches::{self, Look};
use crate::text;
use crate::win::{self, Code, File};

/// The game's db, in the game folder: the game holds it while it runs.
const DB_NAME: &str = "resources.db";
/// What the log calls the base's download (`download::line`).
const LABEL: &str = "skhid-base";
/// How often the db is tried while another program holds it a moment (an
/// antivirus), and the pause between.
const BUSY_TRIES: u32 = 6;
const BUSY_PAUSE_MS: u32 = 200;

/// How the step ended.
pub enum Outcome {
    /// `resources.db` is the base: the patch step may follow.
    InPlace,
    /// The launcher asked to stop.
    Stopped,
    /// PLAY stays off, with these words.
    Blocked(String),
    /// The player was asked and declined: PLAY stays off, the words said.
    Declined(String),
    /// Windows Security does not let a file be written or replaced
    /// (`updater_logic::file_error`).
    Stop(Stop, String),
}

enum Fail {
    Stopped,
    /// What the player is told, what the log says.
    Blocked(String, String),
    /// What the player was asked, what the log says.
    Declined(String, String),
    Stop(Stop, String),
}

fn place(layout: &Layout, name: &str) -> String {
    format!("{}\\{name}", layout.game_dir)
}

fn beside(layout: &Layout, name: &str) -> String {
    format!("{}\\{name}", layout.exe_dir)
}

fn hex(sha256: &[u8; 32]) -> String {
    String::from_utf8_lossy(&to_hex(sha256)).into()
}

/// The base the folder's ZIP names, or none (`updater_skhid.base` is not
/// there). `Err`: the file is there and is not one (the player's words).
pub fn named(layout: &Layout) -> Result<Option<Base>, String> {
    let path = beside(layout, base::FILE);
    match win::read_file(&path, base::MAX_FILE + 1) {
        Ok(bytes) => match base::parse(&bytes) {
            Ok(base) => Ok(Some(base)),
            Err(error) => {
                log!("base: {path} cannot be used ({error:?})");
                Err(text::base_unreadable())
            }
        },
        Err(code) if win::is_missing(code) => Ok(None),
        Err(code) => {
            log!("base: {path} cannot be read ({})", win::error_text(code));
            Err(text::base_unreadable())
        }
    }
}

fn read_checked(layout: &Layout) -> Option<Checked> {
    win::read_file(&beside(layout, base::CHECKED_FILE), 4096)
        .ok()
        .and_then(|bytes| Checked::parse(&bytes))
}

/// Keeps the record of the db's hash. Best effort: without it the next
/// start hashes the db.
fn save_checked(layout: &Layout, sha256: [u8; 32], identity: updater_logic::checked::Identity) {
    let checked = Checked {
        sha256,
        identity,
        hashed: win::now(),
    };
    if let Err(code) = patches::save(&beside(layout, base::CHECKED_FILE), &checked.write()) {
        log!(
            "base: {} cannot be written ({}): the next start hashes the db",
            base::CHECKED_FILE,
            win::error_text(code)
        );
    }
}

/// The db's path and record, when it is due ([`updater_logic::checked::due`]).
pub fn due(layout: &Layout, now: u64) -> Option<(String, Checked)> {
    let checked = read_checked(layout).filter(|checked| updater_logic::checked::due(checked.hashed, now))?;
    Some((place(layout, DB_NAME), checked))
}

/// The db was read again (`crate::recheck`): still `sha256`, its record is
/// kept anew; else (`None`) dropped, so that the next update hashes it.
pub fn reread(layout: &Layout, sha256: [u8; 32], identity: Option<updater_logic::checked::Identity>) {
    match identity {
        Some(identity) => save_checked(layout, sha256, identity),
        None => {
            let _ = win::delete(&beside(layout, base::CHECKED_FILE));
        }
    }
}

/// What `resources.db` is: the base by the record of its hash
/// ([`Look::Quick`]), else hashed when it has the base's size (the record
/// is kept with `keep`). `Err(None)`: told to stop.
fn look_at(
    mut session: Option<&mut Session>,
    layout: &Layout,
    base: &Base,
    look: Look,
    keep: bool,
) -> Result<Db, Option<String>> {
    let db = place(layout, DB_NAME);
    let unreadable = |code: Code| {
        log!("base: {db} cannot be read ({})", win::error_text(code));
        Some(text::base_failed())
    };
    let identity = match win::identity(&db) {
        Ok(identity) => identity,
        Err(code) if win::is_missing(code) => return Ok(Db::Missing),
        Err(code) => return Err(unreadable(code)),
    };
    if identity.size != base.file.size {
        return Ok(Db::Other(identity.size));
    }
    if look == Look::Quick
        && read_checked(layout).is_some_and(|checked| checked.still(&base.file.sha256, &identity))
    {
        log!("base: resources.db is the base, as it was when last hashed: not read again");
        return Ok(Db::Base);
    }
    let started = win::ticks();
    let total = identity.size;
    log!("base: reading resources.db whole, {total} bytes");
    if let Some(session) = session.as_deref_mut() {
        session.begin_progress();
        session.state(state::CHECKING_FILES);
    }
    let hashed = win::hash_file_identity(&db, &mut |read| match session.as_deref_mut() {
        Some(session) => session.progress(read, total),
        None => true,
    });
    match hashed {
        Ok((size, sha256, identity)) if sha256 == base.file.sha256 => {
            log!(
                "base: resources.db is the base ({size} bytes hashed in {} ms)",
                win::ticks().saturating_sub(started)
            );
            if let (Some(identity), true) = (identity, keep) {
                save_checked(layout, sha256, identity);
            }
            Ok(Db::Base)
        }
        Ok((size, sha256, _)) => {
            log!("base: resources.db has the base's size and another SHA-256 ({})", hex(&sha256));
            Ok(Db::Other(size))
        }
        Err(ERROR_CANCELLED) => Err(None),
        Err(code) => Err(unreadable(code)),
    }
}

/// `updater_skhid.exe ready`, PLAY and a replay, before the patches are
/// looked at: with a base named, `resources.db` is it. Reads only.
pub fn ready(layout: &Layout) -> Result<(), String> {
    let Some(base) = named(layout)? else {
        return Ok(());
    };
    match look_at(None, layout, &base, Look::Quick, false) {
        Ok(Db::Base) => Ok(()),
        Ok(db) => {
            log!("ready: NOT READY: base: resources.db is not the base ({db:?}): the game is not started");
            Err(text::patches_not_ready())
        }
        Err(why) => Err(why.unwrap_or_else(text::patches_not_ready)),
    }
}

/// One of the folder's archives, read where the compaction asks.
struct Source(File);

impl Read<Code> for Source {
    fn size(&mut self) -> Result<u64, Code> {
        self.0.size()
    }

    fn read_at(&mut self, at: u64, into: &mut [u8]) -> Result<(), Code> {
        self.0.seek(at)?;
        let mut filled = 0;
        while filled < into.len() {
            match self.0.read(&mut into[filled..])? {
                0 => return Err(ERROR_HANDLE_EOF),
                read => filled += read,
            }
        }
        Ok(())
    }
}

struct Out<'a>(&'a File);

impl Write<Code> for Out<'_> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), Code> {
        self.0.write(bytes)
    }
}

/// The step's work in the folder.
struct Run<'a> {
    session: &'a mut Session,
    layout: &'a Layout,
    site: &'a SiteRoute,
    base: &'a Base,
    look: Look,
    /// `game\.skhid-base.<sha256>.part`.
    part: String,
}

impl Run<'_> {
    /// Whether the part is the base whole: its size, then its SHA-256
    /// (read back, the launcher shown "checking").
    fn whole(&mut self) -> Result<bool, Fail> {
        match game::check_whole(&self.part, self.base.file.size, &self.base.file.sha256, self.session) {
            Ok(file) => Ok(file.is_some()),
            Err(None) => Err(Fail::Stopped),
            Err(Some(message)) => Err(Fail::Blocked(message, format!("{} cannot be checked", self.part))),
        }
    }

    /// What the folder lacks of the patches the base is made of: those not
    /// in it with their size, to download, or one no longer offered.
    fn lacks(&self) -> Lacks {
        base::lacks(self.base, |patch| win::file_size(&place(self.layout, &patch.file_name())).ok())
    }

    /// The old resources in the folder: `resources.db` and every patch, by
    /// their names, with their sizes.
    fn old(&self) -> Vec<(String, u64)> {
        core::iter::once(String::from(DB_NAME))
            .chain(win::list(&self.layout.game_dir, &format!("{FILE_PREFIX}*")))
            .filter_map(|name| {
                let size = win::file_size(&place(self.layout, &name)).ok()?;
                Some((name, size))
            })
            .collect()
    }

    /// The way the base takes, once the game's drive has room for it. With
    /// too little the player is asked: free space and try again (looked at
    /// again), or continue: the old resources deleted, the base downloaded.
    fn way_with_room(&mut self, db: Db) -> Result<Way, Fail> {
        loop {
            let lacks = self.lacks();
            if let Lacks::Retired(number) = lacks {
                log!("base: patch_{number} is not here and no longer offered: the base is downloaded");
            }
            let way = way(db, self.base, lacks);
            let missing = lacks.bytes();
            let Some(free) = win::free_space(&self.layout.game_dir) else {
                log!("base: the free space of {} is not known: not checked", self.layout.game_dir);
                return Ok(way);
            };
            let old = self.old();
            let disk = Disk {
                free,
                part: win::file_size(&self.part).unwrap_or(0),
                missing,
                old: old.iter().map(|(_, size)| size).sum(),
            };
            let (more, download) = match base::room(way, self.base, disk) {
                Room::Fits => return Ok(way),
                Room::Short { more, download } => (more, download),
            };
            log!(
                "base: too little room to {} it: {disk:?}, {more} bytes more needed; {}",
                if way == Way::Compact { "make" } else { "download" },
                match download {
                    Some(size) => format!("deleting the old resources makes room for its download ({size} bytes)"),
                    None => "deleting the old resources would not make room either".into(),
                }
            );
            let language = win::game_language(&self.layout.user_dir);
            let words = base::short_words(language, &self.layout.game_dir, more, download.map(|size| (disk.old, size)));
            self.session.state(state::ERROR);
            let answer = crate::room_box(self.session, &words, download.is_some());
            if !self.session.pump() {
                return Err(Fail::Stopped);
            }
            match answer {
                RoomAnswer::TryAgain => {
                    log!("base: the player tries again");
                    self.session.state(state::CHECKING);
                }
                RoomAnswer::Download => {
                    log!("base: the player chooses the download: the old resources are deleted");
                    self.session.state(state::CHECKING);
                    self.delete(&old)?;
                    return Ok(Way::Download);
                }
                RoomAnswer::Cancel => {
                    let why = format!("{more} bytes more needed on the drive, nothing deleted");
                    return Err(if self.session.quiet { Fail::Blocked(words, why) } else { Fail::Declined(words, why) });
                }
            }
        }
    }

    /// Deletes the old resources, the db first (the game holds it while it
    /// runs; nothing is deleted then), the patches lowest first.
    fn delete(&mut self, old: &[(String, u64)]) -> Result<(), Fail> {
        let db = place(self.layout, DB_NAME);
        match File::alone(&db) {
            Ok(file) => drop(file),
            Err(code) if win::is_missing(code) => {}
            Err(code) => return Err(self.refused(&db, code)),
        }
        let mut names: Vec<&(String, u64)> = old.iter().collect();
        names.sort_by_key(|(name, _)| (name != DB_NAME, updater_logic::patches::file_number(name)));
        for (name, size) in names {
            let path = place(self.layout, name);
            match win::delete(&path) {
                Ok(()) => log!("base: deleted {name} ({size} bytes)"),
                Err(code) if win::is_missing(code) => {}
                Err(code) => return Err(self.refused(&path, code)),
            }
        }
        Ok(())
    }

    fn refused(&self, path: &str, code: Code) -> Fail {
        let why = format!("{path} cannot be deleted ({}, error {code})", win::error_text(code));
        if Stop::of(code) == Some(Stop::Virus) {
            Fail::Stop(Stop::Virus, DB_NAME.into())
        } else if code == ERROR_SHARING_VIOLATION || code == ERROR_LOCK_VIOLATION {
            Fail::Blocked(text::base_game_running(), why)
        } else {
            Fail::Blocked(text::base_failed(), why)
        }
    }

    /// The disk has `needed` bytes for the part (what it holds now counts:
    /// it is written over or gone on from).
    fn room(&self, needed: u64) -> Result<(), Fail> {
        let held = win::file_size(&self.part).unwrap_or(0);
        let needed = needed.saturating_sub(held).saturating_add(base::MARGIN);
        match win::free_space(&self.layout.game_dir) {
            Some(free) if free < needed => Err(Fail::Blocked(
                text::disk_full(&self.layout.game_dir, needed, free),
                format!("{needed} bytes needed for the base, {free} free"),
            )),
            _ => Ok(()),
        }
    }

    /// Makes the part of the folder's own db and patches. `Ok(false)`:
    /// they do not make this base (logged): it is downloaded.
    fn compact(&mut self) -> Result<bool, Fail> {
        let base = self.base;
        let names: Vec<String> = core::iter::once(String::from(DB_NAME))
            .chain(base.patches.patches.iter().map(|patch| patch.file_name()))
            .collect();
        let mut sources = Vec::new();
        for name in &names {
            match File::shared(&place(self.layout, name)) {
                Ok(file) => sources.push(Source(file)),
                Err(code) => {
                    log!("base: {name} cannot be opened ({}): the base is downloaded", win::error_text(code));
                    return Ok(false);
                }
            }
        }
        let explain = |error: &Error<Code>| match error {
            Error::Read(index, code) => format!("{} cannot be read ({})", names[*index], win::error_text(*code)),
            Error::Source(index, why) => format!("{}: {why}", names[*index]),
            Error::Whole(why) => why.clone(),
            Error::Write(code) => format!("the part cannot be written ({})", win::error_text(*code)),
            Error::Stopped => "stopped".into(),
        };
        let started = win::ticks();
        let mut listings = Vec::new();
        for (index, source) in sources.iter_mut().enumerate() {
            match compact::list(index, source) {
                Ok(listing) => listings.push(listing),
                Err(error) => {
                    log!("base: {}: the base is downloaded", explain(&error));
                    return Ok(false);
                }
            }
        }
        let plan = match compact::plan(listings, &base.leave_out) {
            Ok(plan) => plan,
            Err(why) => {
                log!("base: the folder's archives are not one archive ({why}): the base is downloaded");
                return Ok(false);
            }
        };
        if plan.size != base.file.size {
            log!(
                "base: the folder's archives make an archive of {} bytes, the base is {}: it is downloaded",
                plan.size,
                base.file.size
            );
            return Ok(false);
        }
        self.room(plan.size)?;
        log!(
            "base: made here of resources.db and {} patch(es): {} files, {} of them stored, {} bytes",
            names.len() - 1,
            plan.files,
            plan.stored,
            plan.size
        );
        let out = File::create(&self.part).map_err(|code| {
            Fail::Blocked(
                text::base_failed(),
                format!("{} cannot be made ({})", self.part, win::error_text(code)),
            )
        })?;
        self.session.state(state::INSTALLING);
        self.session.send(ToLauncher::InstallInfo {
            step: step::EXTRACT,
            text: DB_NAME,
        });
        self.session.named_file = true;
        self.session.begin_progress();
        let session = &mut *self.session;
        let mut readers: Vec<&mut dyn Read<Code>> =
            sources.iter_mut().map(|source| source as &mut dyn Read<Code>).collect();
        let written = plan
            .write(&mut readers, &mut Out(&out), |done| session.progress(done, plan.size))
            .and_then(|()| out.flush().map_err(Error::Write));
        drop(out);
        match written {
            Ok(()) => {
                log!("base: written in {} ms", win::ticks().saturating_sub(started));
                Ok(true)
            }
            Err(error) => {
                let _ = win::delete(&self.part);
                match error {
                    Error::Stopped => Err(Fail::Stopped),
                    Error::Write(code) => Err(Fail::Blocked(
                        text::base_failed(),
                        format!("{} (error {code})", explain(&Error::Write(code))),
                    )),
                    other => {
                        log!("base: {}: the base is downloaded", explain(&other));
                        Ok(false)
                    }
                }
            }
        }
    }

    /// Downloads the part from the base's addresses, going on from what it
    /// holds; it is whole and checked when this returns.
    fn download(&mut self) -> Result<(), Fail> {
        let file = &self.base.file;
        self.room(file.size)?;
        let wanted = Wanted {
            label: LABEL,
            name: DB_NAME,
            size: file.size,
            sha256: file.sha256,
            failed: text::base_download_failed,
        };
        match game::fetch_whole(self.session, self.site, &file.addresses, &self.part, &wanted) {
            Ok(_) => Ok(()),
            Err(None) => Err(Fail::Stopped),
            Err(Some(message)) => Err(Fail::Blocked(message, "no address gave the base".into())),
        }
    }

    /// The checked part renamed over `resources.db`, which no game may
    /// hold: opened by this program alone first, as before a patch file
    /// changes.
    fn swap(&mut self) -> Result<(), Fail> {
        let db = place(self.layout, DB_NAME);
        let mut last = 0;
        let mut renamed = false;
        for attempt in 1..=BUSY_TRIES {
            let free = match File::alone(&db) {
                Ok(_) => Ok(()),
                Err(code) if win::is_missing(code) => Ok(()),
                Err(code) => Err(code),
            };
            match free.and_then(|()| win::rename(&self.part, &db, true)) {
                Ok(()) => {
                    renamed = true;
                    break;
                }
                Err(code) => {
                    last = code;
                    if attempt < BUSY_TRIES {
                        win::sleep(BUSY_PAUSE_MS);
                    }
                }
            }
        }
        if !renamed {
            let why = format!(
                "{} cannot be renamed over {db} ({}, error {last})",
                self.part,
                win::error_text(last)
            );
            return Err(if Stop::of(last) == Some(Stop::Virus) {
                Fail::Stop(Stop::Virus, DB_NAME.into())
            } else if last == ERROR_SHARING_VIOLATION || last == ERROR_LOCK_VIOLATION {
                Fail::Blocked(text::base_game_running(), why)
            } else {
                Fail::Blocked(text::base_failed(), why)
            });
        }
        log!(
            "base: resources.db is the base of revision {} now ({} bytes, SHA-256 {})",
            self.base.revision,
            self.base.file.size,
            hex(&self.base.file.sha256)
        );
        // The file hashed in its part is the one in place: its record.
        match win::identity(&db) {
            Ok(identity) if identity.size == self.base.file.size => {
                save_checked(self.layout, self.base.file.sha256, identity);
            }
            _ => log!("base: the db's record is not kept: the next start hashes it"),
        }
        Ok(())
    }

    fn step(&mut self) -> Result<(), Fail> {
        let base = self.base;
        // A part of another base is no one's.
        let own = base.part_name();
        for name in win::list(&self.layout.game_dir, base::PART_PATTERN) {
            if !name.eq_ignore_ascii_case(&own) {
                let _ = win::delete(&place(self.layout, &name));
                log!("base: deleted {name}: the part of another base");
            }
        }
        let db = match look_at(Some(&mut *self.session), self.layout, base, self.look, true) {
            Ok(db) => db,
            Err(None) => return Err(Fail::Stopped),
            Err(Some(message)) => return Err(Fail::Blocked(message, "resources.db cannot be read".into())),
        };
        if db == Db::Base {
            let _ = win::delete(&self.part);
            return Ok(());
        }
        // A part an earlier run finished and could not put in place.
        let mut made = self.whole()?;
        if !made && self.way_with_room(db)? == Way::Compact {
            log!(
                "base: resources.db is the game's own ({} bytes): the base is made of it and its patches here",
                base.db_size
            );
            match patches::complete(self.session, self.layout, self.site, base, self.look) {
                patches::Outcome::Ready => {
                    made = self.compact()? && self.whole()?;
                    if !made {
                        let _ = win::delete(&self.part);
                    }
                }
                patches::Outcome::Stopped => return Err(Fail::Stopped),
                patches::Outcome::Stop(stop, name) => return Err(Fail::Stop(stop, name)),
                patches::Outcome::Blocked(message) => {
                    log!("base: the patches it is made of are not all here ({message}): the base is downloaded");
                }
            }
        }
        if !made {
            self.download()?;
        }
        self.swap()
    }
}

/// The base step. `look`: [`Look::Full`] hashes the db whatever its record
/// says (`updater_skhid.exe check`).
pub fn run(session: &mut Session, layout: &Layout, site: &SiteRoute, base: &Base, look: Look) -> Outcome {
    let mut run = Run {
        session,
        layout,
        site,
        base,
        look,
        part: place(layout, &base.part_name()),
    };
    match run.step() {
        Ok(()) => Outcome::InPlace,
        Err(Fail::Stopped) => {
            log!("base: stopped; the rest next time");
            Outcome::Stopped
        }
        Err(Fail::Blocked(message, why)) => {
            log!("base: BLOCKED: {why}. The player is told: {message}");
            Outcome::Blocked(message)
        }
        Err(Fail::Declined(message, why)) => {
            log!("base: the player declined: {why}");
            Outcome::Declined(message)
        }
        Err(Fail::Stop(stop, name)) => {
            log!("base: BLOCKED: Windows Security holds {name}");
            Outcome::Stop(stop, name)
        }
    }
}
