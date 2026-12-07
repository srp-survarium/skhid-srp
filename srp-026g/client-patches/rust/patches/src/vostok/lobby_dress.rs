//! Patch 300's runtime (`patches::lobby_dress`, docs/notes/lobby-dress.md): what the lobby's own
//! character is asked to show, read once into typed values, and the few things done to it.
//!
//! - Read: the movie's shown kit ([`viewed`]), setup_profile's asked kit ([`setup`]), a frame of
//!   the character ([`frame`]), a made player ([`ready`]).
//! - Done: a skin asked for alone ([`Character::cook_skin`], class 55h, from a profile of ours),
//!   a whole player asked for ([`Character::cook_player`], the game's own setup_profile, or
//!   [`Character::cook_player_ahead`], a query of ours beside the character's), a kept
//!   skin exchanged with the shown player's ([`Character::wear`]), a made player put on a profile
//!   of its own ([`MadePlayer::own`]) or let go with its query ([`MadePlayer::let_go`]).
//!
//! The rule the revision 85 crash broke, held here and nowhere else: **no profile is written
//! while a living player is on it.** base_player::remove(1) walks a player's profile and its
//! inventory together (inventory::unload_to_profile 0x2FD2D0). Every player of the lobby's own
//! character is put on a profile made for it at its birth ([`MadePlayer::own`]), which nothing
//! writes again;
//! the character's shown copy, which the game's upgrade windows read, is written only when the
//! shown player is not on it ([`mirror`]).

use core::mem::ManuallyDrop;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::cell::GameCell;
use super::config::ConfigValue;
use super::context::Context;
use super::gun_cook::ProfileCopy;
use super::hook::Thread;
use super::lobby_call::LobbyCall;
pub use super::upgrades::{PreviewChange, Records};
use super::upgrades::read;
use crate::raw;

/// A kit's slots (profile_slot_id 0..22).
pub const SLOTS: usize = 23;
/// The slots the character draws: its armour (helmet, mask, torso, back, legs, gloves, boots) and
/// its two weapons, of which it holds the first there is (base_player::initialize 0x2DADC6..).
pub const DRAWN: [u8; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 10];
/// [`DRAWN`]'s armour.
pub const ARMOUR: usize = 7;
/// A profile holds at most this many items (player_profile's 69 records).
const ITEMS: usize = 69;
const EMPTY: u16 = 0xFFFF;
/// The looks whose skins are kept at most.
pub const KEEP: usize = 320;
/// The players made ahead that are kept at most ([`MadePlayer::keep`]): the account's other kits,
/// the first weapons near, or an upgrade window's kit with one module changed.
pub const PLAYERS: usize = 20;
/// The modules of an upgrade window that are remembered at most ([`near_modules`]).
pub const MODULES: usize = 24;
/// The pieces the player is near that are remembered at most ([`near`]).
pub const NEAR: usize = 256;

/// A profile's kit (0..2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kit(u8);

impl Kit {
    pub fn of(index: u32) -> Option<Kit> {
        (index < 3).then_some(Kit(index as u8))
    }
    fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// What makes an item look as it does: its kind and its upgrade records (paint, parts). Not its
/// id: two items that look the same are one appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub dict: u16,
    pub upgrades: Records,
}

/// An item in a drawn slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worn {
    pub id: u32,
    pub looks: Appearance,
}

/// A kit the character can be made to show: each drawn slot's item ([`DRAWN`]'s order), and the
/// account's face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub kit: Kit,
    pub face: u8,
    pub worn: [Option<Worn>; DRAWN.len()],
}

/// The kit the lobby movie shows: each drawn slot's item id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewKit {
    pub kit: Kit,
    pub ids: [Option<u32>; DRAWN.len()],
}

/// The movie's `srp_shown_kit`, read.
pub struct Viewed {
    pub view: ViewKit,
    /// None while the account has no record of an item it names (one bought, not yet answered).
    pub target: Option<Target>,
}

/// `srp_shown_kit(kit id, slot, item id, slot, item id, ...)`: the kit the paper doll shows, as
/// the movie's queue has it; an item id of 0 is an item the movie bought by guess, which has no
/// id yet. None: not such a call (no kit of that id, an odd count, a slot that is none).
pub fn viewed(call: &LobbyCall<'_>, face: u8) -> Option<Viewed> {
    let count = call.argument_count();
    if count % 2 != 1 {
        return None;
    }
    let menu = call.menu()?;
    let kit_id = call.uint_argument(0)?;
    // SAFETY: the menu's account profile, live with it on its thread; its three kit ids.
    let kit = unsafe {
        let account = menu.account_profile()?;
        Kit::of((0..3).find(|&k| *account.kit_ids().at(k).id() == kit_id)? as u32)?
    };
    let mut ids = [None; DRAWN.len()];
    for pair in 0..(count - 1) / 2 {
        let slot = call.uint_argument(1 + 2 * pair)?;
        let id = call.uint_argument(2 + 2 * pair)?;
        if slot as usize >= SLOTS {
            return None;
        }
        if let Some(at) = DRAWN.iter().position(|&drawn| u32::from(drawn) == slot) {
            *ids.get_mut(at)? = Some(id);
        }
    }
    let view = ViewKit { kit, ids };
    // SAFETY: the menu of this call, on its thread.
    let target = unsafe { resolved(menu, &view, face) };
    Some(Viewed { view, target })
}

/// A piece the player is near: an armour place or the first weapon's ([`DRAWN`]'s, up to
/// [`ARMOUR`]) and the item that would go there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Near {
    pub place: u8,
    pub worn: Worn,
}

/// `srp_near_items(slot, item id, slot, item id, ...)`: the armour pieces and first weapons the player is near
/// (under the pointer first, then the list shown), the nearest first. Pairs past [`NEAR`], other
/// slots and items the account has no record of are left out. None: not such a call (an odd
/// count, a slot that is none).
/// Read into `near` in place (the list is too large to be handed about: NEAR pieces of about
/// 100 bytes): what was there goes. False, and `near` as it was, when the call is not such a call.
pub fn near_into(call: &LobbyCall<'_>, near: &mut [Option<Near>; NEAR]) -> bool {
    let count = call.argument_count();
    if !count.is_multiple_of(2) {
        return false;
    }
    let Some(menu) = call.menu() else { return false };
    // the slots first: a call with a slot that is none changes nothing
    if (0..count / 2).any(|pair| call.uint_argument(2 * pair).is_none_or(|slot| slot as usize >= SLOTS)) {
        return false;
    }
    *near = [None; NEAR];
    let mut rooms = near.iter_mut();
    for pair in 0..count / 2 {
        let (Some(slot), Some(id)) = (call.uint_argument(2 * pair), call.uint_argument(1 + 2 * pair)) else { continue };
        let Some(place) = DRAWN.iter().take(ARMOUR + 1).position(|&drawn| u32::from(drawn) == slot) else { continue };
        // SAFETY: the menu of this call, on its thread: its account profile and a record of it.
        let worn = unsafe { menu.account_profile().and_then(|account| record_of(account, id)).and_then(|record| worn_of(record)) };
        let Some(worn) = worn else { continue };
        match rooms.next() {
            Some(room) => *room = Some(Near { place: place as u8, worn }),
            None => break,
        }
    }
    true
}

/// The modules an upgrade window may put on its weapon, told by the movie: the weapon's item id
/// and, for each module, the change patch 48 would queue for a click on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NearModules {
    pub host: u32,
    pub modules: [Option<PreviewChange>; MODULES],
}

/// `srp_near_modules(weapon item id, module item id, slot, module item id, slot, ...)`: the
/// modules the open upgrade window would put on its weapon (the module under the pointer
/// first, then the list shown), each with the window's slot it goes in. Each becomes the change
/// patch 48 queues for that click: {the module's id, the dict id its record on the weapon holds
/// (a scope's, the variant made for that weapon), the slot}. Modules past [`MODULES`] and those
/// the account has no record of (or a scope with no variant for the weapon) are left out. None:
/// not such a call (an even count, a weapon the account does not have).
pub fn near_modules(call: &LobbyCall<'_>) -> Option<NearModules> {
    let count = call.argument_count();
    if count % 2 != 1 {
        return None;
    }
    let menu = call.menu()?;
    let host = call.uint_argument(0)?;
    // SAFETY: the menu of this call, on its thread: its account profile, its game's dictionary
    // and their records and entries, live for the call.
    unsafe {
        let account = menu.account_profile()?;
        let dictionary = menu.game().and_then(|game| game.dictionary());
        let weapon = *record_of(account, host)?.dict();
        let mut modules = [None; MODULES];
        let mut rooms = modules.iter_mut();
        for pair in 0..(count - 1) / 2 {
            let upgrade = call.uint_argument(1 + 2 * pair)?;
            let slot = u8::try_from(call.uint_argument(2 + 2 * pair)?).ok()?;
            let Some(own) = record_of(account, upgrade).map(|record| *record.dict()) else { continue };
            let Some(dict) = dictionary.and_then(|dictionary| record_dict(dictionary, own, weapon)) else { continue };
            match rooms.next() {
                Some(room) => *room = Some(PreviewChange::Put { upgrade, dict: u32::from(dict), slot }),
                None => break,
            }
        }
        Some(NearModules { host, modules })
    }
}

/// The item category of the scopes (upgrade_preview_026g.asm's SCOPE_CATEGORY).
const SCOPE_CATEGORY: u8 = 22;
/// An item's name is read no further than this (the dictionary's names are short).
const NAME_LIMIT: usize = 256;

