//! The untouched handles of a match's Bullet broadphase go back to the system and come back byte for byte on their
//! first touch (item R4b, on; `HOST_BP_TRIM=0` turns it off; `HOST_BP_TRIM_PROOF=1` is the proof run).
//!
//! **The broadphase** (PROVEN, static): every match creation makes a `btAxisSweep3Internal<unsigned short>` (ctor
//! 0x20066CC40 called at 0x2005E61A8, vtable afterwards 0x2009DBCF8), kept at [W + 0x1C6B8] and at [[W + 0x1C6C8] +
//! 0x20] (0x2005E61C8, 0x2005E61D5; the same object gets the dispatcher at +0x28, 0x2005E6171). Fields: +0x40 u16 handles in use, +0x42 u16 handle count (32767), +0x48 the handle array, +0x50 u16 first
//! free handle. A handle is 0x60 bytes. The ctor runs 0x20066D940 on each (zeros at +0x0 and +0x10) and links the free
//! list through the u16 at +0x40 (handle i -> i + 1, the last -> 0), so all 3.0 MB are written and resident. Bullet
//! takes the first free handle and puts a freed one back on the head, so a match uses the lowest indices; the rest stay
//! as the ctor left them. There is no fallback when the handles run out (handle 0 would be taken), so the list itself
//! is never shortened.
//!
//! **The trim**, at Ready on the world thread: K = the first handle of the top run whose bytes are exactly the ctor's
//! (all zero but the link i + 1, 0 for the last), checked byte for byte. The whole pages inside handles K..count-1 go
//! back (`MADV_DONTNEED`) and become inaccessible (PROT_NONE). The first access to such a page (any thread) faults; the
//! SIGSEGV hook builds the page's ctor bytes in a fresh page and moves it over the old one with one `mremap` (no thread
//! sees a half-built page; a second faulting thread finds the page's flag taken and retries), and the access runs. So
//! the exe always reads the bytes that were there.
//!
//! **The proof** (`HOST_BP_TRIM_PROOF=1`): before the give-back the range is copied; after it every page is read once
//! (each read rebuilds the page) and compared with the copy. Line: `broadphase trim proof: P pages rebuilt, M
//! mismatching bytes`.
//!
//! Lines: `broadphase trim: B, N handles in use (first free F), K = k: X kB of untouched handles given back` at Ready;
//! `broadphase trim: N pages rebuilt so far (first at A from code at R)` after a step that rebuilt one.

use crate::arenastats::{self, rd};
use crate::hlog;
use crate::mem::PAGE;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const MADV_DONTNEED: i32 = 4;
const VT_AXIS_SWEEP: u64 = 0x2_009D_BCF8;
const W_BROADPHASE: u64 = 0x1C6B8;
/// The world's object that holds a second copy of the broadphase pointer (at +0x20) and the dispatcher (at +0x28).
const W_HOLDER: u64 = 0x1C6C8;
const H_BROADPHASE: u64 = 0x20;
pub const HANDLE: u64 = 0x60;
const LINK: u64 = 0x40;
/// Pages the flag table covers (3.0 MB / 4 KiB = 768 for 32767 handles).
const MAX_PAGES: usize = 1024;

static LO: AtomicU64 = AtomicU64::new(0);
static HI: AtomicU64 = AtomicU64::new(0);
static HANDLES: AtomicU64 = AtomicU64::new(0);
static COUNT: AtomicU64 = AtomicU64::new(0);
static TAKEN: [AtomicU64; MAX_PAGES / 64] = [const { AtomicU64::new(0) }; MAX_PAGES / 64];
static REBUILT: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicUsize = AtomicUsize::new(0);
static FAILED: AtomicUsize = AtomicUsize::new(0);
static FIRST_AT: AtomicU64 = AtomicU64::new(0);
static FIRST_RIP: AtomicU64 = AtomicU64::new(0);

/// The ctor's byte at `off` (0..0x60) of handle `i` of `count`: zero but the u16 link i + 1 (0 for the last).
pub fn ctor_byte(i: u64, off: u64, count: u64) -> u8 {
    let link = if i + 1 < count { (i + 1) as u16 } else { 0 };
    match off {
        o if o == LINK => link as u8,
        o if o == LINK + 1 => (link >> 8) as u8,
        _ => 0,
    }
}

/// Fills `page` (the bytes at address `at` of a handle array starting at `handles`) with the ctor's bytes.
pub fn ctor_bytes(page: &mut [u8], at: u64, handles: u64, count: u64) {
    for (k, b) in page.iter_mut().enumerate() {
        let r = at + k as u64 - handles;
        *b = ctor_byte(r / HANDLE, r % HANDLE, count);
    }
}

