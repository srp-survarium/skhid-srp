//! The scaled scene depth, viewport and optional window-size colour scratch. The window owns the HUD depth target.

use core::marker::PhantomData;
use core::ptr::{null, read, write};
use core::sync::atomic::{AtomicBool, Ordering};

use super::context::{Context, Reg};
use super::hook::Thread;
use crate::raw;

/// DXGI_FORMAT_R24G8_TYPELESS, the render output's own depth-stencil format
/// (update_depth_stencil_buffer 0x3D0083).
const R24G8_TYPELESS: u32 = 0x2C;
/// render_target::create's usage of a depth-stencil target (0x3D1F2A).
const DEPTH_STENCIL: u32 = 0;

/// A size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    /// The whole of it as a viewport (D3D11_VIEWPORT: x, y, width, height,
    /// depth 0..1), as setup_render_output_window's.
    fn viewport(self) -> [f32; 6] {
        [0.0, 0.0, self.width as f32, self.height as f32, 0.0, 1.0]
    }
}

/// One unpooled target owned by this render thread until the next
/// resize. The resource manager supplies the texture and its views.
struct OwnedTarget {
    target: raw::RenderTarget,
    size: Size,
    _local: PhantomData<*const ()>,
}

enum Use {
    SceneDepth,
    FinalColour,
    /// R16G16B16A16_FLOAT, as the particles' own accumulator (target 57, 0x1637D6).
    Accumulated,
    /// R32_FLOAT, one float a pixel kept whole.
    Measured,
}

impl OwnedTarget {
    fn make(_: &Thread, size: Size, usage: Use) -> Option<Self> {
        // SAFETY: the render resources global is set by the game.
        let manager = unsafe { raw::image::render_resources().manager() }?;
        let (format, kind) = match usage {
            Use::SceneDepth => (R24G8_TYPELESS, DEPTH_STENCIL),
            // Same R8G8B8A8_UNORM colour usage as present (0x16322F,
            // 0x162A17). No name, initial texture, pool or multisampling.
            Use::FinalColour => (28, 1),
            Use::Accumulated => (10, 1),
            Use::Measured => (41, 1),
        };
        // SAFETY: create_render_target as new_rt at 0x162A0E..0x162A34.
        // On the thread creating the other targets with a live manager.
        let target = unsafe {
            raw::engine_create_render_target(Some(manager), null(), size.width, size.height, format, kind,
                                             None, 0, 0, 0)
        }?;
        let made = Self { target, size, _local: PhantomData };
        made.retain();
        // SAFETY: we hold the new target. Both types have a texture.
        unsafe { target.texture() }?;
        Some(made)
    }

    fn retain(&self) {
        // SAFETY: the render thread holds the target alive. Same
        // intrusive count as the inc [eax] in new_rt at 0x162A3F.
        unsafe {
            let count = self.target.references();
            write(count, read(count).wrapping_add(1));
        }
    }
}

/// A scene-size colour target of the glass layer's own.
pub(super) struct LayerTarget(OwnedTarget);

impl LayerTarget {
    /// Four half floats: a colour with an alpha.
    pub(super) fn accumulated(thread: &Thread, size: Size) -> Option<Self> {
        Self::made(OwnedTarget::make(thread, size, Use::Accumulated)?)
    }

    /// One float.
    pub(super) fn measured(thread: &Thread, size: Size) -> Option<Self> {
        Self::made(OwnedTarget::make(thread, size, Use::Measured)?)
    }

    /// Only a target that can be drawn into and read: both views made.
    fn made(target: OwnedTarget) -> Option<Self> {
        let made = Self(target);
        // SAFETY: a colour target we hold a reference of.
        (unsafe { read(made.0.target.view()) } != 0 && made.shader_view() != 0).then_some(made)
    }

    pub(super) fn target(&self) -> raw::RenderTarget {
        self.0.target
    }

    /// Its ID3D11ShaderResourceView, alive with the target.
    pub(super) fn shader_view(&self) -> u32 {
        // SAFETY: a colour target we hold a reference of, and its texture.
        unsafe { self.0.target.texture().map_or(0, |texture| read(texture.shader_view())) }
    }
}

pub struct DepthTarget(OwnedTarget);

impl DepthTarget {
    pub fn make(thread: &Thread, size: Size) -> Option<Self> {
        let made = Self(OwnedTarget::make(thread, size, Use::SceneDepth)?);
        (made.view() != 0).then_some(made)
    }

