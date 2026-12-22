//! Patch 347: the temporal anti-aliasing accumulates (renderer-026g.md 10.1).
//!
//! The stock 2xTAA moves the projection a quarter pixel each way on alternate
//! frames and keeps the frame's raw input as the next frame's history, so a
//! resolve sees two samples of a pixel at most. Here the history is the
//! resolve's own picture ($user$present, copied into the history target
//! before the motion blur draws over it), and the jitter goes through eight
//! places of the Halton (2, 3) sequence, one a frame, its number handed to the
//! resolve as `frame_index`. The resolve (`temporal-aa@19`) blends a share of
//! each frame into the reprojected history. Nothing a match computes: the
//! picture only, and only with temporal anti-aliasing on (every site but
//! `motion_vectors.accumulate`, which only notes the frame, is on its path
//! alone).

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use crate::vostok::render_stage::{self, MotionSource, TaaFrame, ViewFrame};
use crate::vostok::{Context, Flow, Lock, NoExit, TaaAccumulateOnHistorySourceExit};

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
/// jittered frame (push_jittering runs once a frame, before the post-process
/// reads it).
static PLACE: AtomicU32 = AtomicU32::new(0);

/// `taa.jitter_offsets`: this frame's place, the next of the eight.
pub fn on_jitter(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if crate::v011w_render::uses_two_samples(ctx, render_stage::StageSite::Jitter) {
        return Flow::Continue;
    }
    let place = (PLACE.load(Ordering::Relaxed) + 1) % PLACES.len() as u32;
    PLACE.store(place, Ordering::Relaxed);
    render_stage::set_jitter(ctx, PLACES[place as usize]);
    Flow::Continue
}

// The low three bits select PLACES. Keep the high bits in sync with
// temporal_antialiasing.ps. Older shaders already mask the index with 7.
const RESET: u32 = 1 << 16;
const CAMERA_ONLY: u32 = 1 << 17;

// The renderer has one history per target: the last resolve's, once the
// stage copied it (CopyResource right after the resolve, 0x1B2F4A..0x1B2F85).
enum History {
    Empty,
    Resolving(TaaFrame),
    Ready(TaaFrame),
}

enum Event {
    Resolve(TaaFrame),
    Copy,
}

fn continuous(old: &TaaFrame, now: &TaaFrame) -> bool {
    // Both reprojections use this frame's projection for the previous
    // view. Zoom changes the focal lengths, jitter changes neither.
    let same_lens = old.focal.into_iter().zip(now.focal)
        .all(|(a, b)| (a - b).abs() <= 0.001 * b.abs());
    // Treat jumps over two metres or turns over 30 degrees in one draw
    // as cuts. Ordinary motion uses the per-pixel reprojection.
    let distance2: f32 = old.eye.into_iter().zip(now.eye).map(|(a, b)| (a - b) * (a - b)).sum();
    let alignment: f32 = old.forward.into_iter().zip(now.forward).map(|(a, b)| a * b).sum();
    old.number.wrapping_add(1) == now.number
        && old.scene == now.scene && old.view == now.view && old.texture == now.texture
        && old.resolution == now.resolution && old.motion == now.motion
        && same_lens && distance2 <= 4.0 && alignment >= 0.866_025_4
}

impl History {
    fn transition(&mut self, event: Event) -> u32 {
        let (next, flags) = match (event, &*self) {
            (Event::Resolve(_), Self::Resolving(_)) => panic!("a TAA resolve before the last one's history copy"),
            (Event::Resolve(now), Self::Empty | Self::Ready(_)) => {
                let reuse = matches!(self, Self::Ready(old) if continuous(old, &now));
                let vectors = match now.motion {
                    MotionSource::Camera => CAMERA_ONLY,
                    MotionSource::CameraAndObjects => 0,
                };
                (Self::Resolving(now), vectors | if reuse { 0 } else { RESET })
            }
            (Event::Copy, Self::Resolving(frame)) => (Self::Ready(*frame), 0),
            (Event::Copy, Self::Empty | Self::Ready(_)) => panic!("a TAA history copy without its resolve"),
        };
        *self = next;
        flags
    }
}

static HISTORY: Lock<History> = Lock::new(History::Empty);

/// Even an equal-sized replacement can get the same D3D resource address.
/// No part of the previous history survives forced target creation.
pub(crate) fn targets_replaced(thread: &crate::vostok::Thread) {
    HISTORY.with(thread, |history| *history = History::Empty);
}

