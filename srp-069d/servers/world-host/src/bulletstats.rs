//! HOST_BULLET_STATS=1 (diagnosis only, measurement M5): what a match's Bullet physics world allocates, and how much
//! of its two pools a match uses.
//!
//! Bullet's aligned allocation 0x20065B160 calls the global hook [0x200AA36C0] (its only caller, 0x20065B17A); every
//! physics world init 0x2005E5BD0 points the hook at 0x2005E5280 again (0x2005E5C0A), so the host cannot replace it.
//! Instead, during a match's creation (from right before the match cook to Ready) an execution breakpoint at
//! 0x2005E5280 counts every call: at that entry RCX = size + 8 + alignment - 1 and RBX = the alignment (0x20065B16A /
//! 0x20065B16D..0x20065B177), [RSP] = 0x20065B180, the allocation's caller at [RSP + 0x30] and the caller's RBX at
//! [RSP + 0x38] (the wrapper saves RBX at its entry +8, pushes RDI and reserves 0x20). Allocations of 4 kB or more are
//! kept with size and caller.
//!
//! The pools: the pool constructor 0x200666C10 (this, element size, count) stores the element size at +0 and the count
//! at +4 before its allocation (returns to 0x200666C35), then the free count at +8, the free list at +0x10 and the
//! block at +0x18. A hit from there names the pool object (the constructor's RBX). The collision configuration makes
//! the persistent-manifold pool (4096 x 0x500) and an algorithm pool (4096 x 0x90, then 4096 x 0x110 in the world
//! init). After every step the host reads the free counts of the newest 0x500 and 0x110 pools (two u32 reads) and keeps
//! the lowest. The broadphase constructor 0x20066CC40 allocates its handles (max handles x 0x60) at 0x20066CDCA.
//!
//! Only counters and reads: the breakpoint changes no exe byte, and it is closed before the kill log's breakpoint is
//! armed (debug registers: four per thread). Lines: `BULLET [creation] ...` at Ready, `BULLET [label] ...` pool lines
//! at a match's Ready and end (`run::diag_memory`).

use crate::hlog;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

pub fn init_from_env() -> bool {
    let on = std::env::var("HOST_BULLET_STATS").is_ok_and(|v| v == "1");
    ON.store(on, Ordering::Relaxed);
    on
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The hook target's entry (Bullet's allocation through the physics allocator).
pub const HOOK: u64 = 0x2_005E_5280;
/// Return address of the aligned wrapper's hook call.
const WRAPPER_RET: u64 = 0x2_0065_B180;
/// Return address of the pool constructor's allocation.
const POOL_CTOR_RET: u64 = 0x2_0066_6C35;
/// Return address of the broadphase constructor's handle allocation.
const BROADPHASE_HANDLES_RET: u64 = 0x2_0066_CDCF;
const BIG: u64 = 4096;
const KEEP: usize = 4096;

static HITS: AtomicU64 = AtomicU64::new(0);
static HIT_BYTES: AtomicU64 = AtomicU64::new(0);
static N: AtomicUsize = AtomicUsize::new(0);
static SIZE: [AtomicU64; KEEP] = [const { AtomicU64::new(0) }; KEEP];
static CALLER: [AtomicU64; KEEP] = [const { AtomicU64::new(0) }; KEEP];
/// Pool objects seen (constructor hits), in order.
static POOLS: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static NPOOLS: AtomicUsize = AtomicUsize::new(0);
/// The lowest free count seen after a step: manifold pool, algorithm pool (u32::MAX = none yet).
static LOWEST: [AtomicU32; 2] = [const { AtomicU32::new(u32::MAX) }; 2];
static FDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

/// The requested size of an allocation from the hook's RCX (size + 8 + alignment - 1) and RBX (the alignment).
pub fn requested(rcx: u64, rbx: u64) -> u64 {
    if (1..=4096).contains(&rbx) { rcx.saturating_sub(8 + rbx - 1) } else { rcx }
}

/// Breakpoint handler part (signal context): true when the trapped address is the hook. Atomics only.
pub unsafe fn on_hit(g: &[libc::greg_t], rip: u64) -> bool {
    if rip != HOOK {
        return false;
    }
    unsafe {
        let rsp = g[libc::REG_RSP as usize] as u64;
        let size = requested(g[libc::REG_RCX as usize] as u64, g[libc::REG_RBX as usize] as u64);
        let ret0 = *(rsp as *const u64);
        let (caller, this) = if ret0 == WRAPPER_RET { (*((rsp + 0x30) as *const u64), *((rsp + 0x38) as *const u64)) } else { (ret0, 0) };
        HITS.fetch_add(1, Ordering::Relaxed);
        HIT_BYTES.fetch_add(size, Ordering::Relaxed);
        if caller == POOL_CTOR_RET && this != 0 {
            let i = NPOOLS.fetch_add(1, Ordering::Relaxed);
            if i < POOLS.len() {
                POOLS[i].store(this, Ordering::Relaxed);
            }
        }
        if size >= BIG {
            let i = N.fetch_add(1, Ordering::Relaxed);
            if i < KEEP {
                SIZE[i].store(size, Ordering::Relaxed);
                CALLER[i].store(caller, Ordering::Relaxed);
            }
        }
    }
    true
}

