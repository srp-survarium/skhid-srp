//! Patch 645: the slung rifle of a mission's man is moved out of his back as far as his torso piece needs, and his
//! right hand with it while it has the gun (docs/notes/client_patch.md). The motion clips carry the place for light
//! clothes.
//!
//! Drawing only, of the bones of this frame: a man in the clothes the clips were made with, a player and every man outside a mission are drawn
//! as ever. What is kept is how far each torso piece that a skin was made of needs, read where the skin is cooked: a
//! skin is made once a run and drawn in many matches.
#![forbid(unsafe_code)]

use calm_hold::slung::{Arm, Depth, depth_of, id_at_end, shift, take_arm_along};
use ragdoll::math::Pose;
use weapon_modules::DictId;

use crate::mission_rule;
use crate::ragdoll::{matrix_of, pose_of};
use crate::vostok::config::ConfigValue;
use crate::vostok::draw::{DrawnBones, MAX_BONES};
use crate::vostok::log::{self, Piece};
use crate::vostok::skin_cook::ItemDone;
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};
use ::mission_rule::Place;

/// The profile slot of the torso piece.
const TORSO_SLOT: u32 = 2;
/// More torso pieces than the game has.
const PIECES: usize = 256;

/// Each torso piece a skin was made of, and how far it needs the gun.
static NEEDS: Lock<[Option<(DictId, Depth)>; PIECES]> = Lock::new([None; PIECES]);

/// A kit slot of a skin is done: what its torso piece needs is kept.
pub fn on_item_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(cook) = ItemDone::at(ctx) else { return Flow::Continue };
    if cook.slot() != TORSO_SLOT {
        return Flow::Continue;
    }
    let piece = id_at_end(cook.skin_name());
    let model = cook.entry().and_then(|entry| match entry.get(c"base_model") {
        Ok(Some(ConfigValue::Text(model))) => model.to_str().ok(),
        _ => None,
    });
    if let (Some(piece), Some(model)) = (piece, model) {
        let depth = depth_of(model);
        if keep(ctx.thread(), piece, depth) && matches!(depth, Depth::Guessed(_)) {
            log::line(&[Piece::Text("mission_slung: a torso model not measured, so a slung rifle's place on it is guessed: "), Piece::Text(model)]);
        }
    }
    Flow::Continue
}

/// Whether the piece is new.
fn keep(thread: &Thread, piece: DictId, depth: Depth) -> bool {
    NEEDS.with(thread, |needs| {
        let known = needs.iter().position(|one| one.is_none_or(|(id, _)| id == piece));
        let Some(at) = known else { return false };
        let new = needs[at].is_none();
        needs[at] = Some((piece, depth));
        new
    })
}

/// None for a piece that no skin was made of.
pub(crate) fn needs(thread: &Thread, piece: DictId) -> Option<Depth> {
    NEEDS.with(thread, |needs| needs.iter().flatten().find(|&&(id, _)| id == piece).map(|&(_, depth)| depth))
}

/// A man's bones are made for this frame's draw.
pub fn on_bones(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(bones) = DrawnBones::at(ctx) {
        lay_on_his_back(&bones);
    }
    Flow::Continue
}

/// None where he is left as the clip has him.
fn lay_on_his_back(bones: &DrawnBones<'_>) -> Option<()> {
    let player = bones.player();
    let thread = player.thread();
    if !mission_rule::running(thread) || !player.alive() {
        return None;
    }
    let place = Place::new(player.place())?;
    if !mission_rule::is_body(thread, place) {
        return None;
    }
    let depth = needs(thread, player.torso()?).map(Depth::metres).filter(|&depth| depth != 0.0)?;

    // a bone's matrix is that of the skeleton's next one: the root has none
    let skeleton = bones.skeleton();
    let bone = |name| skeleton.bone_index(name)?.checked_sub(1).filter(|&i| i < bones.count() && bones.computed(i));
    let pose = |i: u32| pose_of(&bones.get(i)?);
    let (chest, gun) = (bone("Chest")?, bone("Weapon")?);
    let arm = [bone("RightArm")?, bone("RightForeArm")?, bone("RightHand")?];
    let gun_at = pose(gun)?;
    let shift = shift(pose(chest)?, gun_at, pose(arm[2])?.position, depth)?;

    let count = bones.count() as usize;
    if count > MAX_BONES || skeleton.bone_count() as usize != count + 1 {
        return None;
    }
    let mut poses = [Pose::IDENTITY; MAX_BONES];
    let mut parents = [None; MAX_BONES];
    for i in 0..bones.count() {
        if bones.computed(i) {
            poses[i as usize] = pose(i)?;
        }
        parents[i as usize] = skeleton.bone_parent(i + 1)?.checked_sub(1).map(|parent| parent as usize);
    }
    let [upper, fore, hand] = arm.map(|i| i as usize);
    let mut moved = [false; MAX_BONES];
    take_arm_along(&mut poses[..count], &parents[..count], Arm { upper, fore, hand }, shift.hand, |i| moved[i] = true);
    for i in 0..bones.count() {
        if moved[i as usize] && bones.computed(i) {
            bones.set(i, matrix_of(poses[i as usize]));
        }
    }
    bones.set(gun, matrix_of(Pose::new(gun_at.rotation, gun_at.position + shift.gun)));
    Some(())
}
