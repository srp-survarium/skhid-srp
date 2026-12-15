//! The client's controller kept across the reckoned steps ([`KeptBody`]): its step, whether it is off the ground, the crouch
//! selector's state ([`Creep`]) and the jump it flies ([`FlownJump`]).

use mapdata::{NodeId, Vec3, WalkGrid};
use mapdata::controller::tick::{Controller, CrouchInput, TickInput};

use super::super::jump_arc::JumpArc;
use super::counters::{flown_jumps, kept_clock};
use super::slide::under_edge;
use crate::v026g::drive::key;
#[cfg(test)]
use super::counters::client_steps;

/// [A364 P9] A body's controller kept across ticks and the feet it last gave the reckoning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeptBody {
    pub(super) controller: Controller,
    pub(super) feet: Vec3,
    /// [A388] Its last step left the ground ([`KeptStep::airborne`]); false for a controller just set.
    pub(super) airborne: bool,
}

impl KeptBody {
    /// [lip fixpoint] Whether `other` is this kept body bit for bit. Every field is named (no `..`).
    pub(super) fn same_bits(&self, other: &Self) -> bool {
        let KeptBody { controller, feet, airborne } = self;
        controller.same_bits(&other.controller) && feet.same_bits(&other.feet) && *airborne == other.airborne
    }

    /// [A388] Whether its last step left the ground: the kept controller's verdict at the reckoned feet (the log's).
    pub(crate) fn airborne(&self) -> bool {
        self.airborne
    }

    /// [stand-in fidelity] The kept controller's own feet height, m: the height its steps leave to the grid ([`KeptStep::to`]).
    /// Tests only: the bench's stand-in body follows a climb the client's controller makes (a sprinting body up an edge to
    /// `jump::SPRINT_CLIMB_MAX_M`, over two steps) where the lattice's walk is held at the face, and falls by it.
    #[cfg(test)]
    pub(crate) fn height(&self) -> f32 {
        self.controller.feet().y
    }
}

/// [A364 P9] Feet this far (flat, m) from where the kept controller left them were placed by something else (a world's fix, a jump,
/// a fall, the grid stopping short): the controller is set anew there.
pub(crate) const KEPT_SAME_M: f32 = 0.05;

/// [A364 P9] One ground step of a kept controller ([`kept_step`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeptStep {
    /// Where its feet end, flat (the grid gives the height while it is on the ground).
    pub(crate) to: Vec3,
    /// [A388 step 2] The step left the ground: the client's `step_down` (0x7E1B0, port `controller::tick`) found no ground within the
    /// step under the capsule and it is airborne ([`mapdata::controller::tick::StepNotes::airborne`]).
    pub(crate) airborne: bool,
}

/// [A364 P9] One reckoned ground step of the kept controller from `feet`, asked to move `by` (flat): where its
/// feet end and whether it left the ground ([`KeptStep`]). None without the grid's walker. `clock`: whose step it is, for the CPU
/// line ([`kept_clock`]; the time counts a controller made anew here too).
pub(crate) fn kept_step(
    grid: &WalkGrid,
    kept: &mut Option<KeptBody>,
    feet: Vec3,
    by: Vec3,
    crouch: CrouchInput,
    sprinting: bool,
    clock: kept_clock::Of,
) -> Option<KeptStep> {
    let timer = kept_clock::Timer::start();
    let mut body = match kept.take() {
        Some(body) if body.feet.distance_xz(feet) <= KEPT_SAME_M => body,
        _ => {
            let controller = grid.kept_controller_at(feet)?;
            kept_clock::anew(clock);
            KeptBody { controller, feet, airborne: false }
        }
    };
    let input = TickInput {
        walk: Vec3::new(by.x, 0.0, by.z),
        air_control: Vec3::ZERO,
        crouch,
        sprinting,
    };
    let start = body.controller.feet();
    let notes = grid.kept_tick(&mut body.controller, input)?;
    // The wall time is the bench's own count too (`client_steps`).
    #[cfg_attr(not(test), allow(unused_variables))]
    let ns = timer.stop(clock);
    if crouch == (CrouchInput::Tested { key: false, legs_broken: true }) && clock == kept_clock::Of::Reckoning {
        kept_clock::legs_crouched();
    }
    #[cfg(test)]
    client_steps::kept(ns);
    // The controller's own move, from the reckoned feet: a controller set anew stands where the walk start placed it (out of the
    // faces it overlapped), which is no move of the body.
    let end = body.controller.feet();
    let to = Vec3::new(feet.x + end.x - start.x, feet.y, feet.z + end.z - start.z);
    body.feet = to;
    body.airborne = notes.airborne;
    *kept = Some(body);
    Some(KeptStep { to, airborne: notes.airborne })
}