/// The dict id the record of upgrade `upgrade` (a dict id) holds on weapon `weapon` (a dict id),
/// as patch 48's record_dict finds it: a scope's the variant made for the weapon (srp's
/// ScopeFits: the first scope entry whose config's `srp_scope_fit` names the scope and the
/// weapon, by name or dict id), any other upgrade's its own. None: an upgrade the dictionary
/// lacks, or a scope with no variant for the weapon.
///
/// # Safety
/// `dictionary` is the game's items dictionary, its entries and their configs live.
unsafe fn record_dict(dictionary: raw::ItemsDictionary, upgrade: u16, weapon: u16) -> Option<u16> {
    // SAFETY: the caller's dictionary: `entry_count` entries of 3A0h, each config's root a
    // binary config the dictionary keeps loaded.
    unsafe {
        let (first, count) = (dictionary.entries()?, *dictionary.entry_count() as usize);
        let entry = |dict: u16| (0..count).map(|i| first.at(i)).find(|entry| *entry.dict_id() == dict);
        let scope = entry(upgrade)?;
        if *scope.category() != SCOPE_CATEGORY {
            return Some(upgrade);
        }
        // an entry's name: its buffer_string's text, a C string the dictionary keeps
        let name = |entry: raw::ItemEntry| super::ui::c_string(entry.name().cast_const(), NAME_LIMIT);
        let (scope_name, weapon_name) = (name(scope)?, name(entry(weapon)?)?);
        let names = |value: Option<ConfigValue<'_>>, dict: u16, wanted: &core::ffi::CStr| match value {
            Some(ConfigValue::Integer(id)) => id == u32::from(dict),
            Some(ConfigValue::Text(text)) => text == wanted,
            _ => false,
        };
        (0..count).map(|i| first.at(i)).find_map(|variant| {
            if *variant.category() != SCOPE_CATEGORY {
                return None;
            }
            let root = variant.config().and_then(|config| config.root())?;
            let fit = ConfigValue::read(root).ok()?.table().ok()?.get(c"srp_scope_fit").ok()??.table().ok()?;
            if !names(fit.get(c"scope").ok()?, upgrade, scope_name) {
                return None;
            }
            let weapons = fit.get(c"weapons").ok()??;
            let ConfigValue::Array(weapons) = weapons else { return None };
            weapons
                .iter()
                .any(|named| names(named.ok(), weapon, weapon_name))
                .then(|| *variant.dict_id())
        })
    }
}

/// `view` with each item as the account has it now (None: an item without a record, or without
/// an id yet).
///
/// # Safety
/// `menu` is the live lobby menu, on its thread.
unsafe fn resolved(menu: raw::LobbyMenu, view: &ViewKit, face: u8) -> Option<Target> {
    // SAFETY: the caller's menu; its account profile.
    let account = unsafe { menu.account_profile() }?;
    let mut worn = [None; DRAWN.len()];
    for (place, id) in worn.iter_mut().zip(view.ids) {
        if let Some(id) = id {
            if id == 0 {
                return None;
            }
            // SAFETY: the account's profile and inventory, live on the lobby's thread.
            let record = unsafe { record_of(account, id) }?;
            // SAFETY: a record of the account's.
            *place = Some(unsafe { worn_of(record) }?);
        }
    }
    Some(Target { kit: view.kit, face, worn })
}

/// The account's record of item `id`: the inventory's (the profile's worn items are copies of
/// those, copy_account_items 0x270320), else the profile's own.
///
/// # Safety
/// `account` is the lobby menu's account profile, on its thread.
unsafe fn record_of(account: raw::PlayerProfile, id: u32) -> Option<raw::ItemRecord> {
    // SAFETY: the caller's profile: the inventory after it, and its items below its count.
    unsafe {
        let inventory = account.inventory();
        if let (Some(begin), Some(end)) = (inventory.begin(), inventory.end())
            && let Some(owned) = (0..end.index_from(begin)?).map(|i| begin.at(i)).find(|r| *r.id() == id)
        {
            return Some(owned);
        }
        let count = usize::from(*account.item_count()).min(ITEMS);
        (0..count).map(|i| account.items().at(i)).find(|r| *r.id() == id)
    }
}

/// # Safety
/// `record` is a live item record.
unsafe fn worn_of(record: raw::ItemRecord) -> Option<Worn> {
    // SAFETY: the caller's record; its upgrade vector is its own.
    unsafe { Some(Worn { id: *record.id(), looks: Appearance { dict: *record.dict(), upgrades: read(record.upgrades())? } }) }
}

/// What `profile`'s kit `kit` wears in the drawn slots (None for a slot word past its items).
///
/// # Safety
/// `profile` is a live constructed profile.
unsafe fn target_of(profile: raw::PlayerProfile, kit: Kit, face: u8) -> Option<Target> {
    let mut worn = [None; DRAWN.len()];
    for (place, slot) in worn.iter_mut().zip(DRAWN) {
        // SAFETY: the caller's profile: its kit's 23 slot words, its items below its count.
        unsafe {
            let index = usize::from(*profile.kit_slots().at(kit.index()).slots().at(usize::from(slot)).item());
            if index == usize::from(EMPTY) {
                continue;
            }
            if index >= usize::from(*profile.item_count()).min(ITEMS) {
                return None;
            }
            *place = Some(worn_of(profile.items().at(index))?);
        }
    }
    Some(Target { kit, face, worn })
}

/// Why a profile of ours was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMade {
    /// No menu, account, player or scene to work with.
    NoLobby,
    /// The account has no item the target names.
    NoItem,
    /// The profile would hold more than 69 items.
    Full,
    NoMemory,
    /// The game gave no query.
    NoQuery,
    /// The shown player is on the character's own copy: nothing of it is written.
    NotOwn,
}

/// A copy of the account's profile whose kit wears `target` in the drawn slots (the others as
/// the account has them).
///
/// # Safety
/// `account` is the lobby menu's account profile, on its thread.
unsafe fn build(account: raw::PlayerProfile, target: &Target) -> Result<ProfileCopy, NotMade> {
    // SAFETY: the caller's account, copied deep; the copy is ours to write.
    let copy = unsafe { ProfileCopy::duplicate(account) }.map_err(|_| NotMade::NoMemory)?;
    let profile = copy.0;
    for (wanted, slot) in target.worn.iter().zip(DRAWN) {
        // SAFETY: our copy: its kit's slot words, its 69 constructed records; the account's records.
        unsafe {
            let word = profile.kit_slots().at(target.kit.index()).slots().at(usize::from(slot));
            let Some(wanted) = wanted else {
                *word.item() = EMPTY;
                continue;
            };
            let count = usize::from(*profile.item_count()).min(ITEMS);
            let index = match (0..count).find(|&i| *profile.items().at(i).id() == wanted.id) {
                Some(index) => index,
                None => {
                    let source = record_of(account, wanted.id).ok_or(NotMade::NoItem)?;
                    if count >= ITEMS {
                        return Err(NotMade::Full);
                    }
                    // an unused record (the constructor made all 69) takes the account's by operator=
                    raw::engine_assign_item_record(Some(profile.items().at(count)), Some(source));
                    *profile.item_count() = (count + 1) as u8;
                    count
                }
            };
            if usize::from(*word.item()) != index {
                *word.item() = index as u16;
                *word.allowance() = 1;
            }
        }
    }
    Ok(copy)
}

/// The lobby menu's own character at a site, when `character` is it.
///
/// # Safety
/// `character` is a live lobby character, on the lobby's thread.
unsafe fn own_character(character: Option<raw::LobbyCharacter>) -> Option<(raw::LobbyMenu, raw::LobbyCharacter)> {
    let character = character?;
    // SAFETY: the caller's character; its menu lives with it.
    let menu = unsafe { character.menu() }?;
    // SAFETY: the menu's own field.
    (unsafe { menu.character() } == Some(character)).then_some((menu, character))
}

/// Set while [`cook_player`] calls the game's setup_profile: that call is ours, not a kit asked.
static COOKING_PLAYER: GameCell<bool> = GameCell::new(false);

/// The profile and kit a setup_profile is asked, while its hook runs.
pub struct Asked<'c> {
    character: raw::LobbyCharacter,
    profile: raw::PlayerProfile,
    kit: Kit,
    thread: &'c Thread,
}

/// setup_profile for the lobby's own character, at `lobby_dress.setup`.
pub enum Setup<'c> {
    /// Our own call ([`Character::cook_player`]): the game makes the player.
    Ours,
    /// An upgrade window is open on the character: the window's kit. `making`: the character's
    /// player is being made (the game would make this one after it).
    Lent { asked: Option<Target>, making: bool, window: Asked<'c> },
    /// The account's kit as the server has it; `view`: the movie's view of that kit, with the
    /// account's records as they are now (None: none given, or an item not owned yet). `first`:
    /// the character shows no player and makes none, so the game makes this one now, as it
    /// always did (the lobby's first, before the character's first frame). `kits`: each kit of
    /// the account as the server has it (None: no such kit, or one that cannot be read).
    Server { server: Target, view: Option<Target>, first: bool, kits: [Option<Target>; 3] },
}

/// What setup_profile is asked, for the lobby's own character (None: another character, or a
/// kit that cannot be read: the game's own way).
pub fn setup<'c>(ctx: &'c Context<'_>, view: Option<&ViewKit>, face: u8) -> Option<Setup<'c>> {
    use raw::site::lobby_dress_setup as site;
    // SAFETY: the site is setup_profile's, on the lobby's thread: EBX the character, EDI the
    // asked profile (live for the call), its frame's +0Ch the kit.
    unsafe {
        let (menu, character) = own_character(site::character(ctx))?;
        if COOKING_PLAYER.get(ctx.thread()) {
            return Some(Setup::Ours);
        }
        let kit = Kit::of(u32::from(*site::frame(ctx)?.kit()))?;
        let profile = site::profile(ctx)?;
        let asked = target_of(profile, kit, face);
        if *character.workbench() != 0 {
            let making = *character.query() != u32::MAX;
            let window = Asked { character, profile, kit, thread: ctx.thread() };
            return Some(Setup::Lent { asked, making, window });
        }
        let view = view.filter(|view| view.kit == kit).and_then(|view| resolved(menu, view, face));
        let server = asked?;
        let first = character.player().is_none() && *character.query() == u32::MAX;
        if first {
            // never the early return: nothing is shown, whatever the copies were left as
            *character.last_kit_id() = !*profile.kit_ids().at(kit.index()).id();
        }
        let count = usize::from(*profile.kit_count()).min(3);
        let mut kits = [None; 3];
        for (k, room) in kits.iter_mut().enumerate().take(count) {
            *room = Kit::of(k as u32).and_then(|kit| target_of(profile, kit, face));
        }
        Some(Setup::Server { server, view, first, kits })
    }
}

