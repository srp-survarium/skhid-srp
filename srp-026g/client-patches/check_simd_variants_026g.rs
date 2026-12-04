//! The native half of check_simd_variants_026g.py: runs each code hook's
//! baseline and its instruction-set variants (vostok::cpu, patch 293) on this
//! processor, on the same inputs at the same addresses, and requires the same
//! results. Built by the script with rustc for i686 Linux (std, no crate).
//!
//!     check_simd_variants_026g <arena image> <arena VA> <cases> (<kind> <level> <baseline VA> <variant VA>)...
//!
//! The arena's bytes are mapped at its own address (as in the game); the game
//! addresses a function may leave by (its exits) hold a stub that records
//! which one and the machine there. A variant the processor cannot run (the
//! game's own test: CPUID, then XGETBV for the YMM state) is reported and
//! not run. Exit 0 when every variant run matched its baseline in every case.

use std::arch::global_asm;
use std::process::exit;

/// The machine a run starts from and ends with.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Machine {
    /// EAX ECX EDX EBX ESP EBP ESI EDI (ESP: what the run left, relative to its start).
    regs: [u32; 8],
    xmm: [[u32; 4]; 8],
    mxcsr: u32,
    /// The dwords pushed before the return address, first argument first.
    stack: [u32; 4],
    pushed: u32,
    target: u32,
    /// 0: returned; else the game address it left by.
    exit: u32,
    start_esp: u32,
}

#[unsafe(no_mangle)]
static mut M: Machine = Machine {
    regs: [0; 8], xmm: [[0; 4]; 8], mxcsr: 0, stack: [0; 4], pushed: 0, target: 0, exit: 0, start_esp: 0,
};
#[unsafe(no_mangle)]
static mut HOST_ESP: u32 = 0;
#[unsafe(no_mangle)]
static mut HOST_MXCSR: u32 = 0;

global_asm!(
    ".globl run_machine",
    "run_machine:",
    "push ebx", "push esi", "push edi", "push ebp",
    "stmxcsr [HOST_MXCSR]",
    "mov [HOST_ESP], esp",
    "sub esp, 4096",
    "mov ecx, [M + 180]",          // pushed
    "2:", "test ecx, ecx", "jz 3f", "dec ecx", "push dword ptr [M + 164 + ecx*4]", "jmp 2b",
    "3:",
    "lea eax, [back]", "push eax",
    "mov [M + 192], esp",          // start_esp
    "ldmxcsr [M + 160]",
    "movdqu xmm0, [M + 32]", "movdqu xmm1, [M + 48]", "movdqu xmm2, [M + 64]", "movdqu xmm3, [M + 80]",
    "movdqu xmm4, [M + 96]", "movdqu xmm5, [M + 112]", "movdqu xmm6, [M + 128]", "movdqu xmm7, [M + 144]",
    "mov eax, [M + 0]", "mov ecx, [M + 4]", "mov edx, [M + 8]", "mov ebx, [M + 12]",
    "mov ebp, [M + 20]", "mov esi, [M + 24]", "mov edi, [M + 28]",
    "jmp dword ptr [M + 184]",
    "back:",
    "mov dword ptr [M + 188], 0",
    "jmp 4f",
    ".globl catcher",
    "catcher:",                    // a stub pushed the exit's address and jumped here
    "pop dword ptr [M + 188]",
    "4:",
    "mov [M + 0], eax", "mov [M + 4], ecx", "mov [M + 8], edx", "mov [M + 12], ebx",
    "mov [M + 16], esp", "mov [M + 20], ebp", "mov [M + 24], esi", "mov [M + 28], edi",
    "movdqu [M + 32], xmm0", "movdqu [M + 48], xmm1", "movdqu [M + 64], xmm2", "movdqu [M + 80], xmm3",
    "movdqu [M + 96], xmm4", "movdqu [M + 112], xmm5", "movdqu [M + 128], xmm6", "movdqu [M + 144], xmm7",
    "stmxcsr [M + 160]",
    "mov esp, [HOST_ESP]",
    "ldmxcsr [HOST_MXCSR]",
    "pop ebp", "pop edi", "pop esi", "pop ebx",
    "ret",
);

