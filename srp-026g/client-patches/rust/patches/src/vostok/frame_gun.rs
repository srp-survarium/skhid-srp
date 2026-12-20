//! Patch 425's views and Direct3D work (the logic is `patches::frame_gun`;
//! docs/notes/frame-warp.md, "The gun layer"): its sites written at the
//! process's start; the frame's colour at slot 22's start, before the first
//! person's forward surfaces, copied into the world picture; the frame's own
//! post programs drawn a second time over it, the complex blend into its
//! toned picture and the final encode into a world layer (a set's of the
//! frame layers).
//!
//! - [`Scratch`]: the world picture (a copy of generic0's desc) and its
//!   toned picture (generic1's), our vertex shader and rasterizer state; made
//!   through the device, made again for another size or format.
//! - [`Foreground`] at `foreground.start`, [`Post`] at `postprocess.blended`
//!   and `postprocess.encoded`: the frame's targets as the engine holds them.
//! - The re-draw ([`Scratch::tone`], [`Scratch::encode`]): the pixel program
//!   the engine just drew with, its constants, samplers and every other texture
//!   as it bound them, drawn once more over a target of ours by our triangle,
//!   with our texture in each slot that held the engine's frame; the game's
//!   state saved and set again.

use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, Ordering};

use super::back_buffer::Desc;
use super::device_context::{Child, Held, PROGRAM_SLOTS, Real, RasterizerState, RenderTargetView, ShaderResourceView,
                            Topology, VertexShader, Viewport};
use super::frame_layers::{BIND_RENDER_TARGET, BIND_SHADER_RESOURCE, Device, Drawn, Refused, WorldLayer, desc_of};
use super::hook::Thread;
use super::render_size::Size;
use super::world::read;
use super::{Context, InstallRefused};
use crate::raw;

/// Our vertex shader for the frame's post programs: `frame_layer.sh build` of
/// shaders/sm_4_0/frame_world.vs (a triangle over the target with SV_Position
/// then TEXCOORD0, the inputs of the complex blend, copy_image and the
/// sharpen).
static VERTEX_CODE: &[u8] = include_bytes!("../frame_warp/frame_world.vs.dxbc");

static STARTED: AtomicBool = AtomicBool::new(false);

/// Why [`start`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    NotTheStart,
    Site(InstallRefused),
}

/// Writes patch 425's sites (`frame_gun.toml`, installed on demand), at
/// memory.arenas_ready's start alone, once (as patch 424's): only the main
/// thread runs the game's code there and no renderer is made. Not called,
/// the exe keeps the game's bytes there.
pub fn start(ctx: &Context<'_>) -> Result<(), StartRefused> {
    if !super::memory_profile::at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(StartRefused::NotTheStart);
    }
    let sites = super::frame_gun_on_demand();
    // SAFETY: checked above: inside allocate_region at the start, the main
    // thread alone runs the game's code until the jumps are written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(StartRefused::Site)?;
    unlocked.write();
    Ok(())
}

/// Whether `SKHID_FRAME_WARP_GUN_LAYER` is `on`.
pub fn asked(thread: &Thread) -> bool {
    let mut room = [0u8; 4];
    let len = super::renderer::get_environment(thread, c"SKHID_FRAME_WARP_GUN_LAYER", &mut room);
    room.get(..len) == Some(&b"on"[..])
}

/// The frame's colour targets the post-process reads, as the renderer
/// context's table holds them (for the frame).
#[derive(Clone, Copy)]
pub struct Targets<'h> {
    /// $user$generic0: the frame's HDR colour (the complex blend's input).
    frame: raw::ResTexture,
    /// $user$generic1: the complex blend's output.
    toned: raw::ResTexture,
    _hook: PhantomData<&'h ()>,
}

