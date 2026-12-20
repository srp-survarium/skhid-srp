//! The frame warp's layers in Direct3D and the game's memory (the logic is
//! `patches::frame_warp::layers`; docs/notes/frame-warp.md, "Layers"): a
//! finished frame kept as textures the game no longer writes, and the frame's
//! own picture composed from them.
//!
//! - [`Made`]: everything made through the device, once and again when the
//!   output or the scene changes its size: our shaders and states ([`Kit`]),
//!   the HUD layer Scaleform and the post-interface draws go into ([`Drawn`],
//!   the back buffer's size and format), and two [`Set`]s, each a kept
//!   picture, its depth, a copy of the HUD layer and a multiply layer. No
//!   texture has CPU access; we hold no reference to the back buffer.
//! - The sites: [`Sources`] at the screen image's draw (the frame's picture,
//!   rt 52's texture, and the scene's depth), [`Interface`] at render_flash_ui
//!   before its flush (slot 0 and Scaleform's stack[0]), [`post_interface`]
//!   before the post-interface pass binds its base target, [`BlendMode`] in
//!   Scaleform's applyBlendModeImpl, [`LayOver`] before renderer::render's
//!   Present.
//! - Every call is the real context's ([`Real`], patch 423), on the render
//!   thread inside one of those hooks; the game's state a draw changes is
//!   saved and set again ([`Real::save`]).

use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::{NonNull, null, null_mut, write};

use super::back_buffer::{Desc, succeeded};
use super::context::Context;
use super::device_context::{BlendState, Child, Held, PixelShader, RasterizerState, Real, RenderTargetView,
                            ShaderResourceView, Topology, VertexShader, Viewport};
use super::frame_warp::{SceneDepth, Screen};
use super::hook::Thread;
use super::render_size::Size;
use super::world::read;
use crate::raw;

/// The layers' vertex shader, a triangle over the target: `frame_layer.sh
/// build` of shaders/sm_4_0/frame_layer.vs (its `check` compiles it again and
/// compares).
pub(super) static VERTEX_CODE: &[u8] = include_bytes!("../frame_warp/frame_layer.vs.dxbc");
/// The layers' pixel shader, a layer's texel under each pixel: of
/// shaders/sm_4_0/frame_layer.ps, the same way.
static PIXEL_CODE: &[u8] = include_bytes!("../frame_warp/frame_layer.ps.dxbc");

/// D3D11_BIND_SHADER_RESOURCE and D3D11_BIND_RENDER_TARGET.
pub(super) const BIND_SHADER_RESOURCE: u32 = 0x8;
pub(super) const BIND_RENDER_TARGET: u32 = 0x20;
/// D3D11_SRV_DIMENSION_TEXTURE2D.
const VIEW_TEXTURE2D: u32 = 4;
/// D3D11_BLEND: ZERO, ONE, SRC_COLOR, SRC_ALPHA, INV_SRC_ALPHA; D3D11_BLEND_OP_ADD.
const ZERO: u32 = 1;
const ONE: u32 = 2;
const SRC_COLOR: u32 = 3;
const SRC_ALPHA: u32 = 5;
const INV_SRC_ALPHA: u32 = 6;
const ADD: u32 = 1;
/// Scaleform's BlendMode Multiply (Render::BlendMode; its D3D1x table entry
/// 3 at 0xADC940: DEST_COLOR / ZERO, alpha DEST_ALPHA / ZERO).
const SCALEFORM_MULTIPLY: u32 = 3;

/// The typed format a texture's shader view reads of its DXGI format: a
/// typeless one's UNORM (depth: R24_UNORM_X8_TYPELESS), any other as it is.
fn viewed(format: u32) -> u32 {
    match format {
        27 => 28, // R8G8B8A8
        44 => 46, // R24G8: the depth's 24 bits
        90 => 87, // B8G8R8A8
        9 => 10,  // R16G16B16A16 (float)
        23 => 24, // R10G10B10A2
        39 => 41, // R32 (float)
        other => other,
    }
}

/// The bytes a texel of a DXGI format takes, for the formats a frame's
/// pictures and depths have (four bytes: RGBA8, BGRA8, R10G10B10A2, D24S8,
/// R32); None for another.
fn texel_bytes(format: u32) -> Option<u32> {
    matches!(format, 23..=29 | 39..=46 | 87..=93).then_some(4)
}

/// The game's ID3D11Device (the render device's +17Ch): alive for the
/// process (device::destroy releases it at the exit).
#[derive(Clone, Copy)]
pub(super) struct Device(pub(super) NonNull<c_void>);

/// Which of the device's objects a creation refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Object {
    Texture,
    ShaderView,
    TargetView,
    VertexShader,
    PixelShader,
    BlendState,
    RasterizerState,
    /// The frame warp's glass (`frame_glass`): its depth writer.
    DepthStencilState,
}

