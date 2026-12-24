//! A calm man's walk in the reckoning: a mission's rule calls him calm, and the game then plays his
//! stand, his setting off, his walk and his stop with clips of their own (docs/notes/calm_walk.md). The
//! crate calm-walk has the clips' metres; here is when he goes by them, and how he comes to them from
//! his other moves.

use calm_walk::{Doing, Gait, Stride};

use super::super::kin::{Blend, Kinematics, Local};
use super::MOVE_KEYS;
use crate::v026g::drive::key;

/// When he was told to be calm, and when no more: worlds come late, and the ticks after one are played
/// again as they were.
#[derive(Clone, Debug, Default)]
pub(super) struct Told(Vec<(u32, bool)>);

impl Told {
    pub(super) fn tell(&mut self, from: u32, calm: bool) {
        if self.at(from) != calm {
            self.0.push((from, calm));
        }
    }

    pub(super) fn at(&self, time: u32) -> bool {
        self.0.iter().rev().find(|(from, _)| *from <= time).is_some_and(|(_, calm)| *calm)
    }
}

/// Whether he is told to be calm, and his walk while he goes by it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Calm {
    told: bool,
    walk: Option<Walk>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Walk {
    gait: Gait,
    blend: Blend,
}

/// What a man with these keys does, if he does it calmly. Aside, crouched, sprinting, with his sights up
/// or firing he moves as any man.
fn doing(keys: u32) -> Option<Doing> {
    match keys & (MOVE_KEYS | key::CROUCH | key::SPRINT | key::AIM | key::FIRE | key::JUMP) {
        0 => Some(Doing::Stands),
        key::FORWARD => Some(Doing::Walks),
        _ => None,
    }
}

impl Calm {
    /// Whether he is told to be calm, from the next step on.
    pub(crate) fn tell(&mut self, calm: bool) {
        self.told = calm;
    }

    /// His velocity in the next step, by `keys` and at `level`, if he goes calmly. `moves`: the blend of
    /// his other moves. He comes from there to the calm walk, and they begin from his calm step.
    pub(crate) fn step(&mut self, keys: u32, level: f32, moves: &mut Blend, kin: &Kinematics) -> Option<Local> {
        let Some(doing) = doing(keys).filter(|_| self.told) else {
            self.walk = None;
            return None;
        };
        let (walk, begins) = match &mut self.walk {
            Some(walk) => (walk, false),
            none => (none.insert(Walk { gait: Gait::of(doing), blend: Blend::at(moves.now(kin.blend_ticks)) }), true),
        };
        let Stride { speed, anew } = walk.gait.tick(doing, level);
        let local = walk.blend.tick_along([speed, 0.0], anew || begins, kin.blend_ticks);
        *moves = Blend::at(local);
        Some(local)
    }

    /// Whether to let the forward key go now, for a point so many metres straight ahead; none for one who
    /// does not go calmly.
    pub(super) fn lets_go(&self, ahead: f32) -> Option<bool> {
        self.walk.map(|walk| walk.gait.lets_go(ahead))
    }

    /// The speed of the step before, if it was a calm one.
    pub(super) fn speed(&self, kin: &Kinematics) -> Option<f32> {
        self.walk.map(|walk| walk.blend.now(kin.blend_ticks)[0])
    }
}

#[cfg(test)]
mod tests {
    use mapdata::{Body, Vec3, WalkGrid};
    use survarium::v026g::match_msgs::TICK_MS;

    use super::super::super::reflex::WeaponKind;
    use super::super::tests::{fix, floor};
    use super::super::{BodyTrack, Estimate};
    use super::*;

    const FROM: u32 = 1_000;
    /// Along +x, for whom looks that way.
    const EAST: f32 = -std::f32::consts::FRAC_PI_2;
    /// The ticks that the shortest calm walk holds the key, and those until he stands.
    const HELD: u32 = 54;
    const STANDS: u32 = 130;
    const SHORTEST: f32 = 5.67;

    /// A floor, once with the walker of the game's own body and once without.
    fn floors() -> [WalkGrid; 2] {
        let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        let grid = || WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        [grid().with_client_walker(&triangles), grid()]
    }

