//! Patch 515: a battery is Rust (docs/PLAN-RUST-ENGINE.md, part 2n): where it lies, who takes it, what its carrier does
//! with it and where it falls. To strike with one is patch 143's, whose clips and bullet are its own (battery_hit).

#![forbid(unsafe_code)]

use crate::vostok::battery::HearingBattery;
use crate::vostok::reload::AnimationEvent;
use crate::vostok::{Context, battery};

/// Whether a player can have it in their hands now,
pub fn on_can_take(ctx: &mut Context<'_>) {
    battery::can_take(ctx);
}

/// and whether they still can.
pub fn on_can_hold(ctx: &mut Context<'_>) {
    battery::can_hold(ctx);
}

/// Somebody has it:
pub fn on_give(ctx: &mut Context<'_>) {
    battery::give(ctx);
}

/// they take it,
pub fn on_taken(ctx: &mut Context<'_>) {
    battery::taken(ctx);
}

/// and they have it no more.
pub fn on_let_go(ctx: &mut Context<'_>) {
    battery::let_go(ctx);
}

/// A tick in somebody's hands,
pub fn on_tick(ctx: &mut Context<'_>) {
    battery::tick(ctx);
}

/// whether something else can be in them,
pub fn on_can_go(ctx: &mut Context<'_>) {
    battery::can_go(ctx);
}

/// and whether it is neither being taken nor put away.
pub fn on_is_carried(ctx: &mut Context<'_>) {
    battery::is_carried(ctx);
}

/// Where it is,
pub fn on_place(ctx: &mut Context<'_>) {
    battery::place(ctx);
}

/// and is put.
pub fn on_stand(ctx: &mut Context<'_>) {
    battery::stand(ctx);
}

/// It comes into the physics world
pub fn on_enter(ctx: &mut Context<'_>) {
    battery::enter(ctx);
}

/// and leaves it:
pub fn on_leave(ctx: &mut Context<'_>) {
    battery::leave(ctx);
}

/// It is of no container any more,
pub fn on_taken_out(ctx: &mut Context<'_>) {
    battery::taken_out(ctx);
}

/// its user has it from where it lay.
pub fn on_picked_up(ctx: &mut Context<'_>) {
    battery::picked_up(ctx);
}

/// It lies where they let it go,
pub fn on_drop(ctx: &mut Context<'_>) {
    battery::drop(ctx);
}

/// falls when they moved,
pub fn on_falls(ctx: &mut Context<'_>) {
    battery::falls(ctx);
}

/// and is asked at each step where it is.
pub fn on_lies(ctx: &mut Context<'_>) {
    battery::lies(ctx);
}

/// A world is saved with it
pub fn on_save(ctx: &mut Context<'_>) {
    battery::save(ctx);
}

/// and loaded.
pub fn on_load(ctx: &mut Context<'_>) {
    battery::load(ctx);
}

/// Whether a player who looks at it can take it,
pub fn on_can_use(ctx: &mut Context<'_>) {
    battery::can_use(ctx);
}

/// what they read,
pub fn on_use_info(ctx: &mut Context<'_>) {
    battery::use_info(ctx);
}

/// how they begin
pub fn on_use_begins(ctx: &mut Context<'_>) {
    battery::use_begins(ctx);
}

/// and go on.
pub fn on_use_goes_on(ctx: &mut Context<'_>) {
    battery::use_goes_on(ctx);
}

/// A player sees it.
pub fn on_found(ctx: &mut Context<'_>) {
    battery::found(ctx);
}

/// Which the game's do not read.
const HEARD: u32 = 0;

/// A clip of its carrier's is over.
pub fn on_clip_over(state: &HearingBattery<'_>, event: &AnimationEvent<'_>) -> u32 {
    state.clip_is_over(event);
    HEARD
}
