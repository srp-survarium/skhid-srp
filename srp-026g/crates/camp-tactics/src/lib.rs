//! What a group of a mission's men decides as a whole about its ground: when it gives it up for a safer one ([`retreat`]),
//! and when and how it comes to the fight of another ([`help`]).
//!
//! Only what the men could know goes in: what they heard, saw and were told. Times are the match's clock in milliseconds.
#![forbid(unsafe_code)]

pub mod help;
pub mod home;
pub mod order_back;
pub mod retreat;
pub mod way;

/// A place on the ground, metres. Height plays no part in what is decided here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub z: f32,
}

impl Spot {
    pub fn new(x: f32, z: f32) -> Self {
        Self { x, z }
    }

    pub fn metres_to(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.z - other.z)
    }
}

/// Whether `since_ms` is no longer than `lasts_ms` ago at `now_ms`.
fn is_within(now_ms: u32, since_ms: u32, lasts_ms: u32) -> bool {
    now_ms.saturating_sub(since_ms) <= lasts_ms
}