    /// A man who is told to be calm, and stands.
    fn stands(grid: &WalkGrid) -> BodyTrack {
        let mut track = BodyTrack::default();
        track.fixed(fix(FROM, Vec3::new(3.0, 0.0, 5.0), EAST), &Kinematics::default(), Some(grid));
        assert!(track.tell_calm(FROM, true, WeaponKind::Rifle));
        track
    }

    /// He plays `keys` in the tick `at` ticks from the start; where he is then.
    fn plays(track: &mut BodyTrack, grid: &WalkGrid, at: u32, keys: u32) -> Estimate {
        track.decided(FROM + at * TICK_MS, keys, (0.0, 0.0), 0.0, &Kinematics::default(), Some(grid));
        *track.estimate().unwrap()
    }

    fn walk_and_stop(at: u32) -> u32 {
        if at <= HELD { key::FORWARD } else { 0 }
    }

    #[test]
    fn he_goes_the_length_of_his_clips_and_stands() {
        for grid in floors() {
            let mut track = stands(&grid);
            let end = (1..=STANDS).map(|at| plays(&mut track, &grid, at, walk_and_stop(at))).last().unwrap();
            assert!((end.feet.x - 3.0 - SHORTEST).abs() < 0.03, "{}", end.feet.x - 3.0);
            assert!(end.velocity[0].abs() < 1e-3);
        }
    }

    #[test]
    fn a_late_world_in_mid_walk_puts_him_back_and_he_keeps_his_step() {
        for grid in floors() {
            let (mut sure, mut put_back) = (stands(&grid), stands(&grid));
            let mut then = None;
            for at in 1..=STANDS {
                let is = plays(&mut sure, &grid, at, walk_and_stop(at));
                plays(&mut put_back, &grid, at, walk_and_stop(at));
                if at == 40 {
                    then = Some(is);
                }
                if at == 60 {
                    let then = then.unwrap();
                    let aside = Vec3::new(then.feet.x + 0.2, then.feet.y, then.feet.z);
                    let world = super::super::Fix { keys: then.keys, ..fix(then.time, aside, EAST) };
                    put_back.fixed(world, &Kinematics::default(), Some(&grid));
                }
            }
            let gone = |track: &BodyTrack| track.estimate().unwrap().feet.x;
            assert!((gone(&put_back) - gone(&sure) - 0.2).abs() < 0.01, "{} {}", gone(&put_back), gone(&sure));
        }
    }

    #[test]
    fn told_to_be_calm_no_more_he_runs() {
        for grid in floors() {
            let mut track = stands(&grid);
            for at in 1..=60 {
                plays(&mut track, &grid, at, key::FORWARD);
            }
            let speed = |track: &BodyTrack| track.estimate().unwrap().velocity[0];
            assert!((speed(&track) - 1.55).abs() < 0.03, "{}", speed(&track));
            assert!(!track.tell_calm(FROM + 61 * TICK_MS, false, WeaponKind::Rifle));
            for at in 61..=69 {
                plays(&mut track, &grid, at, key::FORWARD);
            }
            assert!((speed(&track) - 3.71).abs() < 0.03, "{}", speed(&track));
        }
    }

    #[test]
    fn with_a_pistol_in_his_hands_he_is_never_calm() {
        let [grid, _] = floors();
        let mut track = stands(&grid);
        assert!(!track.tell_calm(FROM + TICK_MS, true, WeaponKind::Pistol));
        for at in 1..=20 {
            plays(&mut track, &grid, at, key::FORWARD);
        }
        assert!(track.estimate().unwrap().velocity[0] > 3.0);
    }

    #[test]
    fn any_other_move_of_his_is_every_mans() {
        for grid in floors() {
            for keys in [key::LEFT, key::BACK, key::FORWARD | key::SPRINT, key::FORWARD | key::CROUCH, key::FORWARD | key::AIM] {
                let mut calm = stands(&grid);
                let mut plain = stands(&grid);
                assert!(!plain.tell_calm(FROM, false, WeaponKind::Rifle));
                for at in 1..=20 {
                    assert_eq!(plays(&mut calm, &grid, at, keys).feet, plays(&mut plain, &grid, at, keys).feet, "{keys:#x}, tick {at}");
                }
            }
        }
    }
}
