//! Patch 420: Flamethrower thermal cone, synchronized `FLM1` fire pools & burning DoT,
//! water extinguish, `effect_burning.options` UX, pooled fire VFX, and clustered unshadowed lights.

#![forbid(unsafe_code)]

use crate::vostok::flamethrower;
use crate::vostok::resources::{QueryResults, QueryTag};
use crate::vostok::{
    Context, Flow, MetroFlamethrowerOnEffectClockExit, MetroFlamethrowerOnInstantFireExit,
    NoExit, metro_flamethrower_on_loaded_entry,
};

pub fn on_instant_fire(ctx: &mut Context<'_>) -> Flow<MetroFlamethrowerOnInstantFireExit> {
    if flamethrower::on_instant_fire(ctx) {
        Flow::Exit(MetroFlamethrowerOnInstantFireExit::SkipEmit)
    } else {
        Flow::Continue
    }
}

pub fn on_player_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    flamethrower::on_player_tick(ctx);
    Flow::Continue
}

pub fn on_manager_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    flamethrower::on_manager_tick(ctx);
    Flow::Continue
}

pub fn on_history_saved(ctx: &mut Context<'_>) -> Flow<NoExit> {
    flamethrower::on_history_saved(ctx);
    Flow::Continue
}

pub fn on_history_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    flamethrower::on_history_loaded(ctx);
    Flow::Continue
}

pub fn on_effect_capacity(ctx: &mut Context<'_>) -> Flow<NoExit> {
    flamethrower::on_effect_capacity(ctx);
    Flow::Continue
}

pub fn on_effect_clock(ctx: &mut Context<'_>) -> Flow<MetroFlamethrowerOnEffectClockExit> {
    if flamethrower::on_effect_clock(ctx) {
        Flow::Exit(MetroFlamethrowerOnEffectClockExit::Returned)
    } else {
        Flow::Continue
    }
}

pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    flamethrower::on_loaded(results, tag);
}

pub fn on_after_move(ctx: &mut Context<'_>) -> Flow<NoExit> {
    flamethrower::on_after_move(ctx, metro_flamethrower_on_loaded_entry());
    Flow::Continue
}

pub fn on_unload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    flamethrower::on_match_unload(ctx);
    Flow::Continue
}
