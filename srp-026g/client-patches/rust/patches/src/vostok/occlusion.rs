//! Point and spot light answers for patch 190, the camera's surfaces for patch 392 and the
//! foreground test for motion vectors. The other hi-Z stores are in hiz_answers_026g.asm
//! (stage_visibility::occlusion_culling, 0x1B79A0, renderer-026g.md 5.7).
//!
//! occlusion_culling runs in a frame whose query results came in
//! (quary_and_get_results_if_ready 0x1D7E30). Each object in view reads its
//! answer at the index it had in the last query and stores it (the sites:
//! `mov [ecx+N],al`, AL 1 occluded), then takes its index in the query sent
//! now. The answer is a frame or more late, from a depth one frame older
//! still. The render thread's.

use core::marker::PhantomData;
use core::num::NonZeroU32;

use super::context::{Context, Reg};
use super::world::{floats, read, write_floats};
use crate::raw;

/// What the hi-Z query answered for an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Visible,
    Occluded,
}

impl Answer {
    fn of(al: u32) -> Answer {
        if al & 0xFF == 0 { Answer::Visible } else { Answer::Occluded }
    }

    fn al(self) -> u8 {
        match self {
            Answer::Visible => 0,
            Answer::Occluded => 1,
        }
    }
}

/// A point or spot light, by its address (the same light frame to frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightId(u32);

impl LightId {
    #[cfg(test)]
    pub const fn test(id: u32) -> LightId {
        LightId(id)
    }
}

/// An object's index in the query being sent: it grows within a pass of
/// occlusion_culling, from 0 at each (one counter for every kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct QueryIndex(pub u32);

/// `hiz.light_answer`: a point or spot light's answer, about to be stored.
pub struct LightAnswer {
    pub light: LightId,
    pub answer: Answer,
    pub index: QueryIndex,
}

impl LightAnswer {
    pub fn at(ctx: &Context<'_>) -> Option<LightAnswer> {
        // SAFETY: the site's registers: the light (ECX) and its answer (AL).
        unsafe {
            let light = raw::site::hiz_light_answer::light(ctx)?;
            Some(LightAnswer {
                light: LightId(light.address()),
                answer: Answer::of(raw::site::hiz_light_answer::answer(ctx)),
                index: QueryIndex(raw::site::hiz_light_answer::index(ctx)),
            })
        }
    }
}

/// How a model surface in the camera's view is drawn: what
/// render_forward_models (0x1AB412..0x1AB433) and stage_lights'
/// first-person pass (0x192DC4) go by. The NASM's test is the same,
/// first_person_026g.inc's JUMP_IF_FIRST_PERSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// In the first-person pass, after the world and over it: its model's
    /// foreground byte (+114h) or its own (+63h) is set.
    FirstPerson,
    /// With the world.
    World,
}

impl Drawn {
    fn of(model_foreground: u8, surface_foreground: u8) -> Drawn {
        if model_foreground != 0 || surface_foreground != 0 { Drawn::FirstPerson } else { Drawn::World }
    }

    /// How `surface` is drawn.
    ///
    /// # Safety
    /// `surface` is a live surface of a render pass, its model the
    /// instance it belongs to.
    pub(crate) unsafe fn of_surface(surface: raw::RenderSurfaceInstance) -> Drawn {
        // SAFETY: the caller's; both bytes are the surface's and its model's.
        unsafe {
            let model = surface.model().map_or(0, |model| read(model.foreground()));
            Drawn::of(model, read(surface.foreground()))
        }
    }
}

/// At `hiz.light_answer`, set the point or spot light's answer.
pub fn store(ctx: &mut Context<'_>, answer: Answer) {
    ctx.set_reg8(Reg::Eax, answer.al());
}

/// A surface of the camera's list, by its address (never 0): compared only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceId(NonZeroU32);

impl SurfaceId {
    #[cfg(test)]
    pub const fn test(id: u32) -> SurfaceId {
        SurfaceId(NonZeroU32::new(id).expect("a test id is not 0"))
    }
}

