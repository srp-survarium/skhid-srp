//! Where a bot stands to take a battery and how it looks at it: the stands round one (on its floor, beside a shelf, over a
//! sunk one), the walk to a stand, and the client's use ray from the eye against the battery's box. What the take does at
//! its stands, and when it gives one up, is `take.rs`.

use super::super::{Ctx, Intent, Look, Pace, Vec3};
use super::crossing::traps;
use crate::v026g::bots::view;

/// How far over a lying battery's position a bot aims to take it: inside
/// its box whether the position is the box's foot or its middle (the box
/// is about 0.25 m high).
pub(crate) const BATTERY_AIM_M: f32 = 0.1;
/// How near the eye comes to what it uses: the client's use is a ray of
/// 2 m from the eye (`base_player::detect_usable_object`, PROVEN), so a
/// bot that stopped farther (the walk's arrival is loose, the spot to stand
/// can be off the battery) steps in closer while it presses.
pub(super) const USE_NEAR_M: f32 = 1.6;
/// The steepest look down a take is tried at, radians: the view's pitch
/// stops at 1 rad (`kin`, PROVEN), so from a crouch (the eye 1.04 m up)
/// over a battery on the floor no ray passes within the use's 0.2 m of
/// its middle closer than about 0.3 m on the ground (`bots::tests`): that
/// is a look down of about 1.2 rad. Past this the bot steps off first.
pub(crate) const TAKE_PITCH_MAX_RAD: f32 = 1.15;
/// [take.on_the_move] The ball inside a lying battery's box, metres: the box's smallest half size. The battery's shape is
/// a box of half sizes 0.30 x 0.12 x 0.16 m and its saved position is the box's centre (`using_the_world.md`, PROVEN), so
/// a ray passing within this of the position meets the box however the box lies.
const BATTERY_INNER_M: f32 = 0.12;
/// The look down a take stands for, radians: the eye about 1.2 m from a
/// battery on the floor, the use's ray 1.5 m long. A take walks in to
/// there, and of the stands round the battery prefers one near it.
pub(crate) const TAKE_PITCH_RAD: f32 = 0.6;

/// How far off a battery `below` metres under the eye the look down at
/// it is `pitch`, on the ground.
pub(super) fn take_flat_m(below: f32, pitch: f32) -> f32 {
    below.max(0.0) / pitch.tan()
}

/// A stand round a battery is this near another to be the same, metres.
const SAME_STAND_M: f32 = 0.35;
/// The ring of stands round a battery tried after a stand failed: eight
/// ways at these distances off it, metres.
const RING_M: [f32; 4] = [0.45, 0.6, 0.9, 1.2];
/// A battery whose origin is at least this far under the feet is one the
/// patched client takes through the floor (its use ray passes floors and
/// accepts a battery whose origin is below the feet, within 1 m across,
/// `client_patch.md` patch 11), metres: the margin over the position error.
pub(super) const SUNK_MIN_M: f32 = 0.2;
/// ... from at most this far across (the client's 1 m less 0.1), metres.
pub(super) const SUNK_ACROSS_M: f32 = 0.9;
/// The aim of such a take: just under the top of the battery's box, over its position, metres: the position is the box's
/// centre and the box is 0.24 m high, 0.12 m each way (`docs/notes/using_the_world.md`; the 0.22 before took the position
/// for the box's foot, so the ray passed 0.10 m over the box)...
const SUNK_AIM_M: f32 = 0.10;
/// ... on its far side from the stand, this far across (the box's
/// narrowest half, 0.16 m: inside it whatever way the battery lies), where
/// the look down is the shallowest the box gives.
const SUNK_FAR_M: f32 = 0.16;
/// From a ring's stand the look down at the battery is at most this,
/// radians (the view's pitch stops at 1 rad, `kin`)...
const RING_PITCH_MAX_RAD: f32 = 0.95;
/// ... and the eye at most this far from it (the use's ray is 2 m; the
/// body stops up to [`AT_STAND_M`] off the stand).
pub(super) const RING_USE_M: f32 = 1.7;
/// Where it stopped, a use is pressed if the look down is at most this,
/// radians: the view stops at 1 rad, and in the soaks uses at the stop
/// over a steeper look passed 0.33-0.36 m from the battery's middle.
pub(super) const FIRST_PITCH_MAX_RAD: f32 = 0.98;
/// A stand is reached within this up or down, metres (one on a crate is
/// not reached from the floor beside it).
pub(super) const AT_STAND_UP_M: f32 = 0.4;
/// A stand is reached within this, metres.
pub(super) const AT_STAND_M: f32 = 0.25;
/// A bot this far below the floor it would stand on for a take is on
/// another floor (it fell off the ledge the battery lies by, or stands
/// under an overhang), metres. Once a stand there failed, the take goes up
/// by the route, not round the battery by straight steps: in 0x1b8ee975
/// battery 4 lay 236 s on a walk 2.8 m over a floor that runs under it, and
/// bots tried their stands under it (one for 36 s). A take from below that
/// works is left alone (on the bench, gating every take from 1.2 m below
/// cost 3.5 pickups a seed of 66).
pub(crate) const BELOW_STAND_M: f32 = 1.2;
/// A stand this near in a clear line is walked to straight, by keys
/// (`Intent::straight`); the route's arrival (the motor's `arrive_m`,
/// 0.6 m) is too loose for a stand.
pub(super) const STRAIGHT_M: f32 = 2.5;
/// The line from the eye to the battery is clear if nothing is hit short
/// of it by more than this, metres (what it lies on or against).
pub(super) const USE_LINE_SLACK_M: f32 = 0.15;