/// Why nothing was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No render device (the engine made none).
    NoDevice,
    /// The device refused to make one: the object and its HRESULT.
    Call(Object, u32),
}

/// A texture of ours, one reference: released when dropped (the render
/// thread's).
pub(super) struct Owned(raw::HwResource);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the reference CreateTexture2D gave us, released once.
        unsafe { raw::engine_d3d_resource_release(Some(self.0)) };
    }
}

impl Device {
    pub(super) fn of(_: &Thread) -> Option<Device> {
        // SAFETY: the render device's global, a pointer the game sets once
        // when it makes the device; its ID3D11Device (+17Ch).
        let d3d = unsafe { raw::image::device_global().device().map(|device| device.d3d()) }?;
        NonNull::new(d3d.cast()).map(Device)
    }

    fn texture(self, desc: &Desc) -> Result<Owned, Refused> {
        let mut made = None;
        // SAFETY: CreateTexture2D of the live device with a desc of ours and
        // no initial data, the texture into `made`.
        let code = unsafe {
            raw::engine_device_create_texture2d(self.0.as_ptr(), (desc as *const Desc).cast(), null(), &mut made)
        };
        // a texture the device gave is ours to release, whatever it answered
        let made = made.map(Owned);
        made.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::Texture, code))
    }

    /// A shader view of all of `texture`'s mips as `format`.
    fn shader_view(self, texture: &Owned, format: u32) -> Result<Held<ShaderResourceView>, Refused> {
        // D3D11_SHADER_RESOURCE_VIEW_DESC: Format, ViewDimension, Texture2D
        // {MostDetailedMip 0, MipLevels -1 (all)}, the union's rest
        let desc: [u32; 6] = [format, VIEW_TEXTURE2D, 0, u32::MAX, 0, 0];
        let mut view = null_mut();
        // SAFETY: CreateShaderResourceView of the live device over a texture
        // of ours, with a desc of ours of its size; the view (one reference
        // ours) into `view`.
        let (code, view) = unsafe {
            let code = raw::engine_device_create_shader_resource_view(self.0.as_ptr(), Some(texture.0),
                                                                      desc.as_ptr().cast(), &mut view);
            (code, Held::adopt(view))
        };
        view.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::ShaderView, code))
    }

    /// A render-target view of `texture`'s first mip as its own format.
    fn target_view(self, texture: &Owned) -> Result<Held<RenderTargetView>, Refused> {
        let mut view = null_mut();
        // SAFETY: CreateRenderTargetView of the live device over a texture of
        // ours (no desc: its format, mip 0); the view into `view`.
        let (code, view) = unsafe {
            let code =
                raw::engine_device_create_render_target_view(self.0.as_ptr(), Some(texture.0), null(), &mut view);
            (code, Held::adopt(view))
        };
        view.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::TargetView, code))
    }

    fn kit(self) -> Result<Kit, Refused> {
        let (mut vertex, mut pixel) = (null_mut(), null_mut());
        // SAFETY: CreateVertexShader / CreatePixelShader of the live device
        // with bytecode of ours (fxc's, shader model 4) and its length, no
        // class linkage; each shader into its out pointer.
        let (vertex_code, pixel_code, vertex, pixel) = unsafe {
            let v = raw::engine_device_create_vertex_shader(self.0.as_ptr(), VERTEX_CODE.as_ptr().cast(),
                                                            VERTEX_CODE.len() as u32, null_mut(), &mut vertex);
            let p = raw::engine_device_create_pixel_shader(self.0.as_ptr(), PIXEL_CODE.as_ptr().cast(),
                                                           PIXEL_CODE.len() as u32, null_mut(), &mut pixel);
            (v, p, Held::<VertexShader>::adopt(vertex), Held::<PixelShader>::adopt(pixel))
        };
        let vertex = vertex.filter(|_| succeeded(vertex_code)).ok_or(Refused::Call(Object::VertexShader, vertex_code))?;
        let pixel = pixel.filter(|_| succeeded(pixel_code)).ok_or(Refused::Call(Object::PixelShader, pixel_code))?;
        // the HUD layer, premultiplied: c + (1 - a) dest, its alpha alike
        let over = self.blend(BlendTarget::of(ONE, INV_SRC_ALPHA, ONE, INV_SRC_ALPHA))?;
        // the multiply layer: dest x its colour, dest's alpha x its alpha
        let multiply = self.blend(BlendTarget::of(ZERO, SRC_COLOR, ZERO, SRC_ALPHA))?;
        // D3D11_RASTERIZER_DESC: SOLID, CULL_NONE, clockwise front, no bias,
        // depth clip on, no scissor, no multisample, no line antialiasing
        let raster: [u32; 10] = [3, 1, 0, 0, 0, 0, 1, 0, 0, 0];
        let mut state = null_mut();
        // SAFETY: CreateRasterizerState of the live device with a desc of
        // ours of its size (40 bytes); the state into `state`.
        let (code, raster) = unsafe {
            let code = raw::engine_device_create_rasterizer_state(self.0.as_ptr(), raster.as_ptr().cast(), &mut state);
            (code, Held::<RasterizerState>::adopt(state))
        };
        let raster = raster.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::RasterizerState, code))?;
        Ok(Kit { vertex, pixel, over, multiply, raster })
    }

    fn blend(self, target: BlendTarget) -> Result<Held<BlendState>, Refused> {
        let desc = BlendDesc { alpha_to_coverage: 0, independent: 0, targets: [target; 8] };
        let mut state = null_mut();
        // SAFETY: CreateBlendState of the live device with a D3D11_BLEND_DESC
        // of ours; the state into `state`.
        let (code, state) = unsafe {
            let code = raw::engine_device_create_blend_state(self.0.as_ptr(), (&raw const desc).cast(), &mut state);
            (code, Held::adopt(state))
        };
        state.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::BlendState, code))
    }

    /// GetDeviceRemovedReason: None while the device works.
    fn removed(self) -> Option<u32> {
        // SAFETY: a method of the live device, no argument.
        let code = unsafe { raw::engine_device_get_device_removed_reason(self.0.as_ptr()) };
        (code != 0).then_some(code)
    }
}

