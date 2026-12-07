//! A player's kits on the stats page (`/api/history/player/kits`, the
//! player's Equipment tab): what the lobby's "Information about the player"
//! window shows of any player (`docs/notes/player_gear.md`), from the same
//! source, the account as it is now made into the lobby's account body
//! ([`wire::account_body`], what the game's `93` carries): each kit's name and
//! level, its weapons with their modules and ammunition, its armour, its
//! pockets, and each item's bonuses as the lobby's card colours them
//! ([`modifiers::tone`]), and the armour sets it wears pieces of, each with
//! its count and bonus ([`ArmourSets`]). Nothing else of the account: no inventory beyond the
//! kits, no money, no item ids.

use serde_json::{Value, json};
use session::v026g::account::{Account, Item};
use session::v026g::{items_rules, matchmaking, wire};
use survarium::v026g::armour_sets::{ArmourSet, ArmourSets, Bonus};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::{ItemDescr, Upgrade};
use survarium::v026g::match_msgs::static_info::MatchItem;
use survarium::v026g::modifications::{self, Modification, Modifications};
use survarium::v026g::skills::{MODIFIERS, slot_modifier};
use survarium::v026g::ui_properties::{UiProperties, UiProperty};
use survarium::v026g::{bot_skills, damage, golden, item_params, loadouts, scopes, weapon_kit};

use crate::Lang;
use crate::cosmetics::{self, Page};
use crate::icons::{self, IconSet};
use crate::modifiers::{self, Group, Origin, Tone};

/// The armour slots (profile slots 0..=6), the lobby's name of each
/// (`PaperDollBase._slotLabels`) and its place on the page's paper doll.
const ARMOUR: [(usize, &str, &str); 7] = [
    (0, "st_filter_helmet", "head"),
    (1, "st_filter_mask", "mask"),
    (2, "st_filter_body_armor", "body"),
    (3, "st_filter_rig", "back"),
    (4, "st_filter_pants", "legs"),
    (5, "st_filter_gloves", "arms"),
    (6, "st_filter_boots", "feet"),
];
/// The two weapon slots, each with its two ammunition slots.
const WEAPONS: [(usize, [usize; 2]); 2] = [(7, [8, 9]), (10, [11, 12])];
/// The weapon the lobby's speed box counts in hands: the first.
const FIRST_WEAPON: u8 = 7;
/// The backpack's slot, where an oxygen tank is worn.
const BACK: usize = 3;
/// The pockets (drugs, boosters, traps, grenades, artefacts).
const POCKETS: [u8; 6] = survarium::v026g::loadouts::POCKET_SLOTS;
/// The four ammunition slots after the pockets.
const MORE_AMMO: [usize; 4] = [19, 20, 21, 22];

/// What an upgrade record of an item is (`weapon_kit`'s logical slots on a
/// weapon; a decal or the camouflage on any other item, `items.md` §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Module {
    Decal,
    Camouflage,
    Optics,
    Muzzle,
    Grip,
    SecondSight,
}

impl Module {
    fn of(weapon: bool, slot: u8) -> Option<Self> {
        let decal = if weapon {
            modifications::WEAPON_DECAL_SLOTS
        } else {
            modifications::DECAL_SLOTS
        };
        if decal.contains(&slot) {
            return Some(Self::Decal);
        }
        Some(match (weapon, slot) {
            (true, modifications::WEAPON_CAMO_SLOT) | (false, modifications::CAMO_SLOT) => {
                Self::Camouflage
            }
            (true, scopes::SCOPE_SLOT) => Self::Optics,
            (true, weapon_kit::MUZZLE_SLOT) => Self::Muzzle,
            (true, weapon_kit::GRIP_SLOT) => Self::Grip,
            (true, weapon_kit::SECOND_SIGHT_SLOT) => Self::SecondSight,
            _ => return None,
        })
    }

