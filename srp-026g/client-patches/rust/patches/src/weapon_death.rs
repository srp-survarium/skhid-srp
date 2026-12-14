//! Patch 391: a weapon's sounds and effects still waiting when its holder dies end there
//! (`docs/notes/weapon-death.md`).
//!
//! The stray shot at a death or a respawn: a gun's shot sound waits in the weapon's
//! delayed_callbacks_queue when shots come closer than its fire clip's length on the game
//! clock (a burst learned late, a fire rate at the clip's own), chained a clip's length
//! after the one before; the queue drains only where the weapon is drawn or gets a new
//! sound. A player killed while firing kept those shots: they played from his corpse, and
//! what was left when the corpse stopped being drawn played in his next life, where his
//! weapon was drawn again or fired again: at his new place, up to seconds after.
//!
//! The weapon's own death handler (weapon::on_player_death, which already stops its looping
//! particle effect) now ends them too, as ~weapon does: destroyed, none played. Its fx
//! history (the rollbacks' duplicate check) is kept, so a rollback across the death does not
//! play them again. Sound and particles only: nothing a match computes.
#![forbid(unsafe_code)]

use crate::vostok::weapon_death::DyingHoldersWeapon;
use crate::vostok::{Context, Flow, NoExit};

/// weapon::on_player_death after weapon_core::on_player_death: the weapon's waiting sounds
/// and effects end with its holder's life.
pub fn on_holder_death(ctx: &mut Context<'_>) -> Flow<NoExit> {
    DyingHoldersWeapon::at(ctx).end_delayed();
    Flow::Continue
}
