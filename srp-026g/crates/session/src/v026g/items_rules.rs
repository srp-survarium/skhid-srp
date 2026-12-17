//! What the lobby does to one item: its cosmetics ("upgrades": a
//! camouflage and decals), changing a modification ("reroll"), upgrading it
//! with a donor ("craft"), and what a
//! match and a drop do to it. The data is the game's
//! ([`survarium::v026g::modifications`]); the requests and answers are in
//! `docs/notes/lobby_requests.md` (`46 01`, `02`, `05`..`09`,
//! `47 03`).
//!
//! What the client shows and checks itself (PROVEN, `lobby_menu.swf` and
//! the exe at the addresses the notes give) is kept as it is. The rest is
//! the server's, and where the data does not say, srp's own choice, marked
//! [srp]:
//!
//! - **Cosmetics.** A camouflage goes into slot 3 and a decal into slot 0
//!   or 1 of an item whose config has `camo_available` /
//!   `decal_available` (vests and trousers). The cosmetic stays an item of
//!   the inventory. [srp, the owner's rule of 2026-10-16] **One cosmetic
//!   is worn by any number of items at once**: each item that wears it
//!   holds a record of it (the upgrade's id, its dict id, its value, its
//!   slot), so each has its slot and a decal its own placement (`46 05`
//!   names the item). Putting it on an item leaves it on the others; on
//!   the same item in another slot it moves (the answer's `detach_first`,
//!   which patch 30 of `client-patches` makes take it off that item);
//!   taking it off (`46 02`, which patch 30 makes name the item) takes it
//!   off that item alone. A cosmetic that goes (sold, used up as a donor)
//!   comes off every item ([`drop_gone_upgrades`]). Nothing here is of the
//!   cosmetic's kind: the same holds for any upgrade in any slot.
//!   [srp] Any camouflage fits any such item, but one `items_compatibility`
//!   pairs with weapons or an armour piece: that is theirs alone
//!   ([`survarium::v026g::dictionary::OwnCamouflages`]).
//! - **Scopes** ([`survarium::v026g::scopes`], `docs/notes/weapon_scopes.md`).
//!   [srp, the owner's rule of 2026-10-17] A scope item is bought once and
//!   worn like a cosmetic: by any number of weapons, each holding its own
//!   record, in slot 3 (a weapon's camouflage goes into 2), one scope a weapon
//!   (another replaces it). It goes only on a weapon the modules table
//!   fits it to, with what the weapon holds already
//!   ([`survarium::v026g::weapon_modules::Modules::check`], as a muzzle
//!   device and a grip), and the record holds the scope item's own dict
//!   id: the client builds the weapon with the record's modification
//!   (0x2F15A2), which names the scope to it (`data/srp_scope`). Taking it
//!   off brings the weapon's default optic back (the plain config). The
//!   rest is the cosmetics' rule: off one weapon with `46 02`, off every
//!   weapon when it is sold ([`drop_gone_upgrades`]). Up to release 68 a
//!   record held a variant's dict id, one made for that weapon: an
//!   account's load gives each its scope's own ([`scope_records_to_own_ids`]).
//! - **A weapon's upgrades: the weapon kit** ([`survarium::v026g::weapon_kit`],
//!   `docs/notes/weapon-kit.md`, client patch 68). [srp, the owner's ask of
//!   2026-10-25] A weapon holds up to six, one a logical slot: decals in 0
//!   and 1, its camouflage in 2, its scope in 3, a muzzle device in 4 and a
//!   grip in 5 ([`upgrade_capacity`]); the account keeps them so, and the
//!   client gets them packed into at most three records
//!   (`super::wire::item_descr`). The client never writes a weapon's
//!   records itself: a change of one is answered with the inventory and the
//!   account only (no `83 46 01` or `83 46 02`, whose own copy of the
//!   record could be a fourth, the client's fatal assert).
//! - **Reroll.** The game's: one modification of an item may be changed,
//!   any number of times (`st_modifier_reroll_description`); the first
//!   change picks which (the window locks the others,
//!   `was_rerolled_before`). [srp, the owner's rule of 2026-10-22] Any of
//!   the item's own modifications may be changed, each any number of
//!   times; the one changed last is only marked in the window
//!   (`docs/notes/reroll-keep-old.md`). A change offers
//!   three modifications (fewer when the item has fewer to offer, the
//!   owner 2026-12-04) and the player takes one
//!   (`MessageRerollItem`: the window can not be closed before), or
//!   [srp, the owner's rule of 2026-10-21] keeps the old one: the window's
//!   Cancel button (`docs/notes/reroll-keep-old.md`). [srp, the
//!   owner's rule of 2026-10-22] At any time: the
//!   game's six hours between silver changes are gone, so the item's
//!   `reroll_time` the client is told is 0, and none is kept. The prices
//!   are `reroll.options`' by item level, [srp, the owner's rule of
//!   2026-10-25] the same for every change: no growth with the changes
//!   made (`docs/notes/flat-reroll.md`,
//!   [`Reroll::price`](survarium::v026g::modifications::Reroll::price)).
//!   [the owner, 2026-11-08] Silver only: the game's gold price in silver.
//!   [srp] The payment is taken when they are offered, whatever is
//!   chosen; until the choice the item keeps the old one, and an offer not
//!   answered (the client went away, a restart: it is saved) is kept and
//!   shown again, with nothing more to pay.
//! - **Craft.** The item and a donor: the item with fewer than three
//!   modifications and no fewer than the donor (`MessageCraftItem`). The
//!   price is `craft.options`' by the item's level, [the owner, 2026-11-08]
//!   the game's gold price in silver. [the owner, 2026-11-08: "make it 100%
//!   always"] It always adds a modification (`st_item_craft_success_label`);
//!   the game's chances, one fewer and "nothing happened" are gone. The
//!   donor is used up and the price paid (the answer names it, and the
//!   client drops it).
//!   [LIKELY] The donor is another of the same item: the client's result
//!   window shows the *donor's* dictionary entry as the upgraded item
//!   (0x275B84 → 0x29F770 `dict_id`). [srp, the owner's rule of
//!   2026-10-21] A golden weapon takes its plain weapon, or a golden
//!   weapon of the same plain weapon, as its donor and stays golden (the
//!   lobby shows the item, not the donor); [the owner's rule of
//!   2026-10-22] a plain weapon takes a golden one too, which is used up
//!   ([`golden::may_donate`]).
//!   [srp] The modification gained is rolled as a drop's are.
//! - **Golden weapons** ([`golden`], the owner's rule of 2026-10-21): the
//!   silver bonus is the item's own first modification, given when it is
//!   made ([`Account::add_item`]); it rerolls, crafts and counts for the
//!   rank as any modification.
//! - **Premium armour** ([`golden::armour_bonuses`], the owner's rule of
//!   2026-10-22): the same, with its two premium bonuses (+20 % experience,
//!   +50 % reputation with its faction; +5 % each in 0.26g, the owner's
//!   of 2026-11-08) as its own first modifications;
//!   its plain piece and it are donors for each other as a golden weapon
//!   and its plain weapon are.
//! - **No repair, no wear, no defects** (the owner, 2026-11-08: "we don't
//!   have repair in the game at all"): `47 03` is no request, a match wears
//!   nothing and no item gets a defect, so every item stays whole.
//! - **Drops.** A dropped weapon or armour of rarity `n` has `n`
//!   modifications (the lobby's rank is their count), fewer when the item
//!   takes fewer types.
//! - **No reliability** (the owner, 2026-12-04;
//!   `docs/notes/reliability-removed.md`): the modifications that changed
//!   only wear (items wear nothing since #35) are gone from the data and
//!   every item's mask; an owned one becomes another kind at the load
//!   ([`replace_retired_rolls`]).
//!   Every live item rolls three types or more (`armor.tsv`'s masks); an
//!   upgrade of an item with nothing left to roll is still refused, nothing
//!   taken.

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::drops::Rng;
use survarium::v026g::golden;
use survarium::v026g::item_params::item_params;
use survarium::v026g::lobby::requests::KEEP_OLD_MODIFICATION;
use survarium::v026g::lobby::{Crafted, FULL_CONDITION, limits};
use survarium::v026g::modifications::{self, Bonuses, MAX_RANK, Modifications, RerollChoices};
use survarium::v026g::retired_rolls;
use survarium::v026g::reticles::{Numbers, Reticle, Reticles};
use survarium::v026g::scopes::{SCOPE_CATEGORY, SCOPE_SLOT};
use survarium::v026g::weapon_kit;
use survarium::v026g::weapon_modules::{self, Fitted, Kind, Modules};

