//! Patch 300: an armour piece put on or taken off in the lobby shows at once, and the
//! character's idle goes on untouched (docs/notes/lobby-dress.md; the owner, 2026-12-05: "I
//! expect immediate results when I switch armor", "having to wait for ~200ms and a freeze").
//!
//! The stock lobby makes its character's player again for every kit change: relocate_item sends
//! `46 00`, the lobby link ticks every 500 ms (network_client::tick 0x27B3B9), the server's
//! account (`87`) calls setup_profile, which asks for a whole new player (query class 54h: its
//! config, inventory, combined skin and bakes), and on_player_ready takes the shown player out,
//! lets it go and spawns the new one, whose animation player starts its idle from nothing.
//!
//! - **At the click** ([`on_asked`]): relocate_item's moves of the chosen kit, when they only put
//!   on or take off armour (slots 0..6), are applied to a copy of the account's profile, which
//!   setup_profile gets at once under a revision of ours. The player is asked for before the
//!   request leaves.
//! - **The answer** ([`on_compare`]): the server's account, its kit's items those of the copy
//!   shown or made from our revision, gives that copy its revision: setup_profile's early return
//!   (or patch 48's `again`) makes nothing again. A refused move makes the account's kit, as
//!   before.
//! - **The new player** ([`on_replacing`]): when the kit made differs from the one shown in
//!   armour only, the shown player stays and takes the new player's model (the combined skin
//!   with the new piece) and material; the new player goes with the query's result. The shown
//!   player's animation player, its idle's clip, time and blend, its weapon and its place are
//!   never touched, and it stays on the profile it was made from (its inventory's, which the
//!   game's removal walks together with it: a copy of ours). A weapon or anything else changed
//!   takes on_player_ready's own way.
//!
//! With `SKHID_LOBBY_TIMING=on` the timing of each change is logged (`lobby timing:` lines in
//! srp_patches.log): the click, the player's query, on_player_ready's own time, the longest
//! frame from the click to a second after it showed, and any lobby frame of 50 ms or more.
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU64, Ordering};

use crate::vostok::clock::{counter, divide, frequency};
use crate::vostok::lobby_dress::{
    self as engine, ARMOUR, Kit, Move, NotAsked, Pieces, Place, Replacing, Worn,
};
use crate::vostok::log::{Piece, line};
use crate::vostok::{Context, Flow, GameCell, LobbyDressOnReplacingExit, NoExit, Thread, lobby_inventory};

/// The kit `moves` leave `worn` wearing, when each only puts on or takes off armour, as the
/// server's rules make it (the session rules' relocate: an item leaves every slot it was in, a
/// slot it goes into holds it alone; a take-off of an item not worn there changes nothing).
/// None when a move is another (a weapon, a pocket, the shop) or nothing changes.
pub fn planned(worn: &Worn, moves: &[Move]) -> Option<Worn> {
    let armour = |slot: u8| ARMOUR.contains(&slot);
    let mut kit = *worn;
    for one in moves {
        match (one.from, one.to) {
            (Place::Slot(slot), Place::Inventory) if armour(slot) => {
                let place = kit.get_mut(usize::from(slot))?;
                if *place == Some(one.item) {
                    *place = None;
                }
            }
            (Place::Inventory, Place::Slot(slot)) if armour(slot) => put(&mut kit, one.item, slot)?,
            (Place::Slot(from), Place::Slot(slot)) if armour(from) && armour(slot) => put(&mut kit, one.item, slot)?,
            _ => return None,
        }
    }
    (kit != *worn).then_some(kit)
}

fn put(kit: &mut Worn, item: u32, slot: u8) -> Option<()> {
    for place in kit.iter_mut() {
        if *place == Some(item) {
            *place = None;
        }
    }
    *kit.get_mut(usize::from(slot))? = Some(item);
    Some(())
}

/// The weapon a kit's player holds, the only one drawn: base_player::initialize (0x2DADC6..
/// 0x2DAE05) takes slot 7's in hand, else slot 10's; mt_draw draws the held item (+128h) alone.
fn held(kit: &Pieces) -> Option<engine::Piece> {
    kit.get(PRIMARY).copied().flatten().or_else(|| kit.get(SECONDARY).copied().flatten())
}

