/// The game's own floor (0.26g 0x1E800), which works on the bits. It takes -0 as 0, and beyond an `i32` its shifts take
/// their counts mod 32 as the processor does.
pub const fn floor(x: f32) -> i32 {
    let bits = x.to_bits();
    let bits = !(!bits.wrapping_sub(1) & 1 << 31) & bits;
    let exponent = ((bits as i32) >> 23) as u32 & 0xFF;
    let shift = 0x9E_u32.wrapping_sub(exponent);
    let whole = ((bits | !0 << 23) << 8) >> (shift & 31);
    let shift = shift.wrapping_sub(0x60);
    let part = ((1_u32 << (shift & 31)).wrapping_sub(1) as i32 >> 8) as u32 & bits;
    let sign = ((bits as i32) >> 31) as u32;
    let up = if part == 0 { sign & 1 } else { 0 };
    let least = ((shift.wrapping_add(0x40) as i32) >> 31) as u32;
    ((whole.wrapping_sub(up) & least) ^ sign) as i32
}

/// The game's own ceil (0.26g 0x5D970): on the bits, step for step, its floor of the opposite number.
pub const fn ceil(x: f32) -> i32 {
    floor(-x).wrapping_neg()
}

#[cfg(test)]
mod tests {
    use super::{ceil, floor};

    #[test]
    fn it_is_the_floor_of_what_an_i32_holds() {
        for n in 0..200_000u32 {
            let x = f32::from_bits(n.wrapping_mul(0x9E37_79B9));
            if x.is_finite() && x.abs() < 2_147_483_648.0 {
                assert_eq!((floor(x), ceil(x)), (x.floor() as i32, x.ceil() as i32), "{x}");
            }
        }
        for (x, whole) in [(0.0, 0), (-0.0, 0), (0.5, 0), (-0.5, -1), (1.0, 1), (-1.0, -1), (-1.5, -2), (65_535.99, 65_535)] {
            assert_eq!(floor(x), whole, "{x}");
        }
    }
}
