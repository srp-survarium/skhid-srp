//! The engine's `vostok::math::sin`, `cos` and `atan2` (0x38FF0, 0x39000,
//! 0x79C40: `fld`, then the x87's `fsin`, `fcos` or `fpatan`, the result in
//! ST0) as a caller that stores the result as a float gets it, computed with
//! SSE2 doubles where that float is provably the same (patch 136,
//! `animation_math`).
//!
//! The x87 instructions take about 100 cycles each (25 ns on a Ryzen 5900X;
//! these below about 6). Each answer here is `None` unless the float it gives
//! is the one the x87's result rounds to; the caller then asks the game's
//! own function. The argument: the double `y` here is within 2^-50 (relative)
//! of the true value (fdlibm's kernels, < 2^-58, on a reduced argument good to
//! 2^-52), and the x87's within 2^-55 where it is used (Intel's fsin/fcos:
//! one ulp of its 64-bit mantissa after a reduction by a 66-bit pi, an
//! absolute error under 2^-60 for |x| <= 64, which is why a reduced result
//! under 1/32 is refused; fpatan: one ulp). Both round to the same float
//! unless the true value is that close to the midpoint between two floats,
//! so `y` is refused when its 29 bits under a float's 24 are within 2^18 of
//! that midpoint (2^-34 relative, far wider than both errors together).
//!
//! What the arguments can be is not assumed: anything else (NaN, an infinity,
//! |x| > 64, atan2 off its upper half plane) is refused. The tests below
//! check every float of sin and cos (and two billion pairs of atan2) against
//! this CPU's x87 (`cargo test -- --ignored`); zero differ, and with no margin
//! at all zero differ too on the Ryzen.

use core::f64::consts::{FRAC_2_PI, FRAC_PI_2, FRAC_PI_4, PI};
use core::ops::{Add, Mul, Sub};
#[cfg(feature = "simd")]
use core::simd::cmp::SimdPartialOrd;
#[cfg(feature = "simd")]
use core::simd::num::{SimdFloat, SimdUint};
#[cfg(feature = "simd")]
use core::simd::{Select, f32x4, f64x4, i64x4, u64x4};

/// pi/2's first 33 bits, and the rest (fdlibm's pio2_1, pio2_1t): k * the
/// first is exact for |k| < 2^20, and x - it is exact for a float x.
const PIO2_1: f64 = 1.570_796_326_734_125_6;
const PIO2_1T: f64 = 6.077_100_506_506_192e-11;
/// 1.5 * 2^52: adding and subtracting it rounds a double to an integer.
const ROUND: f64 = 6_755_399_441_055_744.0;

// fdlibm k_sin.c and k_cos.c, |r| <= pi/4
const S1: f64 = -1.666_666_666_666_663_2e-1;
const S2: f64 = 8.333_333_333_322_49e-3;
const S3: f64 = -1.984_126_982_985_795e-4;
const S4: f64 = 2.755_731_370_707_006_8e-6;
const S5: f64 = -2.505_076_025_340_686_3e-8;
const S6: f64 = 1.589_690_995_211_55e-10;
const C1: f64 = 4.166_666_666_666_66e-2;
const C2: f64 = -1.388_888_888_887_411e-3;
const C3: f64 = 2.480_158_728_947_673e-5;
const C4: f64 = -2.755_731_435_139_066_3e-7;
const C5: f64 = 2.087_572_321_298_175e-9;
const C6: f64 = -1.135_964_755_778_819_5e-11;

// fdlibm s_atan.c
const ATAN_HI: [f64; 4] = [4.636_476_090_008_061e-1, FRAC_PI_4, 9.827_937_232_473_29e-1, FRAC_PI_2];
const ATAN_LO: [f64; 4] = [2.269_877_745_296_168_7e-17, 3.061_616_997_868_383e-17, 1.390_331_103_123_099_8e-17, 6.123_233_995_736_766e-17];
const AT: [f64; 11] = [
    3.333_333_333_333_293e-1, -1.999_999_999_987_648_3e-1, 1.428_571_427_250_346_6e-1, -1.111_111_040_546_235_6e-1,
    9.090_887_133_436_507e-2, -7.691_876_205_044_83e-2, 6.661_073_137_387_531e-2, -5.833_570_133_790_573_5e-2,
    4.976_877_994_615_932_4e-2, -3.653_157_274_421_691_6e-2, 1.628_582_011_536_578_2e-2,
];
const PI_LO: f64 = 1.224_646_799_147_353_2e-16;