/// A D3D11_RENDER_TARGET_BLEND_DESC.
#[repr(C)]
#[derive(Clone, Copy)]
struct BlendTarget {
    enable: u32,
    source: u32,
    destination: u32,
    operation: u32,
    source_alpha: u32,
    destination_alpha: u32,
    operation_alpha: u32,
    mask: u8,
    _pad: [u8; 3],
}

impl BlendTarget {
    fn of(source: u32, destination: u32, source_alpha: u32, destination_alpha: u32) -> BlendTarget {
        BlendTarget { enable: 1, source, destination, operation: ADD, source_alpha, destination_alpha,
                      operation_alpha: ADD, mask: 0xF, _pad: [0; 3] }
    }
}

/// A D3D11_BLEND_DESC (264 bytes).
#[repr(C)]
struct BlendDesc {
    alpha_to_coverage: u32,
    independent: u32,
    targets: [BlendTarget; 8],
}

/// Our shaders and states, for the laying over.
struct Kit {
    vertex: Held<VertexShader>,
    pixel: Held<PixelShader>,
    over: Held<BlendState>,
    multiply: Held<BlendState>,
    raster: Held<RasterizerState>,
}

/// A layer drawn into: its texture, its render-target view and its shader
/// view.
pub(super) struct Drawn {
    texture: Owned,
    pub(super) target: Held<RenderTargetView>,
    pub(super) view: Held<ShaderResourceView>,
}

impl Drawn {
    /// Its texture, for a copy into it.
    pub(super) fn resource(&self) -> raw::HwResource {
        self.texture.0
    }
}

/// A layer kept: a copy's texture and its shader view.
struct Kept {
    texture: Owned,
    view: Held<ShaderResourceView>,
}

impl Device {
    pub(super) fn drawn(self, desc: &Desc) -> Result<Drawn, Refused> {
        let texture = self.texture(desc)?;
        let target = self.target_view(&texture)?;
        let view = self.shader_view(&texture, viewed(desc.format))?;
        Ok(Drawn { texture, target, view })
    }

    fn kept(self, desc: &Desc) -> Result<Kept, Refused> {
        let texture = self.texture(desc)?;
        let view = self.shader_view(&texture, viewed(desc.format))?;
        Ok(Kept { texture, view })
    }
}

/// What the layers are made of: the HUD's (the back buffer's size and
/// format) and the two sources' descs (the frame's picture and its depth,
/// at the scene's size: render scale's 125 and 150 % make them larger);
/// with the gun layer (patch 425) each set's world layer too, the picture's
/// size and format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    hud: Desc,
    picture: Desc,
    depth: Desc,
    world: Worlds,
}

/// Whether the sets have a world layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Worlds {
    None,
    /// The gun layer's (patch 425): the frame's world picture, post-processed.
    Kept,
}

impl Shape {
    pub fn hud(&self) -> Size {
        Size { width: self.hud.width, height: self.hud.height }
    }

    pub fn picture(&self) -> Size {
        Size { width: self.picture.width, height: self.picture.height }
    }

    pub fn depth(&self) -> Size {
        Size { width: self.depth.width, height: self.depth.height }
    }

    pub fn worlds(&self) -> Worlds {
        self.world
    }

    /// The same with each set's world layer (or without).
    pub fn with_worlds(self, world: Worlds) -> Shape {
        Shape { world, ..self }
    }

    /// The textures of all of it: the HUD layer, and in each of the two sets
    /// a picture, a depth, a HUD copy, a multiply layer and a world layer.
    pub fn textures(&self) -> u32 {
        match self.world {
            Worlds::None => 9,
            Worlds::Kept => 11,
        }
    }

