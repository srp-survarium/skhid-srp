//! The player blocks of a world snapshot: where each ends, and what a
//! player has left (`docs/notes/snapshot_rules.md` §7).
//!
//! `player_history_item::serialize` 0x33FDE0 (reader 0x33FEE0) writes, for
//! each set bit of the body's `active_clients_mask`:
//!
//! ```text
//! u16 L                  (u16)m_buffer.size()
//! L bytes                the player state                       [`PlayerState`]
//! u8  animation_tree != 0   (0x00 or 0xFF)
//! if set: the animation state, a bit stream with no length     [`animation_len`]
//! ```
//!
//! PROVEN in the exe. So the blocks can be walked from the front, and the
//! six sections start where the last block ends ([`walk`]). The animation
//! bit stream's length follows from its first 16 bits and the two tables
//! after its tree part; the same routines are in 0.21d, where the walk
//! lands on the sections of every snapshot kept (1222 of them).
//!
//! Of the state, the head is fixed (PROVEN): which of the player's objects
//! it is, client patch 85's pickup record ([`FIELDS_AT`]), one u32 for
//! every item of the profile (what is left in store of
//! a stack item, the condition of another), whether the player is alive.
//! The inventory further on has variable parts that were not all traced
//! (effects, weapons), so its items are found by their header's three id
//! bytes, in slot order [LIKELY: the roster place and the slot number in
//! them]. The walk reads every world of real 0.26g matches the server
//! saved (33,106 of them, 2026-10-12..14).

use std::collections::BTreeMap;

use super::super::dictionary::Dictionary;
use srp_validate::world::{Ammo, Body, Chamber, GunState, Item, Measure, Mechanism};
use super::super::item_params::item_params;
use super::static_info::MatchProfile;

/// One player's block in a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerBlock<'a> {
    /// The roster place: the bit of the mask.
    pub place: u8,
    /// `player_serialized_state`, without its length.
    pub state: &'a [u8],
    /// The animation state's bytes, if the player has an animation tree.
    pub animation: Option<&'a [u8]>,
}

/// Reads bits most significant first, as the animation encoder writes
/// them (0x3A8980).
struct Bits<'a> {
    bytes: &'a [u8],
    /// In bits from the start.
    at: usize,
}

impl Bits<'_> {
    fn read(&mut self, bits: usize) -> Option<u32> {
        if bits > 32 || self.at + bits > self.bytes.len() * 8 {
            return None;
        }
        let mut value = 0u64;
        for _ in 0..bits {
            let byte = self.bytes[self.at / 8];
            value = value << 1 | u64::from(byte >> (7 - self.at % 8) & 1);
            self.at += 1;
        }
        Some(value as u32)
    }

    fn skip(&mut self, bits: usize) -> Option<()> {
        self.at = self.at.checked_add(bits)?;
        (self.at <= self.bytes.len() * 8).then_some(())
    }
}

/// The bits an index below `count` takes (0x3A961E, 0x396120).
fn width(count: u32) -> usize {
    (32 - count.leading_zeros()).max(1) as usize
}

/// How many bytes the animation state at the start of `bytes` takes
/// (`decode_data` 0x3A9900): 16 bits `T`, the tree part of `T` bits, the
/// times table (0x3A9580), the floats table (0x3A9720), padded to a byte.
/// `None`: the bytes end first.
pub fn animation_len(bytes: &[u8]) -> Option<usize> {
    let mut bits = Bits { bytes, at: 0 };
    let tree = bits.read(16)? as usize;
    bits.skip(tree)?;
    // Times: a count, then either each time or a table of the different
    // ones and an index for each.
    let count = bits.read(10)?;
    if count != 0 {
        let indexed = bits.read(1)? != 0;
        bits.skip(32)?;
        if count > 1 {
            let each = bits.read(5)? as usize;
            if indexed {
                let unique = bits.read(width(count))?;
                bits.skip(unique.saturating_sub(1) as usize * each)?;
                bits.skip(count as usize * width(unique))?;
            } else {
                bits.skip(count as usize * each)?;
            }
        }
    }
    // Floats: the same two forms, 32 bits each.
    let indexed = bits.read(1)? != 0;
    let count = bits.read(10)?;
    if indexed {
        let unique = bits.read(width(count))?;
        bits.skip(unique as usize * 32)?;
        bits.skip(count as usize * width(unique))?;
    } else {
        bits.skip(count as usize * 32)?;
    }
    Some(bits.at.div_ceil(8))
}

/// The player blocks of `body` and where they end (the first section's
/// prefix). `None`: the bytes end inside a block.
pub fn walk(body: &[u8]) -> Option<(Vec<PlayerBlock<'_>>, usize)> {
    let mask = u32::from_le_bytes(body.get(..4)?.try_into().ok()?);
    let mut at = 4;
    let mut blocks = Vec::new();
    for place in 0..32u8 {
        if mask >> place & 1 == 0 {
            continue;
        }
        let len = usize::from(u16::from_le_bytes(body.get(at..at + 2)?.try_into().ok()?));
        let state = body.get(at + 2..at + 2 + len)?;
        at += 2 + len;
        let animated = *body.get(at)? != 0;
        at += 1;
        let animation = if animated {
            let len = animation_len(&body[at..])?;
            let bytes = &body[at..at + len];
            at += len;
            Some(bytes)
        } else {
            None
        };
        blocks.push(PlayerBlock {
            place,
            state,
            animation,
        });
    }
    Some((blocks, at))
}

/// The player blocks of a body whose six sections follow them exactly to
/// its end. `None` for any other bytes.
pub fn blocks(body: &[u8]) -> Option<Vec<PlayerBlock<'_>>> {
    let (blocks, mut at) = walk(body)?;
    for _ in 0..6 {
        let len = usize::from(u16::from_le_bytes(body.get(at..at + 2)?.try_into().ok()?));
        at += 2 + len;
    }
    (at == body.len()).then_some(blocks)
}

/// The fixed head of a player state (`game_world_core_client::serialize`
/// 0x3218E0, `player_profile::serialize_dynamic` 0x2F7CC0,
/// `base_player::serialize` 0x2DAF60; reader 0x2DB490). PROVEN.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerState {
    /// `current_index`: which of the place's up to three player objects
    /// this is [LIKELY the kit in use: every item's header carries the
    /// owner's kit index too].
    pub current_index: u8,
    pub target_index: u8,
    /// Client patch 85's record: the player's drop and its picked guns.
    pub pickup: weapon_pickup::Record,
    /// One for each item of the profile, in the static info's order:
    /// `amount_in_storage` of a stack item (what was not handed out to a
    /// slot), the `condition` of any other.
    pub items: Vec<u32>,
    /// `m_is_alive`.
    pub alive: bool,
    /// `m_has_to_die`.
    pub has_to_die: bool,
    pub look_pitch: f32,
    pub rotation_y: f32,
    pub actions_mask: u32,
    /// `serializable_effects_count`: the effects follow the head, and
    /// their layout was not traced.
    pub effects: u32,
}

/// Where the native fields start: after the two kit indices, client patch
/// 85 (`weapon_pickup`, written at base_player::serialize's start 0x2DAF70,
/// read at 0x2DB4CF) puts the player's pickup record
/// (`weapon_pickup::Record`: its drop and its picked guns).
pub const FIELDS_AT: usize = 2 + weapon_pickup::Record::BYTES;

