//! What an input makes a player do, in the game's memory, for patch 488 (player_input): the keys and the turn become theirs, and
//! what the keys ask of their hands, their eyes and their body is done. On the match's own thread. The rules are game-core's.

use game_core::hands::{Gun, Press};
use game_core::posture::Keys;
use game_core::walk;

use super::body;
use super::context::Context;
use super::desync::InputCaller;
use super::input::Rotation;
use super::inventory::{KitSlots, SLOTS};
use super::player_tick::hands_of;
use super::posture::Mover;
use super::questions::{Answers, RayHit};
use super::types::GameTime;
use super::use_scan;
use super::world::{Player, floats, read};
use crate::frame::GameMatrix;
use crate::raw::site::player_input_applies as at;
use crate::raw;

/// The slot of each gun.
pub(super) const fn slot_of(gun: Gun) -> u8 {
    match gun {
        Gun::First => 7,
        Gun::Second => 10,
    }
}

/// The slots of grenades, which not everything in the hands lets one throw.
const GRENADES: core::ops::RangeInclusive<u32> = 13..=18;
/// How many keys there are for what is at hand.
const AT_HAND: u32 = 6;

/// How far one spots others, in metres.
const SPOTS_TO: f32 = 100.0;
/// What the ray asks for them by.
const SPOTTER: u32 = 0xFFFF;
const SPOTTED: u32 = 0x80A;
/// The group of who can be spotted.
const SPOTTABLE: u16 = 0x800;
/// Behind something of both of these groups nobody is.
const HIDES: u16 = 0xA;

/// An input as it comes to a player.
pub struct Applied<'t> {
    pub player: Player<'t>,
    pub now: GameTime,
    pub keys: Keys,
    turn: Rotation,
    pub caller: InputCaller,
}

