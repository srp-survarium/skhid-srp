//! One surface's motion vectors as `stage_postprocess::render_models`
//! (0x1B18B0, accumulate_motion_vectors' draw; renderer-026g.md 10.1) is
//! about to upload its previous transform (site `motion_vectors.previous`),
//! and the pass's first-person draw (site `motion_vectors.first_person`),
//! for patch 215 (first_person_motion). The render thread's.
//!
//! The previous transform is the surface's world matrix of the frame before
//! times the view matrix of the frame before (row vectors); a static
//! surface's shader (`motion_vectors_accumulation.ps`) projects its
//! model-space position through it with this frame's projection and writes
//! the pixel's position less that, with the object flag.

use super::context::Context;
use super::occlusion::Drawn;
use super::world::{floats, write_floats};
use crate::raw;

/// A row-vector 4x4 matrix, row after row.
pub type Matrix = [f32; 16];

/// A surface the pass draws motion vectors for, before its previous
/// transform goes to the shader.
pub struct MotionDraw {
    frame: raw::MotionVectorDrawFrame,
    pub drawn: Drawn,
    /// Its world matrix this frame.
    pub world: Matrix,
    /// The view matrix this frame draws with.
    pub view: Matrix,
}

impl MotionDraw {
    pub fn at(ctx: &Context<'_>) -> Option<MotionDraw> {
        // SAFETY: the site's EBP is the surface render_models draws, alive
        // for the pass, and its ESP render_models' frame: its matrix of this
        // frame (+28h) and the previous transform it made just before
        // (+0F0h, 0x1B1A15) and reads just after (0x1B1A1D), its stage
        // (+138h), whose renderer context holds the frame's view matrix.
        unsafe {
            let surface = raw::site::motion_vectors_previous::surface(ctx)?;
            let frame = raw::site::motion_vectors_previous::frame(ctx)?;
            let context = frame.stage()?.context()?;
            Some(MotionDraw {
                frame,
                drawn: Drawn::of_surface(surface),
                world: floats(frame.current()),
                view: floats(context.view()),
            })
        }
    }

    /// The previous transform the shader takes.
    pub fn set_previous(self, previous: Matrix) {
        // SAFETY: 16 f32 of render_models' own frame, which it reads next
        // (0x1B1A1D); nothing else holds them.
        unsafe { write_floats(self.frame.previous(), previous) }
    }
}

/// At `motion_vectors.first_person`: the pass draws its first-person
/// surfaces at the front of the depth range, so each is written whole,
/// whatever depth the frame has there (the viewport's greatest depth
/// becomes its least; the pass tests the frame's depth with less-or-equal
/// and writes none, 0x1D55C3).
pub fn draw_first_person_whole(_: &Context<'_>) {
    const LEAST: usize = 4;
    const GREATEST: usize = 5;
    // SAFETY: the render backend's global, on the render thread inside
    // accumulate_motion_vectors; its viewport is six floats, which
    // set_viewports reads from ours for the call; foreground_end's code
    // sets the game's own back after the draw (0x1B1E3A).
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        let mut viewport: [f32; 6] = floats(backend.viewport());
        viewport[GREATEST] = viewport[LEAST];
        raw::engine_set_viewports(viewport.as_ptr(), Some(backend));
    }
}
