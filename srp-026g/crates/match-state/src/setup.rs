//! What a match is made of that no world holds: fixed when the match starts, read by the rules
//! beside the state, and never kept or restored.
//!
//! A world says what changes. What a rule needs besides is what the game reads of its configs
//! and of the match's options: whose kit a grenade is of, what a gun is, which states an
//! anomaly has and how each turns its zones, what an artefact is as an item, where the map's
//! respawn points are. A [`Setup`] holds that as the state holds what changes: typed ids, dense
//! columns, stated bounds, no pointer. Where the rule has a type for a config
//! (`game_core::gun::Make`, `zone::Hurts`, `anomaly::Turns`), a row is that type.
//!
//! The host fills it once, when the match is made, from where the game has each thing (below:
//! the adapter that reads it today, `client-patches/rust/patches/src/vostok/`, and the field),
//! or the match server from where it builds a world's check context
//! (`world_validation::with_contexts`: the profiles' kits, the map mode's objects, the item
//! parameters). After that it is read-only: a pass takes `&` columns of it. One thing comes
//! later: a late joiner's kits ([`Setup::bind`], with [`objects::State::bind`]).
//!
//! | table | most | what, and where the game has it |
//! |---|---|---|
//! | [`Match`], [`Rules`] (one each) | 1 | the options' seed, map and mode (`match_options` +577B0h..), the world's tick and event horizon (`core_world` +18FBCh, +18FB4h), gravity (`bullet_manager` +14h); the time limit's lengths (`timelimit_rule_core` +138h..), tickets at the start (`tdm_rule_core` +114h), the respawn's time and scale, how often a battery appears, the containers' teams |
//! | [`Settings`] | 1 | the game's console settings the rules compute with (`match_setup.rs:made`) |
//! | `roster` | 20 | each place's team and games played (`match_place` +45ECh, +45F4h), its usable kits, its profile's item count |
//! | `kits` | 60: 3 a place | the kit's sum of each of the 68 modifiers (`profile_kit.modifiers`, `modifiers.rs`): what every other rule asks, hot |
//! | `kit_slots` | 1,380: 23 a kit | which item of the profile a slot holds, how many of it the kit may take, its class and what one weighs (`kit_slots` +98h, `item.weight` +218h; `supplies.rs`) |
//! | `kit_parts` | 1,200: 20 a kit | a body part's regeneration and what the kit's worn pieces make of its health and armour (`medical_pool` +9Ch.., `armor_cover`; `body/armour.rs`): hot |
//! | `guns` | 166: 2 a kit, 14 of a ladder, 32 of a desk | what a gun is (`gun.rs:make`), its spread, sway and barrel (the weapon's +3D8h, +27Ch, +520h) |
//! | `rounds` | 1,494: 9 a gun | a round as its gun fires it: its flight (`ammo_data`, 54h, times the barrel's; `match_setup.rs:round`) and what a hit of it does (`weapon::damage` 0x2E1CF0, `min_damage` 0x2E1C80); the kinds of ammunition a gun was met with, each by its item's number, and the blow with the gun itself |
//! | `medicines`, `grenade_sets`, `trap_sets` | 360 each: 6 pockets a kit | a medicine's times and how many influences it has (`medkit.rs:times`, +288h); a set's fuse, throw and blast (`grenades.rs`); a trap set's lives, ground and disarming (`trap.rs:lives`, `needs`) |
//! | `held` | 1,800 | whose kit, which slot and which of its set each grenade and trap of the world's list is (`grenade_core.stack` +0Ch, `booby_trap_core.set` +194h) |
//! | the character (six cells) | 1 | the player's stamina, speeds, falls, lungs and spread configs (`stamina.rs:settings`, `pace.rs:of_clips`, `landing.rs`, `breath.rs:lungs`, `spread.rs:character`) |
//! | `zones`, `keys` | 2,048; 4,096 | how a damage zone hurts and how much, by where in it and how fast (`zones.rs`: +13Ch, +1C0h.., the curves at +168h, +188h): the lone zones first, then every anomaly's every state's |
//! | `anomalies`, `states`, `groups` | 64; 512; 1,024 | what stirs an anomaly and how it grows artefacts (`anomalies.rs`: +14Ch.., +124h..); every state it can be in, with what it wants and how long it lasts (+0..+14h); every group of a state with how its zones take turns (+1..+10h) |
//! | `containers`, `artefacts`, `resupply_zones` | 128; 255; 8 | a container's search and cooldown (`artefact_container_core` +58h, +5Ch); an artefact's item: its kind, uses and times (`artefact_base.rs`: +274h..); a crate's time and team (`ammo_crate.rs`) |
//! | `respawn_points` | 765 | where a point is, how it looks, whom it wants away and which group it is of (`respawn.rs`: 38h each at the rule's +194h..) |
//!
//! The bounds are the state's own where the state has the thing (the places, the kits, the
//! slots, the parts, the held objects, the map's objects: each said where the state's table
//! is). An anomaly's states have no bound in the game but their index's byte (255 an anomaly);
//! the game data's anomalies have 7 at most, and the tables take 8 for each of 64 anomalies,
//! with two groups a state and two zones a group on average: pools, as the state's own.
//!
//! THE GUNS OF A MATCH
//!
//! A gun is one of a closed set, whatever hands it is in: a kit's own (its place, kit and weapon
//! slot: a gun picked up from the ground is its first owner's kit's still), one of the Arms Race
//! ladder's, or one of a range desk's builds (`weapon_pickup::Recipe`, which names each).
//! [`GunIx::of`] is that name as an id, the same in every game, and `guns` and `rounds` have a row
//! for each. What a gun's row says is fixed for the match; the host writes it when it first
//! meets a gun of that name, and a round's when that gun first fires that kind of ammunition or
//! a bullet of it is first read of another game's world ([`Setup::arm`], [`Setup::load`]): the
//! guns of a ladder and of a desk are not made when the match starts. A round is named by its
//! gun and its ammunition's kind ([`Fires`]), never by its rank in the gun's list, which
//! differs between the hands a gun is in. A bullet holds the ids of its gun and round and flies
//! by their rows ([`crate::bullets::Config`]).
//!
//! NOT HERE
//!
//! What a rule's own crate holds as its parameters (Research, Artifact Hunt, Catch the
//! Artifact, the Arms Race ladder, a range's desk: the host hands them to the rule), the
//! statistics' event weights, the shapes of zones and sensors and the map's collision (the
//! physics crate's), the clips and the skeleton (the animation crate's). What a world is
//! re-made of after a load is neither state nor setup: who is inside a sensor, the modifiers a
//! medicine or an artefact adds while it works (a blow's damage goes through its shooter's kit's
//! as they are when it is asked: [`Fires::Blow`]).