impl Asked<'_> {
    /// The character's shown copy becomes the profile asked (an upgrade window open, the shown
    /// player drawing what is asked), so that the game's early return finds what it shows:
    /// nothing is made again.
    pub fn mirror(&self) -> bool {
        // SAFETY: the site's character and asked profile (`setup`), live for the hook; the
        // mirror's own conditions are its own.
        unsafe {
            let parts = parts_of(self.character.copies().at(usize::from(*self.character.shown() % 3)));
            mirror(self.character, self.profile, self.kit, parts).is_ok()
        }
    }

    /// The window's kit, asked while the character's player is being made, is kept (a copy of
    /// ours, [`HELD`]) to be shown or made once that player is in ([`Character::show_held`],
    /// [`Character::cook_held`]); the caller leaves setup_profile by its `skipped` exit, so the
    /// game neither makes it after that player nor drops a call. What was held before goes.
    /// False: no memory.
    pub fn hold(&self) -> bool {
        // SAFETY: the site's asked profile (`setup`), live for the hook; the copy is ours.
        let Ok(copy) = (unsafe { ProfileCopy::duplicate(self.profile) }) else { return false };
        let thread = self.thread;
        drop_held(thread);
        HELD.set(thread, Some(Held { profile: ManuallyDrop::new(copy).0, kit: self.kit }));
        true
    }

    /// The player made ahead and kept at `place` is shown for the window's kit, now: the
    /// character's next copy becomes the profile asked (its kit's revision patch 48's, so that
    /// the server's answer finds what is shown), and the game's swap shows the player
    /// ([`show`]). The caller leaves setup_profile by its `skipped` exit.
    pub fn show_kept(&self, place: usize) -> Result<(), NotMade> {
        // SAFETY: the site's character and asked profile (`setup`), on the lobby's thread, live
        // for the hook; setup_profile has written nothing yet.
        unsafe { show(self.thread, self.character, place, self.profile, self.kit) }
    }
}

/// A profile's part records (the cook's, a byte a slot).
type Parts = [u8; SLOTS];

/// # Safety
/// `profile` is a live constructed profile.
unsafe fn parts_of(profile: raw::PlayerProfile) -> Parts {
    let mut parts = [0; SLOTS];
    // SAFETY: the caller's profile: 23 bytes at its part records.
    unsafe { core::ptr::copy_nonoverlapping(profile.part_records().cast_const(), parts.as_mut_ptr(), SLOTS) };
    parts
}

/// The character's shown copy made `profile` with the part records `parts`, its kit `kit`: what
/// the game's upgrade windows and decal editor read of the look shown (start_decal_edit
/// 0x263747, setup_profile's early return 0x284B4D..0x284B7A).
///
/// # Safety
/// `character` is the lobby menu's own, on its thread; `profile` a live constructed profile.
unsafe fn mirror(character: raw::LobbyCharacter, profile: raw::PlayerProfile, kit: Kit, parts: Parts) -> Result<(), NotMade> {
    // SAFETY: the caller's character and profile. The copy is written only while no player is on
    // it: the shown player is on a profile of its own (`MadePlayer::own`), and the game makes its next player
    // from the copy after this one.
    unsafe {
        let copy = character.copies().at(usize::from(*character.shown() % 3));
        if character.player().and_then(|player| player.profile()) == Some(copy) {
            return Err(NotMade::NotOwn);
        }
        raw::engine_profile_assign(Some(copy), Some(profile));
        core::ptr::copy_nonoverlapping(parts.as_ptr(), copy.part_records(), SLOTS);
        *character.last_kit_id() = *profile.kit_ids().at(kit.index()).id();
        *character.kit() = kit.0;
    }
    Ok(())
}

/// A frame of the lobby's own character, at `lobby_dress.frame`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// An upgrade window is open on it: what it shows is the window's.
    pub lent: bool,
    pub shows_player: bool,
    /// The game is making a player for it.
    pub making_player: bool,
}

/// The lobby's own character while its frame's hook runs: what can be done to it there, at the
/// start of its update, before its player's bones are made.
pub struct Character<'c> {
    menu: raw::LobbyMenu,
    character: raw::LobbyCharacter,
    thread: &'c Thread,
}

/// The lobby's own character's frame (None for a squad panel's). The players of ours that the
/// game let go are let go here too, with their profiles.
pub fn frame<'c>(ctx: &'c Context<'_>) -> Option<(Frame, Character<'c>)> {
    // SAFETY: the site is update's start, on the lobby's thread: ESP+4 the character.
    unsafe {
        let (menu, character) = own_character(raw::site::lobby_dress_frame::frame(ctx).and_then(|f| f.character()))?;
        sweep(ctx.thread(), character.player());
        sweep_orphans(ctx.thread());
        let frame = Frame {
            lent: *character.workbench() != 0,
            shows_player: character.player().is_some(),
            making_player: *character.query() != u32::MAX,
        };
        if frame.making_player || COOKING.get(ctx.thread()).is_some() || AHEAD_COOK.get(ctx.thread()).is_some() {
            renew_hurry(ctx.thread());
        }
        Some((frame, Character { menu, character, thread: ctx.thread() }))
    }
}

/// A skin of ours being made: its serial (the callback's object) and the profile it is made
/// from, ours until the query ends.
#[derive(Clone, Copy)]
struct Cooking {
    serial: u32,
    profile: raw::PlayerProfile,
}

static SERIAL: GameCell<u32> = GameCell::new(0);
static COOKING: GameCell<Option<Cooking>> = GameCell::new(None);
/// Skins asked for before a lobby's unload and not made yet: their profiles go at their ends.
static ORPHANS: GameCell<[Option<Cooking>; 2]> = GameCell::new([None; 2]);

/// A skin: one reference of its model, the part records of the profile it was made from, and
/// where it waits.
#[derive(Clone, Copy)]
struct Skin {
    model: raw::PlayerModel,
    parts: Parts,
    waits: Waits,
}

/// Where a kept skin waits to be worn.
#[derive(Clone, Copy)]
enum Waits {
    /// Out of every scene and never drawn: its textures are as small as they were loaded.
    Fresh,
    /// Out of every scene after it was drawn: its textures keep the size they had then (nothing
    /// streams them).
    Out,
    /// In the lobby's scene at the shown player's place, no surface of it drawn in any view
    /// ([`Character::park`]): the scene streams its textures as it does the shown player's. The
    /// renderer and the world it was put in with, to take it out again.
    Parked { renderer: raw::SceneRenderer, world: raw::GameWorld },
}

/// The size a parked skin's textures are streamed to, against the shown player's: the scale of
/// the transform it is parked with (a surface asks for mips by its texel factor times its
/// matrix's largest axis scale, render_surface_texture_instance_proxy::texel_factor 0x1C8B90, and
/// update_wanted_mips 0x1C2120 takes the most any instance asks; half the scale is one mip less).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sharp {
    Full,
    Half,
    Quarter,
}

impl Sharp {
    fn scale(self) -> f32 {
        match self {
            Sharp::Full => 1.0,
            Sharp::Half => 0.5,
            Sharp::Quarter => 0.25,
        }
    }
}

/// The surface ids a combined skin's surfaces carry (surface+38h's +50h, as
/// world::set_model_visible_by_id 0x118890 compares them): the armour slots 0..6 and the head's 7
/// (player 0x1F37DE..0x1F387C hides 0, 5, 6 and 7 in first person, a scoped aim the mask's 1,
/// 0x243EA3); every id below this is hidden for a parked skin.
const SURFACE_IDS: u32 = 16;
/// A surface's views (its +44h, which get_surfaces 0x15A450 tests against a view's mask): every
/// view, as a new model instance's surfaces have it (assign_original 0x15A3B9) and the player's
/// own code gives it back (0x24409C), and none.
const SEEN: u32 = 3;
const UNSEEN: u32 = 0;

/// A streamed-texture slot of at least this many bytes is a large one: a kept look's textures
/// take up to four of one pool of them (2048x1024 BC1: 4 of 20 with the lobby alone, full with
/// about 28 looks parked, lobby-dress.md).
const LARGE_SLOT: u64 = 512 << 10;
/// The free slots every large pool keeps when a look is parked: the next look's, and the
/// lobby's own. A pool of fewer than twice as many keeps half of its own (the table has pools of
/// five: 1024x2048).
const SLOTS_SPARE: u32 = 6;

/// Whether every pool of large streamed textures has slots to spare: a parked look's textures
/// then take free slots of the table (textures the engine made at its start), and no request
/// has to make one (patch 182 grows a full pool, for the game's life).
fn textures_room(thread: &Thread) -> bool {
    let mut room = true;
    super::texture_pool::each_pool(thread, |pool| {
        let large = crate::texture_pool::slot_bytes(pool.level, pool.format).is_some_and(|bytes| bytes >= LARGE_SLOT);
        room &= !large || pool.slots.saturating_sub(pool.occupied) >= SLOTS_SPARE.min(pool.slots / 2);
    });
    // full pools: the lobby may make slots of its own while its budget lasts
    room || crate::texture_pool::lobby_room()
}

/// Every surface of `model` is drawn in `views`.
///
/// # Safety
/// `renderer` is the live scene renderer, `model` a live skin; on the lobby's thread.
unsafe fn seen(renderer: raw::SceneRenderer, model: raw::PlayerModel, views: u32) {
    for surface in 0..SURFACE_IDS {
        // SAFETY: the caller's; a command to the render thread, which finds the model's
        // surfaces of that id itself (world::set_model_visible_by_id 0x118890: all of them,
        // whatever they are seen in).
        unsafe { raw::engine_set_model_visible(Some(renderer), Some(model.scene_ref()), surface, views) };
    }
}

/// How the last skin query of ours ended, until the patch takes it.
#[derive(Clone, Copy)]
enum End {
    Made { skin: Skin, at: u64 },
    Failed,
}

static ENDED: GameCell<Option<End>> = GameCell::new(None);
static KEPT: GameCell<[Option<Skin>; KEEP]> = GameCell::new([None; KEEP]);

/// The class of the player cook's combined skin request (profile_skin_visual_cook).
const SKIN_CLASS: u32 = 0x55;

