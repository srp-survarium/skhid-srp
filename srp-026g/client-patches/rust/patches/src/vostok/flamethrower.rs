//! Patch 421 native boundary: Flamethrower thermal cone, synchronized `FLM1` fire pools,
//! burning DoT with dual-ray water extinguish, persistent `CharredGround` grass burn-away,
//! `effect_burning.options` 1P/3P presentation, pooled fire particles, and `<= 12` clustered
//! unshadowed dynamic orange point lights.

use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, Ordering};
use ragdoll::math::sin_cos;

use super::carry_runtime::{Scene, Bones, read_bytes, write_bytes};
use super::context::Context;
use super::effect::{self, KeptEffect};
use super::grass_tree::Box6;
use super::hook::Thread;
use super::input::ActionMask;
use super::mechanism;
use super::project::PhysicsId;
use super::resources::{self, Arrived, KeptParticle, QueryCallback, QueryResults, QueryTag, Serial};
use super::roster::Roster;
use super::world::{GameWorld, Player, floats, read};
use super::Lock;
use crate::raw;

pub const MAX_FIRE_POOLS: usize = 24;
pub const MAX_BURNING: usize = 20;
pub const MAX_CHARRED: usize = 32;
const MAX_JET_FX: usize = 24;
const MAX_PILOT_FX: usize = 8;
const MAX_LIGHTS: usize = 12;
const LIGHT_RING: usize = 4;

const FLM1_MAGIC: [u8; 4] = *b"FLM1";
const FLM1_VERSION: u8 = 1;
const STATE_RELOAD: u32 = 4;
const HIT_TYPE_FIRE: u32 = 6;
const BODY_TORSO: &CStr = c"body";
const BULLET_GROUP: u32 = 0x10;
const LEVEL_MASK: u32 = 0x08;
const WATER_MASK: u32 = 0x1000;
const CHARRED_RADIUS: f32 = 1.65;
const CHARRED_RADIUS_SQ: f32 = CHARRED_RADIUS * CHARRED_RADIUS;
const LIGHT_ID_BASE: u32 = (0x7F42u32) << 16;
const FIRE_LIGHT_ARGB: u32 = u32::from_be_bytes([0xFF, 0xFF, 0x88, 0x22]);

const FX_NAPALM_POOL: &CStr = c"weapons/metro/napalm_pool";
const FX_FLAME_JET: &CStr = c"weapons/metro/flamethrower_jet";
const FX_FLAME_PILOT: &CStr = c"weapons/metro/flamethrower_pilot";
const EFFECT_BURNING_NAME: &CStr = c"burning";

/// Exact disassembly-verified 0xF8-byte `vostok::render::light_props` layout
/// (`0x34F820` ctor + `0x14F0B0` `fill_point_light`).
#[derive(Clone, Copy)]
#[repr(C)]
struct LightProps {
    transform: [f32; 16], // +0x00
    range: f32,           // +0x40
    intensity: f32,       // +0x44
    attenuation: f32,     // +0x48
    spot_penumbra: f32,   // +0x4C
    spot_umbra: f32,      // +0x50
    spot_falloff: f32,    // +0x54
    diffuse_factor: f32,  // +0x58
    specular_factor: f32, // +0x5C
    color_argb: u32,      // +0x60
    light_type: u32,      // +0x64 (0 = point)
    lighting_model: u32,  // +0x68 (3 = particle point light)
    _pad6c: [u32; 2],     // +0x6C..+0x74
    cast_shadow: u8,      // +0x74 (0 = UNSHADOWED)
    _pad75: [u8; 3],
    _pad78: [u32; 2],     // +0x78..+0x80
    _pad80: [f32; 2],     // +0x80..+0x88
    _pad88: [u8; 6],      // +0x88..+0x8E
    flag_8e: u8,          // +0x8E = 0
    flag_8f: u8,          // +0x8F = 1
    use_shadow: u8,       // +0x90 (0 = UNSHADOWED)
    _pad91: [u8; 3],
    _pad94: [u32; 5],     // +0x94..+0xA8
    _pad_a8: [u8; 4],     // +0xA8..+0xAC
    scale_ac: f32,        // +0xAC = 1.0
    _pad_b0: [u32; 18],   // +0xB0..+0xF8
}

impl LightProps {
    const ZERO: Self = Self {
        transform: [0.0; 16],
        range: 0.0,
        intensity: 0.0,
        attenuation: 0.0,
        spot_penumbra: 0.0,
        spot_umbra: 0.0,
        spot_falloff: 0.0,
        diffuse_factor: 0.0,
        specular_factor: 0.0,
        color_argb: 0,
        light_type: 0,
        lighting_model: 0,
        _pad6c: [0; 2],
        cast_shadow: 0,
        _pad75: [0; 3],
        _pad78: [0; 2],
        _pad80: [0.0; 2],
        _pad88: [0; 6],
        flag_8e: 0,
        flag_8f: 0,
        use_shadow: 0,
        _pad91: [0; 3],
        _pad94: [0; 5],
        _pad_a8: [0; 4],
        scale_ac: 0.0,
        _pad_b0: [0; 18],
    };

