//! Patch 347: the temporal anti-aliasing accumulates (renderer-026g.md 10.1).
//!
//! The stock 2xTAA moves the projection a quarter pixel each way on alternate
//! frames and keeps the frame's raw input as the next frame's history, so a
//! resolve sees two samples of a pixel at most. Here the history is the
//! resolve's own picture ($user$present, copied into the history target
//! before the motion blur draws over it), and the jitter goes through eight
//! places of the Halton (2, 3) sequence, one a frame, its number handed to the
//! resolve as `frame_index`. The resolve (`temporal-aa@5`) blends a share of
//! each frame into the reprojected history. Nothing a match computes: the
//! picture only, and only with temporal anti-aliasing on (every site is on
//! its path alone).

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use crate::vostok::render_stage;
use crate::vostok::{Context, Flow, NoExit, TaaAccumulateOnHistorySourceExit};

/// The jitter's places in pixels, the Halton (2, 3) sequence's first eight
/// points less a half: each a frame, so every eight frames sample a still
/// pixel evenly.
pub const PLACES: [[f32; 2]; 8] = [
    [0.0, -1.0 / 6.0],
    [-0.25, 1.0 / 6.0],
    [0.25, -7.0 / 18.0],
    [-0.375, -1.0 / 18.0],
    [0.125, 5.0 / 18.0],
    [-0.125, -5.0 / 18.0],
    [0.375, 1.0 / 18.0],
    [-0.4375, 7.0 / 18.0],
];

/// The jittered frames, counted by the render thread (push_jittering runs once
/// a frame, before the post-process reads it), from 0 up to [`FRAMES`] and
/// round again; the frame's place in [`PLACES`] is the count's last three bits.
static FRAME: AtomicU32 = AtomicU32::new(0);

/// The count's period: a multiple of the eight places, small enough for any
/// reading of the resolve's integer constant.
const FRAMES: u32 = 1 << 20;

/// `taa.jitter_offsets`: this frame's place, the next of the eight.
pub fn on_jitter(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let frame = (FRAME.load(Ordering::Relaxed) + 1) % FRAMES;
    FRAME.store(frame, Ordering::Relaxed);
    render_stage::set_jitter(ctx, PLACES[(frame % PLACES.len() as u32) as usize]);
    Flow::Continue
}

/// `postprocess.taa_frame_index`: the resolve is told the frame's count; it
/// takes the place from its last three bits, and the dither of its 8-bit
/// picture from all of it (temporal-aa@9).
pub fn on_frame_index(ctx: &mut Context<'_>) -> Flow<NoExit> {
    render_stage::set_taa_frame_index(ctx, FRAME.load(Ordering::Relaxed));
    Flow::Continue
}

/// `postprocess.history_source`: the history is the resolved picture.
pub fn on_history_source(ctx: &mut Context<'_>) -> Flow<TaaAccumulateOnHistorySourceExit> {
    render_stage::history_from_resolve(ctx);
    Flow::Exit(TaaAccumulateOnHistorySourceExit::Chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_are_halton_less_a_half() {
        let halton = |mut i: u32, base: u32| {
            let (mut f, mut r) = (1.0f64, 0.0f64);
            while i > 0 {
                f /= f64::from(base);
                r += f * f64::from(i % base);
                i /= base;
            }
            r
        };
        for (i, place) in PLACES.iter().enumerate() {
            let i = i as u32 + 1;
            assert!((f64::from(place[0]) - (halton(i, 2) - 0.5)).abs() < 1e-6);
            assert!((f64::from(place[1]) - (halton(i, 3) - 0.5)).abs() < 1e-6);
        }
    }
}
