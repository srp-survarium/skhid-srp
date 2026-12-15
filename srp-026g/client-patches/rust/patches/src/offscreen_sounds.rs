//! Patch 394: an off-screen player's gun plays its waiting sounds and effects on time
//! (`docs/notes/weapon-death.md`, "Shots that trail or drop").
//!
//! A weapon's sounds and particle effects wait in its delayed callbacks queue when they come closer
//! on the game clock than their clip's length (another player's shots learned in one frame, a
//! burst's ticks simulated together); weapon::draw drains it every frame (0x244E2F), add only when
//! the weapon makes its next sound. A player the renderer did not see the last frame (behind the
//! listener, a wall, out of the view) is culled: mt_draw calls his held weapon's
//! on_culled_player_draw (0x245250) in place of its draw, which drains nothing. His waiting shots
//! then played one a shot, never caught up, and past 4 waiting the new ones were dropped; the
//! rest of a burst waited for his next shot or for him to come into view (or ended at his death,
//! patch 391). Now the culled weapon's queue is drained as its draw would: at the weapon's last
//! tick. Sound and particles only: nothing a match computes.
#![forbid(unsafe_code)]

use crate::vostok::offscreen_sounds::CulledWeapon;
use crate::vostok::{Context, Flow, NoExit};

/// weapon::on_culled_player_draw's entry: the queue drained as weapon::draw drains it.
pub fn on_culled_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    CulledWeapon::at(ctx).drain();
    Flow::Continue
}
