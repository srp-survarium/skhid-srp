//! The bullets in the air, and what patches 75 and 421 keep beside them: the broken lamps and the
//! flamethrower's fire.
//!
//! | kind | most | rows | read by |
//! |---|---|---|---|
//! | bullet | 890 | `flight` 36, `power` 20, `origin` 12 | the bullets' step reads `flight` of every bullet; a hit reads `power` and `origin` |
//! | fire pool | 24 | 24 | the fire's step |
//! | burning player | 20 | 6 | the fire's step |
//! | charred spot | 32 | 12 | drawing only |
//! | the section's head, the lamps, the burned props | 1 | 12, 40, 36 | the step (head), a hit on a lamp |
//!
//! A bullet has no cap of its own in the format: 890 is what fits a world ([`MAX_BODY`] less
//! the head, by a bullet's 69 bytes). The most seen in 27,299 recorded worlds is 99
//! (`bullet-throughput.md`). The fire's bounds are its reader's (`FlameHistory::MAX_POOLS`,
//! `MAX_CHARRED`, `MAX_PROP_WORDS`), the lamps' the 256 fixtures a map's history counts.

use engine_math::{GameTime, Vec3};
use srp_validate::world as wire;
use srp_validate::world::{Context, Frame};
use srp_validate::writer::Writer;

use crate::bounds::{MAX_BODY, PLACES};
use crate::column::Cell;
use crate::error::{DecodeFault, EncodeFault};
use crate::id::{Place, PlaceSet, WeaponSlot};
use crate::{fixed, group, index, row, state_row, table};

/// The bullets a world can say: its bytes less the section's head, by a bullet's.
pub const MAX_BULLETS: usize = (MAX_BODY - 16) / wire::Bullet::LEN;
pub const MAX_POOLS: usize = wire::FlameHistory::MAX_POOLS;
pub const MAX_CHARRED: usize = wire::FlameHistory::MAX_CHARRED;
/// The words of bits a lamp history of 256 fixtures takes, and the burned props' at most.
pub const LAMP_WORDS: usize = 8;
pub const PROP_WORDS: usize = wire::FlameHistory::MAX_PROP_WORDS;

index! {
    /// A bullet in the air: its rank among them, the oldest first.
    pub struct BulletIx(u16) < MAX_BULLETS;
    pub struct PoolIx(u8) < MAX_POOLS;
    pub struct CharredIx(u8) < MAX_CHARRED;
}

row! {
    /// Where a bullet is: its path is a function of these and the clock.
    pub struct Flight[size 36, align 4] {
        pub start: Vec3 = Vec3::ZERO,
        pub velocity: Vec3 = Vec3::ZERO,
        pub born: GameTime = GameTime(0),
        pub life_time: f32 = 0.0,
        pub flown: f32 = 0.0,
    }

    /// What is left of it for what it hits.
    pub struct Power[size 20, align 4] {
        pub max_damage_speed: f32 = 0.0,
        pub min_damage_speed: f32 = 0.0,
        pub damage: f32 = 0.0,
        pub pierce: f32 = 0.0,
        pub max_damage_dealt: f32 = 0.0,
    }

    /// Whose it is and what it has been through.
    pub struct Origin[size 12, align 4] {
        /// `m_id`.
        pub id: u32 = 0,
        /// The shooter; the object the bullet ignores is his.
        pub shooter: Place = Place::FIRST,
        pub weapon: WeaponSlot = WeaponSlot::First,
        /// The ammunition's rank in the weapon's list.
        pub ammunition: u8 = 0,
        /// The material it last collided with, 0 with none.
        pub material: u8 = 0,
        /// The pellet's number in its shot.
        pub pellet: u8 = 0,
        /// At most 2.
        pub ricochets: u8 = 0,
        pub trajectory_changes: u8 = 0,
        /// The shooter's stance at the shot.
        pub stance: i8 = 0,
    }

    /// The bullet manager's own state.
    pub struct Head[size 12, align 4] {
        pub time: GameTime = GameTime(0),
        /// `m_random.seed()`.
        pub seed: u32 = 0,
        /// The id the next bullet gets.
        pub next_id: u32 = 0,
    }

    /// A map's breakable lamps (patch 75): a bit for each fixture, set when it is broken.
    pub struct Lamps[size 36, align 4] {
        /// 1 to 256.
        pub fixtures: u32 = 1,
        pub broken: [u32; LAMP_WORDS] = [0; LAMP_WORDS],
    }

    /// A pool of burning napalm on the ground (patch 421).
    pub struct FirePool[size 24, align 4] {
        pub position: Vec3 = Vec3::ZERO,
        pub ends: GameTime = GameTime(0),
        /// The ground's normal, octahedral.
        pub normal: [i8; 2] = [0; 2],
        pub radius_dm: u8 = 0,
        pub owner: Place = Place::FIRST,
        pub weapon: WeaponSlot = WeaponSlot::First,
        pub flammable: bool = false,
        pub spare: [u8; 2] = [0; 2],
    }

    /// A player on fire.
    pub struct Burn[size 6, align 2] {
        pub left_ms: u16 = 0,
        pub next_tick_ms: u16 = 0,
        pub attacker: Place = Place::FIRST,
        pub weapon: WeaponSlot = WeaponSlot::First,
    }

    /// A spot of ground the fire has charred.
    pub struct Charred[size 12, align 4] {
        pub x: f32 = 0.0,
        pub z: f32 = 0.0,
        pub y_cm: i16 = 0,
        pub radius_dm: u8 = 0,
        pub spare: u8 = 0,
    }

    /// The props the fire burned, a bit each, in the words the game has for them.
    pub struct BurnedProps[size 36, align 4] {
        pub words: u32 = 0,
        pub bits: [u32; PROP_WORDS] = [0; PROP_WORDS],
    }
}

