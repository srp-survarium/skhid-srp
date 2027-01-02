//! The game objects of a world: the places' grenades and booby traps, then the map's damage
//! zones, resupply zones and anomalies with what they grow.
//!
//! | kind | most | rows | read by |
//! |---|---|---|---|
//! | held object (a grenade or a trap of a kit) | 1,800 | `what` 4 | the list's order: the wire alone |
//! | grenade | 1,800 | `spent` 1 | a throw (which of a set is next) |
//! | thrown grenade | 512 | `of` 2, `fuse` 8 | the grenades' step: who goes off now |
//! | grenade in the physics world | 512 | `of` 2, `body` 88 | the grenades' step, the blast |
//! | grenade's toxic cloud | 512 | `of` 2, `cloud` 16 | the poison's step |
//! | laid trap | 512 | `of` 2, `stage` 22, `placed` 76 | the traps' step |
//! | lone damage zone | 32 | `zone` 8 | the zones' step |
//! | resupply zone | 8 | `users` 21 | a use's start and end |
//! | anomaly | 64 | `charge` 8, `state` 16, `events` 2, `growth` 16 | its step reads `charge` and `state`; `growth` when an artefact is due |
//! | zone group of an anomaly's current state | 128 | `group` 12 | the anomaly's step |
//! | zone of such a group | 256 | `zone` 8 | the zones' step |
//! | artefact container | 128 | `holds` 8, `users` 21 | the anomaly's spawn (`holds`), a take (`users`) |
//! | artefact | 255 | `state` 20, `item` 12, `kind` 1 | the artefacts' step reads `state`; `item` at a take or an activation |
//! | artefact on the ground with its release known | 255 | `of` 1, `release` 20 | where it lies now |
//! | armed Sponge in the air | 255 | `of` 1, `body` 88 | the Sponges' step |
//! | exploded Sponge's cloud | 255 | `of` 1, `cloud` 8, `zone` 8, `transform` 64 | the cloud's step |
//! | Sponge's detached cloud | 256 | `at` 2, `gas` 20, `zone` 8 | the clouds' step |
//!
//! WHERE THE BOUNDS COME FROM
//!
//! The section has no count, no id and no length per object, so the format bounds none of
//! these but the artefacts: a container names its artefact by a byte with 0xFF for none, so a
//! world's artefacts are 255 at most, and a Sponge is an artefact, so as many can fly or have
//! their cloud on.
//!
//! - **Held objects, 1,800.** The game's list is intrusive (core+18914h, +18918h) and has no
//!   bound; a slot's count is a u16 cut to what its player has in store (0x2FCC5F), and a set
//!   makes one object for each of its count (0x309EC0, 0x3067A0). What bounds it is the game
//!   data and the lobby: grenades and traps go in the six pockets alone (slots 13..18,
//!   `slots_restrictions`), five to a pocket at most (`loadouts::MAX_POCKET_UNITS`), so 30 a
//!   kit, 90 a place with its three kits and 1,800 for twenty places. The recorded worlds list
//!   at most 138, 12 for one place.
//! - **What is out of its set at once, 512** (`thrown`, `flights`, `toxic`, `laid`): the game
//!   bounds it by the list alone. Each is a pool: at the list's own bound their rows would be
//!   392 KB of a world's room, for what a match has a handful of.
//! - **The map's own, decided here**: the game holds lone zones, resupply zones, anomalies,
//!   an anomaly's states, a state's groups, a group's zones and an anomaly's containers in
//!   vectors its cook sizes from the map (anomalies at the project's +1D8h, groups at a
//!   state's +1Ch, zones at a group's +14h, containers at an anomaly's +140h), with no bound
//!   but the state's index (a byte, 0xFF for none: 255 states). The bounds are two to four
//!   times the most a map of the game data has (553 map modes, 2026-12-30): 10 lone damage
//!   zones, 2 resupply zones, 29 anomalies with one zone group in a state and 10 zones in a
//!   group (28 groups and 28 zones a map), 35 containers, 240 artefacts and 40 Sponges.
//! - **A Sponge's detached clouds, 256**: a Sponge has 16 cloud zones of its own
//!   (`sponge::gas::CAPACITY`, the mask's bits), so 4,080 for 255 Sponges; each cloud is
//!   shorter than the one before (15 s, then 70 % of it), so 256 at once is every Sponge of
//!   the fullest map with six. A pool.
//!
//! A world with more of a kind is not read short: the read says which table was full.
//!
//! THE LAYOUT
//!
//! A grenade in a pocket and a trap not laid say one byte each on the wire and are most of the
//! list, so what only a thrown grenade or a laid trap has is not a column of every grenade: it is
//! a table of its own (`thrown`, `flights`, `toxic`, `laid`), each row naming its grenade or trap
//! (`of`), in rising order. Being in such a table is the state: a grenade with no row in `thrown`
//! is not thrown, a trap with none in `laid` is removed. The same holds for the few artefacts
//! that have more than their state's own fields: one on the ground whose release is known
//! (`releases`), an armed Sponge that is in the air and not in its holder's hand
//! (`sponge_flights`), an exploded Sponge whose cloud is on and not spent (`sponge_bursts`), and
//! a Sponge's detached clouds (`gases`, by Sponge and then by its cloud zone). So an artefact
//! is 33 bytes of rows, and the fullest map's 240 of them, most lying in their containers,
//! are what a keep of this part mostly copies.
//!
//! What owns several things owns a range of ids, never a pointer: an anomaly its current
//! state's groups, its containers and its artefacts, a group its zones. The tables hold them in
//! the wire's order, so each range starts where the one before ended; `encode` refuses a state
//! where they do not.
//!
//! WHAT CHANGES WHICH ROWS THERE ARE
//!
//! | what happens | operation | what holds after it |
//! |---|---|---|
//! | a place is bound (the match's start, a late joiner): its kits' grenades and traps come to the list's front | [`State::bind`] | the list's grenades rank 0.. in its order, and so its traps; every `of` of `thrown`, `flights`, `toxic` and `laid` names the grenade or trap it named |
//! | a pin is pulled; a grenade goes off or is disarmed | [`State::arm`], `thrown.take` | one fuse a grenade, by grenade; the grenade is of the list |
//! | a grenade leaves the hand, lands or goes off | [`State::fly`], `flights.take` | the same of its body |
//! | a smoke grenade's blast leaves a toxic cloud; a round starts | [`State::poison`], `toxic.take`, `toxic.take_where` | the same of its cloud |
//! | a trap is laid, or laid again; its time is over | [`State::lay`], `laid.take` | one row a trap, by trap; the trap is of the list |
//! | somebody begins and ends a use (a trap's disarming, a crate, a container) | `Users::push`, `Users::take`, `Users::clear` | the users in the order they came |
//! | an anomaly goes on to another state, or to none | [`State::begin_state`], [`State::end_state`] | every anomaly's groups and every group's zones are one range, each starting where the one before ended |
//! | the map's objects are made | [`State::add_anomaly`], `lone_zones.push`, `resupply_zones.push` | an anomaly's containers and artefacts are one range each; an artefact's id is its place in the world's list for good |
//! | an artefact is let go on the ground, and taken | [`State::release`], `releases.take` | one release an artefact, by artefact |
//! | a Sponge is thrown, bursts or is caught; its cloud ends | [`State::sponge_flies`], [`State::sponge_bursts`], `sponge_flights.take`, `sponge_bursts.take` | one row an artefact, by artefact |
//! | a Sponge leaves a cloud behind, in a zone of its own or in place of the one nearest its end; a cloud ends | [`State::leave_gas`], `gases.take`, `gases.take_where` | one row a Sponge's zone, by Sponge and zone |
//!
//! No artefact, container, anomaly, zone of the map or held object ever goes: a row that names
//! one (`Holds::artefact`, a kit's artefact slots, an `of`) names it for the match. A row of the
//! tables found by their owner (`thrown` to `gases`) is named by nobody: its id is its rank now.
//!
//! NOT IN A WORLD
//!
//! The bytes do not say whose kit a grenade or a trap is of, nor an anomaly's other states (their
//! groups and zones are the map's config), nor an artefact's item (its uses): the reader is given
//! the list ([`Context::objects`]), and the rules read them of the match's setup
//! ([`crate::setup`]). What of the list shapes the bytes is held here (each held object's kind,
//! whether an anomaly grows artefacts, the current state's groups, each artefact's kind); what
//! does not is not.

use engine_math::{GameTime, Vec3};
use srp_validate::world as wire;
use srp_validate::world::{Context, Frame};
use srp_validate::writer::Writer;

use crate::bounds::{KITS, PLACES};
pub use crate::column::Range;
use crate::column::{Full, List, Row};
use crate::error::{DecodeFault, EncodeFault, Needs, Refused};
use crate::id::{Index, Kit, Place, PlaceSet, Slot};
use crate::units::Moment;
use crate::{group, index, row, sorted, state_row, table};

/// The pockets of a kit (slots 13..18, `slots_restrictions`) and the most units one holds
/// (`loadouts::MAX_POCKET_UNITS`): what bounds the grenades and traps of a kit.
pub const POCKETS: usize = 6;
pub const POCKET_UNITS: usize = 5;
/// The grenades and traps of every place's kits (the module's doc).
pub const MAX_HELD: usize = PLACES * KITS * POCKETS * POCKET_UNITS;
/// The grenades that are thrown, fly or keep a cloud at once, and the traps that lie: a pool
/// each (the module's doc).
pub const MAX_OUT: usize = 512;
pub const MAX_LONE_ZONES: usize = 32;
pub const MAX_RESUPPLY_ZONES: usize = 8;
pub const MAX_ANOMALIES: usize = 64;
pub const MAX_GROUPS: usize = 128;
pub const MAX_ZONES: usize = 256;
pub const MAX_CONTAINERS: usize = 128;
/// What a container's byte can name: 0xFF is none.
pub const MAX_ARTEFACTS: usize = 255;
/// The Sponges that are in the air, or have their cloud on, at once: a Sponge is an artefact.
pub const MAX_SPONGES: usize = MAX_ARTEFACTS;
pub const MAX_GASES: usize = 256;
/// The cloud zones a Sponge has.
pub const GAS_SLOTS: usize = sponge::gas::CAPACITY;

