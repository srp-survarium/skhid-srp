//! Pick up a battery lying about and bring it home: the battery modes'
//! point, and §4's "our carrier killed: the nearest bot goes for the
//! dropped battery" (a dropped battery lies about like any).
//!
//! One bot per battery (its slot). Taking it is a use on the key going
//! down (bit 21, PROVEN instant with a ~0.6 s animation); carrying, the
//! bot cannot shoot (`Intent::hold_fire`) and is slower; at its own
//! container, another use puts it in. The worlds say whether it carries
//! (`PlaceView::carrying`, up to two seconds late), so each use is tried a
//! few times at most: twice where it stopped, then at other stands round
//! the battery (`take`), as a player steps round a battery he cannot get.
//!
//! With the battery cheat off (`CheatTuning::batteries`) a bot goes only
//! for batteries its team knows of (`Ctx::battery_lying`), and while some
//! batteries are not accounted for it looks for them at the spawners' spots
//! as a human does (`TargetRef::Spawner`): a spot is checked once a bot of
//! the team sees it (`sense::sense_batteries`), and no more bots look than
//! batteries are missing. A spot weighs the chance a look there finds a
//! battery it can take (spots no way leads to all match count as where the
//! missing ones may lie; the enemy clears his side as the match runs),
//! less where the team keeps dying and deep in the enemy's third. Where an
//! enemy carrier the team knew of died, the team looks first
//! (`LookSpot`, `TargetRef::Point`).

use super::{
    Candidate, Ctx, ENEMIES_NEAR_M, Explain, Intent, Look, Pace, Place, PlayKind, PlayTuning, Rank, Rng, SEEN_NOW_MS,
    Score, SlotKey, Step, Tactics, TakeThreat, TargetRef, TeamKnowledge, ThreatBy, Vec3, considerations, memo,
};
use crate::v026g::bots::hazards::HurtTest;
use crate::v026g::bots::tuning::{Spend, ZoneErrand, ZoneSpend, ZoneTake};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::crossing::{CROSS_STEP_M, START_HEALTH};
use crate::v026g::bots::tactics::{CROSS_MAX_M, CROSS_MPS};
use crate::v026g::bots::view;
use crate::v026g::bots::zone_cost::{Budget, Cost, ZoneArmour};
use mapdata::{UsePose, UseStand};
use crate::v026g::drive::key;

/// How far over a lying battery's position a bot aims to take it: inside
/// its box whether the position is the box's foot or its middle (the box
/// is about 0.25 m high).
pub const BATTERY_AIM_M: f32 = 0.1;
/// How near the eye comes to what it uses: the client's use is a ray of
/// 2 m from the eye (`base_player::detect_usable_object`, PROVEN), so a
/// bot that stopped farther (the walk's arrival is loose, the spot to stand
/// can be off the battery) steps in closer while it presses.
pub const USE_NEAR_M: f32 = 1.6;
/// The steepest look down a take is tried at, radians: the view's pitch
/// stops at 1 rad (`kin`, PROVEN), so from a crouch (the eye 1.04 m up)
/// over a battery on the floor no ray passes within the use's 0.2 m of
/// its middle closer than about 0.3 m on the ground (`bots::tests`): that
/// is a look down of about 1.2 rad. Past this the bot steps off first.
pub const TAKE_PITCH_MAX_RAD: f32 = 1.15;
/// [take.on_the_move] The ball inside a lying battery's box, metres: the box's smallest half size. The battery's shape is
/// a box of half sizes 0.30 x 0.12 x 0.16 m and its saved position is the box's centre (`using_the_world.md`, PROVEN), so
/// a ray passing within this of the position meets the box however the box lies.
pub const BATTERY_INNER_M: f32 = 0.12;
/// The look down a take stands for, radians: the eye about 1.2 m from a
/// battery on the floor, the use's ray 1.5 m long. A take walks in to
/// there, and of the stands round the battery prefers one near it.
pub const TAKE_PITCH_RAD: f32 = 0.6;

/// How far off a battery `below` metres under the eye the look down at
/// it is `pitch`, on the ground.
fn take_flat_m(below: f32, pitch: f32) -> f32 {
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
const SUNK_MIN_M: f32 = 0.2;
/// ... from at most this far across (the client's 1 m less 0.1), metres.
const SUNK_ACROSS_M: f32 = 0.9;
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
const RING_USE_M: f32 = 1.7;
/// Where it stopped, a use is pressed if the look down is at most this,
/// radians: the view stops at 1 rad, and in the soaks uses at the stop
/// over a steeper look passed 0.33-0.36 m from the battery's middle.
const FIRST_PITCH_MAX_RAD: f32 = 0.98;
/// A stand is reached within this up or down, metres (one on a crate is
/// not reached from the floor beside it).
const AT_STAND_UP_M: f32 = 0.4;
/// A stand is reached within this, metres.
const AT_STAND_M: f32 = 0.25;
/// A bot this far below the floor it would stand on for a take is on
/// another floor (it fell off the ledge the battery lies by, or stands
/// under an overhang), metres. Once a stand there failed, the take goes up
/// by the route, not round the battery by straight steps: in 0x1b8ee975
/// battery 4 lay 236 s on a walk 2.8 m over a floor that runs under it, and
/// bots tried their stands under it (one for 36 s). A take from below that
/// works is left alone (on the bench, gating every take from 1.2 m below
/// cost 3.5 pickups a seed of 66).
pub const BELOW_STAND_M: f32 = 1.2;
/// A stand this near in a clear line is walked to straight, by keys
/// (`Intent::straight`); the route's arrival (the motor's `arrive_m`,
/// 0.6 m) is too loose for a stand.
const STRAIGHT_M: f32 = 2.5;
/// The line from the eye to the battery is clear if nothing is hit short
/// of it by more than this, metres (what it lies on or against).
const USE_LINE_SLACK_M: f32 = 0.15;
/// The way it came: where it last stood at least this far off the
/// battery, metres; a step back out of a nook goes that way...
const FROM_M: f32 = 0.8;
/// ... until this far off the battery, metres, or for at most this, ms.
const BACKED_M: f32 = 0.6;
const BACKING_MS: u32 = 2_000;
/// A stand failed is kept this long, ms.
const FAILED_KEEP_MS: u32 = 90_000;
/// At a stand over a sunk battery, a use is pressed once the view is on the battery within this, radians, or after this
/// long there anyway, ms; [take.press_on_meet] at any other stand the drive presses whenever the view ray meets the box,
/// and a stand with no such press in this long is given up (no timed press).
const SETTLED_RAD: f32 = 0.06;
const SETTLE_MS: u32 = 1_500;
/// A use (a take, a put-in) is judged by a world of this long after it, ms,
/// before it counts as failed or the next is pressed: the world showing
/// it comes a second or two after the press (a world a second, behind the
/// clock), and the bench's put-ins "failed" at the second press while the
/// first had put the battery in, to be taken again and end "put it in" a
/// second later (291 of 442 put-in plays, 8 seeds; GUESS: a press is in
/// the next server frame).
const USE_SEEN_MS: u32 = 300;
/// ... unless no such world came for this long (the worlds stopped), ms.
const USE_SEEN_WAIT_MS: u32 = 3_000;

/// No fire this long after a use pressed at a battery: the take may have
/// worked, and `PlaceView::carrying` comes with the worlds, up to 2 s
/// after it; a fire press while carrying drops the battery in the game
/// (0x2D8E73..0x2D8EC8, PROVEN). In the bench's traces every fire drop
/// left was 0.45-0.85 s after a take. GUESS: the worlds' 2 s.
const TAKE_HOLD_FIRE_MS: u32 = 2_000;
/// A carrier letting go of its battery presses again (fire, which drops it
/// as the drop key does: 0x2D8E73..0x2D8EC8, PROVEN) if the view still
/// shows it carried this long after: past the worlds' lag. GUESS.
const LET_GO_AGAIN_MS: u32 = 2_500;
/// A put-in takes this long before the battery is in, ms: the battery's put
/// state lasts `states[2].put_time`, 0.6 s (`docs/notes/battery_pickup.md`;
/// a take's battery is in hand at once). PROVEN that the state lasts it;
/// LIKELY that the battery goes in at its end: in the owner's Cologne match
/// of 2026-10-24 all 6 put-ins judged failed after [`USE_SEEN_MS`] went in
/// 0.3-3.3 s later, by the same carrier.
const PUT_TIME_MS: u32 = 600;
/// A put-in's use whose ray (the client's, 2 m from the eye) passes the
/// use box's middle farther than this, metres, missed it: no put began, and
/// the next use need not wait for one. GUESS: the box's size is not known
/// (the bench's stand-in takes 0.6 m); 1 m is well outside it.
const PUT_MISS_M: f32 = 1.0;
/// The bot is at a stand within this of its floor, metres.
const STAND_AT_M: f32 = 0.6;
/// At a stand this long with no press possible, it tries the next stand.
const STAND_STILL_MS: u32 = 3_000;

/// How far the bot's use ray, from its eye along its view, passes `point`.
fn use_ray_miss(cx: &Ctx, point: Vec3) -> f32 {
    let eye = cx.me.eye();
    let [fx, fz] = crate::v026g::bots::kin::forward(cx.me.yaw);
    let (sin, cos) = cx.me.pitch.sin_cos();
    let dir = Vec3::new(fx * cos, sin, fz * cos);
    let along = (point - eye).dot(dir).clamp(0.0, cx.tactics.use_ray_m);
    (eye + dir * along - point).length()
}

/// Whether a use pressed at `pressed` (0: none yet), whose effect shows
/// `lasts` ms after the press, has been judged by a world
/// ([`USE_SEEN_MS`] after that).
fn use_seen(cx: &Ctx, pressed: u32, lasts: u32) -> bool {
    pressed == 0
        || cx.view.world_time >= pressed + lasts + USE_SEEN_MS
        || cx.now >= pressed + lasts + USE_SEEN_WAIT_MS
}
/// Each use at a stand aims at the next of these heights over the
/// battery's position (as the eye's height is a GUESS, `view`).
const AIM_LIFTS_M: [f32; 2] = [BATTERY_AIM_M, 0.0];

/// A stand a take of a battery gave up at (its uses spent, the battery
/// still lying there): the bot keeps it for a while, so its next take of
/// that battery stands elsewhere (in the owner's match of 2026-10-16 a
/// bot took the same play and stand 9 times).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FailedStand {
    pub battery: usize,
    /// Where the battery lay.
    pub at: Vec3,
    pub feet: Vec3,
    pub crouch: bool,
    pub until: u32,
    /// Why it was given up, for the log.
    pub why: StandFail,
}

/// Why a take gave a stand up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StandFail {
    /// Its uses were spent and the battery lies there still. The last use's ray, for the log: from the eye to the battery's
    /// point aimed at (metres; the client's ray is 1.80 m), how far down (radians), and how far the view was off it (radians).
    NoTake { ray_m: f32, down: f32, off: f32 },
    /// [take.world_stand] The latest world put the body this far off the stand across and up (+) or down (-), metres: the
    /// body cannot hold the stand (A281: lifted onto a root beside a one-cell slot).
    WorldOff { across_m: f32, up_m: f32 },
    /// [take.press_on_meet] No press there in `SETTLE_MS`: its view ray never met the box and its view never settled on it (as
    /// [`Self::NoTake`], the view at the end). This bot's own view (a body forced to crouch by broken legs never settles): kept
    /// for it alone, never the team's ([`Self::shared`]).
    NoPress { ray_m: f32, down: f32, off: f32 },
}

impl StandFail {
    /// Whether the team keeps the stand too (`TeamTakes::stand_failed`): not for a stand left only for this bot's own view.
    pub fn shared(&self) -> bool {
        !matches!(self, Self::NoPress { .. })
    }
}

/// How a take of a battery failed, for the team's memory ([`TeamTakes`]): each is one failed play (A394).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeEnd {
    /// "could not take it" with an untried stand still round the battery (the play's stands were spent).
    StandsLeft,
    /// "could not take it" with no stand left ([`NO_STAND_LEFT`]).
    NoStandLeft,
    /// "no way to its goal": the bot's search found no way to the take's goal.
    NoWay,
    /// [A394] Any other failure of the play (its `Step::Failed` reason).
    Failed,
}

/// The failure a take ends with when no stand round the battery is left untried, team memory on ([`TeamTakes`]):
/// "could not take it" for every reader that matches its start.
pub const NO_STAND_LEFT: &str = "could not take it: no stand left";

/// The failure when this bot's own health/pools cannot bear a battery's zone crossing.
pub const ZONE_HURTS_TOO_MUCH: &str = "its zone hurts too much";

/// Whether a `Collect` failure reason is specific to this bot's current health/pools
/// rather than a geometric or stand failure, so it must not poison [`TeamTakes`] for healthy teammates.
pub fn personal_failure(why: &str) -> bool {
    why == ZONE_HURTS_TOO_MUCH
}

/// A battery's failed takes the team remembers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TakeFails {
    battery: usize,
    /// Where it lay: a battery found elsewhere is a new take.
    at: Vec3,
    /// Plays that ended "could not take it" in a row.
    plays: u8,
    /// Set aside for the team until then.
    aside_until: Option<u32>,
}

/// [take.team_memory] What a team remembers of its takes (A281 (b), A282): the stands its bots gave up, and the batteries
/// whose takes failed. One per team (`TeamKnowledge::takes`), kept only with the switch on.
#[derive(Clone, Debug, Default)]
pub struct TeamTakes {
    stands: Vec<FailedStand>,
    batteries: Vec<TakeFails>,
}

impl TeamTakes {
    /// A stand a bot of the team gave up, kept `keep_ms` from `now`.
    pub fn stand_failed(&mut self, failed: FailedStand, now: u32, keep_ms: u32) {
        self.stands.retain(|f| f.until > now);
        self.stands.push(FailedStand {
            until: now + keep_ms,
            ..failed
        });
    }

    /// Whether a bot of the team gave up `stand` at battery `battery` lying at `at` lately.
    fn gave_up(&self, battery: usize, at: Vec3, stand: TakeStand, now: u32) -> bool {
        self.stands.iter().any(|f| {
            f.until > now
                && f.battery == battery
                && (f.at - at).length() < 0.5
                && TakeStand {
                    feet: f.feet,
                    crouch: f.crouch,
                }
                .same(stand.feet, stand.crouch)
        })
    }

    /// A take of `battery` lying at `at` failed (`end`): [A394] after `rule.aside_after` failed plays at that place, by any of the
    /// team's bots and whatever the failure, the battery is set aside for the team for `rule.aside_s`. Before, only plays that
    /// left no stand counted (one that found no way set it aside at once, and plays with stands left never did), so a battery
    /// no bot could reach by its stands was tried all match. Gives whether it was set aside now.
    pub fn play_ended(&mut self, battery: usize, at: Vec3, end: TakeEnd, now: u32, rule: &crate::v026g::bots::tuning::TeamMemory) -> bool {
        let aside_ms = (rule.aside_s.get() * 1000.0) as u32;
        let index = match self.batteries.iter().position(|b| b.battery == battery && (b.at - at).length() < 0.5) {
            Some(i) => i,
            None => {
                self.batteries.retain(|b| b.battery != battery);
                self.batteries.push(TakeFails {
                    battery,
                    at,
                    plays: 0,
                    aside_until: None,
                });
                self.batteries.len() - 1
            }
        };
        let fails = &mut self.batteries[index];
        fails.plays = fails.plays.saturating_add(1);
        let aside = fails.plays >= rule.aside_after;
        log::debug!(
            "team takes: battery {battery} at ({:.1}, {:.1}, {:.1}) failed play {} of {} ({end:?}) at {now} ms{}",
            at.x,
            at.y,
            at.z,
            fails.plays,
            rule.aside_after,
            if aside { ": set aside" } else { "" }
        );
        if aside {
            fails.aside_until = Some(now + aside_ms);
            fails.plays = 0;
        }
        aside
    }

    /// Whether battery `battery`, lying at `at`, is set aside for the team now.
    pub fn aside(&self, battery: usize, at: Vec3, now: u32) -> bool {
        self.batteries
            .iter()
            .any(|b| b.battery == battery && (b.at - at).length() < 0.5 && b.aside_until.is_some_and(|until| now < until))
    }
}

impl FailedStand {
    /// Its line in the log, with where the bot believed the battery lay
    /// (to hold against the worlds: a belief left behind by a battery
    /// that moved is aimed at and missed).
    pub fn note(&self) -> String {
        let stance = if self.crouch { "crouched" } else { "standing" };
        match self.why {
            StandFail::NoTake { ray_m, down, off } => format!(
                "took no battery {} from a stand {:.1} m off it ({}): its use's ray {:.2} m to it, {:.0} deg down, the view {:.1} deg off it; it was believed at ({:.2}, {:.2}, {:.2})",
                self.battery,
                self.feet.distance_xz(self.at),
                stance,
                ray_m,
                down.to_degrees(),
                off.to_degrees(),
                self.at.x,
                self.at.y,
                self.at.z,
            ),
            StandFail::WorldOff { across_m, up_m } => format!(
                "left a stand {:.1} m off battery {} ({}): the world had the body {:.2} m across and {:+.2} m up off it",
                self.feet.distance_xz(self.at),
                self.battery,
                stance,
                across_m,
                up_m,
            ),
            StandFail::NoPress { ray_m, down, off } => format!(
                "left a stand {:.1} m off battery {} ({}) with no press: its view ray met no box and its view did not settle in {} ms, the view {:.1} deg off it, its use's ray {:.2} m to it, {:.0} deg down (its own)",
                self.feet.distance_xz(self.at),
                self.battery,
                stance,
                SETTLE_MS,
                off.to_degrees(),
                ray_m,
                down.to_degrees(),
            ),
        }
    }
}

/// Where and how a body stands to take a battery.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TakeStand {
    pub feet: Vec3,
    pub crouch: bool,
}

impl TakeStand {
    fn same(&self, feet: Vec3, crouch: bool) -> bool {
        self.crouch == crouch && self.feet.distance_xz(feet) < SAME_STAND_M
    }

    fn eye(&self) -> Vec3 {
        view::still_eye(self.feet, self.crouch)
    }
}