use core::mem::MaybeUninit;

use engine_math::Vec3;
use game_core::hit::HitKind;
use game_core::modifiers::Modifier;
use game_core::{anomaly, armour, batteries, body, breath, bullet, curve, grenade, gun, landing, medicine, pace};
use game_core::{respawn, spread, stamina, time_limit, trap, zone};

use crate::bounds::{KITS, PLACES, SLOTS};
use crate::column::{Cell, Full, Keep, Range};
use weapon_pickup::{DeskBuild, LadderGun, Recipe};

use crate::id::{Kit, Place, Slot, WeaponSlot};
use crate::objects::{self, AnomalyIx, ArtefactIx, ContainerIx, HeldIx, Kind, MAX_HELD, POCKETS, ResupplyIx};
use crate::players::head::StoredIx;
use crate::players::items::Class;
use crate::players::rest::{MAX_PARTS, PartIx};
use crate::rules::{MAX_RESPAWN_POINTS, PointIx, Team};
use crate::{fixed, group, index, row, sorted, state_row, table};

/// The kits of every place.
pub const ALL_KITS: usize = PLACES * KITS;
/// The guns of a ladder that are no kit's own (`weapon_pickup::LadderGun`: 1 to 14 of its 15) and the builds a range's
/// desk lists at most (`weapon_pickup::DeskBuild`).
pub const LADDER_GUNS: usize = LadderGun::GUNS as usize - 1;
pub const DESK_BUILDS: usize = DeskBuild::BUILDS as usize;
/// Every gun a match can have: two a kit, a ladder's, a desk's (the module's "The guns of a match").
pub const ALL_GUNS: usize = ALL_KITS * 2 + LADDER_GUNS + DESK_BUILDS;
/// The rounds a gun's list has at most (`srp_validate::world::AMMO_SLOTS`).
pub const GUN_ROUNDS: usize = srp_validate::world::AMMO_SLOTS.len();
/// What a gun can fire: the rounds of its list, and the blow with the gun itself.
pub const GUN_SHOTS: usize = GUN_ROUNDS + 1;
pub const MAX_ROUNDS: usize = ALL_GUNS * GUN_SHOTS;
/// The pockets of every kit: where a medicine, a set of grenades or a set of traps is.
pub const ALL_POCKETS: usize = ALL_KITS * POCKETS;
/// The states of every anomaly, their groups, the zones of the map and of every state, and
/// the keys of their curves: pools (the module's doc).
pub const MAX_STATES: usize = objects::MAX_ANOMALIES * 8;
pub const MAX_STATE_GROUPS: usize = MAX_STATES * 2;
pub const MAX_ZONE_MAKES: usize = MAX_STATE_GROUPS * 2;
pub const MAX_KEYS: usize = 4096;
/// The kinds of number a kit changes (`game_core::modifiers::Modifier`).
pub const MODIFIERS: usize = Modifier::ALL.len();

index! {
    /// A kit of a place.
    pub struct KitIx(u8) < ALL_KITS;
    /// A slot of a kit.
    pub struct KitSlotIx(u16) < ALL_KITS * SLOTS;
    /// A body part as a kit makes it.
    pub struct KitPartIx(u16) < ALL_KITS * MAX_PARTS;
    /// A gun of the match: a kit's own, a ladder's or a desk's ([`GunIx::of`]).
    pub struct GunIx(u8) < ALL_GUNS;
    /// What a gun fires: one of its list's rounds, or its blow ([`Setup::round_of`]).
    pub struct RoundIx(u16) < MAX_ROUNDS;
    pub struct MedicineIx(u16) < ALL_POCKETS;
    pub struct GrenadeSetIx(u16) < ALL_POCKETS;
    pub struct TrapSetIx(u16) < ALL_POCKETS;
    /// A grenade or a trap by when its place was bound: the first bound place's last object
    /// is 0. The world lists them the other way round, the newest first, so this does not
    /// change when a place is bound later.
    pub struct SeniorIx(u16) < MAX_HELD;
    /// A state of some anomaly: its rank among all anomalies' states.
    pub struct StateIx(u16) < MAX_STATES;
    /// A zone group of some state.
    pub struct StateGroupIx(u16) < MAX_STATE_GROUPS;
    /// A damage zone as its config makes it: a lone one, or one of a state's group.
    pub struct ZoneMakeIx(u16) < MAX_ZONE_MAKES;
    pub struct KeyIx(u16) < MAX_KEYS;
}