use super::account::{Account, Item, Upgrade};

/// Why an item action is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemError {
    /// A cosmetic can not go on, come off or be placed; why, for the log.
    Upgrade(&'static str),
    /// A muzzle device or a grip the weapon takes, but not with what it
    /// holds (the P90's own-thread devices and its grips): its own text, so
    /// the lobby says why.
    Unfit,
    /// A modification can not be changed or chosen; why, for the log.
    Reroll(&'static str),
    NotEnoughMoney,
}

impl ItemError {
    /// The game's own text for the refusal: a key of its localization.
    pub fn text_key(&self) -> &'static str {
        match self {
            Self::Upgrade(_) => "st_cannot_upgrade_item",
            Self::Unfit => "st_srp_attach_unfit",
            Self::Reroll(_) => "st_cannot_select_rerolled_modification",
            Self::NotEnoughMoney => "st_not_enougth_money",
        }
    }
}

impl std::fmt::Display for ItemError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?} ({})", self.text_key())
    }
}

impl std::error::Error for ItemError {}

// ------------------------------------------------------------ the item

/// The item's own modifications (not its defects, not its defaults).
pub fn own_modifications(item: &Item) -> Vec<u32> {
    item.modifications
        .iter()
        .filter(|&&(_, state)| !state)
        .map(|&(id, _)| id)
        .collect()
}

/// The rank the lobby shows: how many modifications of its own it has.
pub fn rank(item: &Item) -> usize {
    item.modifications
        .iter()
        .filter(|&&(_, state)| !state)
        .count()
}

/// Takes off every upgrade whose cosmetic, scope, muzzle device or grip
/// the inventory lacks (`Account::sync_kits` calls it after each change of
/// the inventory): an upgrade comes off when its record names no item of
/// the inventory, or does not hold that item's dict id (a record holds its
/// upgrade item's own). Returns the ids of the items that lost one.
pub fn drop_gone_upgrades(inventory: &mut [Item]) -> Vec<u32> {
    let mut stripped = Vec::new();
    if inventory.iter().all(|item| item.upgrades.is_empty()) {
        return stripped;
    }
    let owned: Vec<(u32, u16)> = inventory
        .iter()
        .map(|item| (item.item_id, item.dict_id))
        .collect();
    for item in inventory.iter_mut() {
        let before = item.upgrades.len();
        let host = item.item_id;
        item.upgrades.retain(|upgrade| {
            upgrade.id != host
                && owned
                    .iter()
                    .any(|&(id, dict_id)| id == upgrade.id && upgrade.a == u32::from(dict_id))
        });
        if item.upgrades.len() != before {
            stripped.push(host);
        }
    }
    stripped
}

/// Gives every scope's record its scope item's own dict id: the migration
/// of accounts saved up to release 68, whose records held a variant's dict
/// id (`{scope item id, variant dict id, 0, 3}`,
/// `survarium::v026g::scopes::released`). A record names the owned scope
/// item, so no table of the retired variants is needed. Run once at an
/// account's load, before its repairs (`GameAccounts::with_repository`):
/// they then keep the record where the modules table fits the scope to the
/// weapon and take it off where it does not; the player owns the scope
/// either way. Armour's slot 3 holds a camouflage (no scope item):
/// untouched. Returns how many records it rewrote.
pub fn scope_records_to_own_ids(account: &mut Account) -> usize {
    let dictionary = Dictionary::shared();
    let scopes: Vec<(u32, u16)> = account
        .inventory
        .iter()
        .filter(|item| {
            dictionary
                .item(item.dict_id)
                .is_some_and(|entry| entry.category == SCOPE_CATEGORY)
        })
        .map(|item| (item.item_id, item.dict_id))
        .collect();
    let mut rewritten = 0;
    let records = account
        .inventory
        .iter_mut()
        .flat_map(|item| item.upgrades.iter_mut())
        .filter(|record| record.param == SCOPE_SLOT);
    for record in records {
        let own = scopes.iter().find(|&&(id, _)| id == record.id);
        if let Some(&(_, dict_id)) = own
            && record.a != u32::from(dict_id)
        {
            record.a = dict_id.into();
            rewritten += 1;
        }
    }
    rewritten
}

/// An owned item [`retired_items_to_plain`] made its plain item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadePlain {
    pub item_id: u32,
    pub old: u16,
    pub new: u16,
}

/// A retired copy's look [`retired_items_to_plain`] gave an account: the
/// camouflage item (one it owned already, or a new one) and the items it
/// put it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookGiven {
    pub item_id: u32,
    pub dict_id: u16,
    /// The account owned it already: none was added.
    pub owned: bool,
    /// The items made plain that wear it now: those whose camouflage slot
    /// was empty. None: it is in the inventory.
    pub worn_by: Vec<u32>,
}

/// What [`retired_items_to_plain`] did to an account.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Retirement {
    pub made: Vec<MadePlain>,
    pub looks: Vec<LookGiven>,
}

impl Retirement {
    pub fn is_empty(&self) -> bool {
        self.made.is_empty()
    }
}

/// Makes each owned item of a copy no longer in the game its plain item
/// (`survarium`'s `Item::retired_for`, the data's `srp_retired`; the
/// owner, 2026-12-04 and 2026-12-06): the item keeps its id, its
/// modifications (a copy's bonuses among them), its upgrades (camouflage,
/// decals, modules), its reroll and its kits' slots, which hold item ids; a
/// preset's slot, which holds the dict id too, takes the plain one. An
/// account that owned the copy and its plain item has two of the plain item.
/// A copy with a look (the plain item's own camouflage that looks as the
/// copy did) gives it once: the account's own one, else a new one, put on
/// each item it made plain whose camouflage slot is empty
/// ([`attach_upgrade`]), else left in the inventory. Run at each load,
/// before the other migrations and the repairs
/// (`GameAccounts::with_repository`), which take off what the plain item
/// does not fit. A plain item is never retired (the dictionary refuses a
/// `srp_like` that names a copy), so a second run changes nothing.
pub fn retired_items_to_plain(account: &mut Account) -> Retirement {
    retired_items_to_plain_with(account, Dictionary::shared())
}

