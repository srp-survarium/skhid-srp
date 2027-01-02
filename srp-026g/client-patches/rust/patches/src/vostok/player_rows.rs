//! The head of a player's state is rows of the match's state (docs/PLAN-RUST-ENGINE.md, "The players' three parts, staged"
//! and "The head's second stage"): `match_state::players::head`, from the kits to the end of the inventory's header. The
//! game's kept state holds no byte of it: its player's bytes are the items and the rest.
//!
//! - A save gathers the head straight from the game's objects into the rows of its place ([`save_head`], at the head's
//!   place in a player's save), and the world's save keeps the heads with the state ([`kept`]). No writer is called for a
//!   value, but the game's own writers of both streams: what they keep for this game alone is written where it was, and
//!   what they write of the world (the effects' time and two empty lists; the record of a carried battery) is taken out
//!   of the state again, the battery's read into its rows.
//! - A load restores the heads with the state ([`restored`]) and puts each player's values back from the rows where its
//!   loader read them of bytes ([`Head`]), in that order.
//! - Where the game writes a kept state's player as a world's bytes, the head's bytes made of the kept rows come first
//!   ([`written`]); where it reads a player of another game's world into a state, the head's bytes are taken out of the
//!   state's ([`read_in`]): the rows were read of them where the world was (`match_host::Host::receive`).
//!
//! The proof stays in the game: with `SKHID_CHECK_ROWS=1` in its environment a save writes the whole head as it was
//! written before it was rows, by the same writers at the same places, holds the rows' bytes
//! (`match_state::wire::encode_head`) against it and takes it out again; and a load gathers each value again where it
//! put it back and holds it against the row. A difference stops the game and says what differed. A replay played so
//! proves both for every player of every kept world.

use engine_math::GameTime;
use game_core::stamina::Stamina as Bar;
use game_core::supplies::ArtefactSlots as Slots;
use match_state::bounds::SLOTS;
use match_state::id::{Kit, Place, Slot};
use match_state::players::head::{self, ActiveIx, Aim, ArtefactIx, ArtefactSlots, Hands, Life, MAX_STORED, Stamina};
use match_state::world::Part;
use weapon_pickup::Record;

use super::context::Context;
use super::hook::Thread;
use super::match_host::{self, StateId};
use super::player_kept::rows_checked;
use super::player_state::Writing;
use super::supplies::{Header, object_of};
use super::world::read;
use crate::raw::{self, site};

/// No object, and no artefact, in place of its number.
const NONE: u8 = 0xFF;

/// The bytes a head takes at most: two kits, the pickup record, 69 amounts, and under 300 of the rest; a carried
/// battery's record with them.
const HEAD_ROOM: usize = 0x800;

/// The bytes the record of a carried battery takes at most, its id before it.
const CARRIED_ROOM: usize = 0x400;

/// What a world has of a player's own effects and of the hits shown on them: the effects' time and two empty lists, each
/// a u32.
const EFFECTS_BYTES: usize = 12;

/// # Safety
/// `player` is a live player of a match.
unsafe fn place_of(player: raw::Player) -> Place {
    // SAFETY: the caller's.
    Place::of_wire(unsafe { read(player.place()) }).expect("rows: a player's place")
}

/// The kit a place has, and the one of its next spawn: its entry's in its world.
///
/// # Safety
/// `player` is a live player of a match, in its world.
unsafe fn kits_of(player: raw::Player, place: Place) -> [Kit; 2] {
    // SAFETY: the caller's; a match has an entry for the place of each of its players.
    unsafe {
        let places = player.world_core().expect("rows: a player's world").places().expect("rows: a match's places");
        let entry = places.at(place.index());
        [read(entry.kit()), read(entry.next_kit())].map(|kit| Kit::of_wire(kit).expect("rows: a kit of a profile"))
    }
}

/// # Safety
/// `player` is a live player.
unsafe fn aim_of(player: raw::Player) -> Aim {
    // SAFETY: the caller's.
    unsafe {
        let turn = read(player.input_rotation());
        Aim {
            look_pitch: read(player.look_pitch()),
            rotation_y: read(player.yaw()),
            actions: read(player.actions()),
            input_rotation: [turn as u16, (turn >> 16) as u16],
        }
    }
}

