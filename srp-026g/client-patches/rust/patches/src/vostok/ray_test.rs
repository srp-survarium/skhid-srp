//! A bullet's ray at `bullet.ray_traced` as patch 103 tests it
//! (docs/notes/subtick_bullet_hits.md): the game's own ray test has run
//! (bullet::check_collision 0x32D4E0 called bullet_physics_world::ray_test
//! 0x75E20 for the level and every living hit model at the step's end), and
//! its result is not yet read. The patch may trace the level again and test
//! the hit models one by one, each where it stood when the bullet crossed it,
//! and the result it leaves is what check_collision then reads (the damage,
//! the pierce, the decals, the other hooks at the site).
//!
//! The rays are patch 475's (world_questions), which the game's own ray test is
//! too: a hit model is posed at the step's time before it is tested. Nothing of
//! the physics world is changed: a hit model moved back is tested at another
//! place than its body's.
//!
//! Every field is fields_026g.tsv's, every function engine_026g.tsv's.

use super::carry_runtime::Key;
use super::context::Context;
use super::hook::Thread;
use super::questions::{RayHit, Requester};
use super::roster::Roster;
use super::shapes::{Candidate, QueriedWorld};
use super::types::{GameTime, Tick};
use super::world::{BodyId, floats, read};
use crate::frame::flip;
use crate::raw;

/// The material a living player's hit model is to bullets (actor), as
/// vostok::bullet reads it.
const ACTOR: u16 = 10;

/// A character controller's move from `from` to `to`, its positions, in the
/// game's frame. They are Bullet's: set_transform 0x7F6D0 writes its matrix
/// +80h (whose origin is the position) from the game's by from_vostok
/// 0x74470, get_transform 0x7F5C0 reads it back for from_bullet 0x74620.
/// Both carry set_transform's offset of the capsule above the feet (along
/// y, 0xA7DC00), which the difference cancels.
fn controller_move(from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    flip([to[0] - from[0], to[1] - from[1], to[2] - from[2]])
}

/// The bullet's flight, in seconds since its segment's origin (bullet::tick
/// 0x32C180: its spawn, or its last pierce or ricochet): the ray spans
/// `start..end`, and the world's step ends at `step_end` (end <= step_end).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub start: f32,
    pub end: f32,
    pub step_end: f32,
}

/// The world's step being ticked (atomic_tick 0x2D1E20): from the time the
/// world was at (the core's time, written after the step's delegates) to the
/// time it reaches, more than 0 and at most a tick later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    from: GameTime,
    ms: u32,
}

impl Step {
    /// A step from `from` to `to`; none when `to` is not 1..=50 ms later.
    pub fn new(from: GameTime, to: GameTime) -> Option<Step> {
        let ms = to.since(from);
        (1..=Tick::MS).contains(&ms).then_some(Step { from, ms })
    }

    /// The time the world was at before the step.
    pub fn from(self) -> GameTime {
        self.from
    }

    /// Its length, 1..=50 ms.
    pub fn ms(self) -> u32 {
        self.ms
    }
}

/// What the bullet's ray hit, as its result says now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck {
    Nothing,
    /// The level, or anything else that is not a living player's hit model.
    Level,
    Body(BodyId),
}

/// A living player's hit model in the physics world: what a bullet's ray
/// may meet.
pub struct Body<'t> {
    player: raw::Player,
    rigid: raw::BtAnimatedRigidBody,
    object: raw::BtCollisionObject,
    proxy: raw::BtBroadphaseProxy,
    _thread: &'t Thread,
}

/// At base_player::tick's entry for a whole step (`freeze.player_tick`): the native hit pose's
/// cache (+344h, recompute_damage_collision_bones 0x2DA605) told that no pose is current, so the
/// first query of the step's bullets poses the player at the step's end even when this game posed
/// it at that same time before a rollback's load. For the players patch 266 posed at this point
/// (until it stopped posing them here): living, inserted, with a skeleton, a held item and a hit
/// model.
pub fn reset_pose_cache(ctx: &Context<'_>) {
    use raw::site::freeze_player_tick as site;
    // SAFETY: this is the live player and target time at base_player::tick entry.
    let Some((p, end)) = (unsafe { site::player(ctx).zip(site::frame(ctx).map(|f| GameTime(read(f.time())))) }) else { return };
    if !end.0.is_multiple_of(Tick::MS) { return }
    let Some(player) = super::world::Player::of(ctx, Some(p)) else { return };
    if player.carry_key().is_none() || Step::new(GameTime(player.carry_time().0), end).is_none() { return }
    if !player.alive() || !player.inserted() || player.core_skeleton().is_none() { return }
    // SAFETY: a living inserted player's held item, hit model and its pose time, at its tick.
    unsafe {
        if p.held_item().is_none() || p.hit_model().and_then(|m| m.body()).and_then(|b| b.object()).is_none() { return }
        p.damage_pose_time().write(read(p.time()).wrapping_sub(1));
    }
}