/// [`retired_items_to_plain`] by `dictionary`.
pub fn retired_items_to_plain_with(account: &mut Account, dictionary: &Dictionary) -> Retirement {
    let retired = |dict_id: u16| dictionary.item(dict_id).and_then(|item| item.retired_for);
    let mut made = Vec::new();
    // Each look, with the items made plain that bring it, in order.
    let mut looks: Vec<(u16, Vec<u32>)> = Vec::new();
    for item in &mut account.inventory {
        let Some(retirement) = retired(item.dict_id) else {
            continue;
        };
        made.push(MadePlain { item_id: item.item_id, old: item.dict_id, new: retirement.plain });
        item.dict_id = retirement.plain;
        if let Some(look) = retirement.look {
            match looks.iter_mut().find(|(given, _)| *given == look) {
                Some((_, hosts)) => hosts.push(item.item_id),
                None => looks.push((look, vec![item.item_id])),
            }
        }
    }
    let slots = account
        .presets
        .iter_mut()
        .flatten()
        .flat_map(|preset| preset.kits.iter_mut().flatten().flatten());
    for slot in slots {
        if let Some(retirement) = retired(slot.dict_id) {
            slot.dict_id = retirement.plain;
        }
    }
    let looks = looks
        .into_iter()
        .map(|(look, hosts)| give_look(account, look, &hosts))
        .collect();
    Retirement { made, looks }
}

/// Gives `account` the parts of each form of its own it holds without them ([`PartSet::own`]: the
/// PPSh's Drum, bought as a gun before its drum was a part), one of each, so the repairs
/// (`Account::sync_kits`, which takes an unowned part off its wearers) leave the form as it is.
/// Run at each load, before the repairs (`GameAccounts::with_repository`); an account owning the
/// parts gets none, so a second run changes nothing. Returns each part given, its dict id and item.
///
/// [`PartSet::own`]: survarium::v026g::dictionary::PartSet::own
pub fn own_forms_parts(account: &mut Account) -> Vec<(u16, u32)> {
    let dictionary = Dictionary::shared();
    let held: Vec<u16> = account.inventory.iter().map(|item| item.dict_id).collect();
    let mut given = Vec::new();
    for dict_id in held {
        let Some(set) = dictionary.part_set(dict_id).filter(|set| set.is_own(dict_id)) else {
            continue;
        };
        for (_, part) in set.parts(dict_id) {
            if !account.inventory.iter().any(|item| item.dict_id == part) {
                given.push((part, account.add_item(part, FULL_CONDITION)));
            }
        }
    }
    given
}

/// Gives `account` the camouflage `look` (its own one, else a new one) and
/// puts it on each of `hosts` whose camouflage slot is empty: one
/// camouflage on any number of items, as any cosmetic.
fn give_look(account: &mut Account, look: u16, hosts: &[u32]) -> LookGiven {
    let owned = account.inventory.iter().find(|item| item.dict_id == look).map(|item| item.item_id);
    let item_id = owned.unwrap_or_else(|| account.add_item(look, FULL_CONDITION));
    let worn_by = hosts
        .iter()
        .copied()
        .filter(|&host| wear_camouflage(account, host, item_id))
        .collect();
    LookGiven { item_id, dict_id: look, owned: owned.is_some(), worn_by }
}

/// Puts the camouflage `camouflage` (an item of the account) on the item
/// `host` if its camouflage slot (a weapon's or any other item's,
/// [`modifications::camo_slot`]) is empty: whether it wears it now.
pub fn wear_camouflage(account: &mut Account, host: u32, camouflage: u32) -> bool {
    let Some(item) = account.item(host) else {
        return false;
    };
    let slot = modifications::camo_slot(item_params(item.dict_id).map_or("", |params| params.kind));
    let bare = item.upgrades.iter().all(|held| held.param != slot);
    bare && attach_upgrade(account, host, camouflage, slot).is_ok()
}

/// An own modification [`replace_retired_rolls`] replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Replaced {
    pub item_id: u32,
    pub old: u32,
    /// What the item holds in its place; `None`: nothing, the item had no
    /// kind left for a removed kind's bonus.
    pub new: Option<u32>,
}