impl PlayerState {
    /// The head's length for a profile of `items` items.
    pub fn head_len(items: usize) -> usize {
        FIELDS_AT + 4 * items + 27
    }

    /// Reads the head of the state of a player whose profile has `items`
    /// items. `None`: the state is shorter, a bool is no bool, or the
    /// pickup record is none.
    pub fn read(state: &[u8], items: usize) -> Option<Self> {
        let head = state.get(..Self::head_len(items))?;
        let pickup = weapon_pickup::Record::decode(head[2..FIELDS_AT].try_into().ok()?)?;
        let u32_at =
            |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
        let fixed = FIELDS_AT + 4 * items;
        // The bool writer (0x80FA0) writes 0x00 or 0xFF.
        let flag = |at: usize| match head[at] {
            0 => Some(false),
            0xFF => Some(true),
            _ => None,
        };
        Some(Self {
            current_index: head[0],
            target_index: head[1],
            pickup,
            items: (0..items).map(|item| u32_at(FIELDS_AT + 4 * item)).collect(),
            alive: flag(fixed)?,
            has_to_die: flag(fixed + 1)?,
            look_pitch: f32::from_bits(u32_at(fixed + 3)),
            rotation_y: f32::from_bits(u32_at(fixed + 7)),
            actions_mask: u32_at(fixed + 15),
            effects: u32_at(fixed + 23),
        })
    }
}

/// A magazine larger than this is not a magazine.
const MAGAZINE_MAX: u8 = 200;
/// A weapon's `m_ammo_in_magazine` is this far from its header's start
/// (`weapon_core::serialize` 0x2E3130): the 7 header bytes, a u32 seed, a
/// u32 time, a bool.
const MAGAZINE_AT: usize = 16;

/// An item of the profile as a snapshot has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemLeft {
    pub dict_id: u16,
    /// The dictionary's `is_stack`.
    pub stack: bool,
    /// A stack item: `amount_in_storage`, what the player did not take
    /// into a slot. Any other: the profile's `condition`, in the static
    /// info's unit. PROVEN (the state's head).
    pub stored: u32,
    /// A stack item in a slot of the kit in use: its `m_amount`. `None`:
    /// the kit in use does not hold it, or the inventory was not found.
    /// [LIKELY: found by the header's id bytes]
    pub in_hand: Option<u16>,
    /// Another item in a slot of the kit in use: its `m_condition`, the
    /// inventory's own f32 (its unit against `stored` was not traced).
    pub condition: Option<f32>,
    /// A weapon (an item whose config `type` is `wpn_...`) in a slot of
    /// the kit in use: `m_ammo_in_magazine`. [LIKELY, as `in_hand`; a
    /// chambered round is not seen]
    pub magazine: Option<u8>,
    /// The slot of the kit in use it was found in.
    pub slot: Option<u8>,
}

/// What a player has left, from its block of a snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct Supplies {
    /// `m_is_alive` when the snapshot was made.
    pub alive: bool,
    /// The kit in use [LIKELY: `current_index`].
    pub kit: u8,
    /// Whether the kit's items were found in the inventory: with `false`
    /// every `in_hand`, `condition` and `magazine` is `None` and says
    /// nothing (a dead player's inventory, or a layout read wrong). For a
    /// player holding a picked gun (client patch 85), the own stacks the
    /// pick set aside are out of the inventory: read as the kit gives them.
    pub inventory_read: bool,
    /// By profile item, in the static info's order.
    pub items: Vec<ItemLeft>,
    /// [A334] The kit slot whose weapon is in hands: `inventory::serialize`'s `m_active_slot` (inventory+0x170), 2 bytes before the
    /// first slot item's record (fx-review A334b from the exe's write order; PROVEN on live worlds, A334c: 7 in 7,575 blocks, 10 in
    /// 646, swaps 46). Set at the
    /// selection (0x2FCB18), so in a swap it already names the new slot. `None` unless the inventory was read and the byte names a
    /// slot of the kit in use that holds a weapon.
    pub hands_slot: Option<u8>,
    /// [A334] The client's own carried weight `w` (`m_carried_weight`), kg, read before the artefact slots when nothing is carried
    /// (PROVEN, fx-review A334c: equal to `bot_skills`' kit weight, median 0.000, 94-95 % within 1.5 kg). `None` otherwise.
    pub carried_weight: Option<f32>,
    /// [A334] Whether the player carries an item (a battery): no layout without a carried object fits before the first record while
    /// a weapon slot is in hands (fx-review A334c: 0 of 420 such blocks sprint). `None` when that cannot be told.
    pub carrying: Option<bool>,
}