impl Character<'_> {
    /// Asks for `target`'s combined skin alone, as the player cook asks for it
    /// (0x2026BF..0x20271A), from a profile of ours that lives until the query's end. One at a
    /// time.
    pub fn cook_skin(&self, target: &Target) -> Result<(), NotMade> {
        let thread = self.thread;
        if COOKING.get(thread).is_some() {
            return Err(NotMade::NoQuery);
        }
        // SAFETY: the menu's account, live on its thread.
        let profile = unsafe { build(self.menu.account_profile().ok_or(NotMade::NoLobby)?, target) }?;
        let serial = SERIAL.get(thread).wrapping_add(1).max(1);
        SERIAL.set(thread, serial);
        // SAFETY: our profile, alive until the query's end lets it go (`skinned_shim`).
        if unsafe { query_skin(profile.0, target.kit, serial) }.is_none() {
            return Err(NotMade::NoQuery);
        }
        COOKING.set(thread, Some(Cooking { serial, profile: ManuallyDrop::new(profile).0 }));
        hurry(thread);
        Ok(())
    }

    /// The shown player takes the skin kept at `place` and that place takes the player's (the
    /// look it showed): the player's model leaves the scene and the kept one enters at its
    /// transform with its material, as player::add_model puts one in. The player's animation
    /// player, weapon and place are not touched, nor its profile (the one it was made from). The
    /// shown copy becomes `target`'s, for the game's readers.
    pub fn wear(&self, place: usize, target: &Target) -> Result<LastSeen, NotMade> {
        let (thread, character) = (self.thread, self.character);
        // SAFETY: the own character's frame, on the lobby's thread: its shown player is inserted
        // in the menu's scene, the renderer and the scene are that player's world's (as add_model
        // and remove_models_from_scene take them, 0x1F2300, 0x1F24C0). The models' references
        // move between the player and the kept place, so each still holds one.
        unsafe {
            let account = self.menu.account_profile().ok_or(NotMade::NoLobby)?;
            let player = character.player().ok_or(NotMade::NoLobby)?;
            let old = player.model().ok_or(NotMade::NoLobby)?;
            let world = player.game_world().ok_or(NotMade::NoLobby)?;
            let renderer =
                world.game().and_then(|g| g.renderer()).and_then(|r| r.scene_renderer()).ok_or(NotMade::NoLobby)?;
            let mut kept = KEPT.get(thread);
            let room = kept.get_mut(place).ok_or(NotMade::NoLobby)?;
            let skin = (*room).ok_or(NotMade::NoLobby)?;
            let shown = parts_of(character.copies().at(usize::from(*character.shown() % 3)));
            let profile = build(account, target)?;
            mirror(character, profile.0, target.kit, skin.parts)?;
            unpark(skin);
            if matches!(skin.waits, Waits::Parked { .. }) {
                seen(renderer, skin.model, SEEN);
            }
            let last = swap_model(player, old, skin.model, world, renderer);
            *room = Some(Skin { model: old, parts: shown, waits: Waits::Out });
            KEPT.set(thread, kept);
            Ok(last)
        }
    }

    /// One kept skin that was never drawn is parked, the nearest first (`nearest`: kept places in
    /// the order of the pieces near), while the streamed textures' large pools
    /// have room for a look's ([`textures_room`]): put in the lobby's scene at the shown player's
    /// place with every surface hidden from every view, its transform scaled by `sharp`, so that
    /// the scene's streaming gives its textures the size the shown player's would have (or a part
    /// of it) before it is worn. Nothing is drawn of it and no skeleton is given it. Without room
    /// it waits as it is: worn, it is drawn at once and its textures come after, as a look not
    /// made ahead. False: no such skin, no room, or no player to park it by.
    pub fn park_fresh(&self, sharp: Sharp, nearest: &[Option<usize>]) -> bool {
        let thread = self.thread;
        let mut kept = KEPT.get(thread);
        let fresh = |place: usize| kept.get(place).copied().flatten().is_some_and(|skin| matches!(skin.waits, Waits::Fresh));
        let first = nearest.iter().flatten().copied().find(|&place| fresh(place));
        let Some(place) = first.or_else(|| (0..KEEP).find(|&place| fresh(place))) else { return false };
        let Some(skin) = kept.get_mut(place).and_then(Option::as_mut) else { return false };
        if !textures_room(thread) {
            return false;
        }
        // SAFETY: the own character's frame, on the lobby's thread: its shown player is inserted
        // in the menu's scene, whose renderer and scene these are (as `wear` takes them). The
        // skin's reference is ours; add_model takes the scene's own, and copies the matrices
        // into its command (0x21E31, 0x21E42). The hide commands follow the add in the
        // renderer's one queue, so no frame draws the skin between them.
        unsafe {
            let Some(player) = self.character.player() else { return false };
            let Some(world) = player.game_world() else { return false };
            let Some(renderer) = world.game().and_then(|g| g.renderer()).and_then(|r| r.scene_renderer()) else {
                return false;
            };
            let mut transform = [0f32; 16];
            core::ptr::copy_nonoverlapping(player.transform().cast_const(), transform.as_mut_ptr(), 16);
            for axis in transform.iter_mut().take(12) {
                *axis *= sharp.scale();
            }
            raw::engine_add_model(Some(renderer), Some(skin.model.scene_ref()), Some(world.scene()), transform.as_ptr(), transform.as_ptr());
            seen(renderer, skin.model, UNSEEN);
            skin.waits = Waits::Parked { renderer, world };
        }
        KEPT.set(thread, kept);
        true
    }

    /// The shown copy becomes `target`'s kit, the shown skin's part records kept: for a target the
    /// shown player already draws (other items that look the same, another kit wearing the same).
    pub fn mirror(&self, target: &Target) -> Result<(), NotMade> {
        // SAFETY: the own character's frame, on the lobby's thread; the menu's account is live;
        // the mirror's own conditions are its own.
        unsafe {
            let account = self.menu.account_profile().ok_or(NotMade::NoLobby)?;
            let parts = parts_of(self.character.copies().at(usize::from(*self.character.shown() % 3)));
            mirror(self.character, build(account, target)?.0, target.kit, parts)
        }
    }

    /// The player kept at `place` is shown, the game's own swap: the character's next copy becomes
    /// the kept player's profile (the game makes it the shown copy), and the game's
    /// on_player_ready (0x284F20) is called with a result of ours that holds the player: it takes
    /// the shown player out, lets it go and spawns this one, reading nothing else of the result
    /// (its first resource, +12Ch, 0x284FB5). Only while the game makes no player.
    pub fn show_kept(&self, place: usize, kit: Kit) -> Result<(), NotMade> {
        let (thread, character) = (self.thread, self.character);
        // SAFETY: the own character's frame, on the lobby's thread; the kept player's own profile
        // lives until the player goes, after this call.
        unsafe {
            let profile = AHEAD.get(thread).get(place).copied().flatten().ok_or(NotMade::NoLobby)?.profile;
            show(thread, character, place, profile, kit)
        }
    }

    /// The window's kit held while a player was made ([`Asked::hold`]) is shown by the player kept
    /// at `place`, which draws it: as [`Asked::show_kept`], the next copy the held profile.
    pub fn show_held(&self, place: usize) -> Result<(), NotMade> {
        let (thread, character) = (self.thread, self.character);
        let held = HELD.get(thread).ok_or(NotMade::NoLobby)?;
        // SAFETY: the own character's frame, on the lobby's thread; the held profile is ours and
        // lives through the call (it goes after it).
        unsafe { show(thread, character, place, held.profile, held.kit) }?;
        drop_held(thread);
        Ok(())
    }

    /// The player shown draws the window's kit held ([`Asked::hold`]): the shown copy becomes the
    /// held profile (its kit's revision patch 48's: the server's answer then finds it shown),
    /// the shown skin's part records kept.
    pub fn mirror_held(&self) -> Result<(), NotMade> {
        let (thread, character) = (self.thread, self.character);
        let held = HELD.get(thread).ok_or(NotMade::NoLobby)?;
        // SAFETY: the own character's frame, on the lobby's thread; the held profile is ours;
        // the mirror's own conditions are its own.
        let mirrored = unsafe {
            let parts = parts_of(character.copies().at(usize::from(*character.shown() % 3)));
            mirror(character, held.profile, held.kit, parts)
        };
        drop_held(thread);
        mirrored
    }

    /// The window's kit held while a player was made ([`Asked::hold`]) is made now, the game's
    /// own way, as its click would have had it made: setup_profile with the held profile (patch
    /// 32's find gives it the kit that holds the window's weapon, patch 48's leaves a profile
    /// that is not the account's as it is).
    pub fn cook_held(&self) -> Result<(), NotMade> {
        let thread = self.thread;
        let held = HELD.get(thread).ok_or(NotMade::NoLobby)?;
        // SAFETY: the held profile is ours, alive through the call (setup_profile copies it).
        let made = unsafe { self.setup_ours(held.profile, held.kit) };
        drop_held(thread);
        made
    }

    /// A player of the window's kit with one module changed is made ahead, to be kept: a copy of
    /// the shown copy (the window's kit as shown) whose item `host` holds `records`, given to
    /// the game's setup_profile as [`Character::cook_player`] gives one. The records are those
    /// patch 48's apply makes of the module's click (weapon_kit's `Logical`), each dict id an
    /// item the account has or the scope's variant the dictionary holds.
    pub fn cook_module(&self, kit: Kit, host: u32, records: &Records) -> Result<(), NotMade> {
        let character = self.character;
        // SAFETY: the own character's frame, on the lobby's thread; the shown copy is a live
        // profile (read only); the copy is ours, its records written before anything reads it.
        unsafe {
            if *character.query() != u32::MAX {
                return Err(NotMade::NoQuery);
            }
            let shown = character.copies().at(usize::from(*character.shown() % 3));
            let copy = ProfileCopy::duplicate(shown).map_err(|_| NotMade::NoMemory)?;
            let count = usize::from(*copy.0.item_count()).min(ITEMS);
            let record = (0..count).map(|i| copy.0.items().at(i)).find(|r| *r.id() == host).ok_or(NotMade::NoItem)?;
            if !super::upgrades::set_records(record, records.as_slice()) {
                return Err(NotMade::Full);
            }
            self.setup_ours(copy.0, kit)
        }
    }

    /// The game's setup_profile with a profile of ours: it copies it into the character's next
    /// copy and asks for the player (class 54h), never its early return.
    ///
    /// # Safety
    /// `profile` is a live constructed profile, alive for the call.
    unsafe fn setup_ours(&self, profile: raw::PlayerProfile, kit: Kit) -> Result<(), NotMade> {
        let (thread, character) = (self.thread, self.character);
        // SAFETY: the own character's frame, on the lobby's thread; the game's own setup_profile
        // as the lobby's refresh calls it (0x222A42).
        unsafe {
            if *character.query() != u32::MAX {
                return Err(NotMade::NoQuery);
            }
            *character.last_kit_id() = !*profile.kit_ids().at(kit.index()).id();
            COOKING_PLAYER.set(thread, true);
            raw::engine_lobby_character_setup_profile(Some(profile), Some(character), u32::from(kit.0));
            COOKING_PLAYER.set(thread, false);
            if *character.query() == u32::MAX {
                return Err(NotMade::NoQuery);
            }
        }
        Ok(())
    }

    /// Asks for a whole player of `target`, the game's own way: setup_profile copies our profile
    /// into the character's next copy and asks for the player (class 54h); on_player_ready comes
    /// with it ([`ready`]). Only while the game makes none ([`Frame::making_player`]).
    pub fn cook_player(&self, target: &Target) -> Result<(), NotMade> {
        // SAFETY: the own character's frame, on the lobby's thread; the profile is ours, alive
        // for the call (setup_profile copies it); the game's own setup_profile as the lobby's
        // refresh calls it (0x222A42).
        unsafe {
            let account = self.menu.account_profile().ok_or(NotMade::NoLobby)?;
            if *self.character.query() != u32::MAX {
                return Err(NotMade::NoQuery);
            }
            let profile = build(account, target)?;
            self.setup_ours(profile.0, target.kit)
        }
    }

    /// Asks for a whole player of `target` to be kept, by a query of ours beside the character's
    /// (the same request setup_profile makes, 0x284BDF..0x284CB7, from a profile of ours that
    /// becomes the player's own): the character's query stays free, so a click's player never
    /// waits for one made ahead. Its end is taken by [`ahead_player_end`]. One at a time.
    pub fn cook_player_ahead(&self, target: &Target) -> Result<(), NotMade> {
        let thread = self.thread;
        if AHEAD_COOK.get(thread).is_some() || AHEAD_ENDED.get(thread).is_some() {
            return Err(NotMade::NoQuery);
        }
        // SAFETY: the menu's account, live on its thread.
        let profile = unsafe { build(self.menu.account_profile().ok_or(NotMade::NoLobby)?, target) }?;
        let serial = SERIAL.get(thread).wrapping_add(1).max(1);
        SERIAL.set(thread, serial);
        // SAFETY: our profile, alive until the player made of it goes (`ahead_player_shim`, then
        // the player's own); the own character's menu and words, on the lobby's thread.
        if unsafe { query_player(self.menu, self.character, profile.0, target.kit, serial) }.is_none() {
            return Err(NotMade::NoQuery);
        }
        let at = super::clock::counter(thread);
        AHEAD_COOK.set(thread, Some(Cooking { serial, profile: ManuallyDrop::new(profile).0 }));
        AHEAD_ASKED.set(thread, at);
        hurry(thread);
        Ok(())
    }
}