/// Replaces each own modification of an owned item the data no longer rolls
/// for it ([`retired_rolls::replacement`]): a removed grade by its kept row
/// ([`retired_rolls::REMOVED`]), then a rolled one of a type its mask no
/// longer takes by the same grade of the type
/// [`retired_rolls::REPLACEMENTS`] names, wherever the item names it: its own
/// modifications, the one changed last and a waiting change's offer. Then
/// one of a kind the data no longer has ([`retired_rolls::REMOVED_KINDS`],
/// reliability) by [`replace_removed_kinds`]. Its defaults, its defects and
/// every other modification stay. Run at each load, before the repairs
/// (`GameAccounts::with_repository`), which drop an id the data lacks; an
/// item it changed holds only rows of types it rolls, so a second run
/// changes nothing. Returns each own modification replaced; an id in no row
/// and not removed, or a type with no replacement, is an error naming the
/// item (its id), and srp does not start.
pub fn replace_retired_rolls(
    account: &mut Account,
) -> Result<Vec<Replaced>, (u32, retired_rolls::Unreplaced)> {
    let table = Modifications::shared();
    let mut replaced = Vec::new();
    for item in &mut account.inventory {
        let takes = modifications::item_mods(item.dict_id).map_or(0, |mods| mods.modifications);
        let item_id = item.item_id;
        let swap = |id: &mut u32| -> Result<Option<u32>, (u32, retired_rolls::Unreplaced)> {
            if retired_rolls::of_removed_kind(*id) {
                return Ok(None);
            }
            let new = retired_rolls::replacement(table, takes, *id).map_err(|why| (item_id, why))?;
            let old = *id;
            *id = new.unwrap_or(old);
            Ok(new.map(|_| old))
        };
        for (id, _) in item.modifications.iter_mut().filter(|(_, defect)| !defect) {
            if let Some(old) = swap(id)? {
                replaced.push(Replaced { item_id, old, new: Some(*id) });
            }
        }
        if item.reroll.modification != 0 {
            swap(&mut item.reroll.modification)?;
        }
        if let Some((replaced_id, choices)) = &mut item.reroll.offer {
            swap(replaced_id)?;
            // Two removed grades become one kept row: offered once.
            let mut ids = Vec::new();
            for &choice in choices.ids() {
                let mut id = choice;
                swap(&mut id)?;
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            *choices = RerollChoices::new(&ids).expect("as many as before or fewer, none twice");
        }
        replaced.extend(replace_removed_kinds(table, item, takes));
    }
    Ok(replaced)
}

/// The item's own modifications of a kind the data no longer has
/// ([`retired_rolls::REMOVED_KINDS`]: reliability), each in turn: it becomes
/// the lowest grade of a kind the item rolls and holds none of (by its other
/// own modifications as they are then, and its defaults), the kind drawn by
/// an [`Rng`] seeded with the item's id, so that each load draws the same
/// ([`retired_rolls::in_place_of_removed_kind`]); with no such kind it goes,
/// and the item has one fewer. So the item never holds two of a kind. The
/// one changed last follows it. A waiting change of an item that held or was
/// offered one keeps the choices that still fit in the replaced one's place
/// (an offer of fewer); with none left, or when the one it replaces was
/// itself of a removed kind, it is drawn again (paid for, as before) for the
/// modification it replaces, as [`Modifications::reroll_choices`] draws one;
/// with nothing to offer, or for a modification the item no longer holds, it
/// ends, and the item keeps what it has. Returns each own modification
/// replaced.
fn replace_removed_kinds(table: &Modifications, item: &mut Item, takes: u64) -> Vec<Replaced> {
    let named = item.modifications.iter().any(|&(id, _)| retired_rolls::of_removed_kind(id))
        || retired_rolls::of_removed_kind(item.reroll.modification)
        || item.reroll.offer.is_some_and(|(replaced, choices)| {
            std::iter::once(replaced)
                .chain(choices.ids().iter().copied())
                .any(retired_rolls::of_removed_kind)
        });
    if !named {
        return Vec::new();
    }
    let item_id = item.item_id;
    let mut rng = Rng::new(u64::from(item_id).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let defaults = item_params(item.dict_id).map_or(&[][..], |params| params.default_modifications);
    let kinds = |ids: &mut dyn Iterator<Item = u32>| {
        ids.filter_map(|id| table.modification(id))
            .fold(0_u64, |mask, row| mask | 1 << row.kind)
    };
    let mut replaced = Vec::new();
    let mut at = 0;
    while at < item.modifications.len() {
        let (old, defect) = item.modifications[at];
        if defect || !retired_rolls::of_removed_kind(old) {
            at += 1;
            continue;
        }
        let mut others = item
            .modifications
            .iter()
            .enumerate()
            .filter(|&(index, &(_, defect))| index != at && !defect)
            .map(|(_, &(id, _))| id)
            .chain(defaults.iter().copied());
        let taken = kinds(&mut others);
        let new = retired_rolls::in_place_of_removed_kind(table, takes, taken, &mut rng);
        match new {
            Some(new) => {
                item.modifications[at].0 = new;
                at += 1;
            }
            None => {
                item.modifications.remove(at);
            }
        }
        if item.reroll.modification == old {
            item.reroll.modification = new.unwrap_or(0);
        }
        replaced.push(Replaced { item_id, old, new });
    }
    if retired_rolls::of_removed_kind(item.reroll.modification) {
        item.reroll.modification = 0;
    }
    if let Some((before, choices)) = item.reroll.offer {
        // The offer's own replaced one followed the item's above only if it
        // was the one changed last; take it by the replacement list.
        let modification = replaced
            .iter()
            .find(|change| change.old == before)
            .map_or(Some(before), |change| change.new);
        let held = own_modifications(item);
        item.reroll.offer = modification
            .filter(|modification| held.contains(modification))
            .and_then(|modification| {
                // The same one being changed keeps the choices that still fit
                // in its place (none of a removed kind, none of a kind the
                // item now holds); with none left it is drawn again.
                let others: Vec<u32> =
                    held.iter().copied().filter(|&id| id != modification).collect();
                let kept: Vec<u32> = choices
                    .ids()
                    .iter()
                    .copied()
                    .filter(|&choice| {
                        modification == before && table.fits(item.dict_id, &others, choice)
                    })
                    .collect();
                RerollChoices::new(&kept)
                    .or_else(|| table.reroll_choices(item.dict_id, &held, modification, &mut rng))
                    .map(|choices| (modification, choices))
            });
    }
    replaced
}

/// The upgrade records of `before` that `after` (the same account,
/// repaired) no longer has, each as `(host item id, record, why)`: for the
/// log of a load ([`super::GameAccounts::with_repository`]).
pub fn upgrades_taken_off(before: &Account, after: &Account) -> Vec<(u32, Upgrade, &'static str)> {
    let dictionary = Dictionary::shared();
    let mut gone = Vec::new();
    for item in &before.inventory {
        let kept = after.item(item.item_id).map(|kept| &kept.upgrades);
        for record in &item.upgrades {
            if kept.is_some_and(|kept| kept.contains(record)) {
                continue;
            }
            let known = u16::try_from(record.a)
                .ok()
                .is_some_and(|dict_id| dictionary.item(dict_id).is_some());
            let why = if !known {
                "its dict id is no longer in the game data"
            } else if after.item(record.id).is_none() {
                "its upgrade item is gone"
            } else {
                "it does not fit the item (a pair the modules table does not have, or another slot)"
            };
            gone.push((item.item_id, *record, why));
        }
    }
    gone
}

/// Makes a loaded item one the client can be sent: no modification or
/// defect its tables lack (it reads the row it did not find), no more of
/// its own than three, no offer of what it lacks, and upgrades that are in
/// a slot of their kind, one a slot; by the game data's modules table
/// ([`make_safe_with`]).
pub fn make_safe(item: &mut Item) {
    make_safe_with(item, Modules::shared());
}

/// [`make_safe`] with `modules`: a scope's, a muzzle device's or a grip's
/// record must be one the item takes, in its kind's slot
/// ([`modifications::upgrade_slots_with`]).
pub fn make_safe_with(item: &mut Item, modules: &Modules) {
    let table = Modifications::shared();
    item.modifications
        .retain(|&(id, state)| table.is_known(id, state));
    let mut seen: Vec<(u32, bool)> = Vec::new();
    item.modifications.retain(|entry| {
        let fresh = !seen.contains(entry);
        seen.push(*entry);
        fresh
    });
    let mut own = 0;
    item.modifications.retain(|&(_, state)| {
        own += usize::from(!state);
        state || own <= MAX_RANK
    });
    let held = own_modifications(item);
    if let Some((replaced, choices)) = item.reroll.offer {
        let good = held.contains(&replaced)
            && choices.ids().iter().all(|&choice| table.is_known(choice, false));
        if !good {
            item.reroll.offer = None;
        }
    }
    if item.reroll.modification != 0 && !held.contains(&item.reroll.modification) {
        item.reroll.modification = 0;
    }
    let host = item.dict_id;
    let mut slots: Vec<u8> = Vec::new();
    item.upgrades.retain(|upgrade| {
        let dict_id = u16::try_from(upgrade.a).unwrap_or(0);
        let fits = modifications::upgrade_slots_with(modules, host, dict_id)
            .contains(&upgrade.param)
            && !slots.contains(&upgrade.param);
        slots.push(upgrade.param);
        fits
    });
    // A muzzle device and a grip that each go on but not together (a table
    // of another pack version): the grip comes off, then the device if the
    // weapon still refuses it.
    // A second sight whose value is no side comes off; then, as for those,
    // the second sight first.
    let second = weapon_modules::slot_of(Kind::SecondSight);
    item.upgrades.retain(|upgrade| upgrade.param != second || weapon_modules::side_of(upgrade.value).is_some());
    for kind in [Kind::SecondSight, Kind::Grip, Kind::Muzzle] {
        if modules.check(host, fitted_modules(modules, host, &item.upgrades)).is_ok() {
            break;
        }
        let slot = weapon_modules::slot_of(kind);
        item.upgrades.retain(|upgrade| upgrade.param != slot);
    }
}

/// An item of `dict_id` is a weapon (`wpn_*`): its upgrades are the
/// weapon kit's ([`upgrade_capacity`], [`survarium::v026g::weapon_kit`]).
pub fn is_weapon(dict_id: u16) -> bool {
    item_params(dict_id).is_some_and(|params| modifications::is_weapon_kind(params.kind))
}

/// The upgrades an item of `dict_id` may hold: a weapon's seven logical
/// slots, which go to the client packed into three records
/// ([`survarium::v026g::weapon_kit::pack`]); any other item's three
/// records ([`limits::UPGRADES`], the client's).
pub fn upgrade_capacity(dict_id: u16) -> usize {
    if is_weapon(dict_id) {
        weapon_kit::WEAPON_SLOTS.len()
    } else {
        limits::UPGRADES
    }
}

/// The kits wearing `item_id` show another item: new revisions.
fn bump_kits_wearing(account: &mut Account, item_id: u32) {
    for kit in &mut account.kits {
        if kit.slot_of(item_id).is_some() {
            kit.revision = kit.revision.wrapping_add(1);
        }
    }
}

fn is_gear(item: &Item) -> bool {
    !Dictionary::shared().is_stack(item.dict_id)
        && modifications::item_mods(item.dict_id).is_some_and(|mods| mods.modifications != 0)
}

pub fn item_level(dict_id: u16) -> u8 {
    item_params(dict_id).map_or(0, |params| params.item_level)
}

// ----------------------------------------------------------- cosmetics

/// What `83 46 01` carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attached {
    pub host_item_id: u32,
    pub upgrade_item_id: u32,
    pub slot: u8,
    pub value: u64,
    /// The cosmetic was on the host in another slot and came off it
    /// first (the answer's `detach_first`: patch 30 takes it off the host,
    /// the stock client off the first item holding it).
    pub detach_first: bool,
}

/// `46 01 <kit> <host> <upgrade> <slot> <u64 0>`: put a camouflage, a
/// decal, a scope, a muzzle device or a grip on an item, by the game data's
/// modules table ([`attach_upgrade_with`]).
pub fn attach_upgrade(
    account: &mut Account,
    host_item_id: u32,
    upgrade_item_id: u32,
    slot: u8,
) -> Result<Attached, ItemError> {
    attach_upgrade_with(
        account,
        Modules::shared(),
        host_item_id,
        upgrade_item_id,
        slot,
    )
}

/// What a weapon holds as its scope, its muzzle device, its grip and its
/// second sight, by its records: each one in a module's slot whose dict id
/// the weapon takes as that slot's kind ([`Modules::takes`]); a second
/// sight's side is its record's value (one that is no side: none).
fn fitted_modules(modules: &Modules, host_dict_id: u16, upgrades: &[Upgrade]) -> Fitted {
    let mut fitted = Fitted::default();
    for held in upgrades {
        let Ok(module) = u16::try_from(held.a) else {
            continue;
        };
        let Some(kind) = weapon_modules::kind_of_slot(held.param) else { continue };
        if !modules.takes(host_dict_id, module, kind) {
            continue;
        }
        fitted = match kind {
            Kind::SecondSight => match weapon_modules::side_of(held.value) {
                Some(side) => fitted.with(kind, Some(module)).on_side(side),
                None => fitted,
            },
            _ => fitted.with(kind, Some(module)),
        };
    }
    fitted
}

/// [`attach_upgrade`] with `modules`. What was in the slot comes off the
/// item; the upgrade stays on every other item wearing it. On the item
/// already in that slot it stays as it is (its value too); in another slot
/// of it, it moves, its value (a decal's place) with it. The record holds
/// the upgrade item's own dict id. A scope, a muzzle device or a grip goes
/// on only if the weapon may hold it with what it holds already
/// ([`Modules::check`], the gun's own rules: the game would draw nothing of
/// a refused fit).
pub fn attach_upgrade_with(
    account: &mut Account,
    modules: &Modules,
    host_item_id: u32,
    upgrade_item_id: u32,
    slot: u8,
) -> Result<Attached, ItemError> {
    if host_item_id == upgrade_item_id {
        return Err(ItemError::Upgrade("an item on itself"));
    }
    let host = account
        .item(host_item_id)
        .ok_or(ItemError::Upgrade("no such item"))?;
    let upgrade = account
        .item(upgrade_item_id)
        .ok_or(ItemError::Upgrade("no such cosmetic"))?;
    let upgrade_dict = upgrade.dict_id;
    if let Some(fit) = Dictionary::shared().part_fit(host.dict_id, upgrade_dict) {
        if slot != fit.slot as u8 {
            return Err(ItemError::Upgrade("the part does not fit this slot"));
        }
        if !form_holds(modules, host.dict_id, fit.on, &host.upgrades) {
            return Err(ItemError::Unfit);
        }
        fit_body(account, host_item_id, fit.on);
        return Ok(Attached { host_item_id, upgrade_item_id, slot, value: 0, detach_first: false });
    }
    if !modifications::upgrade_slots_with(modules, host.dict_id, upgrade_dict).contains(&slot) {
        return Err(ItemError::Upgrade("it does not go into that slot"));
    }
    // A module of the weapon (the slot is its kind's, checked above): the
    // whole of what the weapon would hold, by the gun's rules. A second
    // sight goes on at the side it had there, else the left.
    if let Some(kind) = weapon_modules::kind_of_slot(slot).filter(|&kind| modules.takes(host.dict_id, upgrade_dict, kind)) {
        let others: Vec<Upgrade> = host.upgrades.iter().filter(|held| held.id != upgrade_item_id).copied().collect();
        let fitted = fitted_modules(modules, host.dict_id, &others).with(kind, Some(upgrade_dict));
        if modules.check(host.dict_id, fitted).is_err() {
            return Err(ItemError::Unfit);
        }
    }
    // What the host keeps: all but what is in the slot and the cosmetic
    // itself (moved from another slot).
    let kept = host
        .upgrades
        .iter()
        .filter(|held| held.param != slot && held.id != upgrade_item_id)
        .count();
    if kept >= upgrade_capacity(host.dict_id) {
        return Err(ItemError::Upgrade("the item holds no more"));
    }
    let host = account
        .item_mut(host_item_id)
        .expect("the host was found above");
    if let Some(held) = host.upgrades.iter().find(|held| {
        held.id == upgrade_item_id && held.param == slot && held.a == u32::from(upgrade_dict)
    }) {
        return Ok(Attached {
            host_item_id,
            upgrade_item_id,
            slot,
            value: held.value,
            detach_first: false,
        });
    }
    // Moved from another slot of the host: its place goes with it (the
    // answer carries it, and the client's record takes it from there).
    let value = host
        .upgrades
        .iter()
        .find(|held| held.id == upgrade_item_id && held.a == u32::from(upgrade_dict))
        .map_or(0, |held| held.value);
    let before = host.upgrades.len();
    host.upgrades.retain(|held| held.id != upgrade_item_id);
    let detach_first = host.upgrades.len() != before;
    host.upgrades.retain(|held| held.param != slot);
    host.upgrades.push(Upgrade {
        id: upgrade_item_id,
        a: upgrade_dict.into(),
        value,
        param: slot,
    });
    // Only the host shows another cosmetic: every kit wearing it, the
    // alternate kits sharing it too.
    bump_kits_wearing(account, host_item_id);
    Ok(Attached {
        host_item_id,
        upgrade_item_id,
        slot,
        value,
        detach_first,
    })
}

/// Whether the form `form` holds what the gun `now` holds: every cosmetic and module in the slot
/// it has (the Drum's own paint only with the drum on) and the modules by the gun's rules (the
/// AKMSU's Zenit B-11 forend takes the place of its optics' mount). A part goes on or off only so;
/// the lobby shows each case before it is asked (`weapon_modules::lobby_part_excludes`).
fn form_holds(modules: &Modules, now: u16, form: u16, upgrades: &[Upgrade]) -> bool {
    let kept = |held: &Upgrade| {
        u16::try_from(held.a).is_ok_and(|dict| {
            !modifications::upgrade_slots_with(modules, now, dict).contains(&held.param)
                || modifications::upgrade_slots_with(modules, form, dict).contains(&held.param)
        })
    };
    upgrades.iter().all(kept) && modules.check(form, fitted_modules(modules, form, upgrades)).is_ok()
}

/// Update the same inventory item in every kit that wears it. The active
/// model identifies its fitted parts even after a profile reload.
fn fit_body(account: &mut Account, host: u32, target: u16) {
    let item = account.item_mut(host).expect("the host was found above");
    if item.dict_id != target {
        item.dict_id = target;
        bump_kits_wearing(account, host);
    }
}

/// What `46 02` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detached {
    /// The cosmetic came off the host (the answer is `83 46 02`).
    Off,
    /// The cosmetic is no item of the inventory any more: Flash's
    /// `on_item_sold` sends `46 02` for a worn camouflage after it went
    /// (sold, used up as a donor), when it came off every item already.
    /// Nothing changes; it is off (the lobby answers `83 46 02`, which the
    /// client takes for an item it no longer has without a change).
    Gone,
}