    /// The lobby's name of its slot.
    fn key(self) -> &'static str {
        match self {
            Self::Decal => "st_filter_decal",
            Self::Camouflage => "st_filter_camo",
            Self::Optics => "st_srp_scope_slot",
            Self::Muzzle => "st_srp_muzzle_slot",
            Self::Grip => "st_srp_grip_slot",
            Self::SecondSight => "st_srp_second_sight",
        }
    }

    /// The order the card lists them in.
    fn rank(self) -> u8 {
        match self {
            Self::Optics => 0,
            Self::SecondSight => 1,
            Self::Muzzle => 2,
            Self::Grip => 3,
            Self::Camouflage => 4,
            Self::Decal => 5,
        }
    }
}

/// The name the item's owner gave it, shown over the game's name: the one
/// place that reads it. Owner-chosen weapon names are not kept in the
/// account yet; when they are, this returns the item's.
fn custom_name(_item: &Item) -> Option<String> {
    None
}

/// The account's kits as the game's window shows them, in `lang`.
pub(crate) fn kits(account: &Account, lang: Lang) -> Value {
    let body = wire::account_body(account);
    let profile_items = match_items(&body.items);
    let kits: Vec<Value> = body
        .kits
        .iter()
        .zip(&account.kits)
        .map(|(kit, own)| {
            let held = |slot: usize| {
                let held = kit.slots[slot]?;
                let descr = body.items.get(usize::from(held.item_index))?;
                Some((descr, held.count))
            };
            let stack = |slot: usize| {
                held(slot).map(
                    |(descr, count)| json!({ "item": item(account, descr, lang), "count": count }),
                )
            };
            let weapons: Vec<Value> = WEAPONS
                .iter()
                .zip(["wpn1", "wpn2"])
                .filter_map(|(&(slot, ammo), place)| {
                    let (descr, _) = held(slot)?;
                    let ammo: Vec<Value> = ammo.iter().filter_map(|&slot| stack(slot)).collect();
                    Some(json!({ "place": place, "item": item(account, descr, lang), "ammo": ammo }))
                })
                .collect();
            // A piece in its slot, then in every empty slot it covers (`covered`: a closed helmet in
            // the mask's, an exoskeleton's in its others), its config's `additional_model_slots`.
            let covering = |slot: usize| {
                ARMOUR
                    .iter()
                    .filter_map(|&(other, ..)| held(other))
                    .map(|(descr, _)| descr)
                    .find(|descr| item_params::covered_slots(descr.dict_id).contains(&(slot as u8)))
            };
            let armour: Vec<Value> = ARMOUR
                .iter()
                .filter_map(|&(slot, key, place)| {
                    let (descr, covered) = match held(slot) {
                        Some((descr, _)) => (descr, false),
                        None => (covering(slot)?, true),
                    };
                    Some(json!({
                        "place": place,
                        "label": modifiers::text(lang, key),
                        "covered": covered,
                        "item": item(account, descr, lang),
                    }))
                })
                .collect();
            let ammo: Vec<Value> = MORE_AMMO.iter().filter_map(|&slot| stack(slot)).collect();
            let slots = kit.slots.map(|held| held.map(|held| (held.item_index, held.count)));
            let pocket_slot = |place: usize| usize::from(POCKETS[place]);
            let worn: Vec<u16> = kit
                .slots
                .iter()
                .flatten()
                .filter_map(|held| body.items.get(usize::from(held.item_index)))
                .map(|descr| descr.dict_id)
                .collect();
            let tank = held(BACK).is_some_and(|(descr, _)| loadouts::is_oxygen_tank(descr.dict_id));
            let containers = bot_skills::kit_modifier(&profile_items, &slots, &kit.modifiers, slot_modifier::ARTEFACT_SLOTS);
            let layout = account.kit_layout(kit.id, &kit.modifiers);
            let places = quick_places(
                layout.as_ref().map_or(0, |layout| layout.pockets()) as usize,
                containers.round().max(0.0) as usize,
                tank,
                |place| held(pocket_slot(place)).is_some(),
            );
            let pockets: Vec<Value> = places
                .into_iter()
                .map(|(at, place)| match place {
                    QuickPlace::Pocket(Some(place)) => {
                        let (descr, count) = held(pocket_slot(place)).expect("a held pocket");
                        // Its cells as the lobby draws them; none for an item that fills the pocket.
                        let cells = layout
                            .as_ref()
                            .map(|layout| layout.pocket_cells(descr.dict_id))
                            .filter(|cells| !cells.whole)
                            .map(|cells| json!({ "units": cells.units, "capacity": cells.capacity, "bonus": cells.bonus }));
                        json!({ "at": at, "kind": "pocket", "item": item(account, descr, lang), "count": count, "cells": cells })
                    }
                    QuickPlace::Pocket(None) => json!({ "at": at, "kind": "empty", "label": modifiers::text(lang, "st_filter_items") }),
                    QuickPlace::Container => json!({ "at": at, "kind": "container", "label": container_label(lang) }),
                    QuickPlace::Tank => {
                        let (descr, _) = held(BACK).expect("a worn tank");
                        json!({ "at": at, "kind": "tank", "item": item(account, descr, lang) })
                    }
                })
                .collect();
            json!({
                // Empty: the page names it by its place, as the game does.
                "name": Some(&kit.name).filter(|name| !name.is_empty()),
                "level": matchmaking::kit_level(account, own),
                "totals": totals(&profile_items, &slots, &kit.modifiers, lang),
                // The totals have a whole set's bonus already: it is in the kit's modifiers.
                "sets": set_lines(&worn, lang),
                "weapons": weapons,
                "armour": armour,
                "pockets": pockets,
                "ammo": ammo,
            })
        })
        .collect();
    json!({ "kits": kits })
}

