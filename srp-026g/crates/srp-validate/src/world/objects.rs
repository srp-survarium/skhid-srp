//! The game-objects section (world apply 0x2D2770: the walk 0x2D2BB0..
//! 0x2D2BE6 over the list at core+0x18914, `node->vtable[1]`), read as
//! typed views ([`GameObjects`]).
//!
//! The section is a bare concatenation of the objects of one list, with
//! **no count, no id and no length per object**: each object reads its own
//! bytes. So the section can be read only when the list is known
//! ([`Context::objects`]); without it (a tool reading kept worlds) the
//! section is not checked. The list is (PROVEN, client_patch.md 3.14 and
//! the four functions that append to it):
//!
//! 1. The places' grenades and traps ([`Held`]), the newest bound place
//!    first (`late_join_026g.asm` `bind_slot_reserved`): a place's kits
//!    that have a player object (0x321820), each kit's 23 inventory slots
//!    (0x2FC7D0), one object for each grenade of a grenade stack (0x309EC0
//!    -> 0x303820) and for each trap of a trap stack (0x3067A0).
//! 2. The map's objects (`simple_game_project::insert` 0x285750), from its
//!    `client_objects` in config order within each kind ([`Map`]): the
//!    damage zones no anomaly drives, the resupply zones, the effect zones
//!    (which save nothing) and the anomalies. A map's artefact containers
//!    are read by their anomaly, its battery containers by the gather rule
//!    (the rules section).
//!
//! What each object saves here (what it reads from the effects stream is
//! that section's). The field names are the ones each `serialize` hands
//! the packet writer with the field (its debug name, a string beside the
//! call); PROVEN for the layouts (each `serialize` and its `deserialize`,
//! addresses below) unless a line says LIKELY:
//!
//! ```text
//! grenade_core           serialize 0x303DA0, deserialize 0x303F80
//!   u8   current_state   bit 0: in the physics world (+0x138 set),
//!                        bit 1: thrown (+0x13C m_explode_time_ms not -1),
//!                        bit 2: +0x144 (meaning unknown),
//!                        bit 3: exe patch 180's toxic cloud; no other bit
//!   bit 1:  u32 m_explode_time_ms, u32 m_id
//!   bit 3:  u32 the blast's ms, f32 x3 its centre (Toxic Smoke 441,
//!           technical_skills::smoke::Cloud; technical-skills.md)
//!   bit 0:  f32 x16 m_transform, f32 x3 linear_velocity,
//!           f32 x3 angular_velocity
//!
//! booby_trap_core        serialize 0x3052E0, deserialize 0x3053C0
//!   u8   m_trap_state    0 removed, 1 armed, 2 fired, 3 disarmed
//!                        (switch_to_state 0x305210's jump table of 4;
//!                        the names are 0.10b's booby_trap_state)
//!   not removed: u32 m_action_time_in_ms (delayed_action), f32 x16
//!           m_transform, u32 m_state_timer, u32 m_deploy_time_in_ms
//!   armed:  the usable object
//!
//! usable_object          serialize 0x2F8460, deserialize 0x2F84C0
//!   u8   m_usable_object_users.size()   at most 20 (an inline buffer of
//!                        20, 0xF3090, that a 21st overflows)
//!   u8 x N  owner.id     a place, dereferenced in the place table of 20
//!                        with no bound (0x2F8510)
//!
//! damage_zone_core       serialize 0x3193F0, deserialize 0x319470
//!   u32  m_last_hit_time_ms
//!   u8   m_hitting       a bool: the writer 0x80FA0 writes 0x00 or 0xFF
//!
//! resupply zone          its usable object only
//!
//! generic_anomaly_core   serialize 0x31AF20, deserialize 0x31B0A0
//!   artefacts_enabled (+0xC):
//!     u8  m_need_to_spawn_artefacts      a bool, 0x00 or 0xFF
//!     set: u32 m_next_artefact_spawn_time_ms
//!   f32  m_energy_current
//!   u8   current_state_index   0xFF none, else an index into m_states
//!                        (+0x68, sorted by state_prio 0x33C400), read
//!                        with no bound
//!   the current state (anomaly_state, serialize 0x31B1D0, deserialize
//!   0x31B230): u32 m_finish_time_ms, then each of its zone groups
//!   (zone_group, serialize 0x31B2A0, deserialize 0x31B390):
//!     not keep_all_zones_active (+0x1): u32 m_next_recharge_time, a
//!       current_byte_mask byte for each 8 zones (bit z: zone z is on;
//!       the writer sets no bit past the zones)
//!     each zone that is on: its damage_zone_core
//!   u8   events_mask     bit 0 m_was_zone_trigger_event (+0x78), bit 1
//!                        m_was_shoot_trigger_event (+0x79): select_state
//!                        0x31BA90 pairs them with a state's
//!                        zone_activity_trigger and shoot_trigger
//!                        (0x31BAD7, 0x31BAED); no other bit
//!   u32  m_random.seed()
//!   its artefact containers (artefact_container_core, serialize
//!   0x31C530, deserialize 0x31C5B0): the usable object; u8 the
//!   artefact's id (0xFF none, else an **unbounded** index into the
//!   world's artefacts, [core+0x18940], which are the map's anomalies'
//!   own, register_artefacts 0x31B8E0); u32 m_next_artefact_spawn_time_ms
//!   its own artefacts
//!
//! artefact               inventory_item::serialize 0x2FFDF0 /
//!                        deserialize 0x2FFF10, then artefact_base
//!                        serialize 0x313670 / deserialize 0x313760
//!   u16  m_amount        (an f32 m_condition for an item whose params'
//!                        +0x22A is clear; an artefact's is set: every
//!                        world reads so), at most its item's ([`Uses`])
//!   u8   player_id       0xFF none, else a place, then
//!   u8   player_profile_id   its kit: [[core+0x18458] + place*0x30 +
//!                        kit*4] with no bound, the place table of 20,
//!                        three kits with a player object
//!   when that kit has a player: u8 m_slot_id, its inventory slot, an
//!                        artefact slot 13..18 ([`ArtefactSlot`])
//!   u8   wear << 3 | m_state for 0..31 uses and a state below 8, else FF,
//!                        u16 use count, u8 m_state
//!                        0 free, 1 spawning in a container, 2 ready in
//!                        it, 3 taken, 4 active, 5 disabled, 6 dropped
//!                        (patch 78's ground copy, every kind), a Sponge's
//!                        own 7 armed and 8 exploded (exe patch 59: the two
//!                        past the others', as retail 0.69d0's 7 and 8 past
//!                        its 0..6)
//!   1, 2: u8 m_container_id; 1: u32 m_time_left_to_spawn
//!   else: u32 m_time_left_to_cool
//!   4: u32 reached       client patch 109's, written at 0x313735 and read
//!                        at 0x3137EC: the places Cascade's activation of
//!                        the copy reached ([`Places`]: no bit past the 20)
//!   6: 20 bytes of ground release (origin, floor and release time) or all FF
//!   u32  m_last_activation_time_ms
//!   4: what its core saves of its own, by its item's data.type (the
//!   artefact cook's switch 0x2EE95F):
//!     3 lifebone (0x312470 / 0x3124B0): u32 m_time_left_to_deactivate
//!     6 spring (0x3119A0 / 0x3119E0): u32 m_time_left_to_deactivate
//!     7 onyx (0x312A80 / 0x312AF0): u32 m_time_left_to_deactivate,
//!       f32 m_damage_to_absorb
//!     8 rattle: u32 m_time_left_to_deactivate
//!     13 coil (exe patch 59, the Rattle's object and slots): u32
//!       m_time_left_to_deactivate; its `reached` the places whose
//!       artefacts it disabled (docs/notes/coil.md)
//!   12 the Sponge (exe patch 59, `sp_serialize` / `sp_deserialize` after
//!   artefact_base's; never 4: its enable_active is none): in every state
//!   its own fields, as `sponge::record` reads them (m_explode_time_ms,
//!   m_is_pin_pulled, thrown() and in the air its motion, m_contact,
//!   m_zone_owner, m_throw_state_holds); exploded with its cloud on, then
//!   the zone's damage_zone_core and f32 x16, the cloud's transform
//! ```
//!
//! The artefact states (PROVEN where they are set): on_removed 0x313490
//! sets 0; spawning in a container (0x3134C0, from spawn_artefact) sets 1
//! with the container's id ([container+0x64], its constructor's argument
//! 0x31C44E) and the spawn time; tick 0x313200 turns 1 into 2 when the
//! time runs out; on_taken 0x313470 sets 3; end_active 0x313530 sets 3
//! after 4; tick sets 5 when its holder's player has [+0x33C] clear and
//! the stack is not empty, after its vtable +0x84 (LIKELY: its passive
//! effects off while the holder is down).
//!
//! The readers hold every field to what the game writes: a byte that
//! selects a state is one of its states, a bool 0x00 or 0xFF, a flags byte
//! has only its bits, a float is a number ([`Finite`]), an index is within
//! the table the reader has (a state of the anomaly, a place of the table
//! of 20, a kit of three, a zone of the group), a count within its buffer.
//! Any other value refuses the world, naming the field ([`ObjectFault`]).
//! What the match decides is checked over the views in [`objects`]: a user
//! past the roster or on two objects, an artefact id past the map's, an
//! owner whose kit has no player.
//!
//! An artefact's slot and amount reach its holder's inventory (PROVEN,
//! the clean exe): `inventory_item::deserialize` stores the slot byte at
//! +254h with no bound (0x2FFFB0), and when an activation ends
//! (`artefact_base::end_active` 0x313530) with the amount at 0, it calls
//! `inventory::remove_item` with that slot (0x31359D..0x3135A9), which
//! makes two virtual calls through `[inventory + slot*4 + 10Ch]` and writes
//! 0 there (0x2FC683..0x2FC6AA): past the 23 slots, a call through
//! whatever is there. The game puts an artefact only in its kit's artefact
//! slots (`inventory::take_artefact` 0x2FC850, the one way in, through
//! `set_item` 0x2FC620 or its eviction's shift; the setter `set_owner`
//! 0x243590 writes +250h and +254h together, `remove_item` 0 and 23), a
//! range `setup_from_profile` starts at a quick slot 13..18 and ends by
//! the quick slots' end, 19 (0x2FD1C3..0x2FD2A5, [`ArtefactSlot`]). Its
//! amount is set to its item's uses (`on_spawned` 0x3134C0, client patch
//! 109's Keeper gift the same) and only lowered after (`end_active`): [`Uses`].
//!
//! Left open (any value the field holds is taken), each because no reader
//! of the game indexes or dereferences with it (the clean exe):
//!
//! - an artefact's `m_container_id` (+284h): written by its constructor
//!   (0x31300B), `on_spawned` (0x313506), `deserialize` (0x313779,
//!   0x3137D3) and a container's take (0x31C8A4); read only by `serialize`
//!   (0x3136EC). No other byte access to +284h in the exe reads it (the two
//!   at 0x17D54E and 0x17D8CD are the renderer's own objects).
//! - a grenade's `m_id`: `deserialize` hands it to the grenade's start
//!   (vtable 0xA13FB8 +10h, 0x303B90), which stores it at +4 (0x303B9E;
//!   0x303FF4 when already thrown); only `serialize` reads it (0x303E37).
//!   None of the grenade's virtuals (0x303A60 tick, 0x303B20, 0x303B60
//!   explode, 0x303C10, 0x303D10, 0x303D50, 0x3041B0) reads +4.
//! - an anomaly's `m_random.seed()` (+1B8h of the anomaly): each use steps
//!   it (`x * 0x8088405 + 1`) and takes the high half of `x * n`, always
//!   below `n` (0x31B6CB, 0x31B7C8, 0x31B847, 0x31BA03).
//! - the u32 times: every reader compares them with the clock, subtracts,
//!   or converts them for display; none indexes, counts, divides or bounds
//!   a loop with one. Each field's slot, then its readers (other than its
//!   own `serialize`):
//!   - an artefact's `m_time_left_to_cool` (+28Ch): the tick 0x313213
//!     (subtract), `action` 0x313313 (compare with 0), the HUD's percent
//!     0x31389C (over the item's own cooldown +274h, a byte at 0x3138F4);
//!     `m_time_left_to_spawn` (+288h): the tick 0x313238, 0x31324C;
//!     `m_last_activation_time_ms` (+2A0h): `effect` 0x313350's argument
//!     (0x313860).
//!   - an active core's `m_time_left_to_deactivate` (spring +394h,
//!     lifebone +494h, onyx +F14h): its tick's saturating subtract
//!     (0x311890, 0x312170, 0x3127E0), compare (0x311992, 0x312462,
//!     0x312A50), and the HUD's seconds (0x311A6F, 0x31252F, 0x312B8F: a
//!     u16 stored at 0x311AB8).
//!   - a grenade's `m_explode_time_ms` (+14Ch): the tick's compare with the
//!     clock 0x303AEA, 0x3041DB (subtract, compare).
//!   - a trap's `m_action_time_in_ms` (core +260h): the tick 0x304DC1
//!     (compare with the clock), 0x304D6F (compare with -1); its
//!     `m_state_timer` (+268h): 0x304DDC..0x304DF9 (test, compare,
//!     subtract); its `m_deploy_time_in_ms` (+26Ch): no reader. (The
//!     +268h/+26Ch reads at 0x305E10..0x305FF2 are a trap set's vector.)
//!   - a damage zone's `m_last_hit_time_ms` (core +1CCh, its serializable
//!     at +130h): 0x319AB4, 0x319B01 (compare with -1, add its period,
//!     compare with the clock).
//!   - a zone group's `m_next_recharge_time` (+24h): the state's tick
//!     0x31BCEC (test, compare with the clock), 0x31C02D (compare with 0).
//!   - an anomaly state's `m_finish_time_ms` (+2Ch): 0x31BAAB (compare
//!     with 0), the state's tick 0x31BD0F..0x31BD16 (test, compare).
//!   - an anomaly's `m_next_artefact_spawn_time_ms` (+13Ch): 0x31B66B
//!     (compare with the clock).
//!   - a container's `m_next_artefact_spawn_time_ms` (+60h): the
//!     anomaly's spawn 0x31B764..0x31B77A (compare with the clock and the
//!     earliest so far).

use super::player_tail::QUICK_SLOTS;
use super::{Context, Item, Profile, Section};
use crate::reader::{Reader, Short};
use crate::{Finite, KITS, MAX_PLAYERS, Part, Place, Places, Reason, Refusal};

/// The list of objects a world's section holds, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Objects<'a> {
    /// The places' grenades and traps, in the list's order.
    pub held: &'a [Held],
    pub map: &'a Map<'a>,
}

/// A grenade or a trap a place's kit holds: one object of the list each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Grenade,
    Trap,
}

/// The map's objects in the list (its project's `client_objects`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map<'a> {
    /// The damage zones no anomaly's group names (an anomaly's zones are
    /// read by their anomaly: `generic_anomaly_core::resolve_links`
    /// 0x33C590 marks them and insert skips them).
    pub damage_zones: usize,
    pub resupply_zones: usize,
    pub anomalies: &'a [Anomaly<'a>],
}

impl Map<'_> {
    /// The world's artefacts table: every anomaly's own artefacts, in list
    /// order (`register_artefacts` 0x31B8E0), which a container's id names.
    pub fn artefacts(&self) -> usize {
        self.anomalies
            .iter()
            .filter_map(|anomaly| anomaly.artefacts)
            .map(|artefacts| artefacts.artefacts.len())
            .fold(0, usize::saturating_add)
    }
}

/// A map's `generic_anomaly_core`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anomaly<'a> {
    /// With `artefacts_enabled`: its containers and artefacts; without, it
    /// has neither and saves no `m_need_to_spawn_artefacts`.
    pub artefacts: Option<Artefacts<'a>>,
    /// Its `states`, in the game's order (sorted by `state_prio`).
    pub states: &'a [State<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Artefacts<'a> {
    /// `artefact_containers`.
    pub containers: usize,
    /// In the world's order: each of `artefacts[]` its `count` times.
    pub artefacts: &'a [ArtefactItem],
}

/// The item of one of an anomaly's artefacts, by its config.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtefactItem {
    /// Its core, by `data.type`.
    pub core: Artefact,
    /// By `data.amount`.
    pub uses: Uses,
}

