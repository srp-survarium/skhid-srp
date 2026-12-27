//! The render device's side of the anomaly demos (patch 900, demo_zone.rs; docs/notes/anomaly-demos.md): what a
//! frame is seen with, the small buffer that tells every pixel program about the zone ([`Card`]), and a demo's
//! draws over the finished picture or, in the middle of the frame, over its light ([`Painting`]). The render thread's.

use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::{null, null_mut};

use super::back_buffer::{Desc, TEXTURE2D_IID};
use super::hdr::draw::{Recorder, Texture};
use super::hdr::{Com, Graphics, ok};
use super::world::{floats, read};
use super::{Context, Thread};
use crate::glass_layer::Rect;
use crate::raw;

/// The slot of the zone's buffer in every pixel program (`t127`, shaders/sm_4_0/demo/zone.h). The engine binds none
/// so high, and a slot with nothing bound reads 0: a zone of no strength.
const ZONE_SLOT: u32 = 127;
/// `$user$position`: the view depth, in metres.
const POSITION: usize = 9;
/// `$user$normal` and `$user$albedo`, and `$user$generic0`: the frame's light, linear.
const NORMAL: usize = 10;
const ALBEDO: usize = 13;
const LIGHT: usize = 55;
/// The slots a demo's own layers start at, after the picture and its depth.
const PICTURE_AND_DEPTH: usize = 2;
/// The most layers one draw reads.
const LAYERS: usize = 8;

/// The buffer's float4, in zone.h's order.
pub const ROWS: usize = 10;
pub type Rows = [[f32; 4]; ROWS];

/// What a frame is seen with.
#[derive(Clone, Copy)]
pub struct Seen {
    /// World to view and view to clip space, for row vectors.
    pub view: [f32; 16],
    pub projection: [f32; 16],
    pub eye: [f32; 3],
    /// The renderer's clock, seconds.
    pub time: f32,
    /// The greatest depth-buffer value of a first-person surface: it has the front of the range to itself.
    pub hands: f32,
}

impl Seen {
    /// `gbuffer.targets_set`: the frame's surfaces are about to be drawn, with its jitter when it has one.
    pub fn at_stages(ctx: &Context<'_>) -> Option<Seen> {
        // SAFETY: the site's EBX is the stage executing on the render thread; its context and renderer live as long,
        // the matrices, the eye and the clock written for this frame before its stages.
        unsafe {
            let stage = raw::site::gbuffer_targets_set::stage(ctx)?;
            let context = stage.context()?;
            Some(Seen {
                view: floats(context.view()),
                projection: floats(context.projection()),
                eye: floats(context.eye()),
                time: read(context.scene_time()),
                hands: read(stage.owner()?.foreground_depth()),
            })
        }
    }

    /// `render.flash_ui`, of the same frame: the jitter is off, as it is off the frame's depth since its resolve.
    pub fn at_end(self, ctx: &Context<'_>) -> Option<Seen> {
        // SAFETY: the site's first argument is the renderer of the frame's draw, its context alive with it.
        let projection = unsafe { floats(raw::site::render_flash_ui::frame(ctx)?.renderer()?.context()?.projection()) };
        Some(Seen { projection, ..self })
    }

    /// The same frame at a later stage: after the temporal resolve its jitter is off.
    pub fn at_stage(self, stage: &Stage<'_>) -> Seen {
        // SAFETY: the frame's context, which has the projection its stages draw with.
        Seen { projection: unsafe { floats(stage.context.projection()) }, ..self }
    }
}

/// The frame in the middle of its drawing, a stage of it done.
pub struct Stage<'t> {
    context: raw::RendererContext,
    targets: raw::RenderTargetTable,
    _frame: PhantomData<&'t ()>,
}

