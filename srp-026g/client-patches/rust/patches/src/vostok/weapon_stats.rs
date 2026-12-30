//! What patch 165 (`weapon_stats`) reads of the game: the three events the
//! statistics count per kit, each with the weapon the game knows there and
//! drops, and the statistics' save, load and resets (kill_weapon.md).
//!
//! Each event is read under the statistics' own tests, so that what the
//! patch counts for a place adds up to the place's record:
//! - a kill (`shared_statistics::on_player_killed` 0x2F4EB0): event 2 for
//!   the victim, always (0x2F4F4E, 0x2F4FA4); events 0 and 15 for a killer
//!   that is a place, not the victim, of the other team (0x2F5028..0x2F50C7),
//!   event 4 for one of the victim's team (0x2F52C0). The killer is the
//!   call's own: the dying hit's attacker (hit +44h, which `hit_impl` gives
//!   generate_killed_event, 0x2D9EDC), the place kill credit and the kill
//!   feed name;
//! - a hit (`on_player_damaged` 0x2F5450): event 23 for an attacker that is
//!   a place of another team than the victim's, the call's flag set, no
//!   stock hit;
//! - a shot (`on_player_weapon_firing` 0x2F5500): event 22 + the bullets.
//!
//! A fourth thing the game counts nowhere: the ticks a live player has a
//! weapon in its hands, read at `base_player::tick`.
//!
//! The events come from player_events.rs, where the statistics are told of them.

use core::marker::PhantomData;

use game_core::statistics::Cell;
use srp_validate::{Place, Places};
use srp_validate::world::{Decimetres, DictId, Killing};

use super::hook::Thread;
use super::inventory::SLOTS;
use super::match_statistics as statistics;
use super::player_events;
use super::world::{Player, player_of, read};
use crate::raw;

/// The places a statistics has records of, and a world's statistics hold
/// whatever the match's count is (patch 505).
pub const PLACES: usize = 20;

/// Which shared statistics: its address (an id, never read through).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Statistics(u32);

impl Statistics {
    pub(super) fn of(shared: raw::SharedStatistics) -> Self {
        Self(shared.address())
    }

    #[cfg(test)]
    pub const fn numbered(number: u32) -> Self {
        Self(number)
    }
}

/// A place with a record; none for the byte of nobody (0FFh).
fn place(place: u8) -> Option<usize> {
    (usize::from(place) < PLACES).then_some(usize::from(place))
}

/// The team of `place` in the statistics' match (0x2F4EE7).
///
/// # Safety
/// `shared` is alive on the hook's thread.
unsafe fn team(shared: raw::SharedStatistics, place: usize) -> Option<u32> {
    // SAFETY: the caller's; the options hold the 20 places' profiles.
    unsafe { Some(read(shared.options()?.first_place().at(place).team())) }
}

/// The dict id of the item in `player`'s hands: the item it holds, when
/// that is one of its inventory's (a slot holds its held object + 10h: the
/// bullet's constructor takes a weapon's item so, 0x32BB12). None with
/// nothing held, with a thing in the hands that no slot has (a battery), or
/// for an item with no dictionary entry.
///
/// # Safety
/// `player` is alive on the hook's thread.
unsafe fn in_hands(player: raw::Player) -> Option<DictId> {
    // SAFETY: the caller's: the live player's inventory, whose 23 slots each
    // hold an item or 0, every item with its dictionary entry at +25Ch
    // (update_weight 0x2FC71C reads it of each). The held object is only
    // compared, never read.
    unsafe {
        let held = player.held_item()?.inventory_item();
        let slots = player.inventory()?.slots();
        let item = (0..usize::from(SLOTS)).filter_map(|slot| slots.at(slot).item()).find(|&item| item == held)?;
        DictId::new(read(item.entry()?.dict_id()))
    }
}

/// A place died.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Death {
    pub place: Place,
    /// The weapon in its hands.
    pub weapon: Option<DictId>,
    /// Who the game credits with it, and how it was dealt.
    pub dealt: srp_validate::world::Death,
}