impl<'h> Targets<'h> {
    /// # Safety
    /// `context` is the renderer context of the frame being drawn, at a site
    /// of its render thread (its table and targets alive for the hook).
    unsafe fn of(context: raw::RendererContext) -> Option<Targets<'h>> {
        // SAFETY: the caller's: the context's table (+119Ch) and its two
        // textures (get_t 37h and 38h), made with the frame's targets.
        let (frame, toned) = unsafe {
            let table = context.targets()?;
            (table.generic0()?, table.generic1()?)
        };
        Some(Targets { frame, toned, _hook: PhantomData })
    }

    /// generic0's texture.
    fn frame_resource(&self) -> Option<raw::HwResource> {
        // SAFETY: of's: a live texture of the engine's, its +1ACh.
        unsafe { self.frame.hw_resource() }
    }

    /// The shader views of generic0 and generic1 (0 where none): the slots
    /// the post programs read the frame from.
    fn views(&self) -> [u32; 2] {
        // SAFETY: of's: two live textures, their +1B4h.
        unsafe { [read(self.frame.shader_view()), read(self.toned.shader_view())] }
    }

    /// generic0's and generic1's descs.
    fn descs(&self) -> Option<(Desc, Desc)> {
        // SAFETY: of's.
        let toned = unsafe { self.toned.hw_resource() }?;
        Some((desc_of(self.frame_resource()?), desc_of(toned)))
    }
}

/// `foreground.start`: stage_foreground::execute (slot 22) at its start, every
/// world pass of the frame done.
pub struct Foreground<'h> {
    forward: raw::StageForward,
    /// None without its context's table or its two textures.
    targets: Option<Targets<'h>>,
}

impl<'h> Foreground<'h> {
    /// None without slot 15 (the stage then draws no first-person forward
    /// surface either, 0x1AF37F).
    pub fn at(ctx: &'h Context<'_>) -> Option<Foreground<'h>> {
        // SAFETY: the context is this site's: ESI the stage, its renderer
        // (+8) and the renderer's stage vector (+150h), slot 15 (+3Ch) the
        // opaque forward stage: all the renderer's, alive for the frame.
        let forward = unsafe { raw::site::foreground_start::stage(ctx)?.owner()?.stages()?.forward()? };
        // SAFETY: slot 15's renderer context (+4), the frame's, on its
        // render thread.
        let targets = unsafe { forward.context().and_then(|context| Targets::of(context)) };
        Some(Foreground { forward, targets })
    }

    pub fn targets(&self) -> Option<Targets<'h>> {
        self.targets
    }

    /// Slot 15's execute_foreground once more: the first person's forward
    /// surfaces both groups drawn (each surface's early draw, which the
    /// early passes skipped); slot 22's own call draws them again next.
    pub fn draw_first_person(&self) {
        // SAFETY: the renderer's slot 15, on its render thread, at the start
        // of the stage that calls the same function on it next (0x1AF38B):
        // the frame's targets and the first person's list as there.
        unsafe { raw::engine_execute_foreground(Some(self.forward)) }
    }
}

/// `postprocess.blended` and `postprocess.encoded`: the post-process stage
/// right after one of its draws, the draw's program and bindings still bound.
pub struct Post<'h> {
    targets: Targets<'h>,
}

impl<'h> Post<'h> {
    pub fn blended(ctx: &'h Context<'_>) -> Option<Post<'h>> {
        // SAFETY: the context is this site's: EBP the stage, its renderer
        // context (+4), the frame's.
        let context = unsafe { raw::site::postprocess_blended::stage(ctx)?.context()? };
        // SAFETY: the frame's renderer context, on its render thread.
        Some(Post { targets: unsafe { Targets::of(context) }? })
    }

    pub fn encoded(ctx: &'h Context<'_>) -> Option<Post<'h>> {
        // SAFETY: as blended.
        let context = unsafe { raw::site::postprocess_encoded::stage(ctx)?.context()? };
        // SAFETY: as blended.
        Some(Post { targets: unsafe { Targets::of(context) }? })
    }
}

/// What the world picture is made of: generic0's and generic1's descs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    frame: Desc,
    toned: Desc,
}

impl Shape {
    pub fn of(targets: &Targets<'_>) -> Option<Shape> {
        let (frame, toned) = targets.descs()?;
        (frame.samples == 1 && frame.array_size == 1 && toned.samples == 1 && toned.array_size == 1)
            .then_some(Shape { frame, toned })
    }

    pub fn size(&self) -> Size {
        Size { width: self.frame.width, height: self.frame.height }
    }
}

/// The world picture (a copy of generic0, read by the complex blend drawn
/// again), its toned picture (the blend's output, read by the encode drawn
/// again), our shader and state.
pub struct Scratch {
    shape: Shape,
    world: Drawn,
    toned: Drawn,
    vertex: Held<VertexShader>,
    raster: Held<RasterizerState>,
}

