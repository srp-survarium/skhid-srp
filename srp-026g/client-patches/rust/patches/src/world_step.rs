//! Patch 522: a match's world goes on in Rust (docs/PLAN-RUST-ENGINE.md, part 2q).

#![forbid(unsafe_code)]

use game_core::step::Stop;

use crate::vostok::Context;
use crate::vostok::types::GameTime;
use crate::vostok::world_step::{self, Run};
use crate::{stale_sounds, world_state, world_tick};

/// It goes on to a time: from one of its steps' ends to the next, and on the way to where what somebody does changes.
pub fn on_run(ctx: &mut Context<'_>) {
    let mut run = Run::of(ctx);
    let says_hashes = world_step::says_hashes(run.world.thread());
    loop {
        run.is_up_to_date();
        let Stop { at, is_change, is_step } = run.next_stop();
        if is_change {
            run.take_change();
        }
        if at != run.world.now() {
            stale_sounds::step(run.world.thread(), GameTime(at.0));
            run.world.pass(at);
        }
        if is_step {
            run.keep(world_state::save);
        }
        if says_hashes {
            run.say_hash(world_state::save);
        }
        if at == run.until {
            break;
        }
    }
    stale_sounds::steps_done(run.world.thread());
}

/// Its bodies go with it, after the players took their inputs.
pub fn on_physics(ctx: &mut Context<'_>) {
    let (mut world, elapsed, end) = world_step::physics(ctx);
    world_tick::on_tick(&mut world, elapsed, end.0);
}

pub fn on_effects(ctx: &mut Context<'_>) {
    world_step::effects(ctx);
}
