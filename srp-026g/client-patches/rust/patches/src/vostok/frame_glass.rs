//! The frame warp's glass in Direct3D and the game's memory (the logic is
//! `patches::frame_warp::glass`; docs/notes/frame-warp.md, "Aimed optics"):
//! the cover the first person's forward surfaces are drawn into once more
//! (patch 386's glass pass), and our pass that writes the first person's
//! depth where the cover says they hide or outshine the world.
//!
//! - [`Made`]: the cover (an R11G11B10_FLOAT target of the scene's
//!   depth-stencil's size, cleared to [`GREY`]) and the depth pass's
//!   shaders and states, made through the device; made again for another
//!   size.
//! - [`SceneStencil`]: the backend's base depth-stencil view (+29D4h) at the
//!   post-process's marks sites: the scene's (render scale's own at 125 and
//!   150 %, the output's at 100 %), the one the forward surfaces are tested
//!   against and the one present.ps reads.
//! - [`draw_into`] and [`put_back`]: the backend's slot 0 the cover while the
//!   glass pass draws (its flush binds it with the scene's depth-stencil), and
//!   the engine's view again after.

use core::ffi::c_void;
use core::ptr::{NonNull, null_mut, write};

use super::back_buffer::{Desc, succeeded};
use super::device_context::{Child, DepthStencilView, Held, HeldDepthStencilState, PixelShader, RasterizerState, Real,
                            Topology, VertexShader, Viewport};
use super::frame_layers::{BIND_RENDER_TARGET, BIND_SHADER_RESOURCE, Device, Drawn, Object, Refused, VERTEX_CODE,
                          desc_of};
use super::hook::Thread;
use super::render_size::Size;
use super::world::read;
use crate::raw;

/// The depth pass's pixel shader: `frame_layer.sh build` of
/// shaders/sm_4_0/frame_glass.ps (its `check` compiles it again and compares).
static PIXEL_CODE: &[u8] = include_bytes!("../frame_warp/frame_glass.ps.dxbc");

/// DXGI_FORMAT_R11G11B10_FLOAT: light above 1 kept (a UNORM target clamps a
/// colour to 1 before the blend, so the collimator dot, 16 at 0.3, would move
/// the grey by 0.3 alone), four bytes a texel, a render target that blends on
/// every Direct3D 11 device.
const COVER_FORMAT: u32 = 26;

/// The cover cleared: frame_glass.ps's GREY. An alpha blend of black over it
/// moves it by its alpha, an emitter by its light, both away from the grey.
pub const GREY: [f32; 4] = [0.5; 4];

/// D3D11_DEPTH_STENCIL_DESC: depth on, every write (ALL), ALWAYS; stencil off
/// (masks FFh, both faces KEEP, KEEP, KEEP, ALWAYS). 52 bytes.
const DEPTH_WRITER: [u32; 13] = [1, 1, 8, 0, 0xFFFF, 1, 1, 1, 8, 1, 1, 1, 8];

/// The depth pass's shaders and states, and the cover, at one size.
pub struct Made {
    vertex: Held<VertexShader>,
    pixel: Held<PixelShader>,
    raster: Held<RasterizerState>,
    depth: HeldDepthStencilState,
    cover: Drawn,
    size: Size,
}

impl Device {
    pub(super) fn vertex_shader(self, code: &[u8]) -> Result<Held<VertexShader>, Refused> {
        let mut shader = null_mut();
        // SAFETY: CreateVertexShader of the live device with bytecode of ours
        // (fxc's, shader model 4) and its length, no class linkage.
        let (code, shader) = unsafe {
            let made = raw::engine_device_create_vertex_shader(self.0.as_ptr(), code.as_ptr().cast(), code.len() as u32,
                                                               null_mut(), &mut shader);
            (made, Held::adopt(shader))
        };
        shader.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::VertexShader, code))
    }

    fn pixel_shader(self, code: &[u8]) -> Result<Held<PixelShader>, Refused> {
        let mut shader = null_mut();
        // SAFETY: CreatePixelShader, as vertex_shader.
        let (code, shader) = unsafe {
            let made = raw::engine_device_create_pixel_shader(self.0.as_ptr(), code.as_ptr().cast(), code.len() as u32,
                                                              null_mut(), &mut shader);
            (made, Held::adopt(shader))
        };
        shader.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::PixelShader, code))
    }

    /// Solid, no culling, no scissor, depth clip on (the layers' own).
    pub(super) fn solid(self) -> Result<Held<RasterizerState>, Refused> {
        let desc: [u32; 10] = [3, 1, 0, 0, 0, 0, 1, 0, 0, 0];
        let mut state = null_mut();
        // SAFETY: CreateRasterizerState of the live device with a desc of
        // ours of its size (40 bytes).
        let (code, state) = unsafe {
            let made = raw::engine_device_create_rasterizer_state(self.0.as_ptr(), desc.as_ptr().cast(), &mut state);
            (made, Held::adopt(state))
        };
        state.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::RasterizerState, code))
    }

    fn depth_writer(self) -> Result<HeldDepthStencilState, Refused> {
        let mut state = None;
        // SAFETY: CreateDepthStencilState of the live device with a desc of
        // ours of its size (52 bytes).
        let code = unsafe {
            raw::engine_device_create_depth_stencil_state(self.0.as_ptr(), DEPTH_WRITER.as_ptr().cast(), &mut state)
        };
        // SAFETY: a state the device made is ours to release, whatever it answered.
        let state = state.map(|state| unsafe { HeldDepthStencilState::adopt(state) });
        state.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::DepthStencilState, code))
    }
}