impl KitIx {
    pub const fn of(place: Place, kit: Kit) -> KitIx {
        match KitIx::new(place.index() * KITS + kit.index()) {
            Some(id) => id,
            None => panic!("a place's kit is below the kits of all places"),
        }
    }
}

impl KitSlotIx {
    pub const fn of(kit: KitIx, slot: Slot) -> KitSlotIx {
        match KitSlotIx::new(kit.index() * SLOTS + slot.index()) {
            Some(id) => id,
            None => panic!("a kit's slot is below the slots of all kits"),
        }
    }
}

impl KitPartIx {
    pub const fn of(kit: KitIx, part: PartIx) -> KitPartIx {
        match KitPartIx::new(kit.index() * MAX_PARTS + part.index()) {
            Some(id) => id,
            None => panic!("a kit's part is below the parts of all kits"),
        }
    }
}

impl GunIx {
    /// A kit's own gun.
    pub const fn of_kit(kit: KitIx, slot: WeaponSlot) -> GunIx {
        match GunIx::new(kit.index() * 2 + slot as usize) {
            Some(id) => id,
            None => panic!("a kit's weapon slot is below the guns of a match"),
        }
    }

    /// The gun a recipe names: the same id in every game, whenever it is asked. `None` for a recipe of a place or a
    /// kit a match has not.
    pub fn of(recipe: Recipe) -> Option<GunIx> {
        match recipe {
            Recipe::Kit(gun) => {
                let kit = KitIx::of(Place::of_wire(gun.place.get())?, Kit::of_wire(gun.kit.get())?);
                Some(GunIx::of_kit(kit, WeaponSlot::of_wire(gun.slot.slot())?))
            }
            Recipe::Ladder(gun) => GunIx::new(ALL_KITS * 2 + usize::from(gun.get()).checked_sub(1)?),
            Recipe::Desk(build) => GunIx::new(ALL_KITS * 2 + LADDER_GUNS + usize::from(build.get())),
        }
    }
}

/// What a gun fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fires {
    /// The blow with the gun itself (its `melee/data`, the weapon's +53Ch): its damage and the least of it go through
    /// its shooter's kit's `Modifier::MeleeDamage` when they are asked (0x2E1CFA, 0x2E1C8A), so the row holds them
    /// before it.
    Blow,
    /// A round of a kind of ammunition: its item's number in the items' dictionary (`item_entry` +0), the same in every
    /// game. Where it stands in a gun's list is no name for it: a gun in other hands has its list in another order.
    Round(u16),
}

