//! The never-used tail of a match's two Bullet pools goes back to the system (item R4, on; `HOST_POOL_TRIM=0` turns
//! it off), and its proof switch `HOST_POOL_GUARD=1`.
//!
//! Every match creation makes a persistent-manifold pool (4096 x 0x500, 5 MB) and a collision-algorithm pool (4096 x
//! 0x110, 1.1 MB) and writes every element's free-list link, so all of it is resident. Measured with HOST_BULLET_STATS
//! (M5): at most 38 / 46 elements in use in a PvP match, 115 / 136 in a PvE one.
//!
//! **The pools** (btPoolAllocator: element size +0, count +4, free count +8, free-list head +0x10, block +0x18). The
//! physics world init 0x2005E5BD0 keeps the collision configuration at [W + 0x1C6A8] and the dispatcher at [W +
//! 0x1C6B0]; the dispatcher's algorithm pool (+0xE8) is the configuration's +0x30 and its manifold pool (+0xF0) the
//! configuration's +0x20 (0x2005E5EB6..0x2005E5EDC). W (vtable 0x2009D3C08, made by 0x2005E5760 from 0x2002E6539) is
//! found among the arenas' chunks in use by its vtable. Every allocation from a pool is inlined (0x200666896,
//! 0x200666957, 0x200666A87, 0x200666B9F, 0x2006670D5): free count not 0 -> take the head, head = [head], count - 1;
//! no lock. With the count at 0 Bullet allocates the element with 0x20065B160 instead (0x2006668B5; the manifold one at
//! 0x2006670EB unless the dispatcher's flags +8 have bit 4).
//!
//! **The cut**, at Ready on the world thread (no step runs before the first DF): a pool whose free list ends in the
//! untouched ascending run KEEP-1, KEEP, ..., 4095 (checked node by node) gets its list ended at element KEEP-1 and its
//! free count lowered by 4096 - KEEP. Its element count stays, so Bullet's own frees are unchanged. Elements KEEP..4095
//! are never handed out again and the whole pages they cover go back (`MADV_DONTNEED`). Up to KEEP elements in use
//! every allocation and free is the exe's own; past it Bullet takes the next element from 0x20065B160, the path the
//! exe takes for a full pool (logged once per pool). With the dispatcher flag bit 4 set the manifold pool is left
//! whole.
//!
//! **The guard** (`HOST_POOL_GUARD=1`, the proof run): the same cut, but the tail's pages are made inaccessible
//! (PROT_NONE) instead of given back. Any access to them is logged as a FINDING (the first 32), the page becomes
//! accessible again (its bytes never changed) and the access runs.
//!
//! Lines: `Bullet pool trim: manifold pool P: 4096 -> KEEP elements (free F -> G), N kB of tail pages given back |
//! guarded; algorithm pool ...` at Ready, `Bullet pool trim: the NAME pool's KEEP elements are all in use: Bullet
//! allocates further elements itself` when it happens, `pool guard: ...` for each guard finding.

use crate::arenastats::{self, rd};
use crate::hlog;
use crate::mem::PAGE;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

const MADV_DONTNEED: i32 = 4;
/// The physics world's vtable (bullet_physics_world, stored by 0x2005E577A).
const VT_WORLD: u64 = 0x2_009D_3C08;
const WORLD_SIZE: u64 = 0x1C708;
const W_CONFIG: u64 = 0x1C6A8;
const W_DISPATCHER: u64 = 0x1C6B0;
const D_FLAGS: u64 = 8;
/// Dispatcher flag: no allocation past a full manifold pool (0x2006670EB).
const NO_DYNAMIC_MANIFOLDS: u32 = 4;
const COUNT: u32 = 4096;
/// The elements a pool keeps: 7.5 x the largest peak measured (136, PvE).
pub const KEEP: u32 = 1024;

/// (name, dispatcher offset, configuration offset, element size)
const POOLS: [(&str, u64, u64, u32); 2] = [("manifold", 0xF0, 0x20, 0x500), ("algorithm", 0xE8, 0x30, 0x110)];

static GUARD: AtomicBool = AtomicBool::new(false);
/// The cut pools (0 = none) and whether their "all in use" line was written.
static CUT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static FULL_SEEN: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
/// The guarded tail page ranges [lo, hi).
static GUARDED: [(AtomicU64, AtomicU64); 2] = [const { (AtomicU64::new(0), AtomicU64::new(0)) }; 2];
static FINDINGS: AtomicUsize = AtomicUsize::new(0);

fn rd32(a: u64) -> u32 {
    unsafe { std::ptr::read_volatile(a as *const u32) }
}

