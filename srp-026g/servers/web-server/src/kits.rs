//! A player's kits on the stats page (`/api/history/player/kits`, the
//! player's Equipment tab): what the lobby's "Information about the player"
//! window shows of any player (`docs/notes/player_gear.md`), from the same
//! source, the account as it is now made into the lobby's account body
//! ([`wire::account_body`], what the game's `93` carries): each kit's name and
//! level, its weapons with their modules and ammunition, its armour, its
//! pockets, and each item's bonuses as the lobby's card colours them
//! ([`modifiers::tone`]), and the bonus of the armour set it wears whole
//! ([`ArmourSets`]). Nothing else of the account: no inventory beyond the
//! kits, no money, no item ids.

use std::cmp::Ordering;

use serde_json::{Value, json};
use session::v026g::account::{Account, Item};
use session::v026g::{items_rules, matchmaking, wire};
use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::armour_sets::{ArmourSets, SKILL_POINTS_ICON};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::ItemDescr;
use survarium::v026g::match_msgs::static_info::MatchItem;
use survarium::v026g::modifications::{self, Modification, Modifications};
use survarium::v026g::skills::{MODIFIERS, slot_modifier};
use survarium::v026g::ui_properties::{Change, UiProperties, UiProperty};
use survarium::v026g::{bot_skills, damage, item_params, scopes, weapon_kit};