impl<'t> Stage<'t> {
    /// `glass_layer.stage_done`, after a stage that exists.
    pub fn done(ctx: &'t Context<'_>) -> Option<Stage<'t>> {
        // SAFETY: the site's EBX is a place of the stages' vector whose stage just ran on the render thread; its context
        // and that one's targets are the frame's.
        unsafe {
            let context = raw::site::glass_layer_stage_done::slot(ctx)?.stage()?.context()?;
            Some(Stage { context, targets: context.targets()?, _frame: PhantomData })
        }
    }

    fn target(&self, place: usize) -> Option<raw::RenderTarget> {
        // SAFETY: a place of the frame's targets.
        unsafe { self.targets.places().at(place).target() }
    }

    fn view(&self, ctx: &'t Context<'_>, place: usize) -> View<'t> {
        // SAFETY: a made target's texture.
        View::of(ctx, self.target(place).and_then(|target| unsafe { target.texture() }))
    }

    /// The surfaces' normals (view space, as the G-buffer keeps them) and their colours (linear).
    pub fn surfaces(&self, ctx: &'t Context<'_>) -> [View<'t>; 2] {
        [self.view(ctx, NORMAL), self.view(ctx, ALBEDO)]
    }
}

/// A texture that a draw reads; one with nothing in it reads 0.
#[derive(Clone, Copy)]
pub struct View<'a>(*mut c_void, PhantomData<&'a ()>);

impl<'a> View<'a> {
    /// Of one of the engine's textures, which lives through the frame.
    pub(super) fn of(_: &'a Context<'_>, texture: Option<raw::ResTexture>) -> View<'a> {
        // SAFETY: a live texture's ID3D11ShaderResourceView, 0 for none.
        View(texture.map_or(0, |texture| unsafe { read(texture.shader_view()) }) as usize as *mut c_void, PhantomData)
    }
}

/// `made` as an owned reference, when its call succeeded.
///
/// # Safety
/// `made` is a Direct3D creation call's HRESULT with its out parameter, a reference given to the caller.
unsafe fn owned(hr: u32, object: *mut c_void) -> Option<Com> {
    // SAFETY: as the caller says.
    unsafe { Com::take(hr, object) }
}

/// The zone's buffer, bound for every pixel program of the frame from [`Card::tell`] on, and off again when dropped.
pub struct Card {
    buffer: Texture,
    view: Com,
    /// The triangle over the whole target.
    vertex: Com,
    /// The copies that programs read while they draw onto what they are of ([`Moment::copy`]).
    copies: [Option<Layer>; 3],
}

/// When in a frame a painting is made: each has a picture of its own size and format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// The opaque surfaces are lit, before the temporal resolve.
    Lit,
    /// The see-through glass is lit, in this part of the frame alone (patch 447: the rest of it is the room's still).
    Glass(Rect),
    /// Everything is drawn, before the post-process.
    Drawn,
    Finished,
}

impl Moment {
    /// Its place in [`Card::copies`]: the glass is lit after the resolve, at the drawn frame's size.
    fn copy(self) -> usize {
        match self {
            Moment::Lit => 0,
            Moment::Glass(_) | Moment::Drawn => 1,
            Moment::Finished => 2,
        }
    }
}

impl Card {
    /// `vertex`: full.vs's bytecode.
    pub fn make(_: &Thread, vertex: &[u8]) -> Option<Card> {
        let device = Graphics::get()?.device;
        // D3D11_BUFFER_DESC: default usage, a shader resource.
        let desc = [(ROWS * 16) as u32, 0, 8, 0, 0, 0];
        let mut buffer = None;
        // SAFETY: the render device and a whole descriptor; no initial data.
        let made = unsafe { raw::engine_device_create_buffer(device.ptr(), desc.as_ptr().cast(), null(), &mut buffer) };
        let buffer = Texture(buffer.filter(|_| ok(made))?);
        // D3D11_SHADER_RESOURCE_VIEW_DESC: R32G32B32A32_FLOAT, a buffer, its elements from 0.
        let desc = [2u32, 1, 0, ROWS as u32, 0, 0];
        let mut view = null_mut();
        // SAFETY: a view of the buffer just made, of its format and length.
        let view = unsafe {
            let made = raw::engine_hdr_make_srv(device.ptr(), Some(buffer.0), desc.as_ptr().cast(), &mut view);
            owned(made, view)
        }?;
        let mut shader = null_mut();
        // SAFETY: vs_4_0 bytecode of ours, its whole length, no class linkage.
        let vertex = unsafe {
            let made = raw::engine_hdr_make_vs(device.ptr(), vertex.as_ptr().cast(), vertex.len() as u32, null_mut(), &mut shader);
            owned(made, shader)
        }?;
        Some(Card { buffer, view, vertex, copies: [None, None, None] })
    }

