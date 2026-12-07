//! Kit presets (`docs/notes/presets.md`, the owner's of 2026-10-23): five
//! sets of an account's three kits, one of them active, chosen in the
//! Character panel's title, and offered when the kits' gear does not
//! suit a room.
//!
//! **The active preset is the kits.** It is kept nowhere else: whatever
//! changes a kit (a move, the ammo window, a purchase onto a slot, a sale,
//! a craft, a match's ammo, a repair at load) changes it, with nothing to
//! save and no path that could miss it. The other four are snapshots, kept
//! with the account ([`Account::presets`]; the active one's place there is
//! always empty).
//!
//! Choosing another preset ([`choose`]) keeps the kits as the snapshot of
//! the one left and puts the chosen one on through the moves' own rules
//! ([`rules::fill_kit`]): it never buys, never makes an item or money, and
//! never takes what the account does not own; an item gone since leaves its
//! slot empty. A preset names owned items as a kit does; an item may be in
//! several kits and several presets.

use quick_order::Order as QuickOrder;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::POCKET_SLOTS;
use survarium::v026g::lobby::requests::{INVENTORY_SLOT, Relocation};
use survarium::v026g::lobby::rooms::PRESET_COUNT;
use survarium::v026g::skills::{BuildId, SkillsTree};

use super::account::{Account, KIT_SLOTS, KITS, KitPerks};
use super::matchmaking;
use super::rules::{self, ActionError};

/// The presets an account has.
pub const PRESETS: usize = PRESET_COUNT as usize;
/// The preset a new account (and one of before presets) has active.
pub const FIRST_PRESET: u8 = 1;

/// What a slot of a preset held when it was left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresetSlot {
    pub item_id: u32,
    /// The item's dict id then: an item id never names another item, but a
    /// stack used up is found again by it.
    pub dict_id: u16,
    /// A stack's units the kit took; 1 for anything else.
    pub count: u32,
}

/// The three kits' slots, in the order of the account's kits, what each made of its perks' slots,
/// and each kit's name: a preset is its kits, the choices too (the owner's pick of 2026-11-22),
/// so a pocket or a second weapon a preset filled is there again when it is put on; and its
/// names (the owner's of 2026-11-27: a kit renamed in one loadout keeps its old name in the
/// others).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub kits: [[Option<PresetSlot>; KIT_SLOTS]; KITS],
    pub perks: [KitPerks; KITS],
    /// Each kit's quick keys, as [`Kit::quick_order`](super::account::Kit::quick_order).
    pub quick_orders: [QuickOrder; KITS],
    /// Each kit's name, as [`Kit::name`](super::account::Kit::name): empty, the client's own.
    pub names: [String; KITS],
}

/// A kit's name left to the client.
const NO_NAME: String = String::new();

impl Preset {
    /// Nothing in it: every slot empty, every kit's choice the default, no names.
    pub const EMPTY: Preset = Preset {
        kits: [[None; KIT_SLOTS]; KITS],
        perks: [KitPerks::ALL_TAKEN; KITS],
        quick_orders: [QuickOrder::DEFAULT; KITS],
        names: [NO_NAME; KITS],
    };

    /// How many slots it fills.
    pub fn slots(&self) -> usize {
        self.kits.iter().flatten().flatten().count()
    }

    /// Whether it holds anything: a slot, a kit's perk declined, or a kit's name.
    pub fn is_empty(&self) -> bool {
        *self == Preset::EMPTY
    }
}

/// Why a preset request is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetError {
    /// Not 1 to [`PRESETS`].
    NoSuchPreset,
    /// The player is in a match or on its way to one: its kits stay as they
    /// are (the lobby's word).
    Busy,
    /// A kit rule refused (`rules::fill_kit`); nothing changed.
    Rule(ActionError),
}

impl std::fmt::Display for PresetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for PresetError {}

fn index(number: u8) -> Result<usize, PresetError> {
    let index = usize::from(number)
        .checked_sub(1)
        .ok_or(PresetError::NoSuchPreset)?;
    (index < PRESETS)
        .then_some(index)
        .ok_or(PresetError::NoSuchPreset)
}

/// The three kits as they are now; none when they hold nothing.
pub fn snapshot(account: &Account) -> Option<Preset> {
    let mut preset = Preset::EMPTY;
    for (((kit, saved), perks), name) in account
        .kits
        .iter()
        .zip(preset.kits.iter_mut())
        .zip(preset.perks.iter_mut())
        .zip(preset.names.iter_mut())
    {
        *perks = kit.perks;
        name.clone_from(&kit.name);
        for (held, slot) in kit.slots.iter().zip(saved.iter_mut()) {
            *slot = held.and_then(|held| {
                account.item(held.item_id).map(|item| PresetSlot {
                    item_id: held.item_id,
                    dict_id: item.dict_id,
                    count: held.count,
                })
            });
        }
    }
    for (order, kit) in preset.quick_orders.iter_mut().zip(&account.kits) {
        *order = kit.quick_order;
    }
    (!preset.is_empty()).then_some(preset)
}

