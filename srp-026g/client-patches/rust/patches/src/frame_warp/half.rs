//! The game's half float (`vostok::math::half`): Mike Acton's branch-free
//! `half.c` as the 0.26g exe has it compiled. An input carries its turn in
//! two of them; on_mouse_move (0x240200) makes them with [`Half::from_f32`],
//! base_player::apply_rotation's caller (0x2D89A4) reads them with
//! [`Half::to_f32`], and player_input_state::merge (0x2C5B60) adds two
//! inputs' with [`Half::add`]. Each is the exe's routine bit for bit, its
//! odd corners included (it rounds by adding the highest dropped bit, a
//! denormal is cut at the normal rounding place, a float of 65536 up to the
//! overflow bound gives an exponent of 31 with its mantissa, an infinity
//! added to a NaN is an infinity): the Unicorn check
//! `check_frame_warp_look_026g.py` runs the three routines in the exe over
//! every half and millions of floats and pairs, and `look.rs`'s tests compare.
#![forbid(unsafe_code)]

/// A half float's bits, as the game keeps them (an input's +32Ch, +32Eh).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Half(u16);

/// A float's mantissa, its implicit one, its exponent's bits.
const MANTISSA: u32 = (1 << 23) - 1;
const HIDDEN: u32 = 1 << 23;
const EXPONENT: u32 = 0xFF << 23;
/// The exponent's bits and the quiet bit.
const QUIET_NAN: u32 = 0x1FF << 22;

/// All ones when the 32-bit value's top bit is set (`sar r,1Fh`).
fn ext32(x: u32) -> u32 {
    ((x as i32) >> 31) as u32
}

/// All ones when the 16-bit value's top bit is set (`sar r16,0Fh`).
fn ext16(x: u16) -> u16 {
    ((x as i16) >> 15) as u16
}

/// `a` where `mask` is set, else `b`.
fn sels32(mask: u32, a: u32, b: u32) -> u32 {
    (a & mask) | (b & !mask)
}

fn sels16(mask: u16, a: u16, b: u16) -> u16 {
    (a & mask) | (b & !mask)
}

impl Half {
    pub const ZERO: Half = Half(0);

    pub const fn from_bits(bits: u16) -> Half {
        Half(bits)
    }

    pub const fn to_bits(self) -> u16 {
        self.0
    }

    /// `float_to_half` (0xF65A0, cdecl, the float on the stack, AX the half).
    pub fn from_f32(value: f32) -> Half {
        let f = value.to_bits();
        let e = (f >> 23) & 0xFF;
        let m = f & MANTISSA;
        let bias = e.wrapping_sub(0x70);
        let rounded = m + ((m & 0x1000) << 1);
        let m_nan = m >> 13;
        let overflow = ext32((rounded & HIDDEN).wrapping_neg());
        let flagged = 0x8Fu32.wrapping_sub(bias);
        let nan_underflow = ext32(m_nan.wrapping_sub(1)) & ext32(flagged);
        let infinite = ext32((m.wrapping_sub(1) & flagged) | 0x1Fu32.wrapping_sub(bias));
        let denormal = ext32(!0x70u32.wrapping_sub(e));
        let normal = (rounded >> 13) | (bias << 10);
        let mut h = sels32(overflow, bias.wrapping_add(1) << 10, normal);
        h = sels32(ext32(flagged), m_nan | 0x7C00, h);
        h = sels32(nan_underflow, 0x7C01, h);
        h = sels32(infinite, 0x7C00, h);
        // the shift's count is CL, of which the CPU takes five bits
        let shifted = (rounded | HIDDEN).wrapping_shr(1u32.wrapping_sub(bias)) >> 13;
        h = sels32(denormal, shifted, h);
        let signalling = ext32(!(f & QUIET_NAN).wrapping_sub(EXPONENT + 1));
        h = sels32(signalling, 0x7E00, h);
        Half((h | ((f >> 16) & 0x8000)) as u16)
    }

    /// `half_to_float` (0xF66D0, the half in AX, EAX the float's bits).
    pub fn to_f32(self) -> f32 {
        let h = u32::from(self.0);
        let h_m = h & 0x3FF;
        let h_e = h & 0x7C00;
        let f_m = h_m << 13;
        // 0xF64C0: the leading zeros of 32 bits (32 for none)
        let shift = h_m.leading_zeros().wrapping_sub(8);
        let e_zero = ext32(h_e.wrapping_sub(1));
        let m_nonzero = ext32(h_m.wrapping_neg());
        let e_flagged = ext32(0x7BFFu32.wrapping_sub(h_e));
        let m_zero = ext32(!h_m.wrapping_neg());
        let denormal = e_zero & m_nonzero;
        let nan = e_flagged & m_nonzero;
        let infinite = e_flagged & m_zero;
        let zero = m_zero & e_zero;
        let normal = (((h_e + (0x70 << 10)) << 13) | f_m) & !zero;
        let unpacked = (h_m.wrapping_shl(shift) & MANTISSA) | (0x7Eu32.wrapping_sub(shift) << 23);
        let mut f = sels32(denormal, unpacked, normal);
        f = sels32(infinite, EXPONENT, f);
        f = sels32(nan, EXPONENT | f_m, f);
        f32::from_bits(f | ((h & 0x8000) << 16))
    }

