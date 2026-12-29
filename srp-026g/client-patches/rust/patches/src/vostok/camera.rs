//! player::update_camera 0x1F3480 at `camera.eye` (sites_026g.tsv): the
//! camera's player, EAX the eye transform the view is given (the player's
//! +44Ch in the first person); and at `camera.viewed`, after the view's
//! update (update_inverted_view 0x2422B0) wrote the camera's transform, the
//! orbit's pivot and eye.

use core::cell::UnsafeCell;

use ragdoll::math::{Quat, Vec3};

use super::context::{Context, Reg};
use super::effect::OwnedEffect;
use super::round_countdown::Play;
use super::world::{GameWorld, Player, PlayerId, floats, read, write_floats};
use crate::raw;

/// The camera's player, and whether the view is given its own eye (the
/// first person).
pub fn eye_player<'t>(ctx: &'t Context<'_>) -> Option<(Player<'t>, bool)> {
    // SAFETY: the context is this site's: the camera's player, alive while
    // update_camera runs on its thread.
    let player = Player::of(ctx, unsafe { raw::site::camera_eye::player(ctx) })?;
    Some((player, ctx.reg(Reg::Eax) == player.eye_address()))
}

/// The eye the view is given at `camera.eye` (EAX's 16 floats, a row-vector
/// 4x4: the player's +44Ch, or the eye an earlier hook gave instead).
pub fn given_eye(ctx: &Context<'_>) -> [f32; 16] {
    // SAFETY: at this site EAX is the transform update_camera hands the
    // view (its +44Ch, or EYE after look_from): 16 floats, alive and not
    // written while the hook runs on the game's render thread.
    unsafe { floats(ctx.reg(Reg::Eax) as usize as *mut f32) }
}

/// The eye the view is given instead, a row-vector 4x4: kept in [`EYE`],
/// which the view reads after the hook (until the next frame's).
pub fn look_from(ctx: &mut Context<'_>, eye: [f32; 16]) {
    // SAFETY: update_camera runs on the game's one render thread (the
    // Context's): the only writer, and the view reads it on that thread.
    unsafe { *EYE.0.get() = eye };
    ctx.set_reg(Reg::Eax, EYE.0.get() as usize as u32);
}

struct Eye(UnsafeCell<[f32; 16]>);

// SAFETY: as look_from: one thread writes and reads it.
unsafe impl Sync for Eye {}

/// The eye given to the view (not 0: the arena's data, beside the crate's
/// other statics).
static EYE: Eye = Eye(UnsafeCell::new([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]));

/// The view just written for the camera's player at `camera.viewed`, a row-vector 4x4 (rows right, up, forward and the
/// place): what camera_director::apply gives on after the site.
pub fn written_view(ctx: &Context<'_>) -> Option<[f32; 16]> {
    // SAFETY: as viewed: the camera's player and its handler, alive while update_camera runs on its thread.
    unsafe {
        let handler = raw::site::camera_viewed::player(ctx)?.camera_handler()?;
        Some(floats(handler.view()))
    }
}

/// Puts `view` in the written view's place.
pub fn write_view(ctx: &mut Context<'_>, view: [f32; 16]) {
    // SAFETY: as written_view; the handler's own run of 16 f32, written by the view's update before the site.
    unsafe {
        if let Some(handler) = raw::site::camera_viewed::player(ctx).and_then(|player| player.camera_handler()) {
            write_floats(handler.view(), view);
        }
    }
}

/// What the mouse has turned since the last call where the turn is not the player's own look: the orbit camera of the
/// handler's warmup mode (3; process_warmup_mode adds the turn to its yaw and pitch and leaves none for the match's
/// input) and a death screen's drag (patch 46). The player's sensitivity and inverted axis are in both already. In
/// radians, to the right and up; both are set back to 0, so each move is told once.
pub fn take_turn(ctx: &Context<'_>) -> Option<(f32, f32)> {
    let drag = raw::image::death_look();
    // SAFETY: the context is this site's: the camera's player and his handler, alive while update_camera runs on its
    // thread; the warmup camera's two f32, and patch 46's two of the image's state page, which its code writes on the
    // game's thread.
    unsafe {
        let handler = raw::site::camera_viewed::player(ctx)?.camera_handler()?;
        let [yaw, pitch] = [handler.warmup_yaw(), handler.warmup_pitch()];
        let turned = (-(yaw.read() + drag.yaw().read()), pitch.read() + drag.pitch().read());
        for angle in [yaw, pitch, drag.yaw(), drag.pitch()] {
            angle.write(0.0);
        }
        Some(turned)
    }
}

