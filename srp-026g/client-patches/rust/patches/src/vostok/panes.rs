//! The glass tile in stage_forward and stage_lights. Only the repeated
//! DrawIndexed changes output state. The original DrawIndexed, including
//! every foreground, sky and appended material, still runs as before.

use core::ffi::c_void;
use core::ptr::{NonNull, null, null_mut};

use super::back_buffer::Desc;
use super::{Context, Thread};
use crate::raw;

// Both tiles use pane_base, pane_probe and pane_light. A cutout or a
// similarly named port can still be an ordinary G-buffer material.
fn glass_tile(name: &[u8]) -> bool {
    matches!(name, b"tiled/window/glass_tile" | b"ported/v011e/tiled/window/glass_tile")
}

const FIRST: u32 = 126; // Last two SM4 texture slots. Materials use the low slots.

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Pair {
    Outer,
    Inner,
}

/// Comparable only. Both stages must be drawing the same view.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scene(u32, u32);

impl Scene {
    /// SAFETY: the current render stage holds the context for this call.
    unsafe fn of(context: raw::RendererContext) -> Option<Self> {
        // SAFETY: the renderer sets this view before entering either stage.
        let view = unsafe { context.scene_view() }?;
        Some(Self(context.address(), view.address()))
    }
}

pub(crate) fn world_lighting(ctx: &Context<'_>) -> Option<Scene> {
    // SAFETY: the two live arguments at the entry of render_forward_lighting.
    let frame = unsafe { raw::site::panes_lights::frame(ctx) }?;
    // SAFETY: the same pass selector compared at 0x192DDC.
    if unsafe { frame.foreground().read() } != 0 { return None }
    // SAFETY: the current lighting stage owns the context throughout this call.
    unsafe { Scene::of(frame.stage()?.context()?) }
}

/// Only usable before render_forward_models returns. Its caller owns the
/// list and all the surfaces throughout the two extra traversals.
pub(crate) struct World<'a> {
    _thread: &'a Thread,
    stage: raw::StageForward,
    scene: Scene,
    list: raw::SurfaceList,
}

impl<'a> World<'a> {
    pub(crate) fn at(ctx: &'a Context<'_>) -> Option<Self> {
        // SAFETY: EBP still points at the callee's saved caller EBP.
        let frame = unsafe { raw::site::panes_world::frame(ctx) }?;
        // SAFETY: the callee saves EBP before aligning ESP. Only this
        // caller passes its own [EBP-2318h] as the world list at this site.
        if unsafe { frame.return_address().read() } != raw::image::FORWARD_WORLD_RETURN { return None }
        // SAFETY: the caller at 0x1ABD88 retains the stage, view and list.
        let (stage, list) = unsafe { (frame.stage()?, frame.caller()?.world()) };
        // SAFETY: this is the live stage_forward's renderer context.
        let scene = unsafe { Scene::of(stage.context()?) }?;
        Some(Self { _thread: ctx.thread(), stage, scene, list })
    }

    pub(crate) fn scene(&self) -> Scene {
        self.scene
    }

    fn tiles(&self) -> impl Iterator<Item = (raw::RenderSurfaceInstance, raw::ResEffect)> + '_ {
        // SAFETY: the vector is still the caller's, immutable on this thread.
        let (begin, end) = unsafe { (self.list.begin(), self.list.end()) };
        let count = begin.zip(end).and_then(|(first, last)| last.address().checked_sub(first.address()))
            .filter(|bytes| *bytes <= 0x2000 && bytes.is_multiple_of(4)).unwrap_or(0) / 4;
        (0..count as usize).filter_map(move |index| {
            // SAFETY: this is one entry between begin and end. The caller
            // holds its model, surface and material for this traversal.
            let (instance, surface, material) = unsafe {
                let instance = begin?.at(index).instance()?;
                if instance.model()?.foreground().read() != 0 || instance.foreground().read() != 0 { return None }
                let surface = instance.surface()?;
                (instance, surface, surface.material()?)
            };
            // SAFETY: the material's inline 260-byte name (0x16AFC1).
            let name = unsafe { super::ui::c_string(material.material_name(), 260) }?;
            if !glass_tile(name.to_bytes()) { return None }
            // SAFETY: the same native material and type lookup as the
            // inlined 0x1AB441..0x1AB46E, with slot 15 at +64h.
            let record = unsafe { raw::engine_surface_material_effects(Some(surface)) }?;
            // SAFETY: this live record includes the mode byte and effects
            // array. Reject the early pass exactly as at 0x1AB485.
            let effect = unsafe {
                if record.before_opaque().read() != 0 { return None }
                record.effects().at(15).effect()?
            };
            Some((instance, effect))
        })
    }

    pub(crate) fn has_tiles(&self) -> bool {
        self.tiles().next().is_some()
    }

    pub(crate) fn draw_tiles(&self) {
        for (instance, effect) in self.tiles() {
            // SAFETY: render_forward_models selects technique 0 of this
            // live effect immediately before its native pass (0x1AB4A2).
            unsafe { effect.technique().write(0) };
            // SAFETY: these are the original arguments at 0x1AB4A8.
            unsafe { raw::engine_apply_effect_pass(Some(effect)) };
            // SAFETY: the same surface and stage passed at 0x1AB4B3.
            // This draws one surface, it never re-enters the list walk.
            unsafe { raw::engine_render_forward_model(Some(instance), Some(self.stage)) };
        }
    }
}

