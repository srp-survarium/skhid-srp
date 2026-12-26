//! [`Bots::fixed`], a trusted world's word on one place's body, as ordered stages.
//!
//! [`Bots::fix_read`] gives the world to the tracker and opens a [`WorldFix`]; [`STAGES`] then run in their order, one file
//! a stage, until one breaks. The order is behaviour: the stages write notes, draw the bot's random numbers and end its route
//! and play.

mod blind_ended;
mod drift_seen;
mod fall_seen;
mod freed_seen;
mod jumps_seen;
mod leg_behind;
mod life_began;
mod on_route;
mod progress_watch;
mod reckoning_off;
mod stuck_watch;
#[cfg(test)]
mod tests;
mod unstick_press;
mod unstick_ways;
mod walk_passed;
mod world_read;

use std::ops::ControlFlow;
use std::sync::Arc;

use super::view::Beside;
use super::{Bots, Note, Place, Recovery, Vec3, World, body};

/// A stage of [`Bots::fixed`]: it breaks where nothing after it may run.
type Stage = fn(&mut Bots, &mut WorldFix) -> ControlFlow<()>;

/// The stages, in their order.
pub(super) const STAGES: &[Stage] = &[
    Bots::fix_jumps_seen,
    Bots::fix_walk_passed,
    Bots::fix_fall_seen,
    Bots::fix_drift_seen,
    Bots::fix_freed_seen,
    Bots::fix_blind_ended,
    Bots::fix_life_began,
    Bots::fix_on_route,
    Bots::fix_leg_behind,
    Bots::fix_stuck_watch,
    Bots::fix_progress_watch,
    Bots::fix_reckoning_off,
];

/// What the tracker knew of a world for the drift line: its gap, the way the keys meant, the span's ticks, the nearest body.
type DriftView = (Option<u32>, Option<f32>, Option<body::Interval>, Option<f32>);

/// One world's word on one body, as the stages pass it on.
pub(crate) struct WorldFix {
    place: Place,
    /// The world's tick.
    time: u32,
    /// The body's feet (alive only).
    feet: Option<Vec3>,
    /// The keys the world has it hold.
    keys: u32,
    speed: Option<f32>,
    /// The map, once the bots have it.
    world: Option<Arc<World>>,
    /// The world before this one, if alive in the same life: its tick and feet.
    before: Option<(u32, Vec3)>,
    /// The reckoning's feet at this world's tick.
    reckoned: Option<Vec3>,
    /// Whether this world began a life.
    new_life: bool,
    drift_view: Option<DriftView>,
    /// From [`Bots::fix_on_route`] on.
    on_route: Option<OnRoute>,
    /// What the stages say: [`Bots::fixed`]'s answer.
    pub(super) notes: Vec<Note>,
}

/// A live body on a route, as the watches go by it.
#[derive(Clone, Copy)]
struct OnRoute {
    feet: Vec3,
    /// The route's goal before the watches.
    goal: Vec3,
    /// The way the keys meant since the world before, along it and net.
    meant: Option<f32>,
    meant_net: Option<Vec3>,
    /// The time since the world before, ms.
    gap: Option<u32>,
    /// A try at a pocket's exit is on.
    trying: bool,
    /// Both legs hold the body still.
    leg_held: bool,
}

/// A stuck body's stop.
#[derive(Clone, Copy)]
struct Stop {
    recovery: Recovery,
    /// Known by its walk keys, not by the way meant.
    by_keys: bool,
    /// The body nearest to it.
    beside: Option<Beside>,
}

/// The way out by the keys alone.
#[derive(Clone, Copy)]
struct Escape {
    /// The body's yaw as reckoned.
    yaw: Option<f32>,
    /// The keys down off a ledge and the fall, m.
    dropped: Option<(u32, f32)>,
    /// The keys of the way; 0 for none.
    escape: u32,
}

/// The way out by a jump up a ledge.
#[derive(Clone, Copy)]
struct Ledge {
    /// The jump's key; 0 where the body may not jump.
    jump: u32,
    /// The ledge's rise, m.
    ledge: Option<f32>,
}

/// What the unstick presses.
#[derive(Clone, Copy)]
struct Press {
    keys: u32,
    /// A hop's yaw and its turn's ticks.
    hop_turn: Option<(f32, u32)>,
}
