//! The solver's tests: a made-up standing body on flat ground (Y up).

use super::*;
extern crate std;
use crate::limits::{angle_between, signed_angle};
use crate::shot::{BATTERY_STRIKE_KNOCKBACK, Blow, FORCE_PROTEIN_KNOCKBACK};
use crate::skeleton::{BONES, Bone};

/// A plane at height `floor` (and, if set, a wall at z = `wall` facing -Z).
pub(crate) struct Ground {
    pub floor: f32,
    pub wall: Option<f32>,
    pub queries: usize,
}

impl Ground {
    pub(crate) fn flat() -> Ground {
        Ground {
            floor: 0.0,
            wall: None,
            queries: 0,
        }
    }
}

impl Level for Ground {
    fn sweep(&mut self, from: Vec3, to: Vec3, radius: f32) -> Sweep {
        self.queries += 1;
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        // the floor: the sphere's bottom reaches it
        let (a, b) = (from.y - radius - self.floor, to.y - radius - self.floor);
        if a <= 0.0 || b < 0.0 {
            let t = if a <= 0.0 { 0.0 } else { a / (a - b) };
            let p = from.lerp(to, t);
            best = Some((t, Vec3::new(p.x, self.floor, p.z), Vec3::Y));
        }
        if let Some(wall) = self.wall {
            let (a, b) = (wall - (from.z + radius), wall - (to.z + radius));
            if a <= 0.0 || b < 0.0 {
                let t = if a <= 0.0 { 0.0 } else { a / (a - b) };
                if best.is_none_or(|(bt, ..)| t < bt) {
                    let p = from.lerp(to, t);
                    best = Some((t, Vec3::new(p.x, p.y, wall), -Vec3::Z));
                }
            }
        }
        match best {
            Some((_, point, normal)) => Sweep::Hit { point, normal },
            None => Sweep::Clear,
        }
    }
}

fn at(name: &str) -> Vec3 {
    let (x, y, z) = match name {
        "Root" => (0.0, 0.0, 0.0),
        "Hip" => (0.0, 1.0, 0.0),
        "LeftUpLeg" => (0.1, 0.95, 0.0),
        "LeftKnee" => (0.1, 0.53, 0.0),
        "LeftLeg" => (0.1, 0.52, 0.0),
        "LeftFoot" => (0.1, 0.09, 0.0),
        "LeftToe" => (0.1, 0.03, 0.14),
        "Spin" => (0.0, 1.1, 0.0),
        "Spin_1" => (0.0, 1.22, 0.0),
        "Chest" => (0.0, 1.34, 0.0),
        "LeftClavicle" => (0.04, 1.48, 0.0),
        "LeftArm" => (0.19, 1.45, 0.0),
        "LeftForeArm" => (0.21, 1.17, 0.03),
        "LeftHand" => (0.22, 0.93, 0.06),
        "Neck" => (0.0, 1.53, 0.0),
        "Head" => (0.0, 1.62, 0.0),
        "Weapon" => (-0.2, 1.0, 0.3),
        "Item" => (0.0, 1.64, 0.08),
        _ => return Vec3::new(f32::NAN, 0.0, 0.0),
    };
    Vec3::new(x, y, z)
}

/// The made-up skeleton: every bone at its place (Right mirrors Left; a
/// bone not listed sits 2 cm from its parent), every rotation `turn`.
pub(crate) fn standing(turn: Quat, shift: Vec3) -> Skeleton {
    let mut out = [Pose::IDENTITY; BONE_COUNT];
    for (i, (name, parent)) in BONES.iter().enumerate() {
        let mirrored = name.strip_prefix("Right").map(|rest| {
            let p = at(&["Left", rest].concat());
            Vec3::new(-p.x, p.y, p.z)
        });
        let p = mirrored.unwrap_or_else(|| at(name));
        let p = if p.is_finite() {
            p
        } else {
            out[parent.expect("the root is listed") as usize].position + Vec3::new(0.0, 0.0, 0.02)
        };
        out[i] = Pose::new(turn, p);
    }
    for pose in out.iter_mut() {
        pose.position = turn.rotate(pose.position) + shift;
    }
    out
}

fn start<'a>(
    now: &'a Skeleton,
    before: &'a DriverBones,
    cause: Cause,
    gun: Option<GunShape>,
) -> Start<'a> {
    Start {
        now,
        before,
        dt: 1.0 / 60.0,
        up: Vec3::Y,
        cause,
        gun,
        headwear: None,
        stood_on: Some((Vec3::ZERO, Vec3::Y)),
        hits: &[],
        pin: None,
        load: [0.0; PARTS],
        velocity: Vec3::ZERO,
    }
}

const SHOT: Cause = Cause::Body {
    part: Part::Torso,
    direction: Vec3::new(0.0, 0.0, -1.0),
    heavy: false,
};
const GUN: GunShape = GunShape::RIFLE;

#[test]
fn headwear_starts_on_the_head_then_falls_separately_and_settles_above_ground() {
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let mut input = start(&now, &before, Cause::Unknown, None);
    assert!(Ragdoll::new(&input).unwrap().headwear_pose().is_none());
    input.headwear = Some(HeadwearShape::ShotOff);
    let mut body = Ragdoll::new(&input).unwrap();
    assert!((body.headwear_pose().unwrap().0.position - now[HEAD.index()].position).length() < 1e-5);
    let mut ground = Ground::flat();
    run(&mut body, &mut ground, None, |r| {
        let hat = r.headwear.body().unwrap();
        assert!(hat.pose.is_finite());
        for end in [
            hat.shape.ends(hat.pose).0,
            hat.shape.ends(hat.pose).1,
        ] {
            assert!(
                end.y >= hat.shape.radius - 0.02,
                "helmet penetrated the floor"
            );
        }
    });
    let mut drawn = now;
    body.draw(&mut drawn);
    assert!(
        (body.headwear_pose().unwrap().0.position - drawn[HEAD.index()].position).length() > 0.15
    );
    assert!(body.headwear.body().unwrap().pose.position.y < 0.2);
}

#[test]
fn a_headshot_body_stays_down_while_its_muscles_fade() {
    // The headshot's muscles fade fastest; a body still creeping when their
    // strength's exponent passed 50 was flung metres up (exp_neg grew there).
    let hits = [looks5()[2].1];
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let mut input = start(&now, &before, Cause::Unknown, Some(GUN));
    input.hits = &hits;
    let mut body = Ragdoll::new(&input).unwrap();
    let mut ground = Ground::flat();
    let mut t = 0.0;
    while t < 8.0 {
        if body.step(1.0 / 60.0, None, &mut ground) == Motion::Settled {
            break;
        }
        t += 1.0 / 60.0;
        if t > 1.5 {
            let top = body
                .bodies
                .iter()
                .map(|b| b.pose.position.y)
                .fold(0.0, f32::max);
            assert!(top < 0.6, "a part {top:.2} m up at {t:.2} s");
        }
    }
}

/// Runs at 60 frames a second until settled; the seconds it took.
fn run(
    ragdoll: &mut Ragdoll,
    ground: &mut Ground,
    clip: Option<&DriverBones>,
    mut each: impl FnMut(&Ragdoll),
) -> f32 {
    let mut t = 0.0;
    loop {
        let motion = ragdoll.step(1.0 / 60.0, clip, ground);
        t += 1.0 / 60.0;
        each(ragdoll);
        if motion == Motion::Settled {
            return t;
        }
        assert!(t < 10.0, "never settled");
    }
}

fn joint_gaps(r: &Ragdoll) -> f32 {
    r.joints
        .iter()
        .map(|j| {
            let p = &r.bodies[j.parent.index()];
            let c = &r.bodies[j.child.index()];
            (p.pose.apply(j.anchor_parent) - c.pose.apply(j.anchor_child)).length()
        })
        .fold(0.0, max)
}

#[test]
fn the_rig_draws_the_death_pose_back_and_parts_of_inverts_it() {
    let now = standing(
        Quat::from_axis_angle(Vec3::Y, 0.7),
        Vec3::new(3.0, 2.0, -1.0),
    );
    let before = driver_bones(&now);
    let ragdoll = Ragdoll::new(&start(&now, &before, Cause::Unknown, Some(GUN))).unwrap();
    let mut drawn = [Pose::IDENTITY; BONE_COUNT];
    ragdoll.draw(&mut drawn);
    for i in 0..BONE_COUNT {
        assert!(
            (drawn[i].position - now[i].position).length() < 1e-4,
            "{}",
            Bone(i as u8).name()
        );
        assert!(
            drawn[i].rotation.dot(now[i].rotation).abs() > 0.9999,
            "{}",
            Bone(i as u8).name()
        );
    }
    let back = ragdoll.rig().parts_of(&driver_bones(&now));
    let (parts, _) = ragdoll.poses();
    for (a, b) in back.iter().zip(parts.iter()) {
        assert!((a.position - b.position).length() < 1e-4);
    }
    assert!(joint_gaps(&ragdoll) < 1e-4);
    // the start's motion: none, the poses being the same
    assert!(
        ragdoll
            .bodies
            .iter()
            .all(|b| b.velocity.length() < 1e-3 && b.spin.length() < 1e-3)
    );
}

