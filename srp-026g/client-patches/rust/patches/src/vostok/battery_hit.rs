//! A carried battery's strikes (patch 143, docs/notes/battery-hit.md): what of them the game's memory holds, the clips they
//! are, and the gun-stock bullet that one hits with. When a carrier strikes, and what comes after, is the battery's
//! (`battery`, patch 515).
//!
//! What a carrier does with a battery is an object of the game's for each thing, which has its clips and is drawn by them:
//! initialize_logic (0x301920) makes three from the cook's clips, a battery's first `states` of the config, take, carry and
//! put. The cook loads every one of the config's, the content's strikes' (3 to 6) too, and at `battery.logic` theirs follow
//! in the list, as [`Action::ALL`] has them: takes (0x338940) over the strikes' own clips, and for the second strike a carry
//! of its own (0x338BE0) over the carry's. A strike's are of the carry's kind, by which the game knows who carries one. A
//! world has which of them is on by its place in the list.

use core::ffi::c_void;

use game_core::battery::Strike;

use super::context::Context;
use super::hook::Thread;
use super::input::ActionMask;
use super::world::{held_battery, read};
use crate::raw;

/// What a battery's state is (+20h, their constructors 0x338968, 0x338C09, 0x338F28); a strike's are carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Take = 1,
    Put = 2,
    Carry = 3,
}

impl Kind {
    fn parse(raw: u32) -> Option<Kind> {
        match raw {
            1 => Some(Kind::Take),
            2 => Some(Kind::Put),
            3 => Some(Kind::Carry),
            _ => None,
        }
    }
}

/// A posture's motion (+24h) of a jump (player_logic_stand_jump_state,
/// 0x336B87): in the air, where weapon_core::melee_pred 0x2E4100 refuses
/// the gun-stock hit.
const JUMP: u32 = 4;

/// How many states initialize_logic makes.
const MADE_STATES: u32 = 3;

/// The config's state of a swing's clips; its recovery's is the next (battery-hit-1: 3 and 4 the ram's, 5 and 6 the shove's).
const fn swing_clips(strike: Strike) -> usize {
    match strike {
        Strike::Ram => 3,
        Strike::Shove => 5,
    }
}

/// How long a strike's two states last, s: each plays its clip in that time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    /// The swing: the gather and the drive, its end the strike.
    pub swing: f32,
    /// The recovery: the follow-through and the way back to the carry.
    pub recover: f32,
}

/// The inventory slots of the kit's guns, the first first (7 and 10).
const GUN_SLOTS: [usize; 2] = [7, 10];

/// Why a battery has no strikes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSwing {
    /// Its machine is not the three states initialize_logic makes (one
    /// added already, or another layout): left as it is.
    NotAsMade,
    /// The cook loaded no states 3 to 6 (the content's battery-hit-1: a
    /// game without it would play otherwise than the others).
    NoSwingClips,
    /// The game's allocator gave nothing.
    OutOfMemory,
}

/// The first clip of a state `i`'s six among the cook's results: the
/// config first, then 2 + 6i (on_animations_loaded reads the take's from
/// result 2, 0x2FA52D, the carry's from 8, the put's from 14).
const fn first_result(state: usize) -> usize {
    2 + 6 * state
}

/// The carry's state in the config: its clips are every strike's carry's.
const CARRY: usize = 1;

/// A battery at `battery.logic`: its three states made, the cook's results
/// in hand.
pub struct MadeBattery<'t> {
    battery: raw::VictoryItemCore,
    queries: raw::QueriesResult,
    _thread: &'t Thread,
}

