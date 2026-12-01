//! HOST_ARENA_STATS=1 (diagnosis only, measurement M4): how much of each exe arena is free but still resident.
//!
//! The engine keeps its arenas in a vector that [0x200AA7210] points to ({begin, end} at the pointer, 0x20 bytes per
//! entry, the arena object at +0): the start-up statistics loop 0x20008D7C0 loads the pointer (0x20008D807), reads end
//! at +8 and begin at +0 (0x20008D80E, 0x20008D812), walks it and calls `base_allocator::dump_statistics` 0x2000965C0 for
//! each (the call at 0x20008D8AE), which prints the name at [arena + 0x18] and the arena's own size / used figures
//! (virtual slots +0x10 / +0x18). A Doug Lea arena (vtable 0x200926B08 `doug_lea_allocator`, 0x20094E738
//! `doug_lea_mt_allocator`) keeps its dlmalloc mspace at [arena + 0x28]: both slots pass it to the mspace's mallinfo
//! 0x2000B3590 (0x2000979DE..0x2000979E7, 0x200097A8E..0x200097A97, 0x2000B6D8B..0x2000B6D97). Freed dlmalloc blocks
//! keep their pages resident.
//!
//! This walk only reads: the mspace's own fields (dlmalloc 2.8 `malloc_state`: topsize +0x10, least_addr +0x18, top
//! +0x28) and the chunk headers from the mspace's own chunk (mstate - 0x10) up to the top chunk; then, for every free
//! chunk and the top, the pages wholly inside its free payload (from +0x40, past dlmalloc's free-chunk links, to its
//! end) are looked up in /proc/self/pagemap. No exe code is called, so no arena changes (calling dump_statistics would
//! allocate in an arena and could move later allocations). A walk that meets a header it cannot follow (another
//! segment, a thread allocating meanwhile) stops there and says so.
//!
//! Lines: `ARENA [label] NAME: ...` per arena and `ARENA [label] all Doug Lea arenas: ...`, at the base's cut, a
//! zygote's ready, a match's Ready and its end (`run::diag_memory`).

use crate::hlog;
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

/// Reads HOST_ARENA_STATS once at start (zygotes and match children inherit it).
pub fn init_from_env() -> bool {
    let on = std::env::var("HOST_ARENA_STATS").is_ok_and(|v| v == "1");
    ON.store(on, Ordering::Relaxed);
    on
}

const ARENA_VECTOR: u64 = 0x2_00AA_7210;
const ENTRY: u64 = 0x20;
const VT_DOUG_LEA: u64 = 0x2_0092_6B08;
const VT_DOUG_LEA_MT: u64 = 0x2_0094_E738;
const MSPACE_AT: u64 = 0x28;
const NAME_AT: u64 = 0x18;
/// dlmalloc: PINUSE 1, CINUSE 2, FLAG4 4; a fencepost head is INUSE_BITS | 8.
const FENCEPOST: u64 = 0xB;
/// Bytes at the start of a free chunk dlmalloc uses: prev_foot +0, head +8, fd +0x10, bk +0x18, and in a large (tree)
/// chunk child[2] +0x20 / +0x28 (the tree walk 0x2000B47F3 reads [chunk + 0x20 + 8 x side]), parent +0x30 and index
/// +0x38. A trim that zeroed a parent at +0x30 broke a later unlink and the tree walk then read a reused chunk
/// (0x2000B4850, a PvP replay); so 0x40.
pub const FREE_LINKS: u64 = 0x40;
/// The most chunks one walk follows.
const MAX_CHUNKS: u64 = 20_000_000;

/// One arena's chunk walk.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChunkWalk {
    pub used_bytes: u64,
    pub used_chunks: u64,
    pub free_bytes: u64,
    pub free_chunks: u64,
    pub top_bytes: u64,
    /// free payload ranges [lo, hi) of the free chunks and the top
    pub free_ranges: Vec<(u64, u64)>,
    /// why the walk stopped before the top (None: it reached the top)
    pub stopped: Option<String>,
}

/// Walks dlmalloc chunks from `first` to `top` with `rd(address)` reading one u64. `topsize` = the mspace's top size.
pub fn walk_chunks(rd: impl Fn(u64) -> u64, first: u64, top: u64, topsize: u64) -> ChunkWalk {
    walk_chunks_with(rd, first, top, topsize, |_, _| {})
}

