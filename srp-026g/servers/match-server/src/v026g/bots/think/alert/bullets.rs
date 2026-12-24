//! What a man of a mission's group makes of the bullets of silenced guns: one that was meant for him, and one that strikes something near
//! him. A loud gun he hears itself.

use mapdata::Vec3;

use super::super::super::alert::{Bearing, Noise, Sign, SignKind, Time, Where};
use super::super::super::geom::{view_dir, yaw_to};
use super::super::super::know::{Percept, Source};
use super::super::super::rays;
use super::super::super::view::{Heard, Place, QuietShot};
use super::super::Due;

/// A bullet flies no farther than this, metres: longer than any line of sight on the maps.
const FLIES_M: f32 = 500.0;
/// The place by a wall that a bullet strikes is so far before it, metres: a man can stand there.
const BEFORE_WALL_M: f32 = 0.5;
/// The floor under a strike is looked for so far down, metres.
const FLOOR_WITHIN_M: f32 = 20.0;

/// The signs of the shots that came since `taken`, each with him who fired. `percepts`: what he has sensed in this think; `overlooked`:
/// whose shots he makes nothing of.
pub(super) fn signs(due: &Due, taken: &mut Heard, percepts: &[Percept], overlooked: &[Place]) -> Vec<(Place, Sign)> {
    let is_foes = |shot: &&QuietShot| due.view.place(shot.by).is_some_and(|by| due.view.is_foe(due.me.side, by)) && !overlooked.contains(&shot.by);
    let shots = taken.take(&due.view.quiet_shots).iter().filter(is_foes);
    let sign_of = |shot: &QuietShot| {
        let (kind, at) = if passes(due, shot) {
            (SignKind::ShotAt, Where::Towards(Bearing(yaw_to(due.me.feet, shot.eye))))
        } else if is_sensed(shot, percepts) {
            return None;
        } else {
            (SignKind::Heard(Noise::BulletStrike), Where::At(strikes(due, shot)?))
        };
        Some((shot.by, Sign { kind, at, time: Time::of_clock(due.now) }))
    };
    shots.filter_map(sign_of).collect()
}

/// Whether he sees the shooter or heard the gun: then he knows more than the strike tells.
fn is_sensed(shot: &QuietShot, percepts: &[Percept]) -> bool {
    percepts.iter().any(|percept| percept.who == shot.by && (percept.source == Source::Seen || percept.time == shot.time))
}

/// Whether the bullet passes him so close that it was meant for him, with no wall before that.
fn passes(due: &Due, shot: &QuietShot) -> bool {
    let nearest = nearest_to(due.me.chest(), shot);
    (due.me.chest() - nearest).length() <= due.tuning.alert.hears.near_miss_m.get() && rays::visible(&due.tactics.world.sight, shot.eye, nearest)
}

/// Where the bullet comes nearest to `point`, if nothing stops it.
fn nearest_to(point: Vec3, shot: &QuietShot) -> Vec3 {
    let way = view_dir(shot.yaw, shot.pitch);
    shot.eye + way * (point - shot.eye).dot(way).max(0.0)
}

/// The floor by the thing that the bullet strikes, if he hears it.
fn strikes(due: &Due, shot: &QuietShot) -> Option<Vec3> {
    let (sight, ear) = (&due.tactics.world.sight, due.me.eye());
    let is_near = |point: Vec3| (ear - point).length() <= due.tuning.alert.hears.bullet_strike_m.get();
    // Most bullets go nowhere near him.
    if !is_near(nearest_to(ear, shot)) {
        return None;
    }
    let way = view_dir(shot.yaw, shot.pitch);
    let flies = rays::ray_cast(sight, shot.eye, way, FLIES_M)?;
    let before = shot.eye + way * (flies - BEFORE_WALL_M).max(0.0);
    let down = rays::ray_cast(sight, before, Vec3::new(0.0, -1.0, 0.0), FLOOR_WITHIN_M).unwrap_or(0.0);
    is_near(shot.eye + way * flies).then_some(before - Vec3::new(0.0, down, 0.0))
}

#[cfg(test)]
mod tests {
    use super::super::super::super::objective::{Mode, TeamMode};
    use super::super::super::super::plays::tests::Scenario;
    use super::super::super::super::tuning::Tuning;
    use super::*;

    /// He stands 7 m before the field's wall, and the player far off to his side fires along it or past him.
    #[test]
    fn a_silenced_bullet_is_a_sign_where_it_strikes_and_one_meant_for_him_says_from_where() {
        let stands = Vec3::new(33.0, 0.0, 12.0);
        let from = Vec3::new(10.0, 0.0, 12.0);
        for (aims_at, senses_shot, kind) in [
            // Past him by 4 m into the wall: he hears the strike, unless he heard the gun.
            (Vec3::new(40.0, 0.0, 17.0), false, Some(SignKind::Heard(Noise::BulletStrike))),
            (Vec3::new(40.0, 0.0, 17.0), true, None),
            // Past him by 1 m.
            (Vec3::new(33.0, 0.0, 13.0), false, Some(SignKind::ShotAt)),
            (Vec3::new(33.0, 0.0, 13.0), true, Some(SignKind::ShotAt)),
            // Away from him.
            (Vec3::new(10.0, 0.0, 35.0), false, None),
        ] {
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, stands);
            let player = s.human(1, 1, from);
            let shot = QuietShot { by: 1, time: 900, eye: player.eye(), yaw: yaw_to(from, aims_at), pitch: 0.0 };
            s.view.quiet_shots.push(shot);
            let due = Due { now: 1_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &Tuning::default() };
            let gun = Percept { who: 1, at: from, error_m: 0.0, time: 900, source: Source::Heard, busy: true };
            let mut taken = Heard::default();
            let signs = signs(&due, &mut taken, if senses_shot { std::slice::from_ref(&gun) } else { &[] }, &[]);
            assert_eq!(signs.first().map(|(by, sign)| (*by, sign.kind)), kind.map(|kind| (1, kind)), "at {aims_at:?}, he heard the gun: {senses_shot}");
            if let Some((_, Sign { kind: SignKind::Heard(_), at: Where::At(at), .. })) = signs.first() {
                assert!((at.x - 39.5).abs() < 0.2 && at.y.abs() < 0.05, "by the wall, on the floor: {at:?}");
            }
            assert!(super::signs(&due, &mut taken, &[], &[]).is_empty(), "each shot once");
        }
    }

    #[test]
    fn a_mates_silenced_bullet_is_no_sign() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(33.0, 0.0, 12.0));
        let eye = s.bot(1, 0, Vec3::new(10.0, 0.0, 12.0)).eye();
        s.view.quiet_shots.push(QuietShot { by: 1, time: 900, eye, yaw: yaw_to(Vec3::new(10.0, 0.0, 12.0), Vec3::new(33.0, 0.0, 13.0)), pitch: 0.0 });
        let due = Due { now: 1_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &Tuning::default() };
        assert!(signs(&due, &mut Heard::default(), &[], &[]).is_empty());
    }
}
