//! World context, player heads, rules and statistics. Runtime enforcement is separate.
mod artefact_wear;
pub use artefact_wear::{ArtefactWear, WearRate};
mod bullets;
mod effects;
mod frame;
pub mod freeze;
mod objects;
pub use bullets::{
    Bullet, BulletFault, Bullets, BurningPlayerWire, CharredGroundWire, FirePoolWire, FlameHistory,
    Lamps, WeaponSlot, bullets,
};
pub use effects::{
    ActivationStatus, Effect, EffectFault, Effects, PlaybackType, SerializationMode, effects,
};
pub use objects::{
    ActiveCore, AnomalyArtefacts, AnomalyState, ArtefactBase, ArtefactBases, ArtefactContainerCore,
    ArtefactContainerCores, ArtefactId, ArtefactSlot, ArtefactState, BoobyTrapCore,
    DamageZoneCore, DamageZoneCores, GameObject, GameObjectIter, GameObjects, GenericAnomalyCore,
    GrenadeCore, Kit, Motion, ObjectFault, Owner, PlacedTrap, ResupplyZoneCore, SpongeArmed, SpongeClouds, SpongeExploded,
    SpongeGas, Thrown, TrapState,
    UsableObject, User, ZoneGroup, ZoneGroups, ZoneMask,
};
pub use objects::{
    Anomaly, Artefact, ArtefactItem, Artefacts, Group, Held, Map, Objects, State, Uses, objects,
};
mod inventory;
pub use inventory::{
    Affect, AffectKind, AfterItems, SharedSpringMovement, Ammo, Body, BodyPart, Chamber, Controller, DamageModel, Gun,
    GunState, Inventory, Item, ItemBody, ItemOwner, ItemState, ItemsAndRest, Left, List,
    Measure, Mechanism, Medkit, MedkitUse, OxygenTank, PartHit, RecentHit, SlotId, Usable,
};
pub mod turn;
mod player_tail;
pub use player_tail::{
    ArtefactSlots, BatteryAnimation, BatteryMotion, BatteryState, BatteryStrike, CarriedBattery,
    Head, HitEffect,
    HitEmitter, MAX_HIT_EFFECTS, MAX_PLAYER_EFFECTS,
    InventoryHeader, PlayerState, Stamina, own_gun_id, player_head, player_tail, player_tail_kept,
};
mod weapon;
pub use weapon::{
    AmmoSwitch, AnimationWait, Breath, BreathState, Fire, HIT_BODY_PARTS, HitBodyPart, InHand, Jump,
    JumpStep, JumpType, JumpWait, MechanismState, Portable, Recoil, ReloadStep, SelectorState, Shot,
    SprintAnimation, StateData, ThrowStep,
    Transition, WeaponState,
};
mod rules;
mod statistics;
mod deaths;
mod departed;
mod weapons;
use crate::{KITS, Part, Place, Places, Reason, Refusal, mode};
pub use frame::{Block, Clips, Frame, PLAYER_STATE_CAP, Section, frame, sent_frame};
pub use rules::{
    Battery, Container, ContainerId, FreeBattery, Gather, KillsDeaths, LastSpawns, ModeRule, Phase, mission_thing_position, split_mission_thing,
    CatchTheBattery, PlaceList, Range, Research, ResearchUnit, Respawn, Rules, SpawnHistory, SpawnPoint, Tdm, Timed,
    Timelimit,
    rules,
};
pub use statistics::{
    BatteryStatus, ByPlace, Counted, EVENTS, Events, LastTaker, OwnerTeam, PlayerStatistics, Statistics, Tail,
    Winner, statistics,
};
pub use deaths::{Death, DeathCounts, Deaths, PlaceDeaths};
pub use departed::{BadNote, Departed, Kept, Notes, Stored};
pub use weapons::{Decimetres, DictId, Killing, PlaceWeapons, TICK_MS, Totals, WEAPONS, WeaponCounts, Weapons};
/// The weapons block alone: what a game writes ([`weapons::encode`]) and
/// loads after the statistics' tail.
pub mod weapon_block {
    pub use super::weapons::{Fault, MAX_BLOCK, VERSION, encode};
}
/// The deaths block alone: what a game counts in ([`deaths::Table`]) and
/// writes ([`deaths::encode`]) after the weapons block.
pub mod death_block {
    pub use super::deaths::{MAX_BLOCK, Record, Table, VERSION, encode};
}
/// The block of the places that are out alone: what a game keeps its notes
/// in ([`departed::Table`]) and writes ([`departed::encode`]) after the
/// deaths block.
pub mod departed_block {
    pub use super::departed::{MAX_BLOCK, MAX_ITEMS, Table, VERSION, encode};
}