/// [`walk_chunks`], calling `on_used(chunk, size)` for every chunk in use.
pub fn walk_chunks_with(rd: impl Fn(u64) -> u64, first: u64, top: u64, topsize: u64, mut on_used: impl FnMut(u64, u64)) -> ChunkWalk {
    let mut w = ChunkWalk::default();
    let mut q = first;
    let mut n = 0;
    loop {
        if q == top {
            w.top_bytes = topsize;
            w.free_ranges.push((top + FREE_LINKS, top + topsize));
            return w;
        }
        if q > top {
            w.stopped = Some(format!("chunk {q:#x} past the top {top:#x}"));
            return w;
        }
        n += 1;
        if n > MAX_CHUNKS {
            w.stopped = Some(format!("more than {MAX_CHUNKS} chunks"));
            return w;
        }
        let head = rd(q + 8);
        let size = head & !7;
        if head == FENCEPOST || size < 0x20 {
            w.stopped = Some(format!("header {head:#x} at {q:#x} (another segment, or a chunk changed meanwhile)"));
            return w;
        }
        if head & 3 == 1 {
            w.free_bytes += size;
            w.free_chunks += 1;
            w.free_ranges.push((q + FREE_LINKS, q + size));
        } else {
            w.used_bytes += size;
            w.used_chunks += 1;
            on_used(q, size);
        }
        q += size;
    }
}

/// The pages wholly inside [lo, hi), as [first page, end page) addresses.
pub fn whole_pages(lo: u64, hi: u64) -> Option<(u64, u64)> {
    let p = crate::mem::PAGE as u64;
    let a = lo.div_ceil(p) * p;
    let b = hi / p * p;
    (b > a).then_some((a, b))
}

pub fn rd(a: u64) -> u64 {
    unsafe { std::ptr::read_volatile(a as *const u64) }
}

fn cstr(p: u64) -> String {
    if p < 0x10000 {
        return "?".into();
    }
    unsafe { std::ffi::CStr::from_ptr(p as *const std::ffi::c_char) }.to_string_lossy().chars().take(64).collect()
}

/// One entry of the exe's arena vector: the arena object, its vtable and its name.
pub struct Arena {
    pub obj: u64,
    pub vt: u64,
    pub name: String,
}

impl Arena {
    /// The single-threaded Doug Lea arena (no lock; constructor 0x200096FB0).
    pub fn single_threaded(&self) -> bool {
        self.vt == VT_DOUG_LEA
    }

    /// The thread id of the arena's last user: the Doug Lea arena stamps the calling thread's id at +0x38 (constructor
    /// 0x200096FFE..0x200097004, every method again, 0x2000979A0..0x2000979AB).
    pub fn last_user(&self) -> u32 {
        unsafe { std::ptr::read_volatile((self.obj + LAST_USER_AT) as *const u32) }
    }
}

/// A Doug Lea arena's mspace as the walk needs it.
pub struct Mspace {
    pub m: u64,
    pub first: u64,
    pub top: u64,
    pub topsize: u64,
}

const LAST_USER_AT: u64 = 0x38;

/// The arenas in the exe's arena vector (Err: the vector is not readable as a list).
pub fn arenas() -> Result<Vec<Arena>, String> {
    let v = rd(ARENA_VECTOR);
    let (b, e) = if v < 0x10000 { (0, 0) } else { (rd(v), rd(v + 8)) };
    if b == 0 || e < b || (e - b) / ENTRY > 256 {
        return Err(format!("the arena vector [{ARENA_VECTOR:#x}] = {v:#x} -> {b:#x}..{e:#x} is not readable as a list"));
    }
    Ok((0..(e - b) / ENTRY)
        .map(|i| rd(b + i * ENTRY))
        .filter(|&a| a != 0)
        .map(|a| Arena { obj: a, vt: rd(a), name: cstr(rd(a + NAME_AT)) })
        .collect())
}

/// A Doug Lea arena's mspace, Err (why) when the arena is not one or its mspace does not read as expected.
pub fn mspace(a: &Arena) -> Result<Mspace, String> {
    if a.vt != VT_DOUG_LEA && a.vt != VT_DOUG_LEA_MT {
        return Err(format!("object {:#x}, vtable {:#x}: not a Doug Lea arena", a.obj, a.vt));
    }
    let m = rd(a.obj + MSPACE_AT);
    if m < 0x10000 {
        return Err(format!("mspace {m:#x} not as expected"));
    }
    let (topsize, least, top) = (rd(m + 0x10), rd(m + 0x18), rd(m + 0x28));
    let first = m.wrapping_sub(0x10);
    if top == 0 || least > first || top < first || rd(top + 8) & !7 != topsize {
        return Err(format!(
            "mspace {m:#x} not as expected (least_addr {least:#x}, top {top:#x}, topsize {topsize:#x}, top head {:#x})",
            if top != 0 { rd(top + 8) } else { 0 }
        ));
    }
    Ok(Mspace { m, first, top, topsize })
}

