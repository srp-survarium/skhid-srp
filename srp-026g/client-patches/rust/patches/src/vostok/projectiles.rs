//! Patch 422 native boundary: physical 3D flying projectiles (Helsing crossbow bolts,
//! Tikhar 15 mm steel bearings, Railgun glowing ferromagnetic slugs) from 0.0 m out of
//! the muzzle, Helsing `< 3.5 m` camera pass-by whistle, and a 32-slot visual-only
//! wall-stuck crossbow bolt ring (`StuckBoltRing`).
//!
//! Uses high-bit `m_tracer_id = 0x8000 | slot` so stock tracer slots are never touched.

use core::ffi::CStr;

use super::carry_runtime::Scene;
use super::clock;
use super::context::Context;
use super::geometry::WorldPoint;
use super::hook::Thread;
use super::resources::{self, Arrived, KeptModel, QueryCallback, QueryResults, QueryTag, Serial};
use super::sound::Emitter;
use super::world::{GameWorld, floats, read};
use super::Lock;
use crate::raw;

const DICT_TIKHAR: u32 = 4510;
const DICT_RAILGUN: u32 = 4511;
const DICT_HELSING: u32 = 4512;

const HELSING_FLY_MODELS: [&CStr; FLY_HELSING] = [
    c"weapons/attach/metro/ammo/helsing_bolt_fly_00",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_01",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_02",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_03",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_04",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_05",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_06",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_07",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_08",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_09",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_10",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_11",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_12",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_13",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_14",
    c"weapons/attach/metro/ammo/helsing_bolt_fly_15",
];
const TIKHAR_FLY_MODELS: [&CStr; FLY_TIKHAR] = [
    c"weapons/attach/metro/ammo/tikhar_ball_fly_00",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_01",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_02",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_03",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_04",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_05",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_06",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_07",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_08",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_09",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_10",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_11",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_12",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_13",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_14",
    c"weapons/attach/metro/ammo/tikhar_ball_fly_15",
];
const RAILGUN_FLY_MODELS: [&CStr; FLY_RAILGUN] = [
    c"weapons/attach/metro/ammo/railgun_slug_fly_00",
    c"weapons/attach/metro/ammo/railgun_slug_fly_01",
    c"weapons/attach/metro/ammo/railgun_slug_fly_02",
    c"weapons/attach/metro/ammo/railgun_slug_fly_03",
    c"weapons/attach/metro/ammo/railgun_slug_fly_04",
    c"weapons/attach/metro/ammo/railgun_slug_fly_05",
    c"weapons/attach/metro/ammo/railgun_slug_fly_06",
    c"weapons/attach/metro/ammo/railgun_slug_fly_07",
];
const HELSING_STUCK_MODELS: [&CStr; STUCK_MAX] = [
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_00",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_01",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_02",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_03",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_04",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_05",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_06",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_07",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_08",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_09",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_10",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_11",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_12",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_13",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_14",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_15",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_16",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_17",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_18",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_19",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_20",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_21",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_22",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_23",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_24",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_25",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_26",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_27",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_28",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_29",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_30",
    c"weapons/attach/metro/ammo/helsing_bolt_stuck_31",
];
const SND_WHISTLE: &CStr = c"weapons/metro/helsing_whistle";

const FLY_HELSING: usize = 16;
const FLY_TIKHAR: usize = 16;
const FLY_RAILGUN: usize = 8;
const FLY_TOTAL: usize = FLY_HELSING + FLY_TIKHAR + FLY_RAILGUN; // 40 slots
const STUCK_MAX: usize = 32;
const TOTAL_MODELS: usize = FLY_TOTAL + STUCK_MAX; // 72 static model instances

const CUSTOM_TRACER_BIT: u16 = 0x8000;
const NO_TRACER: u16 = 0xFFFF;
const WHISTLE_DIST_SQ: f32 = 3.5 * 3.5;
const TIKHAR_MIN_VIS_DIST_SQ: f32 = 0.85 * 0.85;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProjKind {
    Helsing,
    Tikhar,
    Railgun,
}