/// The widest |x| the sine and cosine take (fsin's reduction error stays
/// under 2^-60 there).
const LARGE: f32 = 64.0;
/// Under this |x| the sine is x and the cosine 1 as floats (x^3/6 and x^2/2
/// are under 2^-41 of them, a float's half step 2^-25).
const SMALL: f32 = 1.0 / 1_048_576.0;
/// A reduced (k != 0) sine or cosine under this is refused: near a zero the
/// x87's 66-bit pi is not good enough to compare with.
const NEAR_ZERO: f64 = 1.0 / 32.0;
/// The low 29 bits of a double (under a float's mantissa), their midpoint and
/// how near it a result is refused.
const LOW: u64 = (1 << 29) - 1;
const MID: i64 = 1 << 28;
const MARGIN: i64 = 1 << 18;

// The builders of the bots' maps reach these two (mapdata's source digests, crates/mapdata/built-keys.tsv): they stay as
// they are, and the pose's own, which keep a nought's sign and take four angles at once, are beside them.
fn kernel_sin(r: f64) -> f64 {
    let z = r * r;
    let v = z * r;
    let p = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
    r + v * (S1 + z * p)
}

fn kernel_cos(r: f64) -> f64 {
    let z = r * r;
    let p = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
    1.0 - (0.5 * z - z * p)
}

/// A number a kernel is worked out in: one, or four side by side with the same bits each.
trait Real: Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> {
    fn of(constant: f64) -> Self;
    /// This number's size with another's sign.
    fn signed_as(self, other: Self) -> Self;
}

impl Real for f64 {
    fn of(constant: f64) -> Self {
        constant
    }

    fn signed_as(self, other: Self) -> Self {
        self.copysign(other)
    }
}

#[cfg(feature = "simd")]
impl Real for f64x4 {
    fn of(constant: f64) -> Self {
        f64x4::splat(constant)
    }

    fn signed_as(self, other: Self) -> Self {
        self.copysign(other)
    }
}

/// Up to a quarter of pi, where a sine has its angle's sign: for a nought too, as `fsin` has it, which the sum would lose.
fn kernel_sin_in<R: Real>(r: R) -> R {
    let z = r * r;
    let v = z * r;
    let p = R::of(S2) + z * (R::of(S3) + z * (R::of(S4) + z * (R::of(S5) + z * R::of(S6))));
    (r + v * (R::of(S1) + z * p)).signed_as(r)
}

fn kernel_cos_in<R: Real>(r: R) -> R {
    let z = r * r;
    let p = z * (R::of(C1) + z * (R::of(C2) + z * (R::of(C3) + z * (R::of(C4) + z * (R::of(C5) + z * R::of(C6))))));
    R::of(1.0) - (R::of(0.5) * z - z * p)
}

/// Vertical focal length of a perspective projection with half-angle in
/// (0, pi/2): cos / sin up to pi/4, beyond it sin / cos of the angle's
/// complement (each kernel within its own range; patch 219's widest held
/// angle, 100 degrees at the hip, is a half-angle of 50).
pub fn focal_length(half_angle: f64) -> Option<f32> {
    if !(half_angle > 0.0 && half_angle < FRAC_PI_2) { return None; }
    let focal = if half_angle <= FRAC_PI_4 {
        (kernel_cos(half_angle) / kernel_sin(half_angle)) as f32
    } else {
        let complement = FRAC_PI_2 - half_angle;
        (kernel_sin(complement) / kernel_cos(complement)) as f32
    };
    (focal.is_finite() && focal > 0.0).then_some(focal)
}

/// `y` as a float, unless it is too near a float midpoint to be sure.
fn settled(y: f64) -> Option<f32> {
    let low = (y.to_bits() & LOW) as i64;
    if (low - MID).abs() <= MARGIN {
        return None;
    }
    Some(y as f32)
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Cosine,
}

fn wave(x: f32, wave: Wave) -> Option<f32> {
    let ax = x.abs();
    if ax.is_nan() || ax > LARGE {
        return None;
    }
    if ax < SMALL {
        return Some(match wave {
            Wave::Sine => x,
            Wave::Cosine => 1.0,
        });
    }
    settled(wave_double(x, wave, NEAR_ZERO)?)
}

