//! Holding fire while a teammate is in the line of fire (the owner,
//! 2026-10-23: bots shoot at an enemy through a teammate, bot or player,
//! standing between them).
//!
//! The game has friendly fire: a bullet hits whatever body it meets first,
//! a teammate's too (PROVEN by the saved worlds: each place's damage from
//! each other place, and the team-kill counter, event 4). The aim's own
//! test ([`super::aimpoint::Sight::clear_shot`]) looks at the world only,
//! so a bot fired with a teammate's body on the line.
//!
//! A teammate blocks the shot when his body comes within a margin of a
//! line the bullets may take, short of the target and up to
//! [`FriendlyFireTuning::past_target_m`] past it (a miss goes on). The
//! lines are the view now and the view it turns to
//! this tick, as the wall test's; the margin is the body's half width and,
//! growing with the distance along the line, the weapon's spread
//! ([`FriendlyFireTuning::spread_deg`]: an automatic weapon's burst
//! bloom, a shotgun's pellets) and the aim's error to come (the view
//! wanders about the target from tick to tick). A human teammate's body is
//! reckoned on from his last input, so his margin is a little wider.
//!
//! The body is the upright segment from the shins to the top of the head,
//! as [`super::aimpoint::Part`]'s heights: 0.26g's own hit boxes (PROVEN,
//! data).
//!
//! Near the shooter the margin is at least [`FriendlyFireTuning::near_m`]:
//! the body and a semi-automatic's or a bolt's thin spread alone gave
//! 0.35-0.5 m within 10 m, and in the soak half the team hits came through
//! that band (12 seeds each, the floor off and on: TDM 6 against 6, team
//! hits 187 -> 101 and team kills 24 -> 8, kills 1367 -> 1425; batteries
//! 4 against 4, 165 -> 82 and 22 -> 7, kills 1733 -> 1757).
//!
//! What a team kill costs (PROVEN, 0.26g): the game credits a kill only
//! when the killer is neither the victim nor of his team
//! (`shared_statistics::on_player_killed` 0x2F4EB0, the team test at
//! 0x2F5049): a team kill is a death with no one's kill, and pays and
//! scores nothing. In the saved bot matches, bots team-killed 10.5 per 100
//! deaths before this module (79 of 753, 2026-10-16) and 3.1 with it
//! (6 of 194, 2026-10-23); human matches 0.7-2.5.
//!
//! With a teammate in the way the bot does not fire and steps to the side
//! away from him ([`Blocked::away`]), as a player would to clear his line.
//!
//! A bot decides its input up to two ticks before the game plays it
//! ([`super::encode::LEAD_TICKS`]), from a view of its teammates as of the
//! clock: a teammate walking across the line in that time was missed (in
//! 6da44bbb at 437.95 s the owner was 0.86 m off a bot's line 2 m on,
//! walking toward it, and that bot killed him within the second). Each
//! teammate is also taken where his velocity puts him at the tick decided
//! ([`FriendlyFireTuning::lead`]). In the real-map bench (16 seeds, the
//! game's spread), team hits between bodies 0.3 m or more apart went 2.8 ->
//! 1.6 a seed in batteries and 11.1 -> 5.9 in team deathmatch, team kills
//! 6.4 -> 4.3 and 8.4 -> 7.2, kills unchanged (`player_bots_behaviour.md`
//! §2.9).
//!
//! A teammate within [`FriendlyFireTuning::touch_m`] of the shooter
//! blocks whatever his angle off the line, if any of his body is in the
//! front half of it and level with the eye. The server reckons each body on
//! from its last world with no other body in the way (`body.rs`), so two
//! bodies that touch or are wedged are half a metre to a few metres off in
//! the bot's picture, and a teammate in front of it there can be beside or
//! behind it, or stand in it, where the line test does not look. In the
//! owner's matches of 2026-10-24 (0x5e7d0fc0, 0x31632b5a, per-tick
//! recordings) 6 of the 10 team kills were at 0-2.5 m: 5 inside the line
//! test's margin on the true bodies, and in one the two stood in one
//! another. In 5 of them the shooter's or the victim's reckoning was
//! 0.45-4.8 m off about then (its trace, the worlds' corrections)
//! (`player_bots_behaviour.md` §2.13).

use mapdata::Vec3;

use survarium::v026g::weapons::{Stance, character_dispersion};

use super::guns::{Gun, SHOTGUN_CATEGORY};
use super::kin::forward;
use super::tuning::FriendlyFireTuning;
use super::view::{MatchView, Place, PlaceView, SparedThing};
use crate::v026g::drive::key;

/// How the shooter's sights are, for the cone of the shot ([`FriendlyFireTuning::spread`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sights {
    /// Pressed `aim_time` ago or more: the base alone, whatever he does.
    AimedIn,
    /// From the hip, or still aiming in: the stance's part counts (the bloom too, which is not tracked: 0).
    Hip(Stance),
}

