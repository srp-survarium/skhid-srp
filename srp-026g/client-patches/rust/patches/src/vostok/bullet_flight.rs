//! A bullet in the game's memory, for patch 495 (bullet_flight). Its manager (bullet_manager) gives it its room, on the
//! match's thread.

use engine_math::{GameTime, Vec3};
use game_core::bullet::{self, Barrel, Bullet, Falloff, Look, Mark, Met, Ricochet, Round, Side, Stretch, Surface, Wave};

use super::artefact_hunt::RuleReader;
use super::bullet::{BulletDecal, BulletRay};
use super::console;
use super::hit_marker::Pierce;
use super::hook::Thread;
use super::parse::Reader;
use super::questions::RayHit;
use super::ray_test::RayTest;
use super::rounds::AmmoId;
use super::second_sight::WeaponId;
use super::world::{floats, read};
use super::{mechanism, pickup, trig};
use crate::raw;

/// What tells a material or a tracer that there is none.
pub(super) const NONE: u16 = u16::MAX;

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
pub(super) unsafe fn vector(at: *mut f32) -> Vec3 {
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
                least: read(gun.least()),
                falls_from: read(gun.falls_from()),
                falls_to: read(gun.falls_to()),
            }
        };
        let own = Round {
            drag: read(ammo.drag()),
            pierce: read(ammo.pierce()),
            least_pierce: read(ammo.pierce()) * read(ammo.least()),
            scatter: read(ammo.scatter()),
            ricochet: Ricochet {
                angle: read(ammo.ricochet_angle()),
                chance: read(ammo.ricochet_chance()),
                scatter: read(ammo.ricochet_scatter()),
            },
            reach: read(ammo.reach()),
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

/// The material of what a ray met.
///
/// # Safety
/// The manager is alive, and what was met is in its world.
pub(super) unsafe fn met_material(manager: raw::BulletManager, met: &RayHit) -> raw::GameMaterial {
    // SAFETY: the caller's.
    unsafe {
        let id = raw::engine_triangle_material(met.object, met.part, u32::from(met.is_child));
        material(manager, id).expect("bullet: a material")
    }
}

/// Makes `bullet`, a room for one, the shot of a gun.
///
/// # Safety
/// The gun and all the shot's arguments name are alive.
pub(super) unsafe fn make(thread: &Thread, bullet: raw::Bullet, id: u32, gun: raw::Weapon, told: raw::EmitBulletArguments) {
    // SAFETY: the caller's.
    unsafe {
        let ammo = told.ammo().expect("bullet: its round");
        let start = vector(told.start().expect("bullet: where from").numbers());
        let velocity = vector(told.velocity().expect("bullet: how fast").numbers());

        bullet.vtable().write(raw::image::BULLET_VTABLE);
        bullet.id().write(id);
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
        (state.damage, state.pierce) = mechanism::shot_by(thread, gun, state.damage, state.pierce);
        Kept(bullet).become_state(&state);
    }
}

/// Saves it, by the game's writers, which name each value for the dump of a world that is not the others'.
///
/// # Safety
/// Both are alive.
pub(super) unsafe fn save(bullet: raw::Bullet, writer: raw::BufferWriter) {
    let writer = Some(writer);
    // SAFETY: the caller's. A writer copies its value, a local, before it returns; the names are terminated statics.
    unsafe {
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

/// Makes `bullet`, a room for one, the next of a world's record.
///
/// # Safety
/// The manager and the reader are alive. The record names a gun that its shooter has (`pickup::loads` passes over the others).
pub(super) unsafe fn load(thread: &Thread, bullet: raw::Bullet, manager: raw::BulletManager, reader: raw::BufferReader) {
    // SAFETY: the caller's.
    unsafe {
        let saved = RuleReader::from_raw(thread, Some(reader)).parse(Saved::read);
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
        bullet.now().write(read(manager.now()));
        bullet.quiet().write(saved.quiet);
        bullet.tracer_id().write(NONE);

        let ordinal = pickup::known_ordinal(item, saved.ordinal);
        let gun = Kept(bullet).gun();
        let ammo = raw::engine_ammo_by_ordinal(Some(gun), u32::from(ordinal)).expect("bullet: its round");
        bullet.set_ammo(Some(ammo));
        bullet.set_material(material(manager, read(ammo.material())));
        bullet.set_surface((saved.struck != 0).then(|| material(manager, u16::from(saved.struck))).flatten());
        saved.state.stretch.drag = read(ammo.drag());
        Kept(bullet).become_state(&saved.state.placed(vector(manager.gravity())));
    }
}

/// Whether its last stretch has no speed: it is over.
///
/// # Safety
/// It is alive.
pub(super) unsafe fn stands(bullet: raw::Bullet) -> bool {
    // SAFETY: the caller's.
    unsafe { vector(bullet.start_velocity()) == Vec3::ZERO }
}

/// The ray of a bullet, and what it meets: the level's hittable parts and the hit models.
const RAY_GROUP: u32 = 0x10;
const RAY_MASK: u32 = 0x48;
/// Whom marks are kept for, and how many of each.
const PLACES: usize = 20;
const MARKS: usize = 32;

/// A bullet on its way, and the match around it.
pub struct Flying<'t> {
    kept: Kept,
    gun: raw::Weapon,
    ammo: raw::AmmoData,
    manager: raw::BulletManager,
    physics: raw::BulletPhysicsWorld,
    thread: &'t Thread,
}

/// What a bullet met.
#[derive(Clone, Copy)]
pub struct Struck {
    hit: RayHit,
    object: raw::HitObject,
    /// Whom hits on it are told to.
    receiver: Option<raw::CollisionOwner>,
}

impl Struck {
    /// Whether it is somebody's or something's that hits are told to.
    pub fn takes_hits(&self) -> bool {
        self.receiver.is_some()
    }
}

/// Of an angle of any size.
pub fn wave(angle: f32) -> Wave {
    // SAFETY: the game's own, which only compute.
    let (sin, cos) = unsafe {
        (trig::sin(angle).unwrap_or_else(|| raw::engine_sin(angle)), trig::cos(angle).unwrap_or_else(|| raw::engine_cos(angle)))
    };
    Wave { sin, cos }
}

impl<'t> Flying<'t> {
    /// # Safety
    /// The bullet is one of the manager's, and all that either names is alive while this is.
    pub(super) unsafe fn of(bullet: raw::Bullet, manager: raw::BulletManager, thread: &'t Thread) -> Flying<'t> {
        let kept = Kept(bullet);
        // SAFETY: this function's contract.
        let physics = unsafe { manager.physics() }.expect("bullet: a match's physics world");
        Flying { kept, gun: kept.gun(), ammo: kept.ammo(), manager, physics, thread }
    }

    /// Notes the time it flies on to.
    pub fn flies_to(&self, now: GameTime) {
        // SAFETY: as in `round`.
        unsafe { self.kept.0.now().write(now.0) };
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    pub fn state(&self) -> Bullet {
        self.kept.state()
    }

    /// Keeps it as it is now, for whoever of the game reads it next.
    pub fn keep(&self, state: &Bullet) {
        self.kept.become_state(state);
    }

    pub fn round(&self) -> Round {
        // SAFETY: a `Flying`'s are alive.
        unsafe { round(self.gun, self.ammo) }
    }

    pub fn gravity(&self) -> Vec3 {
        // SAFETY: as in `round`.
        unsafe { vector(self.manager.gravity()) }
    }

    /// The bullet's gun and round, for what our patches keep of them.
    pub fn weapon(&self) -> WeaponId {
        WeaponId(self.gun.address())
    }

    pub fn ammo(&self) -> AmmoId {
        AmmoId(self.ammo.address())
    }

    pub fn damage(&self) -> f32 {
        // SAFETY: as in `round`.
        unsafe { raw::engine_weapon_damage(Some(self.gun), Some(self.ammo)) }
    }

    pub fn least_damage(&self) -> f32 {
        // SAFETY: as in `round`.
        unsafe { raw::engine_weapon_least_damage(Some(self.gun), Some(self.ammo)) }
    }

    /// The next of the match's own chance.
    pub fn draw(&self) -> f32 {
        // SAFETY: as in `round`.
        unsafe {
            let mut chance = read(self.manager.chance());
            let drawn = bullet::draw(&mut chance);
            self.manager.chance().write(chance);
            drawn
        }
    }

    /// Whether the place is in the world.
    pub fn holds(&self, place: Vec3) -> bool {
        // SAFETY: as in `round`.
        let [x0, y0, z0, x1, y1, z1] = unsafe { floats(self.physics.bounds()) };
        let Vec3 { x, y, z } = place;
        x >= x0 && y >= y0 && z >= z0 && x1 >= x && y1 >= y && z1 >= z
    }

    /// The first thing on its way, by the game's own ray test.
    pub fn asks(&self, look: &Look) -> RayTest<'t> {
        let mut room = RayHit::stored(None);
        let (from, direction) = (look.from.to_array(), look.direction.to_array());
        let requester = self.kept.0.address() as usize as *const core::ffi::c_void;
        // SAFETY: as in `round`; the world writes the room, which is ours, and only reads the rest.
        unsafe {
            let result = raw::engine_ray_test_of(
                Some(self.physics), Some(room.handle()), from.as_ptr(), direction.as_ptr(), look.length, RAY_GROUP, RAY_MASK,
                requester, 1,
            );
            RayTest::of(self.kept.0, self.physics, *look, result.and_then(|result| RayHit::read(result)), self.thread)
        }
    }

    /// Its ray with what it met, for our patches.
    pub fn ray(&self, look: &Look, hit: Option<RayHit>) -> BulletRay<'t> {
        // SAFETY: as in `round`; the hit is this tick's.
        unsafe { BulletRay::of(self.kept.0, *look, hit, self.thread) }
    }

    /// What it met there.
    pub fn met(&self, hit: RayHit) -> Option<Met<Struck>> {
        let object = hit.object?;
        // SAFETY: what a ray met is in the world while the tick is, and so is whose it is.
        let receiver = unsafe { object.user().and_then(|owner| raw::engine_hit_receiver(Some(owner))) };
        let thing = Struck { hit, object, receiver };
        Some(Met { point: Vec3::from_array(hit.point), normal: Vec3::from_array(hit.normal), thing })
    }

    /// What was struck, which the bullet keeps.
    pub fn strikes(&self, thing: &Struck) -> Surface {
        // SAFETY: as in `round` and `met`.
        unsafe {
            let struck = met_material(self.manager, &thing.hit);
            self.kept.0.set_surface(Some(struck));
            Surface {
                armour: read(struck.armor()),
                scatter: read(struck.scatter()),
                ricochet: Ricochet {
                    angle: read(struck.ricochet_angle()),
                    chance: read(struck.ricochet_chance()),
                    scatter: read(struck.ricochet_scatter()),
                },
                slows: read(struck.slows()),
            }
        }
    }

    /// Hits it, unless it takes none or is the shooter's own. Whether it is a player.
    pub fn hits(&self, thing: &Struck, damage: f32, pierce: f32, side: Side) -> bool {
        let Kept(bullet) = self.kept;
        // SAFETY: as in `round` and `met`; the receiver only reads the hit, which is ours.
        unsafe {
            let Some(receiver) = thing.receiver.filter(|receiver| Some(*receiver) != bullet.ignored()) else { return false };
            let mut hit = RayHit::stored(Some(thing.hit));
            raw::engine_receive_hit(
                Some(receiver), read(bullet.now()), bullet.shooter(), thing.hit.part, read(self.ammo.damage_type()), damage, pierce,
                Some(bullet), Some(hit.handle()), u32::from(side == Side::Back), bullet.weapon_item(),
            );
            raw::engine_collision_owner(Some(receiver)).is_some()
        }
    }

    /// That it went through what it struck.
    pub fn pierce(&self, thing: &Struck) -> Option<Pierce> {
        // SAFETY: as in `round`.
        unsafe { Pierce::of(self.kept.0, thing.receiver.is_some()) }
    }

    /// Pushes a battery that lies there by the speed the bullet lost; nothing else is moved by it.
    pub fn pushes(&self, thing: &Struck, lost: Vec3) {
        // SAFETY: as in `round` and `met`; the body only reads the hit and the push, which are ours.
        unsafe {
            let Some(item) = thing.object.user().and_then(|owner| raw::engine_hit_victory_item(Some(owner))) else { return };
            let push = (lost * read(self.ammo.mass())).to_array();
            let mut hit = RayHit::stored(Some(thing.hit));
            raw::engine_push_body(item.body(), push.as_ptr(), Some(hit.handle()));
        }
    }

    /// How many seconds of its way a trail shows: the game's setting `bullet_tracer_exposition`, which its console sets on
    /// this thread and bullet::tick reads each time (0x32C489).
    pub fn trail(&self) -> f32 {
        // SAFETY: a number of the exe's data.
        unsafe { read(raw::image::tracer_settings().exposition()) }
    }

    /// The end of its trail: `length` metres back along `direction`.
    pub fn trails(&self, direction: Vec3, length: f32) {
        let Kept(bullet) = self.kept;
        // SAFETY: as in `round`; the vectors are copied.
        unsafe {
            raw::engine_update_tracer(Some(self.manager), Some(bullet), bullet.position(), direction.to_array().as_ptr(), length);
        }
    }

    /// What it leaves there, when it is the first time this stretch does.
    pub fn marks(&self, thing: &Struck, direction: Vec3, mark: Mark) -> Option<Marks<'t>> {
        let Kept(bullet) = self.kept;
        // SAFETY: as in `round`.
        unsafe {
            let known = marks_of(mark);
            let place = read(bullet.shooter()?.place());
            self.manager.engine()?;
            let surface = bullet.surface()?;
            if !is_first(known, place, read(bullet.id()), read(bullet.segment()) as u8) {
                return None;
            }
            let round = bullet.material().expect("bullet: its round's material");
            let materials = self.manager.materials();
            let (first, second) = (u32::from(read(round.id())), u32::from(read(surface.id())));
            let Some(pair) = raw::engine_material_pair(materials, first, second) else {
                self.says_no_pair(round, surface);
                return None;
            };
            Some(Marks { bullet, manager: self.manager, pair, mark, thing: *thing, direction: direction.to_array(), thread: self.thread })
        }
    }

    /// # Safety
    /// Both are the match's.
    unsafe fn says_no_pair(&self, round: raw::GameMaterial, surface: raw::GameMaterial) {
        let mut line = console::Line::new();
        // SAFETY: the caller's; a material's name is a C string.
        unsafe {
            line.push("material pair not exists [");
            line.push_c(round.name());
            line.push("]-[");
            line.push_c(surface.name());
            line.push("]");
        }
        console::match_warning(self.thread, line.c_str());
    }
}

/// Where marks of this kind were left of late: a world is ticked again after a rollback, and does not leave them twice.
fn marks_of(mark: Mark) -> raw::Shootmarks {
    let kind = match mark {
        Mark::Stops => 0,
        Mark::Glances => 1,
        Mark::Leaves => 2,
        Mark::Enters => 3,
    };
    // SAFETY: the four are the image's, one after the other, each with a list of `PLACES` places with room for `MARKS`.
    unsafe {
        let known = raw::image::shootmarks().at(kind);
        let made = read(known.made());
        if made & 1 == 0 {
            known.made().write(made | 1);
            for place in 0..PLACES {
                let list = known.places().at(place);
                list.set_first(Some(list.room()));
                list.set_end(Some(list.room()));
                list.set_room_end(Some(list.room().at(MARKS)));
            }
        }
        known
    }
}

/// Notes that a stretch of a bullet left its mark, in place of the oldest when there is no room. Whether it is the first
/// time.
///
/// # Safety
/// `known` was made; `place` is a player's.
unsafe fn is_first(known: raw::Shootmarks, place: u8, bullet: u32, turns: u8) -> bool {
    // SAFETY: the caller's; `first..end` are the list's marks, in its room.
    unsafe {
        let list = known.places().at(usize::from(place));
        let first = list.first().expect("bullet: a list of marks");
        let end = list.end().expect("bullet: a list of marks");
        let count = (end.address() - first.address()) as usize / size_of::<u64>();
        let same = (0..count).map(|n| first.at(n)).find(|mark| read(mark.bullet()) == bullet && read(mark.turns()) == turns);
        if let Some(mark) = same {
            let times = read(mark.times()).wrapping_add(1);
            mark.times().write(times);
            return times == 1;
        }
        let count = if count == MARKS {
            for n in 1..MARKS {
                let (to, from) = (first.at(n - 1), first.at(n));
                to.bullet().write(read(from.bullet()));
                to.turns().write(read(from.turns()));
                to.times().write(read(from.times()));
            }
            MARKS - 1
        } else {
            count
        };
        let mark = first.at(count);
        mark.bullet().write(bullet);
        mark.turns().write(turns);
        mark.times().write(1);
        list.set_end(Some(first.at(count + 1)));
        true
    }
}

/// What a bullet leaves where it struck: the two materials' mark, sound and sparks.
pub struct Marks<'t> {
    bullet: raw::Bullet,
    manager: raw::BulletManager,
    pair: raw::MaterialPair,
    mark: Mark,
    thing: Struck,
    direction: [f32; 3],
    thread: &'t Thread,
}

