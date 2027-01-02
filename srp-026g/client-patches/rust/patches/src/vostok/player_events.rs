//! What a match is told when a player is hit, dies or shoots, for patch 521 (player_events): its statistics, what the world
//! keeps for the hud and the kill feed, the anomalies, and the mark that a shooter sees. On the match's own thread.

use core::ffi::CStr;

use engine_math::GameTime;
use game_core::anomaly::Deed;
use game_core::hit::gathered;
use game_core::kills::{Cause, Left, Marks, Way};
use game_core::statistics::{Cell, Place};

use super::battery_hit::{self, blow_of, struck_by_battery};
use super::context::Context;
use super::hit_marker::{self, CollectorHit};
use super::hook::Thread;
use super::match_statistics::{self as statistics, Source};
use super::world::{Player, floats, player_of, read, write_floats};
use super::world_event::{self, Kind};
use super::{medical, stamina, zones};
use crate::raw::{self, site};

/// The number of no place.
const NOBODY: u8 = 0xFF;

/// The least pain that counts as damage somebody did.
const LEAST: f32 = 1.0e-6;

/// Whose doing something is.
#[derive(Clone, Copy)]
pub(super) struct By {
    pub(super) place: u8,
    /// Who plays there, if somebody does.
    pub(super) player: Option<raw::Player>,
}

impl By {
    /// # Safety
    /// `core` is a live match's, on its own thread.
    unsafe fn of(core: raw::CoreWorld, place: u8) -> Option<By> {
        // SAFETY: the caller's.
        (place != NOBODY).then(|| By { place, player: unsafe { player_of(core, place.into()) } })
    }

    /// Their place and its kit: the first where nobody plays.
    fn cell(self) -> Cell {
        // SAFETY: who plays at a place is live.
        let kit = self.player.map_or(0, |player| unsafe { read(player.kit()) });
        Cell::new(self.place, kit).expect("events: a place and its kit")
    }
}

fn cell_of(player: &Player<'_>) -> Cell {
    // SAFETY: a live player.
    Cell::new(player.place(), unsafe { read(player.this.kit()) }).expect("events: a player's place and kit")
}

/// The world a player of a match is in.
fn core_of(player: &Player<'_>) -> raw::CoreWorld {
    // SAFETY: a live player.
    unsafe { player.this.world_core() }.expect("events: a player's world")
}

/// A hit that did something to a player.
pub struct Hit<'t> {
    pub(super) victim: Player<'t>,
    now: GameTime,
    pub(super) by: Option<By>,
    /// The pain they lost.
    pub(super) pain: f32,
    pub(super) bullet: Option<raw::Bullet>,
    /// It is a bullet's, which did nothing to anybody before.
    pub(super) first: bool,
}

impl<'t> Hit<'t> {
    /// # Safety
    /// `victim` is a live player of a match, on its own thread, and `bullet` lives as long as the hit.
    pub(super) unsafe fn new(
        victim: Player<'t>, now: GameTime, by: u8, pain: f32, bullet: Option<raw::Bullet>, first: bool,
    ) -> Self {
        // SAFETY: the caller's.
        let by = unsafe { By::of(core_of(&victim), by) };
        Hit { victim, now, by, pain, bullet, first }
    }

    pub fn of(ctx: &'t Context<'_>) -> Self {
        use site::player_events_hit as at;
        // SAFETY: at generate_hit_event's start ECX is a live player, and its arguments are on the stack.
        unsafe {
            let told = at::arguments(ctx).expect("events: the hit's arguments");
            let victim = Player::of(ctx, at::player(ctx)).expect("events: whom it hit");
            let first = read(told.first()) != 0;
            Hit::new(victim, GameTime(read(told.time())), read(told.attacker()), read(told.pain()), told.bullet(), first)
        }
    }