#[test]
fn a_shot_body_falls_and_settles_on_flat_ground() {
    let mut times = std::vec::Vec::new();
    for (turn, cause) in [
        (0.0, SHOT),
        (1.3, SHOT),
        (
            2.5,
            Cause::Body {
                part: Part::LeftThigh,
                direction: Vec3::X,
                heavy: true,
            },
        ),
        (
            0.4,
            Cause::Head {
                direction: Vec3::new(0.0, 0.0, 1.0),
            },
        ),
        (
            -1.0,
            Cause::Blast {
                centre: Vec3::new(1.0, 0.0, 0.5),
            },
        ),
    ] {
        let now = standing(Quat::from_axis_angle(Vec3::Y, turn), Vec3::ZERO);
        let before = driver_bones(&now);
        let mut ragdoll = Ragdoll::new(&start(&now, &before, cause, Some(GUN))).unwrap();
        let mut ground = Ground::flat();
        let mut lowest = f32::MAX;
        let mut landed = None;
        let t = run(&mut ragdoll, &mut ground, None, |r| {
            for b in r.bodies.iter().chain(r.gun.iter()) {
                let (a, c) = b.shape.ends(b.pose);
                lowest = lowest.min(a.y.min(c.y) - b.shape.radius);
            }
            if landed.is_none() && r.bodies[Part::Pelvis.index()].pose.position.y < 0.35 {
                landed = Some(r.age);
            }
        });
        times.push((landed.expect("it fell"), t));
        // it fell: the pelvis near the ground, nothing deep in it
        let pelvis = ragdoll.bodies[Part::Pelvis.index()].pose.position;
        assert!(pelvis.y < 0.45, "{cause:?}: pelvis at {pelvis:?}");
        assert!(lowest > -0.04, "{cause:?}: sank to {lowest}");
        assert!(
            joint_gaps(&ragdoll) < 0.02,
            "{cause:?}: joints apart by {}",
            joint_gaps(&ragdoll)
        );
    }
    // (landed, settled): down within a second; at rest within 3.5 s of
    // landing, and within 4 s of the death
    assert!(
        times
            .iter()
            .all(|&(landed, settled)| landed < 1.0 && settled - landed < 3.5 && settled < 4.0),
        "{times:?} s"
    );
}