/// Whether an item category is the grenades': what on_player_killed counts
/// a grenade kill by (event 25, `cmp dl,[ecx]` 0x2F514A).
///
/// # Safety
/// On the game's thread, in a match (an items dictionary was made).
pub(super) unsafe fn of_grenades(category: u8) -> bool {
    // SAFETY: the caller's: the items dictionary's two categories, which
    // the kill call reads itself (0x2F5141).
    unsafe {
        raw::image::special_categories_global()
            .categories()
            .is_some_and(|categories| read(categories.grenades()) == category)
    }
}

/// A place killed an enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kill {
    pub place: usize,
    /// The damage source: the bullet's weapon, a grenade, a trap.
    pub weapon: Option<DictId>,
    pub killing: Killing,
}

/// The statistics are told of a death.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Killed {
    pub of: Statistics,
    /// The victim's count of event 2.
    pub death: Death,
    /// The killer's of event 0 (and 15).
    pub kill: Option<Kill>,
}

impl Killed {
    /// # Safety
    /// `handler` is a live match's, on its own thread, and `told` what it was told of a death in it.
    pub(super) unsafe fn of(handler: raw::BaseGameStatisticsHandler, told: &statistics::Death) -> Killed {
        // SAFETY: the caller's.
        unsafe {
            let shared = handler.shared();
            let place = |cell: Cell| Place::new(cell.place.get()).expect("weapon statistics: a place of a match");
            let of = told.of.place.index();
            let death = Death {
                place: place(told.of),
                weapon: handler.core().and_then(|core| player_of(core, of)).and_then(|player| in_hands(player)),
                dealt: srp_validate::world::Death {
                    killer: told.by.map(place),
                    headshot: told.headshot,
                    melee: told.melee,
                    grenade: told.source.is_some_and(|source| of_grenades(source.category)),
                },
            };
            let by = told.by.map(|by| by.place.index());
            let kill = by.filter(|&by| by != of && team(shared, by) != team(shared, of)).map(|place| {
                // A bullet's two counts, as the kill feed reads them (patch 67): its changes of
                // course, one a pierce and one a bounce, and of them its bounces. Not the stock's.
                let (changes, bounces) = told
                    .bullet
                    .filter(|_| !told.melee)
                    .map_or((0, 0), |bullet| (read(bullet.segment()), u32::from(read(bullet.ricochets()))));
                Kill {
                    place,
                    weapon: told.source.and_then(|source| DictId::new(source.dict_id)),
                    killing: Killing {
                        headshot: told.headshot,
                        through_cover: changes > bounces,
                        ricochet: bounces > 0,
                        distance: told.from.and_then(|from| distance(from, told.at)),
                    },
                }
            });
            Killed { of: Statistics::of(shared), death, kill }
        }
    }
}

/// Between two places in the world, whose positions are in metres.
fn distance(from: [f32; 3], to: [f32; 3]) -> Option<Decimetres> {
    let d = [from[0] - to[0], from[1] - to[1], from[2] - to[2]];
    Decimetres::of_metres(ragdoll::math::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]))
}

/// A hit did something to a player: what the attacker's place counts of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub of: Statistics,
    pub place: usize,
    /// The bullet's weapon; none for a hit with no bullet (a grenade, a trap).
    pub weapon: Option<DictId>,
    /// Whether the statistics count it in event 23.
    pub counted: bool,
    /// The pain it took off the victim, an enemy.
    pub pain: f32,
}

impl Hit {
    /// None for a hit no place made on a place of another team, and where
    /// the match has no statistics.
    pub fn of(hit: &player_events::Hit<'_>) -> Option<Hit> {
        // SAFETY: a live player of a match and the bullet that hit them, on the match's own thread.
        unsafe {
            let shared = hit.victim.this.world_core()?.statistics()?.shared();
            let by = place(hit.by?.place)?;
            if team(shared, by)? == team(shared, place(hit.victim.place())?)? {
                return None;
            }
            let entry = hit.bullet.and_then(|bullet| bullet.weapon_item()).and_then(|item| item.entry());
            Some(Hit {
                of: Statistics::of(shared),
                place: by,
                weapon: entry.and_then(|entry| DictId::new(read(entry.dict_id()))),
                counted: hit.first && !hit.is_melee(),
                pain: hit.pain,
            })
        }
    }
}