unsafe extern "C" {
    fn run_machine();
    fn catcher();
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i32) -> *mut u8;
}

const PROT_ALL: i32 = 7;
const MAP_PRIVATE_ANON: i32 = 0x02 | 0x20;
const MAP_FIXED_NOREPLACE: i32 = 0x10_0000;
/// Where each run's own memory lies (cuboid, box, buffers): the same for the
/// baseline and the variant.
const DATA: u32 = 0x3000_0000;
const DATA_SIZE: usize = 0x40000;

fn map(at: u32, len: usize) {
    let page = at & !0xFFF;
    let len = (len + (at - page) as usize + 0xFFF) & !0xFFF;
    // SAFETY: anonymous memory at an address this process does not use (the
    // arena's, the game's exits', DATA); the kernel refuses rather than moves.
    let got = unsafe { mmap(page as *mut u8, len, PROT_ALL, MAP_PRIVATE_ANON | MAP_FIXED_NOREPLACE, -1, 0) };
    if got as u32 != page {
        eprintln!("cannot map {page:#x} ({len:#x} bytes)");
        exit(2);
    }
}

fn write(at: u32, bytes: &[u8]) {
    // SAFETY: mapped by `map` before.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len()) };
}

fn read(at: u32, len: usize) -> Vec<u8> {
    // SAFETY: mapped by `map` before.
    unsafe { std::slice::from_raw_parts(at as *const u8, len).to_vec() }
}

/// A stub at a game address: push it, jump to the catcher.
fn stub(at: u32) {
    let catcher = catcher as *const () as usize as u32;
    let rel = catcher.wrapping_sub(at + 10);
    let mut b = vec![0x68];
    b.extend_from_slice(&at.to_le_bytes());
    b.push(0xE9);
    b.extend_from_slice(&rel.to_le_bytes());
    write(at, &b);
}

fn run(m: Machine) -> Machine {
    // SAFETY: the trampoline reads and writes M alone and comes back to here
    // with the host's registers and stack; the code it jumps to is the arena's.
    unsafe {
        M = m;
        run_machine();
        let mut out = M;
        out.regs[4] = out.regs[4].wrapping_sub(out.start_esp);
        out
    }
}

/// The level this processor runs: 0 SSE2, 1 SSE4.1, 2 AVX2 (vostok::cpu's rule).
fn level() -> u32 {
    use std::arch::x86::{__cpuid, __cpuid_count};
    let highest = __cpuid(0).eax;
    let l1 = __cpuid(1);
    let l7 = if highest >= 7 { __cpuid_count(7, 0).ebx } else { 0 };
    let has = |w: u32, b: u32| w & 1 << b != 0;
    let ymm = has(l1.ecx, 27) && {
        let low: u32;
        // SAFETY: OSXSAVE set: XGETBV runs; it reads XCR0.
        unsafe { std::arch::asm!("xgetbv", in("ecx") 0, out("eax") low, out("edx") _) };
        low & 6 == 6
    };
    let sse41 = has(l1.edx, 26) && has(l1.ecx, 0) && has(l1.ecx, 9) && has(l1.ecx, 19);
    let avx2 = sse41 && has(l1.ecx, 20) && has(l1.ecx, 23) && has(l1.ecx, 28) && ymm
        && has(l7, 5) && has(l7, 3) && has(l7, 8);
    if avx2 { 2 } else if sse41 { 1 } else { 0 }
}

/// xorshift64*, seeded per case.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
    fn chance(&mut self, in_: u32) -> bool {
        self.below(in_) == 0
    }
}