/// The player kept at `place` (made ahead, never spawned) is shown, the game's own swap: the
/// character's next copy becomes `copy` (the game makes it the shown copy: what its readers take
/// for the kit shown, `kit` its kit), and the game's on_player_ready (0x284F20) is called with a
/// result of ours that holds the player: it takes the shown player out, lets it go and spawns
/// this one, reading nothing else of the result (its first resource, +12Ch, 0x284FB5). The
/// player goes to the players we own, which `sweep` lets go after the game's last reference.
/// Only while the game makes no player.
///
/// # Safety
/// On the lobby's thread, the lobby menu's own character; `copy` a live constructed profile that
/// no player is on, alive for the call.
unsafe fn show(thread: &Thread, character: raw::LobbyCharacter, place: usize, copy: raw::PlayerProfile, kit: Kit) -> Result<(), NotMade> {
    // SAFETY: the caller's. The next copy has no player on it (every player of ours is on a
    // profile of its own); the kept player was never spawned and its reference of ours moves to
    // the owned ones.
    unsafe {
        if *character.query() != u32::MAX {
            return Err(NotMade::NoQuery);
        }
        let mut kept = AHEAD.get(thread);
        let own = kept.get_mut(place).and_then(Option::take).ok_or(NotMade::NoLobby)?;
        AHEAD.set(thread, kept);
        let mut owned = OWN.get(thread);
        let Some(room) = owned.iter().position(Option::is_none) else {
            // no place to remember it: it is let go instead of shown
            let_player_go(own);
            return Err(NotMade::NoMemory);
        };
        let next = character.copies().at(usize::from((*character.shown() + 1) % 3));
        if next != copy {
            raw::engine_profile_assign(Some(next), Some(copy));
        }
        *character.last_kit_id() = *copy.kit_ids().at(kit.index()).id();
        *character.kit() = kit.0;
        QUERIED.set(thread, Some(kit));
        if let Some(room) = owned.get_mut(room) {
            *room = Some(own);
        }
        OWN.set(thread, owned);
        let mut result = raw::QueriesResultStorage::zeroed();
        result.handle().set_player(Some(own.player));
        SHOWING.set(thread, true);
        raw::engine_lobby_character_on_player_ready(Some(character), Some(result.handle()));
        SHOWING.set(thread, false);
    }
    Ok(())
}

/// The window's kit asked while the character's player was being made ([`Asked::hold`]): a
/// profile of ours and its kit, until it is shown or made.
#[derive(Clone, Copy)]
struct Held {
    profile: raw::PlayerProfile,
    kit: Kit,
}

static HELD: GameCell<Option<Held>> = GameCell::new(None);

/// The held kit goes (its profile freed: nothing reads it, setup_profile and the swap copied it).
fn drop_held(thread: &Thread) {
    if let Some(held) = HELD.get(thread) {
        HELD.set(thread, None);
        // SAFETY: our copy, read only by the calls that took it and are over.
        drop(ProfileCopy(held.profile));
    }
}

/// Every player made ahead and kept is let go (an upgrade window closed: they draw its kit).
pub fn forget_players(thread: &Thread) {
    drop_held(thread);
    let players = AHEAD.get(thread);
    AHEAD.set(thread, [None; PLAYERS]);
    for own in players.into_iter().flatten() {
        let_go_or_orphan(thread, own);
    }
}

/// # Safety
/// `profile` stays alive and unwritten until the query's callback ran.
unsafe fn query_skin(profile: raw::PlayerProfile, kit: Kit, serial: u32) -> Option<u32> {
    let allocator = super::gun_cook::allocator()?;
    let mut callback = raw::QueryCallbackStorage::zeroed();
    let mut variant = raw::SkinVariantStorage::zeroed();
    let mut request = raw::ResourceRequestStorage::zeroed();
    // SAFETY: our rooms, on this stack for the call; the query copies the request, the user data
    // (by the variant's +28h) and the callback before it returns; the profile is the caller's.
    unsafe {
        let v = variant.handle();
        *v.vtable() = raw::image::SKIN_VARIANT_VTABLE;
        v.set_profile(Some(profile));
        *v.kit() = kit.0;
        *v.part_records() = 1;
        v.set_this(Some(v));
        *v.type_id() = raw::engine_skin_variant_type();
        let q = request.handle();
        q.set_path(raw::image::COMBINED_SKIN_REQUEST as usize as *mut u8);
        *q.class() = SKIN_CLASS;
        let member = skinned_entry as unsafe extern "thiscall" fn(u32, u32) as *const core::ffi::c_void;
        let callback = raw::engine_bind_member_callback(Some(callback.handle()), member, 0, serial, 0);
        let mut user = v.address() as usize as *mut core::ffi::c_void;
        let callback = callback.map_or(core::ptr::null_mut(), |c| c.address() as usize as *mut core::ffi::c_void);
        let query = raw::engine_query_resources(q.address() as usize as *const core::ffi::c_void, 1, callback, allocator,
            (&mut user as *mut *mut core::ffi::c_void).cast(), core::ptr::null_mut(), 1);
        (query != u32::MAX).then_some(query)
    }
}

/// The class of setup_profile's player request.
const PLAYER_CLASS: u32 = 0x54;

/// The player request setup_profile makes (0x284BDF..0x284CB7), with `profile` (ours) in place of
/// the character's next copy and a callback of ours ([`ahead_player_entry`]) in place of
/// on_player_ready.
///
/// # Safety
/// `menu` and `character` are the lobby menu and its own character, on its thread; `profile`
/// stays alive and unwritten while the player made of it lives.
unsafe fn query_player(menu: raw::LobbyMenu, character: raw::LobbyCharacter, profile: raw::PlayerProfile, kit: Kit,
                       serial: u32) -> Option<u32> {
    let allocator = super::gun_cook::allocator()?;
    let mut callback = raw::QueryCallbackStorage::zeroed();
    let mut variant = raw::PlayerVariantStorage::zeroed();
    let mut request = raw::ResourceRequestStorage::zeroed();
    // SAFETY: our rooms, on this stack for the call; the query copies the request, the user data
    // (by the variant's +28h, as 0x2850E0 makes it) and the callback before it returns; the
    // character's words read as setup_profile reads them.
    unsafe {
        let dictionary = menu.game().and_then(|game| game.dictionary())?;
        // as setup_profile marks the copy it asks with (0x284BF5, 0x284BFC): not the local
        // player's (player creation reads it, 0x2D6A14)
        *profile.local() = 0;
        *profile.lobby_flag() = 1;
        let v = variant.handle();
        *v.vtable() = raw::image::PLAYER_VARIANT_VTABLE;
        v.set_profile(Some(profile));
        v.set_menu(Some(menu));
        *v.context() = *character.context();
        v.set_dictionary(Some(dictionary));
        *v.kit() = kit.0;
        *v.part_records() = 1;
        v.set_this(Some(v));
        *v.type_id() = raw::engine_player_variant_type();
        let q = request.handle();
        q.set_path(raw::image::PLAYER_REQUEST as usize as *mut u8);
        *q.class() = PLAYER_CLASS;
        let member = ahead_player_entry as unsafe extern "thiscall" fn(u32, u32) as *const core::ffi::c_void;
        // no callback, no end: then no query
        let callback = raw::engine_bind_member_callback(Some(callback.handle()), member, 0, serial, 0)?;
        let mut user = v.address() as usize as *mut core::ffi::c_void;
        let callback = callback.address() as usize as *mut core::ffi::c_void;
        let query = raw::engine_query_resources(q.address() as usize as *const core::ffi::c_void, 1, callback, allocator,
            (&mut user as *mut *mut core::ffi::c_void).cast(), core::ptr::null_mut(), 1);
        (query != u32::MAX).then_some(query)
    }
}

/// The player query of ours in the making, and the profile it is made of.
static AHEAD_COOK: GameCell<Option<Cooking>> = GameCell::new(None);
/// The counter when it was asked for.
static AHEAD_ASKED: GameCell<u64> = GameCell::new(0);
/// How it ended, until the patch's next frame takes it.
static AHEAD_ENDED: GameCell<Option<PlayerEnd>> = GameCell::new(None);
/// Players of ours whose query was asked before the lobby let its players go (a match, the
/// unload): one reference of each ours, let go at the lobby's next frame or its unload, when the
/// query's result no longer holds one; and the profiles of such queries not ended yet.
static AHEAD_ORPHANS: GameCell<[Option<Own>; 2]> = GameCell::new([None; 2]);
static AHEAD_ORPHAN_COOKS: GameCell<[Option<Cooking>; 2]> = GameCell::new([None; 2]);

