//! What a load makes of a player's kept state and of nothing else, kept beside the state (`match_host::Derived`): the next
//! load of the same state takes the result, and does not work it out again. Every drawn frame loads the newest kept state,
//! so most loads are of a state that was loaded before.
//!
//! A result is kept only when it is a function of the state alone: of what a world's bytes say of the player and of what
//! is fixed for the match (a skeleton, the clips). It is good for exactly the state it was made of: a state kept anew has
//! none, nor has one that came of another game's bytes.
//!
//! `SKHID_CHECK_KEPT=1` in the game's environment makes every result again where a kept one is taken, and stops the game
//! where the two differ: a replay played so proves, load by load, that what is kept is what the full work gives.

use engine_math::GameTime;
use match_state::id::Place;

use super::cell::GameCell;
use super::hook::Thread;
use super::world::{floats, read, write_floats};
use super::{match_host, memory_profile};
use crate::raw;

/// Whether kept results are held against the full work (`SKHID_CHECK_KEPT`): asked of the environment once.
static CHECKS: GameCell<Option<bool>> = GameCell::new(None);

fn checks(thread: &Thread) -> bool {
    CHECKS.get(thread).unwrap_or_else(|| {
        let mut room = [0u8; 8];
        let checks = memory_profile::environment(thread, b"SKHID_CHECK_KEPT\0", &mut room) == Some(&b"1"[..]);
        CHECKS.set(thread, Some(checks));
        checks
    })
}

/// Whether the rows a save gathers are held against the bytes the head's own writers write, and what a load puts back
/// against the rows (`SKHID_CHECK_ROWS`, `player_rows`): asked of the environment once.
static ROWS_CHECKED: GameCell<Option<bool>> = GameCell::new(None);

pub(super) fn rows_checked(thread: &Thread) -> bool {
    ROWS_CHECKED.get(thread).unwrap_or_else(|| {
        let mut room = [0u8; 8];
        let checks = memory_profile::environment(thread, b"SKHID_CHECK_ROWS\0", &mut room) == Some(&b"1"[..]);
        ROWS_CHECKED.set(thread, Some(checks));
        checks
    })
}

/// A loaded player's eye (`base_player::update_head_matrix` 0x2DA4B0: the pose of its head's bone at the state's time by
/// where it stands, +44Ch): the one a load of this state made before, or made now and kept for the next.
///
/// It is a function of the state: the bone's pose is of the player's tree as the state keeps it, at the state's time, and
/// of its skeleton; where it stands is of the tree too (`body`, which has written both when this is called).
///
/// # Safety
/// `player` is a live player whose tree, time and transform are the loaded state's, on the thread that loads it.
pub(super) unsafe fn head(player: raw::Player, thread: &Thread, now: GameTime) {
    // SAFETY: the caller's; a player's place is one of the match's.
    unsafe {
        let place = Place::of_wire(read(player.place())).expect("kept: a player's place");
        let kept = match_host::with(thread, |host| host.derived_of_load(now).map(|derived| derived.eyes[place.index()]));
        match kept {
            Some(Some(eye)) if !checks(thread) => write_floats(player.eye(), eye),
            Some(before) => {
                raw::engine_player_head(Some(player));
                let eye = floats::<16>(player.eye());
                if let Some(before) = before {
                    assert!(
                        before.map(f32::to_bits) == eye.map(f32::to_bits),
                        "kept: the eye of place {} at {} ms is not the one a load of that state made before",
                        place.wire(),
                        now.0,
                    );
                }
                match_host::with(thread, |host| {
                    if let Some(derived) = host.derived_of_load(now) {
                        derived.eyes[place.index()] = Some(eye);
                    }
                });
            }
            // a state no room keeps for this game: the full work, and nothing kept
            None => raw::engine_player_head(Some(player)),
        }
    }
}
