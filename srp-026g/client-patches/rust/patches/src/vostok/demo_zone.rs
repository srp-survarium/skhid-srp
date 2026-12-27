//! The render device's side of the anomaly demos (patch 900, demo_zone.rs; docs/notes/anomaly-demos.md): what a
//! frame is seen with, the small buffer that tells every pixel program about the zone ([`Card`]), and a demo's
//! draws over the finished picture ([`Painting`]). The render thread's.

use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::{null, null_mut};

use super::back_buffer::{Desc, TEXTURE2D_IID};
use super::hdr::draw::{Recorder, Texture};
use super::hdr::{Com, Graphics, ok};
use super::world::{floats, read};
use super::{Context, Thread};
use crate::raw;

/// The slot of the zone's buffer in every pixel program (`t127`, shaders/sm_4_0/demo/zone.h). The engine binds none
/// so high, and a slot with nothing bound reads 0: a zone of no strength.
const ZONE_SLOT: u32 = 127;
/// `$user$position`: the view depth, in metres.
const POSITION: usize = 9;
/// The slots a demo's own layers start at, after the picture and its depth.
const PICTURE_AND_DEPTH: usize = 2;
/// The most layers one draw reads.
const LAYERS: usize = 6;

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
    /// The copy of the picture that programs read while they draw onto it.
    picture: Option<Layer>,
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
        Some(Card { buffer, view, vertex, picture: None })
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
}

/// Where a draw goes.
pub enum Onto<'a> {
    /// The finished picture.
    Picture,
    Layer(&'a Layer),
}

/// A demo's draws at `render.flash_ui`: the finished picture is on the back buffer, the screen displays are not. They
/// are recorded beside the game's own state of the context, which is as it was once they are shown.
pub struct Painting<'t> {
    recorder: Recorder,
    /// The back buffer's view, held for this frame alone: a resize wants every reference of it gone.
    target: Com,
    card: &'t Card,
    picture: &'t Layer,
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
        let mut desc = Desc::default();
        // SAFETY: the texture held above and room for its descriptor.
        unsafe { raw::engine_texture2d_get_desc(Some(back.0), (&raw mut desc).cast()) };
        let size = [desc.width, desc.height];
        if !card.picture.as_ref().is_some_and(|picture| picture.size == size && picture.format == desc.format) {
            card.picture = None;
            card.picture = Some(Layer::make(ctx.thread(), size, desc.format)?);
        }
        let card: &'t Card = card;
        let picture = card.picture.as_ref()?;
        let mut target = null_mut();
        // SAFETY: the default view of a back buffer, which every swap chain's is made for.
        let target = unsafe { owned(raw::engine_hdr_make_rtv(device.ptr(), Some(back.0), null(), &mut target), target) }?;
        let mut recorder = None;
        // SAFETY: a context of our own on the live device, its reference ours.
        let made = unsafe { raw::engine_hdr_deferred(device.ptr(), 0, &mut recorder) };
        let recorder = Recorder(recorder.filter(|_| ok(made))?);
        // SAFETY: two textures of one size and format, neither bound on this new context.
        unsafe { raw::engine_context_copy_resource(Some(recorder.0), Some(picture.texture.0), Some(back.0)) };
        Some(Painting { recorder, target, card, picture, depth, _thread: PhantomData })
    }

    /// The finished picture's size.
    pub fn size(&self) -> [u32; 2] {
        self.picture.size
    }

    /// The draws read `rows`, all of them: they are done only once shown.
    pub fn tell(&self, ctx: &Context<'_>, rows: &Rows) {
        self.card.tell(ctx, rows);
    }

    /// An empty layer of the picture's size and format.
    pub fn layer(&self, thread: &Thread) -> Option<Layer> {
        Layer::make(thread, self.picture.size, self.picture.format)
    }

    /// One draw of `program` over the whole of `onto`: it reads the finished picture at `t0`, the view depth at `t1`,
    /// `layers` from `t2` on and the zone, and must read no layer it draws onto.
    pub fn draw(&self, program: &Program, onto: Onto<'_>, layers: &[&Layer]) {
        assert!(layers.len() <= LAYERS, "a demo's draw reads at most {LAYERS} layers");
        let (target, [width, height]) = match onto {
            Onto::Picture => (&self.target, self.picture.size),
            Onto::Layer(layer) => (&layer.target, layer.size),
        };
        let mut views = [null_mut(); PICTURE_AND_DEPTH + LAYERS];
        (views[0], views[1]) = (self.picture.view.ptr(), self.depth);
        for (slot, layer) in views[PICTURE_AND_DEPTH..].iter_mut().zip(layers) {
            *slot = layer.view.ptr();
        }
        let viewport = [0.0, 0.0, width as f32, height as f32, 0.0, 1.0];
        let context = Some(self.recorder.0);
        // SAFETY: our recording context: a target and views alive until its list is executed (the list holds them), a
        // viewport's six floats, a triangle of no vertex buffer by our own programs. Its other states are the
        // defaults: no blend, no depth, no scissor.
        unsafe {
            raw::engine_hdr_target(context, 1, &target.ptr(), null_mut());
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
