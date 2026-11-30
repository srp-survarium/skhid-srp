//! HOST_IP_SAMPLE=1 (diagnosis only, measurement M8): where a match child's world thread spends its CPU, by exe
//! function, with the callers.
//!
//! From Ready on, a timer on the world thread's own CPU clock (CLOCK_THREAD_CPUTIME_ID, every 2 ms of its CPU time,
//! user + system) sends it SIGPROF. The handler unwinds the interrupted stack through the exe's own unwind tables
//! (.pdata / UNWIND_INFO, as RtlVirtualUnwind does: the prolog's codes, chained entries, a leaf without an entry, an
//! epilog (stack release, pops, return) at the interrupted address) and stores the chain of exe return addresses (RVAs, up to
//! 48 frames, leaf first). A sample whose address is outside the exe (host code, libc, a thunk) stores that address;
//! inside `move` the chain then starts at the nearest exe return address above the stack pointer (a call
//! instruction right before it; flagged as joined by scan). Outside `move` such a sample has no exe chain.
//!
//! Only reads: no exe byte or register changes. The world thread runs on: the handler only reads its stack inside the
//! thread's stack bounds and the image. At the end the samples go to `ipsample.bin` next to host.log, with a copy of
//! /proc/self/maps (`ipsample.maps`), for an offline reader that names the functions. Line: `IPSAMPLE [end] ...`.
//!
//! Record (u32 words, [`REC`] each): flags | depth << 8, host address low, high, then the RVAs. Flags: 1 in move,
//! 2 the address is outside the exe, 4 joined by scan, 8 the unwind stopped at a bad address, 16 the depth is full.

use crate::hlog;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

const BASE: u64 = 0x2_0000_0000;
const DEPTH: usize = 48;
/// u32 words per sample
pub const REC: usize = 3 + DEPTH;
const CAP: usize = 32768;
const PERIOD_NS: i64 = 2_000_000;
const SCAN_BYTES: u64 = 8192;

pub const F_MOVE: u32 = 1;
pub const F_HOST: u32 = 2;
pub const F_SCAN: u32 = 4;
pub const F_BAD: u32 = 8;
pub const F_FULL: u32 = 16;

static ON: AtomicBool = AtomicBool::new(false);
static IN_MOVE: AtomicBool = AtomicBool::new(false);
static BUF: AtomicU64 = AtomicU64::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);
static STACK_LO: AtomicU64 = AtomicU64::new(0);
static STACK_HI: AtomicU64 = AtomicU64::new(0);
static TEXT_LO: AtomicU64 = AtomicU64::new(0);
static TEXT_HI: AtomicU64 = AtomicU64::new(0);
static PDATA: AtomicU64 = AtomicU64::new(0);
static PDATA_N: AtomicUsize = AtomicUsize::new(0);
static IMAGE_END: AtomicU64 = AtomicU64::new(0);
static TIMER: AtomicU64 = AtomicU64::new(0);

/// Around the exe's `move` (world.rs): one relaxed store each, also when sampling is off.
#[inline]
pub fn set_move(b: bool) {
    IN_MOVE.store(b, Ordering::Relaxed);
}

/// The exe's .text bounds, its .pdata (exception directory) and the image end, read from the mapped headers.
unsafe fn image_tables() -> Result<(u64, u64, u64, usize, u64), String> {
    unsafe {
        let rd16 = |a: u64| *(a as *const u16);
        let rd32 = |a: u64| *(a as *const u32);
        if rd16(BASE) != 0x5A4D {
            return Err("no MZ at the image base".into());
        }
        let nt = BASE + u64::from(rd32(BASE + 0x3C));
        let nsec = u64::from(rd16(nt + 6));
        let optsz = u64::from(rd16(nt + 20));
        let opt = nt + 24;
        if rd16(opt) != 0x20B {
            return Err("not a PE32+ optional header".into());
        }
        let size_of_image = u64::from(rd32(opt + 56));
        let exc = opt + 112 + 3 * 8;
        let (prva, psz) = (u64::from(rd32(exc)), u64::from(rd32(exc + 4)));
        if prva == 0 || psz < 12 {
            return Err("no exception directory".into());
        }
        let (mut tlo, mut thi) = (0, 0);
        for i in 0..nsec {
            let s = opt + optsz + 40 * i;
            let name = std::slice::from_raw_parts(s as *const u8, 8);
            if name.starts_with(b".text") {
                let (vsz, va) = (u64::from(rd32(s + 8)), u64::from(rd32(s + 12)));
                tlo = BASE + va;
                thi = BASE + va + vsz;
            }
        }
        if tlo == 0 {
            return Err("no .text section".into());
        }
        Ok((tlo, thi, BASE + prva, (psz / 12) as usize, BASE + size_of_image))
    }
}

