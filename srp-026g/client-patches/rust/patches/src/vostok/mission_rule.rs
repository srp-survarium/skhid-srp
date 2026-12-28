//! The native side of a mission's rule: what the match server's commands travel in, and the points at
//! which the game plays that a place enters the match or leaves it. A value of a
//! command is a profile input (0xF3, a kit choice's message), which every game keeps in the list of
//! the place it names, in the match or out of it (change_input<profile_input> 0x1FBF00..0x1FBF75).
//! A place that is out has no tick of its own, so the lists are read in the respawn rule's tick,
//! which every step of the world makes (atomic_tick 0x2D1E20, its list 0).

use core::ffi::CStr;

use mission_rule::tables::Kit;
use mission_rule::{Health, POOLS, Place, Value};
use technical_skills::dead_mans_switch::Tick;

use super::context::Context;
use super::freeze::player_at;
use super::hook::Thread;
use super::world::{Player, read};
use crate::raw;

/// More inputs than a list holds: its nodes come from a pool of 128.
const MOST_INPUTS: usize = 256;

/// At `respawn.tick`: the values the lanes bring in this tick, in the order of the lanes. The match
/// server sends at most one a lane.
pub fn values<'t>(ctx: &'t Context<'_>) -> impl Iterator<Item = (Place, Value)> + 't {
    use raw::site::respawn_tick as site;
    // SAFETY: the tick's live rule and its frame; the rule's core and the core's vector of lists, one
    // for each place of the match, all alive for the hook and changed by no one meanwhile.
    let step = unsafe {
        site::rule(ctx).zip(site::frame(ctx)).and_then(|(rule, frame)| {
            let core = rule.core()?;
            let (first, end) = core.kit_choices().zip(core.kit_choices_end())?;
            let tick = Tick { now: read(frame.time()), length: read(core.tick_ms()) };
            Some((first, end.index_from(first)?, tick))
        })
    };
    step.into_iter().flat_map(|(first, places, tick)| {
        (0..places).filter_map(move |at| {
            let lane = Place::new(u8::try_from(at).ok()?)?;
            // SAFETY: `at` is under the vector's count.
            let value = unsafe { value_at(first.at(at), tick) }?;
            Some((lane, value))
        })
    })
}

/// A man's pools, in the order in which the rule keeps what is left in them.
const OF_A_MAN: [&CStr; POOLS] =
    [c"body", c"head", c"right_leg", c"left_leg", c"right_hand", c"left_hand", c"pain", c"infection"];

/// The pool of `player` with this name.
///
/// # Safety
/// `player` is a live player.
unsafe fn pool(player: raw::Player, name: &CStr) -> Option<raw::MedicalPool> {
    let name = name.as_ptr().cast::<u8>();
    // SAFETY: the caller's player owns the model; the look-up reads the name before it returns.
    unsafe { raw::engine_find_pool(Some(player.damage_model()?.pools()), &name) }
}

/// More kept masks than there are: each is of a time at which somebody entered or left.
const MOST_KEPT: usize = 256;

/// A place that enters the match or leaves it, before anything of that is done. The event stays in the
/// game's list: whenever the world goes back to before it, it is played again.
pub struct Turn<'t> {
    core: raw::CoreWorld,
    place: Place,
    time: u32,
    _thread: &'t Thread,
}

impl<'t> Turn<'t> {
    /// At `world_core.place_enters`.
    pub fn enters(ctx: &'t Context<'_>) -> Option<Turn<'t>> {
        // SAFETY: the context is this site's: ESP the function's entry.
        Turn::of(ctx, unsafe { raw::site::world_core_place_enters::frame(ctx) }?)
    }

    /// At `world_core.place_leaves`.
    pub fn leaves(ctx: &'t Context<'_>) -> Option<Turn<'t>> {
        // SAFETY: the context is this site's: ESP the function's entry.
        Turn::of(ctx, unsafe { raw::site::world_core_place_leaves::frame(ctx) }?)
    }

    fn of(ctx: &'t Context<'_>, frame: raw::CoreTurnFrame) -> Option<Turn<'t>> {
        // SAFETY: the function's arguments, alive for the hook, the core with them.
        let (core, place, time) = unsafe { (frame.core()?, read(frame.place()), read(frame.time())) };
        Some(Turn { core, place: Place::new(place)?, time, _thread: ctx.thread() })
    }

    pub fn place(&self) -> Place {
        self.place
    }

    fn bit(&self) -> u32 {
        1 << self.place.get()
    }

    /// Whether the place is in the match.
    pub fn is_in(&self) -> bool {
        // SAFETY: the live core.
        unsafe { read(self.core.active_places()) & self.bit() != 0 }
    }

    /// What the man at the place has left of his health; none for a dead one.
    pub fn health(&self) -> Option<Health> {
        // SAFETY: the live core and, of a place that is in, the live player of the kit in use, with his pools.
        unsafe {
            let player = player_at(self.core, srp_validate::Place::new(self.place.get())?)?;
            if read(player.alive()) == 0 {
                return None;
            }
            let mut shares = [1.0; POOLS];
            for (share, name) in shares.iter_mut().zip(OF_A_MAN) {
                let pool = pool(player, name)?;
                *share = read(pool.health()) / read(pool.maximum());
            }
            Health::of(shares)
        }
    }

    /// Whether the place brought this kit into the match.
    pub fn has_kit(&self, kit: Kit) -> bool {
        // SAFETY: the core's vector of places, bounded by its end; a place has room for as many kits.
        unsafe {
            let places = self.core.places().zip(self.core.places_end());
            places.is_some_and(|(first, end)| {
                let at = usize::from(self.place.get());
                end.index_from(first).is_some_and(|count| at < count)
                    && first.at(at).kits().at(usize::from(kit.get())).player().is_some()
            })
        }
    }

    /// The place does not enter. What the game keeps of who was in the match when may say from another
    /// time it played this that it did, and a rollback believes that: it says so no more.
    pub fn stays_out(&self) {
        // SAFETY: the live core's kept masks, linked from the newest, changed by the simulation's
        // thread alone, which the hook is on.
        unsafe {
            let kept = core::iter::successors(self.core.kept_presence(), |kept| kept.older());
            for kept in kept.take(MOST_KEPT).take_while(|kept| read(kept.time()) >= self.time) {
                kept.places().write(read(kept.places()) & !self.bit());
            }
        }
    }
}

/// `player`, whose life has just begun whole, has no more than `health` left at the time `now`.
pub fn begin_with(player: &Player<'_>, health: Health, now: u32) {
    for (share, name) in health.shares().into_iter().zip(OF_A_MAN).filter(|&(share, _)| share < 1.0) {
        // SAFETY: a live player on the simulation's thread, his pool with him. The game's own healing then finds what the
        // pool's new state does to his pace.
        unsafe {
            if let Some(pool) = pool(player.this, name) {
                pool.health().write(share * read(pool.maximum()));
                raw::engine_increase_health(Some(pool), now, 0.0);
            }
        }
    }
}

/// The mission's value of `tick` in a place's list, whose nodes are linked from the newest.
///
/// # Safety
/// `list` is a live list, changed by no one meanwhile.
unsafe fn value_at(list: raw::KitChoiceList, tick: Tick) -> Option<Value> {
    // SAFETY: the caller's live list: its nodes live with it.
    core::iter::successors(unsafe { list.newest() }, |node| unsafe { node.older() })
        .take(MOST_INPUTS)
        // SAFETY: as above.
        .filter(|node| tick.takes(unsafe { read(node.time()) }))
        // SAFETY: as above.
        .find_map(|node| Value::parse(unsafe { read(node.value()) }))
}
