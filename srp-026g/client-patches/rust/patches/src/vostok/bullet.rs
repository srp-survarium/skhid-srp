//! What our patches make of a bullet: of its ray, once the game's ray test has run (`BulletRay`), and of a mark it is about to
//! leave (`BulletDecal`). The bullet manager's effect queues, for a hit the game did not see.

use game_core::bullet::Look;

use super::questions::RayHit;
use super::ray_test::living_body;
use super::world::{BodyId, floats, read};
use crate::raw;
use super::geometry::{WorldPoint, RayDirection};
use super::project::PhysicsId;
use ::ragdoll::shot::Blow;

/// The material a living player's hit model is to bullets (actor): the pair
/// bullet x actor plays fx/material_hits/blod and body_hits.
const ACTOR: u32 = 10;
/// The material pairs' table is 128 by 128 (material_pair 0x306D50).
const MATERIALS: u32 = 128;

/// A valid material-pair index, parsed from authored content once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialId(u32);
impl MaterialId {
    pub fn parse(value: u32) -> Option<Self> { (value < MATERIALS).then_some(Self(value)) }
    pub fn value(self) -> u32 { self.0 }
}

/// A bullet's ray and what it met.
pub struct BulletRay<'t> {
    bullet: raw::Bullet,
    look: Look,
    hit: Option<RayHit>,
    thread: &'t super::Thread,
}

impl<'t> BulletRay<'t> {
    /// # Safety
    /// The bullet is alive while this is, and what the ray met.
    pub(super) unsafe fn of(bullet: raw::Bullet, look: Look, hit: Option<RayHit>, thread: &'t super::Thread) -> BulletRay<'t> {
        BulletRay { bullet, look, hit, thread }
    }

    pub fn thread(&self) -> &'t super::Thread {
        self.thread
    }

    pub fn physics(&self) -> Option<PhysicsId> {
        // SAFETY: the manager and its physics world live for the bullet job.
        unsafe { Some(PhysicsId::of(self.bullet.manager()?.physics()?)) }
    }