/// At a stand over a sunk battery, a use is pressed once the view is on the battery within this, radians, or after this
/// long there anyway, ms; [take.press_on_meet] at any other stand the drive presses whenever the view ray meets the box,
/// and a stand with no such press in this long is given up (no timed press).
const SETTLED_RAD: f32 = 0.06;
pub(super) const SETTLE_MS: u32 = 1_500;

/// How far the bot's use ray, from its eye along its view, passes `point`.
pub(super) fn use_ray_miss(cx: &Ctx, point: Vec3) -> f32 {
    let eye = cx.me.eye();
    let [fx, fz] = crate::v026g::bots::kin::forward(cx.me.yaw);
    let (sin, cos) = cx.me.pitch.sin_cos();
    let dir = Vec3::new(fx * cos, sin, fz * cos);
    let along = (point - eye).dot(dir).clamp(0.0, cx.tactics.use_ray_m);
    (eye + dir * along - point).length()
}

/// Where and how a body stands to take a battery.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TakeStand {
    pub(super) feet: Vec3,
    pub(super) crouch: bool,
}

impl TakeStand {
    pub(super) fn same(&self, feet: Vec3, crouch: bool) -> bool {
        self.crouch == crouch && self.feet.distance_xz(feet) < SAME_STAND_M
    }

    pub(super) fn eye(&self) -> Vec3 {
        view::still_eye(self.feet, self.crouch)
    }
}

/// How a use of a battery (its point `aim`) goes from a stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum UseFrom {
    /// The ray reaches it in a clear line; the look down, radians.
    Clear(f32),
    /// Right over it: the view does not look down that far.
    Steep,
    /// Farther than `max_m` from the eye.
    Far,
    /// Something lies between the eye and it (on the bullet mesh).
    Blocked,
}

/// Whether a take from `stand` of the battery whose origin is `at` is the
/// patched client's: from a crouch (a standing eye that close looks down
/// past the view's clamp), the feet over the origin and not far across. The
/// game passes the floor for it, so no line is asked of the bullet mesh.
pub(super) fn sunk_take(stand: TakeStand, at: Vec3) -> bool {
    stand.crouch
        && stand.feet.y >= at.y + SUNK_MIN_M
        && stand.feet.distance_xz(at) <= SUNK_ACROSS_M
}

/// Where a take from `stand` aims at a sunk battery: the far top of its
/// box ([`SUNK_FAR_M`], [`SUNK_AIM_M`]).
pub(super) fn sunk_aim(stand: TakeStand, at: Vec3) -> Vec3 {
    let (dx, dz) = (at.x - stand.feet.x, at.z - stand.feet.z);
    let len = dx.hypot(dz);
    let away = if len > 1e-3 {
        Vec3::new(dx / len, 0.0, dz / len) * SUNK_FAR_M
    } else {
        Vec3::ZERO
    };
    at + away + Vec3::new(0.0, SUNK_AIM_M, 0.0)
}