/// A weapon fired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fired {
    pub of: Statistics,
    pub place: usize,
    pub weapon: Option<DictId>,
    /// The bullets: a shot's pellets.
    pub count: u16,
}

impl Fired {
    /// None where the match has no statistics.
    pub fn of(shot: &player_events::Shot<'_>) -> Option<Fired> {
        let player = shot.player.this;
        // SAFETY: a live player on the match's own thread.
        unsafe {
            Some(Fired {
                of: Statistics::of(player.world_core()?.statistics()?.shared()),
                place: place(read(player.place()))?,
                weapon: in_hands(player),
                count: shot.pellets,
            })
        }
    }
}

/// A live player ticked (once a simulation tick for each player in the world): what is in its hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub of: Statistics,
    pub place: usize,
    pub weapon: Option<DictId>,
}

impl Held {
    /// None for a dead player, and where the match has no statistics.
    pub fn of(player: &Player<'_>) -> Option<Held> {
        let player = player.this;
        // SAFETY: a live player on the game's thread.
        unsafe {
            if read(player.alive()) == 0 {
                return None;
            }
            let shared = player.world_core()?.statistics()?.shared();
            let by = place(read(player.place()))?;
            Some(Held { of: Statistics::of(shared), place: by, weapon: in_hands(player) })
        }
    }
}

/// The statistics serialized, their tail written.
pub struct Saving<'t> {
    shared: raw::SharedStatistics,
    writer: raw::BufferWriter,
    thread: PhantomData<&'t Thread>,
}

impl<'t> Saving<'t> {
    /// # Safety
    /// The statistics are alive on this thread, and so is serialize's writer.
    pub(super) unsafe fn of(_: &'t Thread, shared: raw::SharedStatistics, writer: raw::BufferWriter) -> Saving<'t> {
        Saving { shared, writer, thread: PhantomData }
    }

    pub fn statistics(&self) -> Statistics {
        Statistics::of(self.shared)
    }

    /// Writes `block` after what is written, with the writer's own append
    /// (0x7AC10).
    pub fn write(&self, block: &[u8]) {
        // SAFETY: serialize's live writer; the append grows its buffer.
        unsafe { raw::engine_append_packet_bytes(Some(self.writer), block.as_ptr(), block.len() as u32) }
    }
}

/// The statistics deserialized, their tail read.
pub struct Loading<'t> {
    shared: raw::SharedStatistics,
    rest: &'t [u8],
}

impl<'t> Loading<'t> {
    /// The reader's bytes after the tail are taken: they are the statistics
    /// section's to its end (world apply 0x2D2AEE gives deserialize a reader
    /// of the section alone).
    ///
    /// # Safety
    /// The statistics are alive on this thread, and so is deserialize's reader
    /// {begin, cursor, size}; its bytes are the world's, not written while the
    /// hook runs.
    pub(super) unsafe fn of(_: &'t Thread, shared: raw::SharedStatistics, reader: raw::BufferReader) -> Loading<'t> {
        // SAFETY: the caller's.
        unsafe {
            let (begin, cursor) = (reader.begin() as usize, reader.cursor() as usize);
            let end = begin.saturating_add(read(reader.size()) as usize);
            let rest = if cursor >= begin && cursor <= end {
                reader.set_cursor(end as *mut u8);
                core::slice::from_raw_parts(cursor as *const u8, end - cursor)
            } else {
                &[]
            };
            Loading { shared, rest }
        }
    }

    pub fn statistics(&self) -> Statistics {
        Statistics::of(self.shared)
    }

    /// The places in the world being loaded: the core has its mask before it
    /// reads the statistics (0x2D2862, 0x2D28F0, then 0x2D2AEE).
    pub fn places_in_world(&self) -> Places {
        // SAFETY: the statistics are inline in their live handler, whose core
        // is 0 outside a match.
        let mask = unsafe { self.shared.handler().core().map(|core| read(core.active_places())) };
        mask.and_then(Places::new).unwrap_or(Places::EMPTY)
    }

    /// What followed the tail.
    pub fn rest(&self) -> &'t [u8] {
        self.rest
    }
}
