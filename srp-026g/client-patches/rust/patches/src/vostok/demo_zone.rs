//! The render device's side of the anomaly demos (patch 900, demo_zone.rs; docs/notes/anomaly-demos.md): what a
//! frame is seen with, the small buffer that tells every pixel program about the zone ([`Card`]), and a demo's
//! draws over the finished picture or into the frame while it is made ([`Painting`]). The render thread's.

use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::{null, null_mut};

use super::back_buffer::{Desc, TEXTURE2D_IID};
use super::hdr::draw::{Recorder, Texture};
use super::hdr::{Com, Graphics, ok};
use super::world::{GameWorld, floats, read};
use super::{Context, PLACES, Thread};
use crate::glass_layer::Rect;
use crate::raw;

/// The slot of the zone's buffer in every pixel program (`t127`, shaders/sm_4_0/demo/zone.h). The engine binds none
/// so high, and a slot with nothing bound reads 0: a zone of no strength.
const ZONE_SLOT: u32 = 127;
/// `$user$position`: the view depth, in metres.
const POSITION: usize = 9;
/// `$user$normal` (view space, two numbers) and `$user$albedo`.
const NORMAL: usize = 10;
const ALBEDO: usize = 13;
/// `$user$accum_diffuse`: the light on each surface, before its albedo.
const ACCUM_DIFFUSE: usize = 31;
/// `$user$generic0`: the lit frame, linear.
const LIGHT: usize = 55;
/// The G-buffer's place among the stages.
const GBUFFER: usize = 1;
/// The slots a demo's own layers start at, after the picture and its depth.
const PICTURE_AND_DEPTH: usize = 2;
/// The most layers one draw reads.
const LAYERS: usize = 13;
/// Normals, linear colour, surface parameters, triangle ID and material table.
const MATERIALS: usize = 8;
const PARAMETERS: usize = 15;

/// The buffer's float4, in zone.h's order: the zone's and the frame's, then the chosen demo's own, at most one more
/// than there are places in the match.
pub const OF_THE_FRAME: usize = 9;
pub const OWN: usize = 1 + PLACES;
pub const ROWS: usize = OF_THE_FRAME + OWN;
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

    /// The way the eye looks.
    pub fn look(&self) -> [f32; 3] {
        [self.view[2], self.view[6], self.view[10]]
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

/// The frame in the middle of its drawing, a stage of it done (`glass_layer.stage_done`).
pub struct Stage<'t> {
    context: raw::RendererContext,
    targets: raw::RenderTargetTable,
    _frame: PhantomData<&'t ()>,
}

impl<'t> Stage<'t> {
    pub fn done(ctx: &'t Context<'_>) -> Option<Stage<'t>> {
        // SAFETY: at that site, inside execute_stages on the render thread: the renderer's stages, their one context and
        // its targets are alive for the frame.
        unsafe {
            let context = raw::site::glass_layer_stage_done::renderer(ctx)?.places()?.at(GBUFFER).stage()?.context()?;
            Some(Stage { context, targets: context.targets()?, _frame: PhantomData })
        }
    }

    fn target(&self, place: usize) -> Option<raw::RenderTarget> {
        // SAFETY: a place of the frame's targets.
        unsafe { self.targets.places().at(place).target() }
    }

    fn view(&self, ctx: &'t Context<'_>, place: usize) -> View<'t> {
        // SAFETY: a made target's texture.
        View::of_engine(ctx, self.target(place).and_then(|target| unsafe { target.texture() }))
    }

    /// The surfaces' normals (view space, as the G-buffer keeps them) and their colours (linear).
    pub fn surfaces(&self, ctx: &'t Context<'_>) -> [View<'t>; 2] {
        [self.view(ctx, NORMAL), self.view(ctx, ALBEDO)]
    }
}

/// What a draw can read: a texture's view, of any kind, alive as long as its owner. One of nothing reads 0.
#[derive(Clone, Copy)]
pub struct View<'a>(*mut c_void, PhantomData<&'a ()>);

impl<'a> View<'a> {
    /// An absent input, including a simulation's first frame.
    pub fn empty() -> Self {
        Self(null_mut(), PhantomData)
    }

