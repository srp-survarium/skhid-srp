//! The sound engine in Rust, part 7a of `docs/PLAN-RUST-ENGINE.md`: what the listener hears of what plays in a scene.
//! No device, thread, clock or file: the host has them, asks here, and does what it is told.
//!
//! - [`listener`]: who hears, and how their head is turned;
//! - [`way`]: how a sound gets from its source to them. Nothing else knows how: walls and corners would be another way;
//! - [`loudness`]: how loud a recording is there, and in itself at the moment;
//! - [`speakers`]: what of it comes out of which speaker;
//! - [`voices`]: which sounds play when there are more of them than voices.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![feature(core_float_math)]

pub mod listener;
pub mod loudness;
pub mod speakers;
pub mod voices;
pub mod way;

/// The angle of a cosine, degrees.
fn degrees(cosine: f32) -> f32 {
    engine_math::trig::angle::acos(f64::from(cosine).clamp(-1.0, 1.0)) as f32 * 57.295_78
}