impl Scratch {
    pub fn make(thread: &Thread, shape: Shape) -> Result<Scratch, Refused> {
        let device = Device::of(thread).ok_or(Refused::NoDevice)?;
        let ours = |desc: Desc| Desc { usage: 0, bind: BIND_RENDER_TARGET | BIND_SHADER_RESOURCE, cpu_access: 0, misc: 0, ..desc };
        Ok(Scratch {
            shape,
            world: device.drawn(&ours(shape.frame))?,
            toned: device.drawn(&ours(shape.toned))?,
            vertex: device.vertex_shader(VERTEX_CODE)?,
            raster: device.solid()?,
        })
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// The frame's colour copied into the world picture; false (nothing
    /// copied) for targets of another shape than ours.
    pub fn capture(&self, real: &Real<'_>, targets: &Targets<'_>) -> bool {
        if Shape::of(targets) != Some(self.shape) {
            return false;
        }
        let Some(frame) = targets.frame_resource() else { return false };
        // SAFETY: our texture made of generic0's own desc (the shape just
        // compared: one size, format and sample count), generic0 the
        // engine's for the frame, neither mapped.
        unsafe { real.copy_resource(self.world.resource(), frame) };
        true
    }

    /// The complex blend's program drawn again, generic0's slots our world
    /// picture, into its toned picture; false (nothing drawn) for targets of
    /// another shape, or a program that read no generic0.
    pub fn tone(&self, real: &Real<'_>, post: &Post<'_>) -> bool {
        if Shape::of(&post.targets) != Some(self.shape) {
            return false;
        }
        let [frame, _] = post.targets.views();
        self.redraw(real, self.toned.target.child(), self.shape.size(), &[frame], self.world.view.child())
    }

    /// The frame's final encode drawn again, generic0's or generic1's slots
    /// the toned picture, into `layer`; false (nothing drawn) for another
    /// shape, a layer of another size, or a program that read neither.
    pub fn encode(&self, real: &Real<'_>, post: &Post<'_>, layer: &WorldLayer) -> bool {
        if Shape::of(&post.targets) != Some(self.shape) || layer.size() != self.shape.size() {
            return false;
        }
        let Some(target) = layer.view() else { return false };
        let frame = post.targets.views();
        self.redraw(real, target, layer.size(), &frame, self.toned.view.child())
    }

    /// The bound pixel program drawn once more over `target` (of `size`) by
    /// our triangle, every pixel slot that holds one of `replace` given
    /// `with`; the rest of the program's bindings (constants, samplers, its
    /// other textures) as the engine left them. The game's state is saved
    /// and set again (the slots past SavedState's by hand).
    fn redraw(&self, real: &Real<'_>, target: Child<'_, RenderTargetView>, size: Size, replace: &[u32],
              with: Child<'_, ShaderResourceView>) -> bool {
        let bound = real.ps_program_resources();
        let held = |slot: usize| {
            bound[slot].as_ref().map(|view| view.child().address()).filter(|address| replace.contains(address))
        };
        let slots: [bool; PROGRAM_SLOTS] = core::array::from_fn(|slot| held(slot).is_some());
        if !slots.contains(&true) {
            return false;
        }
        let viewport = Viewport { x: 0.0, y: 0.0, width: size.width as f32, height: size.height as f32,
                                  min_depth: 0.0, max_depth: 1.0 };
        let saved = real.save();
        real.om_set_render_targets(&[Some(target)], None);
        real.rs_set_viewports(&[viewport]);
        real.rs_set_state(Some(self.raster.child()));
        real.ia_set_input_layout(None);
        real.ia_set_topology(Topology::TRIANGLE_LIST);
        real.vs_set_shader(Some(self.vertex.child()));
        real.gs_set_shader(None);
        real.om_set_blend(None, [0.0; 4], u32::MAX);
        for (slot, _) in slots.iter().enumerate().filter(|(_, held)| **held) {
            real.ps_set_resource(slot, Some(with));
        }
        real.draw(3, 0);
        for (slot, _) in slots.iter().enumerate().filter(|(_, held)| **held) {
            real.ps_set_resource(slot, bound[slot].as_ref().map(Held::child));
        }
        drop(saved);
        true
    }
}
