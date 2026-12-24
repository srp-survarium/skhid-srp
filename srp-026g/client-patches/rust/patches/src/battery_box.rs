//! Patch 604: a bullet meets a falling battery where it is (docs/notes/client_patch.md 3.161).
//!
//! A bullet's ray asks a body's box first and the body itself only then. A battery's box follows it in
//! the battery's own tick, after the bullets have flown, so they met the box of a tick ago; and how far
//! that one reaches past the battery differs between a game that has played on and one that has just
//! loaded a world. So a bullet hit a falling battery in one game and passed it in another. With the
//! boxes brought up to date before the bullets fly, each holds the whole battery in every game, and
//! only the battery decides.
#![forbid(unsafe_code)]

use crate::vostok::battery_box::Flight;
use crate::vostok::{Context, Flow, NoExit};

/// The bullets' tick, before any of them moves.
pub fn on_bullets(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(flight) = Flight::at(ctx) {
        flight.batteries().for_each(|battery| battery.follow());
    }
    Flow::Continue
}
