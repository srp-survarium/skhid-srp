//! What a blast does to those near it: the nearer, the more, and what stands between takes from it. Every sum is made in the
//! game's order.

use engine_math::Vec3;

/// A blast's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub radius: f32,
    /// What it does at its edge, and at its middle.
    pub least: f32,
    pub most: f32,
    /// How much armour it goes through.
    pub pierce: f32,
}

/// A straight way from a blast's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: Vec3,
    /// Of length 1; of a ray to the middle itself, no direction (NaN).
    pub direction: Vec3,
    pub length: f32,
}

/// What a match has around a blast.
pub trait Around {
    /// Somebody the blast may hurt.
    type Body: Copy;
    /// What a ray meets.
    type Met;

    /// Where they stand.
    fn place(&self, body: Self::Body) -> Vec3;
    /// Moves their bones to where they are now.
    fn pose(&mut self, body: Self::Body);
    fn bone(&self, body: Self::Body, bone: u32) -> Vec3;
    /// What is on the way, the nearest first.
    fn meets(&self, ray: &Ray) -> impl Iterator<Item = Self::Met>;
    fn is_of(&self, met: &Self::Met, body: Self::Body) -> bool;
    fn normal(&self, met: &Self::Met) -> Vec3;
    fn armour(&self, met: &Self::Met) -> f32;
    fn hurts(&mut self, body: Self::Body, bone: u32, at: Vec3, damage: f32);
}

impl Blast {
    /// Hurts `bodies` at each of `bones` that the blast reaches.
    pub fn hurts<A: Around>(
        &self, around: &mut A, middle: Vec3, bodies: impl Iterator<Item = A::Body>, bones: impl Iterator<Item = u32> + Clone,
    ) {
        for body in bodies {
            let Some(damage) = self.damage(length(middle - around.place(body))) else { continue };
            around.pose(body);
            for bone in bones.clone() {
                let at = around.bone(body, bone);
                let left = self.left(around, middle, at, Some(body));
                if left > 0.0 {
                    around.hurts(body, bone, at, left / self.pierce * damage);
                }
            }
        }
    }

    /// What it does so far from its middle, if it reaches there.
    fn damage(&self, distance: f32) -> Option<f32> {
        let share = (self.radius - distance) / self.radius;
        // without a radius that is no number, and the blast is everywhere
        let is_past = share < 0.0;
        (!is_past).then_some((self.most - self.least) * share + self.least)
    }

    /// What of its pierce is left at a place, or before `body` if that is met on the way.
    pub fn left<A: Around>(&self, around: &A, middle: Vec3, place: Vec3, body: Option<A::Body>) -> f32 {
        let ray = Ray::between(middle, place);
        let mut left = self.pierce;
        for met in around.meets(&ray) {
            if body.is_some_and(|body| around.is_of(&met, body)) {
                break;
            }
            // only a face turned to the blast stops something of it
            if dot(around.normal(&met), ray.direction) < 0.0 {
                left *= goes_through(left, around.armour(&met));
            }
        }
        left
    }
}

impl Ray {
    fn between(from: Vec3, to: Vec3) -> Ray {
        let way = to - from;
        let length = length(way);
        Ray { from, direction: way * (1.0 / length), length }
    }
}

/// What share of so much pierce an armour lets through.
fn goes_through(pierce: f32, armour: f32) -> f32 {
    let over = if armour == 0.0 { 1.0 } else { share((pierce - armour) / armour) };
    let lost = 1.0 - over;
    1.0 - lost * lost
}

/// Between nothing and all; what is no number is all.
fn share(value: f32) -> f32 {
    if value <= 0.0 {
        0.0
    } else if value <= 1.0 {
        value
    } else {
        1.0
    }
}

fn dot(one: Vec3, other: Vec3) -> f32 {
    one.z * other.z + one.y * other.y + one.x * other.x
}

fn length(way: Vec3) -> f32 {
    core::f32::math::sqrt(dot(way, way))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAG: Blast = Blast { radius: 10.0, least: 0.05, most: 1.3, pierce: 0.15 };

    /// Somebody 5 m along x with two bones, behind walls of these armours, each turned to the blast or away.
    struct Yard {
        walls: Vec<(f32, bool)>,
        posed: bool,
        hurt: Vec<(u32, f32)>,
    }

    impl Around for Yard {
        type Body = ();
        /// A wall, or the body behind them all.
        type Met = Option<(f32, bool)>;

        fn place(&self, (): ()) -> Vec3 {
            Vec3::new(5.0, 0.0, 0.0)
        }

        fn pose(&mut self, (): ()) {
            self.posed = true;
        }

        fn bone(&self, (): (), bone: u32) -> Vec3 {
            assert!(self.posed);
            Vec3::new(5.0, bone as f32, 0.0)
        }

        fn meets(&self, _: &Ray) -> impl Iterator<Item = Self::Met> {
            let walls = self.walls.iter().map(|wall| Some(*wall));
            walls.chain([None, Some((100.0, true))])
        }

        fn is_of(&self, met: &Self::Met, (): ()) -> bool {
            met.is_none()
        }

        fn normal(&self, met: &Self::Met) -> Vec3 {
            let (_, is_turned) = met.expect("a wall");
            Vec3::new(if is_turned { -1.0 } else { 1.0 }, 0.0, 0.0)
        }

        fn armour(&self, met: &Self::Met) -> f32 {
            met.expect("a wall").0
        }

        fn hurts(&mut self, (): (), bone: u32, _: Vec3, damage: f32) {
            self.hurt.push((bone, damage));
        }
    }

    fn behind(blast: Blast, walls: &[(f32, bool)]) -> Vec<(u32, f32)> {
        let mut yard = Yard { walls: walls.to_vec(), posed: false, hurt: vec![] };
        blast.hurts(&mut yard, Vec3::ZERO, [()].into_iter(), [0, 1].into_iter());
        yard.hurt
    }

    #[test]
    fn the_nearer_the_more_and_nothing_past_the_edge() {
        let half = (1.3f32 - 0.05) * 0.5 + 0.05;
        assert_eq!(behind(FRAG, &[]), [(0, half), (1, half)]);
        assert_eq!(behind(Blast { radius: 5.0, ..FRAG }, &[]), [(0, 0.05), (1, 0.05)]);
        assert_eq!(behind(Blast { radius: 4.9, ..FRAG }, &[]), []);
    }

    #[test]
    fn a_wall_takes_by_its_armour_and_only_on_its_near_side() {
        let open = behind(FRAG, &[]);
        assert_eq!(behind(FRAG, &[(0.0, true), (5.0, false)]), open);
        assert_eq!(behind(FRAG, &[(0.15, true)]), []);
        let thin = behind(FRAG, &[(0.1, true)])[0].1 / open[0].1;
        assert!((thin - 0.75).abs() < 1e-6, "{thin}");
    }
}