/// Native weapon and ammo slot ordering.
pub const PLAYER_FIELDS_AT: usize = 2 + weapon_pickup::Record::BYTES;

pub const WEAPON_SLOTS: [u8; 2] = [7, 10];
pub const AMMO_SLOTS: [u8; 8] = [8, 9, 11, 12, 19, 20, 21, 22];

/// What a world is checked against: the match it is of. The server fills
/// it from its match, the game from its own objects
/// (client_world_check.md section 7).
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    /// The world's time: its timelimit rule's `m_current_time_in_ms` is
    /// this.
    pub time: u32,
    /// The roster places the world's statistics and rules are for.
    pub places: usize,
    pub game_mode: u8,
    /// Modes 2, 3 and 19: the map's `victory_items_count`.
    pub batteries: usize,
    /// The map's respawn points for the mode, when known.
    pub respawn_points: Option<usize>,
    /// Of them, the team-2 group's, when known: what a free-for-all's
    /// spawn history (exe patch 142) indexes.
    pub team_2_points: Option<usize>,
    /// By place, when known: the kits a place has player objects for and
    /// the item count of its state's head. Without them the kit bytes are
    /// checked against the table's three entries only.
    pub profiles: Option<&'a [Profile]>,
    /// The size of the inventory's artefacts table
    /// (`[[inventory+0x108]+0x18940]`), which a player state's artefact-slot
    /// ids index with no null check (0x2FE655). The game fills it from its
    /// live world; the server leaves it `None`, and the game's own check
    /// (which has the table) bounds it then, like the effects section's
    /// emitter index. The active-objects and carried-item bytes need no such
    /// field: their table is a fixed 255 entries and the reader null-checks
    /// each slot, so no u8 is outside it; whose object an id names is held
    /// with the kits (the player-tail checker, "What a state's fields say of
    /// one another").
    pub artefacts: Option<usize>,
    /// The objects of the world's game-objects section, in its order, when
    /// known: the places' grenades and traps, then the map's objects. Without
    /// it the section is not checked (a guessed match).
    pub objects: Option<&'a Objects<'a>>,
    /// The match's kits as the game makes their objects, when known: with
    /// it a player's state is read to its exact end ([`Inventory`]);
    /// without it the walk stops at the inventory header.
    pub inventory: Option<&'a Inventory<'a>>,
    /// The items dictionary's dict ids, rising, when known: what a weapon
    /// counted in the statistics (exe patch 165) is one of. A game counts
    /// under its own items' ids and reads them nowhere: it leaves it `None`.
    pub dict_ids: Option<&'a [u16]>,
    /// Mode 13: the map's Artifact Hunt parameters, which its rule's bytes
    /// are read with (the game: its rule's own; the server: the mode
    /// config's, `Params::parse`). A world of mode 13 without them is
    /// refused: its rule cannot be read.
    pub artefact_hunt: Option<&'a artefact_hunt_rule::Params>,
    /// Mode 19: the map's Catch the Artifact limits (its goal and its
    /// artefacts), which its rule's bytes are read with, as the game's own
    /// reader reads them (the game: its rule's own; the server: the mode
    /// config's). A world of mode 19 without them is refused.
    pub catch_the_battery: Option<catch_battery_rule::Limits>,
    /// What the match is beyond its mode, as srp's options say.
    pub kind: WorldBeyond<'a>,
    /// The clip pairs the match's games registered, when known: every clip
    /// id of the players' trees is an index into them, below their count. The server's, from the game data
    /// and the match's kits (`survarium::v026g::animation_registry`). The
    /// game leaves it `None` and bounds the ids by its own registry
    /// ([`Frame::clips_within`]) once the guns its world names are
    /// registered (patch 87, after patch 279's ladder guns).
    pub clips: Option<Clips>,
}