impl Supplies {
    /// Reads the block of the player at roster place `place` whose
    /// profile the static info gave as `profile`. `None`: the state is not
    /// one of that profile (too short for its items).
    pub fn read(
        block: &PlayerBlock,
        profile: &MatchProfile,
        dictionary: &Dictionary,
    ) -> Option<Self> {
        let head = PlayerState::read(block.state, profile.items.len())?;
        let mut items: Vec<ItemLeft> = profile
            .items
            .iter()
            .zip(&head.items)
            .map(|(item, stored)| ItemLeft {
                dict_id: item.dict_id,
                stack: dictionary.is_stack(item.dict_id),
                stored: *stored,
                in_hand: None,
                condition: None,
                magazine: None,
                slot: None,
            })
            .collect();
        let mut inventory_read = false;
        // [A334] The first slot item's record: the inventory's own fields just before it.
        let mut first: Option<usize> = None;
        let kit = profile.kits.get(usize::from(head.current_index));
        if let Some(kit) = kit {
            let state = block.state;
            let mut at = PlayerState::head_len(items.len());
            // Items come by ascending slot (0x2FE50A..0x2FE53B), each with
            // `player_id, player_profile_id, m_slot_id` after its amount
            // (u16, a stack) or condition (f32).
            for (slot, held) in kit.slots.iter().enumerate() {
                let Some((index, count)) = *held else {
                    continue;
                };
                let Some(item) = items.get_mut(usize::from(index)) else {
                    continue;
                };
                let ids = [block.place, head.current_index, slot as u8];
                let value = if item.stack { 2 } else { 4 };
                let found = (at..state.len().saturating_sub(value + 2)).find(|start| {
                    state[start + value..start + value + 3] == ids
                        && if item.stack {
                            u16::from_le_bytes([state[*start], state[start + 1]]) <= count
                        } else {
                            let condition = f32::from_le_bytes([
                                state[*start],
                                state[start + 1],
                                state[start + 2],
                                state[start + 3],
                            ]);
                            condition.is_finite() && condition >= 0.0
                        }
                });
                let Some(start) = found else {
                    continue;
                };
                inventory_read = true;
                first.get_or_insert(start);
                at = start + value + 3;
                item.slot = Some(slot as u8);
                if item.stack {
                    item.in_hand = Some(u16::from_le_bytes([state[start], state[start + 1]]));
                } else {
                    item.condition = Some(f32::from_le_bytes([
                        state[start],
                        state[start + 1],
                        state[start + 2],
                        state[start + 3],
                    ]));
                    let is_weapon = item_params(item.dict_id)
                        .is_some_and(|params| params.kind.starts_with("wpn"));
                    if is_weapon {
                        item.magazine = state
                            .get(start + MAGAZINE_AT)
                            .copied()
                            .filter(|rounds| *rounds <= MAGAZINE_MAX);
                    }
                }
            }
            // A pick (patch 85) sets own stacks aside, out of the inventory
            // (its read misses them; a borrowed item's header names its
            // donor's place, so none is read as the own): they are neither
            // charged nor refunded (the owner, 2026-11-02), so a stack of
            // the kit not found is taken as the kit gives it.
            if head.pickup.picks.iter().any(Option::is_some) {
                for (slot, held) in kit.slots.iter().enumerate() {
                    let Some((index, count)) = *held else { continue };
                    if let Some(item) = items.get_mut(usize::from(index)).filter(|item| item.stack && item.in_hand.is_none()) {
                        item.slot = Some(slot as u8);
                        item.in_hand = Some(count);
                        inventory_read = true;
                    }
                }
            }
        }
        let state = block.state;
        let byte = |back: usize| first.and_then(|at| at.checked_sub(back)).and_then(|at| state.get(at).copied());
        let hands_slot = byte(2).filter(|&slot| {
            kit.and_then(|kit| kit.slots.get(usize::from(slot)).copied().flatten())
                .and_then(|(index, _)| profile.items.get(usize::from(index)))
                .is_some_and(|item| item_params(item.dict_id).is_some_and(|params| params.kind.starts_with("wpn")))
        });
        // [A334c] Back from the first record: grenade slot (-1), active slot (-2), then the artefact slots (k, each a byte and a
        // begin byte when k > 0), k, the carried object's id (0xFF none), the weight's recalculation flag (0 or 0xFF) and `w`. A
        // layout fits for one k in 0..=8 with nothing carried; none fitting with a weapon slot in hands is a carrier; none fitting
        // otherwise is a first record read wrong (fx-review A334c on 8,438 live blocks: the fitting ones sprint 37 %, the carriers
        // 0 of 420).
        let weight_at = |back: usize| {
            first
                .and_then(|at| at.checked_sub(back))
                .and_then(|at| state.get(at..at + 4))
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .filter(|w| w.is_finite() && (0.0..200.0).contains(w))
        };
        let fitted = (0u8..=8).find_map(|k| {
            let n = 2 + if k > 0 { usize::from(k) + 1 } else { 0 };
            (byte(n + 1) == Some(k) && byte(n + 2) == Some(0xFF) && matches!(byte(n + 3), Some(0 | 0xFF)))
                .then(|| weight_at(n + 7))
                .flatten()
        });
        let (carrying, carried_weight) = match (fitted, byte(2)) {
            (Some(w), _) => (Some(false), Some(w)),
            (None, Some(7 | 10)) => (Some(true), None),
            (None, _) => (None, None),
        };
        Some(Self {
            alive: head.alive,
            kit: head.current_index,
            inventory_read,
            items,
            hands_slot,
            carried_weight,
            carrying,
        })
    }

    /// The same, from the world's typed views ([`srp_validate::world::validate_kept`], the world format's one definition)
    /// instead of a byte search: `state` the place's state to its inventory header, `items` its items and the rest when the
    /// match's kits are known. Each field keeps [`Self::read`]'s meaning: a kit item is the one whose header names this
    /// place, the kit in use and its slot (a picked gun's names its donor); a pick's own stacks not in the inventory are
    /// taken as the kit gives them; `carried_weight` is given only when nothing is carried, `carrying` whenever the header
    /// was read.
    pub fn of_world(
        place: u8,
        state: &srp_validate::world::PlayerState<'_>,
        items: Option<&srp_validate::world::ItemsAndRest<'_, '_>>,
        profile: &MatchProfile,
        dictionary: &Dictionary,
    ) -> Self {
        use srp_validate::world::{ItemBody, Left};
        let head = state.head();
        let kit_in_use = head.current_kit().get();
        let mut items_left: Vec<ItemLeft> = profile
            .items
            .iter()
            .zip(head.stored())
            .map(|(item, stored)| ItemLeft {
                dict_id: item.dict_id,
                stack: dictionary.is_stack(item.dict_id),
                stored,
                in_hand: None,
                condition: None,
                magazine: None,
                slot: None,
            })
            .collect();
        let mut inventory_read = false;
        let kit = profile.kits.get(usize::from(kit_in_use));
        if let (Some(kit), Some(read)) = (kit, items) {
            for (slot, held) in read.by_slot() {
                let Some(owner) = held.owner() else { continue };
                if owner.place().get() != place || owner.kit().get() != kit_in_use || owner.slot().get() != slot {
                    continue;
                }
                let Some((index, _)) = kit.slots.get(usize::from(slot)).copied().flatten() else {
                    continue;
                };
                let Some(item) = items_left.get_mut(usize::from(index)) else {
                    continue;
                };
                inventory_read = true;
                item.slot = Some(slot);
                match held.left() {
                    Left::Amount(amount) => item.in_hand = Some(amount),
                    Left::Condition(condition) => {
                        item.condition = Some(condition.get());
                        if let ItemBody::Weapon(gun) = held.body() {
                            item.magazine = Some(gun.ammo_in_magazine());
                        }
                    }
                }
            }
            if head.pickup().picks.iter().any(Option::is_some) {
                for (slot, held) in kit.slots.iter().enumerate() {
                    let Some((index, count)) = *held else { continue };
                    if let Some(item) = items_left.get_mut(usize::from(index)).filter(|item| item.stack && item.in_hand.is_none()) {
                        item.slot = Some(slot as u8);
                        item.in_hand = Some(count);
                        inventory_read = true;
                    }
                }
            }
        }
        let inventory = state.inventory();
        let hands_slot = inventory.active_slot().map(|slot| slot.get()).filter(|&slot| {
            kit.and_then(|kit| kit.slots.get(usize::from(slot)).copied().flatten())
                .and_then(|(index, _)| profile.items.get(usize::from(index)))
                .is_some_and(|item| item_params(item.dict_id).is_some_and(|params| params.kind.starts_with("wpn")))
        });
        let carrying = inventory.carried().is_some();
        Self {
            alive: head.alive(),
            kit: kit_in_use,
            inventory_read,
            items: items_left,
            hands_slot,
            carried_weight: (!carrying).then(|| inventory.carried_weight().get()),
            carrying: Some(carrying),
        }
    }

    /// What is left of each stack item, by dict id: what is in store,
    /// and, for a player alive with its inventory read, what is in its
    /// slots and its weapons' magazines. A magazine's rounds are counted
    /// to the ammunition in the slot after the weapon's, or the one after
    /// that [LIKELY: a weapon's two ammunition slots follow it, as the
    /// lobby lays a kit out; which of the two is loaded is not read]. A
    /// dead player has what is in store: it takes its slots' counts from
    /// there when it is back (0x2FCC4A).
    pub fn left(&self) -> BTreeMap<u16, u32> {
        let mut left = BTreeMap::new();
        for item in self.items.iter().filter(|item| item.stack) {
            let in_hand = if self.alive {
                u32::from(item.in_hand.unwrap_or(0))
            } else {
                0
            };
            *left.entry(item.dict_id).or_insert(0) += item.stored + in_hand;
        }
        if self.alive {
            for weapon in &self.items {
                let Some(rounds) = weapon.magazine else {
                    continue;
                };
                let Some(slot) = weapon.slot else {
                    continue;
                };
                let ammo = [slot + 1, slot + 2].into_iter().find_map(|slot| {
                    self.items
                        .iter()
                        .find(|item| item.stack && item.slot == Some(slot))
                });
                if let Some(ammo) = ammo {
                    *left.entry(ammo.dict_id).or_insert(0) += u32::from(rounds);
                }
            }
        }
        left
    }
}

