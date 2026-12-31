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
use core::num::{NonZeroU32, NonZeroU64, NonZeroU8};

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

/// What a surface's hi-Z bound is made of, as get_results_and_prepare_bounds_models makes it
/// (0x1B7AC2..0x1B7B8B): its render surface's box (+38h, its +20h) under its world matrix (+50h,
/// 16 f32). The box is the render surface's for its life (render_surface::load writes it; a skinned
/// one's update, 0x15A4F0, leaves it: the mesh update it calls is 0x75AF0, `ret 4`), so the render
/// surface's address stands for it and its 24 bytes, elsewhere in memory, are not read each frame.
/// Two equal keys are the same bound, bit for bit (a 64-bit hash of the address and the 16 floats'
/// bits, two 32-bit lanes: 32-bit multiplies, cheap on this i686 code); anything that moved, turned
/// or took another surface has another. Compared only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BoundKey(NonZeroU64);

impl BoundKey {
    #[cfg(test)]
    pub const fn test(key: u64) -> BoundKey {
        BoundKey(NonZeroU64::new(key).expect("a test key is not 0"))
    }

    /// One of no bound, for a table's empty places.
    pub(super) const NONE: BoundKey = BoundKey(NonZeroU64::MIN);

    pub(super) fn of(words: impl Iterator<Item = u32>) -> BoundKey {
        let (a, b) = words.fold((0x811C_9DC5u32, 0x9E37_79B9u32), |(a, b), word| {
            let a = (a ^ word).wrapping_mul(0x85EB_CA6B);
            (a ^ a >> 13, (b.rotate_left(5) ^ word).wrapping_mul(0xC2B2_AE35))
        });
        BoundKey(NonZeroU64::new(u64::from(a) << 32 | u64::from(b)).unwrap_or(NonZeroU64::MIN))
    }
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
}

/// Turns the hi-Z occlusion off for the rest of the run (the render option +12Dh, which
/// execute_stage and the filter read each frame): a diagnostic's control, every model, light and
/// grass patch in the frustum drawn.
pub fn turn_off(_: &Context<'_>) {
    // SAFETY: the render options' byte, which the render thread reads (this one) and nothing
    // else writes after the options' defaults.
    unsafe {
        if let Some(options) = raw::image::render_options_global().options() {
            options.use_hiz_occlusion().write_volatile(0);
        }
    }
}

/// The camera a frame draws with, as the hi-Z test reads it: its eye (the renderer context's
/// +54A4h, world metres) and its view's axes in the world (the view matrix +4E18h, row vectors:
/// its first three columns).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    eye: [f32; 3],
    axes: [[f32; 3]; 3],
}

impl View {
    #[cfg(test)]
    pub const fn test(eye: [f32; 3], axes: [[f32; 3]; 3]) -> View {
        View { eye, axes }
    }

    pub fn eye(self) -> [f32; 3] {
        self.eye
    }

    /// A world direction in this view's axes (x right, y up, z ahead).
    pub fn direction(self, world: [f32; 3]) -> [f32; 3] {
        self.axes.map(|axis| axis[0] * world[0] + axis[1] * world[1] + axis[2] * world[2])
    }

    /// A world point in this view's space.
    pub fn point(self, world: [f32; 3]) -> [f32; 3] {
        self.direction([world[0] - self.eye[0], world[1] - self.eye[1], world[2] - self.eye[2]])
    }
}

/// How far the camera may step from the one its depth was drawn with, a bound staying hidden: the
/// levels of hiz_fill_culling_results_buffer.ps's `LEVELS` (srp-026g/shaders/sm_4_0), metres. An
/// answer is used three or four frames after its camera (a pass every second frame), so its step
/// is a speed times four frames at most: a 5.3 m/s sprint stays within `Near` from 283 frames a
/// second, `Mid` from 141, `Far` from 61 (a 3.7 m/s walk from 200, 100 and 43).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Near,
    Mid,
    Far,
}

impl Level {
    pub fn metres(self) -> f32 {
        match self {
            Level::Near => 0.075,
            Level::Mid => 0.15,
            Level::Far => 0.35,
        }
    }
}

