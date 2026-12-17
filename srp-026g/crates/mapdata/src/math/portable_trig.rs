//! `sin` and `cos` of an `f32` with the same bits on every target: the placements' rotations
//! ([`super::Rotation::from_angles`]) are in the walker and bullet triangles, so in the grid and sight keys, and the offline
//! server (`srp_offline.exe`, i686-pc-windows-msvc) must name the pre-built files as the Linux server does.
//!
//! `f32::sin_cos` calls the target's libm. On Linux that is glibc's `sinf`/`cosf` (Arm's optimized-routines algorithm, at most
//! 0.56 ulp off); on 32-bit MSVC there is no `sinf`, and LLVM calls the CRT's `sin(double)` and rounds it to `f32`. The two
//! differ by an ulp on some angles: 79 of the 3,533 placement angles of the 16 live maps (sin 0.095 (`3dc28f5c`) is
//! `3dc2447a` on Linux, `3dc24479` on i686 Windows), which moved every map's grid and sight key, so the offline server found
//! none of the pre-built files (2026-12-17).
//!
//! This is glibc's algorithm (`sysdeps/ieee754/flt-32/s_sinf.c`, `s_cosf.c`, `sincosf.h`, from Arm's optimized-routines,
//! MIT OR Apache-2.0 WITH LLVM-exception) in plain IEEE operations: `f64` products and sums, one rounding each, and
//! integer arithmetic. No libm call, no fused multiply-add: SSE2 (x86_64, i686) and every other IEEE target give the same
//! bits. It is glibc's result to the last bit on every `f32` (checked over all 2^32 inputs on glibc 2.42) where glibc runs its
//! plain code, and where glibc's x86_64 ifunc runs its FMA build (a CPU with FMA and AVX2, as the map builders' and the live
//! server's) on every input below 17.27 in magnitude: the two glibc builds differ on 34 inputs, all of 17.27 to 116.3,
//! and the maps' angles are within pi. So the Linux keys of every map stay what they were.

/// glibc's `sincos_t`: the quadrant signs, the reduction's constants and the polynomials. The second table negates the cosine.
#[derive(Clone, Copy)]
struct TrigTable {
    sign: [f64; 4],
    c0: f64,
    c1: f64,
    c2: f64,
    c3: f64,
    c4: f64,
}

const fn bits64(bits: u64) -> f64 {
    f64::from_bits(bits)
}

/// 2/pi * 2^24 (`0x1.45F306DC9C883p+23`): the quadrant lands in bits 24..31 of the product (glibc on x86, no `TOINT_INTRINSICS`).
const TRIG_HPI_INV: f64 = bits64(0x4164_5f30_6dc9_c883);
/// pi/2 (`0x1.921FB54442D18p0`).
const TRIG_HPI: f64 = bits64(0x3ff9_21fb_5444_2d18);
/// 2 pi * 2^-64 (`0x1.921FB54442D18p-62`).
const TRIG_PI63: f64 = bits64(0x3c19_21fb_5444_2d18);
/// The cosine polynomial's c1..c4 (`-0x1.ffffffd0c621cp-2`, `0x1.55553e1068f19p-5`, `-0x1.6c087e89a359dp-10`,
/// `0x1.99343027bf8c3p-16`).
const TRIG_C: [f64; 4] = [
    bits64(0xbfdf_ffff_fd0c_621c),
    bits64(0x3fa5_5553_e106_8f19),
    bits64(0xbf56_c087_e89a_359d),
    bits64(0x3ef9_9343_027b_f8c3),
];
/// The sine polynomial's s1..s3 (`-0x1.555545995a603p-3`, `0x1.1107605230bc4p-7`, `-0x1.994eb3774cf24p-13`).
const TRIG_S: [f64; 3] = [bits64(0xbfc5_5554_5995_a603), bits64(0x3f81_1076_0523_0bc4), bits64(0xbf29_94eb_3774_cf24)];

const TRIG_TABLES: [TrigTable; 2] = [
    TrigTable { sign: [1.0, -1.0, -1.0, 1.0], c0: 1.0, c1: TRIG_C[0], c2: TRIG_C[1], c3: TRIG_C[2], c4: TRIG_C[3] },
    TrigTable { sign: [1.0, -1.0, -1.0, 1.0], c0: -1.0, c1: -TRIG_C[0], c2: -TRIG_C[1], c3: -TRIG_C[2], c4: -TRIG_C[3] },
];