    pub fn thread(&self) -> &'t Thread {
        self.victim.thread
    }

    /// It is a blow with a gun.
    pub(super) fn is_melee(&self) -> bool {
        // SAFETY: `new`'s contract.
        self.bullet.is_some_and(|bullet| unsafe { blow_of(bullet) }.is_some())
    }

    /// The world keeps where it came from, for the hud of whom it hit.
    pub fn file(&self) {
        let Some((by, player)) = self.by.and_then(|by| Some((by, by.player?))) else { return };
        // SAFETY: `new`'s contract.
        unsafe {
            world_event::file(core_of(&self.victim), self.now, Kind::Hit, |event| {
                event.at_once().write(1);
                event.hit_shooter().write(by.place);
                event.hit_victim().write(self.victim.place());
                event.bullet().write(self.bullet.map_or(u32::MAX, |bullet| read(bullet.id())));
                write_floats(event.from(), floats::<3>(player.feet()));
            });
        }
    }

    fn of_place(&self) -> Place {
        cell_of(&self.victim).place
    }

    /// Who did how much to whom counts for whose kill it will be.
    pub fn count_damage(&self) {
        let Some(by) = self.by.filter(|by| by.player.is_some()) else { return };
        if LEAST > self.pain.abs() {
            return;
        }
        // SAFETY: `new`'s contract.
        unsafe { statistics::count_damage(core_of(&self.victim), by.cell(), self.of_place(), self.pain) };
    }

    pub fn count(&self) {
        let by = self.by.map(By::cell);
        // SAFETY: `new`'s contract.
        unsafe { statistics::count_hit(core_of(&self.victim), by, self.of_place(), self.first, self.is_melee()) };
    }

    /// Its mark on the shooter's sight, which gathers what their last hits on one player did.
    pub fn mark(&self) -> Option<CollectorHit> {
        let bullet = self.bullet?;
        let By { place, player } = self.by?;
        // SAFETY: `new`'s contract; every body bears pain.
        unsafe {
            let marked = player?.damage_collector();
            let pain = medical::Player::new(self.victim.thread, self.victim.this).pool(c"pain").expect("events: a body's pain");
            let before = if read(marked.victim()) == self.victim.place() { read(marked.fraction()) } else { 0.0 };
            // how much a hit's pain counts is a setting of the game's, read as the game reads it: at the hit (0x1F3D35)
            let weight = read(raw::image::hit_mark_settings().amount());
            marked.fraction().write(gathered(before, self.pain, read(pain.maximum()), weight));
            marked.time().write(self.now.0);
            marked.victim().write(self.victim.place());
            hit_marker::collector_hit(marked, place, bullet)
        }
    }
}

/// A player's death.
pub struct Kill<'t> {
    pub(super) victim: Player<'t>,
    pub(super) now: GameTime,
    pub(super) by: Option<By>,
    /// The item it was done with, if with one.
    pub(super) source: Option<raw::Item>,
    pub(super) bullet: Option<raw::Bullet>,
    headshot: bool,
}

impl<'t> Kill<'t> {
    /// # Safety
    /// `victim` is a live player of a match, on its own thread, `bone` a terminated string or null, and the rest lives as
    /// long as the kill.
    pub(super) unsafe fn new(
        victim: Player<'t>, now: GameTime, by: u8, bone: *const u8, source: Option<raw::Item>, bullet: Option<raw::Bullet>,
    ) -> Self {
        const OF_THE_HEAD: [&CStr; 2] = [c"brain", c"face"];
        // SAFETY: the caller's.
        unsafe {
            let shot = bullet.is_some_and(|bullet| blow_of(bullet).is_none());
            let headshot = shot && OF_THE_HEAD.iter().any(|part| medical::name_equal(bone, part.as_ptr().cast()));
            let by = By::of(core_of(&victim), by);
            Kill { victim, now, by, source, bullet, headshot }
        }
    }

    pub fn of(ctx: &'t Context<'_>) -> Self {
        use site::player_events_killed as at;
        // SAFETY: at generate_killed_event's start ESI is a live player, and its arguments are on the stack.
        unsafe {
            let told = at::arguments(ctx).expect("events: the death's arguments");
            let victim = Player::of(ctx, at::victim(ctx)).expect("events: who died");
            Kill::new(victim, GameTime(read(told.time())), read(told.killer()), told.bone(), told.source(), told.bullet())
        }
    }

