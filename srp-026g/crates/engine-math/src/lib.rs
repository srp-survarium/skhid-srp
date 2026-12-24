//! The float functions of the engine in Rust: the same bits on every machine, `no_std`, no tables, no state.
//!
//! - [`trig`]: the sine, the cosine and the arctangent as the executable's x87 rounds them, or `None` where that is not
//!   sure; and [`trig::angle`], for code of our own that needs an answer every time;
//! - [`Vec3`]: a point or a direction;
//! - [`GameTime`]: the match's clock;
//! - [`floor`] and [`ceil`]: the game's own, for what it rounds.

#![no_std]
#![cfg_attr(not(test), forbid(unsafe_code))]
#![feature(core_float_math)]

#[cfg(test)]
extern crate std;

mod floor;
mod time;
pub mod trig;
mod vec3;

pub use floor::{ceil, floor};
pub use time::GameTime;
pub use vec3::Vec3;
