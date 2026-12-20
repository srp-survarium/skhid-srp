//! Patch 420's views (frame_warp.rs; docs/notes/frame-warp.md, "Turn at the
//! present stage"): its sites written at the process's start; what a frame
//! is drawn from, read once at game::tick's draw on the logic thread into a
//! [`FrameView`]; the screen image's constant and depth on the render thread.

use core::ffi::CStr;
use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, Ordering};

use super::mouse::View;
use super::raw_mouse::{MatchCursor, MatchView};
use super::render_size::DepthTexture;
use super::world::{Playback, playback_of, read};
use super::{Context, InstallRefused, Thread};
use crate::frame_warp::homography::Projection;
use crate::frame_warp::look::{Climb, Factors, Invert, Look};
use crate::frame_warp::{Fixed, FrameView, Sight};
use crate::mouse_pitch::Pitch;
use crate::mouse_stream::Mark;
use crate::raw;

static STARTED: AtomicBool = AtomicBool::new(false);

/// Why [`start`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    NotTheStart,
    Site(InstallRefused),
}

/// Whether `ctx` is memory.arenas_ready at the process's start (engine
/// world's allocate_region), where only the main thread runs the game's code.
pub fn at_start(ctx: &Context<'_>) -> bool {
    super::memory_profile::at_start(ctx)
}

/// Writes patch 420's sites (`frame_warp.toml`'s hooks installed on demand:
/// game.draw, screen_image.constructed, screen.warp, renderer.present_kept),
/// at memory.arenas_ready's start alone, once: only the main thread runs the
/// game's code there and no renderer is made yet, so no thread runs the sites
/// while they are written. Not called, the exe keeps the game's bytes there.
pub fn start(ctx: &Context<'_>) -> Result<(), StartRefused> {
    if !at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(StartRefused::NotTheStart);
    }
    let sites = super::frame_warp_on_demand();
    // SAFETY: checked above: inside allocate_region at the start, the main
    // thread alone runs the game's code until the jumps are written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(StartRefused::Site)?;
    unlocked.write();
    Ok(())
}

/// game::tick about to draw the frame's scene (`game.draw`): the game, on the
/// logic thread, its tick's input read and its world's step and camera done.
pub struct Draw<'t> {
    game: raw::Game,
    thread: &'t Thread,
}

/// The held item's look, by its vtable's look methods.
enum Held {
    /// weapon_core's: the recoil's climb in the view.
    Weapon,
    /// active_object's: the look pitch alone.
    Plain,
}

