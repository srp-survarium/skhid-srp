//! A player's state gathered from the game's object straight into the match's rows (docs/PLAN-RUST-ENGINE.md, "The
//! players' three parts, staged"): no writer, no bytes. The first stage of the players' kept state in Rust.
//!
//! So far the head of a state is gathered (`match_state::players::head`: the kits, the pickup record, what is left of the
//! profile's items, how the player looks, the stamina, the hands and the inventory's header), and only beside the game's
//! own save, to prove the gathering: with `SKHID_CHECK_ROWS=1` in the game's environment every save of a player gathers
//! the head, writes the rows as a world's bytes (`match_state::wire::encode_head`) and holds them against the bytes the
//! save itself wrote; a difference stops the game. A replay played so proves the gathering for every player of every
//! kept world. Nothing is gathered without the switch: a save costs what it cost.
//!
//! A carried battery's rows are its own part's to gather (its motion, what its carrier does with it, its portable
//! object): while a player carries one, the head is not gathered, and the first time says so in the log.

use engine_math::GameTime;
use match_state::id::{Kit, Place, Slot};
use match_state::players::head::{self, ActiveIx, Aim, ArtefactIx, ArtefactSlots, Hands, Life, Stamina};
use match_state::bounds::SLOTS;

use super::cell::GameCell;
use super::hook::Thread;
use super::log::{Piece, line};
use super::player_state::Writing;
use super::world::read;
use super::{match_host, player_kept};
use crate::raw;

/// No object, and no artefact, in place of its number.
const NONE: u8 = 0xFF;

/// The bytes a head takes at most: two kits, the pickup record, 69 amounts, and under 300 of the rest.
const HEAD_ROOM: usize = 0x400;

/// Whether the log was told that a carried battery keeps a head from being gathered.
static TOLD: GameCell<bool> = GameCell::new(false);

/// Why a head was not gathered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotGathered {
    /// The player carries a battery, whose rows are the battery's part's.
    Battery,
}

/// Gathers the head of a player's state into the match's rows of its place.
///
/// # Safety
/// `player` is a live player of a match, on the thread that saves it.
unsafe fn gather(
    player: raw::Player,
    kits: [u8; 2],
    pickup: weapon_pickup::Record,
    into: &mut head::State,
) -> Result<Place, NotGathered> {
    // SAFETY: the caller's: a live player with its profile, its stamina and its inventory.
    unsafe {
        let place = Place::of_wire(read(player.place())).expect("rows: a player's place");
        let inventory = player.inventory().expect("rows: a player's inventory");
        if inventory.carried().is_some() {
            return Err(NotGathered::Battery);
        }
        let kit = |kit: u8| Kit::of_wire(kit).expect("rows: a kit of a profile");
        let active = |object: Option<raw::Item>| {
            let id = object.map(|object| read(object.object_id())).filter(|id| *id != NONE);
            id.map(|id| ActiveIx::new(usize::from(id)).expect("rows: an active object's number"))
        };
        let slot = |slot: u32| (slot as usize != SLOTS).then(|| Slot::of_wire(slot as u8).expect("rows: a slot of an inventory"));
        let turn = read(player.input_rotation());
        let stamina = player.stamina();
        let players = &mut into.players;
        players.aim[place] = Aim {
            look_pitch: read(player.look_pitch()),
            rotation_y: read(player.yaw()),
            actions: read(player.actions()),
            input_rotation: [turn as u16, (turn >> 16) as u16],
        };
        players.life[place] = Life {
            alive: read(player.alive()) != 0,
            has_to_die: read(player.pending_death()) != 0,
            need_to_select_animations: read(player.need_to_select_animations()) != 0,
        };
        players.stamina[place] = Stamina {
            value: read(stamina.current()),
            ticked: GameTime(read(stamina.clock())),
            spent: GameTime(read(stamina.spent())),
            boosted: GameTime(read(stamina.boosted())),
            boosted_before: GameTime(read(stamina.boosted_before())),
            spending_speed: read(stamina.spending().value()),
            movement_speed: read(stamina.movement().value()),
            tired: read(stamina.tired()) != 0,
            spare: [0; 3],
        };
        players.hands[place] = Hands {
            kit: kit(kits[0]),
            next_kit: kit(kits[1]),
            held: active(player.held_item()),
            wanted: active(player.pending_item()),
            active_slot: slot(read(inventory.selected_slot())),
            grenade_slot: slot(read(inventory.grenade_slot())),
            recalculate_weight: read(inventory.weight_dirty()) != 0,
        };
        players.weight[place] = read(inventory.carried_weight());
        players.effects_time[place] = GameTime(read(player.effects().time()));
        players.pickup[place] = pickup;
        players.artefacts[place] = artefacts(inventory);

        let profile = player.profile().expect("rows: a player's profile");
        let (items, count) = (profile.items(), usize::from(read(profile.item_count())));
        let mut left = [0u32; head::MAX_STORED];
        let left = left.get_mut(..count).expect("rows: more items than a profile's table holds");
        for (at, left) in left.iter_mut().enumerate() {
            *left = read(items.at(at).condition_or_stack());
        }
        into.store(place, left).expect("rows: a profile's amounts");
        into.carried.take(place);
        Ok(place)
    }
}

