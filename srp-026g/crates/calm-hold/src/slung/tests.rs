use ragdoll::math::{Pose, Quat, Vec3};

use super::*;

const DEEP: f32 = 0.058;
const CLOTHES: Need = Need { upright: DEEP, bent: DEEP };
/// How fast the gun and the hand go in the test, m a second.
const PACE: f32 = 0.5;

const PARENTS: [Option<usize>; 7] = [None, Some(0), Some(1), Some(2), Some(3), Some(4), None];
/// The bones of [`man`]: the chest, the upper arm, its twist, the forearm, the hand, a finger, the gun.
const ARM: Arm = Arm { upper: 1, fore: 3, hand: 4 };

fn man() -> [Pose; 7] {
    let chest = Quat::from_axis_angle(Vec3::new(0.3, 1.0, 0.2).direction_or(Vec3::Y), 0.7);
    let at = |x, y, z| Pose::new(Quat::from_axis_angle(Vec3::X, y), Vec3::new(x, y, z));
    [
        Pose::new(chest, Vec3::new(0.0, 1.3, 0.0)),
        at(-0.18, 1.42, 0.0),
        at(-0.25, 1.30, -0.02),
        at(-0.32, 1.18, -0.05),
        at(-0.24, 1.20, -0.26),
        at(-0.22, 1.19, -0.31),
        at(0.0, 0.0, 0.0),
    ]
}

/// The hips of a man of that chest, so far inward of it.
fn hips(chest: Pose, inward: f32) -> Vec3 {
    chest.then(Pose::new(Quat::IDENTITY, Vec3::new(0.0, -0.4, 0.0) - OUT * (inward + OUT.dot(Vec3::new(0.0, -0.4, 0.0))))).position
}

/// [`super::shift`] of a man standing.
fn shift(chest: Pose, weapon: Pose, hand: Vec3, need: Need) -> Option<Shift> {
    super::shift(chest, hips(chest, 0.07), weapon, hand, need)
}

/// The gun so far from its slung place along the chest's own third axis.
fn gun(chest: Pose, away: f32) -> Pose {
    chest.then(Pose::new(Quat::IDENTITY, PLACE + Vec3::new(0.0, 0.0, away)))
}

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-4
}

#[test]
fn a_gun_at_rest_on_the_back_is_moved_all_the_way_straight_out_of_it() {
    let chest = man()[0];
    let moved = shift(chest, gun(chest, 0.0), Vec3::new(5.0, 0.0, 0.0), CLOTHES).unwrap();
    assert!(close(moved.gun, chest.rotation.rotate(OUT * DEEP)));
    assert!(close(moved.hand, Vec3::ZERO), "a hand that is elsewhere stays");
    assert!((OUT.length() - 1.0).abs() < 0.001);
    assert_eq!(shift(chest, gun(chest, 0.0), Vec3::ZERO, Need { upright: 0.0, bent: 0.0 }), None, "light clothes: as the clip has it");
}

#[test]
fn a_gun_in_the_hands_is_left_where_the_clip_has_it() {
    let chest = man()[0];
    let before_him = chest.then(Pose::new(Quat::IDENTITY, Vec3::new(-0.15, 0.3, 0.05)));
    assert_eq!(shift(chest, before_him, before_him.position, CLOTHES), None);
    assert_eq!(shift(chest, gun(chest, 0.31), Vec3::ZERO, CLOTHES), None);
}

#[test]
fn a_hand_that_holds_the_gun_goes_with_it_all_the_way() {
    let chest = man()[0];
    let weapon = gun(chest, 0.1);
    let moved = shift(chest, weapon, weapon.position + Vec3::new(0.1, 0.0, 0.0), CLOTHES).unwrap();
    assert_eq!(moved.gun, moved.hand);
}