/// A side of the view the occluders over a bound may come from in a step: grown toward, x then y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Negative,
    Positive,
}

/// A hidden bound's answer: for each quadrant the occluders may come from (x side, y side), the
/// farthest level of step it stays hidden for, none for the camera alone. The byte of the result
/// target: bits 2q..2q+1, q = x | y << 1 (1 the positive side), 0 the farthest level, 3 none;
/// hidden for the camera alone in every quadrant is 254 (255 is visible), which reads so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tolerance(NonZeroU8);

/// The byte of a bound hidden for the camera alone in every quadrant.
const STILL_ONLY: u8 = 254;

impl Tolerance {
    /// A test answer: each quadrant's level, by q.
    #[cfg(test)]
    pub fn test(levels: [Option<Level>; 4]) -> Tolerance {
        let byte = levels.iter().enumerate().fold(0u8, |byte, (q, level)| {
            let field = match level {
                Some(Level::Far) => 0,
                Some(Level::Mid) => 1,
                Some(Level::Near) => 2,
                None => 3,
            };
            byte | field << (2 * q)
        });
        Tolerance::of(byte.min(254)).expect("a hidden answer is not 255")
    }

    fn of(byte: u8) -> Option<Tolerance> {
        byte.checked_add(1).and_then(NonZeroU8::new).map(Tolerance)
    }

    /// The level of the quadrant the occluders come from.
    pub fn level(self, x: Side, y: Side) -> Option<Level> {
        let byte = self.0.get() - 1;
        if byte == STILL_ONLY {
            return None;
        }
        let q = (x == Side::Positive) as u8 | ((y == Side::Positive) as u8) << 1;
        match byte >> (2 * q) & 3 {
            0 => Some(Level::Far),
            1 => Some(Level::Mid),
            2 => Some(Level::Near),
            _ => None,
        }
    }
}

/// What the hi-Z test said of a bound: its byte in the results (the R8 result target, 255 for
/// 1.0). 0, which every native reader takes as occluded (setz at 0x1B7AB4 and its kin), is a
/// bound hidden in every quadrant for the farthest level; any other reads as visible to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryAnswer {
    /// Some of it seen from the camera the depth was drawn with, or unknown.
    Visible,
    Hidden(Tolerance),
}

impl QueryAnswer {
    fn of(byte: u8) -> QueryAnswer {
        Tolerance::of(byte).map_or(QueryAnswer::Visible, QueryAnswer::Hidden)
    }
}

/// What the pass about to read the results stores for a surface (0x1B7AB0: 0 occluded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Visible,
    Occluded,
}

/// The results of the last hi-Z query, at `hiz.models_pass`: [stage+1Ch], a byte per bound in
/// query order, [stage+20h] of them; the pass reads them next.
pub struct QueryResults<'c> {
    stage: raw::StageVisibility,
    count: usize,
    _site: PhantomData<&'c Context<'c>>,
}

impl QueryResults<'_> {
    fn at(&self, QueryIndex(index): QueryIndex) -> Option<*mut u8> {
        let index = index as usize;
        // SAFETY: the stage's results pointer, the render thread's for the frame.
        let first = unsafe { self.stage.results() };
        (index < self.count && !first.is_null()).then(|| first.wrapping_add(index))
    }

    /// The answer of the bound at `index`; none past the last query's bounds.
    pub fn get(&self, index: QueryIndex) -> Option<QueryAnswer> {
        // SAFETY: a byte of the results, below their count (the buffer holds 0x10000).
        self.at(index).map(|at| QueryAnswer::of(unsafe { at.read_volatile() }))
    }

    /// Every bound from `first` on (the other kinds': lights, grass, decals, ambient lights,
    /// probes, ambient volumes, particles, portals, after the models) answered as the shipped test
    /// would: occluded (0) when hidden from the depth's camera, whatever step it holds for.
    pub fn others_as_shipped(&self, QueryIndex(first): QueryIndex) {
        for index in first..self.count as u32 {
            if let Some(at) = self.at(QueryIndex(index)) {
                // SAFETY: as `set`.
                unsafe {
                    if at.read_volatile() != 255 {
                        at.write_volatile(0);
                    }
                }
            }
        }
    }

    /// What the pass stores for the bound at `index` (its byte made 0 or 255).
    pub fn set(&self, index: QueryIndex, store: Store) {
        let byte = match store {
            Store::Visible => 255,
            Store::Occluded => 0,
        };
        if let Some(at) = self.at(index) {
            // SAFETY: as `get`; only this render thread's passes read the results.
            unsafe { at.write_volatile(byte) }
        }
    }
}

