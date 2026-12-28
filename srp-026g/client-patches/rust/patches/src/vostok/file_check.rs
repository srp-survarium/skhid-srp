//! The game's side of patch 218 (`crate::file_check`): the archives it
//! mounted read through kernel32 (`files`), where the mount found them
//! (`..\..\resources.db`, then each `resources.db.patch_<n>` there, n 1 to
//! 255: mount_patches_026g.asm), its memory pages of its own while a run
//! lasts (`memory_profile::reserve`), its reports on the match connection
//! (`packet_recovery`). One match connection at a time: its offer when its
//! first world is in, its run when the server's request comes, on a thread
//! of its own (the game's frames never hash), its answer told at the first
//! frame after; all of it gone at the match's close.
use super::files::{File, Find, FindData, Path, tick_count};
use super::log::{line, Piece::*};
use super::memory_profile::{reserve_any, Room};
use super::packet_recovery::Connection;
use super::{Context, Lock, Thread, ThreadBound, generated};
use crate::raw;
use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null_mut};
use crate::file_check::run::{Archive, Budget, Disk, Run, Slot};
use crate::file_check::table::{Found, PAGE, Pages, Source};
use srp_validate::checks::{Answer, Mounts, Report as Checks, Request};
use srp_validate::report::Report;

const GAME_DATA: &[u8] = b"..\\..\\";
const DB: &[u8] = b"resources.db";
const PATCH: &[u8] = b"resources.db.patch_";
/// The run's thread takes it whole.
const WHOLE: Budget = Budget { lookups: u32::MAX, bytes: u32::MAX };

pub struct ArchiveFile(File);

impl Source for ArchiveFile {
    fn read_at(&mut self, offset: u64, into: &mut [u8]) -> Option<usize> {
        self.0.read_at(offset, into)
    }
}

/// The game's archives and pages of our own, on any thread.
struct Game;

impl Disk for Game {
    type File = ArchiveFile;
    type Bytes = Room<u8>;
    type Slots = Room<Slot>;

    fn open(&mut self, archive: Archive) -> Option<ArchiveFile> {
        let mut name = [0u8; 48];
        let mut len = put(&mut name, 0, GAME_DATA)?;
        len = match archive {
            Archive::Db => put(&mut name, len, DB)?,
            Archive::Patch(n) => {
                let len = put(&mut name, len, PATCH)?;
                decimal(&mut name, len, n)?
            }
        };
        // The NUL after the name: the buffer is zeroed and longer.
        name.get(len)?;
        File::open(Path::new(&name)?).map(ArchiveFile)
    }

    fn bytes(&mut self, len: usize) -> Option<Room<u8>> {
        reserve_any(len)
    }

    fn slots(&mut self, count: usize) -> Option<Room<Slot>> {
        reserve_any(count)
    }
}

/// `bytes` into `out` at `at`: where they end.
fn put(out: &mut [u8], at: usize, bytes: &[u8]) -> Option<usize> {
    let end = at.checked_add(bytes.len())?;
    out.get_mut(at..end)?.copy_from_slice(bytes);
    Some(end)
}

/// `n` in decimal, as the mount writes a patch's number (`%u`).
fn decimal(out: &mut [u8], at: usize, n: u8) -> Option<usize> {
    let digits = [n / 100, n / 10 % 10, n % 10];
    let first = digits.iter().position(|&d| d != 0).unwrap_or(2);
    let mut end = at;
    for &digit in digits.get(first..)? {
        end = put(out, end, &[b'0' + digit])?;
    }
    Some(end)
}

/// The patches there, as the mount found them at the game's start: each
/// `resources.db.patch_<n>` of the game folder (patch 49 stops a game that
/// misses one its release needs).
fn mounts() -> Mounts {
    let mut pattern = [0u8; 48];
    let Some(end) = put(&mut pattern, 0, GAME_DATA).and_then(|at| put(&mut pattern, at, PATCH)).and_then(|at| put(&mut pattern, at, b"*")) else {
        return Mounts::NONE;
    };
    let mut there = [false; 256];
    let mut found = FindData::new();
    if pattern.get(end).is_some()
        && let Some(path) = Path::new(&pattern)
        && let Some(mut find) = Find::first(path, &mut found)
    {
        loop {
            if !found.is_folder()
                && let Some(n) = Archive::patch_number(found.name())
                && let Some(slot) = there.get_mut(usize::from(n))
            {
                *slot = true;
            }
            if !find.next(&mut found) {
                break;
            }
        }
    }
    let mut numbers = [0u8; 255];
    let mut count = 0;
    for n in 1..=255u8 {
        if there[usize::from(n)]
            && let Some(slot) = numbers.get_mut(count)
        {
            *slot = n;
            count += 1;
        }
    }
    numbers.get(..count).and_then(Mounts::of).unwrap_or(Mounts::NONE)
}