const PRIMARY: usize = 7;
const SECONDARY: usize = 10;

/// What the lobby's character draws of a kit: its armour and the weapon in its hands (its
/// upgrades too). Ammunition, pockets, artefacts, grenades and a second weapon not held are not
/// drawn.
fn drawn(kit: &Pieces) -> (&[Option<engine::Piece>], Option<engine::Piece>) {
    (kit.get(..ARMOUR.end as usize).unwrap_or(&[]), held(kit))
}

/// Whether a kit made from `made` can go on the player shown from `shown`: the same weapon in
/// its hands, so the same held item and idle clips; what it draws differs in armour alone.
pub fn armour_only(shown: &Pieces, made: &Pieces) -> bool {
    held(shown) == held(made)
}

/// Whether a player of `asked` would look as one of `held` does: a change of what it does not
/// draw makes no new player.
pub fn looks_the_same(asked: &Pieces, held: &Pieces) -> bool {
    drawn(asked) == drawn(held)
}

/// The kit the character's copy `copy` (at `lobby_dress.compare`) was made or is being made for.
fn copy_kit(state: Character, copy: engine::Copy) -> Option<Kit> {
    match (state, copy) {
        (Character::Shown(kit), engine::Copy::Shown(_)) | (Character::Making { kit, .. }, engine::Copy::Making(_)) => {
            Some(kit)
        }
        _ => None,
    }
}


/// What the lobby's own character's players are made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Character {
    /// Not known (none shown yet, or one let go while made).
    Unknown,
    /// The player shown was made with this kit; none is being made.
    Shown(Kit),
    /// A player is being made with `kit`, the shown one (if any known) with `shown`.
    Making { shown: Option<Kit>, kit: Kit },
    /// on_player_ready runs for a player made with `kit`, a player of `shown` still shown.
    Ready { shown: Option<Kit>, kit: Kit },
}

/// What happens to the lobby's own character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    /// setup_profile asked for a player of this kit.
    Queried(Kit),
    /// on_player_ready begins; whether a player is shown, whether the made one was let go.
    Ready { shown: bool, cancelled: bool },
    /// on_player_ready with a player shown: whether the made player's look is shown now (its
    /// model put on the shown player, or the players swapped as the game does); false when the
    /// made player was let go.
    Replaced(bool),
    /// A skin query of ours ended: put on the shown player (true), or not (its fallback, if any,
    /// is a setup_profile whose own events follow).
    Skinned(bool),
}

/// The one transition of [`Character`]'s machine.
fn step(state: Character, event: Event) -> Character {
    let shown = match state {
        Character::Unknown => None,
        Character::Shown(kit) => Some(kit),
        Character::Making { shown, .. } | Character::Ready { shown, .. } => shown,
    };
    match (state, event) {
        (_, Event::Queried(kit)) => Character::Making { shown, kit },
        (Character::Making { .. }, Event::Ready { cancelled: true, .. }) => Character::Unknown,
        (Character::Making { kit, .. }, Event::Ready { shown: false, cancelled: false }) => Character::Shown(kit),
        (Character::Making { shown, kit }, Event::Ready { shown: true, cancelled: false }) => {
            Character::Ready { shown, kit }
        }
        (_, Event::Ready { .. }) => Character::Unknown,
        (Character::Ready { kit, .. }, Event::Replaced(true)) => Character::Shown(kit),
        (_, Event::Replaced(_)) => Character::Unknown,
        (Character::Making { kit, .. }, Event::Skinned(true)) => Character::Shown(kit),
        (_, Event::Skinned(true)) => Character::Unknown,
        (state, Event::Skinned(false)) => state,
    }
}

static CHARACTER: GameCell<Character> = GameCell::new(Character::Unknown);

/// A skin query's end (it runs in the game's dispatch of query callbacks, not in a hook of ours),
/// taken into the character's state before any other event; its timing's line.
fn settle(thread: &Thread) {
    if let Some(done) = engine::take_skinned(thread) {
        CHARACTER.set(thread, step(CHARACTER.get(thread), Event::Skinned(done.put_on)));
        timing(thread, |t| t.skinned(thread, done.at, done.put_on));
    }
}

/// Our kit revisions, counted (vostok tags them).
static SERIAL: GameCell<u32> = GameCell::new(0);

