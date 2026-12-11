//! [A364 C2 rows 11/12] A forward jump as the 0.26g client drives the controller, step by step from the press to the ground
//! steps after the landing: the walk vector (the jump clip's root motion), the air control and the calls `base_player::jump`
//! 0x2D7920 / `end_jump` 0x7F050 make on [`Controller`]. A port of the exactness rig's jump driver
//! (`private/grid/rig/mapflights/src/driver.rs`; each rule's source is in its `notes-link-walk.md`), for the forward jumps a
//! bot presses: the short jump (`on_site` and `on_site_fwd` blended) and the sprint jump (`sprint/sprint_from_left_leg`,
//! `sprint/sprint_from_right_leg`). The one flyer of the grid's jump checks.
//!
//! In short (step n = the step ending n x 50 ms after the press's input, n = 0 the press's own step):
//!
//! - n = 0: the walk is the gait the body had, cut to the walk cap (the selector is in the jump state already).
//! - Short jump: the clips start at the press; the 0.1 s transition (`short_jump_transition_time`) blends the jump in from
//!   the gait, weight 0.5 at n = 1 and 1 from n = 2. The jump is `on_site` at w and `on_site_fwd` at 1 - w,
//!   w = 1 - min(max(1, v) / 4.0, 0.99) (0x337280; 4.0 the forward row of `jump_on_site_landing`). The clip frame at step
//!   n's end is 1.5 n. `jump()` before n = 4; air n = 4..15; `end_jump()` before n = 16, the first ground step.
//! - Sprint jump: n = 1..5 on the floor at the walk cap along the clip's way; `jump()` before n = 6, whose step ends at the
//!   clip frame `first_air_frame` (6.57-7.44 by the prepare's phase), 1.5 frames a step on; air n = 6..17; `end_jump()`
//!   before n = 18.
//! - In the air the walk is the clip's, uncapped, with its rise; on the floor the horizontal walk is cut to the cap
//!   (0x2D9060). The air control is the keys' direction at `air_control_speed` 1.0 m/s, none for forward alone in a
//!   sprint jump. The crouch is held as it was (the selector's jump state); the sprint flag is down from the press.
//! - The air branch never steps up (0x7BF26: the jump branch has no `step_up`; 0.0000 m over the clip in 2,245 flights):
//!   a top higher than the clip's apex is got onto only when the capsule's round bottom comes to rest on its edge as the
//!   clip comes down and the ground steps after `end_jump` climb the rest (`notes-mapflights.md` §2 C).
use crate::controller::jump_clips::{self, ClipKeys};
use crate::controller::tick::{Controller, CrouchInput, Settings, TickInput};
use crate::controller::Collision;
use crate::math::Vec3;

/// A step, seconds (the game's physics step).
pub const DT: f32 = 0.05;
/// `air_control_speed` (player+304h, `default.player`: 1.0), m/s.
pub const AIR_CONTROL_MS: f32 = 1.0;
/// The short jump's first air step and its landing step (PROVEN, `notes-link-walk.md` §2).
const SHORT_TAKEOFF_N: u32 = 4;
const SHORT_LANDING_N: u32 = 16;
/// The sprint jump's (the same).
const SPRINT_TAKEOFF_N: u32 = 6;
pub const SPRINT_LANDING_N: u32 = 18;
/// Clip frames a step (30 a second, 50 ms).
const FRAMES_PER_STEP: f64 = 1.5;
/// `jump_on_site_landing` for the forward short jump (the loader's table order, read by index: 0x337280).
const FORWARD_LANDING_S: f32 = 4.0;
/// The walk cap of a body that does not sprint, m/s (`max_speed` 3.71 x the kit's factor 1, rev 76+).
pub const WALK_CAP_MS: f32 = 3.71;

/// [A385] A flight's body and world: the body's own walk cap (`base_player::max_speed` 0x2DC010: the stance's base speed through
/// the kit's movement modifiers, x `long_jump_speed_factor` 1.0, exactness 2026-11-14) and the world's height off the map's, as a
/// lift of the body at its first air step (`dy` m: the top `dy` lower against the arc; a model of a world 1-2 cm off, not a
/// client rule).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// The walk cap, m/s.
    pub cap: f32,
    /// The lift at the first air step, m.
    pub dy: f32,
}

impl Flight {
    /// The grid's body: the kit factor 1, the map's world.
    pub const CLIENT: Self = Self { cap: WALK_CAP_MS, dy: 0.0 };

    /// The sprint at this walk cap: [`SPRINT_MS`] scaled by the same kit factor.
    pub fn sprint_ms(self) -> f32 {
        SPRINT_MS * self.cap / WALK_CAP_MS
    }
}

/// The run cycle's leg a sprint jump starts from (the selector's +50h): its clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Leg {
    Left,
    Right,
}

/// The forward jump the client plays for a press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    /// The short jump from a walk at `speed` m/s (the body's horizontal speed at the press, `m_linear_horizontal_speed`).
    Walk { speed: f32 },
    /// The sprint jump from a sprint at `speed` m/s, off `leg`, its first air step ending at the clip frame
    /// `first_air_frame` (the prepare's phase, 6.57-7.44).
    Sprint { speed: f32, leg: Leg, first_air_frame: f32 },
}

impl Press {
    fn speed(self) -> f32 {
        match self {
            Self::Walk { speed } | Self::Sprint { speed, .. } => speed,
        }
    }

    fn takeoff_n(self) -> u32 {
        match self {
            Self::Walk { .. } => SHORT_TAKEOFF_N,
            Self::Sprint { .. } => SPRINT_TAKEOFF_N,
        }
    }

    /// The step before which `end_jump` is called: the first ground step.
    pub fn landing_n(self) -> u32 {
        match self {
            Self::Walk { .. } => SHORT_LANDING_N,
            Self::Sprint { .. } => SPRINT_LANDING_N,
        }
    }
}

/// One channel of a clip, evaluated as a clamped cubic B-spline over its knots (`clip_table.py`'s `curve`, the exe's loader's
/// layout): the keys with a value are control points, the last knot repeated four times closes it.
fn channel(keys: &[(u32, u32)], t: f64) -> f64 {
    let end = f64::from(f32::from_bits(keys[keys.len() - 1].0));
    let points: Vec<(f64, f64)> = keys
        .iter()
        .map(|&(k, v)| (f64::from(f32::from_bits(k)), f64::from(f32::from_bits(v))))
        .filter(|&(_, v)| v > -1e8)
        .collect();
    let n = points.len();
    let mut knots: Vec<f64> = points.iter().map(|&(k, _)| k).collect();
    knots.extend([end; 4]);
    let t = t.clamp(0.0, end - 1e-6);
    let k = (3..n).filter(|&i| knots[i] <= t).max().unwrap_or(3);
    let mut d: [f64; 4] = std::array::from_fn(|j| points[j + k - 3].1);
    for r in 1..4 {
        for j in (r..4).rev() {
            let i = j + k - 3;
            let den = knots[i + 4 - r] - knots[i];
            let a = if den == 0.0 { 0.0 } else { (t - knots[i]) / den };
            d[j] = (1.0 - a) * d[j - 1] + a * d[j];
        }
    }
    d[3]
}

/// A clip's root at `frame`: [rise, ahead, side] from the clip's start, m.
///
/// [builder cuts 2] With [`prefix_cuts`] a root worked out on this thread is kept and given again for the same clip and frame,
/// bit for bit: it is a function of the clip's keys and the frame alone ([`channel`]), and the flights ask for the same few
/// frames at every step (1.5 a step from the press, or from one of the sprint's first air frames).
fn root(clip: &'static ClipKeys, frame: f64) -> [f64; 3] {
    if !prefix_cuts() || prefix_off() {
        return root_of(clip, frame);
    }
    let key = (std::ptr::from_ref(clip) as usize, frame.to_bits());
    if let Some(kept) = ROOTS.with(|r| r.borrow().get(&key).copied()) {
        return kept;
    }
    let root = root_of(clip, frame);
    ROOTS.with(|r| {
        let mut r = r.borrow_mut();
        if r.len() >= ROOTS_MAX {
            r.clear();
        }
        r.insert(key, root);
    });
    root
}

/// [`root`], worked out.
fn root_of(clip: &ClipKeys, frame: f64) -> [f64; 3] {
    [channel(clip.rise, frame), channel(clip.ahead, frame), channel(clip.side, frame)]
}

/// [builder cuts 2] The most roots [`ROOTS`] keeps on a thread before it starts again (a build asks for a few hundred).
const ROOTS_MAX: usize = 1 << 12;

thread_local! {
    /// [builder cuts 2] The clips' roots worked out on this thread ([`root`]), by the clip's place in the program and the
    /// frame's bits.
    static ROOTS: std::cell::RefCell<std::collections::HashMap<(usize, u64), [f64; 3]>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The jump's clips and their weights for a press.
#[derive(Clone, Copy)]
struct Driver {
    press: Press,
    /// Short: `on_site` at `w`, `on_site_fwd` at 1 - w. Sprint: the leg's clip alone (`w` 0).
    a: &'static ClipKeys,
    b: &'static ClipKeys,
    w: f64,
    flight: Flight,
}

impl Driver {
    fn new(press: Press, flight: Flight) -> Self {
        match press {
            Press::Walk { speed } => {
                let w = 1.0 - f64::from((speed.max(1.0) / FORWARD_LANDING_S).min(0.99));
                Self { press, a: &jump_clips::ON_SITE, b: &jump_clips::ON_SITE_FWD, w, flight }
            }
            Press::Sprint { leg, .. } => {
                let clip = match leg {
                    Leg::Left => &jump_clips::SPRINT_FROM_LEFT_LEG,
                    Leg::Right => &jump_clips::SPRINT_FROM_RIGHT_LEG,
                };
                Self { press, a: clip, b: clip, w: 0.0, flight }
            }
        }
    }

    fn mix(&self, frame: f64) -> [f64; 3] {
        let (a, b) = (root(self.a, frame), root(self.b, frame));
        let w = self.w;
        std::array::from_fn(|i| w * a[i] + (1.0 - w) * b[i])
    }

    fn delta(&self, f0: f64, f1: f64) -> [f64; 3] {
        let (a, b) = (self.mix(f0), self.mix(f1));
        std::array::from_fn(|i| b[i] - a[i])
    }

    fn in_air(&self, n: u32) -> bool {
        (self.press.takeoff_n()..self.press.landing_n()).contains(&n)
    }

    /// Step n's root motion in the body's frame: (ahead, side, rise), m. The gait is a steady walk ahead at the press's
    /// speed, cut to its own size or the walk cap's, whichever is larger (the rig's `gait` with no ramp).
    fn motion(&self, n: u32) -> (f32, f32, f32) {
        let fr = FRAMES_PER_STEP;
        let gait = self.press.speed() * DT;
        match self.press {
            _ if n == 0 => (gait, 0.0, 0.0),
            Press::Walk { .. } => {
                let u = (f64::from(n) * 0.5).min(1.0);
                let d = self.delta(fr * f64::from(n - 1), fr * f64::from(n));
                ((u * d[1] + (1.0 - u) * f64::from(gait)) as f32, (u * d[2]) as f32, (u * d[0]) as f32)
            }
            Press::Sprint { first_air_frame, .. } => {
                if self.in_air(n) {
                    let f1 = f64::from(first_air_frame) + fr * f64::from(n - SPRINT_TAKEOFF_N);
                    let d = self.delta(f1 - fr, f1);
                    (d[1] as f32, d[2] as f32, d[0] as f32)
                } else {
                    // On the floor the prepare's and the clip's travel are over the cap: the cap along the clip's way.
                    let r = self.mix(24.0);
                    let l = (r[1] * r[1] + r[2] * r[2]).sqrt();
                    let c = f64::from(self.flight.cap * DT);
                    ((r[1] / l * c) as f32, (r[2] / l * c) as f32, 0.0)
                }
            }
        }
    }

    /// Step n's input, the body heading `(fx, fz)` (unit, flat), with the air control `control` in the body's frame (ahead, right),
    /// m/s, taken only in the air.
    fn input(&self, n: u32, heading: (f32, f32), control: (f32, f32)) -> TickInput {
        let (ahead, side, mut rise) = self.motion(n);
        if n == self.press.takeoff_n() {
            rise += self.flight.dy;
        }
        // (ahead, right) in the body's frame to the map's (x, z): right = (fz, -fx).
        let (fx, fz) = heading;
        let (mut wx, mut wz) = (ahead * fx + side * fz, ahead * fz - side * fx);
        let air = self.in_air(n);
        if !air {
            // 0x2D9060: the horizontal walk cut to `max_speed` x the step when the controller is not in a jump.
            let cap = self.flight.cap * DT;
            let l = (wx * wx + wz * wz).sqrt();
            if l >= cap && l > 0.0 {
                wx *= cap / l;
                wz *= cap / l;
            }
        }
        // The keys' air control in the air, (ahead, right) to the map's frame.
        let air_control = if air { Vec3::new(fx * control.0 + fz * control.1, 0.0, fz * control.0 - fx * control.1) } else { Vec3::ZERO };
        TickInput { walk: Vec3::new(wx, rise, wz), air_control, crouch: CrouchInput::Held { key: false }, sprinting: false }
    }
}

/// One step of a flight, for the reader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightStep {
    /// The jump's step (0 the press's), or the landing step + m for the m-th ground step after it.
    pub n: u32,
    pub feet: Vec3,
    pub in_jump: bool,
    /// The client's own "on the ground" after the step (`on_ground` 0x7EF90, the game's "can jump": standing, under 4 m/s
    /// vertical, on a walkable contact; [`Controller::on_ground`]).
    pub on_ground: bool,
}

/// [A385] How high over the press point's height a run-up's body is put before it comes down (the client's body's rest, [`played_run_up`]): the ground at the
/// run-up's start may be lower than the take-off (a sloped approach), and a body put at the take-off's height there would run
/// in the air (owner-5 `a385-lost-links-client-truth.md` §2.1: Mamayev Kurgan R94, a walking press at 1.0 m pressed with the
/// feet at 28.34 over ground at 28.01). The same height as owner-5's `start_real`.
const RUN_UP_DROP_M: f32 = 0.6;

/// The keys of a flight ([`fly`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    /// The forward key held in the air (the air control); else no direction key.
    pub air_forward: bool,
    /// The forward key held after the landing; else let go.
    pub held_after: bool,
}

