//! Patch 418's side of the game (`range_bench.rs`, client_patch.md section 3.156): the shooting
//! range's sandbox weapon on the lobby's workbench. A weapon the account need not own, with any
//! attachments, shown on the lobby's own character the way the stash shows a weapon no kit holds
//! (weapon_stash_026g.asm): from patch 32's scratch, a copy of the account's profile whose chosen
//! kit holds the weapon in its hands. Only the scratch is written; the account's profile and its
//! inventory are read.
//!
//! - [`Sandbox`]: at the lobby movie's call (`lobby.callback`), what the request is checked
//!   against (the items dictionary, the account's own weapon, the part table), what the
//!   character's window is, and the game's own start, refresh and end of an upgrade window
//!   (start_item_upgrade 0x265DE0, setup_profile 0x284B10, exit_item_upgrade 0x265F10).
//! - [`SandboxFind`]: patch 48's find (`range_bench.find`): the scratch made of the account's
//!   profile and the sandbox's record, the kit and the profile patch 32 shows it from.

use core::ffi::{CStr, c_void};

use weapon_kit::Wire;

use super::context::Context;
use super::gun_cook::allocator;
use super::hook::Thread;
use super::lobby_call::LobbyCall;
use super::upgrades;
use crate::part_sets::Parts;
use crate::raw;

/// The sandbox weapon's item id: one no item has (srp's item ids count up from 1). The
/// markers' cave (range_bench_026g.asm RANGE_BENCH_ITEM) knows it.
pub const SANDBOX_ITEM: u32 = u32::MAX - 0x1FF;
/// A profile's item records (the constructor makes 69).
const ITEMS: usize = 69;
/// The kit slot of the weapon in the hands (weapon 1).
const WEAPON_1: usize = 7;
/// A new record's condition: whole (a stack's count would be its count).
const WHOLE: u32 = 1000 * 1000;
/// The kits a profile has at most.
const KITS: u8 = 3;
const LABEL: &CStr = c"srp range bench scratch";

/// What the sandbox shows, checked: the weapon, the account's item whose rolls, camouflage and
/// decals it keeps (None: a stock gun), its upgrade records (packed by `weapon_kit`) and its
/// visual parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub gun: u16,
    pub owned: Option<u32>,
    pub records: Wire,
    pub parts: Parts,
}

/// The account's own weapon, read once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owned {
    pub dict: u16,
    pub records: upgrades::Records,
    /// Its rolled modifications (the modifier vector's prefix before its parts).
    pub rolls: usize,
}

/// The upgrade window open on the lobby's own character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// None.
    Closed,
    /// One whose item is the sandbox weapon (patch 32's window item).
    Sandbox,
    /// A real item's.
    Other,
}

/// The lobby at a movie call: its menu's own character, the account's profile and the items
/// dictionary, on the lobby's thread.
pub struct Sandbox<'c> {
    character: raw::LobbyCharacter,
    account: raw::PlayerProfile,
    pub items: Fittings<'c>,
}

/// The live dictionary and the module and part tables. These are also available while the
/// lobby's character and account windows are inactive, in a match.
pub struct Fittings<'t> {
    dictionary: raw::ItemsDictionary,
    thread: &'t Thread,
}

impl<'t> Fittings<'t> {
    pub fn now(thread: &'t Thread) -> Option<Self> {
        // SAFETY: the live game's dictionary, used only for the lifetime of this hook.
        let dictionary = unsafe { raw::image::game().dictionary() }?;
        Some(Self { dictionary, thread })
    }

    /// The item category of `dict` (None: the dictionary has no such item).
    pub fn category(&self, dict: u16) -> Option<u8> {
        // SAFETY: the game's dictionary; item_by_id only looks the id up (0x1F0090); an entry's
        // category is its own byte.
        unsafe { raw::engine_item_by_id(Some(self.dictionary), u32::from(dict)).map(|entry| *entry.category()) }
    }

    /// `dict` is a module of kind `kind` that `gun` takes (the modules table, the one the lobby's
    /// and a match's weapons are drawn from); false without the table.
    pub fn fits(&self, gun: u16, dict: u16, kind: weapon_modules::Kind) -> bool {
        let (Some(gun), Some(dict)) = (weapon_modules::DictId::new(gun), weapon_modules::DictId::new(dict)) else { return false };
        super::attachments::modules(self.thread)
            .and_then(|table| table.gun(gun))
            .is_some_and(|gun| gun.fit(dict, kind).is_some())
    }