    /// The video memory of all of it in bytes: the HUD layer, and in each of
    /// the two sets a picture, a depth, a HUD copy and a multiply layer (and a
    /// world layer, the picture's size and format); None for a format of other
    /// texel sizes.
    pub fn bytes(&self) -> Option<u64> {
        let of = |desc: &Desc| Some(u64::from(desc.width) * u64::from(desc.height) * u64::from(texel_bytes(desc.format)?));
        let hud = of(&self.hud)?;
        let world = match self.world {
            Worlds::None => 0,
            Worlds::Kept => of(&self.picture)?,
        };
        Some(hud + 2 * (of(&self.picture)? + of(&self.depth)? + 2 * hud + world))
    }
}

/// D3D11's render-target usage of create_render_target (new_rt's option
/// 1, 0x162A17): a colour target with its texture, viewed both ways.
const COLOUR_TARGET: u32 = 1;

/// A colour target of the engine's (render_target: its view +14h, its texture
/// +1Ch, whose shader view +1B4h a program takes by name), one reference
/// held, let go when dropped: a set's world layer (the gun layer's, patch
/// 425: the picture's size and format, the screen image takes it as
/// `t_srp_frame_world`), the late first person's normals and linear depth.
/// The render thread's: made, drawn into, bound and dropped there.
pub struct ColourTarget {
    target: raw::RenderTarget,
    size: Size,
    _local: PhantomData<*const ()>,
}

impl ColourTarget {
    /// A target of `size` and the typed `format` of a texture's desc.
    pub(in crate::vostok) fn make(_: &Thread, size: Size, format: u32) -> Result<ColourTarget, Refused> {
        // SAFETY: the render resources' global, a pointer the game sets once.
        let manager = unsafe { raw::image::render_resources().manager() }.ok_or(Refused::NoDevice)?;
        // SAFETY: create_render_target (0x3BF930) as new_rt calls it
        // (0x162A0E..0x162A34): no name (it makes one), no texture given, a
        // colour target, default memory, not pooled; on the render thread,
        // which makes the frame's targets.
        let target = unsafe {
            raw::engine_create_render_target(Some(manager), null(), size.width, size.height, viewed(format),
                                             COLOUR_TARGET, None, 0, 0, 0)
        }
        .ok_or(Refused::Call(Object::Texture, 0))?;
        // SAFETY: the target the game just made: its count, plain adds as
        // new_rt's (inc [eax], 0x162A3F).
        unsafe {
            let count = target.references();
            write(count, read(count).wrapping_add(1));
        }
        let made = ColourTarget { target, size, _local: PhantomData };
        // a target whose view or texture the device refused is dropped here (its reference let go)
        if made.view().is_some() && made.shader_view().is_some() {
            Ok(made)
        } else {
            Err(Refused::Call(Object::TargetView, 0))
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// Its render-target view, to draw the world picture's encode into.
    pub fn view(&self) -> Option<Child<'_, RenderTargetView>> {
        // SAFETY: a target we hold a reference of: its +14h, 0 or its view.
        let at = NonNull::new(unsafe { read(self.target.view()) } as usize as *mut c_void)?;
        // SAFETY: the target's own view, alive while we hold the target.
        Some(unsafe { Child::borrowed(at) })
    }

    /// Its texture, as the engine binds it by name.
    pub(in crate::vostok) fn texture(&self) -> Option<raw::ResTexture> {
        // SAFETY: as view: its +1Ch.
        unsafe { self.target.texture() }
    }

    /// Its texture's shader view, for a picture's draw.
    pub fn shader_view(&self) -> Option<Child<'_, ShaderResourceView>> {
        let texture = self.texture()?;
        // SAFETY: the target's texture, alive while we hold the target: its
        // +1B4h, 0 or the view.
        let at = NonNull::new(unsafe { read(texture.shader_view()) } as usize as *mut c_void)?;
        // SAFETY: the texture's own view, alive with it.
        Some(unsafe { Child::borrowed(at) })
    }

    /// Its texture as Direct3D's resource (a copy's source or destination).
    pub(in crate::vostok) fn resource(&self) -> Option<raw::HwResource> {
        // SAFETY: as texture: its +1ACh.
        unsafe { self.texture()?.hw_resource() }
    }

    /// The engine's target, for a call that takes one and lets one reference
    /// go (fill_surface 0x176940): one reference more given first.
    pub(in crate::vostok) fn lent(&self) -> raw::RenderTarget {
        // SAFETY: a target we hold a reference of: its count, plain adds as
        // get_rt's callers make them.
        unsafe {
            let count = self.target.references();
            write(count, read(count).wrapping_add(1));
        }
        self.target
    }
}

impl Drop for ColourTarget {
    fn drop(&mut self) {
        // SAFETY: our reference let go as new_rt lets a target go
        // (add [eax],-1, then resource_manager::release 0x3BFBC0 at 0), on
        // the thread that made it (not Send).
        unsafe {
            let count = self.target.references();
            let left = read(count).wrapping_sub(1);
            write(count, left);
            if left == 0 {
                raw::engine_release_render_target(raw::image::render_resources().manager(), Some(self.target));
            }
        }
    }
}