/// What a match is beyond its mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldBeyond<'a> {
    /// A match of its mode and nothing else.
    Plain,
    /// A shooting range (options tag 13, `shooting-range-desk.md`): its rules carry the weapon desk
    /// ([`range_desk::State`]) after the respawn rule, and a player's record may name a desk build.
    Range,
    /// A mission (options tag [`mission_rule::TAG`]), the kind of every match of mode
    /// [`crate::mode::MISSION`] and of no other: its mode's rule is the mission's own
    /// ([`mission_rule::State`]), whose lives name rows of these tables.
    Mission(&'a mission_rule::Tables),
}

impl WorldBeyond<'_> {
    /// Whether the match has the range's weapon desk.
    pub fn has_desk(self) -> bool {
        match self {
            WorldBeyond::Range => true,
            WorldBeyond::Plain | WorldBeyond::Mission(_) => false,
        }
    }

    /// The traps in the world's list of objects that no place brought, behind the places' things and
    /// before the map's.
    pub fn own_traps(self) -> usize {
        match self {
            WorldBeyond::Plain | WorldBeyond::Range => 0,
            WorldBeyond::Mission(_) => usize::from(mission_rule::TRAPS),
        }
    }

    /// The bytes of srp's own state after the respawn rule.
    pub fn state_bytes(self) -> usize {
        match self {
            WorldBeyond::Plain => 0,
            WorldBeyond::Range => range_desk::State::BYTES,
            WorldBeyond::Mission(tables) => tables.layout().bytes(),
        }
    }
}

/// What a world's player block is checked against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// Bit k: kit k has a player object, which the game makes for the kits
    /// the match sent as usable (`KIT_USABLE`, 0x321820).
    pub usable_kits: u8,
    /// M, the items of the place's profile: the head has a u32 for each.
    pub items: usize,
    /// By kit, its two weapon slots ([`WEAPON_SLOTS`]): what a bullet of
    /// the place fired from that slot may name.
    pub weapons: [[Weapon; 2]; KITS],
}

/// What a kit has in a weapon slot, as the game's inventory has it
/// (`inventory_cook::on_subresources_loaded` 0x2C75B0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weapon {
    /// The slot holds an item: the kit's slot has an item index (0xFFFF is
    /// none; the count is not looked at, 0x2C762E..0x2C7639).
    pub present: bool,
    /// The length of its ammo list: the kit's ammo slots ([`AMMO_SLOTS`])
    /// that hold an item (an index and a count over 0, 0x2C7739..0x2C77BA)
    /// compatible with the weapon (`items_compatibility`, either order,
    /// 0x2C78ED..0x2C7921), in slot order. At most 8.
    pub ammo: u8,
    /// Bit i: the ammo of list entry i has `buck_shot` over 1; bit `ammo`:
    /// the weapon's own `melee` params do (a bullet whose ammo index is the
    /// list's length is a melee hit, 0x2E2750).
    pub buckshot: u16,
}

impl Weapon {
    /// Whether a bullet of ammo index `ammo` has its pellet byte.
    pub fn buckshot(&self, ammo: u8) -> bool {
        self.buckshot.checked_shr(u32::from(ammo)).unwrap_or(0) & 1 != 0
    }
}