impl<'t> MadeBattery<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<MadeBattery<'t>> {
        use raw::site::battery_logic as site;
        // SAFETY: the site's ESI, the battery initialize_logic (0x2FA7E4)
        // has just made the states of, and its EBP frame, whose +8 is the
        // queries_result the callback was handed (alive through it).
        unsafe {
            let battery = site::battery(ctx)?;
            let queries = site::args(ctx)?.queries()?;
            Some(MadeBattery { battery, queries, _thread: ctx.thread() })
        }
    }

    /// The six clips of config state `state`, as the cook loaded them.
    ///
    /// # Safety
    /// The results are alive (the callback's).
    unsafe fn clips(&self, state: usize, room: &mut raw::BatteryClipsStorage) -> Result<raw::BatteryClips, NoSwing> {
        unsafe {
            if (read(self.queries.count()) as usize) < first_result(state) + 6 {
                return Err(NoSwing::NoSwingClips);
            }
            let clips = room.handle();
            for i in 0..6 {
                let clip = read(self.queries.loaded().at(first_result(state) + i).resource());
                if clip == 0 {
                    return Err(NoSwing::NoSwingClips);
                }
                *clips.clips().at(i).resource() = clip;
            }
            Ok(clips)
        }
    }

    /// Every strike's states follow its three (the module's account), each to last as `times` says.
    pub fn add_strikes(&self, times: Times) -> Result<(), NoSwing> {
        let battery = self.battery;
        // SAFETY: the battery and its states, alive (its cook's callback, on
        // the thread that loads it); each read as initialize_logic wrote it
        // and checked, every clip found and every state made, before
        // anything of the machine is written; the clips the cook's.
        unsafe {
            let (carry, put) = made_states(battery).ok_or(NoSwing::NotAsMade)?;
            let mut room = raw::BatteryClipsStorage::zeroed();
            for strike in Strike::ALL {
                self.clips(swing_clips(strike), &mut room)?;
                self.clips(swing_clips(strike) + 1, &mut room)?;
            }
            // A strike's carry, swing and recovery.
            let mut made = |strike: Strike| -> Result<[raw::BatteryState; 3], NoSwing> {
                let from = match strike {
                    Strike::Ram => carry,
                    Strike::Shove => carry_again(battery, self.clips(CARRY, &mut room)?)?,
                };
                let swing = carry_like(battery, self.clips(swing_clips(strike), &mut room)?, times.swing)?;
                let recover = carry_like(battery, self.clips(swing_clips(strike) + 1, &mut room)?, times.recover)?;
                Ok([from, swing, recover])
            };
            let states = [made(Strike::Ram)?, made(Strike::Shove)?];
            // as initialize_logic appends (0x301A28..0x301A4A)
            let mut tail = put;
            for state in states.into_iter().flatten().filter(|state| *state != carry) {
                tail.set_next(Some(state));
                tail = state;
                *battery.machine_states() += 1;
            }
            tail.set_next(None);
            battery.set_machine_tail(Some(tail));
        }
        Ok(())
    }
}

/// A state's room from the game's allocator, as initialize_logic takes it:
/// `size` bytes under the allocation name at `name` (an image VA).
///
/// # Safety
/// On the loading thread.
unsafe fn state_room(size: u32, name: u32) -> Result<*mut c_void, NoSwing> {
    let allocator = super::gun_cook::allocator().ok_or(NoSwing::OutOfMemory)?;
    // SAFETY: the game's allocator and an allocation name of the image.
    let room = unsafe { raw::engine_malloc(allocator, size, raw::engine_allocation_name(name as usize as *const c_void)) };
    if room.is_null() { Err(NoSwing::OutOfMemory) } else { Ok(room) }
}

/// A carry state (initialize_logic's allocation and constructor, 0x301969)
/// over the carry's `clips`: a strike's own carry.
///
/// # Safety
/// `battery` and `clips` are alive, on the loading thread.
unsafe fn carry_again(battery: raw::VictoryItemCore, clips: raw::BatteryClips) -> Result<raw::BatteryState, NoSwing> {
    unsafe {
        let room = state_room(raw::BatteryCarryState::SIZE as u32, raw::image::CARRY_STATE_NAME)?;
        raw::engine_battery_carry_state(Some(battery), room, Some(clips)).ok_or(NoSwing::OutOfMemory)
    }
}

/// A take state (initialize_logic's allocation and constructor, 0x30192D)
/// over `clips` played in `time` s, of the carry's kind.
///
/// # Safety
/// `battery` and `clips` are alive, on the loading thread.
unsafe fn carry_like(battery: raw::VictoryItemCore, clips: raw::BatteryClips,
                     time: f32) -> Result<raw::BatteryState, NoSwing> {
    unsafe {
        let room = state_room(raw::BatteryState::SIZE as u32, raw::image::TAKE_STATE_NAME)?;
        let state = raw::engine_battery_take_state(room, Some(battery), Some(clips), time).ok_or(NoSwing::OutOfMemory)?;
        *state.kind() = Kind::Carry as u32;
        Ok(state)
    }
}