/// The player of `set_head_visibility`, at `player.head_visibility`.
pub fn head_owner<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: the context is this site's: ESI the player whose head is asked about, alive for the call.
    Player::of(ctx, unsafe { raw::site::player_head_visibility::player(ctx) })
}

/// Has the head drawn or not, whatever the game asked.
pub fn set_head_shown(ctx: &mut Context<'_>, shown: bool) {
    // SAFETY: as head_owner: the function's own argument on its stack, read just after the site.
    unsafe {
        if let Some(frame) = raw::site::player_head_visibility::frame(ctx) {
            frame.shown().write(u8::from(shown));
        }
    }
}

/// Whether show_profiles_selector is showing the kits, at `hud.profiles_shown` (its argument, in BL).
pub fn shows_kits(ctx: &Context<'_>) -> bool {
    ctx.reg(Reg::Ebx) & 0xFF != 0
}

/// What the camera showed at a frame: the camera's player's place (its
/// simulated transform's, +40Ch, the world coordinates the map projects
/// use) and the view's transform (its handler's +48h, a row-vector 4x4 as
/// update_inverted_view writes it: the rows right, up, forward and the
/// place). In first person (the handler's modes 0 and 4) the view is the
/// eyes' (+44Ch, or patch 76's ragdoll eye). In mode 1 the director shows
/// the world's free camera instead of the player's orbit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraView {
    pub body: [f32; 3],
    pub eye: [f32; 3],
    pub forward: [f32; 3],
}

/// The camera's player at `camera.viewed`.
pub fn viewer<'t>(ctx: &'t Context<'_>) -> Option<Player<'t>> {
    // SAFETY: as viewed: EBX the camera's player, alive while update_camera
    // runs on its thread.
    Player::of(ctx, unsafe { raw::site::camera_viewed::player(ctx) })
}

/// update_camera after the view's update (`camera.viewed`): the view just
/// written for the camera's player.
pub fn viewed(ctx: &Context<'_>) -> Option<CameraView> {
    // SAFETY: the context is this site's: EBX the camera's player (update_
    // camera returned earlier for any other), alive while update_camera runs
    // on its thread; its handler is the one whose view the call before the
    // site wrote (+48h, 16 floats), its transform 16 floats too.
    unsafe {
        let player = raw::site::camera_viewed::player(ctx)?;
        let handler = player.camera_handler()?;
        let body: [f32; 16] = floats(player.transform());
        let view: [f32; 16] = if read(handler.mode()) == FREE {
            let world = player.game_world()?;
            let free = world.free_camera()?;
            if world.director()?.current()?.address() != free.address() {
                return None;
            }
            floats(free.camera().view())
        } else {
            floats(handler.view())
        };
        Some(CameraView {
            body: [body[12], body[13], body[14]],
            eye: [view[12], view[13], view[14]],
            forward: [view[8], view[9], view[10]],
        })
    }
}

/// The camera a scene is drawn from this frame, at `camera.apply`
/// (base_game_scene::apply_camera's start, EDX its camera_director): the
/// director's transform and projection, which apply_camera copies into the
/// scene once the hook returns.
pub struct Director<'t> {
    this: raw::CameraDirector,
    _thread: &'t super::Thread,
}

impl<'t> Director<'t> {
    pub fn at_apply(ctx: &'t Context<'_>) -> Option<Director<'t>> {
        // SAFETY: the context is this site's: EDX the director apply_camera
        // copies from, alive while it runs on the game's thread.
        let this = unsafe { raw::site::camera_apply::director(ctx) }?;
        Some(Director { this, _thread: ctx.thread() })
    }

    /// Camera to world, with the right, up and forward axes and the eye in its rows.
    pub fn view(&self) -> [f32; 16] {
        // SAFETY: the live director's view, copied by apply_camera immediately after the hook.
        unsafe { floats(self.this.view()) }
    }

    /// The projection the game gave it, a row-vector 4x4.
    pub fn projection(&self) -> [f32; 16] {
        // SAFETY: the director's 16 floats at +44h, alive for the hook.
        unsafe { floats(self.this.projection()) }
    }

    /// The scene is drawn from `view` (the camera's transform: the rows
    /// right, up, forward and its place) with `projection` this frame.
    pub fn look(&mut self, view: [f32; 16], projection: [f32; 16]) {
        // SAFETY: the director's two runs of 16 floats, which only this
        // thread writes while apply_camera runs; it reads them after us.
        unsafe {
            write_floats(self.this.view(), view);
            write_floats(self.this.projection(), projection);
        }
    }
}