/// What one of the kit's six quick places shows in the lobby's paper doll
/// (`PaperDollBase.handleQuickSlots`, the information window's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuickPlace {
    /// An open pocket and what it holds, if anything (profile slot 13 + its place).
    Pocket(Option<usize>),
    /// An artefact container (found in a match, so empty in a kit).
    Container,
    /// The worn oxygen tank's place (its quick key).
    Tank,
}

/// The kit's quick places as the lobby's information window draws them, by
/// place (0 to 5; the doll has them left and right of the trousers and the
/// boots, odd ones on the right): the first `pockets` are open pockets, each
/// where its item was put; then the containers (`containers`, as many as the
/// places the held pockets leave) and the worn tank's place, in the last free
/// places of the ones shown. `held(place)` says whether pocket `place` holds an
/// item; `tank` whether the kit wears an oxygen tank. The rest are not drawn.
fn quick_places(pockets: usize, containers: usize, tank: bool, held: impl Fn(usize) -> bool) -> Vec<(usize, QuickPlace)> {
    const PLACES: usize = POCKETS.len();
    let pockets = pockets.min(PLACES);
    let empty: Vec<usize> = (0..PLACES).filter(|&place| place >= pockets || !held(place)).collect();
    let taken = PLACES - empty.len();
    let containers = containers.min(PLACES - taken);
    let tank = tank && empty.len() > containers;
    let extras = containers + usize::from(tank);
    let shown = PLACES.min(pockets + extras);
    let free = shown.saturating_sub(taken + extras);
    let mut places: Vec<(usize, QuickPlace)> = (0..pockets).map(|place| (place, QuickPlace::Pocket(held(place).then_some(place)))).collect();
    for (n, &place) in empty.iter().skip(free).take(extras).enumerate() {
        places.retain(|&(at, _)| at != place);
        places.push((place, if tank && n == 0 { QuickPlace::Tank } else { QuickPlace::Container }));
    }
    places.sort_by_key(|&(place, _)| place);
    places
}

/// The game's word for an artefact container: the name of the bonus that adds one
/// (`artefact_slots_modifier`'s card line).
fn container_label(lang: Lang) -> Option<String> {
    Modifications::shared()
        .modifications
        .iter()
        .find(|row| row.modifiers.iter().any(|modifier| modifier.path == "parameters/artefact_slots_modifier"))
        .and_then(|row| UiProperties::shared().get(row.shown.property))
        .map(|property| modifiers::property_name(lang, property))
}