/// An artefact item's `data.amount` as `artefact_base::artefact_base`
/// keeps it: its low 16 bits at +27Ch (0x3130B9..0x3130CD; -1 is 0xFFFF).
/// It bounds the artefact's `m_amount`, which nothing raises past it:
/// `on_spawned` 0x3134C0 sets it to the uses, 1 for 0xFFFF; `end_active`
/// 0x313530 takes one off each activation's end, none for 0xFFFF, and
/// below 0 it wraps to 0xFFFF (so an item of 0 uses holds any amount).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uses(u16);

impl Uses {
    /// The uses of an item whose `data.amount` is `amount`.
    pub const fn of_amount(amount: i32) -> Self {
        Self(amount as u16)
    }

    /// The least `m_amount` a held artefact of the item has: 1, but 0 for
    /// an item of 0 uses. An endless one is never lowered from the 1 it is
    /// given (`on_spawned` 0x3134C0, the Keeper gift), and a counted one at
    /// 0 leaves its kit in the same `end_active` (`remove_item`, which
    /// clears its owner). A held one at 0 would reach `remove_item` again
    /// at its next activation's end (0x313536 skips the decrement for
    /// 0xFFFF, 0x313598 calls it at 0), on a slot it may no longer hold.
    pub const fn least_held(self) -> u16 {
        match self.0 {
            0 => 0,
            _ => 1,
        }
    }

    /// The most `m_amount` an artefact of the item holds.
    pub const fn most(self) -> u16 {
        match self.0 {
            0xFFFF => 1,
            0 => u16::MAX,
            uses => uses,
        }
    }
}

/// An artefact's core, by its item's `data.type` (the artefact cook's
/// switch 0x2EE95F): what an active one saves of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Artefact {
    /// 3 (`artefact_lifebone_core`).
    Lifebone,
    /// 6 (`artefact_spring_core`).
    Spring,
    /// 7 (`artefact_onyx_core`).
    Onyx,
    /// 8 (patch 59, Rattle).
    Rattle,
    /// 13 (exe patch 59's Coil, items_dict 760): the Rattle's object and record.
    Coil,
    /// 12 (exe patch 59's Sponge, items_dict 758): saves its own fields in
    /// every state, and has the states 7 and 8 ([`ArtefactState`]).
    Sponge,
}

impl Artefact {
    /// What an untouched artefact of it (free, never activated) saves after
    /// artefact_base's record: the Sponge's fields unarmed (`sponge::record`'s
    /// writer of a held one).
    pub fn untouched_own(self, out: &mut impl Extend<u8>) {
        match self {
            Artefact::Lifebone | Artefact::Spring | Artefact::Onyx | Artefact::Rattle | Artefact::Coil => {}
            Artefact::Sponge => sponge::record::write_bytes(&sponge::record::Saved::Held { base: 0 }, out),
        }
    }

    /// The core an active one has: none for the Sponge, which is never
    /// active.
    fn activated(self) -> Option<Activated> {
        match self {
            Artefact::Lifebone => Some(Activated::Lifebone),
            Artefact::Spring => Some(Activated::Spring),
            Artefact::Onyx => Some(Activated::Onyx),
            Artefact::Rattle => Some(Activated::Rattle),
            Artefact::Coil => Some(Activated::Coil),
            Artefact::Sponge => None,
        }
    }
}

/// The kinds of artefact that are ever active (state 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Activated {
    Rattle,
    Coil,
    Lifebone,
    Spring,
    Onyx,
}

/// An anomaly's state: its zone groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State<'a> {
    pub groups: &'a [Group],
}

/// A zone group of a state, with its zone count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// `keep_all_zones_active`: every zone is on while the state is.
    KeepAll { zones: usize },
    /// Its zones turn on and off: a recharge time and a bit for each zone
    /// are saved.
    Switched { zones: usize },
}

/// Why bytes are no object of the list: where (in the message) and what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectFault {
    Short(Short),
    /// A field (a byte, or a Sponge's u32) is none of the values it takes.
    Value {
        at: usize,
        field: &'static str,
        value: u32,
    },
    /// A float is no number.
    NotNumber {
        at: usize,
        field: &'static str,
    },
    /// An artefact's `m_amount` outside what its item and its holder allow
    /// ([`Uses::least_held`], [`Uses::most`]).
    Amount {
        at: usize,
        amount: u16,
        least: u16,
        most: u16,
    },
}

impl ObjectFault {
    /// Where in the message it is.
    pub fn at(self) -> usize {
        match self {
            ObjectFault::Short(short) => short.at,
            ObjectFault::Value { at, .. }
            | ObjectFault::NotNumber { at, .. }
            | ObjectFault::Amount { at, .. } => at,
        }
    }
}

impl From<Short> for ObjectFault {
    fn from(short: Short) -> Self {
        ObjectFault::Short(short)
    }
}

impl core::fmt::Display for ObjectFault {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match *self {
            ObjectFault::Short(short) => write!(f, "cut short at {}", short.at),
            ObjectFault::Value { at, field, value } => {
                write!(
                    f,
                    "its {field} at {at} is {value:#04x}, which the game never writes"
                )
            }
            ObjectFault::NotNumber { at, field } => write!(f, "its {field} at {at} is no number"),
            ObjectFault::Amount {
                at,
                amount,
                least,
                most,
            } => write!(
                f,
                "its m_amount at {at} is {amount}, outside the {least} to {most} it holds"
            ),
        }
    }
}

/// The next byte, as `parse` makes it its field's value, or a fault
/// naming the field.
fn byte<T>(
    reader: &mut Reader,
    field: &'static str,
    parse: impl FnOnce(u8) -> Option<T>,
) -> Result<T, ObjectFault> {
    let at = reader.at();
    let value = reader.u8()?;
    parse(value).ok_or(ObjectFault::Value {
        at,
        field,
        value: value.into(),
    })
}

/// A bool as the game's writer puts it (0x80FA0): 0x00 or 0xFF.
fn flag(reader: &mut Reader, field: &'static str) -> Result<bool, ObjectFault> {
    byte(reader, field, |value| match value {
        0x00 => Some(false),
        0xFF => Some(true),
        _ => None,
    })
}

/// A byte of flags that has no bit but `known`'s.
fn bits(reader: &mut Reader, field: &'static str, known: u8) -> Result<u8, ObjectFault> {
    byte(reader, field, |value| {
        (value & !known == 0).then_some(value)
    })
}

/// An active artefact's places Cascade reached: the 20 places' bits of a little-endian u32, its
/// third byte's high half and its fourth byte none (a fault names the byte).
fn reached(reader: &mut Reader) -> Result<Places, ObjectFault> {
    let (first, second) = (reader.u8()?, reader.u8()?);
    let third = byte(reader, "reached", |value| (value < 0x10).then_some(value))?;
    let fourth = byte(reader, "reached", |value| (value == 0).then_some(value))?;
    let mask = u32::from_le_bytes([first, second, third, fourth]);
    Places::new(mask).ok_or(ObjectFault::Value { at: reader.at(), field: "reached", value: third.into() })
}

fn number(reader: &mut Reader, field: &'static str) -> Result<Finite, ObjectFault> {
    let at = reader.at();
    Finite::of_bits(reader.f32_bits()?).ok_or(ObjectFault::NotNumber { at, field })
}

fn numbers<const N: usize>(
    reader: &mut Reader,
    field: &'static str,
) -> Result<[Finite; N], ObjectFault> {
    let mut floats = [Finite::ZERO; N];
    for float in &mut floats {
        *float = number(reader, field)?;
    }
    Ok(floats)
}

/// A place as an object names it (a player's `id`): one of the game's
/// place table of 20.
fn read_place(reader: &mut Reader, field: &'static str) -> Result<Place, ObjectFault> {
    byte(reader, field, Place::new)
}

/// A kit of a place (`player_profile_id`): one of its three player
/// objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kit(u8);

impl Kit {
    pub fn get(self) -> u8 {
        self.0
    }
}

/// A user of a usable object: its place and where it is in the message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct User {
    at: usize,
    place: Place,
}

impl User {
    pub fn at(self) -> usize {
        self.at
    }

    pub fn place(self) -> Place {
        self.place
    }
}

/// A `usable_object`'s users (`m_usable_object_users`), at most 20.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsableObject {
    /// Where the first user is.
    at: usize,
    count: u8,
    users: [Place; MAX_PLAYERS],
}

impl UsableObject {
    fn read(reader: &mut Reader) -> Result<Self, ObjectFault> {
        let count = byte(reader, "m_usable_object_users.size()", |count| {
            (usize::from(count) <= MAX_PLAYERS).then_some(count)
        })?;
        let at = reader.at();
        let mut users = [Place::FIRST; MAX_PLAYERS];
        for user in users.iter_mut().take(usize::from(count)) {
            *user = read_place(reader, "owner.id")?;
        }
        Ok(Self { at, count, users })
    }

    pub fn users(&self) -> impl Iterator<Item = User> + '_ {
        let at = self.at;
        self.users
            .iter()
            .take(usize::from(self.count))
            .zip(at..)
            .map(|(&place, at)| User { at, place })
    }
}

/// A grenade's `grenade_core`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrenadeCore {
    thrown: Option<Thrown>,
    cloud: Option<technical_skills::smoke::Cloud>,
    motion: Option<Motion>,
    flag_144: bool,
}

/// What a thrown grenade saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thrown {
    explode_time_ms: u32,
    id: u32,
}

impl Thrown {
    /// `m_explode_time_ms`: when it goes off.
    pub fn explode_time_ms(&self) -> u32 {
        self.explode_time_ms
    }

    /// `m_id` (the writer's name; what it identifies is unknown).
    pub fn id(&self) -> u32 {
        self.id
    }
}

/// Where a body in the physics world is and how it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    transform: [Finite; 16],
    linear_velocity: [Finite; 3],
    angular_velocity: [Finite; 3],
}

impl Motion {
    fn read(reader: &mut Reader) -> Result<Self, ObjectFault> {
        Ok(Self {
            transform: numbers(reader, "m_transform")?,
            linear_velocity: numbers(reader, "linear_velocity")?,
            angular_velocity: numbers(reader, "angular_velocity")?,
        })
    }

    /// `m_transform`, a 4x4 matrix by rows.
    pub fn transform(&self) -> [Finite; 16] {
        self.transform
    }

    pub fn linear_velocity(&self) -> [Finite; 3] {
        self.linear_velocity
    }

    pub fn angular_velocity(&self) -> [Finite; 3] {
        self.angular_velocity
    }
}

impl GrenadeCore {
    const IN_PHYSICS: u8 = 1;
    const THROWN: u8 = 2;
    const FLAG_144: u8 = 4;
    /// Exe patch 180's: a toxic cloud follows the thrown fields.
    const CLOUD: u8 = 8;

    fn read(reader: &mut Reader) -> Result<Self, ObjectFault> {
        let state = bits(
            reader,
            "grenade current_state",
            Self::IN_PHYSICS | Self::THROWN | Self::FLAG_144 | Self::CLOUD,
        )?;
        let thrown = if state & Self::THROWN != 0 {
            Some(Thrown {
                explode_time_ms: reader.u32()?,
                id: reader.u32()?,
            })
        } else {
            None
        };
        let cloud = if state & Self::CLOUD != 0 {
            let at = reader.at();
            let mut bytes = [0; technical_skills::smoke::Cloud::BYTES];
            for byte in &mut bytes {
                *byte = reader.u8()?;
            }
            let centre = ObjectFault::NotNumber {
                at: at.saturating_add(4),
                field: "toxic cloud centre",
            };
            Some(technical_skills::smoke::Cloud::parse(bytes).ok_or(centre)?)
        } else {
            None
        };
        let motion = if state & Self::IN_PHYSICS != 0 {
            Some(Motion::read(reader)?)
        } else {
            None
        };
        Ok(Self {
            thrown,
            cloud,
            motion,
            flag_144: state & Self::FLAG_144 != 0,
        })
    }

    /// Set when it was thrown (bit 1 of `current_state`).
    pub fn thrown(&self) -> Option<Thrown> {
        self.thrown
    }

    /// Exe patch 180's toxic cloud kept on it since its last blast (bit 3).
    pub fn cloud(&self) -> Option<technical_skills::smoke::Cloud> {
        self.cloud
    }

    /// Set while it is in the physics world (bit 0).
    pub fn motion(&self) -> Option<Motion> {
        self.motion
    }

    /// Bit 2: the grenade core's bool at +0x144 (meaning unknown; no code
    /// of `grenade_core` but its serializers reads it).
    pub fn flag_144(&self) -> bool {
        self.flag_144
    }
}

/// A trap's `m_trap_state` (0.10b's `booby_trap_state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapState {
    Removed,
    Armed,
    Fired,
    Disarmed,
}

impl TrapState {
    fn of(byte: u8) -> Option<Self> {
        Some(match byte {
            0 => TrapState::Removed,
            1 => TrapState::Armed,
            2 => TrapState::Fired,
            3 => TrapState::Disarmed,
            _ => return None,
        })
    }
}

/// What a trap that is not removed saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedTrap {
    action_time_ms: u32,
    transform: [Finite; 16],
    state_timer: u32,
    deploy_time_ms: u32,
}

impl PlacedTrap {
    fn read(reader: &mut Reader) -> Result<Self, ObjectFault> {
        Ok(Self {
            action_time_ms: reader.u32()?,
            transform: numbers(reader, "m_transform")?,
            state_timer: reader.u32()?,
            deploy_time_ms: reader.u32()?,
        })
    }

    /// Its `delayed_action`'s `m_action_time_in_ms`.
    pub fn action_time_ms(&self) -> u32 {
        self.action_time_ms
    }

    /// `m_transform`, a 4x4 matrix by rows.
    pub fn transform(&self) -> [Finite; 16] {
        self.transform
    }

    /// `m_state_timer`.
    pub fn state_timer(&self) -> u32 {
        self.state_timer
    }

    /// `m_deploy_time_in_ms`.
    pub fn deploy_time_ms(&self) -> u32 {
        self.deploy_time_ms
    }
}

/// A trap's `booby_trap_core`, by its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoobyTrapCore {
    Removed,
    /// Set and waiting: the players disarming it are its users.
    Armed {
        placed: PlacedTrap,
        usable: UsableObject,
    },
    Fired(PlacedTrap),
    Disarmed(PlacedTrap),
}

impl BoobyTrapCore {
    fn read(reader: &mut Reader) -> Result<Self, ObjectFault> {
        Ok(match byte(reader, "m_trap_state", TrapState::of)? {
            TrapState::Removed => BoobyTrapCore::Removed,
            TrapState::Armed => BoobyTrapCore::Armed {
                placed: PlacedTrap::read(reader)?,
                usable: UsableObject::read(reader)?,
            },
            TrapState::Fired => BoobyTrapCore::Fired(PlacedTrap::read(reader)?),
            TrapState::Disarmed => BoobyTrapCore::Disarmed(PlacedTrap::read(reader)?),
        })
    }

    pub fn state(&self) -> TrapState {
        match self {
            BoobyTrapCore::Removed => TrapState::Removed,
            BoobyTrapCore::Armed { .. } => TrapState::Armed,
            BoobyTrapCore::Fired(_) => TrapState::Fired,
            BoobyTrapCore::Disarmed(_) => TrapState::Disarmed,
        }
    }

    pub fn placed(&self) -> Option<PlacedTrap> {
        match *self {
            BoobyTrapCore::Removed => None,
            BoobyTrapCore::Armed { placed, .. }
            | BoobyTrapCore::Fired(placed)
            | BoobyTrapCore::Disarmed(placed) => Some(placed),
        }
    }
}

/// A `damage_zone_core`: a map's lone one, or a zone of an anomaly's group
/// that is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageZoneCore {
    last_hit_time_ms: u32,
    hitting: bool,
}

impl DamageZoneCore {
    fn read(reader: &mut Reader) -> Result<Self, ObjectFault> {
        Ok(Self {
            last_hit_time_ms: reader.u32()?,
            hitting: flag(reader, "m_hitting")?,
        })
    }

    /// `m_last_hit_time_ms`.
    pub fn last_hit_time_ms(&self) -> u32 {
        self.last_hit_time_ms
    }