/// The quarters of a turn taken off `x`, and its wave.
fn turned(x: f32, wave: Wave) -> (i32, f64) {
    let xd = f64::from(x);
    let kd = (xd * FRAC_2_PI + ROUND) - ROUND;
    let r = (xd - kd * PIO2_1) - kd * PIO2_1T;
    let k = kd as i32;
    let quarter = (k + match wave {
        Wave::Sine => 0,
        Wave::Cosine => 1,
    }) & 3;
    let y = match quarter {
        0 => kernel_sin_in(r),
        1 => kernel_cos_in(r),
        2 => -kernel_sin_in(r),
        _ => -kernel_cos_in(r),
    };
    (k, y)
}

/// The wave of `x` (|x| <= 64) as a double within 2^-50 of the true value,
/// unless a reduced result is under `near_zero` (where the x87's 66-bit pi
/// leaves it less sure than that, relatively).
fn wave_double(x: f32, wave: Wave, near_zero: f64) -> Option<f64> {
    let xd = f64::from(x);
    let kd = (xd * FRAC_2_PI + ROUND) - ROUND;
    let r = (xd - kd * PIO2_1) - kd * PIO2_1T;
    let k = kd as i32;
    let quarter = (k + match wave {
        Wave::Sine => 0,
        Wave::Cosine => 1,
    }) & 3;
    let y = match quarter {
        0 => kernel_sin(r),
        1 => kernel_cos(r),
        2 => -kernel_sin(r),
        _ => -kernel_cos(r),
    };
    if k != 0 && y.abs() < near_zero {
        return None;
    }
    Some(y)
}

/// `fsin` of `x` times `factor`, stored as a float (`fld x / fsin / fmul
/// factor / fstp`), when that is sure. The x87 keeps the sine's 64 bits
/// for the product and rounds it once (precision 24) or twice (53 or 64,
/// then the store): within 2^-52 of the true product either way, as this
/// double is within 2^-49; a product near a float midpoint, or past a
/// normal float's range, is refused. A reduced sine is refused only under
/// 2^-16: the x87's absolute error there (under 2^-60) is 2^-44 of it,
/// still far inside the 2^-35 a settled product is from a float midpoint.
pub fn sin_times(x: f32, factor: f32) -> Option<f32> {
    let ax = x.abs();
    if ax.is_nan() || ax > LARGE {
        return None;
    }
    let y = wave_double(x, Wave::Sine, PRODUCT_NEAR_ZERO)? * f64::from(factor);
    if !(y.abs() >= NORMAL && y.abs() <= f64::from(f32::MAX)) {
        return None;
    }
    settled(y)
}

/// The least reduced sine `sin_times` takes.
const PRODUCT_NEAR_ZERO: f64 = 1.0 / 65_536.0;

/// Twice the smallest normal float: a product under it may round as a
/// subnormal, where a float has fewer than 24 bits.
const NORMAL: f64 = 2.0 * f32::MIN_POSITIVE as f64;

/// `fsin` of `x` as a float, when that is sure.
pub fn sin(x: f32) -> Option<f32> {
    wave(x, Wave::Sine)
}

/// `fcos` of `x` as a float, when that is sure.
pub fn cos(x: f32) -> Option<f32> {
    wave(x, Wave::Cosine)
}

/// atan(t) for t >= 0 (fdlibm).
fn atan_positive(t: f64) -> f64 {
    let (part, t) = if t < 0.4375 {
        (None, t)
    } else if t < 0.6875 {
        (Some(0), (2.0 * t - 1.0) / (2.0 + t))
    } else if t < 1.1875 {
        (Some(1), (t - 1.0) / (t + 1.0))
    } else if t < 2.4375 {
        (Some(2), (t - 1.5) / (1.0 + 1.5 * t))
    } else {
        (Some(3), -1.0 / t)
    };
    let z = t * t;
    let w = z * z;
    let s1 = z * (AT[0] + w * (AT[2] + w * (AT[4] + w * (AT[6] + w * (AT[8] + w * AT[10])))));
    let s2 = w * (AT[1] + w * (AT[3] + w * (AT[5] + w * (AT[7] + w * AT[9]))));
    match part {
        None => t - t * (s1 + s2),
        Some(i) => ATAN_HI[i] - ((t * (s1 + s2) - ATAN_LO[i]) - t),
    }
}