/// relocate_item before `46 00` leaves: an armour change of the shown kit dressed now.
pub fn on_asked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    settle(thread);
    let now = now(thread);
    timing(thread, |t| t.asked(now));
    let said = dress_now(thread, engine::asked(ctx));
    timing(thread, |t| t.said(said));
    Flow::Continue
}

fn dress_now(thread: &Thread, asked: Result<engine::Asked, NotAsked>) -> &'static str {
    match &asked {
        Ok(asked) => match planned(&asked.worn, asked.moves()) {
            Some(worn) => {
                let serial = SERIAL.get(thread).wrapping_add(1);
                SERIAL.set(thread, serial);
                match engine::dress(thread, asked, &worn, serial, armour_only) {
                    Ok(engine::Dressed::Skin) => {
                        CHARACTER.set(thread, step(CHARACTER.get(thread), Event::Queried(asked.kit)));
                        let now = now(thread);
                        timing(thread, |t| t.queried(thread, now));
                        "dressed at the click: its skin alone asked for"
                    }
                    Ok(engine::Dressed::Kept) => {
                        let shown = step(step(CHARACTER.get(thread), Event::Queried(asked.kit)), Event::Skinned(true));
                        CHARACTER.set(thread, shown);
                        let now = now(thread);
                        timing(thread, |t| {
                            t.queried(thread, now);
                            t.skinned(thread, now, true);
                        });
                        "dressed at the click: a look worn lately put on at once"
                    }
                    Ok(engine::Dressed::Player) => "dressed at the click: a player asked for",
                    Err(_) => "not dressed (no copy made)",
                }
            }
            None => "not an armour change",
        },
        Err(NotAsked::OtherKit) => "the character shows another kit",
        Err(NotAsked::NotOurs) => "not the lobby's own character",
        Err(NotAsked::Unread) => "moves not read",
    }
}

/// setup_profile: the kit asked draws as the copy shown or being made of the same kit does (the
/// server's account confirming a click dressed at once, or a change of what is not drawn: a
/// pocket, ammunition, an artefact): that copy takes its revision and nothing is made again.
pub fn on_compare(ctx: &mut Context<'_>) -> Flow<NoExit> {
    settle(ctx.thread());
    let state = CHARACTER.get(ctx.thread());
    if let Some(compared) = engine::compare(ctx)
        && compared.same_id
        && compared.held_revision != compared.asked_revision
        && copy_kit(state, compared.copy) == Some(compared.kit)
        && looks_the_same(&compared.asked, &compared.held)
    {
        engine::adopt(ctx, &compared);
        let thread = ctx.thread();
        let now = now(thread);
        timing(thread, |t| t.adopted(thread, now));
    }
    Flow::Continue
}

/// setup_profile asked for a player.
pub fn on_query(ctx: &mut Context<'_>) -> Flow<NoExit> {
    settle(ctx.thread());
    if let Some(kit) = engine::own_kit(engine::query_character(ctx)) {
        let thread = ctx.thread();
        CHARACTER.set(thread, step(CHARACTER.get(thread), Event::Queried(kit)));
        let now = now(thread);
        timing(thread, |t| t.queried(thread, now));
    }
    Flow::Continue
}

/// on_player_ready's start.
pub fn on_ready(ctx: &mut Context<'_>) -> Flow<NoExit> {
    settle(ctx.thread());
    let character = engine::ready_character(ctx);
    if engine::own_kit(character).is_some() {
        let thread = ctx.thread();
        let event = Event::Ready { shown: engine::shows_player(character), cancelled: engine::cancelled(character) };
        CHARACTER.set(thread, step(CHARACTER.get(thread), event));
        let now = now(thread);
        timing(thread, |t| t.ready(now));
    }
    Flow::Continue
}

/// on_player_ready with a player shown: an armour change put on it.
pub fn on_replacing(ctx: &mut Context<'_>) -> Flow<LobbyDressOnReplacingExit> {
    settle(ctx.thread());
    let character = engine::replacing_character(ctx);
    if engine::own_kit(character).is_none() {
        return Flow::Continue;
    }
    let thread = ctx.thread();
    let state = CHARACTER.get(thread);
    let made = !engine::cancelled(character);
    let kept = match state {
        Character::Ready { shown: Some(shown), kit } if shown == kit && made => {
            engine::replacing(ctx, kit).is_some_and(|Replacing { shown, made }| armour_only(&shown, &made))
                && engine::transplant(ctx)
        }
        _ => false,
    };
    CHARACTER.set(thread, step(state, Event::Replaced(made)));
    timing(thread, |t| t.kept = kept);
    if kept { Flow::Exit(LobbyDressOnReplacingExit::Kept) } else { Flow::Continue }
}