/// Starts sampling on the calling (world) thread, from Ready on. `dir` gets the files at the end.
pub fn start(dir: &std::path::Path) {
    if !std::env::var("HOST_IP_SAMPLE").is_ok_and(|v| v == "1") {
        return;
    }
    let (tlo, thi, pd, pn, iend) = match unsafe { image_tables() } {
        Ok(t) => t,
        Err(e) => {
            hlog!("IPSAMPLE: not started: {e}");
            return;
        }
    };
    let (slo, shi) = crate::teb::current_stack();
    let bytes = CAP * REC * 4;
    let p = unsafe {
        libc::mmap(std::ptr::null_mut(), bytes, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE, -1, 0)
    };
    if p == libc::MAP_FAILED {
        hlog!("IPSAMPLE: not started: no buffer: {}", std::io::Error::last_os_error());
        return;
    }
    BUF.store(p as u64, Ordering::Relaxed);
    STACK_LO.store(slo as u64, Ordering::Relaxed);
    STACK_HI.store(shi as u64, Ordering::Relaxed);
    TEXT_LO.store(tlo, Ordering::Relaxed);
    TEXT_HI.store(thi, Ordering::Relaxed);
    PDATA.store(pd, Ordering::Relaxed);
    PDATA_N.store(pn, Ordering::Relaxed);
    IMAGE_END.store(iend, Ordering::Relaxed);
    let _ = std::fs::copy("/proc/self/maps", dir.join("ipsample.maps"));
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handler as *const () as usize;
        sa.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_RESTART;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(libc::SIGPROF, &sa, std::ptr::null_mut());
        let mut ev: libc::sigevent = std::mem::zeroed();
        ev.sigev_notify = libc::SIGEV_THREAD_ID;
        ev.sigev_signo = libc::SIGPROF;
        ev.sigev_notify_thread_id = libc::gettid();
        let mut t: libc::timer_t = std::ptr::null_mut();
        if libc::timer_create(libc::CLOCK_THREAD_CPUTIME_ID, &mut ev, &mut t) != 0 {
            hlog!("IPSAMPLE: not started: timer_create: {}", std::io::Error::last_os_error());
            return;
        }
        ON.store(true, Ordering::Relaxed);
        let its = libc::itimerspec {
            it_interval: libc::timespec { tv_sec: 0, tv_nsec: PERIOD_NS },
            it_value: libc::timespec { tv_sec: 0, tv_nsec: PERIOD_NS },
        };
        libc::timer_settime(t, 0, &its, std::ptr::null_mut());
        TIMER.store(t as u64, Ordering::Relaxed);
    }
    hlog!(
        "IPSAMPLE: on: every {} us of the world thread's CPU, up to {CAP} samples of {DEPTH} frames; .text {tlo:#x}..{thi:#x}, {pn} unwind entries, stack {slo:#x}..{shi:#x}",
        PERIOD_NS / 1000
    );
}

#[inline]
fn stack_read(a: u64) -> Option<u64> {
    let (lo, hi) = (STACK_LO.load(Ordering::Relaxed), STACK_HI.load(Ordering::Relaxed));
    if a >= lo && a.checked_add(8).is_some_and(|e| e <= hi) && a.is_multiple_of(8) {
        Some(unsafe { *(a as *const u64) })
    } else {
        None
    }
}

#[inline]
fn in_text(a: u64) -> bool {
    a >= TEXT_LO.load(Ordering::Relaxed) && a < TEXT_HI.load(Ordering::Relaxed)
}

#[inline]
fn img_ok(a: u64, n: u64) -> bool {
    a >= BASE && a.checked_add(n).is_some_and(|e| e <= IMAGE_END.load(Ordering::Relaxed))
}

