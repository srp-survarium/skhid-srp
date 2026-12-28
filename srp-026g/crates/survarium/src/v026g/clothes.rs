//! What a man of the server's wears who is not to look like every bot of his role: the pieces of his
//! faction, a light or a heavy vest, a mask, a piece that nobody beside him has. He starts from the
//! outfit that the bots of his role and tier wear ([`super::loadouts`]) and changes it piece by piece,
//! so he stays a match for his tier when the game's items change.
//!
//! Which piece a faction has for a part of the body is read from the items: each says its faction, its
//! level and its weight.

use super::armour_sets;
use super::dictionary::{Dictionary, Faction, Item};
use super::item_params::{ItemParams, covered_slots, item_params};
use super::loadouts::BotTier;

const MASK: u8 = 1;
const VEST: u8 = 2;

/// How a man's clothes differ from the outfit of his role. The default: not at all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clothes {
    /// He wears this faction's pieces on every part of the body that it has one for.
    pub faction: Option<&'static Faction>,
    /// None, here and below: as the outfit has it.
    pub vest: Option<Vest>,
    pub mask: Option<bool>,
    /// They tell him from the men beside him.
    pub own: Vec<OwnPiece>,
    /// Nothing is worn on these, whatever the outfit or a piece of his own would put there.
    pub bare: Vec<BarePart>,
}

/// A part of the body that a man can have bare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarePart {
    Helmet,
    Back,
    Gloves,
}

impl BarePart {
    fn slot(self) -> u8 {
        match self {
            Self::Helmet => 0,
            Self::Back => 3,
            Self::Gloves => 5,
        }
    }
}

/// A vest by its weight, among those of the wearer's tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vest {
    Light,
    Medium,
    Heavy,
}

/// A piece that a man wears whatever its level is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnPiece {
    slot: u8,
    name: &'static str,
}

impl OwnPiece {
    /// None: the game has no piece of clothing of this name.
    pub fn named(name: &str) -> Option<OwnPiece> {
        let dictionary = Dictionary::shared();
        let item = dictionary.item_named(name)?;
        let mut slots = armour_sets::SLOTS.into_iter();
        let slot = slots.find(|&slot| dictionary.fits(item.dict_id, slot))?;
        Some(OwnPiece {
            slot,
            name: &item.name,
        })
    }
}