/// The lobby menu's unload: the kept looks let go.
pub fn on_unload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    engine::unload(ctx);
    Flow::Continue
}

/// memory.arenas_ready: the timing's hooks written when `SKHID_LOBBY_TIMING` is on.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if lobby_inventory::timing_asked(ctx.thread()) {
        // a refusal leaves the game's bytes: the timing stays off
        if engine::start_timing(ctx).is_ok() {
            TIMING.set(ctx.thread(), Some(Timing::NEW));
        }
    }
    Flow::Continue
}

/// on_player_ready's end.
pub fn on_shown(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if engine::own_kit(engine::shown_character(ctx)).is_some() {
        let thread = ctx.thread();
        let now = now(thread);
        timing(thread, |t| t.shown(thread, now));
    }
    Flow::Continue
}

/// lobby_character::update, the lobby's own character's: a frame.
pub fn on_update(ctx: &mut Context<'_>) -> Flow<NoExit> {
    settle(ctx.thread());
    if engine::own_kit(engine::updated_character(ctx)).is_some() {
        let thread = ctx.thread();
        let now = now(thread);
        timing(thread, |t| t.frame(thread, now));
    }
    Flow::Continue
}

/// The counter at the lobby's last timed player query (0 none): the cook's stages, on the resource
/// threads, are logged against it.
static QUERIED: AtomicU64 = AtomicU64::new(0);

fn cook_stage(ctx: &Context<'_>, what: &str) {
    let start = QUERIED.load(Ordering::Acquire);
    if start == 0 {
        return;
    }
    let thread = ctx.thread();
    let t = tenths(thread, counter(thread).wrapping_sub(start));
    if t > 10 * 10_000 {
        return; // ten seconds on: not this query's (a match's players)
    }
    line(&[
        Piece::Text("lobby timing: cook: "), Piece::Text(what), Piece::Text(" "), Piece::Dec(t / 10), Piece::Text("."),
        Piece::Dec(t % 10), Piece::Text(" ms after the query"),
    ]);
}

pub fn on_player_config(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "player config read");
    Flow::Continue
}

pub fn on_skin_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "kit items' configs read, the skin asked for");
    Flow::Continue
}

pub fn on_skin_query(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "a combined skin made (not cached)");
    Flow::Continue
}

pub fn on_skin_parts(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "the skin's part meshes read");
    Flow::Continue
}

pub fn on_skin_materials(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "the skin's materials and textures loaded");
    Flow::Continue
}

pub fn on_skin_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    cook_stage(ctx, "the skin made (meshes and buffers)");
    Flow::Continue
}

/// The timing of one change, from the click (or the query, without one) to a second after the
/// character showed it.
#[derive(Clone, Copy)]
enum Change {
    Quiet,
    Open { asked: Option<u64>, query: Option<u64>, ready: Option<u64>, shown: Option<u64>, longest: u64 },
}

#[derive(Clone, Copy)]
struct Timing {
    change: Change,
    last_frame: Option<u64>,
    kept: bool,
}

static TIMING: GameCell<Option<Timing>> = GameCell::new(None);

/// The performance counter, read only while the timing is on (0 otherwise).
fn now(thread: &Thread) -> u64 {
    if TIMING.get(thread).is_some() { counter(thread) } else { 0 }
}

fn timing(thread: &Thread, f: impl FnOnce(&mut Timing)) {
    if let Some(mut t) = TIMING.get(thread) {
        f(&mut t);
        TIMING.set(thread, Some(t));
    }
}

/// `ticks` of the performance counter in tenths of a millisecond.
fn tenths(thread: &Thread, ticks: u64) -> u32 {
    let frequency = frequency(thread).max(1);
    u32::try_from(divide(ticks.saturating_mul(10_000), frequency)).unwrap_or(u32::MAX)
}