/// The RUNTIME_FUNCTION holding `rva`: (begin, end, unwind info RVA).
fn lookup(rva: u32) -> Option<(u32, u32, u32)> {
    let (p, n) = (PDATA.load(Ordering::Relaxed), PDATA_N.load(Ordering::Relaxed));
    let at = |i: usize| unsafe {
        let e = (p + 12 * i as u64) as *const u32;
        (*e, *e.add(1), *e.add(2))
    };
    let (mut lo, mut hi) = (0usize, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let (b, e, u) = at(mid);
        if rva < b {
            hi = mid;
        } else if rva >= e {
            lo = mid + 1;
        } else {
            return Some((b, e, u));
        }
    }
    None
}

fn b(a: u64) -> u8 {
    unsafe { *(a as *const u8) }
}

/// An epilog at the interrupted address (an optional stack release by a constant or from a register, pops, then a
/// return or a jump): the caller's instruction and stack addresses, the popped registers set.
fn epilog(rip: u64, rsp: u64, regs: &mut [u64; 16]) -> Option<(u64, u64)> {
    if !img_ok(rip, 16) {
        return None;
    }
    let mut r = *regs;
    let (mut i, mut sp) = (0u64, rsp);
    let rex = b(rip);
    if rex & 0xF8 == 0x48 && b(rip + 1) == 0x83 && b(rip + 2) == 0xC4 {
        sp = sp.wrapping_add(u64::from(b(rip + 3)));
        i = 4;
    } else if rex & 0xF8 == 0x48 && b(rip + 1) == 0x81 && b(rip + 2) == 0xC4 {
        sp = sp.wrapping_add(u64::from(unsafe { *((rip + 3) as *const u32) }));
        i = 7;
    } else if rex & 0xF8 == 0x48 && b(rip + 1) == 0x8D {
        let m = b(rip + 2);
        let rm = usize::from(m & 7) + if rex & 1 != 0 { 8 } else { 0 };
        if m & 7 != 4 && m & 0x38 == 0x20 {
            match m >> 6 {
                1 => {
                    sp = r[rm].wrapping_add(b(rip + 3) as i8 as i64 as u64);
                    i = 4;
                }
                2 => {
                    sp = r[rm].wrapping_add(unsafe { *((rip + 3) as *const i32) } as i64 as u64);
                    i = 7;
                }
                _ => return None,
            }
        } else {
            return None;
        }
    }
    for _ in 0..12 {
        let c = b(rip + i);
        if (0x58..=0x5F).contains(&c) {
            r[usize::from(c - 0x58)] = stack_read(sp)?;
            sp += 8;
            i += 1;
        } else if c == 0x41 && (0x58..=0x5F).contains(&b(rip + i + 1)) {
            r[8 + usize::from(b(rip + i + 1) - 0x58)] = stack_read(sp)?;
            sp += 8;
            i += 2;
        } else {
            break;
        }
    }
    let c = b(rip + i);
    // a tail jump ends an epilog only after its add / pops (a jump alone is the function's own code)
    let jump = c == 0xE9 || (c == 0xFF && b(rip + i + 1) == 0x25) || (c == 0x48 && b(rip + i + 1) == 0xFF && b(rip + i + 2) == 0x25);
    if !(c == 0xC3 || c == 0xC2 || (i > 0 && jump)) {
        return None;
    }
    let ret = stack_read(sp)?;
    *regs = r;
    Some((ret, sp + 8))
}

