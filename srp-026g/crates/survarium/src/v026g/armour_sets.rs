//! Armour sets, for the lobby's "Equip whole set" (the movie's `ArmourSets` and
//! `InventoryList.setMoves`).
//!
//! 0.26g's data names no sets: a set is what the pieces' names say, of one item level (a set
//! never changes a kit's level). The sets with a bonus are a table of srp's
//! ([`super::set_bonuses`]), held to these. Two names say it:
//!
//! - the config's: `gameplay/items/armour/<slot>/<family>_<slot>_<tier>.options`
//!   (`renesanse_torso_6`, in `torso`); the pieces whose config names are the same without the
//!   slot's word are of one family (`renesanse_6`, level 15: the Zubr UM-4);
//! - the shown one (English): its set word, the quoted name or else the first word
//!   (`"Zubr UM-4" Gloves`, `Watchman backpack`, `Paratrooper's helmet`).
//!
//! A family is a set unless the shown names say otherwise (`sets`): families of one level whose
//! pieces all carry one set word are one set (the Watchman's: `blackmarket_legs_7`,
//! `eq046_blackmarket_helmet_7`, `blackmarket_gloves_6`), and a piece goes to the set its word
//! names. A back piece is of a set by its shown name alone (the Pilgrim's container; not the
//! "Wanderer" container beside the Keeper's pieces, though its config is `edge_back_5`). A copy or
//! another form of a piece (the dictionary's `srp_like`, `srp_form`) is that piece's.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use super::dictionary::{Dictionary, Item};
use super::game_data::{GameDataError, GameFiles};
use super::item_params::{self, ItemParams};
use super::localization::{Language, Localization};

/// The profile slots a set dresses: helmet, torso, back, legs, gloves, boots (the owner,
/// 2026-12-06). The mask is the player's own pick beside any set.
pub const SLOTS: [u8; 6] = [0, 2, 3, 4, 5, 6];

/// The back slot: its pieces join a set by their shown names only.
const BACK: u8 = 3;

/// A piece of a set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub dict_id: u16,
    /// The profile slot it is worn in, one of [`SLOTS`].
    pub slot: u8,
    /// Its set's name: the same for the pieces of one set, and no other's.
    pub set: String,
}

/// An armour piece as the sets see it.
struct Worn {
    dict_id: u16,
    slot: u8,
    level: u8,
    family: String,
    word: Option<String>,
}

/// A set's name, the same for its pieces and no other set's.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SetName {
    /// The pieces of a set word, of one level.
    Named { word: String, level: u8 },
    /// The pieces of a family whose names say no one set.
    Family { family: String, level: u8 },
}

impl std::fmt::Display for SetName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SetName::Named { word, level } => write!(f, "name:{word}@{level}"),
            SetName::Family { family, level } => write!(f, "file:{family}@{level}"),
        }
    }
}

/// A family once the names have taken their pieces: the slots of the pieces left in it, the sets
/// the others went to.
#[derive(Default)]
struct Rest {
    left: Vec<u8>,
    went: BTreeSet<SetName>,
}

/// Where a piece is after the names have said what they say.
enum Placed {
    In(SetName),
    /// Left in its family, whose names say no one set.
    Left,
    /// A back piece of no set's name.
    Out,
}

/// The pieces of every set that dresses two slots or more, by `dict_id`; `english` the game's
/// English texts (the shown names).
pub fn pieces(
    dictionary: &Dictionary,
    params: &[ItemParams],
    english: &Localization,
) -> Vec<Piece> {
    let worn: Vec<Worn> = dictionary
        .items
        .iter()
        .filter_map(|item| {
            let slot = SLOTS
                .into_iter()
                .find(|&slot| dictionary.fits(item.dict_id, slot))?;
            let plain = plain(dictionary, item);
            let row = params.iter().find(|row| row.dict_id == plain.dict_id)?;
            Some(Worn {
                dict_id: item.dict_id,
                slot,
                level: row.item_level,
                family: family(plain),
                word: row
                    .name_key
                    .and_then(|key| english.get(key))
                    .and_then(set_word),
            })
        })
        .collect();
    let mut pieces: Vec<Piece> = worn
        .iter()
        .zip(sets(&worn))
        .filter_map(|(piece, set)| {
            Some(Piece {
                dict_id: piece.dict_id,
                slot: piece.slot,
                set: set?.to_string(),
            })
        })
        .collect();
    pieces.sort_by_key(|piece| piece.dict_id);
    pieces
}

