//! A sponge in a world: its fields after artefact_base's record (0.28d0's
//! artefact_sponge_core::serialize 0x513A70 / deserialize 0x513C80, their
//! names and lines kept, three of ours after them), parsed once into a
//! [`Saved`] and written from one. Little-endian, no padding:
//!
//! ```text
//! u32  m_explode_time_ms      the cloud's start, FFFFFFFFh otherwise
//! u8   m_is_pin_pulled        1 armed (game state 7), else 0
//! u8   thrown()               1 armed in the air, else 0
//! thrown: f32 x 16 m_transform, f32 x 3 linear_velocity, f32 x 3 angular_velocity
//! u8   m_contact              armed: 1 waiting, 3 seen; else 0
//! u8   m_zone_owner           place (< 20), bit 7 Sponge II when armed, FFh nobody
//! u8   m_throw_state_holds    bit 0 holds, bit 7 a detached cloud mask follows
//! if present: u32 m_cloud_mask (nonzero low 16 bits), then in zone index order:
//!   u32 start, u8 owner, u32 prior uses (u16), f32 x 3 centre, damage_zone_core
//! exploded with its cloud on: the damage zone's own record (damage_zone_core's
//! serializable +130h, 0x3193F0), then f32 x 16, the cloud's transform
//! ```
//!
//! The game state (artefact_base's m_state, read before) says which: 0..3, 5 or
//! patch 78's ground copy (6) [`Saved::Held`], 7 armed, 8 exploded
//! ([`Saved::Cloud`]) or spent. Any other combination is no sponge the game
//! writes and is refused, naming the field.

use crate::gas::{Gas, Mask};
use crate::machine::{Armed, Cloud, Contact, Hold, State, Thrower};
use crate::{GameTime, Place};

/// m_explode_time_ms when no cloud is active.
pub const NO_CLOUD: u32 = 0xFFFF_FFFF;
/// m_zone_owner of no thrower.
pub const NOBODY: u8 = 0xFF;
const RECOVERABLE: u8 = 0x80;
const HAS_CLOUDS: u8 = 0x80;
/// The game states (artefact_base +280h) the Sponge adds: the two past every other artefact's,
/// as in the builds that have it. Retail 0.69d0 arms its Sponge at the pull with 7 and bursts it
/// with 8 (its set_state, vtable +170h, at 0x20039F84D and 0x20039FFDD), past its base game's
/// 0..6; 0.28d0 uses 6 and 7 past its 0..5 (0x5145D8, 0x514304). 0.26g's base has 0..5, and
/// patch 78's ground copy (`artefact_carry::ground::STATE`, 6) is one more every kind has.
pub const STATE_ARMED: u8 = artefact_carry::ground::STATE + 1;
pub const STATE_EXPLODED: u8 = artefact_carry::ground::STATE + 2;
/// The last of artefact_base's own states (5, its holder dead).
pub const STATE_LAST_BASE: u8 = 5;
/// On the ground (patch 78): an unarmed sponge as any artefact there.
const STATE_GROUND: u8 = artefact_carry::ground::STATE;

/// Where an armed sponge is in the air: its body's transform and velocities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub transform: [f32; 16],
    pub linear: [f32; 3],
    pub angular: [f32; 3],
}

/// What a world says of a sponge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Saved {
    /// Unarmed, including spawning (1), ready in a container (2) and dropped (6).
    Held { base: u8 },
    InHand(Armed),
    InAir(Armed, Motion),
    /// The zone's record and the cloud's transform follow.
    Cloud(Cloud),
    Spent,
}

impl Saved {
    /// What `state` writes; `motion` is asked only in the air.
    pub fn of(state: &State, base: u8, motion: impl FnOnce() -> Motion) -> Saved {
        match *state {
            State::Held => Saved::Held { base },
            State::InHand(armed) => Saved::InHand(armed),
            State::InAir(air) => Saved::InAir(air.armed, motion()),
            State::Cloud(cloud) => Saved::Cloud(cloud),
            State::Spent => Saved::Spent,
        }
    }
}

