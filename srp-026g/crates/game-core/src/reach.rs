//! How far from the middle of a zone's shape somebody is: 0 there, 1 at its edge and beyond (0.26g 0x2F9860).

use engine_math::Vec3;

/// A shape, by its sizes. A cylinder and a capsule stand up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Solid {
    Ball { radius: f32 },
    Box { half: Vec3 },
    Cylinder { radius: f32, half: f32 },
    Capsule { radius: f32, half: f32 },
}

/// Where a shape stands: its own three ways and its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub ways: [Vec3; 3],
    pub middle: Vec3,
}

/// So near to the middle of a part, somebody is in the middle of the whole.
const IN_THE_MIDDLE: f32 = 0.001;

/// How far out `point` is of a shape of these parts, by the part that it is the deepest in.
pub fn out_of(parts: impl IntoIterator<Item = (Solid, Stand)>, point: Vec3) -> f32 {
    let mut least = 1.0;
    for (solid, stand) in parts {
        let away = (stand.middle - point).length();
        if away < IN_THE_MIDDLE {
            return 0.0;
        }
        let part = away / solid.edge(&stand, point);
        let part = if part < 1.0 { part } else { 1.0 };
        least = if part > least { least } else { part };
    }
    least
}

impl Solid {
    /// How far from its middle its edge is, that way out where `point` lies.
    fn edge(self, stand: &Stand, point: Vec3) -> f32 {
        match self {
            Solid::Ball { radius } => radius,
            Solid::Box { half } => side(half, stand, point),
            Solid::Cylinder { radius, half } => {
                let up = stand.ways[1];
                match along(up, half, stand.middle, point) {
                    Along::Beside(axis) => round(axis, radius, stand.middle, point),
                    end => {
                        let way = if end == Along::Above { up } else { -up };
                        let off = point - stand.middle;
                        let rise = off.x * way.x + way.z * off.z + way.y * off.y;
                        length_from_z(off) * (half / rise)
                    }
                }
            }
            Solid::Capsule { radius, half } => {
                let up = stand.ways[1];
                match along(up, half, stand.middle, point) {
                    Along::Beside(axis) => round(axis, radius, stand.middle, point),
                    end => {
                        let up = up * half;
                        let cap = if end == Along::Above { up + stand.middle } else { stand.middle - up };
                        let off = point - cap;
                        let out = off * (1.0 / length_from_z(off)) * radius + cap;
                        length_from_z(out - stand.middle)
                    }
                }
            }
        }
    }
}

/// How far from the middle of a box the point of it is that is the nearest to `point`. The game has a box's third size
/// negative, out of its physics, and so takes it to be at the far side there, wherever `point` is.
fn side(half: Vec3, stand: &Stand, point: Vec3) -> f32 {
    let off = point - stand.middle;
    let mut at = stand.middle;
    for (way, most) in stand.ways.into_iter().zip([half.x, half.y, -half.z]) {
        let way = way * (1.0 / length_from_z(way));
        let far = way.z * off.z + way.y * off.y + way.x * off.x;
        let far = if far > most { most } else { far };
        let far = if -most > far { -most } else { far };
        at = way * far + at;
    }
    length_from_z(stand.middle - at)
}

/// Where next to the line from a shape's one end to the other a point is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Along {
    Above,
    /// Beside it: the point of the line that is the nearest.
    Beside(Vec3),
    Below,
}

fn along(up: Vec3, half: f32, middle: Vec3, point: Vec3) -> Along {
    let up = up * half;
    let top = up + middle;
    let down = middle - up - top;
    let off = point - top;
    let part = (off.x * down.x + off.z * down.z + off.y * down.y)
        / (down.x * down.x + down.z * down.z + down.y * down.y);
    if part > 0.0 && part < 1.0 {
        Along::Beside(down * part + top)
    } else if part < 0.0 {
        Along::Above
    } else {
        Along::Below
    }
}

/// How far from its middle a round shape's side is, seen from its axis.
fn round(axis: Vec3, radius: f32, middle: Vec3, point: Vec3) -> f32 {
    let off = point - axis;
    let out = off * (1.0 / length_from_x(off)) * radius + axis;
    length_from_x(out - middle)
}

// The game adds the squares in one order here and in another there, which the last bit can tell.

fn length_from_z(Vec3 { x, y, z }: Vec3) -> f32 {
    core::f32::math::sqrt(z * z + y * y + x * x)
}

fn length_from_x(Vec3 { x, y, z }: Vec3) -> f32 {
    core::f32::math::sqrt(x * x + z * z + y * y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UPRIGHT: Stand =
        Stand { ways: [Vec3::new(1.0, 0.0, 0.0), Vec3::Y, Vec3::new(0.0, 0.0, 1.0)], middle: Vec3::ZERO };

    fn out(solid: Solid, x: f32, y: f32, z: f32) -> f32 {
        out_of([(solid, UPRIGHT)], Vec3::new(x, y, z))
    }

    #[test]
    fn a_ball_is_as_far_out_everywhere() {
        let ball = Solid::Ball { radius: 4.0 };
        assert_eq!([out(ball, 0.0, 0.0, 0.0), out(ball, 0.0, 2.0, 0.0), out(ball, 0.0, 0.0, 9.0)], [0.0, 0.5, 1.0]);
    }

    #[test]
    fn a_cylinder_has_flat_ends() {
        let cylinder = Solid::Cylinder { radius: 2.0, half: 4.0 };
        assert_eq!([out(cylinder, 1.0, 0.0, 0.0), out(cylinder, 0.0, 0.0, 3.0)], [0.5, 1.0]);
        // over its top and under its bottom
        assert_eq!([out(cylinder, 0.0, 8.0, 0.0), out(cylinder, 1.0, -5.0, 0.0)], [1.0, 1.0]);
    }

    #[test]
    fn a_capsule_has_round_ends() {
        let capsule = Solid::Capsule { radius: 1.0, half: 2.0 };
        assert_eq!([out(capsule, 0.5, 0.0, 0.0), out(capsule, 0.0, -2.5, 0.0)], [0.5, 2.5 / 3.0]);
        assert_eq!(out(capsule, 0.0, 2.5, 0.0), 2.5 / 3.0);
    }

    #[test]
    fn a_box_is_measured_to_its_far_side_along_z() {
        let solid = Solid::Box { half: Vec3::new(1.0, 1.0, 3.0) };
        assert_eq!([out(solid, 0.0, 0.0, 1.5), out(solid, 0.0, 0.0, -1.5)], [0.5, 0.5]);
        assert_eq!(out(solid, 4.0, 4.0, 4.0), 1.0);
    }

    #[test]
    fn the_part_it_is_the_deepest_in_counts() {
        let at = |x| Stand { middle: Vec3::new(x, 0.0, 0.0), ..UPRIGHT };
        let ball = Solid::Ball { radius: 4.0 };
        let point = Vec3::new(1.0, 0.0, 0.0);
        assert_eq!(out_of([(ball, at(4.0)), (ball, at(3.0)), (ball, at(9.0))], point), 0.5);
        assert_eq!(out_of([(ball, at(4.0)), (ball, at(1.0))], point), 0.0);
        assert_eq!(out_of([], point), 1.0);
    }
}
