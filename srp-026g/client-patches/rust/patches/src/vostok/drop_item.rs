//! An item as the lobby's drop message writes it, shown as a drop card's item is (patch 615): the client's own item
//! reader, `inventory_item_descr::deserialize` (0x1F1350), and its builder of `root.fill_victory_screen_drop_item`
//! (0x29F140, `lobby_client::read_drop`'s), which makes the item's modifiers from the game's dictionary. The
//! inventory is not touched: `read_drop`'s own add is left out.
//!
//! The reader reads past its bytes and dies at a ninth modification, and the builder reads with no check the item's
//! dictionary entry (0x29F222) and each modification's row (0x229AC2, results.md §4.1): only bytes that are one
//! whole item of the dictionary's ([`modifications`]), each of its modifications one the dictionary has in the
//! table of its state, reach them. A drop has no upgrades: bytes with one are refused.

use super::lobby_call::LobbyCall;
use crate::raw;

/// An item's modifications at the most: the record's inline room.
const MODIFICATIONS: usize = 8;
/// A modification's bytes: u32 id, u8 state.
const MODIFICATION: usize = 5;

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
        let Some(rolled) = modifications(item, unsafe { *entry.stack() } != 0) else { return false };
        let all_known = rolled.chunks_exact(MODIFICATION).all(|one| {
            let id = u32::from_le_bytes([one[0], one[1], one[2], one[3]]);
            known(dictionary, id, one[4])
        });
        if !all_known {
            return false;
        }
        let mut room = raw::BufferReaderStorage::zeroed();
        let reader = room.handle();
        let begin = item.as_ptr().cast_mut();
        let mut record = raw::ItemRecordStorage::zeroed();
        let record = record.handle();
        // SAFETY: the reader and the record are our rooms, alive for this call. The reader spans `item`, which the
        // engine only reads, `modifications` has found in it exactly the bytes of one item of this dictionary entry,
        // with no more modifications than the record holds and no upgrade, and each modification is in the
        // dictionary's table of its state. The record is built by the game's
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

/// The dictionary's row of modification `id`: the table of state 0, or of every other state.
fn known(dictionary: raw::ItemsDictionary, id: u32, state: u8) -> bool {
    // SAFETY: the game's live items dictionary: each table and its count.
    let (first, count) = unsafe {
        if state == 0 {
            (dictionary.modifications(), *dictionary.modification_count())
        } else {
            (dictionary.defects(), *dictionary.defect_count())
        }
    };
    // SAFETY: first..first+count are the table's live entries.
    first.is_some_and(|first| (0..count as usize).any(|at| unsafe { *first.at(at).id() } == id))
}

/// The modifications' bytes of `bytes`, when `bytes` are one item in the lobby's form and nothing more (the server's
/// `item_bytes`), its dictionary entry a stack or not: u32 item id, u16 dict id, u32 count or condition, for no
/// stack u32 repair time and u32 reroll time, the modifications (u8 n, then u32 id and u8 state each) and the
/// upgrades (u8 n, none).
fn modifications(bytes: &[u8], stack: bool) -> Option<&[u8]> {
    let count_at = if stack { 10 } else { 18 };
    let count = usize::from(*bytes.get(count_at)?);
    let end = count_at + 1 + MODIFICATION * count;
    let whole = count <= MODIFICATIONS && bytes.get(end..) == Some(&[0]);
    whole.then(|| &bytes[count_at + 1..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stack's item with no modification, then one of no stack with one.
    const STACK: [u8; 12] = [1, 0, 0, 0, 50, 0, 30, 0, 0, 0, 0, 0];
    const WEAPON: [u8; 25] = {
        let mut bytes = [0; 25];
        bytes[4] = 18;
        bytes[18] = 1;
        bytes[19] = 7;
        bytes
    };

    #[test]
    fn only_one_whole_item_goes_to_the_game() {
        assert_eq!((dict_of(&STACK), dict_of(&WEAPON)), (Some(50), Some(18)));
        assert_eq!(modifications(&STACK, true), Some(&[][..]));
        assert_eq!(modifications(&WEAPON, false), Some(&WEAPON[19..24]));
        // the other shape, a byte short, a byte more
        assert!(modifications(&STACK, false).is_none() && modifications(&WEAPON, true).is_none());
        assert!(modifications(&WEAPON[..24], false).is_none() && modifications(&STACK[..11], true).is_none());
        let mut longer = [0; 13];
        longer[..12].copy_from_slice(&STACK);
        assert!(modifications(&longer, true).is_none());
        // more modifications than the record holds, and an upgrade, their bytes there
        let mut many = [0; 10 + 1 + 5 * 9 + 1];
        many[10] = 9;
        assert!(modifications(&many, true).is_none());
        let mut upgraded = [0; 12 + 17];
        upgraded[11] = 1;
        assert!(modifications(&upgraded, true).is_none());
        assert_eq!((dict_of(&[0; 12]), dict_of(&[1, 0, 0])), (None, None));
    }
}