impl ProjKind {
    fn from_dict(dict_id: u32) -> Option<Self> {
        match dict_id {
            DICT_HELSING => Some(Self::Helsing),
            DICT_TIKHAR => Some(Self::Tikhar),
            DICT_RAILGUN => Some(Self::Railgun),
            _ => None,
        }
    }

    fn range(self) -> core::ops::Range<usize> {
        match self {
            Self::Helsing => 0..FLY_HELSING,
            Self::Tikhar => FLY_HELSING..(FLY_HELSING + FLY_TIKHAR),
            Self::Railgun => (FLY_HELSING + FLY_TIKHAR)..FLY_TOTAL,
        }
    }
}

fn serial_of(k: usize) -> Serial {
    (0..k).fold(Serial::FIRST, |s, _| s.next())
}

fn model_path_for(idx: usize) -> &'static CStr {
    if idx < FLY_HELSING {
        HELSING_FLY_MODELS[idx]
    } else if idx < FLY_HELSING + FLY_TIKHAR {
        TIKHAR_FLY_MODELS[idx - FLY_HELSING]
    } else if idx < FLY_TOTAL {
        RAILGUN_FLY_MODELS[idx - FLY_HELSING - FLY_TIKHAR]
    } else {
        HELSING_STUCK_MODELS[(idx - FLY_TOTAL).min(STUCK_MAX - 1)]
    }
}

/// Builds a right-handed (`det = +1`) row-major 4x4 world matrix at `pos` with model `+Z`
/// aligned along `dir` (so Helsing's sharp bolt cone tip at `+Z_model` leads flight and embeds tip-first).
pub fn matrix_from_dir(pos: [f32; 3], dir: [f32; 3]) -> [f32; 16] {
    let len_sq = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
    let fwd = if len_sq > 1e-8 && len_sq.is_finite() {
        let inv = 1.0 / core::f32::math::sqrt(len_sq);
        [dir[0] * inv, dir[1] * inv, dir[2] * inv]
    } else {
        [0.0, 0.0, 1.0]
    };
    let ref_up = if fwd[1].abs() > 0.98 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    // right = normalize(ref_up x fwd)
    let rx = ref_up[1] * fwd[2] - ref_up[2] * fwd[1];
    let ry = ref_up[2] * fwd[0] - ref_up[0] * fwd[2];
    let rz = ref_up[0] * fwd[1] - ref_up[1] * fwd[0];
    let rlen = core::f32::math::sqrt(rx * rx + ry * ry + rz * rz).max(1e-6);
    let right = [rx / rlen, ry / rlen, rz / rlen];
    // up = fwd x right (so right x up = +fwd, det = +1)
    let up = [
        fwd[1] * right[2] - fwd[2] * right[1],
        fwd[2] * right[0] - fwd[0] * right[2],
        fwd[0] * right[1] - fwd[1] * right[0],
    ];
    [
        right[0], right[1], right[2], 0.0,
        up[0], up[1], up[2], 0.0,
        fwd[0], fwd[1], fwd[2], 0.0,
        pos[0], pos[1], pos[2], 1.0,
    ]
}

/// Suppresses near-plane 1-frame projectile flashes right next to the 1P camera eye.
fn too_close_for_ball(world: raw::GameWorld, thread: &Thread, kind: ProjKind, pos: [f32; 3]) -> bool {
    let min_dist_sq = match kind {
        ProjKind::Tikhar => TIKHAR_MIN_VIS_DIST_SQ,
        ProjKind::Railgun => 1.20 * 1.20,
        ProjKind::Helsing => return false,
    };
    let gw = GameWorld::of(world, thread);
    let Some(local) = gw.network_client().and_then(|c| c.local_player()) else {
        return false;
    };
    let (eye, _) = local.carry_eye();
    let dx = pos[0] - eye[0];
    let dy = pos[1] - eye[1];
    let dz = pos[2] - eye[2];
    dx * dx + dy * dy + dz * dz < min_dist_sq
}

#[derive(Clone, Copy)]
struct FlySlot {
    active: bool,
    bullet_id: u32,
    kind: ProjKind,
    whistled: bool,
    pos: [f32; 3],
    vel: [f32; 3],
    age_s: f32,
}