pub(super) fn use_from(
    cx: &Ctx,
    stand: TakeStand,
    at: Vec3,
    aim: Vec3,
    max_m: f32,
    max_pitch: f32,
) -> UseFrom {
    let eye = stand.eye();
    // A sunk battery is taken through the floor: the box's far top, no line.
    let aim = if sunk_take(stand, at) {
        sunk_aim(stand, at)
    } else {
        aim
    };
    let d = aim - eye;
    let length = d.length();
    let pitch = (-d.y).atan2(d.x.hypot(d.z));
    if pitch > max_pitch {
        return UseFrom::Steep;
    }
    if length > max_m {
        return UseFrom::Far;
    }
    if sunk_take(stand, at) {
        return UseFrom::Clear(pitch);
    }
    if length > USE_LINE_SLACK_M
        && crate::v026g::bots::rays::ray_hits(&cx.tactics.world.sight, eye, d * (1.0 / length), length - USE_LINE_SLACK_M)
    {
        return UseFrom::Blocked;
    }
    UseFrom::Clear(pitch)
}

/// The stands round a battery lying at `at` (its point to use `aim`): a
/// ring of eight ways at [`RING_M`], on floors a walk may get to, crouched
/// and standing, from which the eye is within the use's reach in a clear
/// line, with their look down. On a crossing (`crossing`), a zone's
/// floors are stands too, and no way need lead to them: they are walked to
/// in a line.
pub(super) fn ring_stands(cx: &Ctx, at: Vec3, aim: Vec3, crossing: bool) -> Vec<(TakeStand, f32)> {
    let grid = &cx.tactics.world.grid;
    let mut out: Vec<(TakeStand, f32)> = Vec::new();
    let (ring_pitch, first_pitch) = take_pitch_limits(cx);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        for r in RING_M {
            let use_m = RING_USE_M;
            let p = Vec3::new(at.x + r * a.cos(), at.y, at.z + r * a.sin());
            let Some(node) = grid.locate(p, 0.5) else {
                continue;
            };
            let feet = grid.position(node);
            if feet.distance_xz(p) > 0.3
                || (feet.y - at.y).abs() > 2.5
                || !cx.tactics.walkable(node)
                || !if crossing {
                    cx.tactics.spawn_ok(node, cx.bot.map_side, false)
                        && grid
                            .locate(at, 1.5)
                            .is_none_or(|home| !traps(cx.tactics, home, node))
                } else {
                    // [A395a] A stand where the client hurts no body: on the margin's band too, reached by its shortest
                    // walk in (`Tactics::band_way`).
                    let allowed = cx.tactics.stand_allowed(node, cx.now, cx.bot.map_side, false);
                    // The log's line where the client's capsule decides a stand the margin alone would refuse.
                    if cx.tactics.hazards.in_band(node) {
                        let line = crate::v026g::bots::nav_log::band_stand_line(feet, allowed);
                        cx.lines.push(crate::v026g::bots::nav_log::Kind::Zone, Some(u64::from(node)), line);
                    }
                    allowed
                }
            {
                continue;
            }
            for crouch in [true, false] {
                if out.iter().any(|(s, _)| s.same(feet, crouch)) {
                    continue;
                }
                let stand = TakeStand { feet, crouch };
                // Keep non-sunk stands outside the client's downward pitch clamp (`Pitch(-1.0)`)
                // with a small horizontal margin so snapped cells never force a clamped look-down.
                if !sunk_take(stand, at) {
                    let dy = (stand.eye().y - aim.y).max(0.0);
                    let min_flat = take_flat_m(dy, first_pitch) + 0.02;
                    if feet.distance_xz(at) < min_flat {
                        continue;
                    }
                }
                if let UseFrom::Clear(pitch) =
                    use_from(cx, stand, at, aim, use_m, ring_pitch)
                    && (crossing || cx.reachable(feet, false))
                {
                    out.push((stand, pitch));
                }
            }
        }
    }
    out
}

