//! CPU priorities: running matches before loads (item C1 of the memory/CPU study).
//!
//! A match child's ticks are due every 50 ms; a level load, a pre-warm, a top-up, the base's start-up and a child's own
//! creation are not. On a small server (one core) such work beside running matches made ticks late. So loads run at
//! a nice value [`LOAD_NICE_STEP`] above the world host's own, and running matches at its own.
//!
//! Linux keeps a nice value per thread; fork() and a new thread take the creating thread's. Every match child is a
//! fork of its zygote's world thread, and every zygote a fork of the base's: a nice value set on those threads reaches
//! every match. Going back down (10 -> 0) needs CAP_SYS_NICE or an RLIMIT_NICE of at least 20 - nice (`can_nice` in
//! the kernel); without them only a raise is allowed. [`base_start`] probes this on a scratch thread and picks:
//!
//! * **full** (the process may go back down): the base process from its first thread on, so its start-up, the
//!   zygotes forked from it (level load, pre-warm, top-ups) and each match child's creation run at nice + 10; a child
//!   sets all its threads back to the base's nice right before it sends Ready ([`match_ready`]).
//! * **helpers** (it may not): the world threads stay at the base's nice (every match descends from them); only the
//!   threads that no match descends from go to nice + 10: the exe threads the base starts (its engine workers, the
//!   game-creation thread) and the `:hdd` / `:resources manager` threads a zygote starts again after its fork. A
//!   match child's own threads stay at its nice.
//!
//! Scheduling never changes what the exe computes. `HOST_PRIORITY=0` (diagnosis, for A/B runs) leaves every nice
//! value as it was.

use crate::hlog;
use std::sync::atomic::{AtomicI32, AtomicU8, Ordering};

/// How much nicer a load runs than the world host's own nice value.
pub const LOAD_NICE_STEP: i32 = 10;

const MODE_OFF: u8 = 0;
const MODE_FULL: u8 = 1;
const MODE_HELPERS: u8 = 2;

static MODE: AtomicU8 = AtomicU8::new(MODE_OFF);
/// The base process's nice value at its start (what running matches use).
static BASE_NICE: AtomicI32 = AtomicI32::new(0);
/// The nice value of loads (BASE_NICE + LOAD_NICE_STEP, at most 19).
static LOAD_NICE: AtomicI32 = AtomicI32::new(0);
/// Mode helpers: exe threads started from now on in this process take LOAD_NICE (off in a match child).
static HELPERS_NICED: AtomicU8 = AtomicU8::new(0);

fn tid() -> u32 {
    crate::teb::gettid() as u32
}

/// A thread's nice value (None when it cannot be read).
pub fn thread_nice(tid: u32) -> Option<i32> {
    unsafe {
        *libc::__errno_location() = 0;
        let r = libc::getpriority(libc::PRIO_PROCESS, tid);
        (r != -1 || *libc::__errno_location() == 0).then_some(r)
    }
}

/// Sets one thread's nice value (Linux: PRIO_PROCESS with a thread id acts on that thread only).
pub fn set_thread_nice(tid: u32, nice: i32) -> Result<(), std::io::Error> {
    if unsafe { libc::setpriority(libc::PRIO_PROCESS, tid, nice) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// RLIMIT_NICE (soft, hard): a thread may lower its nice value down to 20 - soft.
pub fn rlimit_nice() -> (u64, u64) {
    let mut r = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    unsafe { libc::getrlimit(libc::RLIMIT_NICE, &mut r) };
    (r.rlim_cur, r.rlim_max)
}

/// Whether this process holds CAP_SYS_NICE (bit 23 of CapEff in /proc/self/status; false when unreadable).
pub fn cap_sys_nice() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("CapEff:")).and_then(|l| u64::from_str_radix(l[7..].trim(), 16).ok()))
        .is_some_and(|c| c & (1 << 23) != 0)
}

