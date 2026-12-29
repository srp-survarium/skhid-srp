//! The look that puts a trap down: how steep it is ([`press_look`]), where the trap then lands ([`landing`], [`client_landing`]), and
//! whether a press at this tick is right ([`aim_of`]).

use mapdata::Vec3;

use super::super::{Bot, kin};
use super::super::match_spawns::MatchSpawns;
use super::super::trap_clear::off_route_m;
use super::super::tuning::{PressClear, TrapTuning};
use super::super::view::PlaceView;
use super::habit::{Aim, Press, State, Why};
use super::keep_off::TRIGGER_M;
use super::plan::{is_staying, route_ahead};
use super::spot::{AVOID_M, may_lie_at_a_solo_point};

/// How far the view looks down, radians, positive (the habit's own sign: the bots' view pitch is negative looking down,
/// [`Down::of_view`] and [`Down::view`] are the only conversions).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(crate) struct Down(pub(crate) f32);

impl Down {
    /// From the view's pitch (up positive, a look down is negative).
    pub(super) fn of_view(pitch: f32) -> Self {
        Self(-pitch)
    }

    /// The view's pitch.
    pub(super) fn view(self) -> f32 {
        -self.0
    }
}

/// The steepest look down (`body::MAX_PITCH`).
pub(super) const STEEPEST: Down = Down(1.0);

/// The steepest look down, radians (`body::MAX_PITCH`).
#[cfg(test)]
pub(crate) const LOOK_DOWN: f32 = STEEPEST.0;

/// The press is made this near the pitch the look aims for, radians: at the
/// steepest look, 1.0 - 0.04 = 0.96, where the head ray met the floor within
/// 2.0 m from the (guessed) standing eye. Both sides: a view still
/// slewing past the aim is let go of a tick later, steeper, and lands nearer.
pub(super) const PRESS_SLACK: f32 = 0.04;

/// The least of the head ray's 2.0 m left over, metres: a pose that changes
/// between the plan and the press (the crouched eye rises 0.1 m when the body
/// moves) must still meet the floor.
pub(super) const RAY_MARGIN_M: f32 = 0.1;

/// The landing the look aims for lies this far past the least the tuning asks
/// of it, metres, so that the sway of a walking body does not undo it.
const LANDING_MARGIN_M: f32 = 0.1;

/// From the press tick to the tick that lets go of the key, seconds: the key is down one input and up the next
/// (50 ms ticks, the body two inputs on from the bot's reckoning).
pub(super) const RELEASE_LEAD_S: f32 = 0.1;

/// The head ray that puts a trap down is this long, metres (PROVEN: 2.0 m
/// from the head along the view, `try_to_place_trap` 0x305EA0).
pub(crate) const PLACE_RAY_M: f32 = 2.0;

/// The unit vector of a yaw on the ground.
pub(super) fn dir(yaw: f32) -> [f32; 2] {
    kin::forward(yaw)
}

/// Where a trap let go of lands: the client puts it where the head ray of
/// the frame the key came up meets the floor (`floor_y`, the level of the
/// spot the habit planned), [`PLACE_RAY_M`] at most. The habit looks down
/// and presses while the bot goes on walking (about 0.6 s), so this is
/// not the planned spot; `None` where the ray is too short to reach the
/// floor (nothing is put down).
pub(crate) fn landing(eye: Vec3, yaw: f32, pitch: f32, floor_y: f32) -> Option<Vec3> {
    let down = -pitch.sin();
    let rise = eye.y - floor_y;
    if down <= 1e-3 || rise <= 0.0 {
        return None;
    }
    let length = rise / down;
    if length > PLACE_RAY_M {
        return None;
    }
    let run = length * pitch.cos();
    let d = dir(yaw);
    Some(Vec3::new(eye.x + d[0] * run, floor_y, eye.z + d[1] * run))
}

/// [A324] The client's ground for a trap: flat at least this (normal.y, cos 30 deg; `bear_traps.md`, PROVEN).
const PLACE_FLAT_Y: f32 = 0.866;

/// [A324] A trap is not placed on an armed trap's sensor: within [`TRIGGER_M`] on the ground and this high (PROVEN).
const SENSOR_TOP_M: f32 = 0.22;

