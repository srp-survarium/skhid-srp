//! CoP blind dog Path A client patch (`crates/cop-dog`).
//!
//! Hooks `player_draw.bones` (via `ragdoll::on_bones`) for rendering and
//! `carry.damage_bones` (`order = 2`, via `on_hit_bones`) for deterministic
//! hitboxes. For any player wearing `dog_blind_body` (`DOG_SUIT_DICT_ID = 1950`)
//! in the back slot, it evaluates the baked Call of Pripyat blind-dog animation
//! clip from the player's motion (and 450 ms melee bite latch) and overwrites
//! the 33 mapped bone matrices (plus hides the held weapon under the map).

#![forbid(unsafe_code)]

use ::cop_dog::{
    DOG_BONE_COUNT, DOG_HUMAN_BONE_NAMES, DOG_SUIT_DICT_ID, DogClip, DogMotionInput, DogPose,
};
use ::ragdoll::math::{abs, sqrt};

use crate::vostok::draw::DrawnBones;
use crate::vostok::world::{Player, PlayerId, SkeletonId};
use crate::vostok::{Context, Flow, Lock, NoExit, clock};

/// Duration (ms) to hold the blind-dog attack/bite clip after a melee input pulse.
const ATTACK_LATCH_MS: u32 = 450;
/// Hysteresis (ms) keeping airborne Jump latched between 50 ms velocity samples.
const AIRBORNE_LATCH_MS: u32 = 150;
/// Smooth crossfade duration (ms) when switching between dog animation clips.
const BLEND_MS: u32 = 120;
/// Max tracked player slots in a 0.26g match (+1 for lobby character).
const MAX_TRACKED: usize = 24;

#[derive(Clone, Copy)]
struct TrackedDog {
    id: PlayerId,
    last_ms: u32,
    last_frame_ms: u32,
    last_pos: [f32; 3],
    smooth_speed: f32,
    airborne_until_ms: Option<u32>,
    attack_until_ms: Option<u32>,
    death_start_ms: Option<u32>,
    anim_phase_s: f32,
    last_clip: DogClip,
    blend_from: Option<(DogClip, f32, u32)>,
    blend_start_ms: u32,
    last_collapse_ms: u32,
}