    /// Every pixel program reads `rows` from here on.
    pub fn tell(&self, _: &Context<'_>, rows: &Rows) {
        let Some(graphics) = Graphics::get() else { return };
        // SAFETY: the immediate context on its thread; the whole buffer from as many bytes of ours; one view alive as
        // long as this, which takes it off the slot when it goes.
        unsafe {
            raw::engine_context_update_subresource(Some(graphics.immediate), Some(self.buffer.0), 0, null(), rows.as_ptr().cast(), 0, 0);
            raw::engine_context_ps_set_shader_resources(Some(graphics.immediate), ZONE_SLOT, 1, &self.view.ptr());
        }
    }

    /// The copy for this moment, of the size and format of `of`.
    fn copy_like(&mut self, thread: &Thread, moment: Moment, of: raw::HwResource) -> Option<&Layer> {
        let mut desc = Desc::default();
        // SAFETY: a live texture and room for its descriptor.
        unsafe { raw::engine_texture2d_get_desc(Some(of), (&raw mut desc).cast()) };
        let (size, copy) = ([desc.width, desc.height], &mut self.copies[moment.copy()]);
        if !copy.as_ref().is_some_and(|copy| copy.size == size && copy.format == desc.format) {
            *copy = None;
            *copy = Some(Layer::make(thread, size, desc.format)?);
        }
        copy.as_ref()
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        if let Some(graphics) = Graphics::get() {
            // SAFETY: the immediate context on its thread (a ThreadBound drops this there alone); one empty slot.
            unsafe { raw::engine_context_ps_set_shader_resources(Some(graphics.immediate), ZONE_SLOT, 1, &null_mut()) };
        }
    }
}

/// A pixel program of a demo.
pub struct Program(Com);

impl Program {
    /// Of ps_4_0 bytecode (shaders/demo.sh's).
    pub fn make(_: &Thread, code: &[u8]) -> Option<Program> {
        let device = Graphics::get()?.device;
        let mut shader = null_mut();
        // SAFETY: bytecode of ours, its whole length, no class linkage.
        unsafe {
            let made = raw::engine_hdr_make_ps(device.ptr(), code.as_ptr().cast(), code.len() as u32, null_mut(), &mut shader);
            owned(made, shader)
        }
        .map(Program)
    }
}

/// A texture that one draw writes and another reads.
pub struct Layer {
    texture: Texture,
    view: Com,
    target: Com,
    size: [u32; 2],
    format: u32,
}

impl Layer {
    /// `format` a DXGI_FORMAT.
    pub fn make(_: &Thread, size: [u32; 2], format: u32) -> Option<Layer> {
        let device = Graphics::get()?.device;
        // Default usage, a shader resource and a render target.
        let desc = Desc { width: size[0], height: size[1], mip_levels: 1, array_size: 1, format, samples: 1, bind: 8 | 32, ..Desc::default() };
        let mut texture = None;
        // SAFETY: the render device and a whole descriptor; no initial data.
        let made = unsafe { raw::engine_device_create_texture2d(device.ptr(), (&raw const desc).cast(), null(), &mut texture) };
        let texture = Texture(texture.filter(|_| ok(made))?);
        let (mut view, mut target) = (null_mut(), null_mut());
        // SAFETY: the default views of the texture just made, which has both uses.
        let view = unsafe { owned(raw::engine_hdr_make_srv(device.ptr(), Some(texture.0), null(), &mut view), view) }?;
        // SAFETY: as above.
        let target = unsafe { owned(raw::engine_hdr_make_rtv(device.ptr(), Some(texture.0), null(), &mut target), target) }?;
        Some(Layer { texture, view, target, size, format })
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }
}