/// [A324] Where a trap let go of from `eye` with the view `yaw`, `pitch` lies by the client's rule (`TrapRelease::Client`):
/// the head ray meets `mesh` within [`PLACE_RAY_M`], on ground flat to [`PLACE_FLAT_Y`], not on the sensor of a trap at
/// `traps`; else why the client places nothing. `mesh` is the map's walker mesh (`Tactics::trap_mesh`): the client's ray
/// meets the walker's objects, not the bullet-only ones (0x3064B6). The ray starts at the head transform the bullet leaves
/// along (`base_player+0x44C`: its place +0x47C, its forward +0x46C, 0x306401..0x306417), which `eye` and `pitch` model
/// (`view::eye_height`, `pitch::PitchScale::Client`).
pub(crate) fn client_landing(mesh: &mapdata::RayTree, eye: Vec3, yaw: f32, pitch: f32, traps: &[Vec3]) -> Result<Vec3, Why> {
    let d = dir(yaw);
    let ray = Vec3::new(d[0] * pitch.cos(), pitch.sin(), d[1] * pitch.cos());
    let hit = mesh.ray_hit(eye, ray, PLACE_RAY_M).ok_or(Why::NoFloor)?;
    if hit.normal.y < PLACE_FLAT_Y {
        return Err(Why::Slope);
    }
    let at = eye + ray * hit.t;
    if traps.iter().any(|trap| trap.distance_xz(at) <= TRIGGER_M && (at.y - trap.y).abs() <= SENSOR_TOP_M) {
        return Err(Why::OnTrap);
    }
    Ok(at)
}

/// [fix-team trap pose] How far ahead of the feet, along the view's yaw, the client's trap ray starts, metres, by the view's
/// pitch in the game's unit from -1 (the steepest look down) to 0 (level), a row every 0.1, standing and crouched. The ray
/// starts at the head transform the bullet leaves along (`base_player+0x47C`, the `Item` bone times the body, 0x3063E0 ->
/// 0x2DA4B0), not over the feet. The rows are the stock look clip posed by the pose port (`hbpose.py`, the rifle's
/// `on_site_idle` + `on_site_idle_look`, as `pitch.rs`'s curve): at the stop 0.159 m standing, where the worlds measure the
/// eye 0.135-0.17 m ahead of the feet at battery uses (`using_the_world.md`), PROVEN there; between, the clip's own pose.
const ITEM_AHEAD_STANDING_M: [f32; 11] = [0.159, 0.153, 0.143, 0.131, 0.114, 0.095, 0.072, 0.046, 0.017, -0.014, -0.048];

const ITEM_AHEAD_CROUCHED_M: [f32; 11] = [0.117, 0.108, 0.098, 0.086, 0.073, 0.057, 0.039, 0.020, -0.001, -0.025, -0.050];

/// [fix-team trap pose] [`ITEM_AHEAD_STANDING_M`] / [`ITEM_AHEAD_CROUCHED_M`] at the view `view_pitch` (an elevation,
/// radians, up positive; the client's unit by `PitchScale::Client`), straight between the rows; a look up as level.
pub(super) fn item_ahead_m(crouched: bool, view_pitch: f32) -> f32 {
    let rows = if crouched { &ITEM_AHEAD_CROUCHED_M } else { &ITEM_AHEAD_STANDING_M };
    let units = super::super::pitch::Pitch::of_elevation(view_pitch).units().clamp(-1.0, 0.0);
    let at = (units + 1.0) * 10.0;
    let i = (at.floor() as usize).min(rows.len() - 2);
    let f = at - i as f32;
    rows[i] + (rows[i + 1] - rows[i]) * f
}

/// [fix-team trap pose] Where the client's trap ray starts for a body at `feet` with the view `yaw`, `view_pitch` (an
/// elevation, up positive), crouched or standing, at `speed`: [`item_ahead_m`] ahead of the feet along the yaw, at the eye's
/// height (`view::eye_height`, measured within sd 0.03 m).
pub(super) fn item_eye(feet: Vec3, yaw: f32, crouched: bool, speed: f32, view_pitch: f32) -> Vec3 {
    let d = dir(yaw);
    let ahead = item_ahead_m(crouched, view_pitch);
    feet + Vec3::new(d[0] * ahead, super::super::view::eye_height(crouched, speed, view_pitch), d[1] * ahead)
}

/// The eye a body at `feet` has with the view `yaw`, `view_pitch` (up positive), crouched or standing ([`item_eye`]), the
/// crouched one at the height of holding still (`view::eye_height`): the lower, so a trap lands at least as far as counted on.
pub(super) fn eye_for(feet: Vec3, yaw: f32, crouched: bool, view_pitch: f32) -> Vec3 {
    item_eye(feet, yaw, crouched, 0.0, view_pitch)
}

