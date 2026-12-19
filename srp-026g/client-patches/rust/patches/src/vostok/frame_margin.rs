//! Patch 424's views (frame_margin.rs; docs/notes/frame-warp.md, "The
//! margin"): its sites written at the process's start; the camera's
//! projection where it reaches the render thread; the measures of a size on
//! screen the margin's wider projection would change (a static model's and a
//! grass model's LOD, a surface's screen factor), the sun cascades' rays and
//! the streamer's size, each read once at its site and written back.

use core::sync::atomic::{AtomicBool, Ordering};

use super::world::{floats, read, write_floats};
use super::{Context, InstallRefused, Reg, Thread};
use crate::raw;

static STARTED: AtomicBool = AtomicBool::new(false);

/// Why [`start`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    NotTheStart,
    Site(InstallRefused),
}

/// Writes patch 424's sites (`frame_margin.toml`, installed on demand), at
/// memory.arenas_ready's start alone, once: only the main thread runs the
/// game's code there and no renderer is made, so no thread runs the sites
/// (renderer, visibility, shadow and command code) while they are written.
/// Not called, the exe keeps the game's bytes there.
pub fn start(ctx: &Context<'_>) -> Result<(), StartRefused> {
    if !super::memory_profile::at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(StartRefused::NotTheStart);
    }
    let sites = super::frame_margin_on_demand();
    // SAFETY: checked above: inside allocate_region at the start, the main
    // thread alone runs the game's code until the jumps are written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(StartRefused::Site)?;
    unlocked.write();
    Ok(())
}

/// `SKHID_FRAME_WARP_MARGIN`'s text: None unset; set and empty, or longer
/// than a percent, an empty text (no percent).
pub fn asked(thread: &Thread) -> Option<Room> {
    if !super::renderer::environment_set(thread, c"SKHID_FRAME_WARP_MARGIN") {
        return None;
    }
    let mut room = Room { bytes: [0; 8], len: 0 };
    room.len = super::renderer::get_environment(thread, c"SKHID_FRAME_WARP_MARGIN", &mut room.bytes);
    Some(room)
}

/// A variable's text read.
pub struct Room {
    bytes: [u8; 8],
    len: usize,
}

impl Room {
    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// At `projection.arrived` (the render thread): the camera's projection the
/// command just copied into its scene view, whose scale terms m00 and m11
/// `narrow` gives (the margin's frame's); the rest of it as it came.
pub fn narrow_projection(ctx: &Context<'_>, narrow: impl FnOnce(f32, f32) -> [f32; 2]) {
    // SAFETY: the site's ESP after the command's two pushes: [esp+0Ch] its
    // first argument, the slot of the scene view, alive for the command.
    let Some(frame) = (unsafe { raw::site::projection_arrived::frame(ctx) }) else { return };
    // SAFETY: as above: the slot, then the scene view it holds (the
    // command's target, referenced by the command).
    let Some(view) = (unsafe { frame.scene_view().and_then(|slot| slot.view()) }) else { return };
    // SAFETY: its +42Ch, the 16 floats just copied, the render thread's
    // (set_scene_view reads them on it, later).
    let mut projection: [f32; 16] = unsafe { floats(view.camera_projection()) };
    let [m00, m11] = narrow(projection[0], projection[5]);
    projection[0] = m00;
    projection[5] = m11;
    // SAFETY: as above, written whole before its one reader runs.
    unsafe { write_floats(view.camera_projection(), projection) };
}

/// A render context's view-projection (its +5098h) by its address:
/// compared, never read through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewProjection(u32);

/// At `render.streaming_size`: the frame's render context's view-projection,
/// the camera's (renderer::render's one context).
pub fn frame_view_projection(ctx: &Context<'_>) -> Option<ViewProjection> {
    // SAFETY: the site's EAX, renderer::render's context ([renderer+1D4h],
    // 0x13D431), alive as long as the renderer; its field's address only.
    let context = unsafe { raw::site::render_streaming_size::context(ctx) }?;
    // SAFETY: as above, the address of a field of it, not read here.
    Some(ViewProjection(unsafe { context.view_projection() } as usize as u32))
}

/// At `render.streaming_size`: the size the streamer is given in place of
/// the frame's (ECX the height, EDX the width it is about to push).
pub fn give_streamer(ctx: &mut Context<'_>, width: u32, height: u32) {
    ctx.set_reg(Reg::Ecx, height);
    ctx.set_reg(Reg::Edx, width);
}

/// A screen measure's site: the two extents it is about to take, x and y.
pub enum Extents {
    /// select_lod (`lod.extents`): NDC maxima in xmm0, xmm1, minima on the
    /// stack; EBX the view-projection.
    StaticModel,
    /// grass_patch_select_model_lod (`grass_lod.extents`): maxima xmm4, xmm0,
    /// minima xmm3, xmm5; ESI the view-projection.
    GrassModel,
    /// calculate_screen_factor (`screen_factor.extents`): texture maxima
    /// xmm3, xmm1, minima xmm2, xmm4; always the camera's p.
    ScreenFactor,
}

impl Extents {
    /// The view-projection the measure was given (None: always the
    /// camera's projection).
    pub fn view_projection(&self, ctx: &Context<'_>) -> Option<ViewProjection> {
        match self {
            Extents::StaticModel => Some(ViewProjection(ctx.reg(Reg::Ebx))),
            Extents::GrassModel => Some(ViewProjection(ctx.reg(Reg::Esi))),
            Extents::ScreenFactor => None,
        }
    }

