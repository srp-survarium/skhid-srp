//! The things of the world that bullets and grenades hurt, as the bots know them.

use mapdata::Vec3;

use super::super::side::Side;
use super::sounds::Timed;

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

/// Fire has just reached a thing: whoever stands by it can hear that, as he hears a bullet strike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ThingStrike {
    /// The middle of the thing's foot.
    pub(crate) at: Vec3,
    /// The side of those who fired.
    pub(crate) by: Side,
    pub(crate) time: u32,
}

impl Timed for ThingStrike {
    fn time(&self) -> u32 {
        self.time
    }
}
