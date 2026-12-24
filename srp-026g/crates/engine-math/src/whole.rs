/// The greatest whole number not over a value, as the engine's `vostok::math::floor` (0x1E800) takes it from the value's
/// bits: a negative one in two's complement, and from 2^32 on whatever the bits left give.
pub fn floor(value: f32) -> u32 {
    let bits = if value == 0.0 { 0 } else { value.to_bits() };
    let exponent = bits >> 23 & 0xFF;
    let shift = 158u32.wrapping_sub(exponent) & 31;
    let has_fraction = ((1u32 << shift) - 1) >> 8 & bits != 0;
    let below_zero = bits >> 31 != 0;
    let whole = (bits << 8 | 1 << 31) >> shift;
    let whole = whole.wrapping_sub(u32::from(below_zero && !has_fraction));
    let whole = if exponent > 126 { whole } else { 0 };
    if below_zero { !whole } else { whole }
}

/// The least whole number not under a value, as the engine's `vostok::math::ceil` (0x5D970) takes it: [`floor`]'s other side.
pub fn ceil(value: f32) -> u32 {
    floor(-value).wrapping_neg()
}

#[cfg(test)]
mod tests {
    use super::{ceil, floor};

    #[test]
    fn it_is_the_whole_number_below() {
        for value in [0.0, -0.0, 0.3, -0.3, 1.0, -1.0, 1.5, -1.5, 4999.9995, 16_777_216.0, -8_388_607.5, 2_147_483_600.0] {
            assert_eq!(floor(value), f32::floor(value) as i64 as u32, "{value}");
        }
        assert_eq!(floor(4_294_967_000.0), 4_294_967_040);
    }

    #[test]
    fn it_is_the_whole_number_above() {
        for value in [0.0, -0.0, 0.3, -0.3, 1.0, -1.0, 1.5, -1.5, 4999.0005, 16_777_216.0, -8_388_607.5, 2_147_483_600.0] {
            assert_eq!(ceil(value), f32::ceil(value) as i64 as u32, "{value}");
        }
    }
}