impl FlySlot {
    const EMPTY: Self = Self {
        active: false,
        bullet_id: 0,
        kind: ProjKind::Helsing,
        whistled: false,
        pos: [0.0; 3],
        vel: [0.0, 0.0, -1.0],
        age_s: 0.0,
    };
}

#[derive(Clone, Copy)]
struct StuckBolt {
    active: bool,
    bullet_id: u32,
}

impl StuckBolt {
    const EMPTY: Self = Self { active: false, bullet_id: 0 };
}

#[derive(Clone, Copy)]
struct PendingStuck {
    bullet_id: u32,
    pos: [f32; 3],
    dir: [f32; 3],
}

struct Assets {
    asked: bool,
    models: [Option<KeptModel>; TOTAL_MODELS],
    whistle: Option<Emitter>,
}

impl Assets {
    const NEW: Self = Self { asked: false, models: [None; TOTAL_MODELS], whistle: None };
}

struct Pool {
    fly: [FlySlot; FLY_TOTAL],
    stuck: [StuckBolt; STUCK_MAX],
    stuck_cursor: usize,
    last_frame_ms: u32,
    /// A match ended since the last frame: its models may still be in the scene, which outlives the match.
    match_ended: bool,
}

impl Pool {
    const NEW: Self = Self {
        fly: [FlySlot::EMPTY; FLY_TOTAL],
        stuck: [StuckBolt::EMPTY; STUCK_MAX],
        stuck_cursor: 0,
        last_frame_ms: 0,
        match_ended: false,
    };

    fn alloc(&mut self, kind: ProjKind, bullet_id: u32, pos: [f32; 3], vel: [f32; 3]) -> Option<usize> {
        let range = kind.range();
        // Reuse existing slot if this bullet_id was already registered (e.g. rollback)
        if let Some(idx) = range.clone().find(|&i| self.fly[i].active && self.fly[i].bullet_id == bullet_id) {
            self.fly[idx].pos = pos;
            self.fly[idx].vel = vel;
            return Some(idx);
        }
        let idx = range
            .clone()
            .find(|&i| !self.fly[i].active)
            .unwrap_or(range.start + (bullet_id as usize % range.len()));
        self.fly[idx] = FlySlot { active: true, bullet_id, kind, whistled: false, pos, vel, age_s: 0.0 };
        Some(idx)
    }
}

struct PendingQueue {
    items: [Option<PendingStuck>; 32],
    len: usize,
}

impl PendingQueue {
    const NEW: Self = Self { items: [None; 32], len: 0 };

    fn push(&mut self, item: PendingStuck) {
        if self.len < self.items.len() {
            self.items[self.len] = Some(item);
            self.len += 1;
        }
    }
}

static ASSETS: Lock<Assets> = Lock::new(Assets::NEW);
static POOL: Lock<Pool> = Lock::new(Pool::NEW);
static PENDING_STUCK: Lock<PendingQueue> = Lock::new(PendingQueue::NEW);

unsafe fn bullet_kind(bullet: raw::Bullet) -> Option<ProjKind> {
    let dict_id = unsafe { read(bullet.weapon_item()?.entry()?.dict_id()) };
    ProjKind::from_dict(dict_id.into())
}

unsafe fn world_of_engine(engine: raw::BulletManagerEngine) -> raw::GameWorld {
    // SAFETY: `game_world` embeds `bullet_manager_engine` inline at +0xEC.
    unsafe { engine.world_offset() }
}

pub fn ensure_assets(thread: &Thread, callback: QueryCallback) {
    let ask = ASSETS.with(thread, |a| {
        if a.asked {
            false
        } else {
            a.asked = true;
            true
        }
    });
    if ask {
        for idx in 0..TOTAL_MODELS {
            resources::query_model(thread, model_path_for(idx), serial_of(idx), callback);
        }
        resources::query_track(thread, SND_WHISTLE, Serial::FIRST, callback);
    }
}

pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    match results.arrived(tag) {
        Arrived::Model(serial, model) => {
            if let Some(idx) = (0..TOTAL_MODELS).find(|&k| serial_of(k) == serial) {
                ASSETS.with(results.thread(), |a| a.models[idx] = model);
            }
        }
        Arrived::Track(serial, emitter) if serial == Serial::FIRST => {
            ASSETS.with(results.thread(), |a| a.whistle = emitter);
        }
        _ => {}
    }
}