/// How a use of a battery (its point `aim`) goes from a stand.
#[derive(Clone, Copy, Debug, PartialEq)]
enum UseFrom {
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
fn sunk_take(stand: TakeStand, at: Vec3) -> bool {
    stand.crouch
        && stand.feet.y >= at.y + SUNK_MIN_M
        && stand.feet.distance_xz(at) <= SUNK_ACROSS_M
}

/// Where a take from `stand` aims at a sunk battery: the far top of its
/// box ([`SUNK_FAR_M`], [`SUNK_AIM_M`]).
fn sunk_aim(stand: TakeStand, at: Vec3) -> Vec3 {
    let (dx, dz) = (at.x - stand.feet.x, at.z - stand.feet.z);
    let len = dx.hypot(dz);
    let away = if len > 1e-3 {
        Vec3::new(dx / len, 0.0, dz / len) * SUNK_FAR_M
    } else {
        Vec3::ZERO
    };
    at + away + Vec3::new(0.0, SUNK_AIM_M, 0.0)
}

fn use_from(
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
fn ring_stands(cx: &Ctx, at: Vec3, aim: Vec3, crossing: bool) -> Vec<(TakeStand, f32)> {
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
                    cx.tactics.spawn_ok(node, cx.bot.side, false)
                        && grid
                            .locate(at, 1.5)
                            .is_none_or(|home| !traps(cx.tactics, home, node))
                } else {
                    // [A395a] A stand where the client hurts no body: on the margin's band too, reached by its shortest
                    // walk in (`Tactics::band_way`).
                    let allowed = cx.tactics.stand_allowed(node, cx.now, cx.bot.side, false);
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
const OLD_VIEW_STOP_RAD: f32 = 1.0;

/// The steepest looks down a take's stands are judged by: a ring's stand, and where the bot stopped (`take.pitch`). Fixed:
/// the constants; by the view's scale: the same margins under the view's real stop (`kin.pitch_scale`: 67.48 degrees down
/// for the client's), A281 (d).
fn take_pitch_limits(_cx: &Ctx) -> (f32, f32) {
    let stop = -crate::v026g::bots::pitch::Pitch::new(-1.0).elevation();
    (
        stop - (OLD_VIEW_STOP_RAD - RING_PITCH_MAX_RAD),
        stop - (OLD_VIEW_STOP_RAD - FIRST_PITCH_MAX_RAD),
    )
}

/// [F4] What the map's objective contract takes from the take (`mapdata::objective::ContractInputs`): the still eye standing
/// and crouched (`view::eye_height`) and the first press's steepest look down at the client's pitch stop (`pitch.rs`, 67.48
/// degrees, less the margin [`take_pitch_limits`] keeps). The client's pitch unit, not the tuning's: the contract is the
/// client's rules, built once a map before any tuning is read.
pub(in crate::v026g::bots) fn contract_inputs() -> mapdata::objective::ContractInputs {
    use crate::v026g::bots::pitch::Pitch;
    let stop = -Pitch::new(-1.0).elevation();
    mapdata::objective::ContractInputs {
        eye_standing: view::eye_height(false, 0.0, 0.0),
        eye_crouched: view::eye_height(true, 0.0, 0.0),
        look_down_max_rad: stop - (OLD_VIEW_STOP_RAD - FIRST_PITCH_MAX_RAD),
    }
}

/// [F4] A lying battery is at a spawner of the map's contract when its position is this near the spawner's item, metres
/// across and up or down: the worlds' positions are the item's own while it lies there untouched.
const CONTRACT_SPAWNER_M: f32 = 0.5;

/// [F4] Why the map's objective contract refuses a battery lying at `at` to the bot's team (`Tactics::contract`): a battery
/// at a spawner whose row's verdict is not `Ok`. Its reason is that row's: no take stand, no proven way in, no put stand, or
/// no carrier's way home. A way failed only for a link with no flown share (`WayFail::Unflown`) is the grid builder's gap,
/// not a client fact: not refused. Every row is logged once as the map's contract is built (`tactics::objective_contract`),
/// and the refusal once by the bot ([`take_blocks`]' note). None: no row (a battery away from every spawner, a dropped one:
/// F4's `rows_for` at rest is not read yet) or the row is Ok.
fn contract_refusal(cx: &Ctx, at: Vec3) -> Option<&'static str> {
    use mapdata::objective::{Verdict, Way, WayFail};
    let spawners = &cx.tactics.world.map.battery_spawners;
    let spawner = spawners
        .iter()
        .position(|s| s.item.distance_xz(at) <= CONTRACT_SPAWNER_M && (s.item.y - at.y).abs() <= CONTRACT_SPAWNER_M)?;
    let row = cx.tactics.contract().rows.iter().find(|r| r.spawner == Some(spawner) && r.team == i32::from(cx.me.team))?;
    let unflown = |w: &Way| matches!(w, Way::Fails { why: WayFail::Unflown, .. });
    match row.verdict {
        Verdict::Ok => None,
        Verdict::NoWayIn if unflown(&row.way_in) => None,
        Verdict::NoWayHome if unflown(&row.way_home) => None,
        Verdict::NoTakeStand => Some(CONTRACT_NO_TAKE_STAND),
        Verdict::NoWayIn => Some(CONTRACT_NO_WAY_IN),
        Verdict::NoPutStand => Some(CONTRACT_NO_PUT_STAND),
        Verdict::NoWayHome => Some(CONTRACT_NO_WAY_HOME),
    }
}

/// [F4] The contract's reasons ([`contract_refusal`]).
pub const CONTRACT_NO_TAKE_STAND: &str = "the map's contract: no stand its use ray meets it from";
pub const CONTRACT_NO_WAY_IN: &str = "the map's contract: no proven way in";
pub const CONTRACT_NO_PUT_STAND: &str = "the map's contract: no put stand at our container";
pub const CONTRACT_NO_WAY_HOME: &str = "the map's contract: no carrier's way home";

/// The take's counters for the bench (`tests/tallies/take.rs`): presses checked against the world, stands the world put the
/// body off, and the team's memory at work. Nothing counts outside the tests.
pub mod take_counts {
    #[derive(Clone, Copy, Debug)]
    pub enum Count {
        /// [take.world_stand] A press where the world had the body at the stand.
        WorldThere,
        /// ... a press after waiting `wait_ms` with no world since the arrival.
        WorldNone,
        /// ... a stand given up: the world had the body off it.
        WorldOff,
        /// [take.team_memory] A battery set aside for the team after its failed plays (A394: any but "no way" last).
        TeamAsideNoStand,
        /// ... a battery set aside for the team after "no way to its goal".
        TeamAsideNoWay,
        /// ... a stand a teammate gave up, shared.
        TeamStandShared,
        /// [take.far_stands] A take went for a far stand (over 1.2 m).
        FarStandUsed,
        /// [take.cross_from_zone] A crossing's search asked from a zone floor after the plain search failed ...
        ZoneSearchAsked,
        /// ... and it found the way.
        ZoneSearchFound,
        /// [take.pitch] A use pressed at a stand looking down past 1 rad, the view on the battery ...
        SteepPressAimed,
        /// ... or there only after `SETTLE_MS` (not called aimed).
        SteepPressLate,
        /// [take.drop_impossible] A battery the HUD showed where no floor holds it, dropped from the team's belief ...
        ImpossibleDropped,
        /// ... and a look set where it last lay on a floor.
        ImpossibleLook,
        /// [take.zone_look] A zone spawner offered to the search from a dry look spot ...
        ZoneLookOffered,
        /// ... and a search step walking to it.
        ZoneLookWalk,
        /// [commit.finish_take] A commander pass that kept a take within reach, unseen, before its first press ...
        FinishKept,
        /// ... and one where a heal or a retreat, the bot's best, took it.
        FinishLeftToSurvive,
        /// [take.on_the_move] A take's first press, made on the move (the bot's view ray met the box) ...
        PressOnTheMove,
        /// ... one that started no use (the old take after it) ...
        OnTheMoveMissed,
        /// ... and a walk in that made no press (the old take after it).
        OnTheMoveNoPress,
        /// [phase 2 #11] A tick of a walk in whose eye had the box within the use ray and whose view passed it by.
        OnTheMoveRayMissed,
        /// [phase 2 #11] A tick the view ray met the box while the view was held for a throw: no press.
        OnTheMoveRefused,
        /// [take.known_threats] A take step within reach that waited for a man known by the battery, out of sight ...
        WaitKnown,
        /// ... a commander pass that did not hold a take to finish first for one ...
        FinishRefusedKnown,
        /// ... and a battery's candidate whose enemies weighed more by their distance than by their count.
        ScoreWeighed,
        /// [OB1] A Collect candidates' test that read a carrier's way home the map keeps (`Ctx::collect_block`) ...
        CarryWayRead,
        /// ... and found none: the battery is no candidate.
        NoWayHomeKept,
        /// [take.press_on_meet] A tick of a take whose view ray met the battery's box (`drive::press_on_meet`) ...
        MeetTick,
        /// ... one with the key down from the tick before: let go, so the next press is a down edge ...
        MeetLetGo,
        /// ... a take that ended carrying the battery, and the drive's presses it made (summed) ...
        Taken,
        TakenPresses,
        /// ... and its time from the play's start to the carry seen, ms (summed) ...
        TakenMs,
        /// ... and a stand given up with no press from it in `SETTLE_MS`: the view ray met no box there ...
        StandNoMeet,
        /// ... and a try at a stand begun by the drive's press on the view ray, or by the take's own press with the view settled.
        TryByRay,
        TryByAim,
    }

    pub const ALL: usize = 35;

    /// The names of the counts, in order, for the bench's line.
    pub const NAMES: [&str; ALL] = [
        "world_there",
        "world_none",
        "world_off",
        "team_aside_no_stand",
        "team_aside_no_way",
        "team_stand_shared",
        "far_stand_used",
        "zone_search_asked",
        "zone_search_found",
        "steep_press_aimed",
        "steep_press_late",
        "impossible_dropped",
        "impossible_look",
        "zone_look_offered",
        "zone_look_walk",
        "finish_kept",
        "finish_left_to_survive",
        "press_on_the_move",
        "on_the_move_missed",
        "on_the_move_no_press",
        "on_the_move_ray_missed",
        "on_the_move_refused",
        "wait_known",
        "finish_refused_known",
        "score_weighed",
        "carry_way_read",
        "no_way_home_kept",
        "meet_tick",
        "meet_let_go",
        "taken",
        "taken_presses",
        "taken_ms",
        "stand_no_meet",
        "try_by_ray",
        "try_by_aim",
    ];

    #[cfg(test)]
    static COUNTS: [std::sync::atomic::AtomicU64; ALL] = [const { std::sync::atomic::AtomicU64::new(0) }; ALL];

    #[cfg_attr(not(test), allow(unused_variables))]
    pub fn count(what: Count) {
        add(what, 1);
    }

    /// `n` more of `what` (a sum: presses, ms).
    #[cfg_attr(not(test), allow(unused_variables))]
    pub fn add(what: Count, n: u64) {
        #[cfg(test)]
        COUNTS[what as usize].fetch_add(n, std::sync::atomic::Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn counts() -> [u64; ALL] {
        std::array::from_fn(|k| COUNTS[k].load(std::sync::atomic::Ordering::Relaxed))
    }
}

/// [A394 (b), `commit.finish_take`] Whether a Collect play in `state` on `target` is a take to finish before another play
/// takes the bot (the commander's `team::Commit::Finish`; the batteries findings of 2026-11-14, C2: 21 plays replaced
/// within 3 m of their battery, 20 of those bots killed there): it goes for a battery lying within `hold_near_m` across
/// (Fetch or Take), has pressed no use this play (a press either starts a use, which the client carries on with no key or
/// look, or fails: the take's own stands and the commander decide again), does not carry, and no enemy within `exposed_m`
/// sees it ([`Ctx::exposed_to`], the take's own rule for fighting first). What it reads is the bot's own: its play, its
/// feet, the battery the team knows lying there, the enemies it sees.
pub fn finishing(state: &State, target: TargetRef, cx: &Ctx) -> bool {
    // [anomaly batteries] A take inside an energy core's zones is finished by its own walk out: no other play takes the bot
    // inside, where its way out is the take's.
    if matches!(state, State::ZoneTake(_)) {
        return true;
    }
    let num = |name| cx.num(PlayKind::Collect, name);
    let unpressed = match state {
        State::Fetch { .. } => true,
        State::Take { tries, tried, first, .. } => match first {
            FirstPress::OnTheMove => true,
            FirstPress::Pressed(_) | FirstPress::Stands { pressed: true } => false,
            FirstPress::Stands { pressed: false } => *tries == 0 && tried.is_empty(),
        },
        _ => false,
    };
    let TargetRef::Battery(battery) = target else {
        return false;
    };
    let Some(at) = cx.battery_lying(battery).filter(|&at| cx.me.feet.distance_xz(at) <= num("hold_near_m")) else {
        return false;
    };
    if !unpressed || cx.me.carrying.is_some() {
        return false;
    }
    match take_threat(cx, at) {
        None => true,
        Some(TakeThreat { by: ThreatBy::Sight, .. }) => false,
        // [take.known_threats] Not held against another play with a man known by the battery.
        Some(TakeThreat { by: ThreatBy::Spot { .. }, .. }) => {
            take_counts::count(take_counts::Count::FinishRefusedKnown);
            false
        }
    }
}

/// The take's threat ([`Ctx::take_threat`]) for a battery lying at `at`, with its own numbers: the enemies it knows of by
/// the battery only with `take.known_threats`.
fn take_threat(cx: &Ctx, at: Vec3) -> Option<TakeThreat> {
    let num = |name| cx.num(PlayKind::Collect, name);
    cx.take_threat(
        Some(at),
        num("exposed_m"),
        (num("reload_cover_s") * 1000.0) as u32,
        num("cover_m"),
    )
}

/// Whether the feet are over the floor a walk to `at` ends on
/// (`path::goal_floor`) by more than `motor::ARRIVE_ABOVE_M` (an overhang, a
/// box top), the motor's rule for a route's end (`motor::arrived`). Under
/// it is not asked: Take goes up by the route itself once a stand there
/// failed (`BELOW_STAND_M`), and refusing the take from under it cost the
/// batt bench stuck +9.1 (5.4 SE) and quick ends +17.9 (2.3 SE) at 16 seeds.
/// No floor: false.
fn over_goal(cx: &Ctx, at: Vec3) -> bool {
    use crate::v026g::bots::motor::ARRIVE_ABOVE_M;
    let grid = &cx.tactics.world.grid;
    crate::v026g::bots::path::goal_floor(grid, at)
        .is_some_and(|node| cx.me.feet.y - grid.position(node).y > ARRIVE_ABOVE_M)
}

/// A Take over its battery's floor this near across, metres, for this long,
/// ms, with the route down not taking it there, is a battery out of its
/// reach for now (a drop route of 15 m at a bot's pace is 5 s; GUESS, to
/// bench).
const WRONG_FLOOR_ACROSS_M: f32 = 3.0;
const WRONG_FLOOR_MS: u32 = 8_000;
/// The failure that says so: set aside whenever it comes, not only when
/// the play was quick ([`fails_aside`]).
pub const WRONG_FLOOR: &str = "no way down to its floor";

/// Whether a play that failed for `why` sets its target aside however long
/// it had run: it proved the target out of reach for now.
pub fn fails_aside(why: &str) -> bool {
    why == WRONG_FLOOR || why == NO_WAY_HOME_FROM_IT
}

/// [bot traps] The forecast of a carry from `stand` home (`Tactics::carrier_forecast`), the battery taken at the soonest the bot
/// gets there (`hazards::arrival`), at the body's forward walk (a carrier walks, `Kinematics::walk`), its waits within the
/// carrier's gate wait (`home_gate_max_ms`; none, no wait); the way searched when `search`. None with no container of ours, or
/// no way searched and `search` false.
///
/// [pit carry] From a stand inside zones that never switch off (its way walks out of them, `Tactics::carrier_pit`), the carry
/// is priced for this bot as a crossing is, under its armour by the client's hit rule
/// ([`crate::v026g::bots::zone_cost::WalkPrice`], the zones' hits from the game data), the zones that never switch off only:
/// the take's time at the stand ([`CROSS_TAKE_S`]) and every floor of those zones along the whole way the forecast went over
/// (at the crossing's walk, [`CROSS_MPS`], in [`CROSS_STEP_M`] steps), wherever the way crosses them. At the fetch
/// (`search`) before the walk in, the walk in is priced too (the same floors at the zone take's sprint, `ZoneTake::in_mps`, as
/// a crossing's leg in) and the walk is begun only with each pool it takes from at [`START_HEALTH`] or more (the crossings'
/// start gate). Once begun (the feet on this stand's own pit; or `walk_in`: this play's fetch stood on that pit with its price
/// passed, kept in `State::Fetch`), the fetch (asked every think on the walk in) prices only what is left: its line from its feet to the
/// stand, the take and the walk out, with no start gate, so a bot that began the walk in is not turned back by what the walk
/// in has cost it, on the pit's floors or on a dry gap between them. At the take, the take and the walk out. Each must leave
/// [`Ctx::zone_give_up_left`] in every pool it takes from. Also whether only the rest was priced (for the forecast's line). A carry it does not bear is refused at the stand for this bot
/// alone (`RefuseWhy::Pools`, [`Forecast::personal`](crate::v026g::bots::carrier_home::Forecast::personal)), with the zone line
/// saying why.
fn carry_forecast(
    cx: &Ctx,
    stand: Vec3,
    search: bool,
    walk_in: &mut WalkIn,
) -> Option<(crate::v026g::bots::carrier_home::Forecast, bool)> {
    use crate::v026g::bots::carrier_home::Forecast;
    let home = cx.view.container_of(cx.me.team)?.at;
    let taken = crate::v026g::bots::hazards::arrival(cx.now, (stand - cx.me.feet).length());
    let max_hold_ms = cx.tuning.unstick.home_gate_max_ms.unwrap_or(0);
    let (forecast, way) = cx.tactics.carrier_forecast_way(
        stand,
        home,
        taken,
        cx.bot.side,
        cx.tuning.kin.walk[0],
        max_hold_ms,
        search,
    )?;
    if forecast.refused() {
        return Some((forecast, false));
    }
    let tactics = cx.tactics;
    let (grid, hazards) = (&tactics.world.grid, &tactics.hazards);
    let pit = tactics
        .carrier_key(stand, home, cx.bot.side)
        .filter(|key| tactics.pit_stand(key.stand, key.side))
        .zip(way);
    let Some((key, way)) = pit else {
        return Some((forecast, false));
    };
    let (armour, hurt) = (cx.zone_armour(), cx.rules().hurt);
    // Only the zones that never switch off: those that switch shut the way's floors by the schedule (the forecast above said
    // they are off as the carrier gets there). Each at its hit at the floor, as the motor's crossing price (`line_hurt`).
    let fixed = |node: mapdata::NodeId| {
        move |zone: &crate::v026g::bots::hazards::Hazard| match (zone.switches(), hurt.by_intensity)
        {
            (true, _) => 0.0,
            (false, true) => zone.intensity_at(grid.position(node)),
            (false, false) => 1.0,
        }
    };
    let mut at_stand = crate::v026g::bots::zone_cost::WalkPrice::default();
    hazards.walk_step(&mut at_stand, key.stand, armour, CROSS_TAKE_S, fixed(key.stand));
    // The whole way: a way that leaves those zones and enters them again (a dry gap between two of their floors) pays both.
    // Each leg's floors at the crossing's walk, in its steps.
    let price = |walk: &mut crate::v026g::bots::zone_cost::WalkPrice, a: Vec3, b: Vec3| {
        let steps = ((b - a).length() / CROSS_STEP_M).ceil().max(1.0) as usize;
        let seconds = (b - a).length() / steps as f32 / CROSS_MPS;
        for i in 0..steps {
            let p = a + (b - a) * ((i as f32 + 0.5) / steps as f32);
            if let Some(node) = grid.locate(p, 1.5) {
                hazards.walk_step(walk, node, armour, seconds, fixed(node));
            }
        }
    };
    let mut along = crate::v026g::bots::zone_cost::WalkPrice::default();
    for leg in way.windows(2) {
        price(&mut along, leg[0], leg[1]);
    }
    let (take_out, walk) = (at_stand.total() + along.total(), along.total());
    let budget = cx.budget();
    let give_up = cx.zone_give_up_left();
    // The walk in under way: the feet on this stand's own pit, or this play's fetch stood on it (its price passed there). A dry
    // gap on the walk in after the pit, or another zone's floor, does not start it over; dry floor before the pit is not begun,
    // so the start gate is asked again on every think until the feet reach the pit.
    let on_pit = grid.locate(cx.me.feet, 1.5).is_some_and(|node| tactics.carrier_pit_has(key, node));
    let begun = *walk_in == Some(key.stand) || on_pit;
    let rest = search && begun;
    let refusal = if rest {
        let mut rest = crate::v026g::bots::zone_cost::WalkPrice::default();
        price(&mut rest, cx.me.feet, stand);
        let cost = rest.total() * (CROSS_MPS / cx.tuning.take.zone_take.in_mps) + take_out;
        (!budget.reserve.leaves(cost, give_up)).then(|| {
            format!(
                "its carrier's rest of the walk in and out of the zones on all match round its stand costs {}, leaving under {give_up:.2}",
                budget.reserve.taken(cost)
            )
        })
    } else if search {
        let cost = walk * (CROSS_MPS / cx.tuning.take.zone_take.in_mps) + take_out;
        budget
            .reserve
            .start_refusal(cost, START_HEALTH)
            .map(|gate| format!("its carrier's walk in and out of the zones on all match round its stand: {gate}"))
            .or_else(|| {
                (!budget.reserve.leaves(cost, give_up)).then(|| {
                    format!(
                        "its carrier's walk in and out of the zones on all match round its stand costs {}, leaving under {give_up:.2}",
                        budget.reserve.taken(cost)
                    )
                })
            })
    } else {
        (!budget.reserve.leaves(take_out, give_up)).then(|| {
            format!(
                "its carrier's take and walk out of the zones on all match round its stand costs {}, leaving under {give_up:.2}",
                budget.reserve.taken(take_out)
            )
        })
    };
    tactics.count_pit_carry(cx.me.place, key.stand, cx.now, !search, refusal.is_some());
    let Some(term) = refusal else {
        if search && on_pit {
            *walk_in = Some(key.stand);
        }
        return Some((forecast, rest));
    };
    let key = crate::v026g::bots::nav_log::key((
        "zone pit",
        (stand.x * 4.0) as i32,
        (stand.z * 4.0) as i32,
        cx.now / 10_000,
    ));
    cx.lines.push(
        crate::v026g::bots::nav_log::Kind::Zone,
        Some(key),
        crate::v026g::bots::nav_log::zone_line(stand, &term),
    );
    Some((
        Forecast::Refuse {
            at: Some(stand),
            reached: taken,
            opens: None,
            why: crate::v026g::bots::carrier_home::RefuseWhy::Pools,
        },
        rest,
    ))
}

/// [pit carry] A fetch's walk in to a pit stand (`State::Fetch`): the stand's floor whose pit this play's fetch stood on with its
/// price passed (the start gate passed before, [`carry_forecast`]). While it holds, the fetch prices only the rest of the way,
/// with no start gate.
pub type WalkIn = Option<mapdata::NodeId>;

/// [bot traps] The line of a forecast for the battery at `at` taken from `stand`, asked `when` (the fetch, the take): one a
/// battery, verdict and 10 s.
fn forecast_line(cx: &Ctx, at: Vec3, stand: Vec3, forecast: &crate::v026g::bots::carrier_home::Forecast, when: &str) {
    use crate::v026g::bots::carrier_home::Forecast;
    let what = if forecast.refused() { format!("left at the {when}") } else { format!("taken at the {when}") };
    let kind = match forecast {
        Forecast::Open { detour: false, .. } => "open",
        Forecast::Open { detour: true, .. } => "round",
        Forecast::Hold { .. } => "hold",
        Forecast::Refuse { .. } => "refuse",
    };
    let key = crate::v026g::bots::nav_log::key(("carrier home", (at.x * 4.0) as i32, (at.z * 4.0) as i32, kind, when, cx.now / 10_000));
    let line = crate::v026g::bots::carrier_home::line(&what, at, stand, forecast, cx.now);
    // [S3] No `nav: ` on this line: the decision digest hashes it.
    cx.lines.push_as(crate::v026g::bots::nav_log::Kind::CarrierHome, Some(key), line, crate::v026g::bots::NoteKind::Decision);
}

/// [take.press_on_meet] The line of a take that ended carrying the battery: the drive's presses since the take last asked
/// for none (`UsePresses`), the first press's and the play's start's times; and the bench's counts.
fn taken_line(cx: &Ctx, target: TargetRef) {
    let started = cx.bot.current.map_or(cx.now, |(_, _, since)| since);
    let presses = cx.bot.use_pressed;
    take_counts::count(take_counts::Count::Taken);
    take_counts::add(take_counts::Count::TakenPresses, u64::from(presses.map_or(0, |p| p.count)));
    take_counts::add(take_counts::Count::TakenMs, u64::from(cx.now.saturating_sub(started)));
    let pressed = match presses {
        Some(p) => format!("{} presses of the drive, the first {:.1} s before", p.count, f64::from(cx.now.saturating_sub(p.first)) / 1_000.0),
        None => "no press of the drive read".to_owned(),
    };
    let what = match target {
        TargetRef::Battery(battery) => format!("battery {battery}"),
        other => format!("{other:?}"),
    };
    let key = crate::v026g::bots::nav_log::key(("taken", cx.me.place, started));
    let line = format!(
        "take: {what} taken at {:.1} s after {pressed}, {:.1} s after the play began",
        f64::from(cx.now) / 1_000.0,
        f64::from(cx.now.saturating_sub(started)) / 1_000.0
    );
    // [S3] No `nav: ` on this line: the decision digest hashes it.
    cx.lines.push_as(crate::v026g::bots::nav_log::Kind::Take, Some(key), line, crate::v026g::bots::NoteKind::Decision);
}

/// [bot traps] A battery its carrier would have no way home from (`carrier_home.rs`): left as long as a goal no way leads to.
pub const NO_WAY_HOME_FROM_IT: &str = "no way home from it for its carrier";

/// [OB1] Why a battery is no Collect candidate when the map keeps no way home for its carrier from where it lies
/// ([`Ctx::collect_block`]): the fetch would leave it at once ([`NO_WAY_HOME_FROM_IT`]).
pub const NO_WAY_HOME_KEPT: &str = "no way home for its carrier over the floors open all match (kept for the map)";

/// The time the walk to `to` needs when it is a storey off the bot's floor
/// ([`Ctx::storey_walk_dist`], at [`CROSS_MPS`]), ms: a stand's clock
/// (`stand_walk_s`) runs from when the walk should be done, not from when
/// it starts (School's battery 3: two plays ended "could not take it" 28
/// and 34 m off, still climbing). 0 on one level.
fn storey_walk_ms(cx: &Ctx, to: Vec3) -> u32 {
    cx.storey_walk_dist(to)
        .map_or(0, |walk| (walk / CROSS_MPS * 1000.0) as u32)
}

/// Where a body right over a battery lying at `at` steps back to: a metre
/// off it the way it came (`from`), else behind its back.
fn back_spot(cx: &Ctx, at: Vec3, from: Option<Vec3>) -> Vec3 {
    let (dx, dz) = match from {
        Some(from) if from.distance_xz(at) > 0.05 => (from.x - at.x, from.z - at.z),
        _ => {
            let [fx, fz] = crate::v026g::bots::kin::forward(cx.me.yaw);
            (-fx, -fz)
        }
    };
    let n = dx.hypot(dz).max(1e-3);
    Vec3::new(at.x + dx / n, cx.me.feet.y, at.z + dz / n)
}

pub const NUMBERS: &[(&str, f32)] = &[
    ("reach_m", 1.5),
    // A bot going for a battery that is over 2 m off its reckoning within
    // `fall_near_m` of it fell there (a ledge by it); after `falls_aside`
    // such falls of the team within `falls_window_s`, the battery is not
    // offered for `falls_aside_s` after the last (0: never).
    ("fall_near_m", 8.0),
    ("falls_aside", 3.0),
    ("falls_window_s", 120.0),
    ("falls_aside_s", 60.0),
    // Within `hold_near_m` of the battery, a take waits while an enemy
    // within `exposed_m` sees the bot, not reloading (a reload pressed
    // within `reload_cover_s`) and kept busy by no teammate with a clear
    // line to him from within `cover_m` (`Ctx::exposed_to`): it fights
    // first; within it and unseen, the take is finished before another play
    // (`commit.finish_take`, [`finishing`]). `hold_near_m` 3 m: the live
    // recordings had 21 Collect plays replaced within 3 m of their battery,
    // 20 of those bots killed there (the batteries findings of 2026-11-14,
    // C2). `exposed_m` 25 m: benched against 0 and 40 m on the battery soak
    // and the real-map bench (docs/notes/player_bots_behaviour.md §2.3: at
    // 25 m a third of the flat floor's takers' deaths go and the batteries
    // brought stay; at 40 m 9 % fewer are brought). `reload_cover_s` and
    // `cover_m` were not measured (§2.3).
    ("hold_near_m", 3.0),
    ("exposed_m", 25.0),
    ("reload_cover_s", 1.5),
    ("cover_m", 40.0),
    // A take's try is judged this long and a world after its first press, the drive's presses going on meanwhile
    // ([take.press_on_meet]); a put-in's next press waits this long.
    ("use_every_s", 1.2),
    // Uses pressed at one stand; stands tried a take (the first where it
    // stopped, then round the battery, `ring_stands`); how long it may
    // take to reach a stand, seconds.
    ("tries", 2.0),
    ("stands", 4.0),
    ("stand_walk_s", 5.0),
    ("give_up_s", 120.0),
    // A spawner's spot weighs this times the chance a missing battery lies
    // in sight of it (missing batteries x spots worth a look within
    // `cluster_m` of it / all spots worth a look), at least `search_min`.
    ("search_weight", 0.9),
    ("search_min", 0.25),
    ("cluster_m", 30.0),
    // A spot within this of one a teammate is going to look at is his.
    ("spread_m", 20.0),
    // A spot whose chance times its risk (below) is under this is not
    // looked at: a search that may find nothing takeable stops.
    ("search_cut", 0.1),
    // The enemy clears his side: a spot's prior falls by up to this share,
    // the more the nearer his container (from the map's middle on) and
    // the longer the match has run (fully after `clear_s`).
    ("clear_share", 0.8),
    ("clear_s", 120.0),
    // Each loss of the team within `danger_m` of a spot, or of a bot on
    // its way to it, takes this share off (fading over `LOSS_KEEP_MS`).
    ("danger_cut", 0.4),
    ("danger_m", 25.0),
    // A spot in the enemy's third loses up to this share, the deeper the
    // more (at his container all of it).
    ("deep_cut", 0.5),
    // A look where an enemy carrier died with a battery (`LookSpot`):
    // this times its score, above any spawner's spot.
    ("look_weight", 1.0),
    // A look round our container after a theft whose thief dropped the
    // battery alive (`LookSpot::theft`): this times its score.
    ("theft_look_weight", 1.0),
    // A carrier's way home (`way_home`): by its side's human route that
    // passes within `home_route_m` of it, when the straight way has known
    // danger (an enemy seen, a teammate killed lately) within
    // `home_danger_m` of it and the route's way has less, at most
    // `home_detour` times as long. GUESSES; measured on the real-map bench.
    ("home_route_m", 20.0),
    ("home_danger_m", 20.0),
    ("home_detour", 1.4),
];

/// Spawners' slots come after the batteries'.
const SPAWNER_SLOT: u32 = 0x1_0000;
/// Look spots' slots (by battery) after the spawners'.
const LOOK_SLOT: u32 = 0x2_0000;
/// The one slot of all the team's looks after a theft dropped alive.
const THEFT_LOOK_SLOT: u32 = 0x3_0000;

/// Where `at` lies between the team's container (0) and the enemy's (1),
/// along the line between them; none without both containers.
fn toward_enemy(cx: &Ctx, at: Vec3) -> Option<f32> {
    let ours = cx.view.container_of(cx.me.team)?.at;
    let theirs = cx.view.containers.iter().find(|c| c.team != cx.me.team)?.at;
    let (dx, dz) = (theirs.x - ours.x, theirs.z - ours.z);
    let length = dx * dx + dz * dz;
    if length < 1.0 {
        return None;
    }
    Some((((at.x - ours.x) * dx + (at.z - ours.z) * dz) / length).clamp(0.0, 1.0))
}

/// How likely a spawner's spot not yet seen still holds a missing battery,
/// against the others: a spot no way leads to all match (`shut`) keeps
/// what lies there (1); else the enemy may have taken it, the more likely
/// the nearer his container and the longer the match has run.
fn search_prior(cx: &Ctx, at: Vec3, shut: bool) -> f32 {
    if shut {
        return 1.0;
    }
    let num = |name| cx.num(PlayKind::Collect, name);
    let theirs = toward_enemy(cx, at).map_or(0.0, |s| ((s - 0.5) * 2.0).clamp(0.0, 1.0));
    let ran = (cx.now as f32 / 1000.0 / num("clear_s").max(1.0)).min(1.0);
    1.0 - num("clear_share") * theirs * ran
}

/// A spot's worth for the team's deaths lately: each loss within
/// `danger_m` of it, or of a bot sent to look at it, takes `danger_cut`
/// off, fading over [`LOSS_KEEP_MS`] (the kill feed; what a team sees).
fn search_danger(cx: &Ctx, index: usize, at: Vec3) -> f32 {
    use crate::v026g::bots::know::LOSS_KEEP_MS;
    let num = |name| cx.num(PlayKind::Collect, name);
    let (cut, near) = (num("danger_cut"), num("danger_m"));
    cx.team
        .combat.losses
        .iter()
        .filter(|loss| loss.spawner == Some(index) || loss.at.distance_xz(at) <= near)
        .map(|loss| {
            let fresh = 1.0 - cx.now.saturating_sub(loss.time) as f32 / LOSS_KEEP_MS as f32;
            1.0 - cut * fresh.clamp(0.0, 1.0)
        })
        .product()
}

/// A spot's worth for how deep it lies in the enemy's third.
fn search_depth(cx: &Ctx, at: Vec3) -> f32 {
    let deep = toward_enemy(cx, at).map_or(0.0, |s| ((s - 2.0 / 3.0) * 3.0).clamp(0.0, 1.0));
    1.0 - cx.num(PlayKind::Collect, "deep_cut") * deep
}

pub fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::near(200.0),
            considerations::health_above(0.25),
            considerations::modifier(Input::ObjectiveUrgency, 0.6),
            Consideration::new(Input::EnemiesNearTarget, 0.0, ENEMIES_OUT, Curve::Linear)
                .inverted(),
        ],
        numbers: Default::default(),
    }
}

/// The enemies known by a battery (within 25 m, [`Input::EnemiesNearTarget`])
/// at which it scores out of Collect: the consideration's top in [`tuning`].
const ENEMIES_OUT: f32 = 4.0;

/// [take.known_threats] The enemies known by a battery lying at `at`, for its score: a man at the battery holds it. Each
/// whose last spot the team's own senses gave and that still lives (`Track::own`, [`Ctx::spot_lives`], as
/// [`Ctx::take_threat`] reads him), not heard reloading within `reload_cover_s` ([`Ctx::reloading`]), and not kept busy by
/// a teammate (only a man the bot sees now can be: a clear line to him within `cover_m`, no cloud on it, [`Ctx::covers`];
/// a line to a spot nobody sees keeps nobody busy), with that spot within the take's `hold_near_m` of the battery, weighs
/// [`ENEMIES_OUT`] alone and holds it ([`Weighed::held`]): there the take itself waits for him ([`Ctx::take_threat`]).
/// Every other remembered enemy weighs as the count: one within [`ENEMIES_NEAR_M`] by his latest place, as
/// [`Input::EnemiesNearTarget`] counts him. A man reloading or kept busy is one the take goes past, as the take itself
/// reads him.
///
/// [hold near only] Between `hold_near_m` and `exposed_m` a spot weighed by a straight line from [`ENEMIES_OUT`] down to
/// one before, so one or two men heard 4-10 m off weighed a battery out (one at 3.6 m weighed 3.9). Now beyond
/// `hold_near_m` each man counts one, against [`ENEMIES_OUT`] as the count always went: four of them put it out.
///
/// [own battery] With `own` (a battery the HUD showed stolen from our container lately, `TeamKnowledge::thefts`): a man
/// known by his spot alone, not seen now, weighs as the count does (one within [`ENEMIES_NEAR_M`]) and holds nothing. The
/// battery stays a Collect candidate, whose walk in at his spot is `take.clear_first`'s: the look that clears his spot, then
/// the take. Before, the thief's last spot by our own battery, dropped by our container, held it out until a mate looked the
/// spot clear or his track dropped (about 40 s); a lone bot raided instead (the theft-drop test's (12, 0, 33) case: taken
/// at 45 s against 14.4 s). An own flag lying loose is returned first, as the CTF bots' rule has it. A man seen weighs as
/// before.
fn enemies_weighed(cx: &Ctx, at: Vec3, own: bool) -> Weighed {
    let num = |name| cx.num(PlayKind::Collect, name);
    let (held_m, exposed_m, cover_m) = (num("hold_near_m"), num("exposed_m"), num("cover_m"));
    let reload_ms = (num("reload_cover_s") * 1000.0) as u32;
    let veil = Some(cx.view.smoke.veil(cx.view.clock, &cx.tuning.smoke));
    let mates = cx.coverers();
    let count = |t: &crate::v026g::bots::know::Track| f32::from(t.at.distance_xz(at) < ENEMIES_NEAR_M);
    let seen_now = |t: &crate::v026g::bots::know::Track| {
        t.source == crate::v026g::bots::know::Source::Seen && cx.now <= t.time + SEEN_NOW_MS
    };
    // [weigh fresh spots] A spot weighs by its distance only while it tells where he is: no fairer sensing of him came since
    // (anything but a cheat's, `Track::time` past the spot's), and it is younger than a sprint out of the take's reach
    // (`exposed_m` at `Kinematics::sprint`, 25 m at 4.96 m/s: 5.0 s). Past either it weighs as the count. In the four local
    // test matches of 2026-11-19, 593 of 3,453 battery refusals for "enemies by it" rested on men more than 25 m off by then.
    let fresh_ms = (exposed_m / cx.tuning.kin.sprint.max(0.1) * 1000.0) as u32;
    let tells = |t: &crate::v026g::bots::know::Track, time: u32| {
        cx.now <= time.saturating_add(fresh_ms)
            && !(t.time > time && !matches!(t.source, crate::v026g::bots::know::Source::Cheat(_)))
    };
    cx.memory.tracks().iter().fold(Weighed { sum: 0.0, held: false }, |w, t| {
        match t.own.filter(|&(_, time)| cx.spot_lives(t.who, time) && tells(t, time)) {
            Some(_) if own && !seen_now(t) => Weighed { sum: w.sum + count(t), ..w },
            Some((spot, _))
                if spot.distance_xz(at) <= held_m
                    && !cx.reloading(t.who, reload_ms)
                    && !(seen_now(t) && mates.iter().any(|mate| cx.covers(mate, Ctx::standing_eye(spot), cover_m, veil))) =>
            {
                Weighed { sum: w.sum + ENEMIES_OUT, held: true }
            }
            _ => Weighed { sum: w.sum + count(t), ..w },
        }
    })
}

/// [take.known_threats] A battery's enemies weighed by their distance ([`enemies_weighed`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Weighed {
    /// The sum of their weights: [`ENEMIES_OUT`] for a man at it, one for any other within [`ENEMIES_NEAR_M`].
    sum: f32,
    /// One of them stands by it: his spot within the take's `hold_near_m` (the take's own threat, [`Ctx::take_threat`]).
    held: bool,
}

