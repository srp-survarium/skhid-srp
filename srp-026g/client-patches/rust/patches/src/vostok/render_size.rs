//! The scaled scene depth and viewport, and colour targets of our own. The window owns the HUD depth target.

use core::marker::PhantomData;
use core::ptr::{null, read, swap, write};
use core::sync::atomic::{AtomicBool, Ordering};

use super::context::{Context, Reg};
use super::hook::Thread;
use super::sync::{Lock, ThreadBound};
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
    /// Drawn into and read, of this DXGI format.
    Colour(u32),
}

impl OwnedTarget {
    fn make(_: &Thread, size: Size, usage: Use) -> Option<Self> {
        // SAFETY: the render resources global is set by the game.
        let manager = unsafe { raw::image::render_resources().manager() }?;
        let (format, kind) = match usage {
            Use::SceneDepth => (R24G8_TYPELESS, DEPTH_STENCIL),
            // The colour usage of the frame's own (0x162A17). No name,
            // initial texture, pool or multisampling.
            Use::Colour(format) => (format, 1),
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

pub struct DepthTarget(OwnedTarget);

impl DepthTarget {
    pub fn make(thread: &Thread, size: Size) -> Option<Self> {
        let made = Self(OwnedTarget::make(thread, size, Use::SceneDepth)?);
        (made.view() != 0).then_some(made)
    }

    pub fn size(&self) -> Size {
        self.0.size
    }

    /// Its ID3D11DepthStencilView, alive with the target.
    pub(super) fn view(&self) -> u32 {
        // SAFETY: a depth-stencil target we hold a reference of.
        unsafe { read(self.0.target.depth_stencil_view()) }
    }

    /// Itself, held once by this while it lives.
    pub(super) fn target(&self) -> raw::RenderTarget {
        self.0.target
    }

    pub fn texture(&self) -> Option<DepthTexture> {
        // SAFETY: same ownership as view.
        unsafe { self.0.target.texture() }.map(DepthTexture)
    }
}

/// A colour target of our own, drawn into and read.
pub(super) struct ColourTarget(OwnedTarget);

impl ColourTarget {
    /// Of a DXGI format; only with both its views made.
    pub(super) fn make(thread: &Thread, size: Size, format: u32) -> Option<Self> {
        let made = Self(OwnedTarget::make(thread, size, Use::Colour(format))?);
        // SAFETY: a colour target we hold a reference of, and its texture.
        let views = unsafe { (read(made.target().view()), read(made.target().texture()?.shader_view())) };
        (views.0 != 0 && views.1 != 0).then_some(made)
    }

    pub(super) fn target(&self) -> raw::RenderTarget {
        self.0.target
    }

    /// The same target, held once more.
    fn share(&self) -> Self {
        self.0.retain();
        Self(OwnedTarget { target: self.0.target, size: self.0.size, _local: PhantomData })
    }

    /// Its ID3D11ShaderResourceView, alive with the target.
    pub(super) fn shader_view(&self) -> u32 {
        // SAFETY: a colour target we hold a reference of, and its texture.
        unsafe { self.0.target.texture().map_or(0, |texture| read(texture.shader_view())) }
    }
}

/// Two targets of the scene's size that hold nothing from one user's part of
/// a frame to the next's: the temporal resolve's (before the water) and the
/// glass layer's (after it). Each holds them for as long as it is in use, so
/// they are made once and go with the last holder ([`Self::let_go`]).
pub(super) struct Scratch {
    /// R32_FLOAT, as target 9.
    pub depth: ColourTarget,
    /// R16G16B16A16_FLOAT, as target 18 is made (patch 450).
    pub colour: ColourTarget,
}

static SCRATCH: Lock<Option<ThreadBound<Scratch>>> = Lock::new(None);

impl Scratch {
    pub(super) const DEPTH: u32 = 41;
    pub(super) const COLOUR: u32 = 10;

    pub(super) fn of(thread: &Thread, size: Size) -> Option<Self> {
        let kept = SCRATCH.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok());
        let kept = match kept {
            Some(kept) if kept.depth.0.size == size => kept,
            other => {
                drop(other);
                Self { depth: ColourTarget::make(thread, size, Self::DEPTH)?, colour: ColourTarget::make(thread, size, Self::COLOUR)? }
            }
        };
        let shared = kept.share();
        SCRATCH.with(thread, |slot| *slot = Some(ThreadBound::new(thread, kept)));
        Some(shared)
    }

    fn share(&self) -> Self {
        Self { depth: self.depth.share(), colour: self.colour.share() }
    }

    /// A user dropped its own: they go where it was the last.
    pub(super) fn let_go(thread: &Thread) {
        let kept = SCRATCH.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok());
        let Some(kept) = kept else { return };
        // SAFETY: a target we hold a reference of: its count, the render thread's word.
        if unsafe { read(kept.depth.0.target.references()) } > 1 {
            SCRATCH.with(thread, |slot| *slot = Some(ThreadBound::new(thread, kept)));
        }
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
}

impl<'hook> TargetsSize<'hook> {
    pub fn at(ctx: &'hook Context<'_>) -> Option<Self> {
        // SAFETY: the context is this site's: its ESP is the arguments.
        let frame = unsafe { raw::site::render_window_targets_size::frame(ctx) }?;
        Some(Self { frame, _hook: PhantomData })
    }

    /// The size the targets are about to be made at: the window's.
    pub fn asked(&self) -> Size {
        // SAFETY: the site's stack words, create_targets' size.
        unsafe { Size { width: read(self.frame.width()), height: read(self.frame.height()) } }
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

/// Bytes of the engine's table of a window's targets (its 76 places of A0h,
/// then the size, the id and the estimate: the last field at +2F90h).
const TABLE_BYTES: usize = 0x2F94;

/// The places of a table whose targets have one size whatever the frame's:
/// the eye's luminance and its history (59 to 70, 74 and 75) and the
/// scattering tables (71 and 72). One picture has one of each.
const OF_EVERY_SIZE: [usize; 16] = [59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 74, 75];
/// $user$light_scattering_mask and _result: the frame's god rays, made with
/// the samples and applied again over the glass, by their place on the screen.
const GOD_RAYS: [usize; 2] = [4, 5];
/// stage_pre_rain's place: it draws $user$rain_shadow_map, what is under a
/// roof, before the resolve; the glass's light, the water and the rain read it after.
const WETNESS: usize = 4;

/// A second table of the engine's, whole, at the window's size: what every
/// pass after the resolve reads and draws into where the scene's colour is
/// computed at fewer points than the window has pixels.
pub struct WindowTable {
    size: Size,
    table: raw::RenderTargetTable,
    /// Where it is, and stays: it points into itself.
    _memory: super::baked_ao::Bytes,
    _local: PhantomData<*const ()>,
}

impl WindowTable {
    pub fn make(_: &Thread, size: Size) -> Option<Self> {
        let mut memory = super::baked_ao::Bytes::allocate(TABLE_BYTES)?;
        memory.get_mut().fill(0);
        // SAFETY: the engine's constructor over memory of the table's size
        // and the allocator's alignment, on the thread that makes the
        // window's own; not the estimate. Its targets are named by the
        // table's id, so no name is the other table's.
        let table = unsafe {
            raw::engine_construct_target_table(memory.get_mut().as_mut_ptr().cast(), 0, size.width, size.height)
        }?;
        Some(Self { size, table, _memory: memory, _local: PhantomData })
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// For the hook that switches to it (the table is its owner's for at
    /// least that long).
    pub fn targets(&self) -> WindowTargets {
        WindowTargets(self.table)
    }
}

impl Drop for WindowTable {
    fn drop(&mut self) {
        // SAFETY: the table constructed in `make`, once, on its thread; the
        // context's own textures hold references of their own, and its next
        // set_target_context compares the table's address alone.
        unsafe { raw::engine_destroy_target_table(Some(self.table)) };
    }
}

/// A [`WindowTable`]'s targets, for [`show_at_window`].
#[derive(Clone, Copy)]
pub struct WindowTargets(raw::RenderTargetTable);

/// The frame goes on at the window's size: `context` takes `window`'s
/// targets for every pass from here on (its effects' textures by name with
/// them), the viewport and the depth-stencil are the render output's, and all
/// of them are cleared as a frame's are at its start, but the rain's depth
/// map, which this frame drew and has yet to read. The samples stay in the
/// `sampled` table, which the next frame's setup_render_output_window puts
/// back.
pub(super) fn show_at_window(thread: &Thread, context: raw::RendererContext, renderer: raw::StageOwner, sampled: raw::RenderTargetTable,
                             window: WindowTargets) -> raw::RenderTargetTable {
    let WindowTargets(table) = window;
    for place in OF_EVERY_SIZE.into_iter().chain(GOD_RAYS) {
        share(place, sampled, table);
    }
    // SAFETY: the frame's context and a whole table of the engine's, between
    // two draws of the frame, no target bound.
    unsafe { raw::engine_set_target_context(Some(context), Some(table), 0) };
    leave(thread);
    // SAFETY: the backend's current depth-stencil, as `enter` writes it;
    // then the frame's own clears, all through the context's table but the
    // wetness stage's (0x17C290), of a target of its own: its place is empty
    // for the call, which passes over an empty one (0x13C972).
    unsafe {
        let backend = raw::image::backend_global().backend().expect("render_size: the backend");
        write(backend.depth_stencil(), read(backend.base_depth_stencil()));
        write(backend.depth_stencil_dirty(), 1);
        write(backend.ps_textures_changed(), 1);
        let wetness = renderer.places().expect("render_size: the stages").at(WETNESS);
        let stage = wetness.stage();
        wetness.set_stage(None);
        raw::engine_clear_frame_surfaces(Some(renderer));
        wetness.set_stage(stage);
    }
    table
}

/// What was drawn into each of the two is the other's from here on, without a
/// copy: their textures and views change places, the targets and whatever
/// holds them stay. Both are of one size and format, and neither is bound.
/// The context has copies of its table's views: [`take_targets_again`] next.
pub(super) fn exchange(one: raw::RenderTarget, other: raw::RenderTarget) {
    // SAFETY: two whole colour targets on the render thread, out of any
    // pool. Each of the four words is a counted reference its object lets go
    // when it ends, so a swap leaves every count right.
    unsafe {
        let (a, b) = (one.texture().expect("a target's texture"), other.texture().expect("a target's texture"));
        let (resource, texture) = (one.resource(), a.hw_resource());
        one.set_resource(other.resource());
        other.set_resource(resource);
        a.set_hw_resource(b.hw_resource());
        b.set_hw_resource(texture);
        swap(one.view(), other.view());
        swap(a.shader_view(), b.shader_view());
    }
}

/// After [`exchange`]: the context's own textures, which its effects bind by
/// name, are its table's again.
pub(super) fn take_targets_again(context: raw::RendererContext, table: raw::RenderTargetTable) {
    // SAFETY: the context's current table, between two draws of the frame, no
    // target bound; forced, as neither the table nor its size changed.
    unsafe { raw::engine_set_target_context(Some(context), Some(table), 1) };
}

/// `to`'s place holds `from`'s target, with a reference of its own.
fn share(place: usize, from: raw::RenderTargetTable, to: raw::RenderTargetTable) {
    // SAFETY: a place of two whole tables, on the render thread between two
    // draws: each place holds one reference of its target and one of its
    // texture, plain counts, let go as the table's destructor does (0x1628C0).
    unsafe {
        let (from, to) = (from.places().at(place), to.places().at(place));
        let (Some(target), Some(texture)) = (from.target(), from.texture()) else { return };
        let (own_target, own_texture) = (to.target(), to.texture());
        if own_target.map(|own| own.address()) == Some(target.address()) {
            return;
        }
        write(target.references(), read(target.references()).wrapping_add(1));
        write(texture.references(), read(texture.references()).wrapping_add(1));
        to.set_target(Some(target));
        to.set_texture(Some(texture));
        let manager = raw::image::render_resources().manager();
        if let Some(own) = own_texture {
            let left = read(own.references()).wrapping_sub(1);
            write(own.references(), left);
            if left == 0 {
                raw::engine_resource_release(Some(own), manager);
            }
        }
        if let Some(own) = own_target {
            let left = read(own.references()).wrapping_sub(1);
            write(own.references(), left);
            if left == 0 {
                raw::engine_release_render_target(manager, Some(own));
            }
        }
    }
}

/// The gate of the temporal anti-aliasing (push_jittering's at 0x13D388).
pub fn temporal_enabled(_: &Thread) -> bool {
    // SAFETY: the options live as long as the renderer; before they exist
    // there is no frame.
    unsafe { raw::image::render_options_global().options().is_some_and(|options| read(options.antialiasing_method()) == 2) }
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
    /// For another pass that copies the linear depth.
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

/// At `render.streaming_size`: the texture streamer takes `window`'s pixels.
/// The samples of the frame add up to a picture of that size, so a texture
/// needs the detail that has.
pub fn stream_for(ctx: &Context<'_>, window: Size) {
    // SAFETY: the site's ESP is renderer::render's frame; its two copies of
    // the scene's size are read once more, by the pushes that follow.
    unsafe {
        let frame = raw::site::render_streaming_size::frame(ctx).expect("render_size: renderer::render's frame");
        write(frame.scene_width(), window.width);
        write(frame.scene_height(), window.height);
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
