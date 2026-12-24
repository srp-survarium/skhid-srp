//! A bullet in the game's memory, for patch 495 (bullet_flight). Its manager makes it on the match's thread and hands it to
//! one task a tick.

use engine_math::{GameTime, Vec3};
use game_core::bullet::{Barrel, Bullet, Falloff, Round, Stretch};

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::parse::Reader;
use super::world::{floats, read};
use super::{mechanism, pickup};
use crate::raw::{self, site};

/// What tells a material or a tracer that there is none.
const NONE: u16 = u16::MAX;

/// A live bullet, which only this thread has now.
#[derive(Clone, Copy)]
struct Kept(raw::Bullet);

impl Kept {
    fn become_state(self, state: &Bullet) {
        let Kept(raw) = self;
        // SAFETY: a `Kept` is alive.
        unsafe {
            put(raw.start(), state.stretch.start);
            put(raw.start_velocity(), state.stretch.velocity);
            raw.drag().write(state.stretch.drag);
            raw.born().write(state.born.0);
            raw.life().write(state.life);
            put(raw.position(), state.position);
            put(raw.velocity(), state.velocity);
            raw.flown().write(state.flown);
            raw.damage().write(state.damage);
            raw.pierce().write(state.pierce);
            raw.most_speed().write(state.falloff.most);
            raw.least_speed().write(state.falloff.least);
            raw.segment().write(state.turns);
            raw.ricochets().write(state.ricochets);
        }
    }

    fn state(self) -> Bullet {
        let Kept(raw) = self;
        // SAFETY: a `Kept` is alive.
        unsafe {
            Bullet {
                stretch: Stretch { start: vector(raw.start()), velocity: vector(raw.start_velocity()), drag: read(raw.drag()) },
                born: GameTime(read(raw.born())),
                life: read(raw.life()),
                position: vector(raw.position()),
                velocity: vector(raw.velocity()),
                flown: read(raw.flown()),
                damage: read(raw.damage()),
                pierce: read(raw.pierce()),
                falloff: Falloff { most: read(raw.most_speed()), least: read(raw.least_speed()) },
                turns: read(raw.segment()),
                ricochets: read(raw.ricochets()),
            }
        }
    }

    /// The gun that fired it, which outlives it.
    fn gun(self) -> raw::Weapon {
        // SAFETY: a `Kept` is alive; what it keeps is a gun's item.
        unsafe { self.0.weapon_item().expect("bullet: its gun").active_object().weapon() }
    }

    fn ammo(self) -> raw::AmmoData {
        // SAFETY: a `Kept` is alive.
        unsafe { self.0.ammo() }.expect("bullet: its round")
    }

    fn manager(self) -> raw::BulletManager {
        // SAFETY: a `Kept` is alive.
        unsafe { self.0.manager() }.expect("bullet: its manager")
    }
}

/// # Safety
/// `at` is a float3.
unsafe fn vector(at: *mut f32) -> Vec3 {
    // SAFETY: the caller's.
    Vec3::from_array(unsafe { floats(at) })
}

/// # Safety
/// `at` is a float3.
unsafe fn put(at: *mut f32, value: Vec3) {
    // SAFETY: the caller's.
    unsafe { at.cast::<[f32; 3]>().write_unaligned(value.to_array()) };
}

/// A round as this gun fires it.
///
/// # Safety
/// Both are alive.
unsafe fn round(gun: raw::Weapon, ammo: raw::AmmoData) -> Round {
    // SAFETY: the caller's.
    unsafe {
        let barrel = if ammo == gun.blow() {
            Barrel::BLOW
        } else {
            Barrel {
                pierce: read(gun.bullet_pierce()),
                falls_from: read(gun.falls_from()),
                falls_to: read(gun.falls_to()),
            }
        };
        let own = Round {
            drag: read(ammo.drag()),
            pierce: read(ammo.pierce()),
            falls_from: read(ammo.falls_from()),
            falls_to: read(ammo.falls_to()),
        };
        own.from(&barrel)
    }
}

/// The material of an id.
///
/// # Safety
/// The manager is alive.
unsafe fn material(manager: raw::BulletManager, id: u16) -> Option<raw::GameMaterial> {
    // SAFETY: the caller's; the materials are the match's, a place for every id but `NONE`.
    unsafe {
        let all = manager.materials().expect("bullet: the match's materials");
        let own = if id == NONE { None } else { all.materials().at(usize::from(id)).material() };
        own.or_else(|| all.default_material())
    }
}

