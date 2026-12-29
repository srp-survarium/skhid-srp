//! Patch 634: the picture's pass of a mission's short scenes (docs/notes/client_patch.md): the shot's lamp on what
//! the frame shows, and what is out of focus made soft. Its shaders are client-patches/film/film.hlsl; what they are
//! given is `scene_camera::Pass`.
//!
//! All of it is recorded on a deferred context of its own and run on the immediate context with the state restored,
//! so the game's renderer finds everything as it left it. It reads copies of the composed frame and three targets of
//! the G-buffer and writes the composed frame, before the post-process takes it: bloom, the eye's adaptation and the
//! grading see the lamp and the softness as they see the rest.

use core::ffi::c_void;
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicU32, Ordering};

use scene_camera::{Framed, Pass};

use super::context::Context;
use super::log::{self, Piece::*};
use super::sync::Lock;
use crate::raw;

mod shaders {
    include!("film_shaders.rs");
}

/// D3D11_BIND_CONSTANT_BUFFER and D3D11_BIND_SHADER_RESOURCE.
const CONSTANTS: u32 = 4;
const SAMPLED: u32 = 8;
/// D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST.
const TRIANGLES: u32 = 4;

/// D3D11_TEXTURE2D_DESC.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct TextureDesc {
    width: u32,
    height: u32,
    mip_levels: u32,
    array_size: u32,
    format: u32,
    samples: u32,
    quality: u32,
    usage: u32,
    bind: u32,
    cpu_access: u32,
    misc: u32,
}

/// A COM object that this pass made, released when it is let go.
struct Own(*mut c_void);

impl Drop for Own {
    fn drop(&mut self) {
        // SAFETY: IUnknown::Release of an object this pass got one reference to, given up once.
        unsafe { raw::engine_film_release(self.0) };
    }
}

/// A texture of our own, the composed frame's copy.
struct Kept {
    desc: TextureDesc,
    texture: raw::HwResource,
}

impl Drop for Kept {
    fn drop(&mut self) {
        // SAFETY: the one reference of CreateTexture2D, given up once.
        unsafe { raw::engine_d3d_resource_release(Some(self.texture)) };
    }
}

/// What stays from frame to frame, all of one device.
struct Tools {
    device: u32,
    context: Own,
    vertex: Own,
    lamp: Own,
    soften: Own,
    sampler: Own,
    copy: Option<Kept>,
}

enum Held {
    Nothing,
    /// The device would not make them: said once, not asked again.
    Refused(u32),
    Ready(Tools),
}

// SAFETY: the objects are used and released on the render thread alone; the lock only keeps the static sound.
unsafe impl Send for Held {}

static HELD: Lock<Held> = Lock::new(Held::Nothing);

/// The shot whose frame was drawn last, as its row and one (0: none).
static DRAWN: AtomicU32 = AtomicU32::new(0);

fn made(result: u32, object: *mut c_void) -> Option<Own> {
    let own = (!object.is_null()).then(|| Own(object));
    own.filter(|_| result >> 31 == 0)
}

/// # Safety
/// `device` is the live ID3D11Device.
unsafe fn tools(device: *mut c_void) -> Option<Tools> {
    let mut at = [null_mut::<c_void>(); 5];
    // D3D11_SAMPLER_DESC: linear, clamped, no comparison, all mips.
    let mut sampler = [0u32; 13];
    (sampler[0], sampler[1], sampler[2], sampler[3]) = (0x15, 3, 3, 3);
    (sampler[5], sampler[6], sampler[12]) = (1, 1, f32::MAX.to_bits());
    // SAFETY: the device's creators with shaders, a desc and places of ours.
    unsafe {
        let [context, vertex, lamp, soften, linear] = &mut at;
        let results = [
            raw::engine_film_create_deferred(device, 0, context),
            raw::engine_film_create_vs(device, shaders::WHOLE.as_ptr().cast(), shaders::WHOLE.len() as u32, null_mut(), vertex),
            raw::engine_film_create_ps(device, shaders::LAMP.as_ptr().cast(), shaders::LAMP.len() as u32, null_mut(), lamp),
            raw::engine_film_create_ps(device, shaders::SOFTEN.as_ptr().cast(), shaders::SOFTEN.len() as u32, null_mut(), soften),
            raw::engine_film_create_sampler(device, sampler.as_ptr().cast(), linear),
        ];
        let [a, b, c, d, e] = [0, 1, 2, 3, 4].map(|i| made(results[i], at[i]));
        Some(Tools {
            device: device as usize as u32,
            context: a?,
            vertex: b?,
            lamp: c?,
            soften: d?,
            sampler: e?,
            copy: None,
        })
    }
}