/// # Safety
/// `player` is a live player.
unsafe fn life_of(player: raw::Player) -> Life {
    // SAFETY: the caller's.
    unsafe {
        Life {
            alive: read(player.alive()) != 0,
            has_to_die: read(player.pending_death()) != 0,
            need_to_select_animations: read(player.need_to_select_animations()) != 0,
        }
    }
}

/// # Safety
/// `player` is a live player.
unsafe fn stamina_of(player: raw::Player) -> Stamina {
    // SAFETY: the caller's: a player has its stamina.
    unsafe {
        let stamina = player.stamina();
        Stamina {
            value: read(stamina.current()),
            ticked: GameTime(read(stamina.clock())),
            spent: GameTime(read(stamina.spent())),
            boosted: GameTime(read(stamina.boosted())),
            boosted_before: GameTime(read(stamina.boosted_before())),
            spending_speed: read(stamina.spending().value()),
            movement_speed: read(stamina.movement().value()),
            tired: read(stamina.tired()) != 0,
            spare: [0; 3],
        }
    }
}

/// An object in a player's hands, by its number in the world's table.
///
/// # Safety
/// `object` is live, or none.
unsafe fn active(object: Option<raw::Item>) -> Option<ActiveIx> {
    // SAFETY: the caller's.
    let id = object.map(|object| unsafe { read(object.object_id()) }).filter(|id| *id != NONE);
    id.map(|id| ActiveIx::new(usize::from(id)).expect("rows: an active object's number"))
}

/// A slot of an inventory by the game's number of it: none for one past the last.
fn slot(slot: u32) -> Option<Slot> {
    (slot as usize != SLOTS).then(|| Slot::of_wire(slot as u8).expect("rows: a slot of an inventory"))
}