/// How many enemies over [`ENEMIES_OUT`] a bot already on a battery's
/// Collect stands before the battery scores out for it: while
/// [`ENEMIES_OUT`] or more are known by it, the bot reads this many fewer. A
/// battery out comes back only below [`ENEMIES_OUT`] (hysteresis). With
/// `take.known_threats` on the sum weighed by distance ([`enemies_weighed`]),
/// and not while a man stands by the battery ([`Weighed::held`]).
///
/// GUESS (2026-10-25): one enemy. Why: the count is of the bot's remembered
/// enemies (`Memory::tracks`), whose spots move with sight, hearing and
/// callouts and which drop when not sensed for a while, so the 4th one's
/// spot crossing 25 m, or his track dropping, flipped the battery in and
/// out. level_02 day 2 10v10, 16 seeds (a182512a): 1,135 times out for
/// "enemies by it", a median 2.5 s out, 47% back within 2 s; the bot left
/// its Collect each time. A bot that is not on the battery yet reads the
/// count as it is.
///
/// Only while the bot has no enemy in sight (noticed): one in sight with the
/// count at the cut-off is a fight by a crowded battery, not a track's spot
/// moving. Held at all times, the deaths on a Collect with 4 or more enemies
/// within 25 m doubled (batt 4-5/9-10/13-15 x 16 seeds: 19 -> 40, 31 -> 48,
/// 23 -> 40); of the deaths the bot was held through (28, 34, 24), 25, 28
/// and 23 had an enemy in sight. A hold only near the battery would have
/// missed the flicker: of 1,267 drop-outs for the enemies, 898 came with the
/// bot over 25 m off it and 70 within 10 m.
pub const COLLECT_ENEMY_MARGIN: f32 = 1.0;

fn is_push_taker(cx: &Ctx, target: TargetRef) -> bool {
    cx.tuning.mods.push.is_some()
        && matches!(
            cx.team.orders.push.role(cx.me.place),
            Some(crate::v026g::bots::push::Role::Taker(t)) if t.play() == (PlayKind::Collect, target)
        )
}

fn push_has_live_mate(cx: &Ctx) -> bool {
    cx.team
        .orders.push
        .members()
        .into_iter()
        .any(|m| m != cx.me.place && cx.view.place(m).is_some_and(|p| p.alive))
}

fn push_gathering(cx: &Ctx, target: TargetRef) -> bool {
    cx.tuning.mods.push.is_some()
        && matches!(
            &cx.team.orders.push,
            crate::v026g::bots::push::Push::Gather { target: pt, taker, .. }
                if *taker == cx.me.place && pt.play() == (PlayKind::Collect, target)
        )
}

fn push_stage_m(cx: &Ctx) -> f32 {
    cx.tuning
        .mods
        .raid_regroup
        .map(|r| r.stage_m)
        .or_else(|| cx.tuning.mods.raid_approach.map(|a| a.stage_m))
        .unwrap_or_else(|| cx.num(PlayKind::Collect, "exposed_m"))
}

/// Nearest reachable cover spot out of a known defender's sight for a battery Push taker staging
/// during `Push::Gather`, or `None` if already out of sight or no cover exists on the ring.
fn push_gather_cover(cx: &Ctx, at: Vec3, rng: &mut Rng) -> Option<Vec3> {
    let spot = cx
        .memory
        .tracks()
        .iter()
        .filter_map(|t| t.own.filter(|&(_, time)| cx.spot_lives(t.who, time)).map(|(spot, _)| spot))
        .filter(|&spot| spot.distance_xz(at) <= ENEMIES_NEAR_M)
        .find(|&spot| cx.tactics.sees(Ctx::standing_eye(spot), cx.me.eye()))?;
    let me = cx.me.feet;
    let now_m = me.distance_xz(spot);
    let from = now_m.max(cx.num(PlayKind::Collect, "hold_near_m"));
    let to = push_stage_m(cx).max(from + 6.0);
    let query = crate::v026g::bots::tactics::SpotQuery {
        unseen_by: Some(spot),
        side: cx.bot.side,
        ..crate::v026g::bots::tactics::SpotQuery::ring(spot, from, to)
    };
    cx.tactics
        .spots(&query, cx.now, query.samples, rng)
        .into_iter()
        .map(|s| s.at)
        .filter(|&cover| cover.distance_xz(spot) >= now_m && cx.can_go(cover))
        .min_by(|a, b| me.distance_xz(*a).total_cmp(&me.distance_xz(*b)))
}

/// Bot's Collect candidate for lying battery `battery` (`None`: scored out
/// or set aside), with [`COLLECT_ENEMY_MARGIN`] for the one it is on while
/// it has no enemy in sight.
fn battery_candidate(cx: &Ctx, battery: usize) -> Option<Candidate> {
    let target = TargetRef::Battery(battery);
    let slot = Some(battery as u32);
    let on_it = matches!(cx.bot.current, Some((PlayKind::Collect, t, _)) if t == target);
    let counted = cx.input(Input::EnemiesNearTarget, PlayKind::Collect, target);
    let near = match cx.battery_lying(battery) {
        Some(at) => {
            let own = cx.team.stolen.thefts.iter().any(|theft| theft.battery == battery);
            let weighed = enemies_weighed(cx, at, own);
            if weighed.sum > counted {
                take_counts::count(take_counts::Count::ScoreWeighed);
            }
            weighed
        }
        None => Weighed { sum: counted, held: false },
    };
    // [fix-team push `mods.push`] While a battery push has live mates, its taker is not zeroed by
    // `Weighed::held` or defenders while escorts converge from beyond `group_m` (symmetric with
    // `plays/raid.rs`); other push members count the guard net of live mates within `group_m`.
    let push_grouped = is_push_taker(cx, target) && push_has_live_mate(cx);
    let (counted, near) = if push_grouped {
        (0.0, Weighed { sum: 0.0, held: false })
    } else if let Some(mates) = cx.push_mates(target).filter(|&m| m > 0) {
        let m = mates as f32;
        ((counted - m).max(0.0), Weighed { sum: (near.sum - m).max(0.0), held: false })
    } else {
        (counted, near)
    };
    // A crossing's damage weighs against it (`Crossing::cost`): a dry
    // battery as good wins.
    let dry = cx
        .battery_lying(battery)
        .and_then(|at| cx.crossing(at))
        .map_or(1.0, |c| (1.0 - cx.budget().reserve.share(c.cost())).max(0.0));
    battery_candidate_given(cx, target, slot, on_it, push_grouped, counted, near).map(|mut candidate| {
        if dry < 1.0 {
            candidate.score = Score::new(candidate.score.get() * dry);
        }
        candidate
    })
}

/// [`battery_candidate`] before a crossing's cost.
fn battery_candidate_given(
    cx: &Ctx,
    target: TargetRef,
    slot: Option<u32>,
    on_it: bool,
    push_grouped: bool,
    counted: f32,
    near: Weighed,
) -> Option<Candidate> {
    let mut given = [(Input::PathDist, 0.0); 2];
    let mut n = 0;
    let calm_on_it = on_it && cx.memory.all_seen(cx.now, cx.view.clock).is_empty();
    if push_grouped {
        given[n] = (Input::EnemiesNearTarget, 0.0);
        n += 1;
    } else {
        let near = if calm_on_it && !near.held { near.sum - COLLECT_ENEMY_MARGIN } else { near.sum };
        given[n] = (Input::EnemiesNearTarget, near);
        n += 1;
    }
    let _ = counted;
    if n == 0 {
        cx.candidate(PlayKind::Collect, target, slot)
    } else {
        cx.candidate_given(PlayKind::Collect, target, slot, &given[..n])
    }
}

/// A crossing's dry edge is looked for along this many ways ([`CROSS_MAX_M`]).
const CROSS_WAYS: usize = 16;
/// A take's walk in stops this short of a battery on the floor, metres:
/// it stops where the look down is [`TAKE_PITCH_RAD`], about 1.2 m off
/// (`take_flat_m`), and uses from there; a little less, to be safe. GUESS.
const CROSS_STOP_M: f32 = 1.0;
/// A take stands this long at the battery, s: the last metre, the aim, up
/// to two uses `use_every_s` apart. GUESS (the bench's takes, 2-4 s).
const CROSS_TAKE_S: f32 = 4.0;

/// A walk in a line across zones on all match to a battery no way leads
/// to (`Ctx::needs_crossing`), from a dry floor a way does lead to; or a
/// carrier's walk back out. The zones' damage is the game data's
/// (`Hazards::hit_per_s`, a zone with none counts as lethal).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    /// The dry floor it starts from (or, out, ends at).
    pub edge: Vec3,
    /// Health lost on the walk one way, at [`CROSS_MPS`], in the pools that kill ([`Cost`]).
    pub leg: Cost,
    /// Health lost on the walk back out (the carrier's way home): the leg for a straight crossing; for a routed one the
    /// same search from the stand to the side's spawn, priced (`HazardTuning::price_way_out`), else the leg.
    pub leg_out: Cost,
    /// Health lost each second standing where the walk in stops (short of
    /// a battery, [`CROSS_STOP_M`]).
    pub at_per_s: Cost,
    /// Walked by the motor's route over the zones' floors, no straight line ([`routed_crossing_to`]): begun only with each
    /// pool it takes from at [`START_HEALTH`] or more (`Reserve::start_refusal`), the motor's own rule for a crossing to a goal.
    pub routed: bool,
    /// The walk in from `edge` to the stand, metres: the line for a straight crossing, the route's
    /// length for a routed one (a take allows time for it).
    pub walk_m: f32,
}

impl Crossing {
    /// Health it costs in and out and a take.
    pub fn cost(&self) -> Cost {
        self.leg + self.leg_out + self.at_per_s * CROSS_TAKE_S
    }

    /// Whether a bot with `budget` makes it at a walk: at most `spend.share` of each pool it takes from, leaving
    /// `spend.left` (`crossing::CrossBody::bears`).
    pub fn fits(&self, budget: &Budget, spend: Spend) -> bool {
        self.fits_by(budget, self.cost(), spend.share, spend.left)
    }

    /// [take.zone_take] Whether a bot with `budget` makes it by `rule`: the way in at a sprint (`ZoneTake::in_mps`, the way out
    /// at the walk's price), at most `spend.share` of each pool, leaving `spend.left` (the battery's class's,
    /// `ZoneSpend::spend`).
    pub fn fits_zone_take(&self, budget: &Budget, rule: &ZoneTake, spend: Spend) -> bool {
        let (cost, share, left) = self.zone_take_terms(rule, spend);
        self.fits_by(budget, cost, share, left)
    }

    /// [`Self::fits_zone_take`] without re-applying the `START_HEALTH` entry gate, for a bot
    /// already committed inside `State::Take`.
    pub fn fits_zone_take_committed(&self, budget: &Budget, rule: &ZoneTake, spend: Spend) -> bool {
        let (cost, share, left) = self.zone_take_terms(rule, spend);
        budget.reserve.refusal(cost, share, left).is_none()
    }

    /// [take.zone_take] The cost, the share and the reserve [`Self::fits_zone_take`] weighs.
    fn zone_take_terms(&self, rule: &ZoneTake, spend: Spend) -> (Cost, f32, f32) {
        let cost = self.leg * (CROSS_MPS / rule.in_mps) + self.leg_out + self.at_per_s * CROSS_TAKE_S;
        (cost, spend.share, spend.left)
    }

    /// Why a bot with `budget` does not make it with `spend` ([`Self::fits`], or [`Self::fits_zone_take`] with `rule`),
    /// as the log writes it; `None`: it does.
    pub fn refusal(&self, budget: &Budget, spend: Spend, rule: Option<&ZoneTake>) -> Option<String> {
        let (cost, share, left) = match rule {
            Some(rule) => self.zone_take_terms(rule, spend),
            None => (self.cost(), spend.share, spend.left),
        };
        self.refusal_by(budget, cost, share, left)
    }

    /// [`Self::fits_by`]'s tests, the first that fails as the log writes it.
    fn refusal_by(&self, budget: &Budget, cost: Cost, share: f32, left: f32) -> Option<String> {
        // [zone start gate] Begun only with each pool it takes from at `START_HEALTH` or more (the motor's own gate,
        // `crossing::choose`), not the body pool whatever the zone takes.
        if self.routed
            && let Some(gate) = budget.reserve.start_refusal(cost, START_HEALTH)
        {
            return Some(format!("a routed crossing: {gate}"));
        }
        budget.reserve.refusal(cost, share, left)
    }

    fn fits_by(&self, budget: &Budget, cost: Cost, share: f32, left: f32) -> bool {
        let borne = self.refusal_by(budget, cost, share, left).is_none();
        #[cfg(test)]
        {
            if budget.armour.is_some() {
                crate::v026g::bots::zone_cost::asks::count(borne);
            }
            if self.routed {
                routed_asks::count(routed_asks::Ask::Weighed(borne));
            }
        }
        borne
    }
}

/// What became of the crossings by a route over the zones' floors (the bench's tally): weighed, borne,
/// refused, begun (a take that began on one) and aborted (one given up in the zone).
#[cfg(test)]
pub mod routed_asks {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

    pub enum Ask {
        Weighed(bool),
        Begun,
        Aborted,
    }

    pub fn count(ask: Ask) {
        let bump = |k: usize| COUNTS[k].fetch_add(1, Ordering::Relaxed);
        match ask {
            Ask::Weighed(borne) => {
                bump(0);
                bump(if borne { 1 } else { 2 });
            }
            Ask::Begun => {
                bump(3);
            }
            Ask::Aborted => {
                bump(4);
            }
        }
    }