/// For tests and tools: writes bits most significant first.
#[derive(Default)]
pub struct BitWriter {
    bytes: Vec<u8>,
    bits: usize,
}

impl BitWriter {
    pub fn put(&mut self, value: u32, bits: usize) {
        for bit in (0..bits).rev() {
            if self.bits.is_multiple_of(8) {
                self.bytes.push(0);
            }
            let last = self.bytes.len() - 1;
            self.bytes[last] |= ((value >> bit & 1) as u8) << (7 - self.bits % 8);
            self.bits += 1;
        }
    }

    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }
}

/// An animation state with a tree part of `tree` bits, `times` and
/// `floats`, each written plainly (not indexed): what [`animation_len`]
/// measures, for tests and tools.
pub fn animation_bytes(tree: &[bool], times: &[u32], floats: &[f32]) -> Vec<u8> {
    let mut out = BitWriter::default();
    out.put(tree.len() as u32, 16);
    for bit in tree {
        out.put(u32::from(*bit), 1);
    }
    out.put(times.len() as u32, 10);
    if !times.is_empty() {
        out.put(0, 1);
        out.put(times[0], 32);
        if times.len() > 1 {
            out.put(20, 5);
            for time in times {
                out.put(time.wrapping_sub(times[0]) & 0xF_FFFF, 20);
            }
        }
    }
    out.put(0, 1);
    out.put(floats.len() as u32, 10);
    for float in floats {
        out.put(float.to_bits(), 32);
    }
    out.finish()
}

/// A player state for tests and tools: the head, `inventory` after it.
pub fn state_bytes(head: &PlayerState, inventory: &[u8]) -> Vec<u8> {
    let flag = |set: bool| if set { 0xFF } else { 0 };
    let mut out = vec![head.current_index, head.target_index];
    out.extend(head.pickup.encode());
    for item in &head.items {
        out.extend(item.to_le_bytes());
    }
    out.extend([flag(head.alive), flag(head.has_to_die), 0]);
    out.extend(head.look_pitch.to_le_bytes());
    out.extend(head.rotation_y.to_le_bytes());
    out.extend([0; 4]);
    out.extend(head.actions_mask.to_le_bytes());
    out.extend([0; 4]);
    out.extend(head.effects.to_le_bytes());
    out.extend_from_slice(inventory);
    out
}

/// The pressure [`untouched_items`] gives a gun with a mechanism (client
/// patch 420) nobody has fired: a fresh pneumatic one's. A capacitor's and a
/// clockwork's is 204, and a gun's shape does not say which of them it is.
const FRESH_PRESSURE: u8 = 200;

/// The gun that a player holds, for [`untouched_items`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InHands {
    /// Its weapon slot; the next one is its first ammunition's.
    pub slot: u8,
    /// The rounds in it.
    pub magazine: u8,
    /// The rounds of that ammunition that he carries beside.
    pub spare: u16,
}

/// The items of a kit's inventory as a game saves them untouched, for tests
/// and scripted games (`srp_validate::world::Inventory`): each one's
/// amount or condition, its owner (`place`, `kit`) and slot, and its body
/// as cooked: a weapon with no round chambered, a medkit and an oxygen tank
/// not in use. The gun `in_hands` is the one its player holds, with these
/// rounds: idle, with its hands' part, its selector standing (`alive`) or
/// dead.
pub fn untouched_items(place: u8, kit: u8, items: &[Item], in_hands: Option<InHands>, alive: bool) -> Vec<u8> {
    let mut out = Vec::new();
    for item in items {
        let held = in_hands.filter(|gun| gun.slot == item.slot);
        let feeds = in_hands.filter(|gun| gun.slot + 1 == item.slot);
        match item.measure {
            Measure::Amount => out.extend(feeds.map_or(1, |gun| gun.spare).to_le_bytes()),
            Measure::Condition => out.extend(1.0f32.to_le_bytes()),
        }
        out.extend([place, kit, item.slot]);
        match item.body {
            Body::None | Body::GrenadeSet => {}
            Body::Medkit { .. } => out.push(0),
            // Not in use, its air (5 bytes); no Oxygen Rush, nothing used
            // toward the next (client patch 180's 6).
            Body::OxygenTank => out.extend([0; 11]),
            Body::Weapon(gun) => {
                // The seed as the constructor stores it (a minstd_rand's
                // state is 1..2^31-2, never 0), the tick.
                out.extend(1u32.to_le_bytes());
                out.extend([0; 4]);
                out.extend([0, held.map_or(0, |gun| gun.magazine), 0, 0]); // load, magazine, fire queue, ammo
                // Client patch 420's bytes come before the chamber's flag.
                if let Mechanism::Saved { .. } = gun.mechanism {
                    out.extend([FRESH_PRESSURE, 0, 0]); // no spin, no heat
                }
                if gun.chamber == Chamber::Saved {
                    out.push(0);
                }
                if held.is_none() {
                    continue;
                }
                // No ammo switch (a list of two or more saves it), the
                // recoil's seed and no shot.
                if matches!(gun.ammo, Ammo::Kit(list) if list >= 2) {
                    out.extend(u32::MAX.to_le_bytes());
                }
                out.extend(0u32.to_le_bytes());
                out.extend(u32::MAX.to_le_bytes());
                // Two settled dispersions, the skill influence, not aimed
                // and its settled progress.
                let settled = |out: &mut Vec<u8>| {
                    out.extend([0; 16]);
                    out.extend(u32::MAX.to_le_bytes());
                };
                settled(&mut out);
                settled(&mut out);
                out.extend(0f32.to_le_bytes());
                out.push(0);
                settled(&mut out);
                // No sprint animation waited for, no auto reload, its idle
                // state with its flag.
                out.extend([6, 0]);
                let idle = gun.states.iter().position(|state| *state == GunState::Flag);
                out.extend([idle.unwrap_or(0) as u8, 0]);
                // The portable object: a seed, the leg, the selector's
                // state (standing; dead with its flag and animation), the
                // eight hit parts.
                out.extend([0; 5]);
                if alive {
                    out.push(0);
                } else {
                    out.extend([6, 0, 0]);
                }
                out.extend([0; 96]);
            }
        }
    }
    out
}

/// A block's bytes: the length, the state, the flag, the animation.
pub fn block_bytes(state: &[u8], animation: Option<&[u8]>) -> Vec<u8> {
    let mut out = (state.len() as u16).to_le_bytes().to_vec();
    out.extend_from_slice(state);
    out.push(if animation.is_some() { 0xFF } else { 0 });
    out.extend_from_slice(animation.unwrap_or(&[]));
    out
}

