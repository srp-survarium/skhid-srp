//! A blast in the game's memory, for patch 497 (blast): a grenade's, a trap's or the Sponge's, and the players near it.

use engine_math::Vec3;
use game_core::blast::{Blast, Ray};

use super::bullet::{MaterialId, SurfaceBreakEffects};
use super::bullet_flight::{self, vector};
use super::context::Context;
use super::geometry::{Distance, WorldPoint};
use super::hook::Thread;
use super::project::PhysicsId;
use super::questions::{Answers, Found, RayHit};
use super::world::{floats, read};
use crate::frame::{flip, placed};
use crate::raw::{self, site};

/// What a blast's ray is of and meets: the walls, and the bodies.
const RAY_GROUP: u32 = 0x10;
const RAY_MASK: u32 = 8;

/// What each hit of it is told to go through: armour of 1 and less.
const PIERCE: f32 = 1.0;

/// What a splash's list of bones ends with.
const NO_BONE: u32 = u32::MAX;
const MOST_BONES: usize = 8;

/// A blast as the game tells of it.
pub struct Explosion<'t> {
    splash: raw::SplashParameters,
    manager: raw::BulletManager,
    physics: raw::BulletPhysicsWorld,
    middle: Vec3,
    now: u32,
    thread: &'t Thread,
}

/// A player near a blast, and the body it was found by.
#[derive(Clone, Copy)]
pub struct Near {
    body: raw::HitObject,
    owner: raw::GameObject,
    player: raw::Player,
}

impl<'t> Explosion<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Explosion<'t> {
        use site::bullets_explode as at;
        // SAFETY: at explode's start ESI is the splash and the rest on the stack, all alive for the call.
        unsafe {
            let splash = at::splash(ctx).expect("blast: its numbers");
            let told = at::arguments(ctx).expect("blast: its arguments");
            let manager = told.manager().expect("blast: whose match");
            Explosion {
                splash,
                manager,
                physics: manager.physics().expect("blast: a match's physics world"),
                middle: vector(told.middle().expect("blast: where").numbers()),
                now: read(told.now()),
                thread: ctx.thread(),
            }
        }
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    pub fn physics(&self) -> PhysicsId {
        PhysicsId::of(self.physics)
    }

    pub fn middle(&self) -> Vec3 {
        self.middle
    }

    pub fn blast(&self) -> Blast {
        let splash = self.splash;
        // SAFETY: an `Explosion`'s are alive.
        unsafe {
            Blast { radius: read(splash.radius()), least: read(splash.min()), most: read(splash.max()), pierce: read(splash.pierce()) }
        }
    }

    /// The bones it hurts whom it reaches at.
    pub fn bones(&self) -> impl Iterator<Item = u32> + Clone + use<> {
        // SAFETY: as in `blast`.
        let bones: [u32; MOST_BONES] = unsafe { self.splash.bodies().cast::<[u32; MOST_BONES]>().read_unaligned() };
        bones.into_iter().take_while(|bone| *bone != NO_BONE)
    }

    /// The players in its radius, each when it is their turn.
    pub fn near(&self) -> impl Iterator<Item = Near> + use<'t> {
        // SAFETY: as in `blast`.
        let found: Answers<'t, Found> = unsafe {
            Answers::within(self.thread, self.physics, self.middle.to_array(), read(self.splash.radius()))
        };
        found.filter_map(|found| {
            let (body, owner, player) = found.player()?;
            Some(Near { body, owner, player })
        })
    }

    pub fn place(&self, near: Near) -> Vec3 {
        let mut room = [0.0; 16];
        // SAFETY: a `Near` is alive while its blast is; the body writes its place into the room, which is ours.
        unsafe { raw::engine_body_place(Some(near.body), room.as_mut_ptr()) };
        let [.., x, y, z, _] = room;
        Vec3::new(x, y, z)
    }

    pub fn pose(&self, near: Near) {
        // SAFETY: as in `place`.
        unsafe { raw::engine_pose_damage(Some(near.player), core::ptr::null()) };
    }

    pub fn bone(&self, near: Near, bone: u32) -> Vec3 {
        // SAFETY: as in `place`; a hit model's body has a part for every bone.
        unsafe {
            let parts = near.player.hit_model().and_then(|model| model.body()).and_then(|body| body.parts());
            let parts = parts.expect("blast: a player's hit model");
            assert!(bone < read(parts.child_count()), "blast: a bone that a hit model has not");
            let part = parts.children().expect("blast: a hit model's parts").at(bone as usize);
            Vec3::from_array(placed(&floats(near.player.transform()), flip(floats(part.transform().origin()))))
        }
    }

    /// All that a ray of it meets, the nearest first.
    pub fn meets(&self, ray: &Ray) -> impl Iterator<Item = RayHit> + use<'t> {
        let Ray { from, direction, length } = *ray;
        // SAFETY: as in `blast`.
        unsafe {
            Answers::along(self.thread, self.physics, from.to_array(), direction.to_array(), length, RAY_GROUP, RAY_MASK)
        }
    }

    pub fn is_of(&self, met: &RayHit, near: Near) -> bool {
        // SAFETY: what a ray met is in the world while the call is.
        met.object.and_then(|object| unsafe { object.user() }) == Some(near.owner)
    }

    pub fn armour(&self, met: &RayHit) -> f32 {
        // SAFETY: as in `is_of`; the materials are the match's.
        unsafe { read(bullet_flight::met_material(self.manager, met).armor()) }
    }

    pub fn hurts(&self, near: Near, bone: u32, at: Vec3, damage: f32) {
        let at = at.to_array();
        // SAFETY: as in `place`; the receiver only reads the place, which is ours.
        unsafe {
            let inflictor = self.splash.inflictor().expect("blast: what hurts");
            let receiver = raw::engine_hit_receiver(Some(near.owner)).expect("blast: a player takes hits");
            raw::engine_receive_blast(
                Some(receiver), self.now, inflictor.instigator(), bone, read(self.splash.kind()), damage, PIERCE,
                Some(inflictor), at.as_ptr(), 0, inflictor.item(),
            );
        }
    }

    /// Its middle and how far it reaches, for the lamps.
    pub fn reach(&self) -> Option<(WorldPoint, Distance)> {
        Some((WorldPoint::parse(self.middle.to_array())?, Distance::parse(self.blast().radius)?))
    }

    /// What shows and sounds when one material breaks another, nothing without a renderer.
    pub fn surface_break_effects(&self, source: MaterialId, target: MaterialId) -> Option<SurfaceBreakEffects<'t>> {
        // SAFETY: as in `blast`.
        unsafe { SurfaceBreakEffects::on(self.manager, source, target, self.thread) }
    }
}
