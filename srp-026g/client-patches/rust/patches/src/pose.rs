//! Patch 560: the pose the clips make (docs/PLAN-RUST-ENGINE.md, part A1): the bones the picture draws and the bones a
//! bullet hits, by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use animation::matrix::Matrix;
use animation::pose::{Scales, against_object};

use crate::vostok::{Context, Reg};
use crate::vostok::pose::{self, Bones, Joined, LocalBones, OneBone, in_a_room};

/// Every bone of an object against the object.
pub fn on_against_object(ctx: &mut Context<'_>) {
    let Bones { clips, skeleton, readers, scales, matrices } = Bones::against_object(ctx);
    in_a_room(ctx.thread(), |room| clips.pose(scales, room).against_object(&skeleton, readers, matrices));
}

/// Every bone of an object against its parent, for who moves some of them before they are joined.
pub fn on_against_parents(ctx: &mut Context<'_>) {
    crate::pose_rates::answer(ctx, LocalBones::at(ctx));
}

/// The same of who holds something, as that asks for them.
pub fn on_of_a_holder(ctx: &mut Context<'_>) {
    crate::pose_rates::answer(ctx, LocalBones::of_a_holder(ctx));
}

/// Those joined.
pub fn on_joined(ctx: &mut Context<'_>) {
    let Joined { skeleton, readers, matrices } = Joined::of(ctx);
    in_a_room(ctx.thread(), |room| against_object(&skeleton, readers, matrices, room));
}

/// One bone of a player.
pub fn on_of_bone(ctx: &mut Context<'_>) {
    let asked = OneBone::of(ctx);
    let matrix = asked.clips.as_ref().map(|clips| {
        in_a_room(ctx.thread(), |room| clips.pose(Scales::Left, room).of_bone(&asked.skeleton, asked.bone))
    });
    let room = asked.answer(matrix.unwrap_or(Matrix::IDENTITY));
    ctx.set_reg(Reg::Eax, room);
}

/// Where an object's clips have brought it.
pub fn on_stands(ctx: &mut Context<'_>) {
    pose::stands(ctx);
}
