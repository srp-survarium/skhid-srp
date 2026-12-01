//! Model-space standing turn over the stock skeleton. All affines here are
//! rigid corrections applied to authored matrices, including their scale.
#![forbid(unsafe_code)]

use crate::ragdoll::BoneIndex;
use crate::vostok::draw::DrawnBones;
use ::ragdoll::{
    math::{Pose, Quat, Vec3, sqrt},
    skeleton::{BONES, Bone, HEAD, SPIN},
};
use srp_validate::world::turn::FootStart;

#[derive(Clone, Copy)]
pub struct Motion {
    pub angle: f32,
    pub feet: FootStart,
    // Cosine and sine coefficients of the blended historical headings.
    pub head_path: [f32; 2],
}

fn yaw(angle: f32) -> Quat {
    Quat::from_axis_angle(Vec3::Y, crate::observer_turn::phase(angle)).normalized()
}

fn at(rotation: Quat, pivot: Vec3) -> Pose {
    Pose::new(rotation, pivot - rotation.rotate(pivot))
}

fn point(m: &[f32; 16]) -> Vec3 {
    Vec3::new(m[12], m[13], m[14])
}

pub enum Correction {
    Whole(Pose),
    Standing {
        index: BoneIndex,
        hips: Pose,
        spine: Pose,
        chest: Pose,
        feet: FootStart,
        midpoint: Vec3,
    },
}

impl Correction {
    pub fn from_bones(bones: &DrawnBones<'_>, motion: Motion) -> Self {
        let whole = Pose::new(yaw(motion.angle), Vec3::ZERO);
        let player = bones.player();
        let weight = crate::vostok::observer_turn::standing_weight(&player);
        if weight <= 0.0 {
            return Self::Whole(whole);
        }
        let Some(index) = crate::ragdoll::human_bones(player.thread(), bones.skeleton()) else {
            return Self::Whole(whole);
        };
        let matrix = |bone: Bone| {
            let i = u32::from(index[bone.index()]);
            bones.computed(i).then(|| bones.get(i)).flatten()
        };
        let (Some(back), Some(rib), Some(head)) = (matrix(SPIN), matrix(CHEST), matrix(HEAD))
        else {
            return Self::Whole(whole);
        };
        // Stock head hit sphere, in Head coordinates. Preserve the authored
        // basis (scale included) when locating it in model coordinates.
        let axis = |j| head[12 + j] + head[j] * 0.076 + head[4 + j] * 0.016 + head[8 + j] * 0.001;
        let centre = Vec3::new(axis(0usize), axis(1), axis(2));
        let (hips, spine, chest) = solve(motion, weight, point(&back), point(&rib), centre);
        let mut feet = motion.feet;
        for i in 0..2 {
            feet.yaw[i] = motion.angle + (feet.yaw[i] - motion.angle) * weight;
            feet.lift[i] *= weight;
            feet.offset[i] = feet.offset[i].map(|c| c * weight);
        }
        let midpoint = match (matrix(Bone(6)), matrix(Bone(12))) {
            (Some(l), Some(r)) => (point(&l) + point(&r)) * 0.5,
            _ => Vec3::ZERO,
        };
        let drop = [0, 1]
            .into_iter()
            .filter_map(|side| {
                let joints = leg(bones, &index, side)?;
                let target = target(feet, side, joints, midpoint);
                let d = hips.apply(joints.thigh) - target.position;
                let reach =
                    (joints.knee - joints.thigh).length() + (joints.ankle - joints.knee).length();
                let reach = reach - joints.extension_band(reach);
                Some((d.y - sqrt(reach * reach - d.x * d.x - d.z * d.z)).max(0.0))
            })
            .fold(0.0_f32, f32::max)
            .min(0.10);
        let lower = |pose: Pose| Pose::new(pose.rotation, pose.position - Vec3::Y * drop);
        Self::Standing {
            index,
            hips: lower(hips),
            spine: lower(spine),
            chest: lower(chest),
            feet,
            midpoint,
        }
    }

    pub fn hand(&self) -> Pose {
        match self {
            Self::Whole(p) => *p,
            Self::Standing { chest, .. } => *chest,
        }
    }

