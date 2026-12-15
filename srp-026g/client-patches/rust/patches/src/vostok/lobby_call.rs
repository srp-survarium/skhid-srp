//! The lobby movie's calls to the exe at `lobby.callback` (patch 207): its
//! `ExternalInterface.call(method, ...)` at lobby_menu::scaleform_callback's
//! start (0x28C2C0), before the menu's logic matches the name with its own
//! (lobby_menu_logic::call 0x2812E0); and the lobby's inventory, which such a
//! call acts on ([`LobbyInventory`]).
//!
//! A value of an upgrade on its host goes to the lobby as the decal editor's
//! accept sends it ([`LobbyInventory::place_upgrade`]): `46 05 <active kit>
//! <host> <upgrade> <u64 value>` by the game's own send_apply_decal
//! (0x270950), which then writes the value into the inventory's record whose
//! item id is the upgrade's and copies the account's items
//! (copy_account_items 0x270320). A weapon's records are srp's weapon kit
//! (`weapon-kit`): the record of that id can be a kit, whose value is not the
//! upgrade's, so the host is given the records the caller packed (the kit as
//! the server holds it after the request) and the account's items are copied
//! again.
//!
//! An item's form switched (patch 276) is srp's own request, `46 0B <item>`
//! ([`LobbyInventory::switch_form`]), and so is a weapon's name (patch 312),
//! `46 0C <item> <u8 length> <name>` ([`LobbyInventory::rename_item`]), and a
//! loadout's, `46 0D <u32 loadout> <u8 length> <name>`
//! ([`LobbyInventory::rename_loadout`]), each
//! written as the game's lobby senders write theirs: on the lobby client's match client (+8), new_packet
//! (0x37A0E0) with the id, the fields by the game's writers, enqueue
//! (0x379640).

use core::ffi::{CStr, c_void};
use core::marker::PhantomData;

use weapon_kit::{RECORDS, Record, Wire};

use super::context::Context;
use super::hook::Thread;
use super::lobby;
use super::ui::{GFX_NUMBER, GFX_UINT, TEXT_LIMIT, c_string, string_argument};
use super::upgrades::{self, Records};
use crate::raw;

/// A GFx value's type of a signed int (Scaleform::GFx::Value's VT_Int).
const GFX_INT: u32 = 3;
/// A GFx value's type bits (the rest its managed and display bits).
const GFX_TYPE: u32 = 0x3F;
/// The lobby's inventory requests (`46 <sub>`, the lobby's parse_inventory).
const INVENTORY_REQUEST: u32 = 0x46;
/// srp's sub of them: an item's form switched (`46 0B <u32 item>`).
const SWITCH_FORM: u8 = 0x0B;
/// srp's sub of them: an item named (`46 0C <u32 item> <str name>`).
const RENAME_ITEM: u8 = 0x0C;
/// srp's sub of them: a loadout named (`46 0D <u32 loadout> <str name>`).
const RENAME_LOADOUT: u8 = 0x0D;

/// The lobby movie's call to the exe at `lobby.callback`.
pub struct LobbyCall<'c> {
    handler: raw::LobbyMenuExternal,
    frame: raw::LobbyCallbackFrame,
    method: &'c CStr,
    thread: &'c Thread,
}