/// `46 02 <kit> <upgrade> <host>`: take a cosmetic off one item; any
/// other item wearing it keeps it. A host of 0 is a client without patch
/// 30, which names no item (`46 02 <kit> <upgrade>`) and on the answer
/// takes the upgrade off the first item of its inventory that holds it
/// (0x275220, find_if 0x277CF0); the server takes it off that same item, the
/// first of the account's inventory (the order the inventory is sent in).
/// With the upgrade on several items that may not be the item the window
/// showed; client and server still agree.
///
/// On a weapon a cosmetic its kit names (the camouflage beside a scope) is
/// known to the client by its dict id alone: the window shows the
/// inventory's item of that dict id with the lowest item id
/// (`docs/notes/weapon-kit.md`). With two items of one camouflage that may
/// be another item than the one the weapon holds, so on a weapon an item
/// it does not hold takes off the one of the same dict id it does.
pub fn detach_upgrade(
    account: &mut Account,
    host_item_id: u32,
    upgrade_item_id: u32,
) -> Result<Detached, ItemError> {
    let Some(part) = account.item(upgrade_item_id) else { return Ok(Detached::Gone) };
    if let Some(host) = account.item(host_item_id)
        && let Some(fit) = Dictionary::shared().part_fit(host.dict_id, part.dict_id)
    {
        if !form_holds(Modules::shared(), host.dict_id, fit.off, &host.upgrades) {
            return Err(ItemError::Unfit);
        }
        fit_body(account, host_item_id, fit.off);
        return Ok(Detached::Off);
    }
    let host_item_id = if host_item_id == 0 {
        account
            .inventory
            .iter()
            .find(|item| item.upgrades.iter().any(|held| held.id == upgrade_item_id))
            .map_or(0, |item| item.item_id)
    } else {
        host_item_id
    };
    let dict_id = account
        .item(upgrade_item_id)
        .map(|item| u32::from(item.dict_id));
    let host = account
        .item_mut(host_item_id)
        .ok_or(ItemError::Upgrade("the cosmetic is not on that item"))?;
    let held_id = if host.upgrades.iter().any(|held| held.id == upgrade_item_id) {
        Some(upgrade_item_id)
    } else if is_weapon(host.dict_id) {
        // a weapon's kit names this cosmetic by its dict id: the one of it
        host.upgrades
            .iter()
            .find(|held| Some(held.a) == dict_id)
            .map(|held| held.id)
    } else {
        None
    }
    .ok_or(ItemError::Upgrade("the cosmetic is not on that item"))?;
    host.upgrades.retain(|held| held.id != held_id);
    bump_kits_wearing(account, host_item_id);
    Ok(Detached::Off)
}

