//! What a man of a mission's group makes of the bullets of silenced guns: one that was meant for him, and one that strikes something near
//! him. A loud gun he hears itself. And what he makes of his foes' fire reaching a thing of the mission near him, which the server knows
//! of from the games and not from a shot that it could follow.

use mapdata::{RayTree, Vec3};

use super::super::super::alert::{Bearing, Noise, Sign, SignKind, Time, Where};
use super::super::super::geom::{view_dir, yaw_to};
use super::super::super::know::{Percept, Source};
use super::super::super::rays;
use super::super::super::tuning::HearingTuning;
use super::super::super::view::{Heard, Place, QuietShot, ThingStrike};
use super::super::Due;

/// A bullet flies no farther than this, metres: longer than any line of sight on the maps.
const FLIES_M: f32 = 500.0;
/// The place by a wall that a bullet strikes is so far before it, metres: a man can stand there.
const BEFORE_WALL_M: f32 = 0.5;
/// The floor under a strike is looked for so far down, metres.
const FLOOR_WITHIN_M: f32 = 20.0;

/// A bullet that hits a living mate within this distance of the listener is heard as a body-hit thud (`S-15`).
const BODY_HIT_THUD_M: f32 = 5.5;
/// Lateral hit radius for checking whether a silenced bullet struck a nearby mate's torso, metres.
const BODY_HIT_RADIUS_M: f32 = 0.5;

/// The signs of the shots that came since `taken`, each with him who fired. `percepts`: what he has sensed in this think; `overlooked`:
/// whose shots he makes nothing of.
pub(super) fn signs(due: &Due, taken: &mut Heard, percepts: &[Percept], overlooked: &[Place]) -> Vec<(Place, Sign)> {
    let is_foes = |shot: &&QuietShot| due.view.place(shot.by).is_some_and(|by| due.view.is_foe(due.me.side, by)) && !overlooked.contains(&shot.by);
    let shots = taken.take(&due.view.quiet_shots).iter().filter(is_foes);
    let sign_of = |shot: &QuietShot| {
        let (kind, at) = if passes_close(shot, due.me.chest(), &due.tuning.alert.hears, &due.tactics.world.sight) {
            (SignKind::ShotAt, Where::Towards(Bearing(yaw_to(due.me.feet, shot.eye))))
        } else if let Some(hit_at) = struck_mate(due, shot) {
            (SignKind::Heard(Noise::BulletStrike), Where::At(hit_at))
        } else {
            let strike = strikes(due, shot)?;
            let closer_than_shooter = (due.me.eye() - strike).length() < (due.me.eye() - shot.eye).length();
            if is_sensed(shot, percepts) && !closer_than_shooter {
                return None;
            }
            (SignKind::Heard(Noise::BulletStrike), Where::At(strike))
        };
        Some((shot.by, Sign { kind, at, time: Time::of_clock(due.now) }))
    };
    shots.filter_map(sign_of).collect()
}

/// Whether `shot` struck a living mate within `BODY_HIT_THUD_M` of `due.me`, returning that mate's feet.
fn struck_mate(due: &Due, shot: &QuietShot) -> Option<Vec3> {
    let sight = &due.tactics.world.sight;
    let mate = due.view.mates_of(due.me.scope()).find(|mate| {
        mate.place != due.me.place
            && due.me.feet.distance_xz(mate.feet) <= BODY_HIT_THUD_M
            && {
                let chest = mate.chest();
                let nearest = shot.nearest_to(chest);
                (chest - nearest).length() <= BODY_HIT_RADIUS_M && rays::visible(sight, shot.eye, nearest)
            }
    })?;
    Some(mate.feet)
}

/// The signs of the things near him that his foes' fire has reached since `taken`.
pub(super) fn thing_signs(due: &Due, taken: &mut Heard) -> Vec<Sign> {
    let strikes = taken.take(&due.view.thing_strikes).iter();
    let heard = strikes.filter(|strike| due.view.relations.foes(due.me.side, strike.by) && hears_strike(due, strike.at));
    let sign_of = |strike: &ThingStrike| Sign { kind: SignKind::Heard(Noise::BulletStrike), at: Where::At(strike.at), time: Time::of_clock(due.now) };
    heard.map(sign_of).collect()
}

/// Whether what strikes at `point` is near enough for him to hear it.
fn hears_strike(due: &Due, point: Vec3) -> bool {
    (due.me.eye() - point).length() <= due.tuning.alert.hears.bullet_strike_m.get()
}

/// Whether he sees the shooter or heard the gun: then he knows more than the strike tells.
fn is_sensed(shot: &QuietShot, percepts: &[Percept]) -> bool {
    percepts.iter().any(|percept| percept.who == shot.by && (percept.source == Source::Seen || percept.time == shot.time))
}

/// Whether the bullet passes the man whose chest is there so close that it was meant for him, with no wall before that.
pub(crate) fn passes_close(shot: &QuietShot, chest: Vec3, hears: &HearingTuning, sight: &RayTree) -> bool {
    let nearest = shot.nearest_to(chest);
    (chest - nearest).length() <= hears.near_miss_m.get() && rays::visible(sight, shot.eye, nearest)
}

/// The floor by the thing that the bullet strikes, if he hears it.
fn strikes(due: &Due, shot: &QuietShot) -> Option<Vec3> {
    let sight = &due.tactics.world.sight;
    // Most bullets go nowhere near him.
    if !hears_strike(due, shot.nearest_to(due.me.eye())) {
        return None;
    }
    let way = view_dir(shot.yaw, shot.pitch);
    let flies = rays::ray_cast(sight, shot.eye, way, FLIES_M)?;
    let before = shot.eye + way * (flies - BEFORE_WALL_M).max(0.0);
    let down = rays::ray_cast(sight, before, Vec3::new(0.0, -1.0, 0.0), FLOOR_WITHIN_M).unwrap_or(0.0);
    hears_strike(due, shot.eye + way * flies).then_some(before - Vec3::new(0.0, down, 0.0))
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
            // Past him by 4 m into the wall: strike (8.2 m) is closer than shooter (23 m), so BulletStrike is NOT suppressed (`S-15`).
            (Vec3::new(40.0, 0.0, 17.0), false, Some(SignKind::Heard(Noise::BulletStrike))),
            (Vec3::new(40.0, 0.0, 17.0), true, Some(SignKind::Heard(Noise::BulletStrike))),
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
    fn a_hit_on_a_thing_is_a_strike_to_the_foes_of_the_shooter_who_stand_near_it() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 12.0));
        let players = s.human(1, 1, Vec3::new(10.0, 0.0, 30.0)).side;
        let near = Vec3::new(20.8, 0.0, 12.0);
        let far = Vec3::new(45.0, 0.0, 12.0);
        let own = s.view.places[0].side;
        s.view.thing_strikes = vec![
            ThingStrike { at: near, by: players, time: 900 },
            ThingStrike { at: far, by: players, time: 900 },
            ThingStrike { at: near, by: own, time: 900 },
        ]
        .into();
        let due = Due { now: 1_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &Tuning::default() };
        let mut taken = Heard::default();
        let signs: Vec<(SignKind, Where)> = thing_signs(&due, &mut taken).into_iter().map(|sign| (sign.kind, sign.at)).collect();
        assert_eq!(signs, [(SignKind::Heard(Noise::BulletStrike), Where::At(near))]);
        assert!(thing_signs(&due, &mut taken).is_empty(), "each hit once");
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