/// Right before a match's creation: the breakpoint on every thread.
pub fn arm_creation() {
    if !on() {
        return;
    }
    *FDS.lock().unwrap() = crate::bp::open_exec(&[HOOK], "Bullet allocation breakpoints (HOST_BULLET_STATS)");
}

/// (element size, count, free count) of a pool object, None unless it reads as a pool.
fn pool(obj: u64) -> Option<(u32, u32, u32)> {
    if obj < 0x10000 {
        return None;
    }
    let r = |o: u64| unsafe { std::ptr::read_volatile((obj + o) as *const u32) };
    let (e, n, f) = (r(0), r(4), r(8));
    (n > 0 && f <= n && e > 0).then_some((e, n, f))
}

/// The newest pool object of element size `elem` that still reads as one.
fn newest_pool(elem: u32) -> Option<u64> {
    let n = NPOOLS.load(Ordering::Relaxed).min(POOLS.len());
    (0..n).rev().map(|i| POOLS[i].load(Ordering::Relaxed)).find(|&o| pool(o).is_some_and(|p| p.0 == elem))
}

/// At Ready: close the breakpoint and log what the creation allocated.
pub fn disarm_creation() {
    if !on() {
        return;
    }
    let fds = std::mem::take(&mut *FDS.lock().unwrap());
    for fd in &fds {
        unsafe { libc::close(*fd) };
    }
    let n = N.load(Ordering::Relaxed);
    let mut by: std::collections::BTreeMap<u64, (u64, u64, u64, u64)> = std::collections::BTreeMap::new();
    for i in 0..n.min(KEEP) {
        let (s, c) = (SIZE[i].load(Ordering::Relaxed), CALLER[i].load(Ordering::Relaxed));
        let e = by.entry(c).or_insert((0, 0, u64::MAX, 0));
        *e = (e.0 + 1, e.1 + s, e.2.min(s), e.3.max(s));
    }
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.1.1));
    let list: Vec<String> = v.iter().map(|(c, (k, t, lo, hi))| format!("{c:#x}: {k} x {lo}..{hi} B = {} kB", t / 1024)).collect();
    hlog!(
        "BULLET [creation] {} allocations, {} kB in all; {n} of 4 kB or more{}: {}",
        HITS.load(Ordering::Relaxed),
        HIT_BYTES.load(Ordering::Relaxed) / 1024,
        if n > KEEP { format!(" ({KEEP} kept)") } else { String::new() },
        if list.is_empty() { "none".into() } else { list.join("; ") }
    );
    let handles: Vec<String> = (0..n.min(KEEP))
        .filter(|&i| CALLER[i].load(Ordering::Relaxed) == BROADPHASE_HANDLES_RET)
        .map(|i| {
            let s = SIZE[i].load(Ordering::Relaxed);
            format!("{} handles ({} kB)", s / 0x60, s / 1024)
        })
        .collect();
    let pools: Vec<String> = (0..NPOOLS.load(Ordering::Relaxed).min(POOLS.len()))
        .map(|i| {
            let o = POOLS[i].load(Ordering::Relaxed);
            match pool(o) {
                Some((e, k, f)) => format!("{o:#x} {k} x {e:#x} (free {f})"),
                None => format!("{o:#x} (no longer a pool)"),
            }
        })
        .collect();
    hlog!(
        "BULLET [creation] broadphase: {}; pools made: {}; breakpoints closed: {}",
        if handles.is_empty() { "no handle allocation seen".into() } else { handles.join(", ") },
        if pools.is_empty() { "none".into() } else { pools.join(", ") },
        fds.len()
    );
}

/// After every step of a match: the two pools' free counts, the lowest kept.
pub fn after_step() {
    if !on() {
        return;
    }
    for (k, elem) in [0x500u32, 0x110].into_iter().enumerate() {
        if let Some(f) = newest_pool(elem).and_then(pool).map(|p| p.2) {
            LOWEST[k].fetch_min(f, Ordering::Relaxed);
        }
    }
}

/// The pool lines (nothing without the switch or outside a match).
pub fn report(label: &str) {
    if !on() || !label.starts_with("child") {
        return;
    }
    let mut parts = Vec::new();
    for (k, (elem, what)) in [(0x500u32, "manifold"), (0x110, "algorithm")].into_iter().enumerate() {
        match newest_pool(elem).and_then(|o| pool(o).map(|p| (o, p))) {
            Some((o, (e, n, f))) => {
                let low = LOWEST[k].load(Ordering::Relaxed);
                parts.push(format!(
                    "{what} pool {o:#x} ({n} x {e:#x}): free now {f}, lowest after a step {}",
                    if low == u32::MAX { "none yet".to_string() } else { format!("{low} (at most {} in use)", n - low) }
                ));
            }
            None => parts.push(format!("{what} pool: not found")),
        }
    }
    hlog!("BULLET [{label}] {}", parts.join("; "));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_requested_size_drops_the_wrappers_header_and_alignment_slack() {
        // 0x20065B16D..: the size passed on = size + 8 + (alignment - 1)
        assert_eq!(requested(0x500 * 4096 + 8 + 15, 16), 0x500 * 4096);
        assert_eq!(requested(0x20 + 8 + 15, 16), 0x20);
        assert_eq!(requested(100, 0), 100, "no alignment in RBX: taken as it is");
    }
}
