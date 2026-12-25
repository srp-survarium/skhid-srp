//! Patch 617, the mission's carried thing: the game's side. It is the one battery of the match's class 482 rule (patch
//! 270's cook and object), registered from id 120 in every game; here it is asked where it is, laid, taken out of the
//! world, saved, and put into a player's hands or out of them by the game's own switch.

use super::arms_race::Ask;
use super::artefact_hunt::{RuleReader, RuleWriter};
use super::artefact_hunt::HuntWorld;
use super::catch_battery::{CatchWorld, RuleKey};
use super::context::{Context, Reg};
use super::world::{FIRST_BATTERY, Player, battery_item, floats, read};
use crate::raw;

/// The asking player's place and whether he is alive in the world, when the object that tick_active_object asks about
/// is a battery of `rule`.
pub fn asked(ctx: &Context<'_>, ask: Ask, rule: RuleKey) -> Option<(u8, bool)> {
    // SAFETY: the site's typed registers: the live player and its pending object, on the game's thread.
    unsafe {
        let (player, pending) = match ask {
            Ask::Take => (raw::site::arms_race_may_take::player(ctx)?, raw::site::arms_race_may_take::pending(ctx)?),
            Ask::Switch => (raw::site::arms_race_may_switch::player(ctx)?, raw::site::arms_race_may_switch::pending(ctx)?),
        };
        let battery = battery_item(pending)?;
        let playing = read(player.alive()) != 0 && read(player.inserted()) != 0;
        (read(battery.rule()) == rule.address()).then(|| (read(player.place()), playing))
    }
}

/// battery use_info's answer at `battery.use_info`: no prompt.
pub fn no_prompt(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Eax, raw::image::EMPTY_STRING);
}

/// The path under which the gather cook asks for its batteries' options, at `cook.battery_path`.
pub fn ask_for(ctx: &Context<'_>, options: &'static core::ffi::CStr) {
    // SAFETY: the site's frame on the loading thread; the cook only reads the text, which lives as long as the image.
    unsafe {
        if let Some(frame) = raw::site::cook_battery_path::frame(ctx) {
            frame.path().write_volatile(options.as_ptr() as u32);
        }
    }
}

/// The mission's battery in the world that is played.
pub struct Thing<'t> {
    /// As the registry has it: what a player's hands name.
    item: raw::Item,
    battery: raw::VictoryItemCore,
    _world: core::marker::PhantomData<&'t ()>,
}

/// Where the battery of `rule` lies in `world`, if it is in it and nobody has it.
pub fn lies_in(world: &HuntWorld<'_>, rule: RuleKey) -> Option<[f32; 3]> {
    Thing::of(&CatchWorld::of(world), rule)?.lies_at()
}

impl<'t> Thing<'t> {
    /// The battery of `rule` in `world`, once its set_core registered it.
    pub fn of(world: &CatchWorld<'t>, rule: RuleKey) -> Option<Thing<'t>> {
        // SAFETY: the live core's registry, bounded by its end; the battery at the first battery id is taken only if it
        // is the rule's own.
        unsafe {
            let core = world.core();
            let (objects, end) = (core.objects()?, core.objects_end()?);
            if FIRST_BATTERY >= end.index_from(objects)? {
                return None;
            }
            let item = objects.at(FIRST_BATTERY).item()?;
            let battery = battery_item(item)?;
            (read(battery.rule()) == rule.address()).then_some(Thing { item, battery, _world: core::marker::PhantomData })
        }
    }

    /// Someone has it: he is taking it, carries it or is letting it go.
    pub fn held(&self) -> bool {
        // SAFETY: the live battery's user pointer.
        unsafe { self.battery.user().is_some() }
    }

    /// Where it lies, when it is in the world and nobody has it.
    pub fn lies_at(&self) -> Option<[f32; 3]> {
        // SAFETY: the live battery's flag and its 4x4 transform, whose fourth row is where it is.
        unsafe {
            (!self.held() && read(self.battery.inserted()) != 0).then(|| {
                let matrix: [f32; 16] = floats(self.battery.transform());
                [matrix[12], matrix[13], matrix[14]]
            })
        }
    }

    /// It is in `player`'s hands, from the take's start on.
    pub fn in_hands_of(&self, player: &Player<'_>) -> bool {
        // SAFETY: the live player's held object, compared only.
        unsafe { player.this.held_item() == Some(self.item) }
    }

    /// `player` carries it: the take is done.
    pub fn carried_by(&self, player: &Player<'_>) -> bool {
        // SAFETY: the live player's inventory and its carried pointer, compared only.
        unsafe { player.this.inventory().and_then(|inventory| inventory.carried()) == Some(self.battery) }
    }

    /// It is the object that `player`'s hands are to switch to.
    pub fn pending_for(&self, player: &Player<'_>) -> bool {
        // SAFETY: the live player's pending object, compared only.
        unsafe { player.this.pending_item() == Some(self.item) }
    }

    /// Makes it the object that `player`'s hands switch to, as a use does: the gun is holstered and the thing taken,
    /// from wherever it is, by the game's own switch.
    pub fn give_to(&self, player: &Player<'_>) {
        // SAFETY: the live player's pending object (a registered battery of its world) and its own flag byte.
        unsafe {
            player.this.set_pending_item(Some(self.item));
            *player.this.need_to_select_animations() = 1;
        }
    }

    /// Has `player` switch to the gun of his selected slot: the game drops what a carrier switches away from.
    pub fn put_away(&self, player: &Player<'_>) {
        // SAFETY: the live player's inventory; the selected slot's item, if it has one, and its object in the world.
        unsafe {
            let Some(inventory) = player.this.inventory() else { return };
            let slot = read(inventory.selected_slot()) as usize;
            let Some(gun) = inventory.slots().at(slot).item() else { return };
            player.this.set_pending_item(Some(gun.active_object()));
            *player.this.need_to_select_animations() = 1;
        }
    }

    /// Into the world at `at`, upright, or moved there: the insert's own virtual, out first when it is in.
    pub fn put_at(&self, at: [f32; 3]) {
        let matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, at[0], at[1], at[2], 1.0];
        self.take_out();
        // SAFETY: the live battery on the simulation's thread; its own virtual; the matrix a local the insert copies.
        unsafe { raw::engine_battery_insert(Some(self.battery), matrix.as_ptr()) }
    }

    /// Out of the world. Nothing of one that is not in it, or that somebody has.
    pub fn take_out(&self) {
        // SAFETY: the live battery's flag and its own remove.
        unsafe {
            if !self.held() && read(self.battery.inserted()) != 0 {
                raw::engine_battery_remove(Some(self.battery));
            }
        }
    }

    /// Its record through its own serialize.
    pub fn serialize(&self, writer: &RuleWriter<'_>) {
        // SAFETY: the snapshot's live writer, the live battery.
        unsafe { raw::engine_battery_serialize(Some(self.battery), writer.raw(), 0) }
    }

    /// Its record read back through its own deserialize, which puts it into the world when it is not.
    pub fn deserialize(&self, reader: &RuleReader<'_>, dword: u32) {
        // SAFETY: the snapshot's live reader at the record, the live battery.
        unsafe { raw::engine_battery_deserialize(Some(self.battery), reader.raw(), 0, dword) }
    }
}