/// What a `46 05` did ([`place_upgrade`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placed {
    /// A cosmetic's value on its host (the decal editor's place, a second sight's side). `weapon`
    /// when the host is a weapon: the client's copy is the inventory's, and its lobby shows the
    /// weapon with the new value only when it is sent the account (patch 47 bakes the decal when
    /// the weapon is built).
    Upgrade { weapon: bool },
    /// A scope item's reticle ([`super::reticles`]): the client sees it in the account's `A9`.
    Reticle,
}

/// A `46 05 <kit> <host> <upgrade> <u64>` parsed against the account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// srp's: the host is the upgrade, a scope item with reticle lists, and the value a
    /// reticle its lists hold (`reticles::Numbers::of_value`).
    SetReticle { item_id: u32, reticle: Reticle },
    /// The decal editor's (and patch 207's second sight's side): a value for a cosmetic on an
    /// item.
    Value { host_item_id: u32, upgrade_item_id: u32, value: u64 },
}

/// The request's meaning. An item is never its own cosmetic, so a host that is the upgrade is
/// a reticle or nothing.
fn placement(
    account: &Account,
    reticles: &Reticles,
    host_item_id: u32,
    upgrade_item_id: u32,
    value: u64,
) -> Result<Placement, ItemError> {
    if host_item_id != upgrade_item_id {
        return Ok(Placement::Value {
            host_item_id,
            upgrade_item_id,
            value,
        });
    }
    let item = account
        .item(host_item_id)
        .ok_or(ItemError::Upgrade("a reticle for an item the account lacks"))?;
    let lists = reticles
        .of(item.dict_id)
        .ok_or(ItemError::Upgrade("a reticle for an item with no reticle lists"))?;
    let reticle = Numbers::of_value(value)
        .and_then(|numbers| lists.reticle(numbers))
        .ok_or(ItemError::Upgrade("a reticle its scope's lists do not hold"))?;
    Ok(Placement::SetReticle {
        item_id: host_item_id,
        reticle,
    })
}