/// 4/pi to 192 bits, 8 new bits an entry (glibc's `__inv_pio4`).
const TRIG_INV_PIO4: [u32; 24] = [
    0xa2, 0xa2f9, 0xa2_f983, 0xa2f9_836e, 0xf983_6e4e, 0x836e_4e44, 0x6e4e_4415, 0x4e44_1529, 0x4415_29fc, 0x1529_fc27,
    0x29fc_2757, 0xfc27_57d1, 0x2757_d1f5, 0x57d1_f534, 0xd1f5_34dd, 0xf534_ddc0, 0x34dd_c0db, 0xddc0_db62, 0xc0db_6295,
    0xdb62_9599, 0x6295_993c, 0x9599_3c43, 0x993c_4390, 0x3c43_9041,
];

/// The top 12 bits of `x`'s representation without the sign (glibc's `abstop12`).
fn trig_top12(x: f32) -> u32 {
    (x.to_bits() >> 20) & 0x7ff
}

/// `trig_top12` of pi/4 (`0x1.921FB6p-1f`), 2^-12, 120 and infinity.
const TRIG_TOP_PIO4: u32 = (0x3f49_0fdb >> 20) & 0x7ff;
const TRIG_TOP_TINY: u32 = (0x3980_0000 >> 20) & 0x7ff;
const TRIG_TOP_FAST: u32 = (0x42f0_0000 >> 20) & 0x7ff;
const TRIG_TOP_INF: u32 = (0x7f80_0000 >> 20) & 0x7ff;

/// glibc's `sinf_poly`: the sine of `x` (`x2` its square) for an even quadrant `n`, the table's cosine for an odd one.
fn trig_poly(x: f64, x2: f64, table: &TrigTable, n: i32) -> f32 {
    if n & 1 == 0 {
        let x3 = x * x2;
        let s1 = TRIG_S[1] + x2 * TRIG_S[2];
        let x7 = x3 * x2;
        let s = x + x3 * TRIG_S[0];
        (s + x7 * s1) as f32
    } else {
        let x4 = x2 * x2;
        let c2 = table.c3 + x2 * table.c4;
        let c1 = table.c0 + x2 * table.c1;
        let x6 = x4 * x2;
        let c = c1 + x4 * table.c2;
        (c + x6 * c2) as f32
    }
}

/// glibc's `reduce_fast` (|x| < 120): `x` less the nearest multiple of pi/2, and that multiple's quadrant.
fn trig_reduce_fast(x: f64) -> (f64, i32) {
    let scaled = x * TRIG_HPI_INV;
    let quadrant = (scaled as i32).wrapping_add(0x80_0000) >> 24;
    (x - f64::from(quadrant) * TRIG_HPI, quadrant)
}

/// glibc's `reduce_large` (`bits` of a finite |x| >= 120, the sign ignored): the remainder against pi/2 from a 32x96-bit
/// product with 4/pi, and the quadrant.
fn trig_reduce_large(bits: u32) -> (f64, i32) {
    let inv = &TRIG_INV_PIO4[((bits >> 26) & 15) as usize..];
    let shift = (bits >> 23) & 7;
    let mantissa = ((bits & 0xff_ffff) | 0x80_0000) << shift;
    let low = u64::from(mantissa.wrapping_mul(inv[0]));
    let mid = u64::from(mantissa) * u64::from(inv[4]);
    let high = u64::from(mantissa) * u64::from(inv[8]);
    let mut fixed = ((high >> 32) | (low << 32)).wrapping_add(mid);
    let quadrant = fixed.wrapping_add(1 << 61) >> 62;
    fixed = fixed.wrapping_sub(quadrant << 62);
    (fixed as i64 as f64 * TRIG_PI63, quadrant as i32)
}