/// The frame at `hiz.models_pass`: occlusion_culling about to read the last query's results.
pub struct ModelsPass<'c> {
    pub surfaces: CameraSurfaces<'c>,
    pub results: QueryResults<'c>,
    pub view: Option<View>,
}

impl<'c> ModelsPass<'c> {
    pub fn at(ctx: &'c Context<'c>) -> Option<Self> {
        // SAFETY: the site's ESI, the visibility stage, alive for the frame.
        let stage = unsafe { raw::site::hiz_models_pass::stage(ctx) }?;
        // SAFETY: the stage's own count, written at its passes on this thread; the buffer
        // holds 0x10000 results (its constructor, 0x1B68F4).
        let count = (unsafe { read(stage.results_count()) } as usize).min(0x10000);
        let results = QueryResults { stage, count, _site: PhantomData };
        Some(ModelsPass { surfaces: CameraSurfaces::of(stage)?, results, view: frame_view(stage) })
    }
}

/// The frame at `hiz.camera_list`: its culling done, a pass's answers stored.
pub struct CameraList<'c> {
    pub surfaces: CameraSurfaces<'c>,
    pub view: Option<View>,
}

impl<'c> CameraList<'c> {
    pub fn at(ctx: &'c Context<'c>) -> Option<Self> {
        // SAFETY: the site's ESI, the visibility stage, alive for the frame.
        let stage = unsafe { raw::site::hiz_camera_list::stage(ctx) }?;
        Some(CameraList { surfaces: CameraSurfaces::of(stage)?, view: frame_view(stage) })
    }
}

fn frame_view(stage: raw::StageVisibility) -> Option<View> {
    // SAFETY: the stage's context, the render thread's for the frame; its eye (3 f32) and view
    // (16 f32), set for the frame before the stages run.
    let (eye, view) = unsafe {
        let context = stage.context()?;
        (floats::<3>(context.eye()), floats::<16>(context.view()))
    };
    Some(View { eye, axes: [0, 1, 2].map(|k| [view[k], view[4 + k], view[8 + k]]) })
}

/// The camera's surfaces in the frustum this frame (its context's scene view +44A0h), at
/// `hiz.models_pass` or `hiz.camera_list`: frustum_culling has made the list, which stays as it
/// is until the frame's filter (filter_and_sort_models 0x1B7360). A surface's place in it is the
/// hi-Z query index the pass of this frame gives it (models first, from 0).
pub struct CameraSurfaces<'c> {
    first: Option<raw::CameraSurface>,
    count: usize,
    _site: PhantomData<&'c Context<'c>>,
}

impl<'c> CameraSurfaces<'c> {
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

    /// Left out this frame (+61h set).
    pub fn left_out(&self) -> bool {
        // SAFETY: as `show`.
        unsafe { read(self.surface.occluded()) != 0 }
    }

    /// What its hi-Z bound is made of now; none without a world matrix or a render surface.
    pub fn bound(&self) -> Option<BoundKey> {
        // SAFETY: the surface's own fields, live for the frame: its render surface (compared by
        // its address) and its world matrix (16 f32), which the frame's draw reads as they are.
        unsafe {
            let surface = self.surface.surface()?.address();
            let matrix = self.surface.transform();
            if matrix.is_null() {
                return None;
            }
            Some(BoundKey::of(core::iter::once(surface).chain(floats::<16>(matrix).map(f32::to_bits))))
        }
    }

    /// Its bound sphere (+10h: centre, radius).
    pub fn sphere(&self) -> [f32; 4] {
        // SAFETY: the surface's own four floats, live for the frame.
        unsafe { floats::<4>(self.surface.sphere()) }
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
