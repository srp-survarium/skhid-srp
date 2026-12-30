//! Patch 561: what plays goes on in time (docs/PLAN-RUST-ENGINE.md, part A2): the lexemes of a player's tree, from one
//! thing that happens to the next, by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use crate::vostok::Context;
use crate::vostok::lexemes::{self, channels::ListenedPlayer};

pub fn on_sort(ctx: &mut Context<'_>) {
    lexemes::sort(ctx);
}

pub fn on_forget(ctx: &mut Context<'_>) {
    lexemes::forget(ctx);
}

/// Take ownership of the new tree's storage and set initial movement origins.
pub fn on_build(ctx: &mut Context<'_>) {
    lexemes::build(ctx);
}

/// Advance the tree and dispatch all notifications in order.
pub fn on_tick(ctx: &mut Context<'_>) {
    lexemes::tick(ctx);
}

/// An object is set to a place.
pub fn on_set(ctx: &mut Context<'_>) {
    lexemes::set(ctx);
}

pub fn on_look(ctx: &mut Context<'_>) {
    lexemes::look::look(ctx);
}

pub fn on_advance(ctx: &mut Context<'_>) {
    lexemes::player::advance(ctx);
}

pub fn on_remove(ctx: &mut Context<'_>) {
    lexemes::player::remove(ctx);
}

pub fn on_reset(ctx: &mut Context<'_>) {
    lexemes::player::reset(ctx);
}

pub fn on_next(ctx: &mut Context<'_>) {
    lexemes::player::next(ctx);
}

pub fn on_time(ctx: &mut Context<'_>) {
    lexemes::player::time(ctx);
}

pub fn on_destroy(ctx: &mut Context<'_>) {
    lexemes::player::destroy(ctx);
}

pub fn on_shift(ctx: &mut Context<'_>) {
    lexemes::player::shift(ctx);
}

pub fn on_subscribe(ctx: &mut Context<'_>) {
    lexemes::channels::subscribe(ctx);
}

pub fn on_unsubscribe(ctx: &mut Context<'_>) {
    lexemes::channels::unsubscribe(ctx);
}

pub fn on_clear(ctx: &mut Context<'_>) {
    lexemes::channels::clear(ctx);
}

pub fn on_compact(player: &mut ListenedPlayer<'_>) {
    player.compact();
}

pub fn on_player_set(ctx: &mut Context<'_>) {
    lexemes::player::set(ctx);
}

pub fn on_player_stands(ctx: &mut Context<'_>) {
    lexemes::player::stands(ctx);
}

pub fn on_player_bones(ctx: &mut Context<'_>) {
    lexemes::player::bones(ctx);
}

pub fn on_player_local_bones(ctx: &mut Context<'_>) {
    lexemes::player::local_bones(ctx);
}

pub fn on_player_joined(ctx: &mut Context<'_>) {
    lexemes::player::joined(ctx);
}
