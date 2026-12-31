//! The processor's instruction sets beyond the build's baseline (patch 293).
//!
//! The arena is built for SSE2 (target-cpu pentium4, link_026g.py), which every
//! processor the game runs on has. A hot function may have variants in newer
//! instructions (a code hook's `variants`, hooks_026g.py): the exe jumps to
//! its baseline, and [`start`] points the site at the best variant this
//! processor runs, once, at the process's start, before any other thread
//! runs the game's code. Nothing is checked per call, and a variant is
//! reached only through that jump, written only for a level [`read`] found:
//!
//! - CPUID's leaves read only up to the highest it has (leaf 7 past it
//!   answers another leaf's words on Intel);
//! - AVX needs the OS to save the YMM registers at a thread switch: XGETBV
//!   (run only when CPUID says the OS enabled XSAVE, OSXSAVE) must show the
//!   SSE and AVX states in XCR0. A processor with AVX under an OS or a
//!   hypervisor that does not save them is SSE4.1 here. Wine runs both
//!   instructions natively, so the answer is the Linux kernel's;
//! - a variant leaves the upper YMM halves clean (VZEROUPPER) before it
//!   returns to the game's SSE code.
//!
//! The same read gives the CRC's carry-less multiply ([`Carryless`]).
//! `SKHID_SIMD=sse2` (or `sse4.1`) caps what is used, for tests.

use core::arch::x86::{__cpuid, __cpuid_count, _mm_cvtepi32_ps, _mm_cvttps_epi32, _mm_sqrt_ps};
use core::simd::f32x4;
use core::sync::atomic::{AtomicU8, Ordering};

use super::context::Context;
use super::hook::{InstallRefused, Thread};

/// Four square roots at once (`core::simd` has none without `std`), each rounded as one alone.
#[inline(always)]
pub fn roots(of: f32x4) -> f32x4 {
    // SAFETY: SSE is in the build's baseline (above).
    unsafe { _mm_sqrt_ps(of.into()) }.into()
}

/// The whole parts of four numbers at once: of what an `i32` holds, and -2^31 of anything else.
#[inline(always)]
pub fn whole(of: f32x4) -> f32x4 {
    // SAFETY: SSE2 is in the build's baseline (above).
    unsafe { _mm_cvtepi32_ps(_mm_cvttps_epi32(of.into())) }.into()
}

/// The instruction-set levels the variants are written for, each with
/// everything below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The build's baseline: SSE2.
    Sse2,
    /// SSE3, SSSE3 and SSE4.1 (all but the oldest AMD processors, from
    /// Intel's Core 2 of 2008 on).
    Sse41,
    /// AVX and AVX2 with the OS saving the YMM registers, BMI1, BMI2,
    /// SSE4.2 and POPCNT (Intel from Haswell, 2013; AMD from Zen, 2017).
    Avx2,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Sse2 => "sse2",
            Level::Sse41 => "sse4.1",
            Level::Avx2 => "avx2",
        }
    }
}

/// Proof that the processor multiplies carry-less (PCLMULQDQ): made only
/// here, from CPUID.
#[derive(Clone, Copy, Debug)]
pub struct Carryless(());

/// What the game uses of the processor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Features {
    level: Level,
    carryless: bool,
}

impl Features {
    const BASELINE: Features = Features { level: Level::Sse2, carryless: false };

    pub fn level(&self) -> Level {
        self.level
    }

    pub fn carryless(&self) -> Option<Carryless> {
        self.carryless.then_some(Carryless(()))
    }

    fn word(self) -> u8 {
        self.level as u8 | u8::from(self.carryless) << 2
    }

    fn of_word(word: u8) -> Features {
        let level = match word & 3 {
            2 => Level::Avx2,
            1 => Level::Sse41,
            _ => Level::Sse2,
        };
        Features { level, carryless: word & 4 != 0 }
    }
}

/// What a test caps the features at (`SKHID_SIMD`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    /// Everything [`read`] found.
    Found,
    /// Nothing past SSE4.1.
    Sse41,
    /// The baseline alone: no variant, no carry-less CRC.
    Sse2,
}