impl<'c> LobbyCall<'c> {
    pub fn at(ctx: &'c Context<'_>) -> Option<LobbyCall<'c>> {
        use raw::site::lobby_callback as site;
        // SAFETY: the context is this site's: the lobby menu's flash external
        // handler and the callback's frame, alive for the call, on the lobby's
        // thread; the method's name a C string the movie gave.
        let (handler, frame, method) = unsafe {
            let (handler, frame) = (site::menu(ctx)?, site::frame(ctx)?);
            (handler, frame, c_string(frame.method(), TEXT_LIMIT)?)
        };
        Some(LobbyCall { handler, frame, method, thread: ctx.thread() })
    }

    pub fn method(&self) -> &CStr {
        self.method
    }

    pub fn thread(&self) -> &Thread {
        self.thread
    }

    /// The call's argument `index` when it is a whole number a u32 holds: a
    /// GFx uint, an int not below 0, or a Number (an AS3 `uint` reaches the
    /// exe as one of them; the native handlers read their +8, 0x29A837).
    pub fn uint_argument(&self, index: u32) -> Option<u32> {
        // SAFETY: the callback's arguments and their count, alive for the
        // call; `index` below the count.
        let (kind, low, high) = unsafe {
            if index >= *self.frame.count() {
                return None;
            }
            let value = self.frame.arguments()?.at(index as usize);
            (*value.kind() & GFX_TYPE, *value.value(), *value.value_high())
        };
        match kind {
            GFX_UINT => Some(low),
            GFX_INT => u32::try_from(low as i32).ok(),
            GFX_NUMBER => whole(f64::from_bits(u64::from(high) << 32 | u64::from(low))),
            _ => None,
        }
    }

    /// The call's argument `index` when it is a string.
    pub fn string_argument(&self, index: u32) -> Option<&CStr> {
        // SAFETY: the callback's arguments and their count, alive for the call.
        unsafe { string_argument(self.frame.arguments(), *self.frame.count(), index) }
    }

    /// The call's argument count.
    pub fn argument_count(&self) -> u32 {
        // SAFETY: the callback's argument count, alive for the call.
        unsafe { *self.frame.count() }
    }

    /// The lobby menu the call came to.
    pub(super) fn menu(&self) -> Option<raw::LobbyMenu> {
        // SAFETY: the handler's own logic and its menu live as long as the lobby menu, on its thread.
        unsafe { self.handler.logic().menu() }
    }

    /// The call's one argument, when it has exactly one and it is a whole
    /// number a u32 holds ([`LobbyCall::uint_argument`]).
    pub fn sole_uint_argument(&self) -> Option<u32> {
        // SAFETY: the callback's argument count, alive for the call.
        let count = unsafe { *self.frame.count() };
        if count != 1 {
            return None;
        }
        self.uint_argument(0)
    }

    /// The lobby's inventory: the lobby client of the menu's game (its
    /// network client's, as accept_decal_edit reaches it: 0x2639A6..0x2639BD).
    pub fn inventory(&self) -> Option<LobbyInventory<'_>> {
        // SAFETY: the handler's own logic, its menu, the menu's game and its
        // network client live as long as the lobby menu, on its thread.
        let client = unsafe { self.handler.logic().menu()?.game()?.network_client()? };
        // SAFETY: the lobby client inside the network client (0x219960).
        let client = unsafe { client.lobby() };
        Some(LobbyInventory { client, thread: PhantomData })
    }
}

/// `n` when it is a whole number from 0 to u32::MAX.
fn whole(n: f64) -> Option<u32> {
    let fits = (0.0..=f64::from(u32::MAX)).contains(&n);
    (fits && f64::from(n as u32) == n).then_some(n as u32)
}

/// The account's inventory, the lobby client's item records
/// (+1EA978h..+1EA97Ch), on the lobby's thread.
pub struct LobbyInventory<'t> {
    client: raw::LobbyClient,
    thread: PhantomData<&'t Thread>,
}

/// An item of the inventory, read once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyItem {
    pub id: u32,
    pub dict: u16,
    /// Its upgrade records; None when they are not readable (more than
    /// three, a broken vector).
    pub records: Option<Records>,
}

/// Why [`LobbyInventory::place_upgrade`] gave the host no records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotGiven {
    /// The host is not in the inventory after the send.
    NoHost,
    /// The records are not the host's own with other values.
    OtherRecords,
}

/// A name as `46 0C` and `46 0D` carry it: the bytes the movie gave (UTF-8,
/// made by its rules: `ItemNames.given`), at most [`WireName::LIMIT`]; empty
/// gives the item or loadout its stock name again. The lobby trims and cuts it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireName<'a>(&'a [u8]);

