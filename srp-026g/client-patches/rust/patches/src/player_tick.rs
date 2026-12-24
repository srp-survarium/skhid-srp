//! Patch 489: a player's tick is Rust (docs/PLAN-RUST-ENGINE.md, part 2k). Here is its order: what each patch adds to a tick
//! has its place in it.

#![forbid(unsafe_code)]

use crate::vostok::desync::TickCaller;
use crate::vostok::player_tick::{self as tick, Ticked};
use crate::vostok::types::GameTime;
use crate::vostok::world::Player;
use crate::vostok::Context;
use crate::{
    arms_race, artefact_carry, artefact_keeper, artefact_skills, battery_progress, forest_glow, freeze_tag, medical_skills,
    metro_flamethrower, observer_turn, range_desk, sync_log, technical_skills, technical_smoke, use_scan, weapon_pickup,
    weapon_stats,
};

/// A step of the world, before its bodies go.
pub fn on_step(ctx: &mut Context<'_>) {
    tick::step(ctx);
}

/// And after.
pub fn on_stand(ctx: &mut Context<'_>) {
    tick::stand(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    let (player, now) = tick::asked(ctx);
    if freeze_tag::on_player_tick(&player, now) {
        return;
    }
    observer_turn::on_step_start(&player, now);
    arms_race::on_player_tick(&player);
    range_desk::on_player_tick(&player);

    let tick = Ticked::begin(player, now);
    tick.die_if_due();
    tick.weigh();
    artefact_carry::on_tick(&player);
    metro_flamethrower::on_player_tick(&player);
    tick.hands();
    battery_progress::on_carrier_tick(&player);
    artefact_skills::on_movement_tick(&player);
    forest_glow::on_tick(&player);
    artefact_keeper::on_tick(&player);
    weapon_stats::on_tick(&player);
    technical_skills::on_tick(&player);
    technical_smoke::on_tick(&tick);
    medical_skills::on_overdose_tick(&tick);
    artefact_skills::on_restore_tick(&tick);
    animate(&player, tick.previous, now, TickCaller::Step);
    if player.alive() {
        tick.live();
    }
    if player.alive() {
        go_on_with_a_use(&player, now);
        tick.be_heard();
    }
    tick.wait();
}

/// Their clips go on.
pub fn animate(player: &Player<'_>, previous: GameTime, now: GameTime, caller: TickCaller) {
    sync_log::on_tick(player, previous, now, caller);
    tick::animate(player, previous, now);
}

fn go_on_with_a_use(player: &Player<'_>, now: GameTime) {
    if player.uses_something() {
        let found = use_scan::detect(player).map(|found| found.spot().object);
        player.go_on_with_a_use(found, now);
    }
}

/// What a player has in the hands goes on, and is changed for what they are to have.
pub fn on_hands(ctx: &mut Context<'_>) {
    let (player, now) = tick::asked_hands(ctx);
    weapon_pickup::on_tick_active(&player);
    arms_race::on_tick_active(&player);
    let may = || arms_race::may_hold(&player);
    player.keep_or_take(may);
    player.hold_on();
    if player.lets_go() {
        if !player.keep_or_take(may) || weapon_pickup::on_switch(&player) {
            player.hold_on();
        } else {
            player.change_hands();
        }
    }
    player.hold_what_they_may(now);
}