impl Keys {
    /// A bot's: the forward key held throughout (the motor walks the route on).
    pub const BOT: Self = Self { air_forward: true, held_after: true };
}

/// A body `c` on the floor jumps forward along `heading` (flat, unit) with `press` and `keys`: the jump's steps to the landing
/// step, then `ground_steps` walk steps ahead (the rig's `jump_run`): with the key held a short jump's walk goes back up from
/// the clip's last travel to the walk cap over 6 steps and a sprint jump's is at the cap; let go, the last travel runs down
/// to nothing over 6 steps. Each step's feet, the press's step first. The body is left where the flight left it.
#[cfg(test)]
fn fly(world: &Collision, s: &Settings, c: &mut Controller, heading: (f32, f32), press: Press, keys: Keys, ground_steps: u32) -> Vec<FlightStep> {
    fly_as(world, s, c, heading, press, keys, ground_steps, Flight::CLIENT, None)
}

/// [`fly`] for the body and world `flight` ([`Flight`]).
#[allow(clippy::too_many_arguments)]
fn fly_as(
    world: &Collision,
    s: &Settings,
    c: &mut Controller,
    heading: (f32, f32),
    press: Press,
    keys: Keys,
    ground_steps: u32,
    flight: Flight,
    start: Option<Start>,
) -> Vec<FlightStep> {
    let cap = flight.cap;
    let landing = press.landing_n();
    let mut steps = Vec::with_capacity((landing + ground_steps) as usize + 1);
    let air = Flying::air_of(press, i8::from(keys.air_forward), 0);
    let flying = jump_steps(world, s, c, heading, press, flight, air, start, &mut steps);
    // [body physics S5a] The ground steps are the client's body's ([`landed_steps`]): one step at the flight's last travel whatever
    // the keys, then the keys' blend from it (let go: none; held: forward; the sprint state is down through a sprint jump's landing,
    // owner-5 `owner-5-sprint-after-landing-20261115.md` §1, so a held sprint walks at the walk cap), the flight's cap its walk cap.
    let held = if keys.held_after { crate::motion::keys::FORWARD } else { 0 };
    landed_steps(world, s, c, heading, cap, flying.last_travel(), &[(held, ground_steps)], landing, &mut steps);
    steps
}

/// [body physics S5a fix] How long a scoring flight runs after its landing step (the clip's `end_jump`): a fixed count of ground
/// steps, or on until the body is down ([`Ground::FallOn`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ground {
    /// This many ground steps ([`STAY_STEPS`]).
    Steps(u32),
    /// [`STAY_STEPS`] ground steps; a body not down at the last of them (off the ground, or on it but moving: sliding off a slope)
    /// flies on until it has been on the ground and still [`STAY_STEPS`] steps running, to [`fall_on_steps`]`(drop)` in all: `drop` m the deepest fall a pass may land after. The
    /// client ends a jump on the clip's clock, not on ground contact, and a body off a deep edge falls on after it ([jump down],
    /// [`neighbour_flights_for`]): a flight cut at [`STAY_STEPS`] while still falling reads as no landing. A flight down by then
    /// runs exactly [`STAY_STEPS`], as [`Ground::Steps`]`(STAY_STEPS)` does.
    FallOn { drop: f32 },
    /// [landing walk-on] [`STAY_STEPS`] ground steps with the move keys `keys` held from the touchdown, no turn: the motor's
    /// walk-on pass (#2880, `body::AfterLanding::WalkOn`), flown where no let-go flight of a press lands, the keys toward the
    /// route's next leg on the press's yaw ([`crate::motion::keys`]).
    WalkOn { keys: u32 },
}

/// [body physics S5a fix] The most ground steps a [`Ground::FallOn`] flight runs: [`STAY_STEPS`], the steps a fall of `drop` m from
/// rest takes under `gravity` (the body's, [`Controller::gravity`]), and one.
pub fn fall_on_steps(drop: f32, gravity: f32) -> u32 {
    STAY_STEPS + ((2.0 * drop.max(0.0) / gravity).sqrt() / DT).ceil() as u32 + 1
}

/// [landing walk-on] [`fly_as`] with the ground steps of [`Ground::WalkOn`]: the forward key in the air ([`STAY_KEYS`]), then
/// `keys` held for [`STAY_STEPS`] steps from the landing step, as the motor's forecast holds its walk-on.
#[allow(clippy::too_many_arguments)]
fn fly_walking_on(world: &Collision, s: &Settings, c: &mut Controller, heading: (f32, f32), press: Press, keys: u32, flight: Flight, start: Option<Start>) -> Vec<FlightStep> {
    let cap = flight.cap;
    let landing = press.landing_n();
    let mut steps = Vec::with_capacity((landing + STAY_STEPS) as usize + 1);
    let air = Flying::air_of(press, i8::from(STAY_KEYS.air_forward), 0);
    let flying = jump_steps(world, s, c, heading, press, flight, air, start, &mut steps);
    landed_steps(world, s, c, heading, cap, flying.last_travel(), &[(keys, STAY_STEPS)], landing, &mut steps);
    steps
}

/// [body physics S5a fix] [`fly_as`] with the ground steps of [`Ground::FallOn`], to `max` ([`landed_until`]).
#[allow(clippy::too_many_arguments)]
fn fly_falling(world: &Collision, s: &Settings, c: &mut Controller, heading: (f32, f32), press: Press, keys: Keys, flight: Flight, max: u32, start: Option<Start>) -> Vec<FlightStep> {
    let cap = flight.cap;
    let landing = press.landing_n();
    let mut steps = Vec::with_capacity((landing + STAY_STEPS) as usize + 1);
    let air = Flying::air_of(press, i8::from(keys.air_forward), 0);
    let flying = jump_steps(world, s, c, heading, press, flight, air, start, &mut steps);
    let held = if keys.held_after { crate::motion::keys::FORWARD } else { 0 };
    landed_until(world, s, c, heading, cap, flying.last_travel(), held, landing, max, &mut steps);
    steps
}

/// [body physics S5a fix] The ground steps of [`Ground::FallOn`] after a flight's landing step, as [`landed_steps`] flies them
/// with `keys` held throughout: [`STAY_STEPS`]; with the body still off the ground at the last of them, on until it has been on
/// the ground [`STAY_STEPS`] steps running, to `max`.
#[allow(clippy::too_many_arguments)]
fn landed_until(world: &Collision, s: &Settings, c: &mut Controller, heading: (f32, f32), cap: f32, travel: f32, keys: u32, landing: u32, max: u32, steps: &mut Vec<FlightStep>) {
    use crate::motion::{self, ClientBody, Input, Kin, Pass};
    let yaw = motion::yaw_of(heading);
    let kin = Kin { level: cap / WALK_CAP_MS, legs_broken: false };
    let mut body = ClientBody::landed(*c, yaw, travel, keys);
    let pass = Pass { world, settings: s };
    let (mut down, mut last) = (0, c.feet());
    for m in 1..=max.max(STAY_STEPS) {
        let tick = body.tick(&pass, kin, Input { keys, yaw });
        steps.push(FlightStep { n: landing + m, feet: tick.feet, in_jump: tick.in_jump, on_ground: tick.on_ground });
        // Down: on the ground and still ([`crate::motion::verdict::STILL_M`]); a body on a slope it slides off is not.
        let still = tick.on_ground && (tick.feet - last).length() < crate::motion::verdict::STILL_M;
        last = tick.feet;
        down = if still { down + 1 } else { 0 };
        // Down at the cut: as `Steps(STAY_STEPS)`. Else on until down `STAY_STEPS` steps running.
        if (m == STAY_STEPS && still) || (m > STAY_STEPS && down >= STAY_STEPS) {
            break;
        }
    }
    *c = *body.controller();
}

/// [body physics S5a] The ground steps after a flight's landing step, flown with the controller `c` facing along `heading`: the
/// client's body in its landing substate ([`crate::motion::ClientBody::landed`], its last travel `travel`) ticked with each `(keys,
/// steps)` of `script` in turn, at the walk cap `cap`; each step pushed onto `steps` numbered on from `landing`, `c` left where they
/// end.
#[allow(clippy::too_many_arguments)]
fn landed_steps(
    world: &Collision,
    s: &Settings,
    c: &mut Controller,
    heading: (f32, f32),
    cap: f32,
    travel: f32,
    script: &[(u32, u32)],
    landing: u32,
    steps: &mut Vec<FlightStep>,
) {
    use crate::motion::{self, ClientBody, Input, Kin, Pass};
    let yaw = motion::yaw_of(heading);
    let kin = Kin { level: cap / WALK_CAP_MS, legs_broken: false };
    let first = script.first().map_or(0, |&(keys, _)| keys);
    let mut body = ClientBody::landed(*c, yaw, travel, first);
    let pass = Pass { world, settings: s };
    let mut m = 0;
    for &(keys, n) in script {
        for _ in 0..n {
            m += 1;
            let tick = body.tick(&pass, kin, Input { keys, yaw });
            steps.push(FlightStep { n: landing + m, feet: tick.feet, in_jump: tick.in_jump, on_ground: tick.on_ground });
        }
    }
    *c = *body.controller();
}

/// [A388 step 3] A jump flown one step at a time ([`fly_as`] is a loop over it): each step's heading and air control are the caller's
/// for that step, as the client takes each step's input (the heading after the input before it, `apply_rotation` 0x2D8AD0, rig
/// rule 7; the air control by that step's keys).
#[derive(Clone, Copy)]
pub struct Flying {
    driver: Driver,
    /// The next step's number (0: the press's).
    n: u32,
    /// The last step's horizontal walk, m/s.
    last_travel: f32,
}

impl std::fmt::Debug for Flying {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Flying").field("press", &self.driver.press).field("n", &self.n).finish_non_exhaustive()
    }
}

/// Two flights are the same when their press, body and world, step and last travel are (the driver follows from the first two).
impl PartialEq for Flying {
    fn eq(&self, other: &Self) -> bool {
        (self.driver.press, self.driver.flight, self.n, self.last_travel.to_bits())
            == (other.driver.press, other.driver.flight, other.n, other.last_travel.to_bits())
    }
}

impl Flying {
    /// A jump pressed with `press` by the body and world `flight`.
    pub fn new(press: Press, flight: Flight) -> Self {
        Self { driver: Driver::new(press, flight), n: 0, last_travel: 0.0 }
    }

    /// The press flown.
    pub fn press(&self) -> Press {
        self.driver.press
    }

    /// The next step's number.
    pub fn n(&self) -> u32 {
        self.n
    }

    /// Whether the landing step (`Press::landing_n`) is flown.
    pub fn landed(&self) -> bool {
        self.n > self.driver.press.landing_n()
    }

    /// The last step's horizontal walk, m/s (the clip's last travel, which a walk after the landing ramps from).
    pub fn last_travel(&self) -> f32 {
        self.last_travel
    }

    /// The air control of a step's direction keys in a jump of `press`, in the body's frame (ahead, right), m/s, from the keys'
    /// signs `ahead` (forward 1, back -1) and `right` (right 1, left -1): their unit direction at [`AIR_CONTROL_MS`], and none
    /// for no key, or for the forward key alone in a sprint jump (rig rule 7, 1,392 of 1,392 air steps; the exe review of #1938).
    pub fn air_of(press: Press, ahead: i8, right: i8) -> (f32, f32) {
        let (a, r) = (f32::from(ahead), f32::from(right));
        let n = a.hypot(r);
        match press {
            _ if ahead == 0 && right == 0 => (0.0, 0.0),
            Press::Sprint { .. } if ahead > 0 && right == 0 => (0.0, 0.0),
            _ => (a / n * AIR_CONTROL_MS, r / n * AIR_CONTROL_MS),
        }
    }

    /// One step of body `c` heading `heading` (flat, unit) with the air control `air` (body frame, m/s, taken only in the air):
    /// `jump` at the take-off step, `end_jump` at the landing step, then the controller's tick.
    pub fn step(&mut self, world: &Collision, s: &Settings, c: &mut Controller, heading: (f32, f32), air: (f32, f32)) -> FlightStep {
        let n = self.n;
        let press = self.driver.press;
        if n == press.takeoff_n() {
            c.jump();
        } else if n == press.landing_n() {
            c.end_jump();
        }
        let input = self.driver.input(n, heading, air);
        c.tick(world, DT, s, input);
        self.last_travel = Vec3::new(input.walk.x, 0.0, input.walk.z).length() / DT;
        self.n += 1;
        FlightStep { n, feet: c.feet(), in_jump: c.jumping, on_ground: c.on_ground(s) }
    }
}

/// [builder cuts 2] The run-up a flight's body came from ([`played_run_up`]'s inputs besides the world, the settings, the heading
/// and the cap, which the flight has): where it ends, whether it sprints (the keys and the cap it is played at) and its moving
/// steps. With the flight's cap these name the body at the press, bit for bit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Start {
    at: Vec3,
    sprinting: bool,
    moving: u32,
}

/// [builder cuts 2] Whether a flight's steps before its take-off are kept and given again (`SRP_GRID_PREFIX_CUTS`, on unless
/// `off`; off with [`exact_cuts`] off): [`jump_steps`].
pub fn prefix_cuts() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| exact_cuts() && std::env::var("SRP_GRID_PREFIX_CUTS").map_or(true, |v| v != "off"))
}

#[cfg(test)]
thread_local! {
    /// A test's switch: this thread's flights keep no prefix (the play to compare a kept one with).
    static PREFIX_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a test has this thread's prefixes off.
fn prefix_off() -> bool {
    #[cfg(test)]
    {
        PREFIX_OFF.get()
    }
    #[cfg(not(test))]
    {
        false
    }
}

/// [builder cuts 2] Where a kept prefix ends ([`PrefixKey`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Stage {
    /// A short jump's steps before its take-off.
    Short,
    /// A sprint jump's press step (step 0 reads neither the leg nor the first air frame, [`Driver::motion`]).
    SprintPress,
    /// A sprint jump's steps before its take-off off this leg (they read the leg's clip, not the first air frame).
    Sprint(Leg),
}

