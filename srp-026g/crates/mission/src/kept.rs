//! The kept compiled mission, for the tests of whoever plays or draws one: of people and places that no real mission has,
//! and with everything that a mission can have.
//!
//! The crate that compiles missions holds it to what it compiles, and writes it anew when that changes.

use crate::Mission;

/// It as it was saved.
pub const KEPT_MISSION: &str = include_str!("kept.json");

pub fn kept_mission() -> Mission {
    Mission::load(KEPT_MISSION).expect("the kept mission is of this form")
}