/// `bullet.emitted` (`0x3228A8`): attaches a 3D projectile pool slot at `0.0 m` muzzle exit
/// so `bullet::tick` drives `tracer.update` immediately on every step from the muzzle.
pub fn on_bullet_emitted(ctx: &Context<'_>) {
    unsafe {
        let Some(bullet) = raw::site::bullet_emitted::bullet(ctx) else { return };
        let Some(kind) = bullet_kind(bullet) else { return };
        if read(bullet.tracer_id()) != NO_TRACER {
            return;
        }
        let bullet_id = read(bullet.id());
        let pos: [f32; 3] = floats(bullet.position());
        let vel: [f32; 3] = floats(bullet.velocity());
        let Some(slot_idx) = POOL.with(ctx.thread(), |p| p.alloc(kind, bullet_id, pos, vel)) else { return };
        *bullet.tracer_id() = CUSTOM_TRACER_BIT | (slot_idx as u16);
        if let Some(mgr) = bullet.manager()
            && let Some(engine) = mgr.engine()
            && let Some(scene) = Scene::of_world(world_of_engine(engine))
        {
            let world = world_of_engine(engine);
            if !too_close_for_ball(world, ctx.thread(), kind, pos) {
                let mat = matrix_from_dir(pos, vel);
                ASSETS.with(ctx.thread(), |a| {
                    if let Some(km) = a.models[slot_idx] {
                        Scene::as_world(km.0);
                        scene.present(km.0, &mat);
                    }
                });
            }
        }
    }
}

/// `tracer.add` (`0x25B6E5`): claims a 3D projectile slot for Tikhar/Railgun/Helsing (fallback
/// for late-join or rollback-restored bullets).
pub fn on_tracer_add(ctx: &Context<'_>) -> bool {
    use raw::site::tracer_add as site;
    unsafe {
        let (Some(engine), Some(frame)) = (site::engine(ctx), site::frame(ctx)) else { return false };
        let Some(bullet) = frame.bullet() else { return false };
        let Some(kind) = bullet_kind(bullet) else { return false };
        let bullet_id = read(bullet.id());
        let pos: [f32; 3] = floats(bullet.position());
        let vel: [f32; 3] = floats(bullet.velocity());
        let Some(slot_idx) = POOL.with(ctx.thread(), |p| p.alloc(kind, bullet_id, pos, vel)) else {
            return false;
        };
        *bullet.tracer_id() = CUSTOM_TRACER_BIT | (slot_idx as u16);
        let world = world_of_engine(engine);
        if let Some(scene) = Scene::of_world(world)
            && !too_close_for_ball(world, ctx.thread(), kind, pos)
        {
            let mat = matrix_from_dir(pos, vel);
            ASSETS.with(ctx.thread(), |a| {
                if let Some(km) = a.models[slot_idx] {
                    Scene::as_world(km.0);
                    scene.present(km.0, &mat);
                }
            });
        }
        true
    }
}

