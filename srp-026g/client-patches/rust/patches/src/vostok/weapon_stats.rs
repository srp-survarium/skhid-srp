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
//! The game's records take any place and kit byte; only a place of the 20
//! and a kit of the 3 is a count of a record's, and only those are read here.

use core::marker::PhantomData;

use core::num::NonZeroU16;

use mission_rule::Blow;
use srp_validate::{Place, Places};
use srp_validate::world::{Decimetres, DictId, Killing};

use super::artefact_hunt::HuntWorld;
use super::context::Context;
use super::hook::Thread;
use super::inventory::SLOTS;
use super::world::{floats, read};
use crate::raw;

/// The places a statistics has records of, and a world's statistics hold:
/// serialize and deserialize walk the twenty whatever the match's count
/// (patch_026g.py's STATISTICS_COUNT and its four compares).
pub const PLACES: usize = 20;
const KITS: u8 = 3;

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
unsafe fn of_grenades(category: u8) -> bool {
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

/// The statistics are told of a death, at `weapon_stats.killed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Killed {
    pub of: Statistics,
    /// The victim's count of event 2.
    pub death: Option<Death>,
    /// The killer's of event 0 (and 15).
    pub kill: Option<Kill>,
}

impl Killed {
    pub fn at(ctx: &Context<'_>) -> Option<Killed> {
        use raw::site::weapon_stats_killed as site;
        // SAFETY: the context is this site's: the handler and its 17 arguments, alive while on_player_killed runs on the
        // game's thread.
        unsafe {
            let (handler, frame) = (site::handler(ctx)?, site::frame(ctx)?);
            let victim = (read(frame.victim_kit()) < KITS).then_some(read(frame.victim())).and_then(Place::new);
            let weapon = victim.and_then(|place| in_hands(victim_player(handler, place.index())?));
            Some(Killed::by(handler.shared(), victim, weapon, &blow(&frame)))
        }
    }

    /// `victim`, who had `weapon` in his hands, died of `blow`. None: he is no place's, or had no kit.
    ///
    /// # Safety
    /// `shared` is alive on the hook's thread.
    unsafe fn by(shared: raw::SharedStatistics, victim: Option<Place>, weapon: Option<DictId>, blow: &Blow) -> Killed {
        let killer = blow.by.and_then(|by| Place::new(by.get()));
        let death = victim.map(|place| Death {
            place,
            weapon,
            dealt: srp_validate::world::Death {
                killer,
                headshot: blow.headshot,
                melee: blow.melee,
                // SAFETY: a match of the caller's.
                grenade: unsafe { of_grenades(blow.category) },
            },
        });
        let other = killer.zip(victim).filter(|(killer, victim)| killer != victim);
        // SAFETY: the caller's statistics; two places.
        let team = |place: Place| unsafe { team(shared, place.index()) };
        let enemy = other.filter(|&(killer, victim)| team(killer).zip(team(victim)).is_some_and(|(his, other)| his != other));
        let kill = enemy.map(|(killer, _)| Kill {
            place: killer.index(),
            weapon: blow.weapon.and_then(|weapon| DictId::new(weapon.get())),
            killing: Killing {
                headshot: blow.headshot,
                through_cover: blow.through_cover,
                ricochet: blow.ricochet,
                distance: blow.decimetres.map(Decimetres::new),
            },
        });
        Killed { of: Statistics::of(shared), death, kill }
    }

    /// The player at `place` dies now of a `blow` that he was hit dead with before: the match's statistics count it as they
    /// would have then, and this is what patch 165 counts. None in a match without them, or without him.
    pub fn late(world: &HuntWorld<'_>, place: Place, blow: &Blow) -> Option<Killed> {
        const NOBODY: u32 = 0xFF;
        let (player, core) = (world.player(place.get())?, world.core());
        // SAFETY: the live player and his world, on the simulation's thread; on_player_killed 0x2F4EB0 reads the records and
        // the options of the twenty places, which both are, whoever plays there now.
        unsafe {
            let shared = core.statistics()?.shared();
            let killed = Killed::by(shared, Some(place), in_hands(player.this), blow);
            raw::engine_statistics_on_player_killed(
                Some(shared),
                world.now(),
                blow.by.map_or(NOBODY, |by| u32::from(by.get())),
                u32::from(blow.kit),
                u32::from(place.get()),
                u32::from(read(player.this.kit())),
                u32::from(blow.headshot),
                u32::from(blow.melee),
                u32::from(blow.carrier),
                u32::from(blow.category),
                raw::engine_statistics_badly_hurt(Some(core)),
            );
            Some(killed)
        }
    }
}

/// At `weapon_stats.killed`: whom a hit killed, and what is told of it.
pub fn blow_at(ctx: &Context<'_>) -> Option<(Place, Blow)> {
    // SAFETY: the site's frame, as `Killed::at`.
    unsafe {
        let frame = raw::site::weapon_stats_killed::frame(ctx)?;
        Some((Place::new(read(frame.victim()))?, blow(&frame)))
    }
}

