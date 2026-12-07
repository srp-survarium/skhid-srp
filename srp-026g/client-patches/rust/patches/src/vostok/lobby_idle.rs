//! Patch 282's runtime (`patches::lobby_idle`, docs/notes/lobby-dress.md, "The idle over a
//! swap"): the idle clip the lobby's own character plays when its player is swapped, and the new
//! player's first pick made that clip, at the same time into it.
//!
//! The lobby plays one random clip of the held weapon's preview list after another
//! (player_logic_preview_state::selected_animations 0x296D00, each blended in over 0.3 s). Most
//! weapons share one list (the AK family's clips), so the clip playing is very often one the new
//! weapon has too.

use core::sync::atomic::{AtomicU32, Ordering};

use super::cell::GameCell;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::log::{Piece, line};
use super::ui::c_string;
use crate::raw;

/// A player, by its address: a key to compare with, never turned back into a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor(u32);

/// A clip by what it is: a 64-bit hash of its resource's bytes and their count (a key; the clip
/// may be gone when it is compared). The same motion is often in several files: a weapon's own
/// folder holds a copy of the AK family's clip (`weapons/ppsh/.../idle_wpn_loby_6` and
/// `weapons/ak/.../idle_wpn_loby_6`), and one list names a clip twice under two spellings
/// (`idle_wpn_lobby_5`, `idle_wpn_loby_5`); their bytes are the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    hash: u64,
    count: u32,
}

const NAME_LIMIT: usize = 200;

/// # Safety
/// `resource` is a live managed resource, on the game's thread.
unsafe fn clip(resource: raw::ManagedResource) -> Clip {
    // FNV-1a's 64-bit offset basis and prime, of 16-bit parts, over the bytes eight at a time
    const OFFSET: u64 = 0xcbf2 << 48 | 0x9ce4 << 32 | 0x8422 << 16 | 0x2325;
    const PRIME: u64 = 1 << 40 | 0x1b3;
    let mut room = raw::PinnedResourceStorage::zeroed();
    // SAFETY: the caller's; the bytes are read while the resource is pinned (`pin`).
    unsafe {
        let (pinned, bytes) = pin(resource, &mut room);
        let count = bytes.len() as u32;
        let hash = {
            let words = bytes.chunks_exact(8);
            let tail = words.remainder().iter().fold(0u64, |word, &byte| word << 8 | u64::from(byte));
            words
                .map(|word| u64::from_le_bytes([word[0], word[1], word[2], word[3], word[4], word[5], word[6], word[7]]))
                .chain(core::iter::once(tail))
                .fold(OFFSET, |hash, word| (hash ^ word).wrapping_mul(PRIME))
        };
        unpin(pinned);
        Clip { hash, count }
    }
}

/// A clip's bytes, pinned (the game's own way to read one, 0x395070: the pinned pointer takes a
/// reference, taken here first, and gives it back at [`unpin`]).
///
/// # Safety
/// `resource` is a live managed resource, on the game's thread; the slice lives until `unpin`.
unsafe fn pin<'a>(resource: raw::ManagedResource, room: &'a mut raw::PinnedResourceStorage) -> (raw::PinnedResource, &'a [u8]) {
    // SAFETY: the caller's.
    unsafe {
        AtomicU32::from_ptr(resource.references()).fetch_add(1, Ordering::AcqRel);
        let pinned = room.handle();
        raw::engine_pin_resource(Some(pinned), Some(resource));
        let (from, count) = (pinned.bytes(), *pinned.count() as usize);
        let bytes = if from.is_null() { &[][..] } else { core::slice::from_raw_parts(from.cast_const(), count) };
        (pinned, bytes)
    }
}

/// # Safety
/// `pinned` is [`pin`]'s, its bytes no longer read.
unsafe fn unpin(pinned: raw::PinnedResource) {
    // SAFETY: the caller's.
    unsafe { raw::engine_unpin_resource(Some(pinned)) };
}