row! {
    /// The match.
    pub struct Match[size 32, align 4] {
        /// The options' seed: what the rules' random numbers start from.
        pub seed: u32 = 0,
        /// A step's length, ms (`game_core::step`), and how far behind the newest step no
        /// input changes a world any more.
        pub tick_ms: u32 = 50,
        pub horizon_ms: u32 = 500,
        pub gravity: Vec3 = Vec3::ZERO,
        pub map: u16 = 0,
        pub level: u8 = 0,
        /// The game mode's number, as the options have it.
        pub mode: u8 = 0,
        /// The places the roster has.
        pub places: u8 = 0,
        pub spare: [u8; 3] = [0; 3],
    }

    /// The game's console settings that a match's rules compute with. A setting's word in the exe has the exe's own
    /// default until the game reads `startup.cfg`, and whatever the console sets then: it is read where the match is made,
    /// for the whole of it, and no rule has a number of its own in its place.
    pub struct Settings[size 4, align 4] {
        /// `bullet_tracer_exposition`: how many seconds of its way a bullet's trail shows.
        pub trail: f32 = 0.0,
    }

    /// A place of the roster.
    pub struct Seat[size 12, align 4] {
        /// Its side as the options name it (`game_core::statistics::Team`): any number.
        pub team: u32 = 0,
        /// The games its player has played: a newcomer's hits count otherwise.
        pub played: u32 = 0,
        /// Which of the two teams that is, if one.
        pub side: Option<Team> = None,
        /// A bit for each kit it may spawn in.
        pub usable_kits: u8 = 0,
        /// The items of its profile.
        pub items: u8 = 0,
        pub spare: u8 = 0,
    }

    /// What a kit has in a slot.
    pub struct KitItem[size 8, align 4] {
        /// What one of it weighs, kg.
        pub weight: f32 = 0.0,
        /// How many of it the kit takes into a life.
        pub allowance: u16 = 0,
        /// Which item of the place's profile; `None`: the slot is empty.
        pub item: Option<StoredIx> = None,
        pub class: Class = Class::Plain,
    }

    /// What a hit of a round does, as its gun fires it.
    pub struct Strike[size 20, align 4] {
        /// The most its damage is (`weapon::damage` 0x2E1CF0): the gun's `bullet_damage` times the round's `k_damage`;
        /// of a blow the `k_damage` alone.
        pub damage: f32 = 0.0,
        /// The least its damage falls to (`weapon::min_damage` 0x2E1C80): the gun's `min_damage_amount` times its
        /// `bullet_damage` times the round's `k_min_damage_amount` times its `k_damage`; of a blow the round's two.
        pub least: f32 = 0.0,
        /// What a wall's armour is divided by for it (patches 317 and 342: 1 + the gun's share + the round's); 1 with
        /// neither.
        pub walls: f32 = 1.0,
        /// What it pushes a lying battery with (`ammo_data` +14h).
        pub mass: f32 = 0.0,
        /// Its material's number among the match's (`ammo_data` +46h); 0FFFFh is the match's default.
        pub material: u16 = u16::MAX,
        /// `ammo_data` +4Ch: ranged for every round, blunt for a blow.
        pub kind: HitKind = HitKind::Ranged,
        /// Whether its bullets have a tracer (`ammo_data` +48h).
        pub traced: bool = false,
    }

    /// A round as a gun loads it, beside its flight.
    pub struct Load[size 12, align 4] {
        pub muzzle_speed: f32 = 0.0,
        pub pellet_spread: f32 = 0.0,
        pub pellets: u8 = 1,
        pub material: u8 = 0,
        pub spare: [u8; 2] = [0; 2],
    }

    /// Whose a grenade or a trap is.
    pub struct Owned[size 4, align 1] {
        pub place: Place = Place::FIRST,
        pub kit: Kit = Kit::FIRST,
        pub slot: Slot = Slot::FIRST,
        /// Which of its set.
        pub unit: u8 = 0,
    }

    /// A set of grenades.
    pub struct GrenadeSet[size 32, align 4] {
        pub blast: grenade::Power = NO_BLAST,
        pub throw_power: f32 = 0.0,
        pub fuse_ms: u32 = 0,
        /// How near a body sets one off, when a touch does.
        pub touch_within: f32 = 0.0,
    }

    /// A set of traps.
    pub struct TrapSet[size 48, align 4] {
        pub blast: grenade::Power = NO_BLAST,
        pub lives: trap::Lives = trap::Lives { armed: 0, fired: 0, disarmed: 0 },
        pub needs: trap::Needs = trap::Needs { up: 0.0, puts: false, sticks: false },
        pub defuse_ms: u32 = 0,
        pub delay_ms: u32 = 0,
    }

    /// How much a damage zone hurts.
    pub struct ZoneDamage[size 12, align 4] {
        pub damage: f32 = 0.0,
        pub pierce: f32 = 0.0,
        pub kind: HitKind = HitKind::Ranged,
        pub spare: [u8; 3] = [0; 3],
    }

    /// What stirs an anomaly: the most energy it holds, what it loses a second and what each
    /// deed in its zones gives (a search, a walk, a run, a sprint, a jump, a shot, a hit:
    /// `game_core::anomaly::Deed`).
    pub struct Energy[size 36, align 4] {
        pub most: f32 = 0.0,
        pub loses: f32 = 0.0,
        pub by: [f32; 7] = [0.0; 7],
    }

    /// How long a state lasts and when it may be left, s.
    pub struct Lasts[size 8, align 4] {
        pub lasts: u32 = 0,
        pub leaves: u32 = 0,
    }

    pub struct ContainerMake[size 8, align 4] {
        pub search_ms: u32 = 0,
        pub cooldown_ms: u32 = 0,
    }

    /// An artefact as an item.
    pub struct ArtefactItem[size 12, align 4] {
        pub cooldown_ms: u32 = 0,
        pub spawn_ms: u32 = 0,
        /// The uses a grown one has.
        pub uses: u16 = 0,
        pub kind: Kind = Kind::Lifebone,
        pub spare: u8 = 0,
    }

    pub struct ResupplyMake[size 8, align 4] {
        pub takes_ms: u32 = 0,
        /// `None`: it serves both teams.
        pub team: Option<Team> = None,
        pub spare: [u8; 3] = [0; 3],
    }

    /// A respawn point beside where it is.
    pub struct PointMake[size 16, align 4] {
        pub yaw: f32 = 0.0,
        pub priority: u32 = 0,
        pub protection_ms: u32 = 0,
        /// Which of the rule's three groups.
        pub group: u8 = 0,
        pub spare: [u8; 3] = [0; 3],
    }

    /// The rules' own numbers.
    pub struct Rules[size 44, align 4] {
        pub limits: time_limit::Limits = time_limit::Limits { wait: 0, countdown: 0, play: 0, places: 0, share: 0.0 },
        /// How long a dead player waits, ms, and what the wait is scaled by.
        pub respawn_ms: u32 = 0,
        pub respawn_scale: f32 = 0.0,
        /// How often a battery appears (mode 3).
        pub pace: batteries::Pace = batteries::Pace { every: 0, variation: 0 },
        pub tickets: u16 = 0,
        /// Whose each of the two containers is.
        pub container_teams: [Option<Team>; 2] = [None; 2],
        pub spare: [u8; 4] = [0; 4],
    }
}

const NO_BLAST: grenade::Power = grenade::Power {
    radius: 0.0,
    least: 0.0,
    most: 0.0,
    tires: 0.0,
    stops: 0.0,
};
const NO_HELD: spread::Held = spread::Held { hip: 0.0, aimed: 0.0 };
const NO_POSTURES: spread::Postures = spread::Postures {
    idle: NO_HELD,
    walk: NO_HELD,
    run: 0.0,
    jump: 0.0,
    crouch: NO_HELD,
    crouch_walk: NO_HELD,
};