/// Where a draw goes.
pub enum Onto<'a> {
    /// The picture the painting is of.
    Picture,
    Layer(&'a Layer),
}

/// A demo's draws at `render.flash_ui`, where the finished picture is on the back buffer and the screen displays are
/// not, or over the frame's light after one of its stages. They are recorded beside the game's own state of the context,
/// which is as it was once they are shown.
pub struct Painting<'t> {
    recorder: Recorder,
    target: *mut c_void,
    /// The back buffer's view, held for this frame alone: a resize wants every reference of it gone.
    _held: Option<Com>,
    card: &'t Card,
    /// The copy of what is drawn onto.
    picture: &'t Layer,
    /// What is drawn of it: its left and top, width and height.
    area: [f32; 4],
    depth: *mut c_void,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Painting<'t> {
    pub fn begin(ctx: &'t Context<'_>, card: &'t mut Card) -> Option<Painting<'t>> {
        let Graphics { device, .. } = Graphics::get()?;
        // SAFETY: the site's arguments: the frame's renderer and the window it presents to, alive for the frame, with
        // the swap chain and the context's targets, which are the picture's at every render scale.
        let (chain, depth) = unsafe {
            let frame = raw::site::render_flash_ui::frame(ctx)?;
            let table = frame.renderer()?.context()?.targets()?;
            let texture = table.places().at(POSITION).target()?.texture()?;
            (frame.window()?.output()?.swap_chain()?, read(texture.shader_view()) as usize as *mut c_void)
        };
        let mut back = None;
        // SAFETY: buffer 0 of the live swap chain as an ID3D11Texture2D, a reference added.
        let got = unsafe { raw::engine_swap_chain_get_buffer(Some(chain), 0, TEXTURE2D_IID.as_ptr().cast(), &mut back) };
        let back = Texture(back.filter(|_| ok(got))?);
        let mut target = null_mut();
        // SAFETY: the default view of a back buffer, which every swap chain's is made for.
        let target = unsafe { owned(raw::engine_hdr_make_rtv(device.ptr(), Some(back.0), null(), &mut target), target) }?;
        Painting::over(ctx, card, Moment::Finished, back.0, target.ptr(), Some(target), depth)
    }

    /// Over the frame's light, at a stage's end.
    pub fn of_light(ctx: &'t Context<'_>, card: &'t mut Card, stage: &Stage<'_>, moment: Moment) -> Option<Painting<'t>> {
        let light = stage.target(LIGHT)?;
        // SAFETY: a made target: its texture and its target view, alive with it through the frame.
        let (texture, target) = unsafe { (light.resource()?, read(light.view()) as usize as *mut c_void) };
        Painting::over(ctx, card, moment, texture, target, None, stage.view(ctx, POSITION).0)
    }

    fn over(
        ctx: &'t Context<'_>, card: &'t mut Card, moment: Moment, texture: raw::HwResource, target: *mut c_void, held: Option<Com>,
        depth: *mut c_void,
    ) -> Option<Painting<'t>> {
        let Graphics { device, .. } = Graphics::get()?;
        card.copy_like(ctx.thread(), moment, texture)?;
        let card: &'t Card = card;
        let picture = card.copies[moment.copy()].as_ref()?;
        let area = match moment {
            Moment::Glass(Rect { left, top, right, bottom }) => [left, top, right - left, bottom - top].map(|side| side as f32),
            Moment::Lit | Moment::Drawn | Moment::Finished => [0.0, 0.0, picture.size[0] as f32, picture.size[1] as f32],
        };
        let mut recorder = None;
        // SAFETY: a context of our own on the live device, its reference ours.
        let made = unsafe { raw::engine_hdr_deferred(device.ptr(), 0, &mut recorder) };
        let recorder = Recorder(recorder.filter(|_| ok(made))?);
        // SAFETY: two textures of one size and format, neither bound on this new context.
        unsafe { raw::engine_context_copy_resource(Some(recorder.0), Some(picture.texture.0), Some(texture)) };
        Some(Painting { recorder, target, _held: held, card, picture, area, depth, _thread: PhantomData })
    }

    /// The picture's size.
    pub fn size(&self) -> [u32; 2] {
        self.picture.size
    }

    /// One draw of `program` over the whole of `onto`: it reads the picture as it was at `t0`, the view depth at `t1`,
    /// `layers` from `t2` on and the zone, and must read no layer it draws onto.
    pub fn draw(&self, program: &Program, onto: Onto<'_>, layers: &[&Layer]) {
        assert!(layers.len() <= LAYERS, "a demo's draw reads at most {LAYERS} layers");
        let mut views = [View(null_mut(), PhantomData); LAYERS];
        for (view, layer) in views.iter_mut().zip(layers) {
            *view = View(layer.view.ptr(), PhantomData);
        }
        self.draw_reading(program, onto, views);
    }

    /// The same, of textures that are not the demo's own.
    pub fn draw_reading(&self, program: &Program, onto: Onto<'_>, read: [View<'_>; LAYERS]) {
        let (target, [left, top, width, height]) = match onto {
            Onto::Picture => (self.target, self.area),
            Onto::Layer(layer) => (layer.target.ptr(), [0.0, 0.0, layer.size[0] as f32, layer.size[1] as f32]),
        };
        let mut views = [null_mut(); PICTURE_AND_DEPTH + LAYERS];
        (views[0], views[1]) = (self.picture.view.ptr(), self.depth);
        for (slot, view) in views[PICTURE_AND_DEPTH..].iter_mut().zip(read) {
            *slot = view.0;
        }
        let viewport = [left, top, width, height, 0.0, 1.0];
        let context = Some(self.recorder.0);
        // SAFETY: our recording context: a target and views alive until its list is executed (the list holds them), a
        // viewport's six floats, a triangle of no vertex buffer by our own programs. Its other states are the
        // defaults: no blend, no depth, no scissor.
        unsafe {
            raw::engine_hdr_target(context, 1, &target, null_mut());
            raw::engine_hdr_viewport(context, 1, viewport.as_ptr().cast());
            raw::engine_hdr_topology(context, 4);
            raw::engine_hdr_vs(context, self.card.vertex.ptr(), null_mut(), 0);
            raw::engine_hdr_ps(context, program.0.ptr(), null_mut(), 0);
            raw::engine_context_ps_set_shader_resources(context, 0, views.len() as u32, views.as_ptr());
            raw::engine_context_ps_set_shader_resources(context, ZONE_SLOT, 1, &self.card.view.ptr());
            raw::engine_hdr_draw(context, 3, 0);
        }
    }

    /// The draws are the frame's.
    pub fn show(self) {
        let Some(graphics) = Graphics::get() else { return };
        let mut list = null_mut();
        // SAFETY: the recording closed, its list's reference ours; then run on the render thread's context, which gets
        // every state of its own back (the last argument).
        unsafe {
            let made = raw::engine_hdr_finish(Some(self.recorder.0), 0, &mut list);
            if let Some(list) = owned(made, list) {
                raw::engine_hdr_execute(Some(graphics.immediate), list.ptr(), 1);
            }
        }
    }
}
