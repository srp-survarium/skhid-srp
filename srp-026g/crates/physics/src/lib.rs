//! The physics of Survarium 0.26g: the part of Bullet 2.79 the game uses, in the order of operations of its
//! executable (`docs/PLAN-RUST-ENGINE.md`, part 1). The game's executable runs it through the patches crate and the
//! match server's bots walk by it (`mapdata`), so both have one code.
//!
//! `no_std`, no allocation, no addresses used, no clock and no threads: what goes in decides what comes out, to the
//! last bit, on every machine.
//!
//! - [`pair_detector`]: the closest points of two convex shapes (`btGjkPairDetector`), and the shapes;
//! - [`penetration`]: how deep two shapes are in each other (`btGjkEpaPenetrationDepthSolver`);
//! - [`closest_points`]: the two joined, one whole call of the detector;
//! - [`controller`]: the walking body, a capsule swept through a world a step at a time;
//! - [`motion`]: a body's velocity between two places, and its place along it;
//! - [`cast`]: when a moving shape first touches a standing one;
//! - [`overlap`]: what a shape held somewhere is in, and the way out;
//! - [`thrown`]: what falls, lands, rolls and lies: a grenade, a battery;
//! - [`ray`]: where a ray meets a shape;
//! - [`trees`]: which triangles of a mesh and which children of a compound a ray or a sweep is offered.

#![no_std]
#![forbid(unsafe_code)]
#![feature(core_float_math)]

pub mod cast;
pub mod closest_points;
pub mod controller;
pub mod motion;
pub mod overlap;
pub mod pair_detector;
pub mod penetration;
pub mod ray;
pub mod thrown;
pub mod trees;

/// The square root, correctly rounded (`sqrtss`): what the executable's x87 `fsqrt` at 24-bit precision gives.
fn sqrt(x: f32) -> f32 {
    core::f32::math::sqrt(x)
}

/// The largest whole number not over `x`.
fn floor(x: f32) -> f32 {
    core::f32::math::floor(x)
}
