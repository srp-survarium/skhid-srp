//! Patch 523: the whole world of a match is saved and loaded in Rust (docs/PLAN-RUST-ENGINE.md, part 2q). Here is the order of
//! its parts, which is that of the game: a thing finds what it refers to by what was loaded before it.

#![forbid(unsafe_code)]

use crate::vostok::exact_world::Hashed;
use crate::vostok::side;
use crate::vostok::{Context, Flow, Reg, WorldStateOnHashExit, crc32};
use crate::vostok::world_state::{self, Loading, State};
use crate::vostok::world_step::MatchWorld;
use crate::{artefact_keeper, bullet_manager, sync_log};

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

/// The hash of a state the world kept, which every game of a match sends to be compared: the game has written the state's
/// bytes for it (0x324BE0) and sums them a byte at a step (0x325213). Here they are summed eight at a step, or folded where
/// the processor can: the same 32 bits for every input (`crc32::update`), which the game inverts and keeps in the state.
pub fn on_hash(ctx: &mut Context<'_>) -> Flow<WorldStateOnHashExit> {
    let Some(sum) = Hashed::at(ctx).map(|hashed| crc32::update(u32::MAX, hashed.body)) else { return Flow::Continue };
    ctx.set_reg(Reg::Ebx, sum);
    Flow::Exit(WorldStateOnHashExit::Summed)
}