/// One frame of the exe's unwind (RtlVirtualUnwind without handlers): the caller's instruction and stack addresses.
fn unwind_frame(rip: u64, rsp: u64, regs: &mut [u64; 16], first: bool) -> Option<(u64, u64)> {
    let rva = (rip - BASE) as u32;
    let Some((begin, _end, mut uw)) = lookup(rva) else {
        // a leaf without an entry: the return address is at the top of the stack
        return Some((stack_read(rsp)?, rsp + 8));
    };
    if first && let Some(r) = epilog(rip, rsp, regs) {
        return Some(r);
    }
    let off = rva - begin;
    let mut sp = rsp;
    let mut primary = true;
    for _ in 0..8 {
        let ui = BASE + u64::from(uw & !1);
        if !img_ok(ui, 4) {
            return None;
        }
        let (h0, prolog, cnt, fr) = (b(ui), b(ui + 1), b(ui + 2), b(ui + 3));
        let (ver, flags) = (h0 & 7, h0 >> 3);
        let (freg, foff) = (usize::from(fr & 15), u64::from(fr >> 4));
        let codes = ui + 4;
        if !img_ok(codes, 2 * u64::from(cnt) + 12) {
            return None;
        }
        let in_prolog = primary && off < u32::from(prolog);
        let code = |i: u64| unsafe { *((codes + 2 * i) as *const u16) };
        // the frame base: the frame register's value less its offset once the prolog has set it
        let mut frame = sp;
        if freg != 0 {
            let mut set = !in_prolog;
            if in_prolog {
                let mut i = 0u64;
                while i < u64::from(cnt) {
                    let c = code(i);
                    if (c >> 8) & 15 == 3 && u32::from(c & 0xFF) <= off {
                        set = true;
                    }
                    i += slots(c, ver);
                }
            }
            if set {
                frame = regs[freg].wrapping_sub(foff * 16);
            }
        }
        let mut i = 0u64;
        while i < u64::from(cnt) {
            let c = code(i);
            let (coff, op, info) = (u32::from(c & 0xFF), (c >> 8) & 15, usize::from(c >> 12));
            let n = slots(c, ver);
            if in_prolog && coff > off {
                i += n;
                continue;
            }
            match op {
                0 => {
                    regs[info] = stack_read(sp)?;
                    sp += 8;
                }
                1 => {
                    sp += if info == 0 { u64::from(code(i + 1)) * 8 } else { u64::from(code(i + 1)) | (u64::from(code(i + 2)) << 16) };
                }
                2 => sp += info as u64 * 8 + 8,
                3 => sp = regs[freg].wrapping_sub(foff * 16),
                4 => regs[info] = stack_read(frame.wrapping_add(u64::from(code(i + 1)) * 8))?,
                5 => regs[info] = stack_read(frame.wrapping_add(u64::from(code(i + 1)) | (u64::from(code(i + 2)) << 16)))?,
                10 => {
                    // a machine frame: the instruction and stack addresses come from it
                    let base = if info == 0 { sp } else { sp + 8 };
                    return Some((stack_read(base)?, stack_read(base + 24)?));
                }
                _ => {}
            }
            i += n;
        }
        if flags & 4 == 0 {
            break;
        }
        // chained: the primary entry's codes follow (all of them: the prolog is past)
        let ch = codes + 2 * (u64::from(cnt) + (u64::from(cnt) & 1));
        uw = unsafe { *((ch + 8) as *const u32) };
        primary = false;
    }
    Some((stack_read(sp)?, sp + 8))
}

fn slots(c: u16, ver: u8) -> u64 {
    let (op, info) = ((c >> 8) & 15, c >> 12);
    match op {
        1 => {
            if info == 0 {
                2
            } else {
                3
            }
        }
        4 | 8 => 2,
        5 | 9 => 3,
        6 => 2,
        7 => {
            if ver >= 2 {
                1
            } else {
                3
            }
        }
        _ => 1,
    }
}

/// A return address: a call instruction ends right before it.
fn after_call(q: u64) -> bool {
    if !in_text(q) || q < TEXT_LO.load(Ordering::Relaxed) + 7 {
        return false;
    }
    b(q - 5) == 0xE8
        || (b(q - 6) == 0xFF && b(q - 5) == 0x15)
        || (b(q - 2) == 0xFF && (b(q - 1) & 0xF8) == 0xD0)
        || (b(q - 2) == 0xFF && (b(q - 1) & 0xF8) == 0x10 && b(q - 1) & 7 != 4 && b(q - 1) & 7 != 5)
        || (b(q - 3) == 0xFF && (b(q - 2) & 0xF8) == 0x50 && b(q - 2) & 7 != 4)
        || (b(q - 4) == 0xFF && b(q - 3) == 0x54 && b(q - 2) == 0x24)
        || (b(q - 6) == 0xFF && (b(q - 5) & 0xF8) == 0x90 && b(q - 5) & 7 != 4)
        || (b(q - 7) == 0xFF && b(q - 6) == 0x94 && b(q - 5) == 0x24)
}