state_row! {
    Option<Lamps>[size 40, align 4] = None;
    Option<Burn>[size 6, align 2] = None;
}

table! {
    pub struct Bullets[BulletIx; MAX_BULLETS] of Bullet {
        hot flight: Flight,
        cold power: Power,
        cold origin: Origin,
    }

    pub struct FirePools[PoolIx; MAX_POOLS] of Pool {
        hot pool: FirePool,
    }

    pub struct CharredSpots[CharredIx; MAX_CHARRED] of Spot {
        cold spot: Charred,
    }
}

fixed! {
    pub struct Burning[Place; PLACES] {
        hot burn: Option<Burn>,
    }
}

group! {
    /// The bullets section of a world.
    pub struct State {
        pub head: Cell<Head> = Cell::EMPTY,
        pub bullets: Bullets = Bullets::EMPTY,
        /// `None` on a map without breakable lamps.
        pub lamps: Cell<Option<Lamps>> = Cell::EMPTY,
        pub pools: FirePools = FirePools::EMPTY,
        pub burning: Burning = Burning::EMPTY,
        pub charred: CharredSpots = CharredSpots::EMPTY,
        pub burned_props: Cell<BurnedProps> = Cell::EMPTY,
    }
}

fn vec3(floats: [srp_validate::Finite; 3]) -> Vec3 {
    Vec3::from_array(floats.map(srp_validate::Finite::get))
}

pub(crate) fn decode(frame: &Frame<'_>, _: &Context<'_>, into: &mut State) -> Result<(), DecodeFault> {
    let read = wire::Bullets::read(&frame.bullets()).map_err(|_| DecodeFault::Unchecked)?;
    into.head.set(Head {
        time: GameTime(read.current_time_ms()),
        seed: read.seed(),
        next_id: read.current_bullet_id(),
    });
    into.bullets.clear();
    for bullet in read.iter() {
        into.bullets.push(Bullet {
            flight: Flight {
                start: vec3(bullet.start_position()),
                velocity: vec3(bullet.start_velocity()),
                born: GameTime(bullet.born_time_ms()),
                life_time: bullet.life_time().get(),
                flown: bullet.flown_distance().get(),
            },
            power: Power {
                max_damage_speed: bullet.max_damage_speed().get(),
                min_damage_speed: bullet.min_damage_speed().get(),
                damage: bullet.damage().get(),
                pierce: bullet.pierce().get(),
                max_damage_dealt: bullet.max_damage_dealt().get(),
            },
            origin: Origin {
                id: bullet.id(),
                shooter: Place::of_wire(bullet.initiator().get()).ok_or(DecodeFault::Unchecked)?,
                weapon: WeaponSlot::of_wire(bullet.weapon_slot().get()).ok_or(DecodeFault::Unchecked)?,
                ammunition: bullet.ammunition(),
                material: bullet.collided_material(),
                pellet: bullet.buck_shot(),
                ricochets: bullet.ricochets(),
                trajectory_changes: bullet.trajectory_changes(),
                stance: bullet.initiator_stance(),
            },
        })?;
    }
    if into.bullets.len() != read.len() {
        return Err(DecodeFault::Unchecked);
    }
    into.lamps.set(read.lamps().map(|lamps| {
        let mut broken = [0u32; LAMP_WORDS];
        for lamp in (0..lamps.count()).filter(|lamp| lamps.broken(*lamp)) {
            broken[usize::from(lamp / 32)] |= 1 << (lamp % 32);
        }
        Lamps { fixtures: u32::from(lamps.count()), broken }
    }));
    into.pools.clear();
    into.charred.clear();
    for place in Place::all() {
        into.burning.burn[place] = None;
    }
    let mut props = BurnedProps { words: 0, bits: [0; PROP_WORDS] };
    if let Some(flame) = read.flame() {
        for pool in flame.pools() {
            into.pools.push(Pool {
                pool: FirePool {
                    position: Vec3::from_array(pool.pos()),
                    ends: GameTime(pool.end_ms()),
                    normal: pool.normal_oct(),
                    radius_dm: pool.radius_dm(),
                    owner: Place::of_wire(pool.owner_place().get()).ok_or(DecodeFault::Unchecked)?,
                    weapon: WeaponSlot::of_wire(pool.weapon_slot().get()).ok_or(DecodeFault::Unchecked)?,
                    flammable: pool.flammable(),
                    spare: [0; 2],
                },
            })?;
        }
        for (place, burning) in flame.burning_players() {
            let place = Place::of_wire(place.get()).ok_or(DecodeFault::Unchecked)?;
            into.burning.burn[place] = Some(Burn {
                left_ms: burning.rem_burn_ms(),
                next_tick_ms: burning.next_tick_dt_ms(),
                attacker: Place::of_wire(burning.attacker_place().get()).ok_or(DecodeFault::Unchecked)?,
                weapon: WeaponSlot::of_wire(burning.weapon_slot().get()).ok_or(DecodeFault::Unchecked)?,
            });
        }
        for spot in flame.charred() {
            into.charred.push(Spot {
                spot: Charred { x: spot.x(), z: spot.z(), y_cm: spot.y_cm(), radius_dm: spot.radius_dm(), spare: 0 },
            })?;
        }
        for (word, bits) in props.bits.iter_mut().zip(flame.prop_words()) {
            *word = u32::from_le_bytes(*bits);
            props.words += 1;
        }
    }
    into.burned_props.set(props);
    Ok(())
}

