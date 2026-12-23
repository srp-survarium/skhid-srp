//! The float functions of the engine in Rust: the same bits on every machine, `no_std`, no tables, no state.
//!
//! - [`trig`]: the sine, the cosine and the arctangent as the executable's x87 rounds them, or `None` where that is not
//!   sure; and [`trig::angle`], for code of our own that needs an answer every time.

#![no_std]
#![cfg_attr(not(test), forbid(unsafe_code))]
#![feature(core_float_math)]

#[cfg(test)]
extern crate std;

pub mod trig;