    pub fn size(&self) -> Size {
        self.0.size
    }

    fn view(&self) -> u32 {
        // SAFETY: a depth-stencil target we hold a reference of.
        unsafe { read(self.0.target.depth_stencil_view()) }
    }

    pub fn texture(&self) -> Option<DepthTexture> {
        // SAFETY: same ownership as view.
        unsafe { self.0.target.texture() }.map(DepthTexture)
    }
}

/// Render-output window's embedded target table. Compare only. The
/// address never escapes into a caller or becomes a pointer again.
#[derive(Clone, Copy, PartialEq, Eq)]
struct TableId(u32);

/// The private full-size destination of the last post effect. At this
/// scale albedo is still scene size, so copying from it would be invalid.
pub struct FinalTarget {
    colour: OwnedTarget,
    table: TableId,
}

pub enum OutputSlot {
    Present,
    History,
}

impl FinalTarget {
    pub fn make(thread: &Thread, request: &TargetsSize<'_>) -> Option<Self> {
        let colour = OwnedTarget::make(thread, request.asked(), Use::FinalColour)?;
        // SAFETY: the just-created colour target is held by this object.
        let view = unsafe { read(colour.target.view()) };
        // SAFETY: the target retains its texture. A failed allocation
        // must fall back before either public target is resized.
        unsafe { colour.target.texture()?.hw_resource() }?;
        (view != 0).then_some(Self { colour, table: request.table })
    }

    pub fn set_size(&self, ctx: &Context<'_>, slot: OutputSlot) {
        // SAFETY: these two sites have the same pushed size and EDI
        // owner. Neither site changes the surrounding scene dimensions.
        let (table, frame) = unsafe {
            match slot {
                OutputSlot::Present => (raw::site::render_window_present_size::table(ctx),
                                        raw::site::render_window_present_size::frame(ctx)),
                OutputSlot::History => (raw::site::render_window_history_size::table(ctx),
                                        raw::site::render_window_history_size::frame(ctx)),
            }
        };
        let (Some(table), Some(frame)) = (table, frame) else { return };
        if self.table == TableId(table.address()) {
            // SAFETY: only the outgoing width and height at this site.
            unsafe {
                write(frame.width(), self.colour.size.width);
                write(frame.height(), self.colour.size.height);
            }
        }
    }

    pub fn draw_and_copy(&self, ctx: &Context<'_>) {
        // SAFETY: at final_output the stage, context, target table
        // and immediate context stay alive through the draw and copy.
        let (device, present, src) = unsafe {
            let stage = raw::site::postprocess_final_output::stage(ctx).expect("post stage");
            let targets = stage.context().and_then(|c| c.targets()).expect("post targets");
            let device = raw::image::device_global().device().and_then(|d| d.context()).expect("device");
            let present = targets.present().and_then(|t| t.hw_resource()).expect("present");
            let src = self.colour.target.texture().and_then(|t| t.hw_resource()).expect("final colour");
            (device, present, src)
        };
        self.colour.retain();
        // SAFETY: fill consumes exactly one reference, like the return
        // of get_rt at 0x1B347B. The count is the first word (+0).
        unsafe { raw::engine_fill_post_target(self.colour.target.references().cast()) }
        // SAFETY: both targets belong to this window, distinct RGBA8
        // resources made together at its output dimensions.
        unsafe { raw::engine_context_copy_resource(Some(device), Some(present), Some(src)) }
    }
}

impl Drop for OwnedTarget {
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

/// `render_window.targets_size`: render_output_window::set_size about to
/// make the frame's targets (create_targets' arguments pushed).
pub struct TargetsSize<'hook> {
    _hook: PhantomData<&'hook Context<'hook>>,
    frame: raw::SetSizeTargetsFrame,
    table: TableId,
}

impl<'hook> TargetsSize<'hook> {
    pub fn at(ctx: &'hook Context<'_>) -> Option<Self> {
        // SAFETY: the context is this site's: its ESP is the arguments.
        let frame = unsafe { raw::site::render_window_targets_size::frame(ctx) }?;
        // SAFETY: EBX is the window whose table is passed by the
        // following lea eax,[ebx+118h]. Keep only the identity.
        let window = unsafe { raw::site::render_window_targets_size::window(ctx) }?;
        let table = TableId(window.address().wrapping_add(0x118));
        Some(Self { frame, table, _hook: PhantomData })
    }