/// A shot, in memory of the manager's pool.
pub fn make(ctx: &mut Context<'_>) {
    use site::bullet_make as at;
    // SAFETY: at the constructor's start EDI is the gun, ECX and EAX the shot's point and velocity, and the rest on the stack.
    let bullet = unsafe {
        let gun = at::weapon(ctx).expect("bullet: its gun");
        let told = at::arguments(ctx).expect("bullet: a shot's arguments");
        let bullet = told.bullet().expect("bullet: its memory");
        let ammo = told.ammo().expect("bullet: its round");
        let start = vector(at::position(ctx).expect("bullet: where from").numbers());
        let velocity = vector(at::velocity(ctx).expect("bullet: how fast").numbers());

        bullet.vtable().write(raw::image::BULLET_VTABLE);
        bullet.id().write(read(told.id()));
        bullet.set_shooter(told.shooter());
        bullet.set_weapon_item(Some(gun.inventory_item()));
        bullet.set_ammo(Some(ammo));
        bullet.set_manager(told.manager());
        bullet.set_ignored(told.ignored());
        bullet.set_surface(None);
        bullet.dealt().write(0.0);
        bullet.stance().write(raw::engine_weapon_stance(Some(gun)));
        bullet.now().write(0);
        bullet.quiet().write(read(told.quiet()));
        bullet.tracer_id().write(NONE);
        bullet.set_material(material(Kept(bullet).manager(), read(ammo.material())));

        let round = round(gun, ammo);
        let damage = raw::engine_weapon_damage(Some(gun), Some(ammo));
        let mut state = Bullet::shot(&round, damage, start, velocity, GameTime(read(told.now())));
        (state.damage, state.pierce) = mechanism::shot_by(ctx.thread(), gun, state.damage, state.pierce);
        Kept(bullet).become_state(&state);
        bullet
    };
    ctx.set_reg(Reg::Eax, bullet.address());
}