index! {
    /// A grenade or a trap of a kit: its rank in the world's list.
    pub struct HeldIx(u16) < MAX_HELD;
    /// A grenade: its rank among the list's grenades.
    pub struct GrenadeIx(u16) < MAX_HELD;
    /// A trap: its rank among the list's traps.
    pub struct TrapIx(u16) < MAX_HELD;
    pub struct ThrownIx(u16) < MAX_OUT;
    pub struct FlightIx(u16) < MAX_OUT;
    pub struct ToxicIx(u16) < MAX_OUT;
    pub struct LaidIx(u16) < MAX_OUT;
    /// A damage zone of the map that no anomaly drives.
    pub struct LoneZoneIx(u8) < MAX_LONE_ZONES;
    pub struct ResupplyIx(u8) < MAX_RESUPPLY_ZONES;
    pub struct AnomalyIx(u8) < MAX_ANOMALIES;
    /// A zone group of some anomaly's current state.
    pub struct GroupIx(u8) < MAX_GROUPS;
    /// A zone of such a group.
    pub struct ZoneIx(u16) < MAX_ZONES;
    pub struct ContainerIx(u8) < MAX_CONTAINERS;
    /// An artefact: its id in the world's artefacts, which a container names it by.
    pub struct ArtefactIx(u8) < MAX_ARTEFACTS;
    pub struct ReleaseIx(u8) < MAX_ARTEFACTS;
    pub struct SpongeFlightIx(u8) < MAX_SPONGES;
    pub struct BurstIx(u8) < MAX_SPONGES;
    pub struct GasIx(u16) < MAX_GASES;
    /// One of a Sponge's own cloud zones.
    pub struct GasSlot(u8) < GAS_SLOTS;
}

/// The places that use a usable object now (`m_usable_object_users`), in the order they came:
/// one who begins is pushed, one who ends is taken out and those after move up.
pub type Users = List<Place, PLACES>;

/// What a held object is, and which of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldKind {
    Grenade(GrenadeIx),
    Trap(TrapIx),
}

row! {
    /// A thrown grenade's fuse.
    pub struct Fuse[size 8, align 4] {
        /// `m_explode_time_ms`.
        pub explodes: GameTime = GameTime(0),
        /// `m_id`: the game stores it and saves it, and reads it nowhere else.
        pub id: u32 = 0,
    }

    /// Where a body in the physics world is and how it moves.
    pub struct Body[size 88, align 4] {
        /// A 4x4 matrix by rows.
        pub transform: [f32; 16] = [0.0; 16],
        pub linear_velocity: Vec3 = Vec3::ZERO,
        pub angular_velocity: Vec3 = Vec3::ZERO,
    }

    /// The toxic cloud a smoke grenade keeps since its last blast (exe patch 180).
    pub struct Toxic[size 16, align 4] {
        pub blast: GameTime = GameTime(0),
        pub centre: Vec3 = Vec3::ZERO,
    }

    /// What a trap that is not removed has.
    pub struct Placed[size 76, align 4] {
        pub transform: [f32; 16] = [0.0; 16],
        /// Its delayed action's `m_action_time_in_ms`.
        pub action: Option<Moment> = None,
        /// `m_state_timer`: what is left of it, ms.
        pub state_timer: u32 = 0,
        /// `m_deploy_time_in_ms`.
        pub deployed: GameTime = GameTime(0),
    }

    /// A `damage_zone_core` that is on.
    pub struct DamageZone[size 8, align 4] {
        /// `m_last_hit_time_ms`; `None` before its first hit.
        pub last_hit: Option<Moment> = None,
        pub hitting: bool = false,
        pub spare: [u8; 3] = [0; 3],
    }

    /// What an anomaly's step counts with.
    pub struct Charge[size 8, align 4] {
        /// `m_energy_current`.
        pub energy: f32 = 0.0,
        /// `m_random.seed()`.
        pub seed: u32 = 0,
    }

    /// What stirred an anomaly since its last choice of a state.
    pub struct Events[size 2, align 1] {
        /// `m_was_zone_trigger_event`.
        pub zone_trigger: bool = false,
        /// `m_was_shoot_trigger_event`.
        pub shoot_trigger: bool = false,
    }

    /// What an artefact container holds.
    pub struct Holds[size 8, align 4] {
        /// `m_next_artefact_spawn_time_ms`.
        pub next_spawn: GameTime = GameTime(0),
        pub artefact: Option<ArtefactIx> = None,
        pub spare: [u8; 3] = [0; 3],
    }

    /// The kit an artefact is in.
    pub struct Owner[size 3, align 1] {
        pub place: Place = Place::FIRST,
        pub kit: Kit = Kit::FIRST,
        /// One of the slots a kit's artefacts take, 13 to 18.
        pub slot: Slot = Slot::FIRST,
    }

    /// An artefact as an item.
    pub struct Item[size 12, align 4] {
        /// `m_last_activation_time_ms`.
        pub last_activation: GameTime = GameTime(0),
        /// `m_amount`: the uses left.
        pub amount: u16 = 0,
        /// The activations since it grew (`ArtefactWear`).
        pub activations: u16 = 0,
        pub owner: Option<Owner> = None,
        pub spare: u8 = 0,
    }

    /// Where and when an artefact on the ground was let go (patch 78): it falls from there.
    pub struct Release[size 20, align 4] {
        pub origin: Vec3 = Vec3::ZERO,
        /// The height of the surface below it.
        pub floor: f32 = 0.0,
        pub released: GameTime = GameTime(0),
    }

    /// An armed Sponge (`sponge::machine::Armed`).
    pub struct Armed[size 4, align 1] {
        pub thrower: Thrower = Thrower::Nobody,
        pub contact: Contact = Contact::Waiting,
        pub hold: Hold = Hold::Free,
    }

    /// An exploded Sponge's cloud (`sponge::machine::Cloud`).
    pub struct Burst[size 8, align 4] {
        pub exploded: GameTime = GameTime(0),
        /// Whom the zone's hits name.
        pub thrower: Thrower = Thrower::Nobody,
        pub hold: Hold = Hold::Free,
        pub spare: u8 = 0,
    }

    /// A cloud a Sponge left behind (Sponge II): its own zone until it ends, whoever holds the
    /// Sponge now.
    pub struct Gas[size 20, align 4] {
        pub started: GameTime = GameTime(0),
        pub centre: Vec3 = Vec3::ZERO,
        /// The Sponge's charge before the throw.
        pub prior_uses: u16 = 0,
        pub owner: Place = Place::FIRST,
        pub spare: u8 = 0,
    }

    /// Where a Sponge's detached cloud is: which Sponge's, and which of its cloud zones.
    pub struct GasAt[size 2, align 1] {
        pub artefact: ArtefactIx = ArtefactIx::FIRST,
        pub slot: GasSlot = GasSlot::FIRST,
    }
}

impl PartialOrd for GasAt {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Eq for GasAt {}

impl Ord for GasAt {
    /// By Sponge, then by zone: the wire's order.
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        (self.artefact, self.slot).cmp(&(other.artefact, other.slot))
    }
}

/// A zone group of a state that begins: how it turns its zones, and how many it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NewGroup {
    /// `keep_all_zones_active`: its zones begin on, not hit yet.
    KeepAll { zones: usize },
    /// Its zones begin off; the group's turn sets them on.
    Switched {
        next_recharge: GameTime,
        zones: usize,
    },
}

impl NewGroup {
    fn zones(self) -> usize {
        match self {
            NewGroup::KeepAll { zones } | NewGroup::Switched { zones, .. } => zones,
        }
    }
}

/// What a held object of a place that is bound is: a grenade or a trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Grenade,
    Trap,
}

/// A laid trap's `m_trap_state`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Set and waiting: the players disarming it are its users.
    Armed(Users),
    Fired,
    Disarmed,
}

/// An anomaly's current state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Current {
    /// `m_finish_time_ms`.
    pub finishes: GameTime,
    pub groups: Range<GroupIx>,
    /// Which of the anomaly's states (the map's config, sorted by `state_prio`).
    pub index: u8,
}

/// What an anomaly with `artefacts_enabled` has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Growth {
    /// `m_next_artefact_spawn_time_ms`, while `m_need_to_spawn_artefacts` is set.
    pub next_spawn: Option<GameTime>,
    pub containers: Range<ContainerIx>,
    pub artefacts: Range<ArtefactIx>,
}

/// A zone group of a current state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    /// `keep_all_zones_active`: every zone is on.
    KeepAll { zones: Range<ZoneIx> },
    /// Its zones turn on and off.
    Switched {
        /// `m_next_recharge_time`.
        next_recharge: GameTime,
        zones: Range<ZoneIx>,
    },
}

impl Group {
    pub fn zones(self) -> Range<ZoneIx> {
        match self {
            Group::KeepAll { zones } | Group::Switched { zones, .. } => zones,
        }
    }
}

/// Who threw a Sponge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thrower {
    Nobody,
    Place(Place),
    /// With Sponge II, decided at the pull.
    SpongeII(Place),
}