/// What on_player_killed is told of a death.
///
/// # Safety
/// The frame of `weapon_stats.killed`: its bullet is alive or 0, its two positions are float3s of the caller's (the
/// victim's transform, a copy of the killer's on its stack).
unsafe fn blow(frame: &raw::PlayerKilledFrame) -> Blow {
    // SAFETY: the caller's.
    unsafe {
        let (kit, melee) = (read(frame.killer_kit()), read(frame.melee()) != 0);
        // A bullet's two counts, as the kill feed reads them (patch 67): its changes of
        // course, one a pierce and one a bounce, and of them its bounces. Not the stock's.
        let (changes, bounces) = frame
            .bullet()
            .filter(|_| !melee)
            .map_or((0, 0), |bullet| (read(bullet.segment()), u32::from(read(bullet.ricochets()))));
        Blow {
            by: mission_rule::Place::new(read(frame.killer())).filter(|_| kit < KITS),
            kit: if kit < KITS { kit } else { 0 },
            weapon: NonZeroU16::new(read(frame.dict_id())),
            category: read(frame.category()),
            decimetres: distance(frame.killer_position(), frame.victim_position()).map(Decimetres::get),
            headshot: read(frame.headshot()) != 0,
            melee,
            through_cover: changes > bounces,
            ricochet: bounces > 0,
            carrier: read(frame.carrier()) != 0,
        }
    }
}

/// `place`'s player in the handler's match, as generate_killed_event finds
/// the killer's (0x2DA183..0x2DA19F): the place's kit's.
///
/// # Safety
/// `handler` is alive on the hook's thread.
unsafe fn victim_player(handler: raw::BaseGameStatisticsHandler, place: usize) -> Option<raw::Player> {
    // SAFETY: the handler's world core and its places' vector, the place
    // bounded by the vector's end before its entry is read, its kit by the
    // entry's three players.
    unsafe {
        let core = handler.core()?;
        let (first, end) = (core.places()?, core.places_end()?);
        if end.index_from(first)? <= place {
            return None;
        }
        let entry = first.at(place);
        let kit = read(entry.kit());
        (kit < KITS).then(|| entry.kits().at(usize::from(kit)).player())?
    }
}

/// Between two float3s, in metres (the game's positions are metres:
/// fall_damage.md's heights and its gravity of 9.8). None without a killer's
/// position: generate_killed_event gives zeros for a place with no player
/// (0x2DA28E).
///
/// # Safety
/// Each pointer is null or a float3 alive for the hook.
unsafe fn distance(killer: *mut f32, victim: *mut f32) -> Option<Decimetres> {
    if killer.is_null() || victim.is_null() {
        return None;
    }
    // SAFETY: the caller's.
    let (from, to): ([f32; 3], [f32; 3]) = unsafe { (floats(killer), floats(victim)) };
    if from == [0.0; 3] {
        return None;
    }
    let d = [from[0] - to[0], from[1] - to[1], from[2] - to[2]];
    Decimetres::of_metres(ragdoll::math::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]))
}

/// A hit that took health is reported, at `weapon_stats.hit`: what the
/// attacker's place counts of it.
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
    pub fn at(ctx: &Context<'_>) -> Option<Hit> {
        use raw::site::weapon_stats_hit as site;
        // SAFETY: the context is this site's: the victim, the attacker's
        // player and the bullet (each alive or 0) and generate_hit_event's
        // frame, on the game's thread; the bullet's weapon item is the one
        // the function itself reads the slot of (0x2D9F97).
        unsafe {
            let frame = site::frame(ctx)?;
            let shared = site::victim(ctx)?.world_core()?.statistics()?.shared();
            let by = place(read(frame.attacker()))?;
            let victim = place(site::victim_place(ctx) as u8)?;
            if team(shared, by)? == team(shared, victim)? {
                return None;
            }
            // The kit the handler is given: the attacker's player's, 0 with none (0x2DA127).
            let kit = site::attacker(ctx).map_or(0, |player| read(player.kit()));
            let weapon = site::bullet(ctx)
                .and_then(|bullet| bullet.weapon_item())
                .and_then(|item| item.entry())
                .and_then(|entry| DictId::new(read(entry.dict_id())));
            Some(Hit {
                of: Statistics::of(shared),
                place: by,
                weapon,
                counted: kit < KITS && read(frame.counted()) != 0 && read(frame.melee()) == 0,
                pain: read(frame.pain()),
            })
        }
    }
}

/// A hit of one player on a man of his own side that took health, at `weapon_stats.hit`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnHit {
    pub victim: u8,
    pub by: u8,
    /// The pain it took off him, in pools.
    pub pain: f32,
    /// No bullet or blow struck him: a grenade or a trap.
    pub burst: bool,
}

impl OwnHit {
    /// None for a hit no place made on a place of its own team, for one on oneself, and where the match has no
    /// statistics.
    pub fn at(ctx: &Context<'_>) -> Option<OwnHit> {
        use raw::site::weapon_stats_hit as site;
        // SAFETY: the context is this site's, as for [`Hit::at`].
        unsafe {
            let frame = site::frame(ctx)?;
            let shared = site::victim(ctx)?.world_core()?.statistics()?.shared();
            let by = place(read(frame.attacker()))?;
            let victim = place(site::victim_place(ctx) as u8)?;
            if by == victim || team(shared, by)? != team(shared, victim)? {
                return None;
            }
            Some(OwnHit {
                victim: victim as u8,
                by: by as u8,
                pain: read(frame.pain()),
                burst: site::bullet(ctx).is_none(),
            })
        }
    }
}

