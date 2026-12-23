//! The bots' data of offline mode (`updater_logic::bot_data`), for a player
//! who pressed OFFLINE ([`pressed`], [`Wish`]): while the
//! launcher stays open after the update, `game\offline\mapdata\` is brought
//! in line with the server's list, in pieces of the gate's pauses
//! (`gate::watch`), so that the server is still watched meanwhile. Each file
//! goes to `<file>.skhid-new` and on from there (`Range`), into its place
//! once its SHA-256 is the list's; the ledger `bot-data.txt` names it from
//! then on, and no longer from just before it is replaced or deleted
//! (`updater_logic::bot_data`). The launcher's bar shows the download
//! (state 9: launcher patch 20 keeps PLAY on); PLAY closes the launcher,
//! which stops it, and the next start goes on. Nothing of it keeps PLAY
//! off: a failure is logged and the step ends for this run. For everyone
//! else only the list is asked, for the size the OFFLINE button says.
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use updater_logic::bot_data::{
    self as logic, BotPath, Button, Entry, Heard, List, Look, Record, Wish, WishEvent,
};
use updater_logic::disk;
use updater_logic::pipe::{FileOf, ToLauncher, state};
use updater_logic::route::SiteRoute;
use updater_logic::url::Url;

use crate::http::{self, HttpError};
use crate::install::Layout;
use crate::log::log;
use crate::win::{self, Code, File};
use crate::Session;

const RECORD_FILE: &str = "updater_skhid.botdata";
/// The tries of a file before the step ends for this run.
const FILE_TRIES: u32 = 4;
/// The pause after a failed try of a file, and after one of the list or while
/// the server is busy (503: its downloads are taken).
const RETRY_MS: u64 = 3000;
const BUSY_MS: u64 = 15_000;

enum Step {
    /// `GET /bot-data`.
    Ask,
    /// Each listed file looked at (hashed when it changed); `fetch`: the
    /// ones to download, by their index in the list.
    Look { list: List, at: usize, fetch: Vec<usize> },
    /// The downloads, in turn: the launcher's bar over all of them.
    Fetch { list: List, fetch: Vec<usize>, at: usize, tries: u32, done: u64, total: u64 },
    /// Nothing more this run.
    Done,
}

pub struct BotData {
    step: Step,
    wish: Wish,
    /// No request before this tick (a failed try, a busy server).
    idle_until: u64,
    record: Record,
    record_path: String,
    /// The files in place, as `bot-data.txt` says them.
    ledger: List,
    folder: String,
    game_dir: String,
    wish_path: String,
}

/// What a piece of work came to.
enum Next {
    Go(Step),
    /// The same step, after a pause.
    Later(Step, u64),
    /// Told to stop, or the piece's time is up: the same step, next time.
    Paused(Step),
}

fn folder(layout: &Layout) -> String {
    format!("{}\\offline\\mapdata", layout.game_dir)
}

fn wish_path(exe_dir: &str) -> String {
    format!("{exe_dir}\\{}", logic::WISH_FILE)
}

fn wish(layout: &Layout) -> Wish {
    Wish::parse(&win::read_file(&wish_path(&layout.exe_dir), 64).unwrap_or_default())
}

fn save_wish(path: &str, wish: Wish) {
    match win::write_file(path, format!("{}\r\n", wish.word()).as_bytes()) {
        Ok(()) => log!("bot data: {} saved", wish.word()),
        Err(code) => log!("bot data: {} not saved: {}", wish.word(), win::error_text(code)),
    }
}

/// The files in place. Written by this updater alone: none yet, or its lines.
fn read_ledger(folder: &str) -> List {
    match win::read_file(&format!("{folder}\\{}", logic::LIST_FILE), logic::MAX_LIST) {
        Ok(bytes) => logic::parse_list(&bytes).expect("bot-data.txt as this updater writes it"),
        Err(code) if win::is_missing(code) => List::default(),
        Err(code) => panic!("bot-data.txt cannot be read: {}", win::error_text(code)),
    }
}

/// What the OFFLINE button is as the updater starts.
pub fn first_button(layout: &Layout) -> Button {
    logic::button(wish(layout), read_ledger(&folder(layout)).playable(), Heard::Nothing)
}

/// OFFLINE pressed: noted. `Err`: the files in place, when they are not
/// enough to play.
pub fn pressed(layout: &Layout) -> Result<(), List> {
    let ledger = read_ledger(&folder(layout));
    let playable = ledger.playable();
    let before = wish(layout);
    let now = before.on(WishEvent::Pressed { playable });
    if now != before {
        save_wish(&wish_path(&layout.exe_dir), now);
    }
    if playable { Ok(()) } else { Err(ledger) }
}