/// An armed Sponge's first contact since the pull.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Contact {
    /// None yet; the next one counts.
    Waiting,
    /// One came since the last tick, which bursts it.
    Seen,
}

/// Whether a throw state holds a Sponge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Hold {
    Free,
    ThrowState,
}

/// An artefact's core, by its item's `data.type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Lifebone,
    Spring,
    Onyx,
    Rattle,
    Coil,
    Sponge,
}

/// An artefact's `m_state`, each with what it saves. The times are what is left, in ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArtefactState {
    /// Neither in a container nor in a kit.
    Free { cool_ms: u32 },
    /// Growing in a container. The container's id is the byte the game stores and saves; it
    /// reads it nowhere else.
    Spawning { container: u8, left_ms: u32 },
    /// Grown, in its container.
    Ready { container: u8 },
    /// In a kit.
    Taken { cool_ms: u32 },
    /// In a kit, its effect on; `reached`: the teammates its activation shared it with.
    Active { cool_ms: u32, reached: PlaceSet, left_ms: u32 },
    /// An Onyx's, which also saves the damage it still absorbs.
    ActiveOnyx { cool_ms: u32, reached: PlaceSet, left_ms: u32, absorb: f32 },
    /// Its holder's player is down.
    Disabled { cool_ms: u32 },
    /// On the ground (patch 78). Where it was let go is in `releases` when that is known.
    Dropped { cool_ms: u32 },
    /// A Sponge's only: its pin pulled. In its holder's hand, or in the air with its body in
    /// `sponge_flights`.
    Armed { cool_ms: u32, armed: Armed },
    /// A Sponge's only. Its cloud is in `sponge_bursts` while it is on; without one it is spent
    /// (the cloud over while a throw state still holds it).
    Exploded { cool_ms: u32 },
}

state_row! {
    HeldKind[size 4, align 2] = HeldKind::Grenade(GrenadeIx::FIRST);
    Stage[size 22, align 1] = Stage::Fired;
    Option<DamageZone>[size 8, align 4] = None;
    Option<Current>[size 16, align 4] = None;
    Option<Growth>[size 16, align 4] = None;
    Group[size 12, align 4] = Group::KeepAll { zones: Range::NONE };
    Kind[size 1, align 1] = Kind::Lifebone;
    Option<Owner>[size 3, align 1] = None;
    Thrower[size 2, align 1] = Thrower::Nobody;
    Contact[size 1, align 1] = Contact::Waiting;
    Hold[size 1, align 1] = Hold::Free;
    ArtefactState[size 20, align 4] = ArtefactState::Free { cool_ms: 0 };
}

table! {
    /// The world's list of grenades and traps, in its order: the newest bound place's first.
    /// It grows at its front when a place is bound ([`State::bind`]) and never shrinks.
    pub struct HeldList[HeldIx; MAX_HELD] of Held with nothing {
        cold what: HeldKind,
    }

    pub struct Grenades[GrenadeIx; MAX_HELD] of Grenade with nothing {
        /// The grenade core's bool at +0x144, which a world has: it is thrown and gone, so its
        /// set gives another next.
        cold spent: bool,
    }

    /// The map's lone damage zones: made with the map.
    pub struct LoneZones[LoneZoneIx; MAX_LONE_ZONES] of LoneZone with set {
        hot zone: DamageZone,
    }

    /// The map's resupply zones: made with the map.
    pub struct ResupplyZones[ResupplyIx; MAX_RESUPPLY_ZONES] of ResupplyZone with set {
        cold users: Users,
    }

    /// The map's anomalies: made with the map ([`State::add_anomaly`]).
    pub struct Anomalies[AnomalyIx; MAX_ANOMALIES] of Anomaly with nothing {
        hot charge: Charge,
        /// `None`: it has no current state. Set by [`State::begin_state`] and
        /// [`State::end_state`], which lay its groups and zones.
        hot state: Option<Current>,
        cold events: Events,
        /// `None`: it grows no artefacts.
        cold growth: Option<Growth>,
    }

    /// The zone groups of the anomalies' current states, anomaly by anomaly.
    pub struct Groups[GroupIx; MAX_GROUPS] of ZoneGroup with nothing {
        hot group: Group,
    }

    /// The zones of those groups, group by group.
    pub struct Zones[ZoneIx; MAX_ZONES] of Zone with nothing {
        /// `None`: a switched group's zone that is off.
        hot zone: Option<DamageZone>,
    }

    /// The anomalies' containers, anomaly by anomaly: made with the map.
    pub struct Containers[ContainerIx; MAX_CONTAINERS] of Container with nothing {
        hot holds: Holds,
        cold users: Users,
    }

    /// The world's artefacts, anomaly by anomaly: made with the map, each for the match.
    pub struct Artefacts[ArtefactIx; MAX_ARTEFACTS] of Artefact with nothing {
        hot state: ArtefactState,
        cold item: Item,
        cold kind: Kind,
    }
}

sorted! {
    /// The thrown grenades, by grenade.
    pub struct ThrownGrenades[ThrownIx; MAX_OUT] of Thrown by of: GrenadeIx {
        hot fuse: Fuse,
    }

    /// The grenades in the physics world, by grenade.
    pub struct Flights[FlightIx; MAX_OUT] of Flight by of: GrenadeIx {
        hot body: Body,
    }

    /// The grenades that keep a toxic cloud, by grenade.
    pub struct ToxicClouds[ToxicIx; MAX_OUT] of ToxicCloud by of: GrenadeIx {
        hot cloud: Toxic,
    }

    /// The traps that are not removed, by trap.
    pub struct LaidTraps[LaidIx; MAX_OUT] of LaidTrap by of: TrapIx {
        hot stage: Stage,
        hot placed: Placed,
    }

    /// The artefacts on the ground whose release is known, by artefact.
    pub struct Releases[ReleaseIx; MAX_ARTEFACTS] of Released by of: ArtefactIx {
        cold release: Release,
    }

    /// The armed Sponges in the air, by artefact.
    pub struct SpongeFlights[SpongeFlightIx; MAX_SPONGES] of SpongeFlight by of: ArtefactIx {
        hot body: Body,
    }

    /// The exploded Sponges whose cloud is on, by artefact.
    pub struct SpongeBursts[BurstIx; MAX_SPONGES] of SpongeBurst by of: ArtefactIx {
        hot cloud: Burst,
        hot zone: DamageZone,
        /// The cloud's transform: upright on the floor below the burst.
        cold transform: [f32; 16],
    }

    /// The Sponges' detached clouds, by artefact and then by cloud zone.
    pub struct Gases[GasIx; MAX_GASES] of DetachedCloud by at: GasAt {
        hot gas: Gas,
        hot zone: DamageZone,
    }
}

group! {
    /// The game objects section of a world.
    pub struct State {
        pub held: HeldList = HeldList::EMPTY,
        pub grenades: Grenades = Grenades::EMPTY,
        pub thrown: ThrownGrenades = ThrownGrenades::EMPTY,
        pub flights: Flights = Flights::EMPTY,
        pub toxic: ToxicClouds = ToxicClouds::EMPTY,
        pub laid: LaidTraps = LaidTraps::EMPTY,
        pub lone_zones: LoneZones = LoneZones::EMPTY,
        pub resupply_zones: ResupplyZones = ResupplyZones::EMPTY,
        pub anomalies: Anomalies = Anomalies::EMPTY,
        pub groups: Groups = Groups::EMPTY,
        pub zones: Zones = Zones::EMPTY,
        pub containers: Containers = Containers::EMPTY,
        pub artefacts: Artefacts = Artefacts::EMPTY,
        pub releases: Releases = Releases::EMPTY,
        pub sponge_flights: SpongeFlights = SpongeFlights::EMPTY,
        pub sponge_bursts: SpongeBursts = SpongeBursts::EMPTY,
        pub gases: Gases = Gases::EMPTY,
    }
}

const NO_GRENADE: Refused = Refused::Missing { table: "Grenades" };
const NO_TRAP: Refused = Refused::Missing { table: "the traps" };
const NO_ARTEFACT: Refused = Refused::Missing { table: "Artefacts" };
const NO_ANOMALY: Refused = Refused::Missing { table: "Anomalies" };

impl State {
    /// The fuse of `grenade`, when it is thrown.
    pub fn fuse_of(&self, grenade: GrenadeIx) -> Option<ThrownIx> {
        self.thrown.find(grenade)
    }

    /// The body of `grenade`, when it is in the physics world.
    pub fn flight_of(&self, grenade: GrenadeIx) -> Option<FlightIx> {
        self.flights.find(grenade)
    }

    /// The toxic cloud `grenade` keeps, when it keeps one.
    pub fn toxic_of(&self, grenade: GrenadeIx) -> Option<ToxicIx> {
        self.toxic.find(grenade)
    }

    /// Where `trap` lies, when it is not removed.
    pub fn laid(&self, trap: TrapIx) -> Option<LaidIx> {
        self.laid.find(trap)
    }

    /// Where `artefact` was let go, when it is on the ground and that is known.
    pub fn release_of(&self, artefact: ArtefactIx) -> Option<ReleaseIx> {
        self.releases.find(artefact)
    }

    /// The body of `artefact`, an armed Sponge, when it is in the air.
    pub fn sponge_flight_of(&self, artefact: ArtefactIx) -> Option<SpongeFlightIx> {
        self.sponge_flights.find(artefact)
    }

    /// The cloud of `artefact`, an exploded Sponge, while it is on.
    pub fn burst_of(&self, artefact: ArtefactIx) -> Option<BurstIx> {
        self.sponge_bursts.find(artefact)
    }