    pub fn victim(&self) -> &Player<'t> {
        &self.victim
    }

    /// Who killed hears of it first: a skill may fill their stamina for a kill (0x2DA17E..0x2DA1B1).
    pub fn boost_killer(&self) {
        if let Some(killer) = self.by.and_then(|by| by.player) {
            // SAFETY: `new`'s contract: who plays at a place of the match is live.
            unsafe { stamina::killed_somebody(killer, self.now) };
        }
    }

    /// What the kill feed says it was.
    pub fn cause(&self) -> Cause {
        Cause::of(self.by.is_some_and(|by| by.place != self.victim.place()), self.headshot)
    }

    fn is_melee(&self) -> bool {
        // SAFETY: `new`'s contract.
        self.bullet.is_some_and(|bullet| unsafe { blow_of(bullet) }.is_some())
    }

    /// What it was done with, as the kill feed draws it.
    fn icon(&self) -> u8 {
        // SAFETY: `new`'s contract; a bullet has its ammunition's numbers.
        unsafe {
            if self.bullet.is_some_and(|bullet| struck_by_battery(bullet)) {
                return battery_hit::KILL_FEED_ICON;
            }
            let of_ammo = self.bullet.and_then(|bullet| bullet.ammo()).map(|ammo| read(ammo.icon())).filter(|&icon| icon != 0);
            of_ammo.or(self.source.map(|item| read(item.icon()))).unwrap_or(0)
        }
    }

    fn marks(&self) -> Marks {
        let body = medical::Player::new(self.victim.thread, self.victim.this);
        // SAFETY: `new`'s contract; every body has these parts.
        unsafe {
            let left = |part: &CStr| read(body.pool(part).expect("events: a part of a body").health());
            let anothers = self.bullet.filter(|_| self.cause() != Cause::Alone && !self.is_melee());
            let way = anothers.map(|bullet| Way { ricochets: read(bullet.ricochets()), changes: read(bullet.segment()) });
            Marks::of(way, Left { pain: left(c"pain"), body: left(c"body"), head: left(c"head") })
        }
    }

    /// The world keeps it for the kill feed.
    pub fn file(&self) {
        // SAFETY: `new`'s contract.
        unsafe {
            world_event::file(core_of(&self.victim), self.now, Kind::Kill, |event| {
                event.victim().write(self.victim.place());
                event.killer().write(self.by.map_or(NOBODY, |by| by.place));
                event.icon().write(self.icon());
                event.cause().write(self.cause() as u8);
                event.marks().write(self.marks().bits());
                event.life().write(self.victim.spawned());
            });
        }
    }

    pub fn count(&self) {
        // SAFETY: `new`'s contract; an item has its dictionary's entry.
        unsafe {
            let had = self.victim.this.inventory().expect("events: what they had on them");
            let death = statistics::Death {
                now: self.now,
                by: self.by.map(By::cell),
                of: cell_of(&self.victim),
                headshot: self.headshot,
                melee: self.is_melee(),
                carrier: had.carried().is_some(),
                source: self.source.map(|item| Source::of(item.entry().expect("events: what an item is"))),
                bullet: self.bullet,
                from: self.by.and_then(|by| by.player).map(|player| floats(player.feet())),
                at: self.victim.feet(),
            };
            statistics::count_kill(core_of(&self.victim), self.victim.thread, &death);
        }
    }
}

/// A shot of a player's gun.
pub struct Shot<'t> {
    pub player: Player<'t>,
    pub(super) pellets: u16,
}

impl<'t> Shot<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Self {
        use site::player_events_fired as at;
        // SAFETY: at on_fire's start ECX is a live player's part that shoots, and how many bullets it was is on the stack.
        unsafe {
            let user = at::user(ctx).expect("events: who shot");
            let pellets = read(at::arguments(ctx).expect("events: on_fire's argument").pellets());
            Shot { player: Player { this: user.player(), thread: ctx.thread() }, pellets }
        }
    }

    /// The anomalies that the player is in hear it.
    pub fn stir(&self) {
        zones::tell(self.player.this, self.player.thread, Deed::Shot);
    }

    pub fn count(&self) {
        // SAFETY: a live player of a match, on its own thread.
        unsafe { statistics::count_shot(core_of(&self.player), cell_of(&self.player), self.pellets) };
    }
}
