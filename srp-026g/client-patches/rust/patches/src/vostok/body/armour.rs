//! A worn piece of armour in the game's memory, for patch 492 (armour).

use game_core::armour::{LIMBS, Strength, worn};
use game_core::hit::HitKind;
use game_core::modifiers::{Modifier, Modifiers};

use super::{Body, Part};
use crate::raw::{self, site};
use crate::vostok::context::Context;
use crate::vostok::hook::Thread;
use crate::vostok::modifiers::KitModifiers;
use crate::vostok::world::read;
use crate::vostok::{medical, srp_modifiers};

/// A piece an inventory holds.
#[derive(Clone, Copy)]
struct Piece(raw::Armor);

impl Piece {
    fn wearer(self) -> raw::Player {
        // SAFETY: a live piece's; only a player has an inventory of armour.
        unsafe { self.0.item().inventory().and_then(|inventory| inventory.holder()).expect("armour: whose").player() }
    }

    /// What it covers.
    fn covers(self) -> impl Iterator<Item = raw::ArmorCover> {
        // SAFETY: a live piece's: its config's, the piece's own for its life. One that covers nothing may have none.
        let (first, len) = unsafe {
            let first = self.0.covers();
            (first, first.and_then(|first| self.0.covers_end()?.index_from(first)).unwrap_or(0))
        };
        // SAFETY: inside the vector.
        first.into_iter().flat_map(move |first| (0..len).map(move |at| unsafe { first.at(at) }))
    }
}

/// What a piece gives a part.
fn given(cover: raw::ArmorCover) -> Strength {
    // SAFETY: a live piece's: a number against every kind of hit.
    unsafe {
        Strength {
            most: read(cover.health()),
            regeneration: read(cover.regeneration_speed()),
            armour: HitKind::ALL.map(|kind| read(cover.against().add(kind as usize))),
        }
    }
}

/// The kit of who puts a piece on. A player's inventory gets its pieces while the player is made (set_holder, 0x2D6E80),
/// before their body is told whose it is (0x2D7064): so the kit is the wearer's, as in the original (0x33F259), and is
/// looked for only when it is asked, which is for a limb's piece.
struct WearersKit<'t> {
    wearer: raw::Player,
    thread: &'t Thread,
}

impl Modifiers for WearersKit<'_> {
    fn sum(&self, kind: Modifier) -> f32 {
        // SAFETY: a live player's, whose kit and profile are set before the inventory gets its holder; on their thread.
        unsafe { KitModifiers::of_player(self.wearer, self.thread) }.sum(kind)
    }
}

impl<'t> Part<'t> {
    fn put_on(self, cover: raw::ArmorCover, kit: &WearersKit<'_>) {
        // SAFETY: `of`'s contract; both names are terminated.
        unsafe {
            let kinds = HitKind::ALL.map(|kind| self.hit_kind(kind).armour());
            let limb = LIMBS.iter().any(|limb| medical::name_equal(self.name(), limb.as_ptr().cast()));
            let bare = Strength {
                most: read(self.raw.maximum()),
                regeneration: read(self.raw.regeneration_speed()),
                armour: kinds.map(|armour| read(armour)),
            };
            let covered = bare.with(given(cover), limb, kit);
            self.raw.maximum().write(covered.most);
            self.raw.regeneration_speed().write(covered.regeneration);
            for (armour, value) in kinds.into_iter().zip(covered.armour) {
                armour.write(value);
            }
        }
    }
}

/// A player puts it on, before their life begins: a piece that covers something adds to those parts, and hears of the hits.
pub fn assigned(ctx: &mut Context<'_>) {
    // SAFETY: at on_holder_assigned's start ECX is a live piece in a player's inventory, which hears of nobody's hits yet.
    unsafe {
        let piece = Piece(site::armor_assigned::armor(ctx).expect("armour: which piece"));
        if piece.covers().next().is_none() {
            return;
        }
        let wearer = piece.wearer();
        let kit = WearersKit { wearer, thread: ctx.thread() };
        let body = Body::of(wearer.damage_model(), ctx.thread());
        for cover in piece.covers() {
            body.part(cover.name()).put_on(cover, &kit);
        }
        body.add_later_listener(piece.0.listener());
    }
}

/// Its modifiers join the wearer's kit, whose lists were made empty before.
pub fn linked(ctx: &mut Context<'_>) {
    // SAFETY: at add_modifiers' start EDI is a live piece in a player's inventory, its nodes in no list.
    unsafe {
        let piece = Piece(site::armor_linked::armor(ctx).expect("armour: which piece"));
        let wearer = piece.wearer();
        srp_modifiers::linked(ctx.thread(), Some(piece.0.item()), Some(wearer));
        // A piece that changes nothing asks for no kit, as in the original (0x33F3AC..0x33F3E1).
        let count = read(piece.0.node_count()) as usize;
        if count > 0 {
            let kit = KitModifiers::of(medical::kit_modifiers(wearer).expect("armour: a player's kit"), ctx.thread());
            let nodes = piece.0.nodes().expect("armour: its modifiers");
            for at in 0..count {
                kit.link(nodes.at(at));
            }
        }
    }
}

/// A hit on a part it covers wears it.
pub fn hit(ctx: &mut Context<'_>) {
    use site::armor_hit as at;
    // SAFETY: at its start ECX is a live piece; the part's terminated name and the damage are on the stack.
    unsafe {
        let piece = Piece(at::armor(ctx).expect("armour: which piece"));
        let told = at::arguments(ctx).expect("armour: which hit");
        if piece.covers().any(|cover| medical::name_equal(cover.name(), told.part())) {
            let condition = piece.0.item().condition();
            condition.write(worn(read(condition), read(piece.0.wear()), read(told.damage())));
        }
    }
}