/// Whether a thread at `from` may go to `load` and back: tried on a scratch thread, which then ends (its nice value
/// reaches no other thread). Returns (raise allowed, back down allowed).
pub fn probe(from: i32, load: i32) -> (bool, bool) {
    std::thread::spawn(move || {
        let me = unsafe { libc::syscall(libc::SYS_gettid) } as u32;
        if set_thread_nice(me, load).is_err() {
            return (false, false);
        }
        (true, set_thread_nice(me, from).is_ok())
    })
    .join()
    .unwrap_or((false, false))
}

/// The base process, on its first thread before it starts any other: picks the mode (logged once; the zygotes and
/// match children inherit it).
pub fn base_start() {
    if std::env::var("HOST_PRIORITY").is_ok_and(|v| v == "0") {
        hlog!("priority: off (diagnosis HOST_PRIORITY=0): loads and matches at the same nice value");
        return;
    }
    let me = tid();
    let base = thread_nice(me).unwrap_or(0);
    let load = (base + LOAD_NICE_STEP).min(19);
    BASE_NICE.store(base, Ordering::Relaxed);
    LOAD_NICE.store(load, Ordering::Relaxed);
    let (lim_cur, lim_max) = rlimit_nice();
    let cap = cap_sys_nice();
    let why = format!("RLIMIT_NICE {lim_cur}/{lim_max}, CAP_SYS_NICE {}", if cap { "yes" } else { "no" });
    if load == base {
        hlog!("priority: off: the world host already runs at nice {base} ({why})");
        return;
    }
    let (up, down) = probe(base, load);
    if !up {
        hlog!("priority: off: nice {base} -> {load} refused ({why})");
        return;
    }
    if down {
        match set_thread_nice(me, load) {
            Ok(()) => {
                MODE.store(MODE_FULL, Ordering::Relaxed);
                hlog!(
                    "priority: full: start-up, level loads, pre-warms, top-ups and each match's creation at nice {load}; a match \
                     goes back to nice {base} at Ready ({why}: nice {load} -> {base} allowed)"
                );
            }
            Err(e) => hlog!("priority: off: nice {base} -> {load} on the base's thread: {e} ({why})"),
        }
    } else {
        MODE.store(MODE_HELPERS, Ordering::Relaxed);
        HELPERS_NICED.store(1, Ordering::Relaxed);
        hlog!(
            "priority: helpers: the base's exe threads and a zygote's :hdd / :resources manager threads at nice {load}; world \
             threads and matches at nice {base} ({why}: nice {load} -> {base} refused, so a forked match could not go back). {HOW_TO_FULL}"
        );
    }
}

/// How an operator gives the world host mode full (docs/guide-server.md, "CPU priority").
pub const HOW_TO_FULL: &str = "For mode full give srp RLIMIT_NICE 20: `LimitNICE=+0` in its systemd unit, `<user> - nice 0` in \
     /etc/security/limits.conf, or start it under `prlimit --nice=20:20` (docs/guide-server.md, CPU priority)";

/// The mode the base will pick, as the front sees it at its start (the base inherits the front's nice value and
/// limits): one line in front.log, so the operator finds it where the world host starts.
pub fn front_note() {
    if std::env::var("HOST_PRIORITY").is_ok_and(|v| v == "0") {
        hlog!("front: priority: off (diagnosis HOST_PRIORITY=0)");
        return;
    }
    let base = thread_nice(tid()).unwrap_or(0);
    let load = (base + LOAD_NICE_STEP).min(19);
    let (lim_cur, lim_max) = rlimit_nice();
    let cap = cap_sys_nice();
    let why = format!("nice {base}, RLIMIT_NICE {lim_cur}/{lim_max}, CAP_SYS_NICE {}", if cap { "yes" } else { "no" });
    let (up, down) = if load == base { (false, false) } else { probe(base, load) };
    let mode = match (up, down) {
        (true, true) => "full: loads and a match's creation at nice +10, running matches at the world host's own nice value".to_string(),
        (true, false) => format!("helpers: only the game's helper threads of the base and the loaded maps at nice +10 (a match could not go back). {HOW_TO_FULL}"),
        _ => "off: nice +10 not possible".to_string(),
    };
    hlog!("front: priority: {mode} ({why}; the base process decides and logs it again)");
}

