//! Patch 505: the statistics of a match and its scores are Rust (docs/PLAN-RUST-ENGINE.md, part 2a). `crates/game-core` says
//! what a kill, a hit or a trap counts; the counts stay where the game has them. The weapons' tables (patch 165) hear of
//! the same events here.

#![forbid(unsafe_code)]

use crate::vostok::{Context, match_statistics};

pub fn on_make(ctx: &mut Context<'_>) {
    match_statistics::make(ctx);
}

pub fn on_clear(ctx: &mut Context<'_>) {
    match_statistics::clear(ctx);
}

pub fn on_start_match(ctx: &mut Context<'_>) {
    match_statistics::start_match(ctx);
}

pub fn on_finish_match(ctx: &mut Context<'_>) {
    match_statistics::finish_match(ctx);
}

pub fn on_killed(ctx: &mut Context<'_>) {
    match_statistics::killed(ctx);
}

pub fn on_hit(ctx: &mut Context<'_>) {
    match_statistics::hit(ctx);
}

pub fn on_fired(ctx: &mut Context<'_>) {
    match_statistics::fired(ctx);
}

pub fn on_victory_item(ctx: &mut Context<'_>) {
    match_statistics::victory_item(ctx);
}

pub fn on_artefact(ctx: &mut Context<'_>) {
    match_statistics::artefact(ctx);
}

pub fn on_forget_damage(ctx: &mut Context<'_>) {
    match_statistics::forget_damage(ctx);
}

pub fn on_damage(ctx: &mut Context<'_>) {
    match_statistics::damage(ctx);
}

pub fn on_trap(ctx: &mut Context<'_>) {
    match_statistics::trap(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    match_statistics::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    match_statistics::load(ctx);
}

pub fn on_score(ctx: &mut Context<'_>) {
    match_statistics::score(ctx);
}

pub fn on_battery_counted(ctx: &mut Context<'_>) {
    match_statistics::battery_counted(ctx);
}