impl Clothes {
    /// What he wears in place of the outfit of the bots of `tier`: each piece with its profile slot, in
    /// the slots' order.
    pub fn over(&self, tier: BotTier, outfit: &[(u8, &'static str)]) -> Vec<(u8, &'static str)> {
        let mut worn = outfit.to_vec();
        if self.faction.is_some() {
            for (slot, name) in &mut worn {
                let own = level_of(name).and_then(|level| highest(*slot, self.faction, level));
                *name = own.unwrap_or(name);
            }
        }
        if let Some(name) = self.vest.and_then(|vest| vest.of(self.faction, tier)) {
            put_on(&mut worn, VEST, name);
        }
        match self.mask {
            Some(true) => {
                let level = *tier.levels().end();
                let of_faction = highest(MASK, self.faction, level);
                if let Some(name) = of_faction.or_else(|| highest(MASK, None, level)) {
                    put_on(&mut worn, MASK, name);
                }
            }
            Some(false) => worn.retain(|&(slot, name)| slot != MASK && !covers(name, MASK)),
            None => {}
        }
        for own in &self.own {
            put_on(&mut worn, own.slot, own.name);
        }
        worn.retain(|&(slot, _)| !self.bare.iter().any(|part| part.slot() == slot));
        worn
    }
}

/// Whatever hides the new piece or is hidden by it comes off, as what was in its place does.
fn put_on(worn: &mut Vec<(u8, &'static str)>, slot: u8, name: &'static str) {
    worn.retain(|&(each, before)| each != slot && !covers(before, slot) && !covers(name, each));
    let at = worn.partition_point(|&(before, _)| before < slot);
    worn.insert(at, (slot, name));
}

impl Vest {
    fn of(self, faction: Option<&Faction>, tier: BotTier) -> Option<&'static str> {
        let vests = pieces(VEST, faction);
        let mut vests: Vec<_> = vests
            .filter(|(_, params)| BotTier::of_gear(params.match_making_level) == tier)
            .collect();
        vests.sort_by(|(_, one), (_, other)| one.weight.total_cmp(&other.weight));
        let (item, _) = match self {
            Vest::Light => vests.first(),
            Vest::Medium => vests.get(vests.len() / 2),
            Vest::Heavy => vests.last(),
        }?;
        Some(&item.name)
    }
}

/// The faction's piece of the highest level up to `most`; of two, the one that the game had first.
fn highest(slot: u8, faction: Option<&Faction>, most: u8) -> Option<&'static str> {
    let pieces = pieces(slot, faction).filter(|(_, params)| params.match_making_level <= most);
    let (item, _) = pieces.min_by_key(|(item, params)| {
        (std::cmp::Reverse(params.match_making_level), item.dict_id)
    })?;
    Some(&item.name)
}

/// The pieces that a rule may choose for this part of the body, of one faction or of any. None covers
/// another part: a suit would take the pack and the trousers off, and a closed helmet the mask or the
/// face that somebody asked for.
fn pieces(
    slot: u8,
    faction: Option<&Faction>,
) -> impl Iterator<Item = (&'static Item, &'static ItemParams)> {
    let dictionary = Dictionary::shared();
    let items = dictionary.items.iter().filter(move |item| {
        dictionary.fits(item.dict_id, slot)
            && !item.is_premium
            && item.form_of.is_none()
            && !super::prices::MISSION_ONLY_ITEMS.contains(&item.dict_id)
    });
    let pieces = items.filter_map(|item| Some((item, item_params(item.dict_id)?)));
    pieces.filter(move |(_, params)| {
        faction.is_none_or(|faction| params.faction == faction.id)
            && params.covered_slots.is_empty()
    })
}

fn level_of(name: &str) -> Option<u8> {
    let item = Dictionary::shared().item_named(name)?;
    Some(item_params(item.dict_id)?.match_making_level)
}

fn covers(name: &str, slot: u8) -> bool {
    let item = Dictionary::shared().item_named(name);
    item.is_some_and(|item| covered_slots(item.dict_id).contains(&slot))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::loadouts::{BotRole, RusherKit};

    type Pieces = Vec<(u8, &'static str)>;

    fn dressed(faction: &str) -> Clothes {
        let named = Dictionary::shared().faction_named(faction);
        Clothes {
            faction: Some(named.unwrap_or_else(|| panic!("no faction '{faction}'"))),
            ..Clothes::default()
        }
    }

    /// Every outfit of the bots, by its tier.
    fn outfits() -> impl Iterator<Item = (BotTier, Pieces)> {
        BotTier::ALL.into_iter().flat_map(|tier| {
            let of_role =
                move |role| RusherKit::ALL.map(|kit| tier.gear().of_kit(role, kit).armour);
            let outfits = BotRole::ALL.into_iter().flat_map(of_role);
            outfits.map(move |armour| (tier, armour.to_vec()))
        })
    }

    #[test]
    fn a_man_with_no_clothes_of_his_own_wears_the_outfit_of_his_role() {
        for (tier, outfit) in outfits() {
            assert_eq!(Clothes::default().over(tier, &outfit), outfit);
        }
    }

    /// The pack stays: his faction has none of so low a level.
    #[test]
    fn a_man_of_a_faction_wears_its_pieces_and_keeps_what_it_has_no_piece_for() {
        let outfit = BotTier::Mid.gear().of(BotRole::Flanker).armour;
        let worn = dressed("renaissance").over(BotTier::Mid, outfit);
        let expected = [
            (0, "ren_helmet_3"),
            (2, "ren_torso_3"),
            (3, "bm_back_1"),
            (4, "ren_legs_2"),
            (5, "ren_gloves_1"),
            (6, "ren_boots_3"),
        ];
        assert_eq!(worn, expected, "in place of {outfit:?}");
    }

    #[test]
    fn no_piece_of_his_faction_is_above_the_piece_that_it_takes_the_place_of() {
        for (tier, outfit) in outfits() {
            for faction in ["scavengers", "black_market", "renaissance", "border"] {
                let worn = dressed(faction).over(tier, &outfit);
                assert_eq!(worn.len(), outfit.len(), "{faction} in {outfit:?}");
                for (&(slot, name), &(of_slot, before)) in worn.iter().zip(&outfit) {
                    assert_eq!(slot, of_slot);
                    assert!(level_of(name) <= level_of(before), "{name} for {before}");
                }
            }
        }
    }

    #[test]
    fn a_bare_part_stays_bare_whatever_would_be_worn_there() {
        let pack = OwnPiece::named("edge_back_6").unwrap();
        let clothes = Clothes {
            own: vec![pack],
            bare: vec![BarePart::Helmet, BarePart::Back, BarePart::Gloves],
            ..dressed("renaissance")
        };
        for (tier, outfit) in outfits() {
            let worn = clothes.over(tier, &outfit);
            let slots: Vec<u8> = worn.iter().map(|&(slot, _)| slot).collect();
            let kept = outfit.iter().map(|&(slot, _)| slot);
            let kept: Vec<u8> = kept.filter(|slot| ![0, 3, 5].contains(slot)).collect();
            assert_eq!(slots, kept, "{tier}: {worn:?}");
        }
    }

    #[test]
    fn a_vest_is_chosen_by_its_weight_among_those_of_the_tier() {
        let outfit = BotTier::High.gear().of(BotRole::Support).armour;
        let vest = |faction, vest| {
            let clothes = Clothes {
                vest,
                ..dressed(faction)
            };
            let worn = clothes.over(BotTier::High, outfit);
            worn.into_iter().find(|&(slot, _)| slot == VEST).unwrap().1
        };
        let by_weight = [Vest::Light, Vest::Medium, Vest::Heavy];
        assert_eq!(
            by_weight.map(|weight| vest("border", Some(weight))),
            ["edge_torso_4", "edge_torso_5", "edge_torso_6"]
        );
        // The Black Market sells no vest of these levels: he wears the best that it has.
        assert_eq!(
            vest("black_market", Some(Vest::Heavy)),
            vest("black_market", None)
        );
    }

    #[test]
    fn who_is_to_wear_a_mask_wears_one_and_who_is_not_shows_his_face() {
        let shows = |(_, name): &(u8, &'static str)| !covers(name, MASK);
        let of_factions = ["scavengers", "black_market", "renaissance", "border"].map(dressed);
        for clothes in of_factions.into_iter().chain([Clothes::default()]) {
            for (tier, outfit) in outfits() {
                let with_mask = |mask| {
                    let clothes = Clothes {
                        mask: Some(mask),
                        ..clothes.clone()
                    };
                    let worn = clothes.over(tier, &outfit);
                    assert!(worn.iter().all(shows), "{worn:?}");
                    worn.iter().any(|&(slot, _)| slot == MASK)
                };
                assert!(with_mask(true), "{tier} {clothes:?}");
                assert!(!with_mask(false), "{tier} {clothes:?}");
            }
        }
    }

    #[test]
    fn who_is_to_show_his_face_wears_no_closed_helmet() {
        let bare = Clothes {
            mask: Some(false),
            ..Clothes::default()
        };
        let [closed, vest] = [(0, "ren_helmet_6"), (VEST, "bm_torso_2")];
        assert_eq!(bare.over(BotTier::High, &[closed, vest]), [vest]);
    }

    #[test]
    fn a_piece_of_his_own_goes_on_last_and_whatever_hides_it_comes_off() {
        let outfit = BotTier::Low.gear().of(BotRole::Support).armour;
        let with = |names: &[&str]| -> Vec<&str> {
            let own = names.iter().map(|name| OwnPiece::named(name).unwrap());
            let clothes = Clothes {
                mask: Some(true),
                own: own.collect(),
                ..dressed("black_market")
            };
            let worn = clothes.over(BotTier::Low, outfit).into_iter();
            worn.map(|(_, name)| name).collect()
        };
        let [helmet, mask, vest] = ["bm_helmet_1", "bm_mask_1", "bm_torso_2"];
        let [pack, trousers] = ["bm_back_1", "bm_legs_5"];
        assert_eq!(with(&[]), [helmet, mask, vest, pack, trousers]);
        assert_eq!(
            with(&["edge_torso_6"]),
            [helmet, mask, "edge_torso_6", pack, trousers]
        );
        let closed = "ren_helmet_6";
        assert_eq!(with(&[closed]), [closed, vest, pack, trousers]);
        let other = "ren_mask_5";
        assert_eq!(with(&[closed, other]), [other, vest, pack, trousers]);
    }

    #[test]
    fn a_gun_and_a_name_that_the_game_does_not_have_are_no_clothes() {
        for name in ["ak_74u", "bm_back_0"] {
            assert_eq!(OwnPiece::named(name), None, "{name}");
        }
    }
}
