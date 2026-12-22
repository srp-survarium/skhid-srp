//! Patch 347: the jitter of the temporal anti-aliasing (renderer-026g.md
//! 10.1).
//!
//! The game moves the projection a quarter pixel each way on alternate
//! frames, so a resolve sees two samples of a pixel at most. Here it goes
//! through eight places of the Halton (2, 3) sequence, one a frame, and the
//! resolve (patch 451) accumulates them. SMAA T2x and the 0.11 weathers keep
//! the game's pair, half a pixel apart on each axis.

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use crate::frame_resolve::{self, Jitter};
use crate::vostok::render_stage;
use crate::vostok::{Context, Flow, NoExit};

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

/// The frame's place in [`PLACES`], counted by the render thread at each
/// jittered frame (push_jittering runs once a frame).
static PLACE: AtomicU32 = AtomicU32::new(0);

/// `taa.jitter_offsets`: this frame's place, the next of the eight.
pub fn on_jitter(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if crate::v011w_render::uses_two_samples(ctx, render_stage::StageSite::Jitter) {
        frame_resolve::jittered(ctx.thread(), Jitter::Pair);
        return Flow::Continue;
    }
    let place = (PLACE.load(Ordering::Relaxed) + 1) % PLACES.len() as u32;
    PLACE.store(place, Ordering::Relaxed);
    let [x, y] = PLACES[place as usize];
    render_stage::set_jitter(ctx, [x, y]);
    // push_jittering moves the world by (x, y) pixels, y up
    frame_resolve::jittered(ctx.thread(), Jitter::Place([x, -y]));
    Flow::Continue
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
