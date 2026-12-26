//! A hand taken along with what it holds: the arm bends or stretches at the elbow and turns at the shoulder.

use ragdoll::math::{Pose, Quat, Vec3, atan2, sqrt};

/// The bones of the right arm among a man's bones, each its number there.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub upper: usize,
    pub fore: usize,
    pub hand: usize,
}

/// A part of the arm's reach that the hand is kept short of a straight arm, and of a shut one.
const SHORT_OF_STRAIGHT: f32 = 0.001;

/// Moves the hand of `arm` by `by`, keeping how the hand and its fingers are turned. Every bone below the upper arm
/// goes with its part of it. `parents[i]` is the bone that `i` hangs on; a bone's number is above its parent's.
/// `changed(i)` is told every bone that was moved.
pub fn take_arm_along(
    poses: &mut [Pose],
    parents: &[Option<usize>],
    arm: Arm,
    by: Vec3,
    mut changed: impl FnMut(usize),
) {
    let at = |bone: usize| poses.get(bone).map(|pose| pose.position);
    let (Some(shoulder), Some(elbow), Some(hand)) = (at(arm.upper), at(arm.fore), at(arm.hand)) else { return };
    let (upper, fore) = (elbow - shoulder, hand - elbow);
    let (Some(upper_way), Some(fore_way)) = (upper.direction(), fore.direction()) else { return };
    let (a, b) = (upper.length(), fore.length());
    let spare = (a + b) * SHORT_OF_STRAIGHT;
    let reach = ragdoll::math::clamp((hand + by - shoulder).length(), ragdoll::math::abs(a - b) + spare, a + b - spare);

    // the elbow: from the angle that it has to the one at which the hand is `reach` from the shoulder
    let back = -upper_way;
    let now = angle(back, fore_way);
    let cos = ragdoll::math::clamp((a * a + b * b - reach * reach) / (2.0 * a * b), -1.0, 1.0);
    let wanted = atan2(sqrt(1.0 - cos * cos), cos);
    let hinge = back.cross(fore_way).direction_or(back.any_perpendicular());
    let bend = Quat::from_axis_angle(hinge, wanted - now);

    // the shoulder: the hand, at its new distance, turned to where it is wanted
    let bent = elbow + bend.rotate(fore) - shoulder;
    let (Some(from), Some(to)) = (bent.direction(), (hand + by - shoulder).direction()) else { return };
    let turn = Quat::from_axis_angle(from.cross(to).direction_or(from.any_perpendicular()), angle(from, to));
    let new_elbow = shoulder + turn.rotate(upper);
    let new_hand = shoulder + turn.rotate(bent);

    for i in 0..poses.len() {
        let (mut on_hand, mut on_fore, mut on_upper) = (false, false, false);
        let mut bone = Some(i);
        while let Some(one) = bone {
            on_hand |= one == arm.hand;
            on_fore |= one == arm.fore;
            on_upper |= one == arm.upper;
            bone = parents.get(one).copied().flatten().filter(|&parent| parent < one);
        }
        if !on_upper {
            continue;
        }
        let Pose { rotation, position } = poses[i];
        poses[i] = if on_hand {
            Pose::new(rotation, position + (new_hand - hand))
        } else if on_fore {
            let turned = turn * bend;
            Pose::new(turned * rotation, new_elbow + turned.rotate(position - elbow))
        } else {
            Pose::new(turn * rotation, shoulder + turn.rotate(position - shoulder))
        };
        changed(i);
    }
}

/// Between two directions of length 1.
fn angle(a: Vec3, b: Vec3) -> f32 {
    atan2(a.cross(b).length(), a.dot(b))
}
