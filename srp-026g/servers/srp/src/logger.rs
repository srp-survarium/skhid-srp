//! A `log` backend that writes every record to stdout and to **one file per
//! server**, so the unified process stays as inspectable as the old one-tab-
//! per-server setup.
//!
//! Each record is routed by its `target()` — the `log!` macros default the target
//! to the module path, which starts with the originating crate name
//! (`login_server`, `lobby_server`, `match_server`, `web_server`). Anything
//! else (including this `srp` orchestrator) goes to `srp.log`.
//!
//! The files are in `SRP_LOG_DIR` (default `logs`; `off`: stdout only), as
//! `<server>.log`, appended to across restarts: a container's own output is
//! gone when the container is made anew, which every update does, so the
//! compose file puts them in the data volume. A file that reaches its size
//! in [`SERVERS`] becomes `<server>.log.1` (the `.1` before it `.2`, and so
//! on); as many files of each server as [`SERVERS`] says are kept, the
//! oldest deleted.
//!
//! **The thread that logs writes nothing.** On a full or slow disk, or a full
//! pipe of the container's stdout, a write takes seconds, and the match
//! server's thread stood still in it with every match it plays. A record is
//! formatted where it is logged, with its time, and queued; a thread of the
//! logger's own writes stdout and the files, in the order they were logged, and
//! flushes them after each batch of lines it takes.
//!
//! The queue holds bytes, not lines ([`ROOM`]). Full, it loses info lines and
//! below, and the log says how many. A warning or an error puts waiting info
//! lines out to make room, and is lost only when [`URGENT_ROOM`] holds nothing
//! but warnings and errors.
//!
//! `log::logger().flush()` asks for nothing and waits for nothing: any code may
//! call it, a thread that plays among them. Waiting for the lines is the
//! process's end's alone ([`LogEnd`]), [`FLUSH_WITHIN`] at most. A process
//! killed outright loses what was waiting.