#[derive(Clone, Copy)]
enum PlayerEnd {
    /// Made, `ms` tenths after it was asked for: one reference ours, on its own profile.
    Made { own: Own, tenths: u32 },
    Failed,
}

/// How a player query of ours ended ([`Character::cook_player_ahead`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerAheadEnd {
    /// Made, in this many tenths of a ms: [`keep_ahead_player`] takes it.
    Made(u32),
    Failed,
}

/// The member the player query's callback calls (thiscall, as [`skinned_entry`]).
#[unsafe(naked)]
unsafe extern "thiscall" fn ahead_player_entry(_object: u32, _result: u32) {
    core::arch::naked_asm!(
        "push ebp",
        "mov ebp, esp",
        "and esp, -16",
        "sub esp, 8",
        "push dword ptr [ebp + 8]",
        "push ecx",
        "call {shim}",
        "leave",
        "ret 4",
        shim = sym ahead_player_shim,
    )
}

/// A player query of ours ended, run by dispatch_callbacks on the lobby's thread: the player
/// (one reference taken; the result lets its own go after this) waits for the patch's next
/// frame. Nothing of the scene is touched; nothing is spawned.
extern "C" fn ahead_player_shim(serial: u32, result: Option<raw::QueriesResult>) {
    // SAFETY: only ahead_player_entry calls this, from the boost invoker run by dispatch_callbacks
    // on the game's thread that queried.
    let thread = unsafe { Thread::new() };
    // SAFETY: the result is alive through the callback; its player is the result's, one
    // reference taken for us here.
    let player = unsafe {
        result.filter(|r| *r.count() == 1).and_then(|r| r.player()).inspect(|player| {
            AtomicU32::from_ptr(player.references()).fetch_add(1, Ordering::AcqRel);
        })
    };
    let mut orphans = AHEAD_ORPHAN_COOKS.get(&thread);
    if let Some(orphan) = orphans.iter_mut().find(|o| o.is_some_and(|o| o.serial == serial)).and_then(Option::take) {
        AHEAD_ORPHAN_COOKS.set(&thread, orphans);
        match player {
            Some(player) => orphan_player(&thread, Own { player, profile: orphan.profile }),
            // SAFETY: no player was made of it: the profile is ours alone.
            None => drop(ProfileCopy(orphan.profile)),
        }
        return;
    }
    let Some(cooking) = AHEAD_COOK.get(&thread).filter(|c| c.serial == serial) else { return };
    AHEAD_COOK.set(&thread, None);
    let end = match player {
        Some(player) => {
            let ticks = super::clock::counter(&thread).wrapping_sub(AHEAD_ASKED.get(&thread));
            let tenths = super::clock::divide(ticks.saturating_mul(10_000), super::clock::frequency(&thread).max(1));
            PlayerEnd::Made { own: Own { player, profile: cooking.profile }, tenths: u32::try_from(tenths).unwrap_or(u32::MAX) }
        }
        None => {
            // SAFETY: no player was made of it: the profile is ours alone.
            drop(ProfileCopy(cooking.profile));
            PlayerEnd::Failed
        }
    };
    AHEAD_ENDED.set(&thread, Some(end));
}

/// A made player of ours nobody will show: let go when the query's result no longer holds it.
fn orphan_player(thread: &Thread, own: Own) {
    let mut orphans = AHEAD_ORPHANS.get(thread);
    match orphans.iter_mut().find(|room| room.is_none()) {
        Some(room) => *room = Some(own),
        None => {
            // no room: our reference goes now, its profile is left to it (never freed)
            // SAFETY: our reference, let go once.
            unsafe { release_player(own.player) };
            super::log::line(&[super::log::Piece::Text("lobby dress: a player's profile left to it (never freed)")]);
        }
    }
    AHEAD_ORPHANS.set(thread, orphans);
}

/// A never-spawned player of ours goes now when our reference is its last (the query's result
/// that made it gone), else at the next [`sweep_orphans`]: its profile is never freed while the
/// player lives.
fn let_go_or_orphan(thread: &Thread, own: Own) {
    // SAFETY: our reference keeps the player alive; its count read only.
    let last = unsafe { AtomicU32::from_ptr(own.player.references()).load(Ordering::Acquire) } == 1;
    if last {
        // SAFETY: our reference is the last and the player was never spawned: it goes now, and
        // its profile after it.
        unsafe { let_player_go(own) };
    } else {
        orphan_player(thread, own);
    }
}

/// The orphaned players of ours go, each when our reference is its last (the query's result
/// gone), then its profile.
pub fn sweep_orphans(thread: &Thread) {
    let mut orphans = AHEAD_ORPHANS.get(thread);
    for room in orphans.iter_mut() {
        let Some(own) = *room else { continue };
        // SAFETY: our reference keeps the player alive; when it is the only one nothing else can
        // take another (the player was never spawned), so it goes now, and its profile after it.
        unsafe {
            if AtomicU32::from_ptr(own.player.references()).load(Ordering::Acquire) == 1 {
                let_player_go(own);
                *room = None;
            }
        }
    }
    AHEAD_ORPHANS.set(thread, orphans);
}

/// The last player query of ours' end, when it ended since the last call. A made player stays
/// with the runtime until [`keep_ahead_player`] takes it.
pub fn ahead_player_end(thread: &Thread) -> Option<PlayerAheadEnd> {
    match AHEAD_ENDED.get(thread)? {
        PlayerEnd::Made { tenths, .. } => Some(PlayerAheadEnd::Made(tenths)),
        PlayerEnd::Failed => {
            AHEAD_ENDED.set(thread, None);
            Some(PlayerAheadEnd::Failed)
        }
    }
}

/// The made player of ours is kept at `place` (what was there is let go), never spawned, to be
/// shown by [`Character::show_kept`]; without a place it is let go.
pub fn keep_ahead_player(thread: &Thread, place: Option<usize>) {
    let Some(PlayerEnd::Made { own, .. }) = AHEAD_ENDED.get(thread) else { return };
    AHEAD_ENDED.set(thread, None);
    let mut kept = AHEAD.get(thread);
    let old = match place.and_then(|place| kept.get_mut(place)) {
        Some(room) => room.replace(own),
        None => Some(own),
    };
    AHEAD.set(thread, kept);
    if let Some(old) = old {
        let_go_or_orphan(thread, old);
    }
}

/// The player query of ours and a made player not taken are let go (the lobby lets its players
/// go): the query, left to end alone, leaves its player to [`sweep_orphans`].
fn forget_ahead_player(thread: &Thread) {
    keep_ahead_player(thread, None);
    AHEAD_ENDED.set(thread, None);
    if let Some(cooking) = AHEAD_COOK.get(thread) {
        AHEAD_COOK.set(thread, None);
        let mut orphans = AHEAD_ORPHAN_COOKS.get(thread);
        match orphans.iter_mut().find(|room| room.is_none()) {
            Some(room) => *room = Some(cooking),
            // no room: its profile is never freed (its cook and its player may still read it)
            None => super::log::line(&[super::log::Piece::Text("lobby dress: a player's profile left (never freed)")]),
        }
        AHEAD_ORPHAN_COOKS.set(thread, orphans);
    }
}

/// The member the boost callback calls (thiscall: ECX the object, the queries_result on the
/// stack, `ret 4`), as gun_cook's: the stack aligned for Rust, then [`skinned_shim`].
#[unsafe(naked)]
unsafe extern "thiscall" fn skinned_entry(_object: u32, _result: u32) {
    core::arch::naked_asm!(
        "push ebp",
        "mov ebp, esp",
        "and esp, -16",
        "sub esp, 8",
        "push dword ptr [ebp + 8]",
        "push ecx",
        "call {shim}",
        "leave",
        "ret 4",
        shim = sym skinned_shim,
    )
}

/// A skin query's end, run by dispatch_callbacks on the game's thread that asked (the lobby's):
/// its profile goes; the skin (one reference taken) waits for the patch's next frame. Nothing of
/// the scene is touched here. A query of before an unload leaves nothing.
extern "C" fn skinned_shim(serial: u32, result: Option<raw::QueriesResult>) {
    // SAFETY: only skinned_entry calls this, from the boost invoker run by dispatch_callbacks on
    // the game's thread that queried.
    let thread = unsafe { Thread::new() };
    let mut orphans = ORPHANS.get(&thread);
    if let Some(orphan) = orphans.iter_mut().find(|o| o.is_some_and(|o| o.serial == serial)) {
        // SAFETY: the orphan's profile was ours and its query ended.
        drop(orphan.take().map(|o| ProfileCopy(o.profile)));
        ORPHANS.set(&thread, orphans);
        return;
    }
    let Some(cooking) = COOKING.get(&thread).filter(|c| c.serial == serial) else { return };
    COOKING.set(&thread, None);
    // SAFETY: the result is alive through the callback; the skin is the result's, one reference
    // taken for us; the profile is ours, its cook over.
    let end = unsafe {
        let made = result.filter(|r| *r.count() == 1).and_then(|r| r.results().at(0).player_model());
        let parts = parts_of(cooking.profile);
        drop(ProfileCopy(cooking.profile));
        match made {
            Some(model) => {
                AtomicU32::from_ptr(model.references()).fetch_add(1, Ordering::AcqRel);
                End::Made { skin: Skin { model, parts, waits: Waits::Fresh }, at: super::clock::counter(&thread) }
            }
            None => End::Failed,
        }
    };
    if let Some(End::Made { skin, .. }) = ENDED.get(&thread) {
        // SAFETY: a made skin nobody took: its reference is still ours.
        unsafe { let_go(skin) };
    }
    ENDED.set(&thread, Some(end));
}

/// How a skin query of ours ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinEnd {
    /// Made, at this counter: [`keep`] takes it.
    Made(u64),
    Failed,
}

/// The last skin query's end, when it ended since the last call. A made skin stays with the
/// runtime until [`keep`] takes it.
pub fn skin_end(thread: &Thread) -> Option<SkinEnd> {
    match ENDED.get(thread)? {
        End::Made { at, .. } => Some(SkinEnd::Made(at)),
        End::Failed => {
            ENDED.set(thread, None);
            Some(SkinEnd::Failed)
        }
    }
}

