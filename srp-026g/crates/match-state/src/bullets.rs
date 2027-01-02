//! The bullets in the air, and what patches 75 and 421 keep beside them: the broken lamps and the
//! flamethrower's fire.
//!
//! | kind | most | rows | read by |
//! |---|---|---|---|
//! | bullet | 192 | `flight` 40, `here` 24, `config` 4, `power` 20, `origin` 12 | a load reads `flight` of every bullet and writes `here`; the bullets' step reads and writes both and flies by `config`; a hit reads `power` and `origin` |
//! | fire pool | 24 | 24 | the fire's step |
//! | burning player | 20 | 6 | the fire's step |
//! | charred spot | 32 | 12 | drawing only |
//! | the section's head, the lamps, the burned props | 1 | 12, 40, 36 | the step (head), a hit on a lamp |
//!
//! A match has room for 192 bullets: the game's pool of them (`bullet_manager::bullet_manager`
//! writes the count, 0C0h, at 0x321A45, and its pool, its list and its queue of what bullets
//! show are sized by it, 0x322772 and 0x3227D1). The bound is part of what a match computes: a
//! shot into a full pool ends the oldest bullet first (`emit_bullet` 0x322851). The format has
//! no cap of its own; the most seen in 27,299 recorded worlds is 99 (`bullet-throughput.md`).
//! The fire's bounds are its reader's (`FlameHistory::MAX_POOLS`, `MAX_CHARRED`,
//! `MAX_PROP_WORDS`), the lamps' the 256 fixtures a map's history counts.
//!
//! Three things of a bullet are no bytes of a world. `here` is where it is and how fast: a
//! function of its `flight` and of gravity, which a load computes and a step carries on.
//! `config` is its gun and its round as the match's setup has them ([`crate::setup::Guns`],
//! [`crate::setup::Rounds`]), fixed at the shot: a bullet flies by those rows, whatever its
//! shooter holds later. `flight.drag` is that round's, beside what a load's pass reads. The
//! bytes name a bullet's gun and round only by its shooter's place, the gun's slot and the
//! round's rank (`origin`: kept as they were at the shot, for [`encode`] alone); who has the
//! match's guns says which config that is, once: at the shot, and for each bullet of a world
//! read from another game (its `config` is `None` until then), by the gun the slot has then
//! and the kind of ammunition at that rank of its list.

use engine_math::{GameTime, Vec3};
use game_core::bullet::{Falloff, Stretch};
use srp_validate::world as wire;
use srp_validate::world::{Context, Frame};
use srp_validate::writer::Writer;

use crate::bounds::PLACES;
use crate::column::Cell;
use crate::error::{DecodeFault, EncodeFault};
use crate::id::{Place, PlaceSet, WeaponSlot};
use crate::setup::{GunIx, RoundIx};
use crate::told::Unsaid;
use crate::{fixed, group, index, row, state_row, table};

/// The bullets a match has room for: the game's pool of them (the module's words).
pub const MAX_BULLETS: usize = 192;
/// The section's head: four words (`write_header`).
const HEAD: usize = 16;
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
    /// A bullet's stretch of its path, from the shot or from the last wall: where it is on it is
    /// a function of these and of gravity.
    pub struct Flight[size 40, align 4] {
        pub start: Vec3 = Vec3::ZERO,
        /// The speed at the stretch's start; zeros are a bullet that is over.
        pub velocity: Vec3 = Vec3::ZERO,
        /// When the stretch began.
        pub born: GameTime = GameTime(0),
        /// How far along the stretch it is, s.
        pub life_time: f32 = 0.0,
        pub flown: f32 = 0.0,
        /// What the air takes of the start's speed a second: its round's, no byte of a world.
        pub drag: Unsaid<f32> = Unsaid(0.0),
    }

    /// Where a bullet is now and how fast: what its stretch gives at its `life_time`. No byte
    /// of a world: a load computes it, a step carries it on.
    pub struct Here[size 24, align 4] {
        pub position: Vec3 = Vec3::ZERO,
        pub velocity: Vec3 = Vec3::ZERO,
    }

    /// The gun it was shot from and the round it is, as the match's setup has them.
    pub struct Config[size 4, align 2] {
        pub round: RoundIx = RoundIx::FIRST,
        pub gun: GunIx = GunIx::FIRST,
        pub spare: u8 = 0,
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
        /// The slot its gun was in at the shot, and the ammunition's rank in the gun's list: what a world's bytes
        /// name its gun and round by. Read after the shot only to write those bytes, and to bind a bullet read from them.
        pub weapon: WeaponSlot = WeaponSlot::First,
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
    Option<Config>[size 4, align 2] = None;
    Option<Lamps>[size 40, align 4] = None;
    Option<Burn>[size 6, align 2] = None;
}

