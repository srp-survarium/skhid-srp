//! Patch 419: true pneumatic pressure (Tikhar, Flamethrower), electromagnetic
//! capacitor charge (Railgun / Hellbreath), and clockwork spring + twin-barrel
//! spin/heat (Gatling) mechanisms.
//!
//! Pure safe dispatch over `vostok::mechanism`.

#![forbid(unsafe_code)]

use crate::vostok::clock::FrameClock;
use crate::vostok::mechanism;
use crate::vostok::{
    Context, Flow, Lock, MetroMechanismOnCanAimExit, MetroMechanismOnCanReloadExit,
    MetroMechanismOnCanSprintExit, MetroMechanismOnGatlingPoseExit,
    MetroMechanismOnReloadPredExit, MetroMechanismOnWantFireExit, NoExit,
};

struct LocalHoldState {
    clock: FrameClock,
    hold_r_ms: f32,
    was_r_held: bool,
    in_reload_ms: f32,
}

static LOCAL_HOLD: Lock<LocalHoldState> = Lock::new(LocalHoldState {
    clock: FrameClock::UNSTARTED,
    hold_r_ms: 0.0,
    was_r_held: false,
    in_reload_ms: 0.0,
});

pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_weapon_made(ctx);
    Flow::Continue
}

pub fn on_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_weapon_destroyed(ctx);
    Flow::Continue
}

pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_weapon_deactivate(ctx);
    Flow::Continue
}

pub fn on_serialize(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_serialize(ctx);
    Flow::Continue
}

pub fn on_deserialize(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_deserialize(ctx);
    Flow::Continue
}

pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_tick(ctx);
    Flow::Continue
}

pub fn on_can_aim(ctx: &mut Context<'_>) -> Flow<MetroMechanismOnCanAimExit> {
    if mechanism::should_deny_aim(ctx) {
        Flow::Exit(MetroMechanismOnCanAimExit::Deny)
    } else {
        Flow::Continue
    }
}

pub fn on_can_sprint(ctx: &mut Context<'_>) -> Flow<MetroMechanismOnCanSprintExit> {
    if mechanism::should_deny_sprint(ctx) {
        Flow::Exit(MetroMechanismOnCanSprintExit::Deny)
    } else {
        Flow::Continue
    }
}

pub fn on_want_fire(ctx: &mut Context<'_>) -> Flow<MetroMechanismOnWantFireExit> {
    if mechanism::should_reject_fire(ctx) {
        Flow::Exit(MetroMechanismOnWantFireExit::Reject)
    } else {
        Flow::Continue
    }
}

pub fn on_fire_loop_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_fire_loop_end(ctx);
    Flow::Continue
}

pub fn on_muzzle_speed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_muzzle_speed(ctx);
    Flow::Continue
}

pub fn on_shot_cost(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_shot_cost(ctx);
    Flow::Continue
}

pub fn on_bullet_init(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_bullet_init(ctx);
    Flow::Continue
}

pub fn on_pierce_clamp(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::on_pierce_clamp(ctx);
    Flow::Continue
}

pub fn on_can_reload(ctx: &mut Context<'_>) -> Flow<MetroMechanismOnCanReloadExit> {
    if mechanism::should_allow_reload(ctx) {
        Flow::Exit(MetroMechanismOnCanReloadExit::Allow)
    } else {
        Flow::Continue
    }
}

pub fn on_reload_pred(ctx: &mut Context<'_>) -> Flow<MetroMechanismOnReloadPredExit> {
    if mechanism::should_enter_reload_pred(ctx) {
        Flow::Exit(MetroMechanismOnReloadPredExit::Enter)
    } else {
        Flow::Continue
    }
}

pub fn on_speed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::apply_movement_speed(ctx);
    Flow::Continue
}

pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let (mut hold_r_ms, mut was_r_held, mut in_reload_ms, dt) = LOCAL_HOLD.with(thread, |local| {
        let dt = local.clock.tick(thread).clamp(0.0, 0.1);
        (local.hold_r_ms, local.was_r_held, local.in_reload_ms, dt)
    });
    mechanism::synthesize_pump_input(ctx, &mut hold_r_ms, &mut was_r_held, &mut in_reload_ms, dt);
    LOCAL_HOLD.with(ctx.thread(), |local| {
        local.hold_r_ms = hold_r_ms;
        local.was_r_held = was_r_held;
        local.in_reload_ms = in_reload_ms;
    });
    Flow::Continue
}

pub fn on_gatling_pose(ctx: &mut Context<'_>) -> Flow<MetroMechanismOnGatlingPoseExit> {
    if mechanism::submit_gatling_pose(ctx) {
        Flow::Exit(MetroMechanismOnGatlingPoseExit::Submitted)
    } else {
        Flow::Continue
    }
}

pub fn on_pump_sound(ctx: &mut Context<'_>) -> Flow<NoExit> {
    mechanism::select_pump_sound(ctx);
    Flow::Continue
}