#[cfg(test)]
mod tests {
    use super::super::motion;
    use super::super::static_info::{MatchItem, MatchKit};
    use super::*;
    use srp_validate::world::{
        Block, Context, Gun, Inventory, ItemBody, WorldBeyond, OxygenTank, Profile, WeaponState, own_gun_id, player_tail_kept,
    };
    use weapon_pickup::WeaponSlot;

    #[test]
    fn an_animation_states_length_comes_from_its_own_bits() {
        // No tree, no times, no floats: 16 + 10 + 1 + 10 bits, 5 bytes.
        assert_eq!(animation_bytes(&[], &[], &[]), [0, 0, 0, 0, 0]);
        assert_eq!(animation_len(&[0, 0, 0, 0, 0, 0xAA]), Some(5));
        // A tree of 3 bits, one time (its base only), two floats.
        let bytes = animation_bytes(&[true, false, true], &[70_000], &[1.0, -2.5]);
        // 16 + 3 + 10 + 1 + 32 + 1 + 10 + 64 = 137 bits.
        assert_eq!(bytes.len(), 18);
        assert_eq!(bytes[..2], [0, 3]);
        assert_eq!(bytes[2] >> 5, 0b101);
        let mut longer = bytes.clone();
        longer.extend([0xEE; 9]);
        assert_eq!(animation_len(&longer), Some(18));
        // Three times: a 5-bit width, then each.
        let bytes = animation_bytes(&[], &[100, 150, 200], &[]);
        // 16 + 10 + 1 + 32 + 5 + 60 + 1 + 10 = 135 bits.
        assert_eq!(bytes.len(), 17);
        assert_eq!(animation_len(&bytes), Some(17));
        // Cut short: no length.
        assert_eq!(animation_len(&bytes[..16]), None);
        assert_eq!(animation_len(&[]), None);
    }

    #[test]
    fn indexed_tables_are_measured_too() {
        // Times: 4 of them, indexed, 2 different ones of 7 bits; floats: 3,
        // indexed, 1 different one.
        let mut out = BitWriter::default();
        out.put(5, 16);
        out.put(0b10110, 5);
        out.put(4, 10); // count
        out.put(1, 1); // indexed
        out.put(1_000, 32); // base
        out.put(7, 5); // bits each
        out.put(2, 3); // different ones: width(4) = 3 bits
        out.put(0x55, 7); // the second one (the first is the base)
        for index in [0, 1, 1, 0] {
            out.put(index, 2); // width(2) = 2 bits
        }
        out.put(1, 1); // indexed
        out.put(3, 10);
        out.put(1, 2); // different ones: width(3) = 2 bits
        out.put(1.5f32.to_bits(), 32);
        for _ in 0..3 {
            out.put(0, 1); // width(1) = 1 bit
        }
        let bits = 16 + 5 + 10 + 1 + 32 + 5 + 3 + 7 + 8 + 1 + 10 + 2 + 32 + 3;
        let bytes = out.finish();
        assert_eq!(bytes.len(), usize::div_ceil(bits, 8));
        let mut longer = bytes.clone();
        longer.extend([0xFF; 4]);
        assert_eq!(animation_len(&longer), Some(bytes.len()));
    }

