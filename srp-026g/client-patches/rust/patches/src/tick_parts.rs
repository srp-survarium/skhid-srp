//! Patch 168: a tick the world steps in parts says a player's speed as a
//! whole tick does (docs/notes/fall_damage.md, "A part of a tick: its least
//! walk and the speed read from it"; the least walk is patch 473's,
//! walk_step).
//!
//! m_linear_horizontal_speed is the last step's move over its time, read by
//! the jump as it begins (its kind and its forward speed) and by the "is
//! moving" notice. Only the step that ends a tick writes it, so a jump begun
//! in a cut tick reads what an uncut one reads. A whole tick is the game's.

#![forbid(unsafe_code)]

use crate::vostok::controller::{SpeedMeasure, StepEnd};
use crate::vostok::{Context, Flow, NoExit};

/// assign_physics_transform's store of the step's speed (`player.speed_measured`).
pub fn on_speed_measured(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match SpeedMeasure::at(ctx) {
        StepEnd::Tick => Flow::Continue,
        StepEnd::Part => Flow::Skip,
    }
}