/// The account body's items as a match profile has them, for the kit's numbers
/// ([`bot_skills`]' kit functions read an item's dictionary id, count and
/// modifications).
fn match_items(items: &[ItemDescr]) -> Vec<MatchItem> {
    items
        .iter()
        .map(|item| MatchItem {
            instance_id: item.item_id,
            dict_id: item.dict_id,
            condition_or_stack: item.condition_or_stack,
            repair_time: 0,
            reroll_time: item.reroll_time,
            modifications: item
                .modifications
                .iter()
                .map(|modification| (modification.id, modification.state))
                .collect(),
            upgrades: Vec::new(),
        })
        .collect()
}

/// A game text with its `%1$s` filled.
fn filled(lang: Lang, key: &str, value: &str) -> String {
    modifiers::text(lang, key).replace("%1$s", value)
}

/// One of the kit's numbers: the lobby's word, the value as it prints it, its
/// colour (`gain` green, `loss` red, none plain) and, for some, a line that
/// says more.
fn total(label: String, value: String, tone: Option<Tone>, detail: Option<String>) -> Value {
    json!({ "label": label, "value": value, "tone": tone.map(Tone::word), "detail": detail })
}

/// The kit's numbers as the lobby's row of boxes under its paper doll shows
/// them for the kit chosen (`docs/notes/regeneration-box.md`), with its items,
/// their modifications and the skills the kit carries (`modifiers`, the body's
/// 68): the regeneration (when the body starts to heal after a hit, how long
/// it takes to its limit), the movement speed with the first weapon in hands,
/// and the weight against what the kit carries. Each from the server's own rule
/// of it: [`bot_skills::kit_regeneration`], [`bot_skills::kit_speeds`],
/// [`bot_skills::kit_carry`].
fn totals(items: &[MatchItem], slots: &[Option<(u16, u16)>], modifiers: &[f32; MODIFIERS], lang: Lang) -> Vec<Value> {
    let seconds = |value: f32| filled(lang, "st_srp_unit_seconds", &format!("{value:.1}"));
    let percent = |factor: f32| filled(lang, "st_srp_unit_percent", &format!("{:.0}", factor * 100.0));
    // Green above the base, red below, as the lobby's boxes (whole percents).
    let against_base = |factor: f32| match (factor * 100.0).round() as i32 {
        ..100 => Some(Tone::Loss),
        100 => None,
        _ => Some(Tone::Gain),
    };
    let mut rows = Vec::new();
    let base = damage::human().part("body").map(|body| body.regeneration(0, 0.0, 0.0, 0.0));
    if let (Some(with), Some(base)) = (bot_skills::kit_regeneration(items, slots, modifiers), base) {
        let heal = with.heal_s().map_or_else(|| "-".to_owned(), seconds);
        let tone = if with.rate < base.rate || with.delay_s > base.delay_s {
            Some(Tone::Loss)
        } else if with.rate > base.rate || with.delay_s < base.delay_s || with.limit > base.limit {
            Some(Tone::Gain)
        } else {
            None
        };
        let to = filled(lang, "st_srp_regeneration_to", &percent(with.limit));
        let detail = format!("{}: {} · {to}: {heal}", modifiers::text(lang, "st_srp_regeneration_delay"), seconds(with.delay_s));
        rows.push(total(
            modifiers::text(lang, "st_srp_regeneration_label"),
            format!("{} / {heal}", seconds(with.delay_s)),
            tone,
            Some(detail),
        ));
    }
    let speed = bot_skills::kit_speeds(items, slots, modifiers).in_hands(Some(FIRST_WEAPON));
    rows.push(total(modifiers::text(lang, "st_srp_speed_label"), percent(speed), against_base(speed), None));
    let carry = bot_skills::kit_carry(items, slots, modifiers);
    // Red when it slows the wearer down or reaches the limit (no sprint), as the lobby's weight
    // (its coral and red, one colour here).
    let level = |weight| bot_skills::movement_level(weight, carry.capacity, modifiers, 0.0);
    let heavy = (carry.weight >= carry.capacity || level(carry.weight) < level(0.0)).then_some(Tone::Loss);
    rows.push(total(
        modifiers::text(lang, "st_equipment_weight"),
        format!("{:.2} / {}", carry.weight, modifiers::number(carry.capacity)),
        heavy,
        None,
    ));
    rows
}