    /// Every modification `parts` gives `gun` is in the dictionary's normal table (the cook looks
    /// each up there and reads a null row for one it lacks, 0x2F1972).
    pub fn parts_known(&self, gun: u16, parts: Parts) -> bool {
        // SAFETY: the game's dictionary and its own table.
        unsafe { upgrades::parts_known(self.dictionary, gun, parts) }
    }
}

impl<'c> Sandbox<'c> {
    pub fn of(call: &'c LobbyCall<'_>) -> Option<Sandbox<'c>> {
        let menu = call.menu()?;
        // SAFETY: the call's lobby menu, alive on its thread with its own character and profile.
        let (character, account) = unsafe { (menu.character()?, menu.account_profile()?) };
        Some(Sandbox { character, account, items: Fittings::now(call.thread())? })
    }

    /// The account's item `item`: its dict id, records and rolls (None: none, or one whose
    /// vectors cannot be read).
    pub fn owned(&self, item: u32) -> Option<Owned> {
        // SAFETY: the account's profile and inventory, on the lobby's thread; the record is theirs.
        unsafe {
            let record = record_of(self.account, item)?;
            let (rolls, _) = upgrades::rolls_and_parts(record)?;
            Some(Owned { dict: *record.dict(), records: upgrades::read(record.upgrades())?, rolls })
        }
    }

    /// The upgrade window open on the character.
    pub fn window(&self) -> Window {
        // SAFETY: the character's own byte and patch 32's state (its NASM's, on this thread).
        unsafe {
            if *self.character.workbench() == 0 {
                Window::Closed
            } else if *raw::image::weapon_preview().item() == SANDBOX_ITEM {
                Window::Sandbox
            } else {
                Window::Other
            }
        }
    }

    /// The game's own start of an upgrade window for the sandbox weapon: the workbench, the
    /// camera at the weapon, the character made from what patch 48's find gives patch 32.
    pub fn start(&self) {
        // SAFETY: the menu's own character, on the lobby's thread, as the movie's
        // start_item_upgrade reaches it (0x29A882); its markers' step is patch 418's cave.
        unsafe { raw::engine_lobby_character_start_item_upgrade(Some(self.character), SANDBOX_ITEM) };
    }

    /// The character made again for the window (patch 32's setup_hook gives setup_profile the
    /// window's kit and profile), as patch 48 makes it after a drop.
    pub fn refresh(&self) {
        // SAFETY: the account's profile and the menu's own character, on the lobby's thread;
        // setup_profile copies the profile, as patch 32's show_kit calls it.
        unsafe {
            let kit = u32::from(*self.account.chosen_kit());
            raw::engine_lobby_character_setup_profile(Some(self.account), Some(self.character), kit);
        }
    }

    /// The game's own end of the window: the camera back, the character the account's.
    pub fn exit(&self) {
        // SAFETY: the menu's own character, on the lobby's thread, as the movie's
        // exit_item_upgrade reaches it (0x29A897).
        unsafe { raw::engine_lobby_character_exit_item_upgrade(Some(self.character)) };
    }
}

/// The account's record of item `id`: the inventory's, else the profile's own (as patch 300's
/// record_of).
///
/// # Safety
/// `account` is the lobby's account profile, on its thread.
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

/// Why the sandbox was not shown at a find.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotShown {
    /// No lobby, account or dictionary.
    NoLobby,
    /// The profile asked is not the account's (a character's copy, a squad mate's, ours).
    NotAccount,
    /// No memory for the scratch.
    NoMemory,
    /// The account no longer has the weapon whose rolls the sandbox keeps.
    NoOwned,
    /// The table is full and the chosen kit has no weapon 1 to stand in for.
    Full,
    /// The record could not take the parts or the records.
    Record,
}

/// Patch 48's find at `range_bench.find`: the profile it was given, the item and its answer.
pub struct SandboxFind<'c> {
    frame: raw::RangeBenchFindFrame,
    thread: &'c Thread,
}