    pub fn apply(&self, bones: &DrawnBones<'_>) {
        match self {
            Self::Whole(root) => {
                for i in 0..bones.count() {
                    apply(bones, i, *root);
                }
            }
            Self::Standing {
                index,
                hips,
                spine,
                chest,
                feet,
                midpoint,
            } => {
                let legs = [0, 1].map(|side| {
                    leg(bones, index, side)
                        .and_then(|j| leg_corrections(*hips, j, target(*feet, side, j, *midpoint)))
                        .unwrap_or([*hips; 3])
                });
                for (n, i) in index.iter().enumerate() {
                    let p = if (2..14).contains(&n) {
                        let group = match (n - 2) % 6 {
                            0..=2 => 0,
                            3 => 1,
                            _ => 2,
                        };
                        &legs[(n - 2) / 6][group]
                    } else if n < SPIN.index() {
                        hips
                    } else if n < CHEST.index() {
                        spine
                    } else {
                        chest
                    };
                    apply(bones, u32::from(*i), *p);
                }
            }
        }
    }
}

// BONES is the validated parent-before-child table: legs before Spin, then the
// two lower spine joints, then Chest and its children plus the held items.
const CHEST: Bone = Bone(16);
const _: () = assert!(BONES.len() == 69);

fn solve(motion: Motion, weight: f32, back: Vec3, rib: Vec3, head: Vec3) -> (Pose, Pose, Pose) {
    let support = (motion.feet.yaw[0] + motion.feet.yaw[1]) * 0.5;
    let twist = ((support - motion.angle) * 0.72).clamp(-1.25, 1.25) * weight;
    let hips = Pose::new(yaw(motion.angle + twist), Vec3::ZERO);
    let pivot = hips.apply(back);
    let spine = at(yaw(-twist * 0.5), pivot).then(hips);
    let rib_anchor = spine.apply(rib);
    let facing = yaw(motion.angle);
    let chest = Pose::new(facing, rib_anchor - facing.rotate(rib));
    let [c, s] = motion.head_path;
    let target = Vec3::new(c * head.x + s * head.z, 0.0, c * head.z - s * head.x);
    let mut shift = (target - chest.apply(head)) * weight;
    shift.y = 0.0;
    let span = rib_anchor - pivot;
    let len = span.length();
    // Bound the tilt relative to this particular posed spine.
    // When the off-axis head cannot follow the turn through the lower
    // spine alone, let the hips take part of the horizontal weight transfer.
    // The leg solve below plants the boots against this displacement.
    let magnitude = shift.length();
    let limit = len * 0.30;
    let u = ((magnitude - 0.10) / 0.10).clamp(0.0, 1.0);
    let gain = 0.40 * u * u * (3.0 - 2.0 * u);
    let ratio = gain * magnitude / 0.070;
    let square = ratio * ratio;
    let transfer = shift * (gain / sqrt(sqrt(1.0 + square * square)));
    let translate = |p: Pose| Pose::new(p.rotation, p.position + transfer);
    let (hips, spine, chest) = (translate(hips), translate(spine), translate(chest));
    let pivot = pivot + transfer;
    shift -= transfer;
    let magnitude = shift.length();
    if magnitude <= 1e-6 || span.y <= 1e-4 {
        return (hips, spine, chest);
    }
    if magnitude > limit {
        shift = shift * (limit / magnitude);
    }
    let mut aim = span + shift;
    let vertical = span.length_squared() - aim.x * aim.x - aim.z * aim.z;
    if vertical <= 1e-6 {
        return (hips, spine, chest);
    }
    aim.y = sqrt(vertical);
    let a = span * (1.0 / len);
    let b = aim * (1.0 / len);
    let v = a.cross(b);
    let tilt = Quat {
        x: v.x,
        y: v.y,
        z: v.z,
        w: 1.0 + a.dot(b),
    }
    .normalized();
    let bent = at(tilt, pivot).then(spine);
    let translated = Pose::new(chest.rotation, chest.position + aim - span);
    (hips, bent, translated)
}

#[derive(Clone, Copy)]
struct Leg {
    thigh: Vec3,
    knee: Vec3,
    ankle: Vec3,
}

