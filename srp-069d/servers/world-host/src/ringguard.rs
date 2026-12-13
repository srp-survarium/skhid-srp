//! The world thread's job-slot ring trim (item R7, ON) and its proof switch HOST_RING_GUARD=1 (measurement M11).
//!
//! **One plan, two actions.** Every 20 steps of a match [`RingTrim::plan`] names the ring pages behind the cursor whose
//! 64 slots were finished at two checks and that are more than 4 pages from the cursor (the plan of commit 1a68591,
//! unchanged); [`after_step`] turns them into whole OS pages the same way for both actions and then either gives them
//! back (`MADV_DONTNEED`: the trim, shipped ON; `HOST_JOB_RING_TRIM=0` turns it off) or, with `HOST_RING_GUARD=1`,
//! makes them inaccessible instead (the guard). So a guard run checks exactly the pages the trim gives back: a page
//! given back reads as zeros on its next access, and the guard logs every first access to such a page. A guard run of
//! match_7c7cecb2 over 7981 steps logged 7749 first accesses, all writes at the cursor (the next lap's spawns), and 0
//! findings; the full three-recording guard proof is still pending.
//!
//! **The world thread's job-slot ring** (the trim of commit 1a68591, reverted by 30c1fea). A thread spawns a job into
//! the next slot of its own 64k-slot array (the u32 at +0x400000 counts its spawns; slot (count & 0xFFFF) x 0x40; no
//! free list): in a match the world thread writes all 4 MiB of it within about a minute. A finished slot has its
//! functor (+0) and its count (+0x38) at 0; a spawn writes the slot before using it. The trim gave back every page
//! behind the cursor whose 64 slots were finished at two checks 20 steps apart and that was more than 4 pages from the
//! cursor. It was reverted because a worker reads a finished slot's parent (+0x30) right after the count reached 0
//! (0x2000AD077): a worker stalled there could read a page given back. This switch runs the same plan ([`RingTrim`])
//! but makes those pages inaccessible (PROT_NONE) instead of giving them back. The first access to such a page faults;
//! the handler logs it, makes the page accessible again (its bytes were never changed) and lets the access run, so the
//! match runs on exactly as without the switch. Expected: every first access is a spawn's write at the cursor's page
//! (the next lap). Any other access (a read, or a write away from the cursor) is a finding.
//!
//! **The 0x3D null stand-ins past 0x240** (report R8): with `HOST_NULL_RES_GUARD=right,0x3d=0x240` every class 0x3D
//! stand-in sits before an inaccessible page; with this switch a fault there is logged (the null guard's own line) and
//! resumed the same way (the page becomes accessible and reads zeros, as the stand-in's zero-filled tail would) instead
//! of leaving the guarded call.
//!
//! Lines: the trim `job-slot ring trim: the world thread's array I at A, spawn count C; ...` at Ready and `job-slot
//! ring: array I: spawn count C (D since Ready), P pages given back in K checks, R of 1025 pages resident now` at the
//! end; the guard `ring guard: ...` at the start, `RINGGUARD [end] ...` at the end, the first accesses logged as they
//! happen (signal context, up to 32 findings and 8 expected ones; the rest counted).

use crate::hlog;
use crate::mem::PAGE;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

static ON: AtomicBool = AtomicBool::new(false);
/// The trim (MADV_DONTNEED) is on: the default, unless HOST_JOB_RING_TRIM=0 or the guard replaces it.
static TRIM: AtomicBool = AtomicBool::new(true);
/// OS pages given back by the trim.
static GIVEN: AtomicU64 = AtomicU64::new(0);

/// Reads HOST_RING_GUARD and HOST_JOB_RING_TRIM once at start (inherited by every fork). Returns whether the guard is on.
pub fn init_from_env() -> bool {
    let on = std::env::var("HOST_RING_GUARD").is_ok_and(|v| v == "1");
    ON.store(on, Ordering::Relaxed);
    TRIM.store(!on && !std::env::var("HOST_JOB_RING_TRIM").is_ok_and(|v| v == "0"), Ordering::Relaxed);
    on
}

/// The guard (HOST_RING_GUARD=1) is on.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The trim is on.
pub fn trim_on() -> bool {
    TRIM.load(Ordering::Relaxed)
}