/// The view's stop the fixed limits ([`RING_PITCH_MAX_RAD`], [`FIRST_PITCH_MAX_RAD`]) were set under, radians: 1 rad, the
/// old reading of the view's pitch unit (`bots/pitch.rs`, `PitchScale::Radian`).
pub(super) const OLD_VIEW_STOP_RAD: f32 = 1.0;

/// The steepest looks down a take's stands are judged by: a ring's stand, and where the bot stopped (`take.pitch`). Fixed:
/// the constants; by the view's scale: the same margins under the view's real stop (`kin.pitch_scale`: 67.48 degrees down
/// for the client's), A281 (d).
pub(super) fn take_pitch_limits(_cx: &Ctx) -> (f32, f32) {
    let stop = -crate::v026g::bots::pitch::Pitch::new(-1.0).elevation();
    (
        stop - (OLD_VIEW_STOP_RAD - RING_PITCH_MAX_RAD),
        stop - (OLD_VIEW_STOP_RAD - FIRST_PITCH_MAX_RAD),
    )
}

/// Horizontal arrival radius for a `FirstPress::Stands` walk-in to `to` (for a battery at `at`,
/// aimed at `aim`), bounded so a crouched eye is guaranteed within `USE_NEAR_M - 0.1` in 3D
/// (preventing `0.00 m/s` stalls on slopes/ramps/steps) while staying outside the downward pitch
/// clamp when not sunk.
pub(super) fn take_approach_within(me: Vec3, to: Vec3, at: Vec3, aim: Vec3, first_pitch_max: f32) -> f32 {
    let below = view::still_eye(me, true).y - aim.y;
    let reach = USE_NEAR_M - 0.1;
    let within = if (to - at).length() < 0.01 {
        if below >= reach {
            0.0
        } else {
            let max_flat = (reach * reach - below.max(0.0).powi(2)).max(0.0).sqrt();
            let dy = (view::still_eye(me, true).y - at.y).max(0.0);
            let min_flat = if to.y >= at.y + SUNK_MIN_M {
                0.25
            } else {
                (take_flat_m(dy, first_pitch_max) + 0.05).min(max_flat).max(0.25)
            };
            take_flat_m(below, TAKE_PITCH_RAD).min(max_flat).max(min_flat)
        }
    } else if (at - view::still_eye(to, true)).length() > USE_NEAR_M {
        // Tight off-battery stand (e.g. elevated prop ground stand at 1.86 m): step squarely onto `to`.
        0.05
    } else {
        0.25
    };
    // Over a sunk battery the patched client takes it from
    // close: stopped short, the 0.9 m across is lost.
    if to.y >= at.y + SUNK_MIN_M {
        within.min(0.6)
    } else {
        within
    }
}

