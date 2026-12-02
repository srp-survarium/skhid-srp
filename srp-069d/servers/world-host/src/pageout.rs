//! Cold pages of the idle base and of an idle zygote go to swap at once (item R2, `MADV_PAGEOUT`).
//!
//! Measured over a 12-minute bot match (clear_refs at its Ready, `Referenced:` per mapping): the idle base touched
//! 2.7-4.6 MB of its 128 MB resident and the idle zygote 5.6-7.3 MB of 239 MB, almost all of it the host binary and
//! libraries; the base's host anonymous memory (Rust heap with the exe file copy, stacks: 36 MB) showed 64-72 kB. With
//! swap on zram a forced reclaim took a 1 GB cgroup from 357 MB to 19 MB in 768 ms and the match's ticks stayed equal.
//!
//! So, only when the system has swap or zram (/proc/swaps lists one), two regions go out with `MADV_PAGEOUT` (Linux
//! 5.4+): the host's own anonymous memory (outside the exe image and the low area) and the exe arena "resources
//! (unmanaged)" (file tables and start-up resources, read again only by resource queries). In the base right after
//! its cut, and in a zygote on an idle turn once its pre-warm and top-ups are done (again after each later top-up).
//! A page shared with another process (a zygote's page a running match still shares) is skipped by the kernel; a
//! page that went out comes back on its next access, in this process or in a fork of it (a zygote forked from a
//! paged-out base, a match from a paged-out zygote). Contents never change, so nothing the exe computes changes. A
//! match child never pages out.
//!
//! Lines: `pageout [label]: R regions, VmRSS A -> B kB, VmSwap C -> D kB in T ms (host anonymous X kB of mappings,
//! resources (unmanaged) Y kB)`, or `pageout [label]: skipped: ...`. `HOST_PAGEOUT=0` (diagnosis) turns it off.

use crate::hlog;

const MADV_PAGEOUT: i32 = 21;
/// The exe image (8 GB up to the end of .data/BSS), never paged out here.
const IMAGE: (usize, usize) = (0x2_0000_0000, 0x2_15E3_8000);
/// Index of "resources (unmanaged) allocator" in `pagemap::ARENAS`.
const UNMANAGED: usize = 15;

/// Whether /proc/swaps lists a swap device or file (a header line, then one line per swap).
pub fn swap_present_in(text: &str) -> bool {
    text.lines().skip(1).any(|l| !l.trim().is_empty())
}

/// The host's anonymous mappings of a /proc/self/maps text: private, readable and writable, no file, outside the exe
/// image and the low area, not a kernel mapping.
pub fn host_anon_ranges(maps: &str) -> Vec<(usize, usize)> {
    maps.lines()
        .filter_map(crate::pagemap::parse_maps_line)
        .filter(|m| m.readable && m.writable && !m.file)
        .filter(|m| !matches!(m.name.as_str(), "[vsyscall]" | "[vvar]" | "[vvar_vclock]" | "[vdso]"))
        .filter(|m| m.end <= IMAGE.0 || m.start >= IMAGE.1)
        .filter(|m| m.end <= crate::mem::LOW_START || m.start >= crate::mem::LOW_END)
        .map(|m| (m.start, m.end))
        .collect()
}

fn status_kb(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()))
        .unwrap_or(0)
}

/// Pages out the two cold regions of this (base or zygote) process, logged under `label`.
pub fn run(label: &str) {
    if std::env::var("HOST_PAGEOUT").is_ok_and(|v| v == "0") {
        hlog!("pageout [{label}]: skipped: diagnosis HOST_PAGEOUT=0");
        return;
    }
    let swaps = std::fs::read_to_string("/proc/swaps").unwrap_or_default();
    if !swap_present_in(&swaps) {
        hlog!("pageout [{label}]: skipped: no swap or zram in /proc/swaps (docs/guide-server.md, swap / zram)");
        return;
    }
    let t0 = std::time::Instant::now();
    let (rss0, swap0) = (status_kb("VmRSS:"), status_kb("VmSwap:"));
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let mut ranges: Vec<(usize, usize)> = host_anon_ranges(&maps);
    let anon_kb: usize = ranges.iter().map(|r| (r.1 - r.0) / 1024).sum();
    let mut unmanaged_kb = 0;
    if let Some((a, b)) = crate::mem::virtual_alloc_regions().into_iter().filter(|r| r.1 - r.0 >= 1 << 30).max_by_key(|r| r.1 - r.0) {
        let (_, s, e) = crate::pagemap::ARENAS[UNMANAGED];
        let (lo, hi) = (a + s, (a + e).min(b));
        let (lo, hi) = (lo.div_ceil(crate::mem::PAGE) * crate::mem::PAGE, hi / crate::mem::PAGE * crate::mem::PAGE);
        if hi > lo {
            ranges.push((lo, hi));
            unmanaged_kb = (hi - lo) / 1024;
        }
    }
    let mut failed = 0;
    let mut err = String::new();
    for &(a, b) in &ranges {
        if unsafe { libc::madvise(a as *mut libc::c_void, b - a, MADV_PAGEOUT) } != 0 {
            failed += 1;
            err = std::io::Error::last_os_error().to_string();
        }
    }
    let (rss1, swap1) = (status_kb("VmRSS:"), status_kb("VmSwap:"));
    hlog!(
        "pageout [{label}]: {} regions, VmRSS {rss0} -> {rss1} kB, VmSwap {swap0} -> {swap1} kB in {} ms (host anonymous {anon_kb} kB of mappings, \
         resources (unmanaged) {unmanaged_kb} kB){}",
        ranges.len(),
        t0.elapsed().as_millis(),
        if failed > 0 { format!("; {failed} refused: {err}") } else { String::new() }
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swap_shows_only_with_a_line_after_the_header() {
        let header = "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n";
        assert!(!swap_present_in(header));
        assert!(!swap_present_in(""));
        assert!(swap_present_in(&format!("{header}/dev/zram0                              partition\t1048572\t\t0\t\t100\n")));
    }

    #[test]
    fn only_the_hosts_own_anonymous_mappings_count() {
        let maps = "\
55d0c0000000-55d0c0100000 r-xp 00000000 08:20 123 /home/user/world-host
55d0c1000000-55d0c1400000 rw-p 00000000 00:00 0 [heap]
7f0000000000-7f0000800000 rw-p 00000000 00:00 0
7f0000800000-7f0000801000 ---p 00000000 00:00 0
7f1000000000-7f1000010000 rw-p 00000000 08:20 456 /usr/lib/libc.so.6
200000000-200001000 r--p 00000000 00:00 0
200a90000-215d9e000 rw-p 00000000 00:00 0
10010040000-100de8d0000 rw-p 00000000 00:00 0
7ffc00000000-7ffc00021000 rw-p 00000000 00:00 0 [stack]
ffffffffff600000-ffffffffff601000 --xp 00000000 00:00 0 [vsyscall]
";
        assert_eq!(
            host_anon_ranges(maps),
            vec![(0x55d0c1000000, 0x55d0c1400000), (0x7f0000000000, 0x7f0000800000), (0x7ffc00000000, 0x7ffc00021000)]
        );
    }
}
