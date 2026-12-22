//! Patch 422: physical 3D flying projectiles (Helsing bolts, Tikhar bearings, Railgun
//! slugs) from 0.0 m muzzle exit, Helsing `< 3.5 m` pass-by whistle, and visual-only
//! 32-slot wall-stuck bolts.

#![forbid(unsafe_code)]

use crate::vostok::projectiles;
use crate::vostok::resources::{QueryResults, QueryTag};
use crate::vostok::{
    Context, Flow, MetroProjectilesOnDecalBackExit, MetroProjectilesOnDecalCollideExit,
    MetroProjectilesOnDecalFrontExit, MetroProjectilesOnTracerAddExit,
    MetroProjectilesOnTracerRemoveExit, MetroProjectilesOnTracerUpdateExit, NoExit,
    metro_projectiles_on_loaded_entry,
};

pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    projectiles::on_loaded(results, tag);
}

pub fn on_bullet_emitted(ctx: &mut Context<'_>) -> Flow<NoExit> {
    projectiles::on_bullet_emitted(ctx);
    Flow::Continue
}

pub fn on_tracer_add(ctx: &mut Context<'_>) -> Flow<MetroProjectilesOnTracerAddExit> {
    if projectiles::on_tracer_add(ctx) {
        Flow::Exit(MetroProjectilesOnTracerAddExit::Handled)
    } else {
        Flow::Continue
    }
}

pub fn on_tracer_update(ctx: &mut Context<'_>) -> Flow<MetroProjectilesOnTracerUpdateExit> {
    if projectiles::on_tracer_update(ctx) {
        Flow::Exit(MetroProjectilesOnTracerUpdateExit::Handled)
    } else {
        Flow::Continue
    }
}

pub fn on_tracer_remove(ctx: &mut Context<'_>) -> Flow<MetroProjectilesOnTracerRemoveExit> {
    if projectiles::on_tracer_remove(ctx) {
        Flow::Exit(MetroProjectilesOnTracerRemoveExit::Handled)
    } else {
        Flow::Continue
    }
}

pub fn on_decal_front(ctx: &mut Context<'_>) -> Flow<MetroProjectilesOnDecalFrontExit> {
    if projectiles::on_decal_front(ctx) {
        Flow::Exit(MetroProjectilesOnDecalFrontExit::Skip)
    } else {
        Flow::Continue
    }
}

pub fn on_decal_back(ctx: &mut Context<'_>) -> Flow<MetroProjectilesOnDecalBackExit> {
    if projectiles::on_decal_back(ctx) {
        Flow::Exit(MetroProjectilesOnDecalBackExit::Skip)
    } else {
        Flow::Continue
    }
}

pub fn on_decal_collide(ctx: &mut Context<'_>) -> Flow<MetroProjectilesOnDecalCollideExit> {
    if projectiles::on_decal_collide(ctx) {
        Flow::Exit(MetroProjectilesOnDecalCollideExit::Skip)
    } else {
        Flow::Continue
    }
}

pub fn on_after_move(ctx: &mut Context<'_>) -> Flow<NoExit> {
    projectiles::on_after_move(ctx, metro_projectiles_on_loaded_entry());
    Flow::Continue
}

pub fn on_unload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    projectiles::on_match_unload(ctx);
    Flow::Continue
}