    /// The detached clouds of `artefact`, a Sponge, in zone order.
    pub fn gases_of(&self, artefact: ArtefactIx) -> Range<GasIx> {
        let owners = self.gases.at().as_slice();
        let start = owners.partition_point(|at| at.artefact < artefact);
        let count = owners[start..].partition_point(|at| at.artefact == artefact);
        Range::new(start, count).unwrap_or(Range::NONE)
    }

    /// The traps of the list.
    pub fn traps(&self) -> usize {
        self.held.len() - self.grenades.len()
    }

    /// Binds a place: its kits' grenades and traps, `bound` in the list's order, come to the
    /// list's front (the match's start for each place, and a late joiner: `bind_slot_reserved`,
    /// exe patch 44). The grenades and traps there were rank after the new ones, and every row
    /// that names one (`thrown`, `flights`, `toxic`, `laid`) names it by its new rank.
    pub fn bind(&mut self, bound: &[Bound]) -> Result<(), Full> {
        let grenades = bound.iter().filter(|kind| **kind == Bound::Grenade).count();
        let traps = bound.len() - grenades;
        // The grenades' table has a row for each grenade of the list, so it has room when the
        // list has; the traps have no table.
        if self.held.room() < bound.len() || self.grenades.room() < grenades {
            return Err(Full {
                table: "HeldList",
                capacity: MAX_HELD,
            });
        }
        self.held.open(0, bound.len())?;
        self.grenades.open(0, grenades)?;
        let moved = |id: HeldIx| id.index() >= bound.len();
        for id in self.held.ids().filter(|id| moved(*id)) {
            // A rank below the list's length, which has room for the new ones: it is an id.
            self.held.what[id] = match self.held.what[id] {
                HeldKind::Grenade(was) => {
                    HeldKind::Grenade(GrenadeIx::new(was.index() + grenades).unwrap_or(was))
                }
                HeldKind::Trap(was) => {
                    HeldKind::Trap(TrapIx::new(was.index() + traps).unwrap_or(was))
                }
            };
        }
        let (mut grenade, mut trap) = (GrenadeIx::first(grenades), TrapIx::first(traps));
        for (id, kind) in self.held.ids().zip(bound) {
            let what = match kind {
                Bound::Grenade => grenade.next().map(HeldKind::Grenade),
                Bound::Trap => trap.next().map(HeldKind::Trap),
            };
            if let Some(what) = what {
                self.held.what[id] = what;
            }
        }
        let later = |was: GrenadeIx| GrenadeIx::new(was.index() + grenades).unwrap_or(was);
        self.thrown.rename(later);
        self.flights.rename(later);
        self.toxic.rename(later);
        self.laid
            .rename(|was| TrapIx::new(was.index() + traps).unwrap_or(was));
        Ok(())
    }

    fn listed(&self, grenade: GrenadeIx) -> Result<GrenadeIx, Refused> {
        if grenade.index() < self.grenades.len() {
            Ok(grenade)
        } else {
            Err(NO_GRENADE)
        }
    }

    fn grown(&self, artefact: ArtefactIx) -> Result<ArtefactIx, Refused> {
        if artefact.index() < self.artefacts.len() {
            Ok(artefact)
        } else {
            Err(NO_ARTEFACT)
        }
    }

    /// A grenade's pin is pulled (`Set::pull_pin`, `game_core::grenade::goes_off`): it has a
    /// fuse from now, until `thrown.take` (it goes off, or is disarmed).
    pub fn arm(&mut self, grenade: GrenadeIx, fuse: Fuse) -> Result<ThrownIx, Refused> {
        Ok(self.thrown.put(Thrown {
            of: self.listed(grenade)?,
            fuse,
        })?)
    }

    /// A grenade comes into the physics world (`Grenade::fly`), until `flights.take` (it
    /// lands for good, or goes off).
    pub fn fly(&mut self, grenade: GrenadeIx, body: Body) -> Result<FlightIx, Refused> {
        Ok(self.flights.put(Flight {
            of: self.listed(grenade)?,
            body,
        })?)
    }

    /// A smoke grenade's blast leaves a toxic cloud (exe patch 180), until `toxic.take`, or
    /// `toxic.take_where` at a round's start.
    pub fn poison(&mut self, grenade: GrenadeIx, cloud: Toxic) -> Result<ToxicIx, Refused> {
        Ok(self.toxic.put(ToxicCloud {
            of: self.listed(grenade)?,
            cloud,
        })?)
    }

    /// A trap is laid (`Trap::lay`): one that lies somewhere lies here now, the same row.
    /// Until `laid.take` (its time is over, or its set is cleared).
    pub fn lay(&mut self, trap: TrapIx, stage: Stage, placed: Placed) -> Result<LaidIx, Refused> {
        if trap.index() >= self.traps() {
            return Err(NO_TRAP);
        }
        Ok(self.laid.put(LaidTrap {
            of: trap,
            stage,
            placed,
        })?)
    }

    /// An artefact is let go on the ground with where and when known
    /// (`GroundItem::release_from`), until `releases.take` (it is taken).
    pub fn release(
        &mut self,
        artefact: ArtefactIx,
        release: Release,
    ) -> Result<ReleaseIx, Refused> {
        Ok(self.releases.put(Released {
            of: self.grown(artefact)?,
            release,
        })?)
    }

    /// An armed Sponge leaves its holder's hand, until `sponge_flights.take` (it bursts, or
    /// is caught).
    pub fn sponge_flies(
        &mut self,
        artefact: ArtefactIx,
        body: Body,
    ) -> Result<SpongeFlightIx, Refused> {
        Ok(self.sponge_flights.put(SpongeFlight {
            of: self.grown(artefact)?,
            body,
        })?)
    }

    /// A Sponge bursts and its cloud is on, until `sponge_bursts.take` (the cloud is over).
    pub fn sponge_bursts(
        &mut self,
        artefact: ArtefactIx,
        cloud: Burst,
        zone: DamageZone,
        transform: [f32; 16],
    ) -> Result<BurstIx, Refused> {
        Ok(self.sponge_bursts.put(SpongeBurst {
            of: self.grown(artefact)?,
            cloud,
            zone,
            transform,
        })?)
    }

    /// A Sponge leaves a cloud behind in one of its own zones: a vacant one, or in place of
    /// the cloud there (the one nearest its end, `sponge::gas::Index::choose`). Until
    /// `gases.take`.
    pub fn leave_gas(&mut self, at: GasAt, gas: Gas, zone: DamageZone) -> Result<GasIx, Refused> {
        self.grown(at.artefact)?;
        Ok(self.gases.put(DetachedCloud { at, gas, zone })?)
    }

    /// Where the groups of `anomaly`'s state stand, or would: behind those of the anomalies
    /// before it. And where the zones of those groups do.
    fn stretch_of(&self, anomaly: AnomalyIx) -> (Range<GroupIx>, Range<ZoneIx>) {
        let before = |upto: usize| {
            AnomalyIx::first(upto)
                .rev()
                .find_map(|id| self.anomalies.state[id])
                .map_or(0, |state| state.groups.end())
        };
        let groups = match self.anomalies.state[anomaly] {
            Some(state) => state.groups,
            None => Range::new(before(anomaly.index()), 0).unwrap_or(Range::NONE),
        };
        let zones_before = GroupIx::first(groups.first())
            .next_back()
            .map_or(0, |id| self.groups.group[id].zones().end());
        let zones = groups
            .ids()
            .map(|id| self.groups.group[id].zones().len())
            .sum();
        (
            groups,
            Range::new(zones_before, zones).unwrap_or(Range::NONE),
        )
    }

    /// Makes the stretch of `anomaly` in `groups` and `zones` one of `new` groups, each with
    /// its zones, and moves the ranges of everything behind it.
    fn relay(&mut self, anomaly: AnomalyIx, new: &[NewGroup]) -> Result<Range<GroupIx>, Refused> {
        if anomaly.index() >= self.anomalies.len() {
            return Err(NO_ANOMALY);
        }
        let (groups, zones) = self.stretch_of(anomaly);
        let new_zones: usize = new.iter().map(|group| group.zones()).sum();
        if self.groups.room() + groups.len() < new.len() {
            return Err(Refused::Full(Full {
                table: "Groups",
                capacity: MAX_GROUPS,
            }));
        }
        if self.zones.room() + zones.len() < new_zones {
            return Err(Refused::Full(Full {
                table: "Zones",
                capacity: MAX_ZONES,
            }));
        }
        self.groups.take_out(groups.first(), groups.len());
        self.groups.open(groups.first(), new.len())?;
        self.zones.take_out(zones.first(), zones.len());
        self.zones.open(zones.first(), new_zones)?;
        let laid = Range::new(groups.first(), new.len()).unwrap_or(Range::NONE);
        let mut zone = zones.first();
        for (id, group) in laid.ids().zip(new) {
            let range = Range::new(zone, group.zones()).unwrap_or(Range::NONE);
            zone = range.end();
            self.groups.group[id] = match *group {
                NewGroup::KeepAll { .. } => {
                    for zone in range.ids() {
                        self.zones.zone[zone] = Some(DamageZone::EMPTY);
                    }
                    Group::KeepAll { zones: range }
                }
                NewGroup::Switched { next_recharge, .. } => Group::Switched {
                    next_recharge,
                    zones: range,
                },
            };
        }
        // What stands behind moved: the later anomalies' groups, the later groups' zones.
        let (by_groups, by_zones) = (
            new.len() as isize - groups.len() as isize,
            new_zones as isize - zones.len() as isize,
        );
        if by_groups != 0 {
            for id in self.anomalies.ids().skip(anomaly.index() + 1) {
                if let Some(state) = &mut self.anomalies.state[id] {
                    state.groups = state.groups.moved(by_groups).unwrap_or(state.groups);
                }
            }
        }
        if by_zones != 0 {
            for id in self.groups.ids().skip(laid.end()) {
                let moved = |zones: Range<ZoneIx>| zones.moved(by_zones).unwrap_or(zones);
                self.groups.group[id] = match self.groups.group[id] {
                    Group::KeepAll { zones } => Group::KeepAll {
                        zones: moved(zones),
                    },
                    Group::Switched {
                        next_recharge,
                        zones,
                    } => Group::Switched {
                        next_recharge,
                        zones: moved(zones),
                    },
                };
            }
        }
        Ok(laid)
    }

