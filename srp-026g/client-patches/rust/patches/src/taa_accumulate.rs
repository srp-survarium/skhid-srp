//! Patch 347: the jitter of the temporal anti-aliasing (renderer-026g.md
//! 10.1).
//!
//! The game moves the projection a quarter pixel each way on alternate
//! frames, so a resolve sees two samples of a pixel at most. Here it goes
//! through eight places of the Halton (2, 3) sequence, one a frame, and the
//! resolve (patch 451) accumulates them. SMAA T2x and the 0.11 weathers keep
//! the game's pair, half a pixel apart on each axis.
//!
//! Below the window's size (hud_options/render_size.rs) the places are more,
//! so that a pixel of the window gets as many samples in a cycle as one of
//! the frame's own does: eight for each of the window's pixels a sample
//! stands for. A pair of places cannot give each pixel a sample, so there the
//! 0.11 weathers accumulate as the others do.

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use crate::frame_resolve::{self, Jitter};
use crate::hud_options::Sampling;
use crate::vostok::render_size::Size;
use crate::vostok::render_stage;
use crate::vostok::{Context, Flow, NoExit};

/// The jitter's places in pixels, the Halton (2, 3) sequence's first points
/// less a half: each a frame. The first [`NATIVE`] sample a still pixel
/// evenly, and so do the first 12 (85 %) and all 18 (67 %).
const PLACES: [[f32; 2]; 18] = [
    [0.0, -1.0 / 6.0],
    [-0.25, 1.0 / 6.0],
    [0.25, -7.0 / 18.0],
    [-0.375, -1.0 / 18.0],
    [0.125, 5.0 / 18.0],
    [-0.125, -5.0 / 18.0],
    [0.375, 1.0 / 18.0],
    [-0.4375, 7.0 / 18.0],
    [0.0625, -25.0 / 54.0],
    [-0.1875, -7.0 / 54.0],
    [0.3125, 11.0 / 54.0],
    [-0.3125, -19.0 / 54.0],
    [0.1875, -1.0 / 54.0],
    [-0.0625, 17.0 / 54.0],
    [0.4375, -13.0 / 54.0],
    [-0.46875, 5.0 / 54.0],
    [0.03125, 23.0 / 54.0],
    [-0.21875, -23.0 / 54.0],
];
/// The places of a cycle where the scene has the window's pixels or more.
const NATIVE: usize = 8;

/// The places of a cycle.
fn cycle(sampling: Option<Sampling>) -> usize {
    let points = |size: Size| size.width as usize * size.height as usize;
    sampling.map_or(NATIVE, |s| (NATIVE * points(s.window)).div_ceil(points(s.scene))).min(PLACES.len())
}

/// The frame's place in its cycle of [`PLACES`], counted by the render thread at each
/// jittered frame (push_jittering runs once a frame).
static PLACE: AtomicU32 = AtomicU32::new(0);

/// `taa.jitter_offsets`: this frame's place, the next of its cycle.
pub fn on_jitter(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let sampling = crate::hud_options::sampling(ctx.thread());
    if sampling.is_none() && crate::v011w_render::uses_two_samples(ctx, render_stage::StageSite::Jitter) {
        frame_resolve::jittered(ctx.thread(), Jitter::Pair);
        return Flow::Continue;
    }
    let place = (PLACE.load(Ordering::Relaxed) + 1) % cycle(sampling) as u32;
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
        let of = |scene: [u32; 2]| {
            Some(Sampling::for_test(Size { width: scene[0], height: scene[1] }, Size { width: 2560, height: 1440 }))
        };
        assert_eq!([cycle(None), cycle(of([2176, 1224])), cycle(of([1716, 964]))], [8, 12, 18]);
        for (i, place) in PLACES.iter().enumerate() {
            let i = i as u32 + 1;
            assert!((f64::from(place[0]) - (halton(i, 2) - 0.5)).abs() < 1e-6);
            assert!((f64::from(place[1]) - (halton(i, 3) - 0.5)).abs() < 1e-6);
        }
    }
}