    /// `m_hitting`.
    pub fn hitting(&self) -> bool {
        self.hitting
    }
}

/// A resupply zone: its usable object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResupplyZoneCore {
    usable: UsableObject,
}

impl ResupplyZoneCore {
    pub fn usable(&self) -> &UsableObject {
        &self.usable
    }
}

/// What a run of records of one kind is read by, one record each: a count
/// (each record alike) or the list's entries (one each).
trait Layouts: Copy {
    type Layout;
    fn next(&mut self) -> Option<Self::Layout>;
}

impl Layouts for usize {
    type Layout = ();
    fn next(&mut self) -> Option<()> {
        *self = self.checked_sub(1)?;
        Some(())
    }
}

impl<T: Copy> Layouts for &[T] {
    type Layout = T;
    fn next(&mut self) -> Option<T> {
        let (first, rest) = self.split_first()?;
        *self = rest;
        Some(*first)
    }
}

// Every kind can belong to a map anomaly or to Keeper. Only an anomaly with
// containers can put a copy in the spawning or ready state.
impl Layouts for Artefacts<'_> {
    type Layout = (ArtefactItem, usize);

    fn next(&mut self) -> Option<Self::Layout> {
        Some((self.artefacts.next()?, self.containers))
    }
}

/// A run of records, each read and checked once by its reader and read
/// again, by the same reader, as it is handed out (so no list is kept).
#[derive(Clone, Copy, Debug)]
struct Run<'a, L> {
    reader: Reader<'a>,
    layouts: L,
}

type ReadOne<'a, T, L> = fn(&mut Reader<'a>, <L as Layouts>::Layout) -> Result<T, ObjectFault>;

impl<'a, L: Layouts> Run<'a, L> {
    fn read<T>(
        reader: &mut Reader<'a>,
        layouts: L,
        read: ReadOne<'a, T, L>,
    ) -> Result<Self, ObjectFault> {
        let start = *reader;
        let mut each = layouts;
        while let Some(layout) = each.next() {
            read(reader, layout)?;
        }
        Ok(Self {
            reader: start,
            layouts,
        })
    }

    /// The next record: the reader read it before, so it reads again.
    fn next<T>(&mut self, read: ReadOne<'a, T, L>) -> Option<T> {
        let layout = self.layouts.next()?;
        read(&mut self.reader, layout).ok()
    }
}

/// Damage zones that are on, in order.
#[derive(Clone, Copy, Debug)]
pub struct DamageZoneCores<'a>(Run<'a, usize>);

impl Iterator for DamageZoneCores<'_> {
    type Item = DamageZoneCore;
    fn next(&mut self) -> Option<DamageZoneCore> {
        self.0.next(|reader, ()| DamageZoneCore::read(reader))
    }
}

/// A switched group's `current_byte_mask` bytes: bit z of byte z/8 is zone
/// z, and no bit past the group's zones is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneMask<'a> {
    bytes: &'a [u8],
    zones: usize,
}

impl<'a> ZoneMask<'a> {
    fn read(reader: &mut Reader<'a>, zones: usize) -> Result<Self, ObjectFault> {
        let at = reader.at();
        let bytes = reader.take(zones.div_ceil(8))?;
        for ((index, &value), at) in bytes.iter().enumerate().zip(at..) {
            let held = zones.saturating_sub(index.saturating_mul(8)).min(8);
            let mask = 1u16
                .checked_shl(held as u32)
                .map_or(0xFF, |bit| bit.wrapping_sub(1));
            if u16::from(value) & !mask != 0 {
                return Err(ObjectFault::Value {
                    at,
                    field: "current_byte_mask",
                    value: value.into(),
                });
            }
        }
        Ok(Self { bytes, zones })
    }

    /// The group's zone count.
    pub fn zones(&self) -> usize {
        self.zones
    }

    /// Whether zone `zone` is on.
    pub fn is_on(&self, zone: usize) -> bool {
        self.bytes
            .get(zone / 8)
            .is_some_and(|&bits| bits & (1 << (zone % 8)) != 0)
    }

    /// How many zones are on.
    pub fn on(&self) -> usize {
        self.bytes
            .iter()
            .map(|bits| bits.count_ones() as usize)
            .fold(0, usize::saturating_add)
    }
}

/// A `zone_group` of the anomaly's current state.
#[derive(Clone, Copy, Debug)]
pub enum ZoneGroup<'a> {
    /// `keep_all_zones_active`: every zone, each on.
    KeepAll { zones: DamageZoneCores<'a> },
    Switched {
        next_recharge_time: u32,
        mask: ZoneMask<'a>,
        /// The zones that are on, in zone order.
        zones: DamageZoneCores<'a>,
    },
}

impl<'a> ZoneGroup<'a> {
    fn read(reader: &mut Reader<'a>, group: Group) -> Result<Self, ObjectFault> {
        let zones = |reader: &mut Reader<'a>, on| {
            Run::read(reader, on, |reader, ()| DamageZoneCore::read(reader)).map(DamageZoneCores)
        };
        Ok(match group {
            Group::KeepAll { zones: count } => ZoneGroup::KeepAll {
                zones: zones(reader, count)?,
            },
            Group::Switched { zones: count } => {
                let next_recharge_time = reader.u32()?;
                let mask = ZoneMask::read(reader, count)?;
                ZoneGroup::Switched {
                    next_recharge_time,
                    mask,
                    zones: zones(reader, mask.on())?,
                }
            }
        })
    }

    /// The zones that are on, in zone order.
    pub fn zones(&self) -> DamageZoneCores<'a> {
        match *self {
            ZoneGroup::KeepAll { zones } | ZoneGroup::Switched { zones, .. } => zones,
        }
    }
}

/// The groups of the anomaly's current state, in its order.
#[derive(Clone, Copy, Debug)]
pub struct ZoneGroups<'a>(Run<'a, &'a [Group]>);

impl<'a> Iterator for ZoneGroups<'a> {
    type Item = ZoneGroup<'a>;
    fn next(&mut self) -> Option<ZoneGroup<'a>> {
        self.0.next(ZoneGroup::read)
    }
}

/// An anomaly's current `anomaly_state`.
#[derive(Clone, Copy, Debug)]
pub struct AnomalyState<'a> {
    index: u8,
    finish_time_ms: u32,
    groups: ZoneGroups<'a>,
}

impl<'a> AnomalyState<'a> {
    /// Its index in the anomaly's states (within them).
    pub fn index(&self) -> u8 {
        self.index
    }

    /// `m_finish_time_ms`.
    pub fn finish_time_ms(&self) -> u32 {
        self.finish_time_ms
    }

    pub fn groups(&self) -> ZoneGroups<'a> {
        self.groups
    }
}

/// The artefact id a container holds: an index into the world's
/// artefacts, which the match bounds ([`objects`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtefactId {
    at: usize,
    id: u8,
}

impl ArtefactId {
    pub fn at(self) -> usize {
        self.at
    }

    pub fn get(self) -> u8 {
        self.id
    }
}

/// An anomaly's `artefact_container_core`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtefactContainerCore {
    usable: UsableObject,
    artefact: Option<ArtefactId>,
    next_artefact_spawn_time_ms: u32,
}

impl ArtefactContainerCore {
    fn read(reader: &mut Reader) -> Result<Self, ObjectFault> {
        let usable = UsableObject::read(reader)?;
        let at = reader.at();
        let artefact = match reader.u8()? {
            0xFF => None,
            id => Some(ArtefactId { at, id }),
        };
        Ok(Self {
            usable,
            artefact,
            next_artefact_spawn_time_ms: reader.u32()?,
        })
    }

    pub fn usable(&self) -> &UsableObject {
        &self.usable
    }

    /// `m_artefact`'s id, if it holds one.
    pub fn artefact(&self) -> Option<ArtefactId> {
        self.artefact
    }

    /// `m_next_artefact_spawn_time_ms`.
    pub fn next_artefact_spawn_time_ms(&self) -> u32 {
        self.next_artefact_spawn_time_ms
    }
}

/// An anomaly's containers, in its order.
#[derive(Clone, Copy, Debug)]
pub struct ArtefactContainerCores<'a>(Run<'a, usize>);

impl Iterator for ArtefactContainerCores<'_> {
    type Item = ArtefactContainerCore;
    fn next(&mut self) -> Option<ArtefactContainerCore> {
        self.0
            .next(|reader, ()| ArtefactContainerCore::read(reader))
    }
}

/// The kit an artefact is in: a place's kit, and the slot it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    at: usize,
    place: Place,
    kit: Kit,
    slot: ArtefactSlot,
}

/// An owned artefact's `m_slot_id`: one of the inventory slots a kit's
/// artefacts take, 13..18 (the module doc; the player state's inventory
/// header holds its own range to the same, `QUICK_SLOTS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtefactSlot(u8);

impl ArtefactSlot {
    fn new(slot: u8) -> Option<Self> {
        QUICK_SLOTS.contains(&slot).then_some(Self(slot))
    }

    /// The inventory slot, 13..18.
    pub fn get(self) -> u8 {
        self.0
    }
}

impl Owner {
    /// Where the owner's place is in the message.
    pub fn at(self) -> usize {
        self.at
    }

    /// `player_id`.
    pub fn place(self) -> Place {
        self.place
    }

    /// `player_profile_id`.
    pub fn kit(self) -> Kit {
        self.kit
    }

    /// `m_slot_id`, the inventory slot it is in.
    pub fn slot(self) -> ArtefactSlot {
        self.slot
    }
}

/// What an active artefact's core saves of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveCore {
    Rattle { time_left_to_deactivate: u32 },
    Coil { time_left_to_deactivate: u32 },
    Lifebone {
        time_left_to_deactivate: u32,
    },
    Spring {
        time_left_to_deactivate: u32,
    },
    Onyx {
        time_left_to_deactivate: u32,
        damage_to_absorb: Finite,
    },
}

impl ActiveCore {
    fn read(reader: &mut Reader, core: Activated) -> Result<Self, ObjectFault> {
        let time_left_to_deactivate = reader.u32()?;
        Ok(match core {
            Activated::Rattle => ActiveCore::Rattle { time_left_to_deactivate },
            Activated::Coil => ActiveCore::Coil { time_left_to_deactivate },
            Activated::Lifebone => ActiveCore::Lifebone {
                time_left_to_deactivate,
            },
            Activated::Spring => ActiveCore::Spring {
                time_left_to_deactivate,
            },
            Activated::Onyx => ActiveCore::Onyx {
                time_left_to_deactivate,
                damage_to_absorb: number(reader, "m_damage_to_absorb")?,
            },
        })
    }

    /// `m_time_left_to_deactivate`.
    pub fn time_left_to_deactivate(&self) -> u32 {
        match *self {
            ActiveCore::Rattle { time_left_to_deactivate }
            | ActiveCore::Coil { time_left_to_deactivate }
            | ActiveCore::Lifebone {
                time_left_to_deactivate,
            }
            | ActiveCore::Spring {
                time_left_to_deactivate,
            }
            | ActiveCore::Onyx {
                time_left_to_deactivate,
                ..
            } => time_left_to_deactivate,
        }
    }
}

/// An artefact's `m_state`, with what each saves (the module doc).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArtefactState {
    /// 0: neither in a container nor in a kit.
    Free { time_left_to_cool: u32 },
    /// 1: growing in a container.
    Spawning {
        container_id: u8,
        time_left_to_spawn: u32,
    },
    /// 2: grown, in its container.
    Ready { container_id: u8 },
    /// 3: in a kit.
    Taken { time_left_to_cool: u32 },
    /// 4: in a kit, its active effect on; `reached`: the teammates its
    /// activation shared it with (client patch 109, Cascade), who keep it
    /// to its end.
    Active {
        time_left_to_cool: u32,
        reached: Places,
        core: ActiveCore,
    },
    /// 5: its holder's player down (LIKELY, the module doc).
    Disabled { time_left_to_cool: u32 },
    /// 6: patch 78's ground copy, of every kind (a Sponge's unarmed). A missing release is saved
    /// as twenty FF bytes.
    Dropped { time_left_to_cool: u32, release: Option<artefact_carry::ground::Drop> },
    /// 7, a Sponge's only (exe patch 59): armed, its pin pulled.
    Armed {
        time_left_to_cool: u32,
        sponge: SpongeArmed,
    },
    /// 8, a Sponge's only: exploded.
    Exploded {
        time_left_to_cool: u32,
        sponge: SpongeExploded,
    },
}

/// An armed Sponge: in its holder's hand, or thrown (its body in the
/// physics world).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpongeArmed {
    InHand(sponge::machine::Armed),
    InAir(sponge::machine::Armed, sponge::record::Motion),
}

/// An exploded Sponge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpongeExploded {
    /// Its damage zone on: the zone's record and the cloud's transform
    /// follow its fields.
    Cloud {
        cloud: sponge::machine::Cloud,
        zone: DamageZoneCore,
        transform: [f32; 16],
    },
    /// Its cloud over while a throw state still holds it.
    Spent,
}

/// The `m_state` byte of an artefact of its kind, before what its state
/// saves.
#[derive(Clone, Copy)]
enum StateByte {
    Free,
    Spawning,
    Ready,
    Taken,
    Active(Activated),
    Disabled,
    Dropped,
    Armed,
    Exploded,
}

impl StateByte {
    /// The state `byte` names for an artefact of `kind`: 7 and 8 are a Sponge's only, 6 is the
    /// ground copy of every kind.
    fn of(byte: u8, kind: Artefact) -> Option<Self> {
        let sponge = kind == Artefact::Sponge;
        Some(match byte {
            0 => StateByte::Free,
            1 => StateByte::Spawning,
            2 => StateByte::Ready,
            3 => StateByte::Taken,
            4 => StateByte::Active(kind.activated()?),
            5 => StateByte::Disabled,
            artefact_carry::ground::STATE => StateByte::Dropped,
            sponge::record::STATE_ARMED if sponge => StateByte::Armed,
            sponge::record::STATE_EXPLODED if sponge => StateByte::Exploded,
            _ => return None,
        })
    }
}

/// A `sponge::record` fault at `at` in the message.
fn sponge_fault(at: usize, fault: sponge::record::Fault) -> ObjectFault {
    use sponge::record::Fault;
    match fault {
        Fault::Short { at: short } => ObjectFault::Short(Short {
            at: at.saturating_add(short),
            wanted: 1,
        }),
        Fault::Value {
            at: value_at,
            field,
            value,
        } => ObjectFault::Value {
            at: at.saturating_add(value_at),
            field,
            value,
        },
        Fault::NotNumber { at: number_at, field } => ObjectFault::NotNumber {
            at: at.saturating_add(number_at),
            field,
        },
    }
}

/// One independent cloud left behind by a throw with Sponge II.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpongeGas {
    pub index: sponge::gas::Index,
    pub gas: sponge::gas::Gas,
    pub zone: DamageZoneCore,
}

impl SpongeGas {
    fn read(reader: &mut Reader, index: sponge::gas::Index) -> Result<Self, ObjectFault> {
        let at = reader.at();
        let (gas, len) = sponge::record::parse_gas(reader.rest()).map_err(|fault| sponge_fault(at, fault))?;
        reader.skip(len)?;
        Ok(Self { index, gas, zone: DamageZoneCore::read(reader)? })
    }
}

impl Layouts for sponge::gas::Mask {
    type Layout = sponge::gas::Index;
    fn next(&mut self) -> Option<Self::Layout> { Iterator::next(self) }
}

/// The live zones, in the same order the game ticks them.
#[derive(Clone, Copy, Debug)]
pub struct SpongeClouds<'a>(Run<'a, sponge::gas::Mask>);

impl Iterator for SpongeClouds<'_> {
    type Item = SpongeGas;
    fn next(&mut self) -> Option<Self::Item> { self.0.next(SpongeGas::read) }
}

impl PartialEq for SpongeClouds<'_> {
    fn eq(&self, other: &Self) -> bool { Iterator::eq(*self, *other) }
}

/// A Sponge's own fields after artefact_base's record of state `base`
/// (`sponge::record::parse`, the format's one definition).
fn sponge_own<'a>(reader: &mut Reader<'a>, base: u8) -> Result<(sponge::record::Saved, SpongeClouds<'a>), ObjectFault> {
    let at = reader.at();
    let (saved, mask, len) =
        sponge::record::parse(base, reader.rest()).map_err(|fault| sponge_fault(at, fault))?;
    reader.skip(len)?;
    let clouds = SpongeClouds(Run::read(reader, mask, SpongeGas::read)?);
    Ok((saved, clouds))
}

