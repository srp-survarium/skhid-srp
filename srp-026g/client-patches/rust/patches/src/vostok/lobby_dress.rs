//! Patch 300's runtime (`patches::lobby_dress`, docs/notes/lobby-dress.md): the lobby's own
//! character dressed at the click, and a new armour piece put on the player already shown.
//!
//! - [`asked`] / [`dress`]: relocate_item's moves of the chosen kit, read at `lobby_dress.asked`
//!   before move_item sends them; the kit they make is given to setup_profile at once, from a
//!   copy of the account's profile.
//! - [`compare`] / [`adopt`]: setup_profile asked for a kit whose items are those the character
//!   shows or makes (the server's account confirming the click): that copy takes the asked
//!   kit's revision, and setup_profile's own early return makes nothing again.
//! - [`replacing`] / [`transplant`]: on_player_ready with a player shown, when the new player's
//!   kit differs from the shown one's in armour only: the shown player keeps living (its
//!   animation player, its idle, its weapon) and takes the new player's model and material.

use core::sync::atomic::{AtomicBool, Ordering};

use super::context::Context;
use super::gun_cook::ProfileCopy;
use super::upgrades::{Records, read};
use crate::raw;

/// A kit's slots (profile_slot_id 0..22).
pub const SLOTS: usize = 23;
/// The armour's slots: helmet, mask, torso, back, legs, gloves, boots.
pub const ARMOUR: core::ops::Range<u8> = 0..7;
/// A move's place for the inventory.
const INVENTORY: u8 = 0x64;
/// A profile holds at most this many items (player_profile's 69 records).
const ITEMS: usize = 69;
const EMPTY: u16 = 0xFFFF;
/// The most moves one relocate_item makes that we read (a put and its take-offs).
pub const MOVES: usize = 16;
/// The tag of a kit revision of ours (the server's count from 1; patch 32's own are 0x80000000 | n).
const PREDICTED: u32 = 3 << 30;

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

/// Where a move takes an item from or to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Slot(u8),
    Inventory,
    /// The shop, or anything else that is no slot of this kit.
    Elsewhere,
}

impl Place {
    fn of(byte: u8) -> Place {
        match byte {
            b if usize::from(b) < SLOTS => Place::Slot(b),
            INVENTORY => Place::Inventory,
            _ => Place::Elsewhere,
        }
    }
}

/// One of relocate_item's moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub item: u32,
    pub from: Place,
    pub to: Place,
}

/// The items a kit wears, by slot: each slot's item id.
pub type Worn = [Option<u32>; SLOTS];

/// What relocate_item asks of the lobby's own character's kit.
pub struct Asked {
    pub lobby: Lobby,
    pub kit: Kit,
    pub worn: Worn,
    pub moves: [Move; MOVES],
    pub count: usize,
}

impl Asked {
    pub fn moves(&self) -> &[Move] {
        self.moves.get(..self.count).unwrap_or(&[])
    }
}

/// Why nothing is dressed at the click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAsked {
    /// Not the account's profile, no character, or an upgrade window on it.
    NotOurs,
    /// The character shows another kit than the one the moves are for.
    OtherKit,
    /// More moves than we read, or a broken vector or profile.
    Unread,
}

/// The lobby menu a hook runs for, on its thread; never kept past the hook.
pub struct Lobby(raw::LobbyMenu);