impl<'t> Applied<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Applied<'t> {
        // SAFETY: at apply_new_input's start ECX is a live player, and the time and the input are on the stack.
        unsafe {
            let told = at::arguments(ctx).expect("input: its arguments");
            let input = told.input().expect("input: which");
            Applied {
                player: Player::of(ctx, at::player(ctx)).expect("input: whose"),
                now: GameTime(read(told.time())),
                keys: Keys(read(input.actions())),
                turn: Rotation::from_bits(read(input.rotation())),
                caller: InputCaller::of(told),
            }
        }
    }

    /// The dead do nothing, nor does who holds the same keys and turns nowhere.
    pub fn asks_for_something(&self) -> bool {
        self.player.alive() && (self.keys != self.player.keys() || self.turn.values() != (0.0, 0.0))
    }

    /// It is the player's now; the keys they held before.
    pub fn take(&self) -> Keys {
        let before = self.player.keys();
        // SAFETY: a live player's own, on the thread that ticks them.
        unsafe {
            self.player.this.input_rotation().write(self.turn.bits());
            self.player.this.actions().write(self.keys.0);
        }
        before
    }

    /// The keys that take something in hand, or use what is at hand, put it down or drop it.
    pub fn ask_hands(&self, before: Keys) {
        let (player, now) = (&self.player, self.player.keys());
        if now.hold(Keys::SUICIDE) {
            // SAFETY: a live player, on the thread that ticks them.
            unsafe { body::hit::suicide(player.this, player.thread(), self.now.0) };
            // SAFETY: as above.
            if unsafe { read(player.this.pending_death()) } != 0 {
                return;
            }
        }
        self.take_a_gun(now);
        for key in 0..AT_HAND {
            // SAFETY: as above.
            let slot = unsafe { raw::engine_quick_inventory_slot(Some(self.inventory()), key) };
            if slot == u32::from(SLOTS) {
                break;
            }
            if !GRENADES.contains(&slot) || self.hands_let_throw() {
                self.press(slot, Press::of(Keys::AT_HAND << key, before, now));
            }
        }
        if self.hands_let_throw() {
            // SAFETY: as above.
            let slot = unsafe { raw::engine_inventory_grenades(Some(self.inventory())) };
            if slot != u32::from(SLOTS) {
                self.press(slot, Press::of(Keys::GRENADE, before, now));
            }
        }
        let drops = now.hold(Keys::DROP) || Press::of(Keys::FIRE, before, now) == Some(Press::Down);
        // SAFETY: as above; what is carried is the inventory's.
        unsafe {
            if self.inventory().carried().is_some() && drops {
                raw::engine_inventory_put_down(Some(self.inventory()));
            }
        }
    }

    fn take_a_gun(&self, keys: Keys) {
        let player = &self.player;
        // SAFETY: a live player, on the thread that ticks them; what is in a slot of theirs is alive, and in a gun's it is one.
        unsafe {
            let held = Mover::of(player.this, player.thread()).gun().and(player.this.held_item());
            // One that is in neither slot is as good as the second.
            let in_hand = held.map(|gun| match read(gun.inventory_item().inventory_slot()) {
                slot if slot == u32::from(slot_of(Gun::First)) => Gun::First,
                _ => Gun::Second,
            });
            let Some(slot) = Gun::asked(keys, in_hand).map(slot_of) else { return };
            let slots = KitSlots::of_player(player.this, player.thread()).expect("input: what they have");
            let Some(gun) = slots.item(slot).map(|item| item.active_object()) else { return };
            if held != Some(gun) && raw::engine_held_can_stay(Some(gun), Some(player.this)) != 0 {
                self.press(slot.into(), Some(Press::Down));
            }
        }
    }

    fn press(&self, slot: u32, press: Option<Press>) {
        let Some(press) = press else { return };
        // SAFETY: a live player's inventory, on the thread that ticks them, and one of its slots.
        unsafe { raw::engine_inventory_action(Some(self.inventory()), slot, (press == Press::Down).into(), self.now.0) };
    }

    fn hands_let_throw(&self) -> bool {
        // SAFETY: a live player has something in the hands, which says that.
        unsafe { read(hands_of(&self.player).lets_throw()) != 0 }
    }

    fn inventory(&self) -> raw::Inventory {
        // SAFETY: a live player has one.
        unsafe { self.player.this.inventory() }.expect("input: what they have")
    }

    /// Who looks for others marks the first they see, at every press of the key (docs/notes/spotting.md).
    pub fn spot(&self) {
        let player = self.player.this;
        // SAFETY: a live player in a physics world, on the thread that ticks them; what the ray meets lives while it is asked,
        // and so does who is behind it.
        unsafe {
            if !self.player.keys().hold(Keys::SPOT) {
                return;
            }
            let (world, eye) = (player.physics_world().expect("input: a world to look at"), player.eye());
            let (from, along) = (floats(eye.add(12)), floats(eye.add(8)));
            let mut met = 0;
            for hit in Answers::<RayHit>::along(self.player.thread(), world, from, along, SPOTS_TO, SPOTTER, SPOTTED) {
                let object = hit.object.expect("input: what the ray met");
                met |= raw::engine_collision_group(Some(object));
                if met & SPOTTABLE != 0 {
                    if let Some(seen) = spottable(object)
                        && raw::engine_can_be_spotted(Some(seen), Some(player)) != 0
                    {
                        raw::engine_spotted(Some(seen), Some(player));
                        return;
                    }
                    met &= !SPOTTABLE;
                } else if met & HIDES == HIDES {
                    return;
                }
            }
        }
    }

    /// Whether they press the key of a use, and are at nothing yet.
    pub fn asks_to_use(&self, before: Keys) -> bool {
        !self.player.uses_something() && Press::of(Keys::USE, before, self.player.keys()) == Some(Press::Down)
    }

    /// The body turns, and what is in the hands goes up or down.
    pub fn turn(&self, before: Keys) {
        let player = self.player.this;
        // SAFETY: a live player with a body, on the thread that ticks them.
        unsafe {
            if before != self.player.keys() {
                player.need_to_select_animations().write(1);
            }
            let (yaw, pitch) = Rotation::from_bits(read(player.input_rotation())).values();
            let yaw = yaw + read(player.yaw());
            player.yaw().write(yaw);
            let mut place = place_of(&self.player);
            for (row, facing) in place.chunks_exact_mut(4).zip(walk::turned(yaw)) {
                row.copy_from_slice(&[facing[0], facing[1], facing[2], 0.0]);
            }
            raw::engine_tree_set_place(player.animation_tree(), player.address() as usize as *const _, place.as_ptr());
            raw::engine_held_look(Some(hands_of(&self.player)), pitch);
            let crouches = self.player.keys().hold(Keys::CROUCH);
            Mover::of(player, self.player.thread()).controller().input_crouch().write(crouches.into());
        }
    }
}

/// Whom, or what, a ray met, if it is one to spot: a player, a battery by its body, or what a shape in the world stands for.
///
/// # Safety
/// `object` is alive.
unsafe fn spottable(object: raw::HitObject) -> Option<raw::Spottable> {
    // SAFETY: the caller's: what it belongs to lives as long.
    unsafe {
        let user = object.user().expect("input: whose the ray met");
        match raw::engine_collision_owner(Some(user.owner())) {
            Some(player) => Some(player.spottable()),
            None => match raw::engine_hit_victory_item(Some(user)) {
                Some(battery) => Some(battery.spottable()),
                None => use_scan::first_of(user, raw::image::SPOTTABLE_CAST, |slot| slot.spottable()),
            },
        }
    }
}

/// Where a player's body is as their clips have it.
pub(super) fn place_of(player: &Player<'_>) -> GameMatrix {
    let mut place = [0.0; 16];
    // SAFETY: a live player has a tree of clips, which writes our matrix.
    unsafe {
        let tree = player.this.animation_tree();
        raw::engine_tree_place(Some(tree.expect("player: their clips")), place.as_mut_ptr(), player.this.address() as usize as *const _);
    }
    place
}
