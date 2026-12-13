//! HOST_STEP_SPLIT=1 (diagnosis only, measurements M7 and M9b): where a match child's CPU goes per step.
//!
//! The world thread's CPU time (CLOCK_THREAD_CPUTIME_ID: user + system of that thread) is read at fixed points of the
//! host loop and of a step and charged to the phase that just ran ([`lap`]): reading the frame, the DF's inputs (the
//! exe's DF reader, enter / leave, change_input), `move` 0x2002F6610, retiring render commands, the vitals, the kill
//! log, the results and statistics, the tick hashes, the late-load check, captures, the host bots, the sends and the
//! ticks.tsv line. Per DF step every phase's time is kept, so the end gives totals, p50 and p99. The busy wall time of a
//! step (from the frame's arrival to the end of its handling) against its CPU time shows time spent waiting for a core.
//!
//! World steps per `move` (M9b): from the first DF on, an execution breakpoint at the world step 0x2002F3780 (called
//! by the step loop 0x2002F3E40 under `move`) counts its calls; per DF the calls are set against the number of
//! distinct input times of the DF off the tick grid (each makes the loop stop once more). The breakpoint needs a free
//! debug register (four per thread: the kill log takes one, the host bots' assert counters two, a PvE match with host
//! bots one more): when none is free the line says so. Each call costs one trap, charged to `move`.
//!
//! At the end also every thread's user and system time (/proc/self/task/*/stat). Only reads and timing: no exe byte
//! changes. Lines: `STEPSPLIT [end] ...`.

use crate::hlog;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);

pub fn init_from_env() -> bool {
    let on = std::env::var("HOST_STEP_SPLIT").is_ok_and(|v| v == "1");
    ON.store(on, Ordering::Relaxed);
    on
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The phases of one pass of a match child's loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    FrameRead = 0,
    DfInputs,
    Move,
    Retire,
    Vitals,
    Kills,
    Results,
    TickHash,
    LateCheck,
    Captures,
    Bots,
    Send,
    TicksTsv,
    Other,
}

const PHASES: usize = 14;
const NAMES: [&str; PHASES] = ["frame_read", "df_inputs", "move", "retire", "vitals", "kills", "results", "tick_hash", "late_check", "captures", "bots", "send", "ticks_tsv", "other"];

/// The world step 0x2002F3780 (step loop 0x2002F3E40 -> world step).
pub const WORLD_STEP: u64 = 0x2_002F_3780;
static WORLD_STEPS: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct State {
    last: u64,
    tick_ms: u32,
    /// this pass, per phase (ns)
    cur: [u64; PHASES],
    /// per DF step, per phase (ns)
    per_step: Vec<[u32; PHASES]>,
    busy_wall: Vec<u32>,
    busy_from: Option<Instant>,
    /// other frames (not DF): totals per phase
    other_frames: u64,
    other_total: [u64; PHASES],
    /// world steps: armed?, calls at the move's start, moves, calls, off-grid times, histogram of calls - 1 - off-grid
    armed: Option<bool>,
    calls0: u64,
    offgrid_now: Vec<u32>,
    moves: u64,
    calls: u64,
    offgrid: u64,
    extra: std::collections::BTreeMap<i64, u64>,
    fds: Vec<i32>,
}

thread_local! {
    static ST: RefCell<State> = RefCell::new(State::default());
}

fn thread_cpu_ns() -> u64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// The match's tick (the grid inputs off which make extra world steps).
pub fn set_tick_ms(ms: u32) {
    if on() {
        ST.with(|s| s.borrow_mut().tick_ms = ms.max(1));
    }
}

/// Charges the world thread's CPU since the last lap to `p`.
pub fn lap(p: Phase) {
    if !on() {
        return;
    }
    let now = thread_cpu_ns();
    ST.with(|s| {
        let mut s = s.borrow_mut();
        if s.last != 0 {
            let d = now.saturating_sub(s.last);
            s.cur[p as usize] += d;
        }
        s.last = now;
        if p == Phase::FrameRead {
            s.busy_from = Some(Instant::now());
        }
    });
}

