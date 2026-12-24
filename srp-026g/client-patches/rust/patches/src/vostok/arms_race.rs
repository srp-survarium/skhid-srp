//! Patch 279, Arms Race (docs/notes/arms-race.md, "The rule in the world"): the game's side of a
//! kill as the rule hears it. What generate_killed_event's frame says at `player.killed_event`
//! (0x2DA3DF): the victim's and the killer's places and what killed (the bullet's gun by its dict
//! id, or a battery strike). And the battery's way into the hands (the place's own battery made
//! the pending object, tick_active_object's asks answered for it, a dropped one taken out of the
//! world). Nothing here keeps state.

use super::context::Context;
use super::world::read;
use crate::raw;

/// The killer byte of a kill with no killer (an anomaly, a fall's own).
const NO_PLACE: u8 = 0xFF;

/// What made a kill, as the frame shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Killing {
    /// A bullet of a gun (a shot or a stock strike), by the gun's dict id.
    Gun(u16),
    /// A battery strike (patch 143's melee bullet of a battery's carrier).
    BatteryStrike,
    /// No bullet (a grenade, a trap, an anomaly, a fall), or one of no gun.
    Other,
}

/// A kill at `player.killed_event`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kill {
    pub killer: u8,
    pub victim: u8,
    pub killing: Killing,
    /// The hit's time (the world's ms).
    pub time: u32,
}

/// The kill generate_killed_event is reporting, if it has a killer.
pub fn kill(ctx: &Context<'_>) -> Option<Kill> {
    use raw::site::player_killed_event as site;
    // SAFETY: generate_killed_event's live victim and frame, on its thread; EBP keeps the bullet (0 when none)
    // alive through dispatch. Its original argument slot has since been reused for a headshot flag.
    unsafe {
        let (victim, frame) = (site::victim(ctx)?, site::frame(ctx)?);
        let killer = read(frame.killer());
        if killer == NO_PLACE {
            return None;
        }
        let killing = match site::bullet(ctx) {
            None => Killing::Other,
            Some(bullet) if super::battery::struck_by_battery(bullet) => Killing::BatteryStrike,
            Some(bullet) => bullet
                .weapon_item()
                .and_then(|item| item.entry())
                .map_or(Killing::Other, |entry| Killing::Gun(read(entry.dict_id()))),
        };
        Some(Kill { killer, victim: read(victim.place()), killing, time: read(frame.time()) })
    }
}

// ---- the battery in the hands (docs/notes/arms-race.md, "The battery in the hands") ----------

/// The registry id of place 0's battery: the gather cook's batteries are registered after the
/// places' weapons (six a place, 20 places), from 120 on (set_game_world_core 0x313F50), and a
/// mode-20 config's gather cook makes one a place (`victory_items_count` 20).
const FIRST_BATTERY: usize = 120;

/// The rule object a battery belongs to (its +2ACh), by address: what tells a mode-20 match's
/// batteries from any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleAddress(pub u32);

/// A player whose hands the arming looks at, with its place's battery of the rule.
pub struct Hands<'t> {
    player: raw::Player,
    battery: Option<raw::Item>,
    thread: core::marker::PhantomData<&'t ()>,
}

/// Where the arming looks at a player's hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandsSite {
    /// base_player::tick's entry (`freeze.player_tick`), each tick of each player.
    Tick,
    /// tick_active_object's entry (`pickup.tick_active`), before the pending object is asked or
    /// the held one updated.
    TickActive,
}

/// The battery registered for `place` in `player`'s world, when it is a battery of `rule`.
///
/// # Safety
/// `player` is a live player on the game's thread.
unsafe fn battery_of(player: raw::Player, place: u8, rule: RuleAddress) -> Option<raw::Item> {
    unsafe {
        let core = player.world_core()?;
        let (objects, end) = (core.objects().begin()?, core.objects().end()?);
        let used = (end.address().wrapping_sub(objects.address()) / 4) as usize;
        let id = FIRST_BATTERY + usize::from(place);
        if id >= used {
            return None;
        }
        let item = objects.at(id).item()?;
        let battery = super::world::battery_item(item)?;
        (read(battery.rule()) == rule.0).then_some(item)
    }
}

/// The player at `site`, with its place's battery of `rule`.
pub fn hands<'t>(ctx: &'t Context<'_>, site: HandsSite, rule: RuleAddress) -> Option<Hands<'t>> {
    // SAFETY: each site's typed register, the live player it ticks, on the game's thread.
    let player = unsafe {
        match site {
            HandsSite::Tick => raw::site::freeze_player_tick::player(ctx),
            HandsSite::TickActive => raw::site::pickup_tick_active::player(ctx),
        }
    }?;
    // SAFETY: the live player's place, a byte of its own.
    let place = unsafe { read(player.place()) };
    // SAFETY: as above.
    let battery = unsafe { battery_of(player, place, rule) };
    Some(Hands { player, battery, thread: core::marker::PhantomData })
}

