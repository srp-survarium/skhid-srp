//! Armour sets, for the lobby's "Equip whole set" (the movie's `ArmourSets` and
//! `InventoryList.setMoves`).
//!
//! 0.26g's data names no sets and gives no set bonus: a set is what the item configs' own names
//! say. A piece's config is `gameplay/items/armour/<slot>/<family>_<slot>_<tier>.options`
//! (`renesanse_torso_6`, in `torso`); the pieces whose names are the same without the slot's
//! word, of one item level, are a set (`renesanse_6`, level 15: the Zubr UM-4). A copy or
//! another form of a piece (the dictionary's `srp_like`, `srp_form`) is that piece's. A piece
//! of another level under the same name (the Assault gloves, `renesanse_gloves_1`, level 9,
//! beside the level 6 Army pieces) is not of the set: a set never changes a kit's level.

use std::collections::BTreeMap;

use super::dictionary::{Dictionary, Item};
use super::game_data::{GameDataError, GameFiles};
use super::item_params::{self, ItemParams};

/// The profile slots a set dresses: helmet, torso, back, legs, gloves, boots (the owner,
/// 2026-12-06). The back only where the set has one of its name and level (the Pilgrim's
/// container, `edge_back_6`); the mask is the player's own pick beside any set.
pub const SLOTS: [u8; 6] = [0, 2, 3, 4, 5, 6];

/// A piece of a set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub dict_id: u16,
    /// The profile slot it is worn in, one of [`SLOTS`].
    pub slot: u8,
    /// Its set's name: the same for the pieces of one set, and no other's.
    pub set: String,
}

/// The pieces of every set that dresses two slots or more, by `dict_id`.
pub fn pieces(dictionary: &Dictionary, params: &[ItemParams]) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = dictionary
        .items
        .iter()
        .filter_map(|item| {
            let slot = SLOTS
                .into_iter()
                .find(|&slot| dictionary.fits(item.dict_id, slot))?;
            let plain = plain(dictionary, item);
            let level = params
                .iter()
                .find(|row| row.dict_id == plain.dict_id)?
                .item_level;
            Some(Piece {
                dict_id: item.dict_id,
                slot,
                set: format!("{}@{level}", family(plain)),
            })
        })
        .collect();
    let mut slots: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for piece in &pieces {
        let of_set = slots.entry(piece.set.clone()).or_default();
        if !of_set.contains(&piece.slot) {
            of_set.push(piece.slot);
        }
    }
    pieces.retain(|piece| slots[&piece.set].len() > 1);
    pieces.sort_by_key(|piece| piece.dict_id);
    pieces
}

/// The piece `item` is a copy or a form of, else itself.
fn plain<'a>(dictionary: &'a Dictionary, item: &'a Item) -> &'a Item {
    item.form_of
        .or(item.like)
        .and_then(|dict_id| dictionary.item(dict_id))
        .unwrap_or(item)
}

/// A piece's config name without its folder's word: `renesanse_6` of
/// `.../torso/renesanse_torso_6.options`; the whole name when the word is not in it
/// (`duty_exo_026`, the same in every folder).
fn family(item: &Item) -> String {
    let mut path = item.cfg_name.rsplit('/');
    let name = path.next().unwrap_or_default();
    let name = name.strip_suffix(".options").unwrap_or(name);
    let folder = path.next().unwrap_or_default();
    let mut words: Vec<&str> = name.split('_').collect();
    if let Some(at) = words.iter().position(|&word| word == folder) {
        words.remove(at);
    }
    words.join("_")
}

/// The lobby's `ArmourSets.tsv` of the game's files (`flash/lobby_menu/movie.json`, `derived`;
/// `srp-lobby-tables`): a row a piece ([`pieces`]), its set and the slot it is worn in.
pub fn lobby_armour_sets<F: GameFiles + ?Sized>(
    files: &F,
) -> Result<(&'static str, String), GameDataError> {
    let path = super::dictionary::PATH;
    let file = files
        .file(path)
        .ok_or_else(|| GameDataError(format!("no {path}")))?;
    let dictionary =
        Dictionary::parse(file).map_err(|cause| GameDataError(format!("{path}: {}", cause.0)))?;
    let params = item_params::derive(files, &dictionary)?;
    let mut text = String::from("dict_id\tset\tslot\n");
    for piece in pieces(&dictionary, &params) {
        text.push_str(&format!(
            "{}\t{}\t{}\n",
            piece.dict_id, piece.set, piece.slot
        ));
    }
    Ok(("ArmourSets.tsv", text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_of(name: &str) -> Option<(String, u8)> {
        let dictionary = Dictionary::shared();
        let dict_id = dictionary.item_named(name).unwrap().dict_id;
        pieces(dictionary, item_params::all())
            .into_iter()
            .find(|piece| piece.dict_id == dict_id)
            .map(|piece| (piece.set, piece.slot))
    }

    /// The Zubr UM-4 is one set of five slots (it has no back of its own); a piece of another
    /// name or level is not in it.
    #[test]
    fn a_set_is_the_pieces_of_one_name_and_level() {
        let zubr = [
            "ren_helmet_6",
            "ren_torso_6",
            "ren_legs_6",
            "ren_gloves_6",
            "ren_boots_6",
        ];
        let (set, _) = set_of(zubr[0]).unwrap();
        let slots: Vec<u8> = zubr
            .iter()
            .map(|name| {
                let (of, slot) = set_of(name).unwrap();
                assert_eq!(of, set, "{name}");
                slot
            })
            .collect();
        assert_eq!(slots, [0, 2, 4, 5, 6]);
        // the next tier down is another set
        assert_ne!(set_of("ren_torso_5").unwrap().0, set);
        // the Assault gloves are named as the Army pieces, three levels up
        assert_ne!(
            set_of("ren_gloves_1").map(|(set, _)| set),
            set_of("ren_torso_1").map(|(set, _)| set)
        );
    }

    /// The Pilgrim's container is of its set (the owner, 2026-12-06): a set of all six slots.
    #[test]
    fn a_back_of_the_sets_name_and_level_is_of_it() {
        let pilgrim = [
            "edge_helmet_6",
            "edge_torso_6",
            "edge_back_6",
            "edge_legs_6",
            "edge_gloves_6",
            "edge_boots_6",
        ];
        let (set, _) = set_of(pilgrim[0]).unwrap();
        let slots: Vec<u8> = pilgrim
            .iter()
            .map(|name| {
                let (of, slot) = set_of(name).unwrap();
                assert_eq!(of, set, "{name}");
                slot
            })
            .collect();
        assert_eq!(slots, SLOTS);
    }

    /// A mask is in no set, nor is a backpack of no set, nor a piece alone under its name.
    #[test]
    fn only_the_six_slots_and_only_sets_of_two() {
        for name in ["ren_mask_5", "ren_back_5", "scav_oxygen_1", "tt_33"] {
            assert_eq!(set_of(name), None, "{name}");
        }
        let (name, text) = lobby_armour_sets(super::super::game_data::shared()).unwrap();
        assert_eq!(name, "ArmourSets.tsv");
        assert_eq!(text.lines().next(), Some("dict_id\tset\tslot"));
        let mut sets: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for row in text.lines().skip(1) {
            let cells: Vec<&str> = row.split('\t').collect();
            sets.entry(cells[1]).or_default().push(cells[2]);
        }
        assert!(!sets.is_empty());
        for (set, mut slots) in sets {
            slots.sort_unstable();
            slots.dedup();
            assert!(slots.len() > 1, "{set}");
        }
    }
}
