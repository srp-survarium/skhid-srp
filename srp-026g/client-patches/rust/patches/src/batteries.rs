//! Patch 508: the rules of the batteries are Rust (docs/PLAN-RUST-ENGINE.md, part 2a), of the matches whose batteries lie on
//! the map from the start and of those where they appear one after the other. `crates/game-core` says which spawners they
//! get, when the next one appears and when the match ends; the batteries, the containers and the counts stay where the game
//! has them.

#![forbid(unsafe_code)]

use crate::vostok::{Context, batteries};

pub fn on_event(ctx: &mut Context<'_>) {
    batteries::event(ctx);
}

pub fn on_choose_first(ctx: &mut Context<'_>) {
    batteries::choose_first(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    batteries::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    batteries::load(ctx);
}

pub fn on_set_core(ctx: &mut Context<'_>) {
    batteries::set_core(ctx);
}

pub fn on_register_animations(ctx: &mut Context<'_>) {
    batteries::register_animations(ctx);
}

pub fn on_match_ready(ctx: &mut Context<'_>) {
    batteries::match_ready(ctx);
}

pub fn on_remove(ctx: &mut Context<'_>) {
    batteries::remove(ctx);
}

pub fn on_hud(ctx: &mut Context<'_>) {
    batteries::hud(ctx);
}

pub fn on_is_over(ctx: &mut Context<'_>) {
    batteries::is_over(ctx);
}

pub fn on_timed_tick(ctx: &mut Context<'_>) {
    batteries::timed_tick(ctx);
}

pub fn on_timed_save(ctx: &mut Context<'_>) {
    batteries::timed_save(ctx);
}

pub fn on_timed_load(ctx: &mut Context<'_>) {
    batteries::timed_load(ctx);
}

pub fn on_timed_set_core(ctx: &mut Context<'_>) {
    batteries::timed_set_core(ctx);
}

pub fn on_choose_balanced(ctx: &mut Context<'_>) {
    batteries::choose_balanced(ctx);
}

pub fn on_timed_hud(ctx: &mut Context<'_>) {
    batteries::timed_hud(ctx);
}