impl Sights {
    /// The sights of a shooter holding `keys` (`strafing`: it side-steps to fire, as the keys will have it), aimed in or not.
    pub(super) fn of(aimed_in: bool, keys: u32, strafing: bool) -> Self {
        if aimed_in {
            return Self::AimedIn;
        }
        let fb = keys & (key::FORWARD | key::BACK);
        let lr = keys & (key::LEFT | key::RIGHT);
        Self::Hip(Stance {
            crouched: keys & key::CROUCH != 0,
            moving: strafing || fb == key::FORWARD || fb == key::BACK || lr == key::LEFT || lr == key::RIGHT,
            sprinting: keys & key::SPRINT != 0,
            jumping: keys & key::JUMP != 0,
            aimed: false,
        })
    }
}

/// The widest cone of any pellet ammunition (`buck_dispersion`, full angle, degrees), read once from the data.
fn pellet_cone_deg() -> f32 {
    static CONE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *CONE.get_or_init(|| {
        survarium::v026g::damage::ammo()
            .iter()
            .filter(|a| a.buck_shot > 1)
            .map(|a| a.buck_dispersion)
            .fold(0.0, f32::max)
    })
}

/// The half angle, degrees, a bullet of `gun` may take off the line it was aimed along.
pub(super) fn spread_of_data(gun: &Gun, sights: Sights) -> f32 {
    let d = &gun.dispersion;
    let cone = match sights {
        Sights::AimedIn => d.cone_deg(0.0, 0.0, true),
        Sights::Hip(stance) => d.cone_deg(character_dispersion().of(stance, d), 0.0, false),
    };
    let pellets = if gun.category == SHOTGUN_CATEGORY { pellet_cone_deg() } else { 0.0 };
    (cone + pellets) * 0.5
}

/// A teammate in the line of fire, or a thing that the shooter's side spares ([`SparedThing`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Blocked {
    /// None: it is a thing.
    pub(super) who: Option<Place>,
    /// The side key that steps away from it (the shooter's left or right
    /// of the line).
    pub(super) away: u32,
}

/// A bot holding fire for a teammate in its line, as its fire step saw
/// it this tick ([`super::reflex::Reflex::held_for`]): the real-map
/// bench's blocked spells (`player_bots_behaviour.md` §2.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Held {
    pub(super) who: Place,
    /// It would have fired but for him (aimed, in range, a round in).
    pub(super) ready: bool,
    /// Its legs run.
    pub(super) running: bool,
}

/// The body's segment over the feet, standing and crouched, metres: the
/// shins to the top of the head.
const BODY_STANDING: (f32, f32) = (0.25, 1.75);
const BODY_CROUCHED: (f32, f32) = (0.15, 1.15);

/// A shot weighed against the teammates.
#[derive(Clone, Copy)]
pub(super) struct Shot<'a> {
    /// Its lines from the shooter's eye.
    pub(super) dirs: &'a [Vec3],
    /// The target's distance, metres.
    pub(super) distance: f32,
    /// Its spread from the line, radians ([`FriendlyFireTuning::spread`]).
    pub(super) spread: f32,
    /// Each teammate is taken where the view has him, half way and this far along his velocity ([`FriendlyFireTuning::lead`]).
    pub(super) ahead_s: f32,
}

/// The nearest teammate of `me` whose body comes within the margin of any
/// of the shot's lines, short of the target and
/// [`FriendlyFireTuning::past_target_m`] past it, or who
/// stands within [`FriendlyFireTuning::touch_m`] in front of it; or a
/// spared thing that is nearer on one of the lines.
pub(super) fn blocking(me: &PlaceView, view: &MatchView, shot: &Shot<'_>, t: &FriendlyFireTuning) -> Option<Blocked> {
    blocking_with(me, view, shot, t, |_, _| true)
}

/// [`blocking`] with a world-visibility check `sees(me_eye, mate_point)` run
/// lazily only when a teammate's body or a thing blocks the line of fire: one
/// behind a solid wall is ignored instead of disarming the shooter.
pub(super) fn blocking_with(
    me: &PlaceView,
    view: &MatchView,
    shot: &Shot<'_>,
    t: &FriendlyFireTuning,
    mut sees: impl FnMut(Vec3, Vec3) -> bool,
) -> Option<Blocked> {
    let eye = me.eye();
    let mut best: Option<(f32, Option<Place>, f32)> = None;
    for other in spared_bodies(me, view) {
        for near in assess(me, other, shot, t) {
            if near.blocks() && best.is_none_or(|(d, _, _)| near.s < d) {
                if !sees(eye, near.point) {
                    log::trace!(
                        "friends: ignoring wall-occluded teammate {} at s={:.1} m",
                        other.place,
                        near.s
                    );
                    continue;
                }
                best = Some((near.s, Some(other.place), side(me, other.feet)));
            }
        }
    }
    for thing in view.things_spared_by(me.side) {
        for (s, point) in shot.dirs.iter().filter_map(|&dir| thing_on_line(eye, dir, shot, thing, t)) {
            if best.is_none_or(|(d, _, _)| s < d) && sees(eye, point) {
                best = Some((s, None, side(me, thing.foot)));
            }
        }
    }
    best.map(|(_, who, right)| Blocked {
        who,
        away: if right >= 0.0 { key::LEFT } else { key::RIGHT },
    })
}

/// The teammate nearest to blocking `me`'s shot as [`blocking`] weighs
/// him (the least [`Near::room`]), for the trace: where the bot had him
/// and how near the line he was. `None` with friends off, or with no
/// teammate short of the target or touching.
pub(super) fn closest(me: &PlaceView, view: &MatchView, shot: &Shot<'_>, t: &FriendlyFireTuning) -> Option<Near> {
    spared_bodies(me, view)
        .flat_map(|other| assess(me, other, shot, t))
        .min_by(|a, b| a.room().total_cmp(&b.room()))
}