impl<'a> WireName<'a> {
    /// The client's limit of a name (`limits::NAME`, a kit's).
    pub const LIMIT: usize = 63;

    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        (bytes.len() <= Self::LIMIT).then_some(Self(bytes))
    }

    fn length(&self) -> u8 {
        self.0.len() as u8
    }

    fn bytes(&self) -> &'a [u8] {
        self.0
    }
}

/// A loadout, 1 to [`Loadout::COUNT`] (the lobby's five kit presets), as
/// `46 0D` names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loadout(u8);

impl Loadout {
    pub const COUNT: u8 = 5;

    pub fn from_number(number: u32) -> Option<Self> {
        (1..=u32::from(Self::COUNT)).contains(&number).then_some(Self(number as u8))
    }

    pub fn number(self) -> u8 {
        self.0
    }
}

/// Why [`LobbyInventory::switch_form`], [`LobbyInventory::rename_item`] or
/// [`LobbyInventory::rename_loadout`] sent nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSent {
    /// The item is not in the inventory.
    NotOwned,
    /// The lobby connection is down.
    NotConnected,
    /// The match client gave no packet.
    NoPacket,
}

impl<'t> LobbyInventory<'t> {
    /// Sends the lobby `46 0B <id>`: item `id`'s form switched (srp's
    /// request; the lobby answers with the account), when the item is in the
    /// inventory and the lobby connection is up. Nothing of the client's
    /// inventory changes here.
    pub fn switch_form(&self, id: u32) -> Result<(), NotSent> {
        self.send_item_request(SWITCH_FORM, id, None)
    }

    /// Sends the lobby `46 0C <id> <name>`: item `id` named (srp's request;
    /// the lobby answers with the account's names, `item-names.md`), when the
    /// item is in the inventory and the lobby connection is up. Nothing of the
    /// client changes here.
    pub fn rename_item(&self, id: u32, name: &WireName) -> Result<(), NotSent> {
        self.send_item_request(RENAME_ITEM, id, Some(name))
    }

    /// Sends the lobby `46 0D <loadout> <name>`: loadout `loadout` (1 to 5)
    /// named (srp's request; the lobby answers with the loadouts' names),
    /// when the lobby connection is up. Nothing of the client changes here.
    pub fn rename_loadout(&self, loadout: Loadout, name: &WireName) -> Result<(), NotSent> {
        self.send_request(RENAME_LOADOUT, u32::from(loadout.number()), Some(name))
    }

    /// [`LobbyInventory::send_request`] of item `id`, when it is in the
    /// inventory.
    fn send_item_request(&self, sub: u8, id: u32, name: Option<&WireName>) -> Result<(), NotSent> {
        if self.record(id).is_none() {
            return Err(NotSent::NotOwned);
        }
        self.send_request(sub, id, name)
    }