state_row! {
    Option<Strike>[size 20, align 4] = None;
    Fires[size 4, align 2] = Fires::Blow;
    time_limit::Limits[size 20, align 4] = time_limit::Limits { wait: 0, countdown: 0, play: 0, places: 0, share: 0.0 };
    batteries::Pace[size 8, align 4] = batteries::Pace { every: 0, variation: 0 };
    grenade::Power[size 20, align 4] = NO_BLAST;
    trap::Lives[size 12, align 4] = trap::Lives { armed: 0, fired: 0, disarmed: 0 };
    trap::Needs[size 8, align 4] = trap::Needs { up: 0.0, puts: false, sticks: false };
    HitKind[size 1, align 1] = HitKind::Ranged;
    body::Regeneration[size 12, align 4] = body::Regeneration { speed: 0.0, delay: 0, limit: 0.0 };
    armour::Strength[size 40, align 4] = armour::Strength { most: 0.0, regeneration: 0.0, armour: [0.0; 8] };
    Option<gun::Make>[size 8, align 1] = None;
    spread::Gun[size 32, align 4] = spread::Gun {
        base_dispersion: 0.0,
        one_shoot_dispersion_amount: 0.0,
        reload_dispersion_amount: 0.0,
        speed_of_aiming: 0.0,
        growth_speed: 0.0,
        max_dispersion: 0.0,
        from_the_hip_multiplier: 0.0,
        aim_multiplier: 0.0,
    };
    breath::Gun[size 12, align 4] =
        breath::Gun { base_horizontal_amplitude: 0.0, base_vertical_amplitude: 0.0, base_period: 0.0 };
    bullet::Barrel[size 16, align 4] = bullet::Barrel::BLOW;
    bullet::Round[size 40, align 4] = bullet::Round {
        drag: 0.0,
        pierce: 0.0,
        least_pierce: 0.0,
        scatter: 0.0,
        ricochet: bullet::Ricochet { angle: 0.0, chance: 0.0, scatter: 0.0 },
        reach: 0.0,
        falls_from: 0.0,
        falls_to: 0.0,
    };
    medicine::Times[size 12, align 4] = medicine::Times { delay: 0, activity: 0, activity_share: 0.0 };
    stamina::Settings[size 40, align 4] = stamina::Settings {
        max_value: 0.0,
        sprint_spending_speed: 0.0,
        regeneration_speed: 0.0,
        amount_to_jump: 0.0,
        start_low_stamina_value: 0.0,
        stop_low_stamina_value: 0.0,
        min_carried_weight: 0.0,
        max_carried_weight: 0.0,
        max_carried_weight_movement_speed_modifier: 0.0,
        max_carried_weight_spending_speed_modifier: 0.0,
    };
    pace::Speeds[size 104, align 4] = pace::Speeds { wanted: pace::Shares([0.0; 13]), least: pace::Shares([0.0; 13]) };
    landing::Falls[size 12, align 4] = landing::Falls { harmless: 0.0, fatal: 0.0, damage: 0.0 };
    breath::Lungs[size 36, align 4] = breath::Lungs {
        max_breath_holding_time: 0.0,
        base_time_to_hold_breath: 0.0,
        time_to_speed_up_after_breath_holding: 0.0,
        penalty_for_shortbreathing: 0.0,
        time_to_get_penalty_for_shortbreathing: 0.0,
        time_to_recover_after_shortbreathing: 0.0,
        dispersion_to_amplitude_ratio: 0.0,
        dispersion_to_speed_ratio: 0.0,
        dispersion_to_time_to_hold_breath_ratio: 0.0,
    };
    spread::Character[size 52, align 4] = spread::Character {
        spread: NO_POSTURES,
        low_stamina: 0.0,
        injury_penalty_for_double_handed: 0.0,
        injury_penalty_for_one_handed: 0.0,
    };
    spread::Influence[size 44, align 4] = spread::Influence { skill: NO_POSTURES, low_stamina: 0.0 };
    zone::Hurts[size 8, align 4] = zone::Hurts::Always { in_ms: 0 };
    curve::Key[size 20, align 4] = curve::Key { x: 0.0, value: 0.0, comes: 0.0, leaves: 0.0, bends: false };
    anomaly::Wants[size 8, align 4] =
        anomaly::Wants { enabled: false, stirred: anomaly::Stirred { by_zone: false, by_shot: false }, energy: 0 };
    anomaly::Turns[size 12, align 4] = anomaly::Turns::Together;
    Option<anomaly::Growth>[size 20, align 4] = None;
    respawn::Point[size 20, align 4] = respawn::Point { at: Vec3::ZERO, ally_radius: 0.0, enemy_radius: 0.0 };
}

fixed! {
    /// The roster.
    pub struct Roster[Place; PLACES] {
        hot seat: Seat,
    }

    /// Every place's kits.
    pub struct Kits[KitIx; ALL_KITS] {
        /// The kit's sum of each kind of modifier, by `Modifier`'s number.
        hot modifiers: [f32; MODIFIERS],
    }

    pub struct KitSlots[KitSlotIx; ALL_KITS * SLOTS] {
        cold item: KitItem,
    }

    /// A body's parts as each kit makes them.
    pub struct KitParts[KitPartIx; ALL_KITS * MAX_PARTS] {
        hot regeneration: body::Regeneration,
        hot strength: armour::Strength,
    }

    /// The guns of the match; `None`: not met yet, or no gun (a kit's empty weapon slot).
    pub struct Guns[GunIx; ALL_GUNS] {
        hot make: Option<gun::Make>,
        hot spread: spread::Gun,
        hot sway: breath::Gun,
        cold barrel: bullet::Barrel,
    }

    /// What every gun fires: [`GUN_SHOTS`] rows a gun, one for each kind of ammunition it was met with (in the order
    /// this game met them: a row's place is this game's own, and no part of a world's bytes) and the last for its blow.
    pub struct Rounds[RoundIx; MAX_ROUNDS] {
        /// Its flight: the round's own numbers times its gun's barrel's (`game_core::bullet::Round::from`).
        hot round: bullet::Round,
        /// `None`: the row is free.
        hot strike: Option<Strike>,
        /// Which of what its gun fires the row is of.
        cold fires: Fires,
        cold load: Load,
    }
}