    #[test]
    fn the_blocks_are_walked_from_the_front() {
        let animation = animation_bytes(&[true; 11], &[5, 6], &[0.25]);
        let mut body = 0b101u32.to_le_bytes().to_vec();
        body.extend(block_bytes(&[1, 2, 3], Some(&animation)));
        body.extend(block_bytes(&[9; 40], None));
        let players_end = body.len();
        for section in [&[7u8; 3][..], &[], &[1], &[], &[2, 2], &[]] {
            body.extend((section.len() as u16).to_le_bytes());
            body.extend_from_slice(section);
        }
        let (walked, end) = walk(&body).unwrap();
        assert_eq!(end, players_end);
        assert_eq!(
            walked,
            [
                PlayerBlock {
                    place: 0,
                    state: &[1, 2, 3],
                    animation: Some(&animation[..]),
                },
                PlayerBlock {
                    place: 2,
                    state: &[9; 40],
                    animation: None,
                },
            ]
        );
        assert_eq!(blocks(&body).unwrap(), walked);
        // A byte more or less after the sections: not a body.
        assert_eq!(blocks(&body[..body.len() - 1]), None);
        body.push(0);
        assert_eq!(blocks(&body), None);
        // No players: the sections follow the mask.
        assert_eq!(
            blocks(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            Some(Vec::new())
        );
    }

    /// A profile with one kit: an AK-74M (3) in slot 7 with 5.45x39 (7) in
    /// slot 8, RGD-5 grenades (5) in slot 19.
    fn profile() -> MatchProfile {
        let item = |dict_id: u16, condition_or_stack: u32| MatchItem {
            instance_id: u32::from(dict_id),
            dict_id,
            condition_or_stack,
            ..MatchItem::default()
        };
        let mut kit = MatchKit::empty(1, "");
        kit.slots[7] = Some((0, 1));
        kit.slots[8] = Some((1, 120));
        kit.slots[19] = Some((2, 2));
        MatchProfile {
            team: 0,
            name: "tester".to_owned(),
            clan_tag: String::new(),
            protection: 10,
            kits: vec![kit],
            items: vec![item(3, 1_000_000), item(7, 300), item(5, 6)],
            squad: 0,
            face: crate::v026g::faces::Face::DEFAULT,
            notice: crate::v026g::match_msgs::static_info::Notice::Skipped,
        }
    }

    fn head(alive: bool) -> PlayerState {
        PlayerState {
            current_index: 0,
            target_index: 0,
            pickup: weapon_pickup::Record::EMPTY,
            // The condition, 180 rounds and 4 grenades in store.
            items: vec![990_000, 180, 4],
            alive,
            has_to_die: false,
            look_pitch: 0.5,
            rotation_y: -1.0,
            actions_mask: 0x21,
            effects: 0,
        }
    }

    /// The inventory of place 4: some bytes, the weapon with 17 rounds in
    /// its magazine, 95 rounds, 1 grenade.
    fn inventory() -> Vec<u8> {
        let mut bytes = vec![0xA5; 40];
        // The weapon: f32 condition, player, kit, slot; seed, time, a bool,
        // the magazine.
        bytes.extend(0.99f32.to_le_bytes());
        bytes.extend([4, 0, 7]);
        bytes.extend([0x11; 8]);
        bytes.push(0);
        bytes.push(17);
        bytes.extend([0x22; 30]);
        // The ammunition and the grenades: u16 amount, player, kit, slot.
        bytes.extend([95, 0, 4, 0, 8]);
        bytes.extend([1, 0, 4, 0, 19]);
        bytes.extend([0x33; 12]);
        bytes
    }

    #[test]
    fn the_head_of_a_state_is_read_byte_for_byte() {
        let state = state_bytes(&head(true), &[]);
        assert_eq!(state.len(), PlayerState::head_len(3));
        assert_eq!(
            state,
            [
                0, 0, // current and target index
                8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // patch 85's record (version 8), empty
                0, 0, 0, 0, 0, 0, 0, 0, // no pick, no own wear
                0, // no drop's recipe
                0x30, 0x1B, 0x0F, 0x00, // the weapon's condition, 990 000
                180, 0, 0, 0, // rounds in store
                4, 0, 0, 0, // grenades in store
                0xFF, 0, 0, // alive, has to die, select animations
                0, 0, 0, 0x3F, // look pitch 0.5
                0, 0, 0x80, 0xBF, // rotation -1
                0, 0, 0, 0, // the input
                0x21, 0, 0, 0, // actions
                0, 0, 0, 0, // the effect player's time
                0, 0, 0, 0, // effects
            ]
        );
        assert_eq!(PlayerState::read(&state, 3), Some(head(true)));
        // Too short for the profile's items, or a bool that is none.
        assert_eq!(PlayerState::read(&state, 4), None);
        let mut wrong = state.clone();
        wrong[FIELDS_AT + 12] = 1;
        assert_eq!(PlayerState::read(&wrong, 3), None);
        // A pickup record that does not decode.
        let mut wrong = state.clone();
        wrong[2] = 0;
        assert_eq!(PlayerState::read(&wrong, 3), None);
    }

    /// [A334] The inventory's own fields before the first slot item's record: the active slot 2 bytes before it, the carried
    /// object's id 4 before (0xFF none), the artefacts 3 before, and the carried weight 9 before when neither is held.
    #[test]
    fn the_hands_slot_the_carrier_and_the_carried_weight_are_read() {
        let dictionary = Dictionary::shared();
        let mut inventory = inventory();
        inventory[40 - 2] = 7;
        inventory[40 - 4] = 0xFF;
        inventory[40 - 3] = 0;
        inventory[40 - 5] = 0; // the recalculation flag
        inventory[40 - 9..40 - 5].copy_from_slice(&23.5f32.to_le_bytes());
        let state = state_bytes(&head(true), &inventory);
        let block = PlayerBlock { place: 4, state: &state, animation: None };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert_eq!(supplies.hands_slot, Some(7), "the weapon in slot 7");
        assert_eq!(supplies.carrying, Some(false));
        assert_eq!(supplies.carried_weight, Some(23.5));
        // One artefact slot (k 1: its byte, its begin byte): the carried id and the weight sit two bytes further back.
        let mut art = inventory.clone();
        art[40 - 3] = 0xFF; // the artefact
        art[40 - 4] = 15; // its begin
        art[40 - 5] = 1; // k
        art[40 - 6] = 0xFF; // nothing carried
        art[40 - 7] = 0; // the recalculation flag
        art[40 - 11..40 - 7].copy_from_slice(&31.25f32.to_le_bytes());
        let state = state_bytes(&head(true), &art);
        let block = PlayerBlock { place: 4, state: &state, animation: None };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert_eq!((supplies.hands_slot, supplies.carrying, supplies.carried_weight), (Some(7), Some(false), Some(31.25)));
        // A carried item: no layout fits; with a weapon in hands, carrying.
        inventory[40 - 4] = 3;
        let state = state_bytes(&head(true), &inventory);
        let block = PlayerBlock { place: 4, state: &state, animation: None };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert_eq!((supplies.hands_slot, supplies.carrying, supplies.carried_weight), (Some(7), Some(true), None));
        // Neither fitting nor a weapon slot in hands: not told.
        inventory[40 - 2] = 8;
        let state = state_bytes(&head(true), &inventory);
        let block = PlayerBlock { place: 4, state: &state, animation: None };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert_eq!((supplies.hands_slot, supplies.carrying, supplies.carried_weight), (None, None, None));
    }

    #[test]
    fn what_a_player_has_left_is_its_store_its_slots_and_its_magazine() {
        let dictionary = Dictionary::shared();
        let state = state_bytes(&head(true), &inventory());
        let block = PlayerBlock {
            place: 4,
            state: &state,
            animation: None,
        };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert!(supplies.alive && supplies.inventory_read);
        assert_eq!(supplies.kit, 0);
        assert_eq!(
            supplies.items,
            [
                ItemLeft {
                    dict_id: 3,
                    stack: false,
                    stored: 990_000,
                    in_hand: None,
                    condition: Some(0.99),
                    magazine: Some(17),
                    slot: Some(7),
                },
                ItemLeft {
                    dict_id: 7,
                    stack: true,
                    stored: 180,
                    in_hand: Some(95),
                    condition: None,
                    magazine: None,
                    slot: Some(8),
                },
                ItemLeft {
                    dict_id: 5,
                    stack: true,
                    stored: 4,
                    in_hand: Some(1),
                    condition: None,
                    magazine: None,
                    slot: Some(19),
                },
            ]
        );
        // 180 + 95 + 17 rounds, 4 + 1 grenades.
        assert_eq!(supplies.left(), BTreeMap::from([(7, 292), (5, 5)]));

        // Dead: what is in store is what is left.
        let state = state_bytes(&head(false), &inventory());
        let block = PlayerBlock {
            place: 4,
            state: &state,
            animation: None,
        };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert!(!supplies.alive);
        assert_eq!(supplies.left(), BTreeMap::from([(7, 180), (5, 4)]));

        // Another place's block: the headers are not this player's.
        let block = PlayerBlock {
            place: 5,
            state: &state,
            animation: None,
        };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert!(!supplies.inventory_read);
        assert!(supplies.items.iter().all(|item| item.in_hand.is_none()));
        // Holding a borrowed gun (patch 85): the kit's items found are read
        // as found (here none set aside); a stack set aside is not (below,
        // `a_borrowing_players_set_aside_ammunition_is_not_charged`).
        let recipe = weapon_pickup::Recipe::Kit(weapon_pickup::KitGun {
            place: weapon_pickup::Place::new(2).unwrap(),
            kit: weapon_pickup::Kit::new(1).unwrap(),
            slot: weapon_pickup::WeaponSlot::Second,
        });
        let pick = weapon_pickup::Pick { taken: weapon_pickup::Ms(5_000), recipe };
        let held = weapon_pickup::Held { pick, own: weapon_pickup::Wear::of(0.9) };
        let pickup = weapon_pickup::Record { picks: [Some(held), None], ..weapon_pickup::Record::EMPTY };
        let state = state_bytes(&PlayerState { pickup, ..head(true) }, &inventory());
        let block = PlayerBlock {
            place: 4,
            state: &state,
            animation: None,
        };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert!(supplies.alive && supplies.inventory_read);
        let own = |dict_id: u16| supplies.items.iter().find(|item| item.dict_id == dict_id).unwrap().in_hand;
        assert_eq!((own(7), own(5)), (Some(95), Some(1)));
        // A state too short for the profile is not read at all.
        let block = PlayerBlock {
            place: 4,
            state: &state[..20],
            animation: None,
        };
        assert_eq!(Supplies::read(&block, &profile(), dictionary), None);
    }

    /// The owner's case (2026-11-01): the AK kit of place 4 took a PKP
    /// (patch 85), fired 300 rounds with it, and the match ends with it in
    /// hand. Its inventory holds the borrowed PKP and its ammunition, whose
    /// headers name their donor's place (2); its own AK and its 5.45 are set
    /// aside, neither charged nor refunded (2026-11-02): the 5.45 is taken as
    /// the kit gives it (120), nothing of the 300 rounds is its.
    #[test]
    fn a_borrowing_players_set_aside_ammunition_is_not_charged() {
        let dictionary = Dictionary::shared();
        let mut inventory = vec![0xA5; 40];
        // The borrowed PKP: f32 condition, donor 2, kit 1, slot 7, then 5 in its magazine.
        inventory.extend(0.8f32.to_le_bytes());
        inventory.extend([2, 1, 7]);
        inventory.extend([0x11; 8]);
        inventory.push(0);
        inventory.push(5);
        inventory.extend([0x22; 30]);
        // Its 7N13 in slot 8 (its donor's header), the own grenade in slot 19.
        inventory.extend([100, 0, 2, 1, 8]);
        inventory.extend([1, 0, 4, 0, 19]);
        inventory.extend([0x33; 12]);
        let recipe = weapon_pickup::Recipe::Kit(weapon_pickup::KitGun {
            place: weapon_pickup::Place::new(2).unwrap(),
            kit: weapon_pickup::Kit::new(1).unwrap(),
            slot: weapon_pickup::WeaponSlot::First,
        });
        let pick = weapon_pickup::Pick { taken: weapon_pickup::Ms(5_000), recipe };
        let pickup = weapon_pickup::Record {
            picks: [Some(weapon_pickup::Held { pick, own: weapon_pickup::Wear::of(0.9) }), None],
            ..weapon_pickup::Record::EMPTY
        };
        let state = state_bytes(&PlayerState { pickup, ..head(true) }, &inventory);
        let block = PlayerBlock {
            place: 4,
            state: &state,
            animation: None,
        };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert!(supplies.alive && supplies.inventory_read);
        let own = |dict_id: u16| *supplies.items.iter().find(|item| item.dict_id == dict_id).unwrap();
        assert_eq!((own(7).slot, own(7).in_hand), (Some(8), Some(120)), "the set-aside 5.45 as the kit gives it");
        assert_eq!(own(5).in_hand, Some(1));
        // 180 in store + the kit's 120; 4 + 1 grenades.
        assert_eq!(supplies.left(), BTreeMap::from([(7, 300), (5, 5)]));
    }

    #[test]
    fn an_amount_over_the_slots_count_is_no_header() {
        let dictionary = Dictionary::shared();
        // 200 "rounds" before the id bytes of slot 8, which holds 120 at
        // most: skipped; the real header comes later.
        let mut inventory = vec![200, 0, 4, 0, 8];
        inventory.extend([60, 0, 4, 0, 8]);
        let state = state_bytes(&head(true), &inventory);
        let block = PlayerBlock {
            place: 4,
            state: &state,
            animation: None,
        };
        let supplies = Supplies::read(&block, &profile(), dictionary).unwrap();
        assert_eq!(supplies.items[1].in_hand, Some(60));
        assert_eq!(supplies.items[0].magazine, None);
    }

    /// Each shape an item of a kit has is written as the world's check reads
    /// it, the state to its exact end: a gun in the hands and one put away, a
    /// player alive and one dead.
    #[test]
    fn an_untouched_kit_is_read_to_its_states_end() {
        const STATES: [GunState; 5] =
            [GunState::FlagByte, GunState::FlagByte, GunState::Flag, GunState::FlagByte, GunState::Fire];
        let (plain, spins) = (Mechanism::Saved { allow_spin: false }, Mechanism::Saved { allow_spin: true });
        for mechanism in [Mechanism::NotSaved, plain, spins] {
            let pressure = (mechanism != Mechanism::NotSaved).then_some((FRESH_PRESSURE, 0, 0));
            for chamber in [Chamber::NotSaved, Chamber::Saved] {
                let chambered = (chamber == Chamber::Saved).then_some(false);
                for (ammo, alive) in [(1, true), (2, true), (1, false), (2, false)] {
                    let gun = Gun { states: &STATES, chamber, mechanism, ammo: Ammo::Kit(ammo) };
                    let (guns, tanks) = untouched_kit_read(gun, alive);
                    let saved = guns.iter().map(|gun| {
                        let state = gun.mechanism().map(|state| (state.pressure, state.spin, state.heat));
                        (state, gun.round_chambered(), gun.in_hand().is_some())
                    });
                    let expected = [(pressure, chambered, true), (pressure, chambered, false)];
                    assert_eq!(saved.collect::<Vec<_>>(), expected, "{gun:?}, alive {alive}");
                    assert_eq!(tanks.iter().map(OxygenTank::active).collect::<Vec<_>>(), [false]);
                }
            }
        }
    }

    /// The guns and the oxygen tanks the world's check reads of place 1's
    /// untouched kit: armour, `gun` in the hands and once more put away, a
    /// stack, a medkit, a tank and grenades.
    fn untouched_kit_read(gun: Gun<'static>, alive: bool) -> (Vec<WeaponState>, Vec<OxygenTank>) {
        let item = |slot, measure, body| Item { slot, measure, body };
        let items = [
            item(0, Measure::Condition, Body::None),
            item(7, Measure::Condition, Body::Weapon(gun)),
            item(8, Measure::Amount, Body::None),
            item(10, Measure::Condition, Body::Weapon(gun)),
            item(13, Measure::Amount, Body::Medkit { influences: 3 }),
            item(14, Measure::Condition, Body::OxygenTank),
            item(19, Measure::Amount, Body::GrenadeSet),
        ];
        let kits: [[&[Item]; srp_validate::KITS]; 2] = [[&[], &[], &[]], [&items, &[], &[]]];
        let held = own_gun_id(&kits[1], 1, 0, WeaponSlot::First).expect("a gun in slot 7");
        // No hit effect; the gun in the hands and the next; no stamina and no
        // weight; nothing carried, no artefact, the gun's slot, no grenade.
        let mut inventory = vec![0; 4];
        inventory.extend([held, held]);
        inventory.extend([0; 29 + 5]);
        inventory.extend([0xFF, 0, 7, 23]);
        inventory.extend(untouched_items(1, 0, &items, Some(InHands { slot: 7, magazine: 30, spare: 90 }), alive));
        let tail = motion::Tail {
            time_ms: 5_000,
            speed: 0.0,
            health: 1.0,
            inserted_time_ms: 0,
            physics_position: alive.then_some([0.0; 3]),
            crouching: false,
            sprinting: false,
            recent_hits: Vec::new(),
            leg_damage_ends: [None; 2],
            leg_last_hits: [0; 2],
        };
        let head = head(alive);
        let state = motion::state_bytes(&head, &inventory, &tail);
        let profiles = [Profile { usable_kits: 1, items: head.items.len(), ..Profile::default() }; 2];
        let inventory = Inventory { kits: &kits, ladder: &[], desk: &[], body_parts: 20 };
        let context = Context {
            time: tail.time_ms,
            places: 2,
            game_mode: srp_validate::mode::TEAM_DEATHMATCH,
            batteries: 0,
            respawn_points: None,
            team_2_points: None,
            profiles: Some(&profiles),
            artefacts: None,
            objects: None,
            inventory: Some(&inventory),
            dict_ids: None,
            artefact_hunt: None,
            catch_the_battery: None,
            kind: WorldBeyond::Plain,
            clips: None,
        };
        let (mut guns, mut tanks) = (Vec::new(), Vec::new());
        let block = Block { place: 1, at: 0, state: &state };
        let read = player_tail_kept(&block, &context, &mut |_, _, items| {
            for item in items.expect("the kits are known").items() {
                match item.body() {
                    ItemBody::Weapon(gun) => guns.push(gun),
                    ItemBody::OxygenTank(tank) => tanks.push(tank),
                    ItemBody::Medkit(_) | ItemBody::None => {}
                }
            }
        });
        assert_eq!(read, Ok(()), "{gun:?}, alive {alive}");
        (guns, tanks)
    }
}

/// The client patch revision from which a state ends with client patch 78's
/// carry snapshot (`motion`'s `native_state`).
pub const CARRY_REVISION: u16 = 38;
/// The client patch revision from which a state has client patch 85's pickup
/// record after the two kit indices: version 4 (48 bytes) in revision 41.
pub const PICKUP_REVISION: u16 = 41;
/// The client patch revision from which the pickup record is today's
/// (`weapon_pickup::Record`, version 8, 29 bytes).
pub const PICKUP_V8_REVISION: u16 = 42;
/// The bytes of revision 41's pickup record (version 4: 20 bytes and two
/// parked kits of 2 + 3 x 4).
const PICKUP_V4_BYTES: usize = 48;

/// A state that a client of patch revision `revision` wrote, in the layout
/// this server reads ([`PlayerState::read`], `Motion::read`): for recordings,
/// saved worlds and fixtures made before (A218, the owner's of 2026-11-01:
/// read them too).
/// - Before revision 41 the state has no pickup record: the empty one goes
///   after the two kit indices.
/// - Revision 41's record (version 4) is replaced by the empty one: its
///   picks are not read.
/// - Before revision 38 there is no carry snapshot either: a new carry's
///   goes at the end.
///
/// From revision 42 on the state is as it is. `None`: a state too short for
/// its kit indices, or for revision 41's record.
pub fn state_at_revision(state: &[u8], revision: u16) -> Option<std::borrow::Cow<'_, [u8]>> {
    use artefact_carry::carry::Carry;
    use std::borrow::Cow;
    if revision >= PICKUP_V8_REVISION {
        return Some(Cow::Borrowed(state));
    }
    let skip = if revision >= PICKUP_REVISION { PICKUP_V4_BYTES } else { 0 };
    let rest = state.get(2 + skip..)?;
    let mut out = Vec::with_capacity(state.len() + weapon_pickup::Record::BYTES + Carry::SNAPSHOT_SIZE);
    out.extend_from_slice(&state[..2]);
    out.extend(weapon_pickup::Record::EMPTY.encode());
    out.extend_from_slice(rest);
    if revision < CARRY_REVISION {
        out.extend(Carry::NEW.snapshot());
    }
    Some(Cow::Owned(out))
}