/// glibc's `sinf` (`cos` false) or `cosf` (true) of `y`.
fn trig_eval(y: f32, cos: bool) -> f32 {
    let x = f64::from(y);
    let odd = i32::from(cos);
    let top = trig_top12(y);
    if top < TRIG_TOP_PIO4 {
        if top < TRIG_TOP_TINY {
            return if cos { 1.0 } else { y };
        }
        trig_poly(x, x * x, &TRIG_TABLES[0], odd)
    } else if top < TRIG_TOP_FAST {
        let (x, n) = trig_reduce_fast(x);
        let s = TRIG_TABLES[0].sign[(n & 3) as usize];
        let table = &TRIG_TABLES[usize::from(n & 2 != 0)];
        trig_poly(x * s, x * x, table, n ^ odd)
    } else if top < TRIG_TOP_INF {
        let bits = y.to_bits();
        let (x, n) = trig_reduce_large(bits);
        let turn = n + (bits >> 31) as i32;
        let s = TRIG_TABLES[0].sign[(turn & 3) as usize];
        let table = &TRIG_TABLES[usize::from(turn & 2 != 0)];
        trig_poly(x * s, x * x, table, n ^ odd)
    } else {
        // Infinity or NaN: NaN, glibc's `__math_invalidf` to the bit.
        #[allow(clippy::eq_op)]
        let nan = (y - y) / (y - y);
        nan
    }
}

/// `(sin angle, cos angle)`, the same bits on every target (the module's note): for anything a built file's key holds.
pub fn sin_cos_portable(angle: f32) -> (f32, f32) {
    (trig_eval(angle, false), trig_eval(angle, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bits that glibc gives on x86_64 Linux, in the key of every map (the module's note): two of the 79 placement angles of the
    /// live maps where i686 Windows' libm gave others, and the reductions' edges. Holds on every target.
    #[test]
    fn the_portable_sin_cos_gives_glibcs_bits() {
        let cases: [(u32, u32, u32); 10] = [
            // sin 0.095 is 0x3dc24479 by a correctly rounded sin; glibc's 0.56 ulp gives 0x3dc2447a.
            (0x3dc2_8f5c, 0x3dc2_447a, 0x3f7e_d87e),
            (0x3eec_0831, 0x3ee3_c295, 0x3f65_4693),
            (0x0000_0000, 0x0000_0000, 0x3f80_0000),
            (0x8000_0000, 0x8000_0000, 0x3f80_0000),
            (0x3f49_0fdb, 0x3f35_04f3, 0x3f35_04f3),
            (0x4049_0fdb, 0xb3bb_bd2e, 0xbf80_0000),
            (0x3980_0000, 0x3980_0000, 0x3f80_0000),
            (0x397f_ffff, 0x397f_ffff, 0x3f80_0000),
            (0x42f0_0000, 0x3f14_a2ef, 0x3f50_6e2a),
            (0x7f7f_ffff, 0xbf05_99b3, 0x3f5a_5f96),
        ];
        for (angle, sin, cos) in cases {
            let (s, c) = sin_cos_portable(f32::from_bits(angle));
            assert_eq!((s.to_bits(), c.to_bits()), (sin, cos), "angle {angle:08x}");
        }
        let (s, c) = sin_cos_portable(f32::INFINITY);
        assert!(s.is_nan() && c.is_nan());
    }

    /// `sin_cos_portable` is glibc's `sinf`/`cosf` to the last bit where both of glibc's x86_64 builds agree (below 17.27),
    /// on a spread of every exponent, and on every input below 2^-10 in magnitude.
    #[test]
    #[cfg(all(target_os = "linux", target_env = "gnu", target_arch = "x86_64"))]
    fn the_portable_sin_cos_is_glibcs_below_17() {
        let check = |bits: u32| {
            let y = f32::from_bits(bits);
            let (s, c) = sin_cos_portable(y);
            let (gs, gc) = (std::hint::black_box(y).sin(), std::hint::black_box(y).cos());
            assert_eq!((s.to_bits(), c.to_bits()), (gs.to_bits(), gc.to_bits()), "angle {bits:08x} ({y:e})");
        };
        // 17.27 is 0x418a_3adb.
        for bits in (0..0x418a_3a00u32).step_by(1021) {
            check(bits);
            check(bits | 0x8000_0000);
        }
        for bits in 0x3a7f_f000..0x3a80_1000u32 {
            check(bits);
        }
    }
}
