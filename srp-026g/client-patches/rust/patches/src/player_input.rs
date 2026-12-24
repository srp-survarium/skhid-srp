//! Patch 488: what an input makes a player do is Rust (docs/PLAN-RUST-ENGINE.md, part 2k). Here is its order: what each patch
//! makes of an input has its place in it.

#![forbid(unsafe_code)]

use crate::use_scan::{self, rule::Found};
use crate::vostok::desync::TickCaller;
use crate::vostok::player_input::Applied;
use crate::vostok::{ActionMask, Context};
use crate::{artefact_carry, freeze_tag, observer_turn, player_tick, second_sights, sync_log, technical_return_to_sender};

pub fn on_input(ctx: &mut Context<'_>) {
    let input = Applied::of(ctx);
    let (player, now) = (&input.player, input.now);
    sync_log::on_input(&input);
    if freeze_tag::holds(player) {
        return;
    }
    // Also of an input that asks for nothing new: it sees which keys are let go.
    artefact_carry::on_input(&input);
    if !input.asks_for_something() {
        return;
    }
    technical_return_to_sender::on_input(&input);
    let before = input.take();
    artefact_carry::on_filter(player);
    input.ask_hands(before);
    second_sights::on_press(player, ActionMask::from_bits(before.0), now);
    observer_turn::on_input(player, now);
    input.spot();
    if input.asks_to_use(before)
        && let Some(Found::Usable(spot)) = use_scan::detect(player)
    {
        player.begin_use(spot.object, spot.at, now);
    }
    input.turn(before);
    player_tick::animate(player, player.time(), now, TickCaller::Input);
}
