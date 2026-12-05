//! [builder profile] Where a grid build's flights go, for the builder's profile (`SRP_GRID_PROFILE=<dir>`). Off by default; on,
//! it reads clocks and writes files in `<dir>` and nothing else: no grid, key, memo entry or stat reads it, so a build's files are
//! the same with it on or off.
//!
//! Four records:
//! - [`Counts`]: per `parallel` call ([`super::controlled::parallel`], the build-time table's `site` lines), the flights' phases
//!   (run-ups, flights by gait) and the work an exact cut would skip (a world-height neighbour's run-up, the press's own; a
//!   climb's height neighbour, the press's own flight; the sprint variants flown after one failed where only "all land" is read);
//! - `scans.tsv`: one row per press scan ([`super::WalkGrid::scan_press_with`]): its take-off, top, way and aim, its flights by
//!   step, and each scored press's gait, lead and neighbour bits;
//! - `jobs.tsv` and `memo.tsv`: each `parallel` job's nanoseconds, and each memo job's key without the map's global part and its
//!   result's digest (two maps' builds compared job by job);
//! - `links.tsv`: the built grid's off-mesh links.

use std::cell::{Cell, RefCell};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// The profile's folder, `SRP_GRID_PROFILE` (none: the profile is off).
pub fn dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::var_os("SRP_GRID_PROFILE").filter(|v| !v.is_empty()).map(PathBuf::from)?;
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    })
    .as_deref()
}

/// Whether the profile is on.
#[inline]
pub fn on() -> bool {
    dir().is_some()
}

/// [`played_run_up`](crate::motion::flights)'s walk-up length played on its flat world (`walk_up_length`).
pub const WALK_UP_LENGTH: usize = 0;
/// A run-up played (`played_run_up`, its walk-up length's play included).
pub const RUN_UP: usize = 1;
/// … of them, run-ups that ended nowhere (None).
pub const RUN_UP_NONE: usize = 2;
/// A jump flown from the press (the air steps and the ground steps; per sprint variant), the run-up not included.
pub const FLY: usize = 3;
/// … of them, a sprint variant's.
pub const FLY_SPRINT: usize = 4;
/// A sprint climb (its run-up included).
pub const CLIMB: usize = 5;
/// The run-up of a world-height neighbour of a jump (`dy` != 0, not a climb): the press's own run-up again (the height enters
/// only the flight).
pub const DY_RUN_UP: usize = 6;
/// A world-height neighbour of a sprint climb: the press's own flight again (a climb reads no height offset).
pub const DY_CLIMB: usize = 7;
/// Sprint variants after the first that failed, where only "every variant lands" is read (a scan's neighbours; n only): what
/// `motion::flights::exact_cuts` does not fly (the same count with the cuts on or off).
pub const SPRINT_AFTER_FAIL: usize = 8;
/// A press scan ([`super::WalkGrid::scan_press_with`]).
pub const SCAN: usize = 9;
/// A scan's step-1 calls (each press at itself; n = presses, ns their flights).
pub const SCAN_STEP1: usize = 10;
/// A scan's step-3 neighbours flown (n = neighbours, ns their flights).
pub const SCAN_STEP3: usize = 11;
/// A scan's step-3 neighbours read from step 1 (n only).
pub const SCAN_STEP3_REUSED: usize = 12;
/// The fastest kit's flights of scored presses (`WalkGrid::fly_fast`).
pub const FAST: usize = 13;
/// Sprint variants after the first that failed in the fastest kit's flights (n only), as [`SPRINT_AFTER_FAIL`].
pub const FAST_AFTER_FAIL: usize = 14;
/// [builder cuts] A run-up given again from this thread's kept ones (`motion::flights::exact_cuts`; n only).
pub const RUN_UP_KEPT: usize = 15;
/// [builder cuts] A walk-up length given again (n only).
pub const WALK_UP_KEPT: usize = 16;
/// [builder cuts] A climb given again (n only).
pub const CLIMB_KEPT: usize = 17;
/// [run-up bound] Run-ups played (not kept) by how they ended (`motion::flights::played_run_up_at`; n only): at the press point …
pub const RUN_UP_OK: usize = 18;
/// … no rest in the rest phase's steps …
pub const RUN_UP_NO_REST: usize = 19;
/// … rested and walked up, but more than 0.1 m across from the press point …
pub const RUN_UP_OFF_ACROSS: usize = 20;
/// … within it across but more than 0.35 m in height …
pub const RUN_UP_OFF_HEIGHT: usize = 21;
/// … at it, but in a jump or off the ground.
pub const RUN_UP_OFF_GROUND: usize = 22;
/// [builder cuts 2] Flight steps before a take-off given again from this thread's kept prefixes (`motion::flights::prefix_cuts`;
/// n = steps).
pub const PREFIX_KEPT: usize = 23;
/// [builder cuts 3] Step-3 neighbours of a beaten press not flown (`grid::rim::score_bound`; n only).
pub const SCORE_BOUND_SKIPPED: usize = 24;
pub const N: usize = 25;

