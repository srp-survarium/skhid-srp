//! bullet_manager::explode 0x339630 at `bullet_manager.explode`: every blast
//! of the simulation, a grenade's (0x30A4ED) and a booby trap's (0x305728),
//! before the game applies its splash. Its centre, its splash radius and the
//! game's own test of what the splash passes through (0x3393F0). The game's
//! splash goes on exactly as before.
//!
//! And that same function called for a blast that nobody set off ([`splash`]).

use super::artefact_hunt::HuntWorld;
use super::bullet::{MaterialId, SurfaceBreakEffects};
use super::context::Context;
use super::geometry::{Distance, WorldPoint};
use super::project::PhysicsId;
use super::sync::Lock;
use super::world::{floats, read};
use crate::raw;

/// A hit's type: an explosion's (splash_damage_type, `HitType::Explosive`).
pub(super) const EXPLOSIVE: u32 = 3;
/// A place byte's "none".
pub(super) const NO_PLACE: u8 = 0xFF;

static NOBODY_S_INSTIGATOR: Lock<raw::HitInstigatorStorage> = Lock::new(raw::HitInstigatorStorage::zeroed());

/// The instigator of a splash that has nobody to name: its thrower is not there, or nobody set it off. A splash's
/// inflictor must name one: the splash hands it to a player's hit, which reads its place without a look whether there
/// is one (0x2D9AA6). The place is nobody's, as the game's other hit writes for no instigator (0x2D9AFA).
pub(super) fn nobody_instigator(thread: &super::Thread) -> raw::HitInstigator {
    NOBODY_S_INSTIGATOR.with(thread, |room| {
        let instigator = room.handle();
        // SAFETY: our own room, which never moves; only this writes it, always the same.
        unsafe { *instigator.place() = NO_PLACE };
        instigator
    })
}

/// A blast that nobody set off, as the game's splash takes it: the damage at its centre, falling evenly to none
/// at its radius, as a share of a pool of health.
pub struct NobodysBlast {
    pub centre: [f32; 3],
    /// In metres.
    pub radius: f32,
    pub damage: f32,
    /// How much it gets through, as a grenade set's `splash_pierce`.
    pub pierce: f32,
    /// The parts of a body that it strikes, as a grenade set's `splash_affected_bodies`; -1 past the last.
    pub bodies: [i32; 8],
}

/// What stands for the cause of such a hit: the splash asks for an inflictor, which names [`nobody_instigator`].
struct Nobody {
    inflictor: raw::HitInflictorStorage,
    /// The inflictor's vtable with the word before it (RTTI): a grenade's, which says of itself that it is none.
    methods: [u32; 5],
}

static NOBODY: Lock<Nobody> = Lock::new(Nobody {
    inflictor: raw::HitInflictorStorage::zeroed(),
    methods: [0; 5],
});

/// The game's own splash of `blast` in the tick of the time `time` (0x339630): what a grenade does to the players
/// in reach, less with the distance and nothing behind what stops a blast, and to all that watches for blasts (the
/// lamps, a mission's things). The hit is nobody's: no kill is counted for it, and it has no item, so it takes
/// health alone and no stamina.
pub fn splash(world: &HuntWorld<'_>, blast: &NobodysBlast, time: u32) {
    let core = world.core();
    // SAFETY: the live core's hit manager.
    let Some(hits) = (unsafe { core.hits() }) else { return };
    let mut params = raw::SplashParametersStorage::zeroed();
    let params = params.handle();
    let instigator = nobody_instigator(world.thread());
    NOBODY.with(world.thread(), |nobody| {
        let inflictor = nobody.inflictor.handle();
        // SAFETY: our own rooms, which never move; the game's grenade vtable, its RTTI word before it.
        unsafe {
            let native = raw::image::grenade_inflictor_methods();
            let [is_bullet, other] = [read(native.is_bullet()), read(native.other())];
            nobody.methods = [read(native.rtti()), is_bullet, is_bullet, raw::image::POSITION_AT_10H, other];
            *inflictor.vtable() = nobody.methods[1..].as_ptr() as usize as u32;
            *inflictor.id() = u32::MAX;
            inflictor.set_instigator(Some(instigator));
            inflictor.set_item(None);
            core::ptr::write_unaligned(inflictor.position().cast::<[f32; 3]>(), blast.centre);
            params.set_inflictor(Some(inflictor));
        }
    });
    // SAFETY: our own parameters, filled here, and the world's hit manager, as a grenade's splash passes them.
    unsafe {
        for (at, &body) in blast.bodies.iter().enumerate() {
            *params.bodies().add(at) = body as u32;
        }
        *params.kind() = EXPLOSIVE;
        *params.radius() = blast.radius;
        *params.max() = blast.damage;
        *params.pierce() = blast.pierce;
        raw::engine_splash_hit(
            params.address() as usize as *const core::ffi::c_void,
            hits.address() as usize as *mut core::ffi::c_void,
            blast.centre.as_ptr(),
            time,
        );
    }
}