/// A texture desc for a copy of `source`: its size, mips, format and samples,
/// GPU memory only (no CPU access, nothing shared); `bind` its bindings.
fn copy_of(source: &Desc, bind: u32) -> Desc {
    Desc { usage: 0, bind, cpu_access: 0, misc: 0, ..*source }
}

/// A texture's desc (GetDesc).
pub(super) fn desc_of(texture: raw::HwResource) -> Desc {
    let mut desc = Desc::default();
    // SAFETY: ID3D11Texture2D::GetDesc of a live texture (the engine's, for
    // the hook): it writes a D3D11_TEXTURE2D_DESC, which `desc` is.
    unsafe { raw::engine_texture2d_get_desc(Some(texture), (&raw mut desc).cast()) };
    desc
}

/// Why a frame's picture is not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unkept {
    /// The screen image draws no texture.
    NoPicture,
    /// The scene has no depth texture.
    NoDepth,
    /// No render output, or its back buffer has no size.
    NoOutput,
    /// A source of several samples a texel, or an array (none is: kept out).
    Unusual,
}

/// At the screen image's draw (`screen.warp`): the frame's finished picture
/// and the scene's depth, the engine's for the hook, and the shape the
/// layers have of them.
pub struct Sources<'s> {
    picture: raw::HwResource,
    depth: raw::HwResource,
    shape: Shape,
    _screen: PhantomData<&'s Screen<'s>>,
}

impl<'s> Sources<'s> {
    pub fn at(screen: &'s Screen<'_>, depth: SceneDepth) -> Result<Sources<'s>, Unkept> {
        // SAFETY: the stage's picture and the scene's depth (Screen's), live
        // textures for the frame; their ID3D11Resource (+1ACh).
        let (picture, depth) = unsafe {
            let picture = screen.picture().and_then(|texture| texture.hw_resource()).ok_or(Unkept::NoPicture)?;
            let depth = screen.depth_texture(depth).and_then(|texture| texture.hw_resource()).ok_or(Unkept::NoDepth)?;
            (picture, depth)
        };
        let output = screen.output().ok_or(Unkept::NoOutput)?;
        // SAFETY: the frame's render output, its swap chain's desc (+90h).
        let (width, height, format) =
            unsafe { (read(output.buffer_width()), read(output.buffer_height()), read(output.buffer_format())) };
        if width == 0 || height == 0 {
            return Err(Unkept::NoOutput);
        }
        let hud = Desc { width, height, mip_levels: 1, array_size: 1, format, samples: 1, quality: 0, usage: 0,
                         bind: BIND_RENDER_TARGET | BIND_SHADER_RESOURCE, cpu_access: 0, misc: 0 };
        let (picture_desc, depth_desc) = (desc_of(picture), desc_of(depth));
        if [picture_desc, depth_desc].iter().any(|desc| desc.samples != 1 || desc.array_size != 1) {
            return Err(Unkept::Unusual);
        }
        let shape = Shape { hud, picture: copy_of(&picture_desc, picture_desc.bind),
                            depth: copy_of(&depth_desc, depth_desc.bind), world: Worlds::None };
        Ok(Sources { picture, depth, shape, _screen: PhantomData })
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// The same sources for layers with (or without) world layers.
    pub fn with_worlds(self, world: Worlds) -> Sources<'s> {
        Sources { shape: self.shape.with_worlds(world), ..self }
    }
}

/// One set of kept layers: the frame's picture and its depth, the copy of its
/// HUD layer and its multiply layer; with the gun layer its world layer.
pub struct Set {
    picture: Kept,
    depth: Kept,
    hud: Kept,
    multiply: Drawn,
    world: Option<WorldLayer>,
}

/// A set's world layer.
pub type WorldLayer = ColourTarget;

impl Set {
    /// The frame's picture before the warp (rt 52's), its shader view.
    pub fn picture(&self) -> Child<'_, ShaderResourceView> {
        self.picture.view.child()
    }

    /// The scene's depth (R24_UNORM_X8_TYPELESS: the first person below 0.12).
    pub fn depth(&self) -> Child<'_, ShaderResourceView> {
        self.depth.view.child()
    }

    /// The HUD, premultiplied: laid over with ONE / INV_SRC_ALPHA.
    pub fn hud(&self) -> Child<'_, ShaderResourceView> {
        self.hud.view.child()
    }

    /// The multiply layer (white where nothing multiplies): laid under the
    /// HUD with ZERO / SRC_COLOR (alpha ZERO / SRC_ALPHA).
    pub fn multiply(&self) -> Child<'_, ShaderResourceView> {
        self.multiply.view.child()
    }

    /// The world layer (the gun layer's), when the sets have one.
    pub fn world(&self) -> Option<&WorldLayer> {
        self.world.as_ref()
    }
}