/// A field as the game's writers take it: its 0.28 name and line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    U32 { name: &'static str, line: u32, value: u32 },
    U8 { name: &'static str, line: u32, value: u8 },
    Matrix { name: &'static str, line: u32, value: [f32; 16] },
    Float3 { name: &'static str, line: u32, value: [f32; 3] },
}

impl Field {
    /// Its bytes in a world: little-endian, no padding.
    pub fn put_bytes(self, out: &mut impl Extend<u8>) {
        match self {
            Field::U32 { value, .. } => out.extend(value.to_le_bytes()),
            Field::U8 { value, .. } => out.extend([value]),
            Field::Matrix { value, .. } => out.extend(value.iter().flat_map(|v| v.to_le_bytes())),
            Field::Float3 { value, .. } => out.extend(value.iter().flat_map(|v| v.to_le_bytes())),
        }
    }
}

/// The cloud's transform after the zone's record: its geometry's (as 0.28
/// wrote it), upright on the floor below the burst.
pub fn cloud_transform(value: [f32; 16]) -> Field {
    Field::Matrix { name: "m_damage_zone->get_collision_geometry(0)->transform()", line: 0x4F, value }
}

fn wire_contact(contact: Contact) -> u8 {
    match contact {
        Contact::Waiting => 1,
        Contact::Seen => 3,
    }
}

fn wire_thrower(thrower: Thrower) -> u8 {
    match thrower {
        Thrower::Nobody => NOBODY,
        Thrower::Place(place) => place.get(),
        Thrower::SpongeII(place) => RECOVERABLE | place.get(),
    }
}

fn wire_hold(hold: Hold) -> u8 {
    match hold {
        Hold::Free => 0,
        Hold::ThrowState => 1,
    }
}

/// The sponge's fields of `saved`, in order (the zone's record and
/// [`cloud_transform`] of a cloud are the caller's after them).
pub fn write(saved: &Saved, clouds: Mask, mut put: impl FnMut(Field)) {
    let (explode, pin, armed) = match saved {
        Saved::Held { .. } | Saved::Spent => (NO_CLOUD, 0, None),
        Saved::InHand(armed) | Saved::InAir(armed, _) => (NO_CLOUD, 1, Some(armed)),
        Saved::Cloud(cloud) => (cloud.exploded_at.0, 0, None),
    };
    put(Field::U32 { name: "m_explode_time_ms", line: 0x3B, value: explode });
    put(Field::U8 { name: "m_is_pin_pulled", line: 0x3C, value: pin });
    let motion = match saved {
        Saved::InAir(_, motion) => Some(motion),
        _ => None,
    };
    put(Field::U8 { name: "thrown()", line: 0x3D, value: u8::from(motion.is_some()) });
    if let Some(motion) = motion {
        put(Field::Matrix { name: "m_transform", line: 0x41, value: motion.transform });
        put(Field::Float3 { name: "linear_velocity", line: 0x44, value: motion.linear });
        put(Field::Float3 { name: "angular_velocity", line: 0x47, value: motion.angular });
    }
    let (thrower, hold) = match saved {
        Saved::Held { .. } => (Thrower::Nobody, Hold::Free),
        Saved::Spent => (Thrower::Nobody, Hold::ThrowState),
        Saved::InHand(armed) | Saved::InAir(armed, _) => (armed.thrower, armed.hold),
        Saved::Cloud(cloud) => (cloud.thrower, cloud.hold),
    };
    put(Field::U8 { name: "m_contact", line: 0x48, value: armed.map_or(0, |a| wire_contact(a.contact)) });
    put(Field::U8 { name: "m_zone_owner", line: 0x49, value: wire_thrower(thrower) });
    let flags = wire_hold(hold) | if clouds.bits() == 0 { 0 } else { HAS_CLOUDS };
    put(Field::U8 { name: "m_throw_state_holds", line: 0x4A, value: flags });
    if clouds.bits() != 0 {
        put(Field::U32 { name: "m_cloud_mask", line: 0x50, value: clouds.bits().into() });
    }
}

/// One detached cloud, immediately followed by the native zone's own record.
pub fn write_gas(gas: Gas, mut put: impl FnMut(Field)) {
    put(Field::U32 { name: "m_cloud_start", line: 0x51, value: gas.started.0 });
    put(Field::U8 { name: "m_cloud_owner", line: 0x52, value: gas.owner.get() });
    put(Field::U32 { name: "m_cloud_prior_uses", line: 0x53, value: gas.prior_uses.into() });
    put(Field::Float3 { name: "m_cloud_centre", line: 0x54, value: gas.centre });
}

/// [`write`]'s bytes, as a world holds them.
pub fn write_bytes(saved: &Saved, out: &mut impl Extend<u8>) {
    write(saved, Mask::default(), |field| field.put_bytes(out));
}

/// Why bytes are no sponge's: where (from the start of the slice) and what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Cut short: `at` needed more bytes.
    Short { at: usize },
    /// A field holds a value the game never writes there (in that state).
    Value { at: usize, field: &'static str, value: u32 },
    /// A float is not a number.
    NotNumber { at: usize, field: &'static str },
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Fault> {
        let end = self.at.checked_add(N).filter(|&end| end <= self.bytes.len()).ok_or(Fault::Short { at: self.at })?;
        let out = self.bytes[self.at..end].try_into().map_err(|_| Fault::Short { at: self.at })?;
        self.at = end;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, Fault> {
        self.take::<4>().map(u32::from_le_bytes)
    }

    fn u8(&mut self) -> Result<(usize, u8), Fault> {
        let at = self.at;
        self.take::<1>().map(|[b]| (at, b))
    }

    fn floats<const N: usize>(&mut self, field: &'static str) -> Result<[f32; N], Fault> {
        let at = self.at;
        let mut out = [0.0; N];
        for value in &mut out {
            *value = f32::from_le_bytes(self.take::<4>()?);
            if !value.is_finite() {
                return Err(Fault::NotNumber { at, field });
            }
        }
        Ok(out)
    }
}

fn refuse<T>(at: usize, field: &'static str, value: u32) -> Result<T, Fault> {
    Err(Fault::Value { at, field, value })
}

/// The sponge's fields at the start of `bytes`, its game state `base` read
/// before them: what they say and how many bytes they took. A cloud's
/// zone record and transform follow them ([`parse_cloud_transform`]).
pub fn parse(base: u8, bytes: &[u8]) -> Result<(Saved, Mask, usize), Fault> {
    let mut r = Reader { bytes, at: 0 };
    let explode_at = r.at;
    let explode = r.u32()?;
    let (pin_at, pin) = r.u8()?;
    let (thrown_at, thrown) = r.u8()?;
    let armed = match (base, pin) {
        (STATE_ARMED, 1) => true,
        (STATE_ARMED, _) | (0..=STATE_LAST_BASE | STATE_GROUND | STATE_EXPLODED, 1..) => {
            return refuse(pin_at, "m_is_pin_pulled", pin.into());
        }
        (0..=STATE_LAST_BASE | STATE_GROUND | STATE_EXPLODED, 0) => false,
        (_, _) => return refuse(0, "artefact m_state", base.into()),
    };
    let motion = match thrown {
        0 => None,
        1 if armed => {
            let transform = r.floats::<16>("m_transform")?;
            let linear = r.floats::<3>("linear_velocity")?;
            let angular = r.floats::<3>("angular_velocity")?;
            Some(Motion { transform, linear, angular })
        }
        _ => return refuse(thrown_at, "thrown()", thrown.into()),
    };
    let (contact_at, contact) = r.u8()?;
    // seen only in the air: in the hand its body is in no physics world
    let contact = match (armed, contact) {
        (true, 1) => Contact::Waiting,
        (true, 3) if motion.is_some() => Contact::Seen,
        (false, 0) => Contact::Waiting,
        _ => return refuse(contact_at, "m_contact", contact.into()),
    };
    let (owner_at, owner) = r.u8()?;
    let thrower = match (owner, Place::new(owner & !RECOVERABLE)) {
        (NOBODY, _) => Thrower::Nobody,
        (_, Some(place)) if owner & RECOVERABLE == 0 => Thrower::Place(place),
        (_, Some(place)) if armed => Thrower::SpongeII(place),
        _ => return refuse(owner_at, "m_zone_owner", owner.into()),
    };
    let (hold_at, flags) = r.u8()?;
    let hold = match flags & !HAS_CLOUDS {
        0 => Hold::Free,
        1 => Hold::ThrowState,
        _ => return refuse(hold_at, "m_throw_state_holds", flags.into()),
    };
    let clouds = if flags & HAS_CLOUDS != 0 {
        let at = r.at;
        let mask = r.u32()?;
        match u16::try_from(mask) {
            Ok(bits) if bits != 0 => Mask::from_bits(bits),
            _ => return refuse(at, "m_cloud_mask", mask),
        }
    } else {
        Mask::default()
    };
    let saved = if armed {
        if explode != NO_CLOUD {
            return refuse(explode_at, "m_explode_time_ms", explode);
        }
        if motion.is_none() && hold != Hold::ThrowState {
            return refuse(hold_at, "m_throw_state_holds", wire_hold(hold).into());
        }
        let armed = Armed { thrower, contact, hold };
        match motion {
            Some(motion) => Saved::InAir(armed, motion),
            None => Saved::InHand(armed),
        }
    } else if base == STATE_EXPLODED && explode != NO_CLOUD {
        Saved::Cloud(Cloud { exploded_at: GameTime(explode), thrower, hold })
    } else {
        // unarmed: no fuse, no thrower; spent is the exploded state's with a throw state holding it
        if explode != NO_CLOUD {
            return refuse(explode_at, "m_explode_time_ms", explode);
        }
        if thrower != Thrower::Nobody {
            return refuse(owner_at, "m_zone_owner", owner.into());
        }
        match (base, hold) {
            (STATE_EXPLODED, Hold::ThrowState) => Saved::Spent,
            // never 4 (active): its action slot is the Sponge's, artefact_base's 0x313339 never runs
            (0..=3 | STATE_LAST_BASE | STATE_GROUND, Hold::Free) => Saved::Held { base },
            _ => return refuse(hold_at, "m_throw_state_holds", wire_hold(hold).into()),
        }
    };
    Ok((saved, clouds, r.at))
}

/// One detached cloud's fixed fields, before its native damage zone.
pub fn parse_gas(bytes: &[u8]) -> Result<(Gas, usize), Fault> {
    let mut r = Reader { bytes, at: 0 };
    let started = GameTime(r.u32()?);
    let (at, place) = r.u8()?;
    let Some(owner) = Place::new(place) else { return refuse(at, "m_cloud_owner", place.into()) };
    let at = r.at;
    let uses = r.u32()?;
    let Ok(prior_uses) = u16::try_from(uses) else { return refuse(at, "m_cloud_prior_uses", uses) };
    let centre = r.floats("m_cloud_centre")?;
    Ok((Gas { started, owner, prior_uses, centre }, r.at))
}

/// The cloud's transform after a cloud's zone record: 64 bytes.
pub fn parse_cloud_transform(bytes: &[u8]) -> Result<([f32; 16], usize), Fault> {
    let mut r = Reader { bytes, at: 0 };
    let transform = r.floats::<16>("m_damage_zone->get_collision_geometry(0)->transform()")?;
    Ok((transform, r.at))
}

#[cfg(test)]
mod tests {
    use super::*;

    extern crate std;
    use std::vec::Vec;

    fn bytes(saved: &Saved) -> Vec<u8> {
        let mut out = Vec::new();
        write_bytes(saved, &mut out);
        out
    }

    fn base_of(saved: &Saved) -> u8 {
        match saved {
            Saved::Held { base } => *base,
            Saved::InHand(_) | Saved::InAir(..) => STATE_ARMED,
            Saved::Cloud(_) | Saved::Spent => STATE_EXPLODED,
        }
    }

    #[test]
    fn armed_skill_and_detached_zones_have_bounded_independent_records() {
        let owner = Place::new(19).unwrap();
        let armed = Armed { thrower: Thrower::SpongeII(owner), contact: Contact::Waiting, hold: Hold::ThrowState };
        let saved = Saved::InHand(armed);
        let mask = Mask::from_bits(0x8001);
        let mut b = Vec::new();
        write(&saved, mask, |f| f.put_bytes(&mut b));
        assert_eq!(parse(STATE_ARMED, &b), Ok((saved, mask, 13)));
        assert_eq!(b[7..9], [0x93, 0x81]);
        for end in 0..b.len() { assert!(parse(STATE_ARMED, &b[..end]).is_err()); }
        for bits in [0_u32, 0x1_0000] {
            b[9..].copy_from_slice(&bits.to_le_bytes());
            assert!(matches!(parse(STATE_ARMED, &b), Err(Fault::Value { field: "m_cloud_mask", .. })));
        }
        b[7] = 0x94;
        assert!(matches!(parse(STATE_ARMED, &b), Err(Fault::Value { field: "m_zone_owner", .. })));
        let gas = Gas { owner, started: GameTime(u32::MAX), prior_uses: 31, centre: [1.5, 0.0, -7.0] };
        b.clear();
        write_gas(gas, |f| f.put_bytes(&mut b));
        assert_eq!(parse_gas(&b), Ok((gas, b.len())));
        for end in 0..b.len() { assert!(parse_gas(&b[..end]).is_err()); }
        b[4] = 20;
        assert!(matches!(parse_gas(&b), Err(Fault::Value { field: "m_cloud_owner", .. })));
        b[4] = 0;
        b[7] = 1;
        assert!(matches!(parse_gas(&b), Err(Fault::Value { field: "m_cloud_prior_uses", .. })));
        b[7] = 0;
        b[9..13].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert!(matches!(parse_gas(&b), Err(Fault::NotNumber { field: "m_cloud_centre", .. })));
    }

    #[test]
    fn every_state_round_trips() {
        let thrower = Thrower::Place(Place::new(7).unwrap());
        let armed = Armed { thrower, contact: Contact::Seen, hold: Hold::ThrowState };
        let motion = Motion { transform: [0.5; 16], linear: [1.0, -2.0, 3.0], angular: [0.0; 3] };
        let all = [
            Saved::Held { base: 0 },
            Saved::Held { base: 1 },
            Saved::Held { base: 2 },
            Saved::Held { base: 3 },
            Saved::Held { base: STATE_LAST_BASE },
            Saved::Held { base: STATE_GROUND },
            Saved::InHand(Armed { contact: Contact::Waiting, ..armed }),
            Saved::InAir(armed, motion),
            Saved::InAir(Armed { thrower: Thrower::Nobody, contact: Contact::Waiting, hold: Hold::Free }, motion),
            Saved::Cloud(Cloud { exploded_at: GameTime(103000), thrower, hold: Hold::Free }),
            Saved::Spent,
        ];
        for saved in all {
            let b = bytes(&saved);
            assert_eq!(parse(base_of(&saved), &b), Ok((saved, Mask::default(), b.len())), "{saved:?}");
        }
        assert_eq!(bytes(&Saved::Held { base: 0 }).len(), 9);
        assert_eq!(bytes(&Saved::InAir(armed, motion)).len(), 9 + 64 + 24);
    }

    #[test]
    fn a_container_copy_has_only_its_unarmed_fields() {
        for base in [1, 2] {
            let held = bytes(&Saved::Held { base });
            for (at, value, field) in [
                (0, 0, "m_explode_time_ms"),
                (4, 1, "m_is_pin_pulled"),
                (5, 1, "thrown()"),
                (6, 1, "m_contact"),
                (7, 0, "m_zone_owner"),
                (8, 1, "m_throw_state_holds"),
            ] {
                let mut bad = held.clone();
                bad[at] = value;
                assert!(matches!(parse(base, &bad), Err(Fault::Value { at: pos, field: key, .. })
                    if (pos, key) == (at, field)));
            }
        }
    }

    #[test]
    fn refuses_what_the_game_never_writes() {
        let held = bytes(&Saved::Held { base: 0 });
        assert_eq!(parse(9, &held), Err(Fault::Value { at: 0, field: "artefact m_state", value: 9 }));
        assert!(matches!(parse(STATE_GROUND, &bytes(&Saved::InHand(Armed {
            thrower: Thrower::Nobody, contact: Contact::Waiting, hold: Hold::ThrowState,
        }))), Err(Fault::Value { field: "m_is_pin_pulled", .. })));
        assert!(matches!(parse(STATE_ARMED, &held), Err(Fault::Value { field: "m_is_pin_pulled", .. })));
        assert!(matches!(parse(STATE_EXPLODED, &held), Err(Fault::Value { field: "m_throw_state_holds", .. })));
        assert!(matches!(parse(4, &held), Err(Fault::Value { field: "m_throw_state_holds", .. })));
        let seen = Armed { thrower: Thrower::Nobody, contact: Contact::Seen, hold: Hold::Free };
        assert!(matches!(parse(STATE_ARMED, &bytes(&Saved::InHand(seen))), Err(Fault::Value { field: "m_contact", .. })));
        assert_eq!(parse(0, &held[..8]), Err(Fault::Short { at: 8 }));
        let mut bad = held.clone();
        bad[7] = 20;
        assert!(matches!(parse(0, &bad), Err(Fault::Value { field: "m_zone_owner", .. })));
        let mut bad = held.clone();
        bad[6] = 1;
        assert!(matches!(parse(0, &bad), Err(Fault::Value { field: "m_contact", .. })));
        let mut bad = held;
        bad[0] = 0;
        assert!(matches!(parse(0, &bad), Err(Fault::Value { field: "m_explode_time_ms", .. })));
        let armed = Armed { thrower: Thrower::Nobody, contact: Contact::Waiting, hold: Hold::Free };
        let mut air = bytes(&Saved::InAir(armed, Motion { transform: [0.0; 16], linear: [0.0; 3], angular: [0.0; 3] }));
        air[0] = 0;
        assert!(matches!(parse(STATE_ARMED, &air), Err(Fault::Value { field: "m_explode_time_ms", .. })));
        air[0] = 0xff;
        air[6..10].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(parse(STATE_ARMED, &air), Err(Fault::NotNumber { at: 6, field: "m_transform" }));
    }
}