/// The carry and the put of a battery whose states initialize_logic made, none of any other.
///
/// # Safety
/// `battery` is alive, its machine made.
unsafe fn made_states(battery: raw::VictoryItemCore)
    -> Option<(raw::BatteryState, raw::BatteryState)> {
    unsafe {
        if read(battery.machine_states()) != MADE_STATES {
            return None;
        }
        let take = battery.machine_head()?;
        let carry = take.next()?;
        let put = carry.next()?;
        let kinds = [take, carry, put].map(|s| Kind::parse(read(s.kind())));
        (kinds == [Some(Kind::Take), Some(Kind::Carry),
                   Some(Kind::Put)] && put.next().is_none() && battery.machine_tail() == Some(put)
            && read(take.vtable()) == raw::image::BATTERY_TAKE_STATE)
            .then_some((carry, put))
    }
}

/// A battery's living carrier, and the battery.
pub(super) struct Striker<'t> {
    player: raw::Player,
    battery: raw::VictoryItemCore,
    _thread: &'t Thread,
}

impl<'t> Striker<'t> {
    /// # Safety
    /// `battery` is live, on the thread that ticks it.
    pub(super) unsafe fn of(battery: raw::VictoryItemCore, thread: &'t Thread) -> Option<Striker<'t>> {
        // SAFETY: the caller's; who carries it lives as long as they do.
        unsafe {
            let player = battery.user()?;
            (read(player.alive()) != 0).then_some(Striker { player, battery, _thread: thread })
        }
    }

    /// Whether they want to strike and can: the gun stock's rules (weapon_core::melee_pred 0x2E4100), for a carrier.
    pub(super) fn strikes(&self) -> bool {
        self.melee_down() && !self.airborne()
    }

    /// The melee key in its input (bit 27, as weapon_core::melee_pred 0x2E4100 reads it).
    fn melee_down(&self) -> bool {
        // SAFETY: the live carrier's current input (set_input 0x2D876C).
        let actions = ActionMask::from_bits(unsafe { read(self.player.actions()) });
        actions.intersection(ActionMask::MELEE) == ActionMask::MELEE
    }

    /// In the air: its posture now (the battery's clip set's, +1ACh -> +20h)
    /// a jump's (+24h 4), as weapon_core::melee_pred 0x2E4100 reads a held
    /// gun's. The gun's other rule, not aimed (+5E8h), has no carrier's
    /// counterpart: a carrier does not aim.
    fn airborne(&self) -> bool {
        // SAFETY: the live battery's clip set, ticked with it.
        unsafe {
            self.battery.user_animations().and_then(|a| a.posture())
                .is_some_and(|posture| read(posture.motion()) == JUMP)
        }
    }

    /// The gun-stock hit's bullet (0x33AB50's emit_bullet) of its first gun
    /// (slot 7, else 10): from the eye's place, the gun's melee data and
    /// distance, now; along the first of `strike`'s rays ([`Strike::rays`],
    /// over where its battery lands) whose first hit is a living player's
    /// body, else along the look as the gun-stock hit. One bullet, so one
    /// victim a strike.
    ///
    /// The gun is deactivated while the battery is held (weapon_core's
    /// deactivate 0x2E2EE0: no user, its clip set no posture). Where the
    /// bullet reads them through the gun, all its life (its stance at the
    /// constructor, its melee damage each step), [`substitute_player`] and
    /// [`substitute_posture`] give it the gun's player and that player's
    /// posture instead; nothing of the gun is written.
    pub(super) fn strike(&self, strike: Strike) -> Result<(), NoStrike> {
        // SAFETY: the live carrier's inventory and eye; a slot's item read
        // as a gun only after its active object's vtable says it is one; the
        // arguments as 0x33AB50 gives them, EDI the gun.
        unsafe {
            let inventory = self.player.inventory().ok_or(NoStrike::NoInventory)?;
            let gun = GUN_SLOTS.iter().find_map(|&slot| {
                let gun = inventory.slots().at(slot).item()?.active_object();
                [raw::image::WEAPON_VTABLE, raw::image::WEAPON_CORE_VTABLE].contains(&read(gun.vtable()))
                    .then(|| gun.weapon())
            }).ok_or(NoStrike::NoGun)?;
            let manager = gun.bullet_manager().ok_or(NoStrike::NoBulletManager)?;
            let physics = manager.physics().ok_or(NoStrike::NoPhysics)?;
            let eye = self.player.eye();
            let row = |r: usize| [0, 1, 2].map(|i| read(eye.add(4 * r + i)));
            let (right, up, forward, place) = (row(0), row(1), row(2), row(3));
            let distance = read(gun.melee_distance());
            let requester = RayRequester { _unread: [0; 2], shooter: self.player.bullet_owner() };
            let direction = strike.rays(right, up, forward)
                .find(|direction| first_hits_body(physics, &requester, place, *direction, distance))
                .unwrap_or(forward);
            let velocity = direction.map(|v| v * distance);
            raw::engine_emit_bullet(Some(gun), Some(manager), eye.add(12), velocity.as_ptr(),
                                    gun.melee_data().cast(), read(self.player.time()),
                                    Some(self.player.bullet_owner()), self.player.bullet_subject().cast(), 0);
        }
        Ok(())
    }
}

/// check_collision's ray (0x32D5EE..0x32D5F5): group 10h, mask 48h (the
/// hittable level and the hit models), the unflipped normal.
const BULLET_GROUP: u32 = 0x10;
const BULLET_MASK: u32 = 0x48;

/// What a ray test hands a hit model's delegate as check_collision's bullet
/// (needsCollision 0x75BD0 passes its requester to it, 0x75BFB):
/// recompute_damage_collision_bones 0x2DA5B0 reads only its +8, the
/// shooter, whose place (+4) it skips (0x2DA5E3), so the carrier's own body
/// is not met.
#[repr(C)]
struct RayRequester {
    _unread: [u32; 2],
    shooter: raw::BulletOwner,
}

/// Whether the ray's first hit is a living player's body: the game's own
/// ray test as the bullet's check_collision makes it, so a wall in front
/// stops it.
///
/// # Safety
/// `physics` is alive, on the simulation's thread.
unsafe fn first_hits_body(physics: raw::BulletPhysicsWorld, requester: &RayRequester, origin: [f32; 3],
                          direction: [f32; 3], length: f32) -> bool {
    let mut room = raw::RayResultStorage::zeroed();
    let result = room.handle();
    // SAFETY: our result, float3s and requester, alive for the call.
    unsafe {
        raw::engine_ray_test(Some(physics), Some(result), origin.as_ptr(), direction.as_ptr(), length, BULLET_GROUP,
                             BULLET_MASK, (requester as *const RayRequester).cast(), 1);
        result.object().is_some_and(|object| super::ray_test::living_body(object))
    }
}

/// Why a carrier could not strike. None happens in a match: a living
/// player has an inventory, a kit without guns in slots 7 and 10 crashes
/// every game at the spawn, and every roster gun has its bullet manager
/// (base_player::set_bullet_manager 0x2D7570), every manager the match's
/// physics world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoStrike {
    NoInventory,
    NoGun,
    NoBulletManager,
    NoPhysics,
}