    /// The size the targets are about to be made at: the window's.
    pub fn asked(&self) -> Size {
        // SAFETY: the site's stack words, create_targets' size.
        unsafe { Size { width: read(self.frame.width()), height: read(self.frame.height()) } }
    }

    /// Two adjacent window sizes can round to the same internal size.
    /// The present and history pair must nevertheless follow the window.
    pub fn force(&self) {
        // SAFETY: set_size's outstanding create_targets argument.
        unsafe { write(self.frame.force(), 1) }
    }

    /// The targets made at `size` instead.
    pub fn make_at(self, size: Size) {
        // SAFETY: as asked; create_targets takes the size from these words
        // alone (0x162DA0: its [esp+8], [esp+0Ch]).
        unsafe {
            write(self.frame.width(), size.width);
            write(self.frame.height(), size.height);
        }
    }
}

/// The same gate stage_postprocess uses at 0x1B22F1.
pub fn temporal_enabled(_: &Thread) -> bool {
    // SAFETY: the options live for the renderer. Before they exist,
    // a render scale that depends on TAA waits for the first frame.
    unsafe { raw::image::render_options_global().options().is_some_and(|o| o.antialiasing_method().read() == 2) }
}

/// At `render.output_set`: the stages' base viewport is `depth`'s size (the
/// frame's targets') and their depth-stencil is `depth`, in place of the
/// render output's. [`leave`] ends it; the next frame's
/// setup_render_output_window ends it too.
pub fn enter(_: &Thread, depth: &DepthTarget) {
    // SAFETY: the render backend's global, a pointer the game sets once.
    let Some(backend) = (unsafe { raw::image::backend_global().backend() }) else { return };
    let viewport = depth.size().viewport();
    // SAFETY: set_viewports (0x11C080) with six floats of ours, copied by
    // it; the backend's base and current depth-stencil, plain words the
    // render thread alone writes, as reset_depth_stencil_target writes them
    // (0x13BAF8..0x13BB22). `depth` is held by the caller's state for as
    // long as it is the frame's.
    unsafe {
        raw::engine_set_viewports(viewport.as_ptr(), Some(backend));
        write(backend.base_depth_stencil(), depth.view());
        write(backend.depth_stencil(), depth.view());
        write(backend.depth_stencil_dirty(), 1);
    }
}

/// At `render.present_stage`: the viewport is the render output's whole
/// size again (the screen image's quad sets none) and the base
/// depth-stencil the output's own (Scaleform's, on the back buffer).
pub fn leave(_: &Thread) {
    // SAFETY: as enter; the output is the one the frame presents to.
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        let Some(output) = backend.render_output() else { return };
        let viewport = Size { width: read(output.buffer_width()), height: read(output.buffer_height()) }.viewport();
        raw::engine_set_viewports(viewport.as_ptr(), Some(backend));
        write(backend.base_depth_stencil(), read(output.depth_stencil_view()));
    }
}

/// Where renderer::render draws in 2D.
pub enum UiSite {
    /// `render.ui_scene`: after the stages, into the frame's targets (the
    /// renderer's statistics, the scene's ui commands).
    Scene,
    /// `render.ui_window`: after the interface's movies and the second
    /// setup_render_output_window, on the back buffer (the console).
    Window,
}

/// The 2D programs (stub_notransform_t.vs) map their pixels, the window's,
/// by screen_res, which set_target_context makes the frame's targets' size:
/// a scaled scene's. At either site screen_res becomes the window's (the
/// render output's back buffer, as [`leave`] reads it), so the 2D drawing
/// fills the viewport as at 100%: the frame's whole targets (the screen
/// image then puts them on the window) or the window. The targets' size it
/// last took is cleared, so the next set_target_context (the next
/// setup_render_output_window) makes screen_res the targets' again for the
/// stages.
pub fn ui_at_window_size(ctx: &Context<'_>, site: UiSite) {
    // SAFETY: both sites' EBX is renderer::render's renderer (its first
    // argument, 0x13D023, kept to the function's end).
    let renderer = unsafe {
        match site {
            UiSite::Scene => raw::site::render_ui_scene::renderer(ctx),
            UiSite::Window => raw::site::render_ui_window::renderer(ctx),
        }
    };
    // SAFETY: the renderer holds its context for the frame.
    let Some(context) = renderer.and_then(|renderer| unsafe { renderer.context() }) else { return };
    // SAFETY: the backend's global and the output the frame presents to.
    let Some(output) = (unsafe { raw::image::backend_global().backend().and_then(|b| b.render_output()) }) else { return };
    // SAFETY: the output's back buffer size, two words of its swap chain desc.
    let (width, height) = unsafe { (read(output.buffer_width()) as f32, read(output.buffer_height()) as f32) };
    // SAFETY: screen_res is the context's four floats the effects read at
    // their next draw, and the cached size two words only
    // set_target_context reads; the render thread alone writes both.
    unsafe {
        let res = context.screen_res();
        for (i, value) in [width, height, 1.0 / width, 1.0 / height].into_iter().enumerate() {
            write(res.add(i), value);
        }
        write(context.targets_size(), 0);
    }
}