/// A thread the host starts for exe code (CreateThread, a thread started again after a fork, the game-creation
/// thread), on that thread: mode helpers, outside a match child, takes the load nice value.
pub fn exe_thread_started(what: &str) {
    if HELPERS_NICED.load(Ordering::Relaxed) == 0 {
        return;
    }
    let load = LOAD_NICE.load(Ordering::Relaxed);
    match set_thread_nice(tid(), load) {
        Ok(()) => hlog!("priority: thread {} ({what}) at nice {load}", tid()),
        Err(e) => hlog!("priority: thread {} ({what}): nice {load}: {e}", tid()),
    }
}

/// In a match child right after its fork: the threads it starts keep its world thread's nice value.
pub fn after_fork_match() {
    HELPERS_NICED.store(0, Ordering::Relaxed);
}

/// In a match child right before it sends Ready: mode full sets every thread of the process back to the base's
/// nice value (the restarted engine threads included). Logged.
pub fn match_ready() {
    if MODE.load(Ordering::Relaxed) != MODE_FULL {
        return;
    }
    let base = BASE_NICE.load(Ordering::Relaxed);
    let (mut ok, mut failed) = (0u32, Vec::new());
    if let Ok(rd) = std::fs::read_dir("/proc/self/task") {
        for t in rd.flatten() {
            let Some(id) = t.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
            match set_thread_nice(id, base) {
                Ok(()) => ok += 1,
                Err(e) => failed.push(format!("{id}: {e}")),
            }
        }
    }
    hlog!(
        "priority: match ready: {ok} thread(s) back to nice {base}{}",
        if failed.is_empty() { String::new() } else { format!("; refused: {}", failed.join(", ")) }
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kernel's rule (`can_nice`): going down to `nice` needs 20 - nice <= RLIMIT_NICE or CAP_SYS_NICE; going up is
    /// always allowed. The probe must agree with it on this machine (whatever its limits are).
    #[test]
    fn the_probe_follows_the_kernel_rule_for_going_back_down() {
        let me = unsafe { libc::syscall(libc::SYS_gettid) } as u32;
        let base = thread_nice(me).unwrap();
        let load = (base + LOAD_NICE_STEP).min(19);
        let (cur, max) = rlimit_nice();
        let cap = cap_sys_nice();
        let (up, down) = probe(base, load);
        let expect_down = (20 - base) as u64 <= cur || cap;
        println!("PRIORITY PROBE: nice {base} -> {load}: up {up}, down {down}; RLIMIT_NICE {cur}/{max}, CAP_SYS_NICE {cap}; rule says down {expect_down}");
        assert!(up || load == base, "a raise is always allowed");
        assert_eq!(down, expect_down || load == base);
        // the probe's thread ended: this thread kept its value
        assert_eq!(thread_nice(me), Some(base));
    }

    #[test]
    fn a_new_thread_takes_its_creators_nice_value() {
        // what makes a forked match inherit its zygote's world thread's value (fork copies the calling thread the same way)
        let (load, child) = std::thread::spawn(|| {
            let me = unsafe { libc::syscall(libc::SYS_gettid) } as u32;
            let base = thread_nice(me).unwrap();
            let load = (base + 3).min(19);
            set_thread_nice(me, load).unwrap();
            let child = std::thread::spawn(|| thread_nice(unsafe { libc::syscall(libc::SYS_gettid) } as u32)).join().unwrap();
            (load, child)
        })
        .join()
        .unwrap();
        assert_eq!(child, Some(load));
    }
}