impl Leg {
    // Leave room to bend the knee before reaching full extension. A rig
    // authored with straighter legs keeps at least half its original slack.
    fn extension_band(self, length: f32) -> f32 {
        let slack = (length - (self.ankle - self.thigh).length()).max(0.0);
        (0.024 * length).min(0.5 * slack).max(1e-6)
    }
}

fn leg(bones: &DrawnBones<'_>, index: &BoneIndex, side: usize) -> Option<Leg> {
    let get = |n: usize| {
        let i = u32::from(index[n + side * 6]);
        bones
            .computed(i)
            .then(|| bones.get(i))
            .flatten()
            .map(|m| point(&m))
    };
    Some(Leg {
        thigh: get(2)?,
        knee: get(5)?,
        ankle: get(6)?,
    })
}

fn target(feet: FootStart, side: usize, leg: Leg, midpoint: Vec3) -> Pose {
    let [c, s] = feet.offset[side];
    let shift = Vec3::new(
        c * midpoint.x + s * midpoint.z,
        0.0,
        c * midpoint.z - s * midpoint.x,
    );
    let foot = yaw(feet.yaw[side]);
    Pose::new(
        foot,
        foot.rotate(leg.ankle) + shift + Vec3::Y * (0.035 * feet.lift[side]),
    )
}

fn align(a: Vec3, b: Vec3) -> Option<Quat> {
    let a = a.direction()?;
    let b = b.direction()?;
    let v = a.cross(b);
    let w = 1.0 + a.dot(b);
    if w < 1e-6 {
        let axis = a.any_perpendicular();
        return Some(Quat {
            x: axis.x,
            y: axis.y,
            z: axis.z,
            w: 0.0,
        });
    }
    Some(
        Quat {
            x: v.x,
            y: v.y,
            z: v.z,
            w,
        }
        .normalized(),
    )
}

// Analytic two-link IK. Take the knee plane and the two lengths from the
// authored pose. Clamp an unreachable endpoint to the limb's reachable
// sphere, so a custom stance cannot stretch or invert the leg.
fn leg_corrections(hips: Pose, j: Leg, target: Pose) -> Option<[Pose; 3]> {
    let thigh = hips.apply(j.thigh);
    let upper = j.knee - j.thigh;
    let lower = j.ankle - j.knee;
    let (a, b) = (upper.length(), lower.length());
    if a.min(b) < 1e-5 {
        return None;
    }
    let to_ankle = target.position - thigh;
    let axis = to_ankle.direction()?;
    let distance = to_ankle.length().max((a - b).abs() + 1e-6);
    let band = j.extension_band(a + b);
    let start = a + b - band;
    // At full extension a tiny ankle displacement can move the knee by
    // centimetres. Ease into the limit with a matching first derivative.
    let extra = (distance - start).max(0.0);
    let reach = distance.min(start) + band * extra / (band + extra);
    let along = (a * a - b * b + reach * reach) / (2.0 * reach);
    // Transport the authored knee plane with the whole thigh-to-ankle
    // direction. Projecting the thigh onto the new plane can flip the knee
    // when the thigh crosses the new axis during a reversal.
    let authored_axis = (j.ankle - j.thigh).direction()?;
    let authored_bend = upper
        .reject(authored_axis)
        .direction_or(authored_axis.any_perpendicular());
    let transport = align(hips.rotation.rotate(authored_axis), axis)?;
    let bend = transport.rotate(hips.rotation.rotate(authored_bend));
    let knee = thigh + axis * along + bend * sqrt(a * a - along * along);
    let ankle = thigh + axis * reach;
    let rigid = |r: Quat, old, new| Pose::new(r, new - r.rotate(old));
    let femur = (align(hips.rotation.rotate(upper), knee - thigh)? * hips.rotation).normalized();
    let shin = (align(hips.rotation.rotate(lower), ankle - knee)? * hips.rotation).normalized();
    Some([
        rigid(femur, j.thigh, thigh),
        rigid(shin, j.knee, knee),
        rigid(target.rotation, j.ankle, ankle),
    ])
}