use crate::Lang;
use crate::cosmetics::{self, Page};
use crate::icons::{self, IconSet};
use crate::modifiers::{self, Group, Origin, Tone};
use crate::supplies::{self, CardLine};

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
                    let mut piece = item(account, descr, lang);
                    piece["stats"] = json!(card_stats(descr, lang));
                    Some(json!({
                        "place": place,
                        "label": modifiers::text(lang, key),
                        "covered": covered,
                        "item": piece,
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
            let containers = bot_skills::kit_modifier(&profile_items, &slots, &kit.modifiers, slot_modifier::ARTEFACT_SLOTS);
            let layout = account.kit_layout(kit.id);
            let places = quick_places(
                layout.as_ref().map_or(0, |layout| layout.pockets()) as usize,
                containers.round().max(0.0) as usize,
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
                })
                .collect();
            json!({
                // Empty: the page names it by its place, as the game does.
                "name": Some(&kit.name).filter(|name| !name.is_empty()),
                "level": EquipmentLevel::from_grade(matchmaking::kit_level(account, own)).number(),
                "totals": totals(&profile_items, &slots, &kit.modifiers, lang),
                // The totals have it already: it is in the kit's modifiers.
                "set_bonus": set_bonus(&worn, lang),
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
pub(crate) enum QuickPlace {
    /// An open pocket and what it holds, if anything (profile slot 13 + its place).
    Pocket(Option<usize>),
    /// An artefact container (found in a match, so empty in a kit).
    Container,
}

/// The kit's quick places as the lobby's information window draws them, by
/// place (0 to 5; the doll has them left and right of the trousers and the
/// boots, odd ones on the right): the first `pockets` are open pockets, each
/// where its item was put; then the containers (`containers`, as many as the
/// places the held pockets leave), in the last free places of the ones shown.
/// `held(place)` says whether pocket `place` holds an item. The rest are not
/// drawn. A worn oxygen tank has no quick place (only the back slot's).
pub(crate) fn quick_places(pockets: usize, containers: usize, held: impl Fn(usize) -> bool) -> Vec<(usize, QuickPlace)> {
    const PLACES: usize = POCKETS.len();
    let pockets = pockets.min(PLACES);
    let empty: Vec<usize> = (0..PLACES).filter(|&place| place >= pockets || !held(place)).collect();
    let taken = PLACES - empty.len();
    let containers = containers.min(PLACES - taken);
    let shown = PLACES.min(pockets + containers);
    let free = shown.saturating_sub(taken + containers);
    let mut places: Vec<(usize, QuickPlace)> = (0..pockets).map(|place| (place, QuickPlace::Pocket(held(place).then_some(place)))).collect();
    for &place in empty.iter().skip(free).take(containers) {
        places.retain(|&(at, _)| at != place);
        places.push((place, QuickPlace::Container));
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

/// The bonus lines of the armour set a kit wears whole (`worn`: its items'
/// `dict_id`s) as on its pieces' cards (a built-in line's tone: a set rolls
/// nothing), then its skill points (`set-skill-points.md`); none for a kit in no
/// whole set or in a set of no bonus.
fn set_bonus(worn: &[u16], lang: Lang) -> Vec<Value> {
    let Some(set) = ArmourSets::shared().whole(worn.iter().copied()) else {
        return Vec::new();
    };
    let piece = set.pieces()[0].dict_id;
    let mut lines: Vec<Value> = modifiers::shown(&set.bonus().map(|bonus| bonus.modifications()).unwrap_or_default())
        .into_iter()
        .map(|(modification, property)| self::bonus(piece, Origin::BuiltIn, modification, property, lang))
        .collect();
    lines.extend(set.skill_points().map(|points| {
        let (_, name, value) = crate::equipment::skill_points_line(lang, points);
        let icon = icons::url(IconSet::Modifier, &SKILL_POINTS_ICON.to_string());
        json!({ "icon": icon, "name": name, "value": value, "tone": modifiers::Tone::Gain.word() })
    }));
    lines
}

/// An item of a kit: its name (and the one its owner gave it), picture,
/// level, where the wiki has it, its modules and its bonuses (built in, rolled).
/// A form of a part set is its gun's picture and wiki entry, its parts among
/// its modules.
fn item(account: &Account, descr: &ItemDescr, lang: Lang) -> Value {
    let dict_id = descr.dict_id;
    let known = Dictionary::shared().item(dict_id);
    let gun = Dictionary::shared().item(Dictionary::shared().base_of(dict_id));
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
        "key": gun.map(|item| item.name.as_str()),
        "name": known.map(|_| modifiers::item_name(lang, dict_id)),
        "custom_name": account.item(descr.item_id).and_then(custom_name),
        "icon": gun.and_then(|item| icons::url(IconSet::Item, &item.name)),
        // None for an item of no level (ammunition, supplies).
        "level": params.filter(|params| wiki.is_some() || params.item_level > 0).map(|p| p.equipment_level().number()),
        "wiki": wiki,
        "modules": modules(descr, lang),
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
}

impl Rarity {
    fn word(self) -> Option<&'static str> {
        match self {
            Self::Plain => None,
            Self::Rank(1) => Some("rank-1"),
            Self::Rank(2) => Some("rank-2"),
            Self::Rank(_) => Some("rank-3"),
        }
    }
}

/// An item's [`Rarity`]: the exe's `rarity_level`, `min(3, base_rarity_level +`
/// the modifications it rolled (not its defects nor its config's built-ins,
/// which the item does not carry); `docs/notes/lobby.md` §2.6).
fn rarity(descr: &ItemDescr) -> Rarity {
    let base = item_params::item_params(descr.dict_id).map_or(0, |params| params.base_rarity_level);
    let rolled = descr.modifications.iter()
        .filter(|held| !held.state && Modifications::shared().weapon_part(descr.dict_id, held.id).is_none())
        .count();
    match (usize::from(base) + rolled).min(3) {
        0 => Rarity::Plain,
        rank => Rarity::Rank(rank as u8),
    }
}

/// What is on the item: a weapon's kit (its records unpacked into their
/// logical slots, as the game reads them), any item's camouflage and decals.
fn modules(descr: &ItemDescr, lang: Lang) -> Vec<Value> {
    let dict_id = descr.dict_id;
    let upgrades = &descr.upgrades;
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
        .chain(parts(descr, lang))
        .collect()
}

/// The weapon's part modifiers are attachments, separate from rank and bonuses.
fn parts(descr: &ItemDescr, lang: Lang) -> impl Iterator<Item = Value> {
    let dictionary = Dictionary::shared();
    let set = dictionary.part_set(descr.dict_id);
    descr.modifications.iter().filter(|m| !m.state).filter_map(move |m| {
        let part = Modifications::shared().weapon_part(descr.dict_id, m.id)?;
        let slot = set?.fits.get(&part)?.slot;
        Some((slot, part))
    }).map(move |(slot, part)| {
        let label = set
            .and_then(|set| set.slots.iter().find(|at| at.slot == slot))
            .map_or_else(String::new, |at| modifiers::text(lang, &at.label));
        json!({
            "label": label,
            "name": modifiers::item_name(lang, part),
            "icon": dictionary.item(part).and_then(|item| icons::url(IconSet::Item, &item.name)),
        })
    })
}

/// The item's bonus lines as its lobby card has them, in its two lists: what it
/// comes with (its config's, which the game adds itself) and, under them, what
/// it rolled; each line its glyph, the property's name, its value and its tone
/// (gold for a roll or a booster's, never a piece's built-in line: [`modifiers::tone`]).
/// srp rolls no defect (`items.md` §5): a defect record would have no line here.
fn bonuses(descr: &ItemDescr, lang: Lang) -> Value {
    let line = |origin, (modification, property)| bonus(descr.dict_id, origin, modification, property, lang);
    json!({
        "built_in": modifiers::built_in(descr.dict_id)
            .into_iter()
            .map(|held| line(Origin::BuiltIn, held))
            .collect::<Vec<_>>(),
        "rolled": rolled(descr).map(|held| line(Origin::Rolled, held)).collect::<Vec<_>>(),
    })
}

/// The modifications the item rolled, each with the property its card line shows.
fn rolled(descr: &ItemDescr) -> impl Iterator<Item = (&'static Modification, &'static UiProperty)> + '_ {
    let table = Modifications::shared();
    descr
        .modifications
        .iter()
        .filter(|held| !held.state)
        .filter_map(|held| table.modification(held.id))
        .filter_map(|modification| Some((modification, UiProperties::shared().get(modification.shown.property)?)))
}

/// The card properties a modification of another property changes too (the lobby's
/// `ItemCompare.MODIFIED_BY`): the armour roll (6) every zone of a piece whose card has a line a
/// zone (194 chest & neck .. 201 face, armour-zones-1), and a backpack's back-armour roll (186) the
/// back (195).
const MODIFIED_BY: [(u32, &[u32]); 8] =
    [(194, &[6]), (195, &[6, 186]), (196, &[6]), (197, &[6]), (198, &[6]), (199, &[6]), (200, &[6]), (201, &[6])];

/// Whether a modification shown as `modifier` changes the card line of `line`.
fn modifies(modifier: u32, line: u32) -> bool {
    modifier == line || MODIFIED_BY.iter().any(|&(id, by)| id == line && by.contains(&modifier))
}

/// An armour piece's stat lines as its lobby card shows them ([`supplies::card_lines`]: armour,
/// by zone where the zones differ, isolation, an oxygen tank's time, the weight last), each with
/// what the piece comes with and what it rolled, as the card adds them (`ItemCompare.initPropValues`):
/// the lines' sum, added to the value, or for a change that multiplies, the value times
/// `max(0, 1 + sum)`. A line they change is green where it is better, red where worse.
fn card_stats(descr: &ItemDescr, lang: Lang) -> Vec<Value> {
    let Some(known) = Dictionary::shared().item(descr.dict_id) else {
        return Vec::new();
    };
    let held: Vec<_> = modifiers::built_in(descr.dict_id).into_iter().chain(rolled(descr)).collect();
    supplies::card_lines(&known.cfg_name)
        .into_iter()
        .map(|line| {
            let mut change = None;
            let mut sum = 0.0;
            for (modification, property) in held.iter().filter(|(modification, _)| modifies(modification.shown.property, line.property.id)) {
                sum += modification.shown.value;
                change = Some(property.change);
            }
            let base = line.value;
            let value = match change {
                Some(Change::Adds) => base + sum,
                Some(Change::Multiplies) => base * (1.0 + sum).max(0.0),
                None => base,
            };
            let tone = match value.total_cmp(&base) {
                Ordering::Equal => None,
                more => Some(if (more == Ordering::Greater) == line.property.more_is_better { Tone::Gain } else { Tone::Loss }),
            };
            json!({
                "name": modifiers::property_name(lang, line.property),
                "value": supplies::value(lang, &CardLine { value, ..line }),
                "tone": tone.map(Tone::word),
            })
        })
        .collect()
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
    use QuickPlace::{Container, Pocket};

    /// As the lobby's information window: open pockets first, each where its item was put; the
    /// containers in the last free places shown.
    #[test]
    fn the_quick_places_are_the_lobbys() {
        // Three open pockets, none held, a container: the window of a new kit.
        assert_eq!(quick_places(3, 1, |_| false), [(0, Pocket(None)), (1, Pocket(None)), (2, Pocket(None)), (3, Container)]);
        // Pockets 0 and 2 held of five; three containers: six places at most, the containers in the
        // last three free ones, an open pocket's among them.
        assert_eq!(
            quick_places(5, 3, |place| place == 0 || place == 2),
            [(0, Pocket(Some(0))), (1, Pocket(None)), (2, Pocket(Some(2))), (3, Container), (4, Container), (5, Container)]
        );
        // Every place held: no room for a container.
        assert_eq!(quick_places(6, 1, |_| true).len(), 6);
        assert!(quick_places(6, 1, |_| true).iter().all(|&(_, place)| matches!(place, Pocket(Some(_)))));
    }

    /// A kit in a whole set (the test data's Zubr UM-4, `game_data::TEST_SETS`) has the set's two
    /// bonus lines as an item's card prints them, and the bonus in its weight limit; with its gloves
    /// off (they come with nothing), no line and a lower limit. A whole set of no bonus (the
    /// Keeper's) has no line either.
    #[test]
    fn a_kit_in_a_whole_set_shows_its_bonus() {
        use session::v026g::account::KitSlot;
        use survarium::v026g::lobby::FULL_CONDITION;
        let dictionary = Dictionary::shared();
        let dict_id = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let wear = |account: &mut Account, names: &[(usize, &str)]| {
            for &(slot, name) in names {
                let item_id = account.add_item(dict_id(name), FULL_CONDITION);
                account.kits[0].slots[slot] = Some(KitSlot { item_id, count: 1 });
            }
        };
        let mut account = Account::new("Alice");
        wear(&mut account, &[(0, "ren_helmet_6"), (2, "ren_torso_6"), (4, "ren_legs_6"), (5, "ren_gloves_6"), (6, "ren_boots_6")]);
        let kit = |account: &Account| kits(account, Lang::En)["kits"][0].clone();
        // The weight row's limit: "<carried> / <limit>".
        let limit = |kit: &Value| -> f32 {
            let weight = modifiers::text(Lang::En, "st_equipment_weight");
            let row = kit["totals"].as_array().unwrap().iter().find(|row| row["label"] == weight.as_str()).unwrap();
            row["value"].as_str().unwrap().rsplit(" / ").next().unwrap().parse().unwrap()
        };
        let zubr = ArmourSets::shared().piece(dict_id("ren_torso_6")).unwrap().0;
        let whole = kit(&account);
        let lines: Vec<(&str, &str)> = whole["set_bonus"]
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
        assert_eq!(short["set_bonus"], json!([]));
        assert!(limit(&whole) > limit(&short), "{} against {}", limit(&whole), limit(&short));
        let keeper = ["edge_helmet_5", "edge_torso_5", "edge_back_5", "edge_legs_5", "edge_gloves_5", "edge_boots_5"];
        wear(&mut account, &[0, 2, 3, 4, 5, 6].into_iter().zip(keeper).collect::<Vec<_>>());
        assert!(ArmourSets::shared().whole(keeper.map(dict_id)).is_some_and(|set| set.bonus().is_none()));
        assert_eq!(kit(&account)["set_bonus"], json!([]));
    }
}