/// A round as the host reads it of a gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundMake {
    pub fires: Fires,
    pub round: bullet::Round,
    pub strike: Strike,
}

table! {
    /// Whose each grenade and trap is, the first bound place's last object first.
    pub struct HeldOwners[SeniorIx; MAX_HELD] of HeldOwner with nothing {
        cold owner: Owned,
    }

    /// How each damage zone hurts: the map's lone zones in their order, then every anomaly's
    /// every state's, group by group.
    pub struct ZoneMakes[ZoneMakeIx; MAX_ZONE_MAKES] of ZoneMake with nothing {
        hot hurts: zone::Hurts,
        hot damage: ZoneDamage,
        /// How much of it by how far out of its middle one is, and by how fast one goes.
        cold by_place: Range<KeyIx>,
        cold by_speed: Range<KeyIx>,
    }

    /// The keys of the zones' curves, curve by curve.
    pub struct Keys[KeyIx; MAX_KEYS] of CurveKey with nothing {
        cold key: curve::Key,
    }

    /// The map's anomalies, as the state has them ([`objects::Anomalies`]).
    pub struct AnomalyMakes[AnomalyIx; objects::MAX_ANOMALIES] of AnomalyMake with nothing {
        hot energy: Energy,
        /// Every state it can be in, in the order it asks them (by `state_prio`): the state's
        /// `Current::index` is a rank in here.
        hot states: Range<StateIx>,
        /// `None`: it grows no artefacts.
        cold growth: Option<anomaly::Growth>,
    }

    pub struct States[StateIx; MAX_STATES] of StateMake with nothing {
        hot wants: anomaly::Wants,
        hot lasts: Lasts,
        hot groups: Range<StateGroupIx>,
    }

    pub struct StateGroups[StateGroupIx; MAX_STATE_GROUPS] of StateGroup with nothing {
        hot turns: anomaly::Turns,
        hot zones: Range<ZoneMakeIx>,
    }

    /// The containers, as the state has them ([`objects::Containers`]).
    pub struct ContainerMakes[ContainerIx; objects::MAX_CONTAINERS] of ContainerOf with set {
        cold make: ContainerMake,
    }

    /// The artefacts as items, as the state has them ([`objects::Artefacts`]).
    pub struct ArtefactItems[ArtefactIx; objects::MAX_ARTEFACTS] of ArtefactOf with set {
        cold item: ArtefactItem,
    }

    pub struct ResupplyMakes[ResupplyIx; objects::MAX_RESUPPLY_ZONES] of ResupplyOf with set {
        cold make: ResupplyMake,
    }

    /// The map's respawn points, as the state has them ([`crate::rules::RespawnPoints`]).
    pub struct RespawnPointMakes[PointIx; MAX_RESPAWN_POINTS] of PointOf with set {
        hot point: respawn::Point,
        cold make: PointMake,
    }
}

sorted! {
    /// The medicines of the kits, by the slot each is in.
    pub struct Medicines[MedicineIx; ALL_POCKETS] of MedicineMake by slot: KitSlotIx {
        cold times: medicine::Times,
        /// The influences it has: what a use applies one amount for each of.
        cold influences: u8,
    }

    /// The sets of grenades of the kits, by slot.
    pub struct GrenadeSets[GrenadeSetIx; ALL_POCKETS] of GrenadeSetMake by slot: KitSlotIx {
        cold set: GrenadeSet,
    }

    /// The sets of traps of the kits, by slot.
    pub struct TrapSets[TrapSetIx; ALL_POCKETS] of TrapSetMake by slot: KitSlotIx {
        cold set: TrapSet,
    }
}