/// Checks a pool's free list: `free` nodes from `head`, each the start of a distinct element of the block, then the
/// end (0); the last 4096 - keep + 1 nodes the ascending run keep-1 .. count-1. `next(node)` reads a node's link.
pub fn check_tail(next: impl Fn(u64) -> u64, head: u64, free: u32, block: u64, elem: u64, count: u32, keep: u32) -> Result<(), String> {
    let tail = u64::from(count - keep) + 1;
    if u64::from(free) < tail {
        return Err(format!("free count {free} below the tail's {tail}"));
    }
    let mut seen = vec![false; count as usize];
    let mut order = Vec::with_capacity(free as usize);
    let mut node = head;
    for _ in 0..free {
        if node < block || !(node - block).is_multiple_of(elem) || (node - block) / elem >= u64::from(count) {
            return Err(format!("node {node:#x} is not an element of the block {block:#x}"));
        }
        let i = (node - block) / elem;
        if std::mem::replace(&mut seen[i as usize], true) {
            return Err(format!("element {i} twice in the free list"));
        }
        order.push(i);
        node = next(node);
    }
    if node != 0 {
        return Err(format!("the free list goes on past its count {free} ({node:#x})"));
    }
    let start = order.len() - tail as usize;
    if order[start..].iter().enumerate().any(|(k, &i)| i != u64::from(keep) - 1 + k as u64) {
        return Err(format!("the free list does not end in the untouched run {}..{}", keep - 1, count - 1));
    }
    Ok(())
}

/// The physics world objects among the arenas' chunks in use (the vtable at the payload or a little past it).
pub fn find_worlds() -> Result<Vec<u64>, String> {
    let mut found = Vec::new();
    for a in arenastats::arenas()? {
        let Ok(s) = arenastats::mspace(&a) else { continue };
        arenastats::walk_chunks_with(rd, s.first, s.top, s.topsize, |q, size| {
            if size >= WORLD_SIZE + 0x10 {
                for off in (0x10..=0x30).step_by(8) {
                    if rd(q + off) == VT_WORLD {
                        found.push(q + off);
                    }
                }
            }
        });
    }
    Ok(found)
}

/// At a match's Ready, on the world thread: the cut (or the guard).
pub fn at_ready() {
    if std::env::var("HOST_POOL_TRIM").is_ok_and(|v| v == "0") {
        hlog!("Bullet pool trim: skipped: diagnosis HOST_POOL_TRIM=0");
        return;
    }
    let guard = std::env::var("HOST_POOL_GUARD").is_ok_and(|v| v == "1");
    GUARD.store(guard, Ordering::Relaxed);
    let w = match find_worlds() {
        Ok(v) if v.len() == 1 => v[0],
        Ok(v) => {
            hlog!("Bullet pool trim: skipped: {} physics worlds found ({v:#x?})", v.len());
            return;
        }
        Err(e) => {
            hlog!("Bullet pool trim: skipped: {e}");
            return;
        }
    };
    let (cfg, d) = (rd(w + W_CONFIG), rd(w + W_DISPATCHER));
    if cfg < 0x10000 || d < 0x10000 {
        hlog!("Bullet pool trim: skipped: world {w:#x}: configuration {cfg:#x}, dispatcher {d:#x}");
        return;
    }
    let flags = rd32(d + D_FLAGS);
    let mut parts = Vec::new();
    for (k, &(name, d_off, c_off, elem)) in POOLS.iter().enumerate() {
        let p = rd(d + d_off);
        if p != rd(cfg + c_off) || p < 0x10000 {
            parts.push(format!("{name} pool: dispatcher {p:#x} vs configuration {:#x}: left whole", rd(cfg + c_off)));
            continue;
        }
        if k == 0 && flags & NO_DYNAMIC_MANIFOLDS != 0 {
            parts.push(format!("{name} pool {p:#x}: dispatcher flags {flags:#x} allow no allocation past it: left whole"));
            continue;
        }
        let (e, n, free, head, block) = (rd32(p), rd32(p + 4), rd32(p + 8), rd(p + 0x10), rd(p + 0x18));
        if e != elem || n != COUNT {
            parts.push(format!("{name} pool {p:#x}: {n} x {e:#x}: left whole"));
            continue;
        }
        if let Err(why) = check_tail(rd, head, free, block, u64::from(elem), COUNT, KEEP) {
            parts.push(format!("{name} pool {p:#x}: {why}: left whole"));
            continue;
        }
        // the list ends at element KEEP-1; the count follows
        unsafe {
            std::ptr::write_volatile((block + u64::from(KEEP - 1) * u64::from(elem)) as *mut u64, 0);
            std::ptr::write_volatile((p + 8) as *mut u32, free - (COUNT - KEEP));
        }
        CUT[k].store(p, Ordering::Relaxed);
        let span = arenastats::whole_pages(block + u64::from(KEEP) * u64::from(elem), block + u64::from(COUNT) * u64::from(elem));
        let what = match span {
            None => "no whole tail page".to_string(),
            Some((lo, hi)) if guard => {
                GUARDED[k].0.store(lo, Ordering::Relaxed);
                GUARDED[k].1.store(hi, Ordering::Relaxed);
                let r = unsafe { libc::mprotect(lo as *mut libc::c_void, (hi - lo) as usize, libc::PROT_NONE) };
                format!("{} kB of tail pages guarded{}", (hi - lo) / 1024, if r != 0 { format!(" (mprotect: {})", std::io::Error::last_os_error()) } else { String::new() })
            }
            Some((lo, hi)) => {
                let r = unsafe { libc::madvise(lo as *mut libc::c_void, (hi - lo) as usize, MADV_DONTNEED) };
                format!("{} kB of tail pages given back{}", (hi - lo) / 1024, if r != 0 { format!(" (madvise: {})", std::io::Error::last_os_error()) } else { String::new() })
            }
        };
        parts.push(format!("{name} pool {p:#x}: {COUNT} -> {KEEP} elements (free {free} -> {}), {what}", free - (COUNT - KEEP)));
    }
    hlog!("Bullet pool trim: world {w:#x}, dispatcher {d:#x} (flags {flags:#x}); {}", parts.join("; "));
}