/// Breakpoint handler part (signal context): true when the trapped address is the world step.
pub fn on_hit(rip: u64) -> bool {
    if rip != WORLD_STEP {
        return false;
    }
    WORLD_STEPS.fetch_add(1, Ordering::Relaxed);
    true
}

/// One input time of the DF being read (`t`: the input's own time).
pub fn note_input_time(t: u32) {
    if !on() {
        return;
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let g = s.tick_ms.max(1);
        if !t.is_multiple_of(g) && !s.offgrid_now.contains(&t) {
            s.offgrid_now.push(t);
        }
    });
}

/// Right before `move`: arms the world-step breakpoint at the first DF, notes the call count.
pub fn move_begin() {
    if !on() {
        return;
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        if s.armed.is_none() {
            let fds = crate::bp::open_exec(&[WORLD_STEP], "world-step counting breakpoints (HOST_STEP_SPLIT)");
            let threads = std::fs::read_dir("/proc/self/task").map(|d| d.count()).unwrap_or(0);
            s.armed = Some(!fds.is_empty());
            if fds.len() < threads {
                hlog!("STEPSPLIT world-step breakpoint on {} of {threads} threads (no free debug register on the others)", fds.len());
            }
            s.fds = fds;
        }
        s.calls0 = WORLD_STEPS.load(Ordering::Relaxed);
    });
}

/// Right after `move`: the calls it made against the DF's off-grid input times.
pub fn move_end() {
    if !on() {
        return;
    }
    let now = WORLD_STEPS.load(Ordering::Relaxed);
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let off = s.offgrid_now.len() as u64;
        s.offgrid_now.clear();
        if s.armed != Some(true) {
            return;
        }
        let c = now - s.calls0;
        s.moves += 1;
        s.calls += c;
        s.offgrid += off;
        *s.extra.entry(c as i64 - 1 - off as i64).or_default() += 1;
    });
}

/// The end of one pass of the loop (`df`: it handled a DF).
pub fn end_pass(df: bool) {
    if !on() {
        return;
    }
    lap(Phase::Other);
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let cur = std::mem::take(&mut s.cur);
        if df {
            let mut row = [0u32; PHASES];
            for (r, c) in row.iter_mut().zip(cur.iter()) {
                *r = (*c).min(u64::from(u32::MAX)) as u32;
            }
            s.per_step.push(row);
            if let Some(b) = s.busy_from.take() {
                s.busy_wall.push(b.elapsed().as_nanos().min(u128::from(u32::MAX)) as u32);
            }
        } else {
            s.other_frames += 1;
            for (o, c) in s.other_total.iter_mut().zip(cur.iter()) {
                *o += c;
            }
            s.busy_from = None;
        }
    });
}

/// p50, p99 and max of `v` (sorted in place), in the values' unit.
pub fn percentiles(v: &mut [u32]) -> (u32, u32, u32) {
    if v.is_empty() {
        return (0, 0, 0);
    }
    v.sort_unstable();
    let at = |q: usize| v[((v.len() - 1) * q).div_ceil(100)];
    (at(50), at(99), v[v.len() - 1])
}

/// Every thread's (tid, name, user s, system s) and the process's, from /proc/self/task/*/stat.
fn thread_times() -> Vec<(String, String, f64, f64)> {
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/proc/self/task") {
        for t in rd.flatten() {
            let id = t.file_name().to_string_lossy().to_string();
            let Ok(st) = std::fs::read_to_string(t.path().join("stat")) else { continue };
            // "tid (comm) state ..."; utime and stime are fields 14 and 15
            let (Some(a), Some(b)) = (st.find('('), st.rfind(')')) else { continue };
            let f: Vec<&str> = st[b + 2..].split_whitespace().collect();
            let num = |i: usize| f.get(i).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) / hz;
            v.push((id, st[a + 1..b].to_string(), num(11), num(12)));
        }
    }
    v
}