/// The targets of the frame that the post-process is about to read.
struct Targets {
    picture: raw::HwResource,
    depth: raw::HwResource,
    normal: raw::HwResource,
    albedo: raw::HwResource,
}

/// The device that made `resource`, without a reference of its own: the resource keeps it alive.
///
/// # Safety
/// `resource` is alive.
unsafe fn device_of(resource: raw::HwResource) -> Option<*mut c_void> {
    let mut device = null_mut();
    // SAFETY: ID3D11DeviceChild::GetDevice adds a reference, which is let go at once.
    unsafe {
        raw::engine_device_child_get_device(Some(resource), &mut device);
        if device.is_null() {
            return None;
        }
        raw::engine_d3d_device_release(device);
    }
    Some(device)
}

/// Records and runs the pass. None where something could not be made.
///
/// # Safety
/// `targets` are the frame's, alive, on the render thread with `immediate` its context.
unsafe fn run(tools: &mut Tools, device: *mut c_void, immediate: raw::ImmediateContext, targets: &Targets, pass: &Pass, size: TextureDesc) -> Option<()> {
    let wanted = TextureDesc { usage: 0, bind: SAMPLED, cpu_access: 0, misc: 0, ..size };
    if tools.copy.as_ref().is_none_or(|copy| copy.desc != wanted) {
        tools.copy = None;
        let mut texture = None;
        // SAFETY: a desc of ours, no initial data.
        let result = unsafe {
            raw::engine_device_create_texture2d(device, (&raw const wanted).cast(), null(), &mut texture)
        };
        tools.copy = texture.filter(|_| result >> 31 == 0).map(|texture| Kept { desc: wanted, texture });
    }
    let copy = tools.copy.as_ref()?.texture;
    let view = |resource: raw::HwResource, format: Option<u32>| {
        // D3D11_SHADER_RESOURCE_VIEW_DESC for a Texture2D when the resource is TYPELESS (e.g. srgb_albedo RT 13).
        let desc = format.map(|fmt| [fmt, 4u32, 0u32, 1u32]);
        let desc_ptr = desc.as_ref().map_or(null(), |d| d.as_ptr().cast());
        let mut view = null_mut();
        // SAFETY: a view of the whole of a live texture; `desc` is valid for the call when non-null.
        let result = unsafe { raw::engine_film_create_srv(device, Some(resource), desc_ptr, &mut view) };
        made(result, view)
    };
    // RT 13 (albedo) is R8G8B8A8_TYPELESS under patch 427 (srgb_albedo); view it as R8G8B8A8_UNORM (28)
    // to preserve film.hlsl's lamp brightness without E_INVALIDARG.
    let sources = [view(copy, None)?, view(targets.depth, None)?, view(targets.normal, None)?, view(targets.albedo, Some(28))?];
    let mut target = null_mut();
    // SAFETY: the composed frame is a render target: a view of all of it.
    let result = unsafe { raw::engine_film_create_rtv(device, Some(targets.picture), null(), &mut target) };
    let target = made(result, target)?;
    // D3D11_BUFFER_DESC and its initial data.
    let desc: [u32; 6] = [size_of_val(&pass.numbers) as u32, 0, CONSTANTS, 0, 0, 0];
    let data: [u32; 3] = [pass.numbers.as_ptr() as usize as u32, 0, 0];
    let mut numbers = null_mut();
    // SAFETY: a buffer of 64 bytes made from the pass's 16 floats.
    let result = unsafe { raw::engine_film_create_buffer(device, desc.as_ptr().cast(), data.as_ptr().cast(), &mut numbers) };
    let numbers = made(result, numbers)?;
    // D3D11_VIEWPORT: the whole picture.
    let viewport: [f32; 6] = [0.0, 0.0, size.width as f32, size.height as f32, 0.0, 1.0];
    let context = tools.context.0;
    let views = sources.each_ref().map(|view| view.0);
    let none = [null_mut::<c_void>(); 4];
    // SAFETY: recorded on our own deferred context with objects that live until the list has run; the arrays have the
    // counts given. The list is run with the immediate context's state restored.
    unsafe {
        for (needed, shader) in [(pass.lamp, tools.lamp.0), (pass.blur, tools.soften.0)] {
            if !needed {
                continue;
            }
            raw::engine_film_ps_resources(context, 0, 4, none.as_ptr());
            raw::engine_film_vs_resources(context, 0, 1, none.as_ptr());
            raw::engine_film_copy(context, Some(copy), Some(targets.picture));
            raw::engine_film_topology(context, TRIANGLES);
            raw::engine_film_viewports(context, 1, viewport.as_ptr().cast());
            raw::engine_film_targets(context, 1, &raw const target.0, null_mut());
            raw::engine_film_vs_shader(context, tools.vertex.0, null(), 0);
            raw::engine_film_vs_constants(context, 0, 1, &raw const numbers.0);
            raw::engine_film_vs_resources(context, 0, 1, views.as_ptr());
            raw::engine_film_ps_shader(context, shader, null(), 0);
            raw::engine_film_ps_constants(context, 0, 1, &raw const numbers.0);
            raw::engine_film_ps_resources(context, 0, 4, views.as_ptr());
            raw::engine_film_ps_samplers(context, 0, 1, &raw const tools.sampler.0);
            raw::engine_film_draw(context, 3, 0);
        }
        let mut list = null_mut();
        let result = raw::engine_film_finish(context, 0, &mut list);
        let list = made(result, list)?;
        raw::engine_film_execute(Some(immediate), list.0, 1);
    }
    Some(())
}