impl Profile {
    /// Whether `kit` is a kit of the place with a player object.
    pub fn usable(&self, kit: u8) -> bool {
        usize::from(kit) < KITS
            && self.usable_kits.checked_shr(u32::from(kit)).unwrap_or(0) & 1 != 0
    }
}

/// The battery records the statistics and the gather rule hold: the
/// map's batteries in modes 2 and 3, none in Team Deathmatch or Research.
fn battery_records(context: &Context) -> usize {
    if mode::WITH_BATTERIES.contains(&context.game_mode) {
        context.batteries
    } else {
        0
    }
}

/// The batteries the registry of active objects has (a player may carry
/// one): the map's in modes 2, 3 and 19.
fn registry_batteries(context: &Context) -> usize {
    if mode::CARRIED_BATTERIES.contains(&context.game_mode) {
        context.batteries
    } else {
        0
    }
}

/// The physics section is empty. The world's physics object has two
/// virtuals for it: slot +0x40, which `game_world_core::serialize`
/// 0x2D2570 calls with the section's writer (0x2D26C7..0x2D26D9), and slot
/// +0x44, which world apply 0x2D2770 calls with its reader
/// (0x2D2BEE..0x2D2C18), both on `[core+0x18FA4]` (set by the core's
/// constructor 0x2CFE90 from an argument, 0x2D00AC). In the vtable of
/// `vostok::physics::bullet_physics_world` (0x9E2EBC, written by its
/// constructor 0x74950), the only physics world 0.26g has, they sit
/// between `move` and `ray_test` and are `ret 4` (0x75AF0) and `ret 8`
/// (0x15A4B0): the game writes nothing there and reads nothing. PROVEN for
/// the vtable; that the core's object is that class is LIKELY (the only
/// implementation of the interface). All 2319 kept worlds have 0 bytes.
/// So a game that loads a world never reads its physics bytes, and a real
/// one never writes any: any byte there is not a game's.
pub fn physics(section: &Section) -> Result<(), Refusal> {
    if section.bytes.is_empty() {
        return Ok(());
    }
    Err(Refusal::new(
        Part::Physics,
        section.at,
        Reason::PhysicsBytes {
            len: section.bytes.len(),
        },
    ))
}

/// Validate all supported semantic sections after parsing the frame once.
/// Optional context bounds checks that need a live map or player profile.
pub fn validate_frame(frame: &Frame<'_>, context: &Context<'_>) -> Result<(), Refusal> {
    clips(frame, context)?;
    for block in frame.blocks() {
        player_head(&block, context)?;
        player_tail(&block, context)?;
    }
    // [`validate_kept`] repeats these sections: a new one goes in both.
    bullets(frame, context)?;
    statistics(&frame.statistics(), context)?;
    objects(&frame.objects(), context)?;
    rules(&frame.rules(), context)?;
    desk(frame, context)?;
    bodies(frame, context)?;
    artefact_hunt(frame, context)?;
    relations(frame, context)?;
    physics(&frame.physics())?;
    effects(&frame.effects())
}

/// The players' clip ids within the match's registry, when the context has it ([`Context::clips`]).
fn clips(frame: &Frame<'_>, context: &Context<'_>) -> Result<(), Refusal> {
    context.clips.map_or(Ok(()), |clips| frame.clips_within(clips))
}

/// A shooting range's world: every desk build its players' records name is
/// one its rules list (the game's reader installs that build's gun before it
/// reads the state). The rules are read again; nothing in other matches.
pub fn desk(frame: &Frame<'_>, context: &Context<'_>) -> Result<(), Refusal> {
    if !context.kind.has_desk() {
        return Ok(());
    }
    let read = Rules::read(&frame.rules(), context)?;
    let ModeRule::Range(range) = read.mode_rule() else {
        return Err(Refusal::new(Part::Rules, frame.rules().at, Reason::NoRangeDesk));
    };
    let count = range.desk().count();
    for block in frame.blocks() {
        if player_tail::desk_builds(&block).iter().flatten().any(|build| build.get() >= count) {
            return Err(Refusal::new(Part::Player(block.place), block.at.saturating_add(2), Reason::PickupRecord));
        }
    }
    Ok(())
}