/// What is left of each item of a player's profile, in `room`.
///
/// # Safety
/// `player` is a live player.
unsafe fn stored_of(player: raw::Player, room: &mut [u32; MAX_STORED]) -> &[u32] {
    // SAFETY: the caller's: a profile has as many items as it says.
    unsafe {
        let profile = player.profile().expect("rows: a player's profile");
        let (items, count) = (profile.items(), usize::from(read(profile.item_count())));
        let left = room.get_mut(..count).expect("rows: more items than a profile's table holds");
        for (at, left) in left.iter_mut().enumerate() {
            *left = read(items.at(at).condition_or_stack());
        }
        left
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

/// Gathers the head of a player's state into the match's rows of its place. `carried`: where the record of the battery
/// it carries begins in `written`, as the battery's own writer wrote it. Says the place, and how many bytes the record
/// takes.
///
/// # Safety
/// `player` is a live player of a match, on the thread that saves it.
unsafe fn gather(
    player: raw::Player,
    pickup: Record,
    written: &[u8],
    carried: Option<usize>,
    into: &mut head::State,
) -> (Place, usize) {
    // SAFETY: the caller's: a live player with its profile, its stamina and its inventory.
    unsafe {
        let place = place_of(player);
        let inventory = player.inventory().expect("rows: a player's inventory");
        let [kit, next_kit] = kits_of(player, place);
        let players = &mut into.players;
        players.aim[place] = aim_of(player);
        players.life[place] = life_of(player);
        players.stamina[place] = stamina_of(player);
        players.hands[place] = Hands {
            kit,
            next_kit,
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
        let mut left = [0u32; MAX_STORED];
        into.store(place, stored_of(player, &mut left)).expect("rows: a profile's amounts");
        into.carried.take(place);
        let record = match (inventory.carried(), carried) {
            (None, None) => 0,
            (Some(battery), Some(begins)) => {
                let record = written.get(begins..).expect("rows: a carried battery's record past what was written");
                let read = match_state::wire::decode_carried(record, read(battery.id()), place, into);
                read.unwrap_or_else(|fault| {
                    panic!("rows: the record of the battery place {} carries is not read: {fault:?}", place.wire())
                })
            }
            (carries, _) => panic!(
                "rows: place {} carries {} battery, and its writer wrote {}",
                place.wire(),
                if carries.is_some() { "a" } else { "no" },
                if carries.is_some() { "none" } else { "one" },
            ),
        };
        (place, record)
    }
}

/// The places of the world that is saved: the heads of those who are not in it are empty, as in every game that is at
/// this world. Before the players are saved.
pub(super) fn begin(thread: &Thread, in_world: impl Fn(usize) -> bool) {
    match_host::with(thread, |host| {
        let (heads, _) = host.heads();
        for place in (0..match_state::bounds::PLACES).filter(|place| !in_world(*place)) {
            heads.leave(Place::new(place).expect("rows: a place of a match"));
        }
    });
}

/// The players are saved, each head gathered: the heads are kept with the state, at their place in a save's order.
pub(super) fn kept(thread: &Thread, state: StateId, time: GameTime) {
    match_host::with(thread, |host| host.keep(Part::Heads, state, time));
}

/// The world's load begins on a state: the heads are the ones kept with it, or read of another game's world into it, at
/// their place in a load's order.
pub(super) fn restored(thread: &Thread, from: match_host::Loaded, time: GameTime) {
    match_host::with(thread, |host| host.restore(Part::Heads, from, time));
}

/// The kit a place has in the state that is loaded, and the one of its next spawn.
pub(super) fn kits(thread: &Thread, place: usize) -> [u8; 2] {
    let place = Place::new(place).expect("rows: a place of a match");
    match_host::with(thread, |host| {
        let hands = host.heads().0.players.hands[place];
        [hands.kit.wire(), hands.next_kit.wire()]
    })
}

/// A player's head is saved, where its state begins: gathered into the match's rows, and no byte of the state.
///
/// The game's own writers of both streams write what this game keeps for itself, and of the world the effects' time with
/// two empty lists and the record of a carried battery, into the state's buffer: the record is read into the rows, and
/// the buffer is emptied again. With `SKHID_CHECK_ROWS` the whole head is written there as it was before it was rows
/// (the kits by the world's save, the pickup record here, the rest by the player's writers), and the rows' bytes are
/// held against it before it is taken out.
pub fn save_head(to: &Writing<'_>, pickup: Record) {
    let thread = to.player.thread();
    let checked = rows_checked(thread);
    // SAFETY: the player a save is of is alive, on the thread that saves it; the writer's packet holds what was written
    // into the state so far, and lives as long as the state.
    unsafe {
        let packet = to.writer().packet_buffer().expect("rows: a writer's packet");
        let before = read(packet.count()) as usize;
        if checked {
            to.bytes(&pickup.encode());
        } else {
            assert!(before == 0, "rows: {before} bytes in a player's state before its head");
        }
        let carried = to.head(checked);
        let written = core::slice::from_raw_parts(packet.begin().cast_const(), read(packet.count()) as usize);
        let player = to.player.this;
        let mut room = [0u8; HEAD_ROOM];
        let (place, record, length) = match_host::with(thread, |host| {
            let (heads, _) = host.heads();
            let (place, record) = gather(player, pickup, written, carried, heads);
            let length = checked.then(|| {
                let length = match_state::wire::encode_head(heads, place, &mut room);
                length.unwrap_or_else(|fault| panic!("rows: the head gathered of place {} is not written: {fault:?}", place.wire()))
            });
            (place, record, length)
        });
        match length {
            Some(length) => {
                let first = written.iter().zip(&room[..length]).position(|(one, other)| one != other);
                let at = first.unwrap_or(written.len().min(length));
                assert!(
                    written.len() == length && first.is_none(),
                    "rows: the head gathered of place {} is not the one its writers wrote: {} bytes of rows and {} written, the first other at {} ({:?} of rows, {:?} written)",
                    place.wire(),
                    length,
                    written.len(),
                    at,
                    room.get(at).filter(|_| at < length),
                    written.get(at),
                );
            }
            None => {
                // what the game's writers of both streams wrote of the world is what the rows have of it
                let effects = effects_bytes(GameTime(read(player.effects().time())));
                assert!(
                    written.get(..EFFECTS_BYTES) == Some(&effects[..]) && written.len() == EFFECTS_BYTES + record,
                    "rows: the effects of place {} are {:?} of {} bytes written, a carried battery's {}: a head has their time, two empty lists and the battery's record",
                    place.wire(),
                    written.get(..EFFECTS_BYTES),
                    written.len(),
                    record,
                );
            }
        }
        packet.count().write(0);
    }
}

/// The effects' part of a head: their time, and two empty lists.
fn effects_bytes(time: GameTime) -> [u8; EFFECTS_BYTES] {
    let mut bytes = [0; EFFECTS_BYTES];
    bytes[..4].copy_from_slice(&time.0.to_le_bytes());
    bytes
}

/// The head of one place's state as its rows have it: what a load puts back into the game's objects, value by value.
#[derive(Clone, Copy)]
pub(super) struct Head {
    place: Place,
    pub(super) aim: Aim,
    pub(super) life: Life,
    pub(super) stamina: Stamina,
    pub(super) hands: Hands,
    weight: f32,
    effects_time: GameTime,
    artefacts: Option<ArtefactSlots>,
    pub(super) pickup: Record,
    /// The battery they carry, by its number in the world's table.
    carried: Option<ActiveIx>,
    stored: [u32; MAX_STORED],
    stored_count: usize,
}

impl Head {
    /// The head of the place of `player`, as the world's load restored the heads.
    ///
    /// # Safety
    /// `player` is a live player of a match.
    pub(super) unsafe fn of(player: raw::Player, thread: &Thread) -> Head {
        // SAFETY: the caller's.
        let place = unsafe { place_of(player) };
        match_host::with(thread, |host| {
            let (heads, _) = host.heads();
            let (players, left) = (&heads.players, &heads.stored[place]);
            let mut stored = [0; MAX_STORED];
            let stored_count = left.len();
            stored[..stored_count].copy_from_slice(left.left.first(stored_count));
            Head {
                place,
                aim: players.aim[place],
                life: players.life[place],
                stamina: players.stamina[place],
                hands: players.hands[place],
                weight: players.weight[place],
                effects_time: players.effects_time[place],
                artefacts: players.artefacts[place],
                pickup: players.pickup[place],
                carried: heads.battery_of(place).map(|carried| heads.carried.row(carried).carrier.battery),
                stored,
                stored_count,
            }
        })
    }

    /// What is left of each item of their profile.
    pub(super) fn stored(&self) -> &[u32] {
        &self.stored[..self.stored_count]
    }

    /// The last input's turn, as the player has it: its two halves in one word.
    pub(super) fn input_rotation(&self) -> u32 {
        let [yaw, pitch] = self.aim.input_rotation;
        u32::from(yaw) | u32::from(pitch) << 16
    }

    /// What a world has of their own effects and of the hits shown on them, for the game's readers of both.
    pub(super) fn effects_bytes(&self) -> [u8; EFFECTS_BYTES] {
        effects_bytes(self.effects_time)
    }

    /// Their stamina, as its rule has it.
    pub(super) fn stamina(&self) -> Bar {
        let stamina = &self.stamina;
        Bar {
            value: stamina.value,
            ticked: stamina.ticked,
            spent: stamina.spent,
            boosted: stamina.boosted,
            boosted_before: stamina.boosted_before,
            tired: stamina.tired,
        }
    }

    /// The header of their inventory, asked value by value.
    pub(super) fn inventory<'h>(&'h self, thread: &'h Thread) -> Inventory<'h> {
        Inventory { head: self, thread, artefacts: 0 }
    }

    /// What they own, whether they live and how they look were put back: with the switch, they are the rows'.
    ///
    /// # Safety
    /// `player` is the live player this is the head of.
    pub(super) unsafe fn check_begins(&self, player: raw::Player, thread: &Thread) {
        if !rows_checked(thread) {
            return;
        }
        // SAFETY: the caller's.
        unsafe {
            let (aim, life) = (aim_of(player), life_of(player));
            let mut room = [0u32; MAX_STORED];
            let left = stored_of(player, &mut room);
            // a number's bits are held and said: the arena has no writer of a number with a point
            let bits = |aim: &Aim| (aim.look_pitch.to_bits(), aim.rotation_y.to_bits(), aim.actions, aim.input_rotation);
            assert!(
                bits(&aim) == bits(&self.aim) && life == self.life && left == self.stored(),
                "rows: place {} was given {:?} (the bits of its pitch and its yaw, its actions, its input's turn), {:?} and the amounts {:?}, and has {:?}, {:?} and {:?}",
                self.place.wire(),
                bits(&self.aim),
                self.life,
                self.stored(),
                bits(&aim),
                life,
                left,
            );
        }
    }

    /// The game's reader of their effects took the effects' time: with the switch, it is the row's.
    ///
    /// # Safety
    /// As [`Head::check_begins`].
    pub(super) unsafe fn check_effects(&self, player: raw::Player, thread: &Thread) {
        if !rows_checked(thread) {
            return;
        }
        // SAFETY: the caller's.
        let time = unsafe { read(player.effects().time()) };
        assert!(
            time == self.effects_time.0,
            "rows: the effects of place {} were given the time {} and have {}",
            self.place.wire(),
            self.effects_time.0,
            time,
        );
    }

    /// An object of the hands was put back by its number: with the switch, the hands have the one the row names, or none
    /// where the world has none of that number.
    ///
    /// # Safety
    /// As [`Head::check_begins`]; `has` is what the hands have now.
    unsafe fn check_hand(&self, player: raw::Player, which: &str, named: Option<ActiveIx>, has: Option<raw::Item>) {
        // SAFETY: the caller's.
        unsafe {
            let there = named.filter(|id| object_of(player, id.index() as u8).is_some());
            let has = active(has);
            assert!(
                has == there,
                "rows: place {} was given {:?} as what its hands {which} (the world has {:?} of it), and they have {:?}",
                self.place.wire(),
                named,
                there,
                has,
            );
        }
    }

    /// What is in their hands was put back.
    ///
    /// # Safety
    /// As [`Head::check_begins`].
    pub(super) unsafe fn check_held(&self, player: raw::Player, thread: &Thread) {
        if rows_checked(thread) {
            // SAFETY: the caller's.
            unsafe { self.check_hand(player, "hold", self.hands.held, player.held_item()) };
        }
    }

    /// What is in their hands next was put back.
    ///
    /// # Safety
    /// As [`Head::check_begins`].
    pub(super) unsafe fn check_wanted(&self, player: raw::Player, thread: &Thread) {
        if rows_checked(thread) {
            // SAFETY: the caller's.
            unsafe { self.check_hand(player, "take next", self.hands.wanted, player.pending_item()) };
        }
    }

    /// Their stamina was put back: with the switch, it is the row's.
    ///
    /// # Safety
    /// As [`Head::check_begins`].
    pub(super) unsafe fn check_stamina(&self, player: raw::Player, thread: &Thread) {
        if !rows_checked(thread) {
            return;
        }
        // SAFETY: the caller's.
        let has = unsafe { stamina_of(player) };
        let bits = |stamina: &Stamina| {
            let times = [stamina.ticked, stamina.spent, stamina.boosted, stamina.boosted_before].map(|time| time.0);
            let speeds = [stamina.value, stamina.spending_speed, stamina.movement_speed].map(f32::to_bits);
            (times, speeds, stamina.tired)
        };
        assert!(
            bits(&has) == bits(&self.stamina),
            "rows: the stamina of place {} was given {:?} (its four times; the bits of its value and of its two speeds; whether it is low) and is {:?}",
            self.place.wire(),
            bits(&self.stamina),
            bits(&has),
        );
    }

    /// The header of their inventory was put back: with the switch, it is the rows'. An artefact the world has none of
    /// under its number is in no slot, as the loader has it. Of a carried battery its number is held against the row;
    /// its record went through the battery's own reader.
    ///
    /// # Safety
    /// As [`Head::check_begins`].
    pub(super) unsafe fn check_inventory(&self, player: raw::Player, thread: &Thread) {
        if !rows_checked(thread) {
            return;
        }
        // SAFETY: the caller's: a player has its inventory, which is in a world whose artefacts' list does not change
        // while it is loaded.
        unsafe {
            let inventory = player.inventory().expect("rows: a player's inventory");
            let in_world = |artefact: ArtefactIx| {
                let world = inventory.world()?;
                let (begin, end) = (world.artefacts_begin()?, world.artefacts_end()?);
                let count = end.address().saturating_sub(begin.address()) / raw::InventorySlot::SIZE as u32;
                ((artefact.index() as u32) < count).then(|| begin.at(artefact.index()).item()).flatten()
            };
            let there = self.artefacts.map(|mut slots| {
                for nth in 0..slots.count() {
                    let held = slots.held().nth(nth).flatten();
                    if let Some(artefact) = held.filter(|artefact| in_world(*artefact).is_none()) {
                        slots.take(artefact);
                    }
                }
                slots
            });
            let has = (
                read(inventory.carried_weight()).to_bits(),
                read(inventory.weight_dirty()) != 0,
                inventory.carried().map(|battery| read(battery.id())),
                artefacts(inventory),
                slot(read(inventory.selected_slot())),
                slot(read(inventory.grenade_slot())),
            );
            let given = (
                self.weight.to_bits(),
                self.hands.recalculate_weight,
                self.carried.map(|battery| battery.index() as u8),
                there,
                self.hands.active_slot,
                self.hands.grenade_slot,
            );
            assert!(
                has == given,
                "rows: the inventory of place {} was given {:?} (its weight's bits, whether to weigh, the carried battery, the artefacts the world has, the two chosen slots) and has {:?}",
                self.place.wire(),
                given,
                has,
            );
        }
    }
}

/// The header of a player's inventory as the rows have it.
pub(super) struct Inventory<'h> {
    head: &'h Head,
    thread: &'h Thread,
    /// How many artefact slots were asked.
    artefacts: usize,
}

impl Header for Inventory<'_> {
    fn weight(&mut self) -> (f32, bool, Option<u8>) {
        let head = self.head;
        (head.weight, head.hands.recalculate_weight, head.carried.map(|battery| battery.index() as u8))
    }

    /// The battery's own reader takes its record, made of the rows, and what this game kept of it for itself.
    unsafe fn carried(&mut self, battery: raw::VictoryItemCore, effects: Option<raw::BufferReader>, context: u32) {
        let place = self.head.place;
        let mut room = [0u8; CARRIED_ROOM];
        let length = match_host::with(self.thread, |host| match_state::wire::encode_carried(host.heads().0, place, &mut room));
        let length = match length {
            Ok(Some(length)) => length,
            Ok(None) => panic!("rows: place {} carries a battery its rows have not", place.wire()),
            Err(fault) => panic!("rows: the battery place {} carries is not written: {fault:?}", place.wire()),
        };
        // the record is behind the battery's number
        let record = room.get_mut(1..length).expect("rows: a carried battery's record");
        let mut world = raw::BufferReaderStorage::zeroed();
        // SAFETY: the caller's; the reader is over the record, which outlives the call.
        unsafe {
            let world = world.handle();
            world.set_begin(record.as_mut_ptr());
            world.set_cursor(record.as_mut_ptr());
            world.size().write(record.len() as u32);
            raw::engine_battery_deserialize(Some(battery), Some(world), effects, context);
            let taken = (world.cursor() as usize).wrapping_sub(world.begin() as usize);
            assert!(
                taken == record.len(),
                "rows: the battery place {} carries took {taken} bytes of its record of {}",
                place.wire(),
                record.len(),
            );
        }
    }

    fn artefact_slots(&mut self) -> Option<Slots> {
        self.head.artefacts.map(|slots| Slots { first: slots.begin.wire(), count: slots.count() as u8 })
    }

    fn artefact(&mut self) -> Option<u8> {
        let slots = self.head.artefacts.expect("rows: an artefact of a kit without a slot for one");
        let held = slots.held().nth(self.artefacts).expect("rows: an artefact past its kit's slots");
        self.artefacts += 1;
        held.map(|artefact| artefact.index() as u8)
    }

    fn chosen(&mut self) -> (u8, u8) {
        let number = |slot: Option<Slot>| slot.map_or(SLOTS as u8, Slot::wire);
        (number(self.head.hands.active_slot), number(self.head.hands.grenade_slot))
    }
}

/// The game writes a player of a kept state as a world's bytes (`player_serialized_state::serialize` 0x33FD00, for a
/// hash, an upload and a dump): the count of the state's bytes, then the bytes. The state has the items and the rest;
/// the head is rows. The game's writer is called with a record of its own layout whose bytes are the head's, written of
/// the kept rows as the format has them, and behind them the state's: whether it was, so that the game's own work on the
/// state's record is passed over. A place the state has nothing of is written by the game as it is, no bytes; and so is
/// the record handed here, which the writer is called with.
pub fn written(ctx: &mut Context<'_>) -> bool {
    use site::world_bytes_head as at;
    // SAFETY: at the writer's start EDI is a place's record, and ESI the writer of the world's bytes; a record that is
    // not the one handed here is of the live kept state in EBP, and its bytes live as long as the state.
    unsafe {
        let record = at::record(ctx).expect("rows: whose bytes");
        let packet = record.world().packet();
        let behind = core::slice::from_raw_parts(packet.begin().cast_const(), read(packet.count()) as usize);
        if behind.is_empty() || match_host::with(ctx.thread(), |host| host.player_record().0 == record) {
            return false;
        }
        let state = at::state(ctx).expect("rows: whose state");
        let writer = at::writer(ctx).expect("rows: a world's writer");
        let place = record.index_from(state.players()).and_then(Place::new).expect("rows: a place of a state");
        let stands_in = match_host::with(ctx.thread(), |host| {
            let (kept, room) = host.kept_and_room(Part::Heads, StateId::of(state));
            let head = match_state::wire::encode_head(&kept.heads, place, room);
            let head = head.unwrap_or_else(|fault| panic!("rows: the kept head of place {} is not written: {fault:?}", place.wire()));
            let end = head + behind.len();
            let rest = room.get_mut(head..end).expect("rows: more behind a state's head than their bytes' room has");
            rest.copy_from_slice(behind);
            let (stands_in, bytes) = host.player_record();
            let packet = stands_in.world().packet();
            packet.set_begin(bytes.cast_mut());
            packet.count().write(end as u32);
            stands_in
        });
        raw::engine_player_state_bytes(Some(stands_in), Some(writer));
        true
    }
}

/// The game has read a player of another game's world into a place's record of a state: the head's bytes are taken out
/// of it. The head was read into rows where the world was (`world_load.read`), and a state holds the items and the rest.
pub fn read_in(ctx: &mut Context<'_>) {
    use site::world_read_head as at;
    // SAFETY: behind the state's reader EBX is the place's record of the live state in EBP, with the bytes just read.
    unsafe {
        let (record, state) = (at::record(ctx).expect("rows: whose bytes"), at::state(ctx).expect("rows: whose state"));
        let place = record.index_from(state.players()).expect("rows: a place of a state");
        let head = match_host::with(ctx.thread(), |host| host.head_read(place));
        let head = head.unwrap_or_else(|| panic!("rows: the state of place {place} of a world whose head was not read"));
        let packet = record.world().packet();
        let count = read(packet.count()) as usize;
        assert!(head <= count, "rows: the state of place {place} has {count} bytes, and its head {head}");
        core::ptr::copy(packet.begin().add(head), packet.begin(), count - head);
        packet.count().write((count - head) as u32);
    }
}