/// The cloud's transform after a cloud's zone record.
fn cloud_transform(reader: &mut Reader) -> Result<[f32; 16], ObjectFault> {
    let at = reader.at();
    let (transform, len) = sponge::record::parse_cloud_transform(reader.rest())
        .map_err(|fault| sponge_fault(at, fault))?;
    reader.skip(len)?;
    Ok(transform)
}

/// `sponge::record::parse` answered a sponge of another state than the
/// base's `m_state` (it never does): the state byte is refused.
fn other_state(at: usize, base: u8) -> ObjectFault {
    ObjectFault::Value {
        at,
        field: "artefact m_state",
        value: base.into(),
    }
}

/// An anomaly's artefact: its `inventory_item`, its `artefact_base` and,
/// active, its core's own; a Sponge's own fields in its state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtefactBase<'a> {
    sponge_clouds: Option<SpongeClouds<'a>>,
    wear: super::ArtefactWear,
    amount: u16,
    owner: Option<Owner>,
    state: ArtefactState,
    last_activation_time_ms: u32,
}

impl<'a> ArtefactBase<'a> {
    fn read(reader: &mut Reader<'a>, (item, containers): (ArtefactItem, usize)) -> Result<Self, ObjectFault> {
        let amount_at = reader.at();
        let amount = reader.u16()?;
        let at = reader.at();
        let place = byte(reader, "player_id", |place| match place {
            0xFF => Some(None),
            place => Place::new(place).map(Some),
        })?;
        let owner = match place {
            None => None,
            Some(place) => {
                let kit = byte(reader, "player_profile_id", |kit| {
                    (usize::from(kit) < KITS).then_some(Kit(kit))
                })?;
                // The slot follows when the kit has a player: a world names
                // no other owner ([`objects`] holds it to one).
                let slot = byte(reader, "m_slot_id", ArtefactSlot::new)?;
                Some(Owner {
                    at,
                    place,
                    kit,
                    slot,
                })
            }
        };
        // Free or in a container: 0 to its uses; held: at least one.
        let least = match owner {
            Some(_) => item.uses.least_held(),
            None => 0,
        };
        let most = item.uses.most();
        if !(least..=most).contains(&amount) {
            return Err(ObjectFault::Amount {
                at: amount_at,
                amount,
                least,
                most,
            });
        }
        // A state that is not in a container saves its cooldown; the
        // activation time follows every state, an active one's core after,
        // a Sponge's own fields after that.
        let cooling = |reader: &mut Reader| -> Result<(u32, u32), ObjectFault> {
            Ok((reader.u32()?, reader.u32()?))
        };
        let at = reader.at();
        let tag = reader.u8()?;
        let (raw_state, wear) = if tag == super::ArtefactWear::EXTENDED {
            let wear = super::ArtefactWear::new(reader.u16()?);
            let state = reader.u8()?;
            if wear.inline(state).is_some() {
                return Err(ObjectFault::Value { at, field: "extended artefact wear", value: tag.into() });
            }
            (state, wear)
        } else { super::ArtefactWear::from_inline(tag) };
        let state_byte = StateByte::of(raw_state, item.core)
            .filter(|state| match state {
                StateByte::Spawning | StateByte::Ready => containers > 0 && wear == super::ArtefactWear::FRESH,
                _ => true,
            })
            .ok_or(ObjectFault::Value { at, field: "artefact m_state", value: raw_state.into() })?;
        let mut sponge_clouds = None;
        let mut read_sponge = |reader: &mut Reader<'a>| {
            let (saved, clouds) = sponge_own(reader, raw_state)?;
            sponge_clouds = Some(clouds);
            Ok::<_, ObjectFault>(saved)
        };
        let (state, last_activation_time_ms) =
            match state_byte {
                StateByte::Free => {
                    let (time_left_to_cool, last) = cooling(reader)?;
                    (ArtefactState::Free { time_left_to_cool }, last)
                }
                // The container id is any byte: the game only stores it and
                // writes it back (read only by serialize 0x3136EC; the
                // module doc lists its writers).
                StateByte::Spawning => {
                    let state = ArtefactState::Spawning {
                        container_id: reader.u8()?,
                        time_left_to_spawn: reader.u32()?,
                    };
                    (state, reader.u32()?)
                }
                StateByte::Ready => {
                    let state = ArtefactState::Ready {
                        container_id: reader.u8()?,
                    };
                    (state, reader.u32()?)
                }
                StateByte::Taken => {
                    let (time_left_to_cool, last) = cooling(reader)?;
                    (ArtefactState::Taken { time_left_to_cool }, last)
                }
                StateByte::Active(activated) => {
                    let time_left_to_cool = reader.u32()?;
                    let reached = reached(reader)?;
                    let last = reader.u32()?;
                    let core = ActiveCore::read(reader, activated)?;
                    let state = ArtefactState::Active {
                        time_left_to_cool,
                        reached,
                        core,
                    };
                    (state, last)
                }
                StateByte::Armed => {
                    let (time_left_to_cool, last) = cooling(reader)?;
                    use sponge::record::Saved;
                    let sponge = match read_sponge(reader)? {
                        Saved::InHand(armed) => SpongeArmed::InHand(armed),
                        Saved::InAir(armed, motion) => SpongeArmed::InAir(armed, motion),
                        Saved::Held { .. } | Saved::Cloud(_) | Saved::Spent => {
                            return Err(other_state(at, raw_state));
                        }
                    };
                    let state = ArtefactState::Armed {
                        time_left_to_cool,
                        sponge,
                    };
                    (state, last)
                }
                StateByte::Exploded => {
                    let (time_left_to_cool, last) = cooling(reader)?;
                    use sponge::record::Saved;
                    let sponge = match read_sponge(reader)? {
                        Saved::Cloud(cloud) => SpongeExploded::Cloud {
                            cloud,
                            zone: DamageZoneCore::read(reader)?,
                            transform: cloud_transform(reader)?,
                        },
                        Saved::Spent => SpongeExploded::Spent,
                        Saved::Held { .. } | Saved::InHand(_) | Saved::InAir(..) => {
                            return Err(other_state(at, raw_state));
                        }
                    };
                    let state = ArtefactState::Exploded {
                        time_left_to_cool,
                        sponge,
                    };
                    (state, last)
                }
                StateByte::Dropped => {
                    let time_left_to_cool = reader.u32()?;
                    let at = reader.at();
                    let bytes = reader.array::<20>()?;
                    let release = if bytes == [0xff; 20] { None } else {
                        Some(artefact_carry::ground::Drop::restore(bytes).ok_or(ObjectFault::Value {
                            at, field: "artefact ground release", value: raw_state.into(),
                        })?)
                    };
                    (ArtefactState::Dropped { time_left_to_cool, release }, reader.u32()?)
                }
                StateByte::Disabled => {
                    let (time_left_to_cool, last) = cooling(reader)?;
                    (ArtefactState::Disabled { time_left_to_cool }, last)
                }
            };
        // In a kit exactly while taken, active or disabled: `on_taken` sets 3
        // as `set_item` gives it its owner, `end_active` 3 after 4, the tick
        // 5 for a holder that is down, and `on_removed` 0 as `remove_item`
        // clears the owner; a spawning or ready one is in its container.
        // Its tick takes an owned one's holder whatever its state
        // (0x313267..0x3132F1). Patch 78's ground copy is left as it is read.
        let held = match state {
            ArtefactState::Taken { .. } | ArtefactState::Active { .. } | ArtefactState::Disabled { .. } => Some(true),
            ArtefactState::Free { .. } | ArtefactState::Spawning { .. } | ArtefactState::Ready { .. } => Some(false),
            ArtefactState::Dropped { .. } | ArtefactState::Armed { .. } | ArtefactState::Exploded { .. } => None,
        };
        if held.is_some_and(|held| held != owner.is_some()) {
            return Err(ObjectFault::Value {
                at,
                field: "artefact m_state for its owner",
                value: raw_state.into(),
            });
        }
        if item.core == Artefact::Sponge && !matches!(state_byte, StateByte::Armed | StateByte::Exploded)
            && !matches!(read_sponge(reader)?, sponge::record::Saved::Held { .. })
        {
            return Err(other_state(at, raw_state));
        }
        Ok(Self {
            sponge_clouds,
            amount,
            wear,
            owner,
            state,
            last_activation_time_ms,
        })
    }

    /// A Sponge's detached clouds, independent of its current artefact state.
    pub fn sponge_clouds(&self) -> Option<SpongeClouds<'a>> { self.sponge_clouds }

    pub fn wear(&self) -> super::ArtefactWear { self.wear }

    /// `m_amount`.
    pub fn amount(&self) -> u16 {
        self.amount
    }

    /// The kit it is in.
    pub fn owner(&self) -> Option<Owner> {
        self.owner
    }

    pub fn state(&self) -> ArtefactState {
        self.state
    }

    /// `m_last_activation_time_ms`.
    pub fn last_activation_time_ms(&self) -> u32 {
        self.last_activation_time_ms
    }
}

/// An anomaly's artefacts, in the world's order.
#[derive(Clone, Copy, Debug)]
pub struct ArtefactBases<'a>(Run<'a, Artefacts<'a>>);

impl<'a> Iterator for ArtefactBases<'a> {
    type Item = ArtefactBase<'a>;
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next(ArtefactBase::read)
    }
}

/// What an anomaly with `artefacts_enabled` saves of its artefacts.
#[derive(Clone, Copy, Debug)]
pub struct AnomalyArtefacts<'a> {
    next_spawn_time_ms: Option<u32>,
    containers: ArtefactContainerCores<'a>,
    artefacts: ArtefactBases<'a>,
}

impl<'a> AnomalyArtefacts<'a> {
    /// `m_next_artefact_spawn_time_ms`, saved when
    /// `m_need_to_spawn_artefacts` is set.
    pub fn next_spawn_time_ms(&self) -> Option<u32> {
        self.next_spawn_time_ms
    }

    pub fn containers(&self) -> ArtefactContainerCores<'a> {
        self.containers
    }

    pub fn artefacts(&self) -> ArtefactBases<'a> {
        self.artefacts
    }
}

/// A map's `generic_anomaly_core`.
#[derive(Clone, Copy, Debug)]
pub struct GenericAnomalyCore<'a> {
    artefacts: Option<AnomalyArtefacts<'a>>,
    energy_current: Finite,
    state: Option<AnomalyState<'a>>,
    zone_trigger_event: bool,
    shoot_trigger_event: bool,
    random_seed: u32,
}

impl<'a> GenericAnomalyCore<'a> {
    const ZONE_TRIGGER: u8 = 1;
    const SHOOT_TRIGGER: u8 = 2;

    fn read(reader: &mut Reader<'a>, anomaly: &'a Anomaly<'a>) -> Result<Self, ObjectFault> {
        let next_spawn_time_ms = match anomaly.artefacts {
            Some(_) if flag(reader, "m_need_to_spawn_artefacts")? => Some(Some(reader.u32()?)),
            Some(_) => Some(None),
            None => None,
        };
        let energy_current = number(reader, "m_energy_current")?;
        let at = reader.at();
        let state = match reader.u8()? {
            0xFF => None,
            index => {
                let Some(state) = anomaly.states.get(usize::from(index)) else {
                    return Err(ObjectFault::Value {
                        at,
                        field: "current_state_index",
                        value: index.into(),
                    });
                };
                let finish_time_ms = reader.u32()?;
                let groups = Run::read(reader, state.groups, ZoneGroup::read)?;
                Some(AnomalyState {
                    index,
                    finish_time_ms,
                    groups: ZoneGroups(groups),
                })
            }
        };
        let events = bits(
            reader,
            "events_mask",
            Self::ZONE_TRIGGER | Self::SHOOT_TRIGGER,
        )?;
        let random_seed = reader.u32()?;
        let artefacts = match (anomaly.artefacts, next_spawn_time_ms) {
            (Some(artefacts), Some(next_spawn_time_ms)) => {
                let containers = Run::read(reader, artefacts.containers, |reader, ()| {
                    ArtefactContainerCore::read(reader)
                })?;
                let own = Run::read(reader, artefacts, ArtefactBase::read)?;
                Some(AnomalyArtefacts {
                    next_spawn_time_ms,
                    containers: ArtefactContainerCores(containers),
                    artefacts: ArtefactBases(own),
                })
            }
            _ => None,
        };
        Ok(Self {
            artefacts,
            energy_current,
            state,
            zone_trigger_event: events & Self::ZONE_TRIGGER != 0,
            shoot_trigger_event: events & Self::SHOOT_TRIGGER != 0,
            random_seed,
        })
    }

    /// With `artefacts_enabled`: its spawn time, containers and artefacts.
    pub fn artefacts(&self) -> Option<AnomalyArtefacts<'a>> {
        self.artefacts
    }

    /// `m_energy_current`.
    pub fn energy_current(&self) -> Finite {
        self.energy_current
    }

    /// Its current state (`m_current_state`), if it has one.
    pub fn state(&self) -> Option<AnomalyState<'a>> {
        self.state
    }

    /// `m_was_zone_trigger_event` (bit 0 of `events_mask`).
    pub fn zone_trigger_event(&self) -> bool {
        self.zone_trigger_event
    }

    /// `m_was_shoot_trigger_event` (bit 1).
    pub fn shoot_trigger_event(&self) -> bool {
        self.shoot_trigger_event
    }

    /// `m_random.seed()`.
    pub fn random_seed(&self) -> u32 {
        self.random_seed
    }
}

/// One object of the section.
#[derive(Clone, Copy, Debug)]
pub enum GameObject<'a> {
    Grenade(GrenadeCore),
    BoobyTrap(BoobyTrapCore),
    DamageZone(DamageZoneCore),
    ResupplyZone(ResupplyZoneCore),
    Anomaly(GenericAnomalyCore<'a>),
}

/// What the list says an object of the section is.
#[derive(Clone, Copy)]
enum Kind<'a> {
    Held(Held),
    DamageZone,
    ResupplyZone,
    Anomaly(&'a Anomaly<'a>),
}

impl<'a> Objects<'a> {
    /// The list's object `index`, in the section's order.
    fn kind(&self, index: usize) -> Option<Kind<'a>> {
        if let Some(&held) = self.held.get(index) {
            return Some(Kind::Held(held));
        }
        let index = index.checked_sub(self.held.len())?;
        let Some(index) = index.checked_sub(self.map.damage_zones) else {
            return Some(Kind::DamageZone);
        };
        let Some(index) = index.checked_sub(self.map.resupply_zones) else {
            return Some(Kind::ResupplyZone);
        };
        self.map.anomalies.get(index).map(Kind::Anomaly)
    }
}

impl<'a> GameObject<'a> {
    fn read(reader: &mut Reader<'a>, kind: Kind<'a>) -> Result<Self, ObjectFault> {
        Ok(match kind {
            Kind::Held(Held::Grenade) => GameObject::Grenade(GrenadeCore::read(reader)?),
            Kind::Held(Held::Trap) => GameObject::BoobyTrap(BoobyTrapCore::read(reader)?),
            Kind::DamageZone => GameObject::DamageZone(DamageZoneCore::read(reader)?),
            Kind::ResupplyZone => GameObject::ResupplyZone(ResupplyZoneCore {
                usable: UsableObject::read(reader)?,
            }),
            Kind::Anomaly(anomaly) => {
                GameObject::Anomaly(GenericAnomalyCore::read(reader, anomaly)?)
            }
        })
    }
}

/// The objects of the list, read in its order.
#[derive(Clone, Copy, Debug)]
pub struct GameObjectIter<'a> {
    reader: Reader<'a>,
    list: &'a Objects<'a>,
    next: usize,
}

impl<'a> GameObjectIter<'a> {
    fn read(&mut self) -> Option<Result<GameObject<'a>, ObjectFault>> {
        let kind = self.list.kind(self.next)?;
        self.next = self.next.saturating_add(1);
        Some(GameObject::read(&mut self.reader, kind))
    }
}

impl<'a> Iterator for GameObjectIter<'a> {
    type Item = GameObject<'a>;
    fn next(&mut self) -> Option<GameObject<'a>> {
        self.read()?.ok()
    }
}

