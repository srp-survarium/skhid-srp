//! An item as the lobby's drop message writes it, shown as a drop card's item is (patch 615): the client's own item
//! reader, `inventory_item_descr::deserialize` (0x1F1350), and its builder of `root.fill_victory_screen_drop_item`
//! (0x29F140, `lobby_client::read_drop`'s), which makes the item's modifiers from the game's dictionary. The
//! inventory is not touched: `read_drop`'s own add is left out.
//!
//! The reader reads past its bytes and dies at a fourth upgrade, and the builder reads the item's dictionary entry
//! with no check (0x29F222): only bytes that are one whole item of the dictionary's reach them ([`whole`]).

use super::lobby_call::LobbyCall;
use crate::raw;

/// An item's modifications and upgrades at the most: the record's inline room (the reader's assert at 0x1F1655).
const MODIFICATIONS: usize = 8;
const UPGRADES: usize = 3;

impl LobbyCall<'_> {
    /// Gives the lobby movie `item` with `rarity`, as of a drop card's item. False, and nothing done, when the bytes
    /// are not one whole item the game's dictionary has, or there is no menu to give it to.
    pub fn show_item(&self, item: &[u8], rarity: u8) -> bool {
        let Some(menu) = self.menu() else { return false };
        // SAFETY: the menu's game and its items dictionary live as long as the lobby menu, on its thread.
        let dictionary = unsafe { menu.game().and_then(|game| game.dictionary()) };
        let (Some(dictionary), Some(dict)) = (dictionary, dict_of(item)) else { return false };
        // SAFETY: the game's live items dictionary; the lookup takes any id.
        let Some(entry) = (unsafe { raw::engine_item_by_id(Some(dictionary), u32::from(dict)) }) else {
            return false;
        };
        // SAFETY: the dictionary's live entry.
        if !whole(item, unsafe { *entry.stack() } != 0) {
            return false;
        }
        let mut room = raw::BufferReaderStorage::zeroed();
        let reader = room.handle();
        let begin = item.as_ptr().cast_mut();
        let mut record = raw::ItemRecordStorage::zeroed();
        let record = record.handle();
        // SAFETY: the reader and the record are our rooms, alive for this call. The reader spans `item`, which the
        // engine only reads, and `whole` has found in it exactly the bytes of one item of this dictionary entry,
        // with no more modifications and upgrades than the record holds. The record is built by the game's
        // constructor, its lists inside it, so nothing of it is to be freed. The builder reads it, the dictionary
        // entry found above and the menu's movie, on the lobby's thread.
        unsafe {
            reader.set_begin(begin);
            reader.set_cursor(begin);
            reader.size().write_volatile(item.len() as u32);
            raw::engine_item_record_construct(Some(record));
            raw::engine_item_record_read(Some(reader), Some(record), Some(dictionary), 0);
            raw::engine_show_dropped_item(Some(record), Some(menu), u32::from(rarity));
        }
        true
    }
}

/// The dictionary id of the item `bytes` begin, None for none (0).
fn dict_of(bytes: &[u8]) -> Option<u16> {
    let dict = u16::from_le_bytes(bytes.get(4..6)?.try_into().ok()?);
    (dict != 0).then_some(dict)
}

/// Whether `bytes` are one item in the lobby's form and nothing more (the server's `item_bytes`), its dictionary
/// entry a stack or not: u32 item id, u16 dict id, u32 count or condition, for no stack u32 repair time and u32
/// reroll time, the modifications (u8 n, then u32 id and u8 state each) and the upgrades (u8 n, then u32 id, u32
/// dict id, u64 value and u8 slot each).
fn whole(bytes: &[u8], stack: bool) -> bool {
    let count = |at: usize, most: usize| bytes.get(at).map(|&n| usize::from(n)).filter(|&n| n <= most);
    let modifications_at = if stack { 10 } else { 18 };
    let Some(modifications) = count(modifications_at, MODIFICATIONS) else { return false };
    let upgrades_at = modifications_at + 1 + 5 * modifications;
    let Some(upgrades) = count(upgrades_at, UPGRADES) else { return false };
    bytes.len() == upgrades_at + 1 + 17 * upgrades
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stack's item with no modification and no upgrade, then one of no stack with one of each.
    const STACK: [u8; 12] = [1, 0, 0, 0, 50, 0, 30, 0, 0, 0, 0, 0];
    const WEAPON: [u8; 42] = {
        let mut bytes = [0; 42];
        bytes[4] = 18;
        bytes[18] = 1;
        bytes[24] = 1;
        bytes
    };

    #[test]
    fn only_one_whole_item_goes_to_the_game() {
        assert_eq!((dict_of(&STACK), dict_of(&WEAPON)), (Some(50), Some(18)));
        assert!(whole(&STACK, true) && whole(&WEAPON, false));
        // the other shape, a byte short, a byte more
        assert!(!whole(&STACK, false) && !whole(&WEAPON, true));
        assert!(!whole(&WEAPON[..41], false) && !whole(&STACK[..11], true));
        let mut longer = [0; 13];
        longer[..12].copy_from_slice(&STACK);
        assert!(!whole(&longer, true));
        // more modifications or upgrades than the record holds, their bytes there or not
        let mut many = [0; 10 + 1 + 5 * 9 + 1];
        many[10] = 9;
        assert!(!whole(&many, true));
        let mut many = [0; 12 + 17 * 4];
        many[11] = 4;
        assert!(!whole(&many, true));
        assert_eq!((dict_of(&[0; 12]), dict_of(&[1, 0, 0])), (None, None));
    }
}