/// Only third-person and warmup use the handler's orbit. 0 and 4 use
/// the eyes (0x1F34A3, 0x2422CE), 1 a different camera altogether.
const ORBIT_MODES: [u32; 2] = [2, 3];

/// Camera modes that look from a player's eyes (camera_handler::update_camera,
/// 0x2422CE): 0 the first person, 4 a spectator. Every other mode (3 the
/// warmup before the start) orbits a pivot.
const EYES_MODES: [u32; 2] = [0, 4];

impl Player<'_> {
    /// Its picture is a magnified scope's: the weapon it holds is in the scope's view and its optic takes the
    /// gun's body out of the scene (a red dot or a holographic sight leaves it in).
    pub fn looks_through_a_scope(&self) -> bool {
        // SAFETY: the player is alive for the hook; the held item read as a client weapon only after its vtable
        // says so, its optic lives with it.
        unsafe {
            self.alive()
                && self.this.held_item().is_some_and(|held| {
                    read(held.vtable()) == raw::image::WEAPON_VTABLE
                        && read(held.weapon().scope_view()) != 0
                        && held.weapon().optics().is_some_and(|optics| read(optics.hide_weapon_on_aim()) != 0)
                })
        }
    }

    /// It is seen aiming: it lives, the camera on it looks through its eyes and the weapon it holds is aimed. The
    /// same rule as Research's `aiming` (research_arena/src/lib.rs).
    pub fn aims_through_the_eyes(&self) -> bool {
        // SAFETY: the player is alive for the hook; its input handler's mode, and the held item read as a client
        // weapon only after its vtable says so.
        unsafe {
            self.alive()
                && self.this.camera_handler().is_some_and(|handler| EYES_MODES.contains(&read(handler.mode())))
                && self.this.held_item().is_some_and(|held| {
                    read(held.vtable()) == raw::image::WEAPON_VTABLE && read(held.weapon().aimed()) != 0
                })
        }
    }
}

/// The orbit camera at `camera.viewed`: update_inverted_view has turned the
/// view about the pivot (the player's place raised 1.4 m along its up) and
/// put the eye `distance` (+354h) out along the view's back and a fifth of
/// that to its right. Nothing of it tests the level; camera_director::apply
/// (0x1F365D) gives the view on after the site.
pub struct Orbit<'t> {
    player: Player<'t>,
    view: raw::PlayerInputHandler,
    pivot: Vec3,
}

impl<'t> Orbit<'t> {
    /// The orbit of this frame's camera; None in the eyes' modes (where the
    /// frame's pivot was not written).
    pub fn at(ctx: &'t Context<'_>) -> Option<Orbit<'t>> {
        // SAFETY: the context is this site's: EBX the camera's player, alive
        // while update_camera runs on the game's thread; its input handler
        // is what update_camera gave the view's update (0x1F3643).
        let player = Player::of(ctx, unsafe { raw::site::camera_viewed::player(ctx) })?;
        // SAFETY: as above.
        let view = unsafe { player.this.camera_handler() }?;
        // SAFETY: the handler's own field, read by update_camera this frame.
        if !ORBIT_MODES.contains(&unsafe { *view.mode() }) {
            return None;
        }
        // SAFETY: the site's frame, update_camera's own; in the orbit modes
        // its pivot was written before the view's update (0x1F3609).
        let pivot: [f32; 16] = unsafe { floats(raw::site::camera_viewed::frame(ctx)?.pivot()) };
        Some(Orbit { player, view, pivot: place(&pivot) })
    }

    /// The camera's player.
    pub fn player(&self) -> &Player<'t> {
        &self.player
    }

    /// The point the camera turns about.
    pub fn pivot(&self) -> Vec3 {
        self.pivot
    }

    /// The camera's transform, as the view's update wrote it.
    fn view(&self) -> [f32; 16] {
        // SAFETY: the handler's own run of 16 f32, written by the view's
        // update before the site; read and written on the game's thread.
        unsafe { floats(self.view.view()) }
    }

    /// Where the eye is.
    pub fn eye(&self) -> Vec3 {
        place(&self.view())
    }

    /// Turns the orbit `angle` rad about the level's up, from this frame on:
    /// this frame's view about the pivot, and the handler's warmup yaw
    /// (+34Ch, which process_warmup_mode adds the drag to), so the next
    /// frames the game's own orbit is there and the drag goes on from it.
    pub fn turn_about_up(&mut self, angle: f32) {
        let q = Quat::from_axis_angle(Vec3::Y, angle);
        let mut v = self.view();
        for row in [0, 4, 8] {
            let axis = q.rotate(Vec3::new(v[row], v[row + 1], v[row + 2]));
            v[row..row + 3].copy_from_slice(&[axis.x, axis.y, axis.z]);
        }
        let eye = self.pivot + q.rotate(place(&v) - self.pivot);
        v[12..15].copy_from_slice(&[eye.x, eye.y, eye.z]);
        // SAFETY: as view; the yaw is the handler's own f32, read by the
        // view's next update on this thread (rotY(yaw): +d turns it -d).
        unsafe {
            write_floats(self.view.view(), v);
            *self.view.warmup_yaw() -= angle;
        }
    }

    /// Puts the eye at `eye`, the view's turn kept; the view the director
    /// gives on is this one.
    pub fn set_eye(&mut self, eye: Vec3) {
        let mut v = self.view();
        v[12..15].copy_from_slice(&[eye.x, eye.y, eye.z]);
        // SAFETY: as view.
        unsafe { write_floats(self.view.view(), v) }
    }
}