const SPECIAL: [u32; 13] = [0, 0x8000_0000, 0x7F80_0000, 0xFF80_0000, 0x3F80_0000, 0xBF80_0000, 0x7F7F_FFFF, 1,
                            0x8000_0001, 0x0080_0000, 0x7FC0_0000, 0xFFC0_0001, 0x7F80_0001];

fn float(r: &mut Rng, wild: bool) -> u32 {
    if wild && r.chance(4) {
        return SPECIAL[r.below(SPECIAL.len() as u32) as usize];
    }
    let x = (r.next() as f32 / u32::MAX as f32 - 0.5) * [2.0, 200.0, 20000.0][r.below(3) as usize];
    x.to_bits()
}

/// A case's memory and its machine: what one run of a kind starts from.
struct Case {
    memory: Vec<(u32, Vec<u8>)>,
    machine: Machine,
    /// The memory compared after the run.
    compared: Vec<(u32, usize)>,
    /// The registers compared (indices of Machine::regs) and XMM registers.
    regs: &'static [usize],
    xmm: &'static [usize],
}

const MXCSR: [u32; 2] = [0x1F80, 0x1F80 | 0x8040];

/// cuboid::test_inexact: EAX the cuboid (six planes of 14h bytes: x y z d bits), [esp+4] the box.
fn frustum(r: &mut Rng) -> Case {
    let wild = r.chance(3);
    let mut cuboid = Vec::new();
    if !wild && r.chance(2) {
        return view_frustum(r);
    }
    for _ in 0..6 {
        let n = [float(r, wild), float(r, wild), float(r, wild)];
        let far = if r.chance(20) { r.below(8) } else {
            (0..3).map(|k| u32::from(f32::from_bits(n[k]) >= 0.0) << k).sum()
        };
        let bits = if r.chance(400) { 0x40 | r.below(64) } else if r.chance(10) { r.below(64) } else { far | (far ^ 7) << 3 };
        for v in [n[0], n[1], n[2], float(r, wild), bits] {
            cuboid.extend_from_slice(&v.to_le_bytes());
        }
    }
    let mut boxed = Vec::new();
    for _ in 0..3 {
        boxed.push(float(r, wild));
    }
    for k in 0..3 {
        let min = f32::from_bits(boxed[k]);
        let max = if r.chance(8) { f32::from_bits(float(r, wild)) } else { min + (r.next() % 1000) as f32 * 0.1 };
        boxed.push(max.to_bits());
    }
    let boxed: Vec<u8> = boxed.iter().flat_map(|v| v.to_le_bytes()).collect();
    let (cuboid_at, box_at) = (DATA + r.below(16) * 4, DATA + 0x200 + r.below(16) * 4);
    let mut m = Machine { mxcsr: MXCSR[r.below(2) as usize], ..Default::default() };
    m.regs = [cuboid_at, 0x1111, 0x2222, 0x3333, 0, 0x5555, 0x6666, 0x7777];
    m.stack[0] = box_at;
    m.pushed = 1;
    Case { memory: vec![(cuboid_at, cuboid), (box_at, boxed)], machine: m,
           compared: vec![(DATA, 0x400)], regs: &[0, 3, 4, 5, 6, 7], xmm: &[] }
}