    /// An anomaly goes on to state `index` of its config (`Anomaly::tick`,
    /// `game_core::anomaly::begins`): the groups and zones of the state it was in go, and
    /// `groups` are laid in their place, a group that keeps all with its zones on and not hit
    /// yet, a switched one with its zones off. Says where the new groups are.
    pub fn begin_state(
        &mut self,
        anomaly: AnomalyIx,
        index: u8,
        finishes: GameTime,
        groups: &[NewGroup],
    ) -> Result<Range<GroupIx>, Refused> {
        let laid = self.relay(anomaly, groups)?;
        self.anomalies.state[anomaly] = Some(Current {
            finishes,
            groups: laid,
            index,
        });
        Ok(laid)
    }

    /// An anomaly leaves its state for none (`Anomaly::leave`): its groups and zones go.
    pub fn end_state(&mut self, anomaly: AnomalyIx) -> Result<(), Refused> {
        self.relay(anomaly, &[])?;
        self.anomalies.state[anomaly] = None;
        Ok(())
    }

    /// Makes an anomaly of the map, behind those made before: in no state, with its
    /// containers empty and its artefacts free when it grows any (`Anomaly::register`).
    pub fn add_anomaly(
        &mut self,
        charge: Charge,
        grows: Option<(usize, &[Kind])>,
    ) -> Result<AnomalyIx, Full> {
        let (containers, kinds) = grows.unwrap_or((0, &[]));
        if self.anomalies.room() == 0 {
            return Err(Full {
                table: "Anomalies",
                capacity: MAX_ANOMALIES,
            });
        }
        if self.containers.room() < containers {
            return Err(Full {
                table: "Containers",
                capacity: MAX_CONTAINERS,
            });
        }
        if self.artefacts.room() < kinds.len() {
            return Err(Full {
                table: "Artefacts",
                capacity: MAX_ARTEFACTS,
            });
        }
        let growth = match grows {
            None => None,
            Some(_) => {
                let (first_container, first_artefact) =
                    (self.containers.len(), self.artefacts.len());
                for _ in 0..containers {
                    self.containers.put_in(
                        usize::MAX,
                        Container {
                            holds: Holds::EMPTY,
                            users: Users::EMPTY,
                        },
                    )?;
                }
                for kind in kinds {
                    let free = Artefact {
                        state: ArtefactState::Free { cool_ms: 0 },
                        item: Item::EMPTY,
                        kind: *kind,
                    };
                    self.artefacts.put_in(usize::MAX, free)?;
                }
                Some(Growth {
                    next_spawn: None,
                    containers: Range::new(first_container, containers).unwrap_or(Range::NONE),
                    artefacts: Range::new(first_artefact, kinds.len()).unwrap_or(Range::NONE),
                })
            }
        };
        self.anomalies.put_in(
            usize::MAX,
            Anomaly {
                charge,
                state: None,
                events: Events::EMPTY,
                growth,
            },
        )
    }

    fn clear(&mut self) {
        self.held.clear();
        self.grenades.clear();
        self.thrown.clear();
        self.flights.clear();
        self.toxic.clear();
        self.laid.clear();
        self.lone_zones.clear();
        self.resupply_zones.clear();
        self.anomalies.clear();
        self.groups.clear();
        self.zones.clear();
        self.containers.clear();
        self.artefacts.clear();
        self.releases.clear();
        self.sponge_flights.clear();
        self.sponge_bursts.clear();
        self.gases.clear();
    }
}

fn place(place: srp_validate::Place) -> Result<Place, DecodeFault> {
    Place::of_wire(place.get()).ok_or(DecodeFault::Unchecked)
}

fn users(usable: &wire::UsableObject) -> Result<Users, DecodeFault> {
    let mut users = Users::EMPTY;
    for user in usable.users() {
        users.push(place(user.place())?, "a usable object's users")?;
    }
    Ok(users)
}

fn floats<const N: usize>(numbers: [srp_validate::Finite; N]) -> [f32; N] {
    numbers.map(srp_validate::Finite::get)
}

fn body(motion: wire::Motion) -> Body {
    Body {
        transform: floats(motion.transform()),
        linear_velocity: Vec3::from_array(floats(motion.linear_velocity())),
        angular_velocity: Vec3::from_array(floats(motion.angular_velocity())),
    }
}

fn placed(trap: wire::PlacedTrap) -> Placed {
    Placed {
        transform: floats(trap.transform()),
        action: Moment::of_wire(trap.action_time_ms()),
        state_timer: trap.state_timer(),
        deployed: GameTime(trap.deploy_time_ms()),
    }
}

fn damage_zone(core: wire::DamageZoneCore) -> DamageZone {
    DamageZone { last_hit: Moment::of_wire(core.last_hit_time_ms()), hitting: core.hitting(), spare: [0; 3] }
}

/// The range a table grew by since it had `first` rows.
fn grown<I: Index>(first: usize, now: usize, table: &'static str) -> Result<Range<I>, DecodeFault> {
    Range::new(first, now.saturating_sub(first)).ok_or(DecodeFault::Full(Full { table, capacity: I::BOUND }))
}

pub(crate) fn decode(frame: &Frame<'_>, context: &Context<'_>, into: &mut State) -> Result<(), DecodeFault> {
    let list = context.objects.ok_or(DecodeFault::Missing(Needs::Objects))?;
    let read = wire::GameObjects::read(&frame.objects(), list).map_err(|_| DecodeFault::Unchecked)?;
    into.clear();
    let mut configs = list.map.anomalies.iter();
    let mut traps = 0usize;
    for object in read.objects() {
        match object {
            wire::GameObject::Grenade(core) => {
                let of = into.grenades.put_in(
                    usize::MAX,
                    Grenade {
                        spent: core.flag_144(),
                    },
                )?;
                into.held.put_in(
                    usize::MAX,
                    Held {
                        what: HeldKind::Grenade(of),
                    },
                )?;
                if let Some(thrown) = core.thrown() {
                    let fuse = Fuse {
                        explodes: GameTime(thrown.explode_time_ms()),
                        id: thrown.id(),
                    };
                    into.thrown.put(Thrown { of, fuse })?;
                }
                if let Some(cloud) = core.cloud() {
                    let cloud = Toxic {
                        blast: GameTime(cloud.blast.0),
                        centre: Vec3::from_array(cloud.centre),
                    };
                    into.toxic.put(ToxicCloud { of, cloud })?;
                }
                if let Some(motion) = core.motion() {
                    into.flights.put(Flight {
                        of,
                        body: body(motion),
                    })?;
                }
            }
            wire::GameObject::BoobyTrap(core) => {
                let of = TrapIx::new(traps).ok_or(Full { table: "the traps", capacity: MAX_HELD })?;
                traps += 1;
                into.held.put_in(
                    usize::MAX,
                    Held {
                        what: HeldKind::Trap(of),
                    },
                )?;
                let laid = match core {
                    wire::BoobyTrapCore::Removed => None,
                    wire::BoobyTrapCore::Armed { placed, usable } => Some((Stage::Armed(users(&usable)?), placed)),
                    wire::BoobyTrapCore::Fired(placed) => Some((Stage::Fired, placed)),
                    wire::BoobyTrapCore::Disarmed(placed) => Some((Stage::Disarmed, placed)),
                };
                if let Some((stage, trap)) = laid {
                    into.laid.put(LaidTrap {
                        of,
                        stage,
                        placed: placed(trap),
                    })?;
                }
            }
            wire::GameObject::DamageZone(core) => {
                into.lone_zones.push(LoneZone { zone: damage_zone(core) })?;
            }
            wire::GameObject::ResupplyZone(zone) => {
                into.resupply_zones.push(ResupplyZone { users: users(zone.usable())? })?;
            }
            wire::GameObject::Anomaly(core) => {
                let config = configs.next().ok_or(DecodeFault::Unchecked)?;
                decode_anomaly(&core, config, into)?;
            }
        }
    }
    if into.held.len() != list.held.len() || configs.next().is_some() {
        return Err(DecodeFault::Unchecked);
    }
    Ok(())
}