impl<'c> SandboxFind<'c> {
    pub fn at(ctx: &'c Context<'_>) -> Option<SandboxFind<'c>> {
        // SAFETY: the context is this entry's: its three arguments by the caller's ESP, patch 48's
        // pushes, alive for the call on the lobby's thread.
        let frame = unsafe { raw::site::range_bench_find::frame(ctx)? };
        Some(SandboxFind { frame, thread: ctx.thread() })
    }

    pub fn thread(&self) -> &Thread {
        self.thread
    }

    /// The item asked for.
    pub fn item(&self) -> u32 {
        // SAFETY: the entry's own argument.
        unsafe { *self.frame.item() }
    }

    /// The account's profile with `shown` in its chosen kit's hands: patch 32's scratch (made
    /// once, as the stash makes it), a copy of the account's profile, the sandbox's record after
    /// its last item (or in place of the chosen kit's weapon 1 when the table is full), its kit's
    /// revision a new one of patch 32's serial, as the stash gives every scratch (the character is
    /// made again from what the account holds now). The answer is that kit and the scratch.
    /// Nothing but the scratch is written.
    pub fn show(&self, shown: &Shown) -> Result<(), NotShown> {
        // SAFETY: on the lobby's thread, in patch 48's find (setup_profile and start_item_upgrade
        // are not reading the scratch: they read the profile this answer names after it): the
        // game's account profile (the lobby client's own), the dictionary, patch 32's state and
        // its scratch, which only patch 32's chain writes, on this thread.
        unsafe {
            let game = raw::image::game();
            let account = game.network_client().ok_or(NotShown::NoLobby)?.lobby().own_profile();
            let dictionary = game.dictionary().ok_or(NotShown::NoLobby)?;
            if self.frame.profile() != Some(account) {
                return Err(NotShown::NotAccount);
            }
            let source = match shown.owned {
                Some(id) => Some(record_of(account, id).filter(|r| *r.dict() == shown.gun).ok_or(NotShown::NoOwned)?),
                None => None,
            };
            let kit = *account.chosen_kit();
            if kit >= KITS.min(*account.kit_count()) {
                return Err(NotShown::NoLobby);
            }
            let state = raw::image::weapon_preview();
            let scratch = match state.scratch() {
                Some(scratch) => scratch,
                None => {
                    let scratch = new_profile().ok_or(NotShown::NoMemory)?;
                    state.set_scratch(Some(scratch));
                    scratch
                }
            };
            raw::engine_profile_assign(Some(scratch), Some(account));
            let slot = scratch.kit_slots().at(usize::from(kit)).slots().at(WEAPON_1).item();
            let count = usize::from(*scratch.item_count()).min(ITEMS);
            let (index, grown) = if count < ITEMS {
                (count, true)
            } else if usize::from(*slot) < count {
                (usize::from(*slot), false)
            } else {
                return Err(NotShown::Full);
            };
            let record = scratch.items().at(index);
            raw::engine_item_record_construct(Some(record));
            match source {
                Some(source) => {
                    raw::engine_assign_item_record(Some(record), Some(source));
                }
                None => {
                    *record.dict() = shown.gun;
                    *record.condition_or_stack() = WHOLE;
                }
            }
            *record.id() = SANDBOX_ITEM;
            if !upgrades::set_parts(record, Some(dictionary), shown.parts) || !upgrades::set_records(record, shown.records.as_slice()) {
                return Err(NotShown::Record);
            }
            if grown {
                *scratch.item_count() = (index + 1) as u8;
            }
            *slot = index as u16;
            let revision = (*state.serial()).wrapping_add(1) | 1 << 31;
            *state.serial() = revision;
            *scratch.kit_revisions().at(usize::from(kit)).value() = revision;
            let answer = self.frame.answer().ok_or(NotShown::NoLobby)?;
            *answer.kit() = u32::from(kit);
            answer.set_profile(Some(scratch));
            Ok(())
        }
    }
}

/// A constructed profile in the game's allocator's memory, never freed (patch 32's scratch is
/// made once and kept, as the stash's make_scratch makes it).
fn new_profile() -> Option<raw::PlayerProfile> {
    let allocator = allocator()?;
    // SAFETY: the game's allocator gives 4634h bytes; the constructor fills them.
    unsafe {
        let memory: *mut c_void = raw::engine_malloc(allocator, raw::PlayerProfile::SIZE as u32, LABEL.as_ptr().cast());
        if memory.is_null() {
            return None;
        }
        raw::engine_profile_construct(memory)
    }
}