/// [`start`]'s choice (Features::word), the baseline before it.
static CHOSEN: AtomicU8 = AtomicU8::new(0);
/// [`start`] has run.
static STARTED: AtomicU8 = AtomicU8::new(0);

/// What the game uses: [`start`]'s choice (the baseline before it; the host
/// tests read the processor).
pub fn features() -> Features {
    if cfg!(test) {
        return read().features();
    }
    Features::of_word(CHOSEN.load(Ordering::Relaxed))
}

/// CPUID's and XGETBV's words, as read.
#[derive(Clone, Copy, Debug)]
pub struct Read {
    /// Leaf 1's ECX and EDX.
    leaf1: (u32, u32),
    /// Leaf 7's EBX (0 past the highest leaf).
    leaf7: u32,
    /// XCR0, when the OS enabled XSAVE.
    xcr0: Option<u32>,
}

/// The instruction sets the log line names: the word (0 leaf 1 ECX, 1 leaf 1
/// EDX, 2 leaf 7 EBX) and the bit.
const NAMED: [(&str, u8, u32); 13] = [
    ("sse2", 1, 26), ("sse3", 0, 0), ("ssse3", 0, 9), ("sse4.1", 0, 19), ("sse4.2", 0, 20), ("popcnt", 0, 23),
    ("pclmul", 0, 1), ("avx", 0, 28), ("f16c", 0, 29), ("fma", 0, 12), ("avx2", 2, 5), ("bmi1", 2, 3), ("bmi2", 2, 8),
];
/// Leaf 1 ECX's OSXSAVE: the OS enabled XSAVE (and XGETBV runs).
const OSXSAVE: u32 = 27;
/// XCR0's SSE and AVX states.
const YMM_SAVED: u32 = 6;

impl Read {
    fn has(&self, name: &str) -> bool {
        NAMED.iter().any(|&(n, word, bit)| {
            let words = [self.leaf1.0, self.leaf1.1, self.leaf7];
            n == name && words[word as usize] & 1 << bit != 0
        })
    }

    /// The OS saves the YMM registers.
    pub fn ymm_saved(&self) -> bool {
        self.xcr0.is_some_and(|xcr0| xcr0 & YMM_SAVED == YMM_SAVED)
    }

    /// Each named set, and whether the processor has it.
    pub fn named(&self) -> impl Iterator<Item = (&'static str, bool)> + '_ {
        NAMED.iter().map(|&(name, _, _)| (name, self.has(name)))
    }

    /// What it allows.
    pub fn features(&self) -> Features {
        let all = |names: &[&str]| names.iter().all(|name| self.has(name));
        let level = if all(&["sse2", "sse3", "ssse3", "sse4.1", "sse4.2", "popcnt", "avx", "avx2", "bmi1", "bmi2"])
            && self.ymm_saved()
        {
            Level::Avx2
        } else if all(&["sse2", "sse3", "ssse3", "sse4.1"]) {
            Level::Sse41
        } else {
            Level::Sse2
        };
        Features { level, carryless: all(&["sse2", "pclmul"]) }
    }
}

/// The processor's answers (CPUID on every thread is the same).
pub fn read() -> Read {
    let highest = __cpuid(0).eax;
    let leaf1 = __cpuid(1);
    let leaf7 = if highest >= 7 { __cpuid_count(7, 0).ebx } else { 0 };
    let xcr0 = (leaf1.ecx & 1 << OSXSAVE != 0).then(|| {
        let (low, _high): (u32, u32);
        // SAFETY: XGETBV of XCR0 runs when CPUID's OSXSAVE is set (checked
        // just above); it reads a register, nothing else.
        unsafe {
            core::arch::asm!("xgetbv", in("ecx") 0, out("eax") low, out("edx") _high,
                             options(nomem, nostack, preserves_flags));
        }
        low
    });
    Read { leaf1: (leaf1.ecx, leaf1.edx), leaf7, xcr0 }
}

/// A code hook's variant (generated: `simd_variants()`, hooks_026g.py).
#[derive(Clone, Copy, Debug)]
pub struct Variant {
    site: u32,
    baseline: u32,
    variant: u32,
    needs: Level,
}

impl Variant {
    /// # Safety
    /// The exe jumps from `site` to `baseline`; `variant` takes what the
    /// baseline takes and leaves what it leaves, with `needs`' instructions.
    pub const unsafe fn new(site: u32, baseline: u32, variant: u32, needs: Level) -> Variant {
        Variant { site, baseline, variant, needs }
    }
}

/// What [`start`] did.
pub struct Started {
    pub read: Read,
    pub features: Features,
    /// The sites pointed at a variant.
    pub installed: u32,
    /// A site whose jump was not the build's, left as it was.
    pub refused: Option<InstallRefused>,
}

/// Why [`start`] did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStarted {
    /// Not memory.arenas_ready's context at the process's start, or not the
    /// first time.
    NotTheStart,
}