/// A mission's world: every body in the match has a life. In the match with nobody there it would stop
/// each game that loads the world, so no game lets one in without (exe patch 600). The rules are read
/// again; nothing in other matches.
pub fn bodies(frame: &Frame<'_>, context: &Context<'_>) -> Result<(), Refusal> {
    let WorldBeyond::Mission(tables) = context.kind else { return Ok(()) };
    let read = Rules::read(&frame.rules(), context)?;
    let ModeRule::Mission(rule, _) = read.mode_rule() else {
        return Err(Refusal::new(Part::Rules, frame.rules().at, Reason::NoMissionRule));
    };
    for block in frame.blocks() {
        let body = mission_rule::Place::new(block.place).filter(|&place| tables.bodies().contains(place));
        if body.is_some_and(|place| rule.life(place).is_none()) {
            return Err(Refusal::new(Part::Player(block.place), block.at, Reason::MissionBody { place: usize::from(block.place) }));
        }
    }
    Ok(())
}

/// [`objects::armed_own_traps`] of this world. Nothing where the context has no list of objects.
pub fn own_traps_armed<'a>(frame: &Frame<'a>, context: &Context<'a>, own: usize) -> impl Iterator<Item = bool> + use<'a> {
    let section = frame.objects();
    context.objects.into_iter().flat_map(move |list| objects::armed_own_traps(&section, list, own))
}

/// What is wrong with the notes of the places that are out (exe patch 425),
/// the first found; `None`: nothing, or no notes. Beside a block that does
/// not read: a place with a note has no state in the world (a game notes it
/// where it takes the place out and forgets it where it puts the place in),
/// and the note's kit and items are the place's profile's, where the context
/// has it.
///
/// It is no check of a world: none is refused for a note
/// (`departed.rs` says why), and neither [`validate_frame`]
/// nor [`validate_kept`] asks it. The match server logs it.
pub fn bad_note(frame: &Frame<'_>, context: &Context<'_>) -> Option<BadNote> {
    let read = statistics::Statistics::read(&frame.statistics(), context.places, battery_records(context)).ok()?;
    let departed = match read.departed() {
        Notes::None => return None,
        Notes::Unread(fault) => return Some(BadNote::Unread(fault)),
        Notes::Read(departed) => departed,
    };
    departed.places().find_map(|(place, kept)| {
        if frame.has_block(place.get()) {
            return Some(BadNote::InTheWorld(place));
        }
        let profile = context.profiles?.get(place.index())?;
        if !profile.usable(kept.kit().get()) {
            return Some(BadNote::Kit(place));
        }
        (profile.items != kept.stored().items().len()).then_some(BadNote::Items(place))
    })
}

/// Mode 13: the statistics' standing is the rule's
/// ([`rules::artefact_hunt_standing`]). The two sections are each read
/// again (the checks before took them whole); nothing in other modes.
pub fn artefact_hunt(frame: &Frame<'_>, context: &Context<'_>) -> Result<(), Refusal> {
    if context.game_mode != mode::ARTEFACT_HUNT {
        return Ok(());
    }
    let section = frame.statistics();
    let tail = statistics::Statistics::read(&section, context.places, battery_records(context))?.tail();
    let read = Rules::read(&frame.rules(), context)?;
    match read.mode_rule() {
        ModeRule::ArtefactHunt(rule) if !rules::artefact_hunt_standing(rule, &tail) => Err(
            Refusal::new(Part::Statistics, section.at, Reason::ArtefactHuntStanding),
        ),
        _ => Ok(()),
    }
}