/// [builder cuts 2] What a flight's steps before its take-off are flown from: the world's number, the settings' bits, the
/// run-up the body came from ([`Start`], with the heading and the flight's cap: the body at the press is a function of them,
/// [`played_run_up`]), the press's speed and the stage. Not the world's height offset ([`Flight::dy`] enters the take-off
/// step's input alone, [`Driver::input`]), the first air frame (read from the take-off step on) or the air control (taken in
/// the air only).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PrefixKey {
    world: u64,
    settings: [u32; 24],
    at: [u32; 3],
    heading: [u32; 2],
    cap: u32,
    sprinting: bool,
    moving: u32,
    speed: u32,
    stage: Stage,
    /// [tie-safe] The order the play's queries hand their parts over in, and whether it is watched (`ties::kept_key`).
    ties: u8,
}

/// [builder cuts 2] A flight at the end of a kept prefix: the body, the last step's travel, the steps flown, and the box
/// that their queries of the world covered (`query_bound::recorded`; a sprint's prefix to its take-off holds its press
/// step's too).
#[derive(Clone, Copy)]
struct Prefix {
    body: Controller,
    last_travel: f32,
    steps: [FlightStep; SPRINT_TAKEOFF_N as usize],
    n: u32,
    covered: Option<[f32; 4]>,
    /// [tie-safe] Whether its steps met a tie that turns on the order (`ties::kept`), given back on every hit.
    tied: bool,
}

/// [builder cuts 2] The most prefixes [`PREFIXES`] keeps on a thread before it starts again.
const PREFIXES_MAX: usize = 1 << 12;

