//! What a world that the match trusts shows of its places.

#![forbid(unsafe_code)]

use survarium::v026g::shooting_range::Point;

/// A place as a trusted world shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shown {
    /// Not in the world, or its body not read.
    Unseen,
    Dead,
    Alive(Body),
}

/// A living body in a world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Body {
    /// The feet, in the map's frame.
    pub feet: Point,
    /// `rotation_y`.
    pub yaw: f32,
    /// `linear_horizontal_speed`, m/s, where read.
    pub speed: Option<f32>,
    /// When the body was spawned (`m_inserted_time_in_ms`): one value a life.
    pub life: u32,
    /// What is left of the pool that kills him, 0 to 1.
    pub health: f32,
    /// Whether a pocket has something that helps a fallen mate up ([`mission_rule::MEDKITS`]).
    pub medkit: bool,
}
