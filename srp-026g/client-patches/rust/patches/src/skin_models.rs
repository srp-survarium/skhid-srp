//! Patch 349: the combined skin's name says each worn item's model.
//!
//! The character's cook (profile_skin_visual_cook::on_configs_loaded,
//! 0x204560) asks for the kit's combined model by a name of the worn
//! items' dict ids (`%d_` a slot, 0x2051AC; `0_` an empty one), and the
//! resource manager gives every request of one name the model it made
//! first. A camouflage that is one armour piece's own (3400-3459,
//! docs/notes/premium_armour.md, "Looks") makes its piece draw another
//! model through the piece's config, so the piece with it and without it
//! are one dict id and one name: a game drew whichever it had made first
//! for both (the owner, 2026-12-11: a Keeper vest without the camouflage
//! red, then the camouflage put on and not red). Until 2026-12-07 such a
//! look was an item of its own, with its own dict id.
//!
//! At `skin_cook.item_done` (0x20563D, a kit slot done) the slot's item
//! adds its model to the name: the `base_model` of the entry its record
//! was read from, the cooked config's, with the item's modifications and
//! its upgrades'. Every slot that made a record adds it, so the name says
//! what is drawn whatever changes a model.
//!
//! Nothing a match computes: the look only.

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use crate::bake_cache::Fnv;
use crate::vostok::config::ConfigValue;
use crate::vostok::log::{self, Piece};
use crate::vostok::skin_cook::{Carrier, ItemDone, SurfaceName};
use crate::vostok::{Context, Flow, NoExit};

/// A model in the skin's name: `M`, the 32 bits its path's FNV-1a 64 folds
/// to, in eight upper-case hex digits, and `_`. No lower-case letter: the
/// face's part of the name is `f<n>_` (patch 123), looked for in the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelTag([u8; ModelTag::LEN]);

impl ModelTag {
    const LEN: usize = 10;

    pub fn of(model: &[u8]) -> ModelTag {
        let hash = Fnv::new().bytes(model).get();
        let folded = (hash >> 32) as u32 ^ hash as u32;
        let mut text = *b"M00000000_";
        for (i, digit) in text[1..9].iter_mut().enumerate() {
            *digit = b"0123456789ABCDEF"[(folded >> (28 - 4 * i) & 0xF) as usize];
        }
        ModelTag(text)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// These two secondary draws hold the air unit, rear bags and their
/// fasteners. With a pack on the same ladder, show the ladder and its
/// short tabs. A different backpack already has its own combined skin key.
const DUTY_CARRIER: Carrier = Carrier {
    jackets: &[
        SurfaceName(c"ported/duty02fit/d02f_armor", c"d02f_armor_s"),
        SurfaceName(c"ported/duty02fit/d02f_armor_short", c"d02f_armor_short_s"),
        SurfaceName(c"ported/duty02fit/d02f_armor_long", c"d02f_armor_long_s"),
    ],
    fitted: [
        SurfaceName(c"ported/duty02fit/d02f_aft", c"d02f_aft_s"),
        SurfaceName(c"ported/duty02fit/d02f_stores", c"d02f_stores_s"),
    ],
    stowed: [
        SurfaceName(c"ported/duty02fit/d02f_mount", c"d02f_mount_s"),
        SurfaceName(c"ported/duty02fit/d02f_tabs", c"d02f_tabs_s"),
    ],
};
static FITTED: AtomicU32 = AtomicU32::new(0);

/// The run's names with no room for a model (a line at the 1st, 10th, ...).
static FULL: AtomicU32 = AtomicU32::new(0);

/// A kit slot done (0x20563D): its item's model into the skin's name.
pub fn on_item_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut cook) = ItemDone::at(ctx) else { return Flow::Continue };
    if cook.fit_pack(&DUTY_CARRIER) && FITTED.fetch_add(1, Ordering::Relaxed) == 0 {
        log::line(&[Piece::Text("skin_models: Duty 02 rear mounts fitted for backpack")]);
    }
    let Some(entry) = cook.entry() else { return Flow::Continue };
    let Ok(Some(ConfigValue::Text(model))) = entry.get(c"base_model") else { return Flow::Continue };
    if cook.name_skin(ModelTag::of(model.to_bytes()).as_bytes()).is_err() {
        let n = FULL.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        if log::is_power_of_ten(n) {
            log::line(&[Piece::Text("skin_models: the skin's name has no room for a model; refusal "), Piece::Dec(n)]);
        }
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_s_model_is_another_tag_than_its_piece_s() {
        let piece = ModelTag::of(b"character/human/edge/edge_assault_05_torso_s1");
        let look = ModelTag::of(b"character/human/edge/edge_assault_05_torso_s1_prem_01");
        assert_ne!(piece, look);
        assert_eq!(piece, ModelTag::of(b"character/human/edge/edge_assault_05_torso_s1"));
    }

    #[test]
    fn a_tag_is_never_read_as_a_face_s() {
        for model in [&b"a"[..], b"character/human/edge/edge_assault_05_torso_s1", b""] {
            let tag = ModelTag::of(model);
            let text = tag.as_bytes();
            assert_eq!((text[0], text[9]), (b'M', b'_'));
            assert!(text[1..9].iter().all(|digit| digit.is_ascii_digit() || (b'A'..=b'F').contains(digit)));
        }
    }
}
