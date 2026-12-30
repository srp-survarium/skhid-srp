//! The float functions of the engine in Rust: the same bits on every machine, `no_std`, no tables, no state.
//!
//! - [`trig`]: the sine, the cosine and the arctangent as the executable's x87 rounds them, or `None` where that is not
//!   sure; [`trig::sine`], [`trig::cosine`], [`trig::arctangent`], [`trig::ln`] and [`trig::power`] to within the last
//!   places of an `f64`, always; and [`trig::angle`], for code of our own;
//! - [`Vec3`]: a point or a direction;
//! - [`GameTime`]: the match's clock;
//! - [`floor`] and [`ceil`]: the whole number below a value and above it, as the engine takes them.

#![no_std]
#![cfg_attr(not(test), forbid(unsafe_code))]
#![feature(core_float_math)]
#![cfg_attr(feature = "simd", feature(portable_simd))]

#[cfg(test)]
extern crate std;

mod floor;
mod time;
pub mod trig;
mod vec3;

pub use floor::{ceil, floor};
pub use time::GameTime;
pub use vec3::Vec3;