/// What the sections say of one another, with the match's kits (each section
/// has passed its own check): a game writes them from one world, so they
/// agree, and the readers after the load rely on it. Counted over 27,034
/// recorded worlds (2026-11-29), every one of which holds both:
///
/// - **a battery is carried by one player or by none.** The gather rule
///   writes nothing of a battery a player has (0x313D84) and that player's
///   state has it as `m_carried_item`, by its id of the registry of active
///   objects (120 + its number): the rule's reader and the state's each make
///   the one battery object theirs (0x301660), so a battery the rule has
///   lying or in a container and a state has carried, or two states have, is
///   one object in two places, and one the rule has carried with no carrier
///   is in none.
/// - **a player uses one object, and its state says so.** A usable object's
///   users are its link nodes, one in each player (`usable_object::
///   post_deserialize_resolve` 0x2F8510 puts the node of every place it
///   names into its list): a trap's, a resupply zone's and an artefact
///   container's of the game objects, a battery container's and a lying
///   battery's of the gather rule. A place named by two has its one node in
///   two lists; a game names a place once. The place may have no block or
///   no usable data: a player who leaves mid-use (`player::remove` 0x1F2870
///   clears no use link) or is put in another kit stays named until the
///   object's own tick lets him go.
pub fn relations(frame: &Frame<'_>, context: &Context<'_>) -> Result<(), Refusal> {
    let (Some(profiles), Some(_)) = (context.profiles, context.inventory) else {
        return Ok(());
    };
    let rules_at = frame.rules().at;
    let relation = |part, at, what, place: Place| {
        Err(Refusal::new(part, at, Reason::Relation { what, place: place.get() }))
    };
    let state_of = |place: Place| {
        let block = frame.blocks().find(|block| block.place == place.get())?;
        let items = profiles.get(place.index())?.items;
        Some((block, PlayerState::read(block.state, items, context.artefacts).ok()?))
    };
    // The places the usable objects name, each once.
    let mut using = Places::EMPTY;
    let mut user = |part, at, place: Place| -> Result<(), Refusal> {
        if using.contains(place) {
            return relation(part, at, "a place using two objects", place);
        }
        using = using.with(place);
        Ok(())
    };
    if let Some(list) = context.objects {
        for object in GameObjects::read(&frame.objects(), list)?.objects() {
            match object {
                GameObject::BoobyTrap(BoobyTrapCore::Armed { usable, .. }) => {
                    for each in usable.users() {
                        user(Part::Objects, each.at(), each.place())?;
                    }
                }
                GameObject::ResupplyZone(zone) => {
                    for each in zone.usable().users() {
                        user(Part::Objects, each.at(), each.place())?;
                    }
                }
                GameObject::Anomaly(anomaly) => {
                    for container in anomaly.artefacts().into_iter().flat_map(|artefacts| artefacts.containers()) {
                        for each in container.usable().users() {
                            user(Part::Objects, each.at(), each.place())?;
                        }
                    }
                }
                GameObject::Grenade(_) | GameObject::BoobyTrap(_) | GameObject::DamageZone(_) => {}
            }
        }
    }
    let read = Rules::read(&frame.rules(), context)?;
    // Mode 19: the artefacts are the rule's own (lying, or carried by a
    // place: checked with the rule). The gather cook's batteries are in the
    // registry and never in the world: nobody carries one.
    if let ModeRule::CatchTheBattery(_) = read.mode_rule() {
        for block in frame.blocks() {
            let Some(place) = Place::new(block.place) else {
                continue;
            };
            if state_of(place).is_some_and(|(_, state)| state.inventory().carried().is_some()) {
                return relation(Part::Player(block.place), block.at, "a battery carried in Catch the Artifact", place);
            }
        }
        return Ok(());
    }
    // Mode 20: the gather cook's batteries are one a place (registry id FIRST_BATTERY + place),
    // never in the world but in the hands of their own place on the battery rung.
    if let ModeRule::ArmsRace(race) = read.mode_rule() {
        for block in frame.blocks() {
            let Some(place) = Place::new(block.place) else {
                continue;
            };
            let Some(battery) = state_of(place).and_then(|(_, state)| state.inventory().carried()) else {
                continue;
            };
            if usize::from(battery.id()).checked_sub(player_tail::FIRST_BATTERY) != Some(place.index()) {
                return relation(Part::Player(block.place), block.at, "another place's battery carried in Arms Race", place);
            }
            let rung = crate::arms_race_rule::Place::new(block.place).map(|place| race.rule().rung(place));
            if rung != Some(crate::arms_race_rule::Rung::Battery) {
                return relation(Part::Player(block.place), block.at, "a battery carried below the battery rung", place);
            }
        }
        return Ok(());
    }
    let ModeRule::Gather(gather) = read.mode_rule() else {
        return Ok(());
    };
    for place in gather
        .containers()
        .iter()
        .flat_map(|container| container.users())
        .chain(gather.batteries().iter().flat_map(|battery| match battery {
            Battery::Free(free) => free.users(),
            Battery::Carried | Battery::InContainer(_) => &[],
        }))
    {
        user(Part::Rules, rules_at, *place)?;
    }
    // Each battery the rule has carried is in one state, and no other is in any.
    let mut carriers = [0u8; rules::MAX_BATTERIES];
    for block in frame.blocks() {
        let Some(place) = Place::new(block.place) else {
            continue;
        };
        let Some(battery) = state_of(place).and_then(|(_, state)| state.inventory().carried()) else {
            continue;
        };
        let number = usize::from(battery.id()).checked_sub(player_tail::FIRST_BATTERY);
        let carried = number.and_then(|number| {
            matches!(gather.batteries().get(number), Some(Battery::Carried)).then_some(number)
        });
        let Some(count) = carried.and_then(|number| carriers.get_mut(number)) else {
            return relation(Part::Player(block.place), block.at, "a carried battery the rule has not carried", place);
        };
        if *count != 0 {
            return relation(Part::Player(block.place), block.at, "a battery carried twice", place);
        }
        *count = 1;
    }
    let without = gather
        .batteries()
        .iter()
        .zip(carriers)
        .any(|(battery, count)| matches!(battery, Battery::Carried) && count == 0);
    if without {
        return relation(Part::Rules, rules_at, "a battery the rule has carried, in no state", Place::FIRST);
    }
    Ok(())
}

