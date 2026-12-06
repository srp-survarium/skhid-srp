//! Patch 282's runtime (`patches::lobby_idle`, docs/notes/lobby-dress.md, "The idle over a
//! swap"): the idle clip the lobby's own character plays when its player is swapped, and the new
//! player's first pick made that clip, at the same time into it.
//!
//! The lobby plays one random clip of the held weapon's preview list after another
//! (player_logic_preview_state::selected_animations 0x296D00, each blended in over 0.3 s). Most
//! weapons share one list (the AK family's clips), so the clip playing is very often one the new
//! weapon has too.

use super::cell::GameCell;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::log::{Piece, line};
use super::ui::c_string;
use crate::raw;

/// A player, by its address: a key to compare with, never turned back into a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor(u32);

/// A managed clip by a hash of its name, its file in the archives (a key; the clip may be gone
/// when it is compared). One file is one clip resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip(u64);

const NAME_LIMIT: usize = 200;

/// # Safety
/// `resource` is a live managed resource.
unsafe fn clip(resource: raw::ManagedResource) -> Clip {
    // FNV-1a's 64-bit offset basis and prime, of 16-bit parts
    const OFFSET: u64 = 0xcbf2 << 48 | 0x9ce4 << 32 | 0x8422 << 16 | 0x2325;
    const PRIME: u64 = 1 << 40 | 0x1b3;
    // SAFETY: the caller's; a registered resource's name is a C string.
    let name = unsafe { resource.name_entry().and_then(|entry| c_string(entry.name(), NAME_LIMIT)) };
    let hash = name.map_or(0, |name| name.to_bytes().iter().fold(OFFSET, |hash, &byte| (hash ^ u64::from(byte)).wrapping_mul(PRIME)));
    Clip(hash)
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
    /// The time into the interval, in tenths of a millisecond (for a log line).
    pub fn tenths(&self) -> u32 {
        (self.seconds.max(0.0) * 10_000.0) as u32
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

/// A preview state's lexeme is made (`lobby_idle.start`): the clip it picked is its player's idle.
/// Its mixing tree also plays the held item's own clip, and during a blend the idle before, so
/// this is how the idle is told among them.
pub fn lexeme_made(ctx: &Context<'_>) {
    let thread = ctx.thread();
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
/// last (`PICKED`).
///
/// # Safety
/// `player` is alive, its animation tree its own (on the lobby's thread, between ticks).
unsafe fn playing(thread: &Thread, player: raw::Player) -> Option<Phase> {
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
            (resource.address() == idle).then(|| Phase { clip: clip(resource), interval, seconds: *state.seconds() })
        })
    }
}

/// on_player_ready before the shown player is taken out (`lobby_idle.replacing`), for the lobby's
/// own character (None for another): the idle its shown player plays, when a made player is to
/// take its place (None: a cancelled player, no player shown, no idle).
pub fn replacing(ctx: &Context<'_>) -> Option<Option<Phase>> {
    // SAFETY: the site's EBX, on_player_ready's character, on the lobby's thread; its shown
    // player is still in the scene, untouched by this call so far.
    unsafe {
        let character = raw::site::lobby_idle_replacing::character(ctx).filter(|c| own(*c))?;
        if *character.cancelled() != 0 {
            return Some(None);
        }
        Some(character.player().and_then(|player| playing(ctx.thread(), player)))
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

/// The preview state at `lobby_idle.pick`, when it is `actor`'s: its pick made `phase`'s clip
/// when the weapon's list has it (EAX the clip's index; true). False: the list has it not, the
/// pick stays the game's. With `log`, the list's clips' names are said.
pub fn pick(ctx: &mut Context<'_>, actor: Actor, phase: &Phase, log: bool) -> Option<bool> {
    // SAFETY: the site's EBX, the preview state choosing; its selector's player is the one whose
    // animation player it subscribed to (initialize 0x296B55); its list holds `count` managed
    // clips, indexed by the pick (0x296D1E), each alive while the state holds it.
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
        let index = (0..count).find(|&at| clips.at(at).clip().is_some_and(|resource| clip(resource) == phase.clip));
        Some(match index {
            Some(index) => {
                ctx.set_reg(Reg::Eax, index as u32);
                true
            }
            None => false,
        })
    }
}

/// The lexeme's parameters at `lobby_idle.start`, when the preview state is `actor`'s: the picked
/// clip starts in `phase`'s interval at its time, when its intervals are that clip's and the
/// time is within the interval (Some(true)); Some(false) when they are not (the game's start
/// stays). None: another player's pick.
pub fn start(ctx: &Context<'_>, actor: Actor, phase: &Phase) -> Option<bool> {
    // SAFETY: the site's EBX and EDI: the preview state, and the lexeme parameters
    // animation_lexeme_init just filled with the picked clip's `count` intervals; nothing has read
    // their start yet (binary_tree_animation_node at 0x296E33).
    unsafe {
        let state = raw::site::lobby_idle_start::state(ctx)?;
        if state.selector()?.preview_player()?.address() != actor.0 {
            return None;
        }
        let parameters = raw::site::lobby_idle_start::parameters(ctx)?;
        let Some(intervals) = parameters.intervals() else { return Some(false) };
        if phase.interval >= *parameters.count() {
            return Some(false);
        }
        let interval = intervals.at(phase.interval as usize);
        let same = interval.clip().is_some_and(|resource| clip(resource) == phase.clip);
        if !same || !(0.0..*interval.length()).contains(&phase.seconds) {
            return Some(false);
        }
        *parameters.start_interval() = phase.interval;
        *parameters.start_seconds() = phase.seconds;
        Some(true)
    }
}

/// The idle `phase` in the patches' log (its clip's name, when it is still loaded).
pub fn say_playing(ctx: &Context<'_>) {
    // SAFETY: as `replacing`.
    unsafe {
        let Some(character) = raw::site::lobby_idle_replacing::character(ctx).filter(|c| own(*c)) else { return };
        let Some(player) = character.player() else { return };
        let Some(tree) = player.animation_tree() else { return };
        let Some(states) = tree.animations() else { return };
        for at in 0..*tree.animation_count() as usize {
            let state = states.at(at);
            let Some(intervals) = state.node().and_then(|node| node.intervals()) else { continue };
            if let Some(resource) = intervals.at(*state.interval() as usize).clip() {
                say("the old player's clip ", resource);
            }
        }
    }
}

#[cfg(test)]
pub fn test_phase(clip: u32, interval: u32, seconds: f32) -> Phase {
    Phase { clip: Clip(u64::from(clip)), interval, seconds }
}

#[cfg(test)]
pub fn test_actor(address: u32) -> Actor {
    Actor(address)
}