/// relocate_item's moves at `lobby_dress.asked`, with the kit they are for as the account has it.
pub fn asked(ctx: &Context<'_>) -> Result<Asked, NotAsked> {
    use raw::site::lobby_dress_asked as site;
    // SAFETY: the site is relocate_item's, on the lobby's thread, before move_item: ESI the lobby
    // menu, its frame's moves a vector the function owns until its end, the account's profile
    // the menu's.
    unsafe {
        let menu = site::menu(ctx).ok_or(NotAsked::NotOurs)?;
        let frame = site::frame(ctx).ok_or(NotAsked::Unread)?;
        if frame.account() != menu.account_profile() {
            return Err(NotAsked::NotOurs);
        }
        let (Some(first), Some(end)) = (frame.first(), frame.end()) else { return Err(NotAsked::Unread) };
        let count = end.index_from(first).ok_or(NotAsked::Unread)?;
        if count > MOVES {
            return Err(NotAsked::Unread);
        }
        let mut moves = [Move { item: 0, from: Place::Elsewhere, to: Place::Elsewhere }; MOVES];
        for (i, place) in moves.iter_mut().take(count).enumerate() {
            let at = first.at(i);
            *place = Move { item: *at.item(), from: Place::of(*at.source()), to: Place::of(*at.target()) };
        }
        asked_of(Lobby(menu), moves, count)
    }
}

/// The moves `moves` (`count` of them) asked of `lobby`'s own character's shown kit.
pub fn asked_of(lobby: Lobby, moves: [Move; MOVES], count: usize) -> Result<Asked, NotAsked> {
    // SAFETY: the menu's account profile and its own character, live with it on its thread.
    unsafe {
        let account = lobby.0.account_profile().ok_or(NotAsked::NotOurs)?;
        let character = lobby.0.character().ok_or(NotAsked::NotOurs)?;
        if *character.workbench() != 0 || character.player().is_none() {
            return Err(NotAsked::NotOurs);
        }
        let kit = Kit::of(u32::from(*account.chosen_kit())).ok_or(NotAsked::Unread)?;
        if *character.kit() != kit.0 {
            return Err(NotAsked::OtherKit);
        }
        let worn = worn_of(account, kit).ok_or(NotAsked::Unread)?;
        Ok(Asked { lobby, kit, worn, moves, count })
    }
}

/// The item ids `profile`'s kit `kit` wears (None for a slot that names no item of it).
///
/// # Safety
/// `profile` is a live constructed profile.
unsafe fn worn_of(profile: raw::PlayerProfile, kit: Kit) -> Option<Worn> {
    // SAFETY: the caller's profile; its kit's 23 slot words and its items' records below its count.
    unsafe {
        let slots = profile.kit_slots().at(kit.index()).slots();
        let count = usize::from(*profile.item_count()).min(ITEMS);
        let mut worn = [None; SLOTS];
        for (slot, place) in worn.iter_mut().enumerate() {
            let index = usize::from(*slots.at(slot).item());
            if index == usize::from(EMPTY) {
                continue;
            }
            if index >= count {
                return None;
            }
            *place = Some(*profile.items().at(index).id());
        }
        Some(worn)
    }
}

/// Why the click's kit was not given to setup_profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotDressed {
    NotOurs,
    /// An item the kit is to wear is not in the account's inventory.
    NoItem,
    /// The copy would hold more than 69 items.
    Full,
    NoMemory,
}