impl Timing {
    const NEW: Timing = Timing { change: Change::Quiet, last_frame: None, kept: false };

    fn asked(&mut self, now: u64) {
        self.change = Change::Open { asked: Some(now), query: None, ready: None, shown: None, longest: 0 };
        self.kept = false;
    }

    fn said(&mut self, said: &str) {
        line(&[Piece::Text("lobby timing: kit move asked: "), Piece::Text(said)]);
    }

    fn adopted(&mut self, _: &Thread, _: u64) {
        line(&[Piece::Text("lobby timing: the server's kit draws as the one shown: nothing made again")]);
    }

    fn queried(&mut self, thread: &Thread, now: u64) {
        QUERIED.store(now, Ordering::Release);
        match &mut self.change {
            Change::Open { asked, query: query @ None, .. } => {
                *query = Some(now);
                if let Some(asked) = *asked {
                    let t = tenths(thread, now.wrapping_sub(asked));
                    line(&[
                        Piece::Text("lobby timing: player asked "), Piece::Dec(t / 10), Piece::Text("."), Piece::Dec(t % 10),
                        Piece::Text(" ms after the click"),
                    ]);
                }
            }
            Change::Open { .. } => {}
            Change::Quiet => {
                self.change = Change::Open { asked: None, query: Some(now), ready: None, shown: None, longest: 0 };
                self.kept = false;
                line(&[Piece::Text("lobby timing: player asked (no click: the server's kit or another call)")]);
            }
        }
    }

    fn ready(&mut self, now: u64) {
        if let Change::Open { ready, .. } = &mut self.change {
            *ready = Some(now);
        }
    }

    fn shown(&mut self, thread: &Thread, now: u64) {
        let Change::Open { asked, query, ready, shown, .. } = &mut self.change else { return };
        if shown.is_some() {
            return;
        }
        *shown = Some(now);
        let since = |t: Option<u64>| tenths(thread, t.map_or(0, |t| now.wrapping_sub(t)));
        let (click, made, own) = (since(*asked), since(*query), since(*ready));
        line(&[
            Piece::Text("lobby timing: character shown "), Piece::Dec(click / 10), Piece::Text("."), Piece::Dec(click % 10),
            Piece::Text(" ms after the click (made in "), Piece::Dec(made / 10), Piece::Text("."), Piece::Dec(made % 10),
            Piece::Text(" ms, on_player_ready "), Piece::Dec(own / 10), Piece::Text("."), Piece::Dec(own % 10),
            Piece::Text(if self.kept { " ms, the model put on the player shown)" } else { " ms, the players swapped)" }),
        ]);
    }

    fn skinned(&mut self, thread: &Thread, at: u64, put_on: bool) {
        let Change::Open { asked, query, shown, .. } = &mut self.change else { return };
        if shown.is_some() {
            return;
        }
        *shown = Some(at);
        let since = |t: Option<u64>| tenths(thread, t.map_or(0, |t| at.wrapping_sub(t)));
        let (click, made) = (since(*asked), since(*query));
        line(&[
            Piece::Text("lobby timing: character shown "), Piece::Dec(click / 10), Piece::Text("."), Piece::Dec(click % 10),
            Piece::Text(" ms after the click (made in "), Piece::Dec(made / 10), Piece::Text("."), Piece::Dec(made % 10),
            Piece::Text(if put_on { " ms, its skin alone put on the player shown)" } else { " ms, the skin not put on)" }),
        ]);
    }