    /// `46 <sub> <u32 id>`, then the name (`u8` length and its bytes) when
    /// one is given, on the lobby client's link.
    fn send_request(&self, sub: u8, id: u32, name: Option<&WireName>) -> Result<(), NotSent> {
        // SAFETY: the lobby client, alive on the lobby's thread.
        if !unsafe { lobby::sending(self.client) } {
            return Err(NotSent::NotConnected);
        }
        let item = id;
        // SAFETY: the lobby client's own match client, on the lobby's
        // thread, its connection up: new_packet begins a packet of the
        // client's pool with the request's id, as every lobby sender does
        // (send_apply_decal 0x27095C).
        let packet = unsafe { raw::engine_new_packet(Some(self.client.transport()), INVENTORY_REQUEST) };
        let packet = packet.ok_or(NotSent::NoPacket)?;
        // SAFETY: the packet just begun, its writer the one the game's
        // writers append to (0x1F3DE0, 0x1F48A0: grown, the value's bytes at
        // its count); the values and the C strings outlive each call.
        unsafe {
            let writer = packet.writer();
            raw::engine_write_u8((&raw const sub).cast::<c_void>(), Some(writer), c"item_request".as_ptr().cast(), 1,
                                 c"item_request".as_ptr().cast(), c"sub".as_ptr().cast());
            raw::engine_write_u32((&raw const item).cast::<c_void>(), Some(writer), c"item_request".as_ptr().cast(), 1,
                                  c"item_request".as_ptr().cast(), c"item".as_ptr().cast());
        }
        if let Some(name) = name {
            let (length, bytes) = (name.length(), name.bytes());
            // SAFETY: the same writer: the length by the game's u8 writer, then
            // the bytes appended as the game appends a string's (0x7AC10: grown,
            // copied at its count), a string field of the lobby's as its
            // parse_profile reads one (`u8` length, the bytes).
            unsafe {
                let writer = packet.writer();
                raw::engine_write_u8((&raw const length).cast::<c_void>(), Some(writer), c"item_request".as_ptr().cast(), 1,
                                     c"item_request".as_ptr().cast(), c"name".as_ptr().cast());
                raw::engine_append_packet_bytes(Some(writer), bytes.as_ptr(), bytes.len() as u32);
            }
        }
        // SAFETY: the packet given to the match client it was begun on, which
        // takes it (send_apply_decal 0x270A0E..0x270A15).
        unsafe { raw::engine_enqueue(Some(self.client.transport()), Some(packet)) };
        Ok(())
    }

    /// The record of item `id` (none for 0), as find_item_by_id finds it.
    fn record(&self, id: u32) -> Option<raw::ItemRecord> {
        if id == 0 {
            return None;
        }
        // SAFETY: the lobby client's inventory vector and its end, alive on
        // the lobby's thread; begin..end are its item records.
        unsafe {
            let inventory = self.client.inventory();
            let begin = inventory.begin()?;
            let count = inventory.end()?.index_from(begin)?;
            (0..count).map(|i| begin.at(i)).find(|item| *item.id() == id)
        }
    }

    /// The inventory's item `id`.
    pub fn item(&self, id: u32) -> Option<LobbyItem> {
        let record = self.record(id)?;
        // SAFETY: an item record of the inventory, alive on its thread.
        unsafe { Some(LobbyItem { id, dict: *record.dict(), records: upgrades::read(record.upgrades()) }) }
    }

    /// The same lobby connection used by the in-game player menu. Only a
    /// live client owns a lobby, and only its local player may edit a sight.
    pub fn during_play(handler: &super::InputHandler<'t>) -> Option<(Self, super::attachments::WeaponId)> {
        let client = handler.game_world()?.network_client()?;
        if client.playback() != super::world::Playback::Match {
            return None;
        }
        let player = client.local_player()?;
        if !player.inserted() || !player.alive() {
            return None;
        }
        // SAFETY: this is the live network client's embedded lobby, on the
        // game thread that handles its keyboard and connection.
        let lobby = unsafe { client.this.lobby() };
        // SAFETY: the live lobby above.
        if !unsafe { lobby::sending(lobby) } {
            return None;
        }
        // SAFETY: only take the held item's identity. No weapon fields
        // are read: the caller compares it to the last aimed draw.
        let held = unsafe { player.this.held_item()?.weapon() };
        Some((Self { client: lobby, thread: PhantomData }, super::attachments::WeaponId::of(held)))
    }

    /// Sends the lobby `46 05 <active kit> <item> <item> <u64 value>`, srp's reticle of a scope
    /// item (patch `reticle`), by send_apply_decal as the decal editor's accept does. Its own
    /// write after the send goes to the item's record of its own id: a scope item has none (no
    /// upgrade is ever put on one), so it writes nothing and copies the account's items.
    pub fn send_reticle(&self, item: u32, value: u64) {
        // SAFETY: the lobby client and its active kit, on the lobby's thread; send_apply_decal
        // begins and sends the request on the client's own link (none: nothing goes, 0x37A12A)
        // and writes only a record of the item whose id is the item's own, then copies the
        // account's items.
        unsafe {
            let kit = *self.client.active_kit();
            raw::engine_send_apply_decal(Some(self.client), kit, item, item, value as u32, (value >> 32) as u32);
        }
    }

