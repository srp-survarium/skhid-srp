//! The rule positions are in the game's frame. Only the shared primitive
//! renderer and the sensors' own shapes use Bullet's frame.

#![forbid(unsafe_code)]

use super::{Fill, LineBuffer, LineColor, Near, Shape, WorldPoint, draw_primitive, extent, game, outline, sin_cos};
use crate::spawn_clearance::{ACROSS, HEIGHT};
use crate::vostok::world::map_points::{BatteryPoint, Spawn, SpawnGroup, Station};
use ::ragdoll::math::{Pose, Vec3};
use research_rule::ShapeKind;

pub(super) const TEAM_ZERO: LineColor = LineColor::opaque(48, 144, 255);
const TEAM_ONE: LineColor = LineColor::opaque(255, 128, 32);
const SHARED: LineColor = LineColor::opaque(0, 255, 255);
pub(super) const RESEARCH: LineColor = LineColor::opaque(192, 96, 255);
pub(super) const BATTERY: LineColor = LineColor::opaque(255, 216, 0);

fn bullet([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, -z)
}

/// A mast rooted at the player's feet and an arrow at chest height.
/// A yaw of zero looks along +Z, positive yaw turns toward -X.
fn arrow([x, y, z]: [f32; 3], yaw: f32, color: LineColor, lines: &mut LineBuffer) {
    let (sin, cos) = sin_cos(yaw);
    let at = |forward: f32, right: f32| [x - sin * forward + cos * right, y + 1.25, z + cos * forward + sin * right];
    let tip = at(1.0, 0.0);
    lines.push([x, y, z], at(0.0, 0.0), color);
    lines.push(at(0.0, 0.0), tip, color);
    for side in [-0.24, 0.24] {
        lines.push(at(0.65, side), tip, color);
    }
}

pub(super) fn spawn(point: Spawn<'_>, near: &Near, lines: &mut LineBuffer) {
    let color = match point.group {
        SpawnGroup::Zero => TEAM_ZERO,
        SpawnGroup::One => TEAM_ONE,
        SpawnGroup::Shared => SHARED,
    };
    let at = point.at.coordinates();
    let pose = Pose { position: bullet(at), ..Pose::IDENTITY };
    if near.includes(pose.position, 0.0) {
        arrow(at, point.yaw, color, lines);
    }
    // The additional body clearance of patch 414 only applies on the
    // two-team path. Keep it wireframe so the map's own checks show inside.
    if point.group != SpawnGroup::Shared {
        let body = Shape::Cylinder { radius: ACROSS, half_height: HEIGHT };
        outline(body, &pose, color, &Near { fill: Fill::Lines, ..*near }, lines);
    }
    for (check, shade) in [(&point.enemies, color), (&point.allies, color.shaded(0.6, 255))] {
        // A linked zone may be far from the spawn it guards.
        check.for_each_shape(|pose, shape| outline(shape, &pose, shade, near, lines));
        if let Some(radius) = check.radius {
            outline(Shape::Sphere { radius }, &pose, shade, near, lines);
        }
    }
}

/// A diamond on a short stem marks a position, without implying a solid
/// collider. Its foot is exactly the rule's item or HUD location.
fn pin([x, y, z]: [f32; 3], color: LineColor, fill: Fill, lines: &mut LineBuffer) {
    let bottom = [x, y + 0.55, z];
    let top = [x, y + 1.35, z];
    let ring = [[x + 0.3, y + 0.95, z], [x, y + 0.95, z + 0.3],
                [x - 0.3, y + 0.95, z], [x, y + 0.95, z - 0.3]];
    lines.push([x, y, z], bottom, color);
    for (i, a) in ring.into_iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        lines.push(a, b, color);
        lines.push(a, bottom, color);
        lines.push(a, top, color);
        if fill == Fill::Filled {
            let face = color.shaded(1.0, super::FILL_ALPHA);
            lines.push_triangle([bottom, a, b], face);
            lines.push_triangle([top, b, a], face);
        }
    }
}

pub(super) fn battery(at: WorldPoint, point: BatteryPoint, near: &Near, lines: &mut LineBuffer) {
    let at = at.coordinates();
    if !near.includes(bullet(at), 0.0) { return; }
    let color = match point {
        BatteryPoint::Drop | BatteryPoint::Station(Station::InPlay) => BATTERY,
        BatteryPoint::InactiveDrop | BatteryPoint::Station(Station::Inactive) => BATTERY.shaded(0.5, 255),
    };
    if let BatteryPoint::Station(_) = point {
        let [x, y, z] = at;
        let top = [x, y + 3.0, z];
        let base = [x, y + 2.2, z];
        lines.push(at, top, color);
        for tip in [[x + 1.0, y + 2.6, z], [x, y + 2.6, z + 1.0]] {
            lines.push(top, tip, color);
            lines.push(tip, base, color);
            if near.fill == Fill::Filled {
                lines.push_triangle([base, tip, top], color.shaded(1.0, super::FILL_ALPHA));
            }
        }
    } else {
        pin(at, color, near.fill, lines);
    }
}

pub(super) fn research(at: WorldPoint, shapes: &[research_rule::Shape], near: &Near, lines: &mut LineBuffer) {
    if near.includes(bullet(at.coordinates()), 0.0) {
        pin(at.coordinates(), RESEARCH, near.fill, lines);
    }
    for part in shapes {
        let [radius, half_height, _] = part.half;
        let shape = match part.kind {
            ShapeKind::Sphere => Shape::Sphere { radius },
            ShapeKind::Box => Shape::Box { half: part.half },
            ShapeKind::Cylinder => Shape::Cylinder { radius, half_height },
        };
        if !near.includes(bullet(part.centre), extent(shape)) { continue; }
        // The rule projects onto the three local axes to test a player.
        // Walk those same axes from the part's own world-space centre.
        let transform = |[x, y, z]: [f32; 3]| {
            let [u, v, w] = part.axes;
            game(core::array::from_fn(|i| part.centre[i] + x * u[i] + y * v[i] + z * w[i]))
        };
        draw_primitive(shape, transform, RESEARCH, near.fill, lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::buffer;
    use core::f32::consts::FRAC_PI_2;

    #[test]
    fn arrow_is_rooted_at_the_feet_and_follows_game_yaw() {
        let mut lines = buffer(4);
        for (yaw, tip) in [(0.0, [3.0, 3.25, 6.0]), (FRAC_PI_2, [2.0, 3.25, 5.0])] {
            lines.clear();
            arrow([3.0, 2.0, 5.0], yaw, TEAM_ZERO, &mut lines);
            assert_eq!(lines.vertices()[0].at, [3.0, 2.0, 5.0]);
            assert_eq!(lines.count(), 4);
            for end in [3, 5, 7] {
                for (actual, expected) in lines.vertices()[end].at.into_iter().zip(tip) {
                    assert!((actual - expected).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn pin_marks_the_exact_position_even_with_fill() {
        let mut lines = buffer(32);
        let at = [-4.0, 0.125, -17.5];
        pin(at, BATTERY, Fill::Lines, &mut lines);
        assert_eq!((lines.count(), lines.triangles()), (13, 0));
        let edges = lines.vertices().to_vec();
        assert_eq!(edges[0].at, at);
        lines.clear();
        pin(at, BATTERY, Fill::Filled, &mut lines);
        assert_eq!(lines.vertices(), edges);
        assert_eq!(lines.triangles(), 8);
        assert!(lines.triangle_vertices().iter().all(|v| v.at[1] > at[1]));
    }
}
