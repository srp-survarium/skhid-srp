use super::*;

/// Hawk's head: its eyeballs, the lids' line and their turn.
const SHAPE: Shape = Shape { eye: [0.035387, 1.6726, 0.0706], lids: [1.672489, 0.071186], shut: 0.680678 };

fn near(a: &[f32], b: &[f32], by: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < by)
}

#[test]
fn a_man_blinks_shuts_fully_and_is_mostly_open() {
    let minute: Vec<f32> = (0..60_000).map(|ms| blink(ms, 4)).collect();
    let blinks = minute.windows(2).filter(|pair| pair[0] < 0.5 && pair[1] >= 0.5).count();
    assert!((14..=28).contains(&blinks), "{blinks} blinks a minute");
    assert!(minute.iter().any(|&down| down >= 1.0));
    let open = minute.iter().filter(|&&down| down == 0.0).count();
    assert!(open > 50_000, "open {open} ms of a minute");
    // Without a step: at sixty pictures a second the lids never jump the whole way.
    assert!(minute.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.03));
}

#[test]
fn two_men_do_not_blink_in_step() {
    assert!((0..60_000).step_by(50).any(|ms| (blink(ms, 4) - blink(ms, 5)).abs() > 0.5));
}

#[test]
fn the_eyes_turn_to_one_in_front_and_no_further_than_eyes_can() {
    let ahead = gaze([0.0, 0.0, 1.5], 0, 4);
    assert!(near(&ahead, &[0.0, 0.0, 1.0], 0.03));
    let aside = gaze([0.9, 0.0, 1.0], 0, 4);
    assert!(aside[0] / aside[2] <= ASIDE + DART && aside[0] > 0.3);
    let low = gaze([0.0, -1.0, 1.0], 0, 4);
    assert!(low[1] / low[2] >= -DOWN - DART && low[1] < -0.15);
    let high = gaze([0.0, 1.0, 1.0], 0, 4);
    assert!(high[1] / high[2] <= UP + DART && high[1] > 0.05);
}

#[test]
fn he_does_not_look_at_one_behind_him() {
    assert_eq!(gaze([0.2, 0.0, -1.0], 0, 4), [0.0, 0.0, 1.0]);
    assert_eq!(gaze([2.0, 0.0, 1.0], 0, 4), [0.0, 0.0, 1.0]);
}

#[test]
fn a_face_doing_nothing_leaves_every_bone_at_its_rest() {
    let bones = pose(SHAPE, Doing::REST, &HEAD_REST);
    for (bone, rest) in bones.iter().zip([JAW_REST, LEFT_EYE_REST, RIGHT_EYE_REST, SPARE_REST, SPARE_REST]) {
        assert!(near(bone, &rest, 1e-4), "{bone:?} for {rest:?}");
    }
}

/// A point of the head's rest, as the skin of `bone` carries it: the inverse of the bone's rest, then
/// the bone.
fn skinned(point: [f32; 3], rest: &Matrix, bone: &Matrix) -> [f32; 3] {
    moved(moved(point, &inverse(rest)), bone)
}

#[test]
fn the_jaw_takes_the_chin_down_and_the_lids_come_down_over_the_eye() {
    let doing = Doing { jaw: 0.14, lids: 1.0, ..Doing::REST };
    let [jaw, _, _, lid, _] = pose(SHAPE, doing, &HEAD_REST);
    let chin = [0.0, 1.58, 0.09];
    assert!(skinned(chin, &JAW_REST, &jaw)[1] < chin[1] - 0.008);
    let edge = [0.035, 1.678, 0.092];
    assert!(skinned(edge, &SPARE_REST, &lid)[1] < edge[1] - 0.009);
}

#[test]
fn the_face_goes_with_the_head() {
    // The head a metre further and turned a quarter about the up axis.
    let turn: Matrix = [0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 1., 0., 0., 1.];
    let head = times(&HEAD_REST, &turn);
    let [_, _, right, lid, brows] = pose(SHAPE, Doing::REST, &head);
    let nose = [0.0, 1.65, 0.11];
    for (bone, rest) in [(lid, SPARE_REST), (brows, SPARE_REST), (right, RIGHT_EYE_REST)] {
        assert!(near(&skinned(nose, &rest, &bone), &moved(nose, &turn), 1e-4));
    }
}