/// The set of each piece of `worn`, if it is of one that dresses two slots or more.
///
/// The named sets are the families whose pieces all carry one set word, by word and level. A
/// piece of another family goes to the named set of its own word if there is one (the
/// Paratrooper's helmet, of the Army pieces' family); a back piece only so. What is left of a
/// family is its own set while it dresses two slots or more; a lone slot goes where the rest of
/// its family went, if they went to one set (the "Marauder" helmet with the "Marodeur" pieces).
fn sets(worn: &[Worn]) -> Vec<Option<SetName>> {
    let of_family = |piece: &&Worn| piece.slot != BACK;
    let mut family_word: BTreeMap<(&str, u8), Option<&str>> = BTreeMap::new();
    for piece in worn.iter().filter(of_family) {
        let word = piece.word.as_deref();
        match family_word.entry((&piece.family, piece.level)) {
            Entry::Vacant(entry) => {
                entry.insert(word);
            }
            Entry::Occupied(mut entry) => {
                if *entry.get() != word {
                    entry.insert(None);
                }
            }
        }
    }
    let named: BTreeSet<(&str, u8)> = family_word
        .iter()
        .filter_map(|(&(_, level), &word)| Some((word?, level)))
        .collect();
    let named_set = |piece: &Worn| {
        let word = piece.word.as_deref()?;
        named
            .contains(&(word, piece.level))
            .then(|| SetName::Named {
                word: word.to_owned(),
                level: piece.level,
            })
    };
    let mut placed: Vec<Placed> = worn
        .iter()
        .map(|piece| {
            if piece.slot == BACK {
                return named_set(piece).map_or(Placed::Out, Placed::In);
            }
            match family_word[&(piece.family.as_str(), piece.level)] {
                Some(word) => Placed::In(SetName::Named {
                    word: word.to_owned(),
                    level: piece.level,
                }),
                None => named_set(piece).map_or(Placed::Left, Placed::In),
            }
        })
        .collect();
    let mut families: BTreeMap<(&str, u8), Rest> = BTreeMap::new();
    for (piece, at) in worn
        .iter()
        .zip(&placed)
        .filter(|(piece, _)| of_family(piece))
    {
        let rest = families.entry((&piece.family, piece.level)).or_default();
        match at {
            Placed::Left if !rest.left.contains(&piece.slot) => rest.left.push(piece.slot),
            Placed::In(set) => {
                rest.went.insert(set.clone());
            }
            _ => {}
        }
    }
    for (piece, at) in worn.iter().zip(&mut placed) {
        if !matches!(at, Placed::Left) {
            continue;
        }
        let Rest { left, went } = &families[&(piece.family.as_str(), piece.level)];
        *at = Placed::In(match (left.len(), went.iter().next()) {
            (1, Some(set)) if went.len() == 1 => set.clone(),
            _ => SetName::Family {
                family: piece.family.clone(),
                level: piece.level,
            },
        });
    }
    let mut slots: BTreeMap<&SetName, BTreeSet<u8>> = BTreeMap::new();
    for (piece, at) in worn.iter().zip(&placed) {
        if let Placed::In(set) = at {
            slots.entry(set).or_default().insert(piece.slot);
        }
    }
    let dressing: BTreeSet<SetName> = slots
        .into_iter()
        .filter(|(_, slots)| slots.len() > 1)
        .map(|(set, _)| set.clone())
        .collect();
    placed
        .into_iter()
        .map(|at| match at {
            Placed::In(set) if dressing.contains(&set) => Some(set),
            _ => None,
        })
        .collect()
}

/// A shown name's set word: the quoted name (`"Pilgrim" container`: `pilgrim`), else the first
/// word without its `'s` (`Novice's hood`: `novice`), in lower case.
fn set_word(name: &str) -> Option<String> {
    let mut quotes = name.split('"');
    let quoted = match (quotes.next(), quotes.next(), quotes.next()) {
        (Some(_), Some(quoted), Some(_)) => Some(quoted),
        _ => None,
    };
    let word = quoted
        .or_else(|| name.split_whitespace().next())?
        .trim()
        .to_lowercase();
    let word = word.strip_suffix("'s").unwrap_or(&word);
    (!word.is_empty()).then(|| word.to_owned())
}