/// The next stand round a battery lying at `at`: of the ring's
/// ([`ring_stands`]) not tried this play nor given up lately, the nearest
/// in the stance not tried last, with an easy look down, on a side not
/// tried; right over the battery (`steep`), only one it walks off to in a
/// line.
pub(super) fn next_stand(
    cx: &Ctx,
    at: Vec3,
    aim: Vec3,
    tried: &[TakeStand],
    steep: bool,
    gave_up: &dyn Fn(TakeStand) -> bool,
    crossing: bool,
) -> Option<TakeStand> {
    let me = cx.me.feet;
    let prefer_crouch = tried.last().is_none_or(|t| !t.crouch);
    let away = |feet: Vec3| (feet.z - at.z).atan2(feet.x - at.x);
    ring_stands(cx, at, aim, crossing)
        .into_iter()
        .filter(|(s, _)| !gave_up(*s) && !tried.iter().any(|t| t.same(s.feet, s.crouch)))
        .filter(|(s, _)| {
            !steep || (me.distance_xz(s.feet) <= STRAIGHT_M && clear_line(cx, me, s.feet, crossing))
        })
        .map(|(s, pitch)| {
            let side_tried = tried.iter().any(|t| {
                t.feet.distance_xz(at) > 0.3
                    && crate::v026g::bots::kin::wrap(away(t.feet) - away(s.feet)).abs() < 0.9
            });
            let cost = me.distance_xz(s.feet)
                + if s.crouch == prefer_crouch { 0.0 } else { 0.6 }
                + (pitch - TAKE_PITCH_RAD).abs() * 0.5
                + if side_tried { 1.0 } else { 0.0 };
            (s, cost)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(s, _)| s)
}

/// To a stand, looking at the battery: straight if near in a clear line.
pub(super) fn to_stand(cx: &Ctx, s: TakeStand, aim: Vec3, crossing: bool) -> Intent {
    let mut intent = Intent::to(s.feet, Pace::Walk).within(AT_STAND_M * 0.5);
    if s.crouch {
        intent = intent.crouched();
    }
    straight_if_clear(cx, intent, s.feet, crossing).looking(Look::Use(aim))
}

/// The intent walked straight ([`Intent::straight`]) if `to` is within
/// [`STRAIGHT_M`] in a line the walk grid clears; on a crossing, however
/// far, in a line over the zones' floors too.
pub(super) fn straight_if_clear(cx: &Ctx, intent: Intent, to: Vec3, crossing: bool) -> Intent {
    let me = cx.me.feet;
    if (crossing || me.distance_xz(to) <= STRAIGHT_M) && clear_line(cx, me, to, crossing) {
        intent.straight()
    } else {
        intent
    }
}

/// Whether a body walks from `a` to `b` in a line on allowed floors; on a
/// crossing, over the zones' floors too.
pub(super) fn clear_line(cx: &Ctx, a: Vec3, b: Vec3, crossing: bool) -> bool {
    if crossing {
        cx.tactics
            .clear_line_through_zones(a, b, cx.bot.map_side, false)
    } else {
        cx.tactics.clear_line_for(a, b, cx.now, cx.bot.map_side, false)
    }
}

/// [take.on_the_move] Whether the ray of the bot's view (from its eye along its yaw and pitch, the view it sent) meets the
/// box of the battery whose position is `at` within the client's use ray ([`Tactics::use_ray_m`], 1.80 m): it passes within
/// [`BATTERY_INNER_M`] of the position, enters that ball within the ray's length, and the bullet mesh has nothing in the
/// way short of it (as [`use_from`]). A battery whose centre is under the feet is the patched client's take through the
/// floor (patch 23, [`sunk_take`]): not this test.
pub(super) fn view_ray_meets(cx: &Ctx, at: Vec3) -> bool {
    view_ray_meets_at(&cx.tactics.world.sight, cx.me.feet, cx.me.eye(), cx.me.yaw, cx.me.pitch, at, cx.tactics.use_ray_m)
        == RayMeets::Meets
}

/// [take.on_the_move] What a view ray did at a battery's inner ball ([`view_ray_meets_at`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RayMeets {
    /// It enters the ball within the use ray, nothing in the way.
    Meets,
    /// The ball is within the use ray of the eye, and the view passes it by (a miss while it could have met).
    Missed,
    /// Out of the use ray's reach, under the feet, or behind the mesh.
    Out,
}

/// [take.on_the_move] [`view_ray_meets`] for a view given as the eye, the yaw and the pitch (an elevation, radians), with
/// the use ray `ray_m` long ([`Tactics::use_ray_m`]): the play step's test and the drive's on each tick
/// (`drive::press_on_meet`).
pub(crate) fn view_ray_meets_at(
    sight: &mapdata::RayTree,
    feet: Vec3,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    at: Vec3,
    ray_m: f32,
) -> RayMeets {
    if at.y < feet.y {
        return RayMeets::Out;
    }
    let to = at - eye;
    let r2 = BATTERY_INNER_M * BATTERY_INNER_M;
    if to.length() - BATTERY_INNER_M > ray_m {
        return RayMeets::Out;
    }
    let [fx, fz] = crate::v026g::bots::kin::forward(yaw);
    let (sin, cos) = pitch.sin_cos();
    let dir = Vec3::new(fx * cos, sin, fz * cos);
    let along = to.dot(dir);
    let off2 = (to.dot(to) - along * along).max(0.0);
    if along <= 0.0 || off2 > r2 {
        return RayMeets::Missed;
    }
    let enter = along - (r2 - off2).sqrt();
    if enter <= ray_m
        && (enter <= USE_LINE_SLACK_M
            || crate::v026g::bots::rays::ray_cast(sight, eye, dir, enter - USE_LINE_SLACK_M).is_none())
    {
        RayMeets::Meets
    } else {
        RayMeets::Out
    }
}