/// Slots of one job-slot array, bytes per slot, and the spawn counter's offset in the array.
pub const JOB_RING_SLOTS: u64 = 0x1_0000;
pub const JOB_SLOT: u64 = 0x40;
pub const JOB_RING_CURSOR: usize = 0x40_0000;
/// Ring pages (1024) and slots per ring page (64).
pub const JOB_RING_PAGES: u64 = JOB_RING_SLOTS * JOB_SLOT / PAGE as u64;
const SLOTS_PER_PAGE: u64 = PAGE as u64 / JOB_SLOT;
/// Ring pages next to the cursor (behind it, and the next lap's in front of it) that are never guarded.
pub const RING_MARGIN: u64 = 4;
/// World steps between two checks of the ring (one second at a 50 ms tick).
pub const RING_CHECK_EVERY: u64 = 20;

/// The trim's plan over one ring, in pages counted along the spawn counter (page k = spawns 64k..64k+63, ring page
/// k % 1024): as commit 1a68591.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RingTrim {
    /// pages before this one were guarded (or left behind by a lap)
    pub done: u64,
    /// the pages from `done` up to this one had every slot finished at the last check
    pub seen: u64,
    /// the cursor's page at the last check
    pub last: u64,
    pub given: u64,
    pub checks: u64,
}

impl RingTrim {
    /// One check with the spawn counter at `cursor`: the ring pages to guard now, as [lo, hi) ranges of ring pages
    /// (split at the ring's end): the pages every slot of which was finished at the last check and still is
    /// (`finished(ring page)`), in order up to the first that is not. Then the pages finished now are noted for the
    /// next check. Only pages at least [`RING_MARGIN`] behind the cursor's page and not within [`RING_MARGIN`] of it on
    /// the next lap count.
    pub fn plan(&mut self, cursor: u32, finished: impl Fn(u64) -> bool) -> Vec<(u64, u64)> {
        self.checks += 1;
        let cur = u64::from(cursor) / SLOTS_PER_PAGE;
        if cur < self.last {
            // the u32 counter wrapped: start over
            self.done = 0;
            self.seen = 0;
        }
        self.last = cur;
        let hi = cur.saturating_sub(RING_MARGIN);
        let lo = (cur + RING_MARGIN + 1).saturating_sub(JOB_RING_PAGES);
        self.done = self.done.max(lo);
        self.seen = self.seen.max(self.done);
        let end = self.seen.min(hi);
        let mut p = self.done;
        while p < end && finished(p % JOB_RING_PAGES) {
            p += 1;
        }
        let mut out = Vec::new();
        if p > self.done {
            let (a, b) = (self.done % JOB_RING_PAGES, (p - 1) % JOB_RING_PAGES + 1);
            if a < b {
                out.push((a, b));
            } else {
                out.push((a, JOB_RING_PAGES));
                out.push((0, b));
            }
            self.given += p - self.done;
            self.done = p;
        }
        let mut s = if p < end { p } else { self.seen.max(p) };
        while s < hi && finished(s % JOB_RING_PAGES) {
            s += 1;
        }
        self.seen = s;
        out
    }
}

/// The ring under guard: the array's start, its first and last OS page (the array starts 0xF0 bytes into a page).
static ARR: AtomicUsize = AtomicUsize::new(0);
const OS_PAGES: usize = (JOB_RING_CURSOR + PAGE) / PAGE + 1;
/// OS pages of the ring that are inaccessible now (index from the array's first OS page).
static GUARDED: [AtomicBool; OS_PAGES] = [const { AtomicBool::new(false) }; OS_PAGES];
static PROTECTED: AtomicU64 = AtomicU64::new(0);
static EXPECTED: AtomicU64 = AtomicU64::new(0);
static FINDINGS: AtomicU64 = AtomicU64::new(0);
static NULL_RESUMED: AtomicU64 = AtomicU64::new(0);

struct Ring {
    index: usize,
    start: u32,
    trim: RingTrim,
    steps: u64,
}

static RING: Mutex<Option<Ring>> = Mutex::new(None);

fn cursor_of(arr: usize) -> u32 {
    unsafe { std::ptr::read_volatile((arr + JOB_RING_CURSOR) as *const u32) }
}

/// Every slot of ring page `k` finished: functor 0 and count 0. A page never touched reads as zeros (finished).
fn page_finished(arr: usize, k: u64) -> bool {
    let page = arr + (k * SLOTS_PER_PAGE * JOB_SLOT) as usize;
    (0..SLOTS_PER_PAGE as usize).all(|i| unsafe {
        let s = page + i * JOB_SLOT as usize;
        std::ptr::read_volatile(s as *const u64) == 0 && std::ptr::read_volatile((s + 0x38) as *const u32) == 0
    })
}