/// Which set (the two the logic alternates).
pub type SetIndex = usize;

/// Everything the layers are, made through the device.
pub struct Made {
    device: Device,
    kit: Kit,
    shape: Shape,
    /// The HUD layer: Scaleform's stack[0] and slot 0 while the interface is drawn.
    hud: Drawn,
    sets: [Set; 2],
}

impl Made {
    pub fn make(thread: &Thread, shape: Shape) -> Result<Made, Refused> {
        let device = Device::of(thread).ok_or(Refused::NoDevice)?;
        let kit = device.kit()?;
        let hud = device.drawn(&shape.hud)?;
        let kept = copy_of(&shape.hud, BIND_SHADER_RESOURCE);
        let set = || -> Result<Set, Refused> {
            let world = match shape.world {
                Worlds::None => None,
                Worlds::Kept => Some(ColourTarget::make(thread, Size { width: shape.picture.width, height: shape.picture.height },
                                                       shape.picture.format)?),
            };
            Ok(Set { picture: device.kept(&shape.picture)?, depth: device.kept(&shape.depth)?, hud: device.kept(&kept)?,
                     multiply: device.drawn(&shape.hud)?, world })
        };
        Ok(Made { device, kit, shape, hud, sets: [set()?, set()?] })
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    pub fn set(&self, set: SetIndex) -> &Set {
        &self.sets[set]
    }

    /// The device's GetDeviceRemovedReason: None while it works.
    pub fn removed(&self) -> Option<u32> {
        self.device.removed()
    }

    /// The frame's picture and depth copied into `set`; false (nothing
    /// copied) when the sources are of another shape than ours.
    pub fn keep(&self, real: &Real<'_>, set: SetIndex, sources: &Sources<'_>) -> bool {
        if sources.shape != self.shape {
            return false;
        }
        let set = &self.sets[set];
        // SAFETY: our textures made of the sources' own descs (the shape just
        // compared: one size, format, mips and sample count), the sources
        // the engine's for the hook, none mapped.
        unsafe {
            real.copy_resource(set.picture.texture.0, sources.picture);
            real.copy_resource(set.depth.texture.0, sources.depth);
        }
        true
    }

    /// The HUD layer transparent black, as no interface has drawn on it.
    pub fn clear_hud(&self, real: &Real<'_>) {
        real.clear_render_target(self.hud.target.child(), [0.0; 4]);
    }

    /// `set`'s multiply layer white, as no multiply has drawn on it.
    pub fn whiten(&self, real: &Real<'_>, set: SetIndex) {
        real.clear_render_target(self.sets[set].multiply.target.child(), [1.0; 4]);
    }

    /// The HUD layer copied into `set`'s copy (the frame's, published after
    /// its Present: the next frame draws its own HUD meanwhile).
    pub fn keep_hud(&self, real: &Real<'_>, set: SetIndex) {
        // SAFETY: two textures of ours of one size and format (the copy's
        // desc is the HUD's with other bindings), neither mapped.
        unsafe { real.copy_resource(self.sets[set].hud.texture.0, self.hud.texture.0) };
    }

    /// At a blend mode of Scaleform's: `to` bound in place of the other (the
    /// HUD layer and `set`'s multiply layer), the depth-stencil the same,
    /// when the other is what is bound; true when it was moved.
    pub fn switch(&self, real: &Real<'_>, set: SetIndex, to: Switch) -> bool {
        let multiply = &self.sets[set].multiply;
        let (from, onto) = match to {
            Switch::ToMultiply => (&self.hud, multiply),
            Switch::ToHud => (multiply, &self.hud),
        };
        let bound = real.om_render_targets();
        let first = bound.views[0].as_ref().map(|view| view.child().address());
        if first != Some(from.target.child().address()) {
            return false;
        }
        real.om_set_render_targets(&[Some(onto.target.child())], bound.depth.as_ref().map(Held::child));
        true
    }

    /// The layers laid over the back buffer: `set`'s multiply layer first
    /// (with `multiply`), then the HUD layer. One triangle each, our shaders
    /// and states; the game's state set again after.
    pub fn lay_over(&self, real: &Real<'_>, over: &LayOver<'_>, multiply: Option<SetIndex>) -> bool {
        let Some(back) = over.back_buffer() else { return false };
        let saved = real.save();
        self.lay(real, back, multiply.map(|set| self.sets[set].multiply.view.child()), self.hud.view.child());
        drop(saved);
        true
    }

    /// `multiply` (a multiply layer, when something multiplied) then `hud`
    /// (a HUD layer, premultiplied) laid over `back`, a target of the HUD's
    /// size: the frame's own (its live HUD layer) and a picture between
    /// frames (the published set's copies). The caller saved the game's
    /// state and sets it again.
    pub fn lay(&self, real: &Real<'_>, back: Child<'_, RenderTargetView>, multiply: Option<Child<'_, ShaderResourceView>>,
               hud: Child<'_, ShaderResourceView>) {
        let size = self.shape.hud();
        let viewport = Viewport { x: 0.0, y: 0.0, width: size.width as f32, height: size.height as f32,
                                  min_depth: 0.0, max_depth: 1.0 };
        real.om_set_render_targets(&[Some(back)], None);
        real.rs_set_viewports(&[viewport]);
        real.rs_set_state(Some(self.kit.raster.child()));
        real.ia_set_input_layout(None);
        real.ia_set_topology(Topology::TRIANGLE_LIST);
        real.vs_set_shader(Some(self.kit.vertex.child()));
        real.gs_set_shader(None);
        real.ps_set_shader(Some(self.kit.pixel.child()));
        if let Some(multiply) = multiply {
            real.om_set_blend(Some(self.kit.multiply.child()), [0.0; 4], u32::MAX);
            real.ps_set_resources(&[Some(multiply)]);
            real.draw(3, 0);
        }
        real.om_set_blend(Some(self.kit.over.child()), [0.0; 4], u32::MAX);
        real.ps_set_resources(&[Some(hud)]);
        real.draw(3, 0);
    }
}

/// Which way a blend mode moves Scaleform's draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    ToMultiply,
    ToHud,
}