group! {
    /// What a match is made of that no world holds (the module's doc).
    pub struct Setup {
        pub game: Cell<Match> = Cell::EMPTY,
        pub settings: Cell<Settings> = Cell::EMPTY,
        pub rules: Cell<Rules> = Cell::EMPTY,
        pub roster: Roster = Roster::EMPTY,
        pub kits: Kits = Kits::EMPTY,
        pub kit_slots: KitSlots = KitSlots::EMPTY,
        pub kit_parts: KitParts = KitParts::EMPTY,
        pub guns: Guns = Guns::EMPTY,
        pub rounds: Rounds = Rounds::EMPTY,
        pub medicines: Medicines = Medicines::EMPTY,
        pub grenade_sets: GrenadeSets = GrenadeSets::EMPTY,
        pub trap_sets: TrapSets = TrapSets::EMPTY,
        pub held: HeldOwners = HeldOwners::EMPTY,
        pub stamina: Cell<stamina::Settings> = Cell::EMPTY,
        pub speeds: Cell<pace::Speeds> = Cell::EMPTY,
        pub falls: Cell<landing::Falls> = Cell::EMPTY,
        pub lungs: Cell<breath::Lungs> = Cell::EMPTY,
        pub aim: Cell<spread::Character> = Cell::EMPTY,
        pub skill: Cell<spread::Influence> = Cell::EMPTY,
        /// The first of `zones` are the map's lone zones, in the state's order: so many.
        pub lone_zones: Cell<u16> = Cell::EMPTY,
        pub zones: ZoneMakes = ZoneMakes::EMPTY,
        pub keys: Keys = Keys::EMPTY,
        pub anomalies: AnomalyMakes = AnomalyMakes::EMPTY,
        pub states: States = States::EMPTY,
        pub groups: StateGroups = StateGroups::EMPTY,
        pub containers: ContainerMakes = ContainerMakes::EMPTY,
        pub artefacts: ArtefactItems = ArtefactItems::EMPTY,
        pub resupply_zones: ResupplyMakes = ResupplyMakes::EMPTY,
        pub respawn_points: RespawnPointMakes = RespawnPointMakes::EMPTY,
    }
}

const _: () = assert!(!core::mem::needs_drop::<Setup>());

impl Setup {
    /// The bytes of a setup's room: every column at its bound.
    pub const BYTES: usize = size_of::<Setup>();

    /// Makes `room` an empty setup, where it lies: every row written in place, as a world is ([`crate::World::place`]).
    /// The caller's memory, once: nothing here allocates, and no setup is held in the program to copy from.
    pub fn place(room: &mut MaybeUninit<Setup>) -> &mut Setup {
        <Setup as Keep>::place(room);
        // SAFETY: written just above, every field of it.
        unsafe { room.assume_init_mut() }
    }

    /// Makes this the empty setup again: a match is over, and the next one fills it anew.
    pub fn clear(&mut self) {
        self.empty();
    }

    /// Each column of a setup: its table, its row's size and alignment, its bound.
    pub fn columns(to: &mut dyn FnMut(crate::column::ColumnInfo)) {
        <Setup as Keep>::describe(to);
    }

    /// Binds a place: `owners` are its kits' grenades and traps in the order the world lists
    /// them, which come to the list's front ([`objects::State::bind`], with the same count).
    /// At the match's start for each place, the first bound first; and for a late joiner.
    pub fn bind(&mut self, owners: &[Owned]) -> Result<(), Full> {
        if owners.len() > self.held.room() {
            return Err(Full {
                table: "HeldOwners",
                capacity: MAX_HELD,
            });
        }
        for owner in owners.iter().rev() {
            self.held.put_in(usize::MAX, HeldOwner { owner: *owner })?;
        }
        Ok(())
    }

    /// Whose the held object `held` is, in a world that lists `listed` of them (the state's
    /// `held.len()`): a world kept before a late joiner was bound lists fewer, and names its
    /// objects by other ranks than a later one, but the same object is found.
    pub fn owner_of(&self, held: HeldIx, listed: usize) -> Option<Owned> {
        let senior = self.held.id(listed.checked_sub(1)?.checked_sub(held.index())?)?;
        Some(self.held.owner[senior])
    }

    /// Whether the gun's row was written.
    pub fn has_gun(&self, gun: GunIx) -> bool {
        self.guns.make[gun].is_some()
    }

    /// Gives a gun its row, once a match: what it is, and its barrel.
    ///
    /// The gun in the hands' lane adds here what it reads of a gun (`guns.spread`, `guns.sway`).
    pub fn arm(&mut self, gun: GunIx, make: gun::Make, barrel: bullet::Barrel) {
        self.guns.make[gun] = Some(make);
        self.guns.barrel[gun] = barrel;
    }

    /// The rows of what a gun fires.
    fn shots(gun: GunIx) -> impl DoubleEndedIterator<Item = RoundIx> {
        (0..GUN_SHOTS).filter_map(move |shot| RoundIx::new(gun.index() * GUN_SHOTS + shot))
    }

    /// The written row of what `gun` fires as `fires`, if it has one.
    pub fn round_of(&self, gun: GunIx, fires: Fires) -> Option<RoundIx> {
        Self::shots(gun).find(|round| self.rounds.strike[*round].is_some() && self.rounds.fires[*round] == fires)
    }

    /// Gives a round of a gun whose row is written its own, once a match: where a gun of that name first fires that kind,
    /// or a bullet of it is first read of another game's world. A blow's is the gun's last row; a kind of ammunition
    /// takes the first free of the others, and a gun met with more kinds than a list holds ([`GUN_ROUNDS`]) is refused.
    ///
    /// The gun in the hands' lane adds here what it reads of a round (`rounds.load`).
    pub fn load(&mut self, gun: GunIx, shot: RoundMake) -> Result<RoundIx, Full> {
        if let Some(round) = self.round_of(gun, shot.fires) {
            return Ok(round);
        }
        let mut rows = Self::shots(gun);
        let free = match shot.fires {
            Fires::Blow => rows.next_back(),
            Fires::Round(_) => rows.take(GUN_ROUNDS).find(|round| self.rounds.strike[*round].is_none()),
        };
        let round = free.ok_or(Full { table: "the kinds of ammunition of a gun", capacity: GUN_ROUNDS })?;
        self.rounds.round[round] = shot.round;
        self.rounds.strike[round] = Some(shot.strike);
        self.rounds.fires[round] = shot.fires;
        Ok(round)
    }