/// K: the first handle of the top run of handles whose bytes are the ctor's. `handle(i)` gives handle i's bytes.
pub fn first_untouched<'a>(handle: impl Fn(u64) -> &'a [u8], count: u64) -> u64 {
    let mut k = count;
    while k > 1 {
        let h = handle(k - 1);
        if !h.iter().enumerate().all(|(off, &b)| b == ctor_byte(k - 1, off as u64, count)) {
            break;
        }
        k -= 1;
    }
    k
}

/// At a match's Ready, on the world thread (after the pool trim).
pub fn at_ready() {
    if std::env::var("HOST_BP_TRIM").is_ok_and(|v| v == "0") {
        hlog!("broadphase trim: skipped: diagnosis HOST_BP_TRIM=0");
        return;
    }
    let w = match crate::pooltrim::find_worlds() {
        Ok(v) if v.len() == 1 => v[0],
        Ok(v) => {
            hlog!("broadphase trim: skipped: {} physics worlds found", v.len());
            return;
        }
        Err(e) => {
            hlog!("broadphase trim: skipped: {e}");
            return;
        }
    };
    let b = rd(w + W_BROADPHASE);
    let h = rd(w + W_HOLDER);
    if b < 0x10000 || rd(b) != VT_AXIS_SWEEP || h < 0x10000 || rd(h + H_BROADPHASE) != b {
        hlog!("broadphase trim: skipped: world {w:#x}: broadphase {b:#x} (vtable {:#x}), holder's {:#x}", if b >= 0x10000 { rd(b) } else { 0 }, if h >= 0x10000 { rd(h + H_BROADPHASE) } else { 0 });
        return;
    }
    let u16_at = |o: u64| unsafe { std::ptr::read_volatile((b + o) as *const u16) } as u64;
    let (used, count, first, handles) = (u16_at(0x40), u16_at(0x42), u16_at(0x50), rd(b + 0x48));
    if count < 2 || handles < 0x10000 {
        hlog!("broadphase trim: skipped: broadphase {b:#x}: {count} handles at {handles:#x}");
        return;
    }
    let bytes = |i: u64| unsafe { std::slice::from_raw_parts((handles + i * HANDLE) as *const u8, HANDLE as usize) };
    let k = first_untouched(bytes, count);
    let Some((lo, hi)) = arenastats::whole_pages(handles + k * HANDLE, handles + count * HANDLE) else {
        hlog!("broadphase trim: broadphase {b:#x}: {used} handles in use, K = {k} of {count}: no whole page to give back");
        return;
    };
    let pages = ((hi - lo) / PAGE as u64) as usize;
    if pages > MAX_PAGES {
        hlog!("broadphase trim: skipped: {pages} pages over the table's {MAX_PAGES}");
        return;
    }
    let proof = std::env::var("HOST_BP_TRIM_PROOF").is_ok_and(|v| v == "1");
    let copy: Option<Vec<u8>> = proof.then(|| unsafe { std::slice::from_raw_parts(lo as *const u8, (hi - lo) as usize) }.to_vec());
    HANDLES.store(handles, Ordering::Relaxed);
    COUNT.store(count, Ordering::Relaxed);
    LO.store(lo, Ordering::Relaxed);
    HI.store(hi, Ordering::Relaxed);
    let r1 = unsafe { libc::madvise(lo as *mut libc::c_void, (hi - lo) as usize, MADV_DONTNEED) };
    let r2 = unsafe { libc::mprotect(lo as *mut libc::c_void, (hi - lo) as usize, libc::PROT_NONE) };
    if r1 != 0 || r2 != 0 {
        let e = std::io::Error::last_os_error();
        // nothing was taken away when mprotect failed: the pages read as before (DONTNEED alone would leave zeros, so
        // the pages are rebuilt here at once)
        unsafe { libc::mprotect(lo as *mut libc::c_void, (hi - lo) as usize, libc::PROT_READ | libc::PROT_WRITE) };
        let mut p = lo;
        while p < hi {
            let s = unsafe { std::slice::from_raw_parts_mut(p as *mut u8, PAGE) };
            ctor_bytes(s, p, handles, count);
            p += PAGE as u64;
        }
        LO.store(0, Ordering::Relaxed);
        HI.store(0, Ordering::Relaxed);
        hlog!("broadphase trim: madvise {r1} / mprotect {r2} failed ({e}): pages rebuilt in place, nothing given back");
        return;
    }
    hlog!(
        "broadphase trim: broadphase {b:#x}: {used} handles in use (first free {first}), K = {k} of {count}: {} kB of untouched handles given back",
        (hi - lo) / 1024
    );
    if let Some(copy) = copy {
        let mut p = lo;
        while p < hi {
            unsafe { std::ptr::read_volatile(p as *const u8) };
            p += PAGE as u64;
        }
        let now = unsafe { std::slice::from_raw_parts(lo as *const u8, (hi - lo) as usize) };
        let bad = now.iter().zip(&copy).filter(|(a, b)| a != b).count();
        hlog!("broadphase trim proof: {} pages rebuilt, {bad} mismatching bytes of {}", REBUILT.load(Ordering::Relaxed), copy.len());
        LOGGED.store(REBUILT.load(Ordering::Relaxed), Ordering::Relaxed);
    }
}