/// [fix-team trap pose] How far the body's own reckoned feet may be off the client's at a press, metres, along the view: the
/// press holds only where the landing holds from the feet moved this far back and forth. The reckoning's error a walker has
/// about a second after a world is a median 0.20 m, p90 0.45 m (`fact-own-eye` cause 2, PROVEN live); 0.25 m is that median
/// and a margin, a design value.
const FEET_ERROR_M: f32 = 0.25;

/// The point to look at for a yaw: along it and down at `pitch`, as far as the head ray goes.
pub(super) fn look_point(eye: Vec3, yaw: f32, pitch: f32) -> Vec3 {
    let d = dir(yaw);
    let (run, rise) = (pitch.cos() * PLACE_RAY_M, pitch.sin() * PLACE_RAY_M);
    Vec3::new(eye.x + d[0] * run, eye.y - rise, eye.z + d[1] * run)
}

/// How a pose looks down at the floor: the steepness, and where the head ray then meets the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PressLook {
    pub(crate) pitch: Down,
    /// Along the ground from the feet, metres.
    pub(super) run_m: f32,
}

/// The steepest look from the pose (`crouched`) whose head ray meets a floor `drop_m` below the feet (negative: above)
/// at least `run_m` from them, leaving [`RAY_MARGIN_M`] of the ray's 2.0 m; none if no look of the body does (the ray is
/// then too short to meet the floor). The eye falls as the view goes down (`view::eye_height`), so the same pitch
/// lands nearer for a crouched body: 0.55 m crouched and still, 0.85 m standing, at 1.0 rad on a level floor.
pub(crate) fn press_look(crouched: bool, run_m: f32, drop_m: f32) -> Option<PressLook> {
    const STEP: f32 = 0.01;
    let mut down = STEEPEST.0;
    while down > 0.2 {
        let rise = super::super::view::eye_height(crouched, 0.0, -down) + drop_m;
        if rise < 0.05 {
            return None;
        }
        if rise / down.sin() > PLACE_RAY_M - RAY_MARGIN_M {
            return None;
        }
        let run = rise / down.tan();
        if run >= run_m {
            return Some(PressLook {
                pitch: Down(down),
                run_m: run,
            });
        }
        down -= STEP;
    }
    None
}

/// The distance the look aims the landing at: `reach_m` or the landing the tuning asks, with the margin.
pub(crate) fn wanted_m(t: &TrapTuning, min_m: f32) -> f32 {
    t.reach_m.max(min_m + LANDING_MARGIN_M)
}

/// Whether `t`'s landing rule can be met from both poses on a level floor: some look reaches the distance it aims at.
/// Always so with the rule off.
pub(crate) fn press_reachable(t: &TrapTuning) -> bool {
    let wanted = wanted_m(t, t.press_landing_m);
    [false, true].iter().all(|&crouched| press_look(crouched, wanted, 0.0).is_some())
}

/// Whether a trap let go of at `landing` (what [`landing`] predicts from the pose at the release) is where `t` wants
/// it: at least `press_landing_m` from the feet, and, unless the bot stays, off its own route ahead by the lateral rule
/// (`ahead` is read only then). Always `Ready` with `press_landing_m` off.
pub(super) fn press_of(
    t: &TrapTuning,
    landing: Option<Vec3>,
    feet: Vec3,
    staying: bool,
    ahead: impl FnOnce() -> Vec<Vec3>,
) -> Press {
    let min_m = t.press_landing_m;
    let Some(at) = landing else {
        return Press::Wait(Why::NoFloor);
    };
    if at.distance_xz(feet) < min_m {
        return Press::Wait(Why::TooNear);
    }
    if !staying && off_route_m(&ahead(), at) < t.lateral_m.max(AVOID_M) - 1e-3 {
        return Press::Wait(Why::OnRoute);
    }
    Press::Ready
}

