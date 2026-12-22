//! The mouse look's steps (patch 112, docs/notes/mouse-pitch.md).
//!
//! `player_input_handler::on_mouse_move` (0x240200) turns the yaw by
//! x * pi/180 * s radians, s the yaw's step (the handler's fov factor +94h x
//! the option sensitivity x 0.1), and the look pitch by y * pi/180 * the
//! pitch's step * invert * 3/pi units ([`View`] says what a unit turns). The
//! stock pitch's step is the render window's h / w x s (0x2402E9..0x2402FA,
//! `mouse.pitch_step`); patch 46's death camera turns by its own steps, in
//! radians (`mouse.death_pitch`). The local player's held gun and a poll's
//! moment are read here for the aim and scope sensitivities and the acceleration
//! (docs/notes/mouse-options.md).

use second_sight::View as Sights;

use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::read;
use crate::raw;

/// What a unit of the turn's pitch turns: the first-person view by the look
/// clip (60 degrees a unit while the look pitch is up, 67.5 while it is down:
/// bone Item of on_site_camera_look, scrubbed at (pitch + 1) / 2, 0x2FBF90),
/// or the warmup camera's orbit by a radian (mode 3, process_warmup_mode
/// 0x242200 adds the turn to its yaw and pitch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Up,
    Down,
    Orbit,
}

/// The handler's mode of the warmup camera.
const WARMUP: u32 = 3;

impl View {
    /// The handler's mode and, in the first person, the local player's look
    /// pitch (none: up, the clip's middle).
    fn of(mode: u32, look_pitch: Option<f32>) -> View {
        match (mode, look_pitch) {
            (WARMUP, _) => View::Orbit,
            (_, Some(pitch)) if pitch < 0.0 => View::Down,
            _ => View::Up,
        }
    }
}

/// What a gun's main sight is to the look's multipliers (Call of Duty's
/// split): a scope, whose aimed view replaces the gun's (`hide_weapon_on_aim`,
/// +1808h, +11Ch: add_aimed_rifle_scope_to_scene 0x244BCF hides the gun by
/// it), is high zoom; iron sights and any optic over the gun (every red dot,
/// a x2 one too) are low zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zoom {
    Low,
    High,
}

/// The client weapon the local player holds, alive, as the look reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimedGun {
    /// The aim's progress (+5FCh), the game's float: 0 at the hip, 1 aimed
    /// (update_camera's zoom eases by it, 0x1F350F).
    pub progress: f32,
    /// Its main sight's kind.
    pub zoom: Zoom,
    /// Patch 206's two sights at the user's last tick; none for a gun of
    /// one sight.
    pub sights: Option<Sights>,
}

/// on_mouse_move at its pitch step (`mouse.pitch_step`): the yaw's step the
/// game made, the handler's fov factor, what the pitch turns and the local
/// player's gun, read once; `set` writes the two steps where the replaced
/// lines leave them.
pub struct PitchStep<'a, 'c> {
    ctx: &'a mut Context<'c>,
    horizontal: f32,
    fov_factor: f32,
    view: View,
    gun: Option<AimedGun>,
}

impl<'a, 'c> PitchStep<'a, 'c> {
    pub fn at(ctx: &'a mut Context<'c>) -> Option<PitchStep<'a, 'c>> {
        use raw::site::mouse_pitch_step as site;
        let thread = ctx.thread();
        // SAFETY: the site's ESP is on_mouse_move's frame on the game's
        // thread; its [esp+18h] the handler (the function's ECX, alive for
        // the call), its [esp+28h] the float the game stored at 0x240289;
        // the handler's game world, its game, network client and local
        // player are the game's for the call (patch 46 reads the same chain).
        let (horizontal, fov_factor, view, gun) = unsafe {
            let frame = site::frame(ctx)?;
            let handler = frame.handler()?;
            let player = handler.game_world().and_then(|world| world.game()).and_then(|game| game.network_client())
                .and_then(|client| client.local_player());
            let look_pitch = player.map(|player| *player.look_pitch());
            let gun = player.and_then(|player| aimed_gun(thread, player));
            (*frame.horizontal(), *handler.fov_factor(), View::of(*handler.mode(), look_pitch), gun)
        };
        Some(PitchStep { ctx, horizontal, fov_factor, view, gun })
    }

