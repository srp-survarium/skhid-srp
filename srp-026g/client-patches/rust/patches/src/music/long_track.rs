//! Where in its sound a voice starts, past the engine's limit: sound_voice multiplies the ms gone by the rate
//! in 32 bits, which is over after 97 seconds at 44.1 kHz. A mission's track that a game comes into later, and
//! a music voice that the engine makes anew, start at their right place.

use crate::vostok::sound::VoiceCursor;
use crate::vostok::{Context, Flow, NoExit, Reg};

/// The frame `ms` into a sound of `rate` frames a second, without a 64-bit division.
fn frame_of(ms: u32, rate: u32) -> u32 {
    (ms / 1000).wrapping_mul(rate).wrapping_add((ms % 1000).wrapping_mul(rate) / 1000)
}

pub fn on_voice_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(cursor) = VoiceCursor::at(ctx) {
        ctx.set_reg(Reg::Eax, frame_of(cursor.ms, cursor.rate));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_far_into_a_long_sound_is_not_cut_to_32_bits_of_the_product() {
        for rate in [22_050, 44_100, 48_000] {
            for ms in [0, 999, 1_000, 97_391, 97_392, 180_000, 400_000] {
                assert_eq!(u64::from(frame_of(ms, rate)), u64::from(ms) * u64::from(rate) / 1000);
            }
        }
    }
}