/// The slots of an inventory that hold artefacts, and what is in each.
///
/// # Safety
/// `inventory` is a live player's.
unsafe fn artefacts(inventory: raw::Inventory) -> Option<ArtefactSlots> {
    // SAFETY: the caller's; the first artefact slot is one of the inventory's own slots, and so are the count after it.
    unsafe {
        let count = usize::from(read(inventory.artefact_slot_count()));
        let first = inventory.artefact_slots_begin().filter(|_| count > 0)?;
        let first = (first.address().wrapping_sub(inventory.slots().address()) / raw::InventorySlot::SIZE as u32) as usize;
        assert!(first + count <= SLOTS, "rows: artefacts past the last slot");
        let mut slots = ArtefactSlots::new(Slot::of_wire(first as u8)?, count)?;
        for nth in 0..count {
            let held = inventory.slots().at(first + nth).item().map(|item| read(item.artefact().id()));
            if let Some(id) = held.filter(|id| *id != NONE) {
                let artefact = ArtefactIx::new(usize::from(id)).expect("rows: an artefact's number");
                assert!(slots.put(nth, artefact), "rows: an artefact slot filled twice");
            }
        }
        Some(slots)
    }
}

/// A player was saved: with `SKHID_CHECK_ROWS`, its head is gathered into the match's rows and held, as a world's bytes,
/// against what the save wrote.
pub fn on_saved(to: &Writing<'_>, pickup: weapon_pickup::Record) {
    let thread = to.player.thread();
    if !player_kept::rows_checked(thread) {
        return;
    }
    // SAFETY: the player a save is of is alive, and the writer's packet holds what the save wrote: its first two bytes
    // the place's kits (`world_state::save_players`), which a player's object does not have.
    unsafe {
        let packet = to.writer().packet_buffer().expect("rows: a writer's packet");
        let written = core::slice::from_raw_parts(packet.begin().cast_const(), read(packet.count()) as usize);
        let [current, next, ..] = *written else { panic!("rows: a player's state without its kits") };
        let player = to.player.this;
        let mut room = [0u8; HEAD_ROOM];
        let gathered = match_host::with(thread, |host| {
            let (heads, _) = host.heads();
            let place = gather(player, [current, next], pickup, heads)?;
            let length = match_state::wire::encode_head(heads, place, &mut room);
            Ok((place, length.unwrap_or_else(|fault| panic!("rows: a gathered head is not written: {fault:?}"))))
        });
        match gathered {
            Ok((place, length)) => {
                let same = written.get(..length) == room.get(..length);
                let first = written.iter().zip(&room[..length]).position(|(one, other)| one != other);
                assert!(
                    same,
                    "rows: the head gathered of place {} is not the one its save wrote: {} bytes, the first other at {:?}",
                    place.wire(),
                    length,
                    first,
                );
            }
            Err(NotGathered::Battery) => {
                if !TOLD.get(thread) {
                    TOLD.set(thread, true);
                    line(&[Piece::Text("rows: a player who carries a battery: its head is not gathered")]);
                }
            }
        }
    }
}