/// A weapon fired, at `weapon_stats.fired`.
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
    pub fn at(ctx: &Context<'_>) -> Option<Fired> {
        use raw::site::weapon_stats_fired as site;
        // SAFETY: the context is this site's: on_fire's player (its +110h
        // interface in ESI) and its argument, on the game's thread.
        unsafe {
            let player = site::user(ctx)?.player();
            let shared = player.world_core()?.statistics()?.shared();
            let by = place(read(player.place())).filter(|_| read(player.kit()) < KITS)?;
            Some(Fired {
                of: Statistics::of(shared),
                place: by,
                weapon: in_hands(player),
                count: read(site::frame(ctx)?.count()),
            })
        }
    }
}

/// A live player ticked, at `battery.carrier_tick` (base_player::tick, once
/// a simulation tick for each player in the world): what is in its hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub of: Statistics,
    pub place: usize,
    pub weapon: Option<DictId>,
}

impl Held {
    /// None for a dead player, and where the match has no statistics.
    pub fn at(ctx: &Context<'_>) -> Option<Held> {
        // SAFETY: the context is this site's: the player base_player::tick
        // ticks, alive on the game's thread.
        unsafe {
            let player = raw::site::battery_carrier_tick::player(ctx)?;
            if read(player.alive()) == 0 {
                return None;
            }
            let shared = player.world_core()?.statistics()?.shared();
            let by = place(read(player.place()))?;
            Some(Held { of: Statistics::of(shared), place: by, weapon: in_hands(player) })
        }
    }
}

/// At `weapon_stats.made` and `weapon_stats.reset`: the statistics whose
/// records are all zero now.
pub fn made(ctx: &Context<'_>) -> Option<Statistics> {
    // SAFETY: the constructor's statistics.
    unsafe { raw::site::weapon_stats_made::statistics(ctx) }.map(Statistics::of)
}

pub fn reset(ctx: &Context<'_>) -> Option<Statistics> {
    // SAFETY: the reset's statistics.
    unsafe { raw::site::weapon_stats_reset::statistics(ctx) }.map(Statistics::of)
}

/// The statistics serialized, their tail written, at `weapon_stats.save`.
pub struct Saving<'t> {
    shared: raw::SharedStatistics,
    writer: raw::BufferWriter,
    thread: PhantomData<&'t Thread>,
}

impl<'t> Saving<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<Saving<'t>> {
        use raw::site::weapon_stats_save as site;
        // SAFETY: serialize's statistics and live writer.
        let (shared, writer) = unsafe { (site::statistics(ctx)?, site::writer(ctx)?) };
        Some(Saving { shared, writer, thread: PhantomData })
    }

    pub fn of(&self) -> Statistics {
        Statistics::of(self.shared)
    }

    /// Writes `block` after what is written, with the writer's own append
    /// (0x7AC10).
    pub fn write(&self, block: &[u8]) {
        // SAFETY: serialize's live writer; the append grows its buffer.
        unsafe { raw::engine_append_packet_bytes(Some(self.writer), block.as_ptr(), block.len() as u32) }
    }
}

/// The statistics deserialized, their tail read, at `weapon_stats.load`.
pub struct Loading<'t> {
    shared: raw::SharedStatistics,
    rest: &'t [u8],
}

impl<'t> Loading<'t> {
    /// The reader's bytes after the tail are taken: they are the statistics
    /// section's to its end (world apply 0x2D2AEE gives deserialize a reader
    /// of the section alone).
    pub fn at(ctx: &'t Context<'_>) -> Option<Loading<'t>> {
        Self::read(ctx, true)
    }

    /// The same bytes for a hook before the one that takes them ([`Loading::at`]): the reader
    /// stays where it is.
    pub fn before_taken(ctx: &'t Context<'_>) -> Option<Loading<'t>> {
        Self::read(ctx, false)
    }

    fn read(ctx: &'t Context<'_>, take: bool) -> Option<Loading<'t>> {
        use raw::site::weapon_stats_load as site;
        // SAFETY: deserialize's statistics and live reader {begin, cursor,
        // size}; the bytes from its cursor to its end are the world's, not
        // written while the hook runs.
        unsafe {
            let (shared, reader) = (site::statistics(ctx)?, site::reader(ctx)?);
            let (begin, cursor) = (reader.begin() as usize, reader.cursor() as usize);
            let end = begin.checked_add(read(reader.size()) as usize)?;
            let rest = if cursor >= begin && cursor <= end {
                if take {
                    reader.set_cursor(end as *mut u8);
                }
                core::slice::from_raw_parts(cursor as *const u8, end - cursor)
            } else {
                &[]
            };
            Some(Loading { shared, rest })
        }
    }

    pub fn of(&self) -> Statistics {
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
