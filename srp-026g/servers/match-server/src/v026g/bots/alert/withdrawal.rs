//! What a man of a group that gives ground is told to do: the match writes it at each think, the plays read it.

use std::sync::Arc;

use camp_tactics::retreat::Order;
use mapdata::Vec3;

use super::Ground;

/// What a man does while his group gives ground.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Withdrawal {
    pub(crate) order: Order,
    pub(crate) haven: Arc<Ground>,
    /// Where its enemies are believed to be, the one who shoots first.
    pub(crate) threats: Arc<[Vec3]>,
    /// It is his turn to move; else he covers those who do.
    pub(crate) moves: bool,
    pub(crate) is_under_fire: bool,
    pub(crate) is_hurt: bool,
    /// Another camp has called his group back: with no enemy that it believes in, he goes by no covers.
    pub(crate) is_called: bool,
}
