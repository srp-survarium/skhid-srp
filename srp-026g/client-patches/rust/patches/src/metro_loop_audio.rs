//! Patch 422: pitch-modulated mono loop audio (Flamethrower pilot/jet, Tikhar hiss,
//! Railgun hum, Gatling mechanical spin, and napalm pool crackle) with 5-point teardown.

#![forbid(unsafe_code)]

use crate::vostok::loop_audio;
use crate::vostok::resources::{QueryResults, QueryTag};
use crate::vostok::{Context, Flow, NoExit, metro_loop_audio_on_loaded_entry};

pub fn on_sound_tick_pitch(ctx: &mut Context<'_>) -> Flow<NoExit> {
    loop_audio::on_sound_tick_pitch(ctx);
    Flow::Continue
}

pub fn on_sound_detach_voice(ctx: &mut Context<'_>) -> Flow<NoExit> {
    loop_audio::on_sound_detach_voice(ctx);
    Flow::Continue
}

pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    loop_audio::on_loaded(results, tag);
}

pub fn on_after_move(ctx: &mut Context<'_>) -> Flow<NoExit> {
    loop_audio::on_after_move(ctx, metro_loop_audio_on_loaded_entry());
    Flow::Continue
}

pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    loop_audio::on_weapon_deactivate(ctx);
    Flow::Continue
}

pub fn on_weapon_hide(ctx: &mut Context<'_>) -> Flow<NoExit> {
    loop_audio::on_weapon_hide(ctx);
    Flow::Continue
}

pub fn on_holder_death(ctx: &mut Context<'_>) -> Flow<NoExit> {
    loop_audio::on_holder_death(ctx);
    Flow::Continue
}

pub fn on_release(ctx: &mut Context<'_>) -> Flow<NoExit> {
    loop_audio::on_weapon_release(ctx);
    Flow::Continue
}

pub fn on_unload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    loop_audio::on_match_unload(ctx);
    Flow::Continue
}