/// A teammate weighed against one line of fire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Near {
    pub(super) who: Place,
    /// Where the bot had his feet (led, [`FriendlyFireTuning::lead`]).
    pub(super) feet: Vec3,
    /// How far along the line his nearest approach is, metres; for one
    /// touching, at most his feet's distance.
    pub(super) s: f32,
    /// His body's nearest approach to the line, metres (none: behind the
    /// eye).
    pub(super) gap: Option<f32>,
    /// The margin the line keeps from him there, metres.
    pub(super) margin: f32,
    /// Within [`FriendlyFireTuning::touch_m`], overlapping or in the forward cone.
    pub(super) touch: bool,
    /// Point on the teammate's body closest to the fire line (used for wall-occlusion checks).
    point: Vec3,
}

impl Near {
    fn blocks(&self) -> bool {
        self.touch || self.gap.is_some_and(|gap| gap <= self.margin)
    }

    /// How much more than the margin the line keeps from him, metres
    /// (negative: he blocks; touching: -1).
    pub(super) fn room(&self) -> f32 {
        if self.touch {
            -1.0
        } else {
            self.gap.map_or(f32::INFINITY, |gap| gap - self.margin)
        }
    }
}

/// Distance within which two bodies truly overlap and may be out of order in
/// reckoning, metres.
const OVERLAP_M: f32 = 0.9;
/// Extra lateral margin past `width` for the close-range forward touch cone, metres.
const TOUCH_CONE_EXTRA_M: f32 = 0.35;

/// The eye must be within this of a touching teammate's body in height,
/// metres, for him to block: one a floor below or above is not in the way
/// of a level shot.
const TOUCH_HEIGHT_M: f32 = 1.0;

/// The living, present bodies that `me`'s shots must miss.
fn spared_bodies<'a>(me: &'a PlaceView, view: &'a MatchView) -> impl Iterator<Item = &'a PlaceView> {
    view.spared_by(me.side)
        .filter(move |other| other.place != me.place && other.alive && other.present)
}

/// Where the line along `dir` from `eye` comes within the margin of `thing`, short of the target or a little past it: how far along
/// it, and a point just before the thing, to be asked whether a wall hides it (a ray to the thing itself ends on its own body).
fn thing_on_line(eye: Vec3, dir: Vec3, shot: &Shot<'_>, thing: &SparedThing, t: &FriendlyFireTuning) -> Option<(f32, Vec3)> {
    let top = thing.foot + Vec3::new(0.0, thing.height_m, 0.0);
    let (s, gap, on_axis) = ray_to_segment(eye, dir, shot.distance + t.past_target_m, thing.foot, top)?;
    let margin = (thing.radius_m + shot.spread.tan() * s).max(t.near_m);
    let back = eye - on_axis;
    let before = on_axis + back * ((thing.radius_m + BEFORE_THING_M) / back.length().max(BEFORE_THING_M)).min(1.0);
    (gap <= margin).then_some((s, before))
}

/// So far before a thing's body is the point that is asked whether it can be seen, metres.
const BEFORE_THING_M: f32 = 0.1;

/// Which side of `me` the point stands on, seen from above: its offset across
/// `me`'s view, to the right.
fn side(me: &PlaceView, point: Vec3) -> f32 {
    let [rx, rz] = forward(me.yaw - std::f32::consts::FRAC_PI_2);
    let to = point - me.feet;
    to.x * rx + to.z * rz
}

/// `other` against each line of the shot, where the view has him and where
/// his velocity takes him in `ahead_s` (half way and all the way): one
/// [`Near`] for each line and place where his nearest approach is ahead of
/// the eye, or where he touches.
fn assess(me: &PlaceView, other: &PlaceView, shot: &Shot<'_>, t: &FriendlyFireTuning) -> Vec<Near> {
    let Shot { dirs, distance, spread, ahead_s } = *shot;
    let eye = me.eye();
    let reach = distance + t.past_target_m;
    let grow = spread.tan();
    let (low, high) = if other.crouched() {
        BODY_CROUCHED
    } else {
        BODY_STANDING
    };
    let width = t.body_m + if other.bot { 0.0 } else { t.human_m };
    let [vx, vz] = other.velocity;
    let lead = Vec3::new(vx, 0.0, vz) * ahead_s.max(0.0);
    let leads: &[f32] = if lead.length() > 0.05 {
        &[0.0, 0.5, 1.0]
    } else {
        &[0.0]
    };
    let mut out = Vec::new();
    for &dir in dirs {
        for &share in leads {
            let feet = other.feet + lead * share;
            let foot = feet + Vec3::new(0.0, low, 0.0);
            let head = feet + Vec3::new(0.0, high, 0.0);
            let along = ray_to_segment(eye, dir, reach, foot, head);
            let touch = touching(me, eye, dir, feet, (foot.y, head.y), width, t.touch_m);
            if along.is_none() && !touch {
                continue;
            }
            let apart = feet.distance_xz(me.feet);
            let (s, gap, point) = match along {
                Some((s, gap, pt)) if touch => (s.min(apart), Some(gap), pt),
                Some((s, gap, pt)) => (s, Some(gap), pt),
                None => (apart, None, Vec3::new(feet.x, eye.y.clamp(foot.y, head.y), feet.z)),
            };
            out.push(Near {
                who: other.place,
                feet,
                s,
                gap,
                margin: (width + grow * s).max(t.near_m),
                touch,
                point,
            });
        }
    }
    out
}