fn decode_anomaly(
    core: &wire::GenericAnomalyCore<'_>,
    config: &wire::Anomaly<'_>,
    into: &mut State,
) -> Result<(), DecodeFault> {
    let state = match core.state() {
        None => None,
        Some(state) => {
            let first_group = into.groups.len();
            for group in state.groups() {
                let first_zone = into.zones.len();
                let group = match group {
                    wire::ZoneGroup::KeepAll { zones } => {
                        for zone in zones {
                            into.zones.put_in(
                                usize::MAX,
                                Zone {
                                    zone: Some(damage_zone(zone)),
                                },
                            )?;
                        }
                        Group::KeepAll { zones: grown(first_zone, into.zones.len(), "Zones")? }
                    }
                    wire::ZoneGroup::Switched { next_recharge_time, mask, mut zones } => {
                        for zone in 0..mask.zones() {
                            let on = if mask.is_on(zone) {
                                Some(damage_zone(zones.next().ok_or(DecodeFault::Unchecked)?))
                            } else {
                                None
                            };
                            into.zones.put_in(usize::MAX, Zone { zone: on })?;
                        }
                        Group::Switched {
                            next_recharge: GameTime(next_recharge_time),
                            zones: grown(first_zone, into.zones.len(), "Zones")?,
                        }
                    }
                };
                into.groups.put_in(usize::MAX, ZoneGroup { group })?;
            }
            Some(Current {
                finishes: GameTime(state.finish_time_ms()),
                groups: grown(first_group, into.groups.len(), "Groups")?,
                index: state.index(),
            })
        }
    };
    let growth = match (core.artefacts(), config.artefacts) {
        (None, None) => None,
        (Some(artefacts), Some(items)) => {
            let first_container = into.containers.len();
            for container in artefacts.containers() {
                let artefact = match container.artefact() {
                    None => None,
                    Some(id) => Some(ArtefactIx::new(usize::from(id.get())).ok_or(DecodeFault::Unchecked)?),
                };
                into.containers.put_in(
                    usize::MAX,
                    Container {
                        holds: Holds {
                            next_spawn: GameTime(container.next_artefact_spawn_time_ms()),
                            artefact,
                            spare: [0; 3],
                        },
                        users: users(container.usable())?,
                    },
                )?;
            }
            let first_artefact = into.artefacts.len();
            let mut kinds = items.artefacts.iter();
            for artefact in artefacts.artefacts() {
                let item = kinds.next().ok_or(DecodeFault::Unchecked)?;
                decode_artefact(&artefact, item.core, into)?;
            }
            if kinds.next().is_some() {
                return Err(DecodeFault::Unchecked);
            }
            Some(Growth {
                next_spawn: artefacts.next_spawn_time_ms().map(GameTime),
                containers: grown(first_container, into.containers.len(), "Containers")?,
                artefacts: grown(first_artefact, into.artefacts.len(), "Artefacts")?,
            })
        }
        _ => return Err(DecodeFault::Unchecked),
    };
    into.anomalies.put_in(
        usize::MAX,
        Anomaly {
            charge: Charge {
                energy: core.energy_current().get(),
                seed: core.random_seed(),
            },
            state,
            events: Events {
                zone_trigger: core.zone_trigger_event(),
                shoot_trigger: core.shoot_trigger_event(),
            },
            growth,
        },
    )?;
    Ok(())
}

fn thrower(thrower: sponge::machine::Thrower) -> Result<Thrower, DecodeFault> {
    let place = |place: sponge::Place| Place::of_wire(place.get()).ok_or(DecodeFault::Unchecked);
    Ok(match thrower {
        sponge::machine::Thrower::Nobody => Thrower::Nobody,
        sponge::machine::Thrower::Place(by) => Thrower::Place(place(by)?),
        sponge::machine::Thrower::SpongeII(by) => Thrower::SpongeII(place(by)?),
    })
}

fn hold(hold: sponge::machine::Hold) -> Hold {
    match hold {
        sponge::machine::Hold::Free => Hold::Free,
        sponge::machine::Hold::ThrowState => Hold::ThrowState,
    }
}

fn decode_artefact(artefact: &wire::ArtefactBase<'_>, core: wire::Artefact, into: &mut State) -> Result<(), DecodeFault> {
    // The id it will have: what its rows in the other tables name it by.
    let of = ArtefactIx::new(into.artefacts.len()).ok_or(Full { table: "Artefacts", capacity: MAX_ARTEFACTS })?;
    let owner = match artefact.owner() {
        None => None,
        Some(owner) => Some(Owner {
            place: place(owner.place())?,
            kit: Kit::of_wire(owner.kit().get()).ok_or(DecodeFault::Unchecked)?,
            slot: Slot::of_wire(owner.slot().get()).ok_or(DecodeFault::Unchecked)?,
        }),
    };
    let reached = |reached: srp_validate::Places| PlaceSet::of_wire(reached.bits()).ok_or(DecodeFault::Unchecked);
    let state = match artefact.state() {
        wire::ArtefactState::Free { time_left_to_cool } => ArtefactState::Free { cool_ms: time_left_to_cool },
        wire::ArtefactState::Spawning { container_id, time_left_to_spawn } => {
            ArtefactState::Spawning { container: container_id, left_ms: time_left_to_spawn }
        }
        wire::ArtefactState::Ready { container_id } => ArtefactState::Ready { container: container_id },
        wire::ArtefactState::Taken { time_left_to_cool } => ArtefactState::Taken { cool_ms: time_left_to_cool },
        wire::ArtefactState::Active { time_left_to_cool, reached: places, core } => {
            let (cool_ms, reached, left_ms) = (time_left_to_cool, reached(places)?, core.time_left_to_deactivate());
            match core {
                wire::ActiveCore::Onyx { damage_to_absorb, .. } => {
                    ArtefactState::ActiveOnyx { cool_ms, reached, left_ms, absorb: damage_to_absorb.get() }
                }
                _ => ArtefactState::Active { cool_ms, reached, left_ms },
            }
        }
        wire::ArtefactState::Disabled { time_left_to_cool } => ArtefactState::Disabled { cool_ms: time_left_to_cool },
        wire::ArtefactState::Dropped { time_left_to_cool, release } => {
            if let Some(release) = release {
                let release = Release {
                    origin: Vec3::from_array(release.origin()),
                    floor: release.floor(),
                    released: GameTime(release.released().0),
                };
                into.releases.put(Released { of, release })?;
            }
            ArtefactState::Dropped { cool_ms: time_left_to_cool }
        }
        wire::ArtefactState::Armed { time_left_to_cool, sponge } => {
            let armed = match sponge {
                wire::SpongeArmed::InHand(armed) => armed,
                wire::SpongeArmed::InAir(armed, motion) => {
                    let body = Body {
                        transform: motion.transform,
                        linear_velocity: Vec3::from_array(motion.linear),
                        angular_velocity: Vec3::from_array(motion.angular),
                    };
                    into.sponge_flights.put(SpongeFlight { of, body })?;
                    armed
                }
            };
            let contact = match armed.contact {
                sponge::machine::Contact::Waiting => Contact::Waiting,
                sponge::machine::Contact::Seen => Contact::Seen,
            };
            let armed = Armed { thrower: thrower(armed.thrower)?, contact, hold: hold(armed.hold) };
            ArtefactState::Armed { cool_ms: time_left_to_cool, armed }
        }
        wire::ArtefactState::Exploded { time_left_to_cool, sponge } => {
            if let wire::SpongeExploded::Cloud { cloud, zone, transform } = sponge {
                let cloud = Burst {
                    exploded: GameTime(cloud.exploded_at.0),
                    thrower: thrower(cloud.thrower)?,
                    hold: hold(cloud.hold),
                    spare: 0,
                };
                into.sponge_bursts.put(SpongeBurst {
                    of,
                    cloud,
                    zone: damage_zone(zone),
                    transform,
                })?;
            }
            ArtefactState::Exploded { cool_ms: time_left_to_cool }
        }
    };
    let kind = match core {
        wire::Artefact::Lifebone => Kind::Lifebone,
        wire::Artefact::Spring => Kind::Spring,
        wire::Artefact::Onyx => Kind::Onyx,
        wire::Artefact::Rattle => Kind::Rattle,
        wire::Artefact::Coil => Kind::Coil,
        wire::Artefact::Sponge => Kind::Sponge,
    };
    for cloud in artefact.sponge_clouds().into_iter().flatten() {
        let gas = Gas {
            started: GameTime(cloud.gas.started.0),
            centre: Vec3::from_array(cloud.gas.centre),
            prior_uses: cloud.gas.prior_uses,
            owner: Place::of_wire(cloud.gas.owner.get()).ok_or(DecodeFault::Unchecked)?,
            spare: 0,
        };
        let at = GasAt {
            artefact: of,
            slot: GasSlot::new(cloud.index.get()).ok_or(DecodeFault::Unchecked)?,
        };
        into.gases.put(DetachedCloud {
            at,
            gas,
            zone: damage_zone(cloud.zone),
        })?;
    }
    into.artefacts.put_in(
        usize::MAX,
        Artefact {
            state,
            item: Item {
                last_activation: GameTime(artefact.last_activation_time_ms()),
                amount: artefact.amount(),
                activations: artefact.wear().uses(),
                owner,
                spare: 0,
            },
            kind,
        },
    )?;
    Ok(())
}

/// The next row of a table that holds things by their owner in rising order: `Some` when it is
/// `owner`'s, and then the walk steps past it.
fn next_of<I: Index, O: PartialEq + Copy>(
    next: &mut usize,
    len: usize,
    owner_of: impl Fn(I) -> O,
    owner: O,
) -> Option<I> {
    let id = I::new(*next).filter(|_| *next < len)?;
    (owner_of(id) == owner).then(|| {
        *next += 1;
        id
    })
}

fn wire_place(place: Place) -> Result<srp_validate::Place, EncodeFault> {
    srp_validate::Place::new(place.wire()).ok_or(EncodeFault::Unsayable("a place past the wire's"))
}

/// The users of a usable object, as the wire names them.
fn wire_users(users: &Users) -> Result<([srp_validate::Place; PLACES], usize), EncodeFault> {
    let mut places = [srp_validate::Place::FIRST; PLACES];
    for (to, from) in places.iter_mut().zip(users.iter()) {
        *to = wire_place(*from)?;
    }
    Ok((places, users.len()))
}