/// Saves it, by the game's writers, which name each value for the dump of a world that is not the others'.
pub fn save(ctx: &mut Context<'_>) {
    use site::bullet_save as at;
    // SAFETY: at serialize's start ESI is a bullet and the writer on the stack. A writer copies its value, a local, before it
    // returns; the names are terminated statics.
    unsafe {
        let bullet = at::bullet(ctx).expect("bullet: whose record");
        let writer = at::arguments(ctx).and_then(|told| told.writer());
        let (kept, state) = (Kept(bullet), Kept(bullet).state());
        let (file, function) = (c"bullet_flight.rs".as_ptr().cast(), c"bullet_flight::save".as_ptr().cast());
        let point = |name: &core::ffi::CStr, value: Vec3| {
            let value = value.to_array();
            raw::engine_write_float3(value.as_ptr().cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        let number = |name: &core::ffi::CStr, value: f32| {
            raw::engine_write_f32((&raw const value).cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        let word = |name: &core::ffi::CStr, value: u32| {
            raw::engine_write_u32((&raw const value).cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        let byte = |name: &core::ffi::CStr, value: u8| {
            raw::engine_write_u8((&raw const value).cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        word(c"m_id", read(bullet.id()));
        point(c"m_start_position", state.stretch.start);
        point(c"m_start_velocity", state.stretch.velocity);
        number(c"m_max_damage_speed", state.falloff.most);
        number(c"m_min_damage_speed", state.falloff.least);
        word(c"m_born_time_in_ms", state.born.0);
        number(c"m_life_time", state.life);
        number(c"m_flown_distance", state.flown);
        number(c"m_damage", state.damage);
        number(c"m_pierce", state.pierce);
        byte(c"m_ricochet_count", state.ricochets);
        byte(c"m_change_trajectory_count", state.turns as u8);
        number(c"m_max_damage_dealt", read(bullet.dealt()));
        byte(c"m_initiator_stance", read(bullet.stance()) as u8);
        byte(c"m_initiator->id", read(bullet.shooter().expect("bullet: its shooter").place()));
        let ignored = raw::engine_collision_owner(bullet.ignored()).expect("bullet: whom it does not hit");
        byte(c"m_ignorable_object->cast_to_base_player()->id", read(ignored.place()));
        let gun = kept.gun();
        byte(c"get_inventory_item()->profile_slot_id()", read(gun.inventory_item().inventory_slot()) as u8);
        byte(c"get_inventory_item()->ammunition_id()", raw::engine_ammo_ordinal(Some(gun), Some(kept.ammo())));
        byte(c"m_collided_material->id()", bullet.surface().map_or(0, |struck| read(struck.id()) as u8));
        byte(c"m_buck_shot", read(bullet.quiet()));
    }
}

/// What `save` wrote.
struct Saved {
    id: u32,
    /// Without where it is, and with no drag: the round knows it.
    state: Bullet,
    dealt: f32,
    stance: i8,
    shooter: u8,
    ignored: u8,
    slot: u8,
    ordinal: u8,
    struck: u8,
    quiet: u8,
}

impl Saved {
    fn read(from: &mut Reader<'_>) -> Option<Saved> {
        let vector = |from: &mut Reader<'_>| Some(Vec3::new(from.f32()?, from.f32()?, from.f32()?));
        let id = from.u32()?;
        let stretch = Stretch { start: vector(from)?, velocity: vector(from)?, drag: 0.0 };
        let falloff = Falloff { most: from.f32()?, least: from.f32()? };
        let state = Bullet {
            stretch,
            falloff,
            born: GameTime(from.u32()?),
            life: from.f32()?,
            flown: from.f32()?,
            damage: from.f32()?,
            pierce: from.f32()?,
            ricochets: from.u8()?,
            turns: u32::from(from.u8()?),
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
        };
        Some(Saved {
            id,
            state,
            dealt: from.f32()?,
            stance: from.u8()? as i8,
            shooter: from.u8()?,
            ignored: from.u8()?,
            slot: from.u8()?,
            ordinal: from.u8()?,
            struck: from.u8()?,
            quiet: from.u8()?,
        })
    }
}

/// Makes the bullet of a world's record, in memory of the manager's pool.
pub fn load(ctx: &mut Context<'_>) {
    use site::bullet_load as at;
    // SAFETY: at the constructor's start EAX is the manager, ECX its time, and the rest on the stack. The record names a gun
    // that its shooter has (`pickup::load_record` passes over the others).
    let bullet = unsafe {
        let manager = at::manager(ctx).expect("bullet: its manager");
        let told = at::arguments(ctx).expect("bullet: a record's arguments");
        let bullet = told.bullet().expect("bullet: its memory");
        let saved = RuleReader::from_raw(ctx.thread(), told.reader()).parse(Saved::read);
        let mut saved = saved.expect("bullet: a world that ends in a bullet");
        let player = |place: u8| raw::engine_bullet_player(manager.engine(), u32::from(place));

        let shooter = player(saved.shooter).expect("bullet: its shooter");
        let slots = shooter.inventory().expect("bullet: its shooter's things").slots();
        let item = slots.at(usize::from(saved.slot)).item().expect("bullet: its gun");
        bullet.vtable().write(raw::image::BULLET_VTABLE);
        bullet.id().write(saved.id);
        bullet.set_shooter(Some(shooter.bullet_owner()));
        bullet.set_weapon_item(Some(item));
        bullet.set_manager(Some(manager));
        bullet.set_ignored(player(saved.ignored).map(|ignored| ignored.collision_owner()));
        bullet.dealt().write(saved.dealt);
        bullet.stance().write(i32::from(saved.stance) as u32);
        bullet.now().write(at::now(ctx));
        bullet.quiet().write(saved.quiet);
        bullet.tracer_id().write(NONE);

        let ordinal = pickup::known_ordinal(item, saved.ordinal);
        let gun = Kept(bullet).gun();
        let ammo = raw::engine_ammo_by_ordinal(Some(gun), u32::from(ordinal)).expect("bullet: its round");
        bullet.set_ammo(Some(ammo));
        bullet.set_material(material(manager, read(ammo.material())));
        bullet.set_surface((saved.struck != 0).then(|| material(manager, u16::from(saved.struck))).flatten());
        saved.state.stretch.drag = read(ammo.drag());
        Kept(bullet).become_state(&saved.state.placed(vector(told.gravity())));
        bullet
    };
    ctx.set_reg(Reg::Eax, bullet.address());
}