/// After every DF step: rebuilds since the last line are logged.
pub fn after_step() {
    let n = REBUILT.load(Ordering::Relaxed);
    if n != LOGGED.load(Ordering::Relaxed) {
        LOGGED.store(n, Ordering::Relaxed);
        hlog!(
            "broadphase trim: {n} pages rebuilt so far (first at {:#x} from code at {:#x}){}",
            FIRST_AT.load(Ordering::Relaxed),
            FIRST_RIP.load(Ordering::Relaxed),
            match FAILED.load(Ordering::Relaxed) {
                0 => String::new(),
                f => format!("; {f} rebuilds FAILED"),
            }
        );
    }
}

/// Fault handler part (signal context, SIGSEGV): true when `addr` is in the given-back range; the page is rebuilt (or
/// another thread is rebuilding it) and the access runs again. No locks, no allocation.
pub fn on_fault(addr: usize, g: &[libc::greg_t]) -> bool {
    let (lo, hi) = (LO.load(Ordering::Relaxed), HI.load(Ordering::Relaxed));
    let a = addr as u64;
    if !(lo..hi).contains(&a) {
        return false;
    }
    let page = a & !(PAGE as u64 - 1);
    let i = ((page - lo) / PAGE as u64) as usize;
    let bit = 1u64 << (i % 64);
    if TAKEN[i / 64].fetch_or(bit, Ordering::AcqRel) & bit != 0 {
        // another thread has it (or had it): the retry faults until its mremap is done, then reads the page
        std::thread::yield_now();
        return true;
    }
    unsafe {
        let t = libc::mmap(std::ptr::null_mut(), PAGE, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0);
        let ok = t != libc::MAP_FAILED && {
            let s = std::slice::from_raw_parts_mut(t as *mut u8, PAGE);
            ctor_bytes(s, page, HANDLES.load(Ordering::Relaxed), COUNT.load(Ordering::Relaxed));
            libc::mremap(t, PAGE, PAGE, libc::MREMAP_MAYMOVE | libc::MREMAP_FIXED, page as *mut libc::c_void) as u64 == page
        };
        if !ok {
            // in place: accessible, then the bytes (another thread may see the page half-built: counted as FAILED)
            FAILED.fetch_add(1, Ordering::Relaxed);
            libc::mprotect(page as *mut libc::c_void, PAGE, libc::PROT_READ | libc::PROT_WRITE);
            let s = std::slice::from_raw_parts_mut(page as *mut u8, PAGE);
            ctor_bytes(s, page, HANDLES.load(Ordering::Relaxed), COUNT.load(Ordering::Relaxed));
        }
    }
    if REBUILT.fetch_add(1, Ordering::Relaxed) == 0 {
        FIRST_AT.store(a, Ordering::Relaxed);
        FIRST_RIP.store(g[libc::REG_RIP as usize] as u64, Ordering::Relaxed);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh handle array of `count`, then `used` handles written (as Bullet's allocation would).
    fn array(count: u64, used: u64) -> Vec<u8> {
        let mut v = vec![0u8; (count * HANDLE) as usize];
        ctor_bytes(&mut v, 0x1000, 0x1000, count);
        for i in 1..=used {
            v[(i * HANDLE) as usize + 8] = 0xAB;
        }
        v
    }

    #[test]
    fn the_untouched_top_run_starts_above_the_last_written_handle() {
        let v = array(100, 7);
        assert_eq!(first_untouched(|i| &v[(i * HANDLE) as usize..((i + 1) * HANDLE) as usize], 100), 8);
        // a link changed in the middle of the run (a handle taken and freed) ends the run there
        let mut w = array(100, 7);
        w[(50 * HANDLE + LINK) as usize] = 3;
        assert_eq!(first_untouched(|i| &w[(i * HANDLE) as usize..((i + 1) * HANDLE) as usize], 100), 51);
        // the last handle's link is 0
        assert_eq!(ctor_byte(99, LINK, 100), 0);
        assert_eq!(ctor_byte(98, LINK, 100), 99);
    }

    #[test]
    fn a_page_that_starts_mid_handle_is_rebuilt_with_the_ctor_bytes() {
        let count = 300u64;
        let base = 0x10_0000u64;
        let whole = array(count, 0);
        // the page at base + 0x1000 starts 0x40 bytes into handle 42 (42 * 0x60 = 0xFC0)
        let mut page = vec![0xEEu8; PAGE];
        ctor_bytes(&mut page, base + 0x1000, base, count);
        assert_eq!(&page[..], &whole[0x1000..0x2000]);
        assert_eq!(u16::from_le_bytes([page[0], page[1]]), 43, "handle 42's link sits right at the page start");
    }
}
