//! What a match's setup holds, read of the game: the one writer of `match_state::Setup`, through the match's host
//! (docs/PLAN-RUST-ENGINE.md, "The match's state in Rust: how").
//!
//! A setup is what a match's rules read that no world holds: fixed for the match, the same in every game, never kept
//! with a state. It is empty when a match is made (`match_host::begin`) and filled from where the game has each thing:
//!
//! - **When the match is made** ([`made`], `match_core.made`): what is the game's own and no match's, its console
//!   settings. The original read a setting's word at each use of it; a match has the one it was made with.
//! - **When the match is ready** ([`at_start`], `match_core.insert`: the roster's players are made): what is fixed with
//!   the match. Today the world's gravity. A part's lane adds its tables here, each from the adapter that reads the thing
//!   today: the players' the roster, the kits with their slots and parts, the medicines, the grenade and trap sets, whose
//!   each held object is, and the character's six cells (`player_kit`, `supplies`, `body/armour`, `medkit`, `grenades`,
//!   `trap`, `stamina`, `pace`, `landing`, `breath`, `spread`); the objects' the zones with their curves, the anomalies
//!   with their states and groups, the containers, the artefacts and the resupply zones (`zones`, `anomalies`,
//!   `artefact_container`, `artefact_base`, `ammo_crate`); the rules' the rules' own numbers and the respawn points
//!   (`match_rules`, `respawn`).
//! - **For a place that joins late**: the same of that one place, where its players are made. No table needs it yet (a
//!   gun is read where it is met), and no hook stands there.
//! - **A gun and its rounds, where one of that name is first met** ([`shot`], [`bound`]): a gun of a ladder or of a
//!   desk is not made when the match starts, and every gun's row is fixed whenever it is read.
//!
//! WHICH GUN A BULLET IS OF
//!
//! A gun of a match has a name that every game agrees on (`match_state::setup::GunIx::of`): the kit's own of a place, or
//! what the place picked into the slot, by its synced record (`weapon_pickup::picked`). A bullet is given its gun's and
//! its round's ids once: at its shot, of the gun that fires it, and when it is read of another game's world, of the gun
//! its shooter's slot holds then (the bytes name it by place, slot and rank alone, as the original's loader took it at
//! every load, 0x32BDA1). From then on it flies by those rows, whatever its shooter holds.

use match_state::bullets::{Config, Origin};
use match_state::id::{Place, WeaponSlot};
use match_state::setup::{Fires, GunIx, RoundMake, Settings, Setup, Strike};
use weapon_pickup::{KitGun, Recipe};

use super::bullet_flight;
use super::gun;
use super::hook::Thread;
use super::match_host;
use super::rounds::AmmoId;
use super::second_sight::WeaponId;
use super::world::{WorldKey, read};
use crate::raw;

/// A bullet's config with the setup's rows of it.
#[derive(Clone, Copy)]
pub(super) struct Flies {
    pub(super) config: Config,
    pub(super) fired: RoundMake,
}

/// The match is made: the settings it has are the game's now.
pub(super) fn made(thread: &Thread) {
    // SAFETY: numbers of the exe's data, which the game's console writes on this thread.
    let settings = unsafe { Settings { trail: read(raw::image::tracer_settings().exposition()) } };
    match_host::with(thread, |host| host.setup().settings.set(settings));
}

/// The match is ready: what is fixed with it is read.
///
/// # Safety
/// `core` is the live match's world, on its thread.
pub(super) unsafe fn at_start(core: raw::CoreWorld, thread: &Thread) {
    // SAFETY: the caller's; a match's world has its bullets' manager from its constructor on.
    let gravity = unsafe { bullet_flight::vector(core.bullets().expect("match setup: a world's bullets").gravity()) };
    match_host::with(thread, |host| host.setup().game.get_mut().gravity = gravity);
}