/// Whether some mounted patch holds the file `path` (as the archive names it). Only the tables' nodes on the
/// way are read, on any thread; `resources.db` is not looked in.
pub fn in_patches(path: &[u8]) -> bool {
    const PAGES: usize = 4;
    mounts().numbers().iter().rev().any(|&n| {
        let file = Game.open(Archive::Patch(n));
        file.zip(reserve_any::<u8>(PAGES * PAGE))
            .and_then(|(file, slots)| Pages::open(file, slots))
            .is_some_and(|mut table| matches!(table.find(path), Found::File(_)))
    })
}

type GameRun = Run<ArchiveFile, Room<u8>, Room<Slot>>;

/// A match connection: its client and match seed.
type Key = (usize, u32);

enum Stage {
    /// The offer is to go (the pool had no room for it yet).
    Offering(Mounts),
    /// Offered: the server's request is waited for.
    Offered(Mounts),
    /// Its run is the thread's ([`WORK`]).
    Running,
    /// The answer, to tell (the pool had no room for it yet).
    Answered(Checks),
    Told,
}

struct Active {
    key: Key,
    stage: ThreadBound<Stage>,
}

static ACTIVE: Lock<Option<Active>> = Lock::new(None);

/// The run of a connection on its thread: the one owner between the game's
/// thread, which hands the run over and takes the answer, and the run's.
enum Work {
    Idle,
    /// Handed over, its thread not at it yet.
    Queued(Key, GameRun),
    Running(Key),
    /// Its answer, and the run's time in GetTickCount's ms.
    Done(Key, Checks, u32),
}

static WORK: Lock<Work> = Lock::new(Work::Idle);

/// The connection's first world is in: its offer.
pub fn loaded(ctx: &Context<'_>) {
    let Some(connection) = Connection::at_loaded(ctx) else { return };
    let thread = ctx.thread();
    ACTIVE.with(thread, |active| {
        // A resync's world: the same connection, offered already.
        if active.as_ref().is_some_and(|a| a.key == connection.key()) {
            return;
        }
        let mut stage = Stage::Offering(mounts());
        advance(thread, &connection, &mut stage);
        *active = Some(Active { key: connection.key(), stage: ThreadBound::new(thread, stage) });
    });
}

/// Each frame of the connection's match: its next step.
pub fn frame(ctx: &Context<'_>) {
    let Some(connection) = Connection::at_game_tick(ctx) else { return };
    let thread = ctx.thread();
    ACTIVE.with(thread, |active| {
        if let Some(active) = active.as_mut().filter(|a| a.key == connection.key())
            && let Some(stage) = active.stage.get_mut(thread)
        {
            advance(thread, &connection, stage);
        }
    });
}

/// The match closes on the game: nothing of it is kept (a run under way
/// ends on its thread, its answer dropped).
pub fn close(ctx: &Context<'_>) {
    let Some(connection) = Connection::at_close(ctx) else { return };
    let key = connection.key();
    let thread = ctx.thread();
    ACTIVE.with(thread, |active| {
        if active.as_ref().is_some_and(|a| a.key == key) {
            *active = None;
        }
    });
    let gone = WORK.with(thread, |work| {
        let of = match work {
            Work::Idle => None,
            Work::Queued(k, _) | Work::Running(k) | Work::Done(k, ..) => Some(*k),
        };
        (of == Some(key)).then(|| core::mem::replace(work, Work::Idle))
    });
    drop(gone);
}

/// The server's request `bytes` for the connection `key`: its run, for a
/// connection that offered and was not asked yet.
pub fn request(thread: &Thread, key: (usize, u32), bytes: &[u8]) {
    let Some(request) = Request::parse(bytes) else { return };
    if request.match_id != key.1 {
        return;
    }
    ACTIVE.with(thread, |active| {
        let Some(active) = active.as_mut().filter(|a| a.key == key) else { return };
        let Some(stage) = active.stage.get_mut(thread) else { return };
        let Stage::Offered(mounts) = *stage else { return };
        *stage = match Run::new(&mut Game, bytes, mounts).map(|run| start(thread, key, run)) {
            Some(true) => Stage::Running,
            Some(false) | None => Stage::Answered(unmet(mounts, request.len())),
        };
    });
}

/// The run's memory or thread could not be had: each of `count` files unreadable.
fn unmet(mounts: Mounts, count: u16) -> Checks {
    let mut report = Checks::new(mounts);
    for _ in 0..count {
        report.add(Answer::Unreadable);
    }
    report
}