/// Whether two clips are one take: the same motion in two files. The weapons' folders keep their
/// own copies of the AK family's clips (`weapons/ppsh/.../idle_wpn_loby_6` and
/// `weapons/ak/.../idle_wpn_loby_6`: 189300 and 189292 bytes, 2293 of them differing at the same
/// place, 1.2 %; the MP-153's and the Remington's 1.0 and 1.1 %), and the AK list names one clip
/// twice (`idle_wpn_lobby_5`, `idle_wpn_loby_5`: 276356 bytes each, 0.35 % differing). Clips of
/// another take differ in most of their bytes (the TT-33's `idle_wpn_loby_1` against the AK's: 56
/// %). One take: lengths within 64 bytes and under 2 % of the bytes they share differing.
///
/// # Safety
/// Both are live managed resources, on the game's thread.
unsafe fn same_take(a: raw::ManagedResource, b: raw::ManagedResource) -> bool {
    if a.address() == b.address() {
        return true;
    }
    let (mut room_a, mut room_b) = (raw::PinnedResourceStorage::zeroed(), raw::PinnedResourceStorage::zeroed());
    // SAFETY: the caller's; both pinned while their bytes are compared, then let go.
    unsafe {
        let (pinned_a, bytes_a) = pin(a, &mut room_a);
        let (pinned_b, bytes_b) = pin(b, &mut room_b);
        let shared = bytes_a.len().min(bytes_b.len());
        let close = shared != 0 && bytes_a.len().abs_diff(bytes_b.len()) <= 64;
        let differing = if close { bytes_a.iter().zip(bytes_b).filter(|(x, y)| x != y).count() } else { shared };
        unpin(pinned_b);
        unpin(pinned_a);
        close && differing * 50 < shared
    }
}

/// `resource`'s name in the patches' log, after `what`.
///
/// # Safety
/// `resource` is a live managed resource.
unsafe fn say(what: &str, resource: raw::ManagedResource) {
    // SAFETY: the caller's.
    let name = unsafe { resource.name_entry().and_then(|entry| c_string(entry.name(), NAME_LIMIT)) };
    let name = name.and_then(|name| name.to_str().ok()).unwrap_or("?");
    line(&[Piece::Text("lobby idle: "), Piece::Text(what), Piece::Text(name)]);
}

/// Where an idle is: its clip, the interval of it and the time into that interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phase {
    pub clip: Clip,
    interval: u32,
    seconds: f32,
}

impl Phase {
    /// The time into the interval, in milliseconds (for a log line).
    pub fn millis(&self) -> u32 {
        (self.seconds.max(0.0) * 1000.0) as u32
    }
}

/// # Safety
/// `character` is a live lobby character, on the lobby's thread.
unsafe fn own(character: raw::LobbyCharacter) -> bool {
    // SAFETY: the caller's; its menu lives with it, and the menu's own character is its field.
    unsafe { character.menu().and_then(|menu| menu.character()) == Some(character) }
}

/// The idle clip each player's preview state picked last, by the player's and the clip's
/// addresses (keys): the lobby's three characters and one more.
static PICKED: GameCell<[Option<(u32, u32)>; 4]> = GameCell::new([None; 4]);

/// A preview state's lexeme is made (`lobby_idle.start`): a list's place lent at the pick holds
/// its own clip again, and the clip picked is its player's idle. The player's mixing tree also
/// plays the held item's own clip, and during a blend the idle before, so this is how the idle
/// is told among them.
pub fn lexeme_made(ctx: &Context<'_>) {
    let thread = ctx.thread();
    give_back(thread);
    // SAFETY: the site's EBX and EDI: the preview state and the lexeme parameters
    // animation_lexeme_init just filled with the picked clip's intervals (the first holds it).
    let picked = unsafe {
        let Some(state) = raw::site::lobby_idle_start::state(ctx) else { return };
        let Some(player) = state.selector().and_then(|selector| selector.preview_player()) else { return };
        let Some(parameters) = raw::site::lobby_idle_start::parameters(ctx) else { return };
        if *parameters.count() == 0 {
            return;
        }
        let Some(clip) = parameters.intervals().and_then(|intervals| intervals.at(0).clip()) else { return };
        (player.address(), clip.address())
    };
    let mut all = PICKED.get(thread);
    match all.iter().position(|slot| slot.is_some_and(|(player, _)| player == picked.0)) {
        Some(at) => all[at] = Some(picked),
        None => {
            all.rotate_right(1);
            all[0] = Some(picked);
        }
    }
    PICKED.set(thread, all);
}