/// The back buffer's view of a render output, as the engine holds it (one
/// reference the output's, which only resize releases: never inside a frame's
/// draw, whose sites these are).
///
/// # Safety
/// `output` is the frame's render output, at a site of its frame.
unsafe fn back_buffer_view<'h>(output: raw::ResRenderOutput) -> Option<Child<'h, RenderTargetView>> {
    // SAFETY: the caller's output; its +D0h, 0 or the view.
    let at = NonNull::new(unsafe { read(output.back_buffer_view()) } as usize as *mut c_void)?;
    // SAFETY: the caller's: a live view of the engine's for the hook.
    Some(unsafe { Child::borrowed(at) })
}

/// Where Scaleform's stack[0] (the display's own target) is to draw.
pub enum HalTarget<'a> {
    /// The HUD layer.
    Hud(&'a Made),
    /// The back buffer, as the engine gave it.
    BackBuffer,
}

/// What [`Interface::point_hal`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointed {
    /// stack[0] drew there already.
    Kept,
    /// Moved there.
    Moved,
    /// No HAL, no stack[0] yet, or no view to give it.
    NoHal,
}

/// render_flash_ui before its flush (`flash_ui.flush`): the backend's slot 0
/// still the back buffer, Scaleform outside its display.
pub struct Interface<'h> {
    backend: raw::Backend,
    window: raw::RenderOutputWindow,
    _hook: PhantomData<&'h Context<'h>>,
}

impl<'h> Interface<'h> {
    pub fn at(ctx: &'h Context<'_>) -> Option<Interface<'h>> {
        // SAFETY: the context is this site's: EAX the backend's global, EBP
        // render_flash_ui's frame, its second argument the output window,
        // alive for the frame.
        let (backend, window) = unsafe {
            (raw::site::flash_ui_flush::backend(ctx)?, raw::site::flash_ui_flush::frame(ctx)?.window()?)
        };
        Some(Interface { backend, window, _hook: PhantomData })
    }

    /// Slot 0 the HUD layer for the flush that binds the HAL's target.
    pub fn draw_into(&self, made: &Made) {
        let view = made.hud.target.child().address();
        // SAFETY: the backend's slot 0 and its changed byte, plain words the
        // render thread alone writes, as reset_render_targets writes them
        // (0x139316..0x139325); the view is alive while `made` is, which the
        // lay-over outlives within the frame (it sets slot 0 back).
        unsafe {
            let slot = self.backend.render_target0();
            if read(slot) != view {
                write(slot, view);
                write(self.backend.render_target0_changed(), 1);
            }
        }
    }

    /// Scaleform's stack[0] (the display's own target, which PopRenderTarget
    /// binds after each filter) drawing into `target`: a reference of the new
    /// view given to the HAL's RenderTargetData and its old one released, as
    /// PrepareForReset and RestoreAfterReset swap it at a resize; the
    /// depth-stencil (+14h, the masks' stencil) is left.
    pub fn point_hal(&self, target: HalTarget<'_>) -> Pointed {
        // SAFETY: the window's flash renderer and its HAL, made with the
        // window and alive while it is, on Scaleform's render thread outside
        // its display (before flash_renderer::present): the first entry of
        // its render-target stack, its RenderTarget's data, which holds one
        // reference of its view.
        unsafe {
            let Some(hal) = self.window.flash_renderer().and_then(|renderer| renderer.hal()) else { return Pointed::NoHal };
            if read(hal.target_count()) == 0 {
                return Pointed::NoHal;
            }
            let Some(data) = hal.targets().and_then(|entry| entry.target()).and_then(|target| target.data()) else {
                return Pointed::NoHal;
            };
            let wanted = match target {
                HalTarget::Hud(made) => Some(made.hud.target.child()),
                HalTarget::BackBuffer => {
                    self.window.output().and_then(|output| back_buffer_view(output))
                }
            };
            let Some(wanted) = wanted else { return Pointed::NoHal };
            let current = read(data.view());
            if current == wanted.address() {
                return Pointed::Kept;
            }
            write(data.view(), wanted.add_reference());
            if let Some(old) = NonNull::new(current as usize as *mut c_void) {
                raw::engine_d3d_child_release(old.as_ptr());
            }
            Pointed::Moved
        }
    }
}

