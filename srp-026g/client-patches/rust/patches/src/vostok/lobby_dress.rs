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
//! - [`pin`]: a kept player stays on the profile it was made from (ours, out of the character's
//!   copies), the pair its inventory is: the game's remove(1) walks the two together.

use core::sync::atomic::{AtomicBool, Ordering};

use super::cell::GameCell;
use super::context::Context;
use super::hook::Thread;
use super::gun_cook::ProfileCopy;
pub use super::upgrades::Records;
use super::upgrades::read;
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

/// What the click's kit was given to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dressed {
    /// setup_profile: a whole player is made (on_player_ready puts it on, or swaps the players).
    Player,
    /// Its combined skin alone is made, for the player shown ([`skinned_shim`] puts it on).
    Skin,
    /// A look the character wore lately, its skin kept: put on the player shown at once.
    Kept,
}

/// Gives the lobby's own character (at `lobby_dress.asked`) the account's profile with kit
/// `kit` wearing `worn`, under a revision of ours, before the request leaves. When the character
/// shows a player and makes none, and `skin_fits` says the shown kit and this one differ so that
/// the shown player can wear the new look, only the combined skin is asked for (class 55h, the
/// player cook's own first request) from the character's next copy; otherwise setup_profile
/// copies the profile into the character and makes its player. The account is not written.
pub fn dress(thread: &Thread, asked: &Asked, worn: &Worn, serial: u32, skin_fits: fn(&Pieces, &Pieces) -> bool)
             -> Result<Dressed, NotDressed> {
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
        let shown = *character.shown() % 3;
        let free = character.player().is_some() && *character.query() == u32::MAX && *character.waiting() == 0
            && *character.kit() == kit.0;
        let fits = free && match (pieces_of(character.copies().at(usize::from(shown)), kit), pieces_of(profile, kit)) {
            (Some(held), Some(asked)) => skin_fits(&held, &asked),
            _ => false,
        };
        if fits {
            // as setup_profile: the profile in the copy after the shown one, the kit's id kept
            let next = character.copies().at(usize::from((shown + 1) % 3));
            raw::engine_profile_assign(Some(next), Some(profile));
            *character.last_kit_id() = kit_id(profile, kit);
            *character.cancelled() = 0;
            if let Some(look) = look_of(next, kit)
                && let Some(model) = take_kept(thread, &look)
            {
                if wear(thread, character, model, kit) {
                    return Ok(Dressed::Kept);
                }
            }
            if let Some(query) = query_skin(next, kit) {
                *character.query() = query;
                SKIN.set(thread, Some(Skinning { character, query, kit }));
                return Ok(Dressed::Skin);
            }
        }
        raw::engine_lobby_character_setup_profile(Some(profile), Some(character), u32::from(kit.0));
    }
    Ok(Dressed::Player)
}

/// The lobby's own character's skin being made: the query setup_profile's field holds.
#[derive(Clone, Copy)]
struct Skinning {
    character: raw::LobbyCharacter,
    query: u32,
    kit: Kit,
}

static SKIN: GameCell<Option<Skinning>> = GameCell::new(None);

/// A skin query's end, for the patch: its kit, whether the skin was put on, the counter then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Skinned {
    pub kit: Kit,
    pub put_on: bool,
    pub at: u64,
}

static SKINNED: GameCell<Option<Skinned>> = GameCell::new(None);

/// The last skin query's end, once.
pub fn take_skinned(thread: &Thread) -> Option<Skinned> {
    let done = SKINNED.get(thread);
    SKINNED.set(thread, None);
    done
}

/// The class of the player cook's combined skin request (profile_skin_visual_cook).
const SKIN_CLASS: u32 = 0x55;