/// Preset `number` as it is now: the active one is the kits; none: empty.
pub fn preset(account: &Account, number: u8) -> Result<Option<Preset>, PresetError> {
    let index = index(number)?;
    Ok(if number == account.active_preset {
        snapshot(account)
    } else {
        account.presets[index].clone()
    })
}

/// Make the account's presets whole: an active preset of 1 to [`PRESETS`]
/// (the first otherwise), and nothing kept in its place (the kits are it).
/// Whether anything changed.
pub fn settle(account: &mut Account) -> bool {
    let mut changed = false;
    if index(account.active_preset).is_err() {
        account.active_preset = FIRST_PRESET;
        changed = true;
    }
    let active = usize::from(account.active_preset - 1);
    if account.presets[active].take().is_some() {
        changed = true;
    }
    changed
}

/// What choosing a preset did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The preset's slots left empty: their items gone (sold, crafted away,
    /// used up), or a rule of the kit took them off.
    pub empty: u32,
}

/// The owned item a saved slot names now: the same item; for a stack used
/// up and bought again (a new item), the stack of its type owned now. None:
/// gone.
fn owned(account: &Account, saved: &PresetSlot) -> Option<u32> {
    let dictionary = Dictionary::shared();
    let stack = dictionary.is_stack(saved.dict_id);
    let left = |units: u32| !stack || units > 0;
    if let Some(item) = account.item(saved.item_id)
        && item.dict_id == saved.dict_id
        && left(item.condition_or_stack)
    {
        return Some(item.item_id);
    }
    if !stack {
        return None;
    }
    account
        .inventory
        .iter()
        .find(|item| item.dict_id == saved.dict_id && item.condition_or_stack > 0)
        .map(|item| item.item_id)
}

/// `preset` onto the three kits, all or nothing: each kit emptied and
/// filled from it by the kit rules ([`rules::fill_kit`]). An item gone
/// leaves its slot empty; a stack gets the units saved, at most those owned;
/// a type a pocket of the kit already holds stays out of a second one; an
/// item that no longer fits its slot (the game's data changed since) stays
/// out, as the repair at load takes it off a kit. The preset's skill build
/// (`skill-loadouts.md`) is the one in effect first, so the kits are filled
/// by its layout. Each kit takes the
/// preset's name (none: the client's own). Nothing is bought, made
/// or taken: the inventory and the money stay as they are. The kit played
/// is then one that can play ([`play_a_playable_kit`]).
fn put_on(
    account: &mut Account,
    number: u8,
    preset: &Preset,
    now: u64,
) -> Result<Applied, PresetError> {
    let dictionary = Dictionary::shared();
    let mut changed = account.clone();
    changed.active_preset = number;
    // The kits give another build's skills: each gets a new revision, as after a change of skills.
    let new_build = changed.active_build() != account.active_build();
    let mut empty = 0;
    for (kit_index, saved) in preset.kits.iter().enumerate().take(changed.kits.len()) {
        let mut moves = Vec::new();
        let mut pocket_types: Vec<u16> = Vec::new();
        for (slot, saved) in saved.iter().enumerate() {
            let Some(saved) = saved else {
                continue;
            };
            let Some(item_id) = owned(&changed, saved) else {
                continue;
            };
            if !dictionary.fits(saved.dict_id, slot as u8) {
                continue;
            }
            if POCKET_SLOTS.contains(&(slot as u8)) {
                if pocket_types.contains(&saved.dict_id) {
                    continue;
                }
                pocket_types.push(saved.dict_id);
            }
            moves.push(Relocation {
                item_id,
                dict_id: saved.dict_id,
                source_slot: INVENTORY_SLOT,
                target_slot: slot as u8,
                count: saved.count.max(1),
                count_in_inventory: saved.count.max(1),
            });
        }
        // The kit's perk slots first: they decide which pockets and weapon slots there are.
        let perks = preset.perks[kit_index];
        let new_perks = changed.kits[kit_index].perks != perks;
        changed.kits[kit_index].perks = perks;
        rules::fill_kit(&mut changed, kit_index, &moves).map_err(PresetError::Rule)?;
        // The kit's name is the preset's; the client draws a new one at a new revision.
        let name = &preset.names[kit_index];
        let new_name = changed.kits[kit_index].name != *name;
        changed.kits[kit_index].name.clone_from(name);
        changed.kits[kit_index].quick_order = preset.quick_orders[kit_index];
        if new_perks || new_name || new_build {
            let kit = &mut changed.kits[kit_index];
            kit.revision = kit.revision.wrapping_add(1);
        }
        let filled = changed.kits[kit_index].slots.iter().flatten().count();
        let wanted = saved.iter().flatten().count();
        empty += wanted.saturating_sub(filled) as u32;
    }
    changed.sync_kits();
    play_a_playable_kit(&mut changed, now);
    *account = changed;
    Ok(Applied { empty })
}