/// `tracer.update` (`0x25B806`): moves 3D projectile and triggers Helsing `< 3.5 m` whistle.
pub fn on_tracer_update(ctx: &Context<'_>) -> bool {
    use raw::site::tracer_update as site;
    unsafe {
        let (Some(engine), Some(frame)) = (site::engine(ctx), site::frame(ctx)) else { return false };
        let Some(bullet) = frame.bullet() else { return false };
        let tid = read(bullet.tracer_id());
        if tid & CUSTOM_TRACER_BIT == 0 {
            return false;
        }
        let slot_idx = usize::from(tid & !CUSTOM_TRACER_BIT);
        if slot_idx >= FLY_TOTAL {
            return true;
        }
        let pos_ptr = frame.pos();
        let dir_ptr = frame.dir();
        let pos = if !pos_ptr.is_null() {
            floats(pos_ptr)
        } else {
            floats(bullet.position())
        };
        let dir = if !dir_ptr.is_null() {
            floats(dir_ptr)
        } else {
            floats(bullet.velocity())
        };
        let bvel: [f32; 3] = floats(bullet.velocity());
        let slot_kind = POOL.with(ctx.thread(), |p| {
            if p.fly[slot_idx].active {
                p.fly[slot_idx].pos = pos;
                if bvel.iter().all(|v| v.is_finite()) {
                    p.fly[slot_idx].vel = bvel;
                }
                Some(p.fly[slot_idx].kind)
            } else {
                None
            }
        });
        let world = world_of_engine(engine);
        if let Some(scene) = Scene::of_world(world)
            && !slot_kind.is_some_and(|k| too_close_for_ball(world, ctx.thread(), k, pos))
        {
            let mat = matrix_from_dir(pos, dir);
            ASSETS.with(ctx.thread(), |a| {
                if let Some(km) = a.models[slot_idx] {
                    Scene::as_world(km.0);
                    scene.present(km.0, &mat);
                }
            });
        }
        // Helsing < 3.5 m camera pass-by whistle (once per bullet flight)
        let should_whistle = POOL.with(ctx.thread(), |p| {
            let slot = &mut p.fly[slot_idx];
            if slot.active && slot.kind == ProjKind::Helsing && !slot.whistled {
                let gw = GameWorld::of(world, ctx.thread());
                if let Some(local) = gw.network_client().and_then(|c| c.local_player()) {
                    let (eye, _) = local.carry_eye();
                    let dx = pos[0] - eye[0];
                    let dy = pos[1] - eye[1];
                    let dz = pos[2] - eye[2];
                    if dx * dx + dy * dy + dz * dz <= WHISTLE_DIST_SQ {
                        slot.whistled = true;
                        return true;
                    }
                }
            }
            false
        });
        if should_whistle && let Some(pt) = WorldPoint::parse(pos) {
            let gw = GameWorld::of(world, ctx.thread());
            ASSETS.with(ctx.thread(), |a| {
                if let Some(ref em) = a.whistle {
                    gw.play_sound_at(em, pt);
                }
            });
        }
        true
    }
}

/// `tracer.remove` (`0x25B79C`): hides 3D projectile and frees its pool slot.
pub fn on_tracer_remove(ctx: &Context<'_>) -> bool {
    use raw::site::tracer_remove as site;
    unsafe {
        let (Some(engine), Some(bullet)) = (site::engine(ctx), site::bullet(ctx)) else { return false };
        let tid = read(bullet.tracer_id());
        if tid & CUSTOM_TRACER_BIT == 0 {
            return false;
        }
        let slot_idx = usize::from(tid & !CUSTOM_TRACER_BIT);
        *bullet.tracer_id() = NO_TRACER;
        if slot_idx < FLY_TOTAL {
            POOL.with(ctx.thread(), |p| p.fly[slot_idx].active = false);
            let world = world_of_engine(engine);
            if let Some(scene) = Scene::of_world(world) {
                ASSETS.with(ctx.thread(), |a| {
                    if let Some(km) = a.models[slot_idx] {
                        scene.remove(km.0);
                    }
                });
            }
        }
        true
    }
}

unsafe fn queue_stuck_bolt(thread: &Thread, bullet: raw::Bullet, hit: raw::RayResult) -> bool {
    unsafe {
        if bullet_kind(bullet) != Some(ProjKind::Helsing) {
            return false;
        }
        // Reject living bodies (ANIMATED_BODY_VTABLE).
        if let Some(obj) = hit.object()
            && read(obj.vtable()) == raw::image::ANIMATED_BODY_VTABLE
        {
            return false;
        }
        let pos: [f32; 3] = floats(hit.point());
        let vel: [f32; 3] = floats(bullet.velocity());
        if !pos.iter().all(|v| v.is_finite()) || !vel.iter().all(|v| v.is_finite()) {
            return true;
        }
        let bullet_id = read(bullet.id());
        PENDING_STUCK.with(thread, |q| q.push(PendingStuck { bullet_id, pos, dir: vel }));
        // Skip ugly bullet-hole decal since we embed a physical 3D crossbow bolt.
        true
    }
}