#[cfg(test)]
mod revision_tests {
    use super::super::motion::Motion;
    use super::*;

    fn today() -> Vec<u8> {
        let head = PlayerState {
            current_index: 1,
            target_index: 1,
            pickup: weapon_pickup::Record::EMPTY,
            items: vec![990_000, 180, 4],
            alive: true,
            has_to_die: false,
            look_pitch: 0.25,
            rotation_y: -2.0,
            actions_mask: 0xa,
            effects: 0,
        };
        state_bytes(&head, &[0xA5; 40])
    }

    #[test]
    fn a_state_of_revision_42_or_later_is_read_as_it_is() {
        let state = today();
        for revision in [42, 48, 60] {
            assert_eq!(state_at_revision(&state, revision).unwrap().as_ref(), &state[..]);
        }
    }

    #[test]
    fn a_state_before_revision_41_gets_the_empty_pickup_record() {
        let state = today();
        let mut old = state[..2].to_vec();
        old.extend_from_slice(&state[FIELDS_AT..]);
        for revision in [38, 40] {
            let now = state_at_revision(&old, revision).unwrap();
            assert_eq!(now.as_ref(), &state[..], "{revision}");
            assert_eq!(PlayerState::read(&now, 3).unwrap().items, vec![990_000, 180, 4]);
        }
        assert_eq!(PlayerState::read(&old, 3), None, "main's reader refuses it as it is");
    }