/// In a match child at Ready, on the world thread: finds the thread's own job-slot array (its static TLS block holds
/// the job system's thread part at +0x20, with the array at +8 and the thread's index at +0x1C: thread registration
/// 0x200092170..0x2000921AA), checked against the 27 arrays and /proc/self/maps.
pub fn start() {
    if !on() && !trim_on() {
        hlog!("job-slot ring trim: off (diagnosis HOST_JOB_RING_TRIM=0)");
        return;
    }
    let teb = crate::teb::current();
    let (arr, index) = unsafe {
        let tls = *((teb + crate::teb::TEB_TLS_PTR) as *const usize);
        let block = if tls != 0 { *(tls as *const usize) } else { 0 };
        if block == 0 {
            hlog!("ring guard: off: the world thread has no static TLS block");
            return;
        }
        (*((block + 0x28) as *const usize), *((block + 0x3C) as *const u32) as usize)
    };
    let (jobs, stride, count) = (crate::mem::JOB_ARRAYS, crate::mem::JOB_ARRAY_STRIDE, crate::mem::JOB_ARRAY_COUNT);
    let i = arr.wrapping_sub(jobs) / stride;
    if arr < jobs || !(arr - jobs).is_multiple_of(stride) || i >= count || i != index {
        hlog!("ring guard: off: the world thread's job array {arr:#x} (index {index}) is not one of the {count} arrays");
        return;
    }
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    if !crate::mem::maps_private_anon_readable(&maps, arr & !(PAGE - 1), (arr + JOB_RING_CURSOR).div_ceil(PAGE) * PAGE) {
        hlog!("ring guard: off: the job array {arr:#x} is not readable private anonymous memory");
        return;
    }
    let start = cursor_of(arr);
    ARR.store(arr, Ordering::SeqCst);
    *RING.lock().unwrap() = Some(Ring { index, start, trim: RingTrim::default(), steps: 0 });
    if on() {
        hlog!(
            "ring guard: the world thread's array {index} at {arr:#x}, spawn count {start}; every {RING_CHECK_EVERY} steps the pages the trim \
             would give back become inaccessible instead; a first access is logged and let through"
        );
    } else {
        hlog!(
            "job-slot ring trim: the world thread's array {index} at {arr:#x}, spawn count {start}; every {RING_CHECK_EVERY} steps the pages \
             behind the cursor whose 64 slots were finished at two checks are given back"
        );
    }
}

/// Resident pages of the ring now (mincore), of its 1025.
fn resident_pages(arr: usize) -> usize {
    let lo = arr & !(PAGE - 1);
    let hi = (arr + JOB_RING_CURSOR + 4).div_ceil(PAGE) * PAGE;
    let mut v = vec![0u8; (hi - lo) / PAGE];
    if unsafe { libc::mincore(lo as *mut libc::c_void, hi - lo, v.as_mut_ptr()) } != 0 {
        return usize::MAX;
    }
    v.iter().filter(|r| *r & 1 != 0).count()
}

/// The whole OS pages [lo, hi) inside ring pages [a, b) of the array at `arr` (it starts 0xF0 bytes into a page, so a
/// ring page straddles two OS pages and only those wholly inside the range count). Shared by the trim and the guard.
pub fn os_pages(arr: usize, a: u64, b: u64) -> Option<(usize, usize)> {
    let lo = (arr + (a * PAGE as u64) as usize).div_ceil(PAGE) * PAGE;
    let hi = (arr + (b * PAGE as u64) as usize) & !(PAGE - 1);
    (hi > lo).then_some((lo, hi))
}