/// Asks for `profile`'s kit `kit` drawn as the player cook asks for it (0x2026BF..0x20271A): the
/// combined skin request with its user data; the completion is [`skinned_entry`]. The query's id.
///
/// # Safety
/// `profile` is the character's copy, alive until the query ends (setup_profile writes only the
/// copy after it while a query is held).
unsafe fn query_skin(profile: raw::PlayerProfile, kit: Kit) -> Option<u32> {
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
        let callback = raw::engine_bind_member_callback(Some(callback.handle()), member, 0, 1, 0);
        let mut user = v.address() as usize as *mut core::ffi::c_void;
        let callback = callback.map_or(core::ptr::null_mut(), |c| c.address() as usize as *mut core::ffi::c_void);
        let query = raw::engine_query_resources(q.address() as usize as *const core::ffi::c_void, 1, callback, allocator,
            (&mut user as *mut *mut core::ffi::c_void).cast(), core::ptr::null_mut(), 1);
        (query != u32::MAX).then_some(query)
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
/// the skin put on the shown player as [`transplant`] puts a made player's model on it, the copy
/// it was made from shown, a waiting setup_profile called as on_player_ready calls it. A skin not
/// made, or a character whose player went: the copy given to setup_profile (a player made as the
/// game makes it), or nothing for a player let go.
extern "C" fn skinned_shim(_object: u32, result: Option<raw::QueriesResult>) {
    // SAFETY: only skinned_entry calls this, from the boost invoker run by dispatch_callbacks on
    // the game's thread that queried.
    let thread = unsafe { Thread::new() };
    let Some(pending) = SKIN.get(&thread) else { return };
    SKIN.set(&thread, None);
    // SAFETY: the pending character is the lobby menu's own, alive with the menu; the result is
    // alive through the callback.
    let (put_on, then) = unsafe { put_on(&thread, pending, result) };
    SKINNED.set(&thread, Some(Skinned { kit: pending.kit, put_on, at: super::clock::counter(&thread) }));
    // setup_profile after the end is known: its hooks see the character as the end left it
    if let Some(Then { profile, character, kit }) = then {
        // SAFETY: the character's own copy and the character, on its thread, as on_player_ready
        // calls it (0x2850C5).
        unsafe { raw::engine_lobby_character_setup_profile(Some(profile), Some(character), kit) };
    }
}

/// The setup_profile call a skin query's end leaves to make.
struct Then {
    profile: raw::PlayerProfile,
    character: raw::LobbyCharacter,
    kit: u32,
}

/// # Safety
/// As [`skinned_shim`].
unsafe fn put_on(thread: &Thread, pending: Skinning, result: Option<raw::QueriesResult>) -> (bool, Option<Then>) {
    let c = pending.character;
    // SAFETY: the caller's character and result; the shown player (the character's reference)
    // is inserted in the menu's scene; the skin is the result's, one reference taken for the
    // player; the old model's reference is the player's, let go once.
    unsafe {
        if *c.query() != pending.query {
            return (false, None);
        }
        *c.query() = u32::MAX;
        let next = (*c.shown() + 1) % 3;
        let made = result
            .filter(|r| *r.count() == 1)
            .and_then(|r| r.results().at(0).player_model());
        let old = c.player();
        let scene = old.and_then(|p| p.game_world()).and_then(|w| {
            Some((w, w.game()?.renderer()?.scene_renderer()?))
        });
        let (Some(model), Some(old), Some((world, renderer)), false) = (made, old, scene, *c.cancelled() != 0) else {
            return (false, not_put_on(c, pending.kit));
        };
        // no model to swap, or no profile to keep the player on: the player made as the game makes it
        let Some(old_model) = old.model() else { return (false, not_put_on(c, pending.kit)) };
        if pin(thread, old).is_none() {
            return (false, not_put_on(c, pending.kit));
        }
        core::sync::atomic::AtomicU32::from_ptr(model.references()).fetch_add(1, Ordering::AcqRel);
        swap_model(old, old_model, model, world, renderer);
        // the old look's reference moves to the kept skins, for a change back
        keep(thread, old_model, look_of(c.copies().at(usize::from(*c.shown() % 3)), pending.kit));
        *c.shown() = next;
        let then = (*c.waiting() != 0).then(|| Then {
            profile: c.copies().at(usize::from((next + 1) % 3)),
            character: c,
            kit: u32::from(*c.kit()),
        });
        (true, then)
    }
}

/// The setup_profile a skin not put on leaves to make (its query cleared, the shown copy where it
/// was), as on_player_ready leaves one: none for a character let go (the lobby menu's unload; its
/// next setup_profile starts again, as the game's own 0x284F90 leaves a waiting one); a waiting
/// setup_profile's kit, which it wrote to copy shown+2 while our query was held; else, with a
/// player shown, the dressed copy (shown+1) the skin was made from.
///
/// # Safety
/// `c` is the lobby menu's own character, on its thread, its query just cleared.
unsafe fn not_put_on(c: raw::LobbyCharacter, kit: Kit) -> Option<Then> {
    // SAFETY: the caller's character; its own bytes and copies.
    unsafe {
        let shown = usize::from(*c.shown() % 3);
        let (copy, kit) = match fallback(*c.cancelled() != 0, *c.waiting() != 0, c.player().is_some()) {
            Fallback::Nothing => return None,
            Fallback::Waiting => ((shown + 2) % 3, u32::from(*c.kit())),
            Fallback::Dressed => ((shown + 1) % 3, u32::from(kit.0)),
        };
        Some(Then { profile: c.copies().at(copy), character: c, kit })
    }
}

/// What a skin not put on leaves setup_profile to make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fallback {
    Nothing,
    /// The kit of the setup_profile waiting (copy shown+2, the character's kit).
    Waiting,
    /// The dressed copy the skin was made from (shown+1, the skin's kit).
    Dressed,
}