fn apply(bones: &DrawnBones<'_>, index: u32, pose: Pose) {
    if !bones.computed(index) {
        return;
    }
    let Some(mut m) = bones.get(index) else {
        return;
    };
    for (i, row) in m.chunks_exact_mut(4).enumerate() {
        let mut v = pose.rotation.rotate(Vec3::new(row[0], row[1], row[2]));
        if i == 3 {
            v += pose.position;
        }
        row[..3].copy_from_slice(&[v.x, v.y, v.z]);
    }
    bones.set(index, m);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::ragdoll::math::sin_cos;

    #[test]
    fn planted_contact_preserves_joint_lengths_and_boot_orientation() {
        let leg = Leg {
            thigh: Vec3::new(0.10, 0.91, -0.13),
            knee: Vec3::new(0.14, 0.47, 0.03),
            ankle: Vec3::new(0.14, 0.11, -0.17),
        };
        for degrees in [-360.0_f32, -180., -94., -30., 0., 30., 94., 180., 360.] {
            let hips = Pose::new(yaw(degrees.to_radians() * 0.72), Vec3::new(0., -0.05, 0.));
            let goal = Pose::new(yaw(degrees.to_radians()), leg.ankle);
            let [femur, shin, foot] = leg_corrections(hips, leg, goal).unwrap();
            assert!((femur.apply(leg.thigh) - hips.apply(leg.thigh)).length() < 1e-5);
            assert!((femur.apply(leg.knee) - shin.apply(leg.knee)).length() < 1e-5);
            assert!((shin.apply(leg.ankle) - foot.apply(leg.ankle)).length() < 1e-5);
            assert!((foot.apply(leg.ankle) - goal.position).length() < 1e-5);
            assert_eq!(foot.rotation, goal.rotation);
        }
    }

    #[test]
    fn knee_follows_the_ankle_through_the_thigh_axis_and_full_extension() {
        let leg = Leg {
            thigh: Vec3::new(0.0, 0.90, 0.0),
            knee: Vec3::new(0.0, 0.46, 0.10),
            ankle: Vec3::new(0.0, 0.08, 0.0),
        };
        let upper = leg.knee - leg.thigh;
        let length = upper.length() + (leg.ankle - leg.knee).length();
        let knee_at = |offset| {
            let foot = Pose::new(Quat::IDENTITY, leg.thigh + offset);
            let [_, shin, _] = leg_corrections(Pose::IDENTITY, leg, foot).unwrap();
            shin.apply(leg.knee)
        };
        let axis = upper.direction().unwrap();
        let either_side = Vec3::Z * 0.0001;
        assert!(
            (knee_at(axis * 0.65 + either_side) - knee_at(axis * 0.65 - either_side)).length()
                < 0.001
        );
        assert!(
            (knee_at(axis * (length - 0.0005)) - knee_at(axis * (length + 0.0005))).length()
                < 0.003
        );
    }

    #[test]
    fn chest_socket_grip_and_look_remain_connected_through_large_turns() {
        let back = Vec3::new(0.005, 0.947, -0.233);
        let rib = Vec3::new(-0.019, 1.242, -0.240);
        let head = Vec3::new(0.055, 1.553, -0.111);
        for deg in [-360.0_f32, -180.0, -94.0, 30.0, 94.0, 180.0, 360.0] {
            let d = deg.to_radians();
            let (s, c) = sin_cos(d);
            for t in 0..=100 {
                let w = t as f32 / 100.0;
                let sample = Motion {
                    angle: d * w,
                    feet: FootStart {
                        yaw: [d; 2],
                        lift: [0.0; 2],
                        offset: [[0.0; 2]; 2],
                    },
                    head_path: [1.0 + (c - 1.0) * w, s * w],
                };
                let (hips, spine, chest) = solve(sample, 1.0, back, rib, head);
                assert!((spine.apply(back) - hips.apply(back)).length() < 1e-5);
                assert!((chest.apply(rib) - spine.apply(rib)).length() < 1e-5);
                assert!(
                    (chest.rotation.rotate(Vec3::Z) - yaw(sample.angle).rotate(Vec3::Z)).length()
                        < 1e-5
                );
                assert!(chest.apply(head).is_finite());
            }
        }
    }
}
