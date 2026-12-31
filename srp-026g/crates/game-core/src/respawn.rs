//! When and where a player comes back (0.26g `player_respawn_rule_base` and `player_respawn_rule_core`, 0x316820 to 0x317790,
//! and `respawn_point_core`'s test, 0x2F4800).

use core::f32::math::sqrt;

use engine_math::{GameTime, Vec3, ceil, floor};

use crate::order::{Random, shuffle, sort};
use crate::statistics::Team;

/// What a step of the match lasts, ms: a player comes back at the end of one.
pub const STEP: u32 = 50;

/// When who died at `died` comes back: at the end of a step, the first one a step and their `delay` later. `step` is what one
/// lasts, ms, as the match has it.
pub fn back_at(died: GameTime, delay: u32, step: u32) -> GameTime {
    let at = died.0.wrapping_add(delay);
    let steps = if at > step { (at - step - 1) / STEP } else { 0 };
    GameTime(step.wrapping_add((steps + 1) * STEP))
}

/// A death's delay, ms: the match's own by what the player has, by the rule's scale.
pub fn delay(of_player: f32, scale: f32) -> u32 {
    floor(of_player * scale + 0.5) as u32
}

/// The whole seconds the hud shows until then. What an i32 does not hold is rounded to a float before it is scaled.
pub fn seconds_until(at: Option<GameTime>, now: GameTime) -> u32 {
    match at {
        Some(at) if at.0 > now.0 => {
            let left = at.0 - now.0;
            let left = if left > i32::MAX as u32 { f64::from(left as f32) } else { f64::from(left) };
            ceil((left * f64::from(0.001_f32)) as f32) as u32
        }
        _ => 0,
    }
}

/// Somebody in the world.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub at: Vec3,
    pub team: Team,
}

/// A place to come back at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: Vec3,
    /// How far the team's own have to be,
    pub ally_radius: f32,
    /// and the others.
    pub enemy_radius: f32,
}

impl Point {
    /// Whether nobody is too near for one of the team.
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "a body that is nowhere (NaN) is near nobody")]
    pub fn is_free(&self, team: Team, mut bodies: impl Iterator<Item = Body>) -> bool {
        bodies.all(|body| {
            let (x, y, z) = (body.at.x - self.at.x, body.at.y - self.at.y, body.at.z - self.at.z);
            let far = sqrt(x * x + z * z + y * y);
            !(if body.team == team { self.ally_radius } else { self.enemy_radius } > far)
        })
    }
}

/// Which of the free points are given to so many who come back, the first to the first: any, but those of a higher
/// priority before the others.
pub fn given<'a, P: Copy>(free: &'a mut [P], players: usize, random: &mut Random, priority: impl Fn(&P) -> u32) -> &'a [P] {
    shuffle(free, random);
    sort(free, |a, b| priority(a) > priority(b));
    &free[..players.min(free.len())]
}

/// The state a gun's random numbers begin at in a new life, of 1 to 2^31 - 2: another for each gun and each time, and the same
/// in every game, also one that has only just loaded the world.
pub fn gun_seed(place: u8, kit: u8, slot: u8, spawned: u32) -> u32 {
    let whose = u32::from(place) << 16 | u32::from(kit) << 8 | u32::from(slot);
    let mixed = whose.wrapping_mul(0x85EB_CA6B) ^ spawned.wrapping_mul(0x9E37_79B1);
    (mixed ^ mixed >> 15) % (i32::MAX as u32 - 1) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_death_ends_on_a_step() {
        for (delay, back) in [(0, 10_000), (1, 10_050), (50, 10_050), (51, 10_100), (5_000, 15_000), (5_001, 15_050)] {
            assert_eq!(back_at(GameTime(10_000), delay, STEP), GameTime(back), "{delay}");
        }
        assert_eq!(back_at(GameTime(0), 0, STEP), GameTime(100));
    }

    #[test]
    fn the_hud_counts_whole_seconds_down() {
        let until = |at| seconds_until(Some(GameTime(at)), GameTime(1_000));
        assert_eq!([until(1_000), until(1_001), until(2_000), until(2_050), until(900)], [0, 1, 1, 2, 0]);
        assert_eq!(seconds_until(None, GameTime(1_000)), 0);
        assert_eq!(seconds_until(Some(GameTime(2_900_000_897)), GameTime(0)), 2_900_002);
    }

    #[test]
    fn an_enemy_keeps_a_point_from_further_off() {
        let point = Point { at: Vec3::ZERO, ally_radius: 1.0, enemy_radius: 10.0 };
        let near = |team| [Body { at: Vec3::new(3.0, 0.0, 4.0), team: Team(team) }].into_iter();
        assert!(point.is_free(Team(0), near(0)));
        assert!(!point.is_free(Team(0), near(1)));
        assert!(point.is_free(Team(0), core::iter::empty()));
    }

    #[test]
    fn a_gun_never_begins_at_what_its_numbers_stay_at() {
        for seed in (0..20).flat_map(|place| (0..23).map(move |slot| gun_seed(place, 1, slot, 7_450 * u32::from(slot)))) {
            assert!((1..i32::MAX as u32).contains(&seed));
        }
        assert_ne!(gun_seed(3, 0, 7, 1_000), gun_seed(3, 0, 7, 1_050));
    }

    #[test]
    fn the_better_points_go_first() {
        let mut points = [(0, 1), (1, 3), (2, 1), (3, 3), (4, 2)];
        let given = given(&mut points, 3, &mut Random(5), |&(_, priority)| priority);
        assert_eq!([given[0].1, given[1].1, given[2].1], [3, 3, 2]);
        assert!(super::given(&mut [(0, 0); 2], 9, &mut Random(5), |&(_, priority)| priority).len() == 2);
    }
}