    /// What a bullet of this round flies by: its flight, and what a hit of it does. `None` for a row that was not
    /// written.
    pub fn fired(&self, round: RoundIx) -> Option<RoundMake> {
        let strike = self.rounds.strike[round]?;
        Some(RoundMake { fires: self.rounds.fires[round], round: self.rounds.round[round], strike })
    }

    pub fn add_medicine(&mut self, medicine: MedicineMake) -> Result<MedicineIx, Full> {
        self.medicines.put(medicine)
    }

    pub fn add_grenade_set(&mut self, slot: KitSlotIx, set: GrenadeSet) -> Result<GrenadeSetIx, Full> {
        self.grenade_sets.put(GrenadeSetMake { slot, set })
    }

    pub fn add_trap_set(&mut self, slot: KitSlotIx, set: TrapSet) -> Result<TrapSetIx, Full> {
        self.trap_sets.put(TrapSetMake { slot, set })
    }

    /// The keys of one curve, behind those before.
    pub fn add_curve(&mut self, keys: &[curve::Key]) -> Result<Range<KeyIx>, Full> {
        if keys.len() > self.keys.room() {
            return Err(Full {
                table: "Keys",
                capacity: MAX_KEYS,
            });
        }
        let first = self.keys.len();
        for key in keys {
            self.keys.put_in(usize::MAX, CurveKey { key: *key })?;
        }
        Ok(Range::new(first, keys.len()).unwrap_or(Range::NONE))
    }

    /// One of the map's lone damage zones, in the state's order. Before the first anomaly:
    /// the lone zones are the first of `zones`.
    pub fn add_lone_zone(&mut self, zone: ZoneMake) -> Result<ZoneMakeIx, Full> {
        if !self.anomalies.is_empty() {
            return Err(Full {
                table: "the lone zones, which stand before the anomalies'",
                capacity: 0,
            });
        }
        let id = self.zones.put_in(usize::MAX, zone)?;
        *self.lone_zones.get_mut() += 1;
        Ok(id)
    }

    /// One of the map's anomalies, in the state's order, with no state yet.
    pub fn add_anomaly(&mut self, energy: Energy, growth: Option<anomaly::Growth>) -> Result<AnomalyIx, Full> {
        let states = Range::new(self.states.len(), 0).unwrap_or(Range::NONE);
        self.anomalies
            .put_in(usize::MAX, AnomalyMake { energy, states, growth })
    }

    /// One more state of the anomaly added last, with no group yet: its states are one range.
    pub fn add_state(&mut self, wants: anomaly::Wants, lasts: Lasts) -> Result<StateIx, Full> {
        let anomaly = self.anomalies.ids().next_back().ok_or(Full {
            table: "AnomalyMakes",
            capacity: 0,
        })?;
        let groups = Range::new(self.groups.len(), 0).unwrap_or(Range::NONE);
        let id = self.states.put_in(usize::MAX, StateMake { wants, lasts, groups })?;
        let states = self.anomalies.states[anomaly];
        self.anomalies.states[anomaly] = Range::new(states.first(), states.len() + 1).unwrap_or(states);
        Ok(id)
    }

    /// One more zone group of the state added last, with no zone yet.
    pub fn add_group(&mut self, turns: anomaly::Turns) -> Result<StateGroupIx, Full> {
        let state = self.states.ids().next_back().ok_or(Full {
            table: "States",
            capacity: 0,
        })?;
        let zones = Range::new(self.zones.len(), 0).unwrap_or(Range::NONE);
        let id = self.groups.put_in(usize::MAX, StateGroup { turns, zones })?;
        let groups = self.states.groups[state];
        self.states.groups[state] = Range::new(groups.first(), groups.len() + 1).unwrap_or(groups);
        Ok(id)
    }

    /// One more zone of the group added last.
    pub fn add_zone(&mut self, zone: ZoneMake) -> Result<ZoneMakeIx, Full> {
        let group = self.groups.ids().next_back().ok_or(Full {
            table: "StateGroups",
            capacity: 0,
        })?;
        let id = self.zones.put_in(usize::MAX, zone)?;
        let zones = self.groups.zones[group];
        self.groups.zones[group] = Range::new(zones.first(), zones.len() + 1).unwrap_or(zones);
        Ok(id)
    }

    /// The config of state `index` of `anomaly`: what [`objects::Current::index`] names.
    pub fn state_of(&self, anomaly: AnomalyIx, index: u8) -> Option<StateIx> {
        self.anomalies
            .id(anomaly.index())
            .and_then(|id| self.anomalies.states[id].nth(usize::from(index)))
    }

    /// The groups a state begins with, as [`objects::State::begin_state`] takes them: each
    /// with as many zones as its config has, a group whose zones are all on kept so.
    pub fn groups_of(&self, state: StateIx) -> impl Iterator<Item = (StateGroupIx, usize, bool)> + '_ {
        let groups = self
            .states
            .id(state.index())
            .map_or(Range::NONE, |id| self.states.groups[id]);
        groups.ids().map(|id| {
            (
                id,
                self.groups.zones[id].len(),
                matches!(self.groups.turns[id], anomaly::Turns::Together),
            )
        })
    }
}

// What each of these says of a world, for its number (`crate::told`).

impl crate::told::Tells for Fires {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Fires::Blow => to.byte(0),
            Fires::Round(v0) => {
                to.byte(1);
                crate::told::Tells::tell(v0, to);
            }
        }
    }
}