/// [take.on_the_move, phase 2 #11] How far the body goes on once its walk keys are let go at its present ground speed: the
/// client's blend to standing ([`Kinematics::blend_ticks`] ticks of [`kin::TICK_S`], its mixer, [`kin::Blend`]) and the tick
/// on which the drive finds the stop.
///
/// [`Kinematics::blend_ticks`]: crate::v026g::bots::kin::Kinematics::blend_ticks
pub(super) fn coast_m(cx: &Ctx) -> f32 {
    use crate::v026g::bots::kin;
    let speed = cx.me.velocity[0].hypot(cx.me.velocity[1]);
    let k = &cx.tuning.kin;
    let mut blend = kin::Blend::at([speed, 0.0]);
    (0..=k.blend_ticks).map(|_| blend.tick([0.0, 0.0], k.blend_ticks)[0] * kin::TICK_S).sum::<f32>() + speed * kin::TICK_S
}

/// [take.on_the_move, F7] The nearest across from a battery on the floor at `at` a body standing at `feet` still has its
/// standing eye's look down at the battery within the first press's pitch limit ([`take_pitch_limits`]); at least 0.25 m.
pub(super) fn upright_nearest_m(cx: &Ctx, feet: Vec3, at: Vec3) -> f32 {
    let dy = view::still_eye(feet, false).y - at.y;
    take_flat_m(dy, take_pitch_limits(cx).1).max(0.25)
}

/// [take.on_the_move, F7] Where the view looks, on this tick, for a take's press on the move at a battery whose position
/// is `at`, from `eye`: along the bearing to it, down at the elevation from which the ray from the eye passes through the
/// position just as the eye comes within the use's reach of the box (the use ray, `ray_m` long, [`Tactics::use_ray_m`],
/// less [`BATTERY_INNER_M`]); within
/// that, the position itself. The point lies at the battery's height on that bearing. Why not the battery itself all the
/// way: walking in at `v` across, the look down at it steepens at `dy v / (x² + dy²)` rad/s (about 1.5 rad/s at the reach's
/// edge, 1.14 m across, at the walk's 3.5 m/s, `Kinematics::walk`, the standing eye 1.23 m over the box's centre), and the
/// motor's turn follows a moving aim a turn's time constant behind (`motor::Feel::turn_time_s`, 0.15 s: the ease asks
/// `left / turn_time`, `Motor::turn_fed`), about 0.23 rad, while the box's inner ball is 0.07 rad either side of its
/// centre from 1.68 m: the ray passed over the box until the body stopped. A fixed look
/// down, computed again on each tick from the eye (the drive's aim for [`Intent::use_on_meet`]), asks the view no turn
/// while the body walks straight in.
pub(crate) fn meet_aim(eye: Vec3, at: Vec3, ray_m: f32) -> Vec3 {
    let reach = ray_m - BATTERY_INNER_M;
    let dy = eye.y - at.y;
    let across = eye.distance_xz(at);
    if dy <= 0.0 || dy >= reach || across < 1e-3 {
        return at;
    }
    let meet = (reach * reach - dy * dy).sqrt();
    if across <= meet {
        return at;
    }
    let k = meet / across;
    Vec3::new(eye.x + (at.x - eye.x) * k, at.y, eye.z + (at.z - eye.z) * k)
}

/// [take.on_the_move, F7] How long the motor's view takes from a level view along the bearing (the walk's own look, along its
/// way) onto the look at `p` from `eye`, to within the battery's inner ball seen from the reach's edge ([`BATTERY_INNER_M`]
/// over the use ray less it), s: the motor eases the remaining angle at `left / turn_time_s` (`motor::Motor::turn_fed`,
/// `Feel::turn_time_s`), an exponential with that time constant, so `turn_time_s ln(angle / tolerance)`. From the level view,
/// not the view now: read from the view now, the time fell to nothing once the view was on the lead, the window shut, the
/// fetch let the look go for a think and took it up again too late (the full-loop test at a sprint's 5 m/s, 2026-11-19).
pub(super) fn look_turn_s(cx: &Ctx, eye: Vec3, p: Vec3) -> f32 {
    let to = p - eye;
    let angle = to.y.atan2(to.x.hypot(to.z)).abs();
    let tolerance = BATTERY_INNER_M / (cx.tactics.use_ray_m - BATTERY_INNER_M);
    cx.tuning.feel.turn_time_s * (angle.max(tolerance) / tolerance).ln()
}