thread_local! {
    /// [builder cuts 2] The prefixes flown on this thread ([`jump_steps`]).
    static PREFIXES: std::cell::RefCell<std::collections::HashMap<PrefixKey, Prefix>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// A jump's steps from the press's to its landing step, pushed onto `steps`: [`Flying::step`] in a loop, the body `c` left at
/// the landing step's end.
///
/// [builder cuts 2] With [`prefix_cuts`] and the run-up `start` the body came from, the steps before the take-off are kept on
/// this thread and given again, bit for bit: they are a function of the body at the press, the press's speed, the leg (a
/// sprint's steps 1-5; its press step reads no leg), the heading, the cap, the settings and the world ([`PrefixKey`]). A
/// sprint's variants share them (three first air frames a leg; both legs the press step), and a world-height neighbour of a
/// press ([`NEIGHBOUR_DY_M`]) shares its press's. A prefix is kept with the box its steps' queries of the world covered, and a
/// hit asks that box again (`query_bound::replay`), as a kept run-up does ([`run_up`]): a memo job is marked out of its box
/// whether it flies the prefix or takes it.
#[allow(clippy::too_many_arguments)]
fn jump_steps(
    world: &Collision,
    s: &Settings,
    c: &mut Controller,
    heading: (f32, f32),
    press: Press,
    flight: Flight,
    air: (f32, f32),
    start: Option<Start>,
    steps: &mut Vec<FlightStep>,
) -> Flying {
    let mut flying = Flying::new(press, flight);
    if let Some(start) = start.filter(|_| prefix_cuts() && !prefix_off()) {
        let key = |stage: Stage| PrefixKey {
            world: world.id(),
            settings: s.bits(),
            at: [start.at.x.to_bits(), start.at.y.to_bits(), start.at.z.to_bits()],
            heading: [heading.0.to_bits(), heading.1.to_bits()],
            cap: flight.cap.to_bits(),
            sprinting: start.sprinting,
            moving: start.moving,
            speed: press.speed().to_bits(),
            stage,
            ties: crate::controller::ties::kept_key(),
        };
        let kept = |key: &PrefixKey| PREFIXES.with(|p| p.borrow().get(key).copied());
        let keep = |key: PrefixKey, c: &Controller, flying: &Flying, steps: &[FlightStep], covered: Option<[f32; 4]>, tied: bool| {
            let mut prefix =
                Prefix { body: *c, last_travel: flying.last_travel, steps: [steps[0]; SPRINT_TAKEOFF_N as usize], n: flying.n, covered, tied };
            prefix.steps[..steps.len()].copy_from_slice(steps);
            PREFIXES.with(|p| {
                let mut p = p.borrow_mut();
                if p.len() >= PREFIXES_MAX {
                    p.clear();
                }
                p.insert(key, prefix);
            });
        };
        let take = |prefix: Prefix, c: &mut Controller, flying: &mut Flying, steps: &mut Vec<FlightStep>| {
            // Its steps' queries, for the memo job's box (`query_bound::within`): a job that takes it is marked as one that flies it.
            crate::controller::query_bound::replay(world.id(), prefix.covered);
            crate::controller::ties::replay(prefix.tied);
            *c = prefix.body;
            flying.n = prefix.n;
            flying.last_travel = prefix.last_travel;
            steps.clear();
            steps.extend_from_slice(&prefix.steps[..prefix.n as usize]);
        };
        let base = steps.len();
        debug_assert_eq!(base, 0, "a flight's steps start at its press");
        let to_takeoff = key(match press {
            Press::Walk { .. } => Stage::Short,
            Press::Sprint { leg, .. } => Stage::Sprint(leg),
        });
        if let Some(prefix) = kept(&to_takeoff) {
            take(prefix, c, &mut flying, steps);
        } else {
            // The two boxes' union: a box holds it if and only if it holds each (`query_bound::recorded`).
            let both = |a: Option<[f32; 4]>, b: Option<[f32; 4]>| match (a, b) {
                (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
                (a, b) => a.or(b),
            };
            let mut covered = None;
            // [tie-safe] The ties its steps met, kept beside it: the press step's are the take-off prefix's too.
            let mut tied = false;
            if matches!(press, Press::Sprint { .. }) {
                let pressed = key(Stage::SprintPress);
                if let Some(prefix) = kept(&pressed) {
                    covered = prefix.covered;
                    tied = prefix.tied;
                    take(prefix, c, &mut flying, steps);
                } else {
                    let ((step, seen), met) =
                        crate::controller::ties::kept(|| crate::controller::query_bound::recorded(world.id(), || flying.step(world, s, c, heading, air)));
                    steps.push(step);
                    covered = seen;
                    tied = met;
                    keep(pressed, c, &flying, &steps[base..], covered, tied);
                }
            }
            let (((), seen), met) = crate::controller::ties::kept(|| {
                crate::controller::query_bound::recorded(world.id(), || {
                    while flying.n < press.takeoff_n() {
                        steps.push(flying.step(world, s, c, heading, air));
                    }
                })
            });
            keep(to_takeoff, c, &flying, &steps[base..], both(covered, seen), tied || met);
        }
    }
    while !flying.landed() {
        steps.push(flying.step(world, s, c, heading, air));
    }
    flying
}

/// [A385] The floor a run-up's walk-up to `speed` takes ([`run_up`]: 6 steps ramping to the speed, k / 6 of it at step k), m.
pub fn blend_m(speed: f32) -> f32 {
    blend_steps_m(speed, 6)
}

/// [A385] The floor the first `steps` steps of a walk-up to `speed` take (k / 6 of the speed at step k), m.
pub fn blend_steps_m(speed: f32, steps: u8) -> f32 {
    (1..=steps).map(|k| speed * DT * f32::from(k) / 6.0).sum()
}

/// [A385] The most walk-up steps a slow press is pressed after ([`Kind::Slow`]): at 6 the walk-up is at the cap ([`Kind::Walk`]).
pub const SLOW_STEPS_MAX: u8 = 5;

/// [A385] The slow press's run-up ([`Kind::Slow`]): a body put down `steps` steps' walk-up back from `press_at` (as [`run_up`]
/// puts it, [`RUN_UP_DROP_M`] over and come to rest) and walked up `steps` steps toward `cap` (k / 6 of it at step k); 0 steps
/// is a standing jump. None as [`run_up`].
fn run_up_slow(world: &Collision, s: &Settings, press_at: Vec3, heading: (f32, f32), cap: f32, steps: u8) -> Option<RunUp> {
    // [body physics S5a] The client's body's walk-up ([`played_run_up`]): `steps` moving steps with forward held, at the cap.
    played_run_up(world, s, press_at, heading, cap, crate::motion::keys::FORWARD, u32::from(steps))
}

/// [body physics S5a] How far the client's body walks up from rest on a flat open floor (`moving` steps with `keys` held after the
/// keys' first input step, at the walk cap `cap`, with the settings `s`): the start of a run-up to a press point, measured by playing
/// it (DESIGN §3.3: no formula). None when no body comes to rest on that floor.
///
/// [builder cuts] With [`exact_cuts`] each length played on this thread is kept and given again for the same settings, keys,
/// steps and cap, bit for bit (it is played on its own flat world from those alone): [`played_run_up`] asks it for every run-up.
/// Its queries are of that flat world only, which no memo job's box bounds (`query_bound::WorldBox`): a hit has none to replay.
pub(crate) fn walk_up_length(s: &Settings, keys: u32, moving: u32, cap: f32) -> Option<f32> {
    use crate::grid::profile;
    if !exact_cuts() {
        return profile::time(profile::WALK_UP_LENGTH, || walk_up_length_played(s, keys, moving, cap));
    }
    let key = (s.bits(), keys, moving, cap.to_bits());
    if let Some(length) = WALK_UPS.with(|k| k.borrow().iter().find(|(kk, _)| *kk == key).map(|&(_, l)| l)) {
        if profile::on() {
            profile::add(profile::WALK_UP_KEPT, 1, 0);
        }
        return length;
    }
    let length = profile::time(profile::WALK_UP_LENGTH, || walk_up_length_played(s, keys, moving, cap));
    WALK_UPS.with(|k| {
        let mut k = k.borrow_mut();
        // A build asks a few dozen (keys x steps x caps): a full table is another build's, started again.
        if k.len() >= 256 {
            k.clear();
        }
        k.push((key, length));
    });
    length
}

/// [`walk_up_length`], played.
fn walk_up_length_played(s: &Settings, keys: u32, moving: u32, cap: f32) -> Option<f32> {
    use crate::motion::{self, ClientBody, Input, Kin, Pass};
    static FLAT: std::sync::OnceLock<Collision> = std::sync::OnceLock::new();
    let world = FLAT.get_or_init(|| {
        let (a, b, c, d) = (Vec3::new(-100.0, 0.0, -100.0), Vec3::new(100.0, 0.0, -100.0), Vec3::new(100.0, 0.0, 100.0), Vec3::new(-100.0, 0.0, 100.0));
        let walker = crate::WalkerBehaviour::BySlope;
        let tris = [crate::project::Triangle { v: [a, b, c], walker }, crate::project::Triangle { v: [a, c, d], walker }];
        Collision::build(&tris).with_caster(crate::controller::Caster::Bullet(crate::controller::StartOverlap::FaceWitness))
    });
    // [tie-safe] The flat floor is the builder's own world: its play is in the content order and unwatched whatever play asks,
    // so the length kept ([`WALK_UPS`]) is one for every order.
    crate::controller::ties::plain(|| {
        let pass = Pass { world, settings: s };
        let yaw = motion::yaw_of((1.0, 0.0));
        let kin = Kin { level: cap / WALK_CAP_MS, legs_broken: false };
        let mut body = ClientBody::at_rest(&pass, Vec3::ZERO, yaw)?;
        let start = body.feet();
        if moving > 0 {
            for _ in 0..=moving {
                body.tick(&pass, kin, Input { keys, yaw });
            }
        }
        let f = body.feet();
        Some(Vec3::new(f.x - start.x, 0.0, f.z - start.z).length())
    })
}

/// [body physics S5a] A run-up played by the client's body ([`crate::motion::ClientBody`]) to the press point `press_at` along
/// `heading`, `moving` steps with `keys` held at the walk cap `cap`: a body put as the builder puts one (a clear start
/// [`RUN_UP_DROP_M`] over the press point's height) comes to rest as the client's body does
/// ([`crate::motion::verdict::STILL_STEPS`] still steps), then the keys go down (their first input step does not move: the order
/// in a frame) and `moving` steps move. Where it starts is measured by playing the same walk-up from the press point itself. None
/// when either comes to no rest or the run-up does not end within 0.1 m across and 0.35 m in height of `press_at`, on the ground.
///
/// [builder cuts] With [`exact_cuts`] a run-up played on this thread is kept ([`RUN_UPS`]) and given again for the same world,
/// settings, press point, heading, cap, keys and steps, bit for bit: it is a function of those alone (the body is put, comes to
/// rest and walks in that world only). It is kept with the box its play's queries of the world covered, given again on each hit
/// (`query_bound::replay`): a memo job is marked out of its box whether it plays the run-up or takes it. A press's world-height
/// neighbours ([`NEIGHBOUR_DY_M`]) are pressed from the press's own point on its own heading (the height enters the flight,
/// [`Flight::dy`]), and a sprint climb runs up as the sprint jump at its lead does: their run-ups are the press's.
fn played_run_up(world: &Collision, s: &Settings, press_at: Vec3, heading: (f32, f32), cap: f32, keys: u32, moving: u32) -> Option<RunUp> {
    use crate::grid::profile;
    let profiled = profile::on();
    let key = exact_cuts().then(|| RunKey {
        world: world.id(),
        settings: s.bits(),
        at: [press_at.x.to_bits(), press_at.y.to_bits(), press_at.z.to_bits()],
        heading: [heading.0.to_bits(), heading.1.to_bits()],
        cap: cap.to_bits(),
        keys,
        moving,
        ties: crate::controller::ties::kept_key(),
    });
    if let Some(key) = &key
        && let Some((kept, covered, tied)) = RUN_UPS.with(|r| r.borrow().get(key).copied())
    {
        if profiled {
            profile::add(profile::RUN_UP_KEPT, 1, 0);
        }
        // Its play's queries, for the memo job's box (`query_bound::within`): a job that takes it is marked as one that plays it.
        crate::controller::query_bound::replay(world.id(), covered);
        crate::controller::ties::replay(tied);
        return kept;
    }
    let began = profiled.then(std::time::Instant::now);
    let ((r, covered), tied) = crate::controller::ties::kept(|| match key {
        Some(_) => crate::controller::query_bound::recorded(world.id(), || played_run_up_at(world, s, press_at, heading, cap, keys, moving)),
        None => (played_run_up_at(world, s, press_at, heading, cap, keys, moving), None),
    });
    if let Some(began) = began {
        let ns = profile::nanos(began);
        profile::add(profile::RUN_UP, 1, ns);
        if r.is_none() {
            profile::add(profile::RUN_UP_NONE, 1, ns);
        }
    }
    if let Some(key) = key {
        RUN_UPS.with(|kept| {
            let mut kept = kept.borrow_mut();
            if kept.len() >= RUN_UPS_MAX {
                kept.clear();
            }
            kept.insert(key, (r, covered, tied));
        });
    }
    r
}

/// [builder cuts] Whether the builder's exact cuts run (`SRP_GRID_EXACT_CUTS`, on unless `off`): [`played_run_up`]'s and
/// [`walk_up_length`]'s kept answers, [`climb_flight`]'s, and the variants of a sprint not flown after one failed where only
/// "every variant lands" is read ([`press_flights_land`]). Each gives what the play gives, bit for bit; `off` plays every one,
/// to show that (the same build's files with it on and off).
pub fn exact_cuts() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SRP_GRID_EXACT_CUTS").map_or(true, |v| v != "off"))
}

/// [builder cuts] A walk-up length's inputs ([`walk_up_length`]): the settings' bits, the keys, the steps and the cap's bits.
type WalkUpKey = ([u32; 24], u32, u32, u32);

thread_local! {
    /// [builder cuts] The walk-up lengths played on this thread ([`walk_up_length`]).
    static WALK_UPS: std::cell::RefCell<Vec<(WalkUpKey, Option<f32>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// [builder cuts] Forgets every answer this thread kept ([`played_run_up`], [`walk_up_length`], [`climb_flight`]): the next asks
/// play again (a test's fresh play to compare with the kept one).
#[cfg(test)]
fn forget_kept() {
    RUN_UPS.with(|k| k.borrow_mut().clear());
    WALK_UPS.with(|k| k.borrow_mut().clear());
    CLIMBS.with(|k| k.borrow_mut().clear());
    PREFIXES.with(|k| k.borrow_mut().clear());
    ROOTS.with(|k| k.borrow_mut().clear());
}

/// [builder cuts] What a run-up is played from ([`played_run_up`]): the world's number in the process, the settings' bits and
/// the run-up's own inputs' bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RunKey {
    world: u64,
    settings: [u32; 24],
    at: [u32; 3],
    heading: [u32; 2],
    cap: u32,
    keys: u32,
    moving: u32,
    /// [tie-safe] `ties::kept_key`, as [`PrefixKey::ties`].
    ties: u8,
}

/// [builder cuts] A kept answer and the box its working out's queries of the world covered (`query_bound::recorded`);
/// [tie-safe] and whether it met a tie that turns on the order (`ties::kept`).
type Kept<T> = (T, Option<[f32; 4]>, bool);

/// [builder cuts] The most run-ups [`RUN_UPS`] keeps on a thread before it starts again (a press scan plays a few hundred).
const RUN_UPS_MAX: usize = 1 << 13;

thread_local! {
    /// [builder cuts] The run-ups played on this thread ([`played_run_up`]), whether each came to a run-up, and the box its play's
    /// queries of the world covered (`query_bound::recorded`).
    static RUN_UPS: std::cell::RefCell<std::collections::HashMap<RunKey, Kept<Option<RunUp>>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// [`played_run_up`], played.
fn played_run_up_at(world: &Collision, s: &Settings, press_at: Vec3, heading: (f32, f32), cap: f32, keys: u32, moving: u32) -> Option<RunUp> {
    use crate::grid::controlled::{body_at, Stance, WalkStart};
    use crate::motion::{self, verdict, ClientBody, Input, Kin, Pass};
    let way = Vec3::new(heading.0, 0.0, heading.1);
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let yaw = motion::yaw_of(heading);
    let kin = Kin { level: cap / WALK_CAP_MS, legs_broken: false };
    let pass = Pass { world, settings: s };
    // [builder profile] The rest phase's steps and the feet at its end (`SRP_GRID_PROFILE`; read by nothing else).
    let rest_seen = std::cell::Cell::new((0u32, Vec3::ZERO));
    // The body put at `start` and come to rest, then walked up: where it ends and its last step's flat speed.
    let walked = |start: Vec3| -> Option<(ClientBody, f32)> {
        let mut c = body_at(world, WalkStart::Clear, Stance::Standing, Vec3::new(start.x, press_at.y + RUN_UP_DROP_M, start.z));
        // One small downward speed, so the client's step skip (`can_skip_player_step` 0x7C7E0: no speed, no input) does not hold
        // the body where it was put (as `ClientBody::at_rest`).
        c.velocity = Vec3::new(0.0, -0.01, 0.0);
        let mut body = ClientBody::of(c, yaw);
        let mut still = 0;
        let mut last = body.feet();
        let mut steps = 0u32;
        for _ in 0..motion::REST_STEPS_MAX {
            let t = body.tick(&pass, kin, Input { keys: 0, yaw });
            steps += 1;
            still = if t.on_ground && (t.feet - last).length() < verdict::STILL_M { still + 1 } else { 0 };
            last = t.feet;
            if still >= verdict::STILL_STEPS {
                break;
            }
        }
        rest_seen.set((steps, last));
        if still < verdict::STILL_STEPS {
            return None;
        }
        let mut v = 0.0;
        if moving > 0 {
            body.tick(&pass, kin, Input { keys, yaw });
            let mut last = body.feet();
            for _ in 0..moving {
                let f = body.tick(&pass, kin, Input { keys, yaw }).feet;
                v = flat(f - last).length() / DT;
                last = f;
            }
        }
        Some((body, v))
    };
    let back = walk_up_length(s, keys, moving, cap)?;
    let ran = walked(press_at - way * back);
    let Some((body, v)) = ran else {
        if crate::grid::profile::on() {
            profile_run_up(RunUpEnd::NoRest, press_at, moving, rest_seen.get(), None);
        }
        return None;
    };
    let c = *body.controller();
    let f = c.feet();
    let (across, height, ground) = (flat(f - press_at).length() <= 0.1, (f.y - press_at.y).abs() <= 0.35, !c.jumping && c.on_ground(s));
    if crate::grid::profile::on() {
        let end = match (across, height, ground) {
            (true, true, true) => RunUpEnd::Ok,
            (false, _, _) => RunUpEnd::OffAcross,
            (true, false, _) => RunUpEnd::OffHeight,
            (true, true, false) => RunUpEnd::OffGround,
        };
        profile_run_up(end, press_at, moving, rest_seen.get(), Some(f));
    }
    (across && height && ground).then_some(RunUp { body: c, speed: v, played: body, moving })
}

/// [builder profile] How a played run-up ended ([`played_run_up_at`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum RunUpEnd {
    Ok,
    /// The body put back came to no rest in [`crate::motion::REST_STEPS_MAX`] steps.
    NoRest,
    /// It rested and walked up, but ended more than 0.1 m across from the press point …
    OffAcross,
    /// … or more than 0.35 m in height from it …
    OffHeight,
    /// … or in a jump or off the ground.
    OffGround,
}

/// [builder profile] A played run-up's counts by how it ended, and one row in 64 of `runups.tsv` (the end, the walk-up's steps,
/// the rest phase's steps, the feet at rest and at the end over the press point's height, the end's distance across).
fn profile_run_up(end: RunUpEnd, press_at: Vec3, moving: u32, (rest_steps, rest_feet): (u32, Vec3), end_feet: Option<Vec3>) {
    use crate::grid::profile;
    let (what, name) = match end {
        RunUpEnd::Ok => (profile::RUN_UP_OK, "ok"),
        RunUpEnd::NoRest => (profile::RUN_UP_NO_REST, "no_rest"),
        RunUpEnd::OffAcross => (profile::RUN_UP_OFF_ACROSS, "off_across"),
        RunUpEnd::OffHeight => (profile::RUN_UP_OFF_HEIGHT, "off_height"),
        RunUpEnd::OffGround => (profile::RUN_UP_OFF_GROUND, "off_ground"),
    };
    profile::add(what, 1, 0);
    thread_local! {
        static SEEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    if SEEN.with(|n| {
        n.set(n.get() + 1);
        n.get() % 64 == 0
    }) {
        let (dy_end, across) = end_feet.map_or((f32::NAN, f32::NAN), |f| {
            (f.y - press_at.y, Vec3::new(f.x - press_at.x, 0.0, f.z - press_at.z).length())
        });
        profile::row("runups", format!("{name}\t{moving}\t{rest_steps}\t{:.3}\t{dy_end:.3}\t{across:.3}", rest_feet.y - press_at.y));
    }
}

/// How a run-up ended ([`run_up`]).
#[derive(Clone, Copy)]
pub struct RunUp {
    /// The body at the press.
    pub body: Controller,
    /// Its last step's horizontal speed, m/s (the press's `m_linear_horizontal_speed`).
    pub speed: f32,
    /// [body physics S5a] The client's body it was played with ([`played_run_up`]; its controller is [`Self::body`]): its walk's
    /// blend and input, for a walk that goes on from it ([`climb_flight`]).
    pub played: crate::motion::ClientBody,
    /// [body physics S5b] The moving steps its walk-up played (a slow press's k; a walk or sprint run-up's 6 + its steady steps):
    /// the stored run-in's ([`crate::motion::RunIn`], `WalkGrid::run_in`).
    pub moving: u32,
}

/// The run-up ending at `press_at` (feet) along `heading` at `speed` m/s (sprinting or not): a body put down 3.5 + 4 steps'
/// travel back, [`RUN_UP_DROP_M`] over `press_at`'s height, come to rest on the ground there ([`played_run_up`]), walked up to speed
/// over 6 steps (the 0.3 s blend) then 4 steady steps; else with no steady steps. None when no run-up ends within 0.1 m across
/// and 0.35 m in height of `press_at`, on the ground. (A385: no longer two steps at speed from 2 steps' travel back, which no
/// client's body does, owner-5 §2.1; nor from a body still coming down.)
fn run_up(world: &Collision, s: &Settings, press_at: Vec3, heading: (f32, f32), speed: f32, sprinting: bool) -> Option<RunUp> {
    // [body physics S5a] The client's body's walk-up ([`played_run_up`]): 6 + 4 steady moving steps, else 6, with forward (and the
    // sprint) held; a sprint run-up's cap is the walk cap of the sprint's speed (the client's body sprints at SPRINT_MS x level).
    use crate::motion::keys;
    let (held, cap) = if sprinting { (keys::FORWARD | keys::SPRINT, speed * WALK_CAP_MS / SPRINT_MS) } else { (keys::FORWARD, speed) };
    [4u32, 0].into_iter().find_map(|steady| played_run_up(world, s, press_at, heading, cap, held, 6 + steady))
}

/// The gait of a run-up jump: a walk (the short jump) or a sprint (the sprint jump off `leg`, its first air step ending at
/// the clip frame `first_air_frame`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gait {
    Walk,
    Sprint { leg: Leg, first_air_frame: f32 },
}

/// The body's steady sprint at the movement factor 1, m/s (`bots::kin`, exactness F5: the rev 76+ config's desired speed 5.3 x
/// the clip's root speed 5.4545 over its default 5.5).
pub const SPRINT_MS: f32 = 5.2562;

/// A run-up ([`run_up`]) to `press_at` along `heading` at the gait's speed, then the jump ([`fly`]) with `ground_steps` steps
/// after the landing: None when there is no run-up. A sprint run-up under the walk cap presses the short jump (the client's
/// speed test, 0x33705A), as the rig does.
#[cfg(test)]
fn run_and_fly(world: &Collision, s: &Settings, press_at: Vec3, heading: (f32, f32), gait: Gait, ground_steps: u32) -> Option<Vec<FlightStep>> {
    let (speed, sprinting) = match gait {
        Gait::Walk => (WALK_CAP_MS, false),
        Gait::Sprint { .. } => (SPRINT_MS, true),
    };
    let RunUp { body: mut c, speed: v, .. } = run_up(world, s, press_at, heading, speed, sprinting)?;
    let press = match gait {
        Gait::Sprint { leg, first_air_frame } if v >= WALK_CAP_MS => Press::Sprint { speed: v, leg, first_air_frame },
        _ => Press::Walk { speed: v },
    };
    Some(fly(world, s, &mut c, heading, press, Keys::BOT, ground_steps))
}

/// [A385] The sprint jump's first air frames flown: the prepare's phase is a continuum (0x3375A0: the time scale (B + A / C) / 2,
/// A the time left in the run clip's interval, exactness 2026-11-14); 6.57-7.44 is the range COUNTED over 16 traced sprint jumps
/// (not the client's bounds), flown at its two ends and its middle.
pub const SPRINT_FIRST_AIR_FRAMES: [f32; 3] = [6.57, 7.005, 7.44];

/// [A385] The sprint jump's variants, none of them the bot's to choose (the leg is the selector's +50h, 0x3371F3; the phase the
/// prepare's): each leg at each of [`SPRINT_FIRST_AIR_FRAMES`]. A sprint press lands only when every variant lands.
pub fn sprint_variants() -> impl Iterator<Item = (Leg, f32)> {
    [Leg::Left, Leg::Right].into_iter().flat_map(|leg| SPRINT_FIRST_AIR_FRAMES.into_iter().map(move |f| (leg, f)))
}

/// [A385] A press's gait, its sprint variants not chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The short jump from the walk at the body's walk cap.
    Walk,
    /// The short jump pressed this many steps into the walk-up ([`run_up_slow`], 0 to [`SLOW_STEPS_MAX`]; 0 a standing jump):
    /// a client press (the short jump blends by the speed at the press), and the bots' recorded ups were pressed at 0-2.8 m/s
    /// (owner-5 `a385-lost-links-client-truth.md` §2.2: Chemical Plant R10, 613 slow press points land against 133 at the cap;
    /// Vector Laboratory R57's top is reached in the exe's tick only by slow presses).
    Slow(u8),
    /// [S1] No jump: the edge climbed at a sprint ([`climb_flight`]; a sprinting body climbs an edge to [`SPRINT_CLIMB_MAX_M`]).
    Climb,
    /// The sprint jump from the sprint, all its variants ([`sprint_variants`]).
    Sprint,
    /// [item 10] [`Self::Sprint`] with the forward key held on [`HELD_STEPS`] ground steps after the landing, then let go
    /// ([`held_flight`]).
    SprintHeld,
}

/// [item 10] The ground steps a held sprint ([`Kind::SprintHeld`]) keeps the forward key down after its landing: owner-5's
/// flights of Rudnya day 2's top (`owner-5-item10-old-runup-edges-20261115.md` §2: the sprint comes down 0.25 m under the top and
/// three held steps walk it up; let go at the landing, 1 to 3 of the six variants get there).
pub const HELD_STEPS: u32 = 3;

/// [item 10] A held sprint's flight from the body `b` at the press ([`fly_as`]'s loop, the keys as [`Keys::BOT`] to the end of
/// the held steps): the jump; [`HELD_STEPS`] ground steps with the key held (a sprint jump's at the walk cap, the sprint flag
/// being down through its landing, owner-5 `owner-5-sprint-after-landing-20261115.md` §1; a short jump's walk going back up to
/// the cap over 6 steps); then the key let go, the last held step's speed run down over 6 steps and one step at rest
/// ([`STAY_STEPS`], as a let-go flight's from its landing).
fn held_flight(world: &Collision, s: &Settings, b: &mut Controller, heading: (f32, f32), press: Press, flight: Flight, start: Option<Start>) -> Vec<FlightStep> {
    let cap = flight.cap;
    let landing = press.landing_n();
    let mut steps = Vec::with_capacity((landing + HELD_STEPS + STAY_STEPS) as usize + 1);
    let air = Flying::air_of(press, 1, 0);
    let flying = jump_steps(world, s, b, heading, press, flight, air, start, &mut steps);
    // [body physics S5a] The client's body's ground steps ([`landed_steps`]): forward held, then let go.
    let script = [(crate::motion::keys::FORWARD, HELD_STEPS), (0, STAY_STEPS)];
    landed_steps(world, s, b, heading, cap, flying.last_travel(), &script, landing, &mut steps);
    steps
}

/// [A385] The neighbourhood's offsets (A385-FORMAT §2; the motor's measured spread, owner-5 §2.2): the lead earlier / later.
pub const NEIGHBOUR_LEADS_M: [f32; 4] = [-0.2, -0.1, 0.1, 0.2];
/// … the line moved to each side, m.
pub const NEIGHBOUR_SIDE_M: f32 = 0.15;
/// … the heading turned each way about the press point, rad.
pub const NEIGHBOUR_TURN_RAD: f32 = 0.1;
/// … the world off in height, each way, m ([`Flight::dy`]; Mamayev R2's one landing press turns on 1 cm).
pub const NEIGHBOUR_DY_M: [f32; 2] = [0.01, 0.02];
/// The flights of a neighbourhood ([`neighbourhood`]).
pub const NEIGHBOURS: usize = 14;

/// [A385] One flight of a press's neighbourhood: the press moved by these offsets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neighbour {
    /// Pressed this much earlier (more lead), m.
    pub lead: f32,
    /// The press point moved to the way's right, m.
    pub side: f32,
    /// The heading turned (counter-clockwise seen from above), rad.
    pub turn: f32,
    /// The world's height offset ([`Flight::dy`]), m.
    pub dy: f32,
    /// At the bots' fastest kit's walk cap ([`Kits::fastest`]) instead of the grid body's.
    pub fastest: bool,
}