/// After every DF step: a cut pool whose kept elements are all in use is logged once.
pub fn after_step() {
    for (k, &(name, ..)) in POOLS.iter().enumerate() {
        let p = CUT[k].load(Ordering::Relaxed);
        if p != 0 && rd32(p + 8) == 0 && !FULL_SEEN[k].swap(true, Ordering::Relaxed) {
            hlog!("Bullet pool trim: the {name} pool's {KEEP} elements are all in use: Bullet allocates further elements itself (0x20065B160)");
        }
    }
}

/// Fault handler part (signal context, SIGSEGV): true when `addr` is in a guarded pool tail; the page becomes
/// accessible again (its bytes never changed) and the access runs.
pub fn on_fault(addr: usize, g: &[libc::greg_t]) -> bool {
    if !GUARD.load(Ordering::Relaxed) {
        return false;
    }
    let a = addr as u64;
    let Some(k) = (0..2usize).find(|&k| (GUARDED[k].0.load(Ordering::Relaxed)..GUARDED[k].1.load(Ordering::Relaxed)).contains(&a)) else {
        return false;
    };
    let page = addr & !(PAGE - 1);
    unsafe { libc::mprotect(page as *mut libc::c_void, PAGE, libc::PROT_READ | libc::PROT_WRITE) };
    if FINDINGS.fetch_add(1, Ordering::Relaxed) < 32 {
        crate::log::line(&format!(
            "pool guard: FINDING: {} at {addr:#x} in the {} pool's tail from code at {:#x}, tid {}",
            if g[libc::REG_ERR as usize] & 2 != 0 { "write" } else { "read" },
            POOLS[k].0,
            g[libc::REG_RIP as usize] as u64,
            unsafe { libc::syscall(libc::SYS_gettid) }
        ));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A fresh pool's list (0 -> 1 -> ... -> count-1 -> end), then `used` elements taken from its head.
    fn pool(count: u32, used: u32) -> (HashMap<u64, u64>, u64, u32) {
        let (block, elem) = (0x10_0000u64, 0x40u64);
        let mut m = HashMap::new();
        for i in 0..u64::from(count) {
            m.insert(block + i * elem, if i + 1 < u64::from(count) { block + (i + 1) * elem } else { 0 });
        }
        (m, block + u64::from(used) * elem, count - used)
    }

    #[test]
    fn an_untouched_tail_passes_and_a_touched_one_does_not() {
        let (m, head, free) = pool(16, 3);
        assert_eq!(check_tail(|a| m[&a], head, free, 0x10_0000, 0x40, 16, 8), Ok(()));
        // element 2 freed again: it goes on the head, the tail stays
        let mut m2 = m.clone();
        m2.insert(0x10_0000 + 2 * 0x40, head);
        assert_eq!(check_tail(|a| m2[&a], 0x10_0000 + 2 * 0x40, free + 1, 0x10_0000, 0x40, 16, 8), Ok(()));
        // all but the last 6 used: the run from element 7 is gone
        let (m3, head3, free3) = pool(16, 10);
        assert!(check_tail(|a| m3[&a], head3, free3, 0x10_0000, 0x40, 16, 8).is_err());
    }

    #[test]
    fn a_broken_list_is_left_whole() {
        let (mut m, head, free) = pool(16, 0);
        assert!(check_tail(|a| m[&a], head, free + 1, 0x10_0000, 0x40, 16, 8).is_err(), "count past the list's end");
        m.insert(0x10_0000 + 5 * 0x40, 0x10_0000 + 4 * 0x40);
        assert!(check_tail(|a| m[&a], head, free, 0x10_0000, 0x40, 16, 8).is_err(), "a cycle");
        m.insert(0x10_0000 + 5 * 0x40, 0x10_0000 + 6 * 0x40 + 8);
        assert!(check_tail(|a| *m.get(&a).unwrap_or(&0), head, free, 0x10_0000, 0x40, 16, 8).is_err(), "not an element start");
    }
}