/// The way of a carry, the gun from before him to its place and the hand letting it go, as pictures of any tick.
#[test]
fn nothing_jumps_on_the_way_to_the_back_or_from_it() {
    let chest = man()[0];
    // the steepest that a way from nothing to all over `over` m may be, at this pace, in one step
    let most = |over: f32, step_ms: usize| DEEP * 1.5 * PACE * step_ms as f32 / 1000.0 / over;
    for step_ms in [25, 20] {
        let mut last = Shift { gun: Vec3::ZERO, hand: Vec3::ZERO };
        for ms in (0..=2000u32).step_by(step_ms).chain((0..=2000).rev().step_by(step_ms)) {
            // 0.5 m in a second to the back, then the hand goes 0.5 m from the gun in the next
            let weapon = gun(chest, PACE * ragdoll::math::clamp(1.0 - ms as f32 / 1000.0, 0.0, 1.0));
            let off = PACE * ragdoll::math::clamp(ms as f32 / 1000.0 - 1.0, 0.0, 1.0);
            let now = shift(chest, weapon, weapon.position + Vec3::new(0.1 + off, 0.0, 0.0), CLOTHES)
                .unwrap_or(Shift { gun: Vec3::ZERO, hand: Vec3::ZERO });
            let gun_most = most(FAR_M - NEAR_M, step_ms);
            assert!((now.gun - last.gun).length() <= gun_most, "gun at {ms}");
            assert!((now.hand - last.hand).length() <= gun_most + most(LET_GO_M - HOLDS_M, step_ms), "hand at {ms}");
            last = now;
        }
    }
}

#[test]
fn the_hand_is_moved_by_the_shift_and_the_arm_keeps_its_bones_length() {
    let before = man();
    for by in [OUT * DEEP, OUT * -DEEP, Vec3::new(0.05, -0.03, 0.02)] {
        let mut poses = before;
        let mut moved = [false; 7];
        take_arm_along(&mut poses, &PARENTS, ARM, by, |bone| moved[bone] = true);
        assert!(close(poses[ARM.hand].position, before[ARM.hand].position + by));
        assert!(close(poses[5].position, before[5].position + by), "the finger goes with the hand");
        assert_eq!(poses[ARM.hand].rotation, before[ARM.hand].rotation, "it keeps its turn");
        for (parent, bone) in [(1, 2), (2, 3), (3, 4)] {
            let length = |all: &[Pose; 7]| (all[bone].position - all[parent].position).length();
            assert!((length(&poses) - length(&before)).abs() < 1e-4, "bone {bone}");
        }
        assert_eq!(moved, [false, true, true, true, true, true, false]);
        assert_eq!((poses[0], poses[1].position), (before[0], before[1].position), "the shoulder stays");
    }
}

#[test]
fn a_hand_that_is_to_go_past_the_arms_reach_stops_at_it() {
    let before = man();
    let mut poses = before;
    take_arm_along(&mut poses, &PARENTS, ARM, Vec3::new(0.0, 0.0, -3.0), |_| {});
    let reach = (before[3].position - before[1].position).length() + (before[4].position - before[3].position).length();
    let got = (poses[4].position - poses[1].position).length();
    assert!(got <= reach && got > 0.99 * reach);
}

#[test]
fn a_bent_back_has_its_own_depth_and_the_way_between_has_no_jump() {
    let chest = man()[0];
    assert_eq!((bend(chest, hips(chest, 0.07)), bend(chest, hips(chest, 0.2))), (0.0, 1.0));
    let need = Need { upright: DEEP, bent: -DEEP };
    let at = |inward| super::shift(chest, hips(chest, inward), gun(chest, 0.0), Vec3::ZERO, need).map_or(Vec3::ZERO, |shift| shift.gun);
    assert!(close(at(0.07), chest.rotation.rotate(OUT * DEEP)) && close(at(0.2), chest.rotation.rotate(OUT * -DEEP)));
    let mut last = at(0.05);
    for mm in 51..=220u32 {
        let now = at(mm as f32 / 1000.0);
        assert!((now - last).length() < 0.006, "at {mm}");
        last = now;
    }
}

#[test]
fn a_mission_man_is_laid_whoever_moves_him_and_nobody_else() {
    let drawn = Drawn { mission: true, alive: true, motion: true, own_eyes: false };
    assert!(drawn.is_laid());
    assert!(!Drawn { own_eyes: true, ..drawn }.is_laid(), "his own arms and gun stay");
    assert!(!Drawn { mission: false, ..drawn }.is_laid(), "an ordinary match stays");
    assert!(!Drawn { alive: false, ..drawn }.is_laid());
    assert!(!Drawn { motion: false, ..drawn }.is_laid(), "the game's own putting away, reload and sprint stay");
}