impl<'t> Marks<'t> {
    /// The mark's place among the pair's, the decals' as the sparks'.
    fn number(&self) -> usize {
        match self.mark {
            Mark::Enters => 0,
            Mark::Leaves => 1,
            Mark::Glances => 2,
            Mark::Stops => 3,
        }
    }

    pub fn decal(&self) -> BulletDecal<'t> {
        BulletDecal { bullet: self.bullet, hit: self.thing.hit, thread: self.thread }
    }

    pub fn leave_decal(&self) {
        let (pair, hit) = (Some(self.pair), &self.thing.hit);
        // SAFETY: the pair is the match's; the manager's queue copies the vectors.
        unsafe {
            let decal = self.pair.decals().add(self.number());
            if read(decal) == 0 {
                return;
            }
            let wide = match self.mark {
                Mark::Enters => raw::engine_decal_size_entering(pair),
                Mark::Leaves => raw::engine_decal_size_leaving(pair),
                Mark::Glances => raw::engine_decal_size_glancing(pair),
                Mark::Stops => raw::engine_decal_size_stopping(pair),
            };
            let long = if self.mark == Mark::Glances { read(self.pair.glance_length()) * wide } else { wide };
            let (on, part) = match self.thing.receiver {
                Some(receiver) => (receiver.address() as usize as *const core::ffi::c_void, u32::from(hit.part as u8)),
                None => (core::ptr::null(), 0),
            };
            raw::engine_bullet_add_decal(
                Some(self.manager), decal.cast(), long, wide, hit.point.as_ptr(), self.direction.as_ptr(),
                hit.normal.as_ptr(), on, part,
            );
        }
    }

    /// The sound, of one that goes on only on its first stretches, and never of a quiet one.
    pub fn play_sound(&self) {
        // SAFETY: as in `leave_decal`.
        unsafe {
            let turns = read(self.bullet.segment());
            let (sound, heard) = match self.mark {
                Mark::Enters => (self.pair.sound(), turns <= 1),
                Mark::Glances => (self.pair.glance_sound(), turns <= 1),
                Mark::Stops => (self.pair.step_sound(), turns == 0),
                Mark::Leaves => return,
            };
            if read(sound) != 0 && read(self.bullet.quiet()) == 0 && heard {
                raw::engine_play_sound(Some(self.manager), sound, self.thing.hit.point.as_ptr());
            }
        }
    }

    /// The next of the pair's sparks, in turn.
    pub fn throw_sparks(&self) {
        let hit = &self.thing.hit;
        // SAFETY: as in `leave_decal`; `first..end` are the pair's own slots.
        unsafe {
            let list = self.pair.effects().at(self.number());
            let (Some(first), Some(end)) = (list.first(), list.end()) else { return };
            if first == end {
                return;
            }
            let next = self.pair.next_effects().add(self.number());
            let turn = if read(next) == (end.address() - first.address()) / 4 { 0 } else { read(next) };
            next.write(turn + 1);
            raw::engine_play_particle(
                hit.point.as_ptr(), Some(self.manager), Some(first.at(turn as usize)), self.direction.as_ptr(), hit.normal.as_ptr(),
                read(self.pair.parameter()),
            );
        }
    }
}