    /// The break feedback of the material pair source x target, on this
    /// bullet's manager. A quiet bullet has none; simulation can still change
    /// lamp state.
    pub fn surface_break_effects(&self, source: MaterialId, target: MaterialId) -> Option<SurfaceBreakEffects<'t>> {
        // SAFETY: the bullet and its manager are alive for the bullet job;
        // the result borrows this hook's thread.
        unsafe {
            if read(self.bullet.quiet()) != 0 { return None; }
            SurfaceBreakEffects::on(self.bullet.manager()?, source, target, self.thread)
        }
    }

    /// The bullet's id.
    pub fn id(&self) -> u32 {
        // SAFETY: the bullet is alive for the hook.
        unsafe { read(self.bullet.id()) }
    }

    /// The shooter's place; None without a shooter (the game then plays no
    /// hit effects).
    pub fn shooter_place(&self) -> Option<u8> {
        // SAFETY: the bullet's shooter, alive for the hook.
        unsafe { Some(read(self.bullet.shooter()?.place())) }
    }

    /// Its segments past the first (pierces and ricochets).
    pub fn segment(&self) -> u32 {
        // SAFETY: as id.
        unsafe { read(self.bullet.segment()) }
    }

    /// The ammo config's `mass` (NaN without ammo data).
    pub fn ammo_mass(&self) -> f32 {
        // SAFETY: the bullet's ammo data, alive for the hook.
        unsafe { self.bullet.ammo().map_or(f32::NAN, |ammo| read(ammo.mass())) }
    }

    /// What a melee bullet struck with, none for a round's (ranged): its
    /// ammo a weapon's melee/data (damage type blunt), a battery strike's by
    /// the kill feed's rule (patch 143), else the gun stock's.
    pub fn melee(&self) -> Option<Blow> {
        // SAFETY: as ammo_mass.
        let kind = unsafe { self.bullet.ammo().map(|ammo| read(ammo.damage_type())) };
        if kind.and_then(game_core::hit::HitKind::at) != Some(game_core::hit::HitKind::Blunt) {
            return None;
        }
        // SAFETY: the bullet, alive for the hook; a melee bullet's gun, which
        // the game reads each step of it (its melee damage), alive too.
        Some(if unsafe { super::battery_hit::struck_by_battery(self.bullet) } { Blow::BatteryStrike } else { Blow::GunStock })
    }

    /// The ammo config's `muzzle_speed`, m/s (NaN without ammo data): with
    /// the mass, which ammo it is (one or two configs a pair).
    pub fn muzzle_speed(&self) -> f32 {
        // SAFETY: as ammo_mass.
        unsafe { self.bullet.ammo().map_or(f32::NAN, |ammo| read(ammo.muzzle_speed())) }
    }

    /// Its velocity now, its segment's (m/s).
    pub fn velocity(&self) -> [f32; 3] {
        // SAFETY: as id.
        unsafe { floats(self.bullet.velocity()) }
    }

    /// The ray's origin.
    pub fn origin(&self) -> [f32; 3] {
        self.look.from.to_array()
    }

    /// The ray's unit direction.
    pub fn direction(&self) -> [f32; 3] {
        self.look.direction.to_array()
    }

    /// The ray's length.
    pub fn length(&self) -> f32 {
        self.look.length
    }

    /// Where the ray hit something (the level, a living player), if it did.
    pub fn struck(&self) -> Option<[f32; 3]> {
        self.hit.map(|hit| hit.point)
    }

    /// The living player's hit model the ray hit, if that is what it hit.
    pub fn struck_body(&self) -> Option<BodyId> {
        let object = self.hit?.object?;
        // SAFETY: what the ray met, alive with it.
        unsafe { living_body(object) }.then(|| BodyId(object.address()))
    }

    /// The game's own effects of this bullet in a living body, at `point`:
    /// the material pair bullet x actor's first particle and its sound, as
    /// process_front_face_piercing 0x32E4F0 plays them for a pierced player
    /// (the sound only when the bullet is not quiet and at most one segment
    /// on). The bullet manager's queues take them (it runs them after the
    /// tick). No wound decal: the game's own goes nowhere on a body (a
    /// player's hittable gives add_decal no model, 0x1F1780).
    pub fn play_body_hit(&self, point: [f32; 3], direction: [f32; 3], normal: [f32; 3]) {
        // SAFETY: the bullet's manager and material, the manager's materials,
        // the pair the game's own material_pair gives: alive for the hook; the
        // manager's own effect queues, our float3s.
        unsafe {
            let bullet = self.bullet;
            let Some(manager) = bullet.manager() else { return };
            let (Some(materials), Some(material)) = (manager.materials(), bullet.material()) else {
                return;
            };
            if manager.engine().is_none() {
                return;
            }
            let first = u32::from(read(material.id()));
            if first >= MATERIALS {
                return;
            }
            let Some(pair) = raw::engine_material_pair(Some(materials), first, ACTOR) else { return };
            let particles = pair.particles();
            if particles.is_some() && particles != pair.particles_end() {
                raw::engine_play_particle(point.as_ptr(), Some(manager), particles, direction.as_ptr(),
                                          normal.as_ptr(), read(pair.parameter()));
            }
            if read(pair.sound()) != 0 && read(bullet.quiet()) == 0 && self.segment() <= 1 {
                raw::engine_play_sound(Some(manager), pair.sound(), point.as_ptr());
            }
        }
    }
}


/// A bullet's hit, its decal not yet queued. The decal is the game world's,
/// at the hit's point, a world-space box of a ring of ids: no model owns it,
/// so a model removed later leaves it where it was.
pub struct BulletDecal<'t> {
    pub(super) bullet: raw::Bullet,
    pub(super) hit: RayHit,
    pub(super) thread: &'t super::Thread,
}