/// The counters' names in the table, in index order.
pub const NAMES: [&str; N] = [
    "walk_up_length",
    "run_up",
    "run_up_none",
    "fly",
    "fly_sprint",
    "climb",
    "dy_run_up",
    "dy_climb",
    "sprint_after_fail",
    "scan",
    "scan_step1",
    "scan_step3",
    "scan_step3_reused",
    "fast",
    "fast_after_fail",
    "run_up_kept",
    "walk_up_kept",
    "climb_kept",
    "run_up_ok",
    "run_up_no_rest",
    "run_up_off_across",
    "run_up_off_height",
    "run_up_off_ground",
    "prefix_kept",
    "score_bound_skipped",
];

/// Counts and nanoseconds by counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub n: [u64; N],
    pub ns: [u64; N],
}

impl Counts {
    pub fn merge(&mut self, o: &Counts) {
        for i in 0..N {
            self.n[i] += o.n[i];
            self.ns[i] += o.ns[i];
        }
    }

    pub fn is_empty(&self) -> bool {
        self.n.iter().all(|&n| n == 0)
    }

    /// One line: each counter with a count, as `name n/s`.
    pub fn line(&self) -> String {
        let mut out = String::new();
        for i in 0..N {
            if self.n[i] > 0 {
                if !out.is_empty() {
                    out.push_str(" | ");
                }
                out.push_str(&format!("{} {} {:.2}s", NAMES[i], self.n[i], self.ns[i] as f64 * 1e-9));
            }
        }
        out
    }
}