/// Worker-thread hook (`bullet.decal_front`, `0x32E672`): embeds wall-stuck Helsing bolts on
/// piercable surfaces (e.g. plaster/wood walls) and suppresses stock entry bullet-hole decals.
pub fn on_decal_front(ctx: &Context<'_>) -> bool {
    use raw::site::bullet_decal_front as site;
    unsafe {
        let (Some(bullet), Some(hit)) = (site::bullet(ctx), site::hit(ctx)) else { return false };
        queue_stuck_bolt(ctx.thread(), bullet, hit)
    }
}

/// Worker-thread hook (`bullet.decal_back`): suppresses exit bullet-hole decals for Helsing bolts.
pub fn on_decal_back(ctx: &Context<'_>) -> bool {
    use raw::site::bullet_decal_back as site;
    unsafe {
        let Some(bullet) = site::bullet(ctx) else { return false };
        bullet_kind(bullet) == Some(ProjKind::Helsing)
    }
}

/// Worker-thread hook (`bullet.decal_collide`, `0x32ED71`): queues wall-stuck Helsing bolts
/// and suppresses bullet-hole decals under them.
pub fn on_decal_collide(ctx: &Context<'_>) -> bool {
    use raw::site::bullet_decal_collide as site;
    unsafe {
        let (Some(bullet), Some(hit)) = (site::bullet(ctx), site::hit(ctx)) else { return false };
        queue_stuck_bolt(ctx.thread(), bullet, hit)
    }
}

/// Main-thread `game_world.after_move`: requests pool assets once and drains worker-queued
/// stuck Helsing bolts into the 32-slot visual ring.
pub fn on_after_move(ctx: &Context<'_>, callback: QueryCallback) {
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return };
    let raw_world = world.this;
    let Some(scene) = (unsafe { Scene::of_world(raw_world) }) else { return };
    if POOL.with(thread, |p| core::mem::take(&mut p.match_ended)) {
        ASSETS.with(thread, |a| {
            for km in a.models.iter().flatten() {
                // SAFETY: a model this patch keeps, in the world's one scene; nothing happens for one that is not in it.
                unsafe { scene.remove(km.0) };
            }
        });
    }
    if unsafe { raw_world.pvp_match().is_none() } {
        return;
    }
    ensure_assets(thread, callback);

    // Advance active 3D projectiles smoothly every render frame from 0.0 m muzzle exit
    // (stock `bullet::tick` skips `update_tracer` for the first 3.0 m and only steps at 20 Hz).
    let now_ms = clock::milliseconds(thread);
    let mut active_draws: [(usize, [f32; 16]); FLY_TOTAL] = [(0, [0.0; 16]); FLY_TOTAL];
    let mut draw_cnt = 0usize;
    let mut expired: [usize; FLY_TOTAL] = [0; FLY_TOTAL];
    let mut exp_cnt = 0usize;
    POOL.with(thread, |p| {
        let dt = if p.last_frame_ms != 0 {
            (now_ms.wrapping_sub(p.last_frame_ms).min(50)) as f32 * 0.001
        } else {
            0.0
        };
        p.last_frame_ms = now_ms;
        for (idx, slot) in p.fly.iter_mut().enumerate() {
            if !slot.active {
                continue;
            }
            slot.age_s += dt;
            if slot.age_s > 4.0 {
                slot.active = false;
                expired[exp_cnt] = idx;
                exp_cnt += 1;
                continue;
            }
            slot.pos[0] += slot.vel[0] * dt;
            slot.pos[1] += slot.vel[1] * dt - 0.5 * 9.81 * dt * dt;
            slot.pos[2] += slot.vel[2] * dt;
            slot.vel[1] -= 9.81 * dt;
            if too_close_for_ball(raw_world, thread, slot.kind, slot.pos) {
                continue;
            }
            active_draws[draw_cnt] = (idx, matrix_from_dir(slot.pos, slot.vel));
            draw_cnt += 1;
        }
    });
    if draw_cnt > 0 || exp_cnt > 0 {
        ASSETS.with(thread, |a| {
            for &(idx, ref mat) in active_draws.iter().take(draw_cnt) {
                if let Some(km) = a.models[idx] {
                    unsafe {
                        Scene::as_world(km.0);
                        scene.present(km.0, mat);
                    }
                }
            }
            for &idx in expired.iter().take(exp_cnt) {
                if let Some(km) = a.models[idx] {
                    unsafe { scene.remove(km.0) };
                }
            }
        });
    }

    // Drain worker-queued stuck Helsing bolts into 32-slot visual ring (deduplicated by bullet_id).
    let mut batch = [None; 32];
    let batch_len = PENDING_STUCK.with(thread, |q| {
        let n = q.len;
        for (dst, src) in batch.iter_mut().zip(q.items.iter_mut()).take(n) {
            *dst = src.take();
        }
        q.len = 0;
        n
    });
    if batch_len > 0 {
        for item in batch.into_iter().take(batch_len).flatten() {
            // Pull bolt center 10 cm back along flight vector so ~28 cm protrudes cleanly from surface.
            let len = core::f32::math::sqrt(
                item.dir[0] * item.dir[0] + item.dir[1] * item.dir[1] + item.dir[2] * item.dir[2],
            )
            .max(1e-5);
            let embed = [
                item.pos[0] - (item.dir[0] / len) * 0.10,
                item.pos[1] - (item.dir[1] / len) * 0.10,
                item.pos[2] - (item.dir[2] / len) * 0.10,
            ];
            let mat = matrix_from_dir(embed, item.dir);
            let slot_idx = POOL.with(thread, |p| {
                if p.stuck.iter().any(|s| s.active && s.bullet_id == item.bullet_id) {
                    return None;
                }
                let idx = p.stuck_cursor % STUCK_MAX;
                p.stuck_cursor = p.stuck_cursor.wrapping_add(1);
                p.stuck[idx] = StuckBolt { active: true, bullet_id: item.bullet_id };
                Some(idx)
            });
            if let Some(idx) = slot_idx {
                let model_idx = FLY_TOTAL + idx;
                ASSETS.with(thread, |a| {
                    if let Some(km) = a.models[model_idx] {
                        unsafe {
                            Scene::as_world(km.0);
                            scene.present(km.0, &mat);
                        }
                    }
                });
            }
        }
    }
}

