//! The float functions of the engine in Rust: the same bits on every machine, `no_std`, no tables, no state.
//!
//! - [`trig`]: the sine, the cosine and the arctangent as the executable's x87 rounds them, or `None` where that is not
//!   sure; and [`trig::angle`], for code of our own that needs an answer every time;
//! - [`Vec3`]: a point or a direction;
//! - [`GameTime`]: the match's clock;
//! - [`floor`] and [`ceil`]: the whole number below a value and above it, as the engine takes them.

#![no_std]
#![cfg_attr(not(test), forbid(unsafe_code))]
#![feature(core_float_math)]

#[cfg(test)]
extern crate std;

mod time;
pub mod trig;
mod vec3;
mod whole;

pub use time::GameTime;
pub use vec3::Vec3;
pub use whole::{ceil, floor};