/// A camera's frustum as the game's planes (normals in, normalized, the bits
/// aabb_plane::normalize writes) and a box somewhere in front: the verdicts the
/// render's culling mostly sees.
fn view_frustum(r: &mut Rng) -> Case {
    let yaw = (r.below(6283) as f32) / 1000.0;
    let (s, c) = yaw.sin_cos();
    let (forward, right) = ([s, 0.0, c], [c, 0.0, -s]);
    let eye = [(r.below(400) as f32) - 200.0, (r.below(40) as f32), (r.below(400) as f32) - 200.0];
    let half = 0.6 + (r.below(40) as f32) / 100.0;
    let (hs, hc) = half.sin_cos();
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let plane = |n: [f32; 3], through: [f32; 3]| {
        let len = dot(n, n).sqrt();
        let n = [n[0] / len, n[1] / len, n[2] / len];
        (n, -dot(n, through))
    };
    let mix = |a: [f32; 3], ka: f32, b: [f32; 3], kb: f32| [a[0] * ka + b[0] * kb, a[1] * ka + b[1] * kb, a[2] * ka + b[2] * kb];
    let up = [0.0, 1.0, 0.0];
    let near_at = mix(eye, 1.0, forward, 0.1);
    let far_at = mix(eye, 1.0, forward, 500.0);
    let planes = [
        plane(forward, near_at),
        plane(mix(forward, -1.0, up, 0.0), far_at),
        plane(mix(forward, hs, right, hc), eye),
        plane(mix(forward, hs, right, -hc), eye),
        plane(mix(forward, hs, up, hc), eye),
        plane(mix(forward, hs, up, -hc), eye),
    ];
    let mut cuboid = Vec::new();
    for (n, d) in planes {
        let far: u32 = (0..3).map(|k| u32::from(n[k] >= 0.0) << k).sum();
        for v in [n[0].to_bits(), n[1].to_bits(), n[2].to_bits(), d.to_bits(), far | (far ^ 7) << 3] {
            cuboid.extend_from_slice(&v.to_le_bytes());
        }
    }
    let at = mix(eye, 1.0, mix(forward, (r.below(600) as f32) - 50.0, right, (r.below(600) as f32) - 300.0), 1.0);
    let size = 0.2 + (r.below(4000) as f32) / 100.0;
    let lo = [at[0], at[1] + (r.below(60) as f32) - 30.0, at[2]];
    let boxed: Vec<u8> = [lo[0], lo[1], lo[2], lo[0] + size, lo[1] + size, lo[2] + size]
        .iter().flat_map(|v| v.to_bits().to_le_bytes()).collect();
    let (cuboid_at, box_at) = (DATA + r.below(16) * 4, DATA + 0x200 + r.below(16) * 4);
    let mut m = Machine { mxcsr: MXCSR[r.below(2) as usize], ..Default::default() };
    m.regs = [cuboid_at, 0x1111, 0x2222, 0x3333, 0, 0x5555, 0x6666, 0x7777];
    m.stack[0] = box_at;
    m.pushed = 1;
    Case { memory: vec![(cuboid_at, cuboid), (box_at, boxed)], machine: m,
           compared: vec![(DATA, 0x400)], regs: &[0, 3, 4, 5, 6, 7], xmm: &[] }
}

const CB_DATA: usize = 0x58;
const CB_SIZE: usize = 0x5C;
const CB_CHANGED: usize = 0x64;

/// A constant buffer (0x68 bytes) at DATA, its shadow block after it: the
/// shadow (`size`), the upload's state and 12 bytes, the copy as uploaded.
fn buffer(r: &mut Rng, size: u32, shadow_at: u32) -> (Vec<u8>, Vec<u8>) {
    let mut cb = vec![0u8; 0x68];
    cb[CB_DATA..CB_DATA + 4].copy_from_slice(&shadow_at.to_le_bytes());
    cb[CB_SIZE..CB_SIZE + 4].copy_from_slice(&size.to_le_bytes());
    cb[CB_CHANGED] = u8::from(!r.chance(8));
    let size = size as usize;
    let mut block: Vec<u8> = (0..2 * size + 16).map(|_| r.next() as u8).collect();
    // the copy mostly equal to the shadow, a few bytes differing
    let (shadow, rest) = block.split_at_mut(size);
    let (trailer, copy) = rest.split_at_mut(16);
    copy.copy_from_slice(shadow);
    let state: u32 = if r.chance(6) { 0 } else { 1 };
    trailer[..4].copy_from_slice(&state.to_le_bytes());
    if !r.chance(3) && size > 0 {
        for _ in 0..1 + r.below(3) {
            let at = r.below(size as u32) as usize;
            copy[at] ^= 1 << r.below(8);
        }
    }
    (cb, block)
}

