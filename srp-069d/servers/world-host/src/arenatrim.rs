//! Free pages of the exe's arenas go back to the system (item R5, on; `HOST_ARENA_TRIM=0` turns it off).
//!
//! Measured with HOST_ARENA_STATS=1 (M4, a PvP replay): at a match's Ready 6.2 MB of the Doug Lea arenas' free chunks
//! are resident and private to the match child, 5.9 MB of them in the "survarium" arena, and 5.9 MB still at the end.
//! In a zygote at ready 15.3 MB, 12.8 MB of them the resident top chunk of "resources (unmanaged)". dlmalloc keeps
//! freed pages resident.
//!
//! Here the whole pages inside every free chunk's payload past dlmalloc's links (+0x40: a large chunk's tree links
//! end with parent +0x30 and index +0x38) and inside the top chunk (from +0x40 up to its size; the segment's footer
//! lies past it) go back with `MADV_DONTNEED`. dlmalloc keeps nothing there:
//! a free chunk's size foot is the next chunk's first word, outside the range; an allocation from such a chunk writes
//! its own header first; calloc clears its memory itself. A page given back reads as zeros on its next access.
//!
//! No exe thread may use an arena meanwhile. The Doug Lea arena of the exe's level and game memory (constructor
//! 0x200096FB0) has no lock: one thread uses it at a time, and each call stamps the caller's thread id at +0x38. So,
//! like a fork (`run::fork_census`), this first waits until every known exe timer-loop thread (`:hdd`, `:resources
//! manager`) is in its idle wait and holds the handle table they need to leave it. Then it takes only single-threaded
//! Doug Lea arenas whose last user is this (the world) thread or one of those idle threads. The CRT allocator (the one
//! locked Doug Lea arena) had no free pages in M4 and is left alone.
//!
//! When: in the base at the cut, in a zygote at ready and after each top-up (before the pageout, so the pages are not
//! written to swap first), and in a match child at Ready. On the world thread, between exe calls.
//!
//! Line: `arena trim [label]: A arenas, R ranges of X kB given back (VmRSS a -> b kB) in T ms; skipped: ...` (X counts
//! the ranges, resident or not; the VmRSS pair shows what was resident).

use crate::arenastats::{self, rd};
use crate::hlog;

const MADV_DONTNEED: i32 = 4;

/// The pages of `free_ranges` that go back: the whole pages inside each range, as [first page, end page).
pub fn page_ranges(free_ranges: &[(u64, u64)]) -> Vec<(u64, u64)> {
    free_ranges.iter().filter_map(|&(lo, hi)| arenastats::whole_pages(lo, hi)).collect()
}

fn status_kb(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()))
        .unwrap_or(0)
}

/// Gives the arenas' free pages back, logged under `label`. On the world thread, between exe calls.
pub fn run(label: &str) {
    if std::env::var("HOST_ARENA_TRIM").is_ok_and(|v| v == "0") {
        hlog!("arena trim [{label}]: skipped: diagnosis HOST_ARENA_TRIM=0");
        return;
    }
    let t0 = std::time::Instant::now();
    let rss0 = status_kb("VmRSS:");
    let (handles, quiet) = crate::run::fork_census();
    if !quiet {
        drop(handles);
        hlog!("arena trim [{label}]: skipped: a timer thread stayed outside its idle wait");
        return;
    }
    let idle: Vec<u64> = handles.as_ref().map(|s| s.idle_waiters.iter().filter(|e| *e.1).map(|e| *e.0).collect()).unwrap_or_default();
    let me = crate::k32::GetCurrentThreadIdPub();
    let list = match arenastats::arenas() {
        Ok(l) => l,
        Err(e) => {
            drop(handles);
            hlog!("arena trim [{label}]: skipped: {e}");
            return;
        }
    };
    let (mut arenas, mut ranges, mut bytes, mut failed) = (0, 0, 0u64, 0);
    let mut skipped = Vec::new();
    for a in &list {
        if !a.single_threaded() {
            continue;
        }
        let user = u64::from(a.last_user());
        if user != me && !idle.contains(&user) {
            skipped.push(format!("{} (last used by thread {user}, not idle)", a.name));
            continue;
        }
        let s = match arenastats::mspace(a) {
            Ok(s) => s,
            Err(e) => {
                skipped.push(format!("{} ({e})", a.name));
                continue;
            }
        };
        let w = arenastats::walk_chunks(rd, s.first, s.top, s.topsize);
        if let Some(why) = w.stopped {
            skipped.push(format!("{} (walk stopped: {why})", a.name));
            continue;
        }
        arenas += 1;
        for (lo, hi) in page_ranges(&w.free_ranges) {
            if unsafe { libc::madvise(lo as *mut libc::c_void, (hi - lo) as usize, MADV_DONTNEED) } == 0 {
                ranges += 1;
                bytes += hi - lo;
            } else {
                failed += 1;
            }
        }
    }
    drop(handles);
    hlog!(
        "arena trim [{label}]: {arenas} arenas, {ranges} ranges of {} kB given back (VmRSS {rss0} -> {} kB) in {} ms{}{}",
        bytes / 1024,
        status_kb("VmRSS:"),
        t0.elapsed().as_millis(),
        if failed > 0 { format!("; {failed} refused: {}", std::io::Error::last_os_error()) } else { String::new() },
        if skipped.is_empty() { String::new() } else { format!("; skipped: {}", skipped.join(", ")) }
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_free_chunks_tree_links_stay() {
        // a free chunk at 0x100FD0: its parent (+0x30) is the first word of page 0x101000, its index (+0x38) the second
        let mut mem = std::collections::HashMap::new();
        let (first, used, free) = (0x10_0000u64, 0xFD0u64, 0x3000u64);
        mem.insert(first + 8, used | 3);
        mem.insert(first + used + 8, free | 1);
        let top = first + used + free;
        mem.insert(top + 8, 0x1000 | 1);
        let w = arenastats::walk_chunks(|a| *mem.get(&a).unwrap_or(&0), first, top, 0x1000);
        let r = page_ranges(&w.free_ranges);
        assert_eq!(r[0], (0x10_2000, 0x10_3000), "the page holding parent and index is kept");
    }

    #[test]
    fn only_whole_pages_of_each_free_range_go_back() {
        let r = page_ranges(&[(0x1030, 0x3000), (0x5030, 0x5ff0), (0x8030, 0xA010)]);
        assert_eq!(r, vec![(0x2000, 0x3000), (0x9000, 0xA000)]);
    }
}