fn wire_place(place: Place) -> Result<srp_validate::Place, EncodeFault> {
    srp_validate::Place::new(place.wire()).ok_or(EncodeFault::Unsayable("a place past the wire's"))
}

fn wire_slot(slot: WeaponSlot) -> Result<wire::WeaponSlot, EncodeFault> {
    wire::WeaponSlot::new(slot.slot().wire()).ok_or(EncodeFault::Unsayable("a weapon slot the wire has not"))
}

pub(crate) fn encode(from: &State, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let head = from.head.get();
    wire::write_bullets_header(out, head.time.0, head.seed, head.next_id, from.bullets.len() as u32)?;
    for id in from.bullets.ids() {
        let Bullet { flight, power, origin } = from.bullets.row(id);
        wire::BulletFields {
            id: origin.id,
            start_position: flight.start.to_array(),
            start_velocity: flight.velocity.to_array(),
            max_damage_speed: power.max_damage_speed,
            min_damage_speed: power.min_damage_speed,
            born_time_ms: flight.born.0,
            life_time: flight.life_time,
            flown_distance: flight.flown,
            damage: power.damage,
            pierce: power.pierce,
            ricochets: origin.ricochets,
            trajectory_changes: origin.trajectory_changes,
            max_damage_dealt: power.max_damage_dealt,
            initiator_stance: origin.stance,
            initiator: wire_place(origin.shooter)?,
            weapon_slot: wire_slot(origin.weapon)?,
            ammunition: origin.ammunition,
            collided_material: origin.material,
            buck_shot: origin.pellet,
        }
        .write(out)?;
    }
    if let Some(lamps) = from.lamps.get() {
        let fixtures = u16::try_from(lamps.fixtures).map_err(|_| EncodeFault::Unsayable("over 256 lamps"))?;
        wire::Lamps::write(out, fixtures, &lamps.broken)?;
    }
    let burning = Place::all()
        .filter(|place| from.burning.burn[*place].is_some())
        .fold(PlaceSet::EMPTY, PlaceSet::with);
    let props = from.burned_props.get();
    // A suffix of nothing is not written: its reader takes none.
    if from.pools.is_empty() && burning.is_empty() && from.charred.is_empty() && props.words == 0 {
        return Ok(());
    }
    wire::FlameHistory::write_header(
        out,
        from.pools.len() as u8,
        from.charred.len() as u8,
        props.words as u8,
        burning.wire(),
    )?;
    for id in from.pools.ids() {
        let pool = from.pools.pool[id];
        wire::FirePoolFields {
            pos: pool.position.to_array(),
            normal_oct: pool.normal,
            radius_dm: pool.radius_dm,
            owner_place: wire_place(pool.owner)?,
            weapon_slot: wire_slot(pool.weapon)?,
            flammable: pool.flammable,
            end_ms: pool.ends.0,
        }
        .write(out)?;
    }
    for burn in Place::all().filter_map(|place| from.burning.burn[place]) {
        wire::BurningPlayerFields {
            rem_burn_ms: burn.left_ms,
            next_tick_dt_ms: burn.next_tick_ms,
            attacker_place: wire_place(burn.attacker)?,
            weapon_slot: wire_slot(burn.weapon)?,
        }
        .write(out)?;
    }
    for id in from.charred.ids() {
        let Charred { x, z, y_cm, radius_dm, .. } = from.charred.spot[id];
        wire::CharredGroundFields { x, z, y_cm, radius_dm }.write(out)?;
    }
    for word in props.bits.iter().take(props.words as usize) {
        out.u32(*word)?;
    }
    Ok(())
}