use std::collections::{HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

/// Each server's file: its name, the size it is rotated at, and how many
/// files of it are kept (`<server>.log`, `.1` ...). About two days of each
/// at the heaviest seen (2026-11-01 to 11-02, 116-127 MB a day in all, of
/// it about 95 % match, 4 % lobby, 1.5 % srp, under 0.2 % login and web);
/// the lobby's about 12 days (it was the input of scripts/balance-refit,
/// since retired). `memory` and `modules`: the match server's
/// lines of those targets, client patch 126's memory reports (about 2.5 KB
/// a player a match) and patch 125's module reports (about 2 KB), weeks of
/// them for `release/moderate memory` and `release/moderate modules`;
/// `resources` the resource checks (`resource_checks`, two lines a player
/// a match, about 0.4 KB), for `release/moderate resources`; `system` the
/// system info (client patch 227, one line a player a match, about 0.6
/// KB): which hardware and Windows builds players run; `perf` the matches'
/// performance summaries (client patch 286, opt-in, one line a connection, its
/// newest summary, about 0.8 KB); `hits` their hit registration (the same
/// patch, the same opt-in, one line a connection, about 0.2 KB); `timeline` the matches' input timelines (client
/// patch 316, one line a player a match, about 30 to 60 KB a quarter of an
/// hour): 256 MB, days of them; `admin` what the admins did on the admin
/// pages (the web server's target `admin`), which `/admin`'s log shows.
const SERVERS: [(&str, u64, u32); 14] = [
    ("login", 2 << 20, 4),
    ("lobby", 4 << 20, 16),
    ("match", 8 << 20, 32),
    ("web", 2 << 20, 2),
    ("srp", 4 << 20, 4),
    ("input", 4 << 20, 16),
    ("modules", 4 << 20, 16),
    ("memory", 4 << 20, 16),
    ("resources", 4 << 20, 16),
    ("system", 4 << 20, 16),
    ("perf", 4 << 20, 16),
    ("hits", 4 << 20, 16),
    ("timeline", 16 << 20, 16),
    ("admin", 1 << 20, 16),
];

/// Where the files are: unset for `logs`, empty or `off` for nowhere.
const LOG_DIR_VAR: &str = "SRP_LOG_DIR";
const DEFAULT_LOG_DIR: &str = "logs";
/// The buffer of a file is written out at a line this long after the last.
const FLUSH_AFTER: Duration = Duration::from_secs(1);
const SECONDS_PER_DAY: u64 = 86_400;
/// The bytes of lines not yet written at which info lines and below are lost: some minutes of the busiest server's.
const ROOM: usize = 8 << 20;
/// Warnings and errors go on to here.
const URGENT_ROOM: usize = 16 << 20;
/// How long a process that is ending waits for its lines: a dead disk cannot hold a restart up.
const FLUSH_WITHIN: Duration = Duration::from_secs(3);
/// The writer's thread: what goes wrong on it cannot be logged.
pub const WRITER_THREAD: &str = "log-writer";

/// One server's file and the ones rotated out of it.
struct ServerLog {
    /// `<dir>/<server>.log`; the older ones are this with `.1`, `.2`…
    path: PathBuf,
    max_bytes: u64,
    kept: u32,
    /// `None` until the file is opened, and after it could not be written
    /// (it is opened again at the next line).
    open: Option<OpenLog>,
}

struct OpenLog {
    writer: BufWriter<File>,
    /// The file's length, with what the buffer holds.
    bytes: u64,
    /// When the buffer was last written out (since the epoch).
    flushed: Duration,
}

impl ServerLog {
    fn new(dir: &Path, server: &str, max_bytes: u64, kept: u32) -> Self {
        Self {
            path: dir.join(format!("{server}.log")),
            max_bytes,
            kept,
            open: None,
        }
    }

    fn rotated(&self, n: u32) -> PathBuf {
        let mut path = self.path.clone().into_os_string();
        path.push(format!(".{n}"));
        path.into()
    }

    /// `line` and a newline into the file. A file that cannot be opened or
    /// written is tried again at the next line; the logger never fails for
    /// it (stdout has the line all the same).
    fn write(&mut self, now: Duration, line: &str, urgent: bool) {
        let len = line.len() as u64 + 1;
        if self.open.is_none() {
            self.open = self.open_file(now);
        }
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.bytes > 0 && open.bytes + len > self.max_bytes)
        {
            self.rotate();
            self.open = self.open_file(now);
        }
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let written = open
            .writer
            .write_all(line.as_bytes())
            .and_then(|()| open.writer.write_all(b"\n"));
        open.bytes += len;
        let due = urgent || now.saturating_sub(open.flushed) >= FLUSH_AFTER;
        if written.is_err() || (due && open.writer.flush().is_err()) {
            self.open = None;
        } else if due {
            open.flushed = now;
        }
    }

    fn open_file(&self, now: Duration) -> Option<OpenLog> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).ok()?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok()?;
        let bytes = file.metadata().map_or(0, |metadata| metadata.len());
        Some(OpenLog {
            writer: BufWriter::new(file),
            bytes,
            flushed: now,
        })
    }

    /// The file becomes `.1`, each `.n` `.n+1`; the last kept one goes.
    fn rotate(&mut self) {
        if let Some(mut open) = self.open.take() {
            let _ = open.writer.flush();
        }
        for n in (1..self.kept).rev() {
            let from = if n == 1 {
                self.path.clone()
            } else {
                self.rotated(n - 1)
            };
            let _ = std::fs::rename(from, self.rotated(n));
        }
        if self.kept <= 1 {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn flush(&mut self) {
        if let Some(open) = self.open.as_mut() {
            let _ = open.writer.flush();
        }
    }
}

/// `SRP_LOG_DIR`: a directory, or `None` for stdout only.
fn log_dir(value: Option<&str>) -> Option<PathBuf> {
    let value = value.map_or(DEFAULT_LOG_DIR, str::trim);
    (!value.is_empty() && !value.eq_ignore_ascii_case("off")).then(|| Path::new(value).to_owned())
}

/// Install the file-routing logger. `level` is the maximum level emitted.
pub fn init(level: LevelFilter) -> io::Result<LogEnd> {
    let files = log_dir(std::env::var(LOG_DIR_VAR).ok().as_deref())
        .map(|dir| {
            SERVERS
                .into_iter()
                .map(|(server, max_bytes, kept)| (server, ServerLog::new(&dir, server, max_bytes, kept)))
                .collect()
        })
        .unwrap_or_default();
    let logger = QueueLogger::start(level, Files { files }, Room { info: ROOM, urgent: URGENT_ROOM })?;
    let end = LogEnd(logger.queue.clone());
    log::set_max_level(level);
    log::set_boxed_logger(Box::new(logger)).map_err(io::Error::other)?;
    Ok(end)
}

/// The log, for the process's end: what it still holds is written out when this is dropped, or by [`LogEnd::write_out`] at an
/// exit that drops nothing. [`FLUSH_WITHIN`] at most either way, so that a disk that stands still cannot hold the process.
#[derive(Clone)]
pub struct LogEnd(Arc<Queue>);

impl LogEnd {
    pub fn write_out(&self) {
        self.0.write_out(FLUSH_WITHIN);
    }
}

impl Drop for LogEnd {
    fn drop(&mut self) {
        self.write_out();
    }
}

/// One record, as it was logged.
struct Line {
    /// Its turn among the lines, as they were logged.
    turn: u64,
    /// Since the epoch.
    at: Duration,
    level: Level,
    server: &'static str,
    message: String,
}

impl Line {
    fn bytes(&self) -> usize {
        size_of::<Self>() + self.message.len()
    }
}

/// How many bytes of lines may wait.
#[derive(Clone, Copy)]
struct Room {
    info: usize,
    urgent: usize,
}

/// The lines logged and not yet written.
#[derive(Default)]
struct Waiting {
    /// Info and below.
    info: VecDeque<Line>,
    /// Warnings and errors.
    urgent: VecDeque<Line>,
    /// Of both, and of the lines the writer has taken and not yet written.
    bytes: usize,
    /// The turn of the next line.
    turns: u64,
    /// Every line of an earlier turn is written and flushed, or lost.
    written: u64,
    /// Lost since the writer last took the lines.
    lost: Lost,
}

#[derive(Clone, Copy, Default)]
struct Lost {
    info: u64,
    urgent: u64,
}

/// What the writer takes at once: both queues whole, so that the lock every logging thread needs is held for no work.
struct Batch {
    info: VecDeque<Line>,
    urgent: VecDeque<Line>,
    lost: Lost,
    /// [`Waiting::turns`] as it was taken.
    upto: u64,
}

impl Waiting {
    fn push(&mut self, at: Duration, level: Level, server: &'static str, message: String, room: Room) {
        let line = Line { turn: self.turns, at, level, server, message };
        self.turns += 1;
        let bytes = line.bytes();
        if level > Level::Warn {
            if self.bytes + bytes > room.info {
                self.lost.info += 1;
                return;
            }
            self.info.push_back(line);
        } else {
            while self.bytes + bytes > room.urgent {
                let Some(out) = self.info.pop_front() else {
                    self.lost.urgent += 1;
                    return;
                };
                self.bytes -= out.bytes();
                self.lost.info += 1;
            }
            self.urgent.push_back(line);
        }
        self.bytes += bytes;
    }

    fn is_empty(&self) -> bool {
        self.info.is_empty() && self.urgent.is_empty() && self.lost.info == 0 && self.lost.urgent == 0
    }

    fn take(&mut self) -> Batch {
        Batch {
            info: std::mem::take(&mut self.info),
            urgent: std::mem::take(&mut self.urgent),
            lost: std::mem::take(&mut self.lost),
            upto: self.turns,
        }
    }
}

impl Batch {
    /// Gives its lines to `to` in the order they were logged, each freed after; the bytes they held.
    fn hand_over(&mut self, mut to: impl FnMut(&Line)) -> usize {
        let mut bytes = 0;
        loop {
            let is_info_next = match (self.info.front(), self.urgent.front()) {
                (Some(info), Some(urgent)) => info.turn < urgent.turn,
                (info, _) => info.is_some(),
            };
            let next = if is_info_next { self.info.pop_front() } else { self.urgent.pop_front() };
            let Some(line) = next else { return bytes };
            bytes += line.bytes();
            to(&line);
        }
    }
}

struct Queue {
    waiting: Mutex<Waiting>,
    queued: Condvar,
    written: Condvar,
}

impl Queue {
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits till what was logged before this call is written, `within` at most. False: it was not.
    fn write_out(&self, within: Duration) -> bool {
        let waiting = self.waiting();
        let turns = waiting.turns;
        let (_waiting, waited) = self
            .written
            .wait_timeout_while(waiting, within, |waiting| waiting.written < turns)
            .unwrap_or_else(PoisonError::into_inner);
        !waited.timed_out()
    }
}

/// Where the writer's lines go.
trait Output: Send + 'static {
    fn write(&mut self, line: &Line);
    fn flush(&mut self);
}

