//! Patch 503: a Spring, a Lifebone and an Onyx are Rust (docs/PLAN-RUST-ENGINE.md, part 2i): what each gives the player who
//! has it, for how long after a press, and its place in a saved world.

#![forbid(unsafe_code)]

use crate::vostok::{Context, lifebone, onyx, spring};

pub fn on_spring_tick(ctx: &mut Context<'_>) {
    spring::tick(ctx);
}

pub fn on_spring_link(ctx: &mut Context<'_>) {
    spring::link(ctx);
}

pub fn on_spring_unlink(ctx: &mut Context<'_>) {
    spring::unlink(ctx);
}

pub fn on_spring_enable_active(ctx: &mut Context<'_>) {
    spring::enable_active(ctx);
}

pub fn on_spring_unlink_active(ctx: &mut Context<'_>) {
    spring::unlink_active(ctx);
}

pub fn on_spring_is_over(ctx: &mut Context<'_>) {
    spring::is_over(ctx);
}

pub fn on_spring_save(ctx: &mut Context<'_>) {
    spring::save(ctx);
}

pub fn on_spring_load(ctx: &mut Context<'_>) {
    spring::load(ctx);
}

pub fn on_spring_shown(ctx: &mut Context<'_>) {
    spring::shown(ctx);
}

pub fn on_lifebone_tick(ctx: &mut Context<'_>) {
    lifebone::tick(ctx);
}

pub fn on_lifebone_enable_passive(ctx: &mut Context<'_>) {
    lifebone::enable_passive(ctx);
}

pub fn on_lifebone_disable_passive(ctx: &mut Context<'_>) {
    lifebone::disable_passive(ctx);
}

pub fn on_lifebone_enable_active(ctx: &mut Context<'_>) {
    lifebone::enable_active(ctx);
}

pub fn on_lifebone_disable_active(ctx: &mut Context<'_>) {
    lifebone::disable_active(ctx);
}

pub fn on_lifebone_is_over(ctx: &mut Context<'_>) {
    lifebone::is_over(ctx);
}

pub fn on_lifebone_save(ctx: &mut Context<'_>) {
    lifebone::save(ctx);
}

pub fn on_lifebone_load(ctx: &mut Context<'_>) {
    lifebone::load(ctx);
}

pub fn on_lifebone_shown(ctx: &mut Context<'_>) {
    lifebone::shown(ctx);
}

pub fn on_lifebone_regenerate(ctx: &mut Context<'_>) {
    lifebone::regenerate(ctx);
}

pub fn on_onyx_tick(ctx: &mut Context<'_>) {
    onyx::tick(ctx);
}

pub fn on_onyx_enable_passive(ctx: &mut Context<'_>) {
    onyx::enable_passive(ctx);
}

pub fn on_onyx_disable_passive(ctx: &mut Context<'_>) {
    onyx::disable_passive(ctx);
}

pub fn on_onyx_enable_active(ctx: &mut Context<'_>) {
    onyx::enable_active(ctx);
}

pub fn on_onyx_disable_active(ctx: &mut Context<'_>) {
    onyx::disable_active(ctx);
}

pub fn on_onyx_is_over(ctx: &mut Context<'_>) {
    onyx::is_over(ctx);
}

pub fn on_onyx_save(ctx: &mut Context<'_>) {
    onyx::save(ctx);
}

pub fn on_onyx_load(ctx: &mut Context<'_>) {
    onyx::load(ctx);
}

pub fn on_onyx_shown(ctx: &mut Context<'_>) {
    onyx::shown(ctx);
}

pub fn on_onyx_protect(ctx: &mut Context<'_>) {
    onyx::protect(ctx);
}