/// The armour sets a kit wears pieces of (`worn`: its items' `dict_id`s), in
/// the order of its slots: each its name, its pieces worn of all and its
/// bonus lines as on its pieces' cards (a built-in line's tone: a set rolls
/// nothing), none for a set of no bonus.
fn set_lines(worn: &[u16], lang: Lang) -> Vec<Value> {
    let mut found: Vec<(&ArmourSet, Vec<u8>)> = Vec::new();
    for (set, piece) in worn.iter().filter_map(|&dict_id| ArmourSets::shared().piece(dict_id)) {
        match found.iter_mut().find(|(of, _)| of.key() == set.key()) {
            Some((_, slots)) if !slots.contains(&piece.slot) => slots.push(piece.slot),
            Some(_) => {}
            None => found.push((set, vec![piece.slot])),
        }
    }
    found
        .into_iter()
        .map(|(set, slots)| {
            let piece = set.pieces()[0].dict_id;
            let bonuses: Vec<Value> = modifiers::shown(&set.bonus().map(Bonus::modifications).unwrap_or_default())
                .into_iter()
                .map(|(modification, property)| bonus(piece, Origin::BuiltIn, modification, property, lang))
                .collect();
            json!({
                "name": modifiers::text(lang, set.name_key()),
                "worn": slots.len(),
                "pieces": set.pieces().len(),
                "bonuses": bonuses,
            })
        })
        .collect()
}

/// An item of a kit: its name (and the one its owner gave it), picture,
/// level, where the wiki has it, its modules and its bonuses (built in, rolled).
fn item(account: &Account, descr: &ItemDescr, lang: Lang) -> Value {
    let dict_id = descr.dict_id;
    let known = Dictionary::shared().item(dict_id);
    let params = item_params::item_params(dict_id);
    let wiki = known
        .and_then(|item| Group::of(item.category))
        .map(|group| {
            if group.is_weapon() {
                "weapons"
            } else {
                "equipment"
            }
        });
    json!({
        "id": dict_id,
        "key": known.map(|item| item.name.as_str()),
        "name": known.map(|_| modifiers::item_name(lang, dict_id)),
        "custom_name": account.item(descr.item_id).and_then(custom_name),
        "icon": known.and_then(|item| icons::url(IconSet::Item, &item.name)),
        // None for an item of no level (ammunition, supplies).
        "level": params.map(|params| params.item_level).filter(|&level| level > 0),
        "wiki": wiki,
        "modules": modules(dict_id, &descr.upgrades, lang),
        "bonuses": bonuses(descr, lang),
        "rarity": rarity(descr).word(),
    })
}

/// The colour the lobby gives an item's name, on its slot and its card
/// (`ItemRendererFull`, `ItemInfoRenderer`: `Colors.RANK_1..3` by the item's
/// rank, `Colors.PREMIUM` for a kept premium copy whatever its rank).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rarity {
    Plain,
    Rank(u8),
    Premium,
}

impl Rarity {
    fn word(self) -> Option<&'static str> {
        match self {
            Self::Plain => None,
            Self::Rank(1) => Some("rank-1"),
            Self::Rank(2) => Some("rank-2"),
            Self::Rank(_) => Some("rank-3"),
            Self::Premium => Some("premium"),
        }
    }
}

/// An item's [`Rarity`]: the exe's `rarity_level`, `min(3, base_rarity_level +`
/// the modifications it rolled (not its defects nor its config's built-ins,
/// which the item does not carry); `docs/notes/lobby.md` §2.6), or premium for a
/// golden copy ([`golden::is_golden`]).
fn rarity(descr: &ItemDescr) -> Rarity {
    if golden::is_golden(descr.dict_id) {
        return Rarity::Premium;
    }
    let base = item_params::item_params(descr.dict_id).map_or(0, |params| params.base_rarity_level);
    let rolled = descr.modifications.iter().filter(|held| !held.state).count();
    match (usize::from(base) + rolled).min(3) {
        0 => Rarity::Plain,
        rank => Rarity::Rank(rank as u8),
    }
}

