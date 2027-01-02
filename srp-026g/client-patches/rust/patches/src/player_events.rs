//! Patch 521: what a match is told of a hit on a player, of a death and of a shot is Rust (docs/PLAN-RUST-ENGINE.md, part 2p).
//! Here is its order: what each patch does at one of them has its place in it.

#![forbid(unsafe_code)]

use crate::vostok::Context;
use crate::vostok::player_events::{Hit, Kill, Shot};
use crate::{
    arms_race, hit_marker_walls, perf_collect, ragdoll, shot_protection, technical_skills, weapon_stats,
};

/// A hit did something to a player (vostok/body/hit.rs).
pub fn hit(hit: &Hit<'_>) {
    hit.file();
    hit.count_damage();
    weapon_stats::on_hit(hit);
    hit.count();
    if let Some(mark) = hit.mark() {
        hit_marker_walls::on_hit(hit.thread(), &mark);
        perf_collect::on_hit(hit.thread(), &mark);
    }
}

/// A player died of a hit (vostok/body/hit.rs).
pub fn killed(kill: &Kill<'_>) {
    kill.boost_killer();
    kill.file();
    ragdoll::on_killed(kill);
    technical_skills::on_killed(kill);
    arms_race::on_killed(kill);
    kill.count();
}

/// A player's gun shot (vostok/gun_life.rs).
pub fn fired(shot: &Shot<'_>) {
    shot.stir();
    weapon_stats::on_fired(shot);
    shot_protection::on_fired(&shot.player);
    shot.count();
}

pub fn on_hit(ctx: &mut Context<'_>) {
    hit(&Hit::of(ctx));
}

pub fn on_killed(ctx: &mut Context<'_>) {
    killed(&Kill::of(ctx));
}

pub fn on_fired(ctx: &mut Context<'_>) {
    fired(&Shot::of(ctx));
}
