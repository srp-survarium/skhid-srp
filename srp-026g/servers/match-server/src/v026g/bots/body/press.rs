//! The forecast of a jump's press ([`press_forecast`]): the walk to it, its flight and where the body comes to rest, and what a
//! match learned of each link ([`PressLearned`]).

use mapdata::{Vec3, WalkGrid};
use mapdata::controller::tick::TickInput;
use survarium::v026g::match_msgs::TICK_MS;

use super::super::kin::Kinematics;
use super::{ClientPress, Estimate, Fall, JumpGate, LOCATE_M, Role, Tick};
use super::advance::{StepWorld, advance};
use super::counters::kept_clock;
use super::kept::{Jump, crouch_input};
use crate::v026g::drive::key;

/// [press forecast] What the press forecast plays the body over: its movement model, its speed level and the grid (its client walker
/// gives the kept controller and the client's flight).
#[derive(Clone, Copy)]
pub(crate) struct PressWorld<'a> {
    pub(crate) kin: &'a Kinematics,
    pub(crate) level: f32,
    pub(crate) grid: &'a WalkGrid,
}

/// [press forecast] What the keys do after a forecast flight's landing step ([`press_forecast`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AfterLanding {
    /// Let go: the landing is held (the motor's `Ahead::let_go`).
    Hold,
    /// Forward held for `steps` ground steps after landing, then let go (`Takeoff::SprintHeld`, `jump::HELD_STEPS`).
    Held { steps: u32 },
    /// The walk keys stay held: the route walks on along the top.
    WalkOn,
}

/// [press forecast] A press to forecast from a body: the walk keys `walk` held on the ground (constant, no turn) for `press_in`
/// ticks, then held with the jump key on the next; forward through the flight (the bots' air key, `jump::Keys::BOT`); after the
/// landing step [`AfterLanding`]. The link from `take_off` to `landing` says where "up" is ([`is_up`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PressPlan {
    pub(crate) walk: u32,
    pub(crate) press_in: u32,
    pub(crate) take_off: Vec3,
    pub(crate) landing: Vec3,
    pub(crate) after: AfterLanding,
}

/// [press forecast] What a forecast press does ([`press_forecast`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PressOutcome {
    /// Up on the link's landing ([`is_up`]), on the ground on every stay step: where it rests.
    Lands { rest: Vec3 },
    /// Down on the ground, not up, short of the landing along the link.
    Short { rest: Vec3 },
    /// Down on the ground, not up, at or past the landing along the link.
    Over { rest: Vec3 },
    /// Still in the jump, or falling, at the forecast's end.
    NotDown { at: Vec3 },
    /// The press starts no flight of the client's (a side or back key, a crouched capsule, a body in the air, no client walker,
    /// the clip's jump configured): no forecast.
    NoFlight,
}

/// [press forecast] The match's forecasts of one poll: one chain or one flight ([`press_chain`], [`press_forecast`]) a poll for all
/// its bots, so the worst poll pays for one (design §5.4). The poll is set before each bot's drive ([`Self::begin`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PressToken {
    /// The poll now (the match clock's ms).
    poll: u32,
    /// The poll the last forecast was taken in.
    taken: Option<u32>,
}

impl PressToken {
    /// The poll of the match clock `poll` is under way.
    pub(crate) fn begin(&mut self, poll: u32) {
        self.poll = poll;
    }

    /// Whether this poll's forecast is still free without consuming it.
    pub(crate) fn available(&self) -> bool {
        self.taken != Some(self.poll)
    }

    /// Takes this poll's forecast: false when one was taken in it already.
    pub(crate) fn take(&mut self) -> bool {
        if self.taken == Some(self.poll) {
            return false;
        }
        self.taken = Some(self.poll);
        true
    }
}

/// [press forecast] What a match has learned of a pressed link at a walk cap (`motor::PressFlyer::learned`, design §9.5).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LinkLearned {
    pub(crate) walk_in: WalkIn,
    /// [press forecast, sprint pass] What a sprint walk-in found: with no run, later tries walk in at the cap.
    pub(crate) sprint_in: WalkIn,
    /// The lead (m before the take-off along the press's line) of the last press from rest that got up: rested at first.
    pub(crate) rest_lead: Option<f32>,
}

/// [press forecast] What a walk-in (at the cap, or at a sprint) found at a link ([`LinkLearned`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WalkIn {
    #[default]
    Unknown,
    /// Every candidate flown and no run of landing ticks: later tries go straight to the rest ask.
    NoRun,
}