fn size(r: &mut Rng) -> u32 {
    16 * [1, 2, 3, 4, 5, 8, 16, 63, 64, 180, 256][r.below(11) as usize]
}

/// set_memory: EAX the source, ECX the bytes, ESI the offset, [esp+4] the buffer.
fn set_memory(r: &mut Rng) -> Case {
    let size = size(r);
    let shadow_at = DATA + 0x100 + r.below(16);
    let (cb, block) = buffer(r, size, shadow_at);
    let offset = if r.chance(10) { size + r.below(64) } else { r.below(size) & !if r.chance(2) { 3 } else { 0 } };
    let count = match r.below(5) {
        0 => 4,
        1 => r.below(16),
        _ => r.below(size + 64),
    };
    // the source: the shadow's bytes there, a few differing
    let source_at = DATA + 0x20000 + r.below(16);
    let mut source: Vec<u8> = (0..count as usize + 64).map(|_| r.next() as u8).collect();
    for (i, b) in source.iter_mut().enumerate() {
        let at = offset as usize + i;
        if at < size as usize && !r.chance(200) {
            *b = block[at];
        }
    }
    if r.chance(3) {
        let n = source.len();
        source[r.below(n as u32) as usize] ^= 0x80;
    }
    let mut m = Machine { mxcsr: 0x1F80, ..Default::default() };
    m.regs = [source_at, count, 0xABCD_EF00 | r.below(256), 0x3333, 0, 0x5555, offset, 0x7777];
    for k in 0..8 {
        m.xmm[k] = [r.next(), r.next(), r.next(), r.next()];
    }
    m.stack[0] = DATA;
    m.pushed = 1;
    Case { memory: vec![(DATA, cb), (shadow_at, block), (source_at, source)], machine: m,
           compared: vec![(DATA, 0x2400)], regs: &[0, 1, 2, 3, 4, 5, 6, 7], xmm: &[0, 1, 2, 3, 4, 5, 6, 7] }
}

/// update: ESI the buffer; returns, or goes on to the game's Map at its exit.
fn update(r: &mut Rng) -> Case {
    let size = size(r);
    let shadow_at = DATA + 0x100 + r.below(16);
    let (cb, block) = buffer(r, size, shadow_at);
    let mut m = Machine { mxcsr: 0x1F80, ..Default::default() };
    m.regs = [0x1111, 0x2222, 0x4444, 0x3333, 0, 0x5555, DATA, 0x7777];
    Case { memory: vec![(DATA, cb), (shadow_at, block)], machine: m,
           compared: vec![(DATA, 0x2400)], regs: &[0, 1, 2, 3, 4, 5, 6, 7], xmm: &[] }
}

/// Every game address the kinds' functions may leave by.
const EXITS: [u32; 2] = [
    0xF2BC6,  // cuboid::test_inexact past its first three instructions (frustum_test_026g.asm's .game)
    0x3DDFDD, // shader_constant_buffer::update's Map (constant_upload_026g.asm's .upload)
];