/// The kit played can not play (no weapon, too little ammo) and another
/// can: that one is played, the one whose level is the account's gear level
/// (the first of two alike), so the rooms' gear check and the kit a match
/// takes agree. Whether the kit played changed.
fn play_a_playable_kit(account: &mut Account, now: u64) -> bool {
    if rules::check_play(account, account.active_kit, now).is_ok() {
        return false;
    }
    let gear = matchmaking::gear_level(account, now);
    let best = account
        .kits
        .iter()
        .filter(|kit| rules::check_play(account, kit.id, now).is_ok())
        .find(|kit| matchmaking::kit_level(account, kit) == gear)
        .map(|kit| kit.id);
    match best {
        Some(kit_id) => {
            account.active_kit = kit_id;
            true
        }
        None => false,
    }
}

/// Make preset `number` the active one, all or nothing. The kits as they
/// are stay with the preset left (its snapshot); the chosen one is put on
/// them ([`put_on`]). An empty preset chosen starts empty: the three kits
/// emptied and unnamed, their items left in the inventory as they are (a kit names
/// owned items, it holds none), stacks whole (the owner's of 2026-10-23:
/// "empty presets should start empty and not copy items from previous
/// preset"). The active one chosen again changes nothing.
pub fn choose(account: &mut Account, number: u8, now: u64) -> Result<Applied, PresetError> {
    let index = index(number)?;
    settle(account);
    if number == account.active_preset {
        return Ok(Applied { empty: 0 });
    }
    let left = usize::from(account.active_preset - 1);
    let mut changed = account.clone();
    let chosen = account.presets[index].clone().unwrap_or(Preset::EMPTY);
    let applied = put_on(&mut changed, number, &chosen, now)?;
    changed.presets[left] = snapshot(account);
    changed.presets[index] = None;
    changed.active_preset = number;
    *account = changed;
    Ok(applied)
}

/// The active loadout carries skill build `build` from now on (the skills window's build tabs,
/// `skill-loadouts.md`): its kits are held to the new build ([`Account::choose_build`]). Whether
/// it changed. The lobby refuses it during a match, as [`choose`].
pub fn choose_skill_build(account: &mut Account, build: BuildId) -> bool {
    settle(account);
    account.choose_build(build, SkillsTree::shared())
}

/// Skill build `build` is named by `skill`'s icon in the skills window (`skill-loadouts.md`; none:
/// its most-ranked skill's). False: `skill` is no skill of the tree, nothing changed. Nothing a
/// match or a kit carries changes.
pub fn choose_skill_icon(account: &mut Account, build: BuildId, skill: Option<u16>) -> bool {
    if skill.is_some_and(|skill| SkillsTree::shared().skill(skill).is_none()) {
        return false;
    }
    account.skill_builds.set_icon(build, skill);
    true
}

/// Preset `number`'s gear level, the measure of a room's max level
/// ([`matchmaking::gear_level`]): that of the kits it gives (the active
/// one's, the kits now; another's, on a copy of the account with it put
/// on), the highest of those that can play. None: empty, or none of its
/// kits can play.
pub fn level(account: &Account, number: u8, now: u64) -> Option<u8> {
    let preset = preset(account, number).ok()??;
    let mut copy;
    let kits = if number == account.active_preset {
        account
    } else {
        copy = account.clone();
        put_on(&mut copy, number, &preset, now).ok()?;
        &copy
    };
    kits.kits
        .iter()
        .any(|kit| rules::check_play(kits, kit.id, now).is_ok())
        .then(|| matchmaking::gear_level(kits, now))
}