/// [A388 (e) gap 16] The crouch a kept controller's step is handed (`CrouchInput::Tested`): the crouch key as `input_crouch`, and both
/// legs broken (the damage model's +388h == 2, from the world's leg wounds: [`LegGate::Stand`]), for which the client's logic asks
/// for the crouch whatever the key (0x2FBDF0 / 0x2FBE50).
pub(crate) fn crouch_input(keys: u32, legs_broken: bool) -> CrouchInput {
    CrouchInput::Tested { key: keys & key::CROUCH != 0, legs_broken }
}

/// [A388 step 2] Where a ground step whose kept controller left the ground ([`KeptStep::airborne`]) goes: the floor it falls onto,
/// the highest under the controller's feet `to` lower than a step under the top `top` and open above it ([`under_edge`]), and the
/// feet at `to` on it. None when no such floor is there (the body is held as the grid's edge has it until a world shows it), and
/// none while the client's walker still has ground within a step under `to` ([`WalkGrid::walker_ground_below`], A366's test): a
/// slow body's `step_down` looks only 0.05 m under its feet, so the exe finds no ground on most ticks down a ramp steeper than about
/// 16 degrees walking and on every stair or kerb (exe review of A388, 2026-11-15: a 25 degree slope at 3.5 m/s, no ground on 7
/// ticks of 8), while the body goes on down it. At a ledge the capsule's axis is already 0.18-0.25 m past the rim on its first
/// no-ground tick, with no walker ground under it: the walk-off comes on that same tick. [Phase 2] A grid without the client's walker
/// ([`WalkGrid::has_client_walker`]) cannot make the walker-ground test: [`KeptOff::NoWalker`], not a walk-off.
pub(crate) fn kept_off_ground(grid: &WalkGrid, to: Vec3, top: f32) -> KeptOff {
    let step = grid.body().step;
    if !grid.has_client_walker() {
        KeptOff::NoWalker
    } else if grid.walker_ground_below(to, top + WALKER_GROUND_OVER_M, WALKER_GROUND_OVER_M + step).is_some() {
        KeptOff::WalkerGround
    } else {
        match under_edge(grid, to, top, top - step) {
            Some(down) => KeptOff::Left(down, Vec3::new(to.x, grid.position(down).y, to.z)),
            None => KeptOff::NoFloor,
        }
    }
}

/// [A388 step 2] What a ground step whose kept controller left the ground does ([`kept_off_ground`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum KeptOff {
    /// It leaves its floor for this one, the feet there.
    Left(NodeId, Vec3),
    /// The client's walker still has ground within a step under the feet (a ramp, a stair): it stays on the grid's floors.
    WalkerGround,
    /// No floor under the feet to come down on: held as the grid's edge has it.
    NoFloor,
    /// The grid keeps no client walker ([`WalkGrid::with_client_walker`]): whether the client's body has ground under the feet is
    /// not known, so it stays on the grid's floors. A kept controller needs the walker, so the reckoning's steps never meet this;
    /// the lip guard's margin point can (a grid built without it).
    NoWalker,
}

/// [F42] The client's crouch selector state of a body with both legs broken, which decides whether its crouched move keys move it
/// (the selector's machine, `weapon_user_animations_selector` 0x2FAB70; the world saves it, `SelectorState`).
///
/// The client (PROVEN, the exe review and exactness, 2026-11-15): with both legs broken (`damage_model` +388h == 2) the crouch run
/// state's way out, `crouch_on_site` 0x2FBDF0, is true at once (0x2FBE05), and the crouch on-site state's, `crouch_run` 0x2FBE50, is
/// true with the crouch key and a move (forward xor back, or left xor right). Both states are ready at once (0x372420) and the
/// machine 0x38CA20 takes one transition a selector tick, so each selector tick flips run <-> on site. The selector ticks only on a
/// +33Eh event (`tick_animations` 0x2D8EE0; its own released-crouch test is skipped with +388h == 2, 0x2D8F00): any change of the
/// input's actions word, every bit (`apply_new_input` 0x2D8995 / 0x2D899D), the stagger's value moving (a hit, and its end 500 ms
/// later, `update_stagger` 0x2DBCD0), and events the reckoning does not see (a leg's movement value stepping with its health
/// 0x32AA85, the carried weight 0x2DAABA, the gun's aim transition arriving 0x2E0A59 and its ammo or selection 0x2E0B6E, a one-shot
/// clip's end 0x296BF0, an item change, death, the stamina tick's return 0x2D8FDC); no clock, and a looping crouch clip's interval
/// end is none (the crouch states subscribe no callback, 0x391C40). The forced crouch puts the body on site; the first event with
/// the crouch key and a move takes it to the run. The run state walks at the crouch walk, the on-site state stands; the change is the
/// movement's 0.3 s blend, nested ([`super::kin::Mixer::Layers`]). (Agreed by exactness and the exe review, 2026-11-15.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Creep {
    /// Not known (no world said since the reckoning lost it): moved as before, at the crouch walk.
    #[default]
    Unknown,
    /// The legs are not both broken: the keys move the body as always.
    Free,
    /// `player_logic_crouch_on_site_state`: the move keys do not move the body.
    OnSite,
    /// `player_logic_crouch_walk_state`: the move keys walk it.
    Run,
}