impl<'t> Draw<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<Draw<'t>> {
        // SAFETY: the context is this site's: EBX game::tick's game, the
        // image's static game object.
        let game = unsafe { raw::site::game_draw::game(ctx) }?;
        Some(Draw { game, thread: ctx.thread() })
    }

    /// The engine world's frames ticked (+2ECh): this tick makes the next.
    pub fn frames_ticked(&self) -> Option<u32> {
        // SAFETY: the engine world's global, set before engine_world::logic
        // runs (0x1881A) and cleared after; game::tick runs inside its tick
        // on this thread, the frame id's one writer (logic_tick adds one
        // after game::tick returns, 0x1A104).
        unsafe { raw::image::engine_world().world().map(|world| read(world.logic_frame_id())) }
    }

    /// What the frame is drawn from: the local player's look after the
    /// frame's step, the factors the next poll turns its counts by, the
    /// scene's projection; or why it is not turned. `mark` is the stream's
    /// mark the frame's poll read up to (`raw_mouse::polled_to`).
    pub fn view(&self, mark: Option<Mark>) -> FrameView {
        match self.sight(mark) {
            Ok(sight) => FrameView::Turnable(sight),
            Err(why) => FrameView::Fixed(why),
        }
    }

    fn sight(&self, mark: Option<Mark>) -> Result<Sight, Fixed> {
        // SAFETY: the game world is inside the game (+18h), a static object;
        // its active byte (+D4h) and handler pointer this thread's game::tick
        // writes (base_game_scene::on_activate, game_world::on_deactivate,
        // the camera switches all run in its tick).
        let (world, active, handler) = unsafe {
            let world = self.game.world();
            (world, read(world.active()), world.player_input())
        };
        if active == 0 {
            return Err(Fixed::NotInMatch);
        }
        // SAFETY: the game's network client, made with the game and alive
        // while it runs; its vtable says which kind it is.
        let client = unsafe { self.game.network_client() }.ok_or(Fixed::NotInMatch)?;
        if playback_of(client) == Playback::Replay {
            return Err(Fixed::Replay);
        }
        let handler = handler.ok_or(Fixed::NotFirstPerson)?;
        // SAFETY: the world's input handler (made with the world, never
        // freed while it is); its mode and the camera's zoom this thread
        // writes (the switches, update_camera 0x1F351B in the world's tick).
        let (mode, fov_factor) = unsafe { (read(handler.mode()), read(handler.fov_factor())) };
        if mode != FIRST_PERSON {
            return Err(Fixed::NotFirstPerson);
        }
        // SAFETY: a live client's local player (+4), its state the world's
        // step writes on this thread; the step has returned.
        let player = unsafe { client.local_player() }.ok_or(Fixed::NoPlayer)?;
        // SAFETY: as above, the player's own fields.
        let (alive, camera, yaw, pitch, item) = unsafe {
            (read(player.alive()), player.camera_handler(), read(player.yaw()), read(player.look_pitch()), player.held_item())
        };
        if alive == 0 {
            return Err(Fixed::Dead);
        }
        if camera.map(raw::PlayerInputHandler::address) != Some(handler.address()) {
            return Err(Fixed::NotOnPlayer);
        }
        if MatchView::now(self.thread).cursor() == MatchCursor::Shown {
            return Err(Fixed::Cursor);
        }
        // SAFETY: the image's console byte, written by the console on this
        // thread or the main one; a byte read whole.
        if unsafe { read(raw::image::foreground_flags().foreground_pass()) } == 0 {
            return Err(Fixed::NoForeground);
        }
        let item = item.ok_or(Fixed::HeldItem)?;
        // aimed through an optic too (its glass: frame_warp::glass)
        let climb = climb_of(item).ok_or(Fixed::HeldItem)?;
        // SAFETY: the world's own 16 floats (+4Ch), which apply_camera
        // copied in this thread's world tick (or an earlier frame's).
        let projection: [f32; 16] = unsafe { super::world::floats(world.camera_projection()) };
        let projection = Projection::of_scales(projection[0], projection[5]).ok_or(Fixed::Projection)?;
        let factors = factors_of(self.thread, fov_factor, mode, pitch);
        let mark = mark.ok_or(Fixed::NoStream)?;
        Ok(Sight { mark, look: Look { yaw, pitch, climb }, factors, projection })
    }
}

/// What on_mouse_move turns a poll's counts by: the handler's fov factor and
/// mode, the look pitch's side, the image's console values it reads at each
/// poll, patch 112's pitch.
pub(super) fn factors_of(thread: &Thread, fov_factor: f32, mode: u32, pitch: f32) -> Factors {
    // SAFETY: the image's console values on_mouse_move reads at each poll.
    let (sensitivity, invert) =
        unsafe { (read(raw::image::mouse_sensitivity().value()), read(raw::image::input_flags().mouse_invertion())) };
    Factors {
        sensitivity,
        fov_factor,
        invert: if invert != 0 { Invert::On } else { Invert::Off },
        pitch: Pitch::now(thread),
        view: View::of(mode, Some(pitch)),
    }
}

/// The recoil's climb a held item's look methods add to the view
/// (weapon_core's: the calculator's; active_object's: none); None for an
/// item of other look methods.
pub(super) fn climb_of(item: raw::Item) -> Option<Climb> {
    Some(match held(item)? {
        Held::Plain => Climb::Rested(0.0),
        Held::Weapon => {
            // SAFETY: weapon_core's recoil calculator (+468h): its last shot
            // (+470h) and its three kicks (+474h, the climb +478h, +47Ch),
            // apply_look_pitch's and look_pitch's reads.
            let (last_shot, climb) = unsafe {
                let recoil = item.weapon().recoil_calculator();
                (read(recoil.last_shot()), read(recoil.recoil().add(1)))
            };
            if last_shot == NO_SHOT { Climb::Rested(climb) } else { Climb::Kicked(climb) }
        }
    })
}