    /// Sends the lobby `46 05`, the value of `upgrade` on `host` (the active
    /// kit first), as the decal editor's accept does (0x263A28..0x263A5C),
    /// then gives the host `records` (the host's own with the values the
    /// lobby will hold) and copies the account's items again, as the send
    /// copied them after its own write. Whether the host got them.
    pub fn place_upgrade(&self, host: u32, upgrade: u32, value: u64, records: &Wire) -> Result<(), NotGiven> {
        // SAFETY: the lobby client and its active kit, on the lobby's thread;
        // send_apply_decal begins and sends the request on the client's own
        // link (none: nothing goes, 0x37A12A) and writes only the host's
        // record of `upgrade`, then copies the account's items.
        unsafe {
            let kit = *self.client.active_kit();
            raw::engine_send_apply_decal(Some(self.client), kit, host, upgrade, value as u32, (value >> 32) as u32);
        }
        let record = self.record(host).ok_or(NotGiven::NoHost)?;
        let records = records.as_slice();
        // SAFETY: the host's item record of the inventory, alive on its
        // thread; its own vector, the records written over its present ones
        // only (the same count, each the same item, dict id and slot).
        unsafe {
            let list = record.upgrades();
            let held = upgrades::read(list).ok_or(NotGiven::OtherRecords)?;
            if !same_records(held.as_slice(), records) {
                return Err(NotGiven::OtherRecords);
            }
            let begin = list.begin().ok_or(NotGiven::OtherRecords)?;
            for (i, given) in records.iter().enumerate() {
                upgrades::write(begin.at(i), given);
            }
            raw::engine_copy_account_items(Some(self.client));
        }
        Ok(())
    }
}

/// `given` are `held` with other values only: one for one, the same item id,
/// dict id and slot (at most [`RECORDS`]).
fn same_records(held: &[Record], given: &[Record]) -> bool {
    held.len() == given.len()
        && given.len() <= RECORDS
        && held.iter().zip(given).all(|(a, b)| (a.id, a.dict, a.slot) == (b.id, b.dict, b.slot))
}

#[cfg(test)]
mod tests {
    use super::{WireName, same_records, whole};
    use weapon_kit::Record;

    #[test]
    fn a_whole_number_in_u32() {
        assert_eq!(whole(0.0), Some(0));
        assert_eq!(whole(1.0), Some(1));
        assert_eq!(whole(4_294_967_295.0), Some(u32::MAX));
        assert_eq!(whole(4_294_967_296.0), None);
        assert_eq!(whole(-1.0), None);
        assert_eq!(whole(0.5), None);
        assert_eq!(whole(f64::NAN), None);
    }

    #[test]
    fn a_name_of_63_bytes_at_most() {
        assert_eq!(WireName::parse(b""), Some(WireName(b"")));
        assert_eq!(WireName::parse("перо".as_bytes()).map(|n| n.length()), Some(8));
        assert!(WireName::parse(&[b'x'; 63]).is_some());
        assert!(WireName::parse(&[b'x'; 64]).is_none());
    }

    #[test]
    fn records_with_other_values_only() {
        let record = |id, value| Record { id, dict: 7, value, slot: 3 };
        assert!(same_records(&[record(1, 0)], &[record(1, 5)]));
        assert!(!same_records(&[record(1, 0)], &[record(2, 0)]));
        assert!(!same_records(&[record(1, 0)], &[]));
        assert!(!same_records(&[record(1, 0)], &[Record { slot: 6, ..record(1, 0) }]));
    }
}