impl Creep {
    /// The world's selector state.
    pub(crate) fn of_selector(state: srp_validate::world::SelectorState) -> Self {
        match state {
            srp_validate::world::SelectorState::CrouchOnSite => Self::OnSite,
            srp_validate::world::SelectorState::CrouchWalk => Self::Run,
            _ => Self::Unknown,
        }
    }

    /// The state after the input `keys` with a selector `event` (a +33Eh event) or none: unbroken legs are [`Self::Free`]; the legs
    /// breaking put the body on site (the forced crouch); then each event flips run -> on site, and on site -> run when
    /// `crouch_run`'s test passes (the crouch key and a move; its "no room to stand" alternative is not reckoned).
    pub(super) fn next(self, keys: u32, event: bool, legs_broken: bool) -> Self {
        if !legs_broken {
            return Self::Free;
        }
        match (self, event) {
            (Self::Free, _) => Self::OnSite,
            (state, false) => state,
            (Self::Run, true) => Self::OnSite,
            (Self::OnSite, true) if keys & key::CROUCH != 0 && crouch_moves(keys) => Self::Run,
            (state, true) => state,
        }
    }

    /// The velocity a step under this state takes as its target: none on site, the keys' own otherwise.
    pub(super) fn target(self, keys_target: super::super::kin::Local) -> super::super::kin::Local {
        if self == Self::OnSite { [0.0, 0.0] } else { keys_target }
    }
}

/// [F42] The client's move test of `crouch_run` 0x2FBE50 (0x2FBE78..0x2FBE89): forward xor back, or left xor right.
fn crouch_moves(keys: u32) -> bool {
    let along = (keys & key::FORWARD != 0) != (keys & key::BACK != 0);
    let side = (keys & key::LEFT != 0) != (keys & key::RIGHT != 0);
    along || side
}

/// [A388 step 3] A jump in the reckoning: the clip's arc ([`JumpArc`]) or the client's own flight ([`FlownJump`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Jump {
    Clip(JumpArc),
    Flown(FlownJump),
}

/// [A388 step 3] A forward jump of the reckoning flown by the client's own jump from its kept controller ([`JumpFlight::Controller`]),
/// one step a reckoned tick (`controller::jump::Flying`, `WalkGrid::kept_fly_step`): each step with that tick's heading (the yaw
/// after the input before it, as the client turns each step, `apply_rotation` 0x2D8AD0) and its forward key's air control. At its
/// landing step the controller is the body's kept one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlownJump {
    flying: mapdata::controller::jump::Flying,
    /// The body and world it flies by ([`mapdata::controller::jump::Flight`]): a sprint press's variants are flown by it
    /// ([`Self::sprint_variant`]).
    flight: mapdata::controller::jump::Flight,
    /// The flying body: its controller, and the reckoned feet less the controller's (where the reckoning has the body against
    /// the controller's own feet, kept across the flight).
    body: KeptBody,
    shift: Vec3,
    /// Whose flight: its steps' clock ([`kept_clock`]); the reckoning's alone count in [`flown_jumps`].
    pub(super) clock: kept_clock::Of,
}

/// [A388 step 3] A step of a [`FlownJump`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FlownStep {
    /// In the air (or before the take-off, on the ground) at these feet.
    Air(Vec3),
    /// The landing step: its feet, whether it is on the ground, the controller after it, its vertical speed (m/s, up) and its
    /// walk straight ahead (m/s: the clip's last travel, `Flying::last_travel`), which the ground walk after the landing resumes
    /// from.
    Last { feet: Vec3, landed: bool, after: KeptBody, vertical: f32, travel: f32 },
}