table! {
    pub struct Bullets[BulletIx; MAX_BULLETS] of Bullet {
        hot flight: Flight,
        derived here: Here,
        /// `None`: read from a world's bytes and not bound yet. A bullet that was shot here has one.
        derived config: Option<Config>,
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

impl Bullets {
    /// Puts the bullet at `from` in the place `to`, over what was there: an ordered removal's
    /// step, for a pass that goes through the bullets once and keeps some.
    pub fn move_to(&mut self, to: BulletIx, from: BulletIx) {
        self.flight[to] = self.flight[from];
        self.here[to] = self.here[from];
        self.config[to] = self.config[from];
        self.power[to] = self.power[from];
        self.origin[to] = self.origin[from];
    }

    /// Leaves only the first `count`.
    pub fn keep_first(&mut self, count: usize) {
        self.take_out(count, self.len().saturating_sub(count));
    }
}

impl Bullet {
    /// The bullet as its rule counts with it (`game_core::bullet`): its rows taken out for a
    /// flight.
    pub fn state(&self) -> game_core::bullet::Bullet {
        let Bullet { flight, here, power, origin, .. } = self;
        game_core::bullet::Bullet {
            stretch: flight.stretch(),
            born: flight.born,
            life: flight.life_time,
            position: here.position,
            velocity: here.velocity,
            flown: flight.flown,
            damage: power.damage,
            pierce: power.pierce,
            falloff: Falloff { most: power.max_damage_speed, least: power.min_damage_speed },
            turns: u32::from(origin.trajectory_changes),
            ricochets: origin.ricochets,
        }
    }

    /// Makes the rows what the rule left of the bullet. A bullet has at most 30 stretches
    /// (`game_core::bullet`), which a world's byte holds.
    pub fn put(&mut self, state: &game_core::bullet::Bullet) {
        self.flight.start = state.stretch.start;
        self.flight.velocity = state.stretch.velocity;
        self.flight.drag = Unsaid(state.stretch.drag);
        self.flight.born = state.born;
        self.flight.life_time = state.life;
        self.flight.flown = state.flown;
        self.here.position = state.position;
        self.here.velocity = state.velocity;
        self.power.damage = state.damage;
        self.power.pierce = state.pierce;
        self.power.max_damage_speed = state.falloff.most;
        self.power.min_damage_speed = state.falloff.least;
        self.origin.trajectory_changes = state.turns as u8;
        self.origin.ricochets = state.ricochets;
    }
}

impl Flight {
    /// The stretch as the rule has it.
    pub fn stretch(&self) -> Stretch {
        Stretch { start: self.start, velocity: self.velocity, drag: self.drag.0 }
    }
}

/// Puts every bullet where its stretch has it: where it is and how fast are no bytes of a
/// world, and a load makes them of what is. One pass over the bullets' two hot columns, which
/// reads nothing else and writes each bullet's own row: its iterations are independent.
pub fn place(flights: &[Flight], heres: &mut [Here], gravity: Vec3) {
    for (flight, here) in flights.iter().zip(heres) {
        let stretch = flight.stretch();
        *here = Here {
            position: stretch.position(gravity, flight.life_time),
            velocity: stretch.velocity(gravity, flight.life_time),
        };
    }
}

/// The bytes of a section that are the bullets' own, for `count` of them: its head and the
/// bullets. The lamps and the fire follow them.
pub const fn flying_len(count: usize) -> usize {
    HEAD + count * wire::Bullet::LEN
}

pub(crate) fn decode(frame: &Frame<'_>, _: &Context<'_>, into: &mut State) -> Result<(), DecodeFault> {
    let read = wire::Bullets::read(&frame.bullets()).map_err(|_| DecodeFault::Unchecked)?;
    decode_bullets(&read, into)?;
    decode_riders(&read, into)
}

fn decode_bullets(read: &wire::Bullets<'_>, into: &mut State) -> Result<(), DecodeFault> {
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
                drag: Unsaid(0.0),
            },
            here: Here { position: Vec3::ZERO, velocity: Vec3::ZERO },
            config: None,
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
    Ok(())
}

fn decode_riders(read: &wire::Bullets<'_>, into: &mut State) -> Result<(), DecodeFault> {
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
    encode_bullets(from, out)?;
    encode_riders(from, out)
}

/// Writes the head and the bullets as a section begins with them, and says how many bytes they
/// took ([`flying_len`] of their number): the lamps and the fire are whoever keeps those' to
/// write after them.
pub fn encode_flying(from: &State, out: &mut [u8]) -> Result<usize, EncodeFault> {
    let mut out = Writer::new(out);
    encode_bullets(from, &mut out)?;
    Ok(out.at())
}

fn encode_bullets(from: &State, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let head = from.head.get();
    wire::write_bullets_header(out, head.time.0, head.seed, head.next_id, from.bullets.len() as u32)?;
    for id in from.bullets.ids() {
        let Bullet { flight, power, origin, .. } = from.bullets.row(id);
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
    Ok(())
}

fn encode_riders(from: &State, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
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