/// The game-objects section, borrowed from the world: every object of the
/// list read to the section's exact end, its shape checked.
#[derive(Clone, Copy, Debug)]
pub struct GameObjects<'a> {
    start: GameObjectIter<'a>,
}

impl<'a> GameObjects<'a> {
    /// The section, read as `list`'s objects to its end, or why not.
    pub fn read(section: &Section<'a>, list: &'a Objects<'a>) -> Result<Self, Refusal> {
        let start = GameObjectIter {
            reader: Reader::new(section.bytes, section.at),
            list,
            next: 0,
        };
        let mut walk = start;
        let unread = |at, objects| {
            Refusal::new(
                Part::Objects,
                at,
                Reason::ObjectsUnread {
                    len: section.bytes.len(),
                    objects,
                },
            )
        };
        let mut object = 0usize;
        while let Some(read) = walk.read() {
            match read {
                Ok(_) => object = object.saturating_add(1),
                Err(ObjectFault::Short(short)) => return Err(unread(short.at, object)),
                Err(fault) => {
                    return Err(Refusal::new(
                        Part::Objects,
                        fault.at(),
                        Reason::ObjectsField { object, fault },
                    ));
                }
            }
        }
        if !walk.reader.is_done() {
            return Err(unread(walk.reader.at(), object));
        }
        Ok(Self { start })
    }

    /// Its objects, in the list's order.
    pub fn objects(&self) -> GameObjectIter<'a> {
        self.start
    }
}

/// The section reads as the list's objects to its exact end, and what they
/// name is of the match: a user is a place of the roster that uses no
/// other object, a container's artefact one of the map's, an artefact's
/// owner a kit with a player. The list unknown: not checked.
pub fn objects(section: &Section, context: &Context) -> Result<(), Refusal> {
    let Some(list) = context.objects else {
        return Ok(());
    };
    let read = GameObjects::read(section, list)?;
    let mut rules = Rules {
        places: context.places.min(MAX_PLAYERS),
        owners: context.profiles,
        kits: context.inventory.map(|inventory| inventory.kits),
        artefacts: list.map.artefacts(),
        using: 0,
        held: [[0; KITS]; MAX_PLAYERS],
    };
    for (object, read) in read.objects().enumerate() {
        rules
            .object(object, &read)
            .map_err(|(at, reason)| Refusal::new(Part::Objects, at, reason))?;
    }
    Ok(())
}

/// The match's rules over the objects' indexes, in the section's order.
struct Rules<'c> {
    places: usize,
    /// By place, whose kits have a player (an artefact's owner).
    owners: Option<&'c [Profile]>,
    /// By place, by kit: its own items, when known.
    kits: Option<&'c [[&'c [Item<'c>]; KITS]]>,
    artefacts: usize,
    /// Bit p: place p uses an object already.
    using: u32,
    /// By place, by kit: bit s, quick slot 13 + s holds an artefact already.
    held: [[u8; KITS]; MAX_PLAYERS],
}