/// The frame that the post-process is about to read, at `postprocess.start`: `framed` says which scene's camera the
/// view is, if any, and what is seen through it is drawn. At the first frame of a shot the post-process is given that
/// frame's own view as the one before, so that it does not smear the cut as a motion.
pub fn draw(ctx: &Context<'_>, framed: impl FnOnce(&[f32; 16]) -> Option<Framed>) {
    // SAFETY: the site's EBP is the post stage executing on the render thread: its renderer context, the frame's
    // matrices (16 floats each) and targets, all alive for the frame.
    let (targets, view, projection, immediate) = unsafe {
        let Some(context) = raw::site::postprocess_start::stage(ctx).and_then(|stage| stage.context()) else { return };
        let Some(targets) = context.targets() else { return };
        let resource = |texture: Option<raw::ResTexture>| texture.and_then(|texture| texture.hw_resource());
        let albedo = targets.places().at(13).target().and_then(|target| target.texture()).and_then(|texture| texture.hw_resource());
        let (Some(picture), Some(depth), Some(normal), Some(albedo)) = (
            resource(targets.generic0()),
            resource(targets.position()),
            resource(targets.normal()),
            albedo,
        ) else {
            return;
        };
        let matrix = |first: *mut f32| core::array::from_fn::<f32, 16, _>(|i| first.add(i).read());
        let Some(immediate) = raw::image::device_global().device().and_then(|device| device.context()) else { return };
        (Targets { picture, depth, normal, albedo }, matrix(context.view()), matrix(context.projection()), immediate)
    };
    let Some(framed) = framed(&view) else {
        DRAWN.store(0, Ordering::Relaxed);
        return;
    };
    let shot = u32::from(framed.shot.get()) + 1;
    if DRAWN.swap(shot, Ordering::Relaxed) != shot {
        // SAFETY: the site's stage, its 16 floats that its passes read later in this frame, on the render thread.
        unsafe {
            if let Some(stage) = raw::site::postprocess_start::stage(ctx) {
                let before = stage.previous_view();
                for (i, part) in view.iter().enumerate() {
                    before.add(i).write(*part);
                }
            }
        }
    }
    let mut size = TextureDesc::default();
    // SAFETY: the composed frame is a 2D texture; its desc into ours.
    unsafe { raw::engine_texture2d_get_desc(Some(targets.picture), (&raw mut size).cast()) };
    let Some(pass) = scene_camera::pass(&framed, &view, &projection, size.width, size.height) else { return };
    // SAFETY: the composed frame is alive.
    let Some(device) = (unsafe { device_of(targets.picture) }) else { return };
    let id = device as usize as u32;
    // taken out while we work: nothing of the game's or of Direct3D's is called with the lock held
    let held = HELD.with(ctx.thread(), |held| core::mem::replace(held, Held::Nothing));
    let mut held = match held {
        Held::Ready(tools) if tools.device == id => Held::Ready(tools),
        Held::Refused(refused) if refused == id => Held::Refused(refused),
        // none yet, or another device's, whose objects are released here
        // SAFETY: the frame's own device.
        _ => match unsafe { tools(device) } {
            Some(tools) => Held::Ready(tools),
            None => {
                log::line(&[Text("mission scene: no picture pass on this device (its objects were refused)")]);
                Held::Refused(id)
            }
        },
    };
    if let Held::Ready(tools) = &mut held {
        // SAFETY: the frame's targets on the render thread.
        if unsafe { run(tools, device, immediate, &targets, &pass, size) }.is_none() {
            log::line(&[Text("mission scene: the picture pass could not be drawn, format "), Hex(size.format)]);
        }
    }
    // the pass has the render thread alone, so nothing has come in between; what did would be released after the lock
    let other = HELD.with(ctx.thread(), |slot| core::mem::replace(slot, held));
    drop(other);
}