fn start(case: &Case, target: u32) -> Machine {
    write(DATA, &vec![0u8; DATA_SIZE]);
    for (at, bytes) in &case.memory {
        write(*at, bytes);
    }
    run(Machine { target, ..case.machine })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let num = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), if s.starts_with("0x") { 16 } else { 10 }).unwrap();
    let image = std::fs::read(&args[1]).expect("the arena's image");
    let va = num(&args[2]);
    let cases = num(&args[3]);
    let timed = std::env::var_os("SIMD_TIMED").is_some();
    map(va, image.len());
    write(va, &image);
    map(DATA, DATA_SIZE);
    for exit_at in EXITS {
        map(exit_at, 16);
        stub(exit_at);
    }
    let here = level();
    println!("this processor's level: {}", ["sse2", "sse4.1", "avx2"][here as usize]);
    let mut failed = false;
    for pair in args[4..].chunks(4) {
        let (kind, needs, baseline, variant) = (pair[0].as_str(), num(&pair[1]), num(&pair[2]), num(&pair[3]));
        if needs > here {
            println!("{kind}: its level-{needs} variant NOT RUN (this processor lacks it)");
            failed = true;
            continue;
        }
        let make: fn(&mut Rng) -> Case = match kind {
            "frustum" => frustum,
            "set_memory" => set_memory,
            "update" => update,
            _ => {
                println!("{kind}: no driver");
                exit(2);
            }
        };
        let (mut differ, mut exits) = (0, std::collections::BTreeMap::<u32, u32>::new());
        let mut verdicts = std::collections::BTreeMap::<u32, u32>::new();
        for i in 0..cases {
            let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ (u64::from(i) + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
            let case = make(&mut r);
            let a = start(&case, baseline);
            let mem_a: Vec<_> = case.compared.iter().map(|&(at, n)| read(at, n)).collect();
            let b = start(&case, variant);
            let mem_b: Vec<_> = case.compared.iter().map(|&(at, n)| read(at, n)).collect();
            *exits.entry(a.exit).or_default() += 1;
            *verdicts.entry(a.regs[0]).or_default() += 1;
            // MXCSR's control bits (its sticky exception flags: a variant that tests more planes
            // raises more of them, as patch 220 already does against the game's loop; every
            // exception is masked)
            let same = a.exit == b.exit && a.mxcsr & !0x3F == b.mxcsr & !0x3F && mem_a == mem_b
                && case.regs.iter().all(|&k| a.regs[k] == b.regs[k])
                && case.xmm.iter().all(|&k| a.xmm[k] == b.xmm[k]);
            if !same {
                differ += 1;
                if differ <= 5 {
                    println!("{kind} case {i}: baseline {a:x?}\n  variant {b:x?}\n  memory same: {}", mem_a == mem_b);
                }
            }
        }
        let how: Vec<String> = exits.iter().map(|(e, n)| if *e == 0 { format!("returned {n}") } else { format!("left by {e:#x} {n}") }).collect();
        let results: std::collections::BTreeMap<u32, u32> = if kind == "frustum" { verdicts } else { Default::default() };
        let results: Vec<String> = results.iter().map(|(v, n)| format!("EAX {v}: {n}")).collect();
        println!("{kind}: {cases} cases, {differ} differ ({}{}{})", how.join(", "), if results.is_empty() { "" } else { "; " },
                 results.join(", "));
        failed |= differ > 0;
        if timed {
            // cycles a call more than the trampoline's (a target that only returns), the same cases
            let null = va + image.iter().position(|&b| b == 0xC3).expect("a ret in the arena") as u32;
            let typical: fn(&mut Rng) -> Case = if kind == "frustum" { view_frustum } else { make };
            let picked: Vec<Case> = (0..512u64).map(|i| typical(&mut Rng(i * 7 + 1))).collect();
            let mut cycles = [0u64; 3];
            for _ in 0..40 {
                for case in &picked {
                    for (k, target) in [null, baseline, variant].into_iter().enumerate() {
                        for (at, bytes) in &case.memory {
                            write(*at, bytes);
                        }
                        // SAFETY: RDTSC reads the time-stamp counter.
                        let t0 = unsafe { std::arch::x86::_rdtsc() };
                        run(Machine { target, ..case.machine });
                        cycles[k] += unsafe { std::arch::x86::_rdtsc() } - t0;
                    }
                }
            }
            let per = |k: usize| (cycles[k].saturating_sub(cycles[0])) as f64 / (40.0 * 512.0);
            println!("{kind}: baseline {:.1} cycles a call, variant {:.1} (TSC, past the trampoline's {:.1})",
                     per(1), per(2), cycles[0] as f64 / (40.0 * 512.0));
        }
    }
    exit(i32::from(failed));
}