    /// `half_add` (0xF67B0): `x` its EDX, `y` its stack's; AX the sum. The
    /// operand of the larger exponent is `a` (on a tie `y`), the other is
    /// aligned to it with a sticky bit, three guard bits round half up.
    pub fn add(x: Half, y: Half) -> Half {
        let (x, y) = (x.0, y.0);
        let x_larger = ext16((y & 0x7C00).wrapping_sub(x & 0x7C00));
        let a = sels16(x_larger, x, y);
        let b = sels16(x_larger, y, x);
        let (a_s, a_e, a_m_bare) = (a & 0x8000, a & 0x7C00, a & 0x3FF);
        let (b_s, b_e, b_m_bare) = (b & 0x8000, b & 0x7C00, b & 0x3FF);
        let diff_sign = ext16(a_s ^ b_s);
        let a_inf = ext16(0x7BFFu16.wrapping_sub(a_e | a_m_bare));
        let b_inf = ext16(0x7BFFu16.wrapping_sub(b_e | b_m_bare));
        let invalid = a_inf & b_inf & ext16(b_s);
        let a_e_nonzero = ext16(a_e.wrapping_neg());
        let b_e_nonzero = ext16(b_e.wrapping_neg());
        let a_m = ((a_e_nonzero & 0x400) | a_m_bare) << 3;
        let b_m_unshifted = ((b_e_nonzero & 0x400) | b_m_bare) << 3;
        let a_e_biased = a_e >> 10;
        let shift = sels16(a_e_nonzero & !b_e_nonzero, a_e.wrapping_sub(0xE) >> 10, a_e.wrapping_sub(b_e) >> 10);
        // shifts by CL, of which the CPU takes five bits (also for 16-bit operands)
        let count = u32::from(shift) & 31;
        let shifted = (u32::from(b_m_unshifted) >> count) as u16;
        let dropped = (1u32 << count).wrapping_sub(1) & u32::from(b_m_unshifted);
        let b_m = shifted | ((dropped as u16).wrapping_neg() >> 15);
        let b_smaller = ext16(b_m.wrapping_sub(a_m));
        let magnitude = sels16(b_smaller, a_m.wrapping_sub(b_m), b_m.wrapping_sub(a_m));
        let c_s = sels16(diff_sign, sels16(b_smaller, a_s, b_s), a_s);
        // 0xF6520: the leading zeros of 16 bits (16 for none)
        let norm_shift = (magnitude.leading_zeros() as u16).wrapping_sub(1);
        let diff_denormal = ext16(a_e_biased.wrapping_sub(norm_shift));
        let a_or_b_normal = ext16(a_e_biased.wrapping_neg());
        let denormal_count = u32::from((a_e_biased as u8).wrapping_sub(1)) & 31;
        let m_denormal = (u32::from(magnitude) << denormal_count) as u16;
        let m_normal = (u32::from(magnitude) << (u32::from(norm_shift) & 31)) as u16;
        let c_m_diff = sels16(a_or_b_normal, sels16(diff_denormal, m_denormal, m_normal), magnitude);
        let c_e_diff = sels16(a_or_b_normal, a_e_biased.wrapping_sub(norm_shift) & !diff_denormal, a_e_biased);
        let exactly_zero = ext16(c_m_diff.wrapping_sub(1)) & diff_sign;
        let c_m_added = sels16(diff_sign, c_m_diff, a_m.wrapping_add(b_m));
        let c_e_added = sels16(diff_sign, c_e_diff, a_e_biased);
        let carry = c_m_added & 0x4000;
        let c_m = sels16(ext16(carry.wrapping_neg()), c_m_added >> 1, c_m_added);
        let undenormal = ext16(a_e.wrapping_sub(1)) & ((c_m & 0x2000) >> 13);
        let rounded = c_m.wrapping_add(c_m & 7);
        let c_e = c_e_added.wrapping_add(carry >> 14).wrapping_add(undenormal).wrapping_add((rounded & 0x4000) >> 14);
        let normal = c_s | (c_e << 10) | ((rounded >> 3) & 0x3FF);
        let infinite = sels16(a_inf, a_s | 0x7C00, normal);
        Half(sels16(invalid, 0xFE00, infinite & !exactly_zero))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_values() {
        assert_eq!(Half::from_f32(0.0), Half::ZERO);
        assert_eq!(Half::from_f32(-0.0).to_bits(), 0x8000);
        assert_eq!(Half::from_f32(1.0).to_bits(), 0x3C00);
        assert_eq!(Half::from_f32(-2.0).to_bits(), 0xC000);
        assert_eq!(Half::from_bits(0x3C00).to_f32(), 1.0);
        assert_eq!(Half::from_bits(0x0001).to_f32(), 2f32.powi(-24));
        assert_eq!(Half::add(Half::from_f32(1.0), Half::from_f32(2.0)), Half::from_f32(3.0));
        assert_eq!(Half::add(Half::from_f32(1.5), Half::from_f32(-1.5)), Half::ZERO);
    }

    /// Ties go away from zero: 1 + 2^-11 is the tie between 1 and the next half.
    #[test]
    fn rounding_adds_the_highest_dropped_bit() {
        let tie = 1.0 + 2f32.powi(-11);
        assert_eq!(Half::from_f32(tie).to_bits(), 0x3C01);
        assert_eq!(Half::from_f32(-tie).to_bits(), 0xBC01);
        assert_eq!(Half::from_f32(1.0 + 2f32.powi(-12)).to_bits(), 0x3C00);
    }

    /// Every half that is a number comes back from its float as itself.
    #[test]
    fn a_numbers_float_is_its_half() {
        for bits in 0..=u16::MAX {
            let half = Half::from_bits(bits);
            if bits & 0x7C00 != 0x7C00 {
                assert_eq!(Half::from_f32(half.to_f32()), half, "{bits:#06x}");
            }
        }
    }
}