/// `fpatan` of (`y`, `x`) -- the angle of the point (x, y) -- as a float,
/// when that is sure: y > 0 and finite, x finite and not 0.
pub fn atan2(y: f32, x: f32) -> Option<f32> {
    if !(y > 0.0 && y <= f32::MAX && x.abs() <= f32::MAX) {
        return None;
    }
    let (yd, xd) = (f64::from(y), f64::from(x));
    let angle = if x > 0.0 {
        atan_positive(yd / xd)
    } else if x < 0.0 {
        (PI - atan_positive(yd / -xd)) + PI_LO
    } else {
        return None;
    };
    // a quotient past the doubles' range (y / x under 2^-1022) is not asked
    if angle.is_nan() || angle < 1.0e-30 {
        return None;
    }
    settled(angle)
}

/// The sine of any angle up to a million, for a rule of ours: an answer always, which the caller rounds once. As
/// [`angle`]'s it is the executable's own float but for about one input in a million.
pub fn sine(x: f32) -> f64 {
    turned(x, Wave::Sine).1
}

/// The cosine, as [`sine`].
pub fn cosine(x: f32) -> f64 {
    turned(x, Wave::Cosine).1
}

/// The sine and the cosine of one angle, each as [`sine`]'s and [`cosine`]'s.
pub fn sine_cosine(x: f32) -> (f64, f64) {
    let xd = f64::from(x);
    let kd = (xd * FRAC_2_PI + ROUND) - ROUND;
    let r = (xd - kd * PIO2_1) - kd * PIO2_1T;
    let (sine, cosine) = (kernel_sin_in(r), kernel_cos_in(r));
    match kd as i32 & 3 {
        0 => (sine, cosine),
        1 => (cosine, -sine),
        2 => (-sine, -cosine),
        _ => (-cosine, sine),
    }
}

#[cfg(feature = "simd")]
/// The sines and the cosines of four angles, each with [`sine_cosine`]'s bits.
pub fn sine_cosine_four(x: f32x4) -> (f64x4, f64x4) {
    // past this a quarter's number is not in the last bits of its sum, and no angle is asked for so
    if !x.abs().simd_le(f32x4::splat(1.0e9)).all() {
        let (mut sines, mut cosines) = (f64x4::splat(0.0), f64x4::splat(0.0));
        for lane in 0..f32x4::LEN {
            (sines[lane], cosines[lane]) = sine_cosine(x[lane]);
        }
        return (sines, cosines);
    }
    let of = f64x4::splat;
    let xd: f64x4 = x.cast();
    let sum = xd * of(FRAC_2_PI) + of(ROUND);
    let kd = sum - of(ROUND);
    let r = (xd - kd * of(PIO2_1)) - kd * of(PIO2_1T);
    let (sine, cosine) = (kernel_sin_in(r), kernel_cos_in(r));
    let quarters = sum.to_bits();
    let odd = (quarters << u64x4::splat(63)).cast::<i64>().simd_lt(i64x4::splat(0));
    let signed = |wave: f64x4, quarters: u64x4| {
        f64x4::from_bits(wave.to_bits() ^ (quarters << u64x4::splat(62)) & u64x4::splat(1 << 63))
    };
    let (sine, cosine) = (odd.select(cosine, sine), odd.select(sine, cosine));
    (signed(sine, quarters), signed(cosine, quarters + u64x4::splat(1)))
}

/// The angle of the point (`x`, `y`), y above 0: `fpatan`'s but for its last places, always.
pub fn arctangent(y: f32, x: f32) -> f64 {
    arctangents(y, x).0
}

/// The angles of the points (`x`, `y`) and (-`x`, `y`), which are of one quotient, each [`arctangent`]'s.
pub fn arctangents(y: f32, x: f32) -> (f64, f64) {
    let (yd, xd) = (f64::from(y), f64::from(x));
    let beyond = |angle: f64| (PI - angle) + PI_LO;
    if x > 0.0 {
        let angle = atan_positive(yd / xd);
        (angle, beyond(angle))
    } else if x < 0.0 {
        let angle = atan_positive(yd / -xd);
        (beyond(angle), angle)
    } else {
        (FRAC_PI_2, FRAC_PI_2)
    }
}

/// `base` to the power of `exponent`, for a caller that rounds it to a float once (the executable's C library's `pow`).
/// A number below 0 has only whole powers.
pub fn power(base: f32, exponent: f32) -> f64 {
    if exponent == 0.0 {
        return 1.0;
    }
    if base == 0.0 {
        return if exponent > 0.0 { 0.0 } else { f64::INFINITY };
    }
    let raised = |of: f32| exp(f64::from(exponent) * ln(f64::from(of)));
    if base > 0.0 {
        return raised(base);
    }
    // every float this large is a whole even number
    const EVEN: f32 = 16_777_216.0;
    if exponent.abs() >= EVEN {
        return raised(-base);
    }
    let whole = exponent as i32;
    match (whole as f32 == exponent, whole & 1) {
        (true, 0) => raised(-base),
        (true, _) => -raised(-base),
        (false, _) => f64::NAN,
    }
}