/// Stdout, and one file a server.
struct Files {
    files: HashMap<&'static str, ServerLog>,
}

impl Output for Files {
    fn write(&mut self, line: &Line) {
        let Line { at, level, server, message, .. } = line;
        let time = utc_time_of_day(*at);
        // stdout keeps a combined view (prefixed with the server) ...; a line it does not take is lost there alone.
        let _ = writeln!(io::stdout(), "{time} [{server}] [{level}] {message}");
        // ... while each server's file holds only its own lines, dated.
        if let Some(file) = self.files.get_mut(server) {
            let line = format!("{}T{time} [{level}] {message}", utc_date(*at));
            file.write(*at, &line, *level <= Level::Warn);
        }
    }

    fn flush(&mut self) {
        self.files.values_mut().for_each(ServerLog::flush);
    }
}

/// The writer's loop: it lives as long as the process.
fn write_lines(queue: &Queue, mut output: impl Output) {
    loop {
        let mut waiting = queue.waiting();
        while waiting.is_empty() {
            waiting = queue.queued.wait(waiting).unwrap_or_else(PoisonError::into_inner);
        }
        let mut batch = waiting.take();
        drop(waiting);
        // A line that cannot be written is that line's loss, not the log's end.
        let bytes = batch.hand_over(|line| drop(catch_unwind(AssertUnwindSafe(|| output.write(line)))));
        let Lost { info, urgent } = batch.lost;
        if info + urgent > 0 {
            output.write(&Line {
                turn: batch.upto,
                at: since_epoch(),
                level: Level::Warn,
                server: "srp",
                message: format!(
                    "{} log lines were not written, the log's writer was behind; {urgent} of them warnings or errors",
                    info + urgent
                ),
            });
        }
        output.flush();
        let mut waiting = queue.waiting();
        waiting.bytes -= bytes;
        waiting.written = batch.upto;
        drop(waiting);
        queue.written.notify_all();
    }
}