/// The handler's first-person mode.
const FIRST_PERSON: u32 = 0;

/// The recoil calculator's last shot with none since its reset (-1).
const NO_SHOT: u32 = u32::MAX;

/// What a held item's look methods are; None for others.
fn held(item: raw::Item) -> Option<Held> {
    // SAFETY: a player's held item, alive while it is held (the step that
    // could drop it has returned); its vtable in the image's read-only data.
    let methods = unsafe { item.active_methods()? };
    // SAFETY: as above: two words of the vtable.
    let slots = unsafe { (read(methods.look_pitch()), read(methods.apply_look_pitch())) };
    match slots {
        (raw::image::WEAPON_CORE_LOOK_PITCH, raw::image::WEAPON_CORE_APPLY_LOOK_PITCH) => Some(Held::Weapon),
        (raw::image::ACTIVE_OBJECT_LOOK_PITCH, raw::image::ACTIVE_OBJECT_APPLY_LOOK_PITCH) => Some(Held::Plain),
        _ => None,
    }
}

const HOST_NAME: &CStr = c"srp_frame_warp";
const DEPTH_NAME: &CStr = c"t_srp_frame_depth";
const WORLD_NAME: &CStr = c"t_srp_frame_world";

/// The constant host of `srp_frame_warp` (present.ps's float3x4).
#[derive(Clone, Copy)]
pub struct Host(raw::ConstantHost);

// SAFETY: a constant host lives as long as the backend that made it, the
// process; only its address crosses from the renderer's constructor's thread
// to the render thread, which alone writes through it (set_ps_constant).
unsafe impl Send for Host {}

/// At `screen_image.constructed`: the host registered as the game registers
/// its own (the backend returns the one a program's parse made, or makes it
/// for the parse to find). None without a backend.
pub fn register_host(_: &Context<'_>) -> Option<Host> {
    super::render_stage::register_host(HOST_NAME).map(Host)
}

/// The depth the frame's scene drew into.
#[derive(Clone, Copy)]
pub enum SceneDepth {
    /// The render output's depth-stencil (the scene at the output's size).
    Output,
    /// The scene's own (`hud_options`: render scale's at 125 and 150 %, the
    /// margin's frame at any scale).
    Own(DepthTexture),
}

/// The screen image's draw with its program bound (`screen.warp`).
pub struct Screen<'hook> {
    backend: raw::Backend,
    /// The frame's finished picture the stage draws (rt 52's texture).
    picture: Option<raw::ResTexture>,
    _hook: PhantomData<&'hook Context<'hook>>,
}

/// Whether the screen image's program took the depth by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Taken,
    /// The program has no `t_srp_frame_depth` (a present.ps without the
    /// warp: render-scale@3 or older), or the frame has no depth texture.
    NotTaken,
}