impl BotData {
    pub fn new(layout: &Layout) -> Self {
        let record_path = format!("{}\\{RECORD_FILE}", layout.exe_dir);
        let record = win::read_file(&record_path, 4 << 20).map(|bytes| logic::parse_record(&bytes)).unwrap_or_default();
        let folder = folder(layout);
        let ledger = read_ledger(&folder);
        let wish = wish(layout);
        // Files nobody asked for stay as they are.
        let step = if wish == Wish::Unasked && ledger.playable() { Step::Done } else { Step::Ask };
        let wish_path = wish_path(&layout.exe_dir);
        Self { step, wish, wish_path, idle_until: 0, record, record_path, ledger, folder, game_dir: layout.game_dir.clone() }
    }

    /// The button, by what was heard.
    fn hear(&self, session: &mut Session, heard: Heard) {
        session.offline_button(logic::button(self.wish, self.ledger.playable(), heard));
    }

    /// The server went away (`gate::watch`).
    pub fn silent(&self, session: &mut Session) {
        self.hear(session, Heard::Silent);
    }

    /// No more this run.
    fn failed(&self, session: &mut Session) -> Next {
        self.hear(session, Heard::Silent);
        Next::Go(Step::Done)
    }

    /// Every listed file is in place.
    fn whole(&mut self, session: &mut Session) -> Next {
        log!("bot data: every listed file is in place");
        let now = self.wish.on(WishEvent::Whole);
        if now != self.wish {
            self.wish = now;
            save_wish(&self.wish_path, now);
        }
        self.hear(session, Heard::Nothing);
        Next::Go(Step::Done)
    }

    /// Works for `milliseconds` (or pauses, when there is nothing to do),
    /// looking at the pipe meanwhile, as `Session::pause`. `false` when told
    /// to stop.
    pub fn work(&mut self, session: &mut Session, server: &Url, site: &SiteRoute, milliseconds: u32) -> bool {
        let until = win::ticks() + u64::from(milliseconds);
        // What is left of the piece: at most `milliseconds`.
        let left = |to: u64, now: u64| (to - now) as u32;
        loop {
            let now = win::ticks();
            if now >= until {
                return session.pump();
            }
            if matches!(self.step, Step::Done) {
                return session.pause(left(until, now));
            }
            if now < self.idle_until {
                if !session.pause(left(self.idle_until.min(until), now)) {
                    return false;
                }
                continue;
            }
            let step = core::mem::replace(&mut self.step, Step::Done);
            match self.piece(step, session, server, site, until) {
                Next::Go(step) => self.step = step,
                Next::Later(step, pause) => {
                    self.step = step;
                    self.idle_until = win::ticks() + pause;
                }
                Next::Paused(step) => {
                    self.step = step;
                    return session.pump();
                }
            }
        }
    }