fn since_epoch() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// The `log` backend: it formats and queues.
struct QueueLogger {
    level: LevelFilter,
    room: Room,
    queue: Arc<Queue>,
}

impl QueueLogger {
    fn start(level: LevelFilter, output: impl Output, room: Room) -> io::Result<Self> {
        let queue = Arc::new(Queue { waiting: Mutex::default(), queued: Condvar::new(), written: Condvar::new() });
        let written_by = queue.clone();
        thread::Builder::new().name(WRITER_THREAD.to_owned()).spawn(move || write_lines(&written_by, output))?;
        Ok(Self { level, room, queue })
    }
}

/// `HH:MM:SS.mmmZ` (UTC) for stdout's lines. Time of day is enough to
/// correlate them with each other and with the client's own log, and
/// `docker logs -t` adds the date.
fn utc_time_of_day(since_epoch: Duration) -> String {
    let seconds = since_epoch.as_secs() % SECONDS_PER_DAY;
    format!(
        "{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        since_epoch.subsec_millis()
    )
}

/// `YYYY-MM-DD` (UTC) for the files' lines, which span days.
fn utc_date(since_epoch: Duration) -> String {
    let (year, month, day) = civil_from_days(since_epoch.as_secs() / SECONDS_PER_DAY);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The year, month and day of the month of a day counted from 1970-01-01
/// (the proleptic Gregorian calendar; Howard Hinnant's `civil_from_days`).
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_shifted + 2) / 5 + 1;
    let month = if month_shifted < 10 {
        month_shifted + 3
    } else {
        month_shifted - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

/// Which server's log a record belongs to, decided from its target prefix
/// (client reports have their own files: `memory`, `modules`, `input`, `resources`, `system`, `perf`,
/// `hits`, `timeline`; the admin pages' actions `admin`).
fn server_for_target(target: &str) -> &'static str {
    if target == "admin" {
        "admin"
    } else if target == "memory" {
        "memory"
    } else if target == "input" {
        "input"
    } else if target == "modules" {
        "modules"
    } else if target == "resources" {
        "resources"
    } else if target == "system" {
        "system"
    } else if target == "perf" {
        "perf"
    } else if target == "hits" {
        "hits"
    } else if target == "timeline" {
        "timeline"
    } else if target.starts_with("login_server") {
        "login"
    } else if target.starts_with("lobby_server") || target.starts_with("messaging") {
        "lobby"
    } else if target.starts_with("match_server") {
        "match"
    } else if target.starts_with("web_server") {
        "web"
    } else {
        "srp"
    }
}