/// The made skin goes into kept place `place` (what was there is let go); without a place it
/// is let go.
pub fn keep(thread: &Thread, place: Option<usize>) {
    let Some(End::Made { skin, .. }) = ENDED.get(thread) else { return };
    ENDED.set(thread, None);
    let mut kept = KEPT.get(thread);
    let old = match place.and_then(|place| kept.get_mut(place)) {
        Some(room) => room.replace(skin),
        None => Some(skin),
    };
    KEPT.set(thread, kept);
    if let Some(old) = old {
        // SAFETY: a reference we held, let go once.
        unsafe { let_go(old) };
    }
}

/// A parked skin is taken out of the scene it was parked in; one that waits out of it is left.
///
/// # Safety
/// On the lobby's thread, while the lobby menu's world lives (every skin is let go at the menu's
/// deactivation and at its unload, before its world goes: [`hidden`], [`unload`]).
unsafe fn unpark(skin: Skin) {
    if let Waits::Parked { renderer, world } = skin.waits {
        // SAFETY: the renderer and world it was added with (`Character::park`), alive by the
        // caller's word; remove_model as a visual's remove calls it (0x285FEB).
        unsafe { raw::engine_remove_model(Some(renderer), Some(skin.model.scene_ref()), Some(world.scene())) };
    }
}

/// A skin of ours goes: out of the scene when it is parked there, then its reference.
///
/// # Safety
/// One reference of the skin's model is ours; [`unpark`]'s.
unsafe fn let_go(skin: Skin) {
    // SAFETY: the caller's.
    unsafe {
        unpark(skin);
        release(skin.model);
    }
}

/// The renderer's frame counts (a model instance's +110h) of a swap's two skins, as the swap
/// found them: the one put on (last seen when it was last worn; 0: never) and the one taken off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastSeen {
    pub on: u32,
    pub off: u32,
}

/// A model instance's +110h above every frame count: seen, until the renderer's first look at
/// the model writes its own (stage_visibility 0x1B6ABB).
const SEEN_UNTIL_DRAWN: u32 = u32::MAX;

/// The shown player `player`'s model `old` out of the scene and `model` (whose reference the
/// player takes) in, its material moved over as add_model appends it. The new model counts as
/// seen: player::mt_draw makes no bones for a model the renderer did not see in its last frame
/// (0x247513, 0x24757C), and a kept skin was last seen when it was last worn, so it would be
/// drawn a frame or two in the pose it was left in, the weapon at the player's root.
///
/// # Safety
/// `player` is inserted in `world`'s scene, `old` its model; `renderer` the world's.
unsafe fn swap_model(player: raw::Player, old: raw::PlayerModel, model: raw::PlayerModel, world: raw::GameWorld,
                     renderer: raw::SceneRenderer) -> LastSeen {
    // SAFETY: the caller's. A model's render instance lives with the model; its +110h is a word
    // the renderer's thread exchanges and the game's reads.
    unsafe {
        let stamp = |model: raw::PlayerModel| model.scene_ref().instance().map(|instance| AtomicU32::from_ptr(instance.seen()));
        let last = LastSeen {
            on: stamp(model).map_or(0, |seen| seen.swap(SEEN_UNTIL_DRAWN, Ordering::AcqRel)),
            off: stamp(old).map_or(0, |seen| seen.load(Ordering::Acquire)),
        };
        raw::engine_player_remove_models(Some(player));
        if player.material().is_some() {
            for pass in 0..2 {
                raw::engine_remove_model_material(Some(renderer), Some(old.scene_ref()), Some(player.material_slot()), pass);
            }
        }
        player.set_model(Some(model));
        let transform = player.transform().cast_const();
        raw::engine_add_model(Some(renderer), Some(model.scene_ref()), Some(world.scene()), transform, transform);
        if player.material().is_some() {
            for pass in 0..2 {
                raw::engine_append_model_material(Some(renderer), Some(model.scene_ref()), Some(player.material_slot()), pass);
            }
        }
        last
    }
}

/// # Safety
/// One reference of `model` is ours.
unsafe fn release(model: raw::PlayerModel) {
    // SAFETY: the caller's reference; the game's own release at 0 (0x0E0210).
    unsafe {
        let refs = model.references();
        if AtomicU32::from_ptr(refs).fetch_sub(1, Ordering::AcqRel) == 1 {
            raw::engine_release_player_model(Some(model), refs);
        }
    }
}

/// The kit of the player the game is making for the lobby's own character (the character's own
/// byte is written by every setup_profile that waits behind it too).
static QUERIED: GameCell<Option<Kit>> = GameCell::new(None);

/// setup_profile asked for a player (at `lobby_dress.query`): its kit kept for [`ready`]. False
/// for another character.
pub fn queried(ctx: &Context<'_>) -> bool {
    // SAFETY: the site's EBX, setup_profile's character, on the lobby's thread; its kit byte is
    // the one the query was just made with (0x284BEB).
    unsafe {
        let Some((_, character)) = own_character(raw::site::lobby_dress_query::character(ctx)) else { return false };
        QUERIED.set(ctx.thread(), Kit::of(u32::from(*character.kit())));
    }
    hurry(ctx.thread());
    true
}

/// The player a query made for the lobby's own character, while on_player_ready's hook runs,
/// before the game spawns it.
pub struct MadePlayer<'c> {
    character: raw::LobbyCharacter,
    player: raw::Player,
    thread: &'c Thread,
}

/// on_player_ready for the lobby's own character, at `lobby_dress.ready`.
pub enum Ready<'c> {
    /// The player was let go while it was made (the lobby's unload): the game shows nothing.
    Cancelled,
    /// A player was made from the copy after the shown one: what it draws (None: not readable).
    Made { lent: bool, shows_player: bool, made: Option<Target>, player: MadePlayer<'c> },
    /// Our own call with a player made ahead ([`Character::show_kept`]): the game shows it.
    Kept,
}

pub fn ready<'c>(ctx: &'c Context<'_>, face: u8) -> Option<Ready<'c>> {
    use raw::site::lobby_dress_ready as site;
    // SAFETY: the site is on_player_ready's start, on the lobby's thread: ECX the character,
    // ESP+4 the query's result, live for the call; the copy after the shown one is the one the
    // player was made from (setup_profile 0x284BD6).
    unsafe {
        let (_, character) = own_character(site::character(ctx))?;
        if SHOWING.get(ctx.thread()) {
            return Some(Ready::Kept);
        }
        if *character.cancelled() != 0 {
            return Some(Ready::Cancelled);
        }
        let player = site::frame(ctx)?.result()?.player()?;
        let born = character.copies().at(usize::from((*character.shown() + 1) % 3));
        Some(Ready::Made {
            lent: *character.workbench() != 0,
            shows_player: character.player().is_some(),
            made: QUERIED.get(ctx.thread()).and_then(|kit| target_of(born, kit, face)),
            player: MadePlayer { character, player, thread: ctx.thread() },
        })
    }
}

/// A player of ours: one reference of it, and the profile made for it at its birth, which
/// nothing writes while the player lives.
#[derive(Clone, Copy)]
struct Own {
    player: raw::Player,
    profile: raw::PlayerProfile,
}

/// The players of ours alive: the shown one, and those the game let go whose last reference
/// we have not seen go yet.
const OWNED: usize = 4;
static OWN: GameCell<[Option<Own>; OWNED]> = GameCell::new([None; OWNED]);

/// The players made ahead and never spawned: each on a profile of its own, one reference of
/// each ours, until it is shown ([`Character::show_kept`]) or let go.
static AHEAD: GameCell<[Option<Own>; PLAYERS]> = GameCell::new([None; PLAYERS]);
/// Set while [`Character::show_kept`] calls the game's on_player_ready.
static SHOWING: GameCell<bool> = GameCell::new(false);

/// # Safety
/// One reference of the player is ours, it was never spawned, and its profile is its own.
unsafe fn let_player_go(own: Own) {
    // SAFETY: the caller's: our reference is the last, so the player goes now and nothing reads
    // its profile after it.
    unsafe {
        release_player(own.player);
        drop(ProfileCopy(own.profile));
    }
}

impl MadePlayer<'_> {
    /// The made player is kept at `place` and not shown: put on a profile of its own, as
    /// [`MadePlayer::own`] does, with one reference of ours; the caller leaves on_player_ready by
    /// its `dropped` exit, so the game spawns nothing. What was kept there is let go. False: no
    /// memory or no such place: the player goes with the query's result.
    pub fn keep(self, place: usize) -> bool {
        let (thread, character, player) = (self.thread, self.character, self.player);
        // SAFETY: the made player is the query's result's (`ready`), not spawned; its query ended
        // (this is its callback) and no setup_profile waits behind it; its profile is the copy it
        // was made from until ours replaces it.
        unsafe {
            *character.query() = u32::MAX;
            *character.waiting() = 0;
            let mut kept = AHEAD.get(thread);
            let Some(room) = kept.get_mut(place) else { return false };
            let born = character.copies().at(usize::from((*character.shown() + 1) % 3));
            let Ok(copy) = ProfileCopy::duplicate(born) else { return false };
            let profile = ManuallyDrop::new(copy).0;
            player.set_profile(Some(profile));
            AtomicU32::from_ptr(player.references()).fetch_add(1, Ordering::AcqRel);
            if let Some(old) = room.replace(Own { player, profile }) {
                let_player_go(old);
            }
            AHEAD.set(thread, kept);
        }
        true
    }

    /// The made player is put on a profile of its own, a copy of the one it was made from: the
    /// pair its inventory is, for its whole life. Out of an upgrade window (`lent` false) a
    /// setup_profile a window left waiting is not made after it. False: no memory; the player
    /// stays on the character's copy, which is then never written while it is shown ([`mirror`]).
    pub fn own(self, lent: bool) -> bool {
        let (thread, character, player) = (self.thread, self.character, self.player);
        // SAFETY: the made player is the query's result's (`ready`), not spawned yet; its profile
        // is the copy it was made from. Our reference keeps it alive until `sweep` sees it is the
        // last.
        unsafe {
            if !lent {
                *character.waiting() = 0;
            }
            let born = character.copies().at(usize::from((*character.shown() + 1) % 3));
            let Ok(copy) = ProfileCopy::duplicate(born) else { return false };
            let profile = ManuallyDrop::new(copy).0;
            player.set_profile(Some(profile));
            AtomicU32::from_ptr(player.references()).fetch_add(1, Ordering::AcqRel);
            let mut owned = OWN.get(thread);
            if owned.iter().all(Option::is_some) {
                // every place holds a player something else still keeps: the oldest's profile is
                // left to it for good (never freed, never written)
                if let Some(oldest) = owned.first().copied().flatten() {
                    release_player(oldest.player);
                }
                owned.rotate_left(1);
                if let Some(last) = owned.last_mut() {
                    *last = None;
                }
                super::log::line(&[super::log::Piece::Text("lobby dress: a player's profile left to it (never freed)")]);
            }
            if let Some(room) = owned.iter_mut().find(|room| room.is_none()) {
                *room = Some(Own { player, profile });
            }
            OWN.set(thread, owned);
        }
        true
    }

    /// The made player is not shown: the character makes none any more, and the caller leaves
    /// on_player_ready by its `dropped` exit; the player goes with the query's result, as one let
    /// go while it was made does.
    pub fn let_go(self) {
        // SAFETY: the site's character, on the lobby's thread: its query ended (this is its
        // callback), and no setup_profile waits behind it any more.
        unsafe {
            *self.character.query() = u32::MAX;
            *self.character.waiting() = 0;
        }
    }
}