/// What is on the item: a weapon's kit (its records unpacked into their
/// logical slots, as the game reads them), any item's camouflage and decals.
fn modules(dict_id: u16, upgrades: &[Upgrade], lang: Lang) -> Vec<Value> {
    let weapon = items_rules::is_weapon(dict_id);
    let logical = if weapon {
        // The records are srp's own packing: one the game would refuse is
        // never sent, and shows nothing here either.
        weapon_kit::unpack(upgrades).unwrap_or_default()
    } else {
        upgrades.to_vec()
    };
    let mut held: Vec<(Module, u16)> = logical
        .iter()
        .filter_map(|upgrade| {
            Some((
                Module::of(weapon, upgrade.param)?,
                u16::try_from(upgrade.a).ok()?,
            ))
        })
        .filter(|(_, dict_id)| Dictionary::shared().item(*dict_id).is_some())
        .collect();
    held.sort_by_key(|(module, _)| module.rank());
    held.into_iter()
        .map(|(module, dict_id)| {
            let name = &Dictionary::shared()
                .item(dict_id)
                .expect("kept only items of the dictionary")
                .name;
            let icon = match module {
                Module::Camouflage => cosmetics::icon_of(Page::Camouflages, name),
                Module::Decal => cosmetics::icon_of(Page::Decals, name),
                _ => icons::url(IconSet::Item, name),
            };
            json!({
                "label": modifiers::text(lang, module.key()),
                "name": modifiers::item_name(lang, dict_id),
                "icon": icon,
            })
        })
        .collect()
}

/// The item's bonus lines as its lobby card has them, in its two lists: what it
/// comes with (its config's, which the game adds itself) and, under them, what
/// it rolled; each line its glyph, the property's name, its value and its tone
/// (gold for a roll or a booster's, never a piece's built-in line: [`modifiers::tone`]).
/// srp rolls no defect (`items.md` §5): a defect record would have no line here.
fn bonuses(descr: &ItemDescr, lang: Lang) -> Value {
    let table = Modifications::shared();
    let rolled = descr
        .modifications
        .iter()
        .filter(|held| !held.state)
        .filter_map(|held| table.modification(held.id))
        .filter_map(|modification| {
            Some((
                modification,
                UiProperties::shared().get(modification.shown.property)?,
            ))
        });
    let line = |origin, (modification, property)| bonus(descr.dict_id, origin, modification, property, lang);
    json!({
        "built_in": modifiers::built_in(descr.dict_id)
            .into_iter()
            .map(|held| line(Origin::BuiltIn, held))
            .collect::<Vec<_>>(),
        "rolled": rolled.map(|held| line(Origin::Rolled, held)).collect::<Vec<_>>(),
    })
}