impl Made {
    pub fn make(thread: &Thread, size: Size) -> Result<Made, Refused> {
        let device = Device::of(thread).ok_or(Refused::NoDevice)?;
        let cover = Desc { width: size.width, height: size.height, mip_levels: 1, array_size: 1, format: COVER_FORMAT,
                           samples: 1, quality: 0, usage: 0, bind: BIND_RENDER_TARGET | BIND_SHADER_RESOURCE,
                           cpu_access: 0, misc: 0 };
        Ok(Made {
            vertex: device.vertex_shader(VERTEX_CODE)?,
            pixel: device.pixel_shader(PIXEL_CODE)?,
            raster: device.solid()?,
            depth: device.depth_writer()?,
            cover: device.drawn(&cover)?,
            size,
        })
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// The cover grey, as nothing drew on it.
    pub fn clear(&self, real: &Real<'_>) {
        real.clear_render_target(self.cover.target.child(), GREY);
    }

    /// The first person's depth (0) written into `stencil` wherever the cover
    /// moved from its grey by half or more: one triangle, our shaders and
    /// states, no render target; the game's state set again after. False
    /// (nothing drawn) when the stencil is of another size than the cover.
    pub fn keep(&self, real: &Real<'_>, stencil: &SceneStencil<'_>) -> bool {
        if stencil.size != self.size {
            return false;
        }
        let viewport = Viewport { x: 0.0, y: 0.0, width: self.size.width as f32, height: self.size.height as f32,
                                  min_depth: 0.0, max_depth: 1.0 };
        let saved = real.save();
        // the cover is the bound target since the glass pass's flush: off it before it is read
        real.om_set_render_targets(&[], Some(stencil.view));
        real.rs_set_viewports(&[viewport]);
        real.rs_set_state(Some(self.raster.child()));
        real.ia_set_input_layout(None);
        real.ia_set_topology(Topology::TRIANGLE_LIST);
        real.vs_set_shader(Some(self.vertex.child()));
        real.gs_set_shader(None);
        real.ps_set_shader(Some(self.pixel.child()));
        real.om_set_blend(None, [0.0; 4], u32::MAX);
        real.om_set_depth_stencil(Some(&self.depth), 0);
        real.ps_set_resources(&[Some(self.cover.view.child())]);
        real.draw(3, 0);
        drop(saved);
        true
    }
}

/// The scene's depth-stencil view at the post-process's marks sites, with its
/// size.
pub struct SceneStencil<'h> {
    view: Child<'h, DepthStencilView>,
    size: Size,
}

impl<'h> SceneStencil<'h> {
    /// The backend's base depth-stencil (+29D4h): render scale's own between
    /// `render.output_set` and `render.present_stage` (render_size::enter),
    /// else the render output's, which set_render_output put there. None
    /// without a backend or a view.
    pub fn at(_: &'h Thread) -> Option<SceneStencil<'h>> {
        // SAFETY: the render backend's global, a pointer the game sets once;
        // its base depth-stencil, a plain word the render thread alone writes.
        let at = unsafe { read(raw::image::backend_global().backend()?.base_depth_stencil()) };
        let at = NonNull::new(at as usize as *mut c_void)?;
        let mut resource = None;
        // SAFETY: ID3D11View::GetResource of the frame's live view (the
        // output's, or render scale's held by its state for the frame): it
        // writes the texture with one reference ours.
        unsafe { raw::engine_view_get_resource(at.as_ptr(), &mut resource) };
        let resource = resource?;
        let desc = desc_of(resource);
        // SAFETY: the reference GetResource gave, released once.
        unsafe { raw::engine_d3d_resource_release(Some(resource)) };
        // SAFETY: the view is the frame's for the hook ('h): only a resize
        // releases the output's, never inside a frame's draw.
        let view = unsafe { Child::borrowed(at) };
        Some(SceneStencil { view, size: Size { width: desc.width, height: desc.height } })
    }

    pub fn size(&self) -> Size {
        self.size
    }
}

/// The engine's slot-0 view the cover took the place of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Replaced(u32);

/// The backend's slot 0 the cover for the next draw's flush (which binds it
/// with the backend's depth-stencil, the scene's: execute_foreground set it,
/// 0x1AB805); the view it replaced, when it was another.
pub fn draw_into(_: &Thread, made: &Made) -> Option<Replaced> {
    let cover = made.cover.target.child().address();
    // SAFETY: the render backend's global; its slot 0 and changed byte, plain
    // words the render thread alone writes, as execute_foreground writes them
    // (0x1AB793..0x1AB7A1); the cover is alive while `made` is, which the
    // glass pass outlives (put_back sets the engine's view again).
    unsafe {
        let backend = raw::image::backend_global().backend()?;
        let slot = backend.render_target0();
        let was = read(slot);
        if was == cover {
            return None;
        }
        write(slot, cover);
        write(backend.render_target0_changed(), 1);
        Some(Replaced(was))
    }
}

/// The backend's slot 0 the engine's view again, marked changed.
pub fn put_back(_: &Thread, replaced: Replaced) {
    // SAFETY: as draw_into; the view is the engine's (its frame target), alive for the frame.
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        write(backend.render_target0(), replaced.0);
        write(backend.render_target0_changed(), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_depth_writer_is_a_d3d11_depth_stencil_desc() {
        assert_eq!(size_of_val(&DEPTH_WRITER), 52);
        // stencil masks: two bytes (FFh, FFh) and two of padding in one word
        assert_eq!(DEPTH_WRITER[4].to_le_bytes(), [0xFF, 0xFF, 0, 0]);
    }
}