/// A row-vector 4x4's place (its row 3).
fn place(m: &[f32; 16]) -> Vec3 {
    Vec3::new(m[12], m[13], m[14])
}

/// The camera a frame was drawn with, as stage_postprocess::execute holds it
/// at its end (`postprocess.view_kept`, the render thread's): the renderer
/// context's eye (world), its view's forward (world) and its projection's
/// third row's x and y, the temporal anti-aliasing jitter in clip units (0
/// without it; push_jittering 0x1BE4A0 sets the jittered projection for the
/// frame's draw).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub eye: [f32; 3],
    pub forward: [f32; 3],
    pub jitter: [f32; 2],
}

/// The frame's camera at `postprocess.view_kept`.
pub fn drawn(ctx: &Context<'_>) -> Option<Drawn> {
    // SAFETY: the context is this site's: ESI the renderer context the
    // post-process stage draws with, alive for the renderer's life, its eye,
    // view and projection written for this frame on this thread.
    let (eye, view, projection): ([f32; 3], [f32; 16], [f32; 16]) = unsafe {
        let context = raw::site::postprocess_view_kept::context(ctx)?;
        (floats(context.eye()), floats(context.view()), floats(context.projection()))
    };
    Some(Drawn { eye, forward: [view[2], view[6], view[10]], jitter: [projection[8], projection[9]] })
}

/// Only clear input being built. The previous action mask (+344h) must
/// survive so game_world::tick sends a release if e.g. fire was held.
///
/// # Safety
/// The camera transition owns this live input handler for the current tick.
pub(super) unsafe fn clear_camera_input(handler: raw::PlayerInputHandler) {
    // SAFETY: the handler's three pending fields, owned by this thread.
    unsafe {
        handler.turn().write(0);
        handler.actions().write(0);
        handler.wheel().write(0.0);
    }
}

const FREE: u32 = 1;

/// The two views between which demorecord can switch. The game keeps
/// ownership of warmup, spectators and any intervening native switch.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum View {
    Player(PlayerId),
    Flying(PlayerId),
}

/// The world's own cameras, borrowed for just this hook. The input list
/// can be changed here after dispatch, never from a keyboard callback.
pub(crate) struct Cameras<'t> {
    world: raw::GameWorld,
    time: u32,
    handler: raw::PlayerInputHandler,
    director: raw::CameraDirector,
    free: raw::FreeFlyCamera,
    view: View,
    thread: &'t super::Thread,
}

impl<'t> Cameras<'t> {
    pub(crate) fn at_tick(ctx: &'t Context<'_>) -> Option<Self> {
        // SAFETY: EBX is the world executing game_world::tick on its thread.
        let world = unsafe { raw::site::demorecord_tick::world(ctx) }?;
        Self::of(world, ctx.thread())
    }

    /// The current match, when a new set of options or a close arrives.
    pub(crate) fn current(thread: &'t super::Thread) -> Option<Self> {
        // SAFETY: the engine and its game's embedded world live for the run.
        let world = unsafe { raw::image::engine_world().world()?.game()?.world() };
        Self::of(world, thread)
    }