/// A blast about to splash.
pub struct Explosion<'t> {
    params: raw::ExplosionParams,
    manager: raw::BulletManager,
    centre: WorldPoint,
    radius: Distance,
    _thread: &'t super::Thread,
}

impl<'t> Explosion<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<Explosion<'t>> {
        use raw::site::bullet_manager_explode as site;
        // SAFETY: the context is this site's: the splash and explode's
        // arguments, alive while it runs, on its thread.
        unsafe {
            let (params, frame) = (site::params(ctx)?, site::frame(ctx)?);
            let manager = frame.manager()?;
            let centre = frame.centre();
            if centre.is_null() { return None; }
            Some(Explosion {
                params, manager,
                centre: WorldPoint::parse(floats(centre))?,
                radius: Distance::parse(read(params.splash_radius()))?,
                _thread: ctx.thread(),
            })
        }
    }

    pub fn physics(&self) -> Option<PhysicsId> {
        // SAFETY: the manager and its physics world live for the simulation.
        unsafe { Some(PhysicsId::of(self.manager.physics()?)) }
    }

    pub fn centre(&self) -> WorldPoint { self.centre }

    /// The damage at the splash radius and at the centre, in the game's points.
    pub fn damage(&self) -> (f32, f32) {
        // SAFETY: the splash, alive while explode runs.
        unsafe { (read(self.params.splash_min_damage()), read(self.params.splash_max_damage())) }
    }

    /// The place of whoever threw or laid it; None where the splash names nobody.
    pub fn thrower_place(&self) -> Option<u8> {
        // SAFETY: the splash's inflictor and its instigator, alive while explode runs.
        unsafe { Some(read(self.params.inflictor()?.instigator()?.place())) }
    }

    /// The splash radius the game damages within (the thrower's modifier in).
    pub fn radius(&self) -> Distance { self.radius }

    /// Whether the splash reaches `point` by the game's own rule for a
    /// player's bone: its splash_pierce kept through every surface between
    /// (armor 0, glass, passes), above 0. The centre itself is reached.
    pub fn reaches(&self, point: WorldPoint) -> bool {
        let (from, to) = (self.centre.coordinates(), point.coordinates());
        let ray: [f32; 3] = core::array::from_fn(|k| to[k] - from[k]);
        if ray == [0.0; 3] { return true; }
        // SAFETY: the manager, its physics world and materials, alive for the
        // simulation; the game's own trace of explode, our float3s, no target.
        unsafe {
            let strength = read(self.params.splash_pierce());
            raw::engine_explosion_reach(ray.as_ptr(), Some(self.manager), from.as_ptr(), strength,
                                        core::ptr::null()) > 0.0
        }
    }

    /// The break feedback of the material pair source x target on the
    /// blast's bullet manager (none without a renderer).
    pub fn surface_break_effects(&self, source: MaterialId, target: MaterialId) -> Option<SurfaceBreakEffects<'t>> {
        // SAFETY: the manager is alive for the simulation; the result
        // borrows this hook's thread.
        unsafe { SurfaceBreakEffects::on(self.manager, source, target, self._thread) }
    }
}