    pub fn counts() -> [u64; 5] {
        [0, 1, 2, 3, 4].map(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [zone price] The spend rows of `tuning`'s zone walks.
pub fn zone_spend_rows(tuning: &crate::v026g::bots::tuning::Tuning) -> ZoneSpend {
    tuning.take.zone_take.spend
}

/// [zone price] What `me`'s zone walk is for, from the match view ([`ZoneErrand`]): a carrier's way in, with the time left
/// and its team's points over the other's; else a take, with the batteries outside the bases (any not in a container,
/// as the human data counted them).
pub fn zone_errand(view: &view::MatchView, me: &view::PlaceView) -> ZoneErrand {
    if me.carrying.is_some() {
        let team = usize::from(me.team & 1);
        let score_gap = view.points[team] as f32 - view.points[1 - team] as f32;
        ZoneErrand::Carry { time_left_s: view.time_left_s, score_gap }
    } else {
        let outside = view.batteries.iter().filter(|b| !matches!(b, view::BatteryState::Home(_))).count();
        ZoneErrand::Take { outside }
    }
}

/// How far short of its stand a take's walk in stops ([`CROSS_STOP_M`]):
/// on the floor by the battery; none for a stand beside a shelf.
pub(super) fn stop_short(stand: Vec3, at: Vec3) -> f32 {
    if (stand - at).length() < 0.01 {
        CROSS_STOP_M
    } else {
        0.0
    }
}

/// Whether a walk from floor `from` to floor `node` ends in a pocket of
/// its own (not `from`'s) with no way out by a bot's own jump
/// (`escape::standing_exit`): a pit inside a zone on all match, where a
/// crossing would leave the bot to die.
fn traps(tactics: &Tactics, from: mapdata::NodeId, node: mapdata::NodeId) -> bool {
    let grid = &tactics.world.grid;
    grid.pocket_of(node).is_some_and(|pocket| {
        Some(pocket) != grid.pocket_of(from)
            && !crate::v026g::bots::escape::standing_exit(grid, &tactics.escapes, pocket)
    })
}

/// Health lost walking from `a` to `b` in a line, at [`CROSS_MPS`], each floor at the margin's price (the zones'
/// intensity there where `hurt` asks, [`Hazards::leg_cost_per_s`]).
fn line_hurt(tactics: &Tactics, a: Vec3, b: Vec3, armour: Option<&ZoneArmour>, hurt: HurtTest) -> Cost {
    let grid = &tactics.world.grid;
    let d = a.distance_xz(b);
    let n = (d / CROSS_STEP_M).ceil().max(1.0) as usize;
    let ds = d / n as f32;
    // [Gap 12] By the client's rule of when a zone hits (`zone_cost::WalkPrice`): an interval zone's whole hits.
    let mut walk = crate::v026g::bots::zone_cost::WalkPrice::default();
    for i in 0..n {
        let p = a + (b - a) * ((i as f32 + 0.5) / n as f32);
        match grid.locate(p, 1.5) {
            Some(node) => tactics.hazards.leg_walk_step(&mut walk, grid, node, armour, hurt, ds / CROSS_MPS),
            None => walk.step(std::iter::empty(), armour, ds / CROSS_MPS, crate::v026g::bots::zone_cost::Cost::ZERO),
        }
    }
    walk.total()
}

/// The cheapest crossing to `to` for a body of map side `side`, its walk
/// in stopping `stop_m` short of it: of the dry floors a way leads to (past
/// zones on all match, out of the zones' marks, not the other side's
/// spawn) nearest `to` along each of [`CROSS_WAYS`] ways within
/// [`CROSS_MAX_M`], in a line walked to it.
pub fn crossing_to(
    tactics: &Tactics,
    to: Vec3,
    side: Option<i32>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    hurt: HurtTest,
) -> Option<Crossing> {
    let grid = &tactics.world.grid;
    let mut best: Option<Crossing> = None;
    for k in 0..CROSS_WAYS {
        let a = k as f32 * std::f32::consts::TAU / CROSS_WAYS as f32;
        let (sin, cos) = a.sin_cos();
        for r in 1..=CROSS_MAX_M as usize {
            let p = Vec3::new(to.x + r as f32 * cos, to.y, to.z + r as f32 * sin);
            let Some(node) = grid.locate(p, 2.0) else {
                continue;
            };
            let edge = grid.position(node);
            if (edge.y - to.y).abs() > 3.0
                || !tactics.hazards.hazard_free(node)
                || !tactics.past_fixed_zones(node)
                || !tactics.spawn_ok(node, side, false)
            {
                continue;
            }
            // The nearest dry floor this way: past it, the line is longer.
            // Not into a pit it cannot jump out of.
            let into_pit = grid
                .locate(to, 1.5)
                .is_some_and(|goal| traps(tactics, node, goal));
            if !into_pit && tactics.clear_line_through_zones(edge, to, side, false) {
                let d = edge.distance_xz(to);
                let stop = if d > stop_m {
                    to + (edge - to) * (stop_m / d)
                } else {
                    edge
                };
                let crossing = Crossing {
                    edge,
                    leg: line_hurt(tactics, edge, stop, armour, hurt),
                    leg_out: line_hurt(tactics, edge, stop, armour, hurt),
                    at_per_s: grid
                        .locate(stop, 1.5)
                        .map_or(Cost::ZERO, |node| tactics.hazards.hurt_cost_per_s(grid, node, armour, hurt)),
                    routed: false,
                    walk_m: d,
                };
                if crossing.cost().is_finite()
                    && best.is_none_or(|b| crossing.cost().most() < b.cost().most())
                {
                    best = Some(crossing);
                }
            }
            break;
        }
    }
    best
}

/// [cheapest entry] How far across of a battery's stand its crossing's entry is looked for, m: the box of
/// [`zone_search::cheapest_entry`](crate::v026g::bots::zone_search::cheapest_entry). The longest cheapest way into a battery's
/// zone among the seven zone batteries probed on the real maps (2026-11-22) is 36 m inside (Rudnya's battery 4, a mild zone);
/// a dry floor farther than this across is no entry.
pub const ENTRY_WITHIN_M: f32 = 40.0;

/// The crossing to `to` over the zones' floors for a body of map side `side`, for a battery no straight walk crosses to
/// ([`crossing_to`] found none: a wall, a step or a drop between it and every dry floor within [`CROSS_MAX_M`]), entered
/// where it is cheapest ([`zone_search::cheapest_entry`](crate::v026g::bots::zone_search::cheapest_entry): from any dry
/// floor the side reaches within [`ENTRY_WITHIN_M`], the way whose leg costs least, the shortest of those). `edge` is that
/// entry; `leg` the damage of the way from there to `stop_m` short of `to`, in the pools that kill under `armour`, on every
/// floor the zones mark (the margin's price, the motor's own); `leg_out` the same way walked back out to the entry, the
/// whole of it (`price_way_out`; else the leg); `at_per_s` as for [`crossing_to`], where the way meets no zone before its
/// stop the dearer of the stop's floor and the stand's own. The bot walks to the entry, then to the stand with the zones'
/// floors the play's choice, by its own motor's crossing ([`crate::v026g::bots::crossing::choose`]).
///
/// Before, the way was the route from the side's spawn and the entry where it first met a zone: on Chemical Plant's
/// battery 0 one team's crossing was 12.1 m inside against a 4.7 m entry both teams reach, on Vector Laboratory's battery 2
/// 21.6 m against 4.8 m (the owner's local matches of 2026-11-22, the server's code on the real maps).
///
/// Under [`RouteCrossing::Strict`] a way that meets no zone floor before its stop is none ("a plain route, not a
/// crossing"): a battery whose stand the margin alone marks fell between that and `Ctx::needs_crossing`. Under
/// [`RouteCrossing::Total`] the way is the take.
pub fn routed_crossing_to(
    tactics: &Tactics,
    to: Vec3,
    side: Option<i32>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    rules: memo::RoutedRule,
) -> Option<Crossing> {
    routed_crossing_via(tactics, None, to, side, stop_m, armour, rules)
}

/// [entry slices] A crossing's answer, or not yet: its routed crossing's entry search is under way ([`memo::Memo::entry_ask`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CrossingAsk {
    Known(Option<Crossing>),
    Pending,
}

impl CrossingAsk {
    /// The answer, none while it is not known yet.
    pub fn answer(self) -> Option<Crossing> {
        match self {
            Self::Known(found) => found,
            Self::Pending => None,
        }
    }
}

/// [`routed_crossing_to`] with its entry search kept in `memo` ([`memo::Memo::entry_ask`]: made at map load for the battery
/// spawners' stands): the same answer, none while the search is under way.
pub fn routed_crossing_via(
    tactics: &Tactics,
    memo: Option<&memo::Memo>,
    to: Vec3,
    side: Option<i32>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    rules: memo::RoutedRule,
) -> Option<Crossing> {
    routed_crossing_ask(tactics, memo, to, side, stop_m, armour, rules).answer()
}

/// [entry slices] [`routed_crossing_via`], or not yet ([`CrossingAsk::Pending`]): `memo`'s entry search for it is under way.
pub fn routed_crossing_ask(
    tactics: &Tactics,
    memo: Option<&memo::Memo>,
    to: Vec3,
    side: Option<i32>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    rules: memo::RoutedRule,
) -> CrossingAsk {
    let grid = &tactics.world.grid;
    let ends = side.and_then(|side| {
        let spawn = tactics.world.map.spawns.iter().find(|p| p.team == side)?;
        Some((side, grid.locate(spawn.position, 3.0)?, grid.locate(to, 3.0)?))
    });
    let Some((side, from, goal)) = ends else {
        return CrossingAsk::Known(None);
    };
    // The way's floors priced as its leg is (`leg_cost_per_s`, the margin's price included): the entry found is the one
    // whose leg is least, not one cheap by another price.
    let leg_per_s = |node| tactics.hazards.leg_cost_per_s(grid, node, armour, rules.hurt).most();
    let path = match memo {
        Some(memo) => match memo.entry_ask(tactics, from, goal, side, armour, rules.hurt) {
            memo::EntryAsk::Way(way) => way.map(|way| way.to_vec()),
            memo::EntryAsk::Pending => return CrossingAsk::Pending,
        },
        None => crate::v026g::bots::zone_search::cheapest_entry(tactics, from, goal, Some(side), leg_per_s, ENTRY_WITHIN_M),
    };
    CrossingAsk::Known(routed_crossing_on(tactics, path, stop_m, armour, rules))
}

/// [`routed_crossing_via`]'s crossing on the entry way `path` (none: no crossing), priced for `armour`.
fn routed_crossing_on(
    tactics: &Tactics,
    path: Option<Vec<mapdata::NodeId>>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    rules: memo::RoutedRule,
) -> Option<Crossing> {
    let grid = &tactics.world.grid;
    #[cfg(test)]
    if path.is_none() {
        crate::v026g::bots::hazards::damage_zone_fixes::count(crate::v026g::bots::hazards::damage_zone_fixes::Ev::RoutedNoRoute);
    }
    let path = path?;
    let points: Vec<Vec3> = path.iter().map(|&n| grid.position(n)).collect();
    // Metres along the way to each floor of it.
    let along: Vec<f32> = std::iter::once(0.0)
        .chain(points.windows(2).scan(0.0, |d, w| {
            *d += (w[1] - w[0]).length();
            Some(*d)
        }))
        .collect();
    let length = *along.last()?;
    let end = (length - stop_m).max(0.0);
    let point_at = |s: f32| {
        if points.len() < 2 {
            return points[0];
        }
        let k = along.partition_point(|&d| d <= s).clamp(1, points.len() - 1);
        let (a, b) = (points[k - 1], points[k]);
        let span = (along[k] - along[k - 1]).max(1e-6);
        a + (b - a) * ((s - along[k - 1]) / span).clamp(0.0, 1.0)
    };
    // The damage of walking the way from its entry up to `to_m` metres along it: each step priced on the floor stepped
    // onto, at the walk's pace.
    let priced = |to_m: f32| -> Cost {
        (1..path.len())
            .map(|k| {
                let metres = (along[k].min(to_m) - along[k - 1]).max(0.0);
                tactics.hazards.leg_cost_per_s(grid, path[k], armour, rules.hurt) * metres / CROSS_MPS
            })
            .sum()
    };
    let zone_before_stop = (1..path.len()).any(|k| along[k - 1] < end && tactics.hazards.only_fixed_at(path[k]));
    #[cfg(test)]
    crate::v026g::bots::hazards::damage_zone_fixes::count(if zone_before_stop {
        crate::v026g::bots::hazards::damage_zone_fixes::Ev::RoutedStrict
    } else {
        crate::v026g::bots::hazards::damage_zone_fixes::Ev::RoutedTotalOnly
    });
    let cost_at = |p: Vec3| {
        grid.locate(p, 1.5)
            .map_or(Cost::ZERO, |node| tactics.hazards.hurt_cost_per_s(grid, node, armour, rules.hurt))
    };
    let leg = priced(end);
    let stop = cost_at(point_at(end));
    let at_per_s = if zone_before_stop {
        stop
    } else {
        let stand = cost_at(points[points.len() - 1]);
        if stand.most() > stop.most() { stand } else { stop }
    };
    // The way back out: the same way, the whole of it, to the entry.
    #[cfg(test)]
    crate::v026g::bots::hazards::damage_zone_fixes::count(crate::v026g::bots::hazards::damage_zone_fixes::Ev::OutPriced);
    let leg_out = priced(length);
    let crossing = Crossing {
        edge: points[0],
        leg,
        leg_out,
        at_per_s,
        routed: true,
        walk_m: end,
    };
    crossing.cost().is_finite().then_some(crossing)
}

/// [`Ctx::needs_crossing`] on `tactics`: whether no way leads to the stand at `stand` all match, though a walk gets there with
/// the zones off.
pub fn needs_crossing_at(tactics: &Tactics, stand: Vec3) -> bool {
    let grid = &tactics.world.grid;
    let Some(goal) = grid.locate(stand, 3.0) else {
        return false;
    };
    let past = |b| tactics.past_fixed_zones(b);
    tactics.walkable(goal) && !(past(goal) || grid.entered_from(goal, past) || tactics.band_way_from(goal, past))
}

/// `ask` with the damage-zone counters of the bench filed under `team` (tests only).
#[cfg(test)]
fn counted_for<R>(team: u8, ask: impl FnOnce() -> R) -> R {
    crate::v026g::bots::hazards::damage_zone_fixes::asked_by(team, ask)
}

#[cfg(not(test))]
fn counted_for<R>(_team: u8, ask: impl FnOnce() -> R) -> R {
    ask()
}

impl Ctx<'_> {
    /// Whether no way leads to the stand at `stand` all match, though a
    /// walk gets there with the zones off: zones on all match lie on it or
    /// round it (level_01's swamp, level_06's acid). Such a battery is
    /// taken by a crossing ([`crossing_to`]) or not at all.
    pub fn needs_crossing(&self, stand: Vec3) -> bool {
        needs_crossing_at(self.tactics, stand)
    }

    /// The crossing to take a battery lying at `at` by (its stand needs
    /// one, [`Ctx::needs_crossing`]), if one is found.
    pub fn crossing(&self, at: Vec3) -> Option<Crossing> {
        self.crossing_ask(at).answer()
    }

    /// Whether `point` sits on a jump landing currently shut for this bot (its own failed jump
    /// or a match dead link).
    fn on_shut_landing(&self, point: Vec3) -> bool {
        use crate::v026g::bots::stuck::ShutKind;
        self.bot.shut_landings.iter().any(|shut| {
            matches!(shut.kind, ShutKind::Jump | ShutKind::JumpSibling)
                && shut.lasts.at(self.now)
                && point.distance_xz(shut.landing) <= 0.75
                && (point.y - shut.landing.y).abs() <= 0.4
        })
    }

    /// Stand for this bot to take a battery lying at `at`: uses [`Tactics::stand_to_take`], and
    /// when that lands on `at`'s own elevated floor whose access is blocked (`!can_go` or a shut
    /// jump landing), falls back to the single clearest reachable dry floor beside it within client
    /// battery reach ([`Tactics::stand_to_take_alt`]). The fallback does not filter on `can_go` so
    /// an unreachable fallback stops cleanly via `no_way` instead of cycling through sibling cells.
    pub fn stand_to_take(&self, at: Vec3) -> Option<Vec3> {
        let primary = self.tactics.stand_to_take(at)?;
        if (primary - at).length() < 0.01
            && (!self.can_go(primary) || self.on_shut_landing(primary))
            && let Some(alt) = self.tactics.stand_to_take_alt(at, |feet| {
                !self.on_shut_landing(feet)
                    && self.reachable(feet, false)
                    && self
                        .tactics
                        .world
                        .grid
                        .locate(feet, 0.5)
                        .is_some_and(|n| self.tactics.allowed(n, self.now, self.bot.side, false))
            })
        {
            return Some(alt);
        }
        Some(primary)
    }

    /// Whether this bot is already committed inside `State::Take` for the battery lying at `at`.
    fn in_take_of(&self, at: Vec3) -> bool {
        self.bot
            .in_take
            .and_then(|target| self.point_of(target))
            .is_some_and(|p| p.distance_xz(at) < 0.5 && (p.y - at.y).abs() < 0.5)
    }

    /// [entry slices] [`Self::crossing`], or not yet: its entry search is under way (`memo::Memo::entry_ask`).
    pub fn crossing_ask(&self, at: Vec3) -> CrossingAsk {
        let Some(stand) = self.stand_to_take(at) else {
            return CrossingAsk::Known(None);
        };
        if !self.needs_crossing(stand) {
            return CrossingAsk::Known(None);
        }
        // Kept for the match (`memo::Memo::crossing_ask`): the same answer, once it is worked out.
        counted_for(self.me.team, || {
            self.memo.crossing_ask(
                self.tactics,
                stand,
                self.bot.side,
                stop_short(stand, at),
                self.zone_armour(),
                self.rules(),
            )
        })
    }

    /// Whether this bot makes `crossing` with `budget` at the battery's class's spend ([`Self::zone_spend`]).
    pub fn crossing_bears(&self, crossing: &Crossing, budget: &Budget) -> bool {
        crossing.fits_zone_take(budget, &self.tuning.take.zone_take, self.zone_spend())
    }

    /// Whether this bot bears `crossing` for `at` right now: outside `State::Take` applies full
    /// entry checks including `START_HEALTH`; once committed inside `State::Take`, skips the
    /// `START_HEALTH` start gate (and once already inside a fixed zone relies on the remaining
    /// take + way-out reserve against `zone_give_up_left` so bots beside the battery are not evicted).
    fn crossing_bears_now(&self, crossing: &Crossing, budget: &Budget, at: Vec3) -> bool {
        if !self.in_take_of(at) {
            return self.crossing_bears(crossing, budget);
        }
        let in_zone = self
            .tactics
            .world
            .grid
            .locate(self.me.feet, 1.5)
            .is_some_and(|node| self.tactics.hazards.only_fixed_at(node));
        if in_zone {
            budget
                .reserve
                .leaves(crossing.leg_out + crossing.at_per_s * CROSS_TAKE_S, self.zone_give_up_left())
        } else {
            crossing.fits_zone_take_committed(budget, &self.tuning.take.zone_take, self.zone_spend())
        }
    }

    /// Why this bot does not make `crossing` ([`Self::crossing_bears`]'s rule), as the log writes it.
    pub fn crossing_refusal(&self, crossing: &Crossing, budget: &Budget) -> Option<String> {
        crossing.refusal(budget, self.zone_spend(), Some(&self.tuning.take.zone_take))
    }

    /// [zone price] What this bot's zone walk is for ([`ZoneErrand`]): its carry's way in, or a take.
    pub fn zone_errand(&self) -> ZoneErrand {
        zone_errand(self.view, self.me)
    }

    /// [zone price] The spend rows this bot's zone walks go by: `take.zone_take`'s, else the default rows (players'
    /// spend by class, [`ZoneSpend`]): a zone walk is never weighed by any other rule.
    pub fn zone_spend_rows(&self) -> ZoneSpend {
        zone_spend_rows(self.tuning)
    }

    /// [zone price] The spend this bot's zone walk has now ([`ZoneSpend::spend`] of its errand).
    pub fn zone_spend(&self) -> Spend {
        self.zone_spend_rows().spend(self.zone_errand())
    }

    /// [zone price] Where a walk inside gives up ([`ZoneSpend::give_up_left`]).
    pub fn zone_give_up_left(&self) -> f32 {
        self.zone_spend_rows().give_up_left
    }

    /// [take.zone_take] The pace of a walk to a zone battery or its look spot: a sprint.
    pub fn zone_pace(&self, _pace: Pace) -> Pace {
        Pace::Run
    }

    /// The rule of this team's tuning for crossings: how the motor's route is offered, whether the way out is priced,
    /// what a floor only the margin marks costs. A team's, never the match's (head-to-head runs differ per team).
    fn rules(&self) -> memo::RoutedRule {
        memo::RoutedRule::of(&self.tuning.hazard, self.tactics.world.grid.body().radius)
    }

    /// The bot's way out of zones on all match when no way leads from where
    /// it stands ([`Ctx::needs_crossing`]): its cheapest crossing.
    fn way_out(&self) -> Option<Crossing> {
        let me = self.me.feet;
        if !self.needs_crossing(me) {
            return None;
        }
        crossing_to(self.tactics, me, self.bot.side, 0.0, self.zone_armour(), self.rules().hurt)
    }

    /// The armour a crossing's cost is worked out with: the bot's worn armour.
    pub fn zone_armour(&self) -> Option<&ZoneArmour> {
        Some(self.bot.zone_armour)
    }
}

/// [entry slices] Why a battery is no Collect candidate while its crossing's entry search is under way (`memo::Memo::entry_ask`).
pub const ENTRY_PENDING: &str = "its crossing is being worked out";

/// Why a battery is no Collect candidate when its stand is in a pocket
/// with no way out for a carrier (no standing jump, and no teammate got out
/// by one): whoever took it could not bring it home.
pub const POCKET_BLOCK: &str = "its stand is in a pocket a carrier cannot leave";

impl Ctx<'_> {
    /// Whether a battery lying at `at` may be taken: a floor to stand on
    /// for it (one on a shelf is taken from the floor beside it) that a way
    /// may lead to ([`Ctx::reachable`]), and no search of this bot or its
    /// team proved no way to it lately ([`Ctx::no_way_lately`]). A battery
    /// no way leads to now (inside a hazard) is left for later. Ambush
    /// asks it too: a battery nobody can take is not waited at. Nor is
    /// one the team keeps falling by ([`TeamKnowledge::fallen_at`]), nor
    /// one whose stand is in a pocket no carrier gets out of
    /// ([`POCKET_BLOCK`]).
    /// [take.zone_look] Where to look at a spawner's spot `item` from when its battery cannot be taken (a zone): a dry floor that
    /// sees it ([`memo::Memo::zone_look`]) the bot may walk to; `None` with the switch off.
    pub fn zone_look_at(&self, item: Vec3) -> Option<Vec3> {
        let rule = self.tuning.take.zone_look;
        self.memo.zone_look(self.tactics, item, rule.within_m.get()).filter(|&spot| self.can_go(spot))
    }

    /// [row 9] Whether a battery lying at `at` is within the client's use ray of the bot's eye ([`Tactics::use_ray_m`], 1.80 m,
    /// `detect_usable_object` 0x2D84C0, cvar 0xA710D8) with nothing of the bullet mesh between (as [`view_ray_meets_at`]
    /// reads the line): a take from where it stands, whatever the routes say.
    pub fn in_use_reach(&self, at: Vec3) -> bool {
        let eye = self.me.eye();
        let to = at - eye;
        let len = to.length();
        len <= self.tactics.use_ray_m
            && (len <= USE_LINE_SLACK_M
                || crate::v026g::bots::rays::ray_cast(&self.tactics.world.sight, eye, to * (1.0 / len), len - USE_LINE_SLACK_M).is_none())
    }

    pub fn can_take(&self, at: Vec3) -> bool {
        self.take_block(at).is_none()
    }

    /// Why a battery lying at `at` may not be taken ([`Ctx::can_take`]),
    /// the first reason found; `None`: it may. Deduplicated within a bot's commander pass
    /// (`Memo::bot_take_scope`) across `collect` -> `ambush` -> `take_blocks`.
    pub fn take_block(&self, at: Vec3) -> Option<&'static str> {
        self.memo.take_block_for(self.me.place, self.now, at, || self.take_block_uncached(at))
    }

    /// [OB1] Why a battery lying at `at` is no Collect candidate for this bot: [`Self::take_block`], else
    /// [`NO_WAY_HOME_KEPT`] when the map keeps no way home for its carrier ([`Self::no_way_home_kept`]). Only Collect asks it:
    /// an Ambush at the battery, a look at a spawner's spot and the objectives' weights go by [`Self::can_take`], since a
    /// battery our carrier cannot bring home is still one the enemy's may.
    pub fn collect_block(&self, at: Vec3) -> Option<&'static str> {
        self.take_block(at).or_else(|| self.no_way_home_kept(at).then_some(NO_WAY_HOME_KEPT))
    }

    /// [OB1] Whether the map keeps no way home over the floors open all match for this bot's carrier of the battery lying at
    /// `at` (`Tactics::carrier_static_way`, kept for the stand's floor, our container's floor, the bot's side and the zones that
    /// never switch off): the answer the fetch's forecast would read and leave the battery by ([`NO_WAY_HOME_FROM_IT`]). Read,
    /// never searched: a way not kept yet leaves the battery a candidate, and the first fetch searches it (or the queue ahead
    /// made it, `carrier_ahead.rs`). Asked as the fetch asks it, from the plain stand (a crossing's edge and a zone take's walk
    /// in weigh the zones by their own rules, and the fetch asks no forecast for them). Only the static part: the zones'
    /// schedule looks 30 s and more ahead and stays out of the candidates (`carrier_home.rs`). The battery is offered again
    /// once it lies on another floor or the zones that never switch off change (another key), or the map's kept ways let this
    /// one go (`carrier_home::KEPT`).
    fn no_way_home_kept(&self, at: Vec3) -> bool {
        let Some(home) = self.view.container_of(self.me.team).map(|c| c.at) else {
            return false;
        };
        let Some(stand) = self.stand_to_take(at) else {
            return false;
        };
        let side = self.bot.side;
        // Not kept: no read, so the ways' line's misses stay the fetches' own. A read of a kept way counts there as an ask
        // served (`Tactics::carrier_ways_line`); `carry_way_read` counts these reads, so the fetches' asks served are the
        // difference.
        if !self.tactics.carrier_key(stand, home, side).is_some_and(|key| self.tactics.carrier_way_kept(key)) {
            return false;
        }
        take_counts::count(take_counts::Count::CarryWayRead);
        let refused = matches!(self.tactics.carrier_static_way(stand, home, side, false), Some(None)) && !self.needs_crossing(stand);
        if refused {
            take_counts::count(take_counts::Count::NoWayHomeKept);
        }
        refused
    }

    fn take_block_uncached(&self, at: Vec3) -> Option<&'static str> {
        // [F4] The map's objective contract: a spawner's battery no proven way in and out leads to is not offered.
        if let Some(why) = contract_refusal(self, at) {
            return Some(why);
        }
        let Some(stand) = self.stand_to_take(at) else {
            // No way is planned into a pocket the grid knows no way out of,
            // so none of its floors is a stand; a battery there is its.
            let grid = &self.tactics.world.grid;
            if grid
                .locate(at, 1.5)
                .is_some_and(|node| grid.in_shut_pocket(node))
            {
                return Some(POCKET_BLOCK);
            }
            return Some("no stand to take it from");
        };
        // Its stand in zones on all match: by a crossing's dry edge, if the
        // bot's health bears it.
        let stand = if self.needs_crossing(stand) {
            // [entry slices] Its crossing's entry search under way: not yet a candidate, as before the search.
            let asked = self.crossing_ask(at);
            if asked == CrossingAsk::Pending {
                return Some(ENTRY_PENDING);
            }
            let Some(crossing) = asked.answer() else {
                // [anomaly batteries] A stand in an energy core's zones that switch: by its own way in, if a rule lets it.
                if super::zone_take::in_core(self, at) {
                    return match super::zone_take::decide(self, at, false) {
                        Ok(plan) => self.take_block_from(at, self.tactics.world.grid.position(plan.way[0])),
                        Err(why) => Some(why),
                    };
                }
                return Some("no crossing to its zone");
            };
            let budget = self.budget();
            if !self.crossing_bears_now(&crossing, &budget, at) {
                // [owner-5] The term that refused it, against its limit, for the log (one line per battery and term).
                if let Some(term) = self.crossing_refusal(&crossing, &budget) {
                    let key = crate::v026g::bots::nav_log::key(("zone", (at.x * 4.0) as i32, (at.z * 4.0) as i32, term.split(':').next().unwrap_or("")));
                    // [cheapest entry] A routed crossing's entry and its walk inside, with the term.
                    let term = if crossing.routed {
                        format!("{term}; entry {} {:.1} m inside", crate::v026g::bots::nav_log::at(crossing.edge), crossing.walk_m)
                    } else {
                        term
                    };
                    self.lines.push(crate::v026g::bots::nav_log::Kind::Zone, Some(key), crate::v026g::bots::nav_log::zone_line(at, &term));
                }
                return Some(ZONE_HURTS_TOO_MUCH);
            }
            // [cheapest entry, zone start gate] A routed crossing borne: its entry, its price in the pools it takes, and the
            // body the old gate read (one line per battery and entry).
            if crossing.routed {
                let key = crate::v026g::bots::nav_log::key(("zone borne", (at.x * 4.0) as i32, (at.z * 4.0) as i32, (crossing.edge.x * 4.0) as i32, (crossing.edge.z * 4.0) as i32));
                let taken = budget.reserve.taken(crossing.cost());
                self.lines.push(
                    crate::v026g::bots::nav_log::Kind::Zone,
                    Some(key),
                    crate::v026g::bots::nav_log::zone_take_line(at, crossing.edge, crossing.walk_m, &taken, budget.health()),
                );
            }
            crossing.edge
        } else {
            stand
        };
        self.take_block_from(at, stand)
    }

    /// [goal floor] The floor the drive plans to for a stand at `stand` ([`crate::v026g::bots::path::goal_floor`]), when it
    /// lies off the stand by more than the no-way marks' height ([`super::goals::NO_WAY_UP_M`]): a stand on no floor (a prop's
    /// top `held_floors` took) is searched to the floor 1-6 m under it, and its failed searches are marked there. On level_07
    /// six bots took Collect on one battery for 60 s, each search failing at the floor 1.9 m under its stand (a zone on).
    fn stand_goal_floor(&self, stand: Vec3) -> Option<Vec3> {
        let grid = &self.tactics.world.grid;
        let floor = grid.position(crate::v026g::bots::path::goal_floor(grid, stand)?);
        ((floor.y - stand.y).abs() > super::goals::NO_WAY_UP_M).then_some(floor)
    }

    /// [`Self::take_block`]'s tests past the zones, for the battery lying at `at` taken from `stand` (or a crossing's dry
    /// edge, or a zone take's entry).
    fn take_block_from(&self, at: Vec3, stand: Vec3) -> Option<&'static str> {
        let num = |name| self.num(PlayKind::Collect, name);
        // [row 9] Within the use's reach of the eye no way is needed: the client takes on the press with the ray on the box
        // (0x2D88B1, 0x2D84C0), from wherever the body stands. The route tests refused 28 batteries to bots 0-2 m from
        // them in the 16 own-play matches of 2026-11-18 ("no way to its stand lately").
        if !self.in_use_reach(at) {
            if !self.reachable(stand, false) {
                return Some("no way to its stand");
            }
            if self.no_way_lately(stand) || self.stand_goal_floor(stand).is_some_and(|floor| self.no_way_lately(floor)) {
                return Some("no way to its stand lately");
            }
        }
        // Its taker carries it out: a sprint jump is no way (Cologne CG-11,
        // pit A). No expiry: the pocket's ways out are the grid's, and a
        // teammate's escape there counts once made (`escape::way_out`).
        if self.in_pocket(stand) && !self.escape_known(stand, true) {
            return Some(POCKET_BLOCK);
        }
        self.team
            .fallen_at(
                at,
                self.now,
                num("falls_aside") as usize,
                (num("falls_window_s") * 1000.0) as u32,
                (num("falls_aside_s") * 1000.0) as u32,
            )
            .then_some("the team keeps falling by it")
    }
}