/// The `STEPSPLIT [label] ...` lines.
pub fn report(label: &str) {
    if !on() {
        return;
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        for fd in std::mem::take(&mut s.fds) {
            unsafe { libc::close(fd) };
        }
        let n = s.per_step.len();
        let mut totals = [0u64; PHASES];
        for row in &s.per_step {
            for (t, r) in totals.iter_mut().zip(row.iter()) {
                *t += u64::from(*r);
            }
        }
        let sum: u64 = totals.iter().sum();
        let mut parts = Vec::new();
        for (p, name) in NAMES.iter().enumerate() {
            let mut col: Vec<u32> = s.per_step.iter().map(|r| r[p]).collect();
            let (p50, p99, max) = percentiles(&mut col);
            parts.push(format!(
                "{name} {:.1} ms ({:.1} %, p50 {:.1} us, p99 {:.1} us, max {:.1} us)",
                totals[p] as f64 / 1e6,
                if sum > 0 { totals[p] as f64 * 100.0 / sum as f64 } else { 0.0 },
                f64::from(p50) / 1e3,
                f64::from(p99) / 1e3,
                f64::from(max) / 1e3
            ));
        }
        hlog!("STEPSPLIT [{label}] {n} DF passes, world thread CPU {:.1} ms; per phase: {}", sum as f64 / 1e6, parts.join("; "));
        let mut per: Vec<u32> = s.per_step.iter().map(|r| r.iter().map(|&x| u64::from(x)).sum::<u64>().min(u64::from(u32::MAX)) as u32).collect();
        let (c50, c99, cmax) = percentiles(&mut per);
        let mut wall = std::mem::take(&mut s.busy_wall);
        let (w50, w99, wmax) = percentiles(&mut wall);
        hlog!(
            "STEPSPLIT [{label}] per DF pass: CPU p50 {:.1} us, p99 {:.1} us, max {:.1} us; busy wall (frame arrived -> handled) p50 {:.1} us, p99 {:.1} us, max {:.1} us; {} other frames, {:.1} ms CPU",
            f64::from(c50) / 1e3,
            f64::from(c99) / 1e3,
            f64::from(cmax) / 1e3,
            f64::from(w50) / 1e3,
            f64::from(w99) / 1e3,
            f64::from(wmax) / 1e3,
            s.other_frames,
            s.other_total.iter().sum::<u64>() as f64 / 1e6
        );
        match s.armed {
            Some(true) => {
                let hist: Vec<String> = s.extra.iter().map(|(k, v)| format!("{k:+}:{v}")).collect();
                hlog!(
                    "STEPSPLIT [{label}] world steps 0x2002F3780: {} calls in {} moves ({:.3} per move); off-grid input times {} (tick {} ms); calls - 1 - off-grid per move: {}",
                    s.calls,
                    s.moves,
                    if s.moves > 0 { s.calls as f64 / s.moves as f64 } else { 0.0 },
                    s.offgrid,
                    s.tick_ms,
                    hist.join(" ")
                );
            }
            Some(false) => hlog!("STEPSPLIT [{label}] world steps: not counted (no debug register free for the breakpoint)"),
            None => hlog!("STEPSPLIT [{label}] world steps: no move ran"),
        }
        let tt = thread_times();
        let (u, y): (f64, f64) = tt.iter().fold((0.0, 0.0), |a, t| (a.0 + t.2, a.1 + t.3));
        let list: Vec<String> = tt.iter().map(|(id, name, u, y)| format!("{id} {name}: user {u:.2} s, system {y:.2} s")).collect();
        hlog!("STEPSPLIT [{label}] threads (user / system): {}; all threads user {u:.2} s, system {y:.2} s", list.join("; "));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_take_the_upper_rank_and_the_maximum() {
        let mut v: Vec<u32> = (1..=100).rev().collect();
        assert_eq!(percentiles(&mut v), (51, 100, 100));
        assert_eq!(percentiles(&mut [7]), (7, 7, 7));
        assert_eq!(percentiles(&mut []), (0, 0, 0));
    }

    #[test]
    fn the_phase_names_match_the_phases() {
        assert_eq!(NAMES[Phase::Move as usize], "move");
        assert_eq!(NAMES[Phase::Other as usize], "other");
        assert_eq!(Phase::Other as usize + 1, PHASES);
    }
}