/// Gives the lobby's own character (at `lobby_dress.asked`) the account's profile with kit
/// `kit` wearing `worn`, under a revision of ours: setup_profile copies it into the character
/// and makes its player now, before the request leaves. The account is not written.
pub fn dress(asked: &Asked, worn: &Worn, serial: u32) -> Result<(), NotDressed> {
    let (menu, kit) = (asked.lobby.0, asked.kit);
    // SAFETY: the menu of a hook on its thread (`asked`); the copy is ours (constructed, a deep
    // copy of the account's), destroyed when it goes out of scope, after setup_profile copied it.
    unsafe {
        let account = menu.account_profile().ok_or(NotDressed::NotOurs)?;
        let character = menu.character().ok_or(NotDressed::NotOurs)?;
        let copy = ProfileCopy::duplicate(account).map_err(|_| NotDressed::NoMemory)?;
        let profile = copy.0;
        let slots = profile.kit_slots().at(kit.index()).slots();
        let inventory = account.inventory();
        for (slot, wanted) in worn.iter().enumerate() {
            let word = slots.at(slot);
            let Some(id) = *wanted else {
                *word.item() = EMPTY;
                continue;
            };
            let count = usize::from(*profile.item_count()).min(ITEMS);
            let held = (0..count).find(|&i| *profile.items().at(i).id() == id);
            let index = match held {
                Some(index) => index,
                None => {
                    let (Some(begin), Some(end)) = (inventory.begin(), inventory.end()) else {
                        return Err(NotDressed::NoItem);
                    };
                    let records = end.index_from(begin).ok_or(NotDressed::NoItem)?;
                    let source = (0..records).map(|i| begin.at(i)).find(|r| *r.id() == id).ok_or(NotDressed::NoItem)?;
                    if count >= ITEMS {
                        return Err(NotDressed::Full);
                    }
                    // The profile's constructor made all 69 records (their buffers too): an
                    // unused one takes the inventory's record by its operator=.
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
        *profile.kit_revisions().at(kit.index()).value() = PREDICTED | (serial & !PREDICTED);
        raw::engine_lobby_character_setup_profile(Some(profile), Some(character), u32::from(kit.0));
    }
    Ok(())
}

/// One slot's item as a kit shows it: what makes it look as it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub id: u32,
    pub dict: u16,
    pub upgrades: Records,
}

/// A kit as shown: each slot's piece.
pub type Pieces = [Option<Piece>; SLOTS];

/// # Safety
/// `profile` is a live constructed profile.
unsafe fn pieces_of(profile: raw::PlayerProfile, kit: Kit) -> Option<Pieces> {
    // SAFETY: the caller's profile, as `worn_of`; each record's upgrade vector is the record's.
    unsafe {
        let slots = profile.kit_slots().at(kit.index()).slots();
        let count = usize::from(*profile.item_count()).min(ITEMS);
        let mut pieces = [None; SLOTS];
        for (slot, place) in pieces.iter_mut().enumerate() {
            let index = usize::from(*slots.at(slot).item());
            if index == usize::from(EMPTY) {
                continue;
            }
            if index >= count {
                return None;
            }
            let record = profile.items().at(index);
            *place = Some(Piece { id: *record.id(), dict: *record.dict(), upgrades: read(record.upgrades())? });
        }
        Some(pieces)
    }
}

/// # Safety
/// `profile` is a live constructed profile.
unsafe fn kit_id(profile: raw::PlayerProfile, kit: Kit) -> u32 {
    // SAFETY: the caller's; the kit's id word.
    unsafe { *profile.kit_ids().at(kit.index()).id() }
}

/// # Safety
/// `profile` is a live constructed profile.
unsafe fn revision(profile: raw::PlayerProfile, kit: Kit) -> raw::KitRevision {
    // SAFETY: the caller's; one of its three revision words.
    unsafe { profile.kit_revisions().at(kit.index()) }
}

/// Which copy of the character setup_profile's asked kit is to be compared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copy {
    /// No player is being made: the one shown.
    Shown(u8),
    /// One is being made from this copy (the one after the shown one).
    Making(u8),
}

/// The lobby's own character's state at `lobby_dress.compare`, and the asked kit's pieces.
pub struct Compared {
    pub kit: Kit,
    pub copy: Copy,
    pub asked: Pieces,
    pub held: Pieces,
    pub same_id: bool,
    pub asked_revision: u32,
    pub held_revision: u32,
}

/// setup_profile's asked kit and the copy it would be the same as, for the lobby's own
/// character with no upgrade window and no setup_profile waiting (None otherwise).
pub fn compare(ctx: &Context<'_>) -> Option<Compared> {
    use raw::site::lobby_dress_compare as site;
    // SAFETY: the site is setup_profile's, on the lobby's thread: EBX the character, EDI the
    // asked profile (live for the call), DL the kit; the character's copies are its own.
    unsafe {
        let character = site::character(ctx)?;
        let menu = character.menu()?;
        if menu.character() != Some(character) || *character.workbench() != 0 || *character.waiting() != 0 {
            return None;
        }
        let profile = site::profile(ctx)?;
        let kit = Kit::of(site::kit(ctx) & 0xFF)?;
        let shown = *character.shown() % 3;
        let copy = if *character.query() == u32::MAX { Copy::Shown(shown) } else { Copy::Making((shown + 1) % 3) };
        let held_profile = copy_profile(character, copy);
        Some(Compared {
            kit,
            copy,
            asked: pieces_of(profile, kit)?,
            held: pieces_of(held_profile, kit)?,
            same_id: kit_id(held_profile, kit) == kit_id(profile, kit),
            asked_revision: *revision(profile, kit).value(),
            held_revision: *revision(held_profile, kit).value(),
        })
    }
}

/// # Safety
/// `character` is live.
unsafe fn copy_profile(character: raw::LobbyCharacter, copy: Copy) -> raw::PlayerProfile {
    let index = match copy {
        Copy::Shown(i) | Copy::Making(i) => usize::from(i),
    };
    // SAFETY: the caller's character; its three copies, index below 3.
    unsafe { character.copies().at(index) }
}

/// The compared copy takes the asked kit's revision (at `lobby_dress.compare`): the copy shows
/// what was asked, so setup_profile's early return (or patch 48's `again`, for the copy being
/// made) makes nothing again. Only the revision word: a copy being made is the query's.
pub fn adopt(ctx: &Context<'_>, compared: &Compared) {
    use raw::site::lobby_dress_compare as site;
    // SAFETY: as `compare`, at the same site; one u32 of the character's own copy.
    unsafe {
        let (Some(character), Some(profile)) = (site::character(ctx), site::profile(ctx)) else { return };
        let held = copy_profile(character, compared.copy);
        *revision(held, compared.kit).value() = *revision(profile, compared.kit).value();
    }
}

/// The lobby's own character at `lobby_dress.replacing`: the kit shown and the kit made.
pub struct Replacing {
    pub shown: Pieces,
    pub made: Pieces,
}

/// The shown and the new copy's pieces of `kit`, for the lobby's own character, with no upgrade
/// window, a new player and the shown one not let go (None otherwise).
pub fn replacing(ctx: &Context<'_>, kit: Kit) -> Option<Replacing> {
    use raw::site::lobby_dress_replacing as site;
    // SAFETY: the site is on_player_ready's with a player shown, on the lobby's thread: EBX the
    // character, [EBP+8] the query's result, live for the call.
    unsafe {
        let character = site::character(ctx)?;
        let menu = character.menu()?;
        if menu.character() != Some(character) || *character.workbench() != 0 || *character.cancelled() != 0 {
            return None;
        }
        site::frame(ctx)?.result()?.player()?;
        let shown = *character.shown() % 3;
        Some(Replacing {
            shown: pieces_of(character.copies().at(usize::from(shown)), kit)?,
            made: pieces_of(character.copies().at(usize::from((shown + 1) % 3)), kit)?,
        })
    }
}

/// Puts the new player's model on the player shown (at `lobby_dress.replacing`), in place of
/// on_player_ready's swap of the players: the shown player's model leaves the scene, the two
/// players exchange their models and materials, and the new model enters the scene with the
/// shown player's material appended as add_model does; the shown copy becomes the one made, and
/// no query is left. The shown player goes on as it was (its animation player is not touched);
/// the new one, never inserted, keeps the old model and goes with the query's result, as a
/// cancelled player does. False when a part is missing: nothing was changed.
pub fn transplant(ctx: &Context<'_>) -> bool {
    use raw::site::lobby_dress_replacing as site;
    // SAFETY: as `replacing`. Both players are live (the character's reference and the query's);
    // the shown one is inserted in the menu's scene, the new one is not. The renderer, the scene
    // and the models are the shown player's world's, as add_model and remove_models_from_scene
    // take them (0x1F2300, 0x1F24C0). The models' references move between the two players, so
    // each still holds one.
    unsafe {
        let Some(character) = site::character(ctx) else { return false };
        let Some(old) = character.player() else { return false };
        let Some(new) = site::frame(ctx).and_then(|f| f.result()).and_then(|r| r.player()) else { return false };
        let (Some(old_model), Some(new_model)) = (old.model(), new.model()) else { return false };
        let Some(world) = old.game_world() else { return false };
        let Some(renderer) = world.game().and_then(|g| g.renderer()).and_then(|r| r.scene_renderer()) else {
            return false;
        };
        raw::engine_player_remove_models(Some(old));
        let (old_material, new_material) = (old.material(), new.material());
        old.set_model(Some(new_model));
        new.set_model(Some(old_model));
        old.set_material(new_material);
        new.set_material(old_material);
        let transform = old.transform().cast_const();
        raw::engine_add_model(Some(renderer), Some(new_model.scene_ref()), Some(world.scene()), transform, transform);
        if old.material().is_some() {
            for pass in 0..2 {
                raw::engine_append_model_material(Some(renderer), Some(new_model.scene_ref()), Some(old.material_slot()), pass);
            }
        }
        old.set_profile(new.profile());
        *old.run_material_first() = *new.run_material_first();
        *old.run_material_third() = *new.run_material_third();
        *character.query() = u32::MAX;
        *character.shown() = (*character.shown() + 1) % 3;
    }
    true
}

/// The lobby's own character at `lobby_dress.query`, `lobby_dress.ready`, `lobby_timing.shown`
/// and `lobby_timing.update`: its kit as setup_profile was last asked (None for another
/// character).
pub fn own_kit(character: Option<raw::LobbyCharacter>) -> Option<Kit> {
    // SAFETY: the sites' character, live on the lobby's thread.
    unsafe {
        let character = character?;
        (character.menu()?.character() == Some(character)).then_some(())?;
        Kit::of(u32::from(*character.kit()))
    }
}

pub fn query_character(ctx: &Context<'_>) -> Option<raw::LobbyCharacter> {
    // SAFETY: the site's EBX, setup_profile's character.
    unsafe { raw::site::lobby_dress_query::character(ctx) }
}

pub fn ready_character(ctx: &Context<'_>) -> Option<raw::LobbyCharacter> {
    // SAFETY: the site's ECX, on_player_ready's character.
    unsafe { raw::site::lobby_dress_ready::character(ctx) }
}

pub fn replacing_character(ctx: &Context<'_>) -> Option<raw::LobbyCharacter> {
    // SAFETY: the site's EBX, on_player_ready's character.
    unsafe { raw::site::lobby_dress_replacing::character(ctx) }
}

pub fn shown_character(ctx: &Context<'_>) -> Option<raw::LobbyCharacter> {
    // SAFETY: the site's EBX, on_player_ready's character.
    unsafe { raw::site::lobby_timing_shown::character(ctx) }
}

pub fn updated_character(ctx: &Context<'_>) -> Option<raw::LobbyCharacter> {
    // SAFETY: the site's ESP+4, update's first argument.
    unsafe { raw::site::lobby_timing_update::frame(ctx).and_then(|f| f.character()) }
}

/// Whether the character shows a player now (for the timing's line).
pub fn shows_player(character: Option<raw::LobbyCharacter>) -> bool {
    // SAFETY: the sites' character, live on the lobby's thread.
    unsafe { character.and_then(|c| c.player()).is_some() }
}

/// Whether the made player was let go while it was made (on_player_ready then shows nothing).
pub fn cancelled(character: Option<raw::LobbyCharacter>) -> bool {
    // SAFETY: the sites' character, live on the lobby's thread.
    unsafe { character.is_some_and(|c| *c.cancelled() != 0) }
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