impl<'t> Body<'t> {
    pub fn life(&self) -> Option<Key> {
        let player = super::world::Player { this: self.player, thread: self._thread };
        player.alive().then(|| player.carry_key()).flatten()
    }

    pub fn thread(&self) -> &Thread { self._thread }

    pub fn id(&self) -> BodyId {
        BodyId(self.rigid.address())
    }

    /// Its root, game frame: its collision object's origin (the player's
    /// feet, which assign_physics_transform 0x2D93A0 moved it to this step).
    pub fn root(&self) -> [f32; 3] {
        // SAFETY: the object is in the physics world for the hook; its
        // transform's origin is four f32.
        flip(unsafe { floats(self.object.transform().origin()) })
    }

    /// As a ray finds it in the world.
    pub fn candidate(&self) -> Candidate<'t> {
        // SAFETY: the hit model's proxy, in the physics world for the hook.
        unsafe { Candidate::of(self.proxy) }
    }

    /// How far the player moved in the step, game frame: its character
    /// controller's last step, from where it started (m_last_pos, which
    /// player_step 0x7BDA0 sets at its start) to where it is, both Bullet's
    /// (controller_move). The physics tick (the step's list 3) moved it this
    /// step, and
    /// assign_physics_transform (list 4) took the hit model with it, before
    /// the bullets' list 5; a controller that did not move (updateAction
    /// 0x7B730 skips a step only then) left both the same. None for a player
    /// not alive, or inserted (spawned) after the step began: his controller's
    /// last step is not this step's.
    pub fn motion(&self, step: Step) -> Option<[f32; 3]> {
        // SAFETY: the player and his controller are alive for the hook; the
        // positions are three f32 each.
        unsafe {
            if read(self.player.alive()) == 0 || !GameTime(read(self.player.spawned())).not_after(step.from()) {
                return None;
            }
            let controller = self.player.controller()?.controller()?;
            Some(controller_move(floats(controller.last_position()), floats(controller.position())))
        }
    }
}

/// Whether a ray result's object is a living player's hit model (a
/// bt_animated_rigid_body of material actor), not the level or another
/// hittable thing.
///
/// # Safety
/// `object` is a ray result's, alive (the physics world's, on its thread).
pub unsafe fn living_body(object: raw::HitObject) -> bool {
    // SAFETY: its material read only once its vtable says it is a hit
    // model's body.
    unsafe { read(object.vtable()) == raw::image::ANIMATED_BODY_VTABLE && read(object.body().material()) == ACTOR }
}

/// The bullet's ray at `bullet.ray_traced`, its result the patch's to decide.
pub struct RayTest<'t> {
    bullet: raw::Bullet,
    result: raw::RayResult,
    frame: raw::CheckCollisionFrame,
    physics: raw::BulletPhysicsWorld,
    thread: &'t Thread,
}