/// renderer::render before its post-interface pass binds the base target
/// (`render.post_ui`): the HUD layer is that base, so the editor's selections
/// and the debug lines and triangles go into it, over the interface.
pub fn post_interface(_: &Thread, made: &Made) {
    // SAFETY: the render backend's global, a pointer the game sets once; its
    // base target, a plain word the render thread alone writes
    // (set_render_output 0x11B711), read by reset_render_targets next; the
    // view alive while `made` is (the lay-over sets the base back).
    unsafe {
        if let Some(backend) = raw::image::backend_global().backend() {
            write(backend.base_render_target(), made.hud.target.child().address());
        }
    }
}

/// Scaleform's blend mode (`scaleform.blend_mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Multiply,
    /// Any other (Normal, Layer, Add and the rest).
    Other,
}

impl Mode {
    pub fn at(ctx: &Context<'_>) -> Option<Mode> {
        // SAFETY: the context is this site's: EBX the mode applyBlendModeImpl was given.
        let mode = unsafe { raw::site::scaleform_blend_mode::mode(ctx) };
        Some(if mode == SCALEFORM_MULTIPLY { Mode::Multiply } else { Mode::Other })
    }
}

/// renderer::render before its Present (`render.layers_over`): every draw of
/// the frame done.
pub struct LayOver<'h> {
    output: raw::ResRenderOutput,
    _hook: PhantomData<&'h Context<'h>>,
}

impl<'h> LayOver<'h> {
    pub fn at(ctx: &'h Context<'_>) -> Option<LayOver<'h>> {
        // SAFETY: the context is this site's: EDX the output window the frame
        // presents with, its render output (+30ACh) the one present takes.
        let output = unsafe { raw::site::render_layers_over::window(ctx).and_then(|window| window.output()) }?;
        Some(LayOver { output, _hook: PhantomData })
    }

    fn back_buffer(&self) -> Option<Child<'h, RenderTargetView>> {
        // SAFETY: the frame's render output, its back buffer view (+D0h).
        unsafe { back_buffer_view(self.output) }
    }

    /// The backend's base target and slot 0 the back buffer's again, slot 0
    /// marked changed: the backend's targets as the stock frame leaves them.
    pub fn targets_back(&self) {
        // SAFETY: the frame's render output and the render backend's global;
        // the backend's words as set_render_output and reset_render_targets
        // write them, on the render thread.
        unsafe {
            let Some(backend) = raw::image::backend_global().backend() else { return };
            let view = read(self.output.back_buffer_view());
            write(backend.base_render_target(), view);
            write(backend.render_target0(), view);
            write(backend.render_target0_changed(), 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blend_desc_is_d3d11s() {
        assert_eq!(size_of::<BlendTarget>(), 32);
        assert_eq!(size_of::<BlendDesc>(), 0x108, "createBlendStates' memset of its desc (0x2B23AE)");
        assert_eq!(size_of::<Desc>(), 44);
    }

    #[test]
    fn the_typeless_sources_are_viewed_typed() {
        assert_eq!(viewed(27), 28);
        assert_eq!(viewed(44), 46, "R24G8_TYPELESS as R24_UNORM_X8_TYPELESS, present.ps's depth view");
        assert_eq!(viewed(28), 28);
        assert_eq!(texel_bytes(44), Some(4));
        assert_eq!(texel_bytes(10), None);
    }

    #[test]
    fn the_video_memory_counts_nine_textures() {
        let hud = Desc { width: 1920, height: 1080, format: 28, ..Desc::default() };
        let shape = Shape { hud, picture: hud, depth: Desc { format: 44, ..hud }, world: Worlds::None };
        assert_eq!(shape.bytes(), Some(9 * 1920 * 1080 * 4));
        assert_eq!(shape.textures(), 9);
        let scaled = Shape { picture: Desc { width: 2400, height: 1350, ..hud }, depth: Desc { width: 2400, height: 1350, format: 44, ..hud }, ..shape };
        assert_eq!(scaled.bytes(), Some(5 * 1920 * 1080 * 4 + 4 * 2400 * 1350 * 4));
        // the gun layer's world layer in each set: the picture's size and format
        let worlds = scaled.with_worlds(Worlds::Kept);
        assert_eq!((worlds.bytes(), worlds.textures()), (Some(5 * 1920 * 1080 * 4 + 6 * 2400 * 1350 * 4), 11));
    }
}