/// The last frame whose objects' motion the stage drew (with temporal
/// anti-aliasing or the motion blur).
static OBJECT_MOTION: Lock<Option<ViewFrame>> = Lock::new(None);

/// `temporal.inputs`: the resolve reads where the distortion bent the frame.
/// The distortion (slot 19) reads a pixel that a distortion surface covers at
/// its place plus the surface's offset, which moves every frame with no
/// vector of its own: a history kept there is the picture of earlier bends.
pub fn on_inputs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::effect_compile::bind_distortion(ctx);
    Flow::Continue
}

/// `motion_vectors.accumulate`: the stage draws this frame's object motion.
pub fn on_object_motion(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let frame = render_stage::object_motion_frame(ctx);
    OBJECT_MOTION.with(ctx.thread(), |drawn| *drawn = Some(frame));
    Flow::Continue
}

/// `postprocess.taa_frame_index`: the jitter place and the inputs safe to use.
pub fn on_frame_index(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let objects = OBJECT_MOTION.with(ctx.thread(), |drawn| *drawn);
    let frame = render_stage::taa_frame(ctx, objects);
    let flags = HISTORY.with(ctx.thread(), |history| history.transition(Event::Resolve(frame)));
    let marks = crate::scope_reticle::take_marks(ctx);
    render_stage::set_taa_frame_index(ctx, PLACE.load(Ordering::Relaxed) | flags | marks);
    Flow::Continue
}

/// `postprocess.history_source`: the history is the resolved picture.
pub fn on_history_source(ctx: &mut Context<'_>) -> Flow<TaaAccumulateOnHistorySourceExit> {
    HISTORY.with(ctx.thread(), |history| history.transition(Event::Copy));
    if crate::v011w_render::uses_two_samples(ctx, render_stage::StageSite::HistorySource) {
        // Keep the input as history on this path. It lives on RT 32.
        render_stage::select_taa_input(ctx);
    } else {
        render_stage::history_from_resolve(ctx);
    }
    Flow::Exit(TaaAccumulateOnHistorySourceExit::Chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(number: u32) -> TaaFrame {
        TaaFrame {
            scene: render_stage::RenderSceneId::for_test(1),
            view: render_stage::SceneViewId::test(1),
            texture: render_stage::HistoryTexture::test(1),
            resolution: [1920, 1080],
            number,
            focal: [1.0, 1.8],
            eye: [0.0; 3],
            forward: [0.0, 0.0, 1.0],
            motion: MotionSource::CameraAndObjects,
        }
    }

    #[test]
    fn only_a_completed_consecutive_resolve_can_supply_history() {
        let mut history = History::Empty;
        let draw = |n| Event::Resolve(frame(n));
        assert_eq!(history.transition(draw(u32::MAX)), RESET);
        history.transition(Event::Copy);
        assert_eq!(history.transition(draw(0)), 0);
        history.transition(Event::Copy);
        assert_eq!(history.transition(draw(2)), RESET); // TAA off for a frame
    }

    #[test]
    fn reject_cuts_recreated_targets_and_incompatible_reprojections() {
        let next = frame(8);
        for changed in [
            TaaFrame { scene: render_stage::RenderSceneId::for_test(2), ..next },
            TaaFrame { view: render_stage::SceneViewId::test(2), ..next },
            TaaFrame { texture: render_stage::HistoryTexture::test(2), ..next },
            TaaFrame { resolution: [1280, 720], ..next },
            TaaFrame { focal: [1.1, 1.98], ..next },
            TaaFrame { forward: [1.0, 0.0, 0.0], ..next },
            TaaFrame { eye: [0.0, 0.0, 3.0], ..next },
        ] {
            assert!(!continuous(&frame(7), &changed));
        }
        let moving = TaaFrame { eye: [0.25, 0.0, 0.0], forward: [0.28, 0.0, 0.96], ..next };
        assert!(continuous(&frame(7), &moving));
    }

    #[test]
    fn switching_motion_source_resets_once_and_never_uses_stale_vectors() {
        let mut history = History::Ready(frame(1));
        let camera = |n| Event::Resolve(TaaFrame { motion: MotionSource::Camera, ..frame(n) });
        assert_eq!(history.transition(camera(2)), RESET | CAMERA_ONLY);
        history.transition(Event::Copy);
        assert_eq!(history.transition(camera(3)), CAMERA_ONLY);
        history.transition(Event::Copy);
        assert_eq!(history.transition(Event::Resolve(frame(4))), RESET);
    }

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