/// Parse a body and validate its supported semantic sections.
pub fn validate(body: &[u8], context: &Context<'_>) -> Result<(), Refusal> {
    validate_frame(&frame(body, context.places)?, context)
}

/// [`validate`] keeping the players' states it read ([`player_tail_kept`]):
/// `keep` is handed each place's state as the walk read it, in block order.
/// A refusal may come after some places were handed: the caller keeps them
/// only once the whole world passed. The server's (it has the profiles and
/// the kits); the game's check is [`validate`].
pub fn validate_kept<'a>(
    body: &'a [u8],
    context: &Context<'_>,
    keep: &mut dyn for<'k> FnMut(u8, &PlayerState<'a>, Option<&ItemsAndRest<'a, 'k>>),
) -> Result<(), Refusal> {
    let frame = frame(body, context.places)?;
    clips(&frame, context)?;
    for block in frame.blocks() {
        player_head(&block, context)?;
        player_tail_kept(&block, context, keep)?;
    }
    // [`validate_frame`]'s sections, repeated so that the game's path stays as it is (the exe's arena links it).
    bullets(&frame, context)?;
    statistics(&frame.statistics(), context)?;
    objects(&frame.objects(), context)?;
    rules(&frame.rules(), context)?;
    desk(&frame, context)?;
    bodies(&frame, context)?;
    physics(&frame.physics())?;
    effects(&frame.effects())
}