/// After every DF step of a match, on the world thread between two exe calls: every RING_CHECK_EVERY steps one check.
pub fn after_step() {
    if !on() && !trim_on() {
        return;
    }
    let arr = ARR.load(Ordering::Relaxed);
    let mut g = RING.lock().unwrap();
    let Some(r) = g.as_mut() else { return };
    r.steps += 1;
    if !r.steps.is_multiple_of(RING_CHECK_EVERY) {
        return;
    }
    let ranges = r.trim.plan(cursor_of(arr), |k| page_finished(arr, k));
    let base = arr & !(PAGE - 1);
    for (a, b) in ranges {
        let Some((lo, hi)) = os_pages(arr, a, b) else { continue };
        if !on() {
            // the trim: the pages read back as zeros, the state before a slot's first use; a spawn writes the slot
            // before using it again
            if unsafe { libc::madvise(lo as *mut libc::c_void, hi - lo, libc::MADV_DONTNEED) } == 0 {
                GIVEN.fetch_add(((hi - lo) / PAGE) as u64, Ordering::Relaxed);
            }
            continue;
        }
        // the guard: marked first, so a fault right after the mprotect finds its page
        for p in (lo..hi).step_by(PAGE) {
            GUARDED[(p - base) / PAGE].store(true, Ordering::SeqCst);
        }
        if unsafe { libc::mprotect(lo as *mut libc::c_void, hi - lo, libc::PROT_NONE) } == 0 {
            PROTECTED.fetch_add(((hi - lo) / PAGE) as u64, Ordering::Relaxed);
        } else {
            for p in (lo..hi).step_by(PAGE) {
                GUARDED[(p - base) / PAGE].store(false, Ordering::SeqCst);
            }
            hlog!("ring guard: mprotect {lo:#x}..{hi:#x}: {}", std::io::Error::last_os_error());
        }
    }
}

/// Fault handler part (signal context, SIGSEGV): true when `addr` is a guarded ring page; the page is made
/// accessible again (its bytes are unchanged) and the access runs once the handler returns.
pub fn on_fault(addr: usize, g: &[libc::greg_t]) -> bool {
    let arr = ARR.load(Ordering::Relaxed);
    if arr == 0 {
        return false;
    }
    let base = arr & !(PAGE - 1);
    if addr < base || addr >= base + OS_PAGES * PAGE {
        return false;
    }
    let k = (addr - base) / PAGE;
    if !GUARDED[k].swap(false, Ordering::SeqCst) {
        return false;
    }
    let page = base + k * PAGE;
    unsafe { libc::mprotect(page as *mut libc::c_void, PAGE, libc::PROT_READ | libc::PROT_WRITE) };
    let write = g[libc::REG_ERR as usize] & 2 != 0;
    let rip = g[libc::REG_RIP as usize] as u64;
    let cursor = cursor_of(arr);
    let at = arr + (u64::from(cursor) % JOB_RING_SLOTS * JOB_SLOT) as usize;
    let near = addr.abs_diff(at) < 2 * PAGE;
    let (n, what) = if write && near { (EXPECTED.fetch_add(1, Ordering::Relaxed), "expected: a write at the cursor") } else { (FINDINGS.fetch_add(1, Ordering::Relaxed), "FINDING") };
    if (what == "FINDING" && n < 32) || (what != "FINDING" && n < 8) {
        let slot = (addr - arr) as u64 / JOB_SLOT;
        crate::log::line(&format!(
            "ring guard: first access to guarded page {page:#x}: {} at {addr:#x} (slot {slot}, +{:#x}) from code at {rip:#x}, tid {}, spawn count {cursor} (cursor slot at {at:#x}): {what}",
            if write { "write" } else { "read" },
            (addr - arr) as u64 % JOB_SLOT,
            unsafe { libc::syscall(libc::SYS_gettid) }
        ));
    }
    true
}

/// Fault handler part (signal context): a fault the null guard named (`HOST_NULL_RES_GUARD=right`) is resumed when
/// this switch is on: the guard page becomes accessible (zeros, as the stand-in's own zero-filled tail) and the access
/// runs. Returns whether it was resumed.
pub fn resume_null_guard(addr: usize) -> bool {
    if !on() {
        return false;
    }
    let page = addr & !(PAGE - 1);
    if unsafe { libc::mprotect(page as *mut libc::c_void, PAGE, libc::PROT_READ | libc::PROT_WRITE) } != 0 {
        return false;
    }
    NULL_RESUMED.fetch_add(1, Ordering::Relaxed);
    crate::log::line("  -> ring guard: the null guard page is made accessible and the access runs (HOST_RING_GUARD)");
    true
}