/// `46 05 <kit> <host> <upgrade> <u64>`: the decal editor's value for a
/// cosmetic on an item (the client has written it into its own copy, and
/// expects no answer; each item wearing the cosmetic has its own), or srp's
/// reticle of a scope item (host and upgrade the scope item).
pub fn place_upgrade(
    account: &mut Account,
    host_item_id: u32,
    upgrade_item_id: u32,
    value: u64,
) -> Result<Placed, ItemError> {
    place_upgrade_with(
        account,
        Modules::shared(),
        Reticles::shared(),
        host_item_id,
        upgrade_item_id,
        value,
    )
}

/// [`place_upgrade`] with `modules` and `reticles`. A weapon's second sight's value is its
/// side (0 left, 1 right): another value is refused, and so is a side the
/// weapon cannot hold it on with what it holds ([`Modules::check`]). A reticle is refused unless
/// the item is a scope item of the account with lists that hold it.
pub fn place_upgrade_with(
    account: &mut Account,
    modules: &Modules,
    reticles: &Reticles,
    host_item_id: u32,
    upgrade_item_id: u32,
    value: u64,
) -> Result<Placed, ItemError> {
    match placement(account, reticles, host_item_id, upgrade_item_id, value)? {
        Placement::SetReticle { item_id, reticle } => {
            account.reticles.choose(item_id, reticle);
            Ok(Placed::Reticle)
        }
        Placement::Value {
            host_item_id,
            upgrade_item_id,
            value,
        } => place_value(account, modules, host_item_id, upgrade_item_id, value),
    }
}

/// A cosmetic's value on its host.
fn place_value(
    account: &mut Account,
    modules: &Modules,
    host_item_id: u32,
    upgrade_item_id: u32,
    value: u64,
) -> Result<Placed, ItemError> {
    if let Some(host) = account.item(host_item_id)
        && is_weapon(host.dict_id)
        && host.upgrades.iter().any(|held| held.id == upgrade_item_id && held.param == weapon_modules::slot_of(Kind::SecondSight))
    {
        let side = weapon_modules::side_of(value).ok_or(ItemError::Upgrade("a second sight's side is 0 or 1"))?;
        let fitted = fitted_modules(modules, host.dict_id, &host.upgrades).on_side(side);
        if modules.check(host.dict_id, fitted).is_err() {
            return Err(ItemError::Unfit);
        }
    }
    let held = account
        .item_mut(host_item_id)
        .and_then(|host| {
            host.upgrades
                .iter_mut()
                .find(|held| held.id == upgrade_item_id)
        })
        .ok_or(ItemError::Upgrade("the cosmetic is not on that item"))?;
    held.value = value;
    bump_kits_wearing(account, host_item_id);
    let weapon = account
        .item(host_item_id)
        .is_some_and(|host| is_weapon(host.dict_id));
    Ok(Placed::Upgrade { weapon })
}

// -------------------------------------------------------------- reroll

/// What the reroll window of an item shows (`83 46 06`, and the tail of
/// `83 46 08`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RerollWindow {
    pub item_id: u32,
    /// What the next change costs, in silver.
    pub cost: u32,
    /// Once a modification was changed: the id of the one changed last
    /// (the window marks it; any may be changed) and the seconds until
    /// silver pays again, always 0 now.
    pub changed: Option<(u32, u32)>,
    /// A paid change that waits for its choice (`83 46 07` again).
    pub offer: Option<RerollChoices>,
}

fn window_of(item: &Item) -> RerollWindow {
    let reroll = &Modifications::shared().reroll;
    let level = item_level(item.dict_id);
    RerollWindow {
        item_id: item.item_id,
        cost: reroll.price(level),
        changed: (item.reroll.modification != 0).then_some((item.reroll.modification, 0)),
        offer: item.reroll.offer.map(|(_, choices)| choices),
    }
}

/// `46 06 <item>`: the reroll window was opened.
pub fn reroll_window(account: &Account, item_id: u32) -> Result<RerollWindow, ItemError> {
    let item = account
        .item(item_id)
        .ok_or(ItemError::Reroll("no such item"))?;
    Ok(window_of(item))
}

/// What a reroll did (`83 46 07`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rerolled {
    pub choices: RerollChoices,
    /// The item's `reroll_time` for the client: always 0 (no wait).
    pub reroll_seconds: u32,
    /// The silver taken: 0 for an offer made before and shown again.
    pub paid: u32,
    /// The modification they are offered for: the one asked for, or
    /// the pending offer's when it is shown again.
    pub replaced: u32,
    /// The pending offer shown again (nothing was rolled or taken).
    pub again: bool,
}

/// `46 07 <item> <modification>`: change `modification` of the
/// item, any of its own (the one changed before locks nothing: the
/// owner's rule of 2026-10-22); up to three are offered in its place
/// ([`Modifications::reroll_choices`]), and with none to offer it is
/// refused and nothing is paid.
pub fn reroll(
    account: &mut Account,
    item_id: u32,
    modification: u32,
) -> Result<Rerolled, ItemError> {
    reroll_by(Modifications::shared(), account, item_id, modification)
}

/// [`reroll`] by the modifications `table`.
fn reroll_by(
    table: &Modifications,
    account: &mut Account,
    item_id: u32,
    modification: u32,
) -> Result<Rerolled, ItemError> {
    let item = account
        .item(item_id)
        .ok_or(ItemError::Reroll("no such item"))?;
    if let Some((replaced, choices)) = item.reroll.offer {
        // Paid for and not chosen yet: the same ones, whichever
        // modification is named.
        return Ok(Rerolled {
            choices,
            reroll_seconds: 0,
            paid: 0,
            replaced,
            again: true,
        });
    }
    if !is_gear(item) {
        return Err(ItemError::Reroll("not an item with modifications"));
    }
    let held = own_modifications(item);
    if !held.contains(&modification) {
        return Err(ItemError::Reroll("the item has no such modification"));
    }
    let price = table.reroll.price(item_level(item.dict_id));
    if price > account.generic_money {
        return Err(ItemError::NotEnoughMoney);
    }
    let cursor = modifications::ItemRoll(item.roll_seed);
    let choices = table
        .seeded_offers(cursor, item.dict_id, &held, Some(modification))
        .ok_or(ItemError::Reroll("nothing to offer for the item"))?;
    account.generic_money -= price;
    let item = account.item_mut(item_id).expect("the item was found above");
    item.reroll.modification = modification;
    item.roll_seed = cursor.next().0;
    item.reroll.offer = Some((modification, choices));
    Ok(Rerolled {
        choices,
        reroll_seconds: 0,
        paid: price,
        replaced: modification,
        again: false,
    })
}

/// What a choice did (`83 46 08`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub old_modification: u32,
    /// The one the item has now: the old one when it was kept.
    pub new_modification: u32,
    /// The window as it is now.
    pub window: RerollWindow,
}

