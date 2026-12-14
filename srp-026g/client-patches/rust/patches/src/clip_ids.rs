//! Patch 392: a world saves an animation interval's clip id in 11 bits, not
//! 10 (clip_ids_026g.asm; docs/notes/saved_mixing_tree.md). The match's
//! animations registry numbers at most the 0x800 pairs of its pool, all of
//! which 11 bits hold (world-frame's `CLIP_ID_BITS`, the world check's walk).
//! An id past them is no registered pair's (the lookup's 0FFFFh for a pair
//! nobody registered, docs/notes/animation-ids.md): the save stops the game
//! with its clip's name, where the game wrote the id's low bits, another
//! clip in every game that loads the world.

#![forbid(unsafe_code)]

use world_frame::CLIP_ID_BITS;

use crate::vostok::animation_id::PastField;
use crate::vostok::log::{Piece::*, line};
use crate::vostok::{Context, Flow, NoExit};

/// `clip_ids.past_field`: the interval being saved has an id past the field.
pub fn on_past_field(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(past) = PastField::at_site(ctx) {
        let name = past.clip.name.and_then(|name| name.to_str().ok()).unwrap_or("(no name)");
        line(&[
            Text("clip_ids: clip id "),
            Hex(past.id),
            Text(" is past the world's "),
            Dec(CLIP_ID_BITS as u32),
            Text(" bits: "),
            Hex(past.clip.address),
            Text(" "),
            Text(name),
        ]);
    }
    panic!("clip_ids: a clip id past the world's field");
}
