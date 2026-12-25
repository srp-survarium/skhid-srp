//! The things of the world that bullets and grenades hurt, as the bots know them.

use mapdata::Vec3;

use super::super::side::Side;

/// A standing thing that the shots and grenades of its own side, and of those who stand with it, must miss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SparedThing {
    pub(crate) of: Side,
    /// The middle of its foot.
    pub(crate) foot: Vec3,
    /// How far it reaches from the upright line through that middle, metres.
    pub(crate) radius_m: f32,
    pub(crate) height_m: f32,
}