impl TrackedDog {
    fn new(id: PlayerId, now_ms: u32, pos: [f32; 3]) -> Self {
        Self {
            id,
            last_ms: now_ms,
            last_frame_ms: now_ms,
            last_pos: pos,
            smooth_speed: 0.0,
            airborne_until_ms: None,
            attack_until_ms: None,
            death_start_ms: None,
            anim_phase_s: 0.0,
            last_clip: DogClip::Idle,
            blend_from: None,
            blend_start_ms: now_ms,
            last_collapse_ms: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct DogSkelMap {
    /// `dog_drawn[d]` is the `DrawnBones` index for CoP dog bone `d`.
    dog_drawn: [u8; DOG_BONE_COUNT],
    /// `DrawnBones` index for the `"Weapon"` bone.
    weapon_drawn: u8,
}

#[derive(Clone, Copy)]
enum SkelCache {
    Empty,
    Mapped {
        id: SkeletonId,
        map: DogSkelMap,
    },
    Other(SkeletonId),
}

struct State {
    skel: SkelCache,
    dogs: [Option<TrackedDog>; MAX_TRACKED],
}

impl State {
    const fn new() -> Self {
        Self {
            skel: SkelCache::Empty,
            dogs: [None; MAX_TRACKED],
        }
    }
}

static STATE: Lock<State> = Lock::new(State::new());

fn is_dog_player(player: &Player<'_>) -> bool {
    player
        .back_piece()
        .is_some_and(|id| u32::from(id.get()) == DOG_SUIT_DICT_ID)
}

fn resolve_skeleton(state: &mut State, player: &Player<'_>) -> Option<DogSkelMap> {
    let skel = player.skeleton()?;
    let id = skel.id();
    match state.skel {
        SkelCache::Mapped { id: cached, map } if cached == id => return Some(map),
        SkelCache::Other(cached) if cached == id => return None,
        _ => {}
    }
    let total = skel.bone_count();
    if !(2..=80).contains(&total) {
        state.skel = SkelCache::Other(id);
        return None;
    }
    let mut dog_drawn = [0u8; DOG_BONE_COUNT];
    let mut found = [false; DOG_BONE_COUNT];
    let mut weapon_drawn = None;
    for g in 1..total {
        if !skel.bone_has_name(g) {
            continue;
        }
        if weapon_drawn.is_none() && skel.bone_named(g, "Weapon") {
            weapon_drawn = Some((g - 1) as u8);
        }
        for (d, &name) in DOG_HUMAN_BONE_NAMES.iter().enumerate() {
            if !found[d] && skel.bone_named(g, name) {
                dog_drawn[d] = (g - 1) as u8;
                found[d] = true;
                break;
            }
        }
    }
    if found.iter().all(|&f| f)
        && let Some(weapon_drawn) = weapon_drawn
    {
        let map = DogSkelMap {
            dog_drawn,
            weapon_drawn,
        };
        state.skel = SkelCache::Mapped { id, map };
        Some(map)
    } else {
        state.skel = SkelCache::Other(id);
        None
    }
}

fn update_tracker(
    state: &mut State,
    id: PlayerId,
    pos: [f32; 3],
    alive: bool,
    melee_down: bool,
    now_ms: u32,
) -> DogPose {
    let slot_idx = state
        .dogs
        .iter()
        .position(|e| e.is_some_and(|d| d.id == id))
        .or_else(|| state.dogs.iter().position(|e| e.is_none()))
        .unwrap_or(0);

    let mut entry = state.dogs[slot_idx].unwrap_or_else(|| TrackedDog::new(id, now_ms, pos));
    if entry.id != id {
        entry = TrackedDog::new(id, now_ms, pos);
    }

    let dt_ms = now_ms.wrapping_sub(entry.last_ms);
    // Sample velocity on >= 50 ms windows (matching 0.26g's 20 Hz simulation ticks)
    // so high-FPS render frames don't divide a 50 ms sim step by a 7 ms frame dt.
    if dt_ms >= 50 {
        if dt_ms <= 500 {
            let dt = dt_ms as f32 * 0.001;
            let dx = pos[0] - entry.last_pos[0];
            let dy = pos[1] - entry.last_pos[1];
            let dz = pos[2] - entry.last_pos[2];
            let horiz = sqrt(dx * dx + dz * dz) / dt;
            if horiz < 20.0 {
                entry.smooth_speed = entry.smooth_speed * 0.65 + horiz * 0.35;
            }
            if abs(dy / dt) > 1.8 {
                entry.airborne_until_ms = Some(now_ms.wrapping_add(AIRBORNE_LATCH_MS));
            }
        }
        entry.last_ms = now_ms;
        entry.last_pos = pos;
    }

    let airborne = alive
        && entry
            .airborne_until_ms
            .is_some_and(|until| (until.wrapping_sub(now_ms) as i32) > 0);
    if !airborne {
        entry.airborne_until_ms = None;
    }

    if alive && melee_down {
        entry.attack_until_ms = Some(now_ms.wrapping_add(ATTACK_LATCH_MS));
    }
    let attacking = alive
        && entry
            .attack_until_ms
            .is_some_and(|until| (until.wrapping_sub(now_ms) as i32) > 0);
    if !attacking {
        entry.attack_until_ms = None;
    }

    let clip = DogClip::select(DogMotionInput {
        speed_mps: entry.smooth_speed,
        airborne,
        attacking,
        dead: !alive,
    });
    let rate = clip.playback_rate(entry.smooth_speed);

    let frame_dt_ms = now_ms.wrapping_sub(entry.last_frame_ms).min(100);
    entry.last_frame_ms = now_ms;

    if clip != entry.last_clip {
        entry.blend_from = Some((entry.last_clip, entry.anim_phase_s, entry.last_collapse_ms));
        entry.blend_start_ms = now_ms;
        if matches!(clip, DogClip::Attack | DogClip::Jump | DogClip::Death) {
            entry.anim_phase_s = 0.0;
        }
        entry.last_clip = clip;
    }

    let collapse_ms = if !alive {
        let start = *entry.death_start_ms.get_or_insert(now_ms);
        now_ms.wrapping_sub(start)
    } else {
        entry.death_start_ms = None;
        entry.anim_phase_s += (frame_dt_ms as f32 * 0.001) * rate;
        0
    };
    entry.last_collapse_ms = collapse_ms;
    if !alive {
        entry.anim_phase_s = collapse_ms as f32 * 0.001;
    }

    let target_pose = DogPose::evaluate_phase(clip, entry.anim_phase_s, collapse_ms);
    let final_pose = match entry.blend_from {
        Some((prev_clip, prev_phase_s, prev_collapse_ms)) => {
            let elapsed = now_ms.wrapping_sub(entry.blend_start_ms);
            if elapsed >= BLEND_MS {
                entry.blend_from = None;
                target_pose
            } else {
                let prev = DogPose::evaluate_phase(prev_clip, prev_phase_s, prev_collapse_ms);
                prev.blend(&target_pose, elapsed as f32 / BLEND_MS as f32)
            }
        }
        None => target_pose,
    };
    state.dogs[slot_idx] = Some(entry);
    final_pose
}

fn now_ms(ctx: &Context<'_>) -> u32 {
    let freq = clock::frequency(ctx.thread());
    if freq == 0 {
        return 0;
    }
    let ticks = clock::counter(ctx.thread());
    // Avoid 64-bit integer division (__udivdi3) in 32-bit no_std.
    ((ticks as f64) * 1000.0 / (freq as f64)) as u32
}

/// Called from `ragdoll::on_bones` (`player_draw.bones`, `0x247716`).
/// Returns `true` if this player is a CoP blind dog (bones overwritten,
/// weapon hidden, human ragdoll skipped).
pub fn apply_if_dog(ctx: &Context<'_>) -> bool {
    let Some(bones) = DrawnBones::at(ctx) else {
        return false;
    };
    let player = bones.player();
    if !is_dog_player(&player) {
        return false;
    }

    let now = now_ms(ctx);
    let xform = player.transform();
    let pos = [xform[12], xform[13], xform[14]];
    let alive = player.alive();
    let melee_down = player.melee_down();
    let id = player.id();

    let (map, pose) = STATE.with(ctx.thread(), |state| {
        let Some(map) = resolve_skeleton(state, &player) else {
            return (None, DogPose::evaluate(DogClip::Idle, 0));
        };
        let pose = update_tracker(state, id, pos, alive, melee_down, now);
        (Some(map), pose)
    });

    let Some(map) = map else {
        return false;
    };

    let skin = pose.skinning_matrices();
    for d in 0..DOG_BONE_COUNT {
        let (_h_idx, mat) = skin[d];
        bones.set(u32::from(map.dog_drawn[d]), mat);
    }

    // Tuck the Weapon bone 100 m underground so no floating rifle is drawn.
    bones.set(
        u32::from(map.weapon_drawn),
        [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -100.0, 0.0, 1.0,
        ],
    );

    true
}

/// `carry.damage_bones` (`0x2DA769`, `order = 2`): deterministically positions
/// all 33 mapped CoP dog bones from `player.sim_time()` right before Bullet
/// updates the hit shapes. Purely driven by simulation time (never wall clock)
/// so lockstep hashes stay identical across all clients, rollbacks, and replays.
pub fn on_hit_bones(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(bones) = DrawnBones::at_damage(ctx) else {
        return Flow::Continue;
    };
    let player = bones.player();
    if !is_dog_player(&player) {
        return Flow::Continue;
    }

    let map = STATE.with(ctx.thread(), |state| resolve_skeleton(state, &player));
    let Some(map) = map else {
        return Flow::Continue;
    };

    let sim_time = player.sim_time();
    let clip = DogClip::select(DogMotionInput {
        speed_mps: if player.alive() { 3.0 } else { 0.0 },
        airborne: false,
        attacking: player.alive() && player.melee_down(),
        dead: !player.alive(),
    });
    let pose = DogPose::evaluate(clip, sim_time);
    let hit = pose.hitbox_matrices();
    for d in 0..DOG_BONE_COUNT {
        let (_h_idx, mat) = hit[d];
        bones.set(u32::from(map.dog_drawn[d]), mat);
    }

    Flow::Continue
}