/// [press forecast] The match's learned links ([`LinkLearned`]), keyed by the link's ends and the walk cap (cm, cm/s).
#[derive(Clone, Debug, Default)]
pub(crate) struct PressLearned(std::collections::HashMap<([i32; 3], [i32; 3], i32), LinkLearned>);

impl PressLearned {
    fn key(take_off: Vec3, landing: Vec3, cap: f32) -> ([i32; 3], [i32; 3], i32) {
        let cm = |v: f32| (v * 100.0).round() as i32;
        ([cm(take_off.x), cm(take_off.y), cm(take_off.z)], [cm(landing.x), cm(landing.y), cm(landing.z)], cm(cap))
    }

    pub(crate) fn get(&self, take_off: Vec3, landing: Vec3, cap: f32) -> LinkLearned {
        self.0.get(&Self::key(take_off, landing, cap)).copied().unwrap_or_default()
    }

    pub(crate) fn learn(&mut self, take_off: Vec3, landing: Vec3, cap: f32, learn: &mut dyn FnMut(&mut LinkLearned)) {
        learn(self.0.entry(Self::key(take_off, landing, cap)).or_default());
    }
}

/// [press forecast] The match's press forecast state: the poll's one forecast and the links learned.
#[derive(Clone, Debug, Default)]
pub(crate) struct PressMatch {
    pub(crate) token: PressToken,
    pub(crate) learned: PressLearned,
    /// The map's links that are too much for a slowed carrier (`path::strenuous_links`), listed at his first search.
    pub(crate) strenuous_links: std::sync::OnceLock<std::sync::Arc<mapdata::regions::ShutWalks>>,
    /// Those that a man on foot does not go (`on_foot::links_off_foot`), listed at the first search of one.
    pub(crate) links_off_foot: std::sync::OnceLock<std::sync::Arc<mapdata::regions::ShutWalks>>,
}

/// [press forecast] The steps a flight that ended in the air is followed down by its controller at most ([`press_forecast`]): 1 s,
/// a fall of 4.9 m from rest at the client's gravity (0.49 m/s a step).
pub(super) const PRESS_FALL_STEPS: u32 = 20;

/// [press forecast] The steps of the client's flight a forecast plays at most: the sprint jump's landing step (n = 18,
/// `SPRINT_LANDING_N`, `mapdata/controller/jump.rs`; the short jump's is 16) and the step it starts on.
pub(crate) const PRESS_FLIGHT_STEPS: u32 = 19;

/// [press forecast] The body `at` playing `keys` (constant, no turn) for `ticks` ticks, by the reckoning's own steps ([`Role::Press`]):
/// each tick's state, `at` first. The ground chain a press's candidates are flown from.
pub(crate) fn press_chain(at: &Estimate, keys: u32, ticks: u32, world: &PressWorld) -> Vec<Estimate> {
    let PressWorld { kin, level, grid } = *world;
    let over = StepWorld::forecast(kin, level, grid);
    let mut out = Vec::with_capacity(ticks as usize + 1);
    // [body physics S4] The reckoning's own body, the client's where it has one ([`client_walks`]).
    let mut at = *at;
    out.push(at);
    for _ in 0..ticks {
        at = advance(at, Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false }, &over, Role::Press, false);
        out.push(at);
    }
    out
}

/// [take-off rest] The most ticks a tap's let-go is followed to its rest ([`press_tap`]): 0.8 s, past the walk's 6-step blend.
pub(crate) const TAP_STOP_TICKS: u32 = 16;

/// [take-off rest] The body `at` holding `keys` (no turn) for `held` ticks, then no key until it is at rest (its speed under
/// `press_plan::SAME_VELOCITY_MS`, or [`TAP_STOP_TICKS`] ticks), by the reckoning's own steps ([`press_chain`]): where a tap from
/// rest leaves it (`motor::Sizing`).
pub(crate) fn press_tap(at: &Estimate, keys: u32, held: u32, world: &PressWorld) -> Estimate {
    let end = *press_chain(at, keys, held, world).last().expect("the chain holds its start");
    let stop = press_chain(&end, 0, TAP_STOP_TICKS, world);
    stop.iter()
        .skip(1)
        .find(|e| e.velocity[0].hypot(e.velocity[1]) < super::super::press_plan::SAME_VELOCITY_MS)
        .copied()
        .unwrap_or_else(|| *stop.last().expect("the chain holds its start"))
}