extern "C" fn handler(_sig: libc::c_int, _info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let n = COUNT.load(Ordering::Relaxed);
    if n >= CAP {
        DROPPED.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let uc = unsafe { &*(ctx as *const libc::ucontext_t) };
    let g = &uc.uc_mcontext.gregs;
    let order = [
        libc::REG_RAX, libc::REG_RCX, libc::REG_RDX, libc::REG_RBX, libc::REG_RSP, libc::REG_RBP, libc::REG_RSI, libc::REG_RDI,
        libc::REG_R8, libc::REG_R9, libc::REG_R10, libc::REG_R11, libc::REG_R12, libc::REG_R13, libc::REG_R14, libc::REG_R15,
    ];
    let mut regs = [0u64; 16];
    for (k, r) in order.iter().enumerate() {
        regs[k] = g[*r as usize] as u64;
    }
    let (mut rip, mut rsp) = (g[libc::REG_RIP as usize] as u64, regs[4]);
    let rec = unsafe { std::slice::from_raw_parts_mut((BUF.load(Ordering::Relaxed) as *mut u32).add(n * REC), REC) };
    let mut flags = if IN_MOVE.load(Ordering::Relaxed) { F_MOVE } else { 0 };
    let (mut host, mut depth) = (0u64, 0usize);
    let mut first = true;
    if !in_text(rip) {
        flags |= F_HOST;
        host = rip;
        rip = 0;
        if flags & F_MOVE != 0 {
            let mut a = rsp & !7;
            while a < rsp + SCAN_BYTES {
                match stack_read(a) {
                    Some(q) if after_call(q) => {
                        rip = q;
                        rsp = a + 8;
                        flags |= F_SCAN;
                        first = false;
                        break;
                    }
                    Some(_) => a += 8,
                    None => break,
                }
            }
        }
    }
    while rip != 0 {
        if !in_text(rip) {
            // back in the host (the caller of move): the normal end; anything else inside move is a bad address
            break;
        }
        if depth == DEPTH {
            flags |= F_FULL;
            break;
        }
        rec[3 + depth] = (rip - BASE) as u32;
        depth += 1;
        match unwind_frame(rip, rsp, &mut regs, first) {
            Some((r, s)) => {
                if s <= rsp {
                    flags |= F_BAD;
                    break;
                }
                rip = r;
                rsp = s;
                regs[4] = s;
            }
            None => {
                flags |= F_BAD;
                break;
            }
        }
        first = false;
    }
    rec[0] = flags | ((depth as u32) << 8);
    rec[1] = host as u32;
    rec[2] = (host >> 32) as u32;
    COUNT.store(n + 1, Ordering::Relaxed);
}

/// Stops sampling and writes the samples (once). On the world thread.
pub fn report(dir: &std::path::Path) {
    if !ON.swap(false, Ordering::Relaxed) {
        return;
    }
    let t = TIMER.swap(0, Ordering::Relaxed);
    unsafe {
        libc::timer_delete(t as libc::timer_t);
    }
    let n = COUNT.load(Ordering::Relaxed);
    let words = unsafe { std::slice::from_raw_parts(BUF.load(Ordering::Relaxed) as *const u32, n * REC) };
    let (mut in_move, mut host, mut scan, mut bad, mut full) = (0, 0, 0, 0, 0);
    for r in words.chunks(REC) {
        in_move += usize::from(r[0] & F_MOVE != 0);
        host += usize::from(r[0] & F_HOST != 0);
        scan += usize::from(r[0] & F_SCAN != 0);
        bad += usize::from(r[0] & F_BAD != 0);
        full += usize::from(r[0] & F_FULL != 0);
    }
    let mut out = Vec::with_capacity(24 + words.len() * 4);
    out.extend_from_slice(b"IPS1");
    out.extend_from_slice(&(REC as u32).to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&(DROPPED.load(Ordering::Relaxed) as u32).to_le_bytes());
    out.extend_from_slice(&(PERIOD_NS as u64).to_le_bytes());
    for w in words {
        out.extend_from_slice(&w.to_le_bytes());
    }
    let path = dir.join("ipsample.bin");
    let wr = std::fs::write(&path, &out);
    hlog!(
        "IPSAMPLE [end]: {n} samples ({} ms of the world thread's CPU), dropped {}; in move {in_move}, outside the exe {host} (joined by scan {scan}), unwind stopped at a bad address {bad}, depth full {full}; {} {}",
        n as i64 * PERIOD_NS / 1_000_000,
        DROPPED.load(Ordering::Relaxed),
        path.display(),
        match wr {
            Ok(()) => "written".to_string(),
            Err(e) => format!("NOT written: {e}"),
        }
    );
}