/// What the habit waits for this tick: the steepness of the look and whether a press would land right, from the
/// pose the bot has (it may have changed since the plan: the walk, a crouch). Worked out only while looking and
/// pressing; with `press_landing_m` off always the steepest look and no condition.
pub(super) fn aim_of(bot: &Bot, me: &PlaceView, crouched: bool, t: &TrapTuning, mesh: Option<&mapdata::RayTree>, spawns: &MatchSpawns) -> Aim {
    let wanted = wanted_m(t, t.press_landing_m);
    match bot.features.traps.habit.state() {
        State::Looking { spot, .. } => {
            // The look for the spot's own floor: a ramp or a stair changes how far the ray reaches.
            let Some(look) = press_look(crouched, wanted, me.feet.y - spot.y) else {
                return Aim::NoLook;
            };
            let staying = is_staying(bot, me);
            // The release is two inputs on: the feet there, the view at most the slack steeper than now.
            let lead = Vec3::new(me.velocity[0] * RELEASE_LEAD_S, 0.0, me.velocity[1] * RELEASE_LEAD_S);
            let feet = me.feet + lead;
            let view = (me.pitch - PRESS_SLACK).max(-STEEPEST.0);
            let eye = eye_for(feet, me.yaw, crouched, view);
            // [A324] Where the client puts it, or why it puts nothing there.
            let landed = match mesh {
                Some(mesh) => {
                    let discs = bot.features.traps.field.discs();
                    // [fix-team trap pose] It holds from the feet [`FEET_ERROR_M`] back and forth along the view too: the
                    // reckoned feet are that far off the client's (the landing promised is the middle one's).
                    let d = dir(me.yaw);
                    let off = |m: f32| eye_for(feet + Vec3::new(d[0] * m, 0.0, d[1] * m), me.yaw, crouched, view);
                    client_landing(mesh, eye, me.yaw, view, discs).and_then(|at| {
                        client_landing(mesh, off(-FEET_ERROR_M), me.yaw, view, discs)?;
                        client_landing(mesh, off(FEET_ERROR_M), me.yaw, view, discs)?;
                        Ok(at)
                    })
                }
                None => landing(eye, me.yaw, view, spot.y).ok_or(Why::NoFloor),
            };
            let press = match landed {
                Ok(at) => press_of(t, Some(at), feet, staying, || route_ahead(bot, me, t).0),
                Err(why) => Press::Wait(why),
            };
            let landed = landed.ok();
            // [A324] Nor on its own way: the client's trap is armed at once and takes its placer's foot (`traps.press_clear`).
            let press = match (press, landed) {
                (Press::Ready, Some(at))
                    if !clears_own_path(Some(t.press_clear), me.feet, me.velocity, at, || {
                        if staying { Vec::new() } else { route_ahead(bot, me, t).0 }
                    }) =>
                {
                    Press::Wait(Why::OnRoute)
                }
                (Press::Ready, Some(at)) if may_lie_at_a_solo_point(spawns, at) => Press::Wait(Why::AtSpawn),
                (press, _) => press,
            };
            Aim::Look {
                pitch: look.pitch,
                press,
            }
        }
        State::Down { spot, .. } => {
            // Held through the release: the same look.
            let pitch = press_look(crouched, wanted, me.feet.y - spot.y).map_or(STEEPEST, |look| look.pitch);
            Aim::Look {
                pitch,
                press: Press::Ready,
            }
        }
        _ => Aim::NoLook,
    }
}

/// [A324] Whether a trap at `at` lies clear of the body's own way at the press (`TrapTuning::press_clear`): the straight line of
/// its velocity over `sweep_s`, and the route it walks (`route`: its points ahead, a metre apart, from its progress; empty for a
/// bot that stays) for as far as it gets in that time, by `clear_m`. A walker turning with its route took its own trap 0.9 s after
/// a press 1.21 m clear of its straight line (the A324 by-side check). Always with the switch off.
pub(super) fn clears_own_path(clear: Option<PressClear>, feet: Vec3, velocity: [f32; 2], at: Vec3, route: impl FnOnce() -> Vec<Vec3>) -> bool {
    let Some(c) = clear else {
        return true;
    };
    if swept_m(feet, velocity, c.sweep_s, at) < c.clear_m {
        return false;
    }
    let reach_m = velocity[0].hypot(velocity[1]) * c.sweep_s;
    if reach_m <= 0.0 {
        return true;
    }
    // The feet, then the route's points within the reach (and the one past it): the stretch the legs take next.
    let way: Vec<Vec3> = std::iter::once(feet).chain(route().into_iter().take(reach_m.ceil() as usize + 2)).collect();
    off_route_m(&way, at) >= c.clear_m
}

/// [A292 S4a] How near `at` comes to the body's own path over the next `sweep_s` (its feet moved by its velocity), metres on
/// the ground.
pub(super) fn swept_m(feet: Vec3, velocity: [f32; 2], sweep_s: f32, at: Vec3) -> f32 {
    let end = Vec3::new(feet.x + velocity[0] * sweep_s, feet.y, feet.z + velocity[1] * sweep_s);
    off_route_m(&[feet, end], at)
}
