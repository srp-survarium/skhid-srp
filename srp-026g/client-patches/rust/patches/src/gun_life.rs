//! Patch 484: a gun's life is Rust (docs/PLAN-RUST-ENGINE.md, part 2d): it is given to somebody, taken up, shot and put away,
//! and saved in a world.

#![forbid(unsafe_code)]

use crate::vostok::{Context, gun_life};

pub fn on_give(ctx: &mut Context<'_>) {
    gun_life::give(ctx);
}

pub fn on_start(ctx: &mut Context<'_>) {
    gun_life::start(ctx);
}

pub fn on_show(ctx: &mut Context<'_>) {
    gun_life::show(ctx);
}

pub fn on_put_away(ctx: &mut Context<'_>) {
    gun_life::put_away(ctx);
}

pub fn on_is_away(ctx: &mut Context<'_>) {
    gun_life::is_away(ctx);
}

pub fn on_is_usable(ctx: &mut Context<'_>) {
    gun_life::is_usable(ctx);
}

pub fn on_is_sprinting(ctx: &mut Context<'_>) {
    gun_life::is_sprinting(ctx);
}

pub fn on_user_dies(ctx: &mut Context<'_>) {
    gun_life::user_dies(ctx);
}

pub fn on_await_sprint(ctx: &mut Context<'_>) {
    gun_life::await_sprint(ctx);
}

pub fn on_sprint_over(ctx: &mut Context<'_>) {
    gun_life::sprint_over(ctx);
}

pub fn on_shoot(ctx: &mut Context<'_>) {
    gun_life::shoot(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    gun_life::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    gun_life::load(ctx);
}
