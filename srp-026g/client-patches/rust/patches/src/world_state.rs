//! Patch 523: the whole world of a match is saved and loaded in Rust (docs/PLAN-RUST-ENGINE.md, part 2q). Here is the order of
//! its parts, which is that of the game: a thing finds what it refers to by what was loaded before it.

#![forbid(unsafe_code)]

use crate::vostok::side;
use crate::vostok::{Context, Flow, NoExit};
use crate::vostok::world_state::{self, Loading, State};
use crate::vostok::world_step::MatchWorld;
use crate::{artefact_keeper, bullet_manager, sync_log};

/// A match is made: its state begins, empty.
pub fn on_match_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    world_state::match_made(ctx);
    Flow::Continue
}

/// The match is ready: its setup is given what is fixed at its start.
pub fn on_match_ready(ctx: &mut Context<'_>) -> Flow<NoExit> {
    world_state::match_ready(ctx);
    Flow::Continue
}

/// The game's world has unloaded its match: nothing of the match's state is kept.
pub fn on_match_unloaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    world_state::match_unloaded(ctx);
    Flow::Continue
}

/// The game reads a world of another game: the parts of it that are Rust's are read with it.
pub fn on_world_read(ctx: &mut Context<'_>) -> Flow<NoExit> {
    world_state::world_read(ctx);
    Flow::Continue
}

pub fn on_save(ctx: &mut Context<'_>) {
    let (world, state) = world_state::saved(ctx);
    save(&world, &state);
}

/// A state becomes what the world is.
pub fn save(world: &MatchWorld<'_>, state: &State) {
    world.save_players(state);
    world.save_bullets(state, bullet_manager::save);
    world.save_match(state);
    world.save_things(state);
    world.save_end(state);
}

/// The world becomes what a state is.
pub fn on_load(ctx: &mut Context<'_>) {
    let from = Loading::of(ctx);
    // before all else: what is loaded asks which load it is of
    side::world_load_began(from.thread(), from.what());
    sync_log::on_world_load(from.thread(), from.what());
    let came = from.players();
    from.bullets(bullet_manager::load);
    from.the_match();
    from.things();
    from.bodies(came);
    artefact_keeper::on_world_loaded(&from.world);
    from.end();
}