/// The player a gun belongs to: the holder of its inventory (its item's
/// +250h, the inventory's +174h, the player's +108h interface, 0x1F17A0 for
/// both player classes), which every game builds with the kit, a late
/// joiner's and a replay's too.
///
/// # Safety
/// `gun` is alive, on this thread.
unsafe fn player_of(gun: raw::Weapon) -> Option<raw::Player> {
    unsafe { Some(gun.item().inventory()?.holder()?.player()) }
}

/// The posture of `player`'s held battery (its clip set's, +1ACh -> +20h),
/// none when it holds no battery.
///
/// # Safety
/// `player` is alive, on this thread.
unsafe fn battery_posture(player: raw::Player) -> Option<raw::PostureState> {
    unsafe { held_battery(player)?.user_animations()?.posture() }
}

/// The kill feed's weapon icon of a strike's kill: the hud movie's
/// CombatLogBatteryIcon (CombatLogItem.BATTERY_ICON), past every weapon's
/// `combat_log_icon` (0 to 99).
pub const KILL_FEED_ICON: u32 = 200;

/// `kill_feed.weapon_icon`: generate_killed_event about to write the kill
/// event's weapon icon (EDX). A kill by a strike's bullet shows the battery's
/// icon instead of the gun stock's: its data the gun's melee data (the
/// function's own melee test, 0x2DA2BC..0x2DA2D4) and the gun's player
/// holding a battery. The hud's handler alone reads the icon: what a match
/// computes is the same.
pub fn kill_feed_icon(ctx: &mut Context<'_>) {
    // SAFETY: the site's EBP, the killing bullet, alive while the function
    // runs, on its thread.
    let strike = unsafe { raw::site::kill_feed_weapon_icon::bullet(ctx).is_some_and(|bullet| struck_by_battery(bullet)) };
    if strike {
        ctx.set_reg(super::Reg::Edx, KILL_FEED_ICON);
    }
}