/// At `hiz.camera_list`, every frame: the hi-Z test's camera made this frame's. The depth a pass
/// copies is the frame before's, and render_model_bounds draws the bounds with the matrices it
/// kept at its own last call (manager +10Ch view, +14Ch projection, +18Ch view-projection), the
/// camera of the last pass: the frame before's only while every frame is a pass. Kept every
/// frame, the next pass tests the depth with the camera it was drawn with. render_model_bounds
/// still keeps them at its end (the same matrices) and, on its first call, takes the current
/// ones first.
pub fn keep_depth_camera(ctx: &Context<'_>) {
    // SAFETY: the site's ESI, the visibility stage, alive for the frame; its context and manager.
    let Some((context, manager)) = (unsafe {
        raw::site::hiz_camera_list::stage(ctx).and_then(|stage| stage.context().zip(stage.manager()))
    }) else {
        return;
    };
    // SAFETY: three 16-float matrices of the context, read, and of the manager, which only its
    // render_model_bounds reads and writes, on this render thread, at the frame's passes.
    unsafe {
        write_floats::<16>(manager.test_view(), floats::<16>(context.view()));
        write_floats::<16>(manager.test_projection(), floats::<16>(context.projection()));
        write_floats::<16>(manager.test_view_projection(), floats::<16>(context.view_projection()));
    }
}/// The camera's surfaces in the frustum this frame (its context's scene view +44A0h), at
/// `hiz.models_pass` or `hiz.camera_list`: frustum_culling has made the list, which stays as it
/// is until the frame's filter (filter_and_sort_models 0x1B7360). A surface's place in it is the
/// hi-Z query index the pass of this frame gives it (models first, from 0).
pub struct CameraSurfaces<'c> {
    first: Option<raw::CameraSurface>,
    count: usize,
    _site: PhantomData<&'c Context<'c>>,
}

impl<'c> CameraSurfaces<'c> {
    /// At `hiz.models_pass`: occlusion_culling about to read this frame's answers.
    pub fn at_models_pass(ctx: &'c Context<'c>) -> Option<Self> {
        // SAFETY: the site's ESI, the visibility stage, alive for the frame.
        Self::of(unsafe { raw::site::hiz_models_pass::stage(ctx) }?)
    }

    /// At `hiz.camera_list`: this frame's culling done, its answers stored.
    pub fn at_camera_list(ctx: &'c Context<'c>) -> Option<Self> {
        // SAFETY: the site's ESI, the visibility stage, alive for the frame.
        Self::of(unsafe { raw::site::hiz_camera_list::stage(ctx) }?)
    }

    fn of(stage: raw::StageVisibility) -> Option<Self> {
        // SAFETY: the stage's context and its scene view, the render thread's for the frame; the
        // list's two bounds, which nothing changes while the stage runs this frame.
        unsafe {
            let view = stage.context()?.scene_view()?;
            let first = view.camera_surfaces();
            let end = view.camera_surfaces_end();
            let count = match (first, end) {
                (Some(first), Some(end)) => end.index_from(first).expect("the camera's surfaces end a whole pointer on"),
                _ => 0,
            };
            Some(CameraSurfaces { first, count, _site: PhantomData })
        }
    }

    /// How many surfaces the list holds.
    pub fn count(&self) -> usize {
        self.count
    }

    /// The surface at `place`, below `count`.
    pub fn at(&self, place: usize) -> ListedSurface<'c> {
        assert!(place < self.count, "a place of the camera's list");
        let first = self.first.expect("a list with surfaces has a first");
        // SAFETY: a place below the count; each holds a live surface for the frame.
        let surface = unsafe { first.at(place).surface() }.expect("a surface in the camera's list");
        ListedSurface { surface, _site: PhantomData }
    }
}

/// A surface of the camera's list, for the frame.
pub struct ListedSurface<'c> {
    surface: raw::RenderSurfaceInstance,
    _site: PhantomData<&'c Context<'c>>,
}

impl ListedSurface<'_> {
    pub fn id(&self) -> SurfaceId {
        SurfaceId(NonZeroU32::new(self.surface.address()).expect("a surface's address"))
    }

    /// The index it took in the last pass it was in (+40h); none before its first.
    pub fn query_index(&self) -> Option<QueryIndex> {
        // SAFETY: the surface's own field, live for the frame.
        let index = unsafe { read(self.surface.query_index()) };
        (index != u32::MAX).then_some(QueryIndex(index))
    }

    /// The next pass reads no answer for it and stores it visible, as for a surface never
    /// queried (0x1B7AA3); it then takes its index as every surface does.
    pub fn forget_answer(&self) {
        // SAFETY: the surface's own field, which only this thread's passes write.
        unsafe { self.surface.query_index().write_volatile(u32::MAX) }
    }

    /// Drawn this frame: its stored answer visible (+61h, what the filter and the seen loop read).
    pub fn show(&self) {
        // SAFETY: the surface's own byte, which only this thread's passes write.
        unsafe { self.surface.occluded().write_volatile(0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surface_is_first_person_by_its_models_byte_or_its_own() {
        assert_eq!(Drawn::of(0, 0), Drawn::World);
        assert_eq!(Drawn::of(1, 0), Drawn::FirstPerson);
        assert_eq!(Drawn::of(0, 1), Drawn::FirstPerson);
        assert_eq!(Drawn::of(0xFF, 0xFF), Drawn::FirstPerson);
    }
}