    fn unshadowed_fire(pos: [f32; 3], range: f32, intensity: f32, color_argb: u32) -> Self {
        Self {
            transform: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                pos[0], pos[1], pos[2], 1.0,
            ],
            range,
            intensity,
            attenuation: 2.0,
            spot_penumbra: 0.0,
            spot_umbra: 0.0,
            spot_falloff: 0.0,
            diffuse_factor: 1.0,
            specular_factor: 1.0,
            color_argb,
            light_type: 0,
            lighting_model: 3,
            _pad6c: [0; 2],
            cast_shadow: 0,
            _pad75: [0; 3],
            _pad78: [0; 2],
            _pad80: [0.0; 2],
            _pad88: [0; 6],
            flag_8e: 0,
            flag_8f: 1,
            use_shadow: 0,
            _pad91: [0; 3],
            _pad94: [0; 5],
            _pad_a8: [0; 4],
            scale_ac: 1.0,
            _pad_b0: [0; 18],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirePool {
    pub pos: [f32; 3],
    pub expires_ms: u32,
    pub owner_place: u8,
    pub weapon_slot: u8,
    pub flammable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BurningPlayer {
    pub place: u8,
    pub attacker_place: u8,
    pub weapon_slot: u8,
    pub expires_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharredSpot {
    pub pos: [f32; 3],
}

/// Snapshot of charred circles copied once per grass cull query (lock-free during octree walk).
#[derive(Clone, Copy)]
pub struct CharredSnapshot {
    spots: [CharredSpot; MAX_CHARRED],
    len: usize,
}

impl CharredSnapshot {
    pub const EMPTY: Self = Self { spots: [CharredSpot { pos: [0.0; 3] }; MAX_CHARRED], len: 0 };

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True if a grass patch's bounding box center lies inside any charred ground circle.
    pub fn contains_box(&self, tested: &Box6) -> bool {
        if self.len == 0 {
            return false;
        }
        let cx = (tested[0] + tested[3]) * 0.5;
        let cy = (tested[1] + tested[4]) * 0.5;
        let cz = (tested[2] + tested[5]) * 0.5;
        for spot in &self.spots[..self.len] {
            let dx = cx - spot.pos[0];
            let dy = cy - spot.pos[1];
            let dz = cz - spot.pos[2];
            if dy.abs() <= 1.25 && dx * dx + dz * dz <= CHARRED_RADIUS_SQ {
                return true;
            }
        }
        false
    }
}

struct FlameWorld {
    pools: [Option<FirePool>; MAX_FIRE_POOLS],
    burning: [Option<BurningPlayer>; MAX_BURNING],
    charred: [Option<CharredSpot>; MAX_CHARRED],
    charred_cursor: usize,
    last_pool_dot_bucket: u32,
    last_decal_ms: u32,
    last_now_ms: u32,
}

impl FlameWorld {
    const NEW: Self = Self {
        pools: [None; MAX_FIRE_POOLS],
        burning: [None; MAX_BURNING],
        charred: [None; MAX_CHARRED],
        charred_cursor: 0,
        last_pool_dot_bucket: u32::MAX,
        last_decal_ms: 0,
        last_now_ms: 0,
    };

    fn clear(&mut self) {
        self.pools = [None; MAX_FIRE_POOLS];
        self.burning = [None; MAX_BURNING];
        self.charred = [None; MAX_CHARRED];
        self.charred_cursor = 0;
        self.last_pool_dot_bucket = u32::MAX;
        self.last_decal_ms = 0;
        self.last_now_ms = 0;
        HAS_CHARRED.store(false, Ordering::Relaxed);
    }

    fn ignite(&mut self, place: u8, attacker_place: u8, weapon_slot: u8, expires_ms: u32) {
        if place >= MAX_BURNING as u8 || attacker_place >= MAX_BURNING as u8 {
            return;
        }
        for slot in &mut self.burning {
            if let Some(b) = slot
                && b.place == place
            {
                b.attacker_place = attacker_place;
                b.weapon_slot = weapon_slot;
                if expires_ms > b.expires_ms {
                    b.expires_ms = expires_ms;
                }
                return;
            }
        }
        if let Some(free) = self.burning.iter_mut().find(|s| s.is_none()) {
            *free = Some(BurningPlayer { place, attacker_place, weapon_slot, expires_ms });
        }
    }

    fn extinguish(&mut self, place: u8) {
        for slot in &mut self.burning {
            if slot.is_some_and(|b| b.place == place) {
                *slot = None;
            }
        }
    }

    fn add_pool(&mut self, pool: FirePool) {
        // Merge into an existing pool within 1.2 m to avoid stacking particles on the same tile.
        for slot in self.pools.iter_mut().flatten() {
            let dx = slot.pos[0] - pool.pos[0];
            let dy = slot.pos[1] - pool.pos[1];
            let dz = slot.pos[2] - pool.pos[2];
            if dx * dx + dy * dy + dz * dz <= 1.2 * 1.2 {
                slot.expires_ms = slot.expires_ms.max(pool.expires_ms);
                slot.owner_place = pool.owner_place;
                slot.weapon_slot = pool.weapon_slot;
                slot.flammable |= pool.flammable;
                return;
            }
        }
        if let Some(free) = self.pools.iter_mut().find(|s| s.is_none()) {
            *free = Some(pool);
            return;
        }
        // Evict earliest-expiring pool.
        if let Some(oldest) = self
            .pools
            .iter_mut()
            .min_by_key(|s| s.map_or(0, |p| p.expires_ms))
        {
            *oldest = Some(pool);
        }
    }

    fn add_charred(&mut self, pos: [f32; 3]) {
        for spot in self.charred.iter().flatten() {
            let dx = spot.pos[0] - pos[0];
            let dy = spot.pos[1] - pos[1];
            let dz = spot.pos[2] - pos[2];
            if dx * dx + dy * dy + dz * dz <= 1.0 {
                return;
            }
        }
        let idx = self.charred_cursor % MAX_CHARRED;
        self.charred_cursor = self.charred_cursor.wrapping_add(1);
        self.charred[idx] = Some(CharredSpot { pos });
        HAS_CHARRED.store(true, Ordering::Relaxed);
    }
}

struct FlameAssets {
    asked: bool,
    burning_effect: Option<KeptEffect>,
    pool_fx: [Option<KeptParticle>; MAX_FIRE_POOLS],
    jet_fx: [Option<KeptParticle>; MAX_JET_FX],
    pilot_fx: [Option<KeptParticle>; MAX_PILOT_FX],
    pool_playing: [bool; MAX_FIRE_POOLS],
    jet_playing: [bool; MAX_JET_FX],
    pilot_playing: [bool; MAX_PILOT_FX],
    light_active: [bool; MAX_LIGHTS],
    light_ring: usize,
    // `engine_scene_add_light` queues a raw `const light_props*` pointer to the render thread
    // without copying the 0xF8-byte struct; keep a 4-frame static ring so every queued command
    // reads an immutable, non-dangling address.
    light_props: [[LightProps; MAX_LIGHTS]; LIGHT_RING],
}

impl FlameAssets {
    const NEW: Self = Self {
        asked: false,
        burning_effect: None,
        pool_fx: [None; MAX_FIRE_POOLS],
        jet_fx: [None; MAX_JET_FX],
        pilot_fx: [None; MAX_PILOT_FX],
        pool_playing: [false; MAX_FIRE_POOLS],
        jet_playing: [false; MAX_JET_FX],
        pilot_playing: [false; MAX_PILOT_FX],
        light_active: [false; MAX_LIGHTS],
        light_ring: 0,
        light_props: [[LightProps::ZERO; MAX_LIGHTS]; LIGHT_RING],
    };
}

// SAFETY: `FlameAssets` holds engine resource handles touched exclusively under `ASSETS` on the main game thread.
unsafe impl Send for FlameAssets {}

static WORLD: Lock<FlameWorld> = Lock::new(FlameWorld::NEW);
static ASSETS: Lock<FlameAssets> = Lock::new(FlameAssets::NEW);
static HAS_CHARRED: AtomicBool = AtomicBool::new(false);

/// Fast 1-instruction check for `grass_culling.rs`: avoids locking or copying `CharredSnapshot`
/// when no grass has been charred in the active match.
pub fn has_charred() -> bool {
    HAS_CHARRED.load(Ordering::Relaxed)
}

fn serial_of(k: usize) -> Serial {
    (0..k).fold(Serial::FIRST, |s, _| s.next())
}

/// Snapshot of active charred ground circles for `grass_culling.rs`.
pub fn charred_snapshot(thread: &Thread) -> CharredSnapshot {
    WORLD.with(thread, |w| {
        let mut snap = CharredSnapshot::EMPTY;
        for spot in w.charred.iter().flatten() {
            if snap.len < MAX_CHARRED {
                snap.spots[snap.len] = *spot;
                snap.len += 1;
            }
        }
        snap
    })
}

/// Returns up to 4 nearest active fire pool positions for Patch 423 crackle loop audio.
pub(super) fn nearest_pool_positions(thread: &Thread, raw_world: raw::GameWorld) -> [Option<[f32; 3]>; 4] {
    let ref_pos = GameWorld::of(raw_world, thread)
        .network_client()
        .and_then(|c| c.local_player())
        .map_or([0.0; 3], |p| p.carry_eye().0);
    WORLD.with(thread, |w| {
        let mut scored: [([f32; 3], f32); MAX_FIRE_POOLS] = [([0.0; 3], f32::INFINITY); MAX_FIRE_POOLS];
        let mut count = 0usize;
        for pool in w.pools.iter().flatten() {
            let dx = pool.pos[0] - ref_pos[0];
            let dy = pool.pos[1] - ref_pos[1];
            let dz = pool.pos[2] - ref_pos[2];
            scored[count] = (pool.pos, dx * dx + dy * dy + dz * dz);
            count += 1;
        }
        let mut out = [None; 4];
        let take = count.min(4);
        for i in 0..take {
            let mut best = i;
            for j in (i + 1)..count {
                if scored[j].1 < scored[best].1 {
                    best = j;
                }
            }
            scored.swap(i, best);
            out[i] = Some(scored[i].0);
        }
        out
    })
}

/// Pure-math cone range from pneumatic pressure (`4.5 m .. 11.5 m`).
pub fn cone_range(pressure: u8) -> f32 {
    4.5 + 7.0 * (f32::from(pressure) / 255.0)
}

/// Deterministic 9-ray cone directions around unit forward `fwd` (`11°` max half-angle).
pub fn cone_rays(fwd: [f32; 3]) -> [[f32; 3]; 9] {
    let flen = core::f32::math::sqrt(fwd[0] * fwd[0] + fwd[1] * fwd[1] + fwd[2] * fwd[2]).max(1e-6);
    let f = [fwd[0] / flen, fwd[1] / flen, fwd[2] / flen];
    let up_ref = if f[1].abs() > 0.98 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let rx = up_ref[1] * f[2] - up_ref[2] * f[1];
    let ry = up_ref[2] * f[0] - up_ref[0] * f[2];
    let rz = up_ref[0] * f[1] - up_ref[1] * f[0];
    let rlen = core::f32::math::sqrt(rx * rx + ry * ry + rz * rz).max(1e-6);
    let right = [rx / rlen, ry / rlen, rz / rlen];
    let up = [
        f[1] * right[2] - f[2] * right[1],
        f[2] * right[0] - f[0] * right[2],
        f[0] * right[1] - f[1] * right[0],
    ];
    // 1 center ray + 4 inner ring (~5.5 deg, tan ~0.096) + 4 outer ring (~11 deg, tan ~0.194)
    const OFFSETS: [(f32, f32); 9] = [
        (0.0, 0.0),
        (0.096, 0.0),
        (-0.096, 0.0),
        (0.0, 0.096),
        (0.0, -0.096),
        (0.137, 0.137),
        (-0.137, 0.137),
        (0.137, -0.137),
        (-0.137, -0.137),
    ];
    let mut out = [[0.0f32; 3]; 9];
    for (i, &(ox, oy)) in OFFSETS.iter().enumerate() {
        let vx = f[0] + right[0] * ox + up[0] * oy;
        let vy = f[1] + right[1] * ox + up[1] * oy;
        let vz = f[2] + right[2] * ox + up[2] * oy;
        let vlen = core::f32::math::sqrt(vx * vx + vy * vy + vz * vz).max(1e-6);
        out[i] = [vx / vlen, vy / vlen, vz / vlen];
    }
    out
}

/// Dual-ray deterministic water check with underground-water guard (`water_y > ground_y - 0.05`).
unsafe fn is_submerged(physics: raw::BulletPhysicsWorld, pos: [f32; 3]) -> bool {
    let start = [pos[0], pos[1] + 1.5, pos[2]];
    let down = [0.0f32, -1.0, 0.0];
    let mut water_res = raw::RayResultStorage::zeroed();
    let mut ground_res = raw::RayResultStorage::zeroed();
    unsafe {
        raw::engine_ray_test(
            Some(physics),
            Some(water_res.handle()),
            start.as_ptr(),
            down.as_ptr(),
            3.0,
            BULLET_GROUP,
            WATER_MASK,
            core::ptr::null(),
            1,
        );
        if water_res.handle().object().is_none() {
            return false;
        }
        let water_y = floats::<3>(water_res.handle().point())[1];
        raw::engine_ray_test(
            Some(physics),
            Some(ground_res.handle()),
            start.as_ptr(),
            down.as_ptr(),
            3.0,
            BULLET_GROUP,
            LEVEL_MASK,
            core::ptr::null(),
            1,
        );
        let ground_y = if ground_res.handle().object().is_some() {
            floats::<3>(ground_res.handle().point())[1]
        } else {
            pos[1]
        };
        water_y > ground_y - 0.05
    }
}

#[repr(C)]
struct FlameInflictor {
    vtable: u32,
    id: u32,
    instigator: u32,
    item: u32,
    position: [f32; 3],
}

/// Applies a fire hit (`HitType::Fire = 6`) via native `engine_player_hit`.
/// When `item` is `Some`, constructs a valid `hit_inflictor` using `sponge_inflictor_vtable_handle`
/// (`is_bullet = 0`, `is_grenade = 0`, `position = &self.position`, `id = u32::MAX`) so direct
/// Flamethrower kills show `CombatLogWeapon114` without dereferencing a null inflictor at `0x2D9CD5`.
unsafe fn deal_fire_hit(
    victim: raw::Player,
    now_ms: u32,
    attacker: Option<raw::Player>,
    damage: f32,
    origin: [f32; 3],
    item: Option<raw::Item>,
) {
    if damage <= 0.0 || !damage.is_finite() {
        return;
    }
    // SAFETY: live player & optional attacker/item on simulation thread.
    unsafe {
        let mut part = raw::HitPartStorage::zeroed();
        part.handle().set_name(BODY_TORSO.as_ptr().cast_mut().cast());
        let owner = attacker.map(|a| a.owner());
        let inflictor = FlameInflictor {
            vtable: super::sponge_inflictor_vtable_handle().address(),
            id: u32::MAX,
            instigator: attacker.map_or(0, |a| a.game_object().address()),
            item: item.map_or(0, |i| i.address()),
            position: origin,
        };
        let inflictor_ptr = if item.is_some() {
            (&raw const inflictor).cast::<core::ffi::c_void>()
        } else {
            core::ptr::null()
        };
        raw::engine_player_hit(
            Some(victim.hit_receiver()),
            now_ms,
            owner,
            Some(part.handle()),
            HIT_TYPE_FIRE,
            damage,
            0.0,
            inflictor_ptr,
            item,
        );
    }
}

unsafe fn find_player_by_place(
    thread: &Thread,
    core: Option<raw::CoreWorld>,
    place: u8,
) -> Option<raw::Player> {
    Roster::of(thread, core)
        .iter()
        .find_map(|peer| {
            let p = peer.get();
            (unsafe { read(p.place()) } == place).then_some(p)
        })
}

/// `flame.instant_fire` (`0x2E2480 -> skip_emit@0x2E2533`): replaces `emit_bullet` for
/// Flamethrower with a deterministic 9-ray pressure-scaled thermal cone.
pub fn on_instant_fire(ctx: &Context<'_>) -> bool {
    use raw::site::flame_instant_fire as site;
    unsafe {
        let (Some(weapon), Some(frame)) = (site::weapon(ctx), site::frame(ctx)) else { return false };
        let Some(snap) = mechanism::snapshot(ctx.thread(), weapon.address()) else { return false };
        if !snap.spec.is_flamethrower {
            return false;
        }
        let now_ms = frame.params().map_or_else(|| read(weapon.last_tick()), |p| read(p.time()));
        WORLD.with(ctx.thread(), |w| w.last_now_ms = now_ms);
        let Some(shooter) = weapon.user() else { return true };
        let shooter_place = read(shooter.place());
        let shooter_team = shooter.profile().map(|p| read(p.team()));
        let shooter_player = Player { this: shooter, thread: ctx.thread() };
        let (eye, fwd) = shooter_player.carry_eye();
        let Some(mgr) = weapon.bullet_manager() else { return true };
        let Some(physics) = mgr.physics() else { return true };
        let physics_id = PhysicsId::of(physics);
        let range = cone_range(snap.state.pressure);
        let rays = cone_rays(fwd);
        let core = shooter.world_core();
        let item = weapon.item();
        let weapon_slot = shooter
            .inventory()
            .and_then(|inv| {
                (inv.slots().at(10).item() == Some(item)).then_some(1u8)
            })
            .unwrap_or(0u8);

        let mut hit_victims = [false; MAX_BURNING];
        let dmg_scale = 0.65 + 0.50 * (f32::from(snap.state.pressure) / 255.0);
        let direct_dmg = 14.0 * dmg_scale;

        for (ray_idx, ray_dir) in rays.iter().enumerate() {
            let mut res = raw::RayResultStorage::zeroed();
            raw::engine_ray_test(
                Some(physics),
                Some(res.handle()),
                eye.as_ptr(),
                ray_dir.as_ptr(),
                range,
                BULLET_GROUP,
                LEVEL_MASK,
                core::ptr::null(),
                1,
            );
            let hit_obj = res.handle().object();
            let hit_pt = hit_obj.map(|_| floats::<3>(res.handle().point()));
            let max_dist = hit_obj.map_or(range, |_| read(res.handle().fraction()) * range);

            // Forward to breakable lamps / School bells.
            crate::lamps::hit_flame_ray(ctx.thread(), physics_id, eye, *ray_dir, max_dist, hit_pt);

            // Capsule proximity check against active enemy players within occluded ray length.
            for peer in Roster::of(ctx.thread(), core).iter() {
                let p = peer.get();
                let place = read(p.place());
                if place == shooter_place || usize::from(place) >= MAX_BURNING || read(p.alive()) == 0 {
                    continue;
                }
                if hit_victims[usize::from(place)] {
                    continue;
                }
                if shooter_team.is_some() && p.profile().map(|pr| read(pr.team())) == shooter_team {
                    continue;
                }
                let feet: [f32; 3] = floats(p.feet());
                let chest = [feet[0], feet[1] + 1.0, feet[2]];
                let rel = [chest[0] - eye[0], chest[1] - eye[1], chest[2] - eye[2]];
                let proj = rel[0] * ray_dir[0] + rel[1] * ray_dir[1] + rel[2] * ray_dir[2];
                if proj < 0.0 || proj > max_dist {
                    continue;
                }
                let px = rel[0] - ray_dir[0] * proj;
                let py = rel[1] - ray_dir[1] * proj;
                let pz = rel[2] - ray_dir[2] * proj;
                let perp_sq = px * px + py * py + pz * pz;
                if perp_sq <= 0.45 * 0.45 {
                    hit_victims[usize::from(place)] = true;
                    deal_fire_hit(p, now_ms, Some(shooter), direct_dmg, eye, Some(item));
                    WORLD.with(ctx.thread(), |w| w.ignite(place, shooter_place, weapon_slot, now_ms.saturating_add(3000)));
                }
            }

            // Spawn ground fire pool & charred grass spot on floor hits (center + cardinal rays).
            if ray_idx < 5 && let Some(pt) = hit_pt {
                let normal: [f32; 3] = floats(res.handle().normal());
                if normal[1] >= 0.45 && !is_submerged(physics, pt) {
                    // Flammable surfaces (wood/grass/foliage/fabric): check upward ground normal;
                    // boost duration from 5000 ms to 7000 ms on natural flat ground/wood.
                    let flammable = normal[1] >= 0.85;
                    let dur_ms = if flammable { 7000 } else { 5000 };
                    let pool = FirePool {
                        pos: pt,
                        expires_ms: now_ms.saturating_add(dur_ms),
                        owner_place: shooter_place,
                        weapon_slot,
                        flammable,
                    };
                    let want_decal = WORLD.with(ctx.thread(), |w| {
                        w.add_pool(pool);
                        w.add_charred(pt);
                        if now_ms.wrapping_sub(w.last_decal_ms) >= 250 {
                            w.last_decal_ms = now_ms;
                            true
                        } else {
                            false
                        }
                    });
                    if want_decal && let Some(materials) = mgr.materials() {
                        // Queue a subtle scorch mark using material pair (0 x 0) stop decal slot if present.
                        if let Some(pair) = raw::engine_material_pair(Some(materials), 0, 0) {
                            let decal_slot = (pair.address() + 0x14) as *const core::ffi::c_void;
                            if *(decal_slot as *const u32) != 0 {
                                raw::engine_bullet_add_decal(
                                    Some(mgr),
                                    decal_slot,
                                    0.75,
                                    0.75,
                                    pt.as_ptr(),
                                    ray_dir.as_ptr(),
                                    normal.as_ptr(),
                                    core::ptr::null(),
                                    0,
                                );
                            }
                        }
                    }
                }
            }
        }
        true
    }
}

/// `carry.tick` (`0x2DAAC1`, `order = 1`): ticks player burning DoT (250 ms grid),
/// extinguishes in water or on death, and starts `effect_burning.options` presentation.
pub fn on_player_tick(ctx: &Context<'_>) {
    unsafe {
        let Some(p) = raw::site::carry_tick::player(ctx) else { return };
        let place = read(p.place());
        let alive = read(p.alive()) != 0;
        let now_ms = read(p.time());
        let burn = WORLD.with(ctx.thread(), |w| {
            w.burning.iter().flatten().find(|b| b.place == place).copied()
        });
        let Some(b) = burn else { return };

        let feet: [f32; 3] = floats(p.feet());
        let in_water = p
            .world_core()
            .and_then(|_| p.game_world())
            .and_then(|gw| GameWorld::of(gw, ctx.thread()).physics_world())
            .is_some_and(|pw| is_submerged(pw.raw(), feet));

        if !alive || now_ms >= b.expires_ms || in_water {
            WORLD.with(ctx.thread(), |w| w.extinguish(place));
            return;
        }

        // Apply 250 ms burn DoT deterministically on simulation tick boundary.
        if now_ms % 250 == 0 {
            let attacker = find_player_by_place(ctx.thread(), p.world_core(), b.attacker_place);
            deal_fire_hit(p, now_ms, attacker, 4.5, feet, None);
        }

        // Ensure 1P/3P `effect_burning` game effect is playing on burning player.
        let kept = ASSETS.with(ctx.thread(), |a| a.burning_effect);
        if let Some(effect) = kept {
            let player = Player { this: p, thread: ctx.thread() };
            if !player.plays_effect(effect) {
                player.hold_effect(effect);
            }
        }
    }
}

/// `flame.manager_tick` (`0x322739`): expires `FirePool`s and applies 250 ms AoE + ignition.
pub fn on_manager_tick(ctx: &Context<'_>) {
    use raw::site::flame_manager_tick as site;
    unsafe {
        let (Some(mgr), Some(frame)) = (site::manager(ctx), site::frame(ctx)) else { return };
        let now_ms = read(frame.now());
        let bucket = now_ms / 250;
        let do_aoe = WORLD.with(ctx.thread(), |w| {
            w.last_now_ms = now_ms;
            for slot in &mut w.pools {
                if slot.is_some_and(|p| now_ms >= p.expires_ms) {
                    *slot = None;
                }
            }
            if w.last_pool_dot_bucket != bucket {
                w.last_pool_dot_bucket = bucket;
                true
            } else {
                false
            }
        });
        if !do_aoe {
            return;
        }
        let Some(engine) = mgr.engine() else { return };
        let raw_world = engine.world_offset();
        let Some(core) = raw_world.pvp_match().map(|m| m.core()) else { return };
        let pools_copy = WORLD.with(ctx.thread(), |w| w.pools);
        if pools_copy.iter().all(Option::is_none) {
            return;
        }
        for peer in Roster::of(ctx.thread(), Some(core)).iter() {
            let p = peer.get();
            if read(p.alive()) == 0 {
                continue;
            }
            let place = read(p.place());
            let feet: [f32; 3] = floats(p.feet());
            for pool in pools_copy.iter().flatten() {
                let rad = if pool.flammable { 1.65 } else { 1.25 };
                let dx = feet[0] - pool.pos[0];
                let dy = feet[1] - pool.pos[1];
                let dz = feet[2] - pool.pos[2];
                if dy.abs() <= 1.35 && dx * dx + dz * dz <= rad * rad {
                    let attacker = find_player_by_place(ctx.thread(), Some(core), pool.owner_place);
                    deal_fire_hit(p, now_ms, attacker, 5.5, pool.pos, None);
                    WORLD.with(ctx.thread(), |w| w.ignite(place, pool.owner_place, pool.weapon_slot, now_ms.saturating_add(2500)));
                    break;
                }
            }
        }
    }
}

/// `bullet_history.saved` (`order = 2`): appends `FLM1` binary tail matching `srp-validate`'s
/// exact `FlameHistory` / `FirePoolWire` / `BurningPlayerWire` / `CharredGroundWire` wire layout.
pub fn on_history_saved(ctx: &Context<'_>) {
    use raw::site::bullet_history_saved as site;
    unsafe {
        let Some(writer) = site::frame(ctx).and_then(|f| f.writer()) else { return };
        let (now_ms, pools, burning, charred) = WORLD.with(ctx.thread(), |w| {
            (w.last_now_ms, w.pools, w.burning, w.charred)
        });
        // Collect strictly valid pools matching `FirePoolWire::read` bounds.
        let mut valid_pools: [Option<FirePool>; MAX_FIRE_POOLS] = [None; MAX_FIRE_POOLS];
        let mut p_cnt = 0usize;
        for p in pools.iter().flatten() {
            let rem = p.expires_ms.saturating_sub(now_ms);
            if p.owner_place < MAX_BURNING as u8
                && rem > 0
                && rem <= 15_000
                && p.pos.iter().all(|v| v.is_finite() && v.abs() <= 4096.0)
            {
                valid_pools[p_cnt] = Some(*p);
                p_cnt += 1;
            }
        }
        // Collect strictly valid burning players indexed by `place` bit in `burning_mask`.
        let mut by_place: [Option<BurningPlayer>; MAX_BURNING] = [None; MAX_BURNING];
        let mut burning_mask = 0u32;
        for b in burning.iter().flatten() {
            let rem = b.expires_ms.saturating_sub(now_ms);
            if usize::from(b.place) < MAX_BURNING
                && usize::from(b.attacker_place) < MAX_BURNING
                && rem > 0
            {
                by_place[usize::from(b.place)] = Some(*b);
                burning_mask |= 1u32 << b.place;
            }
        }
        // Collect strictly valid charred ground spots matching `CharredGroundWire::read` bounds.
        let mut valid_charred: [Option<CharredSpot>; MAX_CHARRED] = [None; MAX_CHARRED];
        let mut c_cnt = 0usize;
        for c in charred.iter().flatten() {
            if c.pos.iter().all(|v| v.is_finite() && v.abs() <= 4096.0) {
                valid_charred[c_cnt] = Some(*c);
                c_cnt += 1;
            }
        }
        if p_cnt == 0 && burning_mask == 0 && c_cnt == 0 {
            return;
        }
        // Header (12 bytes): "FLM1" + [version=1, pool_count, charred_count, prop_words=0] + burning_mask
        write_bytes(writer, &FLM1_MAGIC);
        write_bytes(writer, &[FLM1_VERSION, p_cnt as u8, c_cnt as u8, 0u8]);
        write_bytes(writer, &burning_mask.to_le_bytes());

        // `FirePoolWire` (20 bytes each)
        for p in valid_pools[..p_cnt].iter().flatten() {
            let radius_dm: u8 = if p.flammable { 16 } else { 12 };
            let owner_flags: u8 = (p.owner_place & 0x1F)
                | (if p.weapon_slot != 0 { 0x20 } else { 0 })
                | (if p.flammable { 0x40 } else { 0 });
            write_bytes(writer, &p.pos[0].to_le_bytes());
            write_bytes(writer, &p.pos[1].to_le_bytes());
            write_bytes(writer, &p.pos[2].to_le_bytes());
            write_bytes(writer, &[0u8, 0u8, radius_dm, owner_flags]);
            write_bytes(writer, &p.expires_ms.to_le_bytes());
        }

        // `BurningPlayerWire` (8 bytes each, in ascending `place` bit order)
        let next_tick_dt_ms = (250 - (now_ms % 250)) as u16;
        for slot in &by_place {
            if let Some(b) = *slot {
                let rem_burn_ms = b.expires_ms.saturating_sub(now_ms).clamp(1, 6_000) as u16;
                let wslot: u8 = if b.weapon_slot != 0 { 10 } else { 7 };
                write_bytes(writer, &rem_burn_ms.to_le_bytes());
                write_bytes(writer, &next_tick_dt_ms.to_le_bytes());
                write_bytes(writer, &[b.attacker_place, wslot, 0u8, 0u8]);
            }
        }

        // `CharredGroundWire` (12 bytes each)
        for c in valid_charred[..c_cnt].iter().flatten() {
            let y_cm = (c.pos[1] * 100.0).clamp(-32767.0, 32767.0) as i16;
            write_bytes(writer, &c.pos[0].to_le_bytes());
            write_bytes(writer, &c.pos[2].to_le_bytes());
            write_bytes(writer, &y_cm.to_le_bytes());
            write_bytes(writer, &[16u8, 0u8]);
        }
    }
}

/// `bullet_history.loaded` (`order = 2`): restores `FLM1` state (or clears if absent).
pub fn on_history_loaded(ctx: &Context<'_>) {
    use raw::site::bullet_history_loaded as site;
    unsafe {
        let Some(reader) = site::reader(ctx) else { return };
        // Peek 4 bytes without advancing if not `FLM1`.
        let begin = reader.begin() as usize;
        let cursor = reader.cursor() as usize;
        let size = read(reader.size()) as usize;
        if cursor < begin || cursor.saturating_add(12) > begin.saturating_add(size) {
            WORLD.with(ctx.thread(), FlameWorld::clear);
            return;
        }
        let magic = (cursor as *const [u8; 4]).read_unaligned();
        if magic != FLM1_MAGIC {
            WORLD.with(ctx.thread(), FlameWorld::clear);
            return;
        }
        let _ = read_bytes::<4>(reader);
        let Some([ver, p_cnt, c_cnt, prop_words]) = read_bytes::<4>(reader) else { return };
        let Some(mask_bytes) = read_bytes::<4>(reader) else { return };
        let burning_mask = u32::from_le_bytes(mask_bytes);
        if ver != FLM1_VERSION
            || usize::from(p_cnt) > MAX_FIRE_POOLS
            || usize::from(c_cnt) > MAX_CHARRED
            || usize::from(prop_words) > 8
        {
            return;
        }
        let now_ms = WORLD.with(ctx.thread(), |w| w.last_now_ms);
        let mut next = FlameWorld::NEW;
        next.last_now_ms = now_ms;
        for i in 0..usize::from(p_cnt) {
            let Some(raw_p) = read_bytes::<20>(reader) else { return };
            let x = f32::from_le_bytes([raw_p[0], raw_p[1], raw_p[2], raw_p[3]]);
            let y = f32::from_le_bytes([raw_p[4], raw_p[5], raw_p[6], raw_p[7]]);
            let z = f32::from_le_bytes([raw_p[8], raw_p[9], raw_p[10], raw_p[11]]);
            let owner_flags = raw_p[15];
            let expires_ms = u32::from_le_bytes([raw_p[16], raw_p[17], raw_p[18], raw_p[19]]);
            next.pools[i] = Some(FirePool {
                pos: [x, y, z],
                expires_ms,
                owner_place: owner_flags & 0x1F,
                weapon_slot: u8::from((owner_flags & 0x20) != 0),
                flammable: (owner_flags & 0x40) != 0,
            });
        }
        let mut b_idx = 0usize;
        for place in 0..MAX_BURNING {
            if (burning_mask >> place) & 1 == 0 {
                continue;
            }
            let Some(raw_b) = read_bytes::<8>(reader) else { return };
            let rem_burn_ms = u16::from_le_bytes([raw_b[0], raw_b[1]]);
            let attacker_place = raw_b[4];
            let weapon_slot = u8::from(raw_b[5] == 10);
            if b_idx < MAX_BURNING {
                next.burning[b_idx] = Some(BurningPlayer {
                    place: place as u8,
                    attacker_place,
                    weapon_slot,
                    expires_ms: now_ms.saturating_add(u32::from(rem_burn_ms)),
                });
                b_idx += 1;
            }
        }
        for i in 0..usize::from(c_cnt) {
            let Some(raw_c) = read_bytes::<12>(reader) else { return };
            let x = f32::from_le_bytes([raw_c[0], raw_c[1], raw_c[2], raw_c[3]]);
            let z = f32::from_le_bytes([raw_c[4], raw_c[5], raw_c[6], raw_c[7]]);
            let y_cm = i16::from_le_bytes([raw_c[8], raw_c[9]]);
            next.charred[i] = Some(CharredSpot { pos: [x, f32::from(y_cm) * 0.01, z] });
        }
        for _ in 0..usize::from(prop_words) {
            let _ = read_bytes::<4>(reader);
        }
        next.charred_cursor = usize::from(c_cnt);
        HAS_CHARRED.store(c_cnt > 0, Ordering::Relaxed);
        WORLD.with(ctx.thread(), |w| *w = next);
    }
}

pub fn on_effect_capacity(ctx: &mut Context<'_>) {
    effect::effect_capacity(ctx, EFFECT_BURNING_NAME, 20);
}

pub fn on_effect_clock(ctx: &mut Context<'_>) -> bool {
    let kept = ASSETS.with(ctx.thread(), |a| a.burning_effect);
    let Some(effect) = kept else { return false };
    let burning_mask: u32 = WORLD.with(ctx.thread(), |w| {
        let mut mask = 0u32;
        for b in w.burning.iter().flatten() {
            if usize::from(b.place) < MAX_BURNING {
                mask |= 1u32 << b.place;
            }
        }
        mask
    });
    effect::kept_clock(ctx, &[effect], |_, player| {
        let place = player.place();
        usize::from(place) < MAX_BURNING && ((burning_mask >> place) & 1 != 0)
    })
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
        resources::query_effects(thread, &[EFFECT_BURNING_NAME], callback);
        let mut idx = 0usize;
        for _ in 0..MAX_FIRE_POOLS {
            resources::query_particle(thread, FX_NAPALM_POOL, serial_of(idx), callback);
            idx += 1;
        }
        for _ in 0..MAX_JET_FX {
            resources::query_particle(thread, FX_FLAME_JET, serial_of(idx), callback);
            idx += 1;
        }
        for _ in 0..MAX_PILOT_FX {
            resources::query_particle(thread, FX_FLAME_PILOT, serial_of(idx), callback);
            idx += 1;
        }
    }
}

pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    match results.arrived(tag) {
        Arrived::Effects(fx) => {
            ASSETS.with(results.thread(), |a| a.burning_effect = fx.get(0));
        }
        Arrived::Particle(serial, p) => {
            let total = MAX_FIRE_POOLS + MAX_JET_FX + MAX_PILOT_FX;
            if let Some(idx) = (0..total).find(|&k| serial_of(k) == serial) {
                ASSETS.with(results.thread(), |a| {
                    if idx < MAX_FIRE_POOLS {
                        a.pool_fx[idx] = p;
                    } else if idx < MAX_FIRE_POOLS + MAX_JET_FX {
                        a.jet_fx[idx - MAX_FIRE_POOLS] = p;
                    } else {
                        a.pilot_fx[idx - MAX_FIRE_POOLS - MAX_JET_FX] = p;
                    }
                });
            }
        }
        _ => {}
    }
}

/// `game_world.after_move` (`order = 14`): updates pooled fire particles and `<= 12`
/// clustered unshadowed dynamic orange point lights.
pub fn on_after_move(ctx: &Context<'_>, callback: QueryCallback) {
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return };
    let raw_world = world.this;
    let Some(scene) = (unsafe { Scene::of_world(raw_world) }) else { return };
    let Some(pvp) = (unsafe { raw_world.pvp_match() }) else { return };
    ensure_assets(thread, callback);
    let pools = WORLD.with(thread, |w| w.pools);

    // Collect active Flamethrower muzzles (pilot + firing jet).
    let mut pilot_mats = [[0.0f32; 16]; MAX_PILOT_FX];
    let mut pilot_cnt = 0usize;
    let mut jet_mats = [[0.0f32; 16]; MAX_JET_FX];
    let mut jet_cnt = 0usize;
    let now_ms: u32;

    let local_place = world.network_client().and_then(|c| c.local_place());
    let physics = world.physics_world().map(|pw| pw.raw());
    unsafe {
        let core = pvp.core();
        now_ms = read(core.time());
        for peer in Roster::of(thread, Some(core)).iter() {
            let p = peer.get();
            if read(p.alive()) == 0 {
                continue;
            }
            let Some(held) = p.held_item() else { continue };
            let vt = read(held.vtable());
            if vt != raw::image::WEAPON_VTABLE && vt != raw::image::WEAPON_CORE_VTABLE {
                continue;
            }
            let w = held.weapon();
            let Some(snap) = mechanism::snapshot(thread, w.address()) else { continue };
            if !snap.spec.is_flamethrower {
                continue;
            }
            let w_loaded = read(w.loaded());
            let w_state_id = w.state().map_or(0, |s| read(s.id()));
            let in_reload = w_state_id == STATE_RELOAD;
            let shooter = Player { this: p, thread };
            let (eye, fwd) = shooter.carry_eye();
            let valid_eye = eye.iter().all(|v| v.is_finite()) && fwd.iter().all(|v| v.is_finite());
            let (right, up) = if valid_eye {
                // World +Y up, +Z forward (left-handed): right = world_up x fwd = (+fwd.z, 0, -fwd.x),
                // up = fwd x right (always +Y upward!), det([right; up; fwd]) = +1.
                let rx = fwd[2];
                let rz = -fwd[0];
                let rlen = core::f32::math::sqrt(rx * rx + rz * rz);
                if rlen > 1e-4 {
                    let r = [rx / rlen, 0.0, rz / rlen];
                    let u = [
                        fwd[1] * r[2] - fwd[2] * r[1],
                        fwd[2] * r[0] - fwd[0] * r[2],
                        fwd[0] * r[1] - fwd[1] * r[0],
                    ];
                    (r, u)
                } else {
                    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
                }
            } else {
                ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
            };

            let is_local = local_place == Some(read(p.place()));
            if !in_reload && pilot_cnt < MAX_PILOT_FX {
                if !is_local {
                    let muzzle: [f32; 16] = floats(w.muzzle());
                    if muzzle.iter().all(|v| v.is_finite()) {
                        pilot_mats[pilot_cnt] = muzzle;
                        pilot_cnt += 1;
                    }
                } else if valid_eye {
                    // Visible 1P nozzle pilot flame anchored cleanly at the right-side nozzle tip.
                    let px = eye[0] + fwd[0] * 0.68 + right[0] * 0.16 - up[0] * 0.12;
                    let py = eye[1] + fwd[1] * 0.68 + right[1] * 0.16 - up[1] * 0.12;
                    let pz = eye[2] + fwd[2] * 0.68 + right[2] * 0.16 - up[2] * 0.12;
                    pilot_mats[pilot_cnt] = [
                        right[0], right[1], right[2], 0.0,
                        up[0], up[1], up[2], 0.0,
                        fwd[0], fwd[1], fwd[2], 0.0,
                        px, py, pz, 1.0,
                    ];
                    pilot_cnt += 1;
                }
            }

            let fire_held = ActionMask::from_bits(read(p.actions())).intersection(ActionMask::FIRE)
                != ActionMask::NONE;
            if fire_held && snap.state.pressure >= 8 && w_loaded > 0 && !in_reload && valid_eye {
                let max_r = cone_range(snap.state.pressure);
                // Raycast center line against level geometry so the flame stream stops at walls/fences!
                let vis_max = if let Some(pw) = physics {
                    let mut res = raw::RayResultStorage::zeroed();
                    raw::engine_ray_test(
                        Some(pw),
                        Some(res.handle()),
                        eye.as_ptr(),
                        fwd.as_ptr(),
                        max_r,
                        BULLET_GROUP,
                        LEVEL_MASK,
                        core::ptr::null(),
                        1,
                    );
                    if res.handle().object().is_some() {
                        (read(res.handle().fraction()) * max_r).max(0.45).min(max_r)
                    } else {
                        max_r
                    }
                } else {
                    max_r
                };
                // Dense 10-node continuous flame jet starting right at the nozzle (0.45 m) out to
                // `vis_max`, converging smoothly from the lower-right nozzle into the aim axis.
                let span = (vis_max - 0.45).max(0.0);
                for step in 0..10usize {
                    if jet_cnt >= MAX_JET_FX {
                        break;
                    }
                    let u = step as f32 / 9.0;
                    let dist = 0.45 + span * u;
                    if dist > vis_max + 0.05 {
                        break;
                    }
                    let sway_right = 0.16 * (1.0 - u).max(0.0);
                    let sway_down = -0.12 * (1.0 - u * 0.85).max(0.0);
                    let px = eye[0] + fwd[0] * dist + right[0] * sway_right + up[0] * sway_down;
                    let py = eye[1] + fwd[1] * dist + right[1] * sway_right + up[1] * sway_down;
                    let pz = eye[2] + fwd[2] * dist + right[2] * sway_right + up[2] * sway_down;
                    jet_mats[jet_cnt] = [
                        right[0], right[1], right[2], 0.0,
                        up[0], up[1], up[2], 0.0,
                        fwd[0], fwd[1], fwd[2], 0.0,
                        px, py, pz, 1.0,
                    ];
                    jet_cnt += 1;
                }
            }
        }
    }

    // Build up to 12 clustered unshadowed fire point lights (merging sources within 3.0 m).
    let mut clusters: [([f32; 3], f32); MAX_LIGHTS] = [([0.0; 3], 0.0); MAX_LIGHTS];
    let mut cluster_cnt = 0usize;
    let mut push_light = |pos: [f32; 3], base_range: f32| {
        for c in &mut clusters[..cluster_cnt] {
            let dx = c.0[0] - pos[0];
            let dy = c.0[1] - pos[1];
            let dz = c.0[2] - pos[2];
            if dx * dx + dy * dy + dz * dz <= 3.0 * 3.0 {
                c.1 = c.1.max(base_range);
                return;
            }
        }
        if cluster_cnt < MAX_LIGHTS {
            clusters[cluster_cnt] = ([pos[0], pos[1] + 0.45, pos[2]], base_range);
            cluster_cnt += 1;
        }
    };
    for m in &jet_mats[..jet_cnt] {
        push_light([m[12], m[13], m[14]], 7.5);
    }
    for pool in pools.iter().flatten() {
        push_light(pool.pos, if pool.flammable { 6.5 } else { 5.5 });
    }

    ASSETS.with(thread, |a| {
        // 1. Napalm ground pool particles
        for (i, pool_opt) in pools.iter().enumerate() {
            if let Some(pool) = *pool_opt
                && let Some(kp) = a.pool_fx[i]
            {
                let mat = [
                    1.0, 0.0, 0.0, 0.0,
                    0.0, 1.0, 0.0, 0.0,
                    0.0, 0.0, 1.0, 0.0,
                    pool.pos[0], pool.pos[1] + 0.04, pool.pos[2], 1.0,
                ];
                unsafe {
                    if !a.pool_playing[i] {
                        scene.play_particle(kp.0, &mat, Bones::NONE);
                        a.pool_playing[i] = true;
                    } else {
                        scene.move_particle(kp.0, &mat);
                    }
                }
            } else if a.pool_playing[i] {
                if let Some(kp) = a.pool_fx[i] {
                    unsafe { scene.stop_particle(kp.0) };
                }
                a.pool_playing[i] = false;
            }
        }
        // 2. Flamethrower jet particles
        for (i, mat) in jet_mats.iter().enumerate() {
            if i < jet_cnt && let Some(kp) = a.jet_fx[i] {
                unsafe {
                    if !a.jet_playing[i] {
                        scene.play_particle(kp.0, mat, Bones::NONE);
                        a.jet_playing[i] = true;
                    } else {
                        scene.move_particle(kp.0, mat);
                    }
                }
            } else if a.jet_playing[i] {
                if let Some(kp) = a.jet_fx[i] {
                    unsafe { scene.stop_particle(kp.0) };
                }
                a.jet_playing[i] = false;
            }
        }
        // 3. Flamethrower pilot flame particles
        for (i, mat) in pilot_mats.iter().enumerate() {
            if i < pilot_cnt && let Some(kp) = a.pilot_fx[i] {
                unsafe {
                    if !a.pilot_playing[i] {
                        scene.play_particle(kp.0, mat, Bones::NONE);
                        a.pilot_playing[i] = true;
                    } else {
                        scene.move_particle(kp.0, mat);
                    }
                }
            } else if a.pilot_playing[i] {
                if let Some(kp) = a.pilot_fx[i] {
                    unsafe { scene.stop_particle(kp.0) };
                }
                a.pilot_playing[i] = false;
            }
        }
        // 4. Up to 12 clustered unshadowed flickering fire point lights
        let t = (now_ms as f32) * 0.013;
        let ring = a.light_ring;
        a.light_ring = (ring + 1) % LIGHT_RING;
        for (i, &(pos, range)) in clusters.iter().enumerate() {
            let light_id = LIGHT_ID_BASE + i as u32;
            if i < cluster_cnt {
                if a.light_active[i] {
                    // `lights_db::add_light` inserts unconditionally without deduplicating `id`;
                    // remove the previous entry on the FIFO render queue before re-adding.
                    unsafe {
                        raw::engine_scene_remove_light(
                            Some(scene.renderer()),
                            Some(raw_world.scene()),
                            light_id,
                        );
                    }
                }
                let (s, _) = sin_cos(t + (i as f32) * 1.7);
                let intensity = 3.8 + 0.9 * s;
                a.light_props[ring][i] =
                    LightProps::unshadowed_fire(pos, range, intensity, FIRE_LIGHT_ARGB);
                let props_ptr = (&raw const a.light_props[ring][i]).cast();
                unsafe {
                    raw::engine_scene_add_light(
                        Some(scene.renderer()),
                        Some(raw_world.scene()),
                        light_id,
                        props_ptr,
                    );
                }
                a.light_active[i] = true;
            } else if a.light_active[i] {
                unsafe {
                    raw::engine_scene_remove_light(
                        Some(scene.renderer()),
                        Some(raw_world.scene()),
                        light_id,
                    );
                }
                a.light_active[i] = false;
            }
        }
    });
}

pub fn on_match_unload(ctx: &Context<'_>) {
    WORLD.with(ctx.thread(), FlameWorld::clear);
    ASSETS.with(ctx.thread(), |a| {
        a.pool_playing = [false; MAX_FIRE_POOLS];
        a.jet_playing = [false; MAX_JET_FX];
        a.pilot_playing = [false; MAX_PILOT_FX];
        a.light_active = [false; MAX_LIGHTS];
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_props_size_matches_engine_0xf8() {
        assert_eq!(core::mem::size_of::<LightProps>(), 0xF8);
        let p = LightProps::unshadowed_fire([1.0, 2.0, 3.0], 6.0, 4.0, 0xFFFF_8822);
        assert_eq!(p.light_type, 0);
        assert_eq!(p.cast_shadow, 0);
        assert_eq!(p.use_shadow, 0);
    }

    #[test]
    fn cone_range_and_rays_are_finite_and_unit_length() {
        assert!((cone_range(0) - 4.5).abs() < 1e-5);
        assert!((cone_range(255) - 11.5).abs() < 1e-5);
        let rays = cone_rays([0.0, 0.0, -1.0]);
        for r in rays {
            let len = core::f32::math::sqrt(r[0] * r[0] + r[1] * r[1] + r[2] * r[2]);
            assert!((len - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn charred_snapshot_culls_patches_inside_radius_only() {
        let mut snap = CharredSnapshot::EMPTY;
        snap.spots[0] = CharredSpot { pos: [10.0, 0.0, 20.0] };
        snap.len = 1;
        assert!(snap.contains_box(&[9.5, -0.2, 19.5, 10.5, 0.4, 20.5]));
        assert!(!snap.contains_box(&[20.0, -0.2, 20.0, 21.0, 0.4, 21.0]));
    }
}