/// A bonus line on the card of the item `dict_id`: its glyph, the property's
/// name, its value and its tone.
fn bonus(dict_id: u16, origin: Origin, modification: &Modification, property: &UiProperty, lang: Lang) -> Value {
    let value = modification.shown.value;
    json!({
        "icon": icons::url(IconSet::Modifier, &modification.shown.icon.to_string()),
        "name": modifiers::property_name(lang, property),
        "value": modifiers::strength(lang, property, value),
        "tone": modifiers::tone(dict_id, origin, property, value).word(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use QuickPlace::{Container, Pocket, Tank};

    /// As the lobby's information window: open pockets first, each where its item was put; the
    /// containers and the tank's place in the last free places shown.
    #[test]
    fn the_quick_places_are_the_lobbys() {
        // Three open pockets, none held, a container: the window of a new kit.
        assert_eq!(quick_places(3, 1, false, |_| false), [(0, Pocket(None)), (1, Pocket(None)), (2, Pocket(None)), (3, Container)]);
        // Pockets 0 and 2 held of four; two containers and a tank: six places at most, the extras in
        // the last three free ones, an open pocket's among them.
        assert_eq!(
            quick_places(4, 2, true, |place| place == 0 || place == 2),
            [(0, Pocket(Some(0))), (1, Pocket(None)), (2, Pocket(Some(2))), (3, Tank), (4, Container), (5, Container)]
        );
        // Every place held: no room for a container.
        assert_eq!(quick_places(6, 1, false, |_| true).len(), 6);
        assert!(quick_places(6, 1, false, |_| true).iter().all(|&(_, place)| matches!(place, Pocket(Some(_)))));
    }

    /// A kit in a whole set (the test data's Zubr UM-4, `game_data::TEST_SETS`) has the set's line,
    /// 5/5, its two bonus lines as an item's card prints them, and the bonus in its weight limit;
    /// with its gloves off (they come with nothing), 4/5 and a lower limit. A piece of a set of no
    /// bonus (the Keeper's helmet) has a line of its own, 1/6, with no bonus line.
    #[test]
    fn a_kit_shows_its_sets_and_a_whole_sets_bonus() {
        use session::v026g::account::KitSlot;
        use survarium::v026g::lobby::FULL_CONDITION;
        let dictionary = Dictionary::shared();
        let dict_id = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let mut account = Account::new("Alice");
        for (slot, name) in [(0, "ren_helmet_6"), (2, "ren_torso_6"), (4, "ren_legs_6"), (5, "ren_gloves_6"), (6, "ren_boots_6")] {
            let item_id = account.add_item(dict_id(name), FULL_CONDITION);
            account.kits[0].slots[slot] = Some(KitSlot { item_id, count: 1 });
        }
        let kit = |account: &Account| kits(account, Lang::En)["kits"][0].clone();
        // The weight row's limit: "<carried> / <limit>".
        let limit = |kit: &Value| -> f32 {
            let weight = modifiers::text(Lang::En, "st_equipment_weight");
            let row = kit["totals"].as_array().unwrap().iter().find(|row| row["label"] == weight.as_str()).unwrap();
            row["value"].as_str().unwrap().rsplit(" / ").next().unwrap().parse().unwrap()
        };
        let zubr = ArmourSets::shared().piece(dict_id("ren_torso_6")).unwrap().0;
        let whole = kit(&account);
        assert_eq!(whole["sets"].as_array().unwrap().len(), 1);
        let set = &whole["sets"][0];
        assert_eq!(set["name"], modifiers::text(Lang::En, zubr.name_key()));
        assert_eq!((set["worn"].as_u64(), set["pieces"].as_u64()), (Some(5), Some(5)));
        let lines: Vec<(&str, &str)> = set["bonuses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| (line["name"].as_str().unwrap(), line["value"].as_str().unwrap()))
            .collect();
        let expected: Vec<(String, String)> = modifiers::shown(&zubr.bonus().unwrap().modifications())
            .into_iter()
            .map(|(modification, property)| {
                (modifiers::property_name(Lang::En, property), modifiers::strength(Lang::En, property, modification.shown.value))
            })
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines, expected.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect::<Vec<_>>());
        assert!(modifiers::built_in(dict_id("ren_gloves_6")).is_empty());
        account.kits[0].slots[5] = None;
        let short = kit(&account);
        assert_eq!((short["sets"][0]["worn"].as_u64(), short["sets"][0]["pieces"].as_u64()), (Some(4), Some(5)));
        assert!(limit(&whole) > limit(&short), "{} against {}", limit(&whole), limit(&short));
        let item_id = account.add_item(dict_id("edge_helmet_5"), FULL_CONDITION);
        account.kits[0].slots[0] = Some(KitSlot { item_id, count: 1 });
        let mixed = kit(&account);
        let keeper = ArmourSets::shared().piece(dict_id("edge_helmet_5")).unwrap().0;
        let sets = mixed["sets"].as_array().unwrap();
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0]["name"], modifiers::text(Lang::En, keeper.name_key()));
        assert_eq!((sets[0]["worn"].as_u64(), sets[0]["pieces"].as_u64()), (Some(1), Some(6)));
        assert_eq!(sets[0]["bonuses"], json!([]));
        assert_eq!(sets[1]["worn"].as_u64(), Some(3));
    }
}