    fn piece(&mut self, step: Step, session: &mut Session, server: &Url, site: &SiteRoute, until: u64) -> Next {
        match step {
            Step::Done => Next::Go(Step::Done),
            Step::Ask => self.ask(session, server, site),
            Step::Look { list, at, mut fetch } => {
                let Some(entry) = list.entries.get(at) else {
                    if fetch.is_empty() {
                        return self.whole(session);
                    }
                    let total: u64 = fetch.iter().map(|&index| list.entries[index].size).sum();
                    log!("bot data: {} of {} files to download, {} MB", fetch.len(), list.entries.len(), total >> 20);
                    // The first download never takes the space PLAY needs.
                    if self.wish == Wish::Wanted
                        && win::free_space(&self.game_dir).is_some_and(|free| free < total + disk::NEEDED)
                    {
                        log!("bot data: too little free space: not downloaded");
                        return self.failed(session);
                    }
                    session.state(state::DOWNLOADING);
                    session.begin_progress();
                    return Next::Go(Step::Fetch { list, fetch, at: 0, tries: 0, done: 0, total });
                };
                let place = self.place(&entry.path);
                let found = win::identity(&place).ok();
                let in_place = match logic::look(entry, found, &self.record) {
                    Look::Keep => true,
                    Look::Fetch => false,
                    Look::Hash => match win::hash_file_identity(&place, &mut |_| session.pump()) {
                        Ok((size, sha256, Some(identity))) if logic::is_listed(entry, size, &sha256) => {
                            self.record.set(&entry.path, sha256, identity);
                            self.save_record();
                            true
                        }
                        Ok((_, _, Some(_))) => {
                            log!("bot data: {} is not the listed file: downloaded again", entry.path.as_str());
                            false
                        }
                        Ok((_, _, None)) => {
                            log!("bot data: {} changed while it was read: downloaded again", entry.path.as_str());
                            false
                        }
                        Err(_) if session.stopped() => return Next::Paused(Step::Look { list, at, fetch }),
                        Err(code) => {
                            log!("bot data: {} cannot be read ({}): downloaded again", entry.path.as_str(), win::error_text(code));
                            false
                        }
                    },
                };
                // The ledger names it only as the listed file, checked.
                let ledger = if in_place {
                    self.enter(entry)
                } else {
                    fetch.push(at);
                    self.leave(&entry.path)
                };
                if let Err(code) = ledger {
                    log!("bot data: {} cannot be written: {}: no more this run", logic::LIST_FILE, win::error_text(code));
                    return self.failed(session);
                }
                Next::Go(Step::Look { list, at: at + 1, fetch })
            }
            Step::Fetch { list, fetch, at, tries, done, total } => {
                let Some(&index) = fetch.get(at) else {
                    end_bar(session);
                    return self.whole(session);
                };
                let entry = &list.entries[index];
                session.send(ToLauncher::FileOf(FileOf::at(at, fetch.len())));
                match self.fetch(entry, session, server, site, until, Amount { done, total, listed: list.total() }) {
                    Fetched::Whole => {
                        Next::Go(Step::Fetch { at: at + 1, tries: 0, done: done + entry.size, list, fetch, total })
                    }
                    Fetched::Paused => Next::Paused(Step::Fetch { list, fetch, at, tries, done, total }),
                    Fetched::Busy => Next::Later(Step::Fetch { list, fetch, at, tries, done, total }, BUSY_MS),
                    Fetched::Failed(why) if tries + 1 < FILE_TRIES => {
                        log!("bot data: {}: {why} (try {} of {FILE_TRIES})", entry.path.as_str(), tries + 1);
                        Next::Later(Step::Fetch { list, fetch, at, tries: tries + 1, done, total }, RETRY_MS)
                    }
                    Fetched::Failed(why) | Fetched::Disk(why) => {
                        log!("bot data: {}: {why}: no more this run (PLAY is not held up)", entry.path.as_str());
                        end_bar(session);
                        self.failed(session)
                    }
                }
            }
        }
    }

    fn ask(&mut self, session: &mut Session, server: &Url, site: &SiteRoute) -> Next {
        let answer = http::get_briefly(site, server, "/bot-data", logic::MAX_LIST, &mut |_, _| session.pump());
        let bytes = match answer {
            Ok(bytes) => bytes,
            Err(HttpError::Status(404)) => {
                log!("bot data: the server offers none");
                self.hear(session, Heard::NotOffered);
                return Next::Go(Step::Done);
            }
            Err(HttpError::Stopped) => return Next::Paused(Step::Ask),
            Err(HttpError::Status(503)) => return Next::Later(Step::Ask, BUSY_MS),
            Err(error) => {
                log!("bot data: the list: {error:?}: asked again");
                self.hear(session, Heard::Silent);
                return Next::Later(Step::Ask, BUSY_MS);
            }
        };
        let list = match logic::parse_list(&bytes) {
            Ok(list) => list,
            Err(error) => {
                log!("bot data: not a list ({error:?}): nothing done");
                return self.failed(session);
            }
        };
        log!("bot data: {} files, {} MB listed", list.entries.len(), list.total() >> 20);
        if self.wish == Wish::Unasked {
            log!("bot data: OFFLINE was never pressed: nothing downloaded");
            self.hear(session, Heard::Listed { bytes: list.total() });
            return Next::Go(Step::Done);
        }
        for path in logic::stale(&list, &self.ledger) {
            if let Err(code) = self.leave(&path) {
                log!("bot data: {} cannot be written: {}: no more this run", logic::LIST_FILE, win::error_text(code));
                return self.failed(session);
            }
            let place = self.place(&path);
            for file in [format!("{place}{}", logic::PARTIAL), place] {
                match win::delete(&file) {
                    Ok(()) => log!("bot data: {file} is no longer listed: deleted"),
                    Err(code) if win::is_missing(code) => {}
                    Err(code) => log!("bot data: {file} cannot be deleted: {}", win::error_text(code)),
                }
            }
            self.record.remove(&path);
        }
        self.save_record();
        Next::Go(Step::Look { list, at: 0, fetch: Vec::new() })
    }