/// Every joint within its limit (a few degrees of give).
fn within_limits(r: &Ragdoll, slack: f32) -> Result<(), (Part, f32, f32)> {
    for j in r.joints.iter() {
        let p = &r.bodies[j.parent.index()];
        let c = &r.bodies[j.child.index()];
        match j.limit {
            Limit::Swing {
                cone,
                axis_parent,
                forward_parent,
                axis_child,
                ..
            } => {
                let a = p.pose.rotation.rotate(axis_parent);
                let b = c.pose.rotation.rotate(axis_child);
                let angle = angle_between(a, b);
                if let Some(toward) = b.reject(a).direction() {
                    let reach = cone.reach(toward, p.pose.rotation.rotate(forward_parent));
                    if angle > reach + slack {
                        return Err((j.child, angle, reach));
                    }
                }
            }
            Limit::Hinge {
                hinge_parent,
                limb_parent,
                limb_child,
                min,
                max,
                ..
            } => {
                let h = p.pose.rotation.rotate(hinge_parent);
                let a = p
                    .pose
                    .rotation
                    .rotate(limb_parent)
                    .reject(h)
                    .direction()
                    .unwrap();
                let b = c
                    .pose
                    .rotation
                    .rotate(limb_child)
                    .reject(h)
                    .direction()
                    .unwrap();
                let phi = signed_angle(a, b, h);
                if phi < min - slack || phi > max + slack {
                    return Err((j.child, phi, max));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn joint_limits_hold_through_a_violent_fall() {
    // dropped from 3 m, spun hard, against a wall
    let now = standing(
        Quat::from_axis_angle(Vec3::Y, 0.3),
        Vec3::new(0.0, 3.0, 0.0),
    );
    let mut before = driver_bones(&now);
    for (i, b) in before.iter_mut().enumerate() {
        // each part was elsewhere a frame ago: wild start speeds (clamped)
        b.position += Vec3::new((i as f32 * 1.7).sin(), (i as f32).cos(), 0.5) * 0.4;
    }
    let mut ragdoll = Ragdoll::new(&start(&now, &before, SHOT, Some(GUN))).unwrap();
    // the start speed is clamped; the shot adds 2 m/s to the torso and 0.4 to each
    assert!(
        ragdoll
            .bodies
            .iter()
            .all(|b| b.velocity.length() <= START_SPEED + 2.4 + 1e-3)
    );
    let mut ground = Ground {
        floor: 0.0,
        wall: Some(0.6),
        queries: 0,
    };
    let mut worst = 0.0f32;
    run(&mut ragdoll, &mut ground, None, |r| {
        if let Err((part, angle, limit)) = within_limits(r, degrees(8.0)) {
            panic!(
                "{part:?} at {} degrees, limit {}",
                angle.to_degrees(),
                limit.to_degrees()
            );
        }
        worst = worst.max(joint_gaps(r));
        for b in r.bodies.iter() {
            assert!(
                b.pose.position.z < 0.6,
                "through the wall: {:?}",
                b.pose.position
            );
        }
    });
    // (a moment's stretch on the impact into the wall's foot, each capsule
    // end on its own plane; together again at rest)
    assert!(worst < 0.07, "joints apart by {worst}");
    assert!(
        joint_gaps(&ragdoll) < 0.01,
        "apart at rest by {}",
        joint_gaps(&ragdoll)
    );
    within_limits(&ragdoll, degrees(3.0)).unwrap();
}

#[test]
fn the_drive_follows_the_clip_then_lets_go() {
    // the clip bends the left elbow: with the arms' drive the forearm turns with it
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let mut bent = before;
    let fore = Part::LeftForearm.index();
    bent[fore].rotation = Quat::from_axis_angle(Vec3::X, -1.2) * bent[fore].rotation;
    let mut ragdoll = Ragdoll::new(&start(&now, &before, Cause::Unknown, None)).unwrap();
    let mut ground = Ground::flat();
    let relative = |r: &Ragdoll| {
        let upper = r.bodies[Part::LeftUpperArm.index()].pose.rotation;
        let fore = r.bodies[Part::LeftForearm.index()].pose.rotation;
        upper.conjugate() * fore
    };
    let rest = relative(&ragdoll);
    for _ in 0..6 {
        ragdoll.step(1.0 / 60.0, Some(&bent), &mut ground);
    }
    let turned = relative(&ragdoll).rotation_from(rest).length();
    assert!(turned > 0.3, "the elbow followed the clip by {turned} rad");
    // the muscles: every one weakens from the start, all the time (no
    // phase); the legs are strongest and last longest; a headshot is limp
    let m = |cause, kind, child| muscle(cause, kind, child, 0.0);
    let knee = m(Cause::Unknown, JointKind::Knee, Part::LeftShin);
    let waist = m(Cause::Unknown, JointKind::Waist, Part::Torso);
    let elbow = m(Cause::Unknown, JointKind::Elbow, Part::LeftForearm);
    for t in [0.05f32, 0.2, 0.4, 0.8] {
        assert!(
            knee.strength(t) < knee.strength(t - 0.05),
            "the legs weaken all the time"
        );
        assert!(knee.strength(t) * knee.stiffness > waist.strength(t) * waist.stiffness);
        assert!(waist.strength(t) * waist.stiffness > elbow.strength(t) * elbow.stiffness);
    }
    let hit = Cause::Body {
        part: Part::LeftThigh,
        direction: Vec3::X,
        heavy: false,
    };
    let left = muscle(hit, JointKind::Knee, Part::LeftShin, 0.0);
    let right = muscle(hit, JointKind::Knee, Part::RightShin, 0.0);
    assert!(
        left.strength(0.3) < right.strength(0.3),
        "the hit leg gives first"
    );
    assert!(
        muscle(hit, JointKind::Knee, Part::RightShin, 60.0).strength(0.0) < right.strength(0.0),
        "a strong hit weakens"
    );
    let head = m(
        Cause::Head { direction: Vec3::X },
        JointKind::Knee,
        Part::LeftShin,
    );
    assert_eq!(head.strength(0.35), 0.0);
}

/// A death by `hits` (the killing one last) with `load` kg on the parts:
/// the ragdoll and its parts' poses every 1/60 s for `frames` frames.
fn fall(hits: &[crate::shot::Hit], load: [f32; PARTS], frames: usize) -> std::vec::Vec<PartPoses> {
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let mut s = start(&now, &before, Cause::Unknown, None);
    s.hits = hits;
    s.load = load;
    let mut ragdoll = Ragdoll::new(&s).unwrap();
    let mut ground = Ground::flat();
    let mut out = std::vec![ragdoll.poses().0];
    for _ in 0..frames {
        ragdoll.step(1.0 / 60.0, None, &mut ground);
        out.push(ragdoll.poses().0);
    }
    out
}

fn moved(poses: &[PartPoses], part: Part, frame: usize) -> Vec3 {
    poses[frame][part.index()].position - poses[0][part.index()].position
}

/// The knee's bend, rad (the angle between thigh and shin).
fn knee_bend(poses: &PartPoses) -> f32 {
    let thigh = poses[Part::LeftThigh.index()].rotation.rotate(Vec3::X);
    let shin = poses[Part::LeftShin.index()].rotation.rotate(Vec3::X);
    angle_between(thigh, shin)
}

/// The owner's asks (2026-10-26): the bullet's momentum decides the fall
/// (away from the shooter, the part hit leading), and the legs move as a
/// powered ragdoll: they give way progressively, no stilts.
#[test]
fn the_killing_shot_decides_the_fall() {
    let looks = looks();
    let none = [0.0; PARTS];
    // from the front: backwards (-z), the pelvis and the head both
    let front = fall(&[looks[0].1], none, 120);
    assert!(
        moved(&front, Part::Head, 60).z < -0.4,
        "a front shot falls back: {:?}",
        moved(&front, Part::Head, 60)
    );
    assert!(moved(&front, Part::Pelvis, 90).z < -0.05);
    // from the side: sideways (+x)
    let side = fall(&[looks[1].1], none, 120);
    assert!(
        moved(&side, Part::Head, 60).x > 0.3,
        "a side shot falls sideways: {:?}",
        moved(&side, Part::Head, 60)
    );
    assert!(moved(&side, Part::Head, 60).x.abs() > moved(&side, Part::Head, 60).z.abs());
    // the head: snapped back at once, ahead of the chest
    let head = fall(&[looks[2].1], none, 30);
    let snap = moved(&head, Part::Head, 6).z - moved(&head, Part::Torso, 6).z;
    assert!(snap < -0.03, "a headshot snaps the head back: {snap}");
    // a leg hit kicks that leg
    let leg = crate::shot::Hit {
        point: Vec3::new(0.1, 0.3, 0.08),
        impulse: crate::shot::impulse(Vec3::new(0.0, 0.0, -1.0), 0.02, 800.0),
        blow: None,
    };
    let kicked = fall(&[leg], none, 12);
    assert!(
        moved(&kicked, Part::LeftShin, 6).z < moved(&kicked, Part::RightShin, 6).z - 0.02,
        "the left shin is kicked back: {:?} against {:?}",
        moved(&kicked, Part::LeftShin, 6),
        moved(&kicked, Part::RightShin, 6)
    );
    // no shot: no push (the motion the clip had, none here)
    let still = fall(&[], none, 1);
    assert!(
        Part::ALL
            .iter()
            .all(|&p| moved(&still, p, 1).length() < 0.01)
    );
}

#[test]
fn a_running_body_carries_its_momentum() {
    // shot from the front while running forward (+z) at 5 m/s: it goes on
    // forward past where it died, instead of dropping there
    let front = looks()[0].1;
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let hits = [front];
    let run = |velocity: Vec3| {
        let mut s = start(&now, &before, Cause::Unknown, None);
        s.hits = &hits;
        s.velocity = velocity;
        let mut ragdoll = Ragdoll::new(&s).unwrap();
        let mut ground = Ground::flat();
        for _ in 0..90 {
            ragdoll.step(1.0 / 60.0, None, &mut ground);
        }
        ragdoll.poses().0[Part::Pelvis.index()].position
    };
    let standing_still = run(Vec3::ZERO);
    let running = run(Vec3::new(0.0, 0.0, 5.0));
    assert!(
        running.z > standing_still.z + 0.5 && running.z > 0.3,
        "the running body slides on: {running:?} against {standing_still:?}"
    );
}

#[test]
fn the_legs_give_way_progressively_within_a_second() {
    // a body shot from the side (the legs buckle under it as it goes)
    let side = fall(&[looks()[1].1], [0.0; PARTS], 90);
    let pelvis = |f: usize| side[f][Part::Pelvis.index()].position.y;
    assert!(
        pelvis(60) < 0.6,
        "down by 1 s: the pelvis at {}",
        pelvis(60)
    );
    // the knee bends on every 0.1 s step of the first 0.6 s, none frozen
    let bends: std::vec::Vec<f32> = (0..=6).map(|k| knee_bend(&side[k * 6])).collect();
    std::println!(
        "knee every 0.1 s {:.2?} rad, pelvis {:.2?}",
        bends,
        (0..=6).map(|k| pelvis(k * 6)).collect::<std::vec::Vec<_>>()
    );
    for w in bends.windows(2) {
        assert!(
            w[1] > w[0] + degrees(2.0),
            "the knee bends steadily (no stilts): {bends:?}"
        );
    }
}

#[test]
fn equipment_and_ammo_change_the_knock() {
    let looks = looks();
    let front = looks[0].1;
    // a heavy kit (an exo-suit's 25 kg on the chest, 10 on the pelvis) is
    // knocked less than none
    let mut heavy = [0.0; PARTS];
    heavy[Part::Torso.index()] = 25.0;
    heavy[Part::Pelvis.index()] = 10.0;
    let light = fall(&[front], [0.0; PARTS], 12);
    let loaded = fall(&[front], heavy, 12);
    assert!(
        moved(&loaded, Part::Torso, 12).z > moved(&light, Part::Torso, 12).z + 0.01,
        "the heavy kit is knocked less: {:?} against {:?}",
        moved(&loaded, Part::Torso, 12),
        moved(&light, Part::Torso, 12)
    );
    // a sniper round (7.62x54) knocks harder than a pistol's (9x18)
    let shot = |mass: f32, speed: f32| crate::shot::Hit {
        point: front.point,
        impulse: crate::shot::impulse(Vec3::new(0.0, 0.0, -1.0), mass, speed),
        blow: None,
    };
    let sniper = fall(&[shot(0.1, 800.0)], [0.0; PARTS], 12);
    let pistol = fall(&[shot(0.02, 315.0)], [0.0; PARTS], 12);
    assert!(moved(&sniper, Part::Torso, 12).z < moved(&pistol, Part::Torso, 12).z - 0.02);
}

#[test]
fn degenerate_input_gives_no_nan() {
    // every bone at one point, zero rotations
    let mut collapsed = [Pose::new(Quat::IDENTITY, Vec3::new(1.0, 0.5, 1.0)); BONE_COUNT];
    let before = driver_bones(&collapsed);
    let mut ragdoll = Ragdoll::new(&start(&collapsed, &before, SHOT, Some(GUN))).unwrap();
    let mut ground = Ground::flat();
    for dt in [0.0, -1.0, f32::NAN, 1e9, 1.0 / 60.0, 1.0 / 60.0] {
        ragdoll.step(dt, None, &mut ground);
        let (parts, gun) = ragdoll.poses();
        assert!(parts.iter().all(|p| p.is_finite()) && gun.is_none_or(|g| g.is_finite()));
    }
    run(&mut ragdoll, &mut ground, None, |r| {
        assert!(r.poses().0.iter().all(|p| p.is_finite()))
    });
    // a NaN or an infinite bone: no ragdoll (the game's clip is drawn)
    collapsed[5].position.x = f32::NAN;
    assert!(Ragdoll::new(&start(&collapsed, &before, SHOT, None)).is_none());
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let mut bad = driver_bones(&now);
    bad[2].rotation.w = f32::INFINITY;
    assert!(Ragdoll::new(&start(&now, &bad, SHOT, None)).is_none());
    // a NaN clip target is ignored, a zero up is refused
    let mut ragdoll = Ragdoll::new(&start(&now, &driver_bones(&now), SHOT, None)).unwrap();
    let mut nan_clip = driver_bones(&now);
    nan_clip[0].position.y = f32::NAN;
    ragdoll.step(1.0 / 60.0, Some(&nan_clip), &mut ground);
    assert!(ragdoll.poses().0.iter().all(|p| p.is_finite()));
    let mut s = start(&now, &before, SHOT, None);
    s.up = Vec3::ZERO;
    assert!(Ragdoll::new(&s).is_none());
}

#[test]
fn queries_a_frame_are_bounded_and_few_on_the_ground() {
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let mut ground = Ground::flat();
    let mut ragdoll = Ragdoll::new(&start(&now, &before, SHOT, Some(GUN))).unwrap();
    let mut per_frame = std::vec::Vec::new();
    loop {
        let asked = ground.queries;
        let motion = ragdoll.step(1.0 / 60.0, None, &mut ground);
        per_frame.push(ground.queries - asked);
        if motion == Motion::Settled {
            break;
        }
    }
    // at most two rays (under and beside) at both ends of every body, and
    // fewer than one a body over the last half second (on the ground, most
    // bodies keep their plane)
    assert!(
        per_frame.iter().all(|&n| n <= 2 * 2 * (PARTS + 1)),
        "{per_frame:?}"
    );
    let tail = &per_frame[per_frame.len() - 30..];
    assert!(tail.iter().sum::<usize>() < 30 * (PARTS + 1), "{tail:?}");
}

#[test]
fn closest_points_of_segments() {
    let (a, b) = closest_points(
        Vec3::ZERO,
        Vec3::X,
        Vec3::new(0.5, 1.0, -1.0),
        Vec3::new(0.5, 1.0, 1.0),
    );
    assert!((a - Vec3::new(0.5, 0.0, 0.0)).length() < 1e-6);
    assert!((b - Vec3::new(0.5, 1.0, 0.0)).length() < 1e-6);
    let (a, b) = closest_points(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
    assert_eq!((a, b), (Vec3::ZERO, Vec3::ZERO));
}

#[test]
#[ignore = "a trace for tuning: cargo test -p ragdoll trace -- --ignored --nocapture"]
fn trace() {
    extern crate std;
    use std::println;
    let now = standing(Quat::from_axis_angle(Vec3::Y, 2.5), Vec3::ZERO);
    let before = driver_bones(&now);
    let mut ragdoll = Ragdoll::new(&start(
        &now,
        &before,
        Cause::Body {
            part: Part::LeftThigh,
            direction: Vec3::X,
            heavy: true,
        },
        Some(GUN),
    ))
    .unwrap();
    let mut ground = Ground::flat();
    let mut frame = 0;
    run(&mut ragdoll, &mut ground, None, |r| {
        frame += 1;
        if (0..0).contains(&frame) {
            for i in [7usize, 8, 9, 10] {
                let b = &r.bodies[i];
                println!(
                    "  {i} pos {:.4} {:.4} {:.4} spin {:.3} {:.3} {:.3} contact {:?}",
                    b.pose.position.x,
                    b.pose.position.y,
                    b.pose.position.z,
                    b.spin.x,
                    b.spin.y,
                    b.spin.z,
                    matches!(b.contacts[0], Contact::Plane { .. })
                );
            }
        }
        if frame % 3 == 0 {
            let mut fastest = (0.0, 0.0, 0);
            for (i, b) in r.bodies.iter().chain(r.gun.iter()).enumerate() {
                let (v, w) = (b.velocity.length(), b.spin.length());
                if v + w * 0.1 > fastest.0 + fastest.1 * 0.1 {
                    fastest = (v, w, i);
                }
            }
            let mut kinetic = 0.0;
            let mut potential = 0.0;
            for b in r.bodies.iter() {
                let m = 1.0 / b.inverse_mass;
                let local = b.pose.rotation.conjugate().rotate(b.spin);
                let inertia = Vec3::new(
                    1.0 / b.inverse_inertia.x,
                    1.0 / b.inverse_inertia.y,
                    1.0 / b.inverse_inertia.z,
                );
                kinetic += 0.5 * m * b.velocity.length_squared()
                    + 0.5 * local.dot(local.mul_each(inertia));
                potential += m * GRAVITY * b.pose.position.y;
            }
            println!(
                "t {:.2} pelvis y {:.2} fastest {:?} kinetic {kinetic:.1} total {:.1}",
                r.age,
                r.bodies[0].pose.position.y,
                fastest,
                kinetic + potential
            );
        }
    });
}

#[test]
#[ignore = "a measurement: cargo test -p ragdoll rest_report -- --ignored --nocapture"]
fn rest_report() {
    use crate::ragdoll::scenes::{largest_move, scenes};
    for jitter in [false, true] {
        for mut scene in scenes() {
            let now = standing(Quat::IDENTITY, Vec3::ZERO);
            let before = driver_bones(&now);
            let cause = Cause::Body {
                part: Part::Torso,
                direction: Vec3::new(0.0, 0.0, 1.0),
                heavy: false,
            };
            let mut r = Ragdoll::new(&start(&now, &before, cause, Some(GUN))).unwrap();
            let mut last = r.poses().0;
            let mut t = 0.0;
            let mut moves = std::vec::Vec::new();
            let mut settled = None;
            let mut n = 0;
            while t < 8.0 {
                n += 1;
                let dt = if jitter {
                    [1.0 / 30.0, 1.0 / 144.0, 1.0 / 60.0, 1.0 / 45.0][n % 4]
                } else {
                    1.0 / 60.0
                };
                let m = r.step(dt, None, &mut scene);
                t += dt;
                let p = r.poses().0;
                moves.push((t, largest_move(&last, &p, &r.bodies) / dt));
                if std::env::var("SPIKES").is_ok()
                    && t > 1.8
                    && largest_move(&last, &p, &r.bodies) / dt > 0.8
                {
                    let worst = (0..PARTS)
                        .max_by(|&a, &b| {
                            (p[a].position - last[a].position)
                                .length()
                                .total_cmp(&(p[b].position - last[b].position).length())
                        })
                        .unwrap();
                    std::println!(
                        "  {} t {t:.3} dt {dt:.4} part {:?} moved {:.4} at {:?}",
                        scene.name,
                        Part::ALL[worst],
                        (p[worst].position - last[worst].position).length(),
                        p[worst].position
                    );
                }
                last = p;
                if m == Motion::Settled {
                    settled = Some(t);
                    break;
                }
            }
            let window = |a: f32, b: f32| {
                moves
                    .iter()
                    .filter(|m| m.0 >= a && m.0 < b)
                    .map(|m| m.1)
                    .fold(0.0f32, f32::max)
            };
            std::println!(
                "{:8} jitter {jitter:5}: settled {settled:?}, fastest end speed 1-1.5 s {:.2}, 1.5-2 s {:.2}, 2-3 s {:.2}, 3-5 s {:.2}, pelvis y {:.2}",
                scene.name,
                window(1.0, 1.5),
                window(1.5, 2.0),
                window(2.0, 3.0),
                window(3.0, 5.0),
                r.bodies[0].pose.position.y
            );
        }
    }
}

#[test]
#[ignore = "a trace: cargo test -p ragdoll rest_trace -- --ignored --nocapture"]
fn rest_trace() {
    use crate::ragdoll::scenes::scenes;
    let which = std::env::var("SCENE").unwrap_or("flat".into());
    let mut scene = scenes().into_iter().find(|s| s.name == which).unwrap();
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let cause = Cause::Body {
        part: Part::Torso,
        direction: Vec3::new(0.0, 0.0, 1.0),
        heavy: false,
    };
    let mut r = Ragdoll::new(&start(&now, &before, cause, Some(GUN))).unwrap();
    let jitter = std::env::var("JITTER").is_ok();
    for n in 0..300 {
        let dt = if jitter {
            [1.0 / 30.0, 1.0 / 144.0, 1.0 / 60.0, 1.0 / 45.0][(n + 1) % 4]
        } else {
            1.0 / 60.0
        };
        let m = r.step(dt, None, &mut scene);
        if n >= 90 && n % 3 == 0 {
            let mut line = std::format!("{:.2}", r.age);
            for b in r.bodies.iter() {
                let cs = |c: Contact| match c {
                    Contact::Plane { normal, point } => std::format!(
                        "{:.0}{:.0}{:.0}@{:.2}",
                        normal.x * 9.0,
                        normal.y * 9.0,
                        normal.z * 9.0,
                        point.y
                    ),
                    Contact::Free => "free".into(),
                };
                let c = std::format!("{}/{}", cs(b.contacts[0]), cs(b.contacts[1]));
                line += &std::format!(
                    " | {:.2} {c} {:.3},{:.3},{:.3}",
                    b.end_speed(),
                    b.pose.position.x,
                    b.pose.position.y,
                    b.pose.position.z
                );
            }
            std::println!("{line}");
        }
        if m == Motion::Settled {
            std::println!("settled {:.2}", r.age);
            break;
        }
    }
}

/// The three looks the owner judges: a rifle round (5.45x39) in the chest
/// from the front, in the chest from the side, in the head from the front.
pub(crate) fn looks() -> [(&'static str, crate::shot::Hit); 3] {
    let rifle = |d: Vec3| crate::shot::impulse(d, 0.02, 800.0);
    [
        (
            "front",
            crate::shot::Hit {
                point: Vec3::new(0.0, 1.3, 0.12),
                impulse: rifle(Vec3::new(0.0, 0.0, -1.0)),
                blow: None,
            },
        ),
        (
            "side",
            crate::shot::Hit {
                point: Vec3::new(-0.15, 1.3, 0.0),
                impulse: rifle(Vec3::new(1.0, 0.0, 0.0)),
                blow: None,
            },
        ),
        (
            "head",
            crate::shot::Hit {
                point: Vec3::new(0.0, 1.66, 0.09),
                impulse: rifle(Vec3::new(0.0, 0.0, -1.0)),
                blow: None,
            },
        ),
    ]
}

#[test]
#[ignore = "render dump: RAGDOLL_DUMP=<file> cargo test -p ragdoll render_dump -- --ignored"]
fn render_dump() {
    use std::io::Write;
    let out = std::env::var("RAGDOLL_DUMP").unwrap();
    let mut file = std::fs::File::create(out).unwrap();
    for (name, hit) in looks() {
        let now = standing(Quat::IDENTITY, Vec3::ZERO);
        let before = driver_bones(&now);
        let hits = [hit];
        let mut s = start(&now, &before, Cause::Unknown, Some(GUN));
        s.hits = &hits;
        let mut r = Ragdoll::new(&s).unwrap();
        let mut ground = Ground::flat();
        let mut frames = std::vec::Vec::new();
        for _ in 0..240 {
            let mut caps = std::vec::Vec::new();
            for b in r.bodies.iter().chain(r.gun.iter()) {
                let (a, c) = b.shape.ends(b.pose);
                caps.push(std::format!(
                    "[{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3}]",
                    a.x,
                    a.y,
                    a.z,
                    c.x,
                    c.y,
                    c.z,
                    b.shape.radius
                ));
            }
            frames.push(std::format!("[{}]", caps.join(",")));
            r.step(1.0 / 60.0, None, &mut ground);
        }
        writeln!(
            file,
            "{{\"name\":\"{name}\",\"frames\":[{}]}}",
            frames.join(",")
        )
        .unwrap();
    }
}

#[test]
fn the_start_report_says_what_pushed_it() {
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let hits = [looks()[0].1];
    let mut s = start(&now, &before, Cause::Unknown, None);
    s.hits = &hits;
    s.velocity = Vec3::new(0.0, 0.0, 3.0);
    let r = Ragdoll::new(&s).unwrap().report();
    assert_eq!((r.cause, r.hits), (1, 1));
    assert!(
        (r.push - 12.8).abs() < 0.01 && r.knock > 0.2 && (r.speed - 3.0).abs() < 1e-4,
        "{r:?}"
    );
    assert!(r.mass > 60.0 && r.strengths[0] > 0.5);
    let r = Ragdoll::new(&start(&now, &before, Cause::Unknown, None))
        .unwrap()
        .report();
    assert_eq!(
        (r.cause, r.hits, r.push, r.knock),
        (0, 0, 0.0, 0.0),
        "no bullet: no push"
    );
    s.hits = &[];
    s.cause = Cause::Head { direction: Vec3::X };
    assert_eq!(Ragdoll::new(&s).unwrap().report().cause, 2);
}

/// The owner's five looks for 464d: a rifle round from the front, from the
/// side, in the head, a sniper's round in the chest from the front, and a
/// rifle round from the front into a body running forward at 5 m/s.
pub(crate) fn looks5() -> [(&'static str, crate::shot::Hit, Vec3); 5] {
    let rifle = |d: Vec3| crate::shot::impulse(d, 0.02, 800.0);
    let back = Vec3::new(0.0, 0.0, -1.0);
    [
        (
            "front",
            crate::shot::Hit {
                point: Vec3::new(0.0, 1.3, 0.12),
                impulse: rifle(back),
                blow: None,
            },
            Vec3::ZERO,
        ),
        (
            "side",
            crate::shot::Hit {
                point: Vec3::new(-0.15, 1.3, 0.0),
                impulse: rifle(Vec3::X),
                blow: None,
            },
            Vec3::ZERO,
        ),
        (
            "head",
            crate::shot::Hit {
                point: Vec3::new(0.0, 1.66, 0.09),
                impulse: rifle(back),
                blow: None,
            },
            Vec3::ZERO,
        ),
        (
            "sniper",
            crate::shot::Hit {
                point: Vec3::new(0.0, 1.3, 0.12),
                impulse: crate::shot::impulse(back, 0.1, 800.0),
                blow: None,
            },
            Vec3::ZERO,
        ),
        (
            "running",
            crate::shot::Hit {
                point: Vec3::new(0.0, 1.3, 0.12),
                impulse: rifle(back),
                blow: None,
            },
            Vec3::new(0.0, 0.0, 5.0),
        ),
    ]
}

#[test]
#[ignore = "render dump: RAGDOLL_DUMP=<file> cargo test -p ragdoll render_dump5 -- --ignored"]
fn render_dump5() {
    use std::io::Write;
    let out = std::env::var("RAGDOLL_DUMP").unwrap();
    let mut file = std::fs::File::create(out).unwrap();
    for (name, hit, velocity) in looks5() {
        let now = standing(Quat::IDENTITY, Vec3::ZERO);
        let before = driver_bones(&now);
        let hits = [hit];
        let mut s = start(&now, &before, Cause::Unknown, Some(GUN));
        s.hits = &hits;
        s.velocity = velocity;
        let mut r = Ragdoll::new(&s).unwrap();
        let mut ground = Ground::flat();
        let mut frames = std::vec::Vec::new();
        for _ in 0..240 {
            let mut caps = std::vec::Vec::new();
            for b in r.bodies.iter().chain(r.gun.iter()) {
                let (a, c) = b.shape.ends(b.pose);
                caps.push(std::format!(
                    "[{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3}]",
                    a.x,
                    a.y,
                    a.z,
                    c.x,
                    c.y,
                    c.z,
                    b.shape.radius
                ));
            }
            frames.push(std::format!("[{}]", caps.join(",")));
            r.step(1.0 / 60.0, None, &mut ground);
        }
        writeln!(
            file,
            "{{\"name\":\"{name}\",\"frames\":[{}]}}",
            frames.join(",")
        )
        .unwrap();
    }
}

/// The game's ammo configs, (mass, muzzle speed): every distinct pair of
/// 0.26g's 34 (items/weapons/ammo: the damage calculator's table): buckshot
/// pellets, pistols and intermediate rounds, the full-power rifles, the
/// 12.7x55 and the slug, the 12.7x54.
const AMMO: [(f32, f32); 21] = [
    (0.01, 250.0),
    (0.02, 260.0),
    (0.02, 270.0),
    (0.02, 280.0),
    (0.02, 300.0),
    (0.02, 315.0),
    (0.02, 410.0),
    (0.02, 420.0),
    (0.02, 430.0),
    (0.02, 450.0),
    (0.02, 520.0),
    (0.02, 700.0),
    (0.02, 725.0),
    (0.02, 800.0),
    (0.1, 350.0),
    (0.1, 450.0),
    (0.1, 700.0),
    (0.1, 760.0),
    (0.1, 800.0),
    (0.1, 850.0),
    (0.2, 320.0),
];

/// 464f (the owner: "sometimes ragdoll gets too much impulse"): no single
/// hit of any ammo, at its muzzle speed, on any part, reaches a cap: the
/// whole body's knock stays below `BODY_KNOCK_MAX` and no part is seen faster
/// than `SHOT_MAX_SPEED` in the hit's first frames. The 464d trace's 0.1
/// rounds (68 N s) capped the knock at once.
#[test]
fn no_single_hit_reaches_a_cap() {
    let spots = [
        Vec3::new(0.0, 1.3, 0.15),   // the chest
        Vec3::new(0.0, 1.0, 0.12),   // the pelvis
        Vec3::new(0.0, 1.62, 0.1),   // the head
        Vec3::new(0.2, 1.32, 0.07),  // an upper arm
        Vec3::new(0.21, 1.05, 0.08), // a forearm
        Vec3::new(0.1, 0.75, 0.09),  // a thigh
        Vec3::new(0.1, 0.3, 0.07),   // a shin
    ];
    let back = Vec3::new(0.0, 0.0, -1.0);
    for (mass, speed) in AMMO {
        for point in spots {
            let hits = [crate::shot::Hit {
                point,
                impulse: crate::shot::impulse(back, mass, speed),
                blow: None,
            }];
            let now = standing(Quat::IDENTITY, Vec3::ZERO);
            let before = driver_bones(&now);
            let mut s = start(&now, &before, Cause::Unknown, None);
            s.hits = &hits;
            let mut r = Ragdoll::new(&s).unwrap();
            let report = r.report;
            assert!(
                !report.capped && report.knock < tuning::BODY_KNOCK_MAX,
                "{mass} kg at {speed} m/s on {point:?}: the body's knock {} capped",
                report.knock
            );
            let mut ground = Ground::flat();
            let mut last = r.poses().0;
            for frame in 0..6 {
                r.step(1.0 / 60.0, None, &mut ground);
                let now = r.poses().0;
                for part in Part::ALL {
                    let seen =
                        (now[part.index()].position - last[part.index()].position).length() * 60.0;
                    assert!(
                        seen <= tuning::SHOT_MAX_SPEED,
                        "{mass} kg at {speed} m/s on {point:?}: {part:?} at {seen} m/s in frame {frame}"
                    );
                }
                last = now;
            }
        }
    }
    // the heavy classes count as SHOT_MAX_MASS
    assert_eq!(
        crate::shot::impulse(back, 0.1, 850.0),
        crate::shot::impulse(back, tuning::SHOT_MAX_MASS, 850.0)
    );
    assert!(
        crate::shot::impulse(back, 0.1, 850.0).length()
            > 2.0 * crate::shot::impulse(back, 0.02, 800.0).length()
    );
}

/// How far under Rudnya's drawn ground each settled body's axis lies (its
/// two ends and its centre, the deepest; under 0 when above it), the gun's
/// first, on the level made of `meshes` (`rudnya_floor`).
fn under_rudnya_drawn_ground(
    meshes: &[&'static [super::rudnya_floor::Triangle]],
) -> std::vec::Vec<(f32, f32)> {
    use super::rudnya_floor::{DRAWN, Floor};
    let mut out = std::vec::Vec::new();
    for (turn, cause) in [
        (0.0, SHOT),
        (1.3, SHOT),
        (
            2.5,
            Cause::Body {
                part: Part::LeftThigh,
                direction: Vec3::X,
                heavy: true,
            },
        ),
        (
            0.4,
            Cause::Head {
                direction: Vec3::new(0.0, 0.0, 1.0),
            },
        ),
        (-2.0, SHOT),
    ] {
        let now = standing(Quat::from_axis_angle(Vec3::Y, turn), Vec3::ZERO);
        let before = driver_bones(&now);
        let mut ragdoll = Ragdoll::new(&start(&now, &before, cause, Some(GUN))).unwrap();
        let mut floor = Floor {
            meshes: meshes.to_vec(),
        };
        let mut t = 0.0;
        while ragdoll.step(1.0 / 60.0, None, &mut floor) != Motion::Settled {
            t += 1.0 / 60.0;
            assert!(t < 10.0, "{cause:?}: never settled");
        }
        let under = |b: &Body| {
            let (a, c) = b.shape.ends(b.pose);
            [a, b.pose.position, c]
                .iter()
                .map(|p| {
                    let drawn = Floor::height(&DRAWN, p.x, p.z)
                        .unwrap_or_else(|| panic!("{cause:?}: off the piece of ground at {p:?}"));
                    drawn - p.y
                })
                .fold(f32::MIN, f32::max)
        };
        let gun = under(ragdoll.gun.as_ref().expect("the gun dropped"));
        let body = ragdoll.bodies.iter().map(under).fold(f32::MIN, f32::max);
        out.push((gun, body));
    }
    out
}

#[test]
fn on_rudnya_a_dropped_gun_lies_on_the_drawn_ground_not_in_it() {
    use super::rudnya_floor::{HITTABLE, WALKER};
    // the owner: "on Rudnya, weapons quite often fall under the textures".
    // On the walker mesh alone (patch 76's rays before) the gun's axis lay
    // 6 cm under the drawn ground, deeper than its radius: all of it hidden
    let walker = under_rudnya_drawn_ground(&[&WALKER]);
    std::println!("walker mesh alone (gun, body): {walker:?}");
    assert!(
        walker.iter().all(|&(gun, _)| gun > GUN.radius),
        "{walker:?}"
    );
    // with the collision bullets hit (what the rays meet now) the gun's
    // axis lies 3 cm above it (the collision is 1 cm under it here), every
    // body's 4 cm
    let both = under_rudnya_drawn_ground(&[&WALKER, &HITTABLE]);
    std::println!("walker and hittable collision (gun, body): {both:?}");
    assert!(
        both.iter().all(|&(gun, body)| gun < -0.02 && body < -0.03),
        "{both:?}"
    );
}

/// A lone gun (its body gone: the player respawned) stepped at 60 frames a
/// second until it rests: the frames it took and the highest its capsule's
/// bottom went under the floor (m, positive below).
fn lone_until_rest(gun: &mut LoneGun, ground: &mut Ground) -> (usize, f32) {
    let mut sunk = 0.0f32;
    for n in 1..=600 {
        let motion = gun.step(1.0 / 60.0, Vec3::Y, ground);
        let (a, b) = gun.lone.body.shape.ends(gun.lone.body.pose);
        sunk = sunk.max(gun.lone.body.shape.radius - a.y.min(b.y));
        if motion == Motion::Settled {
            return (n, sunk);
        }
    }
    panic!("a lone gun never rested");
}

#[test]
fn a_lone_gun_sliding_on_the_ground_stops() {
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let ragdoll = Ragdoll::new(&start(&now, &before, SHOT, Some(GUN))).unwrap();
    let mut gun = ragdoll.lone_gun().unwrap();
    // lying flat on the floor, sliding at 3 m/s along its length's side
    let radius = gun.lone.body.shape.radius;
    gun.lone.body.pose = Pose::new(Quat::IDENTITY, Vec3::new(0.0, radius + 0.002, 0.0));
    gun.lone.body.previous = gun.lone.body.pose;
    gun.lone.body.velocity = Vec3::new(0.0, 0.0, 3.0);
    gun.lone.body.contacts[..2].fill(Contact::Plane { point: Vec3::ZERO, normal: Vec3::Y });
    let mut ground = Ground::flat();
    let (frames, sunk) = lone_until_rest(&mut gun, &mut ground);
    let at = gun.lone.body.pose.position;
    assert!(at.z > 0.05, "it slid on: {at:?}");
    assert!(sunk < 0.02 && (at.y - radius).abs() < 0.03, "on the ground: {at:?}, sunk {sunk}");
    assert!(gun.lone.body.end_speed() < SLOW && frames < 300, "{frames} frames");
}

/// A melee hit (the weapon's melee/data: mass 0.01, 1000 m/s) struck with
/// `blow` by a shooter whose kit sums `kit` (the Force Protein's 15).
fn gun_stock(direction: Vec3, point: Vec3, blow: Blow, kit: f32) -> crate::shot::Hit {
    let push = crate::shot::impulse(direction, 0.01, 1000.0);
    crate::shot::Hit {
        point,
        impulse: crate::shot::knocked_back(push, blow, kit),
        blow: Some(blow),
    }
}

/// The melee hits the renders and the throw test compare: a plain gun
/// stock, the Force Protein's, a battery strike, a strike with the protein.
const MELEE: [(&str, Blow, f32); 4] = [
    ("stock", Blow::GunStock, 0.0),
    ("protein", Blow::GunStock, FORCE_PROTEIN_KNOCKBACK),
    ("strike", Blow::BatteryStrike, 0.0),
    ("strike_protein", Blow::BatteryStrike, FORCE_PROTEIN_KNOCKBACK),
];

/// A melee hit's scenes: from the front on the chest, from the side.
const KNOCK_SCENES: [(&str, Vec3, Vec3); 2] = [
    ("front", Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 1.3, 0.12)),
    ("side", Vec3::new(1.0, 0.0, 0.0), Vec3::new(-0.15, 1.3, 0.0)),
];


/// A standing body killed by `hit`, 300 frames at 60 a second, `each`
/// frame's ragdoll seen: how high its centre of mass went and how far on
/// (level) it ended, m, and when it first settled, s.
fn thrown(hit: crate::shot::Hit, mut each: impl FnMut(&Ragdoll)) -> (f32, f32, Option<f32>) {
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let hits = [hit];
    let mut s = start(&now, &before, Cause::Unknown, Some(GUN));
    s.hits = &hits;
    let mut r = Ragdoll::new(&s).unwrap();
    let centre = |r: &Ragdoll| {
        let m: f32 = r.bodies.iter().map(|b| 1.0 / b.inverse_mass).sum();
        r.bodies.iter().fold(Vec3::ZERO, |c, b| {
            c + b.pose.position * (1.0 / (b.inverse_mass * m))
        })
    };
    let (from, mut rise, mut settled) = (centre(&r), 0.0f32, None);
    let mut ground = Ground::flat();
    for frame in 0..300 {
        each(&r);
        if r.step(1.0 / 60.0, None, &mut ground) == Motion::Settled {
            settled = settled.or(Some(frame as f32 / 60.0));
        }
        rise = rise.max(centre(&r).y - from.y);
    }
    (rise, (centre(&r) - from).reject(Vec3::Y).length(), settled)
}

#[test]
fn a_force_protein_gun_stock_kill_flies_on_and_rests_by_friction() {
    // nothing holds a body near where it died (no wall at 2.5 m, the old
    // cap): the throw goes on past it and the ground's friction stops it,
    // the rest rules settle it before the age cap; a plain gun stock falls
    // about where it stood
    let rested = |settled: Option<f32>| settled.is_some_and(|t| t < MAX_AGE - 0.5);
    for (_, direction, point) in KNOCK_SCENES {
        let (rise, on, settled) = thrown(gun_stock(direction, point, Blow::GunStock, 15.0), |_| {});
        let seen = std::format!("up {rise:.2}, on {on:.2}, settled {settled:?}");
        assert!(rise > 0.15 && on > 3.0 && rested(settled), "thrown: {seen}");
        let (rise, on, settled) = thrown(gun_stock(direction, point, Blow::GunStock, 0.0), |_| {});
        let seen = std::format!("up {rise:.2}, on {on:.2}, settled {settled:?}");
        assert!(rise < 0.02 && on < 1.1 && rested(settled), "plain: {seen}");
    }
}

#[test]
fn a_battery_strike_knocks_back_half_the_protein_and_adds_to_it() {
    // its own knockback half the protein's, added to the kit's: 8.5 times
    // a gun stock's push alone, 23.5 with the protein
    assert_eq!(BATTERY_STRIKE_KNOCKBACK * 2.0, FORCE_PROTEIN_KNOCKBACK);
    let push = crate::shot::impulse(Vec3::new(0.0, 0.0, -1.0), 0.01, 1000.0);
    for k in [0.0, -1.0, f32::NAN] {
        assert_eq!(crate::shot::knocked_back(push, Blow::BatteryStrike, k), push * 8.5);
    }
    assert_eq!(crate::shot::knocked_back(push, Blow::BatteryStrike, FORCE_PROTEIN_KNOCKBACK), push * 23.5);
    // every strike is a heavy hit, alone (68 N s) too; a plain gun stock
    // and the heaviest bullet are not
    let hit = |blow, kit| gun_stock(Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 1.3, 0.12), blow, kit);
    assert!(hit(Blow::BatteryStrike, 0.0).heavy() && hit(Blow::BatteryStrike, FORCE_PROTEIN_KNOCKBACK).heavy());
    assert!(hit(Blow::GunStock, FORCE_PROTEIN_KNOCKBACK).heavy() && !hit(Blow::GunStock, 0.0).heavy());
    let round = crate::shot::Hit { blow: None, impulse: crate::shot::impulse(Vec3::Z, 0.999, 2999.0), ..hit(Blow::GunStock, 0.0) };
    assert!(!round.heavy());
    // thrown about half as far as the protein's and lifted a little, well
    // past a plain gun stock's; with the protein, farther and higher than
    // the protein alone
    let rested = |settled: Option<f32>| settled.is_some_and(|t| t < MAX_AGE - 0.5);
    for (scene, direction, point) in KNOCK_SCENES {
        let [stock, protein, strike, both] =
            MELEE.map(|(_, blow, kit)| thrown(gun_stock(direction, point, blow, kit), |_| {}));
        let seen = std::format!("{scene}: {stock:?} {protein:?} {strike:?} {both:?}");
        let half = strike.1 / protein.1;
        assert!(stock.1 + 0.5 < strike.1 && (0.4..0.6).contains(&half) && strike.0 > 0.02, "strike: {seen}");
        assert!(protein.1 + 1.0 < both.1 && protein.0 < both.0, "strike with the protein: {seen}");
        assert!(rested(strike.2) && rested(both.2), "{seen}");
    }
}

#[test]
fn no_bullet_and_no_plain_gun_stock_is_a_heavy_hit() {
    // so every bullet's death is pushed as before (the heaviest a bullet makes)
    let d = Vec3::new(0.0, 0.0, -1.0);
    assert!(crate::shot::impulse(d, 0.999, 2999.0).length() < tuning::HEAVY_HIT);
    let push = crate::shot::impulse(d, 0.01, 1000.0);
    for k in [0.0, -1.0, f32::NAN] {
        assert_eq!(crate::shot::knocked_back(push, Blow::GunStock, k), push);
    }
    assert_eq!(crate::shot::knocked_back(push, Blow::GunStock, 15.0), push * 16.0);
    assert!((push * 16.0).length() >= tuning::HEAVY_HIT);
}

#[test]
#[ignore = "render dump: RAGDOLL_DUMP=<file> cargo test -p ragdoll render_knockback -- --ignored"]
fn render_knockback() {
    use std::io::Write;
    let out = std::env::var("RAGDOLL_DUMP").unwrap();
    let mut file = std::fs::File::create(out).unwrap();
    for (scene, direction, point) in KNOCK_SCENES {
        for (hit, blow, kit) in MELEE {
            let mut frames = std::vec::Vec::new();
            let push = gun_stock(direction, point, blow, kit);
            thrown(push, |r| {
                let mut caps = std::vec::Vec::new();
                for b in r.bodies.iter().chain(r.gun.iter()) {
                    let (a, c) = b.shape.ends(b.pose);
                    caps.push(std::format!(
                        "[{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3}]",
                        a.x,
                        a.y,
                        a.z,
                        c.x,
                        c.y,
                        c.z,
                        b.shape.radius
                    ));
                }
                frames.push(std::format!("[{}]", caps.join(",")));
            });
            writeln!(
                file,
                "{{\"name\":\"{scene}\",\"hit\":\"{hit}\",\"push\":{:.1},\"frames\":[{}]}}",
                push.impulse.length(),
                frames.join(",")
            )
            .unwrap();
        }
    }
}

#[test]
fn capsules_found_apart_never_overlap() {
    // random capsules, many near the reach: `apart` never skips a pair
    // `separation` finds overlapping, and skips most far ones
    let mut seed = 0x1234_5678u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let (mut skipped, mut far) = (0, 0);
    for _ in 0..200_000 {
        let capsule = |next: &mut dyn FnMut() -> f32| {
            let shape = Capsule { half: next() * 0.3, radius: 0.02 + next() * 0.12 };
            let axis = Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5).direction_or(Vec3::Y);
            let rotation = Quat::from_axis_angle(axis, next() * 7.0);
            let position = Vec3::new(next() * 1.6 - 0.8, next() * 1.6 - 0.8, next() * 1.6 - 0.8);
            Body::new(Pose::new(rotation, position), shape, 1.0)
        };
        let a = capsule(&mut next);
        let b = capsule(&mut next);
        let overlap = separation(&a, &b).is_some();
        if apart(&a, &b) {
            skipped += 1;
            assert!(!overlap, "{a:?} {b:?}");
        }
        far += usize::from(!overlap);
    }
    assert!(skipped > far / 4, "{skipped} of {far}");
}

/// The game's level query: a ray from the end's centre, its move plus the
/// radius long (`GameLevel::sweep`), not a sphere's sweep: a wall beside the
/// end is met only by a ray toward it. The floor at 0, a wall at z `wall`
/// facing -z.
struct RayLevel {
    wall: f32,
}

impl Level for RayLevel {
    fn sweep(&mut self, from: Vec3, to: Vec3, radius: f32) -> Sweep {
        let Some(d) = (to - from).direction() else { return Sweep::Clear };
        let reach = (to - from).length() + radius;
        let planes = [(Vec3::ZERO, Vec3::Y), (Vec3::new(0.0, 0.0, self.wall), -Vec3::Z)];
        planes
            .into_iter()
            .filter_map(|(p, n)| {
                let facing = d.dot(n);
                let t = (p - from).dot(n) / facing;
                (facing < 0.0 && (0.0..=reach).contains(&t)).then_some((t, n))
            })
            .reduce(|a, b| if a.0 <= b.0 { a } else { b })
            .map_or(Sweep::Clear, |(t, normal)| Sweep::Hit { point: from + d * t, normal })
    }
}

#[test]
fn a_body_thrown_into_a_wall_stays_out_of_it() {
    // the owner, 2026-11-09: heads seen clipping into walls; each end asked
    // only for the surface below it, and a ray down never meets a wall
    let wall = 0.6;
    for direction in [Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.6, 0.0, 0.8), Vec3::new(-0.8, 0.0, 0.6)] {
        let now = standing(Quat::IDENTITY, Vec3::ZERO);
        let before = driver_bones(&now);
        let hits = [gun_stock(direction, Vec3::new(0.0, 1.3, -0.12), Blow::GunStock, 15.0)];
        let mut s = start(&now, &before, Cause::Unknown, None);
        s.hits = &hits;
        let mut r = Ragdoll::new(&s).unwrap();
        let mut level = RayLevel { wall };
        let mut deepest = 0.0f32;
        for _ in 0..300 {
            r.step(1.0 / 60.0, None, &mut level);
            for b in &r.bodies {
                let (a, e) = b.shape.ends(b.pose);
                deepest = deepest.max(a.z.max(e.z) + b.shape.radius - wall);
            }
        }
        assert!(deepest < 0.04, "{direction:?}: {deepest:.3} m into the wall");
    }
}

#[test]
fn the_fingers_let_go_once_and_never_swing() {
    let now = standing(Quat::IDENTITY, Vec3::ZERO);
    let before = driver_bones(&now);
    let mut input = start(&now, &before, SHOT, Some(GUN));
    let hits = [looks5()[2].1];
    input.hits = &hits;
    let mut ragdoll = Ragdoll::new(&input).unwrap();
    let mut ground = Ground::flat();
    let fingers: std::vec::Vec<(Bone, Quat)> =
        (0..BONE_COUNT).filter_map(|i| Some((Bone(i as u8), Bone(i as u8).loose_finger()?))).collect();
    // how near each finger joint's turn on its parent is to the loose hand's (1: there)
    let near = |r: &Ragdoll| {
        let mut drawn = [Pose::IDENTITY; BONE_COUNT];
        r.draw(&mut drawn);
        fingers
            .iter()
            .map(|&(bone, loose)| {
                let parent = drawn[bone.parent().unwrap().index()];
                parent.inverse().then(drawn[bone.index()]).rotation.dot(loose).abs()
            })
            .collect::<std::vec::Vec<f32>>()
    };
    let mut last = near(&ragdoll);
    assert!(last.iter().all(|&n| n < 0.995), "the grip is not the loose hand");
    // a shot body thrown about: every frame each joint is nearer the loose hand or where it was
    for frame in 0..180 {
        ragdoll.step(1.0 / 60.0, None, &mut ground);
        let now = near(&ragdoll);
        assert!(now.iter().zip(&last).all(|(n, l)| *n >= *l - 1e-5), "frame {frame}");
        if frame as f32 / 60.0 >= tuning::FINGERS_LOOSE_TIME {
            assert!(now.iter().all(|&n| n > 0.9999), "frame {frame}");
        }
        last = now;
    }
}

#[test]
fn headwear_knocked_off_a_still_figure_lands_away_from_it_and_rests() {
    // a cap on a sitting figure's head, 0.8 m up; shot toward +Z
    let at = Vec3::new(0.0, 0.8, 0.0);
    let shot = Vec3::new(0.0, -0.6, 0.8);   // from above, as a standing shooter's
    let mut cap = LoneBody::shot_off(Pose::new(Quat::IDENTITY, at), Vec3::Y, shot);
    assert_eq!(cap.body.shape, HEADWEAR);
    assert!((cap.body.velocity - Vec3::new(0.0, 0.8, 0.5)).length() < 1e-6, "{:?}", cap.body.velocity);
    assert!((cap.body.spin - Vec3::X * 3.0).length() < 1e-6, "{:?}", cap.body.spin);
    let mut ground = Ground::flat();
    let mut top = at.y;
    for n in 1..=600 {
        let motion = cap.step(1.0 / 60.0, Vec3::Y, &mut ground);
        top = top.max(cap.pose().position.y);
        if motion == Motion::Settled {
            let rest = cap.pose().position;
            assert!(top > at.y + 0.02, "it rose first: {top}");
            assert!(rest.z > 0.1 && rest.x.abs() < 0.05, "it flew along the shot: {rest:?}");
            assert!((rest.y - HEADWEAR.radius).abs() < 0.03, "on the ground: {rest:?}");
            assert!(n < 300, "{n} frames");
            return;
        }
    }
    panic!("the cap never rested");
}

#[test]
fn headwear_dropped_off_a_still_figure_falls_straight_down() {
    let at = Vec3::new(0.0, 0.8, 0.0);
    let mut cap = LoneBody::shot_off(Pose::new(Quat::IDENTITY, at), Vec3::Y, Vec3::ZERO);
    assert_eq!(cap.body.spin, Vec3::ZERO);
    let mut ground = Ground::flat();
    for _ in 0..600 {
        if cap.step(1.0 / 60.0, Vec3::Y, &mut ground) == Motion::Settled {
            let rest = cap.pose().position;
            assert!(rest.x.abs() < 0.01 && rest.z.abs() < 0.01, "{rest:?}");
            return;
        }
    }
    panic!("the cap never rested");
}

#[test]
fn shards_of_a_shot_bottle_scatter_outward_and_along_the_shot_and_rest() {
    // a bottle on a table 0.8 m up, shot toward +Z; shards on its +X and -X sides
    let rest_of = |at: Vec3, outward: Vec3, shot: Vec3| {
        let mut shard = LoneBody::shattered(Pose::new(Quat::IDENTITY, at), Vec3::Y, shot, outward);
        assert_eq!(shard.body.shape, SHARD);
        let mut ground = Ground::flat();
        for n in 1..=900 {
            if shard.step(1.0 / 60.0, Vec3::Y, &mut ground) == Motion::Settled {
                // glass skids a little and stops: no rolling on along its length
                assert!(n < 150, "{n} frames");
                return shard.pose().position;
            }
        }
        panic!("the shard never rested");
    };
    let shot = Vec3::new(0.0, -0.3, 1.0);
    let east = rest_of(Vec3::new(0.03, 0.9, 0.0), Vec3::X, shot);
    let west = rest_of(Vec3::new(-0.03, 0.9, 0.0), -Vec3::X, shot);
    assert!(east.x > 0.2 && west.x < -0.2, "outward: {east:?} {west:?}");
    assert!(east.z > 0.2 && west.z > 0.2, "along the shot: {east:?} {west:?}");
    assert!(east.x < 1.0 && east.z < 1.2, "no gliding far: {east:?}");
    assert!((east.y - SHARD.radius).abs() < 0.02, "on the ground: {east:?}");
    // a break no shot of this client's made: straight down
    let dropped = rest_of(Vec3::new(0.03, 0.9, 0.0), Vec3::ZERO, Vec3::ZERO);
    assert!((dropped.x - 0.03).abs() < 0.01 && dropped.z.abs() < 0.01, "{dropped:?}");
    // kicked on from where it lies
    let mut kicked = LoneBody::shard_kicked(Pose::new(Quat::IDENTITY, east), ShardSize::Bottle, Vec3::Y, Vec3::new(1.0, 0.0, 0.0));
    let mut ground = Ground::flat();
    for _ in 0..900 {
        if kicked.step(1.0 / 60.0, Vec3::Y, &mut ground) == Motion::Settled {
            let at = kicked.pose().position;
            assert!(at.x > east.x + 0.6 && at.x < east.x + 1.5, "about 0.8 m on: {at:?} from {east:?}");
            return;
        }
    }
    panic!("the kicked shard never rested");
}

fn rest_of(body: &mut LoneBody) -> Vec3 {
    let mut ground = Ground::flat();
    (1..=900).find_map(|_| (body.step(1.0 / 60.0, Vec3::Y, &mut ground) == Motion::Settled).then(|| body.pose().position))
        .expect("it never rested")
}

#[test]
fn a_pane_s_shards_fall_out_of_their_frame_and_rest_near_it() {
    // Vector's capsule glass: 0.6 to 3.1 m up, its outward normal +Z there,
    // shot from outside (toward -Z); a shard standing along its glass (its
    // body's X up)
    let along_glass = Quat::from_axis_angle(Vec3::Z, core::f32::consts::FRAC_PI_2);
    for y in [0.8, 1.8, 2.9] {
        let at = Vec3::new(0.3, y, 0.4);
        let mut shard = LoneBody::pane_shattered(Pose::new(along_glass, at), Vec3::Y, Vec3::new(0.0, -0.2, -1.0),
                                                 Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(shard.body.shape, PANE);
        let mut ground = Ground::flat();
        // as fast as a stone: on the floor within a free fall's time and a
        // half (its little lift, its topple)
        let fall = crate::math::sqrt(2.0 * y / GRAVITY) * 60.0;
        let landed = (1..=120).find(|_| {
            shard.step(1.0 / 60.0, Vec3::Y, &mut ground);
            shard.pose().position.y < 0.15
        }).expect("it never came down");
        assert!((landed as f32) < fall * 1.5 + 6.0, "landed at frame {landed}, a free fall {fall}");
        let rest = rest_of(&mut shard);
        assert!((rest.y - PANE.radius).abs() < 0.03, "on the ground: {rest:?}");
        assert!(rest.z > at.z + 0.5 && rest.z < at.z + 3.5, "burst out of its frame, not into it: {rest:?} from {at:?}");
    }
    // a break no shot of this client's made drops it where it was
    let rest = rest_of(&mut LoneBody::pane_shattered(Pose::new(along_glass, Vec3::new(0.0, 1.0, 0.0)), Vec3::Y,
                                                     Vec3::ZERO, Vec3::ZERO));
    assert!(rest.x.abs() < 0.3 && rest.z.abs() < 0.3, "{rest:?}");
}

#[test]
fn a_shot_can_jumps_off_its_table_tumbles_and_rests_on_the_floor() {
    // a tin can (20 cm across, 32 tall) on a table 0.8 m up, its body's axis
    // its height; shot level toward +Z
    let can = WareShape::new(0.06, 0.1).unwrap();
    let at = Vec3::new(0.0, 0.96, 0.0);
    let upright = Pose::new(Quat::from_axis_angle(Vec3::Z, core::f32::consts::FRAC_PI_2), at);
    let mut body = LoneBody::ware_shot(upright, can, Vec3::Y, Vec3::new(0.0, 0.0, 1.0));
    assert!((body.body.velocity - Vec3::new(0.0, 2.2, 2.6)).length() < 1e-5, "{:?}", body.body.velocity);
    let mut ground = Ground::flat();
    let mut top = at.y;
    let rest = (1..=900).find_map(|_| {
        let motion = body.step(1.0 / 60.0, Vec3::Y, &mut ground);
        top = top.max(body.pose().position.y);
        (motion == Motion::Settled).then(|| body.pose().position)
    }).expect("the can never rested");
    assert!(top > at.y + 0.15, "it jumped: {top}");
    assert!(rest.z > 0.8 && rest.z < 3.5 && rest.x.abs() < 0.3, "along the shot: {rest:?}");
    assert!((rest.y - 0.1).abs() < 0.03, "lying on the floor: {rest:?}");
    // a break no shot of this client's made drops it where it stood
    let rest = rest_of(&mut LoneBody::ware_shot(upright, can, Vec3::Y, Vec3::ZERO));
    assert!(rest.x.abs() < 0.05 && rest.z.abs() < 0.05, "{rest:?}");
    // kicked on from where it lies
    let rest = rest_of(&mut LoneBody::ware_kicked(Pose::new(Quat::IDENTITY, Vec3::new(0.0, 0.1, 0.0)), can, Vec3::Y,
                                                  Vec3::new(1.0, -0.2, 0.0)));
    assert!(rest.x > 0.6 && rest.x < 3.5, "on along the push: {rest:?}");
    assert!(WareShape::new(-0.1, 0.1).is_none() && WareShape::new(0.1, 0.0).is_none());
    assert!(WareShape::new(f32::NAN, 0.1).is_none() && WareShape::new(0.1, f32::NAN).is_none());
}


#[test]
fn instagib_pins_the_hit_part_to_a_near_wall_only() {
    let pose = standing(Quat::IDENTITY, Vec3::ZERO);
    let bones = driver_bones(&pose);
    for (wall, direction) in [
        (Some(2.0), Vec3::Z),
        (Some(5.0), Vec3::Z),
        (None, Vec3::Z),
        (None, Vec3::Y * -1.0),
    ] {
        let shot = Shot::new(pose[HEAD.index()].position, direction, 4.0).unwrap();
        let mut start = start(&pose, &bones, Cause::Unknown, None);
        start.pin = Some(shot);
        let mut rag = Ragdoll::new(&start).unwrap();
        let mut level = Ground { wall, ..Ground::flat() };
        for _ in 0..90 {
            rag.step(1.0 / 60.0, None, &mut level);
        }
        if wall == Some(2.0) {
            let WallPin::Attached { part, anchor, .. } = rag.pin else { panic!("missing wall pin") };
            assert_eq!(part, Part::Head);
            assert!((rag.bodies[part.index()].pose.position - anchor).length() < 0.01);
            assert!(rag.bodies[Part::Pelvis.index()].pose.position.y < anchor.y - 0.2);
        } else {
            assert!(matches!(rag.pin, WallPin::Missed { .. }), "{:?}", rag.pin);
        }
    }
}

/// The wall pin measured: each case's pin, and the pinned part's distance
/// from its anchor after 1 s and 5 s of 60 Hz frames (`--nocapture`).
#[test]
fn instagib_pin_measured() {
    extern crate std;
    use std::{format, println};
    let pose = standing(Quat::IDENTITY, Vec3::ZERO);
    let bones = driver_bones(&pose);
    let parts = [("head", Vec3::new(0.0, 1.62, -0.1)), ("chest", Vec3::new(0.0, 1.3, -0.15)),
                 ("pelvis", Vec3::new(0.0, 1.0, -0.15)), ("shin", Vec3::new(0.1, 0.35, -0.08))];
    let level_dir = Vec3::Z;
    let down = Vec3::new(0.0, -0.26, 0.97);
    let slant = Vec3::new(0.6, 0.0, 0.8);
    println!("case\twall m\tpinned\tpart\tdrift 1 s\tdrift 5 s\tpelvis y 5 s\tsettled s");
    for (name, at) in parts {
        for (dir_name, dir) in [("level", level_dir), ("down 15", down), ("slant 37", slant)] {
            for wall in [0.6, 1.0, 2.0, 3.5, 4.5, 8.0] {
                let shot = Shot::new(at, dir, 4.0).unwrap();
                let mut s = start(&pose, &bones, Cause::Body { part: Part::Torso, direction: dir.direction().unwrap(), heavy: true }, None);
                s.pin = Some(shot);
                let mut rag = Ragdoll::new(&s).unwrap();
                let mut level = Ground { wall: Some(wall), ..Ground::flat() };
                let (mut d1, mut settled) = (f32::NAN, None);
                for frame in 1..=300 {
                    if rag.step(1.0 / 60.0, None, &mut level) == Motion::Settled && settled.is_none() {
                        settled = Some(frame as f32 / 60.0);
                    }
                    if frame == 60 {
                        d1 = match rag.pin { WallPin::Attached { part, anchor, .. } => (rag.bodies[part.index()].pose.position - anchor).length(), _ => f32::NAN };
                    }
                }
                let (pinned, part, d5) = match rag.pin {
                    WallPin::Attached { part, anchor, .. } => ("yes", format!("{part:?}"), (rag.bodies[part.index()].pose.position - anchor).length()),
                    WallPin::Seeking { .. } => ("seeking", "-".into(), f32::NAN),
                    WallPin::Free | WallPin::Missed { .. } => ("no", "-".into(), f32::NAN),
                };
                println!("{name} {dir_name}\t{wall}\t{pinned}\t{part}\t{d1:.3}\t{d5:.3}\t{:.2}\t{settled:?}",
                         rag.bodies[Part::Pelvis.index()].pose.position.y);
            }
        }
    }
}