impl Log for QueueLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let server = server_for_target(record.target());
        let message = record.args().to_string();
        let mut waiting = self.queue.waiting();
        // Read under the lock: the times go in the order of the turns.
        waiting.push(since_epoch(), record.level(), server, message, self.room);
        drop(waiting);
        self.queue.queued.notify_one();
    }

    /// Nothing: the writer flushes what it writes as it goes, and a caller that waited here would stand still with the disk.
    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Instant;

    use super::*;

    /// A directory of this test's own, empty.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("srp-logger-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Keeps what it writes; stands still till its gate is dropped.
    struct Gated {
        shut: mpsc::Receiver<()>,
        written: Arc<Mutex<Vec<(Duration, Level, String)>>>,
    }

    impl Output for Gated {
        fn write(&mut self, line: &Line) {
            let _ = self.shut.recv();
            self.written.lock().unwrap().push((line.at, line.level, line.message.clone()));
        }

        fn flush(&mut self) {}
    }

    type Written = Arc<Mutex<Vec<(Duration, Level, String)>>>;

    /// A logger whose disk stands still, the gate that lets it go on, and what it has written.
    fn stuck(room: Room) -> (QueueLogger, mpsc::Sender<()>, Written) {
        let (gate, shut) = mpsc::channel();
        let written = Written::default();
        let output = Gated { shut, written: written.clone() };
        (QueueLogger::start(LevelFilter::Info, output, room).unwrap(), gate, written)
    }

    fn say(logger: &QueueLogger, level: Level, text: &str) {
        logger.log(&Record::builder().level(level).target("match_server").args(format_args!("{text}")).build());
    }

    #[test]
    fn a_writer_that_stands_still_holds_no_thread_that_logs() {
        let (logger, gate, written) = stuck(Room { info: ROOM, urgent: URGENT_ROOM });
        let began = Instant::now();
        for n in 0..1_000 {
            say(&logger, if n % 100 == 0 { Level::Error } else { Level::Info }, &format!("line {n}"));
        }
        assert!(began.elapsed() < Duration::from_secs(1), "{:?}", began.elapsed());
        assert!(!logger.queue.write_out(Duration::from_millis(100)), "written past a disk that stands still");
        drop(gate);
        assert!(logger.queue.write_out(Duration::from_secs(60)));
        let written = written.lock().unwrap();
        let said: Vec<&str> = written.iter().map(|(_, _, text)| text.as_str()).collect();
        assert_eq!(said, (0..1_000).map(|n| format!("line {n}")).collect::<Vec<_>>());
        assert!(written.is_sorted_by_key(|(at, _, _)| *at), "the times are those of the calls, in their order");
    }

    /// A full queue loses info lines, says how many, and no warning or error while they can make room.
    #[test]
    fn a_full_queue_loses_info_lines_and_says_how_many() {
        let line = size_of::<Line>() + "info 00".len();
        // The writer may hold as many lines as the info lines' room when the errors come: they still fit beside them.
        let (logger, gate, written) = stuck(Room { info: 10 * line, urgent: 30 * line });
        for n in 0..50 {
            say(&logger, Level::Info, &format!("info {n:02}"));
        }
        for n in 0..15 {
            say(&logger, Level::Error, &format!("fail {n:02}"));
        }
        drop(gate);
        assert!(logger.queue.write_out(Duration::from_secs(60)));
        let written = written.lock().unwrap();
        let of = |start: &str| written.iter().filter(|(_, _, text)| text.starts_with(start)).count();
        assert_eq!(of("fail"), 15, "{written:?}");
        let lost = 50 - of("info");
        assert!(lost >= 40, "the queue held more than its room: {written:?}");
        let said = written.iter().filter_map(|(_, _, text)| text.split_once(" log lines were not written"));
        assert_eq!(said.map(|(count, _)| count.parse::<usize>().unwrap()).sum::<usize>(), lost, "{written:?}");
    }

    /// The match server's thread may call it: it is the process's end alone that waits.
    #[test]
    fn a_flush_waits_for_nothing() {
        let (logger, gate, written) = stuck(Room { info: ROOM, urgent: URGENT_ROOM });
        say(&logger, Level::Info, "a match ended");
        let began = Instant::now();
        logger.flush();
        assert!(began.elapsed() < Duration::from_secs(1), "{:?}", began.elapsed());
        assert!(written.lock().unwrap().is_empty());
        drop(gate);
        assert!(logger.queue.write_out(Duration::from_secs(60)));
        assert_eq!(written.lock().unwrap().len(), 1);
    }

    #[test]
    fn what_a_thread_that_panics_logged_is_written() {
        let (logger, gate, written) = stuck(Room { info: ROOM, urgent: URGENT_ROOM });
        drop(gate);
        let logger = Arc::new(logger);
        let of_the_thread = logger.clone();
        let panicked = thread::spawn(move || {
            say(&of_the_thread, Level::Error, "about to fail");
            panic!("as the test means it to");
        });
        assert!(panicked.join().is_err());
        assert!(logger.queue.write_out(Duration::from_secs(60)));
        assert_eq!(written.lock().unwrap().iter().map(|(_, _, text)| text.as_str()).collect::<Vec<_>>(), ["about to fail"]);
    }

    #[test]
    fn client_reports_go_to_their_own_files() {
        for kind in ["memory", "modules", "input", "resources", "system", "perf", "timeline"] {
            assert_eq!(server_for_target(kind), kind);
            assert!(SERVERS.iter().any(|&(server, _, _)| server == kind));
        }
        assert_eq!(server_for_target("match_server::v026g::game"), "match");
    }

    #[test]
    fn a_day_number_is_a_date() {
        for (day, date) in [
            (0, (1970, 1, 1)),
            (58, (1970, 2, 28)),
            (59, (1970, 3, 1)),
            (365, (1971, 1, 1)),
            (11_016, (2000, 2, 29)),
            (11_017, (2000, 3, 1)),
            (19_723, (2024, 1, 1)),
            (19_782, (2024, 2, 29)),
            (20_088, (2024, 12, 31)),
            (20_738, (2026, 10, 12)),
            (47_540, (2100, 2, 28)),
            (47_541, (2100, 3, 1)),
        ] {
            assert_eq!(civil_from_days(day), date, "{day}");
        }
        assert_eq!(
            utc_date(Duration::from_secs(20_738 * SECONDS_PER_DAY + 5)),
            "2026-10-12"
        );
    }

    #[test]
    fn the_directory_is_read() {
        assert_eq!(log_dir(None), Some(PathBuf::from("logs")));
        assert_eq!(log_dir(Some("")), None);
        assert_eq!(log_dir(Some(" OFF ")), None);
        assert_eq!(
            log_dir(Some(" /data/logs ")),
            Some(PathBuf::from("/data/logs"))
        );
    }

    /// The size cap and the count: a file is rotated before a line would
    /// take it past the cap, the oldest goes past the count, a restart adds
    /// to the file it finds, and nothing that is not ours is touched.
    #[test]
    fn files_are_rotated_at_the_cap_and_only_so_many_kept() {
        let dir = temp_dir("rotate");
        let logs = dir.join("logs");
        let read = |name: &str| std::fs::read_to_string(logs.join(name)).unwrap();
        let line = |n: u32| format!("line {n:03}"); // 8 bytes and a newline
        let at = Duration::from_secs(1);

        // Two lines (18 bytes) fit under 20; a third makes a new file.
        let mut log = ServerLog::new(&logs, "lobby", 20, 3);
        for n in 0..2 {
            log.write(at, &line(n), false);
        }
        // The buffer holds them until a second has gone, a warning comes or
        // the file is rotated.
        assert_eq!(read("lobby.log"), "");
        log.write(at, &line(2), false);
        assert_eq!(read("lobby.log.1"), "line 000\nline 001\n");
        assert_eq!(read("lobby.log"), "");
        log.write(at + FLUSH_AFTER, &line(3), false);
        assert_eq!(read("lobby.log"), "line 002\nline 003\n");

        // The process ends; another adds to the file it finds and counts
        // what is in it.
        log.flush();
        drop(log);
        std::fs::write(logs.join("srp.db"), "not a log").unwrap();
        let mut log = ServerLog::new(&logs, "lobby", 20, 3);
        for n in 4..9 {
            log.write(at, &line(n), true);
        }
        assert_eq!(read("lobby.log"), "line 008\n");
        assert_eq!(read("lobby.log.1"), "line 006\nline 007\n");
        assert_eq!(read("lobby.log.2"), "line 004\nline 005\n");
        assert_eq!(
            names(&logs),
            ["lobby.log", "lobby.log.1", "lobby.log.2", "srp.db"]
        );

        // A line longer than the cap still goes in, alone in its file.
        let long = "x".repeat(30);
        log.write(at, &long, true);
        log.write(at, &line(9), true);
        assert_eq!(read("lobby.log.1"), format!("{long}\n"));
        assert_eq!(read("lobby.log"), "line 009\n");
        assert_eq!(names(&logs).len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_directory_that_cannot_be_made_loses_the_file_not_the_logger() {
        let dir = temp_dir("blocked");
        let blocked = dir.join("file");
        std::fs::write(&blocked, "in the way").unwrap();
        let mut log = ServerLog::new(&blocked.join("logs"), "match", 20, 3);
        log.write(Duration::ZERO, "lost", true);
        log.write(Duration::ZERO, "lost too", true);
        assert!(log.open.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