impl Rules<'_> {
    fn object(&mut self, object: usize, read: &GameObject) -> Result<(), (usize, Reason)> {
        match read {
            GameObject::BoobyTrap(BoobyTrapCore::Armed { usable, .. }) => {
                self.users(object, usable)
            }
            GameObject::ResupplyZone(zone) => self.users(object, zone.usable()),
            GameObject::Anomaly(anomaly) => {
                let Some(artefacts) = anomaly.artefacts() else {
                    return Ok(());
                };
                for container in artefacts.containers() {
                    self.users(object, container.usable())?;
                    if let Some(artefact) = container.artefact()
                        && usize::from(artefact.get()) >= self.artefacts
                    {
                        let reason = Reason::ObjectsArtefactPast {
                            object,
                            artefact: artefact.get(),
                            artefacts: self.artefacts,
                        };
                        return Err((artefact.at(), reason));
                    }
                }
                for artefact in artefacts.artefacts() {
                    if let Some(owner) = artefact.owner()
                        && !self.has_player(owner)
                    {
                        let reason = Reason::ObjectsOwner {
                            object,
                            place: owner.place().get(),
                            kit: owner.kit().get(),
                        };
                        return Err((owner.at(), reason));
                    }
                    if let Some(owner) = artefact.owner() {
                        self.slot(object, owner)?;
                    }
                }
                Ok(())
            }
            GameObject::Grenade(_) | GameObject::BoobyTrap(_) | GameObject::DamageZone(_) => Ok(()),
        }
    }

    /// A held artefact's slot is one the game gives an artefact in its kit,
    /// and no other's: none of the kit's own items' (`take_artefact` fills
    /// only an empty slot, 0x2FC883), and not below the kit's artefact slots,
    /// which `setup_from_profile` starts at its first quick slot with no
    /// item of its own (the scan 0x2FD1C8..
    /// 0x2FD1EF stops at a slot with no object, or with an artefact, whose
    /// +58h is true), and `take_artefact` 0x2FC850 fills each once
    /// (`set_owner` moves the slot with its item). An artefact in a pocket
    /// would have `end_active`'s `remove_item` take the pocket's item out
    /// (`resupply_from_profile` 0x2FDEC0 and `check_resupply` 0x2FE1D1 then
    /// read the empty slot); two in one slot, the second's `remove_item`
    /// reads the slot the first emptied (0x2FC68A). The kits unknown: only
    /// the second rule.
    fn slot(&mut self, object: usize, owner: Owner) -> Result<(), (usize, Reason)> {
        let (place, kit, slot) = (owner.place(), owner.kit().get(), owner.slot().get());
        if let Some(items) = self
            .kits
            .and_then(|kits| kits.get(place.index()))
            .and_then(|kits| kits.get(usize::from(kit)))
        {
            let first = QUICK_SLOTS
                .clone()
                .find(|quick| !items.iter().any(|item| item.slot == *quick));
            let pocket = items.iter().any(|item| item.slot == slot);
            if pocket || first.is_none_or(|first| slot < first) {
                let reason = Reason::ObjectsArtefactPocket {
                    object,
                    place: place.get(),
                    kit,
                    slot,
                    first,
                };
                return Err((owner.at(), reason));
            }
        }
        let bit = 1u8
            .checked_shl(u32::from(slot.saturating_sub(QUICK_SLOTS.start)))
            .unwrap_or(0);
        let Some(held) = self
            .held
            .get_mut(place.index())
            .and_then(|kits| kits.get_mut(usize::from(kit)))
        else {
            return Ok(());
        };
        if *held & bit != 0 {
            let reason = Reason::ObjectsArtefactSlotTwice {
                object,
                place: place.get(),
                kit,
                slot,
            };
            return Err((owner.at(), reason));
        }
        *held |= bit;
        Ok(())
    }

    /// Each user a place of the roster that uses no other object (a
    /// player has one link node).
    fn users(&mut self, object: usize, usable: &UsableObject) -> Result<(), (usize, Reason)> {
        for user in usable.users() {
            let place = user.place().get();
            if user.place().index() >= self.places {
                let reason = Reason::ObjectsUserPast {
                    object,
                    user: place,
                    places: self.places,
                };
                return Err((user.at(), reason));
            }
            let bit = 1u32.checked_shl(u32::from(place)).unwrap_or(0);
            if self.using & bit != 0 {
                return Err((
                    user.at(),
                    Reason::ObjectsUserTwice {
                        object,
                        user: place,
                    },
                ));
            }
            self.using |= bit;
        }
        Ok(())
    }

    /// Whether the owner's kit has a player: the owner lookup finds one
    /// and the slot byte follows. A world names no other owner. The
    /// profiles unknown: any kit of a roster place.
    fn has_player(&self, owner: Owner) -> bool {
        owner.place().index() < self.places
            && self.owners.is_none_or(|profiles| {
                profiles
                    .get(owner.place().index())
                    .is_some_and(|profile| profile.usable(owner.kit().get()))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn context<'a>(objects: Option<&'a Objects<'a>>) -> Context<'a> {
        Context {
            time: 0,
            places: 4,
            game_mode: crate::mode::BATTERIES,
            batteries: 3,
            respawn_points: None,
            team_2_points: None,
            profiles: None,
            objects,
            artefacts: None,
            inventory: None,
            dict_ids: None,
            artefact_hunt: None,
            catch_the_battery: None,
            desk: crate::world::Desk::Off,
            clips: None,
        }
    }

    fn section(bytes: &[u8]) -> Section<'_> {
        Section { at: 0x100, bytes }
    }

    fn reason(objects: &Objects, bytes: &[u8]) -> Option<Reason> {
        super::objects(&section(bytes), &context(Some(objects)))
            .err()
            .map(|refusal| refusal.reason)
    }

    /// The field a shape fault names.
    fn field(objects: &Objects, bytes: &[u8]) -> Option<&'static str> {
        match reason(objects, bytes) {
            Some(Reason::ObjectsField {
                fault: ObjectFault::Value { field, .. } | ObjectFault::NotNumber { field, .. },
                ..
            }) => Some(field),
            _ => None,
        }
    }

    const GROUPS: [Group; 2] = [Group::Switched { zones: 10 }, Group::KeepAll { zones: 1 }];
    const STATES: [State; 2] = [State { groups: &GROUPS }, State { groups: &[] }];
    const ANOMALIES: [Anomaly; 1] = [Anomaly {
        artefacts: Some(Artefacts {
            containers: 2,
            artefacts: &[
                ArtefactItem {
                    core: Artefact::Onyx,
                    uses: Uses::of_amount(3),
                },
                ArtefactItem {
                    core: Artefact::Spring,
                    uses: Uses::of_amount(-1),
                },
            ],
        }),
        states: &STATES,
    }];
    const MAP: Map = Map {
        damage_zones: 1,
        resupply_zones: 1,
        anomalies: &ANOMALIES,
    };
    const LIST: Objects = Objects {
        held: &[Held::Grenade, Held::Trap],
        map: &MAP,
    };
    /// An artefact owned by place 2's kit 0, in slot 14, taken (state 3).
    const OWNED: [u8; 6] = [1, 0, 2, 0, 14, 3];
    /// A container used by place 1, holding artefact 1.
    const USED: [u8; 7] = [1, 1, 1, 0, 0, 0, 0];

    /// A section that reads to its end for [`LIST`].
    fn good() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.push(0); // an untouched grenade
        bytes.push(0); // a removed trap
        bytes.extend([1, 2, 3, 4, 0xFF]); // the damage zone, hitting
        bytes.extend([2, 0, 3]); // the resupply zone: places 0 and 3
        // The anomaly: to spawn with its time, energy, state 0 with its
        // time; group 0: a u32 and zones 0, 2 and 9 on, their 15 bytes;
        // group 1: its one zone's 5; events, a seed.
        bytes.extend([0xFF, 9, 9, 9, 9]);
        bytes.extend(1.0f32.to_le_bytes());
        bytes.extend([0, 7, 7, 7, 7]);
        bytes.extend([0, 0, 0, 0, 0b101, 0b10]);
        bytes.extend([0; 15]);
        bytes.extend([0; 5]);
        bytes.extend([3, 0, 0, 0, 0]);
        // Its containers: one used, one empty.
        bytes.extend(USED);
        bytes.extend([0, 0xFF, 0, 0, 0, 0]);
        // Its artefacts: one owned, one free (state 0).
        bytes.extend(OWNED);
        bytes.extend([0; 8]);
        bytes.extend([1, 0, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        bytes
    }

    fn find(bytes: &[u8], what: &[u8]) -> usize {
        bytes
            .windows(what.len())
            .position(|window| window == what)
            .expect("in the section")
    }

    #[test]
    fn an_unknown_list_is_not_checked() {
        assert_eq!(objects(&section(&[1, 2, 3]), &context(None)), Ok(()));
    }

    #[test]
    fn a_section_that_reads_to_its_end_passes() {
        assert_eq!(reason(&LIST, &good()), None);
    }

    #[test]
    fn every_field_reads_by_name() {
        let bytes = good();
        let read = GameObjects::read(&section(&bytes), &LIST).unwrap();
        let objects: Vec<GameObject> = read.objects().collect();
        assert_eq!(objects.len(), 5);
        let GameObject::Grenade(grenade) = objects[0] else {
            panic!("a grenade")
        };
        assert_eq!((grenade.thrown(), grenade.motion()), (None, None));
        assert!(!grenade.flag_144());
        let GameObject::BoobyTrap(trap) = objects[1] else {
            panic!("a trap")
        };
        assert_eq!((trap.state(), trap.placed()), (TrapState::Removed, None));
        let GameObject::DamageZone(zone) = objects[2] else {
            panic!("a damage zone")
        };
        assert_eq!(zone.last_hit_time_ms(), 0x0403_0201);
        assert!(zone.hitting());
        let GameObject::ResupplyZone(resupply) = objects[3] else {
            panic!("a resupply zone")
        };
        let users: Vec<(usize, u8)> = resupply
            .usable()
            .users()
            .map(|user| (user.at(), user.place().get()))
            .collect();
        assert_eq!(users, [(0x108, 0), (0x109, 3)]);
        let GameObject::Anomaly(anomaly) = objects[4] else {
            panic!("an anomaly")
        };
        assert_eq!(anomaly.energy_current().get(), 1.0);
        assert!(anomaly.zone_trigger_event() && anomaly.shoot_trigger_event());
        assert_eq!(anomaly.random_seed(), 0);
        let state = anomaly.state().unwrap();
        assert_eq!((state.index(), state.finish_time_ms()), (0, 0x0707_0707));
        let groups: Vec<ZoneGroup> = state.groups().collect();
        let ZoneGroup::Switched {
            next_recharge_time,
            mask,
            zones,
        } = groups[0]
        else {
            panic!("a switched group")
        };
        assert_eq!(next_recharge_time, 0);
        assert_eq!((mask.zones(), mask.on()), (10, 3));
        assert!(mask.is_on(0) && mask.is_on(2) && mask.is_on(9) && !mask.is_on(1));
        assert_eq!(zones.count(), 3);
        assert_eq!(groups[1].zones().count(), 1);
        let artefacts = anomaly.artefacts().unwrap();
        assert_eq!(artefacts.next_spawn_time_ms(), Some(0x0909_0909));
        let containers: Vec<ArtefactContainerCore> = artefacts.containers().collect();
        assert_eq!(containers[0].artefact().map(ArtefactId::get), Some(1));
        assert_eq!(containers[1].artefact(), None);
        assert_eq!(containers[1].usable().users().count(), 0);
        let own: Vec<ArtefactBase<'_>> = artefacts.artefacts().collect();
        let owner = own[0].owner().unwrap();
        assert_eq!(
            (
                own[0].amount(),
                owner.place().get(),
                owner.kit().get(),
                owner.slot().get()
            ),
            (1, 2, 0, 14)
        );
        assert_eq!(
            own[0].state(),
            ArtefactState::Taken {
                time_left_to_cool: 0
            }
        );
        assert_eq!(own[1].owner(), None);
        assert_eq!(
            own[1].state(),
            ArtefactState::Free {
                time_left_to_cool: 0
            }
        );
    }

    #[test]
    fn a_short_or_long_section_is_refused() {
        let mut bytes = good();
        bytes.pop();
        assert!(matches!(
            reason(&LIST, &bytes),
            Some(Reason::ObjectsUnread { .. })
        ));
        let mut bytes = good();
        bytes.push(0);
        assert!(matches!(
            reason(&LIST, &bytes),
            Some(Reason::ObjectsUnread { .. })
        ));
    }

    #[test]
    fn a_thrown_grenade_and_an_armed_trap_read_their_bytes() {
        let empty = Map {
            damage_zones: 0,
            resupply_zones: 0,
            anomalies: &[],
        };
        let list = Objects {
            held: &[Held::Grenade, Held::Trap],
            map: &empty,
        };
        let mut bytes = std::vec![GrenadeCore::IN_PHYSICS | GrenadeCore::THROWN];
        bytes.extend(7u32.to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend([0; 22 * 4]);
        bytes.extend([1, 0, 0, 0, 0]);
        bytes.extend([0; 16 * 4]);
        bytes.extend([0; 8]);
        bytes.extend([1, 2]);
        assert_eq!(reason(&list, &bytes), None);
        let read = GameObjects::read(&section(&bytes), &list).unwrap();
        let objects: Vec<GameObject> = read.objects().collect();
        let GameObject::Grenade(grenade) = objects[0] else {
            panic!("a grenade")
        };
        assert_eq!(
            grenade.thrown().map(|thrown| thrown.explode_time_ms()),
            Some(7)
        );
        assert!(grenade.motion().is_some());
        let GameObject::BoobyTrap(BoobyTrapCore::Armed { usable, .. }) = objects[1] else {
            panic!("an armed trap")
        };
        assert_eq!(usable.users().count(), 1);
        // A NaN in the grenade's transform; an unknown flag; a trap state
        // the game has not.
        let mut nan = bytes.clone();
        nan[9..13].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(field(&list, &nan), Some("m_transform"));
        let mut flag = bytes.clone();
        flag[0] |= 16;
        assert_eq!(field(&list, &flag), Some("grenade current_state"));
        let mut trap = bytes.clone();
        trap[1 + 8 + 88] = 4;
        assert_eq!(field(&list, &trap), Some("m_trap_state"));
    }

    #[test]
    fn a_spent_smoke_keeps_its_toxic_cloud() {
        let empty = Map {
            damage_zones: 0,
            resupply_zones: 0,
            anomalies: &[],
        };
        let list = Objects {
            held: &[Held::Grenade],
            map: &empty,
        };
        let cloud = technical_skills::smoke::Cloud {
            blast: technical_skills::Clock(12_050),
            centre: [3.0, 1.5, -7.25],
        };
        let mut bytes = std::vec![GrenadeCore::FLAG_144 | GrenadeCore::CLOUD];
        bytes.extend(cloud.to_bytes());
        assert_eq!(reason(&list, &bytes), None);
        let read = GameObjects::read(&section(&bytes), &list).unwrap();
        let GameObject::Grenade(grenade) = read.objects().next().unwrap() else {
            panic!("a grenade")
        };
        assert_eq!(
            (grenade.cloud(), grenade.thrown(), grenade.motion()),
            (Some(cloud), None, None)
        );
        // a centre that is not a number; a cloud cut short
        let mut nan = bytes.clone();
        nan[9..13].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(field(&list, &nan), Some("toxic cloud centre"));
        assert!(reason(&list, &bytes[..10]).is_some());
    }

    #[test]
    fn an_active_artefact_reads_what_its_core_saves() {
        // The anomaly's artefacts active (state 4) in place 2's kit 0: the
        // onyx's u32 and f32, the spring's u32, after the base's two u32 and
        // Cascade's places between them (places 0 and 19 for the onyx).
        let active = |own: usize| {
            let mut bytes = std::vec![1, 0, 2, 0, if own == 8 { 14 } else { 15 }, 4];
            bytes.extend([0; 4]);
            bytes.extend(if own == 8 { (1u32 | 1 << 19).to_le_bytes() } else { [0; 4] });
            bytes.extend([0; 4]);
            bytes.extend(std::iter::repeat_n(0, own));
            bytes
        };
        let mut bytes = good();
        let artefacts = bytes.len() - OWNED.len() - 8 - 12;
        bytes.truncate(artefacts);
        bytes.extend(active(8));
        bytes.extend(active(4));
        assert_eq!(reason(&LIST, &bytes), None);
        let read = GameObjects::read(&section(&bytes), &LIST).unwrap();
        let Some(GameObject::Anomaly(anomaly)) = read.objects().last() else {
            panic!("an anomaly")
        };
        let cores: Vec<ArtefactState> = anomaly
            .artefacts()
            .unwrap()
            .artefacts()
            .map(|artefact| artefact.state())
            .collect();
        assert!(matches!(
            cores[0],
            ArtefactState::Active {
                core: ActiveCore::Onyx { .. },
                ..
            }
        ));
        assert!(matches!(
            cores[1],
            ArtefactState::Active {
                core: ActiveCore::Spring { .. },
                reached: Places::EMPTY,
                ..
            }
        ));
        let ArtefactState::Active { reached, .. } = cores[0] else { panic!("active") };
        assert_eq!(reached.iter().map(Place::get).collect::<Vec<_>>(), [0, 19]);
        // Replace the first active state byte only. Old, inline and extended
        // wear all leave the core and the following artefact in the right place.
        for (count, encoded) in [(0, std::vec![4]), (5, std::vec![44]), (31, std::vec![252]),
                                 (32, std::vec![255, 32, 0, 4]), (256, std::vec![255, 0, 1, 4])] {
            let mut saved = bytes.clone();
            saved.splice(artefacts + 5..artefacts + 6, encoded);
            assert_eq!(reason(&LIST, &saved), None);
            let parsed = GameObjects::read(&section(&saved), &LIST).unwrap();
            let Some(GameObject::Anomaly(anomaly)) = parsed.objects().last() else { panic!("anomaly") };
            let copy = anomaly.artefacts().unwrap().artefacts().next().unwrap();
            assert_eq!(copy.wear().uses(), count);
            assert_eq!(copy.state(), cores[0]);
        }
        let mut ground = bytes.clone();
        let mut dropped = std::vec![255, 32, 0, 6];
        dropped.extend([0; 4]); // cooldown
        dropped.extend([255; 20]); // no release
        dropped.extend([0; 4]); // previous activation time
        ground.splice(artefacts + 5..artefacts + active(8).len(), dropped);
        assert_eq!(reason(&LIST, &ground), None);
        let first = artefacts + 5;
        ground[first + 1] = 0;
        assert_eq!(field(&LIST, &ground), Some("extended artefact wear"));
        // A place past the 20: its byte named.
        for (nth, byte) in [(2, 0x10), (3, 0x01)] {
            let mut bad = bytes.clone();
            bad[artefacts + 6 + 4 + nth] = byte;
            assert_eq!(field(&LIST, &bad), Some("reached"), "{nth} {byte:#x}");
        }
        // An onyx read as a spring's: the spring after it is misread, from
        // four bytes in.
        bytes.truncate(artefacts);
        bytes.extend(active(4));
        bytes.extend(active(4));
        assert!(reason(&LIST, &bytes).is_some());
        // An active one in no kit, a ready one in a kit: its tick takes the
        // holder of any artefact that has one, and of none that has none.
        let mut bytes = good();
        let onyx = find(&bytes, &OWNED);
        bytes[onyx + 5] = 0;
        assert_eq!(field(&LIST, &bytes), Some("artefact m_state for its owner"));
        bytes[onyx + 5] = 3;
        bytes[onyx + OWNED.len() + 8 + 3] = 3;
        assert_eq!(field(&LIST, &bytes), Some("artefact m_state for its owner"));
    }

    #[test]
    fn a_byte_outside_its_fields_values_is_refused() {
        let good = good();
        let mutate = |offset: usize, byte: u8| {
            let mut bytes = good.clone();
            bytes[offset] = byte;
            bytes
        };
        let state = 2 + 5 + 3 + 5 + 4;
        let artefact = find(&good, &OWNED);
        for (offset, byte, name) in [
            (6, 1, "m_hitting"),
            (7, 21, "m_usable_object_users.size()"),
            (8, 20, "owner.id"),
            (10, 1, "m_need_to_spawn_artefacts"),
            (state, 2, "current_state_index"),
            (state + 5 + 4 + 1, 0b110, "current_byte_mask"),
            (state + 5 + 4 + 2 + 15 + 5, 4, "events_mask"),
            (artefact + 2, 20, "player_id"),
            (artefact + 3, 3, "player_profile_id"),
            (artefact + 4, 12, "m_slot_id"),
            (artefact + 4, 19, "m_slot_id"),
            (artefact + 4, 200, "m_slot_id"),
            (artefact + 5, 7, "artefact m_state"),
            (artefact + 5, 1 | 1 << 3, "artefact m_state"),
        ] {
            assert_eq!(field(&LIST, &mutate(offset, byte)), Some(name), "{name}");
        }
        let mut nan = good.clone();
        nan[15..19].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(field(&LIST, &nan), Some("m_energy_current"));
    }

    #[test]
    fn an_index_past_the_match_is_refused() {
        let good = good();
        let mutate = |offset: usize, byte: u8| {
            let mut bytes = good.clone();
            bytes[offset] = byte;
            reason(&LIST, &bytes)
        };
        // The resupply zone's user past the roster of 4.
        assert!(matches!(
            mutate(8, 4),
            Some(Reason::ObjectsUserPast { user: 4, .. })
        ));
        // A container's user who uses the resupply zone too; its artefact
        // past the map's two.
        let container = find(&good, &USED);
        assert!(matches!(
            mutate(container + 1, 3),
            Some(Reason::ObjectsUserTwice { user: 3, .. })
        ));
        assert!(matches!(
            mutate(container + 2, 2),
            Some(Reason::ObjectsArtefactPast { artefact: 2, .. })
        ));
        // An artefact owned by a place past the roster.
        let artefact = find(&good, &OWNED);
        assert!(matches!(
            mutate(artefact + 2, 5),
            Some(Reason::ObjectsOwner { place: 5, .. })
        ));
    }

    #[test]
    fn an_owner_whose_kit_has_no_player_is_refused() {
        let profiles = [Profile {
            usable_kits: 0b001,
            ..Default::default()
        }; 4];
        let mut context = context(Some(&LIST));
        context.profiles = Some(&profiles);
        assert_eq!(objects(&section(&good()), &context), Ok(()));
        let mut bytes = good();
        let artefact = find(&bytes, &OWNED);
        bytes[artefact + 3] = 1;
        assert!(matches!(
            objects(&section(&bytes), &context).map_err(|refusal| refusal.reason),
            Err(Reason::ObjectsOwner {
                place: 2,
                kit: 1,
                ..
            })
        ));
    }

    #[test]
    fn an_items_uses_bound_its_artefacts_amount() {
        assert_eq!(Uses::of_amount(-1).most(), 1);
        assert_eq!(Uses::of_amount(0xFFFF).most(), 1);
        assert_eq!(Uses::of_amount(3).most(), 3);
        assert_eq!(Uses::of_amount(0).most(), u16::MAX);
        assert_eq!(Uses::of_amount(0x1_0000).most(), u16::MAX);
        assert_eq!(Uses::of_amount(-1).least_held(), 1);
        assert_eq!(Uses::of_amount(3).least_held(), 1);
        assert_eq!(Uses::of_amount(0).least_held(), 0);
        // The onyx, held, holds 1 to its 3 uses; the spring, free, 0 or 1.
        let good = good();
        let onyx = find(&good, &OWNED);
        let spring = onyx + OWNED.len() + 8;
        for (at, amount, most) in [(onyx, 1, 3), (onyx, 3, 3), (spring, 0, 1), (spring, 1, 1)] {
            let mut bytes = good.clone();
            bytes[at..at + 2].copy_from_slice(&u16::to_le_bytes(amount));
            assert_eq!(reason(&LIST, &bytes), None, "{amount} of {most}");
        }
        let outside = [(onyx, 0, 1, 3), (onyx, 4, 1, 3), (spring, 2, 0, 1), (onyx, 0xFFFF, 1, 3)];
        for (at, amount, least, most) in outside {
            let mut bytes = good.clone();
            bytes[at..at + 2].copy_from_slice(&u16::to_le_bytes(amount));
            assert_eq!(
                reason(&LIST, &bytes),
                Some(Reason::ObjectsField {
                    object: 4,
                    fault: ObjectFault::Amount {
                        at: 0x100 + at,
                        amount,
                        least,
                        most
                    },
                }),
            );
        }
    }

    #[test]
    fn an_active_artefact_past_the_artefact_slots_is_refused() {
        // What would reach `inventory::remove_item` with slot 200 once its
        // activation ends: an onyx active in place 2's kit 0, its last use.
        let mut bytes = good();
        let onyx = find(&bytes, &OWNED);
        bytes.truncate(onyx);
        bytes.extend([1, 0, 2, 0, 200, 4]);
        bytes.extend([0; 4 + 4 + 4]);
        bytes.extend(1u32.to_le_bytes());
        bytes.extend(0f32.to_le_bytes());
        bytes.extend([1, 0, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(field(&LIST, &bytes), Some("m_slot_id"));
        bytes[onyx + 4] = 18;
        assert_eq!(reason(&LIST, &bytes), None);
    }

    #[test]
    fn a_held_endless_artefact_at_no_amount_is_refused() {
        // What would call `remove_item` at each activation's end: a held
        // spring (endless) at amount 0.
        let mut bytes = good();
        let spring = find(&bytes, &OWNED) + OWNED.len() + 8;
        // Its 0xFF owner becomes place 2, kit 0, slot 15: taken.
        bytes.splice(spring..spring + 3, [0, 0, 2, 0, 15]);
        bytes[spring + 5] = 3;
        assert!(matches!(
            reason(&LIST, &bytes),
            Some(Reason::ObjectsField {
                fault: ObjectFault::Amount { amount: 0, least: 1, most: 1, .. },
                ..
            })
        ));
        bytes[spring] = 1;
        assert_eq!(reason(&LIST, &bytes), None);
    }

    #[test]
    fn two_held_artefacts_in_one_slot_are_refused() {
        // The spring held in the onyx's slot 14 of place 2's kit 0; in
        // kit 1, or slot 15, it passes.
        let mut bytes = good();
        let spring = find(&bytes, &OWNED) + OWNED.len() + 8;
        bytes.splice(spring..spring + 3, [1, 0, 2, 0, 14]);
        bytes[spring + 5] = 3;
        assert_eq!(
            reason(&LIST, &bytes),
            Some(Reason::ObjectsArtefactSlotTwice {
                object: 4,
                place: 2,
                kit: 0,
                slot: 14,
            })
        );
        for (kit, slot) in [(1, 14), (0, 15)] {
            let mut other = bytes.clone();
            other[spring + 3] = kit;
            other[spring + 4] = slot;
            assert_eq!(reason(&LIST, &other), None, "kit {kit} slot {slot}");
        }
    }

    #[test]
    fn a_held_artefact_in_its_kits_pocket_is_refused() {
        use crate::world::{Body, Inventory, Measure};
        let item = |slot| Item {
            slot,
            measure: Measure::Condition,
            body: Body::None,
        };
        // Place 2's kit 0 holds the onyx in slot 14.
        let check = |pockets: &[Item]| {
            let none: [&[Item]; KITS] = [&[]; KITS];
            let kits = [none, none, [pockets, &[], &[]], none];
            let inventory = Inventory {
                kits: &kits,
                ladder: &[],
                desk: &[],
                body_parts: 1,
            };
            let mut context = context(Some(&LIST));
            context.inventory = Some(&inventory);
            objects(&section(&good()), &context).err().map(|refusal| refusal.reason)
        };
        // A gun and one pocket (13): its artefacts from 14.
        assert_eq!(check(&[item(0), item(13)]), None);
        // Two pockets: from 15, so 14 is a pocket.
        assert_eq!(
            check(&[item(13), item(14)]),
            Some(Reason::ObjectsArtefactPocket {
                object: 4,
                place: 2,
                kit: 0,
                slot: 14,
                first: Some(15),
            })
        );
        // A gap at 13: the game starts there, but 14 is still a pocket.
        assert!(matches!(
            check(&[item(14), item(15)]),
            Some(Reason::ObjectsArtefactPocket { first: Some(13), .. })
        ));
        // Every quick slot a pocket: no artefact slot at all.
        let full: Vec<Item> = (13..19).map(item).collect();
        assert!(matches!(
            check(&full),
            Some(Reason::ObjectsArtefactPocket { first: None, .. })
        ));
    }

    #[test]
    fn a_sponge_can_spawn_in_a_map_anomaly_but_never_in_the_keeper_pool() {
        use sponge::record::Saved;
        // Two copies of the same item, first Keeper's, then the map's.
        let items = [ArtefactItem { core: Artefact::Sponge, uses: Uses::of_amount(1) }];
        let anomalies = [0, 1].map(|containers| Anomaly {
            artefacts: Some(Artefacts { containers, artefacts: &items }),
            states: &[],
        });
        let map = Map { damage_zones: 0, resupply_zones: 0, anomalies: &anomalies };
        let list = Objects { held: &[], map: &map };
        let world = |gift: &[u8], found: &[u8], container_item: u8| {
            // No pending spawn, zero energy, no state, events or seed.
            let header = [0, 0, 0, 0, 0, 0xFF, 0, 0, 0, 0, 0];
            let mut bytes = header.to_vec();
            bytes.extend(gift);
            bytes.extend(header);
            bytes.extend([0, container_item, 0, 0, 0, 0]);
            bytes.extend(found);
            bytes
        };
        let copies = |bytes: &[u8]| {
            assert_eq!(reason(&list, bytes), None);
            let read = GameObjects::read(&section(bytes), &list).unwrap();
            read.objects().map(|object| {
                let GameObject::Anomaly(anomaly) = object else { panic!("anomaly") };
                let item = anomaly.artefacts().unwrap().artefacts().next().unwrap();
                (item.state(), item.last_activation_time_ms())
            }).collect::<Vec<_>>()
        };
        let mut dormant = std::vec![0, 0, 0xFF, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
        dormant.extend(own(&Saved::Held { base: 0 }));
        for (state, expected) in [
            (1, ArtefactState::Spawning { container_id: 0, time_left_to_spawn: 950 }),
            (2, ArtefactState::Ready { container_id: 0 }),
        ] {
            let mut birth = std::vec![1, 0, 0xFF, state, 0];
            if state == 1 {
                birth.extend(950u32.to_le_bytes());
            }
            birth.extend(u32::MAX.to_le_bytes());
            birth.extend(own(&Saved::Held { base: state }));
            let valid = world(&dormant, &birth, 1);
            let records = copies(&valid);
            assert_eq!(records[0].0, ArtefactState::Free { time_left_to_cool: 0 });
            assert_eq!(records[1].0, expected);
            assert_eq!(records[1].1, u32::MAX);
            assert!(matches!(reason(&list, &valid[..valid.len() - 1]), Some(Reason::ObjectsUnread { .. })));
            // Giving the hidden copy this exact record must fail even with a
            // container elsewhere on the map. A birth is fresh and unowned.
            assert_eq!(field(&list, &world(&birth, &dormant, 0)), Some("artefact m_state"));
            let mut worn = birth.clone();
            worn[3] |= 1 << 3;
            assert_eq!(field(&list, &world(&dormant, &worn, 1)), Some("artefact m_state"));
            birth.splice(2..3, [0, 0, 13]);
            assert_eq!(field(&list, &world(&dormant, &birth, 1)), Some("artefact m_state for its owner"));
        }
        // Keeper can give its copy as before. Both may be in the same kit.
        let mut taken = std::vec![1, 0, 0, 0, 13, 3];
        taken.extend([0; 8]); // cooldown and the gift's activation marker
        taken.extend(own(&Saved::Held { base: 3 }));
        let mut found = taken.clone();
        found[4] = 14;
        assert_eq!(reason(&list, &world(&taken, &found, 0xFF)), None);
    }

    // The Sponge (exe patch 59): an anomaly with an onyx and a Sponge.

    const SPONGE_ANOMALIES: [Anomaly; 1] = [Anomaly {
        artefacts: Some(Artefacts {
            containers: 1,
            artefacts: &[
                ArtefactItem { core: Artefact::Onyx, uses: Uses::of_amount(-1) },
                ArtefactItem { core: Artefact::Sponge, uses: Uses::of_amount(1) },
            ],
        }),
        states: &[],
    }];
    const SPONGE_MAP: Map = Map {
        damage_zones: 0,
        resupply_zones: 0,
        anomalies: &SPONGE_ANOMALIES,
    };
    const SPONGE_LIST: Objects = Objects {
        held: &[],
        map: &SPONGE_MAP,
    };

    /// The anomaly up to its Sponge's record: nothing pending, no state,
    /// its container empty, its onyx free.
    fn before_sponge() -> Vec<u8> {
        let mut bytes = std::vec![0x00];
        bytes.extend(0f32.to_le_bytes());
        bytes.extend([0xFF, 0, 0, 0, 0, 0]);
        bytes.extend([0, 0xFF, 0, 0, 0, 0]);
        bytes.extend([1, 0, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        bytes
    }

    /// The Sponge's own fields as the patch writes them.
    fn own(saved: &sponge::record::Saved) -> Vec<u8> {
        let mut out = Vec::new();
        sponge::record::write_bytes(saved, &mut out);
        out
    }

    const CLOUD_ZONE: [u8; 5] = [1, 2, 3, 4, 0xFF];

    /// The ground state (patch 78), the armed and exploded ones (exe patch 59).
    const GROUND: u8 = artefact_carry::ground::STATE;
    const ARMED: u8 = sponge::record::STATE_ARMED;
    const EXPLODED: u8 = sponge::record::STATE_EXPLODED;

    /// Whether a Sponge in `base` is in a kit: taken, disabled, armed (its throw state holds it
    /// in its slot) or exploded; free, in a container and on the ground it is in none.
    fn owned(base: u8) -> bool {
        !matches!(base, 0..=2 | GROUND)
    }

    /// Where the Sponge's state byte is, after its amount and owner.
    fn state_at(base: u8) -> usize {
        before_sponge().len() + if owned(base) { 5 } else { 3 }
    }

    /// Where the Sponge's own fields start: after its state (a state past the three bits in the
    /// extended form), its cooldown, a ground copy's release and the activation time.
    fn own_at(base: u8) -> usize {
        let state = if base < 8 { 1 } else { 4 };
        state_at(base) + state + 4 + if base == GROUND { 20 } else { 0 } + 4
    }

    /// The section with the Sponge `saved`, its base `m_state` `base`: in place 1's kit 0, slot 13,
    /// while owned; on the ground with `release`'s 20 bytes.
    fn with_sponge(saved: &sponge::record::Saved, base: u8) -> Vec<u8> {
        with_sponge_released(saved, base, [0xFF; 20])
    }

    fn with_sponge_released(saved: &sponge::record::Saved, base: u8, release: [u8; 20]) -> Vec<u8> {
        use sponge::record::Saved;
        let mut bytes = before_sponge();
        if owned(base) {
            bytes.extend([1, 0, 1, 0, 13]);
        } else {
            bytes.extend([1, 0, 0xff]);
        }
        if base < 8 {
            bytes.push(base);
        } else {
            bytes.extend([0xFF, 0, 0, base]);
        }
        match base {
            1 => bytes.extend([0, 0, 0, 0, 0]),
            2 => bytes.push(0),
            _ => bytes.extend(9u32.to_le_bytes()),
        }
        if base == GROUND {
            bytes.extend(release);
        }
        bytes.extend(5u32.to_le_bytes());
        bytes.extend(own(saved));
        if let Saved::Cloud(_) = saved {
            bytes.extend(CLOUD_ZONE);
            (0..16).for_each(|n| bytes.extend((n as f32).to_le_bytes()));
        }
        bytes
    }

    fn sponge_state(bytes: &[u8]) -> ArtefactBase<'_> {
        let read = GameObjects::read(&section(bytes), &SPONGE_LIST).unwrap();
        let Some(GameObject::Anomaly(anomaly)) = read.objects().next() else {
            panic!("an anomaly")
        };
        anomaly.artefacts().unwrap().artefacts().nth(1).unwrap()
    }

    fn armed(contact: sponge::machine::Contact) -> sponge::machine::Armed {
        use sponge::machine::{Hold, Thrower};
        sponge::machine::Armed {
            thrower: Thrower::Place(sponge::Place::new(1).unwrap()),
            contact,
            hold: Hold::ThrowState,
        }
    }

    fn motion() -> sponge::record::Motion {
        sponge::record::Motion {
            transform: [0.5; 16],
            linear: [1.0, -2.0, 3.0],
            angular: [0.0; 3],
        }
    }

    fn cloud() -> sponge::machine::Cloud {
        use sponge::machine::{Hold, Thrower};
        sponge::machine::Cloud {
            exploded_at: sponge::GameTime(104_000),
            thrower: Thrower::Nobody,
            hold: Hold::Free,
        }
    }

    #[test]
    fn coil_and_rattle_can_spawn_and_be_ready_only_in_map_containers() {
        check_container_states(Artefact::Coil);
        check_container_states(Artefact::Rattle);
    }

    fn check_container_states(core: Artefact) {
        let items = [ArtefactItem { core, uses: Uses::of_amount(-1) }];
        for containers in [0, 1] {
            let anomalies = [Anomaly {
                artefacts: Some(Artefacts { containers, artefacts: &items }),
                states: &[],
            }];
            let map = Map { damage_zones: 0, resupply_zones: 0, anomalies: &anomalies };
            let list = Objects { held: &[], map: &map };
            for state in [1, 2] {
                let mut bytes = std::vec![0, 0, 0, 0, 0, 0xff, 0, 0, 0, 0, 0];
                if containers != 0 {
                    bytes.extend([0, 0, 0, 0, 0, 0]); // container holding artefact 0
                }
                bytes.extend([1, 0, 0xff]); // one use, no owner
                let tag = bytes.len();
                bytes.extend([state, 0]);
                if state == 1 {
                    bytes.extend(500u32.to_le_bytes());
                }
                bytes.extend(0u32.to_le_bytes());
                if containers != 0 {
                    assert_eq!(reason(&list, &bytes), None);
                    bytes[tag] |= 8; // a worn copy cannot be newly spawned
                }
                assert_eq!(field(&list, &bytes), Some("artefact m_state"));
            }
        }
    }

    #[test]
    fn a_sponge_reads_in_every_state_the_game_writes() {
        use sponge::machine::Contact;
        use sponge::record::Saved;
        for base in [0, 1, 2, 3, 5, GROUND] {
            let bytes = with_sponge(&Saved::Held { base }, base);
            assert_eq!(reason(&SPONGE_LIST, &bytes), None, "{base}");
            let artefact = sponge_state(&bytes);
            assert!(!matches!(
                artefact.state(),
                ArtefactState::Armed { .. } | ArtefactState::Exploded { .. }
            ));
            assert_eq!(artefact.last_activation_time_ms(), 5);
        }
        // On the ground with its release, as every kind.
        let drop = artefact_carry::ground::Drop::new([1.0, 2.0, 3.0], 0.5, artefact_carry::carry::Time(7)).unwrap();
        let bytes = with_sponge_released(&Saved::Held { base: GROUND }, GROUND, drop.snapshot());
        assert_eq!(
            sponge_state(&bytes).state(),
            ArtefactState::Dropped { time_left_to_cool: 9, release: Some(drop) }
        );
        assert_eq!(sponge_state(&bytes).owner(), None);
        // Armed in the hand.
        let hand = armed(Contact::Waiting);
        let bytes = with_sponge(&Saved::InHand(hand), ARMED);
        let artefact = sponge_state(&bytes);
        assert_eq!(
            artefact.state(),
            ArtefactState::Armed {
                time_left_to_cool: 9,
                sponge: SpongeArmed::InHand(hand)
            }
        );
        assert_eq!(artefact.last_activation_time_ms(), 5);
        // In the air, with each first contact.
        for contact in [Contact::Waiting, Contact::Seen] {
            let bytes = with_sponge(&Saved::InAir(armed(contact), motion()), ARMED);
            assert_eq!(
                sponge_state(&bytes).state(),
                ArtefactState::Armed {
                    time_left_to_cool: 9,
                    sponge: SpongeArmed::InAir(armed(contact), motion())
                }
            );
        }
        // Its cloud on: the zone's record and the cloud's transform.
        let bytes = with_sponge(&Saved::Cloud(cloud()), EXPLODED);
        let ArtefactState::Exploded {
            time_left_to_cool: 9,
            sponge: SpongeExploded::Cloud {
                cloud: read,
                zone,
                transform,
            },
        } = sponge_state(&bytes).state()
        else {
            panic!("a cloud")
        };
        assert_eq!(read, cloud());
        assert_eq!((zone.last_hit_time_ms(), zone.hitting()), (0x0403_0201, true));
        assert_eq!(transform[15], 15.0);
        // Spent.
        let bytes = with_sponge(&Saved::Spent, EXPLODED);
        assert_eq!(
            sponge_state(&bytes).state(),
            ArtefactState::Exploded {
                time_left_to_cool: 9,
                sponge: SpongeExploded::Spent
            }
        );
    }

    #[test]
    fn sponge_ii_clouds_are_checked_even_on_the_ground_and_during_another_throw() {
        use sponge::gas::{Gas, Mask};
        use sponge::machine::{Contact, Thrower};
        use sponge::record::{self, Saved};
        let owner = sponge::Place::new(1).unwrap();
        let gas = Gas { owner, started: sponge::GameTime(100), prior_uses: 0, centre: [1., 2., 3.] };
        let mut hand = armed(Contact::Waiting);
        hand.thrower = Thrower::SpongeII(owner);
        for (base, saved) in [
            (GROUND, Saved::Held { base: GROUND }),
            (3, Saved::Held { base: 3 }),
            (ARMED, Saved::InHand(hand)),
            (EXPLODED, Saved::Cloud(cloud())),
        ] {
            let mut bytes = with_sponge(&saved, base);
            let mut fields = Vec::new();
            record::write(&saved, Mask::from_bits(0x8001), |f| f.put_bytes(&mut fields));
            for prior_uses in [0, 1] {
                record::write_gas(Gas { prior_uses, ..gas }, |f| f.put_bytes(&mut fields));
                fields.extend(CLOUD_ZONE);
            }
            let start = own_at(base);
            let last = start + fields.len() - 1;
            bytes.splice(start..start + own(&saved).len(), fields);
            let clouds: Vec<_> = sponge_state(&bytes).sponge_clouds().unwrap().collect();
            assert_eq!(clouds.len(), 2);
            assert_eq!((clouds[0].index.get(), clouds[1].index.get()), (0, 15));
            assert_eq!(clouds[0].gas, gas);
            assert_eq!(clouds[1].gas.prior_uses, 1);
            assert!(clouds[0].zone.hitting());
            for end in start..=last { assert!(GameObjects::read(&section(&bytes[..end]), &SPONGE_LIST).is_err()); }
            bytes[last] = 1;
            assert_eq!(field(&SPONGE_LIST, &bytes), Some("m_hitting"));
        }

        // 31 uses with state 7 would be the reserved extension byte if written inline.
        let mut bytes = with_sponge(&Saved::InHand(hand), ARMED);
        let at = state_at(ARMED);
        bytes.splice(at..=at, [0xff, 31, 0, ARMED]);
        assert_eq!(sponge_state(&bytes).wear().uses(), 31);
    }

    #[test]
    fn a_sponge_the_game_never_writes_is_refused() {
        use sponge::machine::Contact;
        use sponge::record::Saved;
        let sponge_at = before_sponge().len();
        // Never active.
        let mut active = with_sponge(&Saved::Held { base: 3 }, 3);
        active[state_at(3)] = 4;
        assert_eq!(field(&SPONGE_LIST, &active), Some("artefact m_state"));
        // The ground state is every kind's; 7 and 8 a Sponge's only.
        let mut onyx = before_sponge();
        onyx.truncate(onyx.len() - 12);
        onyx.extend([1, 0, 0xFF, GROUND, 0, 0, 0, 0]);
        onyx.extend([0xFF; 20]);
        onyx.extend([0; 4]);
        onyx.extend(with_sponge(&Saved::Held { base: 0 }, 0).split_off(sponge_at));
        assert_eq!(reason(&SPONGE_LIST, &onyx), None);
        onyx[before_sponge().len() - 12 + 3] = ARMED;
        assert_eq!(field(&SPONGE_LIST, &onyx), Some("artefact m_state"));
        // An exploded Sponge's 8 is past the three bits: only in the extended form.
        let mut inline = with_sponge(&Saved::Spent, EXPLODED);
        let at = state_at(EXPLODED);
        inline.splice(at..at + 4, [EXPLODED]);
        assert!(reason(&SPONGE_LIST, &inline).is_some());
        // On the ground a Sponge is unarmed: its pin is in.
        let ground = with_sponge(&Saved::InHand(armed(Contact::Waiting)), GROUND);
        assert_eq!(field(&SPONGE_LIST, &ground), Some("m_is_pin_pulled"));
        // Its own fields, at their place in the message: a fuse while
        // unarmed, a pin not pulled while armed, a thrower past the 20, a
        // hold neither 0 nor 1.
        for (base, saved, offset, value, name) in [
            (0, Saved::Held { base: 0 }, 0, 0, "m_explode_time_ms"),
            (GROUND, Saved::Held { base: GROUND }, 0, 0, "m_explode_time_ms"),
            (ARMED, Saved::InHand(armed(Contact::Waiting)), 4, 0, "m_is_pin_pulled"),
            (ARMED, Saved::InHand(armed(Contact::Waiting)), 7, 20, "m_zone_owner"),
            (EXPLODED, Saved::Cloud(cloud()), 8, 2, "m_throw_state_holds"),
            (EXPLODED, Saved::Spent, 8, 0, "m_throw_state_holds"),
        ] {
            let mut bytes = with_sponge(&saved, base);
            let at = own_at(base) + offset;
            bytes[at] = value;
            assert!(
                matches!(
                    reason(&SPONGE_LIST, &bytes),
                    Some(Reason::ObjectsField {
                        fault: ObjectFault::Value { field, at: fault_at, .. },
                        ..
                    }) if field == name && fault_at == 0x100 + at
                ),
                "{name}: {:?}",
                reason(&SPONGE_LIST, &bytes)
            );
        }
        // A thrown Sponge's motion and a cloud's transform are numbers; the
        // zone's m_hitting a bool.
        let mut air = with_sponge(&Saved::InAir(armed(Contact::Seen), motion()), ARMED);
        let motion_at = own_at(ARMED) + 6;
        air[motion_at..motion_at + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(field(&SPONGE_LIST, &air), Some("m_transform"));
        let mut cloud_bytes = with_sponge(&Saved::Cloud(cloud()), EXPLODED);
        let zone_at = own_at(EXPLODED) + 9;
        cloud_bytes[zone_at + 4] = 1;
        assert_eq!(field(&SPONGE_LIST, &cloud_bytes), Some("m_hitting"));
        let mut cloud_bytes = with_sponge(&Saved::Cloud(cloud()), EXPLODED);
        let end = cloud_bytes.len();
        cloud_bytes[end - 4..].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert_eq!(
            field(&SPONGE_LIST, &cloud_bytes),
            Some("m_damage_zone->get_collision_geometry(0)->transform()")
        );
        // Cut short anywhere: the section does not read to its end.
        for (saved, base) in [(Saved::Held { base: 0 }, 0), (Saved::Held { base: GROUND }, GROUND), (Saved::Spent, EXPLODED)] {
            let mut bytes = with_sponge(&saved, base);
            bytes.pop();
            assert!(matches!(
                reason(&SPONGE_LIST, &bytes),
                Some(Reason::ObjectsUnread { .. })
            ));
        }
        let mut cloud_bytes = with_sponge(&Saved::Cloud(cloud()), EXPLODED);
        cloud_bytes.truncate(cloud_bytes.len() - 64);
        assert!(matches!(
            reason(&SPONGE_LIST, &cloud_bytes),
            Some(Reason::ObjectsUnread { .. })
        ));
    }
}

// The section's writers: the same bytes, in the same order, as the readers above take. An
// object is written part by part in its reader's order; what stands between the parts (a
// group's zones, an anomaly's containers and artefacts) is the caller's, each by its own writer.

use crate::writer::{NoRoom, Writer};

impl Kit {
    /// A place's kit, below [`KITS`].
    pub fn of(kit: u8) -> Option<Kit> {
        (usize::from(kit) < KITS).then_some(Kit(kit))
    }
}

impl ArtefactSlot {
    /// An inventory slot an artefact is held in, 13..18.
    pub fn of(slot: u8) -> Option<ArtefactSlot> {
        Self::new(slot)
    }
}

impl UsableObject {
    /// A usable object of these users (at most 20: a longer list is no usable object).
    pub fn write(out: &mut Writer<'_>, users: &[Place]) -> Result<(), NoRoom> {
        out.u8(u8::try_from(users.len()).unwrap_or(u8::MAX))?;
        users.iter().try_for_each(|user| out.u8(user.get()))
    }
}

/// A body's place and motion in the physics world, to write one ([`Motion`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionFields {
    pub transform: [f32; 16],
    pub linear_velocity: [f32; 3],
    pub angular_velocity: [f32; 3],
}

impl MotionFields {
    pub fn write(&self, out: &mut Writer<'_>) -> Result<(), NoRoom> {
        out.f32s(&self.transform)?;
        out.f32s(&self.linear_velocity)?;
        out.f32s(&self.angular_velocity)
    }
}

/// What a grenade says, to write one ([`GrenadeCore`]): each part there or not, as its bit of
/// `current_state` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrenadeFields {
    /// `m_explode_time_ms` and `m_id` of a thrown one.
    pub thrown: Option<(u32, u32)>,
    /// Exe patch 180's toxic cloud: the blast's ms and its centre.
    pub cloud: Option<(u32, [f32; 3])>,
    pub motion: Option<MotionFields>,
    pub flag_144: bool,
}

impl GrenadeFields {
    pub fn write(&self, out: &mut Writer<'_>) -> Result<(), NoRoom> {
        let bit = |set: bool, bit: u8| if set { bit } else { 0 };
        out.u8(
            bit(self.motion.is_some(), GrenadeCore::IN_PHYSICS)
                | bit(self.thrown.is_some(), GrenadeCore::THROWN)
                | bit(self.flag_144, GrenadeCore::FLAG_144)
                | bit(self.cloud.is_some(), GrenadeCore::CLOUD),
        )?;
        if let Some((explode_time_ms, id)) = self.thrown {
            out.u32(explode_time_ms)?;
            out.u32(id)?;
        }
        if let Some((blast, centre)) = self.cloud {
            let cloud = technical_skills::smoke::Cloud { blast: technical_skills::Clock(blast), centre };
            out.bytes(&cloud.to_bytes())?;
        }
        match &self.motion {
            Some(motion) => motion.write(out),
            None => Ok(()),
        }
    }
}

/// What a trap that is not removed says, to write it ([`PlacedTrap`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedTrapFields {
    pub action_time_ms: u32,
    pub transform: [f32; 16],
    pub state_timer: u32,
    pub deploy_time_ms: u32,
}

impl PlacedTrapFields {
    fn write(&self, out: &mut Writer<'_>) -> Result<(), NoRoom> {
        out.u32(self.action_time_ms)?;
        out.f32s(&self.transform)?;
        out.u32(self.state_timer)?;
        out.u32(self.deploy_time_ms)
    }
}

/// A trap, to write one ([`BoobyTrapCore`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoobyTrapFields<'a> {
    Removed,
    Armed { placed: PlacedTrapFields, users: &'a [Place] },
    Fired(PlacedTrapFields),
    Disarmed(PlacedTrapFields),
}

impl BoobyTrapFields<'_> {
    pub fn write(&self, out: &mut Writer<'_>) -> Result<(), NoRoom> {
        match self {
            BoobyTrapFields::Removed => out.u8(0),
            BoobyTrapFields::Armed { placed, users } => {
                out.u8(1)?;
                placed.write(out)?;
                UsableObject::write(out, users)
            }
            BoobyTrapFields::Fired(placed) => {
                out.u8(2)?;
                placed.write(out)
            }
            BoobyTrapFields::Disarmed(placed) => {
                out.u8(3)?;
                placed.write(out)
            }
        }
    }
}

impl DamageZoneCore {
    /// A zone's core of these fields.
    pub fn of(last_hit_time_ms: u32, hitting: bool) -> Self {
        Self { last_hit_time_ms, hitting }
    }

    pub fn write(&self, out: &mut Writer<'_>) -> Result<(), NoRoom> {
        out.u32(self.last_hit_time_ms)?;
        out.bool(self.hitting)
    }
}

/// The head of a switched zone group ([`ZoneGroup::Switched`]): its recharge time and a bit for
/// each of its zones, in zone order, set for one that is on. The cores of the zones that are on
/// follow, in zone order ([`DamageZoneCore::write`]); a group that keeps all its zones on has no
/// head, only every zone's core.
pub fn write_switched_group(
    out: &mut Writer<'_>,
    next_recharge_time: u32,
    zones: impl IntoIterator<Item = bool>,
) -> Result<(), NoRoom> {
    out.u32(next_recharge_time)?;
    let (mut bits, mut held) = (0u8, 0u32);
    for on in zones {
        if on {
            bits |= 1u8.checked_shl(held).unwrap_or(0);
        }
        held = held.saturating_add(1);
        if held == 8 {
            out.u8(bits)?;
            (bits, held) = (0, 0);
        }
    }
    if held != 0 {
        out.u8(bits)?;
    }
    Ok(())
}

/// What an anomaly says before its current state's zone groups, to write it
/// ([`GenericAnomalyCore`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnomalyHeadFields {
    /// With `artefacts_enabled`: `m_next_artefact_spawn_time_ms` when
    /// `m_need_to_spawn_artefacts` is set. `None`: an anomaly that grows no artefacts.
    pub next_spawn_time_ms: Option<Option<u32>>,
    pub energy_current: f32,
    /// The current state's index and `m_finish_time_ms`; its groups follow.
    pub state: Option<(u8, u32)>,
}

impl AnomalyHeadFields {
    pub fn write(&self, out: &mut Writer<'_>) -> Result<(), NoRoom> {
        match self.next_spawn_time_ms {
            Some(Some(time)) => {
                out.bool(true)?;
                out.u32(time)?;
            }
            Some(None) => out.bool(false)?,
            None => {}
        }
        out.f32(self.energy_current)?;
        match self.state {
            Some((index, finish_time_ms)) => {
                out.u8(index)?;
                out.u32(finish_time_ms)
            }
            None => out.u8(u8::MAX),
        }
    }
}

/// What an anomaly says after its current state's zone groups: its `events_mask` and
/// `m_random.seed()`. Its containers and its artefacts follow.
pub fn write_anomaly_tail(
    out: &mut Writer<'_>,
    zone_trigger_event: bool,
    shoot_trigger_event: bool,
    random_seed: u32,
) -> Result<(), NoRoom> {
    let zone = if zone_trigger_event { GenericAnomalyCore::ZONE_TRIGGER } else { 0 };
    let shoot = if shoot_trigger_event { GenericAnomalyCore::SHOOT_TRIGGER } else { 0 };
    out.u8(zone | shoot)?;
    out.u32(random_seed)
}

/// An artefact container, to write one ([`ArtefactContainerCore`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerFields<'a> {
    pub users: &'a [Place],
    /// `m_artefact`'s id in the world's artefacts.
    pub artefact: Option<u8>,
    pub next_artefact_spawn_time_ms: u32,
}

impl ContainerFields<'_> {
    pub fn write(&self, out: &mut Writer<'_>) -> Result<(), NoRoom> {
        UsableObject::write(out, self.users)?;
        out.u8_or_none(self.artefact)?;
        out.u32(self.next_artefact_spawn_time_ms)
    }
}