impl Neighbour {
    const AT: Self = Self { lead: 0.0, side: 0.0, turn: 0.0, dy: 0.0, fastest: false };
}

/// [A385] A press's neighbourhood (A385-FORMAT §2): the press itself, the leads, the sides, the turns, the world's heights and
/// the fastest kit, [`NEIGHBOURS`] flights.
pub fn neighbourhood() -> [Neighbour; NEIGHBOURS] {
    let mut out = [Neighbour::AT; NEIGHBOURS];
    let mut i = 1;
    for lead in NEIGHBOUR_LEADS_M {
        out[i].lead = lead;
        i += 1;
    }
    for side in [-NEIGHBOUR_SIDE_M, NEIGHBOUR_SIDE_M] {
        out[i].side = side;
        i += 1;
    }
    for turn in [-NEIGHBOUR_TURN_RAD, NEIGHBOUR_TURN_RAD] {
        out[i].turn = turn;
        i += 1;
    }
    for dy in NEIGHBOUR_DY_M {
        for sign in [-1.0, 1.0] {
            out[i].dy = sign * dy;
            i += 1;
        }
    }
    out[i].fastest = true;
    out
}

/// [A385] A walk-off's neighbourhood (nav-builder's A389): [`neighbourhood`] without its lead row (a walk-off has no press).
pub fn neighbourhood_walk_off() -> Vec<Neighbour> {
    neighbourhood().into_iter().filter(|n| n.lead == 0.0).collect()
}

/// [A385] The walk caps a link is flown at: the grid body's and the bots' fastest kit's, m/s (both the body's
/// `base_player::max_speed` 0x2DC010 with its kit's movement modifiers).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kits {
    pub body: f32,
    pub fastest: f32,
}

/// [A385] The ground steps a scoring flight runs after the jump: the release's run-down to rest over 6 steps ([`fly`] with the
/// key let go) and one step at rest.
pub const STAY_STEPS: u32 = 7;

/// [A385] The keys of a scoring flight: forward held to the landing, let go there (A385-FORMAT §1 "stays").
pub const STAY_KEYS: Keys = Keys { air_forward: true, held_after: false };

/// [A385] Where the neighbour `n` of a press `lead` metres before `takeoff` along `way` is pressed: `lead + n.lead` back along
/// the way and `n.side` to its right, at the take-off's height (the run-up ends there, [`neighbour_flights`]).
pub fn press_point(takeoff: Vec3, way: (f32, f32), lead: f32, n: Neighbour) -> Vec3 {
    let right = (way.1, -way.0);
    let back = lead + n.lead;
    Vec3::new(takeoff.x - way.0 * back + right.0 * n.side, takeoff.y, takeoff.z - way.1 * back + right.1 * n.side)
}

/// [S1] The highest edge a sprinting body climbs with no jump, straight on, m (owner-5 `railings-findings.md` F3: the step up
/// 0.80, 0x7C900, and the sprinting body's plain capsule, 0x7D33D, with its pull-back and second sweep, 0x7EA80: an edge
/// under 0.80 + the radius 0.38; usable to 1.15 straight on, PROVEN on the exe's tick and in 136 live players' climbs).
pub const SPRINT_CLIMB_MAX_M: f32 = 1.15;

/// [S1] The most sprint steps a climb is flown on after its run-up ends at the take-off's centre.
pub const CLIMB_STEPS_MAX: u32 = 12;

/// [S1] A sprint climb's flight from its run-up's end `lead` before `takeoff` (the neighbour `n` as [`neighbour_flights`]): a
/// sprinting run-up ([`run_up`], the sprint speed) to it, then sprint steps along the heading with the keys held until the body
/// has been on the ground over the step height ([`Settings::step_height`]) above the take-off for two steps, or
/// [`CLIMB_STEPS_MAX`] steps. None when the run-up does not fit. Nothing is jumped.
#[allow(clippy::too_many_arguments)]
///
/// [builder cuts] A climb reads no world height offset ([`Flight::dy`] is the jump's, [`Flying`]): with [`exact_cuts`] a climb
/// flown on this thread is kept and given again for the same world, settings, take-off, way, lead, offsets but the height, and
/// cap, bit for bit. A press's four world-height neighbours ([`NEIGHBOUR_DY_M`]) are its own climb.
fn climb_flight(world: &Collision, s: &Settings, takeoff: Vec3, way: (f32, f32), lead: f32, n: Neighbour, kits: Kits) -> Option<Vec<FlightStep>> {
    use crate::grid::profile;
    let profiled = profile::on();
    let cap = if n.fastest { kits.fastest } else { kits.body };
    let key = exact_cuts().then(|| {
        let b = |v: Vec3| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()];
        (
            world.id(),
            s.bits(),
            b(takeoff),
            [way.0.to_bits(), way.1.to_bits(), lead.to_bits(), n.lead.to_bits(), n.side.to_bits(), n.turn.to_bits(), cap.to_bits()],
            // [tie-safe] `ties::kept_key`, as [`PrefixKey::ties`].
            crate::controller::ties::kept_key(),
        )
    });
    if let Some(key) = &key
        && let Some((kept, covered, tied)) = CLIMBS.with(|c| c.borrow().get(key).cloned())
    {
        if profiled {
            profile::add(profile::CLIMB_KEPT, 1, 0);
        }
        // Its flight's queries (its run-up's among them), for the memo job's box, as [`played_run_up`]'s.
        crate::controller::query_bound::replay(world.id(), covered);
        crate::controller::ties::replay(tied);
        return kept;
    }
    let began = profiled.then(std::time::Instant::now);
    let ((r, covered), tied) = crate::controller::ties::kept(|| match key {
        Some(_) => crate::controller::query_bound::recorded(world.id(), || climb_flown(world, s, takeoff, way, lead, n, kits)),
        None => (climb_flown(world, s, takeoff, way, lead, n, kits), None),
    });
    if let Some(began) = began {
        let ns = profile::nanos(began);
        profile::add(profile::CLIMB, 1, ns);
        if n.dy != 0.0 {
            profile::add(profile::DY_CLIMB, 1, ns);
        }
    }
    if let Some(key) = key {
        CLIMBS.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() >= CLIMBS_MAX {
                c.clear();
            }
            c.insert(key, (r.clone(), covered, tied));
        });
    }
    r
}

/// [builder cuts] What a climb is flown from ([`climb_flight`]): the world's number, the settings' bits, the take-off's bits, and
/// the way, lead, the neighbour's lead, side and turn, and the cap's bits.
type ClimbKey = (u64, [u32; 24], [u32; 3], [u32; 7], u8);

/// [builder cuts] The most climbs [`CLIMBS`] keeps on a thread before it starts again.
const CLIMBS_MAX: usize = 1 << 12;

