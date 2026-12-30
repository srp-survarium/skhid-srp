//! The physics of Survarium 0.26g: the part of Bullet 2.79 the game uses, in the order of operations of its
//! executable (`docs/PLAN-RUST-ENGINE.md`, part 1). The game's executable runs it through the patches crate and the
//! match server's bots walk by it (`mapdata`), so both have one code.
//!
//! `no_std`, no addresses used, no clock and no threads: what goes in decides what comes out, to the last bit, on every
//! machine. Only the trees and what holds one ask for memory.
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
//! - [`primitive`]: a box, a ball, a cylinder or a capsule as the game makes, scales and weighs it;
//! - [`body`]: how hard one is to move and to turn, and a push on it;
//! - [`compound`]: shapes put together, and which of them a ray or a sweep is offered;
//! - [`mesh_tree`]: which triangles of a mesh one is offered;
//! - [`space`]: what is in a world, found by the box around it;
//! - [`swath`]: which of a mesh's triangles a round shape's cast is surely clear of;
//! - [`bounds`], [`box_tree`]: the boxes, and a tree of them.

#![no_std]
#![forbid(unsafe_code)]
#![feature(core_float_math, optimize_attribute, portable_simd)]

extern crate alloc;

pub mod body;
pub mod bounds;
pub mod box_tree;
pub mod cast;
pub mod closest_points;
pub mod compound;
pub mod controller;
mod formulas;
pub mod mesh_tree;
pub mod motion;
pub mod overlap;
pub mod pair_detector;
pub mod penetration;
pub mod primitive;
pub mod ray;
pub mod space;
pub mod swath;
pub mod thrown;

/// The square root, correctly rounded (`sqrtss`): what the executable's x87 `fsqrt` at 24-bit precision gives.
fn sqrt(x: f32) -> f32 {
    core::f32::math::sqrt(x)
}

/// The largest whole number not over `x`. Its own, because the game's executable has no `floorf` to link with.
fn floor(x: f32) -> f32 {
    // from here on every number is a whole one
    const WHOLE: f32 = 8_388_608.0;
    if x.is_nan() || x.abs() >= WHOLE {
        return x;
    }
    let cut = x as i32 as f32;
    match cut {
        // this keeps the sign of a zero
        _ if cut == x => x,
        _ if cut > x => cut - 1.0,
        _ => cut,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    #[test]
    fn floor_is_the_librarys() {
        let near = [0.0, 0.5, 1.0, 1.5, 0.99999994, 8_388_607.5, 8_388_608.0, 1e20, f32::INFINITY, f32::MIN_POSITIVE];
        let steps = (0..400_000).map(|n| f32::from_bits(n * 10_007));
        for x in near.into_iter().chain(steps).flat_map(|x| [x, -x]) {
            assert_eq!(super::floor(x).to_bits(), x.floor().to_bits(), "{x}");
        }
    }
}
