//! A living player's body is put somewhere by a mission: set down elsewhere for a teleport, or moved a few centimetres
//! onto the exact place of a motion.
//!
//! What a world keeps of where he is and which way he looks is written by the game's own functions, the ones that a spawn and a
//! loaded world use, so every game, a rewound tick and a game that loads the world later agree:
//! - base_player::set_transform (0x2DAB70): his transform (+40Ch), his head's, his yaw (+490h) and pitch (+48Ch).
//! - bullet_character_controller::set_transform (0x7F6D0), as base_player's deserialize does after it (0x2DB922..0x2DB934): the
//!   capsule stands on his feet and the broadphase has its new box.
//!
//! His hit model follows his transform in the same tick's player tick (0x2D942A), as it does after a step. What he was doing with
//! his motion does not go with a man who is teleported: the fall's and the ceiling's speeds end. Nothing else of him is touched:
//! not his health, wounds, items or what he carries.

use super::artefact_hunt::RespawnTick;
use super::world::{Player, floats, read, write_floats};
use crate::raw;

/// A matrix of the physics frame, aligned as the game's own are on its stack.
#[repr(C, align(16))]
struct PhysicsMatrix([f32; 16]);

/// Where a body stands and looks.
#[derive(Clone, Copy)]
pub struct Footing {
    pub feet: [f32; 3],
    pub yaw: f32,
}

impl RespawnTick<'_> {
    /// Sets the living player of `place` down with his feet at `feet`, looking level along `yaw`. False, and nothing is done,
    /// if nobody lives there.
    pub fn teleport(&self, place: u8, feet: [f32; 3], yaw: f32) -> bool {
        let Some(player) = self.living(place) else { return false };
        // SAFETY: a living player with his controller, on the simulation's thread in the respawn rule's tick.
        unsafe {
            let Some(controller) = player.this.controller().and_then(|wrapper| wrapper.controller()) else {
                return false;
            };
            stand(&player, Footing { feet, yaw }, 0.0);
            write_floats(controller.velocity(), [0.0; 3]);
            write_floats(controller.ceiling_slide(), [0.0; 3]);
            controller.jumping().write(0);
        }
        true
    }

    /// Moves the living player of `place` to where `step` says from where he is, if it says so. `step` is also given the
    /// length of this tick in milliseconds. His look up or down and his motion stay.
    pub fn nudge(&self, place: u8, step: impl FnOnce(Footing, u32) -> Option<Footing>) {
        let Some((player, length)) = self.living(place).zip(self.world().map(|world| world.tick_ms())) else { return };
        // SAFETY: a living player, on the simulation's thread in the respawn rule's tick.
        unsafe {
            let here = Footing { feet: floats(player.this.feet()), yaw: read(player.this.yaw()) };
            if let Some(there) = step(here, length) {
                let pitch = read(player.this.pitch());
                stand(&player, there, pitch);
            }
        }
    }

    /// The player of `place` if he is in the match and alive, with a body in the physics world.
    fn living(&self, place: u8) -> Option<Player<'_>> {
        let player = self.world()?.player(place).filter(|player| player.inserted() && player.alive())?;
        // SAFETY: the live, inserted player of the place.
        let has_body = unsafe { player.this.controller().and_then(|wrapper| wrapper.controller()) }.is_some();
        has_body.then_some(player)
    }
}

/// # Safety
/// `player` is alive with a controller, and this is the simulation's thread in a tick's rules: his transform and his
/// controller are the simulation's to write now.
unsafe fn stand(player: &Player<'_>, Footing { feet, yaw }: Footing, pitch: f32) {
    unsafe {
        let Some(controller) = player.this.controller().and_then(|wrapper| wrapper.controller()) else { return };
        raw::engine_player_set_transform(feet.as_ptr(), Some(player.this), yaw, pitch);
        let mut matrix = PhysicsMatrix([0.0; 16]);
        raw::engine_to_physics_matrix(player.this.transform(), matrix.0.as_mut_ptr());
        raw::engine_controller_set_transform(matrix.0.as_ptr(), Some(controller));
        // Keep the animation tree's root transform in sync with the teleported body so
        // base_player::set_physics_controller_walk_vector (0x2D9060) does not walk the player
        // back toward `from` or restore the stale yaw on the same tick.
        raw::engine_animation_set_object_transform(
            player.this.animation() as *mut core::ffi::c_void,
            player.this.transform(),
            Some(player.this),
        );
        player.this.need_to_select_animations().write(1);
        crate::observer_turn::clear_for(player);
    }
}