fn fallback(cancelled: bool, waiting: bool, shows_player: bool) -> Fallback {
    match (cancelled, waiting, shows_player) {
        (true, _, _) => Fallback::Nothing,
        (false, true, _) => Fallback::Waiting,
        (false, false, true) => Fallback::Dressed,
        (false, false, false) => Fallback::Nothing,
    }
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
/// no query is left. The shown player goes on as it was (its animation player is not touched;
/// its profile the one it was made from, [`pin`]);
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
        if pin(ctx.thread(), old).is_none() {
            return false;
        }
        raw::engine_player_remove_models(Some(old));
        // a player made the game's way may show what the kept looks do not know (a face): none kept
        forget_kept(ctx.thread());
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

/// How many looks the lobby's own character wore last are kept (their combined skins referenced),
/// so that changing back finds the skin by its name at once instead of making it again.
const KEEP: usize = 4;

/// A kept look: the skin, and the armour it shows (slots 0..6 of the copy it was made from).
#[derive(Clone, Copy)]
struct Kept {
    model: raw::PlayerModel,
    look: Look,
}

/// The armour a skin shows.
type Look = [Option<Piece>; 7];

static KEPT: GameCell<[Option<Kept>; KEEP]> = GameCell::new([None; KEEP]);

/// # Safety
/// `profile` is a live constructed profile.
unsafe fn look_of(profile: raw::PlayerProfile, kit: Kit) -> Option<Look> {
    // SAFETY: the caller's.
    let pieces = unsafe { pieces_of(profile, kit) }?;
    let mut look = [None; 7];
    look.copy_from_slice(pieces.get(..7)?);
    Some(look)
}

/// Keeps `model` (its reference moves to us), the skin of `look`, as the newest; the oldest kept
/// one is let go.
///
/// # Safety
/// The caller gives us one reference of `model`, on the lobby's thread.
unsafe fn keep(thread: &Thread, model: raw::PlayerModel, look: Option<Look>) {
    let Some(look) = look else {
        // SAFETY: the caller's reference, not kept.
        unsafe { release(model) };
        return;
    };
    let mut kept = KEPT.get(thread);
    let oldest = kept[KEEP - 1];
    kept.copy_within(0..KEEP - 1, 1);
    kept[0] = Some(Kept { model, look });
    KEPT.set(thread, kept);
    if let Some(oldest) = oldest {
        // SAFETY: the reference we held on it, let go once.
        unsafe { release(oldest.model) };
    }
}

/// The kept skin of `look`, its reference given to the caller.
fn take_kept(thread: &Thread, look: &Look) -> Option<raw::PlayerModel> {
    let mut kept = KEPT.get(thread);
    let at = kept.iter().position(|k| k.is_some_and(|k| k.look == *look))?;
    let model = kept[at]?.model;
    kept[at] = None;
    kept[at..].rotate_left(1);
    KEPT.set(thread, kept);
    Some(model)
}

/// Every kept look let go.
fn forget_kept(thread: &Thread) {
    let kept = KEPT.get(thread);
    KEPT.set(thread, [None; KEEP]);
    for k in kept.into_iter().flatten() {
        // SAFETY: each a reference we held.
        unsafe { release(k.model) };
    }
}

/// Puts `model` (one reference given) on `character`'s shown player now, from its next copy (the
/// kit `kit`, written by the caller), as [`put_on`] puts a made skin on. False: no player or
/// scene, the reference let go.
///
/// # Safety
/// `character` is the menu's own, on the lobby's thread, making nothing.
unsafe fn wear(thread: &Thread, character: raw::LobbyCharacter, model: raw::PlayerModel, kit: Kit) -> bool {
    let c = character;
    // SAFETY: as put_on: the shown player inserted in the menu's scene, the models' references
    // moved between it and the kept looks.
    unsafe {
        let shown = *c.shown() % 3;
        let next = (shown + 1) % 3;
        let old = c.player();
        let scene = old.and_then(|p| p.game_world()).and_then(|w| Some((w, w.game()?.renderer()?.scene_renderer()?)));
        let (Some(old), Some((world, renderer))) = (old, scene) else {
            release(model);
            return false;
        };
        let Some(old_model) = old.model() else {
            release(model);
            return false;
        };
        if pin(thread, old).is_none() {
            release(model);
            return false;
        }
        swap_model(old, old_model, model, world, renderer);
        keep(thread, old_model, look_of(c.copies().at(usize::from(shown)), kit));
        *c.shown() = next;
    }
    true
}

/// The profile a kept player wears: ours, made once from the game's allocator and held for the
/// game's life, out of the character's three copies that setup_profile writes.
static PINNED: GameCell<Option<raw::PlayerProfile>> = GameCell::new(None);

/// Puts `player`, the shown one about to take a new look, on [`PINNED`], holding the profile it
/// was made from (its own, copied in when it is not on it yet). The game's base_player::remove(1)
/// (on_player_ready's swap 0x284F46, the lobby menu's unload 0x21D120) walks that profile's kit
/// against the player's inventory in unload_to_profile (0x2FD2D0), which reads the inventory's item
/// of every armour piece the kit wears without a null check: the two must stay the pair the player
/// was made of. Only the look changes; the shown copy moves on with the character. A player
/// already on it keeps it unchanged: its inventory is still that of the profile copied in, and
/// the only other player that was on it (an earlier shown one) went with the game's swap. None:
/// no memory, nothing changed.
///
/// # Safety
/// `player` is the lobby's own character's shown player, on the lobby's thread.
unsafe fn pin(thread: &Thread, player: raw::Player) -> Option<()> {
    // SAFETY: the caller's player and its profile, live; the pinned profile is ours, constructed.
    unsafe {
        let own = player.profile()?;
        let pinned = match PINNED.get(thread) {
            Some(pinned) if pinned == own => return Some(()),
            Some(pinned) => {
                raw::engine_profile_assign(Some(pinned), Some(own));
                pinned
            }
            None => {
                let pinned = core::mem::ManuallyDrop::new(ProfileCopy::duplicate(own).ok()?).0;
                PINNED.set(thread, Some(pinned));
                pinned
            }
        };
        player.set_profile(Some(pinned));
    }
    Some(())
}

/// The shown player `old`'s model `old_model` out of the scene and `model` (whose reference the
/// player takes) in, its material moved over as add_model appends it.
///
/// # Safety
/// `old` is inserted in `world`'s scene, `old_model` its model; `renderer` the world's.
unsafe fn swap_model(old: raw::Player, old_model: raw::PlayerModel, model: raw::PlayerModel, world: raw::GameWorld,
                     renderer: raw::SceneRenderer) {
    // SAFETY: the caller's.
    unsafe {
        raw::engine_player_remove_models(Some(old));
        if old.material().is_some() {
            for pass in 0..2 {
                raw::engine_remove_model_material(Some(renderer), Some(old_model.scene_ref()), Some(old.material_slot()), pass);
            }
        }
        old.set_model(Some(model));
        let transform = old.transform().cast_const();
        raw::engine_add_model(Some(renderer), Some(model.scene_ref()), Some(world.scene()), transform, transform);
        if old.material().is_some() {
            for pass in 0..2 {
                raw::engine_append_model_material(Some(renderer), Some(model.scene_ref()), Some(old.material_slot()), pass);
            }
        }
    }
}

/// # Safety
/// One reference of `model` is ours.
unsafe fn release(model: raw::PlayerModel) {
    // SAFETY: the caller's reference; the game's own release at 0 (0x0E0210).
    unsafe {
        let refs = model.references();
        if core::sync::atomic::AtomicU32::from_ptr(refs).fetch_sub(1, Ordering::AcqRel) == 1 {
            raw::engine_release_player_model(Some(model), refs);
        }
    }
}

/// The lobby menu's unload (`lobby_dress.unload`): every kept look let go (the match needs the
/// memory). A skin of ours being made keeps the character's query: its cook reads copy shown+1,
/// which a setup_profile with no query held would write; its end clears the query and, the
/// character let go (the unload's +D2C9h), puts nothing on ([`put_on`]), as the game's own player
/// query ends (on_player_ready 0x284F7F).
pub fn unload(ctx: &Context<'_>) {
    // SAFETY: the site's ESI, the menu's own character.
    if unsafe { raw::site::lobby_dress_unload::character(ctx) }.is_some() {
        forget_kept(ctx.thread());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skin_not_put_on_makes_what_waits_else_the_dressed_copy() {
        // the lobby's unload let the character go: nothing, a waiting call too (as the game's 0x284F90)
        assert_eq!(fallback(true, true, true), Fallback::Nothing);
        assert_eq!(fallback(true, false, false), Fallback::Nothing);
        // a setup_profile came while the skin was made: its kit (copy shown+2), newer than ours
        assert_eq!(fallback(false, true, true), Fallback::Waiting);
        assert_eq!(fallback(false, true, false), Fallback::Waiting);
        assert_eq!(fallback(false, false, true), Fallback::Dressed);
        assert_eq!(fallback(false, false, false), Fallback::Nothing);
    }
}