/// The items the presets use, item ids rising, each with its presets (bit
/// `n - 1` for preset n): the active one's, those in the kits; another's,
/// those it would put on now (an item gone is none; a stack used up, the
/// one of its type owned now). The lobby asks before a sale of one of them
/// (the owner's of 2026-10-23); the server sells as ever.
pub fn uses(account: &Account) -> Vec<(u32, u8)> {
    let mut uses: std::collections::BTreeMap<u32, u8> = std::collections::BTreeMap::new();
    for number in 1..=PRESETS as u8 {
        let bit = 1 << (number - 1);
        if number == account.active_preset {
            for held in account
                .kits
                .iter()
                .flat_map(|kit| kit.slots.iter().flatten())
            {
                if account.item(held.item_id).is_some() {
                    *uses.entry(held.item_id).or_default() |= bit;
                }
            }
        } else if let Some(saved) = &account.presets[usize::from(number - 1)] {
            for slot in saved.kits.iter().flatten().flatten() {
                if let Some(item_id) = owned(account, slot) {
                    *uses.entry(item_id).or_default() |= bit;
                }
            }
        }
    }
    uses.into_iter().collect()
}

/// A loadout as another player sees it (`player_gear.md`, "Loadouts"): its number, the build
/// it carries and the skill whose icon names that build ([`super::skill_builds::SkillBuilds::shown_icon`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadoutTab {
    pub number: u8,
    pub build: BuildId,
    pub icon: Option<u16>,
}

/// The loadouts another player may look at: the active one, and each other one that holds
/// something; loadout 1 first.
pub fn tabs(account: &Account) -> Vec<LoadoutTab> {
    (1..=PRESETS as u8)
        .filter(|&number| {
            number == account.active_preset
                || account.presets[usize::from(number - 1)].is_some()
        })
        .map(|number| {
            let build = account.skill_builds.pick(number);
            LoadoutTab {
                number,
                build,
                icon: account.skill_builds.shown_icon(build, SkillsTree::shared()),
            }
        })
        .collect()
}

/// The account as it would be with loadout `number` active, to show another player (its three
/// kits and its build in effect; nothing kept): the active one, the account as it is; another
/// one put on a copy ([`choose`]). None: no such loadout, or one of [`tabs`] not.
pub fn shown(account: &Account, number: u8, now: u64) -> Option<Account> {
    if !tabs(account).iter().any(|tab| tab.number == number) {
        return None;
    }
    let mut copy = account.clone();
    choose(&mut copy, number, now).ok()?;
    Some(copy)
}

/// Every preset's [`level`], preset 1 first.
pub fn levels(account: &Account, now: u64) -> [Option<u8>; PRESETS] {
    std::array::from_fn(|index| level(account, index as u8 + 1, now))
}

/// What a join offers (`presets.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// No popup.
    None,
    /// The room allows more than the kits: `preset` is higher and fits
    /// ("Enter anyway" or "Switch and enter").
    Higher { preset: u8, level: u8 },
    /// The gear is over the room's max level; `preset` fits ("Exit" or
    /// "Switch and enter").
    Fits { preset: u8, level: u8 },
    /// The kit a match would take can not play; `preset`, another one
    /// whose kits can, fits ("Exit" or "Switch and enter").
    Unfit { preset: u8, level: u8 },
}

/// The popup of a join of a room of `max_level` (0: any) with the kits'
/// gear at `gear` and the presets' `levels` ([`levels`]): the preset
/// offered is the one with the highest level the room allows (at most its
/// max level), the lower number of two alike (the owner's of 2026-10-23;
/// one offer keeps the popup simple). A room of any max level offers
/// nothing, unless the kits can not play (`kits_play`,
/// [`rules::kits_can_play`]): then another preset (not `active`) whose
/// kits can, if one fits ([`Offer::Unfit`]); the join is refused without.
pub fn offer(
    gear: u8,
    max_level: u8,
    levels: &[Option<u8>; PRESETS],
    kits_play: bool,
    active: u8,
) -> Offer {
    if kits_play && max_level == 0 {
        return Offer::None;
    }
    let mut best: Option<(u8, u8)> = None;
    for (index, level) in levels.iter().enumerate() {
        let number = index as u8 + 1;
        if !kits_play && number == active {
            continue;
        }
        let Some(level) = level.filter(|&level| max_level == 0 || level <= max_level) else {
            continue;
        };
        if best.is_none_or(|(_, kept)| level > kept) {
            best = Some((number, level));
        }
    }
    if !kits_play {
        return best.map_or(Offer::None, |(preset, level)| Offer::Unfit {
            preset,
            level,
        });
    }
    match best {
        Some((preset, level)) if gear > max_level => Offer::Fits { preset, level },
        Some((preset, level)) if level > gear => Offer::Higher { preset, level },
        _ => Offer::None,
    }
}

#[cfg(test)]
mod tests;