/// The name of the gun in a place's weapon slot now: what the place picked into it, else its own of the kit it has in
/// use (the world's own word of that, `core_place` +0Ch).
///
/// # Safety
/// `manager` is a live match's, on its thread.
unsafe fn gun_in(manager: raw::BulletManager, thread: &Thread, place: Place, slot: WeaponSlot) -> Option<GunIx> {
    // SAFETY: the caller's: a live manager's world, whose places are asked only below their number.
    let (world, kit) = unsafe {
        let core = manager.core()?;
        let (first, end) = (core.places()?, core.places_end()?);
        if place.index() >= end.index_from(first)? {
            return None;
        }
        (WorldKey::of(core), read(first.at(place.index()).kit()))
    };
    let place = weapon_pickup::Place::new(place.wire())?;
    let slot = weapon_pickup::WeaponSlot::from_slot(slot.slot().wire())?;
    let own = || Some(Recipe::Kit(KitGun { place, kit: weapon_pickup::Kit::new(kit)?, slot }));
    GunIx::of(crate::weapon_pickup::picked(thread, world, place, slot).or_else(own)?)
}

fn known(setup: &Setup, gun: GunIx, fires: Fires) -> Option<Flies> {
    let round = setup.round_of(gun, fires)?;
    Some(Flies { config: Config { round, gun, spare: 0 }, fired: setup.fired(round)? })
}

/// What this gun fires as `fires`, whose data is `ammo`, read of the two.
///
/// # Safety
/// Both are alive.
unsafe fn round(thread: &Thread, gun: raw::Weapon, ammo: raw::AmmoData, fires: Fires) -> RoundMake {
    // SAFETY: the caller's.
    unsafe {
        let (damage, least) = match fires {
            // the game's own products, in its order (0x2E1D33, 0x2E1CD0)
            Fires::Round(_) => (
                raw::engine_weapon_damage(Some(gun), Some(ammo)),
                raw::engine_weapon_least_damage(Some(gun), Some(ammo)),
            ),
            // what the game hands its user's kit (0x2E1CFA, 0x2E1C8A..0x2E1CB0)
            Fires::Blow => (read(ammo.damage()), read(ammo.least()) * read(ammo.damage())),
        };
        let kind = game_core::hit::HitKind::at(read(ammo.damage_type())).expect("match setup: a round's kind of hit");
        let strike = Strike {
            damage,
            least,
            walls: crate::wall_pierce::factor(thread, WeaponId(gun.address()), AmmoId(ammo.address())),
            mass: read(ammo.mass()),
            material: read(ammo.material()),
            kind,
            traced: read(ammo.traced()) != 0,
        };
        RoundMake { fires, round: bullet_flight::round(gun, ammo), strike }
    }
}

/// The config of what the live `gun`, the match's `named`, fires as `fires` with the data `ammo`, its rows written if
/// this is the first of them; and `gun` noted as a live one of its name.
///
/// # Safety
/// Both are alive, and `ammo` the data of `fires` in `gun`.
unsafe fn met(thread: &Thread, named: GunIx, gun: raw::Weapon, ammo: raw::AmmoData, fires: Fires) -> Flies {
    let flies = match_host::with(thread, |host| {
        let bullets = host.bullets();
        bullets.guns.note(named, gun);
        known(bullets.setup, named, fires)
    });
    if let Some(flies) = flies {
        return flies;
    }
    // SAFETY: the caller's.
    let (make, barrel, shot) = unsafe { (gun::make(gun), bullet_flight::barrel(gun), round(thread, gun, ammo, fires)) };
    match_host::with(thread, |host| {
        let setup = host.setup();
        if !setup.has_gun(named) {
            setup.arm(named, make, barrel);
        }
        let round = setup.load(named, shot);
        let round = round.unwrap_or_else(|full| panic!("match setup: {}, the setup has room for {}", full.table, full.capacity));
        Flies { config: Config { round, gun: named, spare: 0 }, fired: shot }
    })
}