    fn frame(&mut self, thread: &Thread, now: u64) {
        let gap = self.last_frame.map(|last| now.wrapping_sub(last));
        self.last_frame = Some(now);
        let Some(gap) = gap else { return };
        let g = tenths(thread, gap);
        if g >= 500 {
            line(&[Piece::Text("lobby timing: frame of "), Piece::Dec(g / 10), Piece::Text("."), Piece::Dec(g % 10), Piece::Text(" ms")]);
        }
        if let Change::Open { shown, longest, .. } = &mut self.change {
            *longest = (*longest).max(gap);
            if let Some(shown) = *shown
                && tenths(thread, now.wrapping_sub(shown)) >= 10_000
            {
                let l = tenths(thread, *longest);
                line(&[
                    Piece::Text("lobby timing: longest frame from the click to 1 s after it showed: "), Piece::Dec(l / 10),
                    Piece::Text("."), Piece::Dec(l % 10), Piece::Text(" ms"),
                ]);
                self.change = Change::Quiet;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::lobby_dress::SLOTS;

    fn worn(pairs: &[(usize, u32)]) -> Worn {
        let mut w = [None; SLOTS];
        for &(slot, id) in pairs {
            w[slot] = Some(id);
        }
        w
    }
    fn put(item: u32, to: u8) -> Move {
        Move { item, from: Place::Inventory, to: Place::Slot(to) }
    }
    fn off(item: u32, from: u8) -> Move {
        Move { item, from: Place::Slot(from), to: Place::Inventory }
    }

    #[test]
    fn a_piece_put_on_replaces_the_one_in_its_slot_and_leaves_the_rest() {
        let before = worn(&[(0, 10), (2, 20), (7, 70)]);
        assert_eq!(planned(&before, &[put(11, 0)]), Some(worn(&[(0, 11), (2, 20), (7, 70)])));
    }

    #[test]
    fn covering_take_offs_and_a_put_together() {
        let before = worn(&[(0, 10), (1, 15), (7, 70)]);
        // a closed helmet: the mask taken off, the helmet put on (relocate_item's moves)
        assert_eq!(planned(&before, &[off(15, 1), put(12, 0)]), Some(worn(&[(0, 12), (7, 70)])));
    }

    #[test]
    fn a_take_off_of_an_item_not_worn_there_changes_nothing() {
        let before = worn(&[(0, 10)]);
        assert_eq!(planned(&before, &[off(99, 0)]), None);
    }

    #[test]
    fn an_item_moves_out_of_the_slot_it_was_in() {
        let before = worn(&[(4, 40), (5, 50)]);
        let moved = Move { item: 40, from: Place::Slot(4), to: Place::Slot(5) };
        assert_eq!(planned(&before, &[moved]), Some(worn(&[(5, 40)])));
    }

    #[test]
    fn weapons_pockets_and_the_shop_are_not_planned() {
        let before = worn(&[(0, 10), (7, 70)]);
        assert_eq!(planned(&before, &[put(71, 7)]), None);
        assert_eq!(planned(&before, &[put(130, 13)]), None);
        assert_eq!(planned(&before, &[put(11, 0), put(71, 7)]), None);
        let bought = Move { item: 0, from: Place::Elsewhere, to: Place::Slot(0) };
        assert_eq!(planned(&before, &[bought]), None);
    }

    fn pieces(pairs: &[(usize, u32)]) -> Pieces {
        let mut p = [None; SLOTS];
        for &(slot, id) in pairs {
            p[slot] = Some(engine::Piece { id, dict: id as u16, upgrades: Default::default() });
        }
        p
    }

    #[test]
    fn the_shown_player_keeps_its_hands_and_takes_any_armour() {
        let shown = pieces(&[(0, 10), (2, 20), (7, 70), (8, 80)]);
        assert!(armour_only(&shown, &pieces(&[(0, 11), (2, 20), (7, 70), (8, 80)])));
        assert!(armour_only(&shown, &pieces(&[(7, 70), (8, 80)])));
        // ammunition or a pocket is not drawn
        assert!(armour_only(&shown, &pieces(&[(0, 10), (2, 20), (7, 70)])));
        assert!(armour_only(&shown, &pieces(&[(0, 11), (2, 20), (7, 70), (8, 80), (13, 130)])));
        assert!(!armour_only(&shown, &pieces(&[(0, 10), (2, 20), (7, 71), (8, 80)])));
        // no first weapon: the second is in its hands
        assert!(!armour_only(&shown, &pieces(&[(0, 10), (2, 20), (10, 100)])));
    }

    /// `kit` with one upgrade record on its slot `slot`'s piece.
    fn upgraded(mut kit: Pieces, slot: usize) -> Pieces {
        if let Some(piece) = kit[slot].as_mut() {
            piece.upgrades = engine::Records::of(&[Default::default()]).unwrap();
        }
        kit
    }

    #[test]
    fn what_is_not_drawn_makes_no_new_player() {
        let shown = pieces(&[(0, 10), (2, 20), (7, 70), (8, 80), (10, 100), (13, 130), (19, 190)]);
        // ammunition, a pocket, an artefact, a grenade, the second weapon behind the first
        for asked in [
            pieces(&[(0, 10), (2, 20), (7, 70), (10, 100), (13, 130), (19, 190)]),
            pieces(&[(0, 10), (2, 20), (7, 70), (8, 80), (10, 100), (13, 131), (14, 140), (19, 190)]),
            pieces(&[(0, 10), (2, 20), (7, 70), (8, 80), (10, 100), (13, 130)]),
            pieces(&[(0, 10), (2, 20), (7, 70), (8, 80), (10, 100), (11, 110), (13, 130), (19, 190)]),
            pieces(&[(0, 10), (2, 20), (7, 70), (8, 80), (10, 101), (13, 130), (19, 190)]),
        ] {
            assert!(looks_the_same(&asked, &shown));
        }
        // a piece of armour, the weapon in its hands, its upgrades; the second weapon held when no first
        assert!(!looks_the_same(&pieces(&[(0, 11), (2, 20), (7, 70), (8, 80), (10, 100), (13, 130), (19, 190)]), &shown));
        assert!(!looks_the_same(&pieces(&[(0, 10), (7, 70), (8, 80), (10, 100), (13, 130), (19, 190)]), &shown));
        assert!(!looks_the_same(&pieces(&[(0, 10), (2, 20), (7, 71), (8, 80), (10, 100), (13, 130), (19, 190)]), &shown));
        assert!(!looks_the_same(&upgraded(shown, 7), &shown));
        let second = pieces(&[(0, 10), (10, 100)]);
        assert!(!looks_the_same(&pieces(&[(0, 10), (10, 101)]), &second));
        assert!(looks_the_same(&pieces(&[(0, 10), (10, 100), (8, 80)]), &second));
    }

    #[test]
    fn a_copy_is_compared_for_the_kit_it_was_made_for() {
        let (k, j) = (Kit::of(0).unwrap(), Kit::of(1).unwrap());
        assert_eq!(copy_kit(Character::Shown(k), engine::Copy::Shown(1)), Some(k));
        assert_eq!(copy_kit(Character::Making { shown: Some(j), kit: k }, engine::Copy::Making(2)), Some(k));
        // a player being made is compared with what it is made of, never the shown one's kit
        assert_eq!(copy_kit(Character::Making { shown: Some(j), kit: k }, engine::Copy::Shown(1)), None);
        assert_eq!(copy_kit(Character::Unknown, engine::Copy::Shown(1)), None);
        assert_eq!(copy_kit(Character::Ready { shown: Some(k), kit: k }, engine::Copy::Shown(1)), None);
    }

    #[test]
    fn the_character_machine() {
        let k = Kit::of(1).unwrap();
        let j = Kit::of(2).unwrap();
        let s = step(Character::Unknown, Event::Queried(k));
        assert_eq!(s, Character::Making { shown: None, kit: k });
        let s = step(s, Event::Ready { shown: false, cancelled: false });
        assert_eq!(s, Character::Shown(k));
        let s = step(s, Event::Queried(k));
        assert_eq!(s, Character::Making { shown: Some(k), kit: k });
        let s = step(s, Event::Ready { shown: true, cancelled: false });
        assert_eq!(s, Character::Ready { shown: Some(k), kit: k });
        assert_eq!(step(s, Event::Replaced(true)), Character::Shown(k));
        assert_eq!(step(s, Event::Replaced(false)), Character::Unknown);
        let other = step(Character::Shown(k), Event::Queried(j));
        assert_eq!(step(other, Event::Ready { shown: true, cancelled: false }), Character::Ready { shown: Some(k), kit: j });
        assert_eq!(step(Character::Making { shown: Some(k), kit: k }, Event::Ready { shown: true, cancelled: true }),
                   Character::Unknown);
        assert_eq!(step(Character::Shown(k), Event::Ready { shown: true, cancelled: false }), Character::Unknown);
        // a skin of ours: made, put on; or not (a fallback setup_profile's events follow)
        let making = step(Character::Shown(k), Event::Queried(k));
        assert_eq!(step(making, Event::Skinned(true)), Character::Shown(k));
        assert_eq!(step(making, Event::Skinned(false)), making);
    }
}