fn wire_zone(zone: DamageZone) -> wire::DamageZoneCore {
    wire::DamageZoneCore::of(Moment::wire(zone.last_hit), zone.hitting)
}

fn wire_placed(placed: Placed) -> wire::PlacedTrapFields {
    wire::PlacedTrapFields {
        action_time_ms: Moment::wire(placed.action),
        transform: placed.transform,
        state_timer: placed.state_timer,
        deploy_time_ms: placed.deployed.0,
    }
}

/// Where the walk over the tables is: each table is written from its start to its end, and what
/// owns a range owns the rows that come next.
#[derive(Default)]
struct Walk {
    thrown: usize,
    flights: usize,
    toxic: usize,
    laid: usize,
    grenades: usize,
    traps: usize,
    groups: usize,
    zones: usize,
    containers: usize,
    artefacts: usize,
    releases: usize,
    sponge_flights: usize,
    sponge_bursts: usize,
    gases: usize,
}

const OUT_OF_ORDER: EncodeFault = EncodeFault::Unsayable("a range that does not start where the one before ended");

/// The ids of `range`, which starts at the walk's place in its table.
fn owned<I: Index>(
    range: Range<I>,
    next: &mut usize,
    len: usize,
) -> Result<impl Iterator<Item = I> + use<I>, EncodeFault> {
    if range.first() != *next || range.first() + range.len() > len {
        return Err(OUT_OF_ORDER);
    }
    *next += range.len();
    Ok(range.ids())
}

pub(crate) fn encode(from: &State, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let mut walk = Walk::default();
    for held in from.held.ids() {
        match from.held.what[held] {
            HeldKind::Grenade(grenade) => {
                if grenade.index() != walk.grenades || grenade.index() >= from.grenades.len() {
                    return Err(EncodeFault::Unsayable("a grenade out of the list's order"));
                }
                walk.grenades += 1;
                let thrown = next_of(&mut walk.thrown, from.thrown.len(), |id| from.thrown.of[id], grenade)
                    .map(|id: ThrownIx| from.thrown.fuse[id]);
                let cloud = next_of(&mut walk.toxic, from.toxic.len(), |id| from.toxic.of[id], grenade)
                    .map(|id: ToxicIx| from.toxic.cloud[id]);
                let motion = next_of(&mut walk.flights, from.flights.len(), |id| from.flights.of[id], grenade)
                    .map(|id: FlightIx| from.flights.body[id]);
                wire::GrenadeFields {
                    thrown: thrown.map(|fuse| (fuse.explodes.0, fuse.id)),
                    cloud: cloud.map(|cloud| (cloud.blast.0, cloud.centre.to_array())),
                    motion: motion.map(|body| wire::MotionFields {
                        transform: body.transform,
                        linear_velocity: body.linear_velocity.to_array(),
                        angular_velocity: body.angular_velocity.to_array(),
                    }),
                    flag_144: from.grenades.spent[grenade],
                }
                .write(out)?;
            }
            HeldKind::Trap(trap) => {
                if trap.index() != walk.traps {
                    return Err(EncodeFault::Unsayable("a trap out of the list's order"));
                }
                walk.traps += 1;
                let laid: Option<LaidIx> = next_of(&mut walk.laid, from.laid.len(), |id| from.laid.of[id], trap);
                match laid {
                    None => wire::BoobyTrapFields::Removed.write(out)?,
                    Some(laid) => {
                        let placed = wire_placed(from.laid.placed[laid]);
                        match &from.laid.stage[laid] {
                            Stage::Armed(users) => {
                                let (users, count) = wire_users(users)?;
                                wire::BoobyTrapFields::Armed { placed, users: &users[..count] }.write(out)?;
                            }
                            Stage::Fired => wire::BoobyTrapFields::Fired(placed).write(out)?,
                            Stage::Disarmed => wire::BoobyTrapFields::Disarmed(placed).write(out)?,
                        }
                    }
                }
            }
        }
    }
    // A row left over names a grenade or a trap the list has not, or stands out of order.
    if walk.grenades != from.grenades.len()
        || walk.thrown != from.thrown.len()
        || walk.toxic != from.toxic.len()
        || walk.flights != from.flights.len()
        || walk.laid != from.laid.len()
    {
        return Err(EncodeFault::Unsayable("a thrown grenade or a laid trap of no held object, or out of order"));
    }
    for zone in from.lone_zones.ids() {
        wire_zone(from.lone_zones.zone[zone]).write(out)?;
    }
    for zone in from.resupply_zones.ids() {
        let (users, count) = wire_users(&from.resupply_zones.users[zone])?;
        wire::UsableObject::write(out, &users[..count])?;
    }
    for anomaly in from.anomalies.ids() {
        encode_anomaly(from, anomaly, &mut walk, out)?;
    }
    if walk.groups != from.groups.len()
        || walk.zones != from.zones.len()
        || walk.containers != from.containers.len()
        || walk.artefacts != from.artefacts.len()
        || walk.releases != from.releases.len()
        || walk.sponge_flights != from.sponge_flights.len()
        || walk.sponge_bursts != from.sponge_bursts.len()
        || walk.gases != from.gases.len()
    {
        return Err(EncodeFault::Unsayable(
            "a group, a zone, a container or an artefact of no anomaly, or a release, a body or a cloud of no artefact",
        ));
    }
    Ok(())
}

fn encode_anomaly(from: &State, anomaly: AnomalyIx, walk: &mut Walk, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let charge = from.anomalies.charge[anomaly];
    let state = from.anomalies.state[anomaly];
    let growth = from.anomalies.growth[anomaly];
    wire::AnomalyHeadFields {
        next_spawn_time_ms: growth.map(|growth| growth.next_spawn.map(|time| time.0)),
        energy_current: charge.energy,
        state: state.map(|state| (state.index, state.finishes.0)),
    }
    .write(out)?;
    if let Some(state) = state {
        for group in owned(state.groups, &mut walk.groups, from.groups.len())? {
            let group = from.groups.group[group];
            let zones = owned(group.zones(), &mut walk.zones, from.zones.len())?;
            match group {
                Group::KeepAll { .. } => {
                    for zone in zones {
                        let zone = from.zones.zone[zone].ok_or(EncodeFault::Unsayable(
                            "a zone that is off in a group that keeps all its zones on",
                        ))?;
                        wire_zone(zone).write(out)?;
                    }
                }
                Group::Switched { next_recharge, zones: range } => {
                    wire::write_switched_group(
                        out,
                        next_recharge.0,
                        range.ids().map(|zone| from.zones.zone[zone].is_some()),
                    )?;
                    for zone in zones.filter_map(|zone| from.zones.zone[zone]) {
                        wire_zone(zone).write(out)?;
                    }
                }
            }
        }
    }
    let events = from.anomalies.events[anomaly];
    wire::write_anomaly_tail(out, events.zone_trigger, events.shoot_trigger, charge.seed)?;
    let Some(growth) = growth else {
        return Ok(());
    };
    for container in owned(growth.containers, &mut walk.containers, from.containers.len())? {
        let holds = from.containers.holds[container];
        let (users, count) = wire_users(&from.containers.users[container])?;
        wire::ContainerFields {
            users: &users[..count],
            artefact: holds.artefact.map(|artefact| artefact.index() as u8),
            next_artefact_spawn_time_ms: holds.next_spawn.0,
        }
        .write(out)?;
    }
    for artefact in owned(growth.artefacts, &mut walk.artefacts, from.artefacts.len())? {
        encode_artefact(from, artefact, walk, out)?;
    }
    Ok(())
}

const NOT_ITS_KIND: EncodeFault = EncodeFault::Unsayable("an artefact in a state its kind has not");
const NO_PLACE: EncodeFault = EncodeFault::Unsayable("a place past the wire's");

fn wire_thrower(thrower: Thrower) -> Result<sponge::machine::Thrower, EncodeFault> {
    let place = |place: Place| sponge::Place::new(place.wire()).ok_or(NO_PLACE);
    Ok(match thrower {
        Thrower::Nobody => sponge::machine::Thrower::Nobody,
        Thrower::Place(by) => sponge::machine::Thrower::Place(place(by)?),
        Thrower::SpongeII(by) => sponge::machine::Thrower::SpongeII(place(by)?),
    })
}

fn wire_hold(hold: Hold) -> sponge::machine::Hold {
    match hold {
        Hold::Free => sponge::machine::Hold::Free,
        Hold::ThrowState => sponge::machine::Hold::ThrowState,
    }
}