impl<'hook> Screen<'hook> {
    pub fn at(ctx: &'hook Context<'_>) -> Option<Screen<'hook>> {
        // SAFETY: the context is this site's: EAX the backend's global.
        let backend = unsafe { raw::site::screen_warp::backend(ctx) }?;
        // SAFETY: the site's EBP is stage_screen_image::execute's frame, its
        // argument the texture it draws, a reference of it held by
        // renderer::present for the stage's length.
        let picture = unsafe { raw::site::screen_warp::frame(ctx).and_then(|frame| frame.texture()) };
        Some(Screen { backend, picture, _hook: PhantomData })
    }

    /// The frame's finished picture (the frame layers keep a copy).
    pub(in crate::vostok) fn picture(&self) -> Option<raw::ResTexture> {
        self.picture
    }

    /// The render output the frame presents to.
    pub(in crate::vostok) fn output(&self) -> Option<raw::ResRenderOutput> {
        // SAFETY: the backend's render output (+29A0h), the frame's, set by
        // setup_render_output_window at the frame's start.
        unsafe { self.backend.render_output() }
    }

    /// The scene's depth as the engine's texture.
    pub(in crate::vostok) fn depth_texture(&self, depth: SceneDepth) -> Option<raw::ResTexture> {
        match depth {
            // SAFETY: the backend's render output (the frame's), its depth
            // res_texture (+D8h) as stage_gbuffer reads it (0x177CEE).
            SceneDepth::Output => unsafe { self.backend.render_output().and_then(|output| output.depth_texture()) },
            SceneDepth::Own(texture) => Some(texture.res_texture()),
        }
    }

    /// The warp's matrix (`Warp::constant`'s twelve floats) for the program.
    pub fn set_warp(&self, host: Host, rows: &[f32; 12]) {
        // SAFETY: set_ps_constant (0x132A90) on the render thread with the
        // screen image's program applied (0x1BD3CA): it copies the host's
        // size (48 bytes, the float3x4) from our twelve floats, and writes
        // nothing when the host is not in the bound program.
        unsafe { raw::engine_set_ps_constant(Some(host.0), Some(self.backend), rows.as_ptr()) };
    }

    /// The scene's depth as `t_srp_frame_depth`, as the stage sets t_base
    /// next (0x1BD3E5..0x1BD3EE): by name in the bound program's textures,
    /// their dirty byte set when it changed. Neither depth is a target of
    /// this pass's flush (+299Ch cleared at 0x1BD3B5), so its view binds.
    pub fn bind_depth(&self, depth: SceneDepth) -> Bound {
        let Some(texture) = self.depth_texture(depth) else { return Bound::NotTaken };
        // SAFETY: the backend's pixel textures (+1720h) on the render thread,
        // a name of ours and a texture alive for the frame (the output's, or
        // render scale's held by its owner); ps_texture_set (0x3D6960)
        // answers 1 when it changed the program's slot of that name.
        let changed = unsafe {
            raw::engine_ps_texture_set(Some(self.backend.ps_textures()), DEPTH_NAME.as_ptr().cast(), Some(texture))
        };
        if changed == 0 {
            return Bound::NotTaken;
        }
        // SAFETY: the backend's dirty byte of the pixel textures, the render
        // thread's (0x1BD3EE writes it so after t_base's set).
        unsafe { self.backend.ps_textures_changed().write(1) };
        Bound::Taken
    }

    /// The frame's world picture (the gun layer's, a set's world layer) as
    /// `t_srp_frame_world`, as the depth is bound. The layer is no target of
    /// this pass's flush (the screen image draws into the back buffer), so
    /// its view binds.
    ///
    /// ps_texture_set answers 0 for a name the program's reflection lacks
    /// (set_overwrite walks the hardware shader's descriptors by name,
    /// 0x3D6979..0x3D6A01) and for a texture its slot already holds; the
    /// stage's apply_pass (0x1BD3CA) puts the handler back on the program's
    /// own list each frame, whose slot of this name is empty, so a 0 here is
    /// a present.ps without the name: render-scale@5 or older.
    pub fn bind_world(&self, world: &super::frame_layers::WorldLayer) -> WorldBound {
        let Some(texture) = world.texture() else { return WorldBound::NoTexture };
        // SAFETY: as bind_depth: the backend's pixel textures on the render
        // thread, a name of ours, a texture alive for the frame (a target the
        // layers hold).
        let changed = unsafe {
            raw::engine_ps_texture_set(Some(self.backend.ps_textures()), WORLD_NAME.as_ptr().cast(), Some(texture))
        };
        if changed == 0 {
            return WorldBound::Undeclared;
        }
        // SAFETY: as bind_depth.
        unsafe { self.backend.ps_textures_changed().write(1) };
        WorldBound::Taken
    }
}

/// What became of the world picture at the screen image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldBound {
    Taken,
    /// The screen image's present.ps declares no `t_srp_frame_world` (the
    /// pack is render-scale@5 or older).
    Undeclared,
    /// The layer has no texture (the engine made none).
    NoTexture,
}