/// [press forecast] What the press `plan` does from the body `at`, played by the reckoning's own steps ([`Role::Press`]): the
/// ground chain to the press ([`press_chain`]), the press tick's ground step (the client's one-input lag), the client's own flight
/// to its landing step, then [`mapdata::controller::jump::STAY_STEPS`] steps on the ground (the builder's "lands and stays",
/// `landing_and_rest`). At most `press_in` + 1 + [`PRESS_FLIGHT_STEPS`] + 7 controller steps. The jump gate (stamina, legs, a hit's
/// hold) is the caller's: the forecast presses as if it were open.
pub(crate) fn press_forecast(at: &Estimate, plan: &PressPlan, world: &PressWorld) -> PressOutcome {
    let PressWorld { kin, level, grid } = *world;
    let over = StepWorld::forecast(kin, level, grid);
    let walk = plan.walk & !key::JUMP;
    let mut at = *press_chain(at, walk, plan.press_in, world).last().expect("the chain holds its start");
    let tick = |at: &Estimate, keys: u32| Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
    at = advance(at, tick(&at, walk | key::JUMP), &over, Role::Press, false);
    // [body physics S4] The client's body: the press waits for its next step ([`ClientPress`]); a sprint press is flown at each of
    // the client's six variants, and lands only when every one lands (as below).
    if at.client.is_some() {
        let Some(press) = at.client_due else {
            return PressOutcome::NoFlight;
        };
        if !client_body::sprints(press.keys) {
            return fly_pressed(at, plan, world);
        }
        let mut landed = None;
        for (leg, first_air_frame) in mapdata::controller::jump::sprint_variants() {
            match fly_pressed(Estimate { client_due: Some(ClientPress { leg, first_air_frame, ..press }), ..at }, plan, world) {
                PressOutcome::Lands { rest } => {
                    landed.get_or_insert(rest);
                }
                missed => return missed,
            }
        }
        return PressOutcome::Lands { rest: landed.expect("six variants flown") };
    }
    let Some(Jump::Flown(flown)) = at.arc else {
        return PressOutcome::NoFlight;
    };
    // [press forecast, sprint pass] The client picks a sprint jump's leg and its prepare's phase, not the bot (A385,
    // `jump::sprint_variants`): the press lands only when every variant lands, as the builder flies a sprint press. The first
    // variant that does not land is the outcome.
    if flown.sprints() {
        let mut landed = None;
        for (leg, frame) in mapdata::controller::jump::sprint_variants() {
            let variant = flown.sprint_variant(leg, frame).expect("a sprint jump not yet in the air");
            match fly_pressed(Estimate { arc: Some(Jump::Flown(variant)), ..at }, plan, world) {
                PressOutcome::Lands { rest } => {
                    landed.get_or_insert(rest);
                }
                missed => return missed,
            }
        }
        return PressOutcome::Lands { rest: landed.expect("six variants flown") };
    }
    fly_pressed(at, plan, world)
}