/// A single reference returned by a D3D11 creation method or state getter.
struct Com(NonNull<c_void>);

impl Com {
    /// SAFETY: the creation method returns exactly one reference on success.
    unsafe fn take(hr: u32, ptr: *mut c_void) -> Option<Self> {
        NonNull::new(ptr).filter(|_| (hr as i32) >= 0).map(Self)
    }

    fn ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: IUnknown::Release for our reference.
        unsafe { raw::engine_dxgi_release(self.ptr()) };
    }
}

struct Resource(raw::HwResource);

impl Drop for Resource {
    fn drop(&mut self) {
        // SAFETY: the reference obtained by GetResource or CreateTexture2D.
        unsafe { raw::engine_d3d_resource_release(Some(self.0)) };
    }
}

/// Keep the immediate context alive through the state restoration, including
/// when the owning stage exits early.
struct Immediate(raw::ImmediateContext);

impl Immediate {
    fn get(device: &Com) -> Option<Self> {
        let mut context = None;
        // SAFETY: this is the creating device and space for one context.
        unsafe { raw::engine_pane_context(device.ptr(), &mut context) };
        context.map(Self)
    }
}

impl Drop for Immediate {
    fn drop(&mut self) {
        // SAFETY: the reference acquired by GetImmediateContext.
        unsafe { raw::engine_pane_release(Some(self.0)) };
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Size {
    width: u32,
    height: u32,
}

struct Destination {
    colour: Com,
    depth: Option<Com>,
}

impl Destination {
    fn get(context: raw::ImmediateContext) -> Option<Self> {
        let (mut colour, mut depth) = (null_mut(), null_mut());
        // SAFETY: the stage selects one target and clears slots 1..3 at
        // 0x1AB38C..0x1AB3D4. Both output slots take owned references.
        unsafe { raw::engine_context_get_targets(Some(context), 1, &mut colour, &mut depth) };
        let depth = NonNull::new(depth).map(Com);
        Some(Self { colour: Com(NonNull::new(colour)?), depth })
    }

    fn depth(&self) -> *mut c_void {
        self.depth.as_ref().map_or(null_mut(), Com::ptr)
    }

    fn device_size(&self) -> Option<(Com, Size)> {
        let mut resource = None;
        // SAFETY: the retained RTV returns one reference to its resource.
        unsafe { raw::engine_view_get_resource(self.colour.ptr(), &mut resource) };
        let texture = Resource(resource?);
        let mut desc = Desc::default();
        // SAFETY: this is stage_forward's current scene colour texture
        // (renderer targets +22F8h), a 2D resource, held throughout.
        unsafe { raw::engine_texture2d_get_desc(Some(texture.0), (&raw mut desc).cast()) };
        if desc.samples != 1 || desc.array_size != 1 || desc.width == 0 || desc.height == 0 { return None }
        let mut device = null_mut();
        // SAFETY: the live texture's device, one reference added.
        unsafe { raw::engine_device_child_get_device(Some(texture.0), &mut device) };
        Some((Com(NonNull::new(device)?), Size { width: desc.width, height: desc.height }))
    }
}

struct Texture {
    read: Com,
    write: Com,
}

impl Texture {
    fn make(device: &Com, size: Size) -> Option<Self> {
        // RG32F, one mip and slice. Both shader resource and render target.
        let desc = Desc {
            width: size.width, height: size.height, format: 16, bind: 0x28,
            samples: 1, mip_levels: 1, array_size: 1, ..Desc::default()
        };
        let mut texture = None;
        // SAFETY: valid D3D11_TEXTURE2D_DESC, no initial data, one output.
        let hr = unsafe {
            raw::engine_device_create_texture2d(device.ptr(), (&raw const desc).cast(), null(), &mut texture)
        };
        if (hr as i32) < 0 { return None }
        let texture = Resource(texture?);
        let mut view = null_mut();
        // SAFETY: a shader-readable texture of this device with its default view.
        let hr = unsafe { raw::engine_pane_srv(device.ptr(), Some(texture.0), null(), &mut view) };
        // SAFETY: the preceding CreateShaderResourceView returned this pair.
        let read = unsafe { Com::take(hr, view) }?;
        let mut view = null_mut();
        // SAFETY: this texture has D3D11_BIND_RENDER_TARGET too.
        let hr = unsafe { raw::engine_pane_rtv(device.ptr(), Some(texture.0), null(), &mut view) };
        // SAFETY: the preceding CreateRenderTargetView returned this pair.
        let write = unsafe { Com::take(hr, view) }?;
        Some(Self { read, write })
    }
}

/// D3D11_BLEND_DESC: shared settings, MIN of both components. The stage
/// keeps its original depth test, no depth write and its original culling.
fn minimum(device: &Com) -> Option<Com> {
    let mut desc = [0u32; 66];
    // Enable, ONE, ONE, MIN, ONE, ONE, MIN, write R and G.
    desc[2..10].copy_from_slice(&[1, 2, 2, 4, 2, 2, 4, 3]);
    let mut blend = null_mut();
    // SAFETY: a full descriptor (two BOOLs and eight 32-byte records).
    let hr = unsafe { raw::engine_pane_blend(device.ptr(), desc.as_ptr().cast(), &mut blend) };
    // SAFETY: the preceding CreateBlendState returned this pair.
    unsafe { Com::take(hr, blend) }
}

pub(crate) struct Targets {
    device: Com,
    size: Size,
    outer: Texture,
    inner: Texture,
    minimum: Com,
}

impl Targets {
    pub(crate) fn prepare(old: Option<Self>) -> Option<Self> {
        // SAFETY: called at the return from the world pass, with its device live.
        let context = unsafe { raw::image::device_global().device()?.context()? };
        let (device, size) = Destination::get(context)?.device_size()?;
        let targets = match old {
            Some(targets) if targets.size == size && targets.device.0 == device.0 => targets,
            previous => {
                drop(previous);
                Self {
                    outer: Texture::make(&device, size)?,
                    inner: Texture::make(&device, size)?,
                    minimum: minimum(&device)?,
                    size, device,
                }
            }
        };
        for texture in [&targets.outer, &targets.inner] {
            // SAFETY: a full clear of our unbound RTV on its own device.
            unsafe { raw::engine_context_clear_target(Some(context), texture.write.ptr(), [65504.0; 4].as_ptr()) };
        }
        Some(targets)
    }

    pub(crate) fn bind(&self) -> Option<Binding> {
        let context = Immediate::get(&self.device)?;
        Some(Binding::set(context, &self.outer, Some(&self.inner)))
    }

    pub(crate) fn draw(&self, ctx: &Context<'_>, pair: Pair) {
        use raw::site::panes_draw as site;
        // SAFETY: EAX and the index parameters at 0x1AB2FF immediately
        // before the call through [ECX+30h]. EDX is the byte offset.
        let (Some(context), count, first, base) = (unsafe {
            (site::device(ctx), site::count(ctx), site::offset(ctx) >> 1, site::base(ctx))
        }) else { return };
        let Some(saved) = Destination::get(context) else { return };
        let Some(held) = Immediate::get(&self.device).filter(|held| held.0 == context) else { return };
        let (read, target) = match pair {
            Pair::Outer => (&self.inner, &self.outer.write),
            Pair::Inner => (&self.outer, &self.inner.write),
        };
        let (mut state, mut factor, mut mask) = (null_mut(), [0.0; 4], 0);
        // SAFETY: one blend object, four factors and a sample mask.
        unsafe { raw::engine_context_get_blend(Some(context), &mut state, factor.as_mut_ptr(), &mut mask) };
        let blend = NonNull::new(state).map(Com);
        let binding = Binding::set(held, read, None);
        // SAFETY: our single target matches the scene texture and its DSV.
        unsafe { raw::engine_context_set_targets(Some(context), 1, &target.ptr(), saved.depth()) };
        // SAFETY: retained blend state on this context. Keep the sample mask.
        unsafe { raw::engine_context_set_blend(Some(context), self.minimum.ptr(), null(), mask) };
        // SAFETY: the same arguments and IA bindings as the intercepted call.
        unsafe { raw::engine_context_draw_indexed(Some(context), count, first, base) };
        // SAFETY: restore the state retained above, including the default null state.
        unsafe {
            raw::engine_context_set_blend(Some(context), blend.as_ref().map_or(null_mut(), Com::ptr),
                                          factor.as_ptr(), mask)
        };
        // SAFETY: the original scene views are still held by saved.
        unsafe { raw::engine_context_set_targets(Some(context), 1, &saved.colour.ptr(), saved.depth()) };
        drop(binding);
    }
}

/// A scoped replacement for just t126 and t127. D3D11 retains the
/// supplied views and returns owned references to the original pair.
pub(crate) struct Binding {
    context: Immediate,
    saved: [Option<Com>; 2],
}

impl Binding {
    fn set(context: Immediate, first: &Texture, second: Option<&Texture>) -> Self {
        let views = [first.read.ptr(), second.map_or(null_mut(), |t| t.read.ptr())];
        let mut old = [null_mut(); 2];
        // SAFETY: two out slots, the final two PS shader resources.
        unsafe { raw::engine_context_ps_get_shader_resources(Some(context.0), FIRST, 2, old.as_mut_ptr()) };
        // SAFETY: both entries point to retained SRVs on this device or are null.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(context.0), FIRST, 2, views.as_ptr()) };
        Self { context, saved: old.map(|ptr| NonNull::new(ptr).map(Com)) }
    }
}

impl Drop for Binding {
    fn drop(&mut self) {
        let old = self.saved.each_ref().map(|view| view.as_ref().map_or(null_mut(), Com::ptr));
        // SAFETY: the context and both original references are still held.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.context.0), FIRST, 2, old.as_ptr()) };
    }
}
