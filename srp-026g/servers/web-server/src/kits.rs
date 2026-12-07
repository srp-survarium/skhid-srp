//! A player's kits on the stats page (`/api/history/player/kits`, the
//! player's Equipment tab): what the lobby's "Information about the player"
//! window shows of any player (`docs/notes/player_gear.md`), from the same
//! source, the account as it is now made into the lobby's account body
//! ([`wire::account_body`], what the game's `93` carries): each kit's name and
//! level, its weapons with their modules and ammunition, its armour, its
//! pockets, and each item's bonuses as the lobby's card colours them
//! ([`modifiers::tone`]). Nothing else of the account: no inventory beyond the
//! kits, no money, no item ids.

use serde_json::{Value, json};
use session::v026g::account::{Account, Item};
use session::v026g::{items_rules, matchmaking, wire};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::{ItemDescr, Upgrade};
use survarium::v026g::match_msgs::static_info::MatchItem;
use survarium::v026g::modifications::{self, Modifications};
use survarium::v026g::skills::{self, MODIFIERS};
use survarium::v026g::ui_properties::UiProperties;
use survarium::v026g::{bot_skills, damage, item_params, scopes, weapon_kit};

use crate::Lang;
use crate::cosmetics::{self, Page};
use crate::icons::{self, IconSet};
use crate::modifiers::{self, Group, Tone};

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
                .filter_map(|&(slot, ammo)| {
                    let (descr, _) = held(slot)?;
                    let ammo: Vec<Value> = ammo.iter().filter_map(|&slot| stack(slot)).collect();
                    Some(json!({ "item": item(account, descr, lang), "ammo": ammo }))
                })
                .collect();
            let armour: Vec<Value> = ARMOUR
                .iter()
                .filter_map(|&(slot, key, place)| {
                    let (descr, _) = held(slot)?;
                    Some(json!({
                        "place": place,
                        "label": modifiers::text(lang, key),
                        "item": item(account, descr, lang),
                    }))
                })
                .collect();
            let pockets: Vec<Value> = POCKETS
                .iter()
                .filter_map(|&slot| stack(usize::from(slot)))
                .collect();
            let ammo: Vec<Value> = MORE_AMMO.iter().filter_map(|&slot| stack(slot)).collect();
            let slots = kit.slots.map(|held| held.map(|held| (held.item_index, held.count)));
            json!({
                // Empty: the page names it by its place, as the game does.
                "name": Some(&kit.name).filter(|name| !name.is_empty()),
                "level": matchmaking::kit_level(account, own),
                "totals": totals(&profile_items, &slots, &kit.modifiers, lang),
                "weapons": weapons,
                "armour": armour,
                "pockets": pockets,
                "ammo": ammo,
            })
        })
        .collect();
    json!({ "kits": kits })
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
/// the weight against what the kit carries, and the stamina's regeneration (the
/// regeneration box's last section). Each from the server's own rule of it:
/// [`bot_skills::kit_regeneration`], [`bot_skills::kit_speeds`],
/// [`bot_skills::kit_carry`], [`bot_skills::kit_modifier`].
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
    let stamina_index = skills::modifier_index("stamina_regeneration_speed").expect("a modifier of the 68");
    let stamina = (1.0 + bot_skills::kit_modifier(items, slots, modifiers, stamina_index)).max(0.0);
    rows.push(total(
        modifiers::text(lang, "st_srp_regeneration_stamina"),
        percent(stamina),
        against_base(stamina),
        None,
    ));
    rows
}

/// An item of a kit: its name (and the one its owner gave it), picture,
/// level, where the wiki has it, its modules and its bonuses.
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
    })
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

/// The item's bonus lines as its lobby card has them: what it comes with
/// (its config's, which the game adds itself), then what it rolled; each its
/// glyph, the property's name, its value and its tone. srp rolls no defect
/// (`items.md` §5): a defect record would have no line here.
fn bonuses(descr: &ItemDescr, lang: Lang) -> Vec<Value> {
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
    modifiers::built_in(descr.dict_id)
        .into_iter()
        .chain(rolled)
        .map(|(modification, property)| {
            let value = modification.shown.value;
            json!({
                "icon": icons::url(IconSet::Modifier, &modification.shown.icon.to_string()),
                "name": modifiers::property_name(lang, property),
                "value": modifiers::strength(lang, property, value),
                "tone": modifiers::tone(descr.dict_id, property, value).word(),
            })
        })
        .collect()
}