/// The run handed to a thread of its own; false when none could start.
fn start(thread: &Thread, key: Key, run: GameRun) -> bool {
    WORK.with(thread, |work| *work = Work::Queued(key, run));
    let started = function(c"kernel32.dll", c"CreateThread").is_some_and(|create| {
        // SAFETY: CreateThread's own export: the generated ThreadProc entry
        // (process lifetime), no parameter; null and 0 are valid for the
        // security, stack size, flags and the optional thread id.
        let handle =
            unsafe { raw::engine_create_thread(create, null_mut(), 0, generated::file_check_worker as *const _, null_mut(), 0, null_mut()) };
        if handle.is_null() {
            return false;
        }
        // SAFETY: the thread runs on without this handle of ours, closed once.
        unsafe { (raw::engine_close_handle)(handle) };
        true
    });
    if !started {
        let run = WORK.with(thread, |work| core::mem::replace(work, Work::Idle));
        drop(run);
        line(&[Text("files, match "), Hex(key.1), Text(": its thread could not start")]);
    }
    started
}

/// The run's thread (the generated ThreadProc entry's handler): the run
/// handed over, taken whole, its answer given back while its connection's
/// run is still wanted.
pub(super) unsafe fn worker(_: *mut c_void) -> u32 {
    let taken = WORK.with_current(|work| match core::mem::replace(work, Work::Idle) {
        Work::Queued(key, run) => {
            *work = Work::Running(key);
            Some((key, run))
        }
        other => {
            *work = other;
            None
        }
    });
    let Some((key, mut run)) = taken else { return 0 };
    let at = tick_count();
    while !run.whole() {
        run.step(&mut Game, WHOLE);
    }
    let report = run.report();
    drop(run);
    let took = tick_count().wrapping_sub(at);
    WORK.with_current(|work| {
        if matches!(work, Work::Running(k) if *k == key) {
            *work = Work::Done(key, report, took);
        }
    });
    0
}

fn function(dll: &CStr, name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: GetModuleHandleA (the exe's import), a NUL-terminated name of
    // a DLL the exe imports: loaded for the process's life.
    let module = NonNull::new(unsafe { (raw::engine_get_module_handle_a)(dll.as_ptr().cast()) })?;
    // SAFETY: GetProcAddress (the exe's import) on a loaded module, a NUL-terminated name.
    NonNull::new(unsafe { (raw::engine_get_proc_address)(module.as_ptr(), name.as_ptr().cast()) })
}

fn advance(thread: &Thread, connection: &Connection<'_>, stage: &mut Stage) {
    match stage {
        Stage::Offering(mounts) => {
            let mounts = *mounts;
            if connection.tell(&Report::Checks(Checks::offer(mounts))) {
                line(&[Text("files, match "), Hex(connection.match_id()), Text(": "), Dec(mounts.numbers().len() as u32), Text(" patches")]);
                *stage = Stage::Offered(mounts);
            }
        }
        Stage::Running => {
            let key = connection.key();
            let done = WORK.with(thread, |work| match core::mem::replace(work, Work::Idle) {
                Work::Done(k, report, took) if k == key => Some((report, took)),
                other => {
                    *work = other;
                    None
                }
            });
            if let Some((report, took)) = done {
                line(&[Text("files, match "), Hex(connection.match_id()), Text(": run in "), Dec(took), Text(" ms on its thread")]);
                tell(connection, report, stage);
            }
        }
        Stage::Answered(report) => {
            let report = report.clone();
            tell(connection, report, stage);
        }
        Stage::Offered(_) | Stage::Told => {}
    }
}

/// The answer, once whole; kept to tell at a later frame when the pool has
/// no room for it now.
fn tell(connection: &Connection<'_>, report: Checks, stage: &mut Stage) {
    let count = report.answers().len() as u32;
    if connection.tell(&Report::Checks(report.clone())) {
        line(&[Text("files, match "), Hex(connection.match_id()), Text(": "), Dec(count), Text(" told the server")]);
        *stage = Stage::Told;
    } else {
        *stage = Stage::Answered(report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_is_named_as_the_mount_names_it() {
        for n in [1u8, 9, 10, 73, 100, 255] {
            let mut name = [0u8; 48];
            let len = put(&mut name, 0, PATCH).unwrap();
            let len = decimal(&mut name, len, n).unwrap();
            assert_eq!(Archive::patch_number(&name[..len]), Some(n));
        }
        for bad in [&b"resources.db.patch_0"[..], b"resources.db.patch_073", b"resources.db.patch_256", b"resources.db.patch_", b"resources.db.patch_7a", b"resources.db"] {
            assert_eq!(Archive::patch_number(bad), None);
        }
    }
}
