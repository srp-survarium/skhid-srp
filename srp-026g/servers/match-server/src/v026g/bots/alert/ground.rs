//! A ground that a man holds in a fight ([`Ground`]).

use mapdata::Vec3;
use mission::Name;
use mission::map::{Area, Ground as Shape, Map, Position};

/// An area of the mission's map. Whoever holds it goes nowhere else while he fights: this is the one meaning of `hold`, for a man of a
/// group on watch and for one who goes with the players.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ground {
    area: Area,
    /// A place inside, from which its other places are looked for.
    middle: Vec3,
    /// No place of it is farther than this from there.
    reach_m: f32,
}

impl Ground {
    /// This area. None: no point of the map lies in it, so nobody knows how high its floor is.
    pub(crate) fn of(map: &Map, name: &Name) -> Option<Self> {
        let area = map.areas[name].clone();
        let (middle, reach_m) = match &area.ground {
            Shape::Circle { at, r } => (vec(map.points[at].position), r.0 as f32),
            Shape::Polygon(corners) => {
                let count = corners.len() as f64;
                let [x, z] = [0, 1].map(|axis| corners.iter().map(|corner| corner[axis]).sum::<f64>() / count);
                let away = |at: &Position| (at.x - x).hypot(at.z - z);
                let points = map.points.values().map(|point| point.position).filter(|&at| map.is_inside(name, at));
                let middle = points.min_by(|one, other| away(one).total_cmp(&away(other)))?;
                let far = corners.iter().map(|[x, z]| (x - middle.x).hypot(z - middle.z));
                (vec(middle), far.fold(0.0, f64::max) as f32)
            }
        };
        Some(Self { area, middle, reach_m })
    }

    /// The ground this wide round a place that is no area of the map.
    pub(crate) fn round(middle: Vec3, reach_m: f32) -> Self {
        let at = Name::new("middle").expect("a name");
        let ground = Shape::Circle { at, r: mission::Metres(reach_m.into()) };
        Self { area: Area { ground, low: None, high: None }, middle, reach_m }
    }

    pub(crate) fn has(&self, at: Vec3) -> bool {
        let at = Position { x: at.x.into(), y: at.y.into(), z: at.z.into() };
        let Vec3 { x, y, z } = self.middle;
        self.area.holds(at, |_center| Position { x: x.into(), y: y.into(), z: z.into() })
    }

    pub(crate) fn middle(&self) -> Vec3 {
        self.middle
    }

    pub(crate) fn reach_m(&self) -> f32 {
        self.reach_m
    }
}

fn vec(Position { x, y, z }: Position) -> Vec3 {
    Vec3::new(x as f32, y as f32, z as f32)
}

#[cfg(test)]
mod tests {
    use mission::kept_mission;

    use super::*;

    /// The kept mission's meadow has corners, and one of its points lies inside; its bridge end is a circle of 5 m.
    #[test]
    fn a_ground_is_round_its_center_or_round_a_point_inside_its_corners() {
        let mut map = kept_mission().map;
        let name = |word: &str| Name::new(word).expect("a name");
        let bridge = Ground::of(&map, &name("bridge_end")).expect("a circle");
        assert_eq!((bridge.middle(), bridge.reach_m()), (vec(map.points[&name("bridge")].position), 5.0));
        let beside = |x_m: f32| bridge.middle() + Vec3::new(x_m, 0.0, 0.0);
        assert_eq!([4.9, 5.1].map(|x_m| bridge.has(beside(x_m))), [true, false]);

        let corners = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]];
        map.areas.insert(name("yard"), Area { ground: Shape::Polygon(corners), low: None, high: None });
        map.points.values_mut().for_each(|point| point.position.x = -50.0);
        assert_eq!(Ground::of(&map, &name("yard")), None);
        for (point, x) in [("bridge", 1.0), ("tree_1", 12.0)] {
            map.points.get_mut(&name(point)).expect("a point").position = Position { x, y: 3.0, z: 5.0 };
        }
        let yard = Ground::of(&map, &name("yard")).expect("points inside");
        assert_eq!((yard.middle(), yard.reach_m()), (Vec3::new(12.0, 3.0, 5.0), 13.0));
        assert!(yard.has(Vec3::new(19.0, 0.0, 9.0)) && !yard.has(Vec3::new(21.0, 0.0, 9.0)));
    }
}