/// The config of a shot: of the gun that fires it, by its shooter's place and the slot it is in, and of the round whose
/// data `ammo` is: the gun's blow, or the kind of the stack at the shot's rank in its list. With it the shooter's player
/// now, if the world has one.
///
/// # Safety
/// `manager` is a live match's, on its thread; `gun` and `ammo` are alive.
pub(super) unsafe fn shot(
    thread: &Thread,
    manager: raw::BulletManager,
    gun: raw::Weapon,
    ammo: raw::AmmoData,
    origin: &Origin,
) -> (Flies, Option<raw::Player>) {
    // SAFETY: the caller's; the players the game's own lookup gives.
    unsafe {
        let player = bullet_flight::player_of(manager, origin.shooter);
        let named = gun_in(manager, thread, origin.shooter, origin.weapon);
        let named = named.expect("match setup: the name of a gun that fires");
        let fires = match ammo == gun.blow() {
            true => Fires::Blow,
            false => {
                // the stack at the shot's rank in the gun's list, else the one the gun holds as what it is loaded from
                let listed = bullet_flight::stack_of(gun, origin.ammunition).filter(|(_, data)| *data == ammo);
                let held = || {
                    let item = gun.ammunition().item().filter(|item| item.ammo_data() == ammo)?;
                    Some(read(item.entry()?.dict_id()))
                };
                let kind = listed.map(|(kind, _)| kind).or_else(held);
                Fires::Round(kind.expect("match setup: the stack of a round that is fired"))
            }
        };
        (met(thread, named, gun, ammo, fires), player)
    }
}

/// The config of a bullet read of another game's world: of the gun its shooter's slot holds now, and the round of its
/// rank there. None when the place has no player, the slot no gun, or the gun's list no stack at the rank: such a bullet
/// is over. Once for a bullet, at the first load of the world it came with.
///
/// With it the rank the gun itself gives what it bound: the one a world's bytes name the round by from then on. A rank
/// past the gun's list is its blow's, whose own rank the list's length is (`weapon_core::ammunition_id` 0x2E26B0, as the
/// original wrote a loaded bullet again).
///
/// # Safety
/// `manager` is a live match's, on its thread.
pub(super) unsafe fn bound(thread: &Thread, manager: raw::BulletManager, origin: &Origin) -> Option<(Flies, u8)> {
    // SAFETY: the caller's; the players the game's own lookup gives, a slot's item read as a gun only after its active
    // object's vtable says it is one.
    unsafe {
        let player = bullet_flight::player_of(manager, origin.shooter)?;
        let named = gun_in(manager, thread, origin.shooter, origin.weapon)?;
        let gun = slot_gun(player, origin.weapon)?;
        // a rank of the list is the kind of the stack there, which the slot must hold; one past the list is the gun's blow
        let (fires, ammo) = match origin.ammunition < read(gun.ammo_count()) {
            true => bullet_flight::stack_of(gun, origin.ammunition).map(|(kind, data)| (Fires::Round(kind), data))?,
            false => (Fires::Blow, gun.blow()),
        };
        Some((met(thread, named, gun, ammo, fires), raw::engine_ammo_ordinal(Some(gun), Some(ammo))))
    }
}

/// A live gun of the name `named` for a bullet whose shooter is `player`, when the one noted last was destroyed: the
/// one in the slot it was shot from, if that is of the name still.
///
/// # Safety
/// As [`bound`]; `player` is the player of the bullet's shooter's place.
pub(super) unsafe fn live_gun(
    thread: &Thread,
    manager: raw::BulletManager,
    player: raw::Player,
    origin: &Origin,
    named: GunIx,
) -> Option<raw::Weapon> {
    // SAFETY: the caller's.
    unsafe {
        if gun_in(manager, thread, origin.shooter, origin.weapon) != Some(named) {
            return None;
        }
        let gun = slot_gun(player, origin.weapon)?;
        match_host::with(thread, |host| host.bullets().guns.note(named, gun));
        Some(gun)
    }
}

/// The gun in a player's weapon slot.
///
/// # Safety
/// `player` is alive.
unsafe fn slot_gun(player: raw::Player, slot: WeaponSlot) -> Option<raw::Weapon> {
    // SAFETY: the caller's; a slot's item is read as a gun only after its active object's vtable says it is one.
    unsafe {
        let item = player.inventory()?.slots().at(usize::from(slot.slot().wire())).item()?;
        (read(item.active_object().vtable()) == raw::image::WEAPON_VTABLE).then(|| item.active_object().weapon())
    }
}