/// The idle `player` plays: the state of its tree that plays the clip its preview state picked
/// last (`PICKED`), and that clip.
///
/// # Safety
/// `player` is alive, its animation tree its own (on the lobby's thread, between ticks).
unsafe fn playing(thread: &Thread, player: raw::Player) -> Option<(Phase, raw::ManagedResource)> {
    let idle = PICKED.get(thread).into_iter().flatten().find(|(picked, _)| *picked == player.address())?.1;
    // SAFETY: the caller's; the tree holds animation_count consecutive states while it lives, and
    // each state's node its intervals, the state's +5Ch the one it plays (read the same way at
    // 0x39EE24..0x39EE36).
    unsafe {
        let tree = player.animation_tree()?;
        let states = tree.animations()?;
        (0..*tree.animation_count() as usize).find_map(|at| {
            let state = states.at(at);
            let interval = *state.interval();
            let resource = state.node()?.intervals()?.at(interval as usize).clip()?;
            (resource.address() == idle)
                .then(|| (Phase { clip: clip(resource), interval, seconds: *state.seconds() }, resource))
        })
    }
}

/// The old idle's clip, one reference of it ours, from the swap until the new player's first
/// lexeme: the clip a cross-fade starts from, when the new weapon has it not.
static HELD: GameCell<Option<raw::ManagedResource>> = GameCell::new(None);

/// The held clip goes back (the resource goes with our reference when it is the last).
fn let_go(thread: &Thread) {
    let Some(resource) = HELD.get(thread) else { return };
    HELD.set(thread, None);
    let holder = resource.address();
    // SAFETY: one reference of the resource is ours (`hold`); the game's own release of a
    // managed pointer (0x11450), on the game's thread, over a holder of ours it does not clear.
    unsafe { raw::engine_managed_release((&holder as *const u32).cast_mut().cast()) };
}

/// `resource` is held (one reference ours) in place of the clip held before.
///
/// # Safety
/// `resource` is a live managed resource.
unsafe fn hold(thread: &Thread, resource: raw::ManagedResource) {
    let_go(thread);
    // SAFETY: the caller's; a reference taken as the game takes one (lock xadd +DCh, 0x296D51).
    unsafe { AtomicU32::from_ptr(resource.references()).fetch_add(1, Ordering::AcqRel) };
    HELD.set(thread, Some(resource));
}

/// A preview list's place lent to the held clip for one pick, and the clip it holds.
/// The address of the clip the new player's first pick took (its own, or the held one lent),
/// from the pick to its lexeme.
static PICKED_NOW: GameCell<Option<u32>> = GameCell::new(None);

static LENT: GameCell<Option<(raw::PreviewClipEntry, Option<raw::ManagedResource>)>> = GameCell::new(None);

/// on_player_ready before the shown player is taken out (`lobby_idle.replacing`), for the lobby's
/// own character (None for another): the idle its shown player plays, when a made player is to
/// take its place (None: a cancelled player, no player shown, no idle); its clip is held.
pub fn replacing(ctx: &Context<'_>) -> Option<Option<Phase>> {
    let thread = ctx.thread();
    // SAFETY: the site's EBX, on_player_ready's character, on the lobby's thread; its shown
    // player is still in the scene, untouched by this call so far, its clips alive.
    unsafe {
        let character = raw::site::lobby_idle_replacing::character(ctx).filter(|c| own(*c))?;
        let idle = if *character.cancelled() != 0 { None } else { character.player().and_then(|player| playing(thread, player)) };
        match idle {
            Some((phase, resource)) => {
                hold(thread, resource);
                Some(Some(phase))
            }
            None => {
                let_go(thread);
                Some(None)
            }
        }
    }
}

