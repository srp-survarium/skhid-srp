//! Patch 507: the rules of a match's time, of its tickets, and of its kills and deaths are Rust (docs/PLAN-RUST-ENGINE.md,
//! part 2j). `crates/game-core` says when a match begins and ends, what a death costs and who is ahead; the clock, the
//! tickets and the counts stay where the game has them.

#![forbid(unsafe_code)]

use crate::vostok::{Context, match_rules};

pub fn on_time_ready(ctx: &mut Context<'_>) {
    match_rules::time_ready(ctx);
}

pub fn on_time_tick(ctx: &mut Context<'_>) {
    match_rules::time_tick(ctx);
}

pub fn on_time_save(ctx: &mut Context<'_>) {
    match_rules::time_save(ctx);
}

pub fn on_time_load(ctx: &mut Context<'_>) {
    match_rules::time_load(ctx);
}

pub fn on_time_set_core(ctx: &mut Context<'_>) {
    match_rules::time_set_core(ctx);
}

pub fn on_time_entered(ctx: &mut Context<'_>) {
    match_rules::time_entered(ctx);
}

pub fn on_time_left(ctx: &mut Context<'_>) {
    match_rules::time_left(ctx);
}

pub fn on_time_step(ctx: &mut Context<'_>) {
    match_rules::time_step(ctx);
}

pub fn on_time_client_now(ctx: &mut Context<'_>) {
    match_rules::time_client_now(ctx);
}

pub fn on_time_is_over(ctx: &mut Context<'_>) {
    match_rules::time_is_over(ctx);
}

pub fn on_tdm_event(ctx: &mut Context<'_>) {
    match_rules::tdm_event(ctx);
}

pub fn on_tdm_entered(ctx: &mut Context<'_>) {
    match_rules::tdm_entered(ctx);
}

pub fn on_tdm_left(ctx: &mut Context<'_>) {
    match_rules::tdm_left(ctx);
}

pub fn on_tdm_set_core(ctx: &mut Context<'_>) {
    match_rules::tdm_set_core(ctx);
}

pub fn on_tdm_set_board(ctx: &mut Context<'_>) {
    match_rules::tdm_set_board(ctx);
}

pub fn on_tdm_save(ctx: &mut Context<'_>) {
    match_rules::tdm_save(ctx);
}

pub fn on_tdm_load(ctx: &mut Context<'_>) {
    match_rules::tdm_load(ctx);
}

pub fn on_tdm_hud(ctx: &mut Context<'_>) {
    match_rules::tdm_hud(ctx);
}

pub fn on_tdm_is_over(ctx: &mut Context<'_>) {
    match_rules::tdm_is_over(ctx);
}

pub fn on_kd_event(ctx: &mut Context<'_>) {
    match_rules::kd_event(ctx);
}

pub fn on_kd_save(ctx: &mut Context<'_>) {
    match_rules::kd_save(ctx);
}

pub fn on_kd_load(ctx: &mut Context<'_>) {
    match_rules::kd_load(ctx);
}

pub fn on_kd_hud(ctx: &mut Context<'_>) {
    match_rules::kd_hud(ctx);
}

pub fn on_kd_set_core(ctx: &mut Context<'_>) {
    match_rules::kd_set_core(ctx);
}

pub fn on_kd_entered(ctx: &mut Context<'_>) {
    match_rules::kd_entered(ctx);
}

pub fn on_kd_left(ctx: &mut Context<'_>) {
    match_rules::kd_left(ctx);
}