/// A `sponge::record` field into a world's bytes.
fn write_sponge_field(out: &mut Writer<'_>, field: sponge::record::Field) -> Result<(), NoRoom> {
    use sponge::record::Field;
    match field {
        Field::U32 { value, .. } => out.u32(value),
        Field::U8 { value, .. } => out.u8(value),
        Field::Matrix { value, .. } => out.f32s(&value),
        Field::Float3 { value, .. } => out.f32s(&value),
    }
}

/// An artefact, to write one ([`ArtefactBase`]): its `inventory_item`, its `artefact_base`, an
/// active one's core, and a Sponge's own after them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtefactFields<'a> {
    pub amount: u16,
    /// The kit it is in: `player_id`, `player_profile_id`, `m_slot_id`.
    pub owner: Option<(Place, Kit, ArtefactSlot)>,
    pub wear: super::ArtefactWear,
    pub state: ArtefactState,
    pub last_activation_time_ms: u32,
    /// A Sponge's detached clouds, in zone index order (an entry that is `None` is skipped);
    /// `None` for an artefact of another kind, which saves nothing of a Sponge's.
    pub sponge_clouds: Option<&'a [Option<SpongeGas>]>,
}

impl ArtefactFields<'_> {
    pub fn write(&self, out: &mut Writer<'_>) -> Result<(), NoRoom> {
        use sponge::record::Saved;
        out.u16(self.amount)?;
        match self.owner {
            Some((place, kit, slot)) => {
                out.u8(place.get())?;
                out.u8(kit.get())?;
                out.u8(slot.get())?;
            }
            None => out.u8(u8::MAX)?,
        }
        let (state, own) = match self.state {
            ArtefactState::Free { .. } => (0, Saved::Held { base: 0 }),
            ArtefactState::Spawning { .. } => (1, Saved::Held { base: 1 }),
            ArtefactState::Ready { .. } => (2, Saved::Held { base: 2 }),
            ArtefactState::Taken { .. } => (3, Saved::Held { base: 3 }),
            ArtefactState::Active { .. } => (4, Saved::Held { base: 4 }),
            ArtefactState::Disabled { .. } => (5, Saved::Held { base: 5 }),
            ArtefactState::Dropped { .. } => {
                (artefact_carry::ground::STATE, Saved::Held { base: artefact_carry::ground::STATE })
            }
            ArtefactState::Armed { sponge: SpongeArmed::InHand(armed), .. } => {
                (sponge::record::STATE_ARMED, Saved::InHand(armed))
            }
            ArtefactState::Armed { sponge: SpongeArmed::InAir(armed, motion), .. } => {
                (sponge::record::STATE_ARMED, Saved::InAir(armed, motion))
            }
            ArtefactState::Exploded { sponge: SpongeExploded::Cloud { cloud, .. }, .. } => {
                (sponge::record::STATE_EXPLODED, Saved::Cloud(cloud))
            }
            ArtefactState::Exploded { sponge: SpongeExploded::Spent, .. } => {
                (sponge::record::STATE_EXPLODED, Saved::Spent)
            }
        };
        match self.wear.inline(state) {
            Some(tag) => out.u8(tag)?,
            None => {
                out.u8(super::ArtefactWear::EXTENDED)?;
                out.u16(self.wear.uses())?;
                out.u8(state)?;
            }
        }
        match self.state {
            ArtefactState::Free { time_left_to_cool }
            | ArtefactState::Taken { time_left_to_cool }
            | ArtefactState::Disabled { time_left_to_cool }
            | ArtefactState::Armed { time_left_to_cool, .. }
            | ArtefactState::Exploded { time_left_to_cool, .. } => {
                out.u32(time_left_to_cool)?;
                out.u32(self.last_activation_time_ms)?;
            }
            ArtefactState::Spawning { container_id, time_left_to_spawn } => {
                out.u8(container_id)?;
                out.u32(time_left_to_spawn)?;
                out.u32(self.last_activation_time_ms)?;
            }
            ArtefactState::Ready { container_id } => {
                out.u8(container_id)?;
                out.u32(self.last_activation_time_ms)?;
            }
            ArtefactState::Active { time_left_to_cool, reached, core } => {
                out.u32(time_left_to_cool)?;
                out.u32(reached.bits())?;
                out.u32(self.last_activation_time_ms)?;
                out.u32(core.time_left_to_deactivate())?;
                if let ActiveCore::Onyx { damage_to_absorb, .. } = core {
                    out.finite(damage_to_absorb)?;
                }
            }
            ArtefactState::Dropped { time_left_to_cool, release } => {
                out.u32(time_left_to_cool)?;
                out.bytes(&release.map_or([0xFF; 20], artefact_carry::ground::Drop::snapshot))?;
                out.u32(self.last_activation_time_ms)?;
            }
        }
        let Some(clouds) = self.sponge_clouds else {
            return Ok(());
        };
        let mut mask = sponge::gas::Mask::default();
        clouds.iter().flatten().for_each(|cloud| mask.insert(cloud.index));
        let mut wrote = Ok(());
        sponge::record::write(&own, mask, |field| {
            if wrote.is_ok() {
                wrote = write_sponge_field(out, field);
            }
        });
        wrote?;
        for cloud in clouds.iter().flatten() {
            sponge::record::write_gas(cloud.gas, |field| {
                if wrote.is_ok() {
                    wrote = write_sponge_field(out, field);
                }
            });
            wrote?;
            cloud.zone.write(out)?;
        }
        if let ArtefactState::Exploded { sponge: SpongeExploded::Cloud { zone, transform, .. }, .. } = self.state {
            zone.write(out)?;
            write_sponge_field(out, sponge::record::cloud_transform(transform))?;
        }
        Ok(())
    }
}
