//! Patch 256's native sites (crate::quick_keys, `docs/notes/quick-slots.md`): the game's walk of
//! a player's quick places, read once into [`Walk`], and the hud's cell at
//! `quick_slots.activity` (update_local_player_state's loop, 0x23B7A0), shown from the ordinal a
//! key's place has, cleared, or the loop ended.
use artefact_carry::carry::QuickSlot;
use quick_order::{KEYS, Place};

use super::hook::Thread;
use super::inventory::Inventory;
use super::world::read;
use super::{Context, Reg};
use crate::raw;

/// A player's quick places as the game walks them now (quick_slot_to_inventory_slot 0x2FE7F0 for
/// ordinals 0 to 5, to its first 17h): each an order's [`Place`], or none for a slot no order
/// names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walk {
    places: [Option<Place>; KEYS],
    len: usize,
}

impl Walk {
    pub(super) fn of(inventory: &Inventory<'_>) -> Walk {
        let mut walk = Walk { places: [None; KEYS], len: 0 };
        for quick in (0..KEYS as u8).filter_map(QuickSlot::parse) {
            let Some(place) = inventory.walk_place(quick) else { break };
            walk.places[walk.len] = place;
            walk.len += 1;
        }
        walk
    }

    /// The places in the walk's order (quick-use ordinal 0 first).
    pub fn present(&self) -> &[Option<Place>] {
        &self.places[..self.len]
    }

    #[cfg(test)]
    pub fn of_places(places: &[Option<Place>]) -> Walk {
        let mut walk = Walk { places: [None; KEYS], len: places.len().min(KEYS) };
        walk.places[..walk.len].copy_from_slice(&places[..walk.len]);
        walk
    }
}

/// The player a hud or an input is for: its place, its kit and its walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holder {
    pub place: u8,
    pub kit: u8,
    pub walk: Walk,
}

impl Holder {
    pub(super) fn of(player: raw::Player, thread: &Thread) -> Option<Holder> {
        let inventory = Inventory::of_player(player, thread)?;
        // SAFETY: the live player's place and current kit bytes, on its thread.
        let (place, kit) = unsafe { (read(player.place()), read(player.kit())) };
        Some(Holder { place, kit, walk: Walk::of(&inventory) })
    }
}

/// The input builder's local player ([`super::InputHandler::local_player`]).
pub fn input_holder(handler: &super::InputHandler<'_>) -> Option<Holder> {
    let player = handler.local_player()?;
    let inventory = player.inventory()?;
    Some(Holder { place: player.place(), kit: player.kit()?.get(), walk: Walk::of(&inventory) })
}

/// The hud's quick cell at `quick_slots.activity`: the cell (EDI) and the player shown (EBP, the
/// network client's local player).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudCell {
    pub cell: QuickSlot,
    pub holder: Holder,
}

/// What the cell is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// The place at this walk ordinal: the game's own drawing of it (its item, patch 77's activity).
    Ordinal(QuickSlot),
    /// No place: the cell emptied, and the loop goes on to the next cell.
    Empty,
    /// No place on this key or after it: the loop ends, as the game's does at the walk's end.
    End,
}

/// The cell at `quick_slots.activity`; none when the site's objects are not there.
pub fn hud_cell(ctx: &Context<'_>) -> Option<HudCell> {
    use raw::site::quick_slots_activity as site;
    let cell = QuickSlot::parse(u8::try_from(ctx.reg(Reg::Edi)).ok()?)?;
    // SAFETY: the context is this site's: the player update_local_player_state holds, alive for
    // the call, on the game's thread.
    let player = unsafe { site::player(ctx)? };
    Some(HudCell { cell, holder: Holder::of(player, ctx.thread())? })
}

/// The cell drawn as `drawn` decides: the slot the game reads the cell's item from (EAX, before
/// the site's `lea`), or the cell emptied (game_world_ui's clear 0x23A380, and its cache of what
/// the cell shows written 0, as the hud's reset does, so a later item is drawn again). Whether
/// the loop goes on at the site ([`Drawn::Ordinal`]); else the caller leaves by its exit.
pub fn draw_cell(ctx: &mut Context<'_>, cell: QuickSlot, drawn: Drawn) -> bool {
    use raw::site::quick_slots_activity as site;
    match drawn {
        Drawn::Ordinal(ordinal) => {
            // SAFETY: the site's live player (EBP), whose inventory is the site's EBX.
            let player = unsafe { site::player(ctx) };
            let slot = player
                .and_then(|player| Inventory::of_player(player, ctx.thread()))
                .and_then(|inventory| inventory.walk_slot(ordinal));
            match slot {
                Some(slot) => {
                    ctx.set_reg(Reg::Eax, slot);
                    true
                }
                None => {
                    clear(ctx, cell);
                    false
                }
            }
        }
        Drawn::Empty => {
            clear(ctx, cell);
            false
        }
        Drawn::End => false,
    }
}

fn clear(ctx: &Context<'_>, cell: QuickSlot) {
    use raw::site::quick_slots_activity as site;
    // SAFETY: the site's live ui (ESI), its six cells' caches (+1B5Ch, 8 bytes a cell), on the
    // game's thread; clear_quick_slot draws the cell empty in the hud movie as the hud's reset
    // does (0x23B5C1). A cache already 0 is a cell drawn empty: nothing to do.
    unsafe {
        let Some(ui) = site::ui(ctx) else { return };
        let cache = ui.quick_cells().at(usize::from(cell.get()));
        if read(cache.shown()) == 0 && read(cache.shown_rest()) == 0 {
            return;
        }
        raw::engine_clear_quick_slot(Some(ui), u32::from(cell.get()));
        cache.shown().write_volatile(0);
        cache.shown_rest().write_volatile(0);
    }
}

/// Whether the walk ended at this cell (EAX 17h: quick_slot_to_inventory_slot's none), the test
/// the game's loop made at 0x23B79B.
pub fn walk_ended(ctx: &Context<'_>) -> bool {
    ctx.reg(Reg::Eax) == 0x17
}