/// The players of ours other than `shown` whose only reference left is ours go, and their
/// profiles after them: nothing can read those any more.
///
/// # Safety
/// On the lobby's thread; `shown` is the character's player.
unsafe fn sweep(thread: &Thread, shown: Option<raw::Player>) {
    let mut owned = OWN.get(thread);
    let mut gone = false;
    for room in owned.iter_mut() {
        let Some(own) = *room else { continue };
        // SAFETY: our reference keeps the player alive; when it is the only one, no other
        // holder exists to take another, so letting it go destroys the player now.
        unsafe {
            if Some(own.player) == shown || AtomicU32::from_ptr(own.player.references()).load(Ordering::Acquire) != 1 {
                continue;
            }
            release_player(own.player);
            drop(ProfileCopy(own.profile));
        }
        *room = None;
        gone = true;
    }
    if gone {
        OWN.set(thread, owned);
    }
}

/// # Safety
/// One reference of `player` is ours.
unsafe fn release_player(player: raw::Player) {
    // SAFETY: the caller's reference; the game's own release at 0 (0x0E0210).
    unsafe {
        let refs = player.references();
        if AtomicU32::from_ptr(refs).fetch_sub(1, Ordering::AcqRel) == 1 {
            raw::engine_release_object(Some(player), refs);
        }
    }
}

/// Every kept skin and a made one not taken are let go, and a skin being made is left to end
/// alone (its skin let go at its end).
fn forget(thread: &Thread) {
    keep(thread, None);
    ENDED.set(thread, None);
    let kept = KEPT.get(thread);
    KEPT.set(thread, [None; KEEP]);
    for skin in kept.into_iter().flatten() {
        // SAFETY: each a reference we held; the lobby's world lives (the callers' sites).
        unsafe { let_go(skin) };
    }
    forget_players(thread);
    forget_ahead_player(thread);
    if let Some(cooking) = COOKING.get(thread) {
        COOKING.set(thread, None);
        let mut orphans = ORPHANS.get(thread);
        match orphans.iter_mut().find(|room| room.is_none()) {
            Some(room) => *room = Some(cooking),
            // no room: its profile is never freed (its cook may still read it)
            None => super::log::line(&[super::log::Piece::Text("lobby dress: a skin's profile left (never freed)")]),
        }
        ORPHANS.set(thread, orphans);
    }
}

/// A match is connected to, its load about to begin, the lobby menu still shown and its world
/// alive: every kept skin is let go (a parked one out of the scene first), and a skin being made
/// is left to end alone.
pub fn leaving(thread: &Thread) {
    forget(thread);
}

/// The lobby menu is no longer the active scene (`lobby_menu.deactivate`: a match entered; the
/// menu and its character stay loaded): the skins kept are let go, the match needs the memory.
/// False without a menu.
pub fn hidden(ctx: &Context<'_>) -> bool {
    // SAFETY: the site's ECX, the lobby menu, on its thread.
    if unsafe { raw::site::lobby_menu_deactivate::menu(ctx) }.is_none() {
        return false;
    }
    forget(ctx.thread());
    sweep_orphans(ctx.thread());
    true
}

/// The lobby menu's unload (`lobby_dress.unload`, the game's exit, after the game let the
/// character's player go): nothing kept, and the players of ours go with their profiles. False
/// for another character.
pub fn unload(ctx: &Context<'_>) -> bool {
    let thread = ctx.thread();
    // SAFETY: the site's ESI, the menu's own character, its player already let go by the game.
    unsafe {
        if own_character(raw::site::lobby_dress_unload::character(ctx)).is_none() {
            return false;
        }
        sweep(thread, None);
    }
    forget(thread);
    sweep_orphans(thread);
    true
}

pub fn shown_character(ctx: &Context<'_>) -> bool {
    // SAFETY: the site's EBX, on_player_ready's character.
    unsafe { own_character(raw::site::lobby_timing_shown::character(ctx)).is_some() }
}

/// The counter until which the resources' threads' waits are short (0: not), see [`hurry`].
static HURRY_UNTIL: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
/// A hurried wait, ms.
const HURRIED_WAIT: u32 = 2;
/// How long the waits stay short after the last frame of the lobby that saw a cook in the making,
/// s: the lobby's frames renew it, so a cook is hurried to its end, and one whose lobby is gone
/// (a match's load) goes on at the game's pace.
const HURRY_SECONDS: u64 = 3;
/// The longest a cook is hurried from its start, s: a query that never ends (its callback never
/// called) would otherwise keep the two threads turning every 2 ms for the rest of the lobby. The
/// longest cook seen was the lobby's first player, about 21 s on a loaded bench.
const HURRY_LIMIT_SECONDS: u64 = 30;
/// The counter at the last cook's start.
static HURRY_FROM: GameCell<u64> = GameCell::new(0);

/// A frame of the character that sees a cook in the making: hurried for the next seconds, unless
/// the last cook began more than [`HURRY_LIMIT_SECONDS`] ago.
fn renew_hurry(thread: &Thread) {
    let now = super::clock::counter(thread);
    let limit = HURRY_LIMIT_SECONDS * super::clock::frequency(thread);
    if now.wrapping_sub(HURRY_FROM.get(thread)) < limit {
        hurried(thread);
    }
}

/// A cook of the lobby's character is in the making (its start, and each frame of the character
/// until its end): for the next seconds the resources' two threads wait 2 ms a turn instead of up
/// to 300. The cooker thread (engine_world::cooker_thread 0x1BEA0) and the resources thread
/// (0x1BD58..0x1BE35) each sleep on an event between their ticks, and are woken only when a
/// query they asked for ends (on_query_finished 0xF893C..0xF895B), not when one is queued for
/// them: a texture (class 5) the baker asks for waits for the resources thread's next turn, up
/// to 300 ms, twice or more a skin; a player's cook (its skin, then its inventory's items) has
/// more such turns, and one still made 3 s after its start went on at 300 ms a turn.
fn hurried(thread: &Thread) {
    let until = super::clock::counter(thread).wrapping_add(HURRY_SECONDS * super::clock::frequency(thread));
    HURRY_UNTIL.store(until.max(1), Ordering::Release);
}

/// A cook of the lobby's character begins: the waits are short from now ([`hurried`]), and
/// both threads are woken.
fn hurry(thread: &Thread) {
    HURRY_FROM.set(thread, super::clock::counter(thread));
    hurried(thread);
    // and both threads woken now: one asleep in a 300 ms wait begun before the cook would sleep it
    // out (they are woken by a query of theirs that ends, not by one queued for them)
    for event in [raw::image::COOKER_EVENT, raw::image::RESOURCES_EVENT] {
        // SAFETY: the engine's event object at its fixed place (the image's), whose first word is
        // its handle (on_query_finished passes it to SetEvent, 0xF8941); SetEvent on it as the
        // engine's own call does, from any thread.
        unsafe {
            let handle = core::ptr::read_volatile(event as usize as *const u32);
            if handle != 0 {
                raw::engine_set_event(handle);
            }
        }
    }
}

/// At `lobby_dress.timed_wait`: the cooker thread's or the resources thread's wait for its
/// next turn is short while a cook of the lobby's character is hurried; any other timed wait,
/// and theirs otherwise, is the game's.
pub fn hurried_wait(ctx: &Context<'_>) {
    let until = HURRY_UNTIL.load(Ordering::Acquire);
    if until == 0 {
        return;
    }
    // SAFETY: the site's EAX (a value, compared only) and its ESP: the wait's timeout argument,
    // on the waiting thread's own stack.
    unsafe {
        let event = raw::site::lobby_dress_timed_wait::event(ctx);
        if event != raw::image::COOKER_EVENT && event != raw::image::RESOURCES_EVENT {
            return;
        }
        if super::clock::counter(ctx.thread()) >= until {
            // the first to see it over; another cook's later store is not undone
            let _ = HURRY_UNTIL.compare_exchange(until, 0, Ordering::AcqRel, Ordering::Acquire);
            return;
        }
        if let Some(frame) = raw::site::lobby_dress_timed_wait::frame(ctx) {
            let timeout = frame.timeout();
            *timeout = (*timeout).min(HURRIED_WAIT);
        }
    }
}

/// The id of the thread a timing hook runs on.
pub fn thread_id(_: &Thread) -> u32 {
    // SAFETY: the exe's import; no arguments, no memory.
    unsafe { (raw::engine_get_current_thread_id)() }
}

/// At `lobby_timing.translated`: the cook's query's resource class, and whether it has a
/// generated resource to save.
pub fn translated(ctx: &Context<'_>) -> Option<(u32, bool)> {
    // SAFETY: the site's EAX, the cook's query finish_translated_query is called for.
    unsafe { raw::site::lobby_timing_translated::query(ctx).map(|query| (*query.class(), *query.save() != 0)) }
}

static STARTED: AtomicBool = AtomicBool::new(false);

/// Writes the timing's hooks (`lobby_dress.toml`'s on-demand sites), at memory.arenas_ready
/// alone, once, as patch 294's timing does ([`super::lobby_inventory::start_timing`]).
pub fn start_timing(ctx: &Context<'_>) -> Result<(), super::lobby_inventory::TimingRefused> {
    use super::lobby_inventory::TimingRefused;
    if !super::memory_profile::at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(TimingRefused::NotTheStart);
    }
    let sites = super::lobby_dress_on_demand();
    // SAFETY: checked above: at the start the main thread alone runs the game's code until the
    // jumps are written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(TimingRefused::Site)?;
    unlocked.write();
    Ok(())
}