    fn of(world: raw::GameWorld, thread: &'t super::Thread) -> Option<Self> {
        // SAFETY: both callers have the game's live world.
        if unsafe { read(world.active()) == 0 || world.pvp_match().is_none() } {
            return None;
        }
        let client = GameWorld::of(world, thread).network_client()?;
        // SAFETY: the live client's first word, common to matches and replays.
        if unsafe { read(client.this.vtable()) } != raw::image::NETWORK_CLIENT_VTABLE {
            return None;
        }
        let local = client.local_player()?;
        // SAFETY: the active world holds its two cameras and director for
        // this tick. Match the handler against the local player's own.
        let (handler, director, free, attached) = unsafe {
            (world.player_input()?, world.director()?, world.free_camera()?, local.this.camera_handler()?)
        };
        if handler.address() != attached.address() {
            return None;
        }
        // SAFETY: the director and handler above, read before any switch.
        let (current, mode, player_camera) = unsafe {
            (director.current()?.address(), read(handler.mode()), handler.camera().address())
        };
        let view = match mode {
            0 if current == player_camera && local.alive() => {
                // SAFETY: the live local player's simulation world.
                if unsafe { Play::of(local.this.world_core()?) } != Play::InProcess {
                    return None;
                }
                View::Player(local.id())
            }
            FREE if current == free.address() => View::Flying(local.id()),
            _ => return None,
        };
        // SAFETY: the live world's game owns the clock used by free_fly_camera::tick.
        let time = unsafe { read(world.game()?.camera_time()) };
        Some(Self { world, time, handler, director, free, view, thread })
    }

    pub(crate) fn view(&self) -> View {
        self.view
    }

    /// Camera clock in milliseconds. Use elapsed times across a wrap.
    pub(crate) fn time(&self) -> u32 {
        self.time
    }

    /// The free camera has already processed its input for this frame.
    pub(crate) fn transform(&self) -> [f32; 16] {
        // SAFETY: this tick owns the live camera's 4x4 view.
        unsafe { floats(self.free.camera().view()) }
    }

    pub(crate) fn play_frame(&mut self, view: [f32; 16]) {
        if matches!(self.view, View::Flying(_)) {
            // SAFETY: after input dispatch and before the director reads the
            // free camera, on its own thread. The player's eye is separate.
            unsafe { write_floats(self.free.camera().view(), view) };
        }
    }

    pub(crate) fn detach(&mut self) {
        if let View::Player(owner) = self.view {
            // SAFETY: the live local player's handler belongs to this world.
            // Skip the native presenter's player detach at 0x1F82D4. Our
            // character stays in the match while the free camera is active.
            unsafe {
                clear_camera_input(self.handler);
                self.handler.mode_changed().write(1);
                self.handler.mode().write(FREE);
                raw::engine_switch_to_camera(Some(self.director), Some(self.free.camera()));
            }
            // SAFETY: both are the world's live 4x4 transforms. on_activate
            // flattens the up vector, skewing a pitched view until movement.
            // Keep the exact eye until the first native flight step.
            unsafe { write_floats(self.free.camera().view(), floats::<16>(self.director.view())) };
            // on_activate empties this camera's effect list. Follow the rest
            // of switch_to_free_fly_camera (0x1F82DA) to start the project's
            // lighting on it. on_deactivate stops it on any camera switch.
            // SAFETY: the live world holds this emitter, listener and
            // camera throughout the tick. The view has just changed once.
            unsafe {
                if let Some(track) = self.world.camera_track() {
                    OwnedEffect::play_camera_track(
                        self.thread,
                        track,
                        self.free.track_player(),
                        self.time,
                        self.world.camera_listener(),
                    );
                }
            }
            self.view = View::Flying(owner);
        }
    }

    pub(crate) fn restore(self, pilot: PlayerId) {
        if self.view == View::Flying(pilot) {
            // SAFETY: still our local player and free camera. The stock
            // switch resets mode and transfers input back to this handler.
            unsafe {
                clear_camera_input(self.handler);
                raw::engine_switch_to_player_camera(Some(self.world), 1);
            }
        }
    }
}

/// Flight reads physical scan codes. A toggle binding (or an unbound
/// key, for which the binder leaves its out parameter untouched) must
/// still move continuously while held.
pub(crate) fn hold_flight_key(ctx: &mut Context<'_>) {
    // SAFETY: the free camera's key callback's own local, live until the
    // tests at 0x249545 and 0x249573 immediately after this hook.
    if let Some(frame) = unsafe { raw::site::demorecord_binding::frame(ctx) } {
        // SAFETY: the callback owns this u32 out parameter on its stack.
        unsafe { frame.toggle().write(0) };
    }
}
