//! Patch 486: how a player stands and moves is Rust (docs/PLAN-RUST-ENGINE.md, part 2f): they stand, run, sprint, crouch, jump
//! and die, at the speed their kit, their gun and their wounds leave them.

#![forbid(unsafe_code)]

use crate::vostok::posture::{HearingMoves, HearingPart, HearingPosture};
use crate::vostok::reload::AnimationEvent;
use crate::vostok::{Context, pace, posture};

/// Which the game's do not read.
const HEARD: u32 = 0;

pub fn on_tick(ctx: &mut Context<'_>) {
    posture::tick(ctx);
}

pub fn on_start(ctx: &mut Context<'_>) {
    posture::start(ctx);
}

pub fn on_listen(ctx: &mut Context<'_>) {
    posture::listen(ctx);
}

pub fn on_stop(ctx: &mut Context<'_>) {
    posture::stop(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    posture::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    posture::load(ctx);
}

pub fn on_step(moves: &HearingMoves<'_>, event: &AnimationEvent<'_>) -> u32 {
    moves.steps(event);
    HEARD
}

pub fn on_dead(state: &HearingPosture<'_>, event: &AnimationEvent<'_>) -> u32 {
    state.is_dead(event);
    HEARD
}

pub fn on_clip_over(part: &HearingPart<'_>, event: &AnimationEvent<'_>) -> u32 {
    part.clip_is_over(event);
    HEARD
}

pub fn on_takes_off(part: &HearingPart<'_>, event: &AnimationEvent<'_>) -> u32 {
    part.takes_off(event);
    HEARD
}

pub fn on_landed(part: &HearingPart<'_>, event: &AnimationEvent<'_>) -> u32 {
    part.lands(event);
    HEARD
}

pub fn on_clips(ctx: &mut Context<'_>) {
    pace::clips(ctx);
}

pub fn on_steps(ctx: &mut Context<'_>) {
    pace::steps(ctx);
}

pub fn on_stagger(ctx: &mut Context<'_>) {
    pace::stagger(ctx);
}