/// A depth target's texture, for [`copy_depth_from`] in the hook that read
/// it (the target is its owner's for at least that long).
#[derive(Clone, Copy)]
pub struct DepthTexture(raw::ResTexture);

impl DepthTexture {
    /// For another pass that copies the linear depth (the glass layer's).
    pub(super) fn texture(self) -> raw::ResTexture {
        self.0
    }
}

/// At `gbuffer.depth_texture`: the linear depth (rt 9) is copied from
/// `texture` (as `t_depth_render_target`), not from the render output's.
pub fn copy_depth_from(ctx: &mut Context<'_>, texture: DepthTexture) {
    ctx.set_reg(Reg::Ecx, texture.0.address());
}

/// Why [`install`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallRefused {
    /// The render device exists already: a frame may be running the sites.
    NotTheStart,
    /// A site's bytes or page refused.
    Site(super::InstallRefused),
}

static INSTALLED: AtomicBool = AtomicBool::new(false);

/// Whether [`install`] wrote the sites.
pub fn installed() -> bool {
    INSTALLED.load(Ordering::Acquire)
}

/// Writes the render size's sites (`hud_options.toml`'s hooks installed on
/// demand), once. Only before the render device is made: the sites are
/// code of the window's set_size, renderer::render and the G-buffer stage,
/// which nothing runs without a device, so no thread is in them while they
/// are written. A refusal leaves the game's code as it was.
pub fn install(thread: &Thread) -> Result<(), InstallRefused> {
    if installed() {
        return Ok(());
    }
    // SAFETY: the render device's global, 0 until the device is made.
    if unsafe { raw::image::device_global().device() }.is_some() {
        return Err(InstallRefused::NotTheStart);
    }
    let sites = super::hud_options_on_demand();
    // SAFETY: checked above: no render device, so no frame, no window of it
    // and no stage runs: nothing executes the sites' spans.
    let unlocked = unsafe { super::hook::unlock_on_demand(thread, &sites) }.map_err(InstallRefused::Site)?;
    unlocked.write();
    INSTALLED.store(true, Ordering::Release);
    Ok(())
}

/// At `render.output_setup`: the frame's targets made again, by the engine's
/// own forced set_size of the window at the size and mode it has (what
/// end_render_options_changing does, 0x1181CF): `render_window.targets_size`
/// runs inside it. Returns the output size when there is a window.
pub fn remake_targets(ctx: &Context<'_>) -> Option<Size> {
    // SAFETY: the context is this site's: its ESP is renderer::render's
    // frame, [esp+2Ch] the window it renders to, alive for the call.
    let window = unsafe { raw::site::render_output_setup::frame(ctx)?.window() }?;
    // SAFETY: the window's own size and mode, read and given back to its
    // set_size (0x119AB0) with the force on; on the thread that renders,
    // before anything of this frame is bound.
    unsafe {
        let (width, height) = (read(window.width()), read(window.height()));
        let fullscreen = u32::from(read(window.windowed()) == 0);
        raw::engine_render_window_set_size(width, Some(window), height, fullscreen, 1);
        Some(Size { width, height })
    }
}

/// set_size changed the scene after renderer::render saved its dimensions
/// at 0x13D101. Correct this first frame too, before jitter and streaming.
pub fn resized_scene(ctx: &Context<'_>, size: Size) {
    // SAFETY: this is still the render.output_setup stack frame. Only
    // the two unconsumed local copies of the dimensions are changed.
    if let Some(frame) = unsafe { raw::site::render_output_setup::frame(ctx) } {
        // SAFETY: see the saved locals above.
        unsafe {
            write(frame.scene_width(), size.width);
            write(frame.scene_height(), size.height);
        }
    }
}
