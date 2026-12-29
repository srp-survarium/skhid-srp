//! Patch 570: the hands on the gun (docs/PLAN-RUST-ENGINE.md, part A7), by the rules of `crates/animation`.

#![forbid(unsafe_code)]

pub use crate::vostok::ik::{
    hand_goes_to, hand_made, hand_told, hands_gun, hands_locators, hands_user, load_hands, place_hands, save_hands,
};