impl<'t> RayTest<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<RayTest<'t>> {
        use raw::site::bullet_ray_traced as site;
        // SAFETY: the context is this site's: the bullet, its ray's result
        // (check_collision's local) and check_collision's frame, alive while
        // it runs, on its thread; the manager and its physics world live for
        // the bullet job.
        unsafe {
            let (bullet, result, frame) = (site::bullet(ctx)?, site::result(ctx)?, site::frame(ctx)?);
            let physics = bullet.manager()?.physics()?;
            Some(RayTest { bullet, result, frame, physics, thread: ctx.thread() })
        }
    }

    /// The ray's origin, game frame.
    pub fn origin(&self) -> [f32; 3] {
        // SAFETY: check_collision's frame, alive while it runs.
        unsafe { floats(self.frame.origin()) }
    }

    /// The ray's unit direction, game frame.
    pub fn direction(&self) -> [f32; 3] {
        // SAFETY: as origin.
        unsafe { floats(self.frame.direction()) }
    }

    /// The ray's length.
    pub fn length(&self) -> f32 {
        // SAFETY: as origin.
        unsafe { read(self.frame.length()) }
    }

    /// The bullet's flight times check_collision was given.
    pub fn flight(&self) -> Option<Flight> {
        // SAFETY: check_collision's three time arguments, bullet::tick's
        // locals, alive while it runs.
        unsafe {
            let (start, end, step_end) = (self.frame.start(), self.frame.end(), self.frame.step_end());
            if start.is_null() || end.is_null() || step_end.is_null() {
                return None;
            }
            Some(Flight { start: read(start), end: read(end), step_end: read(step_end) })
        }
    }

    /// The shooter's world core (none for a bullet without a shooter).
    fn core(&self) -> Option<raw::CoreWorld> {
        // SAFETY: the bullet's owner, its player's base: alive for the hook.
        unsafe { self.bullet.shooter()?.world_core() }
    }

    /// The world's step the bullet is ticked in: from the core's time to the
    /// bullet's (bullet::tick wrote it).
    pub fn step(&self) -> Option<Step> {
        let core = self.core()?;
        // SAFETY: the core and the bullet are alive for the hook.
        unsafe { Step::new(GameTime(read(core.time())), GameTime(read(self.bullet.now()))) }
    }

    /// The hit models held by the active roster, in place order. This scan reads the
    /// roster during the bullet job; the world's active places and its kit references
    /// stay alive until the jobs finish. Body tests run after the scan.
    pub fn bodies(&self, mut each: impl FnMut(Body<'t>)) {
        for player in Roster::of(self.thread, self.core()).iter() {
            let player = player.get();
            // SAFETY: the place owns this kit's player; his hit model, collision object
            // and broadphase proxy remain alive for the bullet job.
            unsafe {
                let Some(rigid) = player.hit_model().and_then(|model| model.body()) else { continue };
                let Some(object) = rigid.object() else { continue };
                let Some(proxy) = object.broadphase() else { continue };
                each(Body { player, rigid, object, proxy, _thread: self.thread });
            }
        }
    }

    /// What the result names now.
    pub fn struck(&self) -> Struck {
        // SAFETY: the result, check_collision's local; its object's
        // material read only once its vtable says it is a hit model's body.
        unsafe {
            let Some(object) = self.result.object() else { return Struck::Nothing };
            if living_body(object) { Struck::Body(BodyId(object.address())) } else { Struck::Level }
        }
    }

    /// The world the bullet flies in.
    pub fn world(&self) -> QueriedWorld<'t> {
        // SAFETY: the physics world, alive for the bullet job.
        unsafe { QueriedWorld::of(self.physics.collision_world().expect("ray_test: a world with its Bullet world")) }
    }

    /// Who asks for its hits: the bullet, whose shooter's side is not hit.
    pub fn requester(&self) -> Requester {
        Requester::from_raw(self.bullet.address() as usize as *const core::ffi::c_void)
    }

    /// The hit the result names now.
    pub fn hit(&self) -> Option<RayHit> {
        // SAFETY: the result, check_collision's local.
        unsafe { RayHit::read(self.result) }
    }

    /// The hit check_collision goes on with.
    pub fn set_hit(&mut self, hit: Option<RayHit>) {
        // SAFETY: as in `hit`.
        unsafe { RayHit::write(self.result, hit) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_controller_moves_in_bullets_frame() {
        // 0.25 m along the game's +x and +z: Bullet's z falls
        assert_eq!(controller_move([1.0, 2.8, -3.0], [1.25, 2.8, -3.25]), [0.25, 0.0, 0.25]);
        // along the game's -z, up 0.5 m (the capsule's offset the same at both)
        assert_eq!(controller_move([0.0, 1.0, 2.0], [0.0, 1.5, 2.5]), [0.0, 0.5, -0.5]);
        assert_eq!(controller_move([4.0, 5.0, 6.0], [4.0, 5.0, 6.0]).map(f32::to_bits), [0.0f32; 3].map(f32::to_bits),
                   "no move is no move, not -0");
    }

    #[test]
    fn a_step_is_one_to_fifty_ms() {
        assert_eq!(Step::new(GameTime(100), GameTime(150)).map(Step::ms), Some(50));
        assert_eq!(Step::new(GameTime(130), GameTime(150)).map(Step::ms), Some(20));
        assert_eq!(Step::new(GameTime(150), GameTime(150)), None);
        assert_eq!(Step::new(GameTime(100), GameTime(151)), None);
        assert_eq!(Step::new(GameTime(u32::MAX - 9), GameTime(20)).map(Step::ms), Some(30), "across the wrap");
        assert_eq!(Step::new(GameTime(150), GameTime(100)), None, "backwards");
    }
}