thread_local! {
    static COUNTS: RefCell<Counts> = RefCell::new(Counts::default());
    /// This thread's current job: the `parallel` call's number and the item's index.
    static JOB: Cell<(u64, u64)> = const { Cell::new((u64::MAX, u64::MAX)) };
    /// Rows written on this thread not yet given to their file: (file, row).
    static ROWS: RefCell<Vec<(&'static str, String)>> = const { RefCell::new(Vec::new()) };
}

/// Adds `n` to the counter `what` with `ns` nanoseconds.
#[inline]
pub fn add(what: usize, n: u64, ns: u64) {
    COUNTS.with(|c| {
        let mut c = c.borrow_mut();
        c.n[what] += n;
        c.ns[what] += ns;
    });
}

/// `f`'s call counted under `what` with its nanoseconds; with the profile off, `f`.
#[inline]
pub fn time<R>(what: usize, f: impl FnOnce() -> R) -> R {
    if !on() {
        return f();
    }
    let began = Instant::now();
    let r = f();
    add(what, 1, nanos(began));
    r
}

/// Nanoseconds since `began`.
#[inline]
pub fn nanos(began: Instant) -> u64 {
    u64::try_from(began.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

/// This thread's counts since the last take, as they are.
pub fn snapshot() -> Counts {
    COUNTS.with(|c| *c.borrow())
}

/// This thread's counts since the last take, zeroed.
pub fn take() -> Counts {
    COUNTS.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// Adds `c` to this thread's counts (a nested `parallel` call's, given to the job that made it).
pub fn give(c: &Counts) {
    COUNTS.with(|t| t.borrow_mut().merge(c));
}

/// A new `parallel` call's number.
pub fn next_call() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Relaxed)
}

thread_local! {
    /// The number of the last `parallel` call made on this thread.
    static LAST_CALL: Cell<u64> = const { Cell::new(u64::MAX) };
}

/// The number of the last `parallel` call made on this thread.
pub fn last_call() -> u64 {
    LAST_CALL.with(Cell::get)
}

/// Notes `call` as this thread's last `parallel` call.
pub fn set_last_call(call: u64) {
    LAST_CALL.with(|c| c.set(call));
}

/// The job running on this thread (call, index).
pub fn job() -> (u64, u64) {
    JOB.with(Cell::get)
}

/// Sets the job running on this thread; gives back the one before.
pub fn set_job(j: (u64, u64)) -> (u64, u64) {
    JOB.with(|c| c.replace(j))
}

/// A row for `file` (`<dir>/<file>.tsv`), kept on this thread until [`flush`].
pub fn row(file: &'static str, row: String) {
    let full = ROWS.with(|r| {
        let mut r = r.borrow_mut();
        r.push((file, row));
        r.len() >= 4096
    });
    if full {
        flush();
    }
}

/// The open files, each by its name.
type Files = Vec<(&'static str, std::io::BufWriter<std::fs::File>)>;

/// The files' writers, by name.
fn files() -> &'static Mutex<Files> {
    static FILES: OnceLock<Mutex<Files>> = OnceLock::new();
    FILES.get_or_init(|| Mutex::new(Vec::new()))
}

/// The headers of the files ([`row`]).
fn header(file: &str) -> &'static str {
    match file {
        "scans" => "call\tjob\tax\tay\taz\tbx\tby\tbz\twx\twz\taim_side\taim_turn\tpresses\tlanded\tstep1_flights\tstep3_flown\tstep3_reused\tstep3_flights\tmade\tothers\tns\tscored",
        "jobs" => "call\tjob\tns",
        "calls" => "call\tplace\tmemo_site\titems\tthreads\twall_ns",
        "memo" => "call\tsite\tjob\tkey\tout\tbytes",
        "links" => "fx\tfy\tfz\ttx\tty\ttz\tpress\tshare\taim",
        "runups" => "end\tmoving\trest_steps\trest_dy\tend_dy\tend_across",
        _ => "",
    }
}

/// Writes this thread's rows to their files.
pub fn flush() {
    let rows = ROWS.with(|r| std::mem::take(&mut *r.borrow_mut()));
    if rows.is_empty() {
        return;
    }
    let Some(dir) = dir() else { return };
    let mut files = files().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for (file, row) in rows {
        let at = match files.iter().position(|(f, _)| *f == file) {
            Some(at) => at,
            None => {
                let path = dir.join(format!("{file}.tsv"));
                let fresh = !path.exists();
                let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) else { continue };
                let mut w = std::io::BufWriter::with_capacity(1 << 20, f);
                if fresh {
                    let _ = writeln!(w, "{}", header(file));
                }
                files.push((file, w));
                files.len() - 1
            }
        };
        let _ = writeln!(files[at].1, "{row}");
    }
}

/// Writes every file out (the build's end).
pub fn finish() {
    flush();
    let mut files = files().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for (_, w) in files.iter_mut() {
        let _ = w.flush();
    }
}

thread_local! {
    /// The memo site whose jobs run next on this thread ([`super::memo::Memo::run`]), for the `parallel` call's row.
    static MEMO_SITE: Cell<&'static str> = const { Cell::new("") };
}

/// Names the memo site of the `parallel` calls made on this thread until the next call of this.
pub fn set_memo_site(site: &'static str) {
    MEMO_SITE.with(|c| c.set(site));
}

pub fn memo_site() -> &'static str {
    MEMO_SITE.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_merge_and_print_only_what_counted() {
        let mut a = Counts::default();
        a.n[FLY] = 2;
        a.ns[FLY] = 3_000_000_000;
        let mut b = Counts::default();
        b.n[FLY] = 1;
        b.n[DY_CLIMB] = 4;
        a.merge(&b);
        assert_eq!(a.n[FLY], 3);
        assert_eq!(a.line(), "fly 3 3.00s | dy_climb 4 0.00s");
        assert!(Counts::default().is_empty() && !a.is_empty());
        assert_eq!(NAMES.len(), N);
    }

    #[test]
    fn a_threads_counts_are_taken_once() {
        let _ = take();
        add(SCAN, 1, 5);
        give(&Counts { n: [1; N], ns: [0; N] });
        let c = take();
        assert_eq!((c.n[SCAN], c.ns[SCAN], c.n[FLY]), (2, 5, 1));
        assert!(take().is_empty());
    }
}
