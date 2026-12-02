//! Patch 277: the replay a resync's world carries goes in before the load
//! (`srp_validate::carried`, match.md section 30). The input lists and
//! events outlive the load (0xE8 loads in mode 1), so the load's catch-up
//! plays what came with the world; a copy of a relay that comes after the
//! load is a duplicate by time. Patch 87 checked the world and its replay
//! first (its hooks' order 1): a refused world gets here never.
#![forbid(unsafe_code)]

use srp_validate::{world, MAX_PLAYERS};

use crate::vostok::{Context, Flow, WorldLoad, WorldReplayOnRawExit, WorldReplayOnUnpackedExit};

pub fn on_unpacked(ctx: &mut Context<'_>) -> Flow<WorldReplayOnUnpackedExit> {
    if let Some(load) = WorldLoad::at_unpacked(ctx) {
        feed(&load);
    }
    Flow::Continue
}

pub fn on_raw(ctx: &mut Context<'_>) -> Flow<WorldReplayOnRawExit> {
    if let Some(load) = WorldLoad::at_raw(ctx) {
        feed(&load);
    }
    Flow::Continue
}

fn feed(load: &WorldLoad<'_>) {
    let Some((time, body)) = load.state().split_first_chunk::<4>() else { return };
    let Ok((frame, Some(replay))) = world::sent_frame(body, MAX_PLAYERS, time.len()) else { return };
    for message in replay.messages() {
        load.feed(message);
    }
    load.end_at_world(time.len() + frame.body().len());
}