    /// The gun the local player holds when it is alive and holds one.
    pub fn gun(&self) -> Option<AimedGun> {
        self.gun
    }

    pub fn view(&self) -> View {
        self.view
    }

    /// The yaw's step s: fov factor x option sensitivity x 0.1.
    pub fn horizontal(&self) -> f32 {
        self.horizontal
    }

    /// The handler's fov factor (both axes; 1 unaimed).
    pub fn fov_factor(&self) -> f32 {
        self.fov_factor
    }

    /// The pitch's step before the invert and 3/pi (XMM1), and the yaw's step
    /// (XMM2, the one 0x240349 turns the yaw by), as the replaced lines leave
    /// them; the caller skips them.
    pub fn set(self, pitch: f32, yaw: f32) {
        self.ctx.set_xmm_f32(1, pitch);
        self.ctx.set_xmm_f32(2, yaw);
    }
}

/// `player`'s held client weapon when it is alive and holds one.
///
/// # Safety
/// `player` is the network client's local player, alive for the caller's
/// hook on the game's thread.
unsafe fn aimed_gun(thread: &Thread, player: raw::Player) -> Option<AimedGun> {
    // SAFETY: the caller's live player: its byte and its held item (0 or
    // its active object); the item is read as a client weapon only after
    // its vtable says it is one (update_camera's cast, 0x1F34C5, takes the
    // same class), then its optic (its own, alive with it) and its floats.
    unsafe {
        if read(player.alive()) == 0 {
            return None;
        }
        let held = player.held_item()?;
        if read(held.vtable()) != raw::image::WEAPON_VTABLE {
            return None;
        }
        let weapon = held.weapon();
        let scope = weapon.optics().is_some_and(|optic| read(optic.hide_weapon_on_aim()) != 0);
        Some(AimedGun {
            progress: read(weapon.aim_progress()),
            zoom: if scope { Zoom::High } else { Zoom::Low },
            sights: super::second_sight::sight(thread, weapon),
        })
    }
}

/// A moment of a mouse poll: the performance counter, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PollMoment(f64);

impl PollMoment {
    pub fn now(thread: &Thread) -> PollMoment {
        let frequency = super::clock::frequency(thread).max(1);
        PollMoment(super::clock::counter(thread) as f64 * 1000.0 / frequency as f64)
    }

    /// The milliseconds from `earlier` to this moment.
    pub fn since(self, earlier: PollMoment) -> f64 {
        self.0 - earlier.0
    }

    /// A made-up moment for the patches' unit tests.
    #[cfg(test)]
    pub const fn at(ms: f64) -> PollMoment {
        PollMoment(ms)
    }
}

/// Patch 46's drag asking the pitch's sensitivity (`mouse.death_pitch`):
/// XMM1 holds the option sensitivity it loaded; `locked` leaves the drag its
/// stock step (EAX 0), `split` gives it a sensitivity at 1:1 (EAX 1, XMM1).
pub struct DeathPitch<'a, 'c> {
    ctx: &'a mut Context<'c>,
}

impl<'a, 'c> DeathPitch<'a, 'c> {
    pub fn at(ctx: &'a mut Context<'c>) -> DeathPitch<'a, 'c> {
        DeathPitch { ctx }
    }

    pub fn locked(self) {
        self.ctx.set_reg(Reg::Eax, 0);
    }

    pub fn split(self, sensitivity: f32) {
        self.ctx.set_reg(Reg::Eax, 1);
        self.ctx.set_xmm_f32(1, sensitivity);
    }
}