/// A bot's known lying batteries and why each is no Collect candidate
/// ([`take_blocks`]), for the notes.
pub struct TakeBlocks {
    now: u32,
    /// Battery, why it is not offered (`None`: it is), the bot's ground
    /// distance to it (m).
    list: Vec<(usize, Option<&'static str>, f32)>,
}

/// Each battery the bot believes lies about, and why it is not offered a
/// Collect of it (`None`: it is): [`Ctx::take_block`], else set aside or
/// scored out. `offered`: the bot's candidates already made this pass; a
/// battery with a Collect of it is read, not asked again (empty: all
/// asked). Empty while it carries one.
pub fn take_blocks(cx: &Ctx, offered: &[Candidate]) -> TakeBlocks {
    let mut list = Vec::new();
    if cx.view.objective().has_items() && !cx.view.objective().is_actor(cx.me) {
        for battery in 0..cx.view.batteries.len() {
            let Some(at) = cx.battery_lying(battery) else {
                continue;
            };
            let target = TargetRef::Battery(battery);
            // Offered already this pass (`candidates`): no block.
            let offered = offered
                .iter()
                .any(|c| c.kind == PlayKind::Collect && c.target == target);
            let why = (!offered)
                .then(|| {
                    cx.collect_block(at).or_else(|| {
                        let aside = cx.set_aside(PlayKind::Collect, target);
                        battery_candidate(cx, battery).is_none().then(|| {
                            if aside {
                                "set aside"
                            } else {
                                scored_out(cx, target)
                            }
                        })
                    })
                })
                .flatten();
            list.push((battery, why, cx.me.feet.distance_xz(at)));
        }
    }
    TakeBlocks { now: cx.now, list }
}

/// Which of Collect's considerations scored `target` out (its first 0), for
/// the note: the way's length, the bot's health, or the enemies by it.
fn scored_out(cx: &Ctx, target: TargetRef) -> &'static str {
    let play = cx.play(PlayKind::Collect);
    let (_, why) = crate::v026g::bots::curve::score(&play.considerations, |input| {
        cx.input(input, PlayKind::Collect, target)
    });
    match why.parts.last().map(|&(input, _, _)| input) {
        Some(Input::PathDist) => "scored out: its way",
        Some(Input::Health) => "scored out: hurt",
        Some(Input::EnemiesNearTarget) => "scored out: enemies by it",
        _ => "scored out",
    }
}

/// The notes for bot `place`'s [`take_blocks`] where they changed since
/// the last (kept in [`TeamKnowledge::take_blocked`]): a battery that left
/// its candidates and why, or came back, with the bot's distance to it and
/// how long it was a candidate (or out) before. A battery no longer believed
/// to lie about is dropped without a note (the knowledge's own note says
/// why).
pub fn note_take_blocks(
    team: &mut TeamKnowledge,
    place: Place,
    blocks: &TakeBlocks,
) -> Vec<String> {
    let now = blocks.now;
    let was = |battery: usize| {
        team.taking.take_blocked
            .iter()
            .find(|&&(p, b, _, _)| p == place && b == battery)
            .map(|&(_, _, why, since)| (why, since))
    };
    let held_s = |since: u32| now.saturating_sub(since) as f32 / 1000.0;
    let mut notes = Vec::new();
    let mut rows = Vec::new();
    for &(battery, why, dist) in &blocks.list {
        let before = was(battery);
        let since = match (before, why) {
            (Some((before, since)), why) if before == why => since,
            (before, Some(why)) => {
                let for_s = match before {
                    Some((None, since)) => format!(", a candidate for {:.1} s", held_s(since)),
                    Some((Some(_), since)) => format!(", out for {:.1} s", held_s(since)),
                    None => String::new(),
                };
                notes.push(format!(
                    "battery {battery} is no Collect candidate: {why} ({dist:.0} m off{for_s})"
                ));
                // Out for another reason: still out since then.
                match before {
                    Some((Some(_), since)) => since,
                    _ => now,
                }
            }
            (Some((Some(_), since)), None) => {
                notes.push(format!(
                    "battery {battery} is a Collect candidate again ({dist:.0} m off, out for {:.1} s)",
                    held_s(since)
                ));
                now
            }
            (_, None) => now,
        };
        rows.push((place, battery, why, since));
    }
    team.taking.take_blocked.retain(|&(p, _, _, _)| p != place);
    team.taking.take_blocked.extend(rows);
    notes
}

/// [owner-5] A spawner the battery search skipped (`take.zone_look`, `take.zone_take`): one line per bot, spawner and
/// filter in a match (A354, C6: which filter drops a zone's spawners). `shut`: no way to it all match, else its battery
/// cannot be taken where it lies (a zone's).
fn spawner_skipped(cx: &Ctx, index: usize, item: Vec3, shut: bool, filter: &str) {
    let why = format!("{filter} ({})", if shut { "no way to it all match" } else { "not takeable where it lies" });
    let key = crate::v026g::bots::nav_log::key(("spawner", index, filter));
    cx.lines.push(crate::v026g::bots::nav_log::Kind::Spawner, Some(key), crate::v026g::bots::nav_log::spawner_line(index, item, &why));
}

pub fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().has_items() {
        return;
    }
    // Carrying already: bring it home, at the top of the objective band.
    // Hurt or among enemies too: what scores a battery to fetch does not
    // score one in hand, and a carrier given another play fires, which in
    // the game drops it. In 919 human carries under fire, those who kept
    // carrying did no worse than those who dropped.
    if let Some(battery) = cx.me.carrying {
        // Yield to a running LateDenial play so it keeps Rank::Alarm to drop its stolen battery.
        if matches!(cx.bot.current, Some((PlayKind::LateDenial, _, _))) {
            return;
        }
        // Its escape from a pocket given up, the commander gives it no
        // slotted play (`team::assign_trapped`): no slot, so its Collect
        // stays to let go of the battery (`State::LetGo`). Nobody else can
        // take a battery in its hands anyway.
        // Emit directly at Rank::Alarm without gating on `set_aside` (as `Sneak` does when carrying),
        // so a carrier is never dropped into a fight play that fires and drops the battery.
        let gave_up = cx.trapped().is_some_and(|t| t.gave_up);
        let slot = (!gave_up).then_some(SlotKey {
            kind: PlayKind::Collect,
            key: battery as u32,
        });
        out.push(Candidate {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(battery),
            rank: Rank::Alarm,
            score: Score::ONE,
            why: Explain::default(),
            slot,
        });
        return;
    }
    for battery in 0..cx.view.batteries.len() {
        if cx.battery_lying(battery).is_some_and(|at| cx.collect_block(at).is_none()) {
            out.extend(battery_candidate(cx, battery));
        }
    }
    if cx.tuning.cheats.batteries {
        return;
    }
    // A battery an enemy carrier dropped where he died, which the team
    // cannot see: a look where the team last sensed him, near the top of
    // the band (one bot a spot).
    // A battery of ours a thief dropped alive: the spots round our
    // container and where the team last sensed him, all one bot's (one
    // slot), each spot once.
    for (index, look) in cx.team.loose.looks.iter().enumerate() {
        if cx.team.battery(look.battery).is_some()
            || cx.team.loose.looks[..index].iter().any(|l| l.at == look.at)
            || !cx.can_take(look.at)
        {
            continue;
        }
        let (slot, weight) = if look.theft {
            (THEFT_LOOK_SLOT, "theft_look_weight")
        } else {
            (LOOK_SLOT + look.battery as u32, "look_weight")
        };
        if let Some(mut candidate) =
            cx.candidate(PlayKind::Collect, TargetRef::Point(look.at), Some(slot))
        {
            candidate.score = Score::new(candidate.score.get() * cx.num(PlayKind::Collect, weight));
            if !candidate.score.is_zero() {
                out.push(candidate);
            }
        }
    }
    // The batteries the team cannot place are looked for at the spawners'
    // spots, by no more bots than are missing, apart from each other, the
    // spots with more spots in sight of them first (one look checks them
    // all, as a human looks round a yard).
    let missing = cx.batteries_unaccounted();
    let searching = matches!(
        cx.bot.current,
        Some((PlayKind::Collect, TargetRef::Spawner(_), _))
    );
    let others: Vec<usize> = cx
        .team
        .running.searching
        .iter()
        .filter(|(place, _)| *place != cx.me.place)
        .map(|(_, index)| *index)
        .collect();
    if missing == 0 || (!searching && others.len() >= missing) {
        return;
    }
    // Timed batteries: a battery just announced comes by a station in play, and the team's bots in a Station play look for
    // it first (whether it came to their station, Station's `look_s`), as players at the stations do. No new search starts
    // in that glance while one of them is at it: searchers sent at the message would drop the search as soon as one of the
    // waiters sees the battery, a moment later. After it the search goes as ever.
    let glance_ms = (cx.num(PlayKind::Station, "look_s") * 1000.0) as u32;
    if !searching
        && cx.view.objective().refills_on_a_clock()
        && cx.team.loose.announced.is_some_and(|announced| cx.now < announced.at.saturating_add(glance_ms))
        && cx.team.running.stationed.iter().any(|&place| place != cx.me.place)
    {
        return;
    }
    let spawners = &cx.tactics.world.map.battery_spawners;
    let worth: Vec<usize> = (0..spawners.len())
        .filter(|&i| cx.spawner_worth_checking(i))
        .collect();
    if worth.is_empty() {
        return;
    }
    let num = |name| cx.num(PlayKind::Collect, name);
    let (cluster, spread) = (num("cluster_m"), num("spread_m"));
    // How likely each spot not yet seen still holds a missing battery
    // (`search_prior`): a spot no way leads to all match surely keeps
    // what lies there; one far on the enemy's side was likely cleared by
    // the enemy since the start.
    let shut: Vec<bool> = worth
        .iter()
        .map(|&i| cx.shut_all_match(spawners[i].item))
        .collect();
    let prior: Vec<f32> = worth
        .iter()
        .zip(&shut)
        .map(|(&i, &shut)| search_prior(cx, spawners[i].item, shut))
        .collect();
    let total: f32 = prior.iter().sum();
    if total <= 0.0 {
        return;
    }
    for (k, &i) in worth.iter().enumerate() {
        let item = spawners[i].item;
        // Its own spot it keeps (else bots near each other trade spots
        // every tick); a new one is not one near a teammate's.
        let own = matches!(cx.bot.current, Some((_, TargetRef::Spawner(j), _)) if j == i);
        let taken = others.iter().any(|&j| {
            spawners
                .get(j)
                .is_some_and(|s| s.item.distance_xz(item) < spread)
        });
        if taken && !own {
            continue;
        }
        // [take.zone_look] A spot whose battery cannot be taken (no way to it all match, or a zone) is searched from a dry floor in
        // sight of it, if there is one: the way there is the look spot's (no way leads into the zone). Off, such a spot is skipped.
        let look_from = if !shut[k] && cx.can_take(item) {
            None
        } else {
            let Some(spot) = cx.zone_look_at(item) else {
                // [owner-5] The log's line: the spot the search skips, and the filter (A354, C6).
                spawner_skipped(cx, i, item, shut[k], "take.zone_look: no dry look spot in sight of it");
                continue;
            };
            // [take.zone_take] Only where a battery there could be taken (a crossing a team behind bears at the bot's pools now):
            // no look at a fire that kills.
            let rule = cx.tuning.take.zone_take;
            if !cx.crossing(item).is_some_and(|c| c.fits_zone_take(&cx.budget(), &rule, cx.zone_spend())) {
                spawner_skipped(cx, i, item, shut[k], "take.zone_take: its crossing not borne");
                continue;
            }
            take_counts::count(take_counts::Count::ZoneLookOffered);
            // [C6] The log's line where the look spot is a band floor (a margin marks it, no zone lists a body there).
            if cx.tactics.world.grid.locate(spot, 0.5).is_some_and(|n| !cx.tactics.hazards.hazard_free(n)) {
                let key = crate::v026g::bots::nav_log::key(("spawner band", i));
                cx.lines.push(crate::v026g::bots::nav_log::Kind::Spawner, Some(key), crate::v026g::bots::nav_log::spawner_band_line(i, item, spot));
            }
            Some(spot)
        };
        // The missing batteries a look round here may find and take: the
        // reachable spots in sight of it, by their share of all spots
        // not seen yet (the shut ones too, so the missing ones may well be
        // there). [take.zone_look] A spot looked at from its dry look spot counts itself: the look tells whether a battery lies
        // there (the team learns it), though no way leads to it.
        let near: f32 = (0..worth.len())
            .filter(|&m| (!shut[m] || (m == k && look_from.is_some())) && spawners[worth[m]].item.distance_xz(item) <= cluster)
            .map(|m| prior[m])
            .sum();
        let chance = (missing as f32 * near / total).min(1.0);
        // Worth less where the team keeps dying lately, and deep in the
        // enemy's third.
        let risk = search_danger(cx, i, item) * search_depth(cx, item);
        if chance * risk < num("search_cut") {
            continue;
        }
        let weight = (num("search_weight") * chance).max(num("search_min")) * risk;
        let given: Vec<(Input, f32)> = look_from.map(|spot| (Input::PathDist, cx.path_dist(spot))).into_iter().collect();
        if let Some(mut candidate) = cx.candidate_given(
            PlayKind::Collect,
            TargetRef::Spawner(i),
            Some(SPAWNER_SLOT + i as u32),
            &given,
        ) {
            candidate.score = Score::new(candidate.score.get() * weight);
            if !candidate.score.is_zero() {
                out.push(candidate);
            }
        }
    }
}

/// How long a carrier whose way home is shut waits after the time the schedule gave for its gate to open, ms, before it counts the gate missed: a search
/// at the gate's time still fails (the schedule's margin, the zone floors' pass time, a span that moved).
const GATE_GRACE_MS: u32 = 4_000;

/// Why a stranded carrier waits, and when its wait ends: the wait is the state's own (a time, never a flag beside it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Strand {
    /// No way home, and nothing says one comes: waits to `until`, then lets go of the battery.
    NoWay { until: u32 },
    /// Zones that switch shut the way, and the schedule opens them all at `opens`: waits for it.
    Gate { opens: u32 },
    /// A gate that stayed shut at its time (`GATE_GRACE_MS` on): the bound of a no-way from then, to `until`.
    Missed { until: u32 },
}

/// Cached diagnostics from [`Strand::of_with_why`] so the `carrier home:` log line does not repeat `gate_walk` or `carrier_forecast`.
type StrandWhy = (Result<u32, crate::v026g::bots::tactics::NoGate>, Option<crate::v026g::bots::carrier_home::Forecast>);

impl Strand {
    /// The wait of a carrier at `now` standing at a way home every search fails: what it waits as next, or `None` to let go. A gate whose time and grace are
    /// past with the searches still failing is missed, and the bound of a no-way runs from then.
    fn next(self, now: u32, wait_ms: u32) -> Option<Self> {
        match self {
            Self::NoWay { until } | Self::Missed { until } if now >= until => None,
            Self::Gate { opens } if now >= opens.saturating_add(GATE_GRACE_MS) => Some(Self::Missed { until: now.saturating_add(wait_ms) }),
            wait => Some(wait),
        }
    }

    /// The wait of a carrier that finds every search for the way home failed at `cx.now`: a gate when only zones that switch shut it and the schedule opens
    /// them within `home_gate_max_ms` ([`Tactics::gate_walk`], one search), else the bound. Returns the cached `(gate_walk, carrier_forecast)` results
    /// whenever `home_gate_max_ms` was enabled and no gate was found, avoiding duplicate whole-grid searches when formatting the log line.
    fn of_with_why(cx: &Ctx, home: Vec3, wait_ms: u32) -> (Self, Option<StrandWhy>) {
        use crate::v026g::bots::carrier_home::Forecast;
        let Some(max) = cx.tuning.unstick.home_gate_max_ms else {
            return (Self::NoWay { until: cx.now.saturating_add(wait_ms) }, None);
        };
        // [bot traps] The carrier's own forecast from where it stands (its reach, the schedule as it gets to each floor):
        // a zone on its way that the schedule opens within the wait is its gate.
        // A carrier standing at the zone itself holds wherever the drive walks it off the zone's floors (the forecast's
        // dry floor before the shut one is the take's rule, not the carrier's).
        let own = cx.tactics.carrier_forecast(cx.me.feet, home, cx.now, cx.bot.side, cx.tuning.kin.walk[0], max, true);
        if let Some(Forecast::Hold { opens, .. } | Forecast::Refuse { opens: Some(opens), .. }) = own
            && opens.saturating_sub(cx.now) <= max
        {
            return (Self::Gate { opens }, None);
        }
        let walk = cx.tactics.gate_walk(cx.me.feet, home, cx.now, cx.bot.side);
        if let Ok(opens) = walk
            && opens > cx.now
            && opens.saturating_sub(cx.now) <= max
        {
            return (Self::Gate { opens }, None);
        }
        (Self::NoWay { until: cx.now.saturating_add(wait_ms) }, Some((walk, own)))
    }
}

/// Whether the searches for the way home fail, for the stranded state. With the gate wait on (`home_gate_max_ms`) a search must have failed within
/// [`super::goals::NO_WAY_FRESH_MS`]: a proof is kept [`crate::v026g::bots::search::NO_WAY_KEEP_MS`] after its last search whether or not a way was found since, and
/// a carrier whose gate has opened would count as stranded for that long and wait for the gate again at once. With it off, the proof as long as it is kept
/// (`Ctx::no_way_lately`), the rule of the bound alone.
fn no_way_home(cx: &Ctx, home: Vec3) -> bool {
    if cx.tuning.unstick.home_gate_max_ms.is_some() {
        cx.no_way_failing(home)
    } else {
        cx.no_way_lately(home)
    }
}

/// Alternate clear `use_stand` around our container when an own trap sits near `home` and blocks the direct home goal:
/// returns the nearest standing use-stand that stays outside [`crate::v026g::bots::traps::OWN_TRAP_CLEAR_M`] of every own
/// trap, is a valid goal (`fine_goal`, never an active anomaly), and has not failed search or been backed off (`NoWayMemory`).
fn clear_home_stand(cx: &Ctx, home: Vec3) -> Option<UseStand> {
    use crate::v026g::bots::traps;
    let discs: Vec<Vec3> = cx.team.trapping.traps.standing().map(|t| t.at).collect();
    if !traps::near_own_trap(&discs, home, traps::OWN_TRAP_CLEAR_M + 0.5) {
        return None;
    }
    let container = cx.view.container_of(cx.me.team)?.id;
    cx.use_stands(container)
        .iter()
        .filter(|stand| {
            stand.fits(UsePose::Standing)
                && !traps::near_own_trap(&discs, stand.feet, traps::OWN_TRAP_CLEAR_M)
                && !cx.no_way_lately(stand.feet)
                && !cx.no_way_failing(stand.feet)
                && !cx.no_way_backing_off(stand.feet)
                && cx.tactics.fine_goal(stand.feet, cx.now, cx.bot.side)
        })
        .min_by(|a, b| {
            cx.path_dist(a.feet)
                .total_cmp(&cx.path_dist(b.feet))
                .then(a.feet.x.total_cmp(&b.feet.x))
                .then(a.feet.z.total_cmp(&b.feet.z))
        })
        .copied()
}

/// The damage-zone fixes' tally of a carrier's wait (`n` more of `ev`, under its team).
#[cfg(test)]
fn tally(cx: &Ctx, ev: crate::v026g::bots::hazards::damage_zone_fixes::Ev, n: u64) {
    use crate::v026g::bots::hazards::damage_zone_fixes::{asked_by, count_by};
    asked_by(cx.me.team, || count_by(ev, n));
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Outgoing route approach to a mid/far or contested battery or spawner via
    /// own-side `Flank | Attack | Steal | Sneak` route waypoints before closing directly.
    Approach {
        via: Vec<Vec3>,
        /// True when closing onto a spawner/look (`State::Search`), false for a battery (`State::Fetch`).
        search: bool,
    },
    /// Going to look at a spawner's spot.
    Search,
    /// Active Push taker staged at the gather/approach ring while `Push::Gather` waits for escorts.
    PushGather {
        /// Optional unseen cover spot to step to while staging; `None` stages in place.
        stand: Option<Vec3>,
    },
    /// Walking to the battery's stand. [pit carry] `walk_in`: the pit stand whose pit this fetch reached, the gate passed ([`WalkIn`]).
    Fetch {
        walk_in: WalkIn,
    },
    Take {
        /// Uses pressed at this stand.
        tries: u8,
        last_use: u32,
        /// The stand it goes to or uses from; `None` until the first: where
        /// it stopped, if a use reaches from there.
        stand: Option<TakeStand>,
        /// Since when it heads for this stand, and since when it stands
        /// there.
        since: u32,
        arrived: Option<u32>,
        /// The stands tried this play.
        tried: Vec<TakeStand>,
        /// Where it last stood a step off the battery: the way it came.
        from: Option<Vec3>,
        /// Stepping back out of a nook since (no straight line to a stand).
        backing: Option<u32>,
        /// A crossing's dry edge (`Crossing`): the battery lies in zones on
        /// all match, walked into in lines.
        crossing: Option<Vec3>,
        /// Since when it has stood within [`WRONG_FLOOR_ACROSS_M`] across of
        /// the battery's stand over that stand's floor ([`over_goal`]) with
        /// the route down not taking it there.
        over_since: Option<u32>,
        /// [take.on_the_move] Where its first press is.
        first: FirstPress,
        /// Since when the take has been waiting on an out-of-sight `ThreatBy::Spot`, so it aborts cleanly instead of freezing forever.
        wait_since: Option<u32>,
    },
    /// [anomaly batteries] A take inside an energy core's zones that switch, by its own way in and out (`zone_take`).
    ZoneTake(super::zone_take::Take),
    /// Home with the battery; `via`: the points of a safer way home along
    /// a human route (`way_home`), chosen at the first step.
    Bring {
        via: Option<Vec<Vec3>>,
    },
    /// Home with the battery, and every search for the way home fails (`Ctx::no_way_lately`): waits for a way, as `Strand` says and for as long, then
    /// lets go (`UnstickTuning::home_no_way_ms`); a way found in the time puts it back to `Bring`.
    Stranded(Strand),
    /// Trapped in a pocket or stranded with no way home: lets go of the battery (pressed at `pressed`)
    /// so it may fight from where it stands; then the play ends ([`LetGoWhy`]).
    LetGo {
        pressed: u32,
        why: LetGoWhy,
    },
    PutIn {
        tries: u8,
        last_use: u32,
        /// Since when it stands within a use of the box (`None`: walking up).
        arrived: Option<u32>,
        /// Its last use's ray provably passed the box ([`PUT_MISS_M`]): no
        /// put began, so no put is waited for.
        missed: bool,
        /// The stand it walks to: a floor from which the game's use ray
        /// meets the box ([`Ctx::nearest_use_stand`]).
        stand: Option<UseStand>,
        /// Since when it has stood at the stand with no press possible.
        still_since: Option<u32>,
        /// Stands it stood on that long and could not press from.
        passed: Vec<Vec3>,
    },
}

impl State {
    /// A fetch not begun ([`State::Fetch`] with no walk in yet).
    pub fn fetch() -> Self {
        State::Fetch { walk_in: None }
    }
}

/// Why [`State::LetGo`] was entered: trapped in a pocket (ends as `Step::Done`) or stranded with
/// no way home (ends as `Step::Failed(NO_WAY_HOME_FROM_IT)` so `set_aside` / `TeamTakes` marks it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetGoWhy {
    Trapped,
    Stranded,
}