thread_local! {
    /// [builder cuts] The climbs flown on this thread ([`climb_flight`]), each with the box its flight's queries of the world
    /// covered (`query_bound::recorded`).
    static CLIMBS: std::cell::RefCell<std::collections::HashMap<ClimbKey, Kept<Option<Vec<FlightStep>>>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// [`climb_flight`], flown.
fn climb_flown(world: &Collision, s: &Settings, takeoff: Vec3, way: (f32, f32), lead: f32, n: Neighbour, kits: Kits) -> Option<Vec<FlightStep>> {
    let flight = Flight { cap: if n.fastest { kits.fastest } else { kits.body }, dy: n.dy };
    let (c, sn) = (n.turn.cos(), n.turn.sin());
    let heading = (way.0 * c - way.1 * sn, way.0 * sn + way.1 * c);
    let at = press_point(takeoff, way, lead, n);
    // [body physics S5a] The run-up's own client body sprints on (forward and the sprint held): its blend and cap, not a constant
    // walk vector.
    use crate::motion::{self, Input, Kin, Pass};
    let RunUp { played: mut body, .. } = run_up(world, s, at, heading, flight.sprint_ms(), true)?;
    let (pass, yaw) = (Pass { world, settings: s }, motion::yaw_of(heading));
    let kin = Kin { level: flight.cap / WALK_CAP_MS, legs_broken: false };
    let keys = motion::keys::FORWARD | motion::keys::SPRINT;
    let mut steps = Vec::new();
    let mut up = 0;
    for k in 0..CLIMB_STEPS_MAX {
        let t = body.tick(&pass, kin, Input { keys, yaw });
        steps.push(FlightStep { n: k, feet: t.feet, in_jump: t.in_jump, on_ground: t.on_ground });
        up = if t.on_ground && t.feet.y > takeoff.y + s.step_height { up + 1 } else { 0 };
        if up == 2 {
            break;
        }
    }
    Some(steps)
}

/// [A385] The flights of one neighbour `n` of the press of `kind` at `lead` m before `takeoff` (the take-off floor's centre)
/// along `way` (flat, unit): one for a walk, one per sprint variant for a sprint, each from its run-up ([`run_up`], shared by
/// the variants) with the keys let go at the landing ([`STAY_KEYS`], [`STAY_STEPS`]). A sprint run-up under the cap presses the
/// client's short jump. None when the run-up does not fit.
#[allow(clippy::too_many_arguments)]
fn neighbour_flights(
    world: &Collision,
    s: &Settings,
    takeoff: Vec3,
    way: (f32, f32),
    kind: Kind,
    lead: f32,
    n: Neighbour,
    kits: Kits,
) -> Option<Vec<Vec<FlightStep>>> {
    neighbour_flights_for(world, s, takeoff, way, kind, lead, n, kits, Ground::Steps(STAY_STEPS))
}

/// [jump down] [`neighbour_flights`] with `ground` steps after the landing step instead of [`STAY_STEPS`] ([body physics S5a
/// fix] a count, or on until the body is down, [`Ground`]): a jump off an
/// edge high enough that the body is still in the air at the clip's `end_jump` falls on for them. The client ends the jump on
/// the clip's clock, not on ground contact (`end_jump` 0x7F050's callers are the landing states' `initialize` 0x3421F4,
/// 0x344104 and the stand-jump state's `finalize` 0x3373BB, each moved to by the clip's end; `on_ground` 0x7EF90 is read only
/// by the jump's gate 0x2FC285), and the fall after it is the walk branch's (`player_step` 0x7BDA0) with no air control
/// (`get_air_control_vector` 0x2D7990 only while the jump flag +2C70Ch is set; exactness `exe-movement-rules.md` section 6):
/// the ground steps [`fly_as`] runs. Not [`Kind::SprintHeld`]'s held steps or a climb, which take their own.
#[allow(clippy::too_many_arguments)]
fn neighbour_flights_for(
    world: &Collision,
    s: &Settings,
    takeoff: Vec3,
    way: (f32, f32),
    kind: Kind,
    lead: f32,
    n: Neighbour,
    kits: Kits,
    ground: Ground,
) -> Option<Vec<Vec<FlightStep>>> {
    let mut out = Vec::new();
    neighbour_flights_each(world, s, takeoff, way, kind, lead, n, kits, ground, &mut |st| {
        out.push(st);
        true
    })?;
    Some(out)
}

/// [builder cuts] [`neighbour_flights_for`]'s flights given one by one to `each`, in the same order (a sprint's variants in
/// [`sprint_variants`]' order), until `each` answers false: the variants after it are not flown. None when the run-up does not
/// fit (nothing given).
#[allow(clippy::too_many_arguments)]
fn neighbour_flights_each(
    world: &Collision,
    s: &Settings,
    takeoff: Vec3,
    way: (f32, f32),
    kind: Kind,
    lead: f32,
    n: Neighbour,
    kits: Kits,
    ground: Ground,
    each: &mut dyn FnMut(Vec<FlightStep>) -> bool,
) -> Option<()> {
    use crate::grid::profile;
    let profiled = profile::on();
    let fly = |b: &mut Controller, heading: (f32, f32), press: Press, flight: Flight, start: Start| {
        let began = profiled.then(std::time::Instant::now);
        let start = Some(start);
        let steps = match ground {
            Ground::Steps(n) => fly_as(world, s, b, heading, press, STAY_KEYS, n, flight, start),
            Ground::FallOn { drop } => fly_falling(world, s, b, heading, press, STAY_KEYS, flight, fall_on_steps(drop, b.gravity), start),
            Ground::WalkOn { keys } => fly_walking_on(world, s, b, heading, press, keys, flight, start),
        };
        if let Some(began) = began {
            let ns = profile::nanos(began);
            profile::add(profile::FLY, 1, ns);
            if matches!(press, Press::Sprint { .. }) {
                profile::add(profile::FLY_SPRINT, 1, ns);
            }
        }
        steps
    };
    // [builder profile] A world-height neighbour's run-up: the press's own (the height enters only the flight).
    let run_timed = |f: &dyn Fn() -> Option<RunUp>| {
        if !profiled || n.dy == 0.0 {
            return f();
        }
        let began = std::time::Instant::now();
        let r = f();
        profile::add(profile::DY_RUN_UP, 1, profile::nanos(began));
        r
    };
    let flight = Flight { cap: if n.fastest { kits.fastest } else { kits.body }, dy: n.dy };
    let (c, sn) = (n.turn.cos(), n.turn.sin());
    let heading = (way.0 * c - way.1 * sn, way.0 * sn + way.1 * c);
    let at = press_point(takeoff, way, lead, n);
    match kind {
        Kind::Walk => {
            let RunUp { body: mut b, speed, moving, .. } = run_timed(&|| run_up(world, s, at, heading, flight.cap, false))?;
            each(fly(&mut b, heading, Press::Walk { speed }, flight, Start { at, sprinting: false, moving }));
        }
        Kind::Climb => {
            each(climb_flight(world, s, takeoff, way, lead, n, kits)?);
        }
        Kind::Slow(steps) => {
            let RunUp { body: mut b, speed, moving, .. } = run_timed(&|| run_up_slow(world, s, at, heading, flight.cap, steps))?;
            each(fly(&mut b, heading, Press::Walk { speed }, flight, Start { at, sprinting: false, moving }));
        }
        Kind::Sprint | Kind::SprintHeld => {
            let run = run_timed(&|| run_up(world, s, at, heading, flight.sprint_ms(), true))?;
            for (leg, first_air_frame) in sprint_variants() {
                let press = if run.speed >= flight.cap {
                    Press::Sprint { speed: run.speed, leg, first_air_frame }
                } else {
                    Press::Walk { speed: run.speed }
                };
                let mut b = run.body;
                let start = Start { at, sprinting: true, moving: run.moving };
                let steps = if kind == Kind::SprintHeld {
                    profile::time(profile::FLY, || held_flight(world, s, &mut b, heading, press, flight, Some(start)))
                } else {
                    fly(&mut b, heading, press, flight, start)
                };
                if !each(steps) {
                    break;
                }
            }
        }
    }
    Some(())
}

/// [builder cuts] Whether every flight of one neighbour of a press lands (`lands` holds for each: every sprint variant): as
/// [`press_flights`] then `all`, but with [`exact_cuts`] a sprint's variants after the first that fails are not flown (the answer
/// is false whatever they do). The counts it gives are the full play's whatever the cuts ([`Landed`]), so a stat or a memo entry
/// that holds them is the same with the cuts on and off. None when the run-up does not fit.
#[allow(clippy::too_many_arguments)]
pub fn press_flights_land(
    world: &Collision,
    s: &Settings,
    takeoff: Vec3,
    way: (f32, f32),
    kind: Kind,
    lead: f32,
    n: Neighbour,
    kits: Kits,
    ground: Ground,
    lands: &dyn Fn(&[FlightStep]) -> bool,
) -> Option<Landed> {
    let cut = exact_cuts();
    let (mut all, mut flown, mut first_fail) = (true, 0usize, None);
    neighbour_flights_each(world, s, takeoff, way, kind, lead, n, kits, ground, &mut |st| {
        flown += 1;
        if all && !lands(&st) {
            all = false;
            first_fail = Some(flown);
        }
        all || !cut
    })?;
    // The full play's flights: a sprint flies every variant from its run-up ([`neighbour_flights_each`]), any other gait one.
    let flights = match kind {
        Kind::Sprint | Kind::SprintHeld => sprint_variants().count(),
        Kind::Walk | Kind::Slow(_) | Kind::Climb => flown,
    };
    Some(Landed { all, flights, after_fail: first_fail.map_or(0, |at| flights - at), flown })
}

/// [builder cuts] [`press_flights_land`]'s answer. Its counts are the full play's, the same with the cuts on and off, but
/// [`Self::flown`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landed {
    /// Every flight lands.
    pub all: bool,
    /// The flights the full play flies (a sprint: every variant).
    pub flights: usize,
    /// Of them, those after the first that failed: what [`exact_cuts`] does not fly.
    pub after_fail: usize,
    /// The flights flown here (fewer with the cuts on): for tests and the profile, never stored.
    pub flown: usize,
}

/// [A385] A flight's landing and its rest: after the jump's first air step, the first step out of the jump on which the client
/// has the body on the ground (`on_ground` 0x7EF90) and `on` holds (the caller's floor: a rim catch is on the ground on the
/// top's edge before the ground steps climb the rest), and the flight's last step, when the body is on the ground on every step
/// from the landing on (it stays: A385-FORMAT §1); None when it never lands so or leaves the ground after (it skims).
pub fn landing_and_rest(steps: &[FlightStep], on: impl Fn(&FlightStep) -> bool) -> Option<(FlightStep, FlightStep)> {
    // [body physics S5a] The one landing rule ([`crate::motion::verdict::landing`]).
    let landing = crate::motion::verdict::landing(steps, |f| f.in_jump, |f| f.on_ground, on)?;
    Some((steps[landing], steps[steps.len() - 1]))
}

/// [A385] A press's share (A385-FORMAT §2): of its [`NEIGHBOURS`] neighbours, how many land (`lands` holds for each of the
/// neighbour's flights: every sprint variant); a neighbour whose run-up does not fit does not land.
#[allow(clippy::too_many_arguments)]
pub fn score(
    world: &Collision,
    s: &Settings,
    takeoff: Vec3,
    way: (f32, f32),
    kind: Kind,
    lead: f32,
    kits: Kits,
    lands: impl Fn(&[FlightStep]) -> bool,
) -> u8 {
    neighbourhood()
        .into_iter()
        .filter(|&n| neighbour_flights(world, s, takeoff, way, kind, lead, n, kits).is_some_and(|f| f.iter().all(|st| lands(st))))
        .count() as u8
}

/// [body physics S6b] The flyer's entry points for the layers (the builder's passes): the run-up ending at a press point
/// ([`run_up`]).
pub fn run_up_to(world: &Collision, s: &Settings, press_at: Vec3, heading: (f32, f32), speed: f32, sprinting: bool) -> Option<RunUp> {
    run_up(world, s, press_at, heading, speed, sprinting)
}

/// [body physics S6b] The slow press's run-up ([`run_up_slow`]).
pub fn slow_run_up_to(world: &Collision, s: &Settings, press_at: Vec3, heading: (f32, f32), cap: f32, steps: u8) -> Option<RunUp> {
    run_up_slow(world, s, press_at, heading, cap, steps)
}

/// [body physics S6b] The flights of one neighbour of a press, with `ground` steps after the landing step
/// ([`neighbour_flights_for`]).
#[allow(clippy::too_many_arguments)]
pub fn press_flights(
    world: &Collision,
    s: &Settings,
    takeoff: Vec3,
    way: (f32, f32),
    kind: Kind,
    lead: f32,
    n: Neighbour,
    kits: Kits,
    ground: Ground,
) -> Option<Vec<Vec<FlightStep>>> {
    neighbour_flights_for(world, s, takeoff, way, kind, lead, n, kits, ground)
}

