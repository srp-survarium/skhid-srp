//! An arm whose elbow is turned about the line from its shoulder to its hand, or whose hand is carried to another
//! place.

use ragdoll::math::{Vec3, atan2, clamp, sin_cos, sqrt};
use weapon_modules::Affine;

/// Shorter than this from shoulder to hand there is no line to turn about.
const NO_LINE_M: f32 = 1e-3;

/// The three bones of an arm, each in the space of the bone before it.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub upper: Affine,
    pub fore: Affine,
    pub hand: Affine,
}

impl Arm {
    /// The arm with its elbow turned by `angle` (radians): shoulder and hand stay where they are, the hand
    /// as it lies. None for an arm that has no such line.
    pub fn elbow_turned(&self, angle: f32) -> Option<Arm> {
        let hand = self.hand.then(&self.fore).then(&self.upper);
        let upper = self.upper.then(&about(self.upper.t, hand.t, angle)?);
        let forearm = self.fore.then(&upper);
        Some(Arm { upper, fore: self.fore, hand: hand.then(&forearm.inverse()?) })
    }

    /// The arm whose hand is moved by `by`, with what it holds: the elbow bends or opens as far as the new way from
    /// the shoulder asks, and the whole arm swings after the hand by the shortest turn. `base` is the space that the
    /// upper arm is in, in the space that `by` is told in. A hand out of reach turns as told and comes as near as
    /// the arm does. None for a straight arm, which has no plane to bend in.
    pub fn carried(&self, base: &Affine, by: &Affine) -> Option<Arm> {
        let upper = self.upper.then(base);
        let fore = self.fore.then(&upper);
        let hand = self.hand.then(&fore);
        let goal = hand.then(by);
        let [shoulder, elbow, wrist] = [upper.t, fore.t, hand.t].map(vec);
        let (above, below) = (elbow - shoulder, wrist - elbow);
        let (a, b) = (above.length(), below.length());
        let normal = above.cross(wrist - shoulder).direction()?;
        let reach = clamp((vec(goal.t) - shoulder).length(), (a - b).max(b - a) + NO_LINE_M, a + b - NO_LINE_M);
        // the angle inside the elbow that puts the hand that far from the shoulder, by the law of cosines
        let inside = |far: f32| {
            let cos = clamp((a * a + b * b - far * far) / (2.0 * a * b), -1.0, 1.0);
            atan2(sqrt(1.0 - cos * cos), cos)
        };
        let opens = inside(reach) - inside((wrist - shoulder).length());
        let bend = about(floats(elbow), floats(elbow + normal), opens)?;
        let bent = vec(point(&bend, floats(wrist))) - shoulder;
        let (from, to) = (bent.direction()?, (vec(goal.t) - shoulder).direction()?);
        let across = from.cross(to);
        // no line to swing about: the hand is on its way already
        let swing = about(floats(shoulder), floats(shoulder + across.direction_or(normal)), atan2(across.length(), from.dot(to)))?;
        let upper = upper.then(&swing);
        let fore = fore.then(&bend).then(&swing);
        let reached = point(&swing, floats(shoulder + bent));
        let hand = Affine { t: reached, ..goal };
        Some(Arm {
            upper: upper.then(&base.inverse()?),
            fore: fore.then(&upper.inverse()?),
            hand: hand.then(&fore.inverse()?),
        })
    }

    /// The hand's place, in the space that the upper arm's `base` is told in.
    pub fn hand_in(&self, base: &Affine) -> Affine {
        self.hand.then(&self.fore).then(&self.upper).then(base)
    }
}

fn vec([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

fn floats(v: Vec3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

/// Where `by` takes the point `from`.
fn point(by: &Affine, from: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = from;
    Affine::translation(x, y, z).then(by).t
}

/// The turn by `angle` about the line from `from` to `to`: a vector v across it goes to
/// v cos + (line x v) sin.
fn about(from: [f32; 3], to: [f32; 3], angle: f32) -> Option<Affine> {
    let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let long = sqrt(way[0] * way[0] + way[1] * way[1] + way[2] * way[2]);
    if long < NO_LINE_M {
        return None;
    }
    let [a, b, c] = way.map(|x| x / long);
    let (sin, cos) = sin_cos(angle);
    let rest = 1.0 - cos;
    let turn = Affine {
        x: [cos + a * a * rest, a * b * rest + c * sin, a * c * rest - b * sin],
        y: [a * b * rest - c * sin, cos + b * b * rest, b * c * rest + a * sin],
        z: [a * c * rest + b * sin, b * c * rest - a * sin, cos + c * c * rest],
        t: [0.0; 3],
    };
    let [x, y, z] = from;
    Some(Affine::translation(-x, -y, -z).then(&turn).then(&Affine::translation(x, y, z)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shoulder at (1, 2, 3); the elbow 0.3 along x from it, the hand 0.25 along y from the elbow.
    fn arm() -> Arm {
        let quarter = Affine { x: [0.0, 1.0, 0.0], y: [-1.0, 0.0, 0.0], ..Affine::IDENTITY };
        Arm {
            upper: Affine::translation(1.0, 2.0, 3.0),
            fore: Affine { t: [0.3, 0.0, 0.0], ..quarter },
            hand: Affine::translation(0.25, 0.0, 0.0),
        }
    }

    fn places(arm: &Arm) -> [Affine; 3] {
        let elbow = arm.fore.then(&arm.upper);
        [arm.upper, elbow, arm.hand.then(&elbow)]
    }

    fn assert_near(got: [f32; 12], want: [f32; 12]) {
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5), "{got:?} is not {want:?}");
    }

    #[test]
    fn the_shoulder_and_the_hand_stay_and_the_elbow_goes_round() {
        let turned = arm().elbow_turned(core::f32::consts::PI).unwrap();
        let ([shoulder, _, hand], [shoulder_now, elbow_now, hand_now]) = (places(&arm()), places(&turned));
        assert_eq!(shoulder.t, shoulder_now.t);
        assert_near(hand.floats(), hand_now.floats());
        // half a turn mirrors the elbow (0.3, 0) in the line to (0.3, 0.25)
        let (long, across) = (0.3 * 0.3 + 0.25 * 0.25, 2.0 * 0.3 * 0.3);
        let mirrored = [1.0 + across * 0.3 / long - 0.3, 2.0 + across * 0.25 / long, 3.0];
        assert!(elbow_now.t.iter().zip(mirrored).all(|(a, b)| (a - b).abs() < 1e-5), "{:?} {mirrored:?}", elbow_now.t);
    }

    #[test]
    fn it_turns_from_the_way_out_to_the_line_across_it() {
        // the line's own direction x the elbow's way out points down (-z): there the elbow goes first
        let turned = arm().elbow_turned(0.1).unwrap();
        assert!(places(&turned)[1].t[2] < 3.0);
    }

    #[test]
    fn the_hand_keeps_its_place_to_a_tenth_of_a_millimetre_at_every_angle() {
        let [_, _, hand] = places(&arm());
        for degrees in -90..=90_i16 {
            let turned = arm().elbow_turned(f32::from(degrees).to_radians()).unwrap();
            let [_, _, now] = places(&turned);
            assert!(hand.t.iter().zip(now.t).all(|(a, b)| (a - b).abs() < 1e-4), "{degrees}: {:?}", now.t);
        }
    }

    #[test]
    fn a_hand_at_the_shoulder_has_no_line_to_turn_about() {
        let folded = Arm { hand: arm().upper.then(&arm().fore.then(&arm().upper).inverse().unwrap()), ..arm() };
        assert!(folded.elbow_turned(1.0).is_none());
    }
}