    #[test]
    fn revision_41s_record_is_replaced_by_the_empty_one() {
        let state = today();
        let mut old = state[..2].to_vec();
        let mut v4 = [0u8; PICKUP_V4_BYTES];
        v4[0] = 4;
        old.extend_from_slice(&v4);
        old.extend_from_slice(&state[FIELDS_AT..]);
        assert_eq!(state_at_revision(&old, 41).unwrap().as_ref(), &state[..]);
        assert_eq!(state_at_revision(&[1, 1, 4], 41), None, "too short for its record");
    }

    #[test]
    fn a_state_before_revision_38_gets_a_carry_snapshot_too() {
        use artefact_carry::carry::Carry;
        let state = today();
        let mut old = state[..2].to_vec();
        old.extend_from_slice(&state[FIELDS_AT..]);
        let now = state_at_revision(&old, 34).unwrap();
        assert_eq!(&now[..state.len()], &state[..]);
        assert_eq!(&now[state.len()..], &Carry::NEW.snapshot()[..]);
    }

    /// A world a live client uploaded with client patch 78 (rev 38): School,
    /// day 4, match 4758f64b at 203,850 ms, 20 places, 1 human and 19 server
    /// bots, all alive (A154, e28746ead). Read through [`state_at_revision`],
    /// every body of it reads under today's layout, as it did then.
    #[test]
    fn every_body_of_a_live_rev_38_world_reads_at_its_revision() {
        const WORLD: &[u8] =
            include_bytes!("../../../../../resources/worlds-026g/school_rev38_4758f64b_203850.bin");
        const TIME_MS: u32 = 203_850;
        let (blocks, _) = walk(WORLD).expect("the world's player blocks");
        assert_eq!(blocks.len(), 20);
        let bodies: Vec<(u8, Motion)> = blocks
            .iter()
            .filter_map(|block| {
                let state = state_at_revision(block.state, 38)?;
                Motion::find(&state, TIME_MS).map(|(_, motion)| (block.place, motion))
            })
            .filter(|(_, motion)| motion.body.is_some())
            .collect();
        assert!(bodies.len() * 100 >= blocks.len() * 99, "{} of {} blocks read with a body", bodies.len(), blocks.len());
        // Without it, today's reader finds none.
        assert!(blocks.iter().all(|block| Motion::find(block.state, TIME_MS).is_none()));
        // Place 1, as the recording and the snapshot table read it: feet
        // (48.022, 15.606, 117.538), yaw -2.1051, keys 0xa.
        let (_, one) = bodies.iter().find(|(place, _)| *place == 1).expect("place 1");
        let feet = one.body.as_ref().unwrap().feet();
        assert!(
            (feet[0] - 48.022).abs() < 0.01 && (feet[1] - 15.606).abs() < 0.01 && (feet[2] - 117.538).abs() < 0.01,
            "{feet:?}"
        );
        assert!((one.rotation_y + 2.1051).abs() < 1e-3 && one.actions_mask == 0xa && one.alive);
    }
}