/// `46 08 <item> <old modification> <choice>`: take one of those
/// offered; `choice` is its place among them (the client sends the index
/// of the row clicked, `MessageRerollItem.onMessageAccept`), or
/// [`KEEP_OLD_MODIFICATION`]: none, the item keeps the old one
/// (`docs/notes/reroll-keep-old.md`). Either way the offer is over; what
/// the change cost was paid when it was made ([`reroll`]).
pub fn choose_modifier(
    account: &mut Account,
    item_id: u32,
    old_modification: u32,
    choice: u32,
) -> Result<Chosen, ItemError> {
    let item = account
        .item_mut(item_id)
        .ok_or(ItemError::Reroll("no such item"))?;
    let (replaced, choices) = item
        .reroll
        .offer
        .ok_or(ItemError::Reroll("nothing was offered"))?;
    if replaced != old_modification {
        return Err(ItemError::Reroll("another modification is being changed"));
    }
    if choice == KEEP_OLD_MODIFICATION {
        // Nothing of the item changes: the offer goes, and the old one
        // stays the one changed last (it already is, since the change was
        // paid).
        item.reroll.offer = None;
        return Ok(Chosen {
            old_modification,
            new_modification: old_modification,
            window: window_of(item),
        });
    }
    let new_modification = choices
        .get(choice as usize)
        .ok_or(ItemError::Reroll("no such choice"))?;
    let at = item
        .modifications
        .iter()
        .position(|entry| *entry == (replaced, false))
        .ok_or(ItemError::Reroll("the item lost the modification"))?;
    // The kits wearing it follow what it holds now (an ammo bag rolled on or away).
    let window = account
        .change_item(item_id, |item| {
            item.modifications[at].0 = new_modification;
            item.reroll.modification = new_modification;
            item.reroll.offer = None;
            window_of(item)
        })
        .expect("the item was found above");
    Ok(Chosen {
        old_modification,
        new_modification,
        window,
    })
}

// --------------------------------------------------------------- craft

/// `46 09 <item> <donor>`: upgrade an item with a donor. `Err` is
/// why it is refused, for the log: the client is told with
/// [`Crafted::Failed`] (its window waits for an `83 46 09`). `queued`:
/// the account waits for a match (`st_craft_message_equipped_item`).
pub fn craft(
    account: &mut Account,
    item_id: u32,
    donor_item_id: u32,
    queued: bool,
) -> Result<Crafted, &'static str> {
    if item_id == donor_item_id {
        return Err("an item is its own donor");
    }
    let item = account.item(item_id).ok_or("no such item")?;
    let donor = account.item(donor_item_id).ok_or("no such donor")?;
    if !is_gear(item) || !is_gear(donor) {
        return Err("not an item with modifications");
    }
    if !golden::may_donate(donor.dict_id, item.dict_id) {
        return Err("the donor is another item");
    }
    if item.reroll.offer.is_some() {
        return Err("a modification of the item is being changed");
    }
    let (held, donor_rank) = (own_modifications(item), rank(donor));
    if held.len() >= MAX_RANK || donor_rank >= MAX_RANK {
        return Err("the most modifications already");
    }
    if donor_rank > held.len() {
        return Err("the donor has more modifications");
    }
    let equipped = |id: u32| account.kits.iter().any(|kit| kit.slot_of(id).is_some());
    if queued && (equipped(item_id) || equipped(donor_item_id)) {
        return Err("an equipped item while waiting for a match");
    }
    let table = Modifications::shared();
    let dict_id = item.dict_id;
    let price = table.craft.price(item_level(dict_id));
    if price > account.generic_money {
        return Err("not enough money");
    }
    // [the owner, 2026-11-08: "make it 100% always"] An upgrade always adds
    // a modification: the one rolled here. [srp, 2026-10-23] With nothing
    // left that may roll (every type held; none on live data, `armor.tsv`'s
    // masks) no upgrade is made and nothing is taken.
    let cursor = modifications::ItemRoll(item.roll_seed);
    let modification = table
        .seeded_offers(cursor, dict_id, &held, None)
        .map(|offer| offer.ids()[0])
        .ok_or("nothing left to roll for the item")?;

    account.generic_money -= price;
    account
        .inventory
        .retain(|item| item.item_id != donor_item_id);
    account
        .change_item(item_id, |item| {
            item.roll_seed = cursor.next().0;
            item.modifications.push((modification, false));
        })
        .expect("the item was found above");
    account.sync_kits();
    Ok(Crafted::Added {
        consumed_item_id: donor_item_id,
        modification,
    })
}

// ------------------------------------------------------- forms

/// `46 0B <item>`: the item switched to its other form (`srp_form`: the
/// closed Keeper and the open one, `docs/notes/visor-switch.md`). The item
/// keeps everything (its id, condition, modifications, upgrades, reroll,
/// places in the kits); each kit wearing it takes off, to the inventory,
/// what the new form covers (the closed Keeper the mask). `busy`: the
/// account waits for or plays a match, which plays the kits as they are: a
/// worn item is not switched then. The new form's dict id, or why it is
/// refused, for the log.
pub fn switch_form(
    account: &mut Account,
    dictionary: &Dictionary,
    item_id: u32,
    busy: bool,
) -> Result<u16, &'static str> {
    let item = account.item(item_id).ok_or("no such item")?;
    let form = dictionary
        .other_form(item.dict_id)
        .ok_or("the item has no other form")?;
    if busy && account.kits.iter().any(|kit| kit.slot_of(item_id).is_some()) {
        return Err("an equipped item while waiting for or playing a match");
    }
    account.item_mut(item_id).expect("the item was found above").dict_id = form;
    bump_kits_wearing(account, item_id);
    account.uncover_kits();
    account.sync_kits();
    Ok(form)
}

// ------------------------------------------------- matches and drops

/// Gives a new item its modifications by the rarity a drop rolled: as many
/// as the rarity, those it came with (a golden weapon's silver bonus)
/// counted; returns the rank the lobby shows for it (the item's
/// `base_rarity_level` and its modifications, 3 at most).
pub fn roll_modifications(account: &mut Account, item_id: u32, rarity: u8, rng: &mut Rng) -> u8 {
    let Some(item) = account.item_mut(item_id) else {
        return 0;
    };
    let table = Modifications::shared();
    let mut held = own_modifications(item);
    while held.len() < usize::from(rarity).min(MAX_RANK) {
        let Some(id) = table.roll(item.dict_id, &held, rng) else {
            break;
        };
        held.push(id);
        item.modifications.push((id, false));
    }
    let base = item_params(item.dict_id).map_or(0, |params| params.base_rarity_level);
    (usize::from(base) + rank(item)).min(MAX_RANK) as u8
}

/// What the items of the kit at `kit_index` add to a match's pay: the sum of
/// their silver, experience and reputation bonuses (the kept premium copies'
/// given ones and the same rolled), each item once.
pub fn kit_bonuses(account: &Account, kit_index: usize) -> Bonuses {
    let table = Modifications::shared();
    let mut total = Bonuses::default();
    let Some(kit) = account.kits.get(kit_index) else {
        return total;
    };
    // An item in two slots is worn once.
    let mut seen: Vec<u32> = Vec::new();
    for slot in kit.slots.iter().flatten() {
        if seen.contains(&slot.item_id) {
            continue;
        }
        seen.push(slot.item_id);
        let Some(item) = account.item(slot.item_id) else {
            continue;
        };
        let bonuses = table.bonuses(item.dict_id, &item.modifications);
        total.money += bonuses.money;
        total.experience += bonuses.experience;
        for (sum, value) in total.reputation.iter_mut().zip(bonuses.reputation) {
            *sum += value;
        }
    }
    total
}

#[cfg(test)]
mod tests;
