//! A living player is set down elsewhere with the life he has, for a mission's teleport.
//!
//! What a world keeps of where he is and which way he looks is written by the game's own functions, the ones that a spawn and a
//! loaded world use, so every game, a rewound tick and a game that loads the world later agree:
//! - base_player::set_transform (0x2DAB70): his transform (+40Ch), his head's, his yaw (+490h) and pitch (+48Ch).
//! - bullet_character_controller::set_transform (0x7F6D0), as base_player's deserialize does after it (0x2DB922..0x2DB934): the
//!   capsule stands on his feet and the broadphase has its new box.
//!
//! His hit model follows his transform in the same tick's player tick (0x2D942A), as it does after a step. What he was doing with
//! his motion does not go with him: the fall's and the ceiling's speeds end. Nothing else of him is touched: not his health,
//! wounds, items or what he carries.

use super::artefact_hunt::RespawnTick;
use super::world::{read, write_floats};
use crate::raw;

/// A matrix of the physics frame, aligned as the game's own are on its stack.
#[repr(C, align(16))]
struct PhysicsMatrix([f32; 16]);

impl RespawnTick<'_> {
    /// Sets the living player of `place` down with his feet at `feet`, looking level along `yaw`. False, and nothing is done,
    /// if nobody lives there.
    pub fn teleport(&self, place: u8, feet: [f32; 3], yaw: f32) -> bool {
        let Some(player) = self.world().and_then(|world| world.player(place)).filter(|player| player.inserted()) else {
            return false;
        };
        // SAFETY: the live, inserted player of the place, on the simulation's thread in the respawn rule's tick: his
        // transform and his controller are the simulation's to write now.
        unsafe {
            if read(player.this.alive()) == 0 {
                return false;
            }
            let Some(controller) = player.this.controller().and_then(|wrapper| wrapper.controller()) else {
                return false;
            };
            raw::engine_player_set_transform(feet.as_ptr(), Some(player.this), yaw, 0.0);
            let mut matrix = PhysicsMatrix([0.0; 16]);
            raw::engine_to_physics_matrix(player.this.transform(), matrix.0.as_mut_ptr());
            raw::engine_controller_set_transform(matrix.0.as_ptr(), Some(controller));
            write_floats(controller.velocity(), [0.0; 3]);
            write_floats(controller.ceiling_slide(), [0.0; 3]);
            controller.jumping().write(0);
        }
        true
    }
}