/// e to the power of `x`, within a unit of a double's last place where a float can hold it (fdlibm's `e_exp`); past a
/// float's range nought or infinity.
pub fn exp(x: f64) -> f64 {
    const P: [f64; 5] = [
        1.666_666_666_666_660_2e-1, -2.777_777_777_701_559_3e-3, 6.613_756_321_437_934e-5, -1.653_390_220_546_525_2e-6,
        4.138_136_797_057_238_5e-8,
    ];
    if x > 100.0 {
        return f64::INFINITY;
    }
    if x < -110.0 {
        return 0.0;
    }
    let k = (x * core::f64::consts::LOG2_E + ROUND) - ROUND;
    let (hi, lo) = (x - k * LN2_HI, k * LN2_LO);
    let r = hi - lo;
    let t = r * r;
    let c = r - t * (P[0] + t * (P[1] + t * (P[2] + t * (P[3] + t * P[4]))));
    let y = 1.0 - ((lo - (r * c) / (2.0 - c)) - hi);
    // 2 to the power of k
    y * f64::from_bits(((0x3FF + k as i32) as u64) << 52)
}

/// ln 2's first 33 bits, and the rest (fdlibm).
const LN2_HI: f64 = 6.931_471_803_691_238e-1;
const LN2_LO: f64 = 1.908_214_929_270_587_7e-10;

/// The natural logarithm of a normal number above 0, within a unit of a double's last place (fdlibm's `e_log`).
pub fn ln(x: f64) -> f64 {
    const LG: [f64; 7] = [
        6.666_666_666_666_735e-1, 3.999_999_999_940_942e-1, 2.857_142_874_366_239e-1, 2.222_219_843_214_978_4e-1,
        1.818_357_216_161_805e-1, 1.531_383_769_920_937_3e-1, 1.479_819_860_511_658_6e-1,
    ];
    // x = 2^k * m, m from the root of a half to the root of two
    let high = (x.to_bits() >> 32) as u32 + (0x3FF0_0000 - 0x3FE6_A09E);
    let k = f64::from((high >> 20) as i32 - 0x3FF);
    let high = (high & 0x000F_FFFF) + 0x3FE6_A09E;
    let f = f64::from_bits(u64::from(high) << 32 | x.to_bits() & 0xFFFF_FFFF) - 1.0;
    let half = 0.5 * f * f;
    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let odd = w * (LG[1] + w * (LG[3] + w * LG[5]));
    let even = z * (LG[0] + w * (LG[2] + w * (LG[4] + w * LG[6])));
    s * (half + (odd + even)) + k * LN2_LO - half + f + k * LN2_HI
}

/// The functions of small angles, as doubles within a few units of their last place, for every input they name: the
/// caller rounds once. The executable's own (`fsin`, `fcos`, its C library's `acos`) round to the same float unless
/// the true value is within 2^-20 of a float's step of a midpoint, about one input in a million.
pub mod angle {
    use super::{atan_positive, kernel_cos, kernel_sin};

    /// The sine of an angle within a quarter of pi of 0.
    pub fn sin(x: f64) -> f64 {
        kernel_sin(x)
    }

    /// The cosine of an angle within a quarter of pi of 0.
    pub fn cos(x: f64) -> f64 {
        kernel_cos(x)
    }