    /// The extents as the game is about to compute them (its own two single
    /// subtractions); None where the site's frame is not there.
    pub fn read(&self, ctx: &Context<'_>) -> Option<[f32; 2]> {
        Some(match self {
            Extents::StaticModel => {
                // SAFETY: the site's ESP, select_lod's frame: the minima its
                // loop wrote (0x16F221, 0x16F22E), read next by the site's span.
                let frame = unsafe { raw::site::lod_extents::frame(ctx) }?;
                // SAFETY: as above.
                let (min_x, min_y) = unsafe { (read(frame.min_x()), read(frame.min_y())) };
                [ctx.xmm_f32(0) - min_x, ctx.xmm_f32(1) - min_y]
            }
            Extents::GrassModel => [ctx.xmm_f32(4) - ctx.xmm_f32(3), ctx.xmm_f32(0) - ctx.xmm_f32(5)],
            Extents::ScreenFactor => [ctx.xmm_f32(3) - ctx.xmm_f32(2), ctx.xmm_f32(1) - ctx.xmm_f32(4)],
        })
    }

    /// The extents written where the span would have put them (the hook then
    /// skips the span).
    pub fn write(&self, ctx: &mut Context<'_>, [x, y]: [f32; 2]) {
        let (x_reg, y_reg) = match self {
            Extents::StaticModel => (0, 1),
            Extents::GrassModel => (4, 0),
            Extents::ScreenFactor => (3, 1),
        };
        ctx.set_xmm_f32(x_reg, x);
        ctx.set_xmm_f32(y_reg, y);
    }
}

/// At `cascades.ray`: the eye ray's x and y the first cascade is about to be
/// placed by, given back as `shown` makes them.
pub fn cascade_ray(ctx: &Context<'_>, shown: impl FnOnce(f32, f32) -> [f32; 2]) {
    // SAFETY: the site's ESP, calculate_matrices' frame on this thread.
    let Some(frame) = (unsafe { raw::site::cascades_ray::frame(ctx) }) else { return };
    // SAFETY: the ray it copied from the render context's eye rays
    // (0x174493), read next at 0x1744A3 and 0x1744AA.
    let (x, y) = unsafe { (read(frame.ray_x()), read(frame.ray_y())) };
    let [x, y] = shown(x, y);
    // SAFETY: as above, before its reads.
    unsafe {
        frame.ray_x().write(x);
        frame.ray_y().write(y);
    }
}