    /// # Safety
    /// `view` is a shader resource view of the render device that `_owner` holds a reference of.
    pub(super) unsafe fn of<T>(_owner: &'a T, view: *mut c_void) -> View<'a> {
        View(view, PhantomData)
    }

    /// Of one of the engine's textures, which lives through the frame.
    pub(super) fn of_engine(_: &'a Context<'_>, texture: Option<raw::ResTexture>) -> View<'a> {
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
    /// The copies that programs read while they draw onto what they are of ([`copy_for`]).
    copies: [Option<Layer>; 3],
    /// A draw's colour added to what is there, times the draw's alpha: made for the first draw that wants it.
    through: Option<Com>,
}

/// When in a frame a painting over its light is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// The opaque surfaces are lit, before the temporal resolve.
    Lit,
    /// The see-through glass is lit, in this part of the frame alone (patch 447: the rest of it is the room's still).
    Glass(Rect),
    /// Everything is drawn, before the post-process.
    Drawn,
}

/// The place in [`Card::copies`] of the copy for this moment, or for the finished picture: each has a size and format of
/// its own. The glass is lit after the resolve, at the drawn frame's size.
fn copy_for(moment: Option<Moment>) -> usize {
    match moment {
        Some(Moment::Lit) => 0,
        Some(Moment::Glass(_) | Moment::Drawn) => 1,
        None => 2,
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
        Some(Card { buffer, view, vertex, copies: [None, None, None], through: None })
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

    /// The copy at `place` is of the size and format of `of`.
    fn copy_like(&mut self, thread: &Thread, place: usize, of: &Desc) -> Option<()> {
        let (size, copy) = ([of.width, of.height], &mut self.copies[place]);
        if !copy.as_ref().is_some_and(|copy| copy.size == size && copy.format == of.format) {
            *copy = None;
            *copy = Some(Layer::make(thread, size, of.format)?);
        }
        Some(())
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

/// DXGI_FORMAT_R16_UNORM.
const R16_UNORM: u32 = 56;

/// A D3D11_SUBRESOURCE_DATA.
#[repr(C)]
struct Filled {
    data: *const c_void,
    row_pitch: u32,
    depth_pitch: u32,
}

impl Layer {
    /// `format` a DXGI_FORMAT.
    pub fn make(thread: &Thread, size: [u32; 2], format: u32) -> Option<Layer> {
        // SAFETY: no initial data.
        unsafe { Self::create(thread, size, format, null()) }
    }

    /// A square of 16-bit fractions, read as 0 to 1, from their little-endian bytes.
    pub fn of_fractions(thread: &Thread, side: u32, bytes: &[u8]) -> Option<Layer> {
        assert_eq!(bytes.len(), (side * side * 2) as usize, "a square of 16-bit fractions");
        let filled = Filled { data: bytes.as_ptr().cast(), row_pitch: side * 2, depth_pitch: 0 };
        // SAFETY: the texture's one level, whole, by the assertion above.
        unsafe { Self::create(thread, [side; 2], R16_UNORM, &filled) }
    }

    /// # Safety
    /// `filled` is null, or its data holds `size` in `format`.
    unsafe fn create(_: &Thread, size: [u32; 2], format: u32, filled: *const Filled) -> Option<Layer> {
        let device = Graphics::get()?.device;
        // Default usage, a shader resource and a render target.
        let desc = Desc { width: size[0], height: size[1], mip_levels: 1, array_size: 1, format, samples: 1, bind: 8 | 32, ..Desc::default() };
        let mut texture = None;
        // SAFETY: the render device and a whole descriptor; the data as the caller says, read before the call returns.
        let made = unsafe { raw::engine_device_create_texture2d(device.ptr(), (&raw const desc).cast(), filled.cast(), &mut texture) };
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

    pub fn view(&self) -> View<'_> {
        // SAFETY: the layer's own view, which it holds.
        unsafe { View::of(self, self.view.ptr()) }
    }

    /// The whole of it from `texels`, row by row, before the frame's draws that follow.
    pub fn fill<T: Texel>(&self, _: &Context<'_>, texels: &[T]) {
        let [width, height] = self.size.map(|side| side as usize);
        assert!(T::FORMAT == self.format && texels.len() == width * height, "a layer is filled with its own texels");
        let Some(graphics) = Graphics::get() else { return };
        let row = (width * size_of::<T>()) as u32;
        // SAFETY: the immediate context on its thread; a texture of this size and format, from as many texels of it.
        unsafe {
            raw::engine_context_update_subresource(
                Some(graphics.immediate), Some(self.texture.0), 0, null(), texels.as_ptr().cast(), row, 0);
        }
    }
}

/// What a layer is filled with, as the DXGI_FORMAT it is.
pub trait Texel: Copy {
    const FORMAT: u32;
}

/// R8_UINT, one material per baked chart.
impl Texel for u8 {
    const FORMAT: u32 = 62;
}

/// R16G16B16A16_UNORM.
impl Texel for [u16; 4] {
    const FORMAT: u32 = 11;
}

/// R8G8B8A8_UNORM.
impl Texel for [u8; 4] {
    const FORMAT: u32 = 28;
}

/// R8G8B8A8_SNORM.
impl Texel for [i8; 4] {
    const FORMAT: u32 = 31;
}

/// Where a draw goes.
pub enum Onto<'a> {
    /// What the painting is of: the finished picture, or a target of the frame.
    Picture,
    Layer(&'a Layer),
}

/// A target of the frame that a painting adds to while it is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The light on the surfaces, once the lamps' is in it: at the frame's own size, with its jitter.
    Light,
    /// All of the world with the air and the smoke in it, in light, before the tone: past the frame's temporal resolve.
    Scene,
}

/// A demo's draws at `render.flash_ui`, where the finished picture is on the back buffer and the screen displays are
/// not, or into the frame after one of its stages. They are recorded beside the game's own state of the context,
/// which is as it was once they are shown.
pub struct Painting<'t> {
    recorder: Recorder,
    target: *mut c_void,
    /// The back buffer's view, held for this frame alone: a resize wants every reference of it gone.
    _held: Option<Com>,
    card: &'t Card,
    /// The target's.
    size: [u32; 2],
    format: u32,
    /// What is drawn of it: its left and top, width and height.
    area: [f32; 4],
    /// What the programs read at `t0` and `t1`.
    first: View<'t>,
    depth: View<'t>,
    /// The blend of a draw onto the target; null: it replaces what was there.
    blend: *mut c_void,
    _thread: PhantomData<&'t Thread>,
}

/// # Safety
/// `texture` is a live 2D texture.
unsafe fn described(texture: raw::HwResource) -> Desc {
    let mut desc = Desc::default();
    // SAFETY: as the caller says, and room for its descriptor.
    unsafe { raw::engine_texture2d_get_desc(Some(texture), (&raw mut desc).cast()) };
    desc
}

/// A recording context of our own.
fn recorder(graphics: &Graphics) -> Option<Recorder> {
    let mut recorder = None;
    // SAFETY: a context of our own on the live device, its reference ours.
    let made = unsafe { raw::engine_hdr_deferred(graphics.device.ptr(), 0, &mut recorder) };
    Some(Recorder(recorder.filter(|_| ok(made))?))
}

/// The blend of a draw that adds to the frame: ONE, SRC_ALPHA, ADD; the target's own alpha stays.
fn through(graphics: &Graphics) -> Option<Com> {
    // A D3D11_BLEND_DESC: one record for every target.
    let mut desc = [0u32; 66];
    desc[2..10].copy_from_slice(&[1, 2, 5, 1, 1, 2, 1, 0x07]);
    let mut state = null_mut();
    // SAFETY: the live device, a whole descriptor and one output.
    unsafe { owned(raw::engine_device_create_blend_state(graphics.device.ptr(), desc.as_ptr().cast(), &mut state), state) }
}

impl<'t> Painting<'t> {
    /// Over the finished picture.
    pub fn begin(ctx: &'t Context<'_>, card: &'t mut Card) -> Option<Painting<'t>> {
        let Graphics { device, .. } = Graphics::get()?;
        // SAFETY: the site's arguments: the frame's renderer and the window it presents to, alive for the frame, with
        // the swap chain and the context's targets, which are the picture's at every render scale.
        let (chain, depth) = unsafe {
            let frame = raw::site::render_flash_ui::frame(ctx)?;
            let table = frame.renderer()?.context()?.targets()?;
            (frame.window()?.output()?.swap_chain()?, table.places().at(POSITION).target()?.texture()?)
        };
        let mut back = None;
        // SAFETY: buffer 0 of the live swap chain as an ID3D11Texture2D, a reference added.
        let got = unsafe { raw::engine_swap_chain_get_buffer(Some(chain), 0, TEXTURE2D_IID.as_ptr().cast(), &mut back) };
        let back = Texture(back.filter(|_| ok(got))?);
        let mut target = null_mut();
        // SAFETY: the default view of a back buffer, which every swap chain's is made for.
        let target = unsafe { owned(raw::engine_hdr_make_rtv(device.ptr(), Some(back.0), null(), &mut target), target) }?;
        Painting::over(ctx, card, None, back.0, target.ptr(), Some(target), View::of_engine(ctx, Some(depth)))
    }

    /// Over the frame's light, at a stage's end.
    pub fn of_light(ctx: &'t Context<'_>, card: &'t mut Card, stage: &Stage<'t>, moment: Moment) -> Option<Painting<'t>> {
        let light = stage.target(LIGHT)?;
        // SAFETY: a made target: its texture and its target view, alive with it through the frame.
        let (texture, target) = unsafe { (light.resource()?, read(light.view()) as usize as *mut c_void) };
        Painting::over(ctx, card, Some(moment), texture, target, None, stage.view(ctx, POSITION))
    }

    /// Over a texture, of which the programs read a copy. No `moment`: the finished picture.
    fn over(
        ctx: &'t Context<'_>, card: &'t mut Card, moment: Option<Moment>, texture: raw::HwResource, target: *mut c_void, held: Option<Com>,
        depth: View<'t>,
    ) -> Option<Painting<'t>> {
        let graphics = Graphics::get()?;
        // SAFETY: the back buffer or a target of the frame, alive through it.
        let desc = unsafe { described(texture) };
        card.copy_like(ctx.thread(), copy_for(moment), &desc)?;
        let card: &'t Card = card;
        let copy = card.copies[copy_for(moment)].as_ref()?;
        let area = match moment {
            Some(Moment::Glass(Rect { left, top, right, bottom })) => [left, top, right - left, bottom - top].map(|side| side as f32),
            Some(Moment::Lit | Moment::Drawn) | None => whole(copy.size),
        };
        let recorder = recorder(&graphics)?;
        // SAFETY: two textures of one size and format, neither bound on this new context.
        unsafe { raw::engine_context_copy_resource(Some(recorder.0), Some(copy.texture.0), Some(texture)) };
        Some(Painting {
            recorder, target, _held: held, card, size: copy.size, format: copy.format, area, first: copy.view(), depth, blend: null_mut(),
            _thread: PhantomData,
        })
    }

    /// Into a part of the frame just done: each draw's colour is added to what is there times the draw's alpha. The
    /// programs read the surfaces' normals in the picture's place.
    pub fn within(ctx: &'t Context<'_>, card: &'t mut Card, stage: &Stage<'t>, part: Part) -> Option<Painting<'t>> {
        let graphics = Graphics::get()?;
        if card.through.is_none() {
            card.through = through(&graphics);
        }
        let card: &'t Card = card;
        let made = stage.target(match part {
            Part::Light => ACCUM_DIFFUSE,
            Part::Scene => LIGHT,
        })?;
        // SAFETY: a made target: its texture and its target view, alive with it through the frame.
        let (Desc { width, height, format, .. }, target) =
            unsafe { (described(made.texture()?.hw_resource()?), read(made.view()) as usize as *mut c_void) };
        Some(Painting {
            recorder: recorder(&graphics)?, target, _held: None, card, size: [width, height], format, area: whole([width, height]),
            first: stage.view(ctx, NORMAL), depth: stage.view(ctx, POSITION), blend: card.through.as_ref()?.ptr(), _thread: PhantomData,
        })
    }

    /// The size of what the painting is of.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The draws read `rows`, all of them: they are done only once shown.
    pub fn tell(&self, ctx: &Context<'_>, rows: &Rows) {
        self.card.tell(ctx, rows);
    }

    /// An empty layer of the size and format of what the painting is of.
    pub fn layer(&self, thread: &Thread) -> Option<Layer> {
        Layer::make(thread, self.size, self.format)
    }

    /// The G-buffer registers t10..t14 of demo/matter.h. An absent texture is
    /// unbound explicitly, so a change of map cannot keep an older material.
    pub fn on_surfaces(&self, program: &Program, onto: Onto<'_>, read: &[View<'_>], stage: &Stage<'_>, ctx: &Context<'_>, labels: [Option<View<'_>>; 2]) {
        assert!(read.len() <= MATERIALS);
        let empty = View::empty();
        let mut inputs = [empty; LAYERS];
        inputs[..read.len()].copy_from_slice(read);
        let [normal, paint] = stage.surfaces(ctx);
        inputs[MATERIALS..].copy_from_slice(&[
            normal, paint, stage.view(ctx, PARAMETERS), labels[0].unwrap_or(empty), labels[1].unwrap_or(empty),
        ]);
        self.draw(program, onto, &inputs);
    }

    /// One draw of `program` over the whole of `onto`: it reads the picture as it was at `t0` (within the frame, the
    /// surfaces' normals), the view depth at `t1`, `read` from `t2` on and the zone, and must read no layer it draws onto.
    pub fn draw(&self, program: &Program, onto: Onto<'_>, read: &[View<'_>]) {
        assert!(read.len() <= LAYERS, "a demo's draw reads at most {LAYERS} layers");
        let (target, [left, top, width, height], blend) = match onto {
            Onto::Picture => (self.target, self.area, self.blend),
            Onto::Layer(layer) => (layer.target.ptr(), whole(layer.size), null_mut()),
        };
        const NOTHING: [*mut c_void; PICTURE_AND_DEPTH + LAYERS] = [null_mut(); PICTURE_AND_DEPTH + LAYERS];
        let mut views = NOTHING;
        for (slot, view) in views.iter_mut().zip([&self.first, &self.depth].into_iter().chain(read)) {
            *slot = view.0;
        }
        let viewport = [left, top, width, height, 0.0, 1.0];
        let context = Some(self.recorder.0);
        // SAFETY: our recording context: a target and views alive until its list is executed (the list holds them), a
        // viewport's six floats, a triangle of no vertex buffer by our own programs. Its other states are the
        // defaults: no blend (a null one too), no depth, no scissor. The slots are emptied first: one of them may be
        // the last draw's layer.
        unsafe {
            raw::engine_context_ps_set_shader_resources(context, 0, NOTHING.len() as u32, NOTHING.as_ptr());
            raw::engine_context_om_set_blend_state(context, blend, [1.0f32; 4].as_ptr(), u32::MAX);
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

/// The left and top, width and height of all of a texture.
fn whole([width, height]: [u32; 2]) -> [f32; 4] {
    [0.0, 0.0, width as f32, height as f32]
}

/// The feet of the players alive in the world, by place, at `game_world.after_move` on the game's thread.
pub fn feet<const N: usize>(ctx: &Context<'_>) -> [Option<[f32; 3]>; N] {
    let mut out = [None; N];
    let Some(world) = GameWorld::at_after_move(ctx) else { return out };
    // SAFETY: the site's live game world, its match's core and each place's current player. Only reads.
    unsafe {
        let Some(core) = world.this.pvp_match().map(|made| made.core()) else { return out };
        for (place, slot) in srp_validate::Place::all().zip(out.iter_mut()) {
            if let Some(player) = super::freeze::player_at(core, place)
                && read(player.inserted()) != 0
                && read(player.alive()) != 0
            {
                *slot = Some(floats(player.feet()));
            }
        }
    }
    out
}