/// [take.on_the_move] A take's first press (A353; the batteries findings of 2026-11-14, C1). The client starts a use on the
/// use key's down edge when one ray from the eye, 1.80 m long, meets the object's shape: no angle, stance, movement or
/// look-settle test (`apply_new_input` 0x2D86E0, edge 0x2D88B1; `detect_usable_object` 0x2D84C0; `using_the_world.md`,
/// PROVEN); a use started goes on with the eye carried within 1.80 m of the point, no key and no look (0x300830). So the
/// first press is made on the move, upright, on the first tick the bot's view ray meets the box; the crouch, the settle
/// wait and the ring of stands are the bots' own, and come only after a press that started nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FirstPress {
    /// Walking in upright at the route's pace, looking at the battery ([`approach`]); pressing on the first tick the view
    /// ray meets the box ([`view_ray_meets`]).
    OnTheMove,
    /// Pressed on the move at this time, ms: standing, looking at it, until the press is judged by a world
    /// ([`use_seen`]).
    Pressed(u32),
    /// The take's stands (crouch, settle, ring): after a press on the move that started nothing (`pressed`), or with none
    /// (the switch off, no walk in for this battery, or the walk in made no press).
    Stands { pressed: bool },
}

pub fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    if cx.me.carrying.is_some() {
        return State::Bring { via: None };
    }
    let search = matches!(target, TargetRef::Spawner(_) | TargetRef::Point(_));
    if matches!(target, TargetRef::Battery(_) | TargetRef::Spawner(_))
        && let Some(goal) = cx.point_of(target)
    {
        let via = way_out_approach(cx, goal, rng);
        if !via.is_empty() {
            return State::Approach { via, search };
        }
    }
    if search {
        State::Search
    } else {
        State::fetch()
    }
}

pub fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |name| cx.num(PlayKind::Collect, name);
    let every = (num("use_every_s") * 1000.0) as u32;
    let tries = num("tries") as u8;
    // A carrier (or a bot finishing `LetGo`) is never given up on by `give_up_s`:
    // stranded/trapped carriers have their own clocks (`home_no_way_ms` / `escape::GIVE_UP_MS`).
    let keep_carrying = cx.me.carrying.is_some() || matches!(state, State::LetGo { .. });
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (num("give_up_s") * 1000.0) as u32
        && !keep_carrying
    {
        return Step::Failed("took too long");
    }
    let home = cx.view.container_of(cx.me.team).map(|c| c.at);
    match state {
        State::Approach { .. } | State::Search | State::PushGather { .. } | State::Fetch { .. } | State::Take { .. } if cx.me.carrying.is_some() => {
            if matches!(state, State::Fetch { .. } | State::Take { .. }) {
                taken_line(cx, target);
            }
            *state = State::Bring { via: None };
            step(state, target, cx, rng)
        }
        State::Approach { via, search } => {
            let search = *search;
            let Some(at) = cx.point_of(target) else {
                return Step::Failed(if search { "no spawner" } else { "the battery is gone" });
            };
            if search {
                match target {
                    TargetRef::Spawner(index) => {
                        let started = cx.bot.current.map_or(0, |(_, _, since)| since);
                        if cx.team.spawner_seen(index).is_some_and(|seen| seen >= started) {
                            return Step::Done("looked at the spot");
                        }
                        if !cx.spawner_worth_checking(index) {
                            return Step::Done("the spot needs no look");
                        }
                    }
                    TargetRef::Point(_) => {
                        if !cx.team.loose.looks.iter().any(|look| look.at == at) {
                            return Step::Done("looked where the carrier died");
                        }
                    }
                    _ => return Step::Failed("no spawner"),
                }
            } else {
                if !matches!(target, TargetRef::Battery(b) if cx.battery_lying(b).is_some()) {
                    return Step::Failed("someone took it");
                }
                if push_gathering(cx, target) && cx.me.feet.distance_xz(at) <= push_stage_m(cx) {
                    *state = State::fetch();
                    return step(state, target, cx, rng);
                }
            }
            let reach = num("reach_m") * 3.0;
            let near = num("home_danger_m") * 0.5;
            let d_goal = cx.me.feet.distance_xz(at);
            if d_goal <= APPROACH_CLOSE_M {
                via.clear();
            } else {
                while via.first().is_some_and(|&p| {
                    cx.me.feet.distance_xz(p) < reach
                        || cx.no_way_lately(p)
                        || !cx.tactics.fine_goal(p, cx.now, cx.bot.side)
                        || d_goal <= p.distance_xz(at) + 3.0
                        || cx
                            .team
                            .danger_within(cx.now, 10_000)
                            .any(|d| d.at.distance_xz(p) < near)
                }) {
                    via.remove(0);
                }
            }
            if let Some(&wp) = via.first() {
                if super::breach::waits_for_breach(cx, wp) {
                    return Step::Continue(Intent::stay());
                }
                return Step::Continue(Intent::to(wp, cx.pace_toward(wp)).within(reach * 0.6));
            }
            *state = if search { State::Search } else { State::fetch() };
            step(state, target, cx, rng)
        }
        State::PushGather { stand } => {
            let Some(at) = cx.point_of(target) else {
                return Step::Failed("the battery is gone");
            };
            if !matches!(target, TargetRef::Battery(b) if cx.battery_lying(b).is_some()) {
                return Step::Failed("someone took it");
            }
            if !push_gathering(cx, target) {
                log::debug!(
                    "collect: bot {} advances from push gather toward {:?} at {} ms",
                    cx.me.place,
                    target,
                    cx.now
                );
                *state = State::fetch();
                return step(state, target, cx, rng);
            }
            if let Some(cover) = *stand {
                if cx.me.feet.distance_xz(cover) <= num("reach_m") {
                    *stand = None;
                } else {
                    return Step::Continue(
                        Intent::to(cover, cx.pace_toward(cover))
                            .within(num("reach_m") * 0.6)
                            .looking(Look::At(at)),
                    );
                }
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(at)))
        }
        State::Search => {
            let Some(at) = cx.point_of(target) else {
                return Step::Failed("no spawner");
            };
            match target {
                TargetRef::Spawner(index) => {
                    let started = cx.bot.current.map_or(0, |(_, _, since)| since);
                    if cx
                        .team
                        .spawner_seen(index)
                        .is_some_and(|seen| seen >= started)
                    {
                        // Whatever lay there is known now: the commander
                        // picks again.
                        return Step::Done("looked at the spot");
                    }
                    if !cx.spawner_worth_checking(index) {
                        return Step::Done("the spot needs no look");
                    }
                }
                // Where an enemy carrier died: looked at once a bot of the
                // team stood by it, or the battery is known (seen there).
                TargetRef::Point(_) => {
                    if !cx.team.loose.looks.iter().any(|look| look.at == at) {
                        return Step::Done("looked where the carrier died");
                    }
                }
                _ => return Step::Failed("no spawner"),
            }
            // [take.zone_look] A spawner whose battery cannot be taken is looked at from its dry look spot.
            if matches!(target, TargetRef::Spawner(_))
                && !cx.can_take(at)
                && let Some(spot) = cx.zone_look_at(at)
            {
                take_counts::count(take_counts::Count::ZoneLookWalk);
                return Step::Continue(Intent::to(spot, cx.zone_pace(cx.pace_toward(spot))).within(1.0).looking(Look::Use(at)));
            }
            let Some(stand) = cx.stand_to_take(at) else {
                return Step::Failed("no way to it");
            };
            // A stand in zones on all match is looked at from its crossing's dry edge, as the take is (`State::Fetch`):
            // `take_block` admitted the spot by that crossing (`RouteCrossing::Total` offers the motor's route as one), and a
            // walk to the stand itself has no way (the look ended at once, "no way to it", for every bot that took it).
            let stand = if cx.needs_crossing(stand) {
                match cx.crossing(at) {
                    Some(crossing) if cx.crossing_bears(&crossing, &cx.budget()) => crossing.edge,
                    Some(_) => return Step::Failed(ZONE_HURTS_TOO_MUCH),
                    None => return Step::Failed("no way to it"),
                }
            } else {
                stand
            };
            if !cx.can_go(stand) {
                return Step::Failed("no way to it");
            }
            Step::Continue(Intent::to(stand, cx.pace_toward(stand)).within(num("reach_m") * 0.6))
        }
        State::Fetch { .. } => {
            let Some(at) = cx.point_of(target) else {
                return Step::Failed("the battery is gone");
            };
            if !matches!(target, TargetRef::Battery(b) if cx.battery_lying(b).is_some()) {
                return Step::Failed("someone took it");
            }
            // Active Push taker stages at the gather ring while `Push::Gather` waits for escorts.
            let stage_m = push_stage_m(cx);
            if push_gathering(cx, target) && cx.me.feet.distance_xz(at) <= stage_m {
                let cover = push_gather_cover(cx, at, rng);
                log::debug!(
                    "collect: bot {} stages {:.1} m from {:?} for push gather (cover={:?}) at {} ms",
                    cx.me.place,
                    cx.me.feet.distance_xz(at),
                    target,
                    cover,
                    cx.now
                );
                *state = State::PushGather { stand: cover };
                return step(state, target, cx, rng);
            }
            // A hazard switched on round it (the cloud's energy rose).
            let Some(stand) = cx.stand_to_take(at) else {
                return Step::Failed("no way to it");
            };
            // In zones on all match: to its crossing's dry edge first
            // (`Crossing`), while the bot's health bears it.
            let mut routed = false;
            let crossing = if cx.needs_crossing(stand) {
                match cx.crossing(at) {
                    Some(crossing) if cx.crossing_bears(&crossing, &cx.budget()) => {
                        routed = crossing.routed;
                        Some(crossing.edge)
                    }
                    Some(_) => return Step::Failed(ZONE_HURTS_TOO_MUCH),
                    // [anomaly batteries] In an energy core's zones that switch: to the way's dry entry, then the take's own walk.
                    None if super::zone_take::in_core(cx, at) => {
                        let plan = match super::zone_take::decide(cx, at, true) {
                            Ok(plan) => plan,
                            Err(why) => {
                                super::zone_take::fetch_ended(cx, at, why);
                                return Step::Failed("no way to it");
                            }
                        };
                        let grid = &cx.tactics.world.grid;
                        let entry = grid.position(plan.way[0]);
                        // [OB2 pit entry] Near the entry: begun only where the take's straight first step is walked, or where the
                        // walk to the entry ends (`zone_take::fetch_begins`); else walked on to the entry, and why written.
                        if super::zone_take::fetch_near(grid, cx.me.feet, entry, num("reach_m")) {
                            match super::zone_take::fetch_begins(grid, cx.me.feet, &plan.way, num("reach_m")) {
                                Ok(how) => {
                                    super::zone_take::begun_by(cx, at, plan.way[0], how);
                                    *state = State::ZoneTake(super::zone_take::Take::begin(cx, at, plan));
                                    return step(state, target, cx, rng);
                                }
                                Err(why) => super::zone_take::not_begun(cx, at, plan.way[0], why),
                            }
                        }
                        if !cx.can_go(entry) {
                            super::zone_take::fetch_ended(cx, at, "no way to the entry (Ctx::can_go)");
                            return Step::Failed("no way to it");
                        }
                        // [OB2 pit entry] Beside the entry and not begun: walked on to its own floor (`zone_take::fetch_intent`).
                        return Step::Continue(super::zone_take::fetch_intent(grid, cx.me.feet, entry, cx.pace_toward(entry), num("reach_m")));
                    }
                    None => return Step::Failed("no way to it"),
                }
            } else {
                None
            };
            let _ = routed;
            // [bot traps] Taken from its plain stand (not a crossing's edge, not a zone take's walk in, whose rules weigh the
            // zones): the forecast of its carry home (`carrier_home.rs`), asked before the walk in (a stand the side's floors
            // shut off from home may shut the taker in too). Taken when the way is open or a zone on it opens within the
            // carrier's wait, left when no way home opens; a line for each verdict.
            let mut walk_in = match state {
                State::Fetch { walk_in } => *walk_in,
                _ => None,
            };
            if crossing.is_none()
                && let Some((forecast, rest)) = carry_forecast(cx, stand, true, &mut walk_in)
            {
                if let State::Fetch { walk_in: kept } = state {
                    *kept = walk_in;
                }
                // [pit carry] Its line says when only the rest of the way was priced.
                let when = if rest { "fetch (on the pit's floors: the rest, no gate)" } else { "fetch" };
                forecast_line(cx, at, stand, &forecast, when);
                if forecast.refused() {
                    // [pit carry] Refused by this bot's pools: its own failure, as a crossing it does not bear (the team's
                    // memory leaves it out, `personal_failure`); else no way home for the side's carriers.
                    return Step::Failed(if forecast.personal() { ZONE_HURTS_TOO_MUCH } else { NO_WAY_HOME_FROM_IT });
                }
            }
            let battery_stand = stand;
            let stand = crossing.unwrap_or(battery_stand);
            // Or every way in crosses a hazard (a battery ringed by fire):
            // the search said so, and the bot does something else. [row 9] Not within the use's reach: no way is needed.
            if !cx.in_use_reach(at) && !cx.can_go(stand) {
                return Step::Failed("no way to it");
            }
            // [take.on_the_move, F7] The drive pressed USE on a tick of the walk in ([`meets_from_fetch`]): the take reads it.
            let pressed = presses_at(cx, at).is_some();
            // Within reach across and not over the stand's floor
            // (`over_goal`, the motor's rule for a route's end).
            let near = cx.me.feet.distance_xz(stand) <= num("reach_m");
            // [bot traps] At the take itself (in reach, or the walk in's press due): the forecast again, from now (the take may
            // come seconds after the fetch's: a wait out of a known man's sight, a press missed). Over the way the fetch
            // searched: no search here.
            if crossing.is_none()
                && (pressed || near || meets_from_fetch(cx, at, stand))
                && let Some((forecast, _)) = carry_forecast(cx, stand, false, &mut None)
            {
                forecast_line(cx, at, stand, &forecast, "take");
                if forecast.refused() {
                    // [pit carry] Refused by this bot's pools: its own failure, as a crossing it does not bear (the team's
                    // memory leaves it out, `personal_failure`); else no way home for the side's carriers.
                    return Step::Failed(if forecast.personal() { ZONE_HURTS_TOO_MUCH } else { NO_WAY_HOME_FROM_IT });
                }
            }
            if pressed || (near && !over_goal(cx, stand)) {
                #[cfg(test)]
                if routed {
                    routed_asks::count(routed_asks::Ask::Begun);
                }
                // [take.on_the_move] A crossing's take walks its line in: its stands.
                let on_the_move = crossing.is_none();
                *state = State::Take {
                    tries: 0,
                    last_use: 0,
                    stand: None,
                    since: cx.now + storey_walk_ms(cx, battery_stand),
                    arrived: None,
                    tried: Vec::new(),
                    from: (cx.me.feet.distance_xz(at) >= FROM_M).then_some(cx.me.feet),
                    backing: None,
                    crossing,
                    over_since: None,
                    first: if on_the_move { FirstPress::OnTheMove } else { FirstPress::Stands { pressed: false } },
                    wait_since: None,
                };
                // [take.on_the_move] On the move: the take's first step at once, no stop.
                if on_the_move {
                    return step(state, target, cx, rng);
                }
                return Step::Continue(Intent::stay().looking(Look::At(at)));
            }
            // Near across but over its floor (an overhang, a box top): a
            // goal within reach across is no goal, so the walk
            // asks for the stand itself, and the route ends there only at its
            // floor's height (`motor::arrived`). Cologne CG-17.
            let within = if near { 0.0 } else { num("reach_m") * 0.6 };
            // [threat.breach] §13: the objective players do not walk into a held lane alone while the team's Breach on it
            // gathers or goes: wait out of it, on once the crossers hold.
            if super::breach::waits_for_breach(cx, stand) {
                return Step::Continue(Intent::stay());
            }
            // [take.on_the_move, F7] The last stretch of the walk in: the view on the box, the press on the tick it meets; at a
            // walk (the client refuses a use while sprinting, `can_use` 0x300710), its keys let go where the body comes to rest
            // still within an upright look down at a battery on the floor ([`upright_nearest_m`]), not the 0.9 m the body
            // coasted over the battery from (0.13 m across in the full-loop test's trace).
            if crossing.is_none() && meets_from_fetch(cx, at, stand) {
                let within = if (stand - at).length() < 0.01 { upright_nearest_m(cx, stand, at) + coast_m(cx) } else { within };
                return Step::Continue(
                    Intent::to(stand, Pace::Walk).within(within).looking(Look::Use(at)).pressing_use_on_meet(at),
                );
            }
            Step::Continue(Intent::to(stand, cx.pace_toward(stand)).within(within))
        }
        State::Take {
            tried,
            crossing,
            over_since,
            ..
        } => {
            // On a crossing, the zone's floor is the play's choice
            // (`Intent::zone_ok`): no way out of it is walked meanwhile.
            let crossing_edge = *crossing;
            let crossing = crossing_edge.is_some();
            // Over the battery's floor (an overhang, a box top, the level
            // above, or a crossing's dry rim above a pit): not a take from
            // there, whatever the believed height was when it began
            // (`over_goal`, as the Fetch's gate), down by the route to the
            // stand at its floor's height. On a crossing, keep `zone_ok` and
            // `zone_pace` so the motor descends into the pit instead of
            // stalling on the upper rim.
            if let TargetRef::Battery(battery) = target
                && let Some(at) = cx.battery_lying(battery)
                && let Some(battery_stand) = cx.stand_to_take(at)
                && over_goal(cx, battery_stand)
            {
                if let Some(edge) = crossing_edge
                    && !crossing_leaves_give_up(cx, at, edge)
                {
                    #[cfg(test)]
                    if cx.crossing(at).is_some_and(|c| c.routed) {
                        routed_asks::count(routed_asks::Ask::Aborted);
                    }
                    return Step::Failed(ZONE_HURTS_TOO_MUCH);
                }
                // Over it, within reach across, for [`WRONG_FLOOR_MS`] with
                // the route down not taking it there: the battery is out of
                // its reach for now (a drop it cannot make), set aside by
                // the think step ([`WRONG_FLOOR`]), for another to take.
                if cx.me.feet.distance_xz(battery_stand) <= WRONG_FLOOR_ACROSS_M {
                    let since = *over_since.get_or_insert(cx.now);
                    if cx.now >= since + WRONG_FLOOR_MS {
                        return Step::Failed(WRONG_FLOOR);
                    }
                } else {
                    *over_since = None;
                }
                let mut intent = Intent::to(battery_stand, cx.pace_toward(battery_stand)).within(0.0);
                if crossing {
                    intent = Intent { pace: cx.zone_pace(intent.pace), ..intent.zone_ok() };
                }
                return Step::Continue(intent);
            }
            *over_since = None;
            // Under its floor (fallen, or under an overhang), a stand there
            // failed: up by the route, however near across (a goal within
            // reach across is no goal); the take goes on once up.
            if !crossing
                && !tried.is_empty()
                && let TargetRef::Battery(battery) = target
                && let Some(stand) = cx
                    .battery_lying(battery)
                    .and_then(|at| cx.stand_to_take(at))
                && cx.me.feet.y < stand.y - BELOW_STAND_M
            {
                return Step::Continue(Intent::to(stand, cx.pace_toward(stand)).within(0.0));
            }
            let step = match take(state, target, cx) {
                Step::Continue(intent) if crossing => Step::Continue(Intent { pace: cx.zone_pace(intent.pace), ..intent.zone_ok() }),
                step => step,
            };
            // A use lately: it may carry already without knowing it.
            // [take.press_on_meet] The last press is the drive's latest.
            let last_press = |last_use: u32| last_use.max(cx.bot.use_pressed.map_or(0, |p| p.last));
            match (step, &*state) {
                (Step::Continue(intent), State::Take { last_use, .. })
                    if last_press(*last_use) > 0 && cx.now < last_press(*last_use) + TAKE_HOLD_FIRE_MS =>
                {
                    Step::Continue(intent.hold_fire())
                }
                (step, _) => step,
            }
        }
        State::ZoneTake(take) => match super::zone_take::step(take, target, cx) {
            super::zone_take::Next::Step(step) => step,
            super::zone_take::Next::Bring => {
                *state = State::Bring { via: None };
                step(state, target, cx, rng)
            }
        },
        State::Bring { via } => {
            if cx.me.carrying.is_none() {
                return Step::Done(carry_ended(cx, target, "brought home"));
            }
            let Some(home) = home else {
                return Step::Failed("no container of ours");
            };
            // Every search for the way home fails: if an own trap blocks `home`, try a clear alternate `use_stand`
            // around the container first; otherwise wait for a way for a bound, then let go (`Stranded`).
            if no_way_home(cx, home)
                && cx.me.feet.distance_xz(home) > num("reach_m") + 0.5
                && let Some(stand) = clear_home_stand(cx, home)
            {
                return Step::Continue(Intent::to(stand.feet, Pace::Walk).within(0.4).hold_fire());
            }
            if let Some(wait_ms) = cx.tuning.unstick.home_no_way_ms
                && no_way_home(cx, home)
            {
                let (strand, cached_why) = Strand::of_with_why(cx, home, wait_ms);
                #[cfg(test)]
                {
                    use crate::v026g::bots::hazards::damage_zone_fixes::Ev;
                    tally(cx, Ev::HomeStranded, 1);
                    if let Strand::Gate { opens } = strand {
                        tally(cx, Ev::HomeGate, 1);
                        tally(cx, Ev::HomeGateMs, u64::from(opens - cx.now));
                    }
                }
                // [bot traps] The carrier's line: a hold for the schedule's opening, or a wait to the bound.
                let (key, words) = match strand {
                    Strand::Gate { opens } => (
                        ("gate", opens / 1_000),
                        format!("holds for the schedule: a zone shuts its way home, open in {:.1} s", f64::from(opens - cx.now) / 1_000.0),
                    ),
                    _ => {
                        let (walk, own_forecast) = match cached_why {
                            Some(cached) => cached,
                            None => {
                                let walk = cx.tactics.gate_walk(cx.me.feet, home, cx.now, cx.bot.side);
                                let max_hold_ms = cx.tuning.unstick.home_gate_max_ms.unwrap_or(0);
                                let own = cx
                                    .tactics
                                    .carrier_forecast(cx.me.feet, home, cx.now, cx.bot.side, cx.tuning.kin.walk[0], max_hold_ms, true);
                                (walk, own)
                            }
                        };
                        // Why no gate: the first floor of the way the schedule does not open, and the soonest switch known there.
                        let why = match walk {
                            Err(crate::v026g::bots::tactics::NoGate::At { at, why, next_switch: next }) => format!(
                                " ({why} at {}{})",
                                crate::v026g::bots::nav_log::at(at),
                                next.map_or(String::new(), |n| format!(", next switch in {:.1} s", f64::from(n.saturating_sub(cx.now)) / 1_000.0))
                            ),
                            Err(crate::v026g::bots::tactics::NoGate::NoWay) => " (no way over the side's floors at all)".to_owned(),
                            Ok(opens) if opens > cx.now => format!(" (a gate in {:.1} s, past the wait)", f64::from(opens - cx.now) / 1_000.0),
                            Ok(_) => " (no floor of the way shut now)".to_owned(),
                        };
                        // And the carrier's own way from where it stands (its reach, the floors open all match, the schedule).
                        let own = own_forecast.map_or("no floor under it".to_owned(), |f| f.words(cx.now));
                        let why = format!("{why}; the carrier's forecast from here: {own}");
                        (
                            ("bound", cx.now / 10_000),
                            format!("no gate ahead{why}: waits {:.1} s for a way home, then lets go", f64::from(wait_ms) / 1_000.0),
                        )
                    }
                };
                let line = format!("carrier home: carrier at {} {words} at {:.1} s", crate::v026g::bots::nav_log::at(cx.me.feet), f64::from(cx.now) / 1_000.0);
                // [S3] No `nav: ` on this line: the decision digest hashes it.
                cx.lines.push_as(
                    crate::v026g::bots::nav_log::Kind::CarrierHome,
                    Some(crate::v026g::bots::nav_log::key(("carrier hold", key))),
                    line,
                    crate::v026g::bots::NoteKind::Decision,
                );
                *state = State::Stranded(strand);
                return step(state, target, cx, rng);
            }
            // In zones on all match with no way out (a crossing's take):
            // out first by the cheapest crossing, in a line. Not while its
            // motor walks a crossing or a ring's walk out home (`crossing.rs`):
            // one way at a time. On Mamayev Kurgan's acid the two took turns,
            // a poll each (the line to a floor 0.5 m up it never stepped
            // onto, the route 8 m on toward home), and a carrier stood 60 s
            // in it, from 0.66 health to 0.38.
            if cx.bot.crossing.is_none()
                && let Some(out) = cx.way_out()
            {
                return Step::Continue(Intent::to(out.edge, Pace::Walk).within(0.5).straight());
            }
            // Trapped for good: no way home with it. Let go, and fight
            // from here: a carrier cannot fire. A pocket some player got
            // out of leaves it takeable (`Ctx::take_block`).
            if cx.trapped().is_some_and(|t| t.gave_up) {
                *state = State::LetGo {
                    pressed: cx.now,
                    why: LetGoWhy::Trapped,
                };
                return Step::Continue(Intent::stay().pressing(key::DROP).let_go());
            }
            if cx.me.feet.distance_xz(home) <= num("reach_m") + 0.5 {
                *state = State::PutIn {
                    tries: 0,
                    last_use: 0,
                    arrived: None,
                    missed: false,
                    stand: None,
                    still_since: None,
                    passed: Vec::new(),
                };
            } else {
                let points = via.get_or_insert_with(|| way_home(cx, home, rng));
                // A point reached, one its search found no way to lately
                // (`Ctx::no_way_lately`: else retried every replan), one inside
                // an active hazard, or one a teammate was killed by since: on
                // to the next (the straight way home when none is left).
                let reach = num("reach_m") * 3.0;
                let near = num("home_danger_m") * 0.5;
                while points.first().is_some_and(|&p| {
                    cx.me.feet.distance_xz(p) < reach
                        || cx.no_way_lately(p)
                        || !cx.tactics.fine_goal(p, cx.now, cx.bot.side)
                        || cx
                            .team
                            .danger_within(cx.now, 10_000)
                            .any(|d| d.at.distance_xz(p) < near)
                }) {
                    points.remove(0);
                }
                // [threat.breach] §14: the carrier waits out of a held lane on its way while the team's Breach on it gathers or
                // goes, and crosses last, once the crossers hold.
                if super::breach::waits_for_breach(cx, points.first().copied().unwrap_or(home)) {
                    return Step::Continue(Intent::stay().hold_fire());
                }
                if let Some(&at) = points.first() {
                    return Step::Continue(
                        Intent::to(at, Pace::Walk).within(reach * 0.6).hold_fire(),
                    );
                }
            }
            // A carrier cannot shoot, and does not sprint (PROVEN): the held item is the battery.
            // `base_player::can_sprint` 0x2DBF40 asks the held item's (player +128h) vtable +60h, on the
            // battery's hands vtable 0xA13DBC 0x397C20 (`xor al, al`: never); its hands `update_logic`
            // (+2Ch) 0x301240 ticks only its own state machine and selector, never the weapon's fire (0x2E0BA0).
            Step::Continue(
                Intent::to(home, Pace::Walk)
                    .within(num("reach_m"))
                    .hold_fire(),
            )
        }
        State::Stranded(strand) => {
            if cx.me.carrying.is_none() {
                return Step::Done(carry_ended(cx, target, "stranded: the battery is gone"));
            }
            let Some(home) = home else {
                return Step::Failed("no container of ours");
            };
            // [bot traps] A gate the schedule opens later: held still on its floor (the drive walks it off a zone's floors) until
            // then, no search for the way home meanwhile; at its time the way is searched again.
            if let Strand::Gate { opens } = *strand
                && cx.now < opens
            {
                return Step::Continue(Intent::stay().hold_fire());
            }
            // A way found (no search fails any more), or no bound set any more: back to the way home.
            let Some(wait_ms) = cx.tuning.unstick.home_no_way_ms.filter(|_| no_way_home(cx, home)) else {
                #[cfg(test)]
                if matches!(strand, Strand::Gate { .. }) {
                    tally(cx, crate::v026g::bots::hazards::damage_zone_fixes::Ev::HomeGateOpened, 1);
                }
                *state = State::Bring { via: None };
                return step(state, target, cx, rng);
            };
            match strand.next(cx.now, wait_ms) {
                Some(next) => {
                    #[cfg(test)]
                    if matches!(next, Strand::Missed { .. }) && !matches!(strand, Strand::Missed { .. }) {
                        tally(cx, crate::v026g::bots::hazards::damage_zone_fixes::Ev::HomeGateMissed, 1);
                    }
                    *strand = next;
                    Step::Continue(Intent::to(home, Pace::Walk).within(num("reach_m")).hold_fire())
                }
                None => {
                    #[cfg(test)]
                    tally(
                        cx,
                        if matches!(strand, Strand::Missed { .. }) {
                            crate::v026g::bots::hazards::damage_zone_fixes::Ev::HomeLetGoMissed
                        } else {
                            crate::v026g::bots::hazards::damage_zone_fixes::Ev::HomeLetGo
                        },
                        1,
                    );
                    *state = State::LetGo {
                        pressed: cx.now,
                        why: LetGoWhy::Stranded,
                    };
                    Step::Continue(Intent::stay().pressing(key::DROP).let_go())
                }
            }
        }
        State::LetGo { pressed, why } => {
            if cx.me.carrying.is_none() {
                return match *why {
                    LetGoWhy::Trapped => Step::Done("trapped: let go of it"),
                    LetGoWhy::Stranded => Step::Failed(NO_WAY_HOME_FROM_IT),
                };
            }
            // The view's lag (up to 2 s), or a lost press: again, by fire,
            // which drops it in the game as the drop key does.
            let mut intent = Intent::stay().let_go();
            if cx.now >= *pressed + LET_GO_AGAIN_MS {
                *pressed = cx.now;
                intent = intent.pressing(key::FIRE);
            }
            Step::Continue(intent)
        }
        State::PutIn {
            tries: n,
            last_use,
            arrived,
            missed,
            stand,
            still_since,
            passed,
        } => {
            if cx.me.carrying.is_none() {
                return Step::Done(carry_ended(cx, target, "put it in"));
            }
            // The last use not seen yet: it may have put it in; one whose
            // ray passed the box began no put.
            let seen = *missed || use_seen(cx, *last_use, PUT_TIME_MS);
            if *n >= tries && seen {
                return Step::Failed("could not put it in");
            }
            let container = cx.view.container_of(cx.me.team).map(|c| c.id);
            let mut intent = Intent::stay().hold_fire();
            let mut aimed = container.is_none();
            let mut aim = None;
            if let Some(container) = container {
                // The game's rule decides: the use ray from the eye meets
                // the box. Out of it, the bot walks to the nearest stand
                // that meets it; at one with no press possible for
                // `STAND_STILL_MS` (its eye is not where the list put it),
                // the next.
                aim = cx.use_press(cx.me.eye(), container);
                if let Some(aim) = aim {
                    // Pressed once the view is on the box, as a take's
                    // (or after a while there anyway): a use pressed while
                    // still turning to it missed it.
                    *still_since = None;
                    let since = *arrived.get_or_insert(cx.now);
                    aimed = aimed_at(cx, aim) || cx.now >= since + SETTLE_MS;
                    intent = intent.looking(Look::Use(aim));
                } else {
                    *arrived = None;
                    if stand.is_none() {
                        let discs: Vec<Vec3> = cx.team.trapping.traps.standing().map(|t| t.at).collect();
                        *stand = cx
                            .use_stands(container)
                            .iter()
                            .filter(|s| {
                                s.fits(UsePose::Standing)
                                    && !passed.contains(&s.feet)
                                    && !crate::v026g::bots::traps::near_own_trap(
                                        &discs,
                                        s.feet,
                                        crate::v026g::bots::traps::FALLBACK_REACH_M,
                                    )
                            })
                            .min_by(|a, b| {
                                cx.path_dist(a.feet)
                                    .total_cmp(&cx.path_dist(b.feet))
                                    .then(a.feet.x.total_cmp(&b.feet.x))
                                    .then(a.feet.z.total_cmp(&b.feet.z))
                            })
                            .copied()
                            .or_else(|| cx.nearest_use_stand(container, UsePose::Standing, passed));
                    }
                    let Some(at) = *stand else {
                        return Step::Failed("no stand to put it in from");
                    };
                    if cx.me.feet.distance_xz(at.feet) <= STAND_AT_M
                        && (cx.me.feet.y - at.feet.y).abs() <= AT_STAND_UP_M
                    {
                        let since = *still_since.get_or_insert(cx.now);
                        if cx.now >= since + STAND_STILL_MS {
                            passed.push(at.feet);
                            *stand = None;
                            *still_since = None;
                        }
                    } else {
                        *still_since = None;
                    }
                    intent = Intent::to(at.feet, Pace::Walk)
                        .within(0.4)
                        .hold_fire()
                        .looking(Look::Use(at.aim));
                }
            }
            if cx.now >= *last_use + every && seen && *n < tries && aimed {
                *n += 1;
                *last_use = cx.now;
                *missed = aim.is_some_and(|aim| use_ray_miss(cx, aim) > PUT_MISS_M);
                intent = intent.pressing(key::USE);
            }
            Step::Continue(intent)
        }
    }
}