/// on_player_ready with the made player in place, before its spawn (`lobby_idle.installed`): that
/// player, when the character is the lobby's own.
pub fn installed(ctx: &Context<'_>) -> Option<Actor> {
    // SAFETY: the site's EBX, the character whose new player on_player_ready just put in.
    unsafe {
        let character = raw::site::lobby_idle_installed::character(ctx).filter(|c| own(*c))?;
        character.player().map(|player| Actor(player.address()))
    }
}

/// How the new player's first pick was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Its weapon's list has the old idle's file: picked.
    Same,
    /// It has it not: the held old clip is lent the game's pick's place for this pick.
    Lent,
    /// It has it not, and no clip is held: the game's pick.
    Own,
}

/// The preview state at `lobby_idle.pick`, when it is `actor`'s (None for another's): its pick is
/// `phase`'s clip, its own or the held one. With `log`, the list's clips' names are said.
pub fn pick(ctx: &mut Context<'_>, actor: Actor, phase: &Phase, log: bool) -> Option<Pick> {
    let thread = ctx.thread();
    // SAFETY: the site's EBX, the preview state choosing; its selector's player is the one whose
    // animation player it subscribed to (initialize 0x296B55); its list holds `count` managed
    // clips, indexed by the pick (0x296D1E), each alive while the state holds it. A place lent is
    // given back at `lobby_idle.start` in the same call (0x296D1E..0x296E29 has no way out), which
    // reads it only to take the clip (0x296D33..0x296D51, its own reference).
    unsafe {
        let state = raw::site::lobby_idle_pick::state(ctx)?;
        let player = state.selector()?.preview_player()?;
        if player.address() != actor.0 {
            return None;
        }
        let clips = state.clips()?;
        let count = *state.count() as usize;
        if log {
            for at in 0..count {
                if let Some(resource) = clips.at(at).clip() {
                    say("the new weapon's clip ", resource);
                }
            }
        }
        let own = (0..count).find(|&at| clips.at(at).clip().is_some_and(|resource| clip(resource) == phase.clip));
        if log && let Some(resource) = own.and_then(|at| clips.at(at).clip()) {
            say("the same clip in the new weapon's list ", resource);
        }
        // another file of the same take (a weapon's own copy of the clip)
        let take = || HELD.get(thread).and_then(|held| (0..count).find(|&at| clips.at(at).clip().is_some_and(|resource| same_take(held, resource))));
        if let Some(index) = own.or_else(take) {
            if log && own.is_none() && let Some(resource) = clips.at(index).clip() {
                say("the same take in the new weapon's list ", resource);
            }
            PICKED_NOW.set(thread, clips.at(index).clip().map(|resource| resource.address()));
            ctx.set_reg(Reg::Eax, index as u32);
            return Some(Pick::Same);
        }
        PICKED_NOW.set(thread, HELD.get(thread).map(|held| held.address()));
        let index = ctx.reg(Reg::Eax) as usize;
        match HELD.get(thread) {
            Some(held) if index < count => {
                let entry = clips.at(index);
                LENT.set(thread, Some((entry, entry.clip())));
                entry.set_clip(Some(held));
                Some(Pick::Lent)
            }
            _ => Some(Pick::Own),
        }
    }
}