impl<'t> BulletDecal<'t> {
    pub fn thread(&self) -> &'t super::Thread {
        self.thread
    }

    pub fn physics(&self) -> Option<PhysicsId> {
        // SAFETY: the manager and its physics world live for the bullet job.
        unsafe { Some(PhysicsId::of(self.bullet.manager()?.physics()?)) }
    }

    /// The material struck (None outside the material pairs' table).
    pub fn surface(&self) -> Option<MaterialId> {
        // SAFETY: the bullet's struck material, set before its marks; the
        // material table's, alive for the job.
        unsafe { MaterialId::parse(u32::from(read(self.bullet.surface()?.id()))) }
    }

    /// Where the decal goes: the hit's point.
    pub fn point(&self) -> Option<WorldPoint> {
        WorldPoint::parse(self.hit.point)
    }
}
/// A material pair's `particle_orientation` (+74h, its loader 0x307095), as
/// game_world::play_particle (0x25B9B0) reads it: zero turns the effect's y
/// axis to the normal (create_rotation 0x25CB10), anything else its z axis to
/// the direction. Either basis starts from normalize(normal x direction): a
/// normal along the direction makes it NaN, and the effect is drawn nowhere.
#[derive(Clone, Copy)]
enum ParticleOrientation { Normal, Direction }
impl ParticleOrientation {
    fn parse(raw: u32) -> Self { if raw == 0 { Self::Normal } else { Self::Direction } }
    fn raw(self) -> u32 { match self { Self::Normal => 0, Self::Direction => 1 } }
    /// play_particle's direction and normal for an effect thrown along `ray`,
    /// as off a surface facing it: the axis the orientation follows is the
    /// ray's (the normal back along it), the other at right angles to it.
    fn facing(self, ray: RayDirection) -> (RayDirection, RayDirection) {
        let side = ray.perpendicular();
        match self { Self::Normal => (side, ray.reversed()), Self::Direction => (ray, side) }
    }
}
struct ParticleEffect { slot: raw::ParticleSlot, orientation: ParticleOrientation }
struct SoundEffect { slot: *mut u32 }

/// A parsed native material pair's worker-safe feedback queues. Optional
/// particle/sound resources carry only the arguments valid for that effect.
pub struct SurfaceBreakEffects<'t> {
    manager: raw::BulletManager,
    particle: Option<ParticleEffect>,
    sound: Option<SoundEffect>,
    _thread: &'t super::Thread,
}
impl<'t> SurfaceBreakEffects<'t> {
    /// Parse the pair's feedback once from the manager's material table:
    /// none without a renderer (the game's own queues play nothing then).
    ///
    /// # Safety
    /// `manager` is alive for the job of `thread`'s hook.
    pub(in crate::vostok) unsafe fn on(manager: raw::BulletManager, source: MaterialId, target: MaterialId,
                                       thread: &'t super::Thread) -> Option<Self> {
        // SAFETY: the manager and its material table own these resources
        // until the worker joins (the caller's word for the manager).
        unsafe {
            manager.engine()?;
            let pair = raw::engine_material_pair(Some(manager.materials()?), source.0, target.0)?;
            let particle = pair.particles().filter(|first| Some(*first) != pair.particles_end())
                .map(|slot| ParticleEffect { slot, orientation: ParticleOrientation::parse(read(pair.parameter())) });
            let sound = (read(pair.sound()) != 0).then(|| SoundEffect { slot: pair.sound() });
            Some(Self { manager, particle, sound, _thread: thread })
        }
    }
    /// The pair's particles at each of `shards`, thrown along `direction`,
    /// its sound once at `sound_at`.
    pub fn play(&self, shards: impl IntoIterator<Item = WorldPoint>, sound_at: WorldPoint, direction: RayDirection) {
        // SAFETY: the constructor parsed the resources from this worker's
        // live manager. Native queues synchronize writes and copy the local
        // float3s; the thread borrow prevents retaining this capability.
        unsafe {
            if let Some(particle) = &self.particle {
                let (along, normal) = particle.orientation.facing(direction);
                let (along, normal) = (along.coordinates(), normal.coordinates());
                for point in shards {
                    raw::engine_play_particle(point.coordinates().as_ptr(), Some(self.manager), Some(particle.slot),
                                              along.as_ptr(), normal.as_ptr(), particle.orientation.raw());
                }
            }
            if let Some(sound) = &self.sound {
                raw::engine_play_sound(Some(self.manager), sound.slot, sound_at.coordinates().as_ptr());
            }
        }
    }
}