/// The piece `item` is a copy or a form of, else itself.
pub(super) fn plain<'a>(dictionary: &'a Dictionary, item: &'a Item) -> &'a Item {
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
    let path = Language::English.path();
    let file = files
        .file(path)
        .ok_or_else(|| GameDataError(format!("no {path}")))?;
    let english =
        Localization::parse(file).map_err(|cause| GameDataError(format!("{path}: {}", cause.0)))?;
    let mut text = String::from("dict_id\tset\tslot\n");
    for piece in pieces(&dictionary, &params, &english) {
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
    use crate::v026g::localization;

    fn set_of(name: &str) -> Option<(String, u8)> {
        let dictionary = Dictionary::shared();
        let dict_id = dictionary.item_named(name).unwrap().dict_id;
        let english = localization::shared(Language::English);
        pieces(dictionary, item_params::all(), english)
            .into_iter()
            .find(|piece| piece.dict_id == dict_id)
            .map(|piece| (piece.set, piece.slot))
    }

    /// The pieces `names`, all of one set, in these slots.
    fn one_set(names: &[&str], slots: &[u8]) {
        let (set, _) = set_of(names[0]).unwrap();
        let worn: Vec<u8> = names
            .iter()
            .map(|name| {
                let (of, slot) = set_of(name).unwrap_or_else(|| panic!("{name}: of no set"));
                assert_eq!(of, set, "{name}");
                slot
            })
            .collect();
        assert_eq!(worn, slots, "{set}");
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
        one_set(&zubr, &[0, 2, 4, 5, 6]);
        let (set, _) = set_of(zubr[0]).unwrap();
        // the next tier down is another set
        assert_ne!(set_of("ren_torso_5").unwrap().0, set);
        // the Assault gloves are named as the Army pieces, three levels up
        assert_ne!(
            set_of("ren_gloves_1").map(|(set, _)| set),
            set_of("ren_torso_1").map(|(set, _)| set)
        );
    }

    /// A back piece is of the set its shown name says (the owner, 2026-12-06: the Pilgrim's
    /// container), not of the one its config's name would: the Keeper's, the Hunter's and the
    /// Explorer's sets have containers of their families but of other names.
    #[test]
    fn a_back_piece_is_of_the_set_its_shown_name_says() {
        one_set(
            &[
                "edge_helmet_6",
                "edge_torso_6",
                "edge_back_6",
                "edge_legs_6",
                "edge_gloves_6",
                "edge_boots_6",
            ],
            &SLOTS,
        );
        for (back, beside) in [
            ("edge_back_5", "edge_torso_5"),
            ("edge_hunter_back_1", "edge_hunter_torso_1"),
            ("edge_back_3", "edge_torso_3"),
            ("scav_back_1", "scav_torso_1"),
        ] {
            assert_eq!(set_of(back), None, "{back}");
            assert!(set_of(beside).is_some(), "{beside}");
        }
    }

    /// Sets of the players' patches (rev87), as their names say them: the Watchman's of three
    /// families and a backpack; the Paratrooper's helmet out of the Army pieces' family, which
    /// stays a set; the "Marauder" helmet, alone in its family, with the "Marodeur" pieces; the
    /// "Wanderer" container of no set beside the Keeper's pieces.
    #[test]
    fn the_names_join_families_and_a_back_piece() {
        let worn = |dict_id: u16, slot: u8, level: u8, family: &str, word: &str| Worn {
            dict_id,
            slot,
            level,
            family: family.to_owned(),
            word: Some(word.to_owned()),
        };
        let pieces = [
            worn(1, 0, 9, "eq046_blackmarket_7", "watchman"),
            worn(2, 2, 9, "blackmarket_7", "watchman"),
            worn(3, 3, 9, "bm_back_6", "watchman"),
            worn(4, 4, 9, "blackmarket_7", "watchman"),
            worn(5, 5, 9, "blackmarket_6", "watchman"),
            worn(6, 6, 9, "eq046_blackmarket_7", "watchman"),
            worn(10, 0, 6, "renesanse_1", "paratrooper"),
            worn(11, 2, 6, "renesanse_1", "military"),
            worn(12, 4, 6, "renesanse_1", "army"),
            worn(13, 6, 6, "renesanse_1", "army"),
            worn(14, 2, 6, "renesanse_8", "paratrooper"),
            worn(15, 3, 6, "ren_back_8", "paratrooper"),
            worn(16, 4, 6, "renesanse_8", "paratrooper"),
            worn(20, 0, 4, "blackmarket_5", "marauder"),
            worn(21, 2, 4, "blackmarket_5", "marodeur"),
            worn(22, 4, 4, "blackmarket_5", "marodeur"),
            worn(23, 5, 4, "eq046_blackmarket_5", "marodeur"),
            worn(30, 2, 14, "edge_5", "keeper"),
            worn(31, 3, 14, "edge_back_5", "wanderer"),
            worn(32, 4, 14, "edge_5", "keeper"),
        ];
        let named = |word: &str, level| {
            Some(SetName::Named {
                word: word.to_owned(),
                level,
            })
        };
        let army = Some(SetName::Family {
            family: "renesanse_1".to_owned(),
            level: 6,
        });
        let watchman = named("watchman", 9);
        let paratrooper = named("paratrooper", 6);
        let marodeur = named("marodeur", 4);
        let keeper = named("keeper", 14);
        assert_eq!(
            sets(&pieces),
            [
                vec![watchman; 6],
                vec![paratrooper.clone(), army.clone(), army.clone(), army],
                vec![paratrooper; 3],
                vec![marodeur; 4],
                vec![keeper.clone(), None, keeper],
            ]
            .concat()
        );
    }

    #[test]
    fn a_set_word_is_the_quoted_name_or_the_first_word() {
        for (name, word) in [
            ("\"Pilgrim\" container", Some("pilgrim")),
            ("\"Zubr UM-4\" Gloves ", Some("zubr um-4")),
            ("Bulletproof vest \"Keeper\"", Some("keeper")),
            ("Watchman backpack", Some("watchman")),
            ("Paratrooper's helmet", Some("paratrooper")),
            ("Hunter's jacket  ", Some("hunter")),
            ("", None),
        ] {
            assert_eq!(set_word(name).as_deref(), word, "{name}");
        }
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