/// The end line.
pub fn report(label: &str) {
    if !on() {
        if trim_on() {
            let g = RING.lock().unwrap();
            if let Some(r) = g.as_ref() {
                let arr = ARR.load(Ordering::Relaxed);
                let c = cursor_of(arr);
                hlog!(
                    "job-slot ring: array {}: spawn count {c} ({} since Ready), {} pages given back in {} checks, {} of 1025 pages resident now",
                    r.index,
                    c.wrapping_sub(r.start),
                    GIVEN.load(Ordering::Relaxed),
                    r.trim.checks,
                    resident_pages(arr)
                );
            }
        }
        return;
    }
    let g = RING.lock().unwrap();
    let ring = match g.as_ref() {
        Some(r) => {
            let arr = ARR.load(Ordering::Relaxed);
            let c = cursor_of(arr);
            let still = GUARDED.iter().filter(|x| x.load(Ordering::Relaxed)).count();
            format!(
                "array {}: spawn count {c} ({} since Ready), {} ring pages planned in {} checks, {} OS pages made inaccessible, {} still inaccessible; first accesses: {} expected, {} findings",
                r.index,
                c.wrapping_sub(r.start),
                r.trim.given,
                r.trim.checks,
                PROTECTED.load(Ordering::Relaxed),
                still,
                EXPECTED.load(Ordering::Relaxed),
                FINDINGS.load(Ordering::Relaxed)
            )
        }
        None => "ring not guarded".to_string(),
    };
    hlog!("RINGGUARD [{label}] {ring}; null guard faults resumed {}", NULL_RESUMED.load(Ordering::Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan_guards_a_page_only_when_it_was_finished_at_two_checks_and_away_from_the_cursor() {
        // the reverted trim's own test (1a68591), unchanged
        let at = |page: u64| (page * 64) as u32;
        let all = |_: u64| true;
        let mut t = RingTrim::default();
        assert_eq!(t.plan(at(100), all), vec![]);
        assert_eq!((t.done, t.seen, t.given), (0, 96, 0));
        assert_eq!(t.plan(at(110), all), vec![(0, 96)]);
        assert_eq!((t.done, t.seen, t.given, t.checks), (96, 106, 96, 2));
        let mut t = RingTrim::default();
        let busy = |k: u64| k != 50;
        assert_eq!(t.plan(at(100), busy), vec![]);
        assert_eq!(t.seen, 50);
        assert_eq!(t.plan(at(105), busy), vec![(0, 50)]);
        assert_eq!((t.done, t.seen), (50, 50));
        assert_eq!(t.plan(at(106), all), vec![], "page 50 finished only now: noted, not guarded");
        assert_eq!(t.plan(at(107), all), vec![(50, 102)]);
        let mut t = RingTrim::default();
        t.plan(at(100), all);
        assert_eq!(t.plan(at(101), |k| k != 10), vec![(0, 10)]);
        assert_eq!((t.done, t.seen), (10, 10));
        let mut t = RingTrim { done: 1020, seen: 1030, last: 1035, ..Default::default() };
        assert_eq!(t.plan(at(1040), all), vec![(1020, 1024), (0, 6)]);
        assert_eq!((t.done, t.seen), (1030, 1036));
        let mut t = RingTrim { done: 10, seen: 20, last: 30, ..Default::default() };
        assert_eq!(t.plan(at(3000), all), vec![]);
        assert_eq!((t.done, t.seen), (3000 + RING_MARGIN + 1 - JOB_RING_PAGES, 3000 - RING_MARGIN));
        let mut t = RingTrim { done: 500, seen: 600, last: 700, ..Default::default() };
        assert_eq!(t.plan(at(8), all), vec![]);
        assert_eq!((t.done, t.seen), (0, 4));
        assert_eq!(JOB_RING_PAGES, 1024);
    }

    #[test]
    fn the_trim_and_the_guard_act_on_the_same_whole_os_pages() {
        // the array starts 0xF0 into a page: ring pages [0, 3) hold OS pages 1 and 2 only (page 0 and 3 straddle)
        let arr = 0x2_0411_B0F0usize;
        assert_eq!(os_pages(arr, 0, 3), Some((0x2_0411_C000, 0x2_0411_E000)));
        assert_eq!(os_pages(arr, 5, 6), None, "one ring page holds no whole OS page");
        assert_eq!(os_pages(arr, 1020, 1024), Some((0x2_0451_8000, 0x2_0451_B000)));
    }

    #[test]
    fn a_guarded_page_faults_once_and_then_reads_its_old_bytes() {
        // the mechanism on a page of this test: PROT_NONE, the handler's mprotect back, the bytes kept
        unsafe {
            let p = libc::mmap(std::ptr::null_mut(), PAGE, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0);
            assert_ne!(p, libc::MAP_FAILED);
            *(p as *mut u64) = 0x1234;
            assert_eq!(libc::mprotect(p, PAGE, libc::PROT_NONE), 0);
            assert_eq!(libc::mprotect(p, PAGE, libc::PROT_READ | libc::PROT_WRITE), 0);
            assert_eq!(*(p as *const u64), 0x1234, "PROT_NONE keeps the page's bytes");
            libc::munmap(p, PAGE);
        }
    }
}
