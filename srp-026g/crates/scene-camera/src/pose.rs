//! One picture of a shot: the eye, where it looks and how wide.

use mission_rule::tables::Tables;
use mission_rule::{Beside, Eye, Look, PointRow, Shot, Way};
use ragdoll::math::{PI, Vec3, sin_cos};

use crate::path::{along, soft};

/// A man as a camera takes him: where his feet are and which way he faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Man {
    pub feet: Vec3,
    /// A unit vector of the level.
    pub ahead: Vec3,
}

impl Man {
    /// A man at `feet` who faces (`x`, `z`), of any length.
    pub fn new(feet: [f32; 3], x: f32, z: f32) -> Man {
        let [fx, fy, fz] = feet;
        Man { feet: Vec3::new(fx, fy, fz), ahead: Vec3::new(x, 0.0, z).direction_or(Vec3::Z) }
    }

    /// The place `beside` him.
    fn at(&self, beside: Beside) -> Vec3 {
        let right = Vec3::new(self.ahead.z, 0.0, -self.ahead.x);
        self.feet + self.ahead * beside.ahead() + right * beside.right() + Vec3::Y * beside.up.metres()
    }
}

/// Where the camera is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub eye: Vec3,
    /// A unit vector.
    pub forward: Vec3,
    /// The angle of the picture's height, in degrees.
    pub fov: f32,
}

/// The picture of `shot` when `share` of its time has gone. `followed` and `looked_at`: the men, where the shot has
/// men. None while one it needs is not there.
pub fn at(shot: &Shot, tables: &Tables, share: f32, followed: Option<Man>, looked_at: Option<Man>) -> Option<Pose> {
    let point = |row: PointRow| {
        let [x, y, z] = tables.point(row)?.position();
        Some(Vec3::new(x, y, z))
    };
    let eye = match shot.eye {
        Eye::On(way) => {
            let mut points = [Vec3::ZERO; Way::MOST];
            let points = points.get_mut(..way.points().len())?;
            for (into, &row) in points.iter_mut().zip(way.points()) {
                *into = point(row)?;
            }
            along(points, share)
        }
        Eye::By(beside) => followed?.at(beside),
    };
    let target = match shot.look {
        Look::At(row) => point(row)?,
        Look::AtMan(height) => looked_at?.feet + Vec3::Y * height.metres(),
    };
    let [from, to] = shot.lens.map(|lens| f32::from(lens.degrees()));
    Some(Pose { eye, forward: (target - eye).direction_or(Vec3::Z), fov: from + (to - from) * soft(share) })
}

/// The transform of a camera at `eye` that looks along `forward`, a unit vector: the rows right, up, forward and the
/// place, with the horizon level.
pub fn view(eye: Vec3, forward: Vec3) -> [f32; 16] {
    // straight up or down there is no level to hold: as if it looked a little ahead
    let right = Vec3::new(forward.z, 0.0, -forward.x).direction_or(Vec3::X);
    let up = forward.cross(right);
    [
        right.x, right.y, right.z, 0.0, //
        up.x, up.y, up.z, 0.0, //
        forward.x, forward.y, forward.z, 0.0, //
        eye.x, eye.y, eye.z, 1.0,
    ]
}

/// The game's `projection` with the angle of the picture's height `fov`, in degrees. The picture's shape, how near
/// and how far it sees and the jitter of its frame stay the game's.
pub fn lens(projection: [f32; 16], fov: f32) -> [f32; 16] {
    let (sin, cos) = sin_cos(fov * (PI / 360.0));
    let (wide, high) = (projection[0], projection[5]);
    // a projection that says no shape is taken as sixteen by nine
    let aspect = if wide > 0.0 && high > 0.0 { high / wide } else { 16.0 / 9.0 };
    let mut with = projection;
    with[5] = cos / sin;
    with[0] = with[5] / aspect;
    with
}

#[cfg(test)]
mod tests {
    use mission_rule::tables::{Character, Point};
    use mission_rule::{Height, Lens};

    use super::*;

    fn row(n: u16) -> PointRow {
        PointRow::new(n).unwrap()
    }

    fn tables() -> Tables {
        let points = [[0.0, 2.0, 0.0], [10.0, 2.0, 0.0], [10.0, 2.0, 10.0]].map(|at| Point::at(at, 0.0).unwrap());
        Tables::of(Default::default(), &points, &[Character::default()], &[]).unwrap()
    }

    fn angle(degrees: u8) -> Lens {
        Lens::new(degrees).unwrap()
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn a_way_looks_at_its_point_and_zooms_softly() {
        let way = Way::through(&[row(0), row(1)]).unwrap();
        let shot = Shot { eye: Eye::On(way), look: Look::At(row(2)), lens: [angle(60), angle(30)] };
        let [first, middle, last] = [0.0, 0.5, 1.0].map(|share| at(&shot, &tables(), share, None, None).unwrap());
        assert!(near(first.eye, Vec3::new(0.0, 2.0, 0.0)) && near(last.eye, Vec3::new(10.0, 2.0, 0.0)));
        assert!(near(last.forward, Vec3::Z) && near(first.forward, Vec3::new(1.0, 0.0, 1.0).direction().unwrap()));
        assert_eq!([first.fov, middle.fov, last.fov], [60.0, 45.0, 30.0]);
    }

    #[test]
    fn a_place_by_a_man_turns_with_him_and_waits_for_him() {
        let height = Height::of(1.6).unwrap();
        let behind_to_the_right = Beside::of(-3.0, 1.0, height).unwrap();
        let shot = Shot { eye: Eye::By(behind_to_the_right), look: Look::AtMan(height), lens: [angle(45); 2] };
        let man = Man::new([5.0, 0.0, 5.0], 2.0, 0.0);
        let pose = at(&shot, &tables(), 0.3, Some(man), Some(man)).unwrap();
        // he faces +x: behind him is -x, and his right is -z
        assert!(near(pose.eye, Vec3::new(2.0, 1.6, 4.0)), "{:?}", pose.eye);
        assert!(near(pose.forward, Vec3::new(3.0, 0.0, 1.0).direction().unwrap()));
        assert_eq!(at(&shot, &tables(), 0.3, None, Some(man)), None);
        assert_eq!(at(&shot, &tables(), 0.3, Some(man), None), None);
    }

    #[test]
    fn a_lens_changes_the_angle_and_keeps_the_rest_of_the_projection() {
        let mut game = [0.0; 16];
        (game[0], game[5], game[8], game[10], game[14]) = (0.75, 1.5, 0.01, 1.0, -0.1);
        let with = lens(game, 90.0);
        assert!((with[5] - 1.0).abs() < 1e-5 && (with[0] - 0.5).abs() < 1e-5, "{with:?}");
        assert_eq!((with[8], with[10], with[14]), (0.01, 1.0, -0.1));
        assert!((lens([0.0; 16], 90.0)[0] - 0.5625).abs() < 1e-5);
    }

    #[test]
    fn a_view_has_a_level_horizon_and_the_eye_as_its_place() {
        let forward = Vec3::new(1.0, -1.0, 0.0).direction().unwrap();
        let m = view(Vec3::new(1.0, 2.0, 3.0), forward);
        let (right, up) = (Vec3::new(m[0], m[1], m[2]), Vec3::new(m[4], m[5], m[6]));
        assert_eq!((m[1], &m[12..]), (0.0, &[1.0, 2.0, 3.0, 1.0][..]));
        assert!(near(right, -Vec3::Z) && up.y > 0.7 && up.x > 0.7);
        assert!(view(Vec3::ZERO, -Vec3::Y).iter().all(|n| n.is_finite()));
    }
}