/// Whether `bullet` is a melee bullet whose gun's player holds a battery: a
/// strike's (a gun-stock hit needs the gun held). The gun is the bullet's
/// item's active object (+0Ch less 10h), as the constructor and
/// generate_killed_event take it; read as a gun only once the bullet's data
/// is that gun's melee data. The kill feed's icon and the ragdoll's push
/// (`BulletRay::melee`) both tell a strike by it.
///
/// # Safety
/// `bullet` is alive, on this thread.
pub(in crate::vostok) unsafe fn struck_by_battery(bullet: raw::Bullet) -> bool {
    unsafe {
        let (Some(item), Some(data)) = (bullet.weapon_item(), bullet.ammo()) else { return false };
        let gun = item.active_object().weapon();
        if data.address() != gun.melee_data() as usize as u32 {
            return false;
        }
        player_of(gun).and_then(|player| held_battery(player)).is_some()
    }
}

/// The sites where a bullet reads its gun's user (`gun.stance_user`,
/// `gun.melee_damage_user`, `gun.melee_falloff_user`), their entries
/// filtered to EAX 0: a deactivated gun, whose bullets are only the swing's
/// strike (no gun shoots natively while it is not held). EAX becomes the
/// gun's player, so the game reads that player's alive byte, kit and
/// profile, as it reads a held gun's user's. A gun with no player is the
/// patch's crash (named), never a skip.
pub fn substitute_player(ctx: &mut Context<'_>, site: UserSite) {
    // SAFETY: each site's ECX, the gun whose user (EAX) it just read, alive
    // while the game reads it, on its thread.
    let player = unsafe {
        let gun = match site {
            UserSite::Stance => raw::site::gun_stance_user::gun(ctx),
            UserSite::MeleeDamage => raw::site::gun_melee_damage_user::gun(ctx),
            UserSite::MeleeFalloff => raw::site::gun_melee_falloff_user::gun(ctx),
        };
        gun.and_then(|gun| player_of(gun))
    };
    let player = player.expect("patch 143: a deactivated gun read by a bullet has a player (its inventory's holder)");
    ctx.set_reg(super::Reg::Eax, player.address());
}

/// A site reading a gun's user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserSite {
    Stance,
    MeleeDamage,
    MeleeFalloff,
}

/// `gun.stance_posture`, filtered to EAX 0 (a deactivated gun's clip set has
/// no posture): EAX becomes the posture of the gun's player's held battery,
/// the carrier's posture now, so the strike's stance is the one a held gun
/// gives in it. None (no battery held) is the patch's crash (named).
pub fn substitute_posture(ctx: &mut Context<'_>) {
    // SAFETY: the site's ECX, the gun whose posture (EAX) it just read,
    // alive, on its thread.
    let posture = unsafe {
        raw::site::gun_stance_posture::gun(ctx).and_then(|gun| battery_posture(player_of(gun)?))
    };
    let posture = posture.expect("patch 143: a deactivated gun's player holds a battery with a posture");
    ctx.set_reg(super::Reg::Eax, posture.address());
}