/// [press forecast] [`press_forecast`] from the press tick on: the body `at` in the client's flight, played to its landing step and
/// the stay steps after it.
fn fly_pressed(mut at: Estimate, plan: &PressPlan, world: &PressWorld) -> PressOutcome {
    let PressWorld { kin, level, grid } = *world;
    let over = StepWorld::forecast(kin, level, grid);
    let walk = plan.walk & !key::JUMP;
    let tick = |at: &Estimate, keys: u32| Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
    let air = walk & key::FORWARD;
    let (held_steps, stay) = match plan.after {
        AfterLanding::Hold => (0, 0),
        AfterLanding::Held { steps } => (steps, 0),
        AfterLanding::WalkOn => (0, walk),
    };
    let first_stay = if held_steps > 0 { key::FORWARD } else { stay };
    let mut steps = 0;
    while at.in_jump() && steps < PRESS_FLIGHT_STEPS {
        at = advance(at, tick(&at, air), &over, Role::Press, false);
        steps += 1;
    }
    if at.in_jump() {
        return PressOutcome::NotDown { at: at.feet };
    }
    // [landing walk] The keys after the landing are the landing tick's own input, as the builder's scoring flights let go at the
    // landing (`jump::STAY_KEYS`, exe-checked): a tick's input moves the step two ticks on, so the landing tick's air keys would
    // push the walk on toward the cap for a step after the landing's own (the gate bench's level_03 rim: 0.12 m further onto the
    // top, which the let-go client slid back off). The landing tick's step was the flight's, whatever its input.
    at.keys = first_stay;
    // [body physics S4] The client's body falls on by its own steps, no key, until it is down.
    if at.client.is_some() {
        let mut steps = 0;
        while at.fall != Fall::Ground && steps < PRESS_FALL_STEPS {
            at = advance(at, tick(&at, 0), &over, Role::Press, false);
            steps += 1;
        }
        if at.fall != Fall::Ground {
            return PressOutcome::NotDown { at: at.feet };
        }
        at.keys = first_stay;
    }
    // [body physics S4] Where the client's body came down: on a route that walks on (`AfterLanding::WalkOn`), a body down short on
    // a lower step walks up onto the landing in the stay steps, whereas the motor does not walk on from a short touchdown. For
    // `AfterLanding::Hold` and `AfterLanding::Held`, the settle or held steps carry the body onto sloped or stepped tops as the
    // grid builder scores them (`rim::rim_lands_on`), so only the settled rest is checked against `is_up`.
    let touchdown = at.client.map(|_| at.feet);
    // A flight that ended in the air (falling on): its controller falls on, no key, until it is on the ground, and the rest is
    // played from there. The grid's floor under the feet is not the client's where its controller has no ground (the suite's
    // S417: a gap's grid floor past its real edge, the exe fell 5.5 m; S109: a step's face, back to the start floor).
    if let (Fall::Falling { .. }, Some(mut kept)) = (at.fall, at.kept) {
        let start = kept.controller.feet();
        let input = TickInput { walk: Vec3::ZERO, air_control: Vec3::ZERO, crouch: crouch_input(0, false), sprinting: false };
        let mut down = false;
        for _ in 0..PRESS_FALL_STEPS {
            let timer = kept_clock::Timer::start();
            let notes = grid.kept_tick(&mut kept.controller, input);
            timer.stop(kept_clock::Of::Press);
            let Some(notes) = notes else {
                return PressOutcome::NoFlight;
            };
            if !notes.airborne {
                down = true;
                break;
            }
        }
        let feet = at.feet + (kept.controller.feet() - start);
        if !down {
            return PressOutcome::NotDown { at: feet };
        }
        kept.feet = feet;
        kept.airborne = false;
        at.feet = feet;
        at.node = grid.locate(feet, LOCATE_M).or(at.node);
        at.fall = Fall::Ground;
        at.velocity = [0.0, 0.0];
        at.kept = Some(kept);
    }
    let mut grounded = true;
    for _ in 0..held_steps {
        at = advance(at, tick(&at, key::FORWARD), &over, Role::Press, false);
        grounded &= at.fall == Fall::Ground && !at.in_jump();
    }
    for _ in 0..mapdata::controller::jump::STAY_STEPS {
        at = advance(at, tick(&at, stay), &over, Role::Press, false);
        grounded &= at.fall == Fall::Ground && !at.in_jump();
    }
    if at.fall != Fall::Ground || at.in_jump() {
        return PressOutcome::NotDown { at: at.feet };
    }
    // [landing walk] The rest's height is the kept controller's, the client's own: the reckoned feet stay on the grid's floor, which a
    // body sliding back off a sloped rim has left (the gate bench's level_03 rim: the grid's 1.84 against the exe's 1.66 and falling).
    let rest = match (at.client, at.kept) {
        // [body physics S4] The client's body's feet are its controller's.
        (Some(_), _) => at.feet,
        (None, Some(kept)) => Vec3::new(at.feet.x, kept.controller.feet().y, at.feet.z),
        (None, None) => at.feet,
    };
    let touched_up = match plan.after {
        AfterLanding::WalkOn => touchdown.is_none_or(|feet| is_up(feet, plan.take_off, plan.landing)),
        AfterLanding::Hold | AfterLanding::Held { .. } => true,
    };
    if grounded && touched_up && is_up(rest, plan.take_off, plan.landing) {
        return PressOutcome::Lands { rest };
    }
    let (dx, dz) = (plan.landing.x - plan.take_off.x, plan.landing.z - plan.take_off.z);
    let along = |p: Vec3| (p.x - plan.take_off.x) * dx + (p.z - plan.take_off.z) * dz;
    if along(rest) < along(plan.landing) { PressOutcome::Short { rest } } else { PressOutcome::Over { rest } }
}

/// Whether feet are up a jump from `take_off` to `landing`: within
/// `UP_NEAR_M` of the landing across, and under its floor by at most
/// `UP_M` and half the jump's rise (0.1 m for a jump that does not
/// rise), and past the jump's middle along its way (a jump over a gap is
/// made only across it).
pub(crate) fn is_up(feet: Vec3, take_off: Vec3, landing: Vec3) -> bool {
    // [body physics S4] The one verdict: the shared model's (`UP_NEAR_M` and `UP_M` are its `LANDS_FLAT_M` and `UP_UNDER_M`).
    client_body::verdict::up(feet, take_off, landing)
}