/// [body physics S6b] The flights of one neighbour of a press with the scoring flight's [`STAY_STEPS`] ([`neighbour_flights`]).
#[allow(clippy::too_many_arguments)]
pub fn press_flights_stay(
    world: &Collision,
    s: &Settings,
    takeoff: Vec3,
    way: (f32, f32),
    kind: Kind,
    lead: f32,
    n: Neighbour,
    kits: Kits,
) -> Option<Vec<Vec<FlightStep>>> {
    neighbour_flights(world, s, takeoff, way, kind, lead, n, kits)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [A388 step 3] The air control: the keys' unit direction at 1 m/s, none for no key and for forward alone in a sprint jump
    /// (rig rule 7; the exe review of #1938).
    #[test]
    fn the_air_control_is_the_keys_unit_direction_but_a_sprint_jumps_forward() {
        let walk = Press::Walk { speed: WALK_CAP_MS };
        let sprint = Press::Sprint { speed: 5.3, leg: Leg::Left, first_air_frame: 6.57 };
        assert_eq!(Flying::air_of(walk, 1, 0), (AIR_CONTROL_MS, 0.0));
        assert_eq!(Flying::air_of(walk, 0, 0), (0.0, 0.0));
        assert_eq!(Flying::air_of(walk, -1, 0), (-AIR_CONTROL_MS, 0.0));
        assert_eq!(Flying::air_of(sprint, 1, 0), (0.0, 0.0));
        let (a, r) = Flying::air_of(sprint, 1, 1);
        assert!((a - r).abs() < 1e-6 && (a.hypot(r) - AIR_CONTROL_MS).abs() < 1e-6, "{a} {r}");
        assert_eq!(Flying::air_of(walk, 0, -1), (0.0, -AIR_CONTROL_MS));
    }
    use crate::{Triangle, WalkerBehaviour};

    fn quad(tris: &mut Vec<Triangle>, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        tris.push(Triangle { v: [a, b, c], walker: WalkerBehaviour::BySlope });
        tris.push(Triangle { v: [a, c, d], walker: WalkerBehaviour::BySlope });
    }

    /// Ground at 0 for x < 5 and a block from x 5 to 12 whose top is `top` high (its face at x 5), 6 m wide.
    fn ledge(top: f32) -> Collision {
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-5.0, 0.0, -3.0), Vec3::new(-5.0, 0.0, 3.0), Vec3::new(5.0, 0.0, 3.0), Vec3::new(5.0, 0.0, -3.0));
        quad(&mut tris, Vec3::new(5.0, top, -3.0), Vec3::new(5.0, top, 3.0), Vec3::new(12.0, top, 3.0), Vec3::new(12.0, top, -3.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, -3.0), Vec3::new(5.0, top, -3.0), Vec3::new(5.0, top, 3.0), Vec3::new(5.0, 0.0, 3.0));
        let (caster, _) = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller();
        Collision::build(&tris).with_caster(caster)
    }

    /// [body physics S5a fix] A sprint jump off a 6 m edge is still in the air at the [`STAY_STEPS`] cut: cut there, a flight
    /// ends off the ground (it reads as no landing); with [`Ground::FallOn`] every variant falls on to the ground below and stays
    /// [`STAY_STEPS`] steps on it. A jump down by the cut (off a 0.5 m edge) flies the same steps either way, bit for bit.
    #[test]
    fn a_scoring_flight_off_a_deep_edge_falls_on_to_the_ground() {
        let s = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller().1;
        let kits = Kits { body: WALK_CAP_MS, fastest: WALK_CAP_MS };
        let own = neighbourhood()[0];
        let deep = ledge(6.0);
        let takeoff = Vec3::new(5.5, 6.0, 0.0);
        let fly = |world: &Collision, at: Vec3, kind: Kind, lead: f32, ground: Ground| {
            neighbour_flights_for(world, &s, at, (-1.0, 0.0), kind, lead, own, kits, ground).expect("a run-up")
        };
        let cut = fly(&deep, takeoff, Kind::Sprint, 1.0, Ground::Steps(STAY_STEPS));
        assert!(cut.iter().any(|st| !st.last().expect("steps").on_ground), "cut at STAY_STEPS, a variant is still falling");
        let fall = Ground::FallOn { drop: 7.0 };
        for st in &fly(&deep, takeoff, Kind::Sprint, 1.0, fall) {
            let last = st.last().expect("steps");
            assert!(st[st.len() - STAY_STEPS as usize..].iter().all(|f| f.on_ground), "{last:?}");
            assert!(last.feet.y.abs() < 0.05, "down on the ground below: {last:?}");
            assert!(landing_and_rest(st, |f| f.feet.y.abs() < 0.05).is_some(), "it lands and stays");
            assert!(st.len() <= (Press::Sprint { speed: 5.3, leg: Leg::Left, first_air_frame: 7.0 }.landing_n() + fall_on_steps(7.0, 9.8)) as usize + 1);
        }
        let low = ledge(0.5);
        let at = Vec3::new(5.5, 0.5, 0.0);
        assert_eq!(fly(&low, at, Kind::Walk, 0.5, Ground::Steps(STAY_STEPS)), fly(&low, at, Kind::Walk, 0.5, fall));
        // A shallow gap, level tops 1 m apart (the block's top at 0.5 over x 5..12 from a top at 0.5 over x < 4): unchanged.
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-5.0, 0.5, -3.0), Vec3::new(-5.0, 0.5, 3.0), Vec3::new(4.0, 0.5, 3.0), Vec3::new(4.0, 0.5, -3.0));
        quad(&mut tris, Vec3::new(4.0, -2.0, -3.0), Vec3::new(4.0, -2.0, 3.0), Vec3::new(5.0, -2.0, 3.0), Vec3::new(5.0, -2.0, -3.0));
        quad(&mut tris, Vec3::new(5.0, 0.5, -3.0), Vec3::new(5.0, 0.5, 3.0), Vec3::new(12.0, 0.5, 3.0), Vec3::new(12.0, 0.5, -3.0));
        let (caster, _) = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller();
        let gap = Collision::build(&tris).with_caster(caster);
        let at = Vec3::new(5.5, 0.5, 0.0);
        for kind in [Kind::Walk, Kind::Sprint] {
            assert_eq!(fly(&gap, at, kind, 1.0, Ground::Steps(STAY_STEPS)), fly(&gap, at, kind, 1.0, fall), "{kind:?} over a shallow gap");
        }
        // A rim press up onto a 1 m top from the ground before it (way (1, 0), the top's face at x 5): unchanged.
        let rim = ledge(1.0);
        let up = |ground: Ground| neighbour_flights_for(&rim, &s, Vec3::new(4.5, 0.0, 0.0), (1.0, 0.0), Kind::Sprint, 1.0, own, kits, ground);
        assert_eq!(up(Ground::Steps(STAY_STEPS)), up(fall), "a rim press onto a top");
    }

    /// [builder cuts] The kept run-ups, walk-up lengths and climbs give what a fresh play gives, bit for bit, for every gait,
    /// lead and neighbour (the world-height neighbours from the press's own kept run-up: their press point is the press's, bit
    /// for bit); and [`press_flights_land`] is "every flight lands" of [`press_flights`], with no more flights.
    #[test]
    fn the_exact_cuts_give_what_the_play_gives() {
        let s = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller().1;
        let kits = Kits { body: WALK_CAP_MS, fastest: WALK_CAP_MS * 1.11 };
        let own = neighbourhood()[0];
        let bits = |v: Vec3| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()];
        let mut kept_hits = 0;
        for top in [0.6, 1.0] {
            let world = ledge(top);
            let takeoff = Vec3::new(4.5, 0.0, 0.0);
            let lands = |st: &[FlightStep]| st.last().is_some_and(|f| f.on_ground && f.feet.y > top - 0.2);
            for kind in [Kind::Walk, Kind::Sprint, Kind::Slow(0), Kind::Slow(3), Kind::Climb] {
                for lead in [0.6, 1.0, 1.6] {
                    forget_kept();
                    let fresh: Vec<_> = neighbourhood()
                        .into_iter()
                        .map(|n| {
                            forget_kept();
                            neighbour_flights_for(&world, &s, takeoff, (1.0, 0.0), kind, lead, n, kits, Ground::Steps(STAY_STEPS))
                        })
                        .collect();
                    forget_kept();
                    for (n, fresh) in neighbourhood().into_iter().zip(&fresh) {
                        if n.dy != 0.0 {
                            assert_eq!(bits(press_point(takeoff, (1.0, 0.0), lead, n)), bits(press_point(takeoff, (1.0, 0.0), lead, own)));
                        }
                        let before = RUN_UPS.with(|k| k.borrow().len()) + CLIMBS.with(|k| k.borrow().len());
                        let kept = neighbour_flights_for(&world, &s, takeoff, (1.0, 0.0), kind, lead, n, kits, Ground::Steps(STAY_STEPS));
                        let after = RUN_UPS.with(|k| k.borrow().len()) + CLIMBS.with(|k| k.borrow().len());
                        if after == before {
                            kept_hits += 1;
                        }
                        assert_eq!(&kept, fresh, "{kind:?} lead {lead} {n:?} top {top}");
                        let landed = press_flights_land(&world, &s, takeoff, (1.0, 0.0), kind, lead, n, kits, Ground::Steps(STAY_STEPS), &lands);
                        assert_eq!(landed.map(|l| l.all), fresh.as_ref().map(|f| f.iter().all(|st| lands(st))), "{kind:?} lead {lead} {n:?}");
                        if let (Some(l), Some(f)) = (landed, fresh) {
                            // The counts are the full play's whatever the cuts; only `flown` is fewer.
                            assert_eq!(l.flights, f.len(), "{kind:?} lead {lead} {n:?}");
                            let first_fail = f.iter().position(|st| !lands(st));
                            assert_eq!(l.after_fail, first_fail.map_or(0, |p| f.len() - p - 1));
                            assert!(l.flown <= l.flights);
                        }
                    }
                }
            }
        }
        assert!(kept_hits > 0, "the height neighbours run up from the press's kept run-up");
        // A sprint whose third variant fails: the three after it are not flown (all six with the cuts off), the answer the same.
        let world = ledge(1.0);
        let seen = std::cell::Cell::new(0);
        let third_fails = |_: &[FlightStep]| {
            seen.set(seen.get() + 1);
            seen.get() != 3
        };
        let l = press_flights_land(&world, &s, Vec3::new(4.5, 0.0, 0.0), (1.0, 0.0), Kind::Sprint, 1.0, own, kits, Ground::Steps(STAY_STEPS), &third_fails)
            .expect("a run-up");
        assert!(!l.all);
        let variants = sprint_variants().count();
        assert_eq!((l.flights, l.after_fail), (variants, variants - 3), "the full play's counts, cuts on or off");
        assert_eq!(l.flown, if exact_cuts() { 3 } else { variants });
    }

    /// [#3301 review] A kept run-up or climb whose play queried the world out of a memo job's box marks the later job that takes
    /// it from the table, as its play marks the job that plays it (`query_bound::within`); a box that holds the play marks neither.
    #[test]
    fn a_kept_answer_marks_a_job_out_of_its_box_as_its_play_does() {
        use crate::controller::query_bound::{within, WorldBox};
        let s = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller().1;
        let kits = Kits { body: WALK_CAP_MS, fastest: WALK_CAP_MS * 1.11 };
        let own = neighbourhood()[0];
        let world = ledge(1.0);
        let takeoff = Vec3::new(4.5, 0.0, 0.0);
        let press = press_point(takeoff, (1.0, 0.0), 1.0, own);
        // A box round the press point alone: a run-up starts metres behind it. And one round the whole ledge. The kept functions
        // are asked themselves, so a second ask runs nothing but the table (no flight of its own to query the world).
        let tight = Some(WorldBox { world: world.id(), area: [press.x - 0.5, -0.5, press.x + 0.5, 0.5] });
        let wide = Some(WorldBox { world: world.id(), area: [-100.0, -100.0, 100.0, 100.0] });
        let kept = || RUN_UPS.with(|k| k.borrow().len()) + CLIMBS.with(|k| k.borrow().len());
        // Each answer as bits: whether there is one, and its speed or its last feet.
        let walk = || run_up(&world, &s, press, (1.0, 0.0), WALK_CAP_MS, false).map(|r| r.speed.to_bits());
        let sprint = || run_up(&world, &s, press, (1.0, 0.0), SPRINT_MS, true).map(|r| r.speed.to_bits());
        let climb = || climb_flight(&world, &s, takeoff, (1.0, 0.0), 1.0, own, kits).map(|f| f.last().map_or(0, |st| st.feet.y.to_bits()));
        type Ask<'a> = &'a dyn Fn() -> Option<u32>;
        let asks: [(&str, Ask); 3] = [("walk run-up", &walk), ("sprint run-up", &sprint), ("climb", &climb)];
        for (name, ask) in asks {
            forget_kept();
            let (played, played_out) = within(tight, ask);
            let before = kept();
            let (taken, taken_out) = within(tight, ask);
            if exact_cuts() {
                assert!(before > 0 && kept() == before, "{name}: the second job takes the kept answer");
            }
            assert_eq!(played, taken, "{name}");
            assert!(played_out.is_some(), "{name}: its play queries out of the box");
            assert!(taken_out.is_some(), "{name}: a job that takes the kept answer is marked as the one that played it");
            assert_eq!(within(wide, ask).1, None, "{name}: the wide box holds every query, kept or played");
        }
    }

    /// [#3301 re-review] A climb worked out while its run-up is already kept takes the run-up's box into its own (the hit's
    /// replay inside `query_bound::recorded`), so a job that later takes the climb from the table is marked for the run-up's
    /// queries: in a box that holds the climb's own steps but not its run-up, as its play is.
    #[test]
    fn a_kept_climb_takes_in_its_kept_run_ups_box() {
        use crate::controller::query_bound::{within, WorldBox};
        if !exact_cuts() {
            return; // nothing is kept: every ask plays (the test above covers the play)
        }
        let s = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller().1;
        let kits = Kits { body: WALK_CAP_MS, fastest: WALK_CAP_MS * 1.11 };
        let own = neighbourhood()[0];
        let world = ledge(1.0);
        let takeoff = Vec3::new(4.5, 0.0, 0.0);
        let press = press_point(takeoff, (1.0, 0.0), 1.0, own);
        let all = Some(WorldBox { world: world.id(), area: [-100.0, -100.0, 100.0, 100.0] });
        let union = |a: [f32; 4], b: [f32; 4]| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
        forget_kept();
        // The climb's run-up asked as `climb_flown` asks it, so it is kept before the climb is worked out.
        let flight = Flight { cap: kits.body, dy: 0.0 };
        within(all, || run_up(&world, &s, press, (1.0, 0.0), flight.sprint_ms(), true)).0.expect("a run-up to the ledge");
        let run_up_box = RUN_UPS.with(|k| k.borrow().values().filter_map(|(_, b, _)| *b).reduce(union)).expect("its queries' box");
        let kept_run_ups = RUN_UPS.with(|k| k.borrow().len());
        // The climb: worked out now, its run-up a hit.
        let (played, _) = within(all, || climb_flight(&world, &s, takeoff, (1.0, 0.0), 1.0, own, kits));
        assert_eq!(RUN_UPS.with(|k| k.borrow().len()), kept_run_ups, "the climb took its run-up from the table");
        let climb_box = CLIMBS.with(|k| k.borrow().values().find_map(|(_, b, _)| *b)).expect("the climb's box");
        assert_eq!(union(climb_box, run_up_box), climb_box, "the climb's box holds its kept run-up's");
        // A box from just ahead of where the run-up starts: it holds the climb's steps (from the press point on) and not the run-up.
        assert!(run_up_box[0] + 0.05 < press.x - 1.0, "the run-up starts behind the press point");
        let ahead = Some(WorldBox { world: world.id(), area: [run_up_box[0] + 0.05, -100.0, 100.0, 100.0] });
        let (taken, out) = within(ahead, || climb_flight(&world, &s, takeoff, (1.0, 0.0), 1.0, own, kits));
        assert_eq!(played, taken);
        assert!(out.is_some(), "a job that takes the climb is marked for its run-up's queries");
        // And a box that holds the run-up too marks nothing.
        let behind = Some(WorldBox { world: world.id(), area: [run_up_box[0] - 0.05, -100.0, 100.0, 100.0] });
        assert_eq!(within(behind, || climb_flight(&world, &s, takeoff, (1.0, 0.0), 1.0, own, kits)).1, None);
    }

    /// [builder cuts 2] A kept prefix's queries mark the job that takes it from the table, as flying it marks the job that flies
    /// it (`query_bound::within`): in a box that ends short of the prefix's far edge, the first query out of the box is the
    /// prefix's own box, asked again whole.
    #[test]
    fn a_kept_prefix_marks_the_job_that_takes_it() {
        use crate::controller::query_bound::{within, WorldBox};
        let s = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller().1;
        let kits = Kits { body: WALK_CAP_MS, fastest: WALK_CAP_MS * 1.11 };
        let own = neighbourhood()[0];
        let world = ledge(1.0);
        let takeoff = Vec3::new(4.5, 0.0, 0.0);
        let fly = || neighbour_flights_for(&world, &s, takeoff, (1.0, 0.0), Kind::Walk, 1.0, own, kits, Ground::Steps(STAY_STEPS));
        let all = Some(WorldBox { world: world.id(), area: [-100.0, -100.0, 100.0, 100.0] });
        forget_kept();
        PREFIX_OFF.set(false);
        let (flown, out) = within(all, fly);
        assert!(flown.is_some() && out.is_none(), "a flight, all of it in the box");
        let boxes: Vec<[f32; 4]> = PREFIXES.with(|p| p.borrow().values().filter_map(|prefix| prefix.covered).collect());
        let kept = PREFIXES.with(|p| p.borrow().len());
        assert!(kept > 0 && boxes.len() == kept, "every kept prefix has its queries' box: {} of {kept}", boxes.len());
        // A box that ends just short of every prefix's far edge: the run-ups before them are inside, the prefixes are not.
        let edge = boxes.iter().map(|b| b[2]).fold(f32::MAX, f32::min);
        let short = Some(WorldBox { world: world.id(), area: [-100.0, -100.0, edge - 0.05, 100.0] });
        let (taken, out) = within(short, fly);
        assert_eq!(PREFIXES.with(|p| p.borrow().len()), kept, "the flights took their prefixes from the table");
        assert_eq!(taken, flown);
        assert!(out.is_some_and(|out| boxes.contains(&out)), "the first query out of the box is a kept prefix's box: {out:?} of {boxes:?}");
        // And a box that holds the whole flight marks nothing.
        assert_eq!(within(all, fly).1, None);
    }

    /// [builder cuts 2] A flight from a kept prefix is the flight played whole, bit for bit: every gait, lead, neighbour and
    /// kind of ground steps, the first time (the prefix flown and kept) and again (every prefix given); and prefixes are given
    /// (a sprint's variants, a press's world-height neighbours).
    #[test]
    fn a_kept_prefix_gives_what_the_play_gives() {
        let s = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller().1;
        let kits = Kits { body: WALK_CAP_MS, fastest: WALK_CAP_MS * 1.11 };
        let grounds = [Ground::Steps(STAY_STEPS), Ground::FallOn { drop: 7.0 }, Ground::WalkOn { keys: crate::motion::keys::FORWARD }];
        let mut given = 0;
        for top in [0.6, 1.0] {
            let world = ledge(top);
            let takeoff = Vec3::new(4.5, 0.0, 0.0);
            for kind in [Kind::Walk, Kind::Sprint, Kind::SprintHeld, Kind::Slow(0), Kind::Slow(3)] {
                for lead in [0.6, 1.0, 1.6] {
                    for ground in grounds {
                        let fly = |n: Neighbour| neighbour_flights_for(&world, &s, takeoff, (1.0, 0.0), kind, lead, n, kits, ground);
                        forget_kept();
                        PREFIX_OFF.set(true);
                        let played: Vec<_> = neighbourhood().into_iter().map(fly).collect();
                        assert_eq!(PREFIXES.with(|p| p.borrow().len()), 0, "the play keeps no prefix");
                        PREFIX_OFF.set(false);
                        for pass in ["first", "again"] {
                            for (n, played) in neighbourhood().into_iter().zip(&played) {
                                let before = PREFIXES.with(|p| p.borrow().len());
                                let kept = fly(n);
                                assert_eq!(&kept, played, "{pass}: {kind:?} lead {lead} {n:?} top {top} {ground:?}");
                                if kept.is_some() && PREFIXES.with(|p| p.borrow().len()) == before {
                                    given += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(given > 0, "prefixes are given again");
        assert!(prefix_cuts(), "the cut is on by default");
    }

    /// [body physics S5a fix] A body on the ground at the [`STAY_STEPS`] cut but sliding (a steep ramp under the fall off a 6 m
    /// edge) is not down: [`Ground::FallOn`] flies it on until it is on the ground and still, below the ramp.
    #[test]
    fn a_flight_sliding_off_a_slope_at_the_cut_flies_on_until_still() {
        let s = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller().1;
        let kits = Kits { body: WALK_CAP_MS, fastest: WALK_CAP_MS };
        let mut tris = Vec::new();
        quad(&mut tris, Vec3::new(-5.0, 0.0, -3.0), Vec3::new(-5.0, 0.0, 3.0), Vec3::new(5.0, 0.0, 3.0), Vec3::new(5.0, 0.0, -3.0));
        quad(&mut tris, Vec3::new(5.0, 6.0, -3.0), Vec3::new(5.0, 6.0, 3.0), Vec3::new(12.0, 6.0, 3.0), Vec3::new(12.0, 6.0, -3.0));
        quad(&mut tris, Vec3::new(5.0, 0.0, -3.0), Vec3::new(5.0, 6.0, -3.0), Vec3::new(5.0, 6.0, 3.0), Vec3::new(5.0, 0.0, 3.0));
        quad(&mut tris, Vec3::new(1.0, 0.0, -3.0), Vec3::new(1.0, 0.0, 3.0), Vec3::new(2.5, 3.0, 3.0), Vec3::new(2.5, 3.0, -3.0));
        let (caster, _) = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller();
        let world = Collision::build(&tris).with_caster(caster);
        let flights = neighbour_flights_for(&world, &s, Vec3::new(5.5, 6.0, 0.0), (-1.0, 0.0), Kind::Sprint, 1.0, neighbourhood()[0], kits, Ground::FallOn { drop: 7.0 })
            .expect("a run-up");
        for st in &flights {
            let last = st.last().expect("steps");
            assert!(last.on_ground && last.feet.y < 0.05, "down on the ground below the ramp: {last:?}");
            let tail = &st[st.len() - STAY_STEPS as usize..];
            assert!(tail.windows(2).all(|w| (w[1].feet - w[0].feet).length() < crate::motion::verdict::STILL_M), "still at the end");
        }
    }

    /// [A385] A run-up whose start is over a lower level (a floor at 0 from x `edge` to 6, a level 3 m lower before it): the
    /// body put there comes to rest on the lower level and does not reach the press point on the take-off's floor, so no press
    /// is flown from a level the take-off is not on (owner-5 `mamayev-1808-lost-floors.md` §5.3: a sweep tool with no test at the
    /// press flew 754 such). With the take-off's floor long enough for the run-up, it is made.
    #[test]
    fn a_run_up_starts_on_the_take_offs_own_level() {
        let world = |edge: f32| {
            let mut tris = Vec::new();
            quad(&mut tris, Vec3::new(-5.0, -3.0, -3.0), Vec3::new(-5.0, -3.0, 3.0), Vec3::new(edge, -3.0, 3.0), Vec3::new(edge, -3.0, -3.0));
            quad(&mut tris, Vec3::new(edge, 0.0, -3.0), Vec3::new(edge, 0.0, 3.0), Vec3::new(6.0, 0.0, 3.0), Vec3::new(6.0, 0.0, -3.0));
            quad(&mut tris, Vec3::new(edge, -3.0, -3.0), Vec3::new(edge, 0.0, -3.0), Vec3::new(edge, 0.0, 3.0), Vec3::new(edge, -3.0, 3.0));
            let (caster, _) = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller();
            Collision::build(&tris).with_caster(caster)
        };
        let press = Vec3::new(4.9, 0.0, 0.0);
        let s = settings();
        assert!(run_up(&world(4.75), &s, press, (1.0, 0.0), WALK_CAP_MS, false).is_none(), "a start over the lower level");
        assert!(run_up(&world(1.0), &s, press, (1.0, 0.0), WALK_CAP_MS, false).is_some(), "a start on the take-off's floor");
    }

    /// [S1] A body sprinting at a ledge 0.90 or 1.10 m high climbs onto it with no jump (owner-5 F3); a walking one is held at
    /// 0.90; nothing climbs 1.30.
    #[test]
    fn a_sprinting_body_climbs_a_ledge_to_1_15_m() {
        let kits = Kits { body: WALK_CAP_MS, fastest: WALK_CAP_MS };
        let own = neighbourhood()[0];
        for top in [0.90, 1.10, 1.30] {
            let steps = climb_flight(&ledge(top), &settings(), Vec3::new(4.5, 0.0, 0.0), (1.0, 0.0), 0.0, own, kits).expect("a run-up");
            let last = steps.last().unwrap();
            let up = last.on_ground && (last.feet.y - top).abs() < 0.05 && !steps.iter().any(|f| f.in_jump);
            assert_eq!(up, top < SPRINT_CLIMB_MAX_M, "{top}: {last:?}");
        }
    }

    /// The grid's controller settings (the exe caster's: the wall normal by rays).
    fn settings() -> Settings {
        crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller().1
    }

    /// Whether a jump pressed `d` m before the face of a `top` ledge with `press`, run up 2 m, stands on the top 4 ground steps
    /// after the landing step.
    fn lands(top: f32, d: f32, gait: Option<Gait>) -> bool {
        let world = ledge(top);
        let s = settings();
        let at = Vec3::new(5.0 - d, 0.0, 0.0);
        let steps = match gait {
            Some(g) => run_and_fly(&world, &s, at, (1.0, 0.0), g, 10),
            // A standing body: a run-up of no steps (put and come to rest at the point).
            None => played_run_up(&world, &s, at, (1.0, 0.0), WALK_CAP_MS, 0, 0)
                .map(|mut r| fly(&world, &s, &mut r.body, (1.0, 0.0), Press::Walk { speed: 0.0 }, Keys::BOT, 10)),
        };
        steps.is_some_and(|steps| {
            let end = steps.last().unwrap().feet;
            end.x > 5.0 && (end.y - top).abs() < 0.05
        })
    }

    /// The table of the rim rule on made ledges (printed; `cargo test -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn print_ledge_table() {
        for top in [1.0f32, 1.2, 1.3, 1.4, 1.5, 1.6, 1.65, 1.7, 1.8] {
            let mut row = format!("top {top:.2}:");
            for (name, gait) in [
                ("walk", Some(Gait::Walk)),
                ("stand", None),
                ("sprintL", Some(Gait::Sprint { leg: Leg::Left, first_air_frame: 7.0 })),
                ("sprintR", Some(Gait::Sprint { leg: Leg::Right, first_air_frame: 7.0 })),
            ] {
                let ok: Vec<String> = (0..40).map(|i| 0.05 * i as f32).filter(|&d| lands(top, d, gait)).map(|d| format!("{d:.2}")).collect();
                row += &format!(" | {name} {}", ok.join(","));
            }
            println!("{row}");
        }
    }

    /// The forward short jump from a 3.5 m/s walk on flat ground: the feet top out at the clip's apex less its rise before
    /// the take-off, +0.988 at step 11 (exactness's trace `Crec_walk_fwd`, `notes-mapflights.md` §2 C).
    #[test]
    fn a_walking_jump_on_flat_ground_tops_out_where_the_trace_does() {
        let world = ledge(5.0);
        let steps = run_and_fly(&world, &settings(), Vec3::new(0.0, 0.0, 0.0), (1.0, 0.0), Gait::Walk, 0).expect("a run-up");
        let top = steps.iter().max_by(|a, b| a.feet.y.total_cmp(&b.feet.y)).unwrap();
        assert_eq!(top.n, 11, "{steps:?}");
        assert!((top.feet.y - 0.988).abs() < 0.01, "{top:?}");
    }

    /// The clips' apexes as `clip_table.py` gives them: the short jump 0.998 at frame 16, the sprint 1.282 (left leg) and
    /// 1.350 (right leg) at frame 14.
    #[test]
    fn the_clips_rise_to_their_known_apexes() {
        let apex = |c: &'static ClipKeys| (0..=2400).map(|i| root(c, f64::from(i) / 100.0)[0]).fold(f64::MIN, f64::max);
        assert!((apex(&jump_clips::ON_SITE) - 0.998).abs() < 5e-4);
        assert!((apex(&jump_clips::ON_SITE_FWD) - 0.998).abs() < 5e-4);
        assert!((apex(&jump_clips::SPRINT_FROM_LEFT_LEG) - 1.282).abs() < 5e-4);
        assert!((apex(&jump_clips::SPRINT_FROM_RIGHT_LEG) - 1.350).abs() < 5e-4);
        // The forward clip's travel at its end: 2.67 m (`SHORT_JUMP_AHEAD`'s last), the sprint 4.42 / 4.40.
        assert!((root(&jump_clips::ON_SITE_FWD, 24.0)[1] - 2.67).abs() < 5e-3);
        assert!((root(&jump_clips::SPRINT_FROM_LEFT_LEG, 24.0)[1] - 4.42).abs() < 5e-3);
    }

    /// This flyer against the exactness rig's own flights (`private/grid/rig/mapflights`, `mapflights batch`): its spec rows
    /// flown on the same map world (`Collision::build_exe`, the game's shapes), each row's end after 20 steps compared with the
    /// rig's. `RIG_MAP` (a format 6 map file), `RIG_SPEC` (`out/spec-*.txt`), `RIG_TSV` (its `out/flights-*.tsv`),
    /// `RIG_TOP` (`ylo,yhi`: the target's heights for the on-top count).
    #[test]
    #[ignore]
    fn compare_with_the_rig() {
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
        let map = crate::MapData::from_bytes(&std::fs::read(var("RIG_MAP")).unwrap()).unwrap();
        // `RIG_WORLD=walker`: the map's walker triangles with the grid's caster (the world the grid's checks run on).
        let world = if std::env::var("RIG_WORLD").as_deref() == Ok("walker") {
            let (caster, _) = crate::Body { exe_collision: true, start_witness: true, ..crate::Body::client() }.controller();
            Collision::build(&map.walker_triangles()).with_caster(caster)
        } else {
            Collision::build_exe(&map).expect("a format 6 map")
        };
        let s = Settings { wall_normal: crate::controller::tick::WallNormal::Rays, ..Settings::LIVE };
        let top: Vec<f32> = var("RIG_TOP").split(',').map(|v| v.parse().unwrap()).collect();
        let tsv = std::fs::read_to_string(var("RIG_TSV")).unwrap();
        let header: Vec<&str> = tsv.lines().find(|l| l.starts_with("# mode\tlabel\tgait")).unwrap()[2..].split('\t').collect();
        let col = |name: &str| header.iter().position(|&h| h == name).unwrap();
        let rig: std::collections::HashMap<String, Vec<String>> = tsv
            .lines()
            .filter(|l| l.starts_with("jump\t"))
            .map(|l| {
                let w: Vec<String> = l.split('\t').map(str::to_string).collect();
                (w[1].clone(), w)
            })
            .collect();
        let (mut rows, mut same_mm, mut same_cm, mut mine_on, mut rig_on, mut both_on) = (0, 0, 0, 0, 0, 0);
        for line in std::fs::read_to_string(var("RIG_SPEC")).unwrap().lines() {
            let w: Vec<&str> = line.split('#').next().unwrap().split_whitespace().collect();
            if w.first() != Some(&"jump") {
                continue;
            }
            let f = |i: usize| w[i].parse::<f32>().unwrap();
            let feet = Vec3::new(f(2), f(3), f(4));
            let l = f(5).hypot(f(6));
            let heading = (f(5) / l, f(6) / l);
            let leg = if w[8] == "l" { Leg::Left } else { Leg::Right };
            let keys = Keys { air_forward: w[10] == "fwd", held_after: w[11] == "held" };
            let start = match w[7] {
                "stand" => played_run_up(&world, &s, feet, heading, WALK_CAP_MS, 0, 0),
                "walk" => run_up(&world, &s, feet, heading, WALK_CAP_MS, false),
                _ => run_up(&world, &s, feet, heading, 5.3, true),
            };
            let Some(r) = rig.get(w[1]) else { continue };
            rows += 1;
            let Some(RunUp { body: mut c, speed: v, .. }) = start else {
                if r[6] == "no_run_up" {
                    same_mm += 1;
                    same_cm += 1;
                }
                continue;
            };
            if r[6] == "no_run_up" {
                continue;
            }
            let press = if w[7] == "sprint" && v >= WALK_CAP_MS { Press::Sprint { speed: v, leg, first_air_frame: f(9) } } else { Press::Walk { speed: v } };
            let end = fly(&world, &s, &mut c, heading, press, keys, 20).last().unwrap().feet;
            let theirs = Vec3::new(r[col("end_x")].parse().unwrap(), r[col("end_y")].parse().unwrap(), r[col("end_z")].parse().unwrap());
            let d = (end - theirs).length();
            same_mm += usize::from(d < 2e-3);
            same_cm += usize::from(d < 1e-2);
            let on = |p: Vec3| (top[0]..=top[1]).contains(&p.y);
            mine_on += usize::from(on(end));
            rig_on += usize::from(on(theirs));
            both_on += usize::from(on(end) && on(theirs));
            if d >= 1e-2 {
                println!("differs {} by {d:.3}: mine ({:.3} {:.3} {:.3}) rig ({:.3} {:.3} {:.3})", w[1], end.x, end.y, end.z, theirs.x, theirs.y, theirs.z);
            }
        }
        println!("rows {rows}: within 2 mm {same_mm}, within 1 cm {same_cm}; on the top: mine {mine_on}, rig {rig_on}, both {both_on}");
    }
}