impl FlownJump {
    /// The jump a reckoned body at `feet`, its kept controller `kept`, presses with `keys`, its last move `moved` m/s, at the speed
    /// level `level`: the client's kind (a sprint jump with forward and sprint held, none of back, fire, crouch or aim, and the
    /// last move at the walk cap or more; else the short jump at that move's speed). None for a press with a side or back key (the
    /// clip's: the flyer has the forward clips only) and without the grid's walker.
    pub(crate) fn pressed(grid: &WalkGrid, kept: Option<KeptBody>, feet: Vec3, keys: u32, moved: f32, level: f32, clock: kept_clock::Of) -> Option<Self> {
        use mapdata::controller::jump::{Flight, Flying, Leg, Press, SPRINT_FIRST_AIR_FRAMES, WALK_CAP_MS as CAP};
        let counted = clock == kept_clock::Of::Reckoning;
        if super::super::jump_arc::Direction::of(keys) != super::super::jump_arc::Direction::Forward {
            if counted {
                flown_jumps::count(flown_jumps::Kind::NotForward);
            }
            return None;
        }
        let body = match kept {
            Some(body) if body.feet.distance_xz(feet) <= KEPT_SAME_M => body,
            _ => {
                let controller = grid.kept_controller_at(feet)?;
                kept_clock::anew(clock);
                KeptBody { controller, feet, airborne: false }
            }
        };
        let cap = CAP * level;
        let sprint = keys & (key::FORWARD | key::SPRINT) == (key::FORWARD | key::SPRINT)
            && keys & (key::BACK | key::FIRE | key::CROUCH | key::AIM) == 0
            && moved >= cap;
        let press = if sprint {
            Press::Sprint { speed: moved, leg: Leg::Left, first_air_frame: SPRINT_FIRST_AIR_FRAMES[0] }
        } else {
            Press::Walk { speed: moved }
        };
        if counted {
            flown_jumps::count(if sprint { flown_jumps::Kind::Sprint } else { flown_jumps::Kind::Short });
        }
        let flight = Flight { cap, dy: 0.0 };
        Some(Self { flying: Flying::new(press, flight), flight, body, shift: feet - body.controller.feet(), clock })
    }

    /// [press forecast, sprint pass] Whether this is the client's sprint jump (not the short jump).
    pub(super) fn sprints(&self) -> bool {
        matches!(self.flying.press(), mapdata::controller::jump::Press::Sprint { .. })
    }

    /// [press forecast, sprint pass] This sprint jump, not yet in the air, off `leg` with its first air step ending at the clip
    /// frame `first_air_frame` (one of [`mapdata::controller::jump::sprint_variants`]); none for a short jump or one under way.
    pub(super) fn sprint_variant(&self, leg: mapdata::controller::jump::Leg, first_air_frame: f32) -> Option<Self> {
        use mapdata::controller::jump::{Flying, Press};
        match self.flying.press() {
            Press::Sprint { speed, .. } if self.flying.n() == 0 => {
                Some(Self { flying: Flying::new(Press::Sprint { speed, leg, first_air_frame }, self.flight), ..*self })
            }
            _ => None,
        }
    }

    /// The next step on `grid`: the walk in the heading `yaw` (the step's: after the input before its own, rig rule 7), the air
    /// control from the step's own input, its keys `air_keys` in its heading `air_yaw` (one input later than the walk's: rig rule 7,
    /// 1,392 of 1,392 air steps; the exe review of #1938). The controller turns both by the walk's heading, so the air control is
    /// handed over already turned into it. None without the grid's walker.
    pub(crate) fn step(&mut self, grid: &WalkGrid, yaw: f32, air_keys: u32, air_yaw: f32) -> Option<FlownStep> {
        let timer = kept_clock::Timer::start();
        let [fx, fz] = super::super::kin::forward(yaw);
        let sign = |plus, minus| i8::from(air_keys & plus != 0) - i8::from(air_keys & minus != 0);
        let (a, r) = mapdata::controller::jump::Flying::air_of(self.flying.press(), sign(key::FORWARD, key::BACK), sign(key::RIGHT, key::LEFT));
        // The air input's frame is `d` turned from the walk's (a positive yaw turns left): (a, r) there is
        // (a cos d + r sin d, r cos d - a sin d) in the walk's (ahead, right).
        let (sin, cos) = super::super::kin::wrap(air_yaw - yaw).sin_cos();
        let air = (a * cos + r * sin, r * cos - a * sin);
        let step = grid.kept_fly_step(&mut self.body.controller, &mut self.flying, (fx, fz), air)?;
        timer.stop(self.clock);
        let feet = step.feet + self.shift;
        if !self.flying.landed() {
            return Some(FlownStep::Air(feet));
        }
        let after = KeptBody { controller: self.body.controller, feet, airborne: !step.on_ground };
        Some(FlownStep::Last {
            feet,
            landed: step.on_ground,
            after,
            vertical: self.body.controller.velocity.y,
            travel: self.flying.last_travel(),
        })
    }
}

/// The walk cap, m/s: the speed at a press for the sprint jump (PROVEN, the sprint-jump RE 1.2).
pub(super) const WALK_CAP_MS: f32 = mapdata::controller::jump::WALK_CAP_MS;

/// [A366] How far over the body's height the walker's ground is looked for (a lip the capsule steps on).
pub(super) const WALKER_GROUND_OVER_M: f32 = 0.1;