/// A teammate's body (`feet`, its height `span` and half `width`) within
/// `touch_m` of `me`'s feet, level with the eye ([`TOUCH_HEIGHT_M`]), and
/// either truly overlapping (`dist <= OVERLAP_M` and not clearly behind) or
/// inside the close forward cone (`ahead >= 0.0 && |lateral| <= width + 0.35 m`).
/// Teammates standing abreast beyond body overlap do not mutually disarm each other.
fn touching(
    me: &PlaceView,
    eye: Vec3,
    dir: Vec3,
    feet: Vec3,
    span: (f32, f32),
    width: f32,
    touch_m: f32,
) -> bool {
    let dist = feet.distance_xz(me.feet);
    if touch_m <= 0.0 || dist > touch_m {
        return false;
    }
    if eye.y < span.0 - TOUCH_HEIGHT_M || eye.y > span.1 + TOUCH_HEIGHT_M {
        return false;
    }
    // The line's way over the ground; a line near straight up or down
    // goes the view's way.
    let flat = dir.x.hypot(dir.z);
    let [hx, hz] = if flat > 0.1 {
        [dir.x / flat, dir.z / flat]
    } else {
        forward(me.yaw)
    };
    let to = feet - me.feet;
    let ahead = to.x * hx + to.z * hz;
    let lateral = to.x * (-hz) + to.z * hx;
    (dist <= OVERLAP_M && ahead >= -width)
        || (ahead >= 0.0 && lateral.abs() <= width + TOUCH_CONE_EXTRA_M)
}