/// The `ARENA [label] ...` lines (nothing without HOST_ARENA_STATS=1).
pub fn report(label: &str) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let t0 = std::time::Instant::now();
    let f = match std::fs::File::open("/proc/self/pagemap") {
        Ok(f) => f,
        Err(e) => {
            hlog!("ARENA [{label}] /proc/self/pagemap: {e}");
            return;
        }
    };
    let bit56 = crate::pagemap::bit56_works(&f);
    let list = match arenas() {
        Ok(l) => l,
        Err(e) => {
            hlog!("ARENA [{label}] {e}");
            return;
        }
    };
    let mut tot = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut arenas = 0;
    for a in &list {
        let name = &a.name;
        let Mspace { m, first, top, topsize } = match mspace(a) {
            Ok(s) => s,
            Err(e) => {
                hlog!("ARENA [{label}] {name}: {e}: not walked");
                continue;
            }
        };
        let w = walk_chunks(rd, first, top, topsize);
        let (mut present, mut private) = (0u64, 0u64);
        for &(lo, hi) in &w.free_ranges {
            if let Some((pa, pb)) = whole_pages(lo, hi) {
                let (p, x) = crate::pagemap::count_range(&f, pa as usize, pb as usize, bit56);
                present += p;
                private += x;
            }
        }
        arenas += 1;
        tot = (tot.0 + w.used_bytes, tot.1 + w.free_bytes, tot.2 + w.top_bytes, tot.3 + present, tot.4 + private);
        hlog!(
            "ARENA [{label}] {name}: mspace {m:#x}, walked {first:#x}..{:#x}: in use {} kB ({} chunks), free {} kB ({} chunks) + top {} kB; \
             free pages present {} kB, of them private {} kB{}",
            top + topsize,
            w.used_bytes / 1024,
            w.used_chunks,
            w.free_bytes / 1024,
            w.free_chunks,
            w.top_bytes / 1024,
            present * 4,
            private * 4,
            w.stopped.map_or(String::new(), |s| format!("; walk stopped: {s}"))
        );
    }
    hlog!(
        "ARENA [{label}] all {arenas} Doug Lea arenas: in use {} kB, free {} kB + top {} kB; free pages present {} kB, of them private {} kB ({}; {} ms)",
        tot.0 / 1024,
        tot.1 / 1024,
        tot.2 / 1024,
        tot.3 * 4,
        tot.4 * 4,
        if bit56 { "private = exclusively mapped" } else { "bit 56 not seen: private = every present anonymous page" },
        t0.elapsed().as_millis()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake segment: chunks of (size, in use), then the top.
    fn segment(chunks: &[(u64, bool)], topsize: u64) -> (std::collections::HashMap<u64, u64>, u64, u64) {
        let mut mem = std::collections::HashMap::new();
        let first = 0x10_0000u64;
        let mut q = first;
        for &(size, used) in chunks {
            mem.insert(q + 8, size | if used { 3 } else { 1 });
            q += size;
        }
        mem.insert(q + 8, topsize | 1);
        (mem, first, q)
    }

    #[test]
    fn the_walk_sums_used_free_and_top_chunks_and_their_free_payloads() {
        let (mem, first, top) = segment(&[(0x3C0, true), (0x2000, false), (0x40, true), (0x5000, false)], 0x10000);
        let w = walk_chunks(|a| *mem.get(&a).unwrap_or(&0), first, top, 0x10000);
        assert_eq!((w.used_bytes, w.used_chunks), (0x400, 2));
        assert_eq!((w.free_bytes, w.free_chunks, w.top_bytes), (0x7000, 2, 0x10000));
        assert_eq!(w.free_ranges, vec![(first + 0x3C0 + 0x40, first + 0x23C0), (first + 0x2400 + 0x40, first + 0x7400), (top + 0x40, top + 0x10000)]);
        assert_eq!(w.stopped, None);
    }

    #[test]
    fn the_walk_stops_at_a_header_it_cannot_follow() {
        let (mut mem, first, top) = segment(&[(0x100, true), (0x100, false)], 0x1000);
        mem.insert(first + 0x100 + 8, FENCEPOST);
        let w = walk_chunks(|a| *mem.get(&a).unwrap_or(&0), first, top, 0x1000);
        assert_eq!(w.used_chunks, 1);
        assert!(w.stopped.unwrap().contains("another segment"));
        let w = walk_chunks(|_| 0, first, top, 0x1000);
        assert!(w.stopped.is_some(), "a zero header is not followed");
    }

    #[test]
    fn only_whole_pages_inside_a_free_payload_count() {
        assert_eq!(whole_pages(0x1030, 0x3000), Some((0x2000, 0x3000)));
        assert_eq!(whole_pages(0x1000, 0x3000), Some((0x1000, 0x3000)));
        assert_eq!(whole_pages(0x1030, 0x2fff), None);
    }
}
