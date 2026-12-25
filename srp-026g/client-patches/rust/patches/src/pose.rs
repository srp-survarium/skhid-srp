//! Patch 560: the pose the clips make (docs/PLAN-RUST-ENGINE.md, part A1): the bones the picture draws and the bones a
//! bullet hits, by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use animation::matrix::Matrix;
use animation::pose::{Scales, against_object};

use crate::vostok::Context;
use crate::vostok::pose::{self, Bones, Joined, OneBone};

/// Every bone of an object against the object.
pub fn on_against_object(ctx: &mut Context<'_>) {
    let Bones { clips, skeleton, readers, scales, matrices } = Bones::against_object(ctx);
    clips.pose(scales).against_object(&skeleton, readers, matrices);
}

/// Every bone of an object against its parent, for who moves some of them before they are joined.
pub fn on_against_parents(ctx: &mut Context<'_>) {
    let Bones { clips, skeleton, readers, scales, matrices } = Bones::against_parents(ctx);
    clips.pose(scales).against_parents(&skeleton, readers, matrices);
}

/// Those joined.
pub fn on_joined(ctx: &mut Context<'_>) {
    let Joined { skeleton, readers, matrices } = Joined::of(ctx);
    against_object(&skeleton, readers, matrices);
}

/// One bone of a player.
pub fn on_of_bone(ctx: &mut Context<'_>) {
    let asked = OneBone::of(ctx);
    let matrix = asked.clips.as_ref().map(|clips| clips.pose(Scales::Left).of_bone(&asked.skeleton, asked.bone));
    asked.answer(matrix.unwrap_or(Matrix::IDENTITY));
}

/// Where an object's clips have brought it.
pub fn on_stands(ctx: &mut Context<'_>) {
    pose::stands(ctx);
}