/// The nearest approach of the ray `from + dir * s` (`dir` of unit length,
/// `0 <= s <= reach`) to the segment `a..b`: `(s, gap, point_on_segment)`.
/// `None` when the nearest approach is behind the eye.
fn ray_to_segment(from: Vec3, dir: Vec3, reach: f32, a: Vec3, b: Vec3) -> Option<(f32, f32, Vec3)> {
    let u = b - a;
    let w = from - a;
    let (uu, ud) = (u.dot(u), u.dot(dir));
    let (uw, dw) = (u.dot(w), dir.dot(w));
    // Minimise |from + dir s - (a + u v)| over s in [0, reach], v in [0, 1].
    let denom = uu - ud * ud;
    let mut s = if denom > 1e-9 {
        (ud * uw - uu * dw) / denom
    } else {
        -dw
    }
    .clamp(0.0, reach);
    let v = ((uw + ud * s) / uu).clamp(0.0, 1.0);
    // The segment's point fixed, the ray's nearest to it.
    let pt = a + u * v;
    s = (dir.dot(pt - from)).clamp(0.0, reach);
    if s <= 0.0 {
        return None;
    }
    let gap = (from + dir * s - pt).length();
    Some((s, gap, pt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::side::{Relations, Side};

    /// The spread from the data is half the game's cone (`player_bots_weapons.md` §9): the base alone with the sights
    /// in; from the hip the stance's part times the weapon's hip multiplier too; a shotgun's pellets turn again by
    /// half the ammunition's cone.
    #[test]
    fn the_spread_is_read_from_the_weapons_data() {
        use survarium::v026g::weapons::weapon_named;
        let gun = |name: &str| Gun::of(weapon_named(name).unwrap());
        let t = FriendlyFireTuning::default();
        let deg = |g: &Gun, s: Sights| t.spread(g, s).to_degrees();
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let (uzi, mosin, toz) = (gun("uzi"), gun("mosin_nagant"), gun("toz_34"));
        // Sights in: the base alone (0.3, 0.1 degrees of the full cone).
        assert!(close(deg(&uzi, Sights::AimedIn), 0.15));
        assert!(close(deg(&mosin, Sights::AimedIn), 0.05));
        // From the hip, standing: the idle 5 degrees times the hip multiplier (1, and 2 for the Mosin), and the base.
        let idle = Sights::of(false, 0, false);
        assert!(close(deg(&uzi, idle), (0.3 + 5.0) / 2.0));
        assert!(close(deg(&mosin, idle), (0.1 + 10.0) / 2.0));
        // Walking (a move key held) or side-stepping to fire: 10 degrees.
        assert!(close(deg(&uzi, Sights::of(false, key::FORWARD, false)), (0.3 + 10.0) / 2.0));
        assert!(close(deg(&uzi, Sights::of(false, 0, true)), (0.3 + 10.0) / 2.0));
        // Forward and back together is not moving, as the game reads the keys.
        assert!(close(deg(&uzi, Sights::of(false, key::FORWARD | key::BACK, false)), (0.3 + 5.0) / 2.0));
        // A shotgun adds its pellets' cone (the buckshot's 4 degrees).
        assert!(close(deg(&toz, Sights::AimedIn), (1.0 + 4.0) / 2.0));
    }

    fn body(place: Place, team: u8, feet: Vec3, bot: bool) -> PlaceView {
        PlaceView {
            place,
            side: Side::of_byte(team),
            part: crate::v026g::bots::side::Part::Whole,
            bot,
            present: true,
            alive: true,
            feet,
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 1.0,
            spawned: 0,
            kills: 0,
            deaths: 0,
            streak: 0,
            carried: Carried::Nothing,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            seat_height_m: None,
            fix_feet: None,
            colliding_with_player: false,
            by_night: Default::default(),
        },
        by_night: Default::default(),
    }

    fn view(places: Vec<PlaceView>) -> MatchView {
        MatchView::for_test(0, places)
    }

    /// The line from `me`'s eye to `at`.
    fn line_to(me: &PlaceView, at: Vec3) -> Vec3 {
        let to = at - me.eye();
        to * (1.0 / to.length())
    }

    #[test]
    fn a_teammate_on_the_line_blocks_and_one_beside_it_does_not() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 30.0), true);
        let dir = line_to(&me, enemy.chest());
        let spread = t.spread_deg.auto.to_radians();
        for (x, z, blocks) in [
            // Right on the line, halfway.
            (0.0, 15.0, true),
            // Just off it, near: within the body and the bloom.
            (0.5, 10.0, true),
            // A step to the side, near: clear.
            (1.2, 5.0, false),
            // 1.5 m to the side 25 m on: inside the bloom's 1.3 m and the body.
            (1.5, 25.0, true),
            // Behind the shooter.
            (0.0, -3.0, false),
            // Far past the enemy.
            (0.0, 50.0, false),
        ] {
            let mate = body(2, 0, Vec3::new(x, 0.0, z), true);
            let v = view(vec![me.clone(), enemy.clone(), mate]);
            let got = blocking(&me, &v, &Shot { dirs: &[dir], distance: 30.0, spread, ahead_s: 0.0 }, &t);
            assert_eq!(got.is_some(), blocks, "a teammate at ({x}, {z})");
        }
    }

    #[test]
    fn an_enemy_in_the_way_is_no_teammate_and_a_dead_one_is_not_in_the_way() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 30.0), true);
        let other_enemy = body(2, 1, Vec3::new(0.0, 0.0, 15.0), true);
        let mut dead = body(3, 0, Vec3::new(0.0, 0.0, 10.0), true);
        dead.alive = false;
        let dir = line_to(&me, enemy.chest());
        let v = view(vec![me.clone(), enemy, other_enemy, dead]);
        assert_eq!(blocking(&me, &v, &Shot { dirs: &[dir], distance: 30.0, spread: 0.05, ahead_s: 0.0 }, &t), None);
    }

    /// Whoever is no foe is spared: a man of a party that this one leaves alone holds its fire as a mate does.
    #[test]
    fn a_man_of_a_side_at_peace_blocks_the_line_and_a_foe_does_not() {
        let t = FriendlyFireTuning::default();
        let of = |place, number, z: f32| PlaceView { side: Side::party(number), ..body(place, 0, Vec3::new(0.0, 0.0, z), true) };
        let (me, foe, between) = (of(0, 1, 0.0), of(1, 0, 30.0), of(2, 5, 15.0));
        let dir = line_to(&me, foe.chest());
        let blocks = |relations: Relations| {
            let view = MatchView { relations, ..view(vec![me.clone(), foe.clone(), between.clone()]) };
            blocking(&me, &view, &Shot { dirs: &[dir], distance: 30.0, spread: 0.05, ahead_s: 0.0 }, &t).is_some()
        };
        assert!(blocks(Relations::at_peace_for_test(&[[1, 5]])));
        assert!(!blocks(Relations::default()));
    }

    #[test]
    fn a_human_teammate_gets_a_wider_berth() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 30.0), true);
        let dir = line_to(&me, enemy.chest());
        // 0.7 m off the line 15 m on, a bolt action's thin spread.
        let spread = t.spread_deg.bolt.to_radians();
        let near = Vec3::new(0.7, 0.0, 15.0);
        let bot = view(vec![me.clone(), enemy.clone(), body(2, 0, near, true)]);
        let human = view(vec![me.clone(), enemy, body(2, 0, near, false)]);
        assert_eq!(blocking(&me, &bot, &Shot { dirs: &[dir], distance: 30.0, spread, ahead_s: 0.0 }, &t), None);
        assert!(blocking(&me, &human, &Shot { dirs: &[dir], distance: 30.0, spread, ahead_s: 0.0 }, &t).is_some());
    }

    #[test]
    fn it_steps_away_from_the_side_he_stands_on() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 30.0), true);
        let dir = line_to(&me, enemy.chest());
        // Yaw 0 faces +z; the right is +x (`forward(yaw - π/2)`).
        let right = view(vec![
            me.clone(),
            enemy.clone(),
            body(2, 0, Vec3::new(0.2, 0.0, 10.0), true),
        ]);
        let left = view(vec![
            me.clone(),
            enemy,
            body(2, 0, Vec3::new(-0.2, 0.0, 10.0), true),
        ]);
        let away = |v: &MatchView| blocking(&me, v, &Shot { dirs: &[dir], distance: 30.0, spread: 0.05, ahead_s: 0.0 }, &t).map(|b| b.away);
        assert_eq!(away(&right), Some(key::LEFT));
        assert_eq!(away(&left), Some(key::RIGHT));
    }

    #[test]
    fn a_crouched_teammate_under_a_level_line_does_not_block_a_standing_shot_far_over_him() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        // The line climbs to an enemy on a roof 10 m up.
        let enemy = body(1, 1, Vec3::new(0.0, 10.0, 20.0), true);
        let dir = line_to(&me, enemy.chest());
        let mut mate = body(2, 0, Vec3::new(0.0, 0.0, 12.0), true);
        mate.keys = key::CROUCH;
        let v = view(vec![me.clone(), enemy, mate]);
        assert_eq!(blocking(&me, &v, &Shot { dirs: &[dir], distance: 23.0, spread: 0.03, ahead_s: 0.0 }, &t), None);
    }

    #[test]
    fn near_the_shooter_the_margin_is_at_least_near_m() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 30.0), true);
        let dir = line_to(&me, enemy.chest());
        let spread = t.spread_deg.bolt.to_radians();
        // 0.5 m off the line 3 m on: the body and the bolt's spread alone
        // (0.39 m) let it pass; the floor does not.
        let mate = view(vec![
            me.clone(),
            enemy,
            body(2, 0, Vec3::new(0.5, 0.0, 3.0), true),
        ]);
        assert!(blocking(&me, &mate, &Shot { dirs: &[dir], distance: 30.0, spread, ahead_s: 0.0 }, &t).is_some());
        let off = FriendlyFireTuning { near_m: 0.0, ..t };
        assert_eq!(blocking(&me, &mate, &Shot { dirs: &[dir], distance: 30.0, spread, ahead_s: 0.0 }, &off), None);
    }

    /// 6da44bbb at 437.95 s: the owner 0.86 m off a bot's line 2 m on,
    /// walking toward it. Where the view has him he is clear; a tenth of a
    /// second on, at the tick decided, he is in it.
    #[test]
    fn a_teammate_walking_into_the_line_is_taken_where_he_will_be() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 14.0), true);
        let dir = line_to(&me, enemy.chest());
        let mut mate = body(2, 0, Vec3::new(0.9, 0.0, 2.0), false);
        mate.velocity = [-4.0, 0.0];
        let v = view(vec![me.clone(), enemy.clone(), mate.clone()]);
        assert_eq!(blocking(&me, &v, &Shot { dirs: &[dir], distance: 14.0, spread: 0.05, ahead_s: 0.0 }, &t), None);
        assert_eq!(
            blocking(&me, &v, &Shot { dirs: &[dir], distance: 14.0, spread: 0.05, ahead_s: 0.1 }, &t).and_then(|b| b.who),
            Some(2)
        );
        // Walking away from the line: clear either way.
        mate.velocity = [4.0, 0.0];
        let v = view(vec![me.clone(), enemy, mate]);
        assert_eq!(blocking(&me, &v, &Shot { dirs: &[dir], distance: 14.0, spread: 0.05, ahead_s: 0.1 }, &t), None);
    }

    /// The touch rule off: the gate as it was before it.
    fn untouched(t: FriendlyFireTuning) -> FriendlyFireTuning {
        FriendlyFireTuning { touch_m: 0.0, ..t }
    }

    /// Match 0x31632b5a ("match 7") at 481.1 s: bot 15, crouched and
    /// backing off, fired at an enemy 9.7 m beyond the owner, who stood
    /// 0.54 m from it, 35 degrees off its view and 0.35 m higher; the bot
    /// reckoned itself 0.45 m off (its trace against the per-tick
    /// positions). Seen right the line passes 0.31 m from him and both
    /// gates hold; where the bot had itself, a little past him along its
    /// view, he stands beside its eye, the line's nearest approach is
    /// behind it and only the touch rule holds.
    #[test]
    fn the_owner_beside_a_bot_that_reckons_itself_past_him_holds_its_fire() {
        let t = FriendlyFireTuning::default();
        let mut me = body(0, 0, Vec3::ZERO, true);
        me.keys = key::CROUCH;
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 9.7), true);
        let dir = line_to(&me, enemy.chest());
        let spread = t.spread_deg.auto.to_radians();
        // Yaw 0 faces +z: 0.44 m on, 0.31 m to the side, 0.35 m up.
        let truly = body(2, 0, Vec3::new(-0.31, 0.35, 0.44), false);
        let v = view(vec![me.clone(), enemy.clone(), truly]);
        assert!(blocking(&me, &v, &Shot { dirs: &[dir], distance: 9.7, spread, ahead_s: 0.0 }, &t).is_some());
        assert!(blocking(&me, &v, &Shot { dirs: &[dir], distance: 9.7, spread, ahead_s: 0.0 }, &untouched(t)).is_some());
        // The bot 0.45 m further along its view than it is: he is 0.01 m
        // behind its eye.
        let seen = body(2, 0, Vec3::new(-0.31, 0.35, -0.01), false);
        let v = view(vec![me.clone(), enemy, seen]);
        assert_eq!(
            blocking(&me, &v, &Shot { dirs: &[dir], distance: 9.7, spread, ahead_s: 0.0 }, &untouched(t)),
            None
        );
        assert_eq!(
            blocking(&me, &v, &Shot { dirs: &[dir], distance: 9.7, spread, ahead_s: 0.0 }, &t).and_then(|b| b.who),
            Some(2)
        );
    }

    /// Match 0x31632b5a at 643.3 s: bot 6 killed bot 8 1.2-1.5 m away,
    /// 20-24 degrees off its view (0.42-0.59 m off the line, inside the
    /// 0.63 m floor). Within the forward touch cone (`width + 0.35 m`), a
    /// teammate at arm's length holds fire even just outside the line margin.
    #[test]
    fn a_teammate_a_step_off_the_line_at_arms_length_holds_the_fire() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 26.3), true);
        let dir = line_to(&me, enemy.chest());
        let spread = t.spread_deg.auto.to_radians();
        for (x, z, old) in [(0.42, 1.16, true), (0.59, 1.35, true), (0.68, 1.2, false)] {
            let v = view(vec![
                me.clone(),
                enemy.clone(),
                body(2, 0, Vec3::new(x, 0.0, z), true),
            ]);
            assert_eq!(
                blocking(&me, &v, &Shot { dirs: &[dir], distance: 26.3, spread, ahead_s: 0.0 }, &untouched(t)).is_some(),
                old,
                "the gate before, a teammate at ({x}, {z})"
            );
            assert!(
                blocking(&me, &v, &Shot { dirs: &[dir], distance: 26.3, spread, ahead_s: 0.0 }, &t).is_some(),
                "at ({x}, {z})"
            );
        }
    }

    /// Match 0x5e7d0fc0 ("match 6") at 207.6 s: bots 8 and 4 stood in one
    /// another (0.02 m apart, five worlds running) and 8 fired up at the
    /// owner 20 m off, killing 4. A teammate in the shooter's own body
    /// blocks.
    #[test]
    fn a_teammate_standing_in_the_shooter_blocks_whatever_the_line() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 8.8, 20.5), true);
        let dir = line_to(&me, enemy.chest());
        let mate = body(2, 0, Vec3::new(0.02, 0.0, -0.1), true);
        let v = view(vec![me.clone(), enemy, mate]);
        assert_eq!(
            blocking(&me, &v, &Shot { dirs: &[dir], distance: 22.0, spread: 0.05, ahead_s: 0.0 }, &untouched(t)),
            None
        );
        assert!(blocking(&me, &v, &Shot { dirs: &[dir], distance: 22.0, spread: 0.05, ahead_s: 0.0 }, &t).is_some());
    }

    #[test]
    fn the_touch_rule_holds_for_the_front_half_level_with_the_eye_and_near() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 30.0), true);
        let dir = line_to(&me, enemy.chest());
        for (x, y, z, blocks, why) in [
            (1.9, 0.0, 0.3, false, "abreast, 81 degrees off, 1.9 m does not mutually disarm"),
            (1.2, 0.0, -0.3, false, "abreast behind at 1.2 m does not disarm"),
            (0.6, 0.0, 0.0, true, "overlapping at 0.6 m"),
            (0.65, 0.0, 1.2, true, "forward cone at arm's length"),
            (0.8, 0.0, -0.8, false, "behind"),
            (2.0, 0.0, 1.5, false, "2.5 m off"),
            (0.5, -3.0, 0.5, false, "a floor below"),
            (0.5, 2.6, 0.5, false, "a floor above"),
            (0.5, -0.8, 0.5, true, "a step down inside overlap"),
        ] {
            let v = view(vec![
                me.clone(),
                enemy.clone(),
                body(2, 0, Vec3::new(x, y, z), true),
            ]);
            assert_eq!(
                blocking(&me, &v, &Shot { dirs: &[dir], distance: 30.0, spread: 0.0, ahead_s: 0.0 }, &t).is_some(),
                blocks,
                "{why}"
            );
        }
    }

    #[test]
    fn abreast_teammates_do_not_mutually_block_while_overlapping_and_forward_cone_do() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 25.0), true);
        let dir = line_to(&me, enemy.chest());
        let spread = t.spread_deg.auto.to_radians();
        // Abreast 1.5 m to the right: neither bot disarms the other.
        let mate_abreast = body(2, 0, Vec3::new(1.5, 0.0, 0.0), true);
        let v_abreast = view(vec![me.clone(), enemy.clone(), mate_abreast.clone()]);
        assert_eq!(blocking(&me, &v_abreast, &Shot { dirs: &[dir], distance: 25.0, spread, ahead_s: 0.0 }, &t), None);
        let dir_from_mate = line_to(&mate_abreast, enemy.chest());
        assert_eq!(blocking(&mate_abreast, &v_abreast, &Shot { dirs: &[dir_from_mate], distance: 25.0, spread, ahead_s: 0.0 }, &t), None);
        // True body overlap (0.6 m beside): blocks.
        let v_overlap = view(vec![me.clone(), enemy.clone(), body(2, 0, Vec3::new(0.6, 0.0, 0.0), true)]);
        assert_eq!(blocking(&me, &v_overlap, &Shot { dirs: &[dir], distance: 25.0, spread, ahead_s: 0.0 }, &t).and_then(|b| b.who), Some(2));
        // Forward-line cone (0.5 m right, 1.3 m ahead): blocks.
        let v_forward = view(vec![me.clone(), enemy, body(2, 0, Vec3::new(0.5, 0.0, 1.3), true)]);
        assert_eq!(blocking(&me, &v_forward, &Shot { dirs: &[dir], distance: 25.0, spread, ahead_s: 0.0 }, &t).and_then(|b| b.who), Some(2));
    }

    #[test]
    fn wall_occluded_teammate_does_not_block_fire() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 25.0), true);
        let mate = body(2, 0, Vec3::new(0.0, 0.0, 10.0), true);
        let dir = line_to(&me, enemy.chest());
        let v = view(vec![me.clone(), enemy, mate]);
        // Open LOS: teammate blocks.
        assert_eq!(
            blocking_with(&me, &v, &Shot { dirs: &[dir], distance: 25.0, spread: 0.05, ahead_s: 0.0 }, &t, |_, _| true).and_then(|b| b.who),
            Some(2)
        );
        // Wall between shooter and teammate: ignored.
        assert_eq!(
            blocking_with(&me, &v, &Shot { dirs: &[dir], distance: 25.0, spread: 0.05, ahead_s: 0.0 }, &t, |_, _| false),
            None
        );
    }

    #[test]
    fn the_nearest_to_blocking_is_named_for_the_trace() {
        let t = FriendlyFireTuning::default();
        let me = body(0, 0, Vec3::ZERO, true);
        let enemy = body(1, 1, Vec3::new(0.0, 0.0, 30.0), true);
        let dir = line_to(&me, enemy.chest());
        let spread = t.spread_deg.bolt.to_radians();
        // 1.5 m off the line 10 m on, and 3 m off it 20 m on: clear, the
        // first the nearer to blocking.
        let v = view(vec![
            me.clone(),
            enemy,
            body(2, 0, Vec3::new(3.0, 0.0, 20.0), true),
            body(3, 0, Vec3::new(1.5, 0.0, 10.0), true),
        ]);
        assert_eq!(blocking(&me, &v, &Shot { dirs: &[dir], distance: 30.0, spread, ahead_s: 0.0 }, &t), None);
        let near = closest(&me, &v, &Shot { dirs: &[dir], distance: 30.0, spread, ahead_s: 0.0 }, &t).unwrap();
        assert_eq!(near.who, 3);
        assert!(!near.blocks() && !near.touch);
        assert!((near.gap.unwrap() - 1.5).abs() < 0.05, "{near:?}");
        assert!(near.room() > 0.5 && near.room() < 1.0, "{near:?}");
    }

    /// Match 0x60aeff4f at 556 s: bot 1 fired at enemy 15 11 m off and
    /// killed him and bot 2, who stood on the line 3.5 m behind him; at
    /// 239 s bot 14 fired at enemy 13 5.8 m off and killed bot 18 on the
    /// line 11.5 m behind him. The misses go on, and the rounds after a
    /// kill.
    #[test]
    fn a_teammate_on_the_line_behind_the_target_blocks() {
        let t = FriendlyFireTuning::default();
        let short = FriendlyFireTuning {
            past_target_m: 2.0,
            ..t
        };
        let me = body(0, 0, Vec3::ZERO, true);
        let spread = t.spread_deg.auto.to_radians();
        for (target, x, z) in [(11.0, 0.3, 14.5), (5.8, -0.22, 17.3)] {
            let enemy = body(1, 1, Vec3::new(0.0, 0.0, target), true);
            let dir = line_to(&me, enemy.chest());
            let v = view(vec![
                me.clone(),
                enemy,
                body(2, 0, Vec3::new(x, 0.0, z), true),
            ]);
            assert_eq!(blocking(&me, &v, &Shot { dirs: &[dir], distance: target, spread, ahead_s: 0.0 }, &short), None);
            assert!(
                blocking(&me, &v, &Shot { dirs: &[dir], distance: target, spread, ahead_s: 0.0 }, &t).is_some(),
                "a teammate {:.1} m past the target",
                z - target
            );
        }
    }

    /// A thing of side 0 that stands ten metres ahead of `me` at (0, 0, 0).
    fn relay_ahead(of: u8) -> SparedThing {
        SparedThing { of: Side::of_byte(of), foot: Vec3::new(10.0, 0.0, 0.0), radius_m: 0.4, height_m: 1.15 }
    }

    /// Whether the shot from `me` at chest height, 20 m ahead, is held for something that `thing` puts in the view.
    fn holds_for(me: &PlaceView, thing: SparedThing) -> Option<Blocked> {
        let view = MatchView { spared_things: vec![thing], ..view(vec![me.clone()]) };
        let dir = line_to(me, Vec3::new(20.0, 1.0, 0.0));
        blocking(me, &view, &Shot { dirs: &[dir], distance: 20.0, spread: 0.01, ahead_s: 0.0 }, &FriendlyFireTuning::default())
    }

    #[test]
    fn a_thing_of_ones_own_side_on_the_line_holds_the_fire_and_an_enemys_does_not() {
        let me = body(0, 0, Vec3::new(0.0, 0.0, 0.0), true);
        assert_eq!(holds_for(&me, relay_ahead(0)).map(|blocked| blocked.who), Some(None));
        assert_eq!(holds_for(&me, relay_ahead(1)), None);
        let aside = SparedThing { foot: Vec3::new(10.0, 0.0, 4.0), ..relay_ahead(0) };
        assert_eq!(holds_for(&me, aside), None);
    }
}