/// Reads the processor, keeps what the game uses (capped by `cap`) and
/// points each code hook with variants at the best one that level allows.
/// At memory.arenas_ready alone, the first time.
pub fn start(ctx: &Context<'_>, cap: Cap) -> Result<Started, NotStarted> {
    if !super::memory_profile::at_start(ctx) || STARTED.swap(1, Ordering::AcqRel) != 0 {
        return Err(NotStarted::NotTheStart);
    }
    let read = read();
    let found = read.features();
    let features = match cap {
        Cap::Found => found,
        Cap::Sse41 => Features { level: found.level.min(Level::Sse41), ..found },
        Cap::Sse2 => Features::BASELINE,
    };
    CHOSEN.store(features.word(), Ordering::Relaxed);
    let (installed, refused) = install(ctx.thread(), &super::generated::simd_variants(), features.level);
    Ok(Started { read, features, installed, refused })
}

/// Each site's best variant for `level` (a site with none it allows keeps
/// its baseline); the count written, and the first refusal.
fn install(thread: &Thread, variants: &[Variant], level: Level) -> (u32, Option<InstallRefused>) {
    let (mut installed, mut refused) = (0, None);
    for (i, v) in variants.iter().enumerate() {
        let best = variants.iter().filter(|w| w.site == v.site && w.needs <= level).max_by_key(|w| w.needs);
        // each site once: at its first row
        if variants[..i].iter().any(|w| w.site == v.site) {
            continue;
        }
        let Some(best) = best else { continue };
        // SAFETY: at the process's start (start's check): no other thread
        // runs the game's code; `best` needs no more than `level`, which
        // read() found (or less).
        match unsafe { super::hook::retarget(thread, best.site, best.baseline, best.variant) } {
            Ok(()) => installed += 1,
            Err(why) => refused = refused.or(Some(why)),
        }
    }
    (installed, refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_keeps_the_features() {
        for level in [Level::Sse2, Level::Sse41, Level::Avx2] {
            for carryless in [false, true] {
                let f = Features { level, carryless };
                assert_eq!(Features::of_word(f.word()), f);
            }
        }
        assert_eq!(Features::of_word(0), Features::BASELINE);
    }

    #[test]
    fn avx2_needs_the_os_to_save_ymm() {
        // a Haswell's words, XCR0 with and without the AVX state
        let ecx = 1 << 0 | 1 << 1 | 1 << 9 | 1 << 12 | 1 << 19 | 1 << 20 | 1 << 23 | 1 << 27 | 1 << 28 | 1 << 29;
        let haswell = |xcr0| Read { leaf1: (ecx, 1 << 26), leaf7: 1 << 3 | 1 << 5 | 1 << 8, xcr0 };
        assert_eq!(haswell(Some(7)).features().level(), Level::Avx2);
        assert_eq!(haswell(Some(3)).features().level(), Level::Sse41);
        assert_eq!(haswell(None).features().level(), Level::Sse41);
        // a Phenom II: SSE3 and POPCNT, no SSSE3
        let phenom = Read { leaf1: (1 << 0 | 1 << 23, 1 << 26), leaf7: 0, xcr0: None };
        assert_eq!(phenom.features(), Features::BASELINE);
    }
}
