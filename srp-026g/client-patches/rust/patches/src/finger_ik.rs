//! Patch 571: the fingers around the gun (docs/PLAN-RUST-ENGINE.md, part A7), by the rules of `crates/animation`.

#![forbid(unsafe_code)]

pub use crate::vostok::ik::{
    correct_fingers, fingers_go_to, fingers_gun, fingers_made, fingers_told, fingers_user, load_fingers, place_fingers, save_fingers,
};