    #[allow(clippy::too_many_arguments)]
    fn fetch(
        &mut self,
        entry: &Entry,
        session: &mut Session,
        server: &Url,
        site: &SiteRoute,
        until: u64,
        Amount { done, total, listed }: Amount,
    ) -> Fetched {
        let place = self.place(&entry.path);
        let partial = format!("{place}{}", logic::PARTIAL);
        if let Some((folder, _)) = place.rsplit_once('\\')
            && let Err(code) = win::create_folders(folder)
        {
            return Fetched::Disk(format!("{folder} cannot be made: {}", win::error_text(code)));
        }
        let from = win::file_size(&partial).ok().filter(|&size| size < entry.size).unwrap_or(0);
        let file = match File::download(&partial, from) {
            Ok(file) => file,
            Err(code) => return Fetched::Disk(format!("{partial} cannot be written: {}", win::error_text(code))),
        };
        let url = Url { prefix: format!("{}/bot-data/{}", server.prefix, entry.path.as_str()), ..server.clone() };
        let (wish, playable) = (self.wish, self.ledger.playable());
        let saved = http::get_file_into(&file, site, &url, from, entry.size, &mut |_| {}, &mut |got, _| {
            let percent = logic::percent(listed - total + done + got, listed);
            session.offline_button(logic::button(wish, playable, Heard::Downloading { percent }));
            win::ticks() < until && session.progress(done + got, total)
        });
        drop(file);
        let saved = match saved {
            Ok(saved) => saved,
            Err(http::DiskError::Write(code) | http::DiskError::Flush(code)) => {
                return Fetched::Disk(format!("{partial} cannot be written: {}", win::error_text(code)));
            }
        };
        match saved.result {
            Ok(()) => {}
            Err(HttpError::Stopped) => return Fetched::Paused,
            Err(HttpError::Status(503)) => return Fetched::Busy,
            Err(error @ (HttpError::BadRange | HttpError::PastEnd(_) | HttpError::Status(416))) => {
                let _ = win::delete(&partial);
                return Fetched::Failed(format!("{error:?}: started again"));
            }
            Err(error) => return Fetched::Failed(format!("{error:?}")),
        }
        match win::hash_file_identity(&partial, &mut |_| session.pump()) {
            Ok((size, sha256, identity)) if logic::is_listed(entry, size, &sha256) => {
                // Moved, the file keeps its ID, size and time.
                let identity = identity.expect("the download, which nothing else writes");
                // Its line went when it was found not in place (`Look`).
                if let Err(code) = win::rename(&partial, &place, true) {
                    return Fetched::Disk(format!("{place} cannot be put in place: {}", win::error_text(code)));
                }
                self.record.set(&entry.path, sha256, identity);
                self.save_record();
                if let Err(code) = self.enter(entry) {
                    return Fetched::Disk(format!("{} cannot be written: {}", logic::LIST_FILE, win::error_text(code)));
                }
                Fetched::Whole
            }
            Ok(_) => {
                let _ = win::delete(&partial);
                Fetched::Failed("not the listed file (SHA-256 or size)".into())
            }
            Err(_) if session.stopped() => Fetched::Paused,
            Err(code) => Fetched::Failed(format!("cannot be read: {}", win::error_text(code))),
        }
    }

    /// The ledger: `entry` is in place.
    fn enter(&mut self, entry: &Entry) -> Result<(), Code> {
        if self.ledger.put(entry) { self.save_ledger() } else { Ok(()) }
    }

    /// The ledger: the file at `path` is about to be replaced or deleted.
    fn leave(&mut self, path: &BotPath) -> Result<(), Code> {
        if self.ledger.remove(path) { self.save_ledger() } else { Ok(()) }
    }

    /// Written beside and moved over: `srp_offline` reads it whole.
    fn save_ledger(&self) -> Result<(), Code> {
        let ledger = format!("{}\\{}", self.folder, logic::LIST_FILE);
        let new = format!("{ledger}{}", logic::PARTIAL);
        win::create_folders(&self.folder)?;
        win::write_file(&new, &logic::write_list(&self.ledger))?;
        win::rename(&new, &ledger, true)
    }

    fn place(&self, path: &BotPath) -> String {
        format!("{}\\{}", self.folder, path.windows())
    }

    fn save_record(&self) {
        if let Err(code) = win::write_file(&self.record_path, &logic::write_record(&self.record)) {
            log!("bot data: {RECORD_FILE} cannot be written: {}", win::error_text(code));
        }
    }
}

/// The bytes of a download before its next file: done of its total, and of
/// the whole list (the files in place before it too).
struct Amount {
    done: u64,
    total: u64,
    listed: u64,
}

enum Fetched {
    Whole,
    Paused,
    Busy,
    Failed(String),
    /// The disk: no use trying again this run.
    Disk(String),
}

/// The launcher's line back to "The latest version of the game is
/// installed" (PLAY was on all along).
fn end_bar(session: &mut Session) {
    session.send(ToLauncher::FileOf(None));
    session.state(state::LATEST);
}