/// Why a carry ended with the bot no longer carrying: `home` if the battery
/// is in a container; else the view believes another carries it (its uses
/// at the container put nothing in, `view::Carry`), or it lies dropped.
fn carry_ended(cx: &Ctx, target: TargetRef, home: &'static str) -> &'static str {
    match target {
        TargetRef::Battery(b) => match cx.view.batteries.get(b) {
            Some(view::BatteryState::Carried(_)) => "someone else carries it",
            Some(view::BatteryState::Free(_)) => "dropped it",
            _ => home,
        },
        _ => home,
    }
}

/// Route roles eligible for outgoing flank/stealth approaches to mid/far or contested batteries.
const APPROACH_ROLES: &[crate::v026g::bots::routes::RouteRole] = &[
    crate::v026g::bots::routes::RouteRole::Flank,
    crate::v026g::bots::routes::RouteRole::Attack,
    crate::v026g::bots::routes::RouteRole::Steal,
    crate::v026g::bots::routes::RouteRole::Sneak,
];
/// Minimum direct distance (m) to consider an outgoing route approach (short grabs stay direct).
const APPROACH_MIN_M: f32 = 35.0;
/// Minimum map progress (0..1 from own base) to diversify outgoing approaches even without seen enemies.
const APPROACH_PROGRESS_MIN: f32 = 0.42;
/// Max distance (m) from a route waypoint to the battery/spawner to qualify as an approach.
const APPROACH_GOAL_M: f32 = 30.0;
/// Maximum total path detour ratio for outgoing approach routes.
const APPROACH_DETOUR: f32 = 1.45;
/// Maximum number of intermediate waypoints walked before closing onto the battery/spawner.
const APPROACH_MAX_WP: usize = 3;
/// Distance (m) from the battery/spawner at which `State::Approach` hands off directly to `Fetch`/`Search`.
const APPROACH_CLOSE_M: f32 = 18.0;
/// Minimum cosine of the XZ angle between `me -> wp` and `me -> goal` (~75.5 deg) for an
/// outgoing `Collect` approach waypoint so collectors never U-turn backward or hard-sideways.
const APPROACH_MIN_COS: f32 = 0.25;

/// Whether `wp` lies cleanly forward of `me` toward `goal` on the XZ plane (`dot > 0` and
/// `cos(angle) >= APPROACH_MIN_COS`).
fn is_forward_approach(me: Vec3, goal: Vec3, direct: f32, wp: Vec3) -> bool {
    let (vx, vz) = (wp.x - me.x, wp.z - me.z);
    let d_me = vx.hypot(vz);
    if d_me <= 1e-4 || direct <= 1e-4 {
        return false;
    }
    let dot = vx * (goal.x - me.x) + vz * (goal.z - me.z);
    dot > 0.0 && dot / (d_me * direct) >= APPROACH_MIN_COS
}

/// Route roles eligible for widened stealth/flank escape routes when bringing a battery home.
const ESCAPE_ROLES: &[crate::v026g::bots::routes::RouteRole] = &[
    crate::v026g::bots::routes::RouteRole::Steal,
    crate::v026g::bots::routes::RouteRole::Flank,
    crate::v026g::bots::routes::RouteRole::Sneak,
];
/// Widened route-entry reach (m) for `Steal | Flank | Sneak` escape routes.
const ESCAPE_ROUTE_M: f32 = 32.0;
/// Widened detour allowance for stealth escape routes or carriers deep in enemy territory.
const ESCAPE_DETOUR: f32 = 1.55;
/// Vertical storey band (m) for 3D danger separation along approach and escape legs.
const ESCAPE_FLOOR_BAND_M: f32 = 2.6;

/// Known dangers within `near` (and on the same storey) of any leg along `way`.
fn way_danger_count(way: &[Vec3], dangers: &[Vec3], near: f32) -> usize {
    dangers
        .iter()
        .filter(|&&d| {
            way.windows(2).any(|leg| {
                let (a, b) = (leg[0], leg[1]);
                let (dx, dz) = (b.x - a.x, b.z - a.z);
                let l = dx * dx + dz * dz;
                let t = if l > 0.0 {
                    (((d.x - a.x) * dx + (d.z - a.z) * dz) / l).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let leg_y = a.y + (b.y - a.y) * t;
                if d.y.is_finite()
                    && leg_y.is_finite()
                    && (d.y - leg_y).abs() > ESCAPE_FLOOR_BAND_M
                {
                    return false;
                }
                d.distance_xz(Vec3::new(a.x + dx * t, d.y, a.z + dz * t)) < near
            })
        })
        .count()
}

/// Outgoing flank/route approach waypoints to a battery or spawner at `goal`: used when `goal`
/// is at least [`APPROACH_MIN_M`] away and either has known enemy/recent-danger along the direct
/// line or lies in mid/enemy half (`progress_at >= 0.42`). Picks up to 3 clean `fine_goal`
/// waypoints from an own-side `Flank | Attack | Steal | Sneak` route passing within 30 m of
/// `goal`, within 1.45x detour and with 3D same-floor danger clearance.
fn way_out_approach(cx: &Ctx, goal: Vec3, rng: &mut Rng) -> Vec<Vec3> {
    let Some(side) = cx.bot.side else {
        return Vec::new();
    };
    let me = cx.me.feet;
    let direct = me.distance_xz(goal);
    if direct < APPROACH_MIN_M {
        return Vec::new();
    }
    let near = cx.num(PlayKind::Collect, "home_danger_m");
    let dangers: Vec<Vec3> = cx
        .memory
        .tracks()
        .iter()
        .map(|t| t.at)
        .chain(cx.team.danger_within(cx.now, 20_000).map(|d| d.at))
        .collect();
    let direct_danger = way_danger_count(&[me, goal], &dangers, near);
    let mid_or_enemy = cx.tactics.progress_at(goal, side) >= APPROACH_PROGRESS_MIN;
    if direct_danger == 0 && !mid_or_enemy {
        return Vec::new();
    }
    let length = |way: &[Vec3]| {
        way.windows(2)
            .map(|leg| leg[0].distance_xz(leg[1]))
            .sum::<f32>()
    };
    let max_len = direct * APPROACH_DETOUR;
    let mut candidates: Vec<(usize, f32, usize, Vec<Vec3>)> = cx
        .tactics
        .routes_of(side)
        .enumerate()
        .filter_map(|(route_idx, route)| {
            if !route.has_any_role(APPROACH_ROLES) || route.points.is_empty() {
                return None;
            }
            let points = &route.points;
            let mut valid_ends: Vec<(usize, usize)> = Vec::new();
            let mut start_i = 0usize;
            let mut start_d = points[0].distance_xz(me);
            for (end_i, &pt) in points.iter().enumerate() {
                if end_i > 0 {
                    let d_me = pt.distance_xz(me);
                    if d_me.total_cmp(&start_d).is_lt() {
                        start_i = end_i;
                        start_d = d_me;
                    }
                }
                let d_end = pt.distance_xz(goal);
                if d_end <= APPROACH_GOAL_M && d_end < direct {
                    valid_ends.push((end_i, start_i));
                }
            }
            if valid_ends.is_empty() {
                return None;
            }
            let min_start = valid_ends[0].1;
            let max_end = valid_ends[valid_ends.len() - 1].0;
            let mut valid_pts: Vec<(usize, Vec3)> = Vec::new();
            for (j, &p) in points.iter().enumerate().take(max_end + 1).skip(min_start) {
                if p.distance_xz(me) >= 8.0
                    && p.distance_xz(goal) < direct
                    && p.distance_xz(goal) >= 6.0
                    && is_forward_approach(me, goal, direct, p)
                    && cx.tactics.fine_goal(p, cx.now, Some(side))
                    && !cx.tactics.in_spawn_area(p, None)
                    && cx.can_go(p)
                {
                    valid_pts.push((j, p));
                }
            }
            if valid_pts.is_empty() {
                return None;
            }
            let mut lo = 0usize;
            let mut hi = 0usize;
            let mut best_for_route: Option<(usize, f32, Vec<Vec3>)> = None;
            for (end_i, start_i) in valid_ends {
                while lo < valid_pts.len() && valid_pts[lo].0 < start_i {
                    lo += 1;
                }
                while hi < valid_pts.len() && valid_pts[hi].0 <= end_i {
                    hi += 1;
                }
                if lo >= hi {
                    continue;
                }
                let window = &valid_pts[lo..hi];
                // Keep at most `APPROACH_MAX_WP` evenly spaced waypoints including the final approach point.
                let forward: Vec<Vec3> = if window.len() > APPROACH_MAX_WP {
                    let n = window.len();
                    (0..APPROACH_MAX_WP)
                        .map(|slot| window[slot * (n - 1) / (APPROACH_MAX_WP - 1)].1)
                        .collect()
                } else {
                    window.iter().map(|&(_, p)| p).collect()
                };
                let way: Vec<Vec3> = std::iter::once(me)
                    .chain(forward.iter().copied())
                    .chain(std::iter::once(goal))
                    .collect();
                let long = length(&way);
                if long > max_len {
                    continue;
                }
                let danger = way_danger_count(&way, &dangers, near);
                let clear = if direct_danger > 0 {
                    danger < direct_danger
                } else {
                    danger == 0
                };
                if !clear {
                    continue;
                }
                let replace = match &best_for_route {
                    None => true,
                    Some((bd, bl, _)) => (danger, long.to_bits()) < (*bd, bl.to_bits()),
                };
                if replace {
                    best_for_route = Some((danger, long, forward));
                }
            }
            best_for_route.map(|(danger, long, forward)| (danger, long, route_idx, forward))
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let min_danger = candidates.iter().map(|c| c.0).min().unwrap_or(0);
    candidates.retain(|c| c.0 == min_danger);
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
    let shortest = candidates[0].1.max(1.0);
    let pool: Vec<_> = candidates
        .into_iter()
        .take(3)
        .filter(|c| c.1 <= shortest * 1.25)
        .collect();
    let chosen_idx = if pool.len() > 1 {
        let weights: Vec<f32> = pool.iter().map(|c| (shortest / c.1.max(1.0)).powi(2)).collect();
        let total: f32 = weights.iter().sum();
        let mut pick_rng = Rng::new(
            rng.next_u64()
                ^ (cx.me.place as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ u64::from(cx.now / 1_000),
        );
        let mut draw = pick_rng.unit() * total;
        weights
            .iter()
            .position(|&w| {
                draw -= w;
                w > 0.0 && draw < 0.0
            })
            .unwrap_or(0)
    } else {
        0
    };
    let pool_len = pool.len();
    let (danger, long, route_idx, forward) = pool.into_iter().nth(chosen_idx).unwrap();
    log::debug!(
        "collect: bot {} chose outgoing approach route {} ({} wps, danger {}/{}, detour {:.2}x, mid={}, pool={}) at {} ms",
        cx.me.place,
        route_idx,
        forward.len(),
        danger,
        direct_danger,
        long / direct.max(1.0),
        mid_or_enemy,
        pool_len,
        cx.now
    );
    forward
}

/// A carrier's safer way home: the points, nearest the carrier first, of
/// its side's human route (`routes.rs`, walked back toward its base) that
/// passes within `home_route_m` (widened to [`ESCAPE_ROUTE_M`] for
/// `Steal | Flank | Sneak` routes) of it, when the straight way home has
/// known danger near it (enemies the bot knows of, teammates killed in the
/// last 20 s, within `home_danger_m`) or the carrier is deep in enemy
/// territory and a safe stealth escape route exists; at most `home_detour`
/// (up to [`ESCAPE_DETOUR`] for stealth/deep-enemy escapes) times as long.
/// Prefers the lowest danger, then selects with modest variety among equally
/// safe stealth escape routes. None (the straight way) otherwise.
fn way_home(cx: &Ctx, home: Vec3, rng: &mut Rng) -> Vec<Vec3> {
    let num = |name| cx.num(PlayKind::Collect, name);
    let Some(side) = cx.bot.side else {
        return Vec::new();
    };
    let me = cx.me.feet;
    let near = num("home_danger_m");
    let dangers: Vec<Vec3> = cx
        .memory
        .tracks()
        .iter()
        .map(|t| t.at)
        .chain(cx.team.danger_within(cx.now, 20_000).map(|d| d.at))
        .collect();
    // Known dangers within `near` (and on the same storey) of a way through these points.
    let danger_of = |way: &[Vec3]| way_danger_count(way, &dangers, near);
    let length = |way: &[Vec3]| {
        way.windows(2)
            .map(|leg| leg[0].distance_xz(leg[1]))
            .sum::<f32>()
    };
    let direct = danger_of(&[me, home]);
    let deep_in_enemy = cx
        .view
        .containers
        .iter()
        .find(|c| c.team != cx.me.team)
        .is_some_and(|c| me.distance_xz(c.at) <= 35.0)
        || cx.tactics.progress_at(me, side) >= 0.65;
    if direct == 0 && !deep_in_enemy {
        return Vec::new();
    }
    let to_home = me.distance_xz(home);
    let base_route_m = num("home_route_m");
    let base_detour = num("home_detour");
    let mut candidates: Vec<(usize, bool, f32, usize, Vec<Vec3>)> = cx
        .tactics
        .routes_of(side)
        .enumerate()
        .filter_map(|(route_idx, route)| {
            let stealth = route.has_any_role(ESCAPE_ROLES);
            if direct == 0 && !stealth {
                return None;
            }
            let route_m = if stealth {
                base_route_m.max(ESCAPE_ROUTE_M)
            } else {
                base_route_m
            };
            let detour = if stealth || deep_in_enemy {
                base_detour.max(ESCAPE_DETOUR)
            } else {
                base_detour
            };
            let most = detour * to_home;
            let points = &route.points;
            let i = (0..points.len()).min_by(|&a, &b| {
                points[a]
                    .distance_xz(me)
                    .total_cmp(&points[b].distance_xz(me))
            })?;
            if points[i].distance_xz(me) > route_m {
                return None;
            }
            // Back toward the base: the points nearer home than the bot.
            let back: Vec<Vec3> = points[..=i]
                .iter()
                .rev()
                .copied()
                .filter(|&p| p.distance_xz(home) < to_home)
                .filter(|&p| cx.tactics.fine_goal(p, cx.now, Some(side)))
                .filter(|&p| cx.can_go(p))
                .collect();
            if back.is_empty() {
                return None;
            }
            let way: Vec<Vec3> = std::iter::once(me)
                .chain(back.iter().copied())
                .chain(std::iter::once(home))
                .collect();
            let (danger, long) = (danger_of(&way), length(&way));
            let safer = if direct > 0 {
                danger < direct
            } else {
                danger == 0
            };
            (safer && long <= most).then_some((danger, stealth, long, route_idx, back))
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let min_danger = candidates.iter().map(|c| c.0).min().unwrap_or(0);
    candidates.retain(|c| c.0 == min_danger);
    if candidates.iter().any(|c| c.1) {
        candidates.retain(|c| c.1);
        candidates.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)));
        let shortest = candidates[0].2.max(1.0);
        let pool: Vec<_> = candidates
            .into_iter()
            .take(3)
            .filter(|c| c.2 <= shortest * 1.25)
            .collect();
        let chosen_idx = if pool.len() > 1 {
            let weights: Vec<f32> = pool.iter().map(|c| (shortest / c.2.max(1.0)).powi(2)).collect();
            let total: f32 = weights.iter().sum();
            let mut pick_rng = Rng::new(
                rng.next_u64()
                    ^ (cx.me.place as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ u64::from(cx.now / 1_000),
            );
            let mut draw = pick_rng.unit() * total;
            weights
                .iter()
                .position(|&w| {
                    draw -= w;
                    w > 0.0 && draw < 0.0
                })
                .unwrap_or(0)
        } else {
            0
        };
        let pool_len = pool.len();
        let (danger, _, long, route_idx, back) = pool.into_iter().nth(chosen_idx).unwrap();
        log::debug!(
            "collect: bot {} chose stealth way_home route {} (danger {}/{}, detour {:.2}x, deep={}, pool={}) at {} ms",
            cx.me.place,
            route_idx,
            danger,
            direct,
            long / to_home.max(1.0),
            deep_in_enemy,
            pool_len,
            cx.now
        );
        return back;
    }
    candidates
        .into_iter()
        .min_by(|a, b| a.2.total_cmp(&b.2).then(a.3.cmp(&b.3)))
        .map(|(_, _, _, _, back)| back)
        .unwrap_or_default()
}

/// Whether the way out from the bot's current feet on a crossing to `edge` (for battery `at`)
/// still leaves [`Ctx::zone_give_up_left`].
fn crossing_leaves_give_up(cx: &Ctx, _at: Vec3, edge: Vec3) -> bool {
    let me = cx.me.feet;
    let out_cost = crossing_to(cx.tactics, me, cx.bot.side, 0.0, cx.zone_armour(), cx.rules().hurt)
        .map_or_else(|| line_hurt(cx.tactics, me, edge, cx.zone_armour(), cx.rules().hurt), |out| out.leg);
    cx.budget().reserve.leaves(out_cost, cx.zone_give_up_left())
}

/// Horizontal arrival radius for a `FirstPress::Stands` walk-in to `to` (for a battery at `at`,
/// aimed at `aim`), bounded so a crouched eye is guaranteed within `USE_NEAR_M - 0.1` in 3D
/// (preventing `0.00 m/s` stalls on slopes/ramps/steps) while staying outside the downward pitch
/// clamp when not sunk.
fn take_approach_within(me: Vec3, to: Vec3, at: Vec3, aim: Vec3, first_pitch_max: f32) -> f32 {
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

/// A take: uses at the stand where it stopped; when they fail (or no use
/// reaches from there: the battery under a ledge, right under its feet),
/// at other stands round the battery, crouched and standing in turn, none
/// it gave up at lately (`BotFacts::failed_stands`); wedged right over
/// it with no line to walk off by, a step back the way it came.
fn take(state: &mut State, target: TargetRef, cx: &Ctx) -> Step {
    let num = |name| cx.num(PlayKind::Collect, name);
    let every = (num("use_every_s") * 1000.0) as u32;
    let per_stand = num("tries") as u8;
    let stands = num("stands") as usize;
    let walk_ms = (num("stand_walk_s") * 1000.0) as u32;
    let State::Take {
        tries,
        last_use,
        stand,
        since,
        arrived,
        tried,
        from,
        backing,
        crossing,
        first,
        wait_since,
        ..
    } = state
    else {
        unreachable!("a take's state");
    };
    let crossing = *crossing;
    // Seen gone at last (it was taken since the team saw it), or taken.
    let TargetRef::Battery(battery) = target else {
        return Step::Failed("the battery is gone");
    };
    let Some(at) = cx.battery_lying(battery) else {
        return Step::Failed(if cx.tuning.cheats.batteries {
            "someone took it"
        } else {
            "the battery is gone"
        });
    };
    let me = cx.me.feet;
    // On a crossing, out once the way out would leave too little health
    // ([`Ctx::zone_give_up_left`]), at the current health (enemy fire counts):
    // the crossing a carrier walks out by from here (`Ctx::way_out`), else
    // the line back to its edge. The motor walks it out of the zone once
    // the play ends (no `Intent::zone_ok`).
    if let Some(edge) = crossing
        && !crossing_leaves_give_up(cx, at, edge)
    {
        #[cfg(test)]
        if cx.crossing(at).is_some_and(|c| c.routed) {
            routed_asks::count(routed_asks::Ask::Aborted);
        }
        return Step::Failed(ZONE_HURTS_TOO_MUCH);
    }
    // In an enemy's sight, the fight first (`Ctx::exposed_to`): the play
    // stays, its look gives way to the reflex's (no use within reach, so
    // it aims, moves and fires), and its timers wait. [take.known_threats]
    // A man known by the battery and out of sight: it waits looking at his
    // spot (the reflex fights him once he shows), no use pressed. [take.on_the_move, F7] Not the first press on the move:
    // the client starts the use on the key's down edge with the ray on the box and carries it on with no key or look
    // (0x2D88B1, 0x300830), so a wait there only keeps the bot by the battery longer, empty-handed. A man seen still comes
    // first; the walk in to a battery a man is known to hold is `take.clear_first`'s (`plays::clear_first`).
    const TAKE_WAIT_MAX_MS: u32 = 8_000;
    let first_on_the_move = matches!(*first, FirstPress::OnTheMove);
    if me.distance_xz(at) <= num("hold_near_m")
        && let Some(threat) = take_threat(cx, at)
        && !(first_on_the_move && matches!(threat.by, ThreatBy::Spot { .. }))
    {
        if matches!(threat.by, ThreatBy::Spot { .. }) {
            let started = *wait_since.get_or_insert(cx.now);
            if cx.now.saturating_sub(started) >= TAKE_WAIT_MAX_MS {
                return Step::Failed("battery held by known enemy");
            }
        } else {
            *wait_since = None;
        }
        *since = cx.now;
        *arrived = None;
        return Step::Continue(match threat {
            TakeThreat { by: ThreatBy::Sight, .. } => Intent::stay(),
            TakeThreat { who, by: ThreatBy::Spot { at: spot, .. } } => {
                take_counts::count(take_counts::Count::WaitKnown);
                let started = cx.bot.current.map_or(0, |(_, _, since)| since);
                let key = crate::v026g::bots::nav_log::key(("take waits", battery, who, started));
                cx.lines.push(
                    crate::v026g::bots::nav_log::Kind::Take,
                    Some(key),
                    crate::v026g::bots::nav_log::take_wait_line(battery, at, who, spot),
                );
                Intent::stay().looking(Look::At(spot))
            }
        });
    }
    *wait_since = None;
    // The use's ray from the eye must hit the battery: at it, not a metre
    // over it as at a place (`Look::At`), which from a crouch passes over
    // a battery on the floor.
    let aim = at + Vec3::new(0.0, BATTERY_AIM_M, 0.0);
    if me.distance_xz(at) >= FROM_M {
        *from = Some(me);
    }
    let gave_up = |s: TakeStand| {
        cx.bot.failed_stands.iter().any(|f| {
            f.until > cx.now
                && f.battery == battery
                && (f.at - at).length() < 0.5
                && TakeStand {
                    feet: f.feet,
                    crouch: f.crouch,
                }
                .same(s.feet, s.crouch)
        }) || cx.team.taking.takes.gave_up(battery, at, s, cx.now)
    };
    // Stepping back out of a nook: straight, no line looked at.
    if let Some(started) = *backing {
        if me.distance_xz(at) < BACKED_M && cx.now < started + BACKING_MS {
            return Step::Continue(back_off(cx, at, aim, *from));
        }
        *backing = None;
        *since = cx.now;
    }
    // [take.on_the_move] The first press on the move ([`FirstPress`]); the stands below only after it.
    match *first {
        FirstPress::OnTheMove => {
            // The drive pressed USE on the tick the view ray met the box ([`Intent::use_on_meet`], `drive::press_on_meet`;
            // counted and logged there): standing, looking at it, until a world judges the press.
            if let Some(presses) = presses_at(cx, at) {
                log::debug!("take: battery {battery}: the press on the move at {} ms read at {} ms", presses.first, cx.now);
                *first = FirstPress::Pressed(presses.first);
                *last_use = presses.first;
                // [take.press_on_meet] Standing, looking at it: the drive goes on pressing while the ray meets.
                return Step::Continue(Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at));
            }
            let walk = approach(cx, at, crossing.is_some());
            match walk {
                Some(intent) if cx.now < *since + walk_ms => return Step::Continue(intent.pressing_use_on_meet(at)),
                // No walk left, the view on the box now: the press on this step's first tick.
                _ if view_ray_meets(cx, at) => {
                    return Step::Continue(Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at));
                }
                _ => {
                    take_counts::count(take_counts::Count::OnTheMoveNoPress);
                    log::debug!("take: battery {battery}: no press on the move by {} ms, the stands", cx.now);
                    *first = FirstPress::Stands { pressed: false };
                    *since = cx.now;
                }
            }
        }
        FirstPress::Pressed(pressed) => {
            // [take.press_on_meet] Judged a `use_every_s` and a world after the first press; the presses go on meanwhile (one
            // while a use runs starts nothing and ends nothing, 0x2D88B1, 0x300830).
            if cx.now < pressed + every || !use_seen(cx, pressed, 0) {
                return Step::Continue(Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at));
            }
            take_counts::count(take_counts::Count::OnTheMoveMissed);
            log::debug!("take: battery {battery}: the press on the move at {pressed} ms started no use, the stands");
            *first = FirstPress::Stands { pressed: true };
            *since = cx.now;
        }
        FirstPress::Stands { .. } => {}
    }
    let mut failed = None;
    // [take.press_on_meet] The stand is left with no press there ([`StandFail::NoPress`]).
    let mut no_press = false;
    let target_stand = cx.stand_to_take(at);
    // The first stand: where it stopped, if a use reaches from there.
    if stand.is_none() && tried.is_empty() {
        let here = TakeStand {
            feet: me,
            crouch: true,
        };
        let at_off_stand = target_stand.is_some_and(|to| {
            (to - at).length() >= 0.01
                && me.distance_xz(to) <= AT_STAND_M * 1.5
                && (me.y - to.y).abs() <= AT_STAND_UP_M
        });
        let first_max_m = if at_off_stand {
            crate::v026g::bots::tactics::BATTERY_USE_REACH_M
        } else {
            USE_NEAR_M
        };
        match use_from(cx, here, at, aim, first_max_m, take_pitch_limits(cx).1) {
            UseFrom::Clear(_) if !gave_up(here) => {
                *stand = Some(here);
                *since = cx.now;
            }
            UseFrom::Far
                if cx.now
                    < *since
                        + walk_ms
                        + crossing.map_or(0, |edge| {
                            // A routed crossing's walk is its route's, not the line's.
                            let walk_m = cx
                                .crossing(at)
                                .filter(|c| c.routed)
                                .map_or_else(|| edge.distance_xz(at), |c| c.walk_m);
                            (walk_m / CROSS_MPS * 1000.0) as u32
                        }) =>
            {
                // On the floor: stopped short of it, where the look down
                // is easy; on a shelf: at the floor beside it.
                let Some(to) = target_stand else {
                    return Step::Failed("no way to it");
                };
                let within = take_approach_within(me, to, at, aim, take_pitch_limits(cx).1);
                let mut intent = Intent::to(to, Pace::Walk).within(within);
                // Across a zone, upright till near (a crouch walks slower).
                if crossing.is_none() || me.distance_xz(to) <= STRAIGHT_M {
                    intent = intent.crouched();
                }
                let intent = straight_if_clear(cx, intent, to, crossing.is_some());
                // [take.press_on_meet] On the way to the stand too: a press on every tick the view ray meets the box.
                return Step::Continue(intent.looking(Look::Use(aim)).pressing_use_on_meet(at));
            }
            _ => {
                // Steep, blocked, too far still, or given up before.
                tried.push(here);
            }
        }
    }
    if let Some(s) = *stand {
        let off = me.distance_xz(s.feet);
        let level = (me.y - s.feet.y).abs() <= AT_STAND_UP_M;
        if level && (off <= AT_STAND_M || (arrived.is_some() && off <= AT_STAND_M * 2.0)) {
            let arrived_at = *arrived.get_or_insert(cx.now);
            let aim_now = if sunk_take(s, at) {
                sunk_aim(s, at)
            } else {
                let lift = AIM_LIFTS_M[usize::from(*tries) % AIM_LIFTS_M.len()];
                at + Vec3::new(0.0, lift, 0.0)
            };
            let mut intent = Intent::stay().looking(Look::Use(aim_now));
            if s.crouch {
                intent = intent.crouched();
            }
            // [take.press_on_meet] The drive presses on every tick the view ray meets the box (`drive::press_on_meet`), the key
            // let go between. Not for a sunk battery: the ray's test wants the box above the feet ([`view_ray_meets_at`]), so
            // the take presses itself there, once settled, as before.
            let sunk = sunk_take(s, at);
            if !sunk {
                intent = intent.pressing_use_on_meet(at);
            }
            // A try running (`last_use`: its first press): judged a `use_every_s` and a world after it; the drive's presses
            // go on meanwhile (one while a use runs starts nothing and ends nothing, 0x2D88B1, 0x300830).
            if cx.now < *last_use + every || !use_seen(cx, *last_use, 0) {
                return Step::Continue(intent);
            }
            if *tries < per_stand {
                // Off the stand where no use reaches (it stopped past it,
                // or was pushed): back onto it first, a while.
                let here = TakeStand {
                    feet: me,
                    crouch: s.crouch,
                };
                let stand_max_m = if target_stand.is_some_and(|to| {
                    (to - at).length() >= 0.01
                        && to.distance_xz(s.feet) <= AT_STAND_M * 1.5
                        && (to.y - s.feet.y).abs() <= AT_STAND_UP_M
                }) {
                    crate::v026g::bots::tactics::BATTERY_USE_REACH_M
                } else {
                    RING_USE_M
                };
                if off > 0.05
                    && cx.now < arrived_at + SETTLE_MS
                    && !matches!(
                        use_from(cx, here, at, aim_now, stand_max_m, take_pitch_limits(cx).1),
                        UseFrom::Clear(_)
                    )
                {
                    return Step::Continue(to_stand(cx, s, aim, crossing.is_some()).within(0.05));
                }
                if sunk {
                    let on_it = settled(cx, s, aim_now);
                    if on_it || cx.now >= arrived_at + SETTLE_MS {
                        *tries += 1;
                        *last_use = cx.now;
                        intent = intent.pressing(key::USE);
                        let eye = cx.me.eye();
                        if (eye.y - aim_now.y).atan2(eye.distance_xz(aim_now)) > 1.0 {
                            take_counts::count(if on_it {
                                take_counts::Count::SteepPressAimed
                            } else {
                                take_counts::Count::SteepPressLate
                            });
                        }
                    }
                    return Step::Continue(intent);
                }
                // [take.press_on_meet] A try begins with the drive's first press here since the last try was judged, or
                // with the take's own press once its view is settled on the aim point (the box's: `aimed_at`; the drive's ray
                // test is the box's inner ball, [`view_ray_meets_at`], and missed takes the client gives from a view on the
                // box: 45 stands given up against 8 in the bench without it). With neither in [`SETTLE_MS`] no timed press:
                // the next stand.
                let waits_from = if *last_use > 0 { arrived_at.max(*last_use + every) } else { arrived_at };
                if let Some(presses) = presses_at(cx, at).filter(|p| p.last >= waits_from) {
                    *tries += 1;
                    *last_use = presses.last;
                    take_counts::count(take_counts::Count::TryByRay);
                    log::debug!(
                        "take: battery {battery}: try {tries} at the stand {:?} begun by the drive's press on its view ray at {} ms ({} presses so far)",
                        s.feet,
                        presses.last,
                        presses.count
                    );
                    return Step::Continue(intent);
                }
                if settled(cx, s, aim_now) {
                    *tries += 1;
                    *last_use = cx.now;
                    take_counts::count(take_counts::Count::TryByAim);
                    log::debug!(
                        "take: battery {battery}: try {tries} at the stand {:?} begun by its own press, the view settled on the aim at {} ms",
                        s.feet,
                        cx.now
                    );
                    return Step::Continue(intent.pressing(key::USE));
                }
                if cx.now < waits_from + SETTLE_MS {
                    return Step::Continue(intent);
                }
                take_counts::count(take_counts::Count::StandNoMeet);
                log::debug!("take: battery {battery}: no press from the stand at {:?} in {SETTLE_MS} ms: the view ray does not meet it", s.feet);
                no_press = true;
                *tries = per_stand;
            }
            // Its uses spent there: kept, and another stand.
            let eye = cx.me.eye();
            let to = aim_now - eye;
            let [fx, fz] = crate::v026g::bots::kin::forward(cx.me.yaw);
            let (sin, cos) = cx.me.pitch.sin_cos();
            let looking = Vec3::new(fx * cos, sin, fz * cos);
            let (ray_m, down, off) =
                (to.length(), (-to.y).atan2(to.x.hypot(to.z)), (looking.dot(to) / to.length().max(1e-3)).clamp(-1.0, 1.0).acos());
            failed = Some(FailedStand {
                battery,
                at,
                feet: s.feet,
                crouch: s.crouch,
                until: cx.now + FAILED_KEEP_MS,
                why: if no_press { StandFail::NoPress { ray_m, down, off } } else { StandFail::NoTake { ray_m, down, off } },
            });
            tried.push(s);
            *stand = None;
        } else if cx.now < *since + walk_ms {
            return Step::Continue(to_stand(cx, s, aim, crossing.is_some()));
        } else {
            // Not reached in time: another.
            tried.push(s);
            *stand = None;
        }
    }
    // Another stand round it.
    if tried.len() >= stands {
        return match failed {
            // Kept first; the play ends at the next step.
            Some(_) => Step::Continue(Intent {
                failed_stand: failed,
                ..Intent::stay()
            }),
            None => Step::Failed("could not take it"),
        };
    }
    let steep = matches!(
        use_from(
            cx,
            TakeStand {
                feet: me,
                crouch: true
            },
            at,
            aim,
            f32::INFINITY,
            TAKE_PITCH_MAX_RAD
        ),
        UseFrom::Steep
    );
    let through = crossing.is_some();
    let intent = match next_stand(cx, at, aim, tried, steep, &gave_up, through) {
        Some(s) => {
            *stand = Some(s);
            *since = cx.now + storey_walk_ms(cx, s.feet);
            *arrived = None;
            *tries = 0;
            *last_use = 0;
            to_stand(cx, s, aim, through)
        }
        None if steep && backing.is_none() => {
            // Wedged right over it: a step back the way it came, with no
            // line looked at (none is found from where it stands).
            *backing = Some(cx.now);
            back_off(cx, at, aim, *from)
        }
        None if failed.is_some() => Intent::stay(),
        // [take.team_memory] Every stand round it tried: the team's memory hears it (`TakeEnd::NoStandLeft`).
        None => return Step::Failed(NO_STAND_LEFT),
    };
    Step::Continue(Intent {
        failed_stand: failed,
        ..intent
    })
}

/// The next stand round a battery lying at `at`: of the ring's
/// ([`ring_stands`]) not tried this play nor given up lately, the nearest
/// in the stance not tried last, with an easy look down, on a side not
/// tried; right over the battery (`steep`), only one it walks off to in a
/// line.
fn next_stand(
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
fn to_stand(cx: &Ctx, s: TakeStand, aim: Vec3, crossing: bool) -> Intent {
    let mut intent = Intent::to(s.feet, Pace::Walk).within(AT_STAND_M * 0.5);
    if s.crouch {
        intent = intent.crouched();
    }
    straight_if_clear(cx, intent, s.feet, crossing).looking(Look::Use(aim))
}

/// The intent walked straight ([`Intent::straight`]) if `to` is within
/// [`STRAIGHT_M`] in a line the walk grid clears; on a crossing, however
/// far, in a line over the zones' floors too.
fn straight_if_clear(cx: &Ctx, intent: Intent, to: Vec3, crossing: bool) -> Intent {
    let me = cx.me.feet;
    if (crossing || me.distance_xz(to) <= STRAIGHT_M) && clear_line(cx, me, to, crossing) {
        intent.straight()
    } else {
        intent
    }
}

/// Whether a body walks from `a` to `b` in a line on allowed floors; on a
/// crossing, over the zones' floors too.
fn clear_line(cx: &Ctx, a: Vec3, b: Vec3, crossing: bool) -> bool {
    if crossing {
        cx.tactics
            .clear_line_through_zones(a, b, cx.bot.side, false)
    } else {
        cx.tactics.clear_line_for(a, b, cx.now, cx.bot.side, false)
    }
}

/// A step back off a battery the way it came ([`back_spot`]), straight
/// with no line looked at, facing the battery from that side.
fn back_off(cx: &Ctx, at: Vec3, aim: Vec3, from: Option<Vec3>) -> Intent {
    let back = back_spot(cx, at, from);
    let (dx, dz) = (at.x - back.x, at.z - back.z);
    let n = dx.hypot(dz).max(1e-3);
    let ahead = Vec3::new(at.x + dx / n, aim.y, at.z + dz / n);
    Intent::to(back, Pace::Walk)
        .within(0.1)
        .crouched()
        .straight()
        .looking(Look::Use(ahead))
}

/// [take.on_the_move] Whether the ray of the bot's view (from its eye along its yaw and pitch, the view it sent) meets the
/// box of the battery whose position is `at` within the client's use ray ([`Tactics::use_ray_m`], 1.80 m): it passes within
/// [`BATTERY_INNER_M`] of the position, enters that ball within the ray's length, and the bullet mesh has nothing in the
/// way short of it (as [`use_from`]). A battery whose centre is under the feet is the patched client's take through the
/// floor (patch 23, [`sunk_take`]): not this test.
fn view_ray_meets(cx: &Ctx, at: Vec3) -> bool {
    view_ray_meets_at(&cx.tactics.world.sight, cx.me.feet, cx.me.eye(), cx.me.yaw, cx.me.pitch, at, cx.tactics.use_ray_m)
        == RayMeets::Meets
}

/// [take.press_on_meet] The USE presses the drive made for a play's [`Intent::use_on_meet`] (`drive::press_on_meet`) since the
/// play last asked for none: the battery's position, the first and the last press's tick, and how many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UsePresses {
    pub at: Vec3,
    pub first: u32,
    pub last: u32,
    pub count: u32,
}

impl UsePresses {
    /// The presses after one at `time` at the battery lying at `at`: a press at another battery begins anew.
    pub fn pressed(before: Option<Self>, at: Vec3, time: u32) -> Self {
        match before {
            Some(p) if p.at_battery(at) => Self { last: time, count: p.count + 1, ..p },
            _ => Self { at, first: time, last: time, count: 1 },
        }
    }

    /// Whether they were made at the battery lying at `at`.
    pub fn at_battery(&self, at: Vec3) -> bool {
        (self.at - at).length() < 0.01
    }
}

/// The drive's presses at the battery lying at `at` ([`UsePresses`]), if any.
fn presses_at(cx: &Ctx, at: Vec3) -> Option<UsePresses> {
    cx.bot.use_pressed.filter(|p| p.at_battery(at))
}

/// [take.on_the_move] What a view ray did at a battery's inner ball ([`view_ray_meets_at`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::v026g::bots) enum RayMeets {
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
pub(in crate::v026g::bots) fn view_ray_meets_at(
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
fn coast_m(cx: &Ctx) -> f32 {
    use crate::v026g::bots::kin;
    let speed = cx.me.velocity[0].hypot(cx.me.velocity[1]);
    let k = &cx.tuning.kin;
    let mut blend = kin::Blend::at([speed, 0.0]);
    (0..=k.blend_ticks).map(|_| blend.tick([0.0, 0.0], k.blend_ticks)[0] * kin::TICK_S).sum::<f32>() + speed * kin::TICK_S
}

/// [take.on_the_move, F7] The nearest across from a battery on the floor at `at` a body standing at `feet` still has its
/// standing eye's look down at the battery within the first press's pitch limit ([`take_pitch_limits`]); at least 0.25 m.
fn upright_nearest_m(cx: &Ctx, feet: Vec3, at: Vec3) -> f32 {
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
pub(in crate::v026g::bots) fn meet_aim(eye: Vec3, at: Vec3, ray_m: f32) -> Vec3 {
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

/// [take.on_the_move, F7] Whether a fetch of a battery lying at `at`, its take standing at `stand`, walks its last stretch
/// with the take's look and press on the move ([`meet_aim`], [`Intent::use_on_meet`]): `take.on_the_move` on, a battery
/// the take walks in to upright ([`approach`]: not one under the feet, the patched client's take through the floor), not in
/// an enemy's sight ([`take_threat`], [`ThreatBy::Sight`]: the fight first, as the take's own step has it), and the eye
/// within a look's lead of the meet: at its ground speed it would come within the meet's distance across ([`meet_aim`])
/// before the next think (`think.think_ms`'s longest) and the view's turn onto the lead ([`look_turn_s`]) are over. Before:
/// the fetch's view looked along the way till the take's step at `reach_m` (1.5 m across), and the use look took the view
/// only within `drive::USE_LOOK_M` (2.5 m) of the eye, a think late: at the walk's 3.5 m/s the eye passed the meet with the
/// view 0.25-0.3 rad short of the look down (the full-loop test's trace, `f7_run`).
fn meets_from_fetch(cx: &Ctx, at: Vec3, stand: Vec3) -> bool {
    if stand.y >= at.y + SUNK_MIN_M
        || at.y < cx.me.feet.y
        || matches!(take_threat(cx, at), Some(TakeThreat { by: ThreatBy::Sight, .. }))
    {
        return false;
    }
    let eye = cx.me.eye();
    let lead = meet_aim(eye, at, cx.tactics.use_ray_m);
    let across = eye.distance_xz(at);
    let meet = eye.distance_xz(lead).min(across);
    // At least the walk's forward speed (`Kinematics::walk`): a body slowing from a sprint to this stretch's walk would
    // shrink the window about as fast as it closes the distance, and the look would come and go.
    let speed = cx.me.velocity[0].hypot(cx.me.velocity[1]).max(cx.tuning.kin.walk[0]);
    let think_s = cx.tuning.think.think_ms.1 as f32 / 1000.0;
    across - meet <= speed * (think_s + look_turn_s(cx, eye, lead))
}

/// [take.on_the_move, F7] How long the motor's view takes from a level view along the bearing (the walk's own look, along its
/// way) onto the look at `p` from `eye`, to within the battery's inner ball seen from the reach's edge ([`BATTERY_INNER_M`]
/// over the use ray less it), s: the motor eases the remaining angle at `left / turn_time_s` (`motor::Motor::turn_fed`,
/// `Feel::turn_time_s`), an exponential with that time constant, so `turn_time_s ln(angle / tolerance)`. From the level view,
/// not the view now: read from the view now, the time fell to nothing once the view was on the lead, the window shut, the
/// fetch let the look go for a think and took it up again too late (the full-loop test at a sprint's 5 m/s, 2026-11-19).
fn look_turn_s(cx: &Ctx, eye: Vec3, p: Vec3) -> f32 {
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
fn approach(cx: &Ctx, at: Vec3, crossing: bool) -> Option<Intent> {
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
fn settled(cx: &Ctx, stand: TakeStand, aim: Vec3) -> bool {
    cx.me.crouched() == stand.crouch && aimed_at(cx, aim)
}

/// Whether the bot's view is on `aim` within [`SETTLED_RAD`]. The look the view can have ends at its stops: 1 rad either
/// way with `take.pitch` fixed (the old reading); by the view's scale, the scale's stops (the client's: 67.48 degrees down,
/// 60 up). Without it a stand the view-scale limits allow, needing a look down past 1 rad, was never called aimed (the view
/// turns there, `drive.rs` aims unclamped), so its use waited out `SETTLE_MS` each time (A281).
pub(super) fn aimed_at(cx: &Ctx, aim: Vec3) -> bool {
    use crate::v026g::bots::kin::{wrap, yaw_of};
    use crate::v026g::bots::pitch::Pitch;
    let eye = cx.me.eye();
    let (dx, dz) = (aim.x - eye.x, aim.z - eye.z);
    let yaw = yaw_of([dx, dz]);
    let (down, up) = (Pitch::new(-1.0).elevation(), Pitch::new(1.0).elevation());
    let pitch = (aim.y - eye.y).atan2(dx.hypot(dz)).clamp(down, up);
    wrap(cx.me.yaw - yaw).abs() < SETTLED_RAD && (cx.me.pitch - pitch).abs() < SETTLED_RAD
}

#[cfg(test)]
mod tests;
