//! Patch 520: a player's part of a world is saved and loaded in Rust (docs/PLAN-RUST-ENGINE.md, part 2p). Here is its order:
//! the records of other patches are among the game's own bytes, each where every game looks for it. The head of their state
//! is rows of the match's state (docs/PLAN-RUST-ENGINE.md, "The match's state in Rust: how").

#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, PlayerStateOnWrittenExit};
use crate::vostok::player_rows;
use crate::vostok::player_state::{Reading, Writing};
use crate::{artefact_carry, artefact_skills, observer_turn, second_sights, srp_modifiers, weapon_pickup};

/// A world keeps what they are.
pub fn on_save(ctx: &mut Context<'_>) {
    let to = Writing::of(ctx);
    // the head of their state, their pickup record in it, is rows of the match's state: gathered, and no bytes
    player_rows::save_head(&to, weapon_pickup::saved_record(&to));
    to.rest();
    observer_turn::on_save(&to);
    artefact_carry::on_save(&to);
    second_sights::on_save(&to);
    artefact_skills::on_movement_save(&to);
}

/// They are as a world has them.
pub fn on_load(ctx: &mut Context<'_>) {
    let from = Reading::of(ctx);
    from.begin();
    // Their guns first: what is in their hands is one of them.
    weapon_pickup::on_load(&from);
    let hands = from.life();
    srp_modifiers::on_kit_emptied(&from.player);
    from.kit();
    weapon_pickup::on_animation_restored(&from);
    from.body(hands);
    observer_turn::on_load(&from);
    artefact_carry::on_load(&from);
    second_sights::on_load(&from);
    artefact_skills::on_movement_load(&from);
    from.bodies();
}

/// The game writes a player of a kept state as a world's bytes: the head's, made of the kept rows, and behind them the
/// state's own.
pub fn on_written(ctx: &mut Context<'_>) -> Flow<PlayerStateOnWrittenExit> {
    if player_rows::written(ctx) { Flow::Exit(PlayerStateOnWrittenExit::Written) } else { Flow::Continue }
}

/// The game has read a player of another game's world into a state: the state keeps the bytes behind the head.
pub fn on_world_read(ctx: &mut Context<'_>) -> Flow<NoExit> {
    player_rows::read_in(ctx);
    Flow::Continue
}