impl Hands<'_> {
    pub fn place(&self) -> u8 {
        // SAFETY: the live player's own byte.
        unsafe { read(self.player.place()) }
    }

    /// Alive and in the world: a player whose hands the game switches.
    pub fn playing(&self) -> bool {
        // SAFETY: the live player's own bytes.
        unsafe { read(self.player.alive()) != 0 && read(self.player.inserted()) != 0 }
    }

    /// Whether its place's battery is in its hands (+128h).
    pub fn holds_battery(&self) -> bool {
        // SAFETY: the live player's held object, compared only.
        self.battery.is_some_and(|battery| unsafe { self.player.held_item() } == Some(battery))
    }

    /// Whether its place's battery is its pending object (+12Ch).
    pub fn battery_pending(&self) -> bool {
        // SAFETY: the live player's pending object, compared only.
        self.battery.is_some_and(|battery| unsafe { self.player.pending_item() } == Some(battery))
    }

    /// Its place's battery made its pending object, as set_new_active_item 0x2D8210 does for a
    /// weapon key or a use; with `look`, m_need_to_select_animations (+33Eh) set as set_input sets
    /// it for a changed input, so this tick's tick_animations runs tick_active_object and the
    /// held gun starts its hide now. Whether it has a battery.
    pub fn pend_battery(&self, look: bool) -> bool {
        let Some(battery) = self.battery else { return false };
        // SAFETY: the live player's pending object (a registered battery of its world: the
        // registry's own entry) and its own flag byte.
        unsafe {
            self.player.set_pending_item(Some(battery));
            if look {
                *self.player.need_to_select_animations() = 1;
            }
        }
        true
    }
}

/// The player base_player::tick's entry ticks (`freeze.player_tick`), whose
/// slot 7 the arming makes its rung's gun.
pub fn ticked<'t>(ctx: &'t Context<'_>) -> Option<super::world::Player<'t>> {
    // SAFETY: the site's typed register, the live player it ticks.
    super::world::Player::of(ctx, unsafe { raw::site::freeze_player_tick::player(ctx) })
}

/// The player base_player::initialize spawns (`arms_race.spawn_gun`: its
/// inventory set up from the profile, nothing taken in hand yet).
pub fn spawning<'t>(ctx: &'t Context<'_>) -> Option<super::world::Player<'t>> {
    // SAFETY: the site's typed register, the live player being initialized.
    super::world::Player::of(ctx, unsafe { raw::site::arms_race_spawn_gun::player(ctx) })
}

/// tick_active_object's two asks whether the pending object may be held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// `arms_race.may_take`, before the held object's update.
    Take,
    /// `arms_race.may_switch`, once the held object may be put away.
    Switch,
}

/// The asking player's place and whether it is alive in the world, when the object asked about
/// is that place's battery of `rule`.
pub fn asked_own_battery(ctx: &Context<'_>, ask: Ask, rule: RuleAddress) -> Option<(u8, bool)> {
    // SAFETY: the site's typed registers: the live player and its pending object, on the game's
    // thread.
    unsafe {
        let (player, pending) = match ask {
            Ask::Take => (raw::site::arms_race_may_take::player(ctx)?, raw::site::arms_race_may_take::pending(ctx)?),
            Ask::Switch => (raw::site::arms_race_may_switch::player(ctx)?, raw::site::arms_race_may_switch::pending(ctx)?),
        };
        let place = read(player.place());
        let own = battery_of(player, place, rule)?;
        let playing = read(player.alive()) != 0 && read(player.inserted()) != 0;
        (own == pending).then_some((place, playing))
    }
}

/// A battery of `rule` that victory_item_core::deactivate has just laid in the world
/// (`arms_race.battery_dropped`): taken out of it again at once (the battery's own remove, vtable
/// +A0h: 0x2466E0 -> 0x300690 its body and usable object out of the world, its models out of the
/// scene, its user's deferred drop hook cleared while the user is still set). Whether it was one.
pub fn take_out_dropped(ctx: &Context<'_>, rule: RuleAddress) -> bool {
    // SAFETY: the site's battery, live, on the game's thread; its own remove, which the game calls
    // on a battery in the world (catch_battery's returns did) and which does nothing to one out
    // of it (+2C8h, the scene flags).
    unsafe {
        let Some(battery) = raw::site::arms_race_battery_dropped::battery(ctx) else { return false };
        if read(battery.rule()) != rule.0 {
            return false;
        }
        raw::engine_battery_remove(Some(battery));
        true
    }
}

/// The icon record's carry test (`player_icons.carrier_mark`) answered "not a carrier": CL 0 (the
/// setnz's), EAX the place x 3 (the lea the exit skips).
pub fn unmark_carrier(ctx: &mut Context<'_>) {
    let place = ctx.reg(super::context::Reg::Eax);
    ctx.set_reg(super::context::Reg::Eax, place.wrapping_mul(3));
    ctx.set_reg8(super::context::Reg::Ecx, 0);
}