/// [take.on_the_move] The walk in of a take's first press: to the battery's stand ([`Tactics::stand_to_take`]) upright at
/// a walk, looking at the battery ([`meet_aim`]), through the use's reach: for a battery on the floor the keys are let go
/// the body's coast short of [`upright_nearest_m`], so the body coasts through the reach's edge, where the view ray meets
/// the box, and comes to rest still within a look down the view allows (0.25 m of a stand beside it); there, standing,
/// turning onto it while a use reaches from the standing eye ([`use_from`]). None: no such walk (a crossing's line, a
/// battery under the feet, no stand), or there with the view on it and no use from there: the take's stands.
pub(super) fn approach(cx: &Ctx, at: Vec3, crossing: bool) -> Option<Intent> {
    if crossing {
        return None;
    }
    let to = cx.stand_to_take(at)?;
    if to.y >= at.y + SUNK_MIN_M {
        return None;
    }
    let me = cx.me.feet;
    // [F7] Before: the keys were let go the coast short of the reach's edge (1.14 m across), 1.6-1.8 m across, while
    // the fetch hands over at `reach_m` (1.5 m across): every take began stopping, then turned down onto the box standing
    // (the owner's 16 matches: 0.85 s median turning, 3 of 152 taking presses moving). A walk is no sprint: the client
    // refuses a use while sprinting (`can_use` 0x300710).
    let within = if (to - at).length() < 0.01 { upright_nearest_m(cx, to, at) + coast_m(cx) } else { 0.25 };
    if me.distance_xz(to) > within {
        let intent = Intent::to(to, Pace::Walk).within(within);
        return Some(straight_if_clear(cx, intent, to, false).looking(Look::Use(at)));
    }
    let here = TakeStand { feet: me, crouch: false };
    match use_from(cx, here, at, at, cx.tactics.use_ray_m, take_pitch_limits(cx).1) {
        UseFrom::Clear(_) if !aimed_at(cx, at) => Some(Intent::stay().looking(Look::Use(at))),
        _ => None,
    }
}

/// Whether the view looks at `aim` from the stand's eye (its own estimate
/// of its view, `PlaceView`), within [`SETTLED_RAD`].
pub(super) fn settled(cx: &Ctx, stand: TakeStand, aim: Vec3) -> bool {
    cx.me.crouched() == stand.crouch && aimed_at(cx, aim)
}

/// Whether the bot's view is on `aim` within [`SETTLED_RAD`]. The look the view can have ends at its stops: 1 rad either
/// way with `take.pitch` fixed (the old reading); by the view's scale, the scale's stops (the client's: 67.48 degrees down,
/// 60 up). Without it a stand the view-scale limits allow, needing a look down past 1 rad, was never called aimed (the view
/// turns there, `drive/look.rs` aims unclamped), so its use waited out `SETTLE_MS` each time (A281).
pub(crate) fn aimed_at(cx: &Ctx, aim: Vec3) -> bool {
    use crate::v026g::bots::kin::{wrap, yaw_of};
    use crate::v026g::bots::pitch::Pitch;
    let eye = cx.me.eye();
    let (dx, dz) = (aim.x - eye.x, aim.z - eye.z);
    let yaw = yaw_of([dx, dz]);
    let (down, up) = (Pitch::new(-1.0).elevation(), Pitch::new(1.0).elevation());
    let pitch = (aim.y - eye.y).atan2(dx.hypot(dz)).clamp(down, up);
    wrap(cx.me.yaw - yaw).abs() < SETTLED_RAD && (cx.me.pitch - pitch).abs() < SETTLED_RAD
}
