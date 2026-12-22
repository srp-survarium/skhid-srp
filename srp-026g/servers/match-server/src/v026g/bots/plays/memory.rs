//! What the plays of a bot remember between runs (a bot's feature state, `bots::features`).

use super::collect::FailedStand;
use super::goals::Apart;
use super::prowl::Prowling;
use super::{PlayKind, TargetRef};
use crate::v026g::bots::features::{Feature, Life};

/// Plays that failed at once at a target, what the bot remembers of giving way to a teammate on a spot, and
/// the stands its takes of batteries gave up at lately.
#[derive(Default)]
pub(crate) struct BotState {
    /// Plays that failed at once at a target, and until when they are not taken there again
    /// (`SET_ASIDE_MS`).
    pub(crate) set_aside: Vec<(PlayKind, TargetRef, u32)>,
    /// What it remembers of giving way to a teammate on a spot (`goals::keep_apart`).
    pub(crate) apart: Apart,
    /// Stands its takes of batteries gave up at lately: its next take stands elsewhere.
    pub(crate) failed_stands: Vec<FailedStand>,
    /// [take.clear_first] Its state at a held battery, if any (`clear_first::clear_first`).
    pub(crate) clearing: Option<super::clear_first::Clearing>,
    /// A player alone: the ground it has seen, the shooters it has heard and the way it came (`prowl`).
    pub(crate) prowling: Prowling,
}

impl Feature for BotState {
    /// It remembers over its lives: each entry runs out by its own time, or the plays end it.
    fn new_life(&mut self, _life: &Life) {
        let Self { set_aside: _, apart: _, failed_stands: _, clearing: _, prowling } = self;
        prowling.new_life();
    }
}