/// The lexeme's parameters at `lobby_idle.start`, after [`lexeme_made`]. When the preview state is `actor`'s (None for another's): the picked clip starts in `phase`'s
/// interval at its time, when its intervals are that clip's and the time is within the interval
/// (Some(true)); Some(false) when they are not (the game's start stays). The held clip goes back
/// either way: the lexeme holds its own references.
pub fn start(ctx: &Context<'_>, actor: Actor, phase: &Phase) -> Option<bool> {
    let thread = ctx.thread();
    // SAFETY: the site's EBX and EDI: the preview state, and the lexeme parameters
    // animation_lexeme_init just filled with the picked clip's `count` intervals; nothing has read
    // their start yet (binary_tree_animation_node at 0x296E33).
    unsafe {
        let state = raw::site::lobby_idle_start::state(ctx)?;
        if state.selector()?.preview_player()?.address() != actor.0 {
            return None;
        }
        let parameters = raw::site::lobby_idle_start::parameters(ctx)?;
        let started = match parameters.intervals() {
            Some(intervals) if phase.interval < *parameters.count() => {
                let interval = intervals.at(phase.interval as usize);
                let picked = PICKED_NOW.get(thread);
                let same = interval.clip().is_some_and(|resource| Some(resource.address()) == picked);
                same && (0.0..*interval.length()).contains(&phase.seconds)
            }
            _ => false,
        };
        if started {
            *parameters.start_interval() = phase.interval;
            *parameters.start_seconds() = phase.seconds;
        }
        let_go(thread);
        Some(started)
    }
}

/// A list's place lent at the pick holds its own clip again (at `lobby_idle.start`, in the same
/// selected_animations call; nothing when none is lent).
fn give_back(thread: &Thread) {
    let Some((entry, original)) = LENT.get(thread) else { return };
    LENT.set(thread, None);
    // SAFETY: the place was lent in this same call (`pick`); the list holds it and the reference
    // of the clip it is given back, which it never gave up.
    unsafe { entry.set_clip(original) };
}

/// Whether the preview state at `lobby_idle.pick` is `actor`'s.
pub fn picks_for(ctx: &Context<'_>, actor: Actor) -> bool {
    // SAFETY: the site's EBX, the preview state choosing; its selector's player (0x296B55).
    unsafe {
        raw::site::lobby_idle_pick::state(ctx)
            .and_then(|state| state.selector())
            .and_then(|selector| selector.preview_player())
            .is_some_and(|player| player.address() == actor.0)
    }
}

/// The lobby's own character's update begins (`lobby_dress.frame`): when its player is `actor`,
/// its animations are selected again at this frame's tick (base_player::tick_animations
/// 0x2D8EF1: +33Eh), so the preview state picks the weapon's own clip and blends it in over
/// 0.3 s, as it blends every next idle. True: so asked; false: another player (or none) is
/// shown. None: another character.
pub fn select_again(ctx: &Context<'_>, actor: Actor) -> Option<bool> {
    // SAFETY: the site's ESP+4, the character update runs for, on the lobby's thread; its player
    // is alive while it is shown, and the tick that reads +33Eh comes after this hook (update_to
    // 0x284A73).
    unsafe {
        let character = raw::site::lobby_dress_frame::frame(ctx)?.character().filter(|c| own(*c))?;
        match character.player() {
            Some(player) if player.address() == actor.0 => {
                *player.need_to_select_animations() = 1;
                Some(true)
            }
            _ => Some(false),
        }
    }
}

/// The shown player's idle (the clip its preview state picked last), in the patches' log.
pub fn say_playing(ctx: &Context<'_>) {
    let thread = ctx.thread();
    // SAFETY: as `replacing`.
    unsafe {
        let Some(character) = raw::site::lobby_idle_replacing::character(ctx).filter(|c| own(*c)) else { return };
        let Some(player) = character.player() else { return };
        let picked = PICKED.get(thread).into_iter().flatten().find(|(of, _)| *of == player.address());
        let Some(tree) = player.animation_tree() else { return };
        let Some(states) = tree.animations() else { return };
        for at in 0..*tree.animation_count() as usize {
            let state = states.at(at);
            let Some(intervals) = state.node().and_then(|node| node.intervals()) else { continue };
            if let Some(resource) = intervals.at(*state.interval() as usize).clip()
                && picked.is_some_and(|(_, idle)| idle == resource.address())
            {
                say("the old player's idle ", resource);
            }
        }
    }
}

#[cfg(test)]
pub fn test_phase(clip: u32, interval: u32, seconds: f32) -> Phase {
    Phase { clip: Clip { hash: u64::from(clip), count: 1 }, interval, seconds }
}

#[cfg(test)]
pub fn test_actor(address: u32) -> Actor {
    Actor(address)
}