fn encode_artefact(from: &State, artefact: ArtefactIx, walk: &mut Walk, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let item = from.artefacts.item[artefact];
    let kind = from.artefacts.kind[artefact];
    let sponge = kind == Kind::Sponge;
    let places = |reached: PlaceSet| srp_validate::Places::new(reached.wire()).ok_or(NO_PLACE);
    let state = match from.artefacts.state[artefact] {
        ArtefactState::Free { cool_ms } => wire::ArtefactState::Free { time_left_to_cool: cool_ms },
        ArtefactState::Spawning { container, left_ms } => {
            wire::ArtefactState::Spawning { container_id: container, time_left_to_spawn: left_ms }
        }
        ArtefactState::Ready { container } => wire::ArtefactState::Ready { container_id: container },
        ArtefactState::Taken { cool_ms } => wire::ArtefactState::Taken { time_left_to_cool: cool_ms },
        ArtefactState::Disabled { cool_ms } => wire::ArtefactState::Disabled { time_left_to_cool: cool_ms },
        ArtefactState::Dropped { cool_ms } => {
            let release = next_of(&mut walk.releases, from.releases.len(), |id| from.releases.of[id], artefact)
                .map(|id: ReleaseIx| from.releases.release[id]);
            let release = match release {
                None => None,
                Some(Release { origin, floor, released }) => Some(
                    artefact_carry::ground::Drop::new(origin.to_array(), floor, artefact_carry::carry::Time(released.0))
                        .ok_or(EncodeFault::Unsayable("an artefact let go from below its floor, or from no number"))?,
                ),
            };
            wire::ArtefactState::Dropped { time_left_to_cool: cool_ms, release }
        }
        ArtefactState::Active { cool_ms, reached, left_ms } => {
            let time_left_to_deactivate = left_ms;
            let core = match kind {
                Kind::Lifebone => wire::ActiveCore::Lifebone { time_left_to_deactivate },
                Kind::Spring => wire::ActiveCore::Spring { time_left_to_deactivate },
                Kind::Rattle => wire::ActiveCore::Rattle { time_left_to_deactivate },
                Kind::Coil => wire::ActiveCore::Coil { time_left_to_deactivate },
                Kind::Onyx | Kind::Sponge => return Err(NOT_ITS_KIND),
            };
            wire::ArtefactState::Active { time_left_to_cool: cool_ms, reached: places(reached)?, core }
        }
        ArtefactState::ActiveOnyx { cool_ms, reached, left_ms, absorb } if kind == Kind::Onyx => {
            let damage_to_absorb = srp_validate::Finite::of_bits(absorb.to_bits())
                .ok_or(EncodeFault::Unsayable("an Onyx absorbing what is no number"))?;
            let core = wire::ActiveCore::Onyx { time_left_to_deactivate: left_ms, damage_to_absorb };
            wire::ArtefactState::Active { time_left_to_cool: cool_ms, reached: places(reached)?, core }
        }
        ArtefactState::Armed { cool_ms, armed } if sponge => {
            let contact = match armed.contact {
                Contact::Waiting => sponge::machine::Contact::Waiting,
                Contact::Seen => sponge::machine::Contact::Seen,
            };
            let armed =
                sponge::machine::Armed { thrower: wire_thrower(armed.thrower)?, contact, hold: wire_hold(armed.hold) };
            let flight: Option<SpongeFlightIx> =
                next_of(&mut walk.sponge_flights, from.sponge_flights.len(), |id| from.sponge_flights.of[id], artefact);
            let sponge = match flight.map(|id| from.sponge_flights.body[id]) {
                None => wire::SpongeArmed::InHand(armed),
                Some(body) => wire::SpongeArmed::InAir(
                    armed,
                    sponge::record::Motion {
                        transform: body.transform,
                        linear: body.linear_velocity.to_array(),
                        angular: body.angular_velocity.to_array(),
                    },
                ),
            };
            wire::ArtefactState::Armed { time_left_to_cool: cool_ms, sponge }
        }
        ArtefactState::Exploded { cool_ms } if sponge => {
            let burst: Option<BurstIx> =
                next_of(&mut walk.sponge_bursts, from.sponge_bursts.len(), |id| from.sponge_bursts.of[id], artefact);
            let sponge = match burst {
                None => wire::SpongeExploded::Spent,
                Some(id) => {
                    let cloud = from.sponge_bursts.cloud[id];
                    wire::SpongeExploded::Cloud {
                        cloud: sponge::machine::Cloud {
                            exploded_at: sponge::GameTime(cloud.exploded.0),
                            thrower: wire_thrower(cloud.thrower)?,
                            hold: wire_hold(cloud.hold),
                        },
                        zone: wire_zone(from.sponge_bursts.zone[id]),
                        transform: from.sponge_bursts.transform[id],
                    }
                }
            };
            wire::ArtefactState::Exploded { time_left_to_cool: cool_ms, sponge }
        }
        ArtefactState::ActiveOnyx { .. } | ArtefactState::Armed { .. } | ArtefactState::Exploded { .. } => {
            return Err(NOT_ITS_KIND);
        }
    };
    let owner = match item.owner {
        None => None,
        Some(owner) => Some((
            wire_place(owner.place)?,
            wire::Kit::of(owner.kit.wire()).ok_or(EncodeFault::Unsayable("a kit past the wire's"))?,
            wire::ArtefactSlot::of(owner.slot.wire())
                .ok_or(EncodeFault::Unsayable("an artefact in a slot that holds none"))?,
        )),
    };
    // A Sponge's detached clouds, as its writer takes them: `count` of them are there.
    let mut clouds = [None; GAS_SLOTS];
    let mut count = 0;
    while let Some(id) = next_of::<GasIx, _>(
        &mut walk.gases,
        from.gases.len(),
        |id| from.gases.at[id].artefact,
        artefact,
    ) {
        let gas = from.gases.gas[id];
        let slot = from.gases.at[id].slot;
        let room = clouds.get_mut(count).ok_or(EncodeFault::Unsayable(
            "a Sponge with more clouds than zones",
        ))?;
        *room = Some(wire::SpongeGas {
            index: sponge::gas::Index::all()
                .nth(slot.index())
                .ok_or(NOT_ITS_KIND)?,
            gas: sponge::gas::Gas {
                started: sponge::GameTime(gas.started.0),
                owner: sponge::Place::new(gas.owner.wire()).ok_or(NO_PLACE)?,
                prior_uses: gas.prior_uses,
                centre: gas.centre.to_array(),
            },
            zone: wire_zone(from.gases.zone[id]),
        });
        count += 1;
    }
    if count != 0 && !sponge {
        return Err(NOT_ITS_KIND);
    }
    // The writer says them by a mask, in zone order: one zone once, rising.
    let indexes = || clouds.iter().flatten().map(|cloud| cloud.index.get());
    if indexes().zip(indexes().skip(1)).any(|(one, next)| one >= next) {
        return Err(EncodeFault::Unsayable("a Sponge's clouds out of their zones' order"));
    }
    wire::ArtefactFields {
        amount: item.amount,
        owner,
        wear: wire::ArtefactWear::new(item.activations),
        state,
        last_activation_time_ms: item.last_activation.0,
        sponge_clouds: sponge.then_some(&clouds[..count]),
    }
    .write(out)?;
    Ok(())
}

// What each of these says of a world, for its number (`crate::told`).

crate::told::a_set!(Contact, Hold, Kind);

impl crate::told::Tells for HeldKind {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            HeldKind::Grenade(v0) => {
                to.byte(0);
                crate::told::Tells::tell(v0, to);
            }
            HeldKind::Trap(v0) => {
                to.byte(1);
                crate::told::Tells::tell(v0, to);
            }
        }
    }
}

impl crate::told::Tells for Stage {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Stage::Armed(v0) => {
                to.byte(0);
                crate::told::Tells::tell(v0, to);
            }
            Stage::Fired => to.byte(1),
            Stage::Disarmed => to.byte(2),
        }
    }
}

impl crate::told::Tells for Current {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.finishes, to);
        crate::told::Tells::tell(&self.groups, to);
        crate::told::Tells::tell(&self.index, to);
    }
}

impl crate::told::Tells for Growth {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.next_spawn, to);
        crate::told::Tells::tell(&self.containers, to);
        crate::told::Tells::tell(&self.artefacts, to);
    }
}

impl crate::told::Tells for Group {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Group::KeepAll { zones } => {
                to.byte(0);
                crate::told::Tells::tell(zones, to);
            }
            Group::Switched { next_recharge, zones } => {
                to.byte(1);
                crate::told::Tells::tell(next_recharge, to);
                crate::told::Tells::tell(zones, to);
            }
        }
    }
}

impl crate::told::Tells for Thrower {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Thrower::Nobody => to.byte(0),
            Thrower::Place(v0) => {
                to.byte(1);
                crate::told::Tells::tell(v0, to);
            }
            Thrower::SpongeII(v0) => {
                to.byte(2);
                crate::told::Tells::tell(v0, to);
            }
        }
    }
}

impl crate::told::Tells for ArtefactState {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            ArtefactState::Free { cool_ms } => {
                to.byte(0);
                crate::told::Tells::tell(cool_ms, to);
            }
            ArtefactState::Spawning { container, left_ms } => {
                to.byte(1);
                crate::told::Tells::tell(container, to);
                crate::told::Tells::tell(left_ms, to);
            }
            ArtefactState::Ready { container } => {
                to.byte(2);
                crate::told::Tells::tell(container, to);
            }
            ArtefactState::Taken { cool_ms } => {
                to.byte(3);
                crate::told::Tells::tell(cool_ms, to);
            }
            ArtefactState::Active { cool_ms, reached, left_ms } => {
                to.byte(4);
                crate::told::Tells::tell(cool_ms, to);
                crate::told::Tells::tell(reached, to);
                crate::told::Tells::tell(left_ms, to);
            }
            ArtefactState::ActiveOnyx { cool_ms, reached, left_ms, absorb } => {
                to.byte(5);
                crate::told::Tells::tell(cool_ms, to);
                crate::told::Tells::tell(reached, to);
                crate::told::Tells::tell(left_ms, to);
                crate::told::Tells::tell(absorb, to);
            }
            ArtefactState::Disabled { cool_ms } => {
                to.byte(6);
                crate::told::Tells::tell(cool_ms, to);
            }
            ArtefactState::Dropped { cool_ms } => {
                to.byte(7);
                crate::told::Tells::tell(cool_ms, to);
            }
            ArtefactState::Armed { cool_ms, armed } => {
                to.byte(8);
                crate::told::Tells::tell(cool_ms, to);
                crate::told::Tells::tell(armed, to);
            }
            ArtefactState::Exploded { cool_ms } => {
                to.byte(9);
                crate::told::Tells::tell(cool_ms, to);
            }
        }
    }
}