    /// The angle in 0 to pi whose cosine is `x`, in -1 to 1.
    pub fn acos(x: f64) -> f64 {
        2.0 * atan_positive(core::f64::math::sqrt((1.0 - x) / (1.0 + x)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_rule_asks_is_within_a_few_last_places() {
        let near = |ours: f64, theirs: f64| (ours - theirs).abs() <= theirs.abs().max(1.0) * 1.0e-15;
        for i in 1..200_000 {
            let x = i as f32 * 0.013;
            assert!(near(sine(x), f64::from(x).sin()) && near(cosine(-x), f64::from(x).cos()), "{x}");
            let x = f64::from(i) * 5.0e-6;
            assert!(near(ln(x), x.ln()) && near(ln(x * 700.0), (x * 700.0).ln()), "{x}");
        }
        assert_eq!(ln(1.0), 0.0);
    }

    #[cfg(feature = "simd")]
    #[test]
    fn a_nought_keeps_its_sign_in_a_sine() {
        for nought in [0.0_f32, -0.0] {
            let four = sine_cosine_four(f32x4::splat(nought)).0;
            for sine in [sine(nought), sine_cosine(nought).0, four[0], four[3]] {
                assert_eq!((sine as f32).to_bits(), x87(nought, 0).to_bits());
            }
        }
    }

    #[cfg(feature = "simd")]
    #[test]
    fn four_waves_have_the_bits_of_one() {
        let bits = |(sine, cosine): (f64, f64)| (sine.to_bits(), cosine.to_bits());
        let mut seed = 1_u32;
        for round in 0..400_000 {
            let x = f32x4::from_array(core::array::from_fn(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                // any float at all now and then, else angles
                if round % 4 == 0 { f32::from_bits(seed) } else { (seed as i32 >> 8) as f32 * 1.0e-6 }
            }));
            let (sines, cosines) = sine_cosine_four(x);
            for lane in 0..4 {
                let one = sine_cosine(x[lane]);
                assert!(bits((sines[lane], cosines[lane])) == bits(one) || one.0.is_nan() && sines[lane].is_nan(), "{}", x[lane]);
            }
        }
    }

    #[test]
    fn a_wave_an_arctangent_and_a_power_are_true() {
        let near = |ours: f64, theirs: f64| (ours - theirs).abs() <= theirs.abs() * 4.0e-15;
        for i in 1..200_000 {
            let x = (i as f32 - 100_000.0) * 0.000_37;
            assert_eq!(sine_cosine(x), (sine(x), cosine(x)), "{x}");
            let y = i as f32 * 0.000_01;
            assert!(near(arctangent(y, x), f64::from(y).atan2(f64::from(x))), "{y} {x}");
            assert_eq!(arctangents(y, x), (arctangent(y, x), arctangent(y, -x)), "{y} {x}");
            let base = i as f32 * 0.000_1;
            for exponent in [0.3_f32, 1.0, -0.7, 2.0, 1.0e-3] {
                assert!(near(power(base, exponent), f64::from(base).powf(f64::from(exponent))), "{base} {exponent}");
            }
            assert_eq!(power(base, 1.0) as f32, base);
        }
        assert_eq!(arctangent(1.0, 0.0), FRAC_PI_2);
        assert_eq!((power(-2.0, 3.0) as f32, power(-2.0, 2.0) as f32), (-8.0, 4.0));
        assert!(power(-2.0, 0.5).is_nan());
        assert_eq!((power(0.0, 0.0), power(0.0, 1.0), power(0.0, -1.0)), (1.0, 0.0, f64::INFINITY));
    }
    use core::arch::asm;
    use std::vec::Vec;

    #[test]
    fn a_focal_length_to_a_half_angle_under_90_degrees() {
        for degrees in [1.0_f64, 8.125, 16.25, 30.0, 45.0, 46.0, 50.0, 60.0, 89.0] {
            let half = degrees.to_radians();
            let focal = focal_length(half).unwrap();
            assert!((f64::from(focal) - 1.0 / half.tan()).abs() < 1e-6 * f64::from(focal).max(1.0), "{degrees}");
        }
        for bad in [0.0, -0.1, FRAC_PI_2, 2.0, f64::NAN] {
            assert!(focal_length(bad).is_none());
        }
    }

    /// The x87's answer, stored as a float (as the game's callers store it).
    fn x87(x: f32, op: u8) -> f32 {
        let mut out = 0f32;
        // SAFETY: loads one float, runs one x87 instruction on it and stores
        // the result, leaving the x87 stack as it was.
        unsafe {
            match op {
                0 => asm!("fld dword ptr [{i}]", "fsin", "fstp dword ptr [{o}]", i = in(reg) &x, o = in(reg) &mut out,
                          out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                          out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _),
                _ => asm!("fld dword ptr [{i}]", "fcos", "fstp dword ptr [{o}]", i = in(reg) &x, o = in(reg) &mut out,
                          out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                          out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _),
            }
        }
        out
    }

    /// `fld x / fsin / fmul factor / fstp`, under the x87 control word `control`.
    fn x87_sin_times(x: f32, factor: f32, control: u16) -> f32 {
        let (mut out, mut saved) = (0f32, 0u16);
        // SAFETY: loads two floats, runs fsin and fmul, stores the result; the control word is
        // put back and the x87 stack left as it was.
        unsafe {
            asm!("fnstcw word ptr [{s}]", "fldcw word ptr [{c}]", "fld dword ptr [{i}]", "fsin",
                 "fmul dword ptr [{f}]", "fstp dword ptr [{o}]", "fldcw word ptr [{s}]",
                 s = in(reg) &mut saved, c = in(reg) &control, i = in(reg) &x, f = in(reg) &factor,
                 o = in(reg) &mut out,
                 out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                 out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _);
        }
        out
    }

    /// `count` (x, factor) pairs: the turbulence's (x a noise sum times 6.28, |x| < 20; the
    /// factor a ratio) and any bits; returns the refused.
    fn products(seed: u64, count: u64) -> u64 {
        let mut rng = Rng(seed);
        let mut refused = 0;
        for i in 0..count {
            let (x, factor) = match i % 4 {
                0 => ((rng.unit() * 2.0 - 1.0) * 20.0, (rng.unit() * 2.0 - 1.0) * 4.0),
                1 => ((rng.unit() * 2.0 - 1.0) * 1e-3, rng.unit() * 100.0),
                // near a multiple of pi, where the reduced sine is small
                2 => ((rng.next() % 41) as f32 * core::f32::consts::PI * (1.0 + (rng.unit() - 0.5) * 1e-4),
                      rng.unit() * 3.0 + 0.1),
                _ => (f32::from_bits(rng.next() as u32), f32::from_bits(rng.next() as u32)),
            };
            match sin_times(x, factor) {
                Some(v) => {
                    for control in [0x07F, 0x27F, 0x37F] {
                        assert_eq!(v.to_bits(), x87_sin_times(x, factor, control).to_bits(),
                                   "sin({x:e}) * {factor:e}, control {control:#x}");
                    }
                }
                None => refused += 1,
            }
        }
        refused
    }

    #[test]
    fn sin_times_is_the_x87s() {
        let refused = products(0x2545_F491_4F6C_DD1D, 3_000_000);
        // the last kind (any bits) is mostly out of range: refused
        assert!(refused < 850_000, "{refused}");
        let mut rng = Rng(7);
        let (mut asked, mut refused) = (0, 0);
        for _ in 0..1_000_000 {
            asked += 1;
            refused += u32::from(sin_times((rng.unit() * 2.0 - 1.0) * 20.0, rng.unit() + 0.5).is_none());
        }
        assert!(refused * 200 < asked, "{refused} of {asked}");
    }

    /// 400 million products (a minute or so on 12 threads).
    #[test]
    #[ignore]
    fn sin_times_everywhere() {
        let threads: Vec<_> = (0..12u64).map(|t| std::thread::spawn(move || products(0xD1B5_4A32_D192_ED03 ^ t, 33_000_000)))
            .collect();
        for t in threads {
            t.join().unwrap();
        }
    }

    fn x87_atan2(y: f32, x: f32) -> f32 {
        let mut out = 0f32;
        // SAFETY: as x87 above: the game's `fld y / fld x / fpatan`.
        unsafe {
            asm!("fld dword ptr [{y}]", "fld dword ptr [{x}]", "fpatan", "fstp dword ptr [{o}]",
                 y = in(reg) &y, x = in(reg) &x, o = in(reg) &mut out,
                 out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                 out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _);
        }
        out
    }

    /// Every float from `from` by `step` (bits): the answers given are the x87's; the count refused.
    fn waves(from: u32, step: u32) -> u64 {
        let mut refused = 0;
        let mut bits = from as u64;
        while bits <= u64::from(u32::MAX) {
            let x = f32::from_bits(bits as u32);
            for (op, mine) in [(0, sin(x)), (1, cos(x))] {
                match mine {
                    Some(v) => assert_eq!(v.to_bits(), x87(x, op).to_bits(), "op {op} at {x:e} ({bits:#x})"),
                    None => refused += 1,
                }
            }
            bits += u64::from(step);
        }
        refused
    }

    #[test]
    fn sine_and_cosine_are_the_x87s() {
        waves(0, 4099);
    }

    #[test]
    fn the_small_and_special_ones() {
        for x in [0.0f32, -0.0, 1e-30, -1e-30, 1.0 / 2_097_152.0, f32::MIN_POSITIVE, 1e-45] {
            assert_eq!(sin(x).map(f32::to_bits), Some(x87(x, 0).to_bits()), "{x:e}");
            assert_eq!(cos(x).map(f32::to_bits), Some(x87(x, 1).to_bits()), "{x:e}");
        }
        for x in [f32::NAN, f32::INFINITY, -f32::INFINITY, 64.5, -1e9] {
            assert_eq!((sin(x), cos(x)), (None, None), "{x:e}");
        }
        // a multiple of pi, and of pi/2: near a zero, refused
        assert_eq!(sin(core::f32::consts::PI), None);
        assert_eq!(cos(core::f32::consts::FRAC_PI_2), None);
        assert_eq!(atan2(0.0, 1.0), None);
        assert_eq!(atan2(-1.0, 1.0), None);
        assert_eq!(atan2(1.0, 0.0), None);
        assert_eq!(atan2(f32::NAN, 1.0), None);
    }

    /// Against this machine's C library, whose doubles are right to the last place or the one before.
    #[test]
    fn small_angles_and_arccosines_are_true() {
        let near = |a: f64, b: f64| (a - b).abs() <= 8.0 * f64::EPSILON * b.abs().max(f64::MIN_POSITIVE);
        for i in -100_000..=100_000 {
            let part = f64::from(i) / 100_000.0;
            let small = part * FRAC_PI_4;
            assert!(near(angle::sin(small), small.sin()) && near(angle::cos(small), small.cos()), "{small}");
            let cosine = f64::from(part as f32);
            assert!(near(angle::acos(cosine), cosine.acos()), "{cosine}: {} {}", angle::acos(cosine), cosine.acos());
        }
        assert!(angle::acos(f64::NAN).is_nan() && angle::sin(f64::NAN).is_nan() && angle::cos(f64::NAN).is_nan());
    }

    #[test]
    fn most_are_answered() {
        // the animation's half angles: refused almost never
        let (mut asked, mut refused) = (0, 0);
        let mut x = -7.0f32;
        while x < 7.0 {
            asked += 2;
            refused += u32::from(sin(x).is_none()) + u32::from(cos(x).is_none());
            x += 0.000_37;
        }
        assert!(refused * 50 < asked, "{refused} of {asked}");
    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn unit(&mut self) -> f32 {
            (self.next() >> 40) as f32 / 16_777_216.0
        }
    }

    /// `count` pairs of four kinds: a unit quaternion's |xyz| and w (the
    /// game's), any bits, small y, and |y| about |x| (atan near pi/4, 3pi/4).
    fn pairs(seed: u64, count: u64) -> u64 {
        let mut rng = Rng(seed);
        let mut refused = 0;
        for i in 0..count {
            let (y, x) = match i % 4 {
                0 => {
                    let q = [rng.unit() * 2.0 - 1.0, rng.unit() * 2.0 - 1.0, rng.unit() * 2.0 - 1.0, rng.unit() * 2.0 - 1.0];
                    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
                    let q = q.map(|c| c / n);
                    ((q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt(), q[3])
                }
                1 => (f32::from_bits(rng.next() as u32), f32::from_bits(rng.next() as u32)),
                2 => (rng.unit() * 1e-3, rng.unit() * 2.0 - 1.0),
                _ => {
                    let x = rng.unit() * 2.0 - 1.0;
                    (x.abs() * (1.0 + (rng.unit() - 0.5) * 1e-5), if rng.next() & 1 == 0 { x } else { -x })
                }
            };
            match atan2(y, x) {
                Some(v) => assert_eq!(v.to_bits(), x87_atan2(y, x).to_bits(), "atan2({y:e}, {x:e})"),
                None => refused += 1,
            }
        }
        refused
    }

    #[test]
    fn atan2_is_the_x87s() {
        pairs(0x9E37_79B9_7F4A_7C15, 2_000_000);
    }

    /// Every float (sin and cos) and 2.4 billion pairs (atan2): about a minute on 12 threads.
    #[test]
    #[ignore]
    fn all_of_them() {
        let threads: Vec<_> = (0..12u32)
            .map(|t| std::thread::spawn(move || (waves(t, 12), pairs(0x9E37_79B9_7F4A_7C15 ^ u64::from(t), 200_000_000),
                                                 products(0x2545_F491_4F6C_DD1D ^ u64::from(t), 100_000_000))))
            .collect();
        for t in threads {
            t.join().unwrap();
        }
    }
}