/// Match unload (`match_core.unload`): forgets the flying and stuck projectiles. Their models stay in the scene, which
/// outlives the match, until the next frame's [`on_after_move`] takes them out: the in-scene byte is the scene's own, and
/// a model added while it is still in the scene would link the scene's list into a loop.
pub fn on_match_unload(ctx: &Context<'_>) {
    let thread = ctx.thread();
    POOL.with(thread, |p| {
        p.fly = [FlySlot::EMPTY; FLY_TOTAL];
        p.stuck = [StuckBolt::EMPTY; STUCK_MAX];
        p.stuck_cursor = 0;
        p.last_frame_ms = 0;
        p.match_ended = true;
    });
    PENDING_STUCK.with(thread, |q| {
        q.items = [None; 32];
        q.len = 0;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orthonormal_basis_aligns_positive_z_to_velocity() {
        let m = matrix_from_dir([1.0, 2.0, 3.0], [0.0, 0.0, 10.0]);
        assert!((m[12] - 1.0).abs() < 1e-6);
        assert!((m[13] - 2.0).abs() < 1e-6);
        assert!((m[14] - 3.0).abs() < 1e-6);
        // Row 2 (+Z_model) = +fwd = (0, 0, +1), so sharp cone tip at +Z_model leads velocity
        assert!((m[8]).abs() < 1e-5);
        assert!((m[9]).abs() < 1e-5);
        assert!((m[10] - 1.0).abs() < 1e-5);
        // Right-handed determinant == +1
        let det = m[0] * (m[5] * m[10] - m[6] * m[9])
            - m[1] * (m[4] * m[10] - m[6] * m[8])
            + m[2] * (m[4] * m[9] - m[5] * m[8]);
        assert!((det - 1.0).abs() < 1e-5, "det={det}");
        // Vertical shot doesn't produce NaN
        let v = matrix_from_dir([0.0; 3], [0.0, 1.0, 0.0]);
        assert!(v.iter().all(|x| x.is_finite()));
    }
}
